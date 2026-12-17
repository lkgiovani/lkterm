# iced_term (lkterm fork)

Fork of [iced_term](https://github.com/Harzu/iced_term) 0.8.0 by Ilya Shvyryalkin, MIT license (see `LICENSE`).

## Changes from upstream

- **No deadlock on large output.** The PTY thread sends events while it holds the terminal lock.
  Upstream used a bounded channel there. A burst of output filled the channel, the PTY thread
  blocked with the lock, and the UI thread waited for the same lock. The channel is now unbounded
  and redraw requests are merged, so at most one waits in the queue.
- **Snapshot of the visible cells only.** Upstream cloned the whole grid, scrollback included,
  on every event.
- **Resize only on a real change.** Upstream sent the terminal size to the PTY on every event.
- **Ligatures.** Neighbor cells with the same style are drawn as one text run, so the font can
  shape them together. A word joiner (U+2060) between symbols keeps the shaper from splitting
  `->` or `!=` in two words.
- **Fractional cell width.** The cell width is the exact glyph advance, so a text run stays on
  the grid.
- **Copy uses the terminal selection.** It also works for a selection larger than the screen.
- The character under the block cursor is drawn in the background color.
- Wide characters are centered on their two cells.
- A link that fails to open no longer panics.
- **Output before exit is kept.** The PTY is drained when the program ends, so a command that
  prints and exits does not lose its last lines. On Windows the drain waits a moment first
  (`src/pty.rs`): the console host writes the output of a program after the program wrote it,
  and a program that ended at once often lost its last lines.
- **Arguments are escaped on Windows.** An argument with spaces arrives as one argument.
- **The view state belongs to one terminal.** A view that takes the place of the view of
  another terminal starts with a new state. Upstream kept the state of the other terminal:
  its size was the same, so the new terminal got no resize.
- **Text access.** `Terminal::text` returns the scrollback and the screen as a string.
- **Resize without a view.** `Terminal::resize` sets the size of a terminal that is not on
  screen.
- **Modifiers come from the key press.** Upstream used the modifiers stored in the view state
  for character keys. A new view started with none, so keys held across a tab switch were sent
  to the shell as plain text.
- **Alt sends ESC.** Alt+key without a binding sends ESC and the character, so a program sees
  Alt+V or Alt+B. Upstream sent the character alone. Ctrl+Alt (AltGr) gets no ESC.
- **Bracketed paste.** A paste goes between `ESC[200~` and `ESC[201~` when the program asked
  for it, with ESC removed from the text. In the other case each line break becomes Enter.
  Upstream wrote the clipboard text as it was.
- **Ctrl+Shift+key without a binding is not written to the PTY.** The application can use it.
- **`BindingAction::Reserved`.** A binding with this action takes a key from the terminal:
  nothing goes to the program, also not the text of a character key. `Ignore` means "no
  binding", so a character key with `Ignore` still types its text.
- **`Action::ResetTitle`.** The application learns when a program gives up its title.
- **`Event::ContextMenu`.** A press of the right mouse button on the terminal gives the
  application the terminal id and the point of the window. The application shows its menu.
- **`TerminalView::show_inert`.** A view that only draws. Keys and the mouse do nothing in it.
  Use it while a menu or a drag owns the input.
- **The wheel goes to a program that asked for the mouse.** The program gets one press of a
  wheel button for each line. Upstream gave it arrow keys in the alternate screen, as to a
  program without the mouse: a program that moves its own text with the wheel, such as Claude
  Code, got "up" and "down" in the place where the user types. With Shift, the wheel moves the
  lines of the terminal itself, when the screen has such lines.
- **`Terminal::selection` and `Terminal::paste`.** The application can copy the selected text
  and paste a text without a key binding, for example from a menu.
