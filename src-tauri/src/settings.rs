use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Haptic {
    Off,
    Light,
    Medium,
    Strong,
}

/// Where along the edge a slide is allowed to start (fraction of height, from the bottom).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ActiveArea {
    Anywhere,
    Threequarters,
    Half,
    Quarter,
}

impl ActiveArea {
    pub fn max_start_y(self) -> f32 {
        match self {
            ActiveArea::Anywhere => 1.0,
            ActiveArea::Threequarters => 0.75,
            ActiveArea::Half => 0.5,
            ActiveArea::Quarter => 0.25,
        }
    }
}

/// What the panel's glass refracts.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Backdrop {
    Ribbons,
    Wallpaper,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    Dark,
}

/// What a double-tap in a trackpad corner does.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CornerAction {
    Off,
    Mute,
    MuteMic,
    PlayPause,
    NextTrack,
    MissionControl,
    AppWindows,
    ShowDesktop,
    Spotlight,
    Screenshot,
    LockScreen,
    SleepDisplay,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Corners {
    pub top_left: CornerAction,
    pub top_right: CornerAction,
    pub bottom_left: CornerAction,
    pub bottom_right: CornerAction,
}

impl Default for Corners {
    /// Top-right mutes, as Quick Mute always has; the rest wait to be picked.
    fn default() -> Self {
        Self { top_left: CornerAction::Off, top_right: CornerAction::Mute, bottom_left: CornerAction::Off, bottom_right: CornerAction::Off }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub enabled: bool,
    pub haptic: Haptic,
    /// Double-tap a corner for its action (`corners`). Named for the first one, Quick Mute.
    pub quick_mute: bool,
    pub corners: Corners,
    pub media_strip: bool,
    /// Slide the top edge left/right for the keyboard backlight.
    pub top_strip: bool,
    pub reverse_swipe: bool,
    pub tap_to_play: bool,
    /// Slide the bottom strip to jump back/forward in what's playing; off swipes to skip tracks.
    pub bottom_seek: bool,
    /// 0.5x .. 3.0x — how far a finger travels per step.
    pub sensitivity: f32,
    /// Edge width as a fraction of trackpad width (0.03 .. 0.15).
    pub edge_width: f32,
    pub swap_sides: bool,
    pub active_area: ActiveArea,
    pub require_modifier: bool,
    pub freeze_cursor: bool,
    pub fine_control: bool,
    pub precise_sliding: bool,
    /// Haffa sets the levels itself and shows its own HUD with the percentage, instead of
    /// pressing the keys (macOS's HUD has no number).
    pub level_hud: bool,
    /// Brightness for external monitors over DDC/CI (Apple silicon), on monitors that answer it.
    /// Saved under a new name: the old beta switch was off for everyone, and this default is on.
    #[serde(rename = "monitorBrightness")]
    pub external_monitors: bool,
    pub appearance: Appearance,
    pub backdrop: Backdrop,
    pub open_at_login: bool,
    pub magic_mouse: bool,
    /// Two-finger swipes on the top strip of a window.
    pub window_gestures: bool,
    /// Two-finger swipes on an app in the Dock.
    pub dock_gestures: bool,
    /// Dragging the edge between two windows Haffa placed side by side resizes both.
    pub drag_dividers: bool,
    /// Control-Option shortcuts for the same window spots.
    pub window_keys: bool,
    pub onboarded: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            haptic: Haptic::Medium,
            quick_mute: true,
            corners: Corners::default(),
            media_strip: true,
            top_strip: true,
            reverse_swipe: false,
            tap_to_play: false,
            bottom_seek: true,
            sensitivity: 2.0,
            edge_width: 0.12,
            swap_sides: false,
            active_area: ActiveArea::Anywhere,
            require_modifier: false,
            freeze_cursor: true,
            fine_control: true,
            precise_sliding: false,
            level_hud: true,
            // Only used on monitors that answer a DDC/CI read; others get the key.
            external_monitors: true,
            appearance: Appearance::Dark,
            backdrop: Backdrop::Ribbons,
            open_at_login: false,
            magic_mouse: false,
            window_gestures: true,
            dock_gestures: true,
            drag_dividers: true,
            // Off by default: Control-Option keys mean something in some apps (Emacs-style
            // editing in a terminal, VoiceOver).
            window_keys: false,
            onboarded: false,
        }
    }
}

/// Haffa's settings folder, under `~/Library/Application Support`.
const SETTINGS_DIR: &str = "tech.mujtahid.haffa";
/// Upstream Brink's settings folder. Read once to migrate, never written or deleted.
const LEGACY_SETTINGS_DIR: &str = "in.zerowing.brink";

impl Settings {
    pub fn path() -> Option<PathBuf> {
        Some(Self::path_in(&home()?))
    }

