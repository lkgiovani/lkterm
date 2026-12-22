//! The settings page: the version of the program, the update and the
//! removal.

use std::future::Future;

use iced::Task;
use tokio::sync::oneshot;

use crate::app::App;
use crate::data::system::install::Install;
use crate::data::system::update::{self, Error, Release, Version};

pub struct Settings {
    /// The page is on screen, in the place of the terminal.
    pub open: bool,
    pub update: Update,
    /// The user asked to remove the program and did not confirm yet.
    pub confirms_uninstall: bool,
    /// Why the uninstaller did not start.
    pub uninstall_error: Option<String>,
    /// `Some`: the installer put this copy in place. Only then the program
    /// can update itself and remove itself.
    pub install: Option<Install>,
}

/// Where the search for a new version is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Update {
    /// The user did not ask yet.
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    /// The installer of this release is on its way: download, then run.
    Installing(Release),
    /// The new version is in place. This window still runs the old one.
    Installed(Version),
    Failed(Error),
}

#[derive(Debug, Clone)]
pub enum Message {
    /// Show the page, or go back to the tab.
    Toggle,
    Close,
    /// Ask GitHub for the newest version.
    Check,
    Checked(Result<Option<Release>, Error>),
    /// Download the new version and install it.
    Install,
    Installed(Result<Version, Error>),
    /// Open the download page in the browser.
    Downloads,
    AskUninstall,
    CancelUninstall,
    Uninstall,
    /// A new tab starts with the profile at this position of the list.
    DefaultProfile(usize),
    /// A tab with Claude sleeps after this number of minutes. 0: never.
    SleepAfter(u32),
    /// The taskbar icon flashes when a Claude needs the user.
    Alerts(bool),
    /// Windows shows a notification when a Claude needs the user.
    Notifications(bool),
    /// Delete the file of this workspace.
    DeleteWorkspace(String),
}

impl Settings {
    pub fn new(install: Option<Install>) -> Self {
        Self {
            open: false,
            update: Update::default(),
            confirms_uninstall: false,
            uninstall_error: None,
            install,
        }
    }

    /// Hides the page. A search or an update that runs goes on.
    pub fn close(&mut self) {
        self.open = false;
        self.confirms_uninstall = false;
    }

    /// Takes the answer of GitHub. `current` is the version of this
    /// program.
    fn checked(&mut self, answer: Result<Option<Release>, Error>, current: Version) {
        self.update = match answer {
            Ok(Some(release)) if release.version > current => Update::Available(release),
            // No release at all, or none that is newer.
            Ok(_) => Update::UpToDate,
            Err(error) => Update::Failed(error),
        };
    }
}

impl App {
    pub(in crate::app) fn on_settings(&mut self, message: Message) -> Task<crate::app::Message> {
        if let Message::DefaultProfile(index) = message {
            if let Some(profile) = self.profiles.get(index) {
                self.prefs.default_profile = Some(profile.name.clone());
                self.prefs.save();
            }
            return Task::none();
        }
        if let Message::SleepAfter(minutes) = message {
            self.prefs.sleep_after = minutes;
            self.prefs.save();
            return Task::none();
        }
        if let Message::Alerts(on) = message {
            self.prefs.alerts = on;
            self.prefs.save();
            return Task::none();
        }
        if let Message::Notifications(on) = message {
            self.prefs.notifications = on;
            self.prefs.save();
            return Task::none();
        }
        if let Message::DeleteWorkspace(name) = message {
            self.delete_workspace(&name);
            return Task::none();
        }
        let settings = &mut self.settings;

        match message {
            Message::Toggle if settings.open => settings.close(),
            Message::Toggle => settings.open = true,
            Message::Close => settings.close(),
            Message::Check => {
                if matches!(settings.update, Update::Checking | Update::Installing(_)) {
                    return Task::none();
                }
                settings.update = Update::Checking;

                return Task::perform(background(update::latest), |answer| {
                    crate::app::Message::Settings(Message::Checked(answer))
                });
            }
            Message::Checked(answer) => settings.checked(answer, Version::current()),
            Message::Install => {
                let Update::Available(release) = &settings.update else {
                    return Task::none();
                };
                if settings.install.is_none() {
                    return Task::none();
                }
                let release = release.clone();
                settings.update = Update::Installing(release.clone());

                let work = move || {
                    let setup = update::download(&release)?;
                    update::install(&setup)?;
                    Ok(release.version)
                };
                return Task::perform(background(work), |result| {
                    crate::app::Message::Settings(Message::Installed(result))
                });
            }
            Message::Installed(Ok(version)) => settings.update = Update::Installed(version),
            Message::Installed(Err(error)) => settings.update = Update::Failed(error),
            Message::Downloads => {
                // The page is a convenience. Without a browser there is
                // nothing more to do.
                let _ = open::that_detached(update::DOWNLOADS);
            }
            Message::AskUninstall => {
                settings.confirms_uninstall = true;
                settings.uninstall_error = None;
            }
            Message::CancelUninstall => settings.confirms_uninstall = false,
            // Done above: it needs more than the page.
            Message::DefaultProfile(_)
            | Message::SleepAfter(_)
            | Message::Alerts(_)
            | Message::Notifications(_)
            | Message::DeleteWorkspace(_) => {}
            Message::Uninstall => {
                let Some(install) = &settings.install else {
                    return Task::none();
                };
                match install.uninstall() {
                    // The uninstaller waits for this window to close.
                    Ok(()) => return iced::exit(),
                    Err(error) => {
                        settings.confirms_uninstall = false;
                        settings.uninstall_error = Some(error.to_string());
                    }
                }
            }
        }

        Task::none()
    }
}

/// Runs slow work on a thread of its own, so the window does not stop.
fn background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> impl Future<Output = Result<T, Error>> {
    let (sender, receiver) = oneshot::channel();
    std::thread::spawn(move || {
        // The window may be closed already. Then nobody needs the result.
        let _ = sender.send(work());
    });

    async move { receiver.await.unwrap_or(Err(Error::Stopped)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn release(text: &str) -> Release {
        Release::without_installer(version(text))
    }

    fn after(answer: Result<Option<Release>, Error>) -> Update {
        let mut settings = Settings::new(None);
        settings.checked(answer, version("1.4.0"));
        settings.update
    }

    #[test]
    fn only_a_newer_release_is_an_update() {
        assert_eq!(
            after(Ok(Some(release("1.4.1")))),
            Update::Available(release("1.4.1"))
        );
        assert_eq!(after(Ok(Some(release("1.4.0")))), Update::UpToDate);
        assert_eq!(after(Ok(Some(release("1.3.9")))), Update::UpToDate);
        // The project has no release yet.
        assert_eq!(after(Ok(None)), Update::UpToDate);
    }

    #[test]
    fn a_failed_search_keeps_its_reason() {
        let error = Error::Network("timeout".to_string());

        assert_eq!(after(Err(error.clone())), Update::Failed(error));
    }

    #[test]
    fn closing_the_page_forgets_the_question_but_not_the_update() {
        let mut settings = Settings::new(None);
        settings.open = true;
        settings.confirms_uninstall = true;
        settings.update = Update::Installing(release("1.4.1"));

        settings.close();

        assert!(!settings.open);
        assert!(!settings.confirms_uninstall);
        assert_eq!(settings.update, Update::Installing(release("1.4.1")));
    }
}
