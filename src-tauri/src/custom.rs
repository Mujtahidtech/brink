//! Custom actions: what the user can assign to a corner besides the built-in ones. Everything
//! here is pure (no macOS calls), so validation, import and the mapping from a corner to what
//! runs are all unit-tested. `mac/actions.rs` carries out the `Plan` this module returns.

use crate::settings::{CornerAction, Settings};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

const MAX_NAME: usize = 60;
const MAX_ACTIONS: usize = 100;
const MAX_IMPORT_BYTES: usize = 256 * 1024;
/// Version of the exported JSON. 1: actions only (Slice 3). 2: actions have ids, and app profiles
/// refer to them.
const EXPORT_VERSION: u32 = 2;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Mod {
    Control,
    Option,
    Shift,
    Command,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Kind {
    /// A macOS Shortcut, by name.
    Shortcut {
        shortcut: String,
    },
    /// An app, by name ("Safari") or full path.
    App {
        app: String,
    },
    Url {
        url: String,
    },
    /// One key with modifiers. `key` is the physical key's web name ("KeyK", "ArrowUp").
    Keys {
        key: String,
        #[serde(default)]
        mods: Vec<Mod>,
    },
    /// Runs only while `Settings::allow_shell` is on.
    Shell {
        command: String,
    },
}

/// An action as the panel or an import file describes it, before it has an id.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Draft {
    pub name: String,
    #[serde(flatten)]
    pub kind: Kind,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomAction {
    pub id: u32,
    #[serde(flatten)]
    pub draft: Draft,
}

/// Something wrong with one field, shown next to it in the panel.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Problem {
    pub field: &'static str,
    /// What is wrong, by name. The panel has the words (`problem.<code>` in ui/i18n).
    pub code: &'static str,
}

pub(crate) fn problem(field: &'static str, code: &'static str) -> Problem {
    Problem { field, code }
}

impl Draft {
    fn trimmed(mut self) -> Self {
        let text = match &mut self.kind {
            Kind::Shortcut { shortcut: t }
            | Kind::App { app: t }
            | Kind::Url { url: t }
            | Kind::Keys { key: t, .. }
            | Kind::Shell { command: t } => t,
        };
        *text = text.trim().to_string();
        self.name = self.name.trim().to_string();
        self
    }

    /// Whether an import must leave this for the user to read and add. Shell commands can do
    /// anything, and an app's own address scheme can make that app act (run a Shortcut, send
    /// something). Web and mail addresses only open a page or a draft.
    fn needs_confirming(&self) -> bool {
        match &self.kind {
            Kind::Shell { .. } => true,
            Kind::Url { url } => {
                let scheme = url.split(':').next().unwrap_or("").to_ascii_lowercase();
                !matches!(scheme.as_str(), "http" | "https" | "mailto")
            }
            Kind::Shortcut { .. } | Kind::App { .. } | Kind::Keys { .. } => false,
        }
    }

    /// Everything wrong with the action. Empty: it can be saved and run. A Shortcut that
    /// doesn't exist (yet) is allowed; the panel only warns about it.
    pub fn problems(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        if self.name.trim().is_empty() {
            out.push(problem("name", "nameEmpty"));
        } else if self.name.chars().count() > MAX_NAME {
            out.push(problem("name", "nameTooLong"));
        } else if self.name.chars().any(char::is_control) {
            out.push(problem("name", "nameLineBreak"));
        }
        let (field, wrong) = match &self.kind {
            Kind::Shortcut { shortcut } => ("shortcut", line_problem(shortcut, "shortcutEmpty")),
            Kind::App { app } => ("app", app_problem(app)),
            Kind::Url { url } => ("url", url_problem(url)),
            Kind::Keys { key, .. } if key.is_empty() => ("key", Some("keyEmpty")),
            Kind::Keys { key, .. } => ("key", key_code(key).is_none().then_some("keyUnknown")),
            Kind::Shell { command } if command.trim().is_empty() => ("command", Some("commandEmpty")),
            Kind::Shell { command } => ("command", command.contains('\0').then_some("commandInvalid")),
        };
        out.extend(wrong.map(|m| problem(field, m)));
        out
    }
}