    fn path_in(home: &Path) -> PathBuf {
        home.join("Library/Application Support").join(SETTINGS_DIR).join("settings.json")
    }

    fn legacy_path_in(home: &Path) -> PathBuf {
        home.join("Library/Application Support").join(LEGACY_SETTINGS_DIR).join("settings.json")
    }

    pub fn load() -> Self {
        home().map(|h| Self::load_from(&h)).unwrap_or_default()
    }

    /// Haffa's own settings, or, the first time Haffa runs on a Mac that had upstream Brink,
    /// a one-time copy of Brink's (see `migrate_legacy`). Anything unreadable: defaults.
    fn load_from(home: &Path) -> Self {
        let own = std::fs::read(Self::path_in(home)).ok().and_then(|b| serde_json::from_slice::<Settings>(&b).ok());
        own.or_else(|| Self::migrate_legacy(home)).map(|s| s.clamped()).unwrap_or_default()
    }

    /// One-time migration from upstream Brink. Only when Haffa has no settings file yet and
    /// Brink's parses: its preferences are copied into Haffa's folder, Brink's file is left
    /// as it was. `onboarded` is reset, because Haffa is a new app to macOS and needs its own
    /// Accessibility grant, so the setup guide shows again.
    fn migrate_legacy(home: &Path) -> Option<Self> {
        if Self::path_in(home).exists() {
            return None;
        }
        let bytes = std::fs::read(Self::legacy_path_in(home)).ok()?;
        let mut s = serde_json::from_slice::<Settings>(&bytes).ok()?.clamped();
        s.onboarded = false;
        s.save_to(&Self::path_in(home));
        log::info!("haffa: copied settings from upstream Brink ({LEGACY_SETTINGS_DIR}); the original is untouched");
        Some(s)
    }

    pub fn save(&self) {
        if let Some(h) = home() {
            self.save_to(&Self::path_in(&h));
        }
    }

    fn save_to(&self, p: &Path) {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            let _ = std::fs::write(p, json);
        }
    }

    pub fn clamped(mut self) -> Self {
        self.sensitivity = self.sensitivity.clamp(0.5, 3.0);
        self.edge_width = self.edge_width.clamp(0.03, 0.15);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A throwaway HOME for one test.
    fn temp_home() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("haffa-settings-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(p: &Path, s: &Settings) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, serde_json::to_vec_pretty(s).unwrap()).unwrap();
    }

    fn customised() -> Settings {
        Settings { sensitivity: 2.5, swap_sides: true, onboarded: true, ..Settings::default() }
    }

    #[test]
    fn fresh_mac_gets_defaults_and_writes_nothing() {
        let home = temp_home();
        let s = Settings::load_from(&home);
        assert_eq!(s.sensitivity, Settings::default().sensitivity);
        assert!(!s.onboarded);
        assert!(!Settings::path_in(&home).exists());
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn brink_settings_are_copied_once_and_left_untouched() {
        let home = temp_home();
        let legacy = Settings::legacy_path_in(&home);
        write(&legacy, &customised());
        let before = std::fs::read(&legacy).unwrap();

        let s = Settings::load_from(&home);
        assert_eq!(s.sensitivity, 2.5);
        assert!(s.swap_sides);
        assert!(!s.onboarded, "setup guide shows again: Haffa needs its own Accessibility grant");
        assert!(Settings::path_in(&home).exists(), "copied into Haffa's folder");
        assert_eq!(std::fs::read(&legacy).unwrap(), before, "Brink's file is not changed");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn haffa_settings_win_over_brink() {
        let home = temp_home();
        write(&Settings::legacy_path_in(&home), &customised());
        write(&Settings::path_in(&home), &Settings { sensitivity: 1.0, onboarded: true, ..Settings::default() });

        let s = Settings::load_from(&home);
        assert_eq!(s.sensitivity, 1.0);
        assert!(!s.swap_sides);
        assert!(s.onboarded);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn migration_happens_only_once() {
        let home = temp_home();
        write(&Settings::legacy_path_in(&home), &customised());
        let _ = Settings::load_from(&home);
        // The user changes something in Haffa; Brink's old file must not come back over it.
        let mut s = Settings::load_from(&home);
        s.sensitivity = 0.8;
        s.save_to(&Settings::path_in(&home));
        assert_eq!(Settings::load_from(&home).sensitivity, 0.8);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn unreadable_brink_settings_mean_defaults_and_no_copy() {
        let home = temp_home();
        let legacy = Settings::legacy_path_in(&home);
        std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        std::fs::write(&legacy, b"not json").unwrap();

        let s = Settings::load_from(&home);
        assert_eq!(s.sensitivity, Settings::default().sensitivity);
        assert!(!Settings::path_in(&home).exists());
        std::fs::remove_dir_all(home).unwrap();
    }
}
