#[derive(Debug, Clone, PartialEq, Default)]
pub enum Action {
    Shutdown,
    ChangeTitle(String),
    /// The program gave up its title. The first title is valid again.
    ResetTitle,
    #[default]
    Ignore,
}
