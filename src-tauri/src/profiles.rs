//! Per-app profiles: what differs from the user's everyday settings while one app is in front.
//! Pure (no macOS calls): `mac/workspace.rs` says which app is in front, `resolve` turns that
//! into the settings the gestures use.

use crate::custom::{problem, Imported, Problem};
use crate::settings::{CornerAction, Corners, Settings, HAFFA_ID};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const MAX_PROFILES: usize = 100;
const MAX_NAME: usize = 60;
const MAX_BUNDLE_ID: usize = 155;

/// Corners an app changes. `None`: the same as everywhere else.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct CornerOverrides {
    pub top_left: Option<CornerAction>,
    pub top_right: Option<CornerAction>,
    pub bottom_left: Option<CornerAction>,
    pub bottom_right: Option<CornerAction>,
}

const CORNER_NAMES: [&str; 4] = ["top left", "top right", "bottom left", "bottom right"];

impl CornerOverrides {
    pub fn all(&self) -> [Option<CornerAction>; 4] {
        [self.top_left, self.top_right, self.bottom_left, self.bottom_right]
    }

    pub fn all_mut(&mut self) -> [&mut Option<CornerAction>; 4] {
        [&mut self.top_left, &mut self.top_right, &mut self.bottom_left, &mut self.bottom_right]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub bundle_id: String,
    /// What the panel calls the app.
    #[serde(default)]
    pub name: String,
    /// Off: no gesture does anything in this app. On doesn't override pausing Haffa.
    #[serde(default = "on")]
    pub enabled: bool,
    #[serde(default)]
    pub corners: CornerOverrides,
    // Single gestures. `None`: the same as everywhere else.
    #[serde(default)]
    pub media_strip: Option<bool>,
    #[serde(default)]
    pub top_strip: Option<bool>,
    #[serde(default)]
    pub window_gestures: Option<bool>,
    #[serde(default)]
    pub dock_gestures: Option<bool>,
}

fn on() -> bool {
    true
}

impl Profile {
    /// macOS doesn't tell bundle IDs apart by case.
    fn is_for(&self, bundle_id: &str) -> bool {
        self.bundle_id.eq_ignore_ascii_case(bundle_id)
    }

    fn tidy(mut self) -> Self {
        self.bundle_id = self.bundle_id.trim().to_string();
        self.name = self.name.trim().to_string();
        if self.name.is_empty() {
            self.name = self.bundle_id.chars().take(MAX_NAME).collect();
        }
        self
    }

    fn problems(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        let id = &self.bundle_id;
        if id.is_empty() {
            out.push(problem("bundleId", "Pick an app or enter its bundle ID"));
        } else if id.len() > MAX_BUNDLE_ID || !id.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)) {
            out.push(problem("bundleId", "Enter a bundle ID, like com.apple.Safari"));
        } else if self.is_for(HAFFA_ID) {
            // Opening the panel keeps the profile of the app behind it, so this would never apply.
            out.push(problem("bundleId", "Haffa can't have a profile for itself"));
        }
        if self.name.chars().count() > MAX_NAME {
            out.push(problem("name", "That name is too long"));
        } else if self.name != *id && self.name.chars().any(char::is_control) {
            out.push(problem("name", "The name can't contain line breaks"));
        }
        out
    }
}

// ---------- from the app in front to the settings in force ----------

/// The profile in force, for the panel.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InForce {
    pub bundle_id: String,
    pub name: String,
    pub enabled: bool,
}

/// What the gestures use right now.
#[derive(Clone, Debug)]
pub struct Active {
    pub settings: Settings,
    /// `None`: the global settings, unchanged.
    pub profile: Option<InForce>,
}

/// The settings in force while `front` (a bundle ID) is the app in front. An app without a
/// profile, or no known app, gets the global settings.
pub fn resolve(s: &Settings, front: Option<&str>) -> Active {
    let mut out = s.clone();
    let Some(p) = front.and_then(|id| s.profiles.iter().find(|p| p.is_for(id))) else {
        return Active { settings: out, profile: None };
    };
    // A paused Haffa stays paused in every app.
    out.enabled = s.enabled && p.enabled;
    if p.corners.all().iter().any(Option::is_some) {
        // While corners are off globally, the ones this app doesn't set stay off.
        if !s.quick_mute {
            out.corners = Corners {
                top_left: CornerAction::Off,
                top_right: CornerAction::Off,
                bottom_left: CornerAction::Off,
                bottom_right: CornerAction::Off,
            };
        }
        out.quick_mute = true;
        for (to, own) in out.corners.all_mut().into_iter().zip(p.corners.all()) {
            *to = own.unwrap_or(*to);
        }
    }
    for (to, own) in [
        (&mut out.media_strip, p.media_strip),
        (&mut out.top_strip, p.top_strip),
        (&mut out.window_gestures, p.window_gestures),
        (&mut out.dock_gestures, p.dock_gestures),
    ] {
        *to = own.unwrap_or(*to);
    }
    let profile = InForce { bundle_id: p.bundle_id.clone(), name: p.name.clone(), enabled: p.enabled };
    Active { settings: out, profile: Some(profile) }
}

