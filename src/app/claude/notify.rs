//! The notifications of Windows, for a Claude that needs the user.
//!
//! Each tab has one at most. It goes away when the tab does not need the
//! user any more. A press on it shows the tab.
//!
//! A thread talks to Windows, because a call can take time. On another
//! system than Windows nothing is shown.

use std::sync::{LazyLock, Mutex, OnceLock, mpsc};

use iced::futures::{SinkExt, Stream};
use iced::{Task, window};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::app::claude::attention::Attention;
use crate::app::{App, Message};
use crate::data::tabs::tree::NodeId;

/// The name that Windows knows lkterm by. `installer/lkterm.iss` removes
/// what is registered under it.
#[cfg(any(windows, test))]
const APP_ID: &str = "lkgiovani.lkterm";

/// What a notification says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub tab: NodeId,
    pub title: String,
    pub text: &'static str,
}

#[cfg_attr(not(windows), allow(dead_code))]
enum Order {
    Show(Notice),
    Remove(NodeId),
}

/// The way to the thread. It starts with the first order.
static ORDERS: OnceLock<mpsc::Sender<Order>> = OnceLock::new();
/// Where a press on a notification goes.
static PRESSES: LazyLock<Mutex<Option<UnboundedSender<NodeId>>>> = LazyLock::new(Mutex::default);

fn order(order: Order) {
    // A test must not show a notification to the person who runs it.
    if cfg!(test) || cfg!(not(windows)) {
        return;
    }
    let orders = ORDERS.get_or_init(|| {
        let (sender, receiver) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("lkterm-notify".to_string())
            .spawn(move || system::run(&receiver));
        if let Err(error) = thread {
            eprintln!("lkterm: no notifications: {error}");
        }
        sender
    });
    let _ = orders.send(order);
}

/// Yields the tab of each notification that the user presses.
pub fn presses() -> impl Stream<Item = NodeId> {
    iced::stream::channel(8, async |mut output| {
        let (sender, mut receiver) = unbounded_channel();
        if let Ok(mut presses) = PRESSES.lock() {
            *presses = Some(sender);
        }
        while let Some(tab) = receiver.recv().await {
            if output.send(tab).await.is_err() {
                break;
            }
        }
    })
}

/// Removes the notifications of this window. A press on one does nothing
/// after the window closed.
pub fn clear() {
    if ORDERS.get().is_some() {
        system::clear();
    }
}

impl App {
    /// Shows the notification of tab `id`.
    pub(in crate::app) fn notify(&mut self, id: NodeId) {
        if let Some(notice) = self.notice(id) {
            self.notified.insert(id);
            order(Order::Show(notice));
        }
    }

    pub(in crate::app) fn notice(&self, id: NodeId) -> Option<Notice> {
        let tab = self.tabs.get(&id)?;

        Some(Notice {
            tab: id,
            title: tab.title().to_string(),
            text: match tab.attention? {
                Attention::Asking => "O Claude espera uma resposta sua.",
                Attention::Finished => "O Claude terminou.",
            },
        })
    }

    /// Removes the notifications of the tabs that do not need the user any
    /// more, for any reason: seen, answered or closed.
    pub(in crate::app) fn drop_old_notices(&mut self) {
        let tabs = &self.tabs;
        self.notified.retain(|id| {
            let needs = tabs.get(id).is_some_and(|tab| tab.attention.is_some());
            if !needs {
                order(Order::Remove(*id));
            }
            needs
        });
    }

    /// The user pressed the notification of tab `id`.
    pub(in crate::app) fn open_notified(&mut self, id: NodeId) -> Task<Message> {
        let select = if self.tabs.contains_key(&id) {
            self.handle(Message::Select(id))
        } else {
            Task::none()
        };
        let show = window::latest()
            .and_then(|id| window::minimize(id, false).chain(window::gain_focus(id)));

        Task::batch([select, show])
    }
}

/// The text of a notification in the XML of Windows.
#[cfg(any(windows, test))]
fn xml(notice: &Notice) -> String {
    format!(
        "<toast><visual><binding template=\"ToastGeneric\">\
         <text>{}</text><text>{}</text></binding></visual></toast>",
        escape(&notice.title),
        escape(notice.text)
    )
}

