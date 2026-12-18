use crate::custom::CustomAction;
use crate::lang::Language;
use crate::profiles::Profile;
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
    /// Haffa's own artwork. The name settings files use is from upstream's picture, long gone;
    /// it stays so that every version can read them.
    #[serde(rename = "ribbons")]
    Haffa,
    Wallpaper,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    Dark,
}

/// What a double-tap in a trackpad corner does. Saved as a string: a built-in's name, or
/// `custom:<id>` for one of the user's own (`Settings::custom_actions`).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(from = "String", into = "String")]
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
    Custom(u32),
}

const BUILT_IN: [(CornerAction, &str); 12] = [
    (CornerAction::Off, "off"),
    (CornerAction::Mute, "mute"),
    (CornerAction::MuteMic, "muteMic"),
    (CornerAction::PlayPause, "playPause"),
    (CornerAction::NextTrack, "nextTrack"),
    (CornerAction::MissionControl, "missionControl"),
    (CornerAction::AppWindows, "appWindows"),
    (CornerAction::ShowDesktop, "showDesktop"),
    (CornerAction::Spotlight, "spotlight"),
    (CornerAction::Screenshot, "screenshot"),
    (CornerAction::LockScreen, "lockScreen"),
    (CornerAction::SleepDisplay, "sleepDisplay"),
];

impl From<CornerAction> for String {
    fn from(a: CornerAction) -> String {
        match a {
            CornerAction::Custom(id) => format!("custom:{id}"),
            _ => BUILT_IN.iter().find(|(b, _)| *b == a).map_or("off", |(_, n)| n).into(),
        }
    }
}

