//! A PTY that gives the last output of a program before it says that the
//! program ended. It also follows the directory that the shell reports.

use std::io::{self, Read};
use std::sync::{Arc, Mutex};

use crate::cwd::Scanner;

use alacritty_terminal::event::{OnResize, WindowSize};
use alacritty_terminal::tty::{ChildEvent, EventedPty, EventedReadWrite};
use polling::{Event, PollMode, Poller};

/// The console host of Windows writes the output of a program a moment after
/// the program writes it. The event loop reads the PTY one last time when the
/// program ends, and then it stops. Without this pause, the last lines of a
/// program that ends at once are often lost.
#[cfg(windows)]
const EXIT_PAUSE: std::time::Duration = std::time::Duration::from_millis(120);

pub struct Drained<P> {
    pty: P,
    scanner: Scanner,
    /// The last directory that the shell reported with OSC 7.
    cwd: Arc<Mutex<Option<String>>>,
}

impl<P> Drained<P> {
    pub fn new(pty: P, cwd: Arc<Mutex<Option<String>>>) -> Self {
        Self {
            pty,
            scanner: Scanner::default(),
            cwd,
        }
    }
}

/// The PTY is its own reader: it looks at each byte on its way to the
/// terminal.
impl<P: EventedReadWrite> Read for Drained<P> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let count = self.pty.reader().read(buf)?;
        if let Some(cwd) = self.scanner.feed(&buf[..count]) {
            if let Ok(mut shared) = self.cwd.lock() {
                *shared = Some(cwd);
            }
        }

        Ok(count)
    }
}

impl<P: EventedReadWrite> EventedReadWrite for Drained<P> {
    type Reader = Self;
    type Writer = P::Writer;

    unsafe fn register(
        &mut self,
        poller: &Arc<Poller>,
        event: Event,
        mode: PollMode,
    ) -> io::Result<()> {
        // SAFETY: the caller keeps the rule of `EventedReadWrite::register`
        // for this PTY, and this PTY owns the inner one.
        unsafe { self.pty.register(poller, event, mode) }
    }

    fn reregister(
        &mut self,
        poller: &Arc<Poller>,
        event: Event,
        mode: PollMode,
    ) -> io::Result<()> {
        self.pty.reregister(poller, event, mode)
    }

    fn deregister(&mut self, poller: &Arc<Poller>) -> io::Result<()> {
        self.pty.deregister(poller)
    }

    fn reader(&mut self) -> &mut Self::Reader {
        self
    }

    fn writer(&mut self) -> &mut Self::Writer {
        self.pty.writer()
    }
}

impl<P: EventedPty> EventedPty for Drained<P> {
    fn next_child_event(&mut self) -> Option<ChildEvent> {
        let event = self.pty.next_child_event();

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
        self.pty.on_resize(window_size);
    }
}
