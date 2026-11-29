//! Size, position, screen and state (maximized, minimized, in the tray) of the
//! main window, kept in `%APPDATA%\git-track\window.json` so a restart opens
//! the window as it was.
//!
//! The bounds are what gpui reports in `Window::window_bounds` (the restore
//! bounds while maximized). They are only meaningful for the screen they were
//! taken on, so they are used only when that screen is still connected.

use std::path::PathBuf;

use gpui::{App, Bounds, DisplayId, Pixels, Window, WindowBounds, point, px, size};
use serde::{Deserialize, Serialize};

use crate::tray;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    /// Uuid of the screen (derived from its device name on Windows).
    pub display: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub placement: Placement,
    pub visibility: Visibility,
}

/// How the window is laid out while it is shown (and after restoring it from
/// the taskbar or the tray).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Placement {
    #[default]
    Normal,
    Maximized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    #[default]
    Shown,
    /// In the taskbar.
    Minimized,
    /// In the tray.
    Hidden,
}

impl Visibility {
    pub fn of(window: &Window) -> Self {
        if !tray::is_visible(window) {
            Self::Hidden
        } else if tray::is_minimized(window) {
            Self::Minimized
        } else {
            Self::Shown
        }
    }
}

impl WindowState {
    fn path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("git-track")
            .join("window.json")
    }

    pub fn load() -> Option<Self> {
        let text = std::fs::read_to_string(Self::path()).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Failures are ignored: the next start then just opens the window centered.
    pub fn save(&self) {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    /// The current state of `window`. Bounds and placement are only read while
    /// the window is shown; minimized or hidden, they are kept from `previous`
    /// (the window placement then no longer tells whether it is maximized).
    pub fn of(window: &Window, previous: Option<&Self>, cx: &App) -> Option<Self> {
        let visibility = Visibility::of(window);
        if visibility != Visibility::Shown {
            return previous.map(|previous| Self {
                visibility,
                ..previous.clone()
            });
        }
        let display = window.display(cx)?.uuid().ok()?.to_string();
        let (bounds, placement) = match window.window_bounds() {
            WindowBounds::Windowed(bounds) => (bounds, Placement::Normal),
            WindowBounds::Maximized(bounds) | WindowBounds::Fullscreen(bounds) => {
                (bounds, Placement::Maximized)
            }
        };
        Some(Self {
            display,
            x: bounds.origin.x.into(),
            y: bounds.origin.y.into(),
            width: bounds.size.width.into(),
            height: bounds.size.height.into(),
            placement,
            visibility,
        })
    }

    /// The screen and bounds to open the window with; `None` if the screen is gone.
    pub fn restore(
        &self,
        min_size: gpui::Size<Pixels>,
        cx: &App,
    ) -> Option<(DisplayId, WindowBounds)> {
        let display = cx
            .displays()
            .into_iter()
            .find(|d| d.uuid().is_ok_and(|uuid| uuid.to_string() == self.display))?;
        let values = [self.x, self.y, self.width, self.height];
        if values.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let bounds = Bounds {
            origin: point(px(self.x), px(self.y)),
            size: size(
                px(self.width).max(min_size.width),
                px(self.height).max(min_size.height),
            ),
        };
        let bounds = match self.placement {
            Placement::Normal => WindowBounds::Windowed(bounds),
            Placement::Maximized => WindowBounds::Maximized(bounds),
        };
        Some((display.id(), bounds))
    }
}
