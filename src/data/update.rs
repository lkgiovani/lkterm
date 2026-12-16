//! Looks for a new version of lkterm, and installs it.
//!
//! The versions are the releases of the project on GitHub. A release has an
//! installer. GitHub gives the SHA-256 of each file of a release, and the
//! installer runs only when the downloaded file has that sum.

use std::fmt;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

/// The page where a person downloads the newest release.
pub const DOWNLOADS: &str = "https://github.com/lkgiovani/lkterm/releases/latest";
/// GitHub answers this with the newest release that is not a draft and not a
/// pre-release.
const LATEST: &str = "https://api.github.com/repos/lkgiovani/lkterm/releases/latest";
/// The files of a release come from here, and from no other place.
const FILES: &str = "https://github.com/lkgiovani/lkterm/releases/download/";
/// The installer is the file of the release with this end in its name.
const SETUP_SUFFIX: &str = "-setup.exe";
/// The installer asks nothing and shows nothing with these.
#[cfg(windows)]
const SILENT: [&str; 4] = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"];

const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const ANSWER_LIMIT: u64 = 1024 * 1024;
const SETUP_LIMIT: u64 = 200 * 1024 * 1024;

/// A version with three numbers, such as 1.4.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
}

impl Version {
    /// The version of this program.
    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("the package version has three numbers")
    }

    /// Reads "1.4.0" or "v1.4.0". Other shapes, such as a pre-release, give
    /// `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text
            .strip_prefix('v')
            .unwrap_or(text)
            .split('.')
            .map(|part| {
                let is_number = !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
                part.parse().ok().filter(|_| is_number)
            });
        let version = Self {
            major: parts.next()??,
            minor: parts.next()??,
            patch: parts.next()??,
        };

        parts.next().is_none().then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A release of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// `None`: the release has no installer.
    setup: Option<Setup>,
}

impl Release {
    #[cfg(test)]
    pub fn without_installer(version: Version) -> Self {
        Self {
            version,
            setup: None,
        }
    }
}

/// The installer of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Setup {
    name: String,
    url: String,
    /// In lower-case hexadecimal.
    sha256: String,
}

/// Why an update did not work. The text is for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// GitHub did not answer, or it answered with an error.
    Network(String),
    /// The answer of GitHub does not have the expected shape.
    Answer(String),
    NoInstaller,
    /// The downloaded file is not the file of the release.
    Checksum,
    File(String),
    /// The installer ended with this exit code.
    #[cfg(windows)]
    Installer(Option<i32>),
    /// The thread that did the work ended without a result.
    Stopped,
    #[cfg(not(windows))]
    OnlyWindows,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(detail) => write!(f, "Sem resposta do GitHub: {detail}"),
            Self::Answer(detail) => {
                write!(f, "A resposta do GitHub veio fora do esperado: {detail}")
            }
            Self::NoInstaller => write!(f, "A versão nova não tem instalador."),
            Self::Checksum => write!(
                f,
                "O arquivo baixado não é igual ao da versão publicada. Nada foi instalado."
            ),
            Self::File(detail) => write!(f, "Falha ao gravar o instalador: {detail}"),
            #[cfg(windows)]
            Self::Installer(Some(code)) => {
                write!(f, "O instalador terminou com erro (código {code}).")
            }
            #[cfg(windows)]
            Self::Installer(None) => write!(f, "O instalador foi interrompido."),
            Self::Stopped => write!(f, "A atualização parou sem resultado."),
            #[cfg(not(windows))]
            Self::OnlyWindows => write!(f, "O instalador só existe para Windows."),
        }
    }
}

/// Asks GitHub for the newest release. `None`: the project has no release.
pub fn latest() -> Result<Option<Release>, Error> {
    let request = agent(ANSWER_TIMEOUT)
        .get(LATEST)
        .header("Accept", "application/vnd.github+json");
    let mut response = match request.call() {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(error) => return Err(Error::Network(error.to_string())),
    };
    let answer = response
        .body_mut()
        .with_config()
        .limit(ANSWER_LIMIT)
        .read_to_string()
        .map_err(|error| Error::Network(error.to_string()))?;

    parse(&answer).map(Some)
}

