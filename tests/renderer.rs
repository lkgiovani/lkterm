//! The renderer of the window, `vendor/iced_tiny_skia`.
//!
//! When a part of the window changes, the renderer draws only that part
//! again. After such a pass, the window must look the same as after a pass
//! for all of it.

use iced::advanced::renderer::{Quad, Renderer as _};
use iced::{Border, Color, Font, Pixels, Rectangle, Shadow, Size, Vector};
use iced_tiny_skia::Renderer;
use iced_tiny_skia::graphics::Viewport;

/// The side of the window, in points.
const SIDE: f32 = 200.0;
const BACKGROUND: Color = Color::from_rgb(0.08, 0.05, 0.12);
/// The renderer rounds a color in another way when it draws a part of the
/// window: one step of 255 at the round corners. That is no change.
const ROUNDING: u8 = 1;

/// A panel with a shadow, as the menus have, and one line in it.
const PANEL: Rectangle = Rectangle {
    x: 50.0,
    y: 50.0,
    width: 100.0,
    height: 100.0,
};
const LINE: Rectangle = Rectangle {
    x: 56.0,
    y: 60.0,
    width: 88.0,
    height: 20.0,
};

struct Window {
    renderer: Renderer,
    viewport: Viewport,
    pixels: tiny_skia::Pixmap,
    mask: tiny_skia::Mask,
}

impl Window {
    fn new(scale: f32) -> Self {
        let side = (SIDE * scale).ceil() as u32;
        let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.0));
        renderer.reset(Rectangle::with_size(Size::new(SIDE, SIDE)));
        renderer.fill_quad(
            Quad {
                bounds: PANEL,
                border: Border::default().rounded(6),
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.5),
                    offset: Vector::new(0.0, 4.0),
                    blur_radius: 12.0,
                },
                ..Quad::default()
            },
            Color::from_rgb(0.12, 0.08, 0.18),
        );
        renderer.fill_quad(
            Quad {
                bounds: LINE,
                ..Quad::default()
            },
            Color::from_rgb(0.28, 0.16, 0.42),
        );

        Self {
            renderer,
            viewport: Viewport::with_physical_size(Size::new(side, side), scale),
            pixels: tiny_skia::Pixmap::new(side, side).expect("a picture"),
            mask: tiny_skia::Mask::new(side, side).expect("a mask"),
        }
    }

    /// Draws `part` of the window again. Returns all pixels of the window.
    fn draw(&mut self, part: Rectangle) -> Vec<u8> {
        self.renderer.draw(
            &mut self.pixels.as_mut(),
            &mut self.mask,
            &self.viewport,
            &[part],
            BACKGROUND,
        );

        self.pixels.data().to_vec()
    }
}

/// Draws all of the window, then each of `parts` again, some times. The
/// window must not change.
fn stays_the_same(scale: f32, parts: &[Rectangle]) {
    let mut window = Window::new(scale);
    let full = window.draw(Rectangle::with_size(Size::new(SIDE, SIDE)));

    for &part in parts {
        for pass in 1..=3 {
            let again = window.draw(part);
            let changed = full
                .iter()
                .zip(&again)
                .filter(|&(&before, &after)| before.abs_diff(after) > ROUNDING)
                .count();

            assert_eq!(
                changed, 0,
                "pass {pass} for {part:?} at scale {scale} changed {changed} values"
            );
        }
    }
}

/// The parts of the window that change when the user works with a menu.
fn parts() -> Vec<Rectangle> {
    vec![
        // One line of the panel: the mouse came over it.
        LINE.expand(1.0),
        // Below the panel, where only its shadow is.
        Rectangle {
            x: 40.0,
            y: 152.0,
            width: 120.0,
            height: 10.0,
        },
        // A corner of the panel, with a part of the shadow.
        Rectangle {
            x: 30.0,
            y: 30.0,
            width: 40.0,
            height: 40.0,
        },
        // Sizes that are not whole numbers.
        Rectangle {
            x: 61.3,
            y: 97.7,
            width: 33.4,
            height: 71.9,
        },
    ]
}

#[test]
fn a_shadow_does_not_get_darker_when_a_part_of_the_window_is_drawn_again() {
    stays_the_same(1.0, &parts());
}

#[test]
fn a_part_of_the_window_is_drawn_the_same_with_a_scale() {
    stays_the_same(1.25, &parts());
    stays_the_same(1.5, &parts());
    stays_the_same(2.0, &parts());
}
