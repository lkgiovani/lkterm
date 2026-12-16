//! The menu of the right mouse button: on the terminal, and on the tab tree.

use iced::widget::text::Wrapping;
use iced::widget::{
    button, column, container, mouse_area, opaque, pin, responsive, row, space, stack, text,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Point, Shadow, Size, Vector};

use super::sidebar::PROFILE_SHORTCUTS;
use crate::app::Message;
use crate::data::profile::Profile;
use crate::data::tree::NodeId;
use crate::theme::ui;

const WIDTH: f32 = 300.0;
const ITEM_HEIGHT: f32 = 26.0;
const SEPARATOR_HEIGHT: f32 = 9.0;
const PADDING: f32 = 4.0;
/// The menu keeps this distance from the border of the window.
const MARGIN: f32 = 4.0;

/// An open menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Menu {
    /// Where the user pressed the button, in the window.
    pub position: Point,
    pub target: Target,
}

/// What the user pressed the button on. It decides the items of the menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// The terminal of the tab on screen: copy, paste, close.
    Terminal {
        /// The tab has selected text.
        can_copy: bool,
        /// The tab has tabs below it. They close together with it.
        has_children: bool,
    },
    /// A tab of the tree: new tabs, new children of this tab, close it.
    Tab {
        id: NodeId,
        /// The tab is the one on screen.
        active: bool,
        has_children: bool,
    },
    /// The tree, beside the tabs: new tabs.
    Tree,
}

/// One line of the menu.
#[derive(Debug)]
enum Line {
    Item {
        label: String,
        shortcut: String,
        /// `None`: the item is shown, but it cannot be used now.
        message: Option<Message>,
    },
    Separator,
}

fn item(label: impl Into<String>, shortcut: &str, message: Option<Message>) -> Line {
    Line::Item {
        label: label.into(),
        shortcut: shortcut.to_string(),
        message,
    }
}

fn lines(menu: &Menu, profiles: &[Profile]) -> Vec<Line> {
    match menu.target {
        Target::Terminal {
            can_copy,
            has_children,
        } => vec![
            item("Copiar", "Ctrl+Shift+C", can_copy.then_some(Message::Copy)),
            item("Colar", "Ctrl+Shift+V", Some(Message::Paste)),
            Line::Separator,
            item(
                close_label(has_children),
                "Ctrl+Shift+W",
                Some(Message::CloseActive),
            ),
        ],
        Target::Tab {
            id,
            active,
            has_children,
        } => {
            let children = profiles.iter().enumerate().map(|(profile, each)| {
                let message = Message::NewChild {
                    parent: id,
                    profile,
                };
                item(format!("Nova filha {}", each.name), "", Some(message))
            });
            // The shortcut closes the tab on screen, and no other.
            let shortcut = if active { "Ctrl+Shift+W" } else { "" };

            let mut lines = new_tabs(profiles);
            lines.push(Line::Separator);
            lines.extend(children);
            lines.push(Line::Separator);
            lines.push(item(
                close_label(has_children),
                shortcut,
                Some(Message::Close(id)),
            ));
            lines
        }
        Target::Tree => new_tabs(profiles),
    }
}

/// One item for each profile: a new tab at the top level.
fn new_tabs(profiles: &[Profile]) -> Vec<Line> {
    profiles
        .iter()
        .enumerate()
        .map(|(index, profile)| {
            let shortcut = if index < PROFILE_SHORTCUTS {
                format!("Ctrl+Shift+{}", index + 1)
            } else {
                String::new()
            };
            let message = Message::New {
                profile: Some(index),
                child: false,
            };
            item(
                format!("Nova aba {}", profile.name),
                &shortcut,
                Some(message),
            )
        })
        .collect()
}

fn close_label(has_children: bool) -> &'static str {
    if has_children {
        "Fechar aba e filhas"
    } else {
        "Fechar aba"
    }
}

fn height(lines: &[Line]) -> f32 {
    let content: f32 = lines
        .iter()
        .map(|line| match line {
            Line::Item { .. } => ITEM_HEIGHT,
            Line::Separator => SEPARATOR_HEIGHT,
        })
        .sum();

    content + 2.0 * PADDING
}

/// The top left corner of the menu: at the cursor, or moved so that the
/// whole menu is inside the window.
fn place(cursor: Point, menu: Size, window: Size) -> Point {
    let fit = |cursor: f32, menu: f32, window: f32| cursor.min(window - menu - MARGIN).max(MARGIN);

    Point::new(
        fit(cursor.x, menu.width, window.width),
        fit(cursor.y, menu.height, window.height),
    )
}

/// The menu as a layer over the whole window.
pub fn view<'a>(menu: &Menu, profiles: &'a [Profile]) -> Element<'a, Message> {
    let menu = *menu;

    // The menu must stay inside the window. The size of the window is known
    // only when the layout is made.
    responsive(move |window| layer(&menu, profiles, window)).into()
}

/// The menu at its place, and the area around it that closes it.
fn layer<'a>(menu: &Menu, profiles: &[Profile], window: Size) -> Element<'a, Message> {
    let lines = lines(menu, profiles);
    let corner = place(menu.position, Size::new(WIDTH, height(&lines)), window);

    let panel = container(column(lines.into_iter().map(line)))
        .width(WIDTH)
        .padding(PADDING)
        .style(|_| {
            container::Style::default()
                .background(ui::HOVER)
                .border(Border::default().rounded(6).color(ui::BORDER).width(1))
                .shadow(Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.5),
                    offset: Vector::new(0.0, 4.0),
                    blur_radius: 14.0,
                })
        });
    // A press beside the menu closes it, and does nothing else.
    let outside = mouse_area(space().width(Length::Fill).height(Length::Fill))
        .on_press(Message::MenuClose)
        .on_right_press(Message::MenuClose)
        .on_middle_press(Message::MenuClose);

    stack![opaque(outside), pin(opaque(panel)).x(corner.x).y(corner.y)].into()
}

