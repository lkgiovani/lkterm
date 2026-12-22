use crate::actions::Action;
use crate::backend;
use crate::bindings::{Binding, BindingAction, BindingsLayout, InputKind};
use crate::font::TermFont;
use crate::search::{Found, Step};
use crate::settings::{FontSettings, Settings, ThemeSettings};
use crate::theme::{ColorPalette, Theme};
use crate::AlacrittyEvent;
use iced::futures::stream::BoxStream;
use iced::futures::{SinkExt, StreamExt};
use iced::widget::canvas::Cache;
use iced::Subscription;
use std::hash::{Hash, Hasher};
use std::io::Result;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc::{self, UnboundedReceiver};
use tokio::sync::Mutex;

use alacritty_terminal::term::TermMode;

#[derive(Debug, Clone)]
pub enum Event {
    BackendCall(u64, backend::Command),
    /// The user pressed the right mouse button on the terminal with this
    /// id, at this point of the window. The application decides what to do.
    ContextMenu(u64, iced::Point),
}

#[derive(Debug, Clone)]
pub enum Command {
    ChangeTheme(Box<ColorPalette>),
    ChangeFont(FontSettings),
    AddBindings(Vec<(Binding<InputKind>, BindingAction)>),
    ProxyToBackend(backend::Command),
}

/// Each new terminal gets the next number. A new terminal with the id of
/// an old one then gets its own events.
static GENERATIONS: AtomicU64 = AtomicU64::new(0);

pub struct Terminal {
    pub id: u64,
    generation: u64,
    widget_id: iced::widget::Id,
    pub(crate) font: TermFont,
    pub(crate) theme: Theme,
    pub(crate) cache: Cache,
    pub(crate) bindings: BindingsLayout,
    pub(crate) backend: backend::Backend,
    backend_event_rx: Arc<Mutex<UnboundedReceiver<AlacrittyEvent>>>,
}

impl Terminal {
    pub fn new(id: u64, settings: Settings) -> Result<Self> {
        // Unbounded: the PTY thread must never wait for the UI thread.
        // Redraw requests are merged, so the queue stays short.
        let (backend_event_tx, backend_event_rx) = mpsc::unbounded_channel();
        let backend =
            backend::Backend::new(id, backend_event_tx, settings.backend)?;

        Ok(Self::with_backend(
            id,
            settings.font,
            settings.theme,
            backend,
            backend_event_rx,
        ))
    }

    /// A terminal without a program. It shows an empty screen. The
    /// backend settings are not used.
    pub fn detached(id: u64, settings: Settings) -> Self {
        let (backend_event_tx, backend_event_rx) = mpsc::unbounded_channel();
        let backend = backend::Backend::detached(backend_event_tx);

        Self::with_backend(
            id,
            settings.font,
            settings.theme,
            backend,
            backend_event_rx,
        )
    }

    fn with_backend(
        id: u64,
        font: FontSettings,
        theme: ThemeSettings,
        backend: backend::Backend,
        backend_event_rx: UnboundedReceiver<AlacrittyEvent>,
    ) -> Self {
        Self {
            id,
            generation: GENERATIONS.fetch_add(1, Ordering::Relaxed),
            widget_id: iced::widget::Id::unique(),
            font: TermFont::new(font),
            theme: Theme::new(theme),
            bindings: BindingsLayout::default(),
            cache: Cache::default(),
            backend,
            backend_event_rx: Arc::new(Mutex::new(backend_event_rx)),
        }
    }

    /// The last directory that the shell of the terminal reported with
    /// OSC 7. `None`: it reported none.
    pub fn cwd(&self) -> Option<String> {
        self.backend.cwd()
    }

    pub fn widget_id(&self) -> &iced::widget::Id {
        &self.widget_id
    }

    /// Ends the program of the terminal. The text stays, and the view
    /// still shows it. Keys and a new size go nowhere after this.
    pub fn stop(&mut self) {
        self.backend.stop();
    }

    /// The text of the terminal: scrollback and screen. `max_lines` keeps
    /// only the last lines.
    pub fn text(&self, max_lines: Option<usize>) -> String {
        self.backend.text(max_lines)
    }

    /// The selected text. It is empty when nothing is selected.
    pub fn selection(&self) -> String {
        self.backend.selectable_content()
    }

    /// Looks for `text` in the scrollback and on the screen, without regard
    /// to case. It selects one match and scrolls to it. An empty text ends
    /// the search.
    pub fn search(&mut self, text: &str, step: Step) -> Found {
        let found = self.backend.search(text, step);
        self.backend.sync();
        self.cache.clear();

        found
    }

    /// Gives `text` to the program the way a paste from the clipboard does.
    pub fn paste(&mut self, text: &str) {
        let bracketed = self
            .backend
            .renderable_content()
            .terminal_mode
            .contains(TermMode::BRACKETED_PASTE);
        let bytes = crate::view::paste_bytes(text, bracketed);

        self.handle(Command::ProxyToBackend(backend::Command::Write(bytes)));
    }

    /// Sets the size of the area the terminal is drawn in. The view does
    /// this for a visible terminal. Use it for a terminal that is not shown.
    pub fn resize(&mut self, layout: iced::Size<f32>) {
        self.handle(Command::ProxyToBackend(backend::Command::Resize(
            Some(layout),
            Some(self.font.measure),
        )));
    }

    pub fn subscription(&self) -> Subscription<Event> {
        let data = TerminalSubscriptionData {
            id: self.id,
            generation: self.generation,
            event_receiver: self.backend_event_rx.clone(),
        };

        Subscription::run_with(data, terminal_subscription_stream)
    }

    pub fn handle(&mut self, cmd: Command) -> Action {
        let mut action = Action::default();

        match cmd {
            Command::ChangeTheme(color_pallete) => {
                self.theme = Theme::new(ThemeSettings::new(color_pallete));
            },
            Command::ChangeFont(font_settings) => {
                self.font = TermFont::new(font_settings);
                self.backend.handle(backend::Command::Resize(
                    None,
                    Some(self.font.measure),
                ));
            },
            Command::AddBindings(bindings) => {
                self.bindings.add_bindings(bindings);
            },
            Command::ProxyToBackend(cmd) => {
                action = self.backend.handle(cmd);
            },
        };

        self.backend.sync();
        self.cache.clear();
        action
    }
}

#[derive(Clone)]
struct TerminalSubscriptionData {
    id: u64,
    generation: u64,
    event_receiver: Arc<Mutex<UnboundedReceiver<AlacrittyEvent>>>,
}

impl Hash for TerminalSubscriptionData {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
        self.generation.hash(state);
    }
}

fn terminal_subscription_stream(
    data: &TerminalSubscriptionData,
) -> BoxStream<'static, Event> {
    let id = data.id;
    let event_receiver = data.event_receiver.clone();
    iced::stream::channel(1000, async move |mut output| {
        let mut event_receiver = event_receiver.lock().await;

        // The stream ends when the terminal is gone (channel closed) or the
        // application stopped listening (send failed).
        while let Some(event) = event_receiver.recv().await {
            let command = backend::Command::ProcessAlacrittyEvent(event);
            if output.send(Event::BackendCall(id, command)).await.is_err() {
                break;
            }
        }
    })
    .boxed()
}