/// Downloads the installer of a release to the temporary directory and
/// checks its SHA-256. Returns the path of the file.
pub fn download(release: &Release) -> Result<PathBuf, Error> {
    let setup = release.setup.as_ref().ok_or(Error::NoInstaller)?;
    let file_error = |error: std::io::Error| Error::File(error.to_string());

    let directory = std::env::temp_dir().join("lkterm-update");
    fs::create_dir_all(&directory).map_err(file_error)?;
    let path = directory.join(&setup.name);

    let response = agent(DOWNLOAD_TIMEOUT)
        .get(&setup.url)
        .call()
        .map_err(|error| Error::Network(error.to_string()))?;
    let mut body = response
        .into_body()
        .into_with_config()
        .limit(SETUP_LIMIT)
        .reader();

    let mut file = File::create(&path).map_err(file_error)?;
    let mut sum = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = body
            .read(&mut buffer)
            .map_err(|error| Error::Network(error.to_string()))?;
        if read == 0 {
            break;
        }
        sum.update(&buffer[..read]);
        file.write_all(&buffer[..read]).map_err(file_error)?;
    }
    file.flush().map_err(file_error)?;
    drop(file);

    if hex(&sum.finalize()) != setup.sha256 {
        let _ = fs::remove_file(&path);
        return Err(Error::Checksum);
    }

    Ok(path)
}

/// Runs a downloaded installer and waits for its end. The installer asks
/// nothing. It does not close the windows of lkterm that are open: they go
/// on with the old program.
#[cfg(windows)]
pub fn install(setup: &Path) -> Result<(), Error> {
    let status = std::process::Command::new(setup).args(SILENT).status();
    let _ = fs::remove_file(setup);

    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(Error::Installer(status.code())),
        Err(error) => Err(Error::File(error.to_string())),
    }
}

#[cfg(not(windows))]
pub fn install(_setup: &Path) -> Result<(), Error> {
    Err(Error::OnlyWindows)
}

fn agent(timeout: Duration) -> ureq::Agent {
    // The TLS library needs to know which cryptography to use. It is the
    // same for the whole process.
    //
    // rustls marks ring as deprecated, because ring has no post-quantum
    // key exchange. The other choice, aws-lc-rs, needs cmake and NASM to
    // build for Windows. ring builds with the C compiler alone, and it is
    // the common TLS of today. The download is public, and its SHA-256 is
    // checked.
    static CRYPTOGRAPHY: Once = Once::new();
    #[allow(deprecated)]
    CRYPTOGRAPHY.call_once(|| {
        // An error means that another part of the program set it already.
        let _ = rustls::crypto::ring::default_provider().install_default();
    });

    let config = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(timeout))
        .user_agent(concat!("lkterm/", env!("CARGO_PKG_VERSION")))
        .build();

    ureq::Agent::new_with_config(config)
}

/// The parts of the answer of GitHub that this program reads.
#[derive(Deserialize)]
struct Answer {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    /// "sha256:" and the sum in hexadecimal.
    digest: Option<String>,
}

fn parse(answer: &str) -> Result<Release, Error> {
    let answer: Answer =
        serde_json::from_str(answer).map_err(|error| Error::Answer(error.to_string()))?;
    let version = Version::parse(&answer.tag_name)
        .ok_or_else(|| Error::Answer(format!("versão \"{}\"", answer.tag_name)))?;
    let setup = answer
        .assets
        .into_iter()
        .find(|asset| asset.name.ends_with(SETUP_SUFFIX))
        .map(setup)
        .transpose()?;

    Ok(Release { version, setup })
}