fn line<'a>(line: Line) -> Element<'a, Message> {
    let (label, shortcut, message) = match line {
        Line::Item {
            label,
            shortcut,
            message,
        } => (label, shortcut, message),
        Line::Separator => {
            let rule = container(space())
                .width(Length::Fill)
                .height(1)
                .style(|_| container::Style::default().background(ui::BORDER));
            return container(rule)
                .padding([(SEPARATOR_HEIGHT - 1.0) / 2.0, 6.0])
                .into();
        }
    };

    let content = row![
        container(text(label).size(13).wrapping(Wrapping::None))
            .width(Length::Fill)
            .clip(true),
        text(shortcut).size(12).color(ui::TEXT_DIM),
    ]
    .spacing(12)
    .height(Length::Fill)
    .align_y(Alignment::Center);

    button(content)
        .width(Length::Fill)
        .height(ITEM_HEIGHT)
        .padding([0, 10])
        .style(|_, status| {
            let background = match status {
                button::Status::Hovered | button::Status::Pressed => Some(ui::ACTIVE),
                _ => None,
            };
            let text_color = match status {
                button::Status::Disabled => ui::GRAY,
                _ => ui::TEXT,
            };

            button::Style {
                background: background.map(Background::Color),
                text_color,
                border: Border::default().rounded(4),
                ..button::Style::default()
            }
        })
        .on_press_maybe(message)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profiles(names: &[&str]) -> Vec<Profile> {
        names.iter().map(|name| Profile::wsl(name)).collect()
    }

    fn menu(target: Target) -> Menu {
        Menu {
            position: Point::new(100.0, 100.0),
            target,
        }
    }

    /// The items as text: the label, and "-" when the item cannot be used.
    fn labels(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .filter_map(|line| match line {
                Line::Item { label, message, .. } => {
                    let state = if message.is_some() { "" } else { " -" };
                    Some(format!("{label}{state}"))
                }
                Line::Separator => None,
            })
            .collect()
    }

    #[test]
    fn the_terminal_menu_has_the_clipboard_and_close() {
        let both = profiles(&["PowerShell", "Ubuntu"]);
        let with_selection = Target::Terminal {
            can_copy: true,
            has_children: false,
        };
        let without = Target::Terminal {
            can_copy: false,
            has_children: true,
        };

        assert_eq!(
            labels(&lines(&menu(with_selection), &both)),
            ["Copiar", "Colar", "Fechar aba"]
        );
        // Copy needs a selection. Close names the children it takes along.
        assert_eq!(
            labels(&lines(&menu(without), &both)),
            ["Copiar -", "Colar", "Fechar aba e filhas"]
        );
    }

    #[test]
    fn the_menu_of_a_tab_opens_tabs_and_children_and_closes_that_tab() {
        let target = Target::Tab {
            id: 7,
            active: false,
            has_children: false,
        };
        let lines = lines(&menu(target), &profiles(&["PowerShell", "Ubuntu"]));

        assert_eq!(
            labels(&lines),
            [
                "Nova aba PowerShell",
                "Nova aba Ubuntu",
                "Nova filha PowerShell",
                "Nova filha Ubuntu",
                "Fechar aba",
            ]
        );
        assert!(matches!(
            &lines[1],
            Line::Item {
                shortcut,
                message: Some(Message::New {
                    profile: Some(1),
                    child: false
                }),
                ..
            } if shortcut == "Ctrl+Shift+2"
        ));
        // The child goes below the tab of the menu, not below the tab on screen.
        assert!(matches!(
            &lines[4],
            Line::Item {
                message: Some(Message::NewChild {
                    parent: 7,
                    profile: 1
                }),
                ..
            }
        ));
        assert!(matches!(
            &lines[6],
            Line::Item {
                shortcut,
                message: Some(Message::Close(7)),
                ..
            } if shortcut.is_empty()
        ));
    }

    #[test]
    fn the_close_shortcut_shows_only_for_the_tab_on_screen() {
        let target = Target::Tab {
            id: 3,
            active: true,
            has_children: true,
        };
        let lines = lines(&menu(target), &profiles(&["sh"]));

        assert!(matches!(
            lines.last(),
            Some(Line::Item { label, shortcut, .. })
                if label == "Fechar aba e filhas" && shortcut == "Ctrl+Shift+W"
        ));
    }

    #[test]
    fn the_menu_of_the_tree_only_opens_tabs() {
        let lines = lines(&menu(Target::Tree), &profiles(&["PowerShell", "Ubuntu"]));

        assert_eq!(labels(&lines), ["Nova aba PowerShell", "Nova aba Ubuntu"]);
    }

    #[test]
    fn the_menu_opens_at_the_cursor_when_it_fits() {
        let window = Size::new(1280.0, 720.0);
        let menu = Size::new(300.0, 200.0);

        assert_eq!(
            place(Point::new(400.0, 300.0), menu, window),
            Point::new(400.0, 300.0)
        );
    }

    #[test]
    fn the_menu_stays_inside_the_window() {
        let window = Size::new(1280.0, 720.0);
        let menu = Size::new(300.0, 200.0);

        // Near the right and bottom borders.
        assert_eq!(
            place(Point::new(1270.0, 710.0), menu, window),
            Point::new(976.0, 516.0)
        );
        // A window smaller than the menu: the top left corner wins.
        assert_eq!(
            place(Point::new(50.0, 50.0), menu, Size::new(200.0, 100.0)),
            Point::new(MARGIN, MARGIN)
        );
    }
}
