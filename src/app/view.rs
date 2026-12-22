//! What the window shows, from the state of the application.

use iced::widget::{container, mouse_area, pane_grid, space, stack};
use iced::{Background, Border, Color, Element, Size, padding};
use iced_term::TerminalView;

use crate::app::{App, Landing, Message};
use crate::data::tabs::split::Group;
use crate::data::tabs::tree::NodeId;
use crate::theme::ui;
use crate::view::menu::{self, Menu, Target};
use crate::view::sidebar::{self, DropMark, Entry};
use crate::view::welcome;
use crate::view::{self};
use crate::widget::drag_area::Zone;
use crate::widget::drop_layer::drop_layer;

/// Space between two panes of a split. The user drags it to resize them.
pub(super) const PANE_GAP: f32 = 5.0;

/// A pane is not made smaller than this.
pub(super) const PANE_MIN: f32 = 80.0;

impl App {
    pub fn view(&self) -> Element<'_, Message> {
        let menu_tab = match self.menu {
            Some(Menu {
                target: Target::Tab { id, .. },
                ..
            }) => Some(id),
            _ => None,
        };
        let on_screen = self
            .active
            .map(|id| self.splits.shown_with(id))
            .unwrap_or_default();
        let dragged = self.drag.as_ref().map(|drag| drag.tab);
        let landing = self.landing();
        let order = self.tree.flatten();
        let last = order.last().map(|&(id, _)| id);
        let entries = order
            .into_iter()
            .filter_map(|(id, depth)| {
                let tab = self.tabs.get(&id)?;
                let active = self.active == Some(id);
                let rename = self.rename.as_ref().filter(|rename| rename.id == id);
                let mut beside = self.splits.shown_with(id);
                beside.retain(|&other| other != id);
                let drop = match landing {
                    Some(Landing::Line(over, zone)) if over == id => Some(DropMark {
                        zone,
                        // Right below a tab with children is the place of
                        // its first child.
                        depth: depth
                            + usize::from(zone == Zone::Below && self.tree.has_children(id)),
                    }),
                    // The end of the top level is below the last line.
                    Some(Landing::End) if last == Some(id) => Some(DropMark {
                        zone: Zone::Below,
                        depth: 0,
                    }),
                    _ => None,
                };

                Some(Entry {
                    id,
                    depth,
                    title: tab.title().to_string(),
                    marker: tab.marker(),
                    active,
                    shown: !active && on_screen.contains(&id),
                    beside,
                    targeted: menu_tab == Some(id),
                    rename: rename.map(|rename| rename.title.clone()),
                    moving: self.moving == Some(id) || dragged == Some(id),
                    drop,
                })
            })
            .collect();

