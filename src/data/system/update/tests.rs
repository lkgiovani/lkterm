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
