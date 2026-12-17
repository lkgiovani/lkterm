//! An area of a list that the user drags to another place of the list.
//!
//! The area tells when the user starts to drag it, which part of it is
//! under the mouse while something is dragged, and when the user lets go.
//! It also draws a mark for the place where the dragged area would go.
//!
//! The area does not move anything. The application keeps what is dragged
//! and decides what a drop does.

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget, mouse, overlay};
use iced::{
    Background, Border, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme,
    Vector,
};

/// The mouse moves this far with the button down before a drag starts. A
/// press with a smaller move is a click.
const START: f32 = 6.0;
/// This part of the height, at the top and at the bottom, is the edge of
/// an area. The rest is its middle.
const EDGE: f32 = 0.3;
/// Thickness of the line that marks an edge.
const MARK: f32 = 2.0;

/// The part of an area that is under the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// The top edge.
    Above,
    /// The middle.
    Inside,
    /// The bottom edge.
    Below,
}

impl Zone {
    /// `part` goes from 0 at the top of an area to 1 at its bottom.
    fn at(part: f32) -> Self {
        if part < EDGE {
            Self::Above
        } else if part > 1.0 - EDGE {
            Self::Below
        } else {
            Self::Inside
        }
    }
}

/// Wraps `content`. Without the methods below, it does nothing.
pub fn drag_area<'a, Message>(content: impl Into<Element<'a, Message>>) -> DragArea<'a, Message> {
    DragArea {
        content: content.into(),
        on_grab: None,
        on_over: None,
        on_drop: None,
        mark: None,
    }
}

pub struct DragArea<'a, Message> {
    content: Element<'a, Message>,
    on_grab: Option<Message>,
    on_over: Option<Box<dyn Fn(Option<Zone>) -> Message + 'a>>,
    on_drop: Option<Message>,
    mark: Option<Mark>,
}

/// The mark of a place: a line at an edge, or a frame around the area.
struct Mark {
    zone: Zone,
    /// A line starts this far from the left side of the area.
    inset: f32,
    color: Color,
}

impl<'a, Message> DragArea<'a, Message> {
    /// The user pressed the left button on the area and moved the mouse
    /// away with the button down.
    pub fn on_grab(mut self, message: Message) -> Self {
        self.on_grab = Some(message);
        self
    }

    /// Tells which part of the area is under the mouse, each time the part
    /// changes. `None`: the mouse left the area. Set it only while
    /// something is dragged: each area then follows the mouse.
    pub fn on_over(mut self, message: impl Fn(Option<Zone>) -> Message + 'a) -> Self {
        self.on_over = Some(Box::new(message));
        self
    }

    /// The user let go of the left button, at any place of the window. Set
    /// it on the area that is dragged.
    pub fn on_drop(mut self, message: Message) -> Self {
        self.on_drop = Some(message);
        self
    }

    /// Draws the mark of a place over the area.
    pub fn mark(mut self, zone: Zone, inset: f32, color: Color) -> Self {
        self.mark = Some(Mark { zone, inset, color });
        self
    }
}

#[derive(Default)]
struct State {
    /// The last place of the mouse in the window. The cursor that a
    /// scrollable gives to its content is not there when the mouse is
    /// outside of the scrollable, so the area keeps the place itself.
    mouse: Option<Point>,
    /// The left button went down on the area and is still down.
    held: bool,
    /// Where the mouse was when the button went down.
    origin: Option<Point>,
    /// The part under the mouse that the application knows of.
    over: Option<Zone>,
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for DragArea<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );

        let Some(mark) = &self.mark else {
            return;
        };
        let bounds = layout.bounds();
        let line = |y| Rectangle {
            x: bounds.x + mark.inset,
            y,
            width: (bounds.width - mark.inset).max(0.0),
            height: MARK,
        };
        let (bounds, border, background) = match mark.zone {
            Zone::Above => (line(bounds.y), Border::default(), mark.color),
            Zone::Below => (
                line(bounds.y + bounds.height - MARK),
                Border::default(),
                mark.color,
            ),
            Zone::Inside => (
                bounds,
                Border::default().color(mark.color).width(1),
                Color::TRANSPARENT,
            ),
        };
        renderer.fill_quad(
            Quad {
                bounds,
                border,
                ..Quad::default()
            },
            Background::Color(background),
        );
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        // The content can be a button, which takes the press. The area
        // looks at the events all the same: it takes none of them.
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        let over = |state: &mut State, shell: &mut Shell<'_, Message>| {
            let Some(on_over) = &self.on_over else {
                state.over = None;
                return;
            };
            let zone = cursor
                .position_over(bounds)
                .map(|position| Zone::at((position.y - bounds.y) / bounds.height));
            if zone != state.over {
                state.over = zone;
                shell.publish(on_over(zone));
            }
        };

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.held = cursor.is_over(bounds);
                state.origin = state.mouse;
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.held = false;
                if let Some(on_drop) = &self.on_drop {
                    shell.publish(on_drop.clone());
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                state.mouse = Some(*position);
                if state.held
                    && let Some(on_grab) = &self.on_grab
                    && state.origin.get_or_insert(*position).distance(*position) > START
                {
                    state.held = false;
                    shell.publish(on_grab.clone());
                }
                over(state, shell);
            }
            Event::Mouse(mouse::Event::CursorLeft) => over(state, shell),
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        // While something is dragged, the mouse holds it.
        if self.on_over.is_some() && cursor.is_over(layout.bounds()) {
            return mouse::Interaction::Grabbing;
        }

        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: Clone + 'a> From<DragArea<'a, Message>> for Element<'a, Message> {
    fn from(area: DragArea<'a, Message>) -> Self {
        Element::new(area)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edges_of_an_area_are_its_top_and_bottom_parts() {
        assert_eq!(Zone::at(0.0), Zone::Above);
        assert_eq!(Zone::at(0.29), Zone::Above);
        assert_eq!(Zone::at(0.3), Zone::Inside);
        assert_eq!(Zone::at(0.5), Zone::Inside);
        assert_eq!(Zone::at(0.7), Zone::Inside);
        assert_eq!(Zone::at(0.71), Zone::Below);
        assert_eq!(Zone::at(1.0), Zone::Below);
    }
}
