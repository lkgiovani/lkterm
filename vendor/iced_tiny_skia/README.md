# iced_tiny_skia (copy for lkterm)

This is `iced_tiny_skia` 0.14.1, the software renderer of [iced](https://github.com/iced-rs/iced),
with one fix. The root `Cargo.toml` uses it in place of the released crate (`[patch.crates-io]`).

License: MIT, the same as iced. See `LICENSE`.

## The fix

**Text in a canvas was slow.** The renderer draws each text of a canvas through a clip mask. The
mask has the size of the window. The renderer built the mask again for each text, and all texts
of one layer need the same mask.

The terminal draws each word as one text. A full screen has about 400 of them. Measured with a
1280x720 window and a full screen: 33 ms of each frame went to the mask, and 3 ms to the text.

Now the renderer builds the mask again only when a text needs other bounds than the text before
it. The same frame takes 3 ms.

- `src/engine.rs`: `Engine::text_mask_bounds`, `Engine::forget_text_mask`, `adjust_text_mask`.
- `src/lib.rs`: one call to `forget_text_mask` before the texts of each layer.

All changes have a comment that starts with `lkterm:`.

## Update

To move to a new version of iced: copy `src/` and `Cargo.toml` of the new `iced_tiny_skia` from
`~/.cargo/registry/src/`, then look for `adjust_clip_mask` in `src/engine.rs`. If `draw_text`
still calls it for each text, apply the fix again. If not, delete this directory and the
`[patch.crates-io]` entry.