fn line_problem(text: &str, empty: &'static str) -> Option<&'static str> {
    if text.trim().is_empty() {
        Some(empty)
    } else if text.chars().any(char::is_control) {
        Some("lineBreak")
    } else {
        None
    }
}

fn app_problem(app: &str) -> Option<&'static str> {
    line_problem(app, "appEmpty").or_else(|| {
        // A path must lead to an app: `open -a` would also start scripts and bare programs.
        let is_app = app.starts_with('/') && app.trim_end_matches('/').to_ascii_lowercase().ends_with(".app");
        (app.contains('/') && !is_app).then_some("appPath")
    })
}

fn url_problem(url: &str) -> Option<&'static str> {
    const BAD: Option<&str> = Some("urlInvalid");
    if url.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return BAD;
    }
    let Some((scheme, rest)) = url.split_once(':') else { return BAD };
    let scheme = scheme.to_ascii_lowercase();
    let valid =
        scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    if !valid || rest.is_empty() {
        return BAD;
    }
    match scheme.as_str() {
        // Opening a file can run it, which would go around the shell command switch.
        "file" | "javascript" | "data" => Some("urlKind"),
        "http" | "https" => {
            let host = rest.strip_prefix("//").map(|r| r.split(['/', '?', '#']).next().unwrap_or(""));
            match host {
                Some(h) if !h.is_empty() && !h.starts_with(':') => None,
                _ => BAD,
            }
        }
        _ => None,
    }
}

// ---------- the user's list ----------

impl Settings {
    /// Adds an action, or replaces the one with `id`. Returns its id.
    pub fn put_action(&mut self, id: Option<u32>, draft: Draft) -> Result<u32, Vec<Problem>> {
        let draft = draft.trimmed();
        let mut problems = draft.problems();
        if matches!(draft.kind, Kind::Shell { .. }) && !self.allow_shell {
            problems.push(problem("command", "shellOff"));
        }
        if id.is_none() && self.custom_actions.len() >= MAX_ACTIONS {
            problems.push(problem("name", "actionsFull"));
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        if let Some(id) = id {
            let Some(a) = self.custom_actions.iter_mut().find(|a| a.id == id) else {
                return Err(vec![problem("name", "actionDeleted")]);
            };
            a.draft = draft;
            return Ok(id);
        }
        let id = self.next_action_id();
        self.custom_actions.push(CustomAction { id, draft });
        Ok(id)
    }

    /// Ids a corner still points at, here or in a profile, are skipped too, so a new action
    /// never lands on a corner by accident.
    pub(crate) fn next_action_id(&self) -> u32 {
        let in_profiles = self.profiles.iter().flat_map(|p| p.corners.all()).flatten();
        let in_corners = self.corners.all().into_iter().chain(in_profiles).filter_map(|a| match a {
            CornerAction::Custom(id) => Some(id),
            _ => None,
        });
        let taken: Vec<u32> = self.custom_actions.iter().map(|a| a.id).chain(in_corners).collect();
        (1..).find(|id| !taken.contains(id)).unwrap_or(u32::MAX)
    }

    /// Deletes an action. Corners that ran it do nothing from now on.
    pub fn remove_action(&mut self, id: u32) {
        self.custom_actions.retain(|a| a.id != id);
        for c in self.corners.all_mut() {
            if *c == CornerAction::Custom(id) {
                *c = CornerAction::Off;
            }
        }
        for c in self.profiles.iter_mut().flat_map(|p| p.corners.all_mut()) {
            if *c == Some(CornerAction::Custom(id)) {
                *c = Some(CornerAction::Off);
            }
        }
    }

    /// The user's actions and app profiles, as JSON.
    pub fn export_actions(&self) -> String {
        let file = serde_json::json!({ "haffaActions": EXPORT_VERSION, "actions": self.custom_actions, "profiles": self.profiles });
        serde_json::to_string_pretty(&file).unwrap_or_default()
    }

    /// Adds the actions and app profiles in an exported file. Shell commands (whatever `allow_shell` says) and
    /// addresses with an app's own scheme are never added here: they come back in
    /// `Imported::held`, and each one has to be read and added by the user (through
    /// `put_action`).
    pub fn import_actions(&mut self, json: &str) -> Result<Imported, &'static str> {
        #[derive(Deserialize)]
        struct File {
            #[serde(rename = "haffaActions")]
            version: u32,
            actions: Vec<serde_json::Value>,
            #[serde(default)]
            profiles: Vec<serde_json::Value>,
        }
        if json.len() > MAX_IMPORT_BYTES {
            return Err("importTooLong");
        }
        let file: File = serde_json::from_str(json).map_err(|_| "importInvalid")?;
        if file.version > EXPORT_VERSION {
            return Err("importNewer");
        }
        let mut out = Imported::default();
        // The file's action ids, and what they are here (see `import_profiles`).
        let mut links: HashMap<u32, Option<u32>> = HashMap::new();
        for (i, v) in file.actions.into_iter().enumerate() {
            let name: Option<String> = v.get("name").and_then(|n| n.as_str()).map(|n| n.chars().take(MAX_NAME).collect());
            let skip = |code| Skipped { kind: "action", number: i + 1, name: name.clone(), code };
            let file_id = v.get("id").and_then(|n| n.as_u64()).and_then(|n| u32::try_from(n).ok());
            let mut here = None;
            let Ok(draft) = serde_json::from_value::<Draft>(v).map(Draft::trimmed) else {
                out.skipped.push(skip("actionUnknown"));
                continue;
            };
            if let Some(a) = self.custom_actions.iter().find(|a| a.draft == draft) {
                here = (!draft.needs_confirming()).then_some(a.id);
                out.skipped.push(skip("actionDuplicate"));
            } else if let Some(p) = draft.problems().first() {
                out.skipped.push(skip(p.code));
            } else if draft.needs_confirming() {
                out.held.push(draft);
            } else {
                match self.put_action(None, draft) {
                    Ok(id) => {
                        out.added += 1;
                        here = Some(id);
                    }
                    Err(p) => out.skipped.push(skip(p[0].code)),
                }
            }
            if let Some(id) = file_id {
                links.entry(id).or_insert(here);
            }
        }
        self.import_profiles(file.profiles, &links, &mut out);
        Ok(out)
    }
}