impl From<String> for CornerAction {
    /// An action this version doesn't know does nothing, rather than making the whole settings
    /// file unreadable.
    fn from(s: String) -> Self {
        let custom = s.strip_prefix("custom:").and_then(|id| id.parse().ok()).map(CornerAction::Custom);
        custom.or_else(|| BUILT_IN.iter().find(|(_, n)| *n == s).map(|(a, _)| *a)).unwrap_or_else(|| {
            log::warn!("haffa: unknown corner action in settings, ignored");
            CornerAction::Off
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Corners {
    pub top_left: CornerAction,
    pub top_right: CornerAction,
    pub bottom_left: CornerAction,
    pub bottom_right: CornerAction,
}

impl Corners {
    pub fn all(&self) -> [CornerAction; 4] {
        [self.top_left, self.top_right, self.bottom_left, self.bottom_right]
    }

    pub fn all_mut(&mut self) -> [&mut CornerAction; 4] {
        [&mut self.top_left, &mut self.top_right, &mut self.bottom_left, &mut self.bottom_right]
    }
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
    /// Layout of the settings file (see `SCHEMA`). Higher than that when a newer Haffa wrote
    /// the file: then it is never written (see `is_newer`).
    pub schema_version: u32,
    pub enabled: bool,
    pub haptic: Haptic,
    /// Double-tap a corner for its action (`corners`). Named for the first one, Quick Mute.
    pub quick_mute: bool,
    pub corners: Corners,
    /// The user's own actions. Changed only through `put_action`, `remove_action` and
    /// `import_actions`, which check them.
    #[serde(deserialize_with = "readable_actions")]
    pub custom_actions: Vec<CustomAction>,
    /// Lets custom actions run shell commands. Off until the user turns it on.
    pub allow_shell: bool,
    /// What differs in single apps. Changed only through `put_profile`, `remove_profile` and
    /// `import_actions`, which check them.
    #[serde(deserialize_with = "readable_profiles")]
    pub profiles: Vec<Profile>,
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
    pub language: Language,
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

/// Version of the settings file. 1: Slices 1 and 2, which wrote no version. 2: custom actions. 3: app
/// profiles.
const SCHEMA: u32 = 3;

/// Skips entries this version can't read, so one of them can't reset every other setting.
fn readable<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned>(d: D, what: &str) -> Result<Vec<T>, D::Error> {
    let all = Vec::<serde_json::Value>::deserialize(d)?;
    let n = all.len();
    let ok: Vec<T> = all.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
    if ok.len() < n {
        log::warn!("haffa: {} {what}(s) in settings can't be read, ignored", n - ok.len());
    }
    Ok(ok)
}

fn readable_actions<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<CustomAction>, D::Error> {
    readable(d, "custom action")
}

fn readable_profiles<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Profile>, D::Error> {
    readable(d, "app profile")
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA,
            enabled: true,
            haptic: Haptic::Medium,
            quick_mute: true,
            corners: Corners::default(),
            custom_actions: Vec::new(),
            allow_shell: false,
            profiles: Vec::new(),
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
            backdrop: Backdrop::Haffa,
            language: Language::System,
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

/// Haffa's bundle ID.
pub const HAFFA_ID: &str = "tech.mujtahid.haffa";
/// Haffa's settings folder, under `~/Library/Application Support`.
const SETTINGS_DIR: &str = HAFFA_ID;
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
        let path = Self::path_in(home);
        let own = std::fs::read(&path).ok().and_then(|b| Self::parse(&b)).map(|(s, rewrite)| {
            if rewrite {
                s.save_to(&path);
                log::info!("haffa: settings updated to version {SCHEMA}");
            }
            s
        });
        own.or_else(|| Self::migrate_legacy(home)).unwrap_or_default()
    }

    /// The file these came from belongs to a newer Haffa. They work, as far as this version
    /// understands them, but saving would lose what it doesn't, so changes last until Haffa
    /// quits.
    pub fn is_newer(&self) -> bool {
        self.schema_version > SCHEMA
    }

    /// Reads a settings file of any version, and says whether it needs writing back: it was an
    /// older one, or had to be repaired.
    fn parse(bytes: &[u8]) -> Option<(Self, bool)> {
        let mut v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
        let version = match v.get("schemaVersion") {
            None => 1,
            // Not a number this version would write: treat it as a newer one.
            Some(n) => n.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(u32::MAX),
        };
        if version > SCHEMA {
            log::warn!("haffa: settings were written by a newer Haffa; the file won't be changed");
            v.as_object_mut()?.remove("schemaVersion");
            // Even if nothing in it can be read, remember not to write over it.
            let s = serde_json::from_value::<Settings>(v).unwrap_or_default().clamped();
            return Some((Self { schema_version: version, ..s.with_unique_ids().0 }, false));
        }
        if version < 2 {
            // Version 1 had no custom actions: start with none and shell commands off, whatever
            // the file says. Everything else keeps its name and meaning.
            let o = v.as_object_mut()?;
            o.remove("customActions");
            o.remove("allowShell");
        }
        if version < 3 {
            // Version 2 had no profiles. Without any, every app gets the settings it always had.
            v.as_object_mut()?.remove("profiles");
        }
        let (mut s, repaired) = serde_json::from_value::<Settings>(v).ok()?.clamped().with_unique_ids();
        s.schema_version = SCHEMA;
        Some((s, repaired || version < SCHEMA))
    }

    /// Gives every custom action its own id, and says whether anything changed. Corners run
    /// the first action with an id, so that one keeps it; a later one gets a new id, or goes
    /// if it is the very same action.
    fn with_unique_ids(mut self) -> (Self, bool) {
        let mut changed = false;
        let mut i = 0;
        while i < self.custom_actions.len() {
            let a = &self.custom_actions[i];
            match self.custom_actions[..i].iter().find(|b| b.id == a.id).map(|b| b == a) {
                None => i += 1,
                Some(true) => {
                    self.custom_actions.remove(i);
                    changed = true;
                }
                Some(false) => {
                    self.custom_actions[i].id = self.next_action_id();
                    changed = true;
                }
            }
        }
        if changed {
            log::warn!("haffa: custom actions shared an id in settings, repaired");
        }
        (self, changed)
    }

    /// These settings with the panel's changes. Custom actions and profiles have their own
    /// commands, which check them, so a patch can't touch them.
    pub fn patched(&self, patch: &serde_json::Value) -> Result<Self, String> {
        let mut merged = serde_json::to_value(self).map_err(|e| e.to_string())?;
        if let (Some(dst), Some(src)) = (merged.as_object_mut(), patch.as_object()) {
            for (k, v) in src.iter().filter(|(k, _)| !matches!(k.as_str(), "customActions" | "profiles" | "schemaVersion")) {
                dst.insert(k.clone(), v.clone());
            }
        }
        Ok(serde_json::from_value::<Settings>(merged).map_err(|e| e.to_string())?.clamped())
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
        let (mut s, _) = Self::parse(&bytes)?;
        // Brink never had these, and its file's version isn't Haffa's.
        s.schema_version = SCHEMA;
        s.custom_actions.clear();
        s.profiles.clear();
        s.allow_shell = false;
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
        if self.is_newer() {
            log::warn!("haffa: settings not saved: the file belongs to a newer Haffa");
            return;
        }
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

    /// A settings file as Slice 2 wrote it, with a few things changed from the defaults.
    const SLICE_2: &str = r#"{
      "enabled": true, "haptic": "strong", "quickMute": true,
      "corners": { "topLeft": "missionControl", "topRight": "mute", "bottomLeft": "off", "bottomRight": "lockScreen" },
      "mediaStrip": false, "topStrip": true, "reverseSwipe": false, "tapToPlay": true, "bottomSeek": true,
      "sensitivity": 1.5, "edgeWidth": 0.1, "swapSides": true, "activeArea": "half", "requireModifier": false,
      "freezeCursor": true, "fineControl": true, "preciseSliding": false, "levelHud": true, "monitorBrightness": false,
      "appearance": "light", "backdrop": "wallpaper", "openAtLogin": true, "magicMouse": true, "windowGestures": true,
      "dockGestures": false, "dragDividers": true, "windowKeys": true, "onboarded": true
    }"#;

    #[test]
    fn slice_2_settings_upgrade_and_keep_everything() {
        let home = temp_home();
        let path = Settings::path_in(&home);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, SLICE_2).unwrap();

        let s = Settings::load_from(&home);
        assert_eq!(s.corners.all(), [CornerAction::MissionControl, CornerAction::Mute, CornerAction::Off, CornerAction::LockScreen]);
        assert!(s.custom_actions.is_empty() && !s.allow_shell);

        // On disk: the version and the four new settings, and every old value as it was.
        let mut after: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let o = after.as_object_mut().unwrap();
        assert_eq!(o.remove("schemaVersion"), Some(3.into()));
        assert_eq!(o.remove("profiles"), Some(serde_json::json!([])));
        assert_eq!(o.remove("customActions"), Some(serde_json::json!([])));
        assert_eq!(o.remove("allowShell"), Some(false.into()));
        assert_eq!(o.remove("language"), Some("system".into()));
        let near = |v: &serde_json::Value| v.as_f64().map(|f| (f * 1000.0).round());
        for (k, old) in serde_json::from_str::<serde_json::Value>(SLICE_2).unwrap().as_object().unwrap() {
            let new = o.remove(k).unwrap();
            assert!(new == *old || (near(old).is_some() && near(old) == near(&new)), "{k}: {old} became {new}");
        }
        assert!(o.is_empty(), "{o:?}");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn an_old_file_cant_bring_in_shell_commands() {
        let json = br#"{"allowShell": true, "customActions": [{"id": 1, "name": "x", "type": "shell", "command": "echo hi"}]}"#;
        let (s, upgraded) = Settings::parse(json).unwrap();
        assert!(upgraded);
        assert!(!s.allow_shell && s.custom_actions.is_empty());
    }

    #[test]
    fn custom_actions_survive_a_restart() {
        use crate::custom::{Draft, Kind};
        let home = temp_home();
        let mut s = Settings { allow_shell: true, ..Settings::default() };
        let id = s.put_action(None, Draft { name: "Hi".into(), kind: Kind::Shell { command: "echo hi".into() } }).unwrap();
        s.corners.bottom_left = CornerAction::Custom(id);
        s.save_to(&Settings::path_in(&home));

        let back = Settings::load_from(&home);
        assert_eq!(back.custom_actions, s.custom_actions);
        assert_eq!(back.corners, s.corners);
        assert!(back.allow_shell);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn one_unreadable_action_doesnt_lose_the_rest() {
        let json = br#"{"schemaVersion": 2, "sensitivity": 1.0, "corners": {"topLeft": "teleport", "topRight": "custom:2", "bottomLeft": "custom:x"},
            "customActions": [{"id": 1, "name": "x", "type": "teleport"}, {"id": 2, "name": "y", "type": "app", "app": "Safari"}]}"#;
        let (s, _) = Settings::parse(json).unwrap();
        assert_eq!(s.sensitivity, 1.0);
        assert_eq!(s.custom_actions.len(), 1);
        assert_eq!(s.corners.all(), [CornerAction::Off, CornerAction::Custom(2), CornerAction::Off, CornerAction::Off]);
    }

    /// Loads `json` as Haffa's settings file, changes a setting, saves, and returns what was
    /// loaded and the file's text after that.
    fn load_change_save(json: &str) -> (Settings, String) {
        let home = temp_home();
        let path = Settings::path_in(&home);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, json).unwrap();
        let s = Settings::load_from(&home);
        s.patched(&serde_json::json!({ "swapSides": true })).unwrap().save_to(&path);
        let after = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_dir_all(home).unwrap();
        (s, after)
    }

    #[test]
    fn a_newer_settings_file_is_used_but_never_written() {
        let json = r#"{"schemaVersion": 4, "sensitivity": 1.0, "nextThing": {"x": 1}}"#;
        let (s, after) = load_change_save(json);
        assert_eq!(s.sensitivity, 1.0);
        assert!(s.is_newer());
        assert_eq!(after, json);
    }

    #[test]
    fn a_newer_file_this_version_cant_read_is_left_alone() {
        for json in [
            r#"{"schemaVersion": 4, "sensitivity": "high"}"#,
            r#"{"schemaVersion": 99999999999, "sensitivity": 1.0}"#,
            r#"{"schemaVersion": "4.1", "sensitivity": 1.0}"#,
        ] {
            let (s, after) = load_change_save(json);
            assert!(s.is_newer(), "{json}");
            assert_eq!(after, json);
        }
    }

    #[test]
    fn this_versions_file_is_still_written() {
        let (s, after) = load_change_save(r#"{"schemaVersion": 3, "sensitivity": 1.0}"#);
        assert!(!s.is_newer());
        assert!(Settings::parse(after.as_bytes()).unwrap().0.swap_sides);
    }

    #[test]
    fn actions_sharing_an_id_are_told_apart() {
        let json = r#"{"schemaVersion": 2, "corners": {"topLeft": "custom:1", "bottomLeft": "custom:3"}, "customActions": [
            {"id": 1, "name": "a", "type": "app", "app": "Safari"},
            {"id": 1, "name": "b", "type": "app", "app": "Mail"},
            {"id": 1, "name": "a", "type": "app", "app": "Safari"},
            {"id": 2, "name": "c", "type": "app", "app": "Notes"}]}"#;
        let (s, after) = load_change_save(json);
        let list = |s: &Settings| s.custom_actions.iter().map(|a| (a.id, a.draft.name.clone())).collect::<Vec<_>>();
        // The first keeps its id, so its corner still runs it. The new id is one that neither
        // an action nor a corner uses.
        assert_eq!(list(&s), [(1, "a".to_string()), (4, "b".to_string()), (2, "c".to_string())]);
        assert_eq!(list(&Settings::parse(after.as_bytes()).unwrap().0), list(&s));
        assert!(!Settings::parse(after.as_bytes()).unwrap().1, "repaired once");
    }

    #[test]
    fn corner_actions_keep_their_saved_names() {
        for (a, name) in BUILT_IN.into_iter().chain([(CornerAction::Custom(12), "custom:12")]) {
            assert_eq!(String::from(a), name);
            assert_eq!(CornerAction::from(name.to_string()), a);
        }
    }

    #[test]
    fn a_patch_cant_write_custom_actions() {
        let s = Settings::default()
            .patched(&serde_json::json!({
                "sensitivity": 9.0, "schemaVersion": 1, "corners": {"topLeft": "custom:3"},
                "customActions": [{"id": 3, "name": "x", "type": "shell", "command": "echo hi"}],
                "profiles": [{"bundleId": "com.apple.Safari"}]
            }))
            .unwrap();
        assert_eq!(s.sensitivity, 3.0);
        assert_eq!(s.corners.top_left, CornerAction::Custom(3));
        assert!(s.custom_actions.is_empty() && s.profiles.is_empty());
        assert_eq!(s.schema_version, SCHEMA);
    }

    #[test]
    fn slice_3_settings_upgrade_and_keep_everything() {
        let v2 = serde_json::json!({
            "schemaVersion": 2, "sensitivity": 1.5, "allowShell": true, "quickMute": true,
            "corners": { "topLeft": "custom:1", "topRight": "mute", "bottomLeft": "off", "bottomRight": "lockScreen" },
            "customActions": [{ "id": 1, "name": "Hi", "type": "shell", "command": "echo hi" }],
            // Nothing Slice 3 wrote: no profile may come out of a version 2 file.
            "profiles": [{ "bundleId": "com.apple.Safari", "enabled": false }]
        });
        let home = temp_home();
        let path = Settings::path_in(&home);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, v2.to_string()).unwrap();
        let s = Settings::load_from(&home);
        assert!(s.profiles.is_empty() && s.allow_shell);
        assert_eq!(s.custom_actions.len(), 1);

        let after: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!((&after["schemaVersion"], &after["profiles"]), (&3.into(), &serde_json::json!([])));
        for k in ["sensitivity", "allowShell", "quickMute", "corners", "customActions"] {
            assert_eq!(after[k], v2[k], "{k}");
        }
        assert!(!Settings::parse(&std::fs::read(&path).unwrap()).unwrap().1, "upgraded once");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn profiles_survive_a_restart_and_one_unreadable_profile_doesnt_lose_the_rest() {
        let json = r#"{"schemaVersion": 3, "sensitivity": 1.0, "profiles": [
            {"bundleId": 7}, {"enabled": true},
            {"bundleId": "com.apple.Safari", "name": "Safari", "enabled": false, "topStrip": false,
             "corners": {"topLeft": "lockScreen", "topRight": "off", "bottomLeft": "teleport"}}]}"#;
        let (s, after) = load_change_save(json);
        assert_eq!((s.sensitivity, s.profiles.len()), (1.0, 1));
        let p = &s.profiles[0];
        assert!(!p.enabled && p.top_strip == Some(false) && p.media_strip.is_none());
        // "Nothing" and "same as everywhere" stay different things.
        assert_eq!(p.corners.all(), [Some(CornerAction::LockScreen), Some(CornerAction::Off), Some(CornerAction::Off), None]);
        assert_eq!(Settings::parse(after.as_bytes()).unwrap().0.profiles, s.profiles);
    }

    #[test]
    fn the_language_is_kept_and_an_unknown_one_changes_nothing_else() {
        assert_eq!(Settings::default().language, Language::System);
        let s = Settings::default().patched(&serde_json::json!({ "language": "ar" })).unwrap();
        assert_eq!(s.language, Language::Arabic);
        let (back, rewrite) = Settings::parse(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!((back.language, rewrite), (Language::Arabic, false));

        // From a version with more languages, or from before there was a choice.
        for json in [r#"{"schemaVersion":3,"swapSides":true,"language":"tlh"}"#, r#"{"schemaVersion":3,"swapSides":true}"#] {
            let (s, _) = Settings::parse(json.as_bytes()).unwrap();
            assert_eq!((s.language, s.swap_sides), (Language::System, true));
        }
    }

    #[test]
    fn haffas_backdrop_keeps_the_name_settings_files_use() {
        assert_eq!(serde_json::to_value(Backdrop::Haffa).unwrap(), "ribbons");
        assert_eq!(serde_json::from_str::<Backdrop>("\"ribbons\"").unwrap(), Backdrop::Haffa);
    }
}
