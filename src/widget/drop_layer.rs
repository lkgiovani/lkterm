//! A layer for the time that the user drags something over a part of the
//! window.
//!
//! The layer has places: rectangles, each one with a key. It tells which
//! place is under the mouse, and which side of that place is the nearest.
//! It draws a mark on the half of a place at one side: the dragged thing
//! goes there when the user lets go.
//!
//! The layer takes no event and moves nothing. The application decides
//! what a drop does.

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget, mouse};
use iced::{
    Background, Border, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme,
    Vector,
};

/// How much of the color of a mark its inside has.
const FILL: f32 = 0.22;
/// Thickness of the line around a mark.
const LINE: f32 = 1.0;

/// A side of a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    /// The side of `place` that is the nearest to `point`. The two
    /// diagonals of a place divide it in four parts, one for each side.
    fn nearest(place: Rectangle, point: Point) -> Self {
        // From 0 at the left or at the top, to 1 at the other side.
        let across = (point.x - place.x) / place.width.max(1.0);
        let down = (point.y - place.y) / place.height.max(1.0);

        [
            (across, Self::Left),
            (1.0 - across, Self::Right),
            (down, Self::Top),
            (1.0 - down, Self::Bottom),
        ]
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(Self::Left, |(_, edge)| edge)
    }

    /// The half of `place` at this side.
    fn half(self, place: Rectangle) -> Rectangle {
        let (width, height) = (place.width / 2.0, place.height / 2.0);

        match self {
            Self::Left => Rectangle { width, ..place },
            Self::Right => Rectangle {
                x: place.x + width,
                width,
                ..place
            },
            Self::Top => Rectangle { height, ..place },
            Self::Bottom => Rectangle {
                y: place.y + height,
                height,
                ..place
            },
        }
    }
}

/// A place, by its key, and one side of it.
type Target<Key> = (Key, Edge);

/// A layer with the places that `places` gives for the size of the layer.
/// A place starts at the top left corner of the layer.
///
/// `on_over` tells the place under the mouse and its nearest side, each
/// time one of the two changes. `None`: the mouse is on no place.
pub fn drop_layer<'a, Key, Message>(
    places: impl Fn(Size) -> Vec<(Key, Rectangle)> + 'a,
    on_over: impl Fn(Option<Target<Key>>) -> Message + 'a,
) -> DropLayer<'a, Key, Message> {
    DropLayer {
        places: Box::new(places),
        on_over: Box::new(on_over),
        mark: None,
    }
}

pub struct DropLayer<'a, Key, Message> {
    places: Box<dyn Fn(Size) -> Vec<(Key, Rectangle)> + 'a>,
    on_over: Box<dyn Fn(Option<Target<Key>>) -> Message + 'a>,
    mark: Option<(Target<Key>, Color)>,
}

impl<Key: Copy + PartialEq, Message> DropLayer<'_, Key, Message> {
    /// Draws a mark on the half of the place with this key at `edge`.
    pub fn mark(mut self, place: Key, edge: Edge, color: Color) -> Self {
        self.mark = Some(((place, edge), color));
        self
    }

    /// The place under the mouse, and its nearest side.
    fn target(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Target<Key>> {
        let point = cursor.position_in(bounds)?;

        (self.places)(bounds.size())
            .into_iter()
            .find(|(_, place)| place.contains(point))
            .map(|(key, place)| (key, Edge::nearest(place, point)))
    }
}

/// The target that the application knows of.
struct State<Key> {
    over: Option<Target<Key>>,
}

impl<Key, Message> Widget<Message, Theme, Renderer> for DropLayer<'_, Key, Message>
where
    Key: Copy + PartialEq + 'static,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<Key>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::<Key> { over: None })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let Some(((key, edge), color)) = self.mark else {
            return;
        };
        let bounds = layout.bounds();
        let Some((_, place)) = (self.places)(bounds.size())
            .into_iter()
            .find(|(other, _)| *other == key)
        else {
            return;
        };

        renderer.fill_quad(
            Quad {
                bounds: edge.half(place) + Vector::new(bounds.x, bounds.y),
                border: Border::default().color(color).width(LINE),
                ..Quad::default()
            },
            Background::Color(color.scale_alpha(FILL)),
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if !matches!(
            event,
            Event::Mouse(
                mouse::Event::CursorMoved { .. }
                    | mouse::Event::CursorEntered
                    | mouse::Event::CursorLeft
            )
        ) {
            return;
        }

        let state = tree.state.downcast_mut::<State<Key>>();
        let over = self.target(layout.bounds(), cursor);
        if over != state.over {
            state.over = over;
            shell.publish((self.on_over)(over));
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        // Over a place, the mouse holds what is dragged.
        if self.target(layout.bounds(), cursor).is_some() {
            mouse::Interaction::Grabbing
        } else {
            mouse::Interaction::None
        }
    }
}

impl<'a, Key, Message> From<DropLayer<'a, Key, Message>> for Element<'a, Message>
where
    Key: Copy + PartialEq + 'static,
    Message: 'a,
{
    fn from(layer: DropLayer<'a, Key, Message>) -> Self {
        Element::new(layer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACE: Rectangle = Rectangle {
        x: 100.0,
        y: 50.0,
        width: 400.0,
        height: 200.0,
    };

    #[test]
    fn the_nearest_side_is_the_one_of_the_part_between_the_diagonals() {
        let at = |across: f32, down: f32| {
            Edge::nearest(
                PLACE,
                Point::new(
                    PLACE.x + PLACE.width * across,
                    PLACE.y + PLACE.height * down,
                ),
            )
        };

        assert_eq!(at(0.1, 0.5), Edge::Left);
        assert_eq!(at(0.9, 0.5), Edge::Right);
        assert_eq!(at(0.5, 0.1), Edge::Top);
        assert_eq!(at(0.5, 0.9), Edge::Bottom);
        // Near a corner, the side with the smaller part of the way wins.
        assert_eq!(at(0.1, 0.2), Edge::Left);
        assert_eq!(at(0.2, 0.1), Edge::Top);
        assert_eq!(at(0.9, 0.7), Edge::Right);
        assert_eq!(at(0.7, 0.9), Edge::Bottom);
    }

    #[test]
    fn the_mark_is_on_the_half_at_that_side() {
        let half = |edge: Edge| {
            let half = edge.half(PLACE);
            (half.x, half.y, half.width, half.height)
        };

        assert_eq!(half(Edge::Left), (100.0, 50.0, 200.0, 200.0));
        assert_eq!(half(Edge::Right), (300.0, 50.0, 200.0, 200.0));
        assert_eq!(half(Edge::Top), (100.0, 50.0, 400.0, 100.0));
        assert_eq!(half(Edge::Bottom), (100.0, 150.0, 400.0, 100.0));
    }
}