        // The edge of the tree, the menu, the field for a title, the move
        // of a tab and a drag own the mouse and the keys while they are in
        // use.
        let modal = self.rename.is_some() || self.moving.is_some() || self.naming.is_some();
        let inert = self.palette.is_some()
            || self.sidebar_drag.is_some()
            || self.menu.is_some()
            || modal
            || self.drag.is_some();
        let shown = if self.settings.open {
            None
        } else {
            self.active.filter(|id| self.tabs.contains_key(id))
        };
        let terminal: Element<'_, Message> = match shown {
            // The view of a terminal keeps its own state apart from the
            // state of another terminal, so no key is needed here.
            Some(id) => match self.splits.group_of(id) {
                Some(group) => self.panes(group, id, inert),
                None => self.terminal(id, inert),
            },
            None if self.settings.open => view::settings::view(
                &self.settings,
                &self.profiles,
                self.default_profile(),
                &self.prefs,
                &self.workspace_names,
                self.workspace
                    .as_ref()
                    .map(|workspace| workspace.name.as_str()),
            )
            .map(Message::Settings),
            None => welcome::view(&self.profiles),
        };
        // A press beside the tree ends the rename or the move. The area is
        // always there: a new widget around the terminals would give them a
        // new state. The area also compares the kind of widget inside it,
        // so a split never gets the state of a terminal.
        let mut terminal = mouse_area(terminal);
        if modal {
            terminal = terminal.on_press(Message::Cancel);
        }

        // The tree is a layer over the terminal, not a column beside it.
        // A drag of its edge then moves only the tree. The terminal gets its
        // new width one time, when the user lets go. A new width for each
        // step of the mouse draws the full terminal each time: that is slow.
        let width = self.prefs.sidebar_width;
        let terminal = container(terminal).padding(padding::left(width + sidebar::EDGE));
        let sidebar = sidebar::view(
            entries,
            self.sidebar_drag.unwrap_or(width),
            self.sidebar_drag.is_some(),
            self.settings.open,
            self.moving,
            dragged,
            sidebar::Header {
                workspace: self
                    .workspace
                    .as_ref()
                    .map(|workspace| workspace.name.clone()),
                naming: self
                    .naming
                    .as_ref()
                    .map(|naming| (naming.text.clone(), naming.error)),
            },
        );

        let mut layers = stack![terminal, sidebar];
        // While a tab is dragged, each tab on screen is a place for it.
        // The layer comes after the tree: the tree keeps its state.
        if let (Some(drag), Some(shown)) = (&self.drag, shown) {
            let places = container(self.drop_places(drag.tab, shown, landing))
                .padding(padding::left(width + sidebar::EDGE));
            layers = layers.push(places);
        }
        if let Some(menu) = &self.menu {
            let workspaces = menu::Workspaces {
                current: self
                    .workspace
                    .as_ref()
                    .map(|workspace| workspace.name.clone()),
                names: self.workspace_names.clone(),
                account: self
                    .workspace
                    .as_ref()
                    .and_then(|workspace| workspace.account.clone()),
                accounts: self.accounts.keys().cloned().collect(),
            };
            layers = layers.push(menu::view(menu, &self.profiles, workspaces));
        }
        if let Some(palette) = &self.palette {
            layers = layers.push(view::palette::view(palette));
        }

        layers.into()
    }

    /// The terminal of one tab, with the field of the search when it is
    /// open for this tab.
    pub(in crate::app) fn terminal(&self, id: NodeId, inert: bool) -> Element<'_, Message> {
        let terminal = self.bare_terminal(id, inert);
        match &self.search {
            Some(search) if search.tab == id => stack![terminal, view::search::view(search)].into(),
            _ => terminal,
        }
    }

    /// A sleeping tab shows its last text, and a note with a button that
    /// wakes it up.
    pub(in crate::app) fn bare_terminal(&self, id: NodeId, inert: bool) -> Element<'_, Message> {
        match self.tabs.get(&id) {
            Some(tab) if tab.is_asleep() => stack![
                TerminalView::show_inert(&tab.term).map(Message::Terminal),
                view::asleep::note(id),
            ]
            .into(),
            Some(tab) if inert => TerminalView::show_inert(&tab.term).map(Message::Terminal),
            Some(tab) => TerminalView::show(&tab.term).map(Message::Terminal),
            None => space().into(),
        }
    }

    /// The tabs of a split, each one in its pane. The pane of the tab that
    /// has the keys has a line around it.
    pub(in crate::app) fn panes<'a>(
        &'a self,
        group: &'a Group,
        active: NodeId,
        inert: bool,
    ) -> Element<'a, Message> {
        let line = |color| pane_grid::Line { color, width: 2.0 };

        pane_grid(&group.panes, move |_, &id, _| {
            let color = if id == active { ui::PURPLE } else { ui::BORDER };
            let frame = container(self.terminal(id, inert))
                .padding(1)
                .style(move |_| {
                    container::Style::default().border(Border::default().color(color).width(1))
                });

            pane_grid::Content::new(frame)
        })
        .spacing(PANE_GAP)
        .min_size(PANE_MIN)
        .on_click(Message::PaneClicked)
        .on_resize(PANE_GAP, Message::PaneResized)
        .style(move |_| pane_grid::Style {
            // The panes are not dragged to another place.
            hovered_region: pane_grid::Highlight {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
            },
            picked_split: line(ui::ACCENT),
            hovered_split: line(ui::PURPLE),
        })
        .into()
    }

    /// The places on screen for the tab `dragged`: each tab on screen but
    /// the dragged one. `shown` is the selected tab.
    pub(in crate::app) fn drop_places(
        &self,
        dragged: NodeId,
        shown: NodeId,
        landing: Option<Landing>,
    ) -> Element<'_, Message> {
        let group = self.splits.group_of(shown);
        let places = move |size: Size| {
            let mut places = match group {
                Some(group) => group.places(PANE_GAP, PANE_MIN, size),
                None => vec![(shown, iced::Rectangle::with_size(size))],
            };
            // A tab does not go beside itself.
            places.retain(|&(tab, _)| tab != dragged);

            places
        };

        let layer = drop_layer(places, Message::DragOverScreen);
        match landing {
            Some(Landing::Screen(beside, edge)) => layer.mark(beside, edge, ui::ACCENT).into(),
            _ => layer.into(),
        }
    }
}
