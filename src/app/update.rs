//! Does what a message asks.

use iced::Task;

use crate::app::{App, Drag, Message};
use crate::app::{icon, settings, workspace};
use crate::data::system::prefs::{self, SIDEBAR_DEFAULT};
use crate::view::menu::Menu;
use crate::view::sidebar::{self};

impl App {
    /// Does what the message asks. Then the workspace keeps the tabs.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        let had_field = self.search.is_some() || self.palette.is_some();
        let task = self.handle(message);
        self.drop_old_notices();
        self.autosave();

        // A field that closed had the keys.
        if had_field && self.search.is_none() && self.palette.is_none() {
            return task.chain(self.focus_active());
        }
        task
    }

    pub(in crate::app) fn handle(&mut self, message: Message) -> Task<Message> {
        // The menu that this action closes. One action shows it again,
        // with another page.
        let closed_menu = if is_from_user(&message) {
            self.end_for(&message)
        } else {
            None
        };

        match message {
            Message::Terminal(iced_term::Event::BackendCall(id, command)) => {
                self.on_terminal(id, command)
            }
            Message::Terminal(iced_term::Event::ContextMenu(id, position)) => {
                // The right button does not give the keys to a pane. The
                // menu is for the tab on screen, so make this one that tab.
                let focus = if self.active != Some(id) && self.is_shown(id) {
                    self.select(id)
                } else {
                    Task::none()
                };
                self.open_menu(id, position);
                focus
            }
            Message::Ipc(call) => {
                let call = *call;
                let (response, task) = self.answer(call.request);
                // The command may be gone already. Then nobody needs the answer.
                let _ = call.reply.send(response);
                task
            }
            // While a tab moves, a press on a tab names the new parent.
            Message::Select(id) => match self.moving.take() {
                Some(tab) => self.move_to(tab, Some(id)),
                None => self.select(id),
            },
            Message::SelectNext => self.step(1),
            Message::SelectPrevious => self.step(-1),
            Message::New { profile, child } => {
                let parent = if child { self.active } else { None };
                self.open_shell(profile, parent)
            }
            Message::NewChild { parent, profile } => self.open_shell(profile, Some(parent)),
            Message::Close(id) => self.close(id),
            Message::Split { tab, side } => self.split(tab.or(self.active), side),
            Message::ShowWith { tab, side } => self.show_with(tab, side),
            Message::Unsplit(tab) => self.unsplit(tab.or(self.active)),
            Message::PaneClicked(pane) => self.on_pane_click(pane),
            Message::PaneResized(resize) => {
                self.on_pane_resize(resize);
                Task::none()
            }
            Message::Rename(tab) => self.rename_start(tab.or(self.active)),
            Message::RenameInput(title) => {
                if let Some(rename) = &mut self.rename {
                    rename.title = title;
                }
                Task::none()
            }
            Message::RenameSubmit => self.rename_submit(),
            Message::Move(tab) => {
                self.moving = tab.or(self.active).filter(|id| self.tree.contains(*id));
                Task::none()
            }
            Message::MoveTo { tab, parent } => self.move_to(tab, parent),
            Message::Shift { tab, step } => self.shift(tab.or(self.active), step),
            Message::DragStart(tab) => {
                self.drag = self.tree.contains(tab).then_some(Drag {
                    tab,
                    over: None,
                    over_tree: false,
                    screen: None,
                });
                Task::none()
            }
            Message::DragOver { tab, zone } => {
                self.drag_over(tab, zone);
                Task::none()
            }
            Message::DragOverTree(over) => {
                if let Some(drag) = &mut self.drag {
                    drag.over_tree = over;
                }
                Task::none()
            }
            Message::DragOverScreen(screen) => {
                if let Some(drag) = &mut self.drag {
                    drag.screen = screen;
                }
                Task::none()
            }
            Message::DragEnd => self.drag_end(),
            // The update above closed the field, or ended the move or the
            // drag.
            Message::Cancel => self.focus_active(),
            Message::TreeMenu { tab, position } => {
                self.open_tree_menu(tab, position);
                Task::none()
            }
            Message::CloseActive => match self.active {
                Some(id) => self.close(id),
                None => Task::none(),
            },
            Message::SidebarResizeStart => {
                self.sidebar_drag = Some(self.prefs.sidebar_width);
                Task::none()
            }
            Message::SidebarResize(cursor) => {
                if let Some(width) = &mut self.sidebar_drag {
                    // The cursor holds the middle of the edge.
                    *width = prefs::sidebar_width((cursor - sidebar::EDGE / 2.0).round());
                }
                Task::none()
            }
            Message::SidebarResizeEnd => {
                self.sidebar_resize_end();
                Task::none()
            }
            Message::SidebarResizeReset => {
                self.sidebar_drag = None;
                self.prefs.set_sidebar_width(SIDEBAR_DEFAULT);
                self.prefs.save();
                Task::none()
            }
            Message::Zoom(zoom) => {
                self.prefs.zoom(zoom);
                self.prefs.save();
                Task::none()
            }
            Message::MenuClose => Task::none(),
            Message::MenuPage(page) => {
                self.menu = closed_menu.map(|menu| Menu { page, ..menu });
                Task::none()
            }
            Message::Copy => self.copy(),
            Message::Paste => iced::clipboard::read().map(Message::Pasted),
            Message::Pasted(text) => {
                self.paste(text);
                Task::none()
            }
            Message::FileDropped(path) => {
                self.drop_file(&path);
                Task::none()
            }
            Message::Settings(message) => self.on_settings(message),
            Message::Workspace(message) => self.on_workspace(message),
            Message::Sleep { tab, branch } => {
                // The menu offers only what can be done. A failure here is
                // a tab that changed in the meantime.
                if branch {
                    let _ = self.sleep_branch(tab);
                } else {
                    let _ = self.sleep(tab);
                }
                Task::none()
            }
            Message::Wake(tab) => self.wake(tab).unwrap_or_else(|_| Task::none()),
            Message::SleepCheck => {
                self.sleep_idle(std::time::Instant::now());
                Task::none()
            }
            Message::WindowOpened(id) => icon::set(id),
            Message::WindowFocus(focused) => {
                self.focused = focused;
                if focused {
                    self.attention_seen();
                }
                Task::none()
            }
            Message::OpenNotified(id) => self.open_notified(id),
            Message::NextAttention => self.next_attention(),
            Message::Reopen => self.reopen(),
            Message::Search(message) => self.on_search(message),
            Message::Palette(message) => self.on_palette(message),
        }
    }

    /// Ends what an action of the user ends: the menu, the palette, and a
    /// rename, a move or a drag that is not finished. An action that is a
    /// step of one of them does not end that one. Returns the menu that was
    /// open.
    fn end_for(&mut self, message: &Message) -> Option<Menu> {
        if !matches!(message, Message::Palette(_)) {
            self.palette = None;
        }
        if !matches!(message, Message::RenameInput(_) | Message::RenameSubmit) {
            self.rename = None;
        }
        if !matches!(
            message,
            Message::Workspace(workspace::Message::Input(_) | workspace::Message::Submit)
        ) {
            self.naming = None;
        }
        if !matches!(message, Message::Select(_)) {
            self.moving = None;
        }
        if !matches!(
            message,
            Message::DragOver { .. }
                | Message::DragOverTree(_)
                | Message::DragOverScreen(_)
                | Message::DragEnd
        ) {
            self.drag = None;
        }
        self.menu.take()
    }

    /// Gives the terminal its new width, in one step.
    fn sidebar_resize_end(&mut self) {
        if let Some(width) = self.sidebar_drag.take()
            && width != self.prefs.sidebar_width
        {
            self.prefs.set_sidebar_width(width);
            self.prefs.save();
        }
    }
}

/// Each action of the user closes the menu. The output of a program, a
/// request of `lk`, the result of an update and a new window are not actions
/// of the user.
fn is_from_user(message: &Message) -> bool {
    !matches!(
        message,
        Message::Terminal(_)
            | Message::Ipc(_)
            | Message::Pasted(_)
            | Message::WindowOpened(_)
            | Message::WindowFocus(_)
            | Message::SleepCheck
            | Message::Settings(settings::Message::Checked(_) | settings::Message::Installed(_))
    )
}
