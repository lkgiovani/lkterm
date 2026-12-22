//! The command palette: the user types a part of a name and goes to a tab,
//! a workspace or an action.

use iced::keyboard::{self, Key, key::Named};
use iced::widget::operation;
use iced::{Task, event, window};

use crate::app::{App, Message as AppMessage, search, settings, workspace};
use crate::data::find;
use crate::data::shell::profile::SHORTCUTS;
use crate::data::system::prefs::Zoom;
use crate::data::tabs::split::Side;
use crate::view;

/// One line of the palette.
#[derive(Debug, Clone)]
pub struct Entry {
    /// What the line is, for example `aba 3`. The user can type it too.
    pub kind: String,
    pub label: String,
    pub shortcut: String,
    pub message: AppMessage,
}

/// The open palette.
pub struct Palette {
    pub text: String,
    entries: Vec<Entry>,
    /// The entries that fit the text, the best one first.
    shown: Vec<usize>,
    /// A position in `shown`.
    pub selected: usize,
}

impl Palette {
    fn new(entries: Vec<Entry>) -> Self {
        Self {
            text: String::new(),
            shown: (0..entries.len()).collect(),
            entries,
            selected: 0,
        }
    }

    pub fn lines(&self) -> impl Iterator<Item = &Entry> {
        self.shown.iter().map(|&index| &self.entries[index])
    }

    fn type_text(&mut self, text: String) {
        let names: Vec<String> = self
            .entries
            .iter()
            .map(|entry| format!("{} {}", entry.label, entry.kind))
            .collect();
        self.shown = find::rank(&text, &names);
        self.text = text;
        self.selected = 0;
    }

    fn step(&mut self, step: isize) {
        if !self.shown.is_empty() {
            let count = self.shown.len() as isize;
            self.selected = (self.selected as isize + step).rem_euclid(count) as usize;
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Toggle,
    Input(String),
    Step(isize),
    /// Do what this line says. `None`: the marked line.
    Run(Option<usize>),
    Close,
}

impl App {
    pub(in crate::app) fn on_palette(&mut self, message: Message) -> Task<AppMessage> {
        match message {
            Message::Toggle if self.palette.is_some() => self.palette = None,
            Message::Toggle => {
                self.refresh_workspaces();
                self.palette = Some(Palette::new(self.palette_entries()));
                return operation::focus(view::palette::field());
            }
            Message::Input(text) => {
                if let Some(palette) = &mut self.palette {
                    palette.type_text(text);
                }
            }
            Message::Step(step) => {
                if let Some(palette) = &mut self.palette {
                    palette.step(step);
                }
            }
            Message::Run(line) => {
                let chosen = self.palette.take().and_then(|palette| {
                    let line = line.unwrap_or(palette.selected);
                    palette.lines().nth(line).map(|entry| entry.message.clone())
                });
                if let Some(message) = chosen {
                    return self.handle(message);
                }
            }
            Message::Close => self.palette = None,
        }

        Task::none()
    }

    /// The tabs, then the actions, then the other workspaces.
    fn palette_entries(&self) -> Vec<Entry> {
        let mut entries: Vec<Entry> = self
            .tree
            .flatten()
            .into_iter()
            .filter(|&(id, _)| self.active != Some(id))
            .filter_map(|(id, _)| {
                Some(Entry {
                    kind: format!("aba {id}"),
                    label: self.tabs.get(&id)?.title().to_string(),
                    shortcut: String::new(),
                    message: AppMessage::Select(id),
                })
            })
            .collect();

        let mut action = |label: &str, shortcut: &str, message: AppMessage| {
            entries.push(Entry {
                kind: "ação".to_string(),
                label: label.to_string(),
                shortcut: shortcut.to_string(),
                message,
            });
        };
        let new = |profile, child| AppMessage::New { profile, child };

        if !self.closed.is_empty() {
            action("Reabrir a aba fechada", "Ctrl+Shift+Z", AppMessage::Reopen);
        }
        if self
            .tabs
            .iter()
            .any(|(&id, tab)| tab.attention.is_some() && self.active != Some(id))
        {
            action(
                "Ir para a aba que espera você",
                "Ctrl+Shift+A",
                AppMessage::NextAttention,
            );
        }
        action("Nova aba", "Ctrl+Shift+T", new(None, false));
        for (index, profile) in self.profiles.iter().enumerate() {
            let shortcut = if index < SHORTCUTS {
                format!("Ctrl+Shift+{}", index + 1)
            } else {
                String::new()
            };
            action(
                &format!("Nova aba {}", profile.name),
                &shortcut,
                new(Some(index), false),
            );
        }
        if let Some(active) = self.active {
            let split = |side| AppMessage::Split { tab: None, side };
            let find = AppMessage::Search(search::Message::Open);

            action("Buscar no terminal", "Ctrl+Shift+F", find);
            action("Nova filha", "Ctrl+Shift+N", new(None, true));
            action("Dividir à direita", "Ctrl+Shift+E", split(Side::Right));
            action("Dividir abaixo", "Ctrl+Shift+O", split(Side::Below));
            if self.splits.group_of(active).is_some() {
                action("Tirar da divisão", "", AppMessage::Unsplit(None));
            }
            action("Renomear a aba", "Ctrl+Shift+R", AppMessage::Rename(None));
            action("Mover a aba", "Ctrl+Shift+M", AppMessage::Move(None));
            action("Fechar a aba", "Ctrl+Shift+W", AppMessage::CloseActive);
        }
        action("Aumentar o tamanho", "Ctrl++", AppMessage::Zoom(Zoom::In));
        action("Diminuir o tamanho", "Ctrl+-", AppMessage::Zoom(Zoom::Out));
        action("Tamanho normal", "Ctrl+0", AppMessage::Zoom(Zoom::Reset));
        action(
            "Configurações",
            "Ctrl+,",
            AppMessage::Settings(settings::Message::Toggle),
        );
        action(
            "Novo workspace",
            "",
            AppMessage::Workspace(workspace::Message::New),
        );

        let current = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.name.as_str());
        let others = self
            .workspace_names
            .iter()
            .filter(|name| Some(name.as_str()) != current)
            .map(|name| Entry {
                kind: "workspace".to_string(),
                label: name.clone(),
                shortcut: String::new(),
                message: AppMessage::Workspace(workspace::Message::Open(name.clone())),
            });
        entries.extend(others);

        entries
    }
}

/// The keys of the palette, besides the ones that type.
pub fn events(
    event: iced::Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<AppMessage> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(key),
        modifiers,
        ..
    }) = event
    else {
        return None;
    };
    // Ctrl+Shift+arrow is a shortcut of the window.
    if modifiers.control() {
        return None;
    }
    let message = match key {
        Named::Escape => Message::Close,
        Named::Enter => Message::Run(None),
        Named::ArrowUp => Message::Step(-1),
        Named::ArrowDown => Message::Step(1),
        _ => return None,
    };

    Some(AppMessage::Palette(message))
}
