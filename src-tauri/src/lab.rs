//! Gesture lab: what the panel's live trackpad view shows. Turns engine frames into snapshots
//! for the panel, and nothing else: no file, no log, no history. Only the last snapshot's state
//! is kept, to tell when it changes. Pure, like the engine.

use crate::engine::{Contact, Engine, Phase, Status, ZoneRect};
use crate::settings::Settings;
use serde::Serialize;

/// At most this often while nothing but the fingers' positions changes.
const EVERY: f64 = 1.0 / 30.0;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Touch {
    pub id: i32,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Snapshot {
    /// 0..1, origin bottom-left, like the engine's.
    pub touches: Vec<Touch>,
    #[serde(flatten)]
    pub status: Status,
    /// The phase before this one, when it just changed.
    pub from: Option<Phase>,
    /// Where gestures start with the settings in force. The first one that holds a point wins.
    pub zones: Vec<ZoneRect>,
}

/// Decides which frames become snapshots. Exists only while the lab is on.
#[derive(Default)]
pub struct Lab {
    last: Option<Last>,
}

struct Last {
    status: Status,
    fingers: usize,
    at: f64,
}

impl Lab {
    /// After an engine frame. Every change of state or of the number of fingers is shown at
    /// once; plain movement about 30 times a second.
    pub fn frame(&mut self, contacts: &[Contact], now: f64, status: Status, s: &Settings) -> Option<Snapshot> {
        if let Some(l) = &self.last {
            if l.status == status && l.fingers == contacts.len() && (contacts.is_empty() || now - l.at < EVERY) {
                return None;
            }
        }
        Some(self.show(contacts, now, status, s))
    }

    /// After an engine tick: only when time alone changed the state. No frames come then, so
    /// no finger is down.
    pub fn tick(&mut self, now: f64, status: Status, s: &Settings) -> Option<Snapshot> {
        let changed = self.last.as_ref().is_some_and(|l| l.status != status);
        changed.then(|| self.show(&[], now, status, s))
    }

    /// The picture as it is, whatever was shown before: the lab was just switched on, or other
    /// settings came into force.
    pub fn show(&mut self, contacts: &[Contact], now: f64, status: Status, s: &Settings) -> Snapshot {
        let from = self.last.as_ref().map(|l| l.status.phase).filter(|p| *p != status.phase);
        self.last = Some(Last { status, fingers: contacts.len(), at: now });
        let touches = contacts.iter().map(|c| Touch { id: c.id, x: c.x, y: c.y }).collect();
        Snapshot { touches, status, from, zones: Engine::zones(s) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Mods;

    /// An engine and a lab watching it, as `mac/input.rs` connects them.
    struct Rig {
        engine: Engine,
        lab: Lab,
        s: Settings,
    }

    impl Rig {
        fn new(s: Settings) -> Self {
            Self { engine: Engine::new(), lab: Lab::default(), s }
        }
        fn frame(&mut self, t: f64, at: &[(f32, f32)]) -> Option<Snapshot> {
            let contacts: Vec<Contact> = at.iter().enumerate().map(|(i, (x, y))| Contact { id: i as i32 + 1, x: *x, y: *y }).collect();
            self.engine.frame(&contacts, t, Mods::default(), &self.s);
            self.lab.frame(&contacts, t, self.engine.status(), &self.s)
        }
        fn tick(&mut self, t: f64) -> Option<Snapshot> {
            self.engine.tick(t, &self.s);
            self.lab.tick(t, self.engine.status(), &self.s)
        }
    }

    fn seen(s: Option<Snapshot>) -> (Phase, Option<&'static str>, Option<Phase>) {
        let s = s.expect("a snapshot");
        (s.status.phase, s.status.zone, s.from)
    }

    #[test]
    fn a_slide_shows_every_state_it_goes_through() {
        let mut r = Rig::new(Settings::default());
        assert_eq!(seen(r.frame(0.0, &[])), (Phase::Idle, None, None));
        assert_eq!(seen(r.frame(0.01, &[(0.98, 0.5)])), (Phase::Candidate, Some("right"), Some(Phase::Idle)));
        assert_eq!(seen(r.frame(0.02, &[(0.98, 0.53)])), (Phase::Sliding, Some("right"), Some(Phase::Candidate)));
        assert_eq!(seen(r.frame(0.03, &[])), (Phase::Lost, Some("right"), Some(Phase::Sliding)));
        assert_eq!(r.tick(0.1), None, "still waiting for the finger");
        assert_eq!(seen(r.tick(0.3)), (Phase::Idle, None, Some(Phase::Lost)));
        assert_eq!(r.tick(0.35), None);
    }

    #[test]
    fn touches_outside_the_zones_are_spent() {
        let mut r = Rig::new(Settings::default());
        assert_eq!(seen(r.frame(0.0, &[(0.5, 0.5)])).0, Phase::Spent);
        let two = r.frame(0.01, &[(0.5, 0.5), (0.6, 0.5)]).unwrap();
        assert_eq!((two.status.phase, two.touches.len(), two.from), (Phase::Spent, 2, None));
        assert_eq!(two.touches[1], Touch { id: 2, x: 0.6, y: 0.5 });
    }

    #[test]
    fn a_corner_on_an_edge_shows_both() {
        let mut r = Rig::new(Settings::default());
        let s = r.frame(0.0, &[(0.95, 0.95)]).unwrap();
        assert_eq!((s.status.zone, s.status.corner), (Some("right"), Some("topRight")));
    }

    #[test]
    fn movement_is_thinned_out_but_changes_never_are() {
        let mut r = Rig::new(Settings::default());
        r.frame(0.0, &[(0.5, 0.5)]).unwrap();
        // 125 frames a second for a second.
        let shown = (1..=125).filter(|i| r.frame(*i as f64 * 0.008, &[(0.5, 0.5 + *i as f32 * 0.001)]).is_some()).count();
        assert!((20..=31).contains(&shown), "{shown}");
        assert!(r.frame(1.001, &[]).is_some(), "the last finger lifting is shown at once");
        assert!(r.frame(2.0, &[]).is_none(), "an empty trackpad is silent");
    }

    #[test]
    fn the_panel_gets_plain_names() {
        let mut r = Rig::new(Settings::default());
        r.frame(0.0, &[]);
        let v = serde_json::to_value(r.frame(0.01, &[(0.5, 0.02)]).unwrap()).unwrap();
        assert_eq!((&v["phase"], &v["zone"], &v["from"]), (&"candidate".into(), &"bottom".into(), &"idle".into()));
        assert_eq!(v["zones"][0]["zone"], "topRight");
    }
}
