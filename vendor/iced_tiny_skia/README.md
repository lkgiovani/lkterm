# iced_tiny_skia (copy for lkterm)

This is `iced_tiny_skia` 0.14.1, the software renderer of [iced](https://github.com/iced-rs/iced),
with two fixes and a few smaller functions. The root `Cargo.toml` uses it in place of the released crate (`[patch.crates-io]`).

License: MIT, the same as iced. See `LICENSE`.

## The fixes

### Text in a canvas was slow

The renderer draws each text of a canvas through a clip mask. The
mask has the size of the window. The renderer built the mask again for each text, and all texts
of one layer need the same mask.

The terminal draws each word as one text. A full screen has about 400 of them. Measured with a
1280x720 window and a full screen: 33 ms of each frame went to the mask, and 3 ms to the text.

Now the renderer builds the mask again only when a text needs other bounds than the text before
it. The same frame takes 3 ms.

- `src/engine.rs`: `Engine::text_mask_bounds`, `Engine::forget_text_mask`, `adjust_text_mask`.
- `src/lib.rs`: one call to `forget_text_mask` before the texts of each layer.

### A shadow became darker with each pass

When a part of the window changes, the renderer draws only that part again: it clears the part,
then draws each quad through a mask for the part. It drew the shadow of a quad without the mask.
So each pass put the full shadow on the window again, also on the pixels that the pass did not
clear. Below the quad itself a shadow has half of its color.

A menu has a shadow. Each move of the mouse to another line of the menu was one pass: the other
lines became darker, until they were black.

Now the renderer draws only the part of the shadow that is in the part of the window, through the
mask. It draws that part also when the quad itself is outside. The damage of a quad that changes
includes its shadow.

- `src/engine.rs`: `Engine::draw_quad`.
- `src/layer.rs`: `Layer::damage`.
- Test: `tests/renderer.rs` of lkterm.

### Smaller functions

SonarCloud asked for shorter functions and for fewer parameters. These changes do not change what
the renderer draws. Do not apply them again to a new version unless you want to.

- `src/lib.rs`: `draw_layer`, a part of `Renderer::draw`.
- `src/text.rs`: `Cached` and `Target` hold values that were parameters.
- `src/raster.rs`, `src/vector.rs`: `draw` takes the image, not each of its fields.

All changes have a comment that starts with `lkterm:`.

## Update

To move to a new version of iced: copy `src/` and `Cargo.toml` of the new `iced_tiny_skia` from
`~/.cargo/registry/src/`, then:

1. Look for `adjust_clip_mask` in `src/engine.rs`. If `draw_text` still calls it for each text,
   apply the first fix again.
2. Run `cargo test --test renderer`. If it fails, apply the second fix again.

If the new version needs none of the two, delete this directory and the `[patch.crates-io]` entry.
