//! What the user adjusted in the window. It is kept between runs.

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The width of the tab tree before the user changes it.
pub const SIDEBAR_DEFAULT: f32 = 230.0;
const SIDEBAR_LIMITS: (f32, f32) = (120.0, 600.0);
const ZOOM_DEFAULT: f32 = 1.0;
const ZOOM_LIMITS: (f32, f32) = (0.5, 3.0);
/// One step of zoom multiplies or divides the size by this.
const ZOOM_STEP: f32 = 1.1;
/// Minutes before a tab with Claude sleeps, before the user changes it.
pub const SLEEP_DEFAULT: u32 = 30;
/// The choices for the time before a tab sleeps, in minutes. 0: never.
pub const SLEEP_CHOICES: [u32; 5] = [0, 10, 30, 60, 120];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Width of the tab tree.
    pub sidebar_width: f32,
    /// Size of everything in the window. 1.0 is the normal size.
    pub zoom: f32,
    /// The name of the profile that a new tab starts with. `None`: the
    /// first profile. The name stays right when the list of profiles
    /// changes, and a position does not.
    pub default_profile: Option<String>,
    /// Minutes that a tab with Claude waits, out of sight, before it
    /// sleeps. 0: it never sleeps by itself.
    pub sleep_after: u32,
    /// The icon in the taskbar flashes when a Claude needs the user.
    pub alerts: bool,
    /// Windows shows a notification when a Claude needs the user.
    pub notifications: bool,
    /// The workspace that a window opens when it starts without one.
    pub last_workspace: Option<String>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            sidebar_width: SIDEBAR_DEFAULT,
            zoom: ZOOM_DEFAULT,
            default_profile: None,
            sleep_after: SLEEP_DEFAULT,
            alerts: true,
            notifications: true,
            last_workspace: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zoom {
    In,
    Out,
    Reset,
}

impl Prefs {
    /// Reads the file. A missing or damaged file gives the defaults.
    pub fn load() -> Self {
        let saved = path()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str::<Self>(&text).ok());

        saved.unwrap_or_default().within_limits()
    }

    /// Writes the file. A failure only means that the next run starts with
    /// the old values.
    pub fn save(&self) {
        // A test must not change the file of the person who runs it.
        if cfg!(test) {
            return;
        }
        let Some(path) = path() else {
            return;
        };
        if let Some(directory) = path.parent() {
            let _ = std::fs::create_dir_all(directory);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    /// The time before a tab sleeps. `None`: tabs do not sleep by
    /// themselves.
    pub fn sleep_after(&self) -> Option<Duration> {
        (self.sleep_after > 0).then(|| Duration::from_secs(u64::from(self.sleep_after) * 60))
    }

    pub fn set_sidebar_width(&mut self, width: f32) {
        self.sidebar_width = sidebar_width(width);
    }

    pub fn zoom(&mut self, zoom: Zoom) {
        let target = match zoom {
            Zoom::In => self.zoom * ZOOM_STEP,
            Zoom::Out => self.zoom / ZOOM_STEP,
            Zoom::Reset => ZOOM_DEFAULT,
        };
        // Two decimals: the same number of steps in and out ends at the
        // start value again.
        let rounded = (target * 100.0).round() / 100.0;

        self.zoom = limit(rounded, ZOOM_LIMITS, ZOOM_DEFAULT);
    }

    fn within_limits(self) -> Self {
        Self {
            sidebar_width: limit(self.sidebar_width, SIDEBAR_LIMITS, SIDEBAR_DEFAULT),
            zoom: limit(self.zoom, ZOOM_LIMITS, ZOOM_DEFAULT),
            ..self
        }
    }
}

/// The nearest width that the tab tree can have.
pub fn sidebar_width(width: f32) -> f32 {
    limit(width, SIDEBAR_LIMITS, SIDEBAR_DEFAULT)
}

fn limit(value: f32, (min, max): (f32, f32), fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

/// `prefs.json` in the folder of lkterm.
fn path() -> Option<PathBuf> {
    Some(crate::data::config_dir()?.join("prefs.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_steps_in_and_out_return_to_the_start() {
        let mut prefs = Prefs::default();
        for _ in 0..6 {
            prefs.zoom(Zoom::In);
        }
        assert!(prefs.zoom > 1.7);
        for _ in 0..6 {
            prefs.zoom(Zoom::Out);
        }
        assert_eq!(prefs.zoom, 1.0);

        prefs.zoom(Zoom::Out);
        assert_eq!(prefs.zoom, 0.91);
        prefs.zoom(Zoom::Reset);
        assert_eq!(prefs.zoom, 1.0);
    }

    #[test]
    fn zoom_and_width_stay_within_their_limits() {
        let mut prefs = Prefs::default();
        for _ in 0..50 {
            prefs.zoom(Zoom::In);
        }
        assert_eq!(prefs.zoom, 3.0);
        for _ in 0..80 {
            prefs.zoom(Zoom::Out);
        }
        assert_eq!(prefs.zoom, 0.5);

        prefs.set_sidebar_width(5.0);
        assert_eq!(prefs.sidebar_width, 120.0);
        prefs.set_sidebar_width(5000.0);
        assert_eq!(prefs.sidebar_width, 600.0);
        prefs.set_sidebar_width(f32::NAN);
        assert_eq!(prefs.sidebar_width, SIDEBAR_DEFAULT);
    }

    #[test]
    fn a_file_with_missing_or_bad_values_gives_usable_prefs() {
        let partial: Prefs = serde_json::from_str(r#"{"zoom": 1.5}"#).unwrap();
        assert_eq!(partial.zoom, 1.5);
        assert_eq!(partial.sidebar_width, SIDEBAR_DEFAULT);

        let wild: Prefs = serde_json::from_str(r#"{"zoom": 99, "sidebar_width": -3}"#).unwrap();
        assert_eq!(
            wild.within_limits(),
            Prefs {
                sidebar_width: 120.0,
                zoom: 3.0,
                default_profile: None,
                sleep_after: SLEEP_DEFAULT,
                alerts: true,
                notifications: true,
                last_workspace: None,
            }
        );

        // A file of a version without the profile of a new tab and without
        // the sleep of tabs.
        let old: Prefs = serde_json::from_str(r#"{"sidebar_width": 200, "zoom": 1}"#).unwrap();
        assert_eq!(old.default_profile, None);
        assert_eq!(old.sleep_after(), Some(Duration::from_secs(30 * 60)));

        let never: Prefs = serde_json::from_str(r#"{"sleep_after": 0}"#).unwrap();
        assert_eq!(never.sleep_after(), None);
    }

    #[test]
    fn prefs_round_trip_through_json() {
        let prefs = Prefs {
            sidebar_width: 310.0,
            zoom: 1.21,
            default_profile: Some("Ubuntu".to_string()),
            sleep_after: 60,
            alerts: false,
            notifications: false,
            last_workspace: Some("trabalho".to_string()),
        };
        let text = serde_json::to_string(&prefs).unwrap();

        assert_eq!(serde_json::from_str::<Prefs>(&text).unwrap(), prefs);
    }
}