/// An entry of an import that was left out.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Skipped {
    /// "action" or "profile".
    pub kind: &'static str,
    /// Its place in the file, from 1, for an entry without a name.
    pub number: usize,
    pub name: Option<String>,
    /// Why, by name, like `Problem::code`.
    pub code: &'static str,
}

/// A corner of an imported profile that does nothing, because its action wasn't added.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Unlinked {
    /// The profile's name.
    pub name: String,
    pub corner: &'static str,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct Imported {
    pub added: usize,
    /// Left out for the user to confirm one by one (see `Draft::needs_confirming`).
    pub held: Vec<Draft>,
    /// Other entries that were left out.
    pub skipped: Vec<Skipped>,
    /// App profiles added.
    pub profiles: usize,
    /// What the user should know about the added profiles, one line each.
    pub notes: Vec<Unlinked>,
}

// ---------- from a corner to what runs ----------

/// How long an action may run before it is stopped.
const LIMIT: Duration = Duration::from_secs(60);
/// Shortcuts can wait for the user, to pick a file or answer a question.
const SHORTCUT_LIMIT: Duration = Duration::from_secs(600);

/// What to do for a custom action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Start a program, and stop it if it is still going after `limit`. Arguments go to it as
    /// they are, never through a shell.
    Exec { program: &'static str, args: Vec<String>, limit: Duration },
    /// Press a key: macOS key code and event flags.
    Press { code: u16, flags: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolved {
    BuiltIn(CornerAction),
    Custom {
        id: u32,
        plan: Plan,
    },
    /// Do nothing, and log why.
    Nothing(String),
}

/// What a corner's action means with these settings. A deleted, broken or switched-off action
/// resolves to nothing.
pub fn resolve(action: CornerAction, s: &Settings) -> Resolved {
    let CornerAction::Custom(id) = action else { return Resolved::BuiltIn(action) };
    let Some(a) = s.custom_actions.iter().find(|a| a.id == id) else {
        return Resolved::Nothing(format!("custom action {id} no longer exists"));
    };
    // Settings can be edited by hand: check again what the panel checked when saving.
    if let Some(p) = a.draft.problems().first() {
        return Resolved::Nothing(format!("custom action {id} isn't valid ({}: {})", p.field, p.code));
    }
    let plan = match &a.draft.kind {
        // `--`: a name starting with a dash is still a name.
        Kind::Shortcut { shortcut } => exec("/usr/bin/shortcuts", &["run", "--", shortcut], SHORTCUT_LIMIT),
        Kind::App { app } => exec("/usr/bin/open", &["-a", app], LIMIT),
        Kind::Url { url } => exec("/usr/bin/open", &[url], LIMIT),
        Kind::Keys { key, mods } => match key_code(key) {
            Some((code, extra)) => Plan::Press { code, flags: mods.iter().fold(extra, |f, m| f | mod_flag(*m)) },
            None => return Resolved::Nothing(format!("custom action {id} has an unknown key")),
        },
        Kind::Shell { .. } if !s.allow_shell => {
            return Resolved::Nothing(format!("custom action {id} is a shell command, and those are off"));
        }
        // A login shell, so commands installed by Homebrew and the like are found.
        Kind::Shell { command } => exec("/bin/zsh", &["-lc", command], LIMIT),
    };
    Resolved::Custom { id, plan }
}

fn exec(program: &'static str, args: &[&str], limit: Duration) -> Plan {
    Plan::Exec { program, args: args.iter().map(|a| a.to_string()).collect(), limit }
}

// CGEventFlags.
const SHIFT: u64 = 0x0002_0000;
const CONTROL: u64 = 0x0004_0000;
const OPTION: u64 = 0x0008_0000;
const COMMAND: u64 = 0x0010_0000;
const NUMPAD: u64 = 0x0020_0000;
const FN: u64 = 0x0080_0000;

fn mod_flag(m: Mod) -> u64 {
    match m {
        Mod::Control => CONTROL,
        Mod::Option => OPTION,
        Mod::Shift => SHIFT,
        Mod::Command => COMMAND,
    }
}

/// The macOS key code for a web key name, and the flags a real press of that key carries
/// (macOS only takes Control-arrow and friends as shortcuts when those are set).
fn key_code(name: &str) -> Option<(u16, u64)> {
    const ARROW: u64 = NUMPAD | FN;
    Some(match name {
        "KeyA" => (0, 0),
        "KeyS" => (1, 0),
        "KeyD" => (2, 0),
        "KeyF" => (3, 0),
        "KeyH" => (4, 0),
        "KeyG" => (5, 0),
        "KeyZ" => (6, 0),
        "KeyX" => (7, 0),
        "KeyC" => (8, 0),
        "KeyV" => (9, 0),
        "IntlBackslash" => (10, 0),
        "KeyB" => (11, 0),
        "KeyQ" => (12, 0),
        "KeyW" => (13, 0),
        "KeyE" => (14, 0),
        "KeyR" => (15, 0),
        "KeyY" => (16, 0),
        "KeyT" => (17, 0),
        "Digit1" => (18, 0),
        "Digit2" => (19, 0),
        "Digit3" => (20, 0),
        "Digit4" => (21, 0),
        "Digit6" => (22, 0),
        "Digit5" => (23, 0),
        "Equal" => (24, 0),
        "Digit9" => (25, 0),
        "Digit7" => (26, 0),
        "Minus" => (27, 0),
        "Digit8" => (28, 0),
        "Digit0" => (29, 0),
        "BracketRight" => (30, 0),
        "KeyO" => (31, 0),
        "KeyU" => (32, 0),
        "BracketLeft" => (33, 0),
        "KeyI" => (34, 0),
        "KeyP" => (35, 0),
        "Enter" => (36, 0),
        "KeyL" => (37, 0),
        "KeyJ" => (38, 0),
        "Quote" => (39, 0),
        "KeyK" => (40, 0),
        "Semicolon" => (41, 0),
        "Backslash" => (42, 0),
        "Comma" => (43, 0),
        "Slash" => (44, 0),
        "KeyN" => (45, 0),
        "KeyM" => (46, 0),
        "Period" => (47, 0),
        "Tab" => (48, 0),
        "Space" => (49, 0),
        "Backquote" => (50, 0),
        "Backspace" => (51, 0),
        "Escape" => (53, 0),
        "F17" => (64, FN),
        "F18" => (79, FN),
        "F19" => (80, FN),
        "F20" => (90, FN),
        "F5" => (96, FN),
        "F6" => (97, FN),
        "F7" => (98, FN),
        "F3" => (99, FN),
        "F8" => (100, FN),
        "F9" => (101, FN),
        "F11" => (103, FN),
        "F13" => (105, FN),
        "F16" => (106, FN),
        "F14" => (107, FN),
        "F10" => (109, FN),
        "F12" => (111, FN),
        "F15" => (113, FN),
        "Home" => (115, FN),
        "PageUp" => (116, FN),
        "Delete" => (117, FN),
        "F4" => (118, FN),
        "End" => (119, FN),
        "F2" => (120, FN),
        "PageDown" => (121, FN),
        "F1" => (122, FN),
        "ArrowLeft" => (123, ARROW),
        "ArrowRight" => (124, ARROW),
        "ArrowDown" => (125, ARROW),
        "ArrowUp" => (126, ARROW),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Corners;

    fn draft(name: &str, kind: Kind) -> Draft {
        Draft { name: name.into(), kind }
    }
    fn shortcut(n: &str) -> Draft {
        draft("Run it", Kind::Shortcut { shortcut: n.into() })
    }
    fn app(a: &str) -> Draft {
        draft("App", Kind::App { app: a.into() })
    }
    fn url(u: &str) -> Draft {
        draft("Site", Kind::Url { url: u.into() })
    }
    fn keys(key: &str, mods: &[Mod]) -> Draft {
        draft("Keys", Kind::Keys { key: key.into(), mods: mods.to_vec() })
    }
    fn shell(c: &str) -> Draft {
        draft("Shell", Kind::Shell { command: c.into() })
    }
    fn with(d: Draft, allow_shell: bool) -> Settings {
        Settings { allow_shell, custom_actions: vec![CustomAction { id: 7, draft: d }], ..Settings::default() }
    }
    fn plan(d: Draft) -> Plan {
        match resolve(CornerAction::Custom(7), &with(d, true)) {
            Resolved::Custom { id: 7, plan } => plan,
            other => panic!("{other:?}"),
        }
    }
    fn fields(d: &Draft) -> Vec<&'static str> {
        d.problems().into_iter().map(|p| p.field).collect()
    }

    // ---------- mapping ----------

    #[test]
    fn built_in_actions_pass_through() {
        assert_eq!(resolve(CornerAction::LockScreen, &Settings::default()), Resolved::BuiltIn(CornerAction::LockScreen));
    }

    #[test]
    fn a_shortcut_runs_by_name() {
        assert_eq!(
            plan(shortcut("Start Focus; rm -rf /")),
            exec("/usr/bin/shortcuts", &["run", "--", "Start Focus; rm -rf /"], SHORTCUT_LIMIT)
        );
        assert_eq!(plan(shortcut("--help")), exec("/usr/bin/shortcuts", &["run", "--", "--help"], SHORTCUT_LIMIT));
    }

    #[test]
    fn an_app_or_address_opens() {
        assert_eq!(plan(app("Visual Studio Code")), exec("/usr/bin/open", &["-a", "Visual Studio Code"], LIMIT));
        assert_eq!(plan(url("https://example.com/a?b=c&d")), exec("/usr/bin/open", &["https://example.com/a?b=c&d"], LIMIT));
    }

    #[test]
    fn a_key_combo_is_pressed_with_its_modifiers() {
        assert_eq!(plan(keys("KeyK", &[Mod::Command, Mod::Shift])), Plan::Press { code: 40, flags: COMMAND | SHIFT });
        // Control-left switches desktops only with the flags a real arrow key has.
        assert_eq!(plan(keys("ArrowLeft", &[Mod::Control])), Plan::Press { code: 123, flags: CONTROL | NUMPAD | FN });
        assert_eq!(plan(keys("F5", &[Mod::Option])), Plan::Press { code: 96, flags: OPTION | FN });
    }

    #[test]
    fn key_codes_are_all_different() {
        let names = ["Enter", "Tab", "Space", "Backspace", "Escape", "Home", "End", "PageUp", "PageDown", "Delete", "Minus", "Equal"]
            .into_iter()
            .map(String::from)
            .chain(('A'..='Z').map(|c| format!("Key{c}")))
            .chain((0..=9).map(|d| format!("Digit{d}")))
            .chain((1..=20).map(|n| format!("F{n}")))
            .chain(["Left", "Right", "Up", "Down"].map(|a| format!("Arrow{a}")));
        let mut codes: Vec<u16> = names.map(|n| key_code(&n).unwrap_or_else(|| panic!("{n}")).0).collect();
        let n = codes.len();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), n);
    }

    #[test]
    fn a_shell_command_runs_only_while_switched_on() {
        assert_eq!(plan(shell("echo hi")), exec("/bin/zsh", &["-lc", "echo hi"], LIMIT));
        assert!(matches!(resolve(CornerAction::Custom(7), &with(shell("echo hi"), false)), Resolved::Nothing(_)));
        assert!(!Settings::default().allow_shell, "off unless the user turns it on");
    }

    #[test]
    fn a_deleted_action_does_nothing() {
        assert!(matches!(resolve(CornerAction::Custom(99), &with(app("Safari"), true)), Resolved::Nothing(_)));
    }

    #[test]
    fn a_hand_edited_broken_action_does_nothing() {
        for d in [url("file:///tmp/run.command"), keys("Nope", &[]), shortcut(""), app("/tmp/run.sh")] {
            assert!(matches!(resolve(CornerAction::Custom(7), &with(d, true)), Resolved::Nothing(_)));
        }
    }

    // ---------- validation ----------

    #[test]
    fn good_actions_have_no_problems() {
        for d in [
            shortcut("Not made yet"),
            app("Safari"),
            app("/Applications/Safari.app"),
            app("/Applications/Safari.app/"),
            url("https://example.com"),
            url("HTTP://localhost:3000/x"),
            url("mailto:a@example.com"),
            url("raycast://confetti"),
            keys("Space", &[]),
            shell("echo one\necho two"),
        ] {
            assert_eq!(d.problems(), vec![], "{d:?}");
        }
    }

    #[test]
    fn each_mistake_is_reported_on_its_field() {
        assert_eq!(fields(&draft("  ", Kind::App { app: "Safari".into() })), ["name"]);
        assert_eq!(fields(&draft(&"x".repeat(61), Kind::App { app: "Safari".into() })), ["name"]);
        assert_eq!(fields(&draft("", Kind::Url { url: "nope".into() })), ["name", "url"]);
        assert_eq!(fields(&shortcut(" ")), ["shortcut"]);
        assert_eq!(fields(&app("")), ["app"]);
        assert_eq!(fields(&app("bin/tool")), ["app"]);
        assert_eq!(fields(&app("/bin/sh")), ["app"]);
        assert_eq!(fields(&keys("", &[])), ["key"]);
        assert_eq!(fields(&keys("MediaPlay", &[])), ["key"]);
        assert_eq!(fields(&shell(" ")), ["command"]);
    }

    #[test]
    fn bad_addresses_are_refused() {
        for u in
            ["", "example.com", "https://", "https:example.com", "https://:80", "https://a b.com", "://x", "1a:b", "-a:Safari", "mailto:"]
        {
            assert_eq!(fields(&url(u)), ["url"], "{u}");
        }
        for u in ["file:///Applications/x.command", "FILE:///x", "javascript:alert(1)", "data:text/html,x"] {
            assert_eq!(fields(&url(u)), ["url"], "{u}");
        }
    }

    // ---------- the list ----------

    #[test]
    fn actions_are_added_edited_and_deleted() {
        let mut s = Settings::default();
        let a = s.put_action(None, app("  Safari ")).unwrap();
        let b = s.put_action(None, url("https://example.com")).unwrap();
        assert_ne!(a, b);
        assert_eq!(s.custom_actions[0].draft, app("Safari"), "trimmed");

        s.put_action(Some(a), app("Mail")).unwrap();
        assert_eq!(s.custom_actions.len(), 2);
        assert_eq!(s.custom_actions[0].draft, app("Mail"));

        s.corners = Corners { top_left: CornerAction::Custom(a), bottom_left: CornerAction::Custom(b), ..Corners::default() };
        s.remove_action(a);
        assert_eq!(s.corners.top_left, CornerAction::Off);
        assert_eq!(s.corners.bottom_left, CornerAction::Custom(b));
        assert!(s.put_action(Some(a), app("Mail")).is_err(), "editing a deleted action");
    }

    #[test]
    fn a_new_action_never_takes_an_id_a_corner_still_uses() {
        let mut s = Settings { corners: Corners { top_left: CornerAction::Custom(1), ..Corners::default() }, ..Settings::default() };
        assert_eq!(s.put_action(None, app("Safari")), Ok(2));
    }

    #[test]
    fn invalid_actions_are_not_saved() {
        let mut s = Settings::default();
        assert!(s.put_action(None, url("nope")).is_err());
        assert!(s.custom_actions.is_empty());
    }

    #[test]
    fn shell_commands_cant_be_saved_while_switched_off() {
        let mut s = Settings::default();
        assert_eq!(s.put_action(None, shell("echo hi")).unwrap_err()[0].field, "command");
        s.allow_shell = true;
        assert!(s.put_action(None, shell("echo hi")).is_ok());
    }

    // ---------- export and import ----------

    #[test]
    fn export_then_import_brings_everything_but_shell_commands() {
        let mut from = Settings { allow_shell: true, ..Settings::default() };
        for d in [shortcut("Focus"), app("Safari"), url("https://example.com"), keys("KeyK", &[Mod::Command]), shell("echo hi")] {
            from.put_action(None, d).unwrap();
        }
        let json = from.export_actions();

        let mut to = Settings::default();
        let r = to.import_actions(&json).unwrap();
        assert_eq!((r.added, r.held, r.skipped.len()), (4, vec![shell("echo hi")], 0));
        assert_eq!(to.custom_actions.len(), 4);
        assert!(!to.custom_actions.iter().any(|a| matches!(a.draft.kind, Kind::Shell { .. })));
        assert!(!to.allow_shell, "an import never turns shell commands on");
    }

    #[test]
    fn import_strips_shell_commands_even_when_they_are_switched_on() {
        let mut s = Settings { allow_shell: true, ..Settings::default() };
        let json = r#"{"haffaActions":1,"allowShell":true,"actions":[{"id":7,"name":"Shell","type":"shell","command":"echo hi"}]}"#;
        let r = s.import_actions(json).unwrap();
        assert_eq!(r.held, vec![shell("echo hi")]);
        assert!(s.custom_actions.is_empty());
        // Confirming it is an ordinary save, with every check that has.
        assert!(s.put_action(None, r.held[0].clone()).is_ok());
    }

    #[test]
    fn import_holds_back_addresses_that_drive_other_apps() {
        let mut s = Settings::default();
        let held = [
            "shortcuts://run-shortcut?name=x",
            "raycast://confetti",
            "x-apple.systempreferences:com.apple.Sound",
            "ssh://host",
            "HTTPX://a",
        ];
        let fine = ["https://example.com", "HTTP://example.com", "mailto:a@example.com"];
        let all: Vec<_> = held.iter().chain(&fine).map(|u| url(u)).collect();
        let r = s.import_actions(&serde_json::json!({ "haffaActions": 1, "actions": all }).to_string()).unwrap();
        assert_eq!(r.held, held.map(url));
        assert_eq!(s.custom_actions.iter().map(|a| a.draft.clone()).collect::<Vec<_>>(), fine.map(url));
        assert_eq!(r.added, 3);
        // Confirmed one by one.
        assert!(s.put_action(None, r.held[0].clone()).is_ok());
    }

    #[test]
    fn import_skips_what_it_cant_use_and_keeps_the_rest() {
        let mut s = Settings::default();
        s.put_action(None, app("Safari")).unwrap();
        let json = r#"{"haffaActions":1,"actions":[
            {"name":"App","type":"app","app":"Safari"},
            {"name":"Bad","type":"url","url":"file:///x.command"},
            {"name":"Future","type":"teleport"},
            42,
            {"name":"Good","type":"keys","key":"KeyK"}]}"#;
        let r = s.import_actions(json).unwrap();
        assert_eq!(r.added, 1);
        assert_eq!(r.skipped.len(), 4, "{:?}", r.skipped);
        assert_eq!(s.custom_actions.len(), 2);
    }

    #[test]
    fn import_refuses_anything_that_isnt_an_export() {
        let mut s = Settings::default();
        for bad in ["", "nope", "[]", r#"{"actions":[]}"#, r#"{"haffaActions":3,"actions":[]}"#] {
            assert!(s.import_actions(bad).is_err(), "{bad}");
        }
        assert!(s.import_actions(&" ".repeat(MAX_IMPORT_BYTES + 1)).is_err());
    }

    #[test]
    fn the_list_has_a_limit() {
        let mut s = Settings::default();
        for i in 0..MAX_ACTIONS {
            s.put_action(None, app(&format!("App {i}"))).unwrap();
        }
        assert!(s.put_action(None, app("One more")).is_err());
    }
}
