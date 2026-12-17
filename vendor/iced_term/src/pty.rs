//! A PTY that gives the last output of a program before it says that the
//! program ended.

use std::io;
use std::sync::Arc;

use alacritty_terminal::event::{OnResize, WindowSize};
use alacritty_terminal::tty::{ChildEvent, EventedPty, EventedReadWrite};
use polling::{Event, PollMode, Poller};

/// The console host of Windows writes the output of a program a moment after
/// the program writes it. The event loop reads the PTY one last time when the
/// program ends, and then it stops. Without this pause, the last lines of a
/// program that ends at once are often lost.
#[cfg(windows)]
const EXIT_PAUSE: std::time::Duration = std::time::Duration::from_millis(120);

pub struct Drained<P>(pub P);

impl<P: EventedReadWrite> EventedReadWrite for Drained<P> {
    type Reader = P::Reader;
    type Writer = P::Writer;

    unsafe fn register(
        &mut self,
        poller: &Arc<Poller>,
        event: Event,
        mode: PollMode,
    ) -> io::Result<()> {
        // SAFETY: the caller keeps the rule of `EventedReadWrite::register`
        // for this PTY, and this PTY owns the inner one.
        unsafe { self.0.register(poller, event, mode) }
    }

    fn reregister(
        &mut self,
        poller: &Arc<Poller>,
        event: Event,
        mode: PollMode,
    ) -> io::Result<()> {
        self.0.reregister(poller, event, mode)
    }

    fn deregister(&mut self, poller: &Arc<Poller>) -> io::Result<()> {
        self.0.deregister(poller)
    }

    fn reader(&mut self) -> &mut Self::Reader {
        self.0.reader()
    }

    fn writer(&mut self) -> &mut Self::Writer {
        self.0.writer()
    }
}

impl<P: EventedPty> EventedPty for Drained<P> {
    fn next_child_event(&mut self) -> Option<ChildEvent> {
        let event = self.0.next_child_event();

        // This runs on the thread of the PTY, so the window does not wait.
        #[cfg(windows)]
        if matches!(event, Some(ChildEvent::Exited(_))) {
            std::thread::sleep(EXIT_PAUSE);
        }

        event
    }
}

impl<P: OnResize> OnResize for Drained<P> {
    fn on_resize(&mut self, window_size: WindowSize) {
        self.0.on_resize(window_size);
    }
}