/// Takes the installer of a release only when all of it is as expected: a
/// plain file name, an address of the project, and a SHA-256.
fn setup(asset: Asset) -> Result<Setup, Error> {
    let is_plain = |name: &str| {
        name.chars()
            .all(|character| character.is_ascii_alphanumeric() || "._-".contains(character))
    };
    if !is_plain(&asset.name) {
        return Err(Error::Answer(format!("arquivo \"{}\"", asset.name)));
    }
    if !asset.browser_download_url.starts_with(FILES) {
        return Err(Error::Answer(format!(
            "endereço \"{}\"",
            asset.browser_download_url
        )));
    }

    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .filter(|sum| sum.len() == 64 && sum.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| Error::Answer("o instalador não tem SHA-256".to_string()))?
        .to_ascii_lowercase();

    Ok(Setup {
        name: asset.name,
        url: asset.browser_download_url,
        sha256,
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUM: &str = "5a145656d5067144001bfce6648767fd3254599aa736f1ffdb7fb907760b8ca1";

    fn answer(tag: &str, assets: &str) -> String {
        format!(r#"{{"tag_name": "{tag}", "html_url": "x", "assets": [{assets}]}}"#)
    }

    fn asset(name: &str, url: &str, digest: &str) -> String {
        format!(r#"{{"name": "{name}", "browser_download_url": "{url}", "digest": {digest}}}"#)
    }

    fn setup_asset(digest: &str) -> String {
        asset(
            "lkterm-1.4.0-setup.exe",
            "https://github.com/lkgiovani/lkterm/releases/download/v1.4.0/lkterm-1.4.0-setup.exe",
            digest,
        )
    }

    #[test]
    fn a_version_has_three_numbers() {
        let version = Version::parse("v1.4.0").unwrap();

        assert_eq!(Version::parse("1.4.0"), Some(version));
        assert_eq!(version.to_string(), "1.4.0");
        for other in [
            "",
            "1.4",
            "1.4.0.1",
            "1.4.x",
            "1.4.0-rc1",
            "+1.4.0",
            "v",
            "1..0",
        ] {
            assert_eq!(Version::parse(other), None, "{other}");
        }
    }

    #[test]
    fn versions_compare_as_numbers_and_not_as_text() {
        let version = |text| Version::parse(text).unwrap();

        assert!(version("0.10.0") > version("0.9.9"));
        assert!(version("1.0.0") > version("0.99.99"));
        assert!(version("0.1.1") > version("0.1.0"));
        assert_eq!(version("v2.0.0"), version("2.0.0"));
    }

    #[test]
    fn the_version_of_the_program_is_readable() {
        assert_eq!(Version::current().to_string(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn a_release_gives_its_version_and_its_installer() {
        let zip = asset(
            "lkterm-1.4.0-windows-x64.zip",
            "https://github.com/lkgiovani/lkterm/releases/download/v1.4.0/lkterm-1.4.0-windows-x64.zip",
            &format!("\"sha256:{SUM}\""),
        );
        let setup = setup_asset(&format!("\"sha256:{}\"", SUM.to_uppercase()));
        let release = parse(&answer("v1.4.0", &format!("{zip}, {setup}"))).unwrap();

        assert_eq!(release.version, Version::parse("1.4.0").unwrap());
        let setup = release.setup.unwrap();
        assert_eq!(setup.name, "lkterm-1.4.0-setup.exe");
        assert_eq!(setup.sha256, SUM);
    }

    #[test]
    fn a_release_without_an_installer_is_still_a_release() {
        let release = parse(&answer("v1.4.0", "")).unwrap();

        assert_eq!(release.setup, None);
        assert_eq!(download(&release), Err(Error::NoInstaller));
    }

    #[test]
    fn an_installer_without_a_sum_is_refused() {
        for digest in ["null", "\"md5:abc\"", "\"sha256:abc\""] {
            let result = parse(&answer("v1.4.0", &setup_asset(digest)));

            assert!(matches!(result, Err(Error::Answer(_))), "{digest}");
        }
    }

    #[test]
    fn an_installer_from_another_place_is_refused() {
        let digest = format!("\"sha256:{SUM}\"");
        let elsewhere = asset(
            "lkterm-1.4.0-setup.exe",
            "https://example.com/lkterm-1.4.0-setup.exe",
            &digest,
        );
        let odd_name = asset(
            "..\\\\lkterm-1.4.0-setup.exe",
            "https://github.com/lkgiovani/lkterm/releases/download/v1.4.0/x-setup.exe",
            &digest,
        );

        for assets in [elsewhere, odd_name] {
            let result = parse(&answer("v1.4.0", &assets));

            assert!(matches!(result, Err(Error::Answer(_))), "{assets}");
        }
    }

    #[test]
    fn an_answer_that_is_not_a_release_is_an_error() {
        assert!(matches!(parse("{}"), Err(Error::Answer(_))));
        assert!(matches!(parse("not json"), Err(Error::Answer(_))));
        assert!(matches!(
            parse(&answer("nightly", "")),
            Err(Error::Answer(_))
        ));
    }

    #[test]
    fn the_sum_is_written_in_lower_case_hexadecimal() {
        assert_eq!(hex(&[0x00, 0x0f, 0xa0, 0xff]), "000fa0ff");
    }
}