/// A program can put any character in the title of its tab.
#[cfg(any(windows, test))]
fn escape(text: &str) -> String {
    let mut safe = String::new();
    for c in text.chars() {
        match c {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            // XML does not have these at all.
            '\u{fffe}' | '\u{ffff}' => {}
            c if c.is_control() => {}
            c => safe.push(c),
        }
    }

    safe
}

#[cfg(windows)]
mod system {
    use std::collections::HashMap;
    use std::sync::mpsc::Receiver;

    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::core::{HSTRING, Result};

    use super::{APP_ID, NodeId, Notice, Order, PRESSES, xml};

    static ICON: &[u8] = include_bytes!("../../../assets/icon.png");

    /// Does the orders until the window closes.
    pub fn run(orders: &Receiver<Order>) {
        if let Err(error) = register() {
            eprintln!("lkterm: cannot register the notifications: {error}");
        }
        // Windows tells the press to the notification that is kept here.
        let mut shown = HashMap::new();
        for order in orders {
            let done = match order {
                Order::Show(notice) => show(&notice).map(|toast| {
                    shown.insert(notice.tab, toast);
                }),
                Order::Remove(tab) => {
                    shown.remove(&tab);
                    remove(tab)
                }
            };
            if let Err(error) = done {
                eprintln!("lkterm: notification: {error}");
            }
        }
    }

    /// Gives Windows the name and the icon for the notifications. Without
    /// this it shows none for a program that has no package.
    fn register() -> std::io::Result<()> {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(format!(r"Software\Classes\AppUserModelId\{APP_ID}"))?;
        key.set_value("DisplayName", &"lkterm")?;

        // Windows reads the icon from a file.
        if let Some(directory) = crate::data::config_dir() {
            let icon = directory.join("icon.png");
            if std::fs::read(&icon).ok().as_deref() != Some(ICON) {
                std::fs::create_dir_all(&directory)?;
                std::fs::write(&icon, ICON)?;
            }
            key.set_value("IconUri", &icon.as_os_str())?;
        }

        Ok(())
    }

    /// The notifications of this window. Each window is a process.
    fn group() -> HSTRING {
        HSTRING::from(std::process::id().to_string())
    }

    fn show(notice: &Notice) -> Result<ToastNotification> {
        let content = XmlDocument::new()?;
        content.LoadXml(&HSTRING::from(xml(notice)))?;
        let toast = ToastNotification::CreateToastNotification(&content)?;
        // The new one takes the place of the old one of the same tab.
        toast.SetTag(&HSTRING::from(notice.tab.to_string()))?;
        toast.SetGroup(&group())?;
        let tab = notice.tab;
        toast.Activated(&TypedEventHandler::new(move |_, _| {
            if let Ok(presses) = PRESSES.lock()
                && let Some(presses) = &*presses
            {
                let _ = presses.send(tab);
            }
            Ok(())
        }))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?
            .Show(&toast)?;

        Ok(toast)
    }

    fn remove(tab: NodeId) -> Result<()> {
        ToastNotificationManager::History()?.RemoveGroupedTagWithId(
            &HSTRING::from(tab.to_string()),
            &group(),
            &HSTRING::from(APP_ID),
        )
    }

    pub fn clear() {
        let _ = ToastNotificationManager::History()
            .and_then(|history| history.RemoveGroupWithId(&group(), &HSTRING::from(APP_ID)));
    }
}

#[cfg(not(windows))]
mod system {
    pub fn run(_orders: &std::sync::mpsc::Receiver<super::Order>) {}

    pub fn clear() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_cannot_break_the_xml() {
        let notice = Notice {
            tab: 1,
            title: "a <b> & \u{1b}c".to_string(),
            text: "ok",
        };

        assert!(xml(&notice).contains("<text>a &lt;b&gt; &amp; c</text><text>ok</text>"));
    }

    #[test]
    fn the_uninstaller_removes_what_the_program_registers() {
        let installer = include_str!("../../../installer/lkterm.iss");

        assert!(installer.contains(&format!(r"Software\Classes\AppUserModelId\{APP_ID}")));
    }
}