// ---------- the user's list ----------

impl Settings {
    /// Adds a profile, or replaces the one for `editing` (its bundle ID may change).
    pub fn put_profile(&mut self, editing: Option<&str>, profile: Profile) -> Result<(), Vec<Problem>> {
        let profile = profile.tidy();
        let mut problems = profile.problems();
        let at = editing.map(|id| self.profiles.iter().position(|p| p.is_for(id)));
        if at == Some(None) {
            problems.push(problem("bundleId", "This profile was deleted"));
        }
        let at = at.flatten();
        if self.profiles.iter().enumerate().any(|(i, p)| Some(i) != at && p.is_for(&profile.bundle_id)) {
            problems.push(problem("bundleId", "This app already has a profile"));
        }
        if editing.is_none() && self.profiles.len() >= MAX_PROFILES {
            problems.push(problem("bundleId", "There are too many profiles. Delete one first"));
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        match at {
            Some(i) => self.profiles[i] = profile,
            None => self.profiles.push(profile),
        }
        Ok(())
    }

    pub fn remove_profile(&mut self, bundle_id: &str) {
        self.profiles.retain(|p| !p.is_for(bundle_id));
    }

    /// Adds an export's profiles. An app that already has one keeps it. `links` maps the
    /// file's action ids to the ones those actions have here, `None` for an action the import
    /// didn't add. A corner only ever gets an action through it: an id in the file says nothing
    /// about this Mac's own actions, so any other id leaves the corner doing nothing.
    pub(crate) fn import_profiles(&mut self, profiles: Vec<serde_json::Value>, links: &HashMap<u32, Option<u32>>, out: &mut Imported) {
        for (i, v) in profiles.into_iter().enumerate() {
            let Ok(mut p) = serde_json::from_value::<Profile>(v).map(Profile::tidy) else {
                out.skipped.push(format!("App profile {}: Haffa can't read it", i + 1));
                continue;
            };
            let name: String = p.name.chars().take(MAX_NAME).collect();
            let mut unlinked = Vec::new();
            for (corner, at) in p.corners.all_mut().into_iter().zip(CORNER_NAMES) {
                if let Some(CornerAction::Custom(id)) = *corner {
                    *corner = Some(match links.get(&id).copied().flatten() {
                        Some(id) => CornerAction::Custom(id),
                        None => {
                            unlinked.push(format!("{name}: the {at} corner does nothing for now, because its action wasn't added"));
                            CornerAction::Off
                        }
                    });
                }
            }
            match self.put_profile(None, p) {
                Ok(()) => {
                    out.profiles += 1;
                    out.notes.extend(unlinked);
                }
                Err(p) => out.skipped.push(format!("{name}: {}", p[0].message)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::custom::{Draft, Kind};

    const SAFARI: &str = "com.apple.Safari";

    fn profile(id: &str) -> Profile {
        serde_json::from_value(serde_json::json!({ "bundleId": id })).unwrap()
    }
    fn with(p: Profile) -> Settings {
        Settings { profiles: vec![p], ..Settings::default() }
    }
    /// Everything a profile can change.
    fn gestures(s: &Settings) -> (bool, bool, Corners, [bool; 4]) {
        (s.enabled, s.quick_mute, s.corners, [s.media_strip, s.top_strip, s.window_gestures, s.dock_gestures])
    }
    fn app(name: &str) -> Draft {
        Draft { name: name.into(), kind: Kind::App { app: name.into() } }
    }
    fn shell() -> Draft {
        Draft { name: "Shell".into(), kind: Kind::Shell { command: "echo hi".into() } }
    }
    fn fields(r: Result<(), Vec<Problem>>) -> Vec<&'static str> {
        r.unwrap_err().into_iter().map(|p| p.field).collect()
    }

    // ---------- resolution ----------

    #[test]
    fn the_app_in_front_uses_its_profile() {
        let mut p = profile(SAFARI);
        p.corners.top_right = Some(CornerAction::Spotlight);
        p.media_strip = Some(false);
        let s = with(p);
        let a = resolve(&s, Some(SAFARI));
        assert_eq!(a.settings.corners.top_right, CornerAction::Spotlight);
        assert!(!a.settings.media_strip);
        assert_eq!(a.profile.unwrap().bundle_id, SAFARI);
        assert!(resolve(&s, Some("com.apple.safari")).profile.is_some(), "case doesn't matter");
    }

    #[test]
    fn any_other_app_falls_back_to_the_global_settings() {
        let mut p = profile(SAFARI);
        p.enabled = false;
        let s = with(p);
        for front in [None, Some(""), Some("com.apple.mail"), Some("com.apple.Safari.helper"), Some("com.apple")] {
            let a = resolve(&s, front);
            assert_eq!(gestures(&a.settings), gestures(&s), "{front:?}");
            assert_eq!(a.profile, None);
        }
    }

    #[test]
    fn what_a_profile_leaves_alone_follows_the_global_settings() {
        let mut p = profile(SAFARI);
        p.corners.top_left = Some(CornerAction::LockScreen);
        let mut s = with(p);
        s.corners.bottom_left = CornerAction::Spotlight;
        s.top_strip = false;
        s.sensitivity = 1.25;
        let a = resolve(&s, Some(SAFARI)).settings;
        assert_eq!(a.corners.all(), [CornerAction::LockScreen, CornerAction::Mute, CornerAction::Spotlight, CornerAction::Off]);
        assert!(!a.top_strip);
        assert_eq!(a.sensitivity, 1.25);

        // An empty profile changes nothing at all.
        let s = with(profile(SAFARI));
        assert_eq!(gestures(&resolve(&s, Some(SAFARI)).settings), gestures(&s));
    }

    #[test]
    fn a_profile_can_switch_haffa_off_in_one_app() {
        let mut p = profile(SAFARI);
        p.enabled = false;
        let s = with(p);
        assert!(!resolve(&s, Some(SAFARI)).settings.enabled);
        assert!(resolve(&s, None).settings.enabled);
    }

    #[test]
    fn a_paused_haffa_stays_paused_in_every_app() {
        let s = Settings { enabled: false, ..with(profile(SAFARI)) };
        assert!(!resolve(&s, Some(SAFARI)).settings.enabled);
    }

    #[test]
    fn a_profile_can_use_corners_that_are_off_everywhere_else() {
        let mut p = profile(SAFARI);
        p.corners.bottom_right = Some(CornerAction::Screenshot);
        let s = Settings { quick_mute: false, ..with(p) };
        let a = resolve(&s, Some(SAFARI)).settings;
        assert!(a.quick_mute);
        // The global top right corner (mute) is off with the rest, and stays off here.
        assert_eq!(a.corners.all(), [CornerAction::Off, CornerAction::Off, CornerAction::Off, CornerAction::Screenshot]);
    }

    #[test]
    fn a_corner_can_do_nothing_in_one_app() {
        let mut p = profile(SAFARI);
        p.corners.top_right = Some(CornerAction::Off);
        assert_eq!(resolve(&with(p), Some(SAFARI)).settings.corners.top_right, CornerAction::Off);
    }

    // ---------- the list ----------

    #[test]
    fn profiles_are_added_edited_and_deleted() {
        let mut s = Settings::default();
        s.put_profile(None, profile(" com.apple.Safari ")).unwrap();
        assert_eq!((s.profiles[0].bundle_id.as_str(), s.profiles[0].name.as_str()), (SAFARI, SAFARI), "trimmed, named by its ID");
        assert_eq!(fields(s.put_profile(None, profile("COM.apple.safari"))), ["bundleId"], "one per app");

        s.put_profile(None, profile("com.apple.mail")).unwrap();
        assert_eq!(fields(s.put_profile(Some("com.apple.mail"), profile(SAFARI))), ["bundleId"]);
        s.put_profile(Some(SAFARI), Profile { enabled: false, ..profile(SAFARI) }).unwrap();
        assert!(!s.profiles[0].enabled);
        s.put_profile(Some(SAFARI), profile("com.apple.Notes")).unwrap();
        assert_eq!(s.profiles.len(), 2);

        s.remove_profile("com.apple.notes");
        assert_eq!(s.profiles.len(), 1);
        assert_eq!(fields(s.put_profile(Some("com.apple.Notes"), profile("com.apple.Notes"))), ["bundleId"], "already deleted");
    }

    #[test]
    fn bad_profiles_are_refused() {
        let mut s = Settings::default();
        for id in ["", "  ", "com apple", "com.apple.Safari\n x", "/Applications/Safari.app", "<b>", &"x".repeat(156), HAFFA_ID] {
            assert_eq!(fields(s.put_profile(None, profile(id))), ["bundleId"], "{id}");
        }
        assert_eq!(fields(s.put_profile(None, Profile { name: "x".repeat(61), ..profile(SAFARI) })), ["name"]);
        assert!(s.profiles.is_empty());
        for i in 0..MAX_PROFILES {
            s.put_profile(None, profile(&format!("app.n{i}"))).unwrap();
        }
        assert!(s.put_profile(None, profile(SAFARI)).is_err());
    }

    #[test]
    fn deleting_an_action_clears_it_from_profiles_too() {
        let mut s = Settings::default();
        let id = s.put_action(None, app("Safari")).unwrap();
        let mut p = profile(SAFARI);
        p.corners.top_left = Some(CornerAction::Custom(id));
        p.corners.top_right = Some(CornerAction::Custom(id + 1));
        s.put_profile(None, p).unwrap();
        assert_eq!(s.put_action(None, app("Mail")), Ok(id + 2), "an id a profile still uses is never handed out");
        s.remove_action(id);
        assert_eq!(s.profiles[0].corners.top_left, Some(CornerAction::Off));
        assert_eq!(s.profiles[0].corners.top_right, Some(CornerAction::Custom(id + 1)));
    }

    // ---------- export and import ----------

    #[test]
    fn profiles_travel_with_the_actions_they_use() {
        let mut from = Settings::default();
        from.put_action(None, app("Safari")).unwrap();
        let mail = from.put_action(None, app("Mail")).unwrap();
        let mut p = profile(SAFARI);
        p.corners.top_left = Some(CornerAction::Custom(mail));
        p.corners.top_right = Some(CornerAction::LockScreen);
        p.top_strip = Some(false);
        from.put_profile(None, p.clone()).unwrap();

        // Here the same ids already belong to other actions.
        let mut to = Settings::default();
        to.put_action(None, app("Notes")).unwrap();
        to.put_action(None, app("Music")).unwrap();
        let r = to.import_actions(&from.export_actions()).unwrap();
        assert_eq!((r.added, r.profiles, r.skipped.len(), r.notes.len()), (2, 1, 0, 0));
        let Some(CornerAction::Custom(id)) = to.profiles[0].corners.top_left else { panic!("{:?}", to.profiles) };
        assert_eq!(to.custom_actions.iter().find(|a| a.id == id).unwrap().draft, app("Mail"));
        assert_eq!(to.profiles[0].corners.top_right, Some(CornerAction::LockScreen));
        assert_eq!(to.profiles[0].top_strip, Some(false));

        // Again: the actions are found, and the profile that is already there is kept.
        to.profiles[0].enabled = false;
        let r = to.import_actions(&from.export_actions()).unwrap();
        assert_eq!((r.added, r.profiles, r.skipped.len()), (0, 0, 3));
        assert!(to.profiles.len() == 1 && !to.profiles[0].enabled);
    }

    #[test]
    fn an_imported_profile_never_gets_a_held_back_action_or_one_of_your_own() {
        let json = serde_json::json!({
            "haffaActions": 2,
            "actions": [{ "id": 5, "name": "Shell", "type": "shell", "command": "echo hi" }],
            "profiles": [{ "bundleId": SAFARI, "corners": { "topLeft": "custom:5", "topRight": "custom:1" } }]
        })
        .to_string();
        // Also when the very same command is already here: putting it on a corner is the user's call.
        for has_it in [false, true] {
            let mut s = Settings { allow_shell: true, ..Settings::default() };
            let mine = if has_it { shell() } else { app("Mine") };
            assert_eq!(s.put_action(None, mine), Ok(1));
            let r = s.import_actions(&json).unwrap();
            assert_eq!(r.held.len(), usize::from(!has_it));
            assert_eq!((r.profiles, r.notes.len()), (1, 2), "{r:?}");
            assert_eq!(s.profiles[0].corners.top_left, Some(CornerAction::Off));
            assert_eq!(s.profiles[0].corners.top_right, Some(CornerAction::Off));
        }
    }

    #[test]
    fn unusable_profiles_in_an_import_are_skipped() {
        let mut s = Settings::default();
        let json = r#"{"haffaActions":2,"actions":[],"profiles":[42,{"bundleId":"not an id"},{"bundleId":"com.apple.mail"}]}"#;
        let r = s.import_actions(json).unwrap();
        assert_eq!((r.profiles, r.skipped.len()), (1, 2), "{r:?}");
    }

    #[test]
    fn a_slice_3_export_still_imports() {
        let mut s = Settings::default();
        let r = s.import_actions(r#"{"haffaActions":1,"actions":[{"name":"Mail","type":"app","app":"Mail"}]}"#).unwrap();
        assert_eq!((r.added, r.profiles), (1, 0));
    }
}
