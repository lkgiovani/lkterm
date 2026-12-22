//! Why an update did not work.

use std::fmt;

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
