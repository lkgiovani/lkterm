#[derive(Debug, Clone, PartialEq, Default)]
pub enum Action {
    Shutdown,
    ChangeTitle(String),
    /// The program gave up its title. The first title is valid again.
    ResetTitle,
    /// lkterm: the user opened a text that looks like the path of a file,
    /// such as `src/main.rs:12`. The application knows where to look for it.
    OpenFile(String),
    #[default]
    Ignore,
}
