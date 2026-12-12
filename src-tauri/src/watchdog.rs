//! Keeps the trackpad listener alive: decides when the devices must be registered again (after
//! sleep, when one comes or goes, when one stops). Pure: the clock and the devices are passed
//! in, so all of it is tested without hardware. mac/input.rs plugs in the real ones.
//!
//! One thread runs this loop and nothing else registers devices, so a callback can't end up
//! registered twice.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    SystemSleep,
    SystemWake,
    ScreensSleep,
    ScreensWake,
}

/// A connected device: its id, and its IORegistry entry, which is new after every reconnect.
pub type DeviceKey = (u64, u64);

pub struct Seen {
    pub keys: Vec<DeviceKey>,
    /// Every registered device still reports that it runs.
    pub running: bool,
}

pub trait Devices {
    fn seen(&mut self) -> Seen;
    /// Drops every registration, puts the gesture engines back to Idle, then registers what is
    /// connected now, once each. Returns those.
    fn register(&mut self) -> Vec<DeviceKey>;
    /// The Mac is going to sleep: let go of any gesture under way.
    fn rest(&mut self);
    /// After the registration that follows a wake: is Accessibility still granted, is the event
    /// tap still on.
    fn check_access(&mut self);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Start,
    Wake,
    Changed,
    Stopped,
}

/// Seconds between looks at the device list.
const POLL: f64 = 3.0;
/// After a wake, wait this long before registering: the trackpad needs a moment to come back,
/// and the system's and the displays' wake arrive separately but are one wake.
const SETTLE: f64 = 1.0;
/// Awake this long (the clock stands still in sleep) since "going to sleep" with no wake
/// reported: sleep was called off, or the wake was missed. Register anyway.
const MISSED_WAKE: f64 = 60.0;
/// A device that won't run is retried after 3, 6, 12... seconds, at most this far apart.
const MAX_RETRY: f64 = 60.0;

#[derive(Default)]
pub struct Watchdog {
    asleep_since: Option<f64>,
    screens_asleep: bool,
    wake_due: Option<f64>,
    known: Vec<DeviceKey>,
    retry: Option<(f64, f64)>,
}

impl Watchdog {
    pub fn signal(&mut self, s: Signal, now: f64) {
        match s {
            Signal::SystemSleep => {
                self.asleep_since = Some(now);
                self.wake_due = None;
            }
            Signal::ScreensSleep => self.screens_asleep = true,
            Signal::SystemWake => {
                self.asleep_since = None;
                self.screens_asleep = false;
                self.wake_due.get_or_insert(now + SETTLE);
            }
            // Part of a system wake unless only the displays slept.
            Signal::ScreensWake => {
                if std::mem::take(&mut self.screens_asleep) && self.asleep_since.is_none() {
                    self.wake_due.get_or_insert(now + SETTLE);
                }
            }
        }
    }

    /// Whether to register the devices again now, and why.
    pub fn check(&mut self, now: f64, seen: impl FnOnce() -> Seen) -> Option<Why> {
        if let Some(due) = self.wake_due {
            return (now >= due).then(|| {
                self.wake_due = None;
                Why::Wake
            });
        }
        if let Some(since) = self.asleep_since {
            return (now - since >= MISSED_WAKE).then(|| {
                self.asleep_since = None;
                Why::Wake
            });
        }
        let mut seen = seen();
        seen.keys.sort_unstable();
        if seen.keys != self.known {
            self.retry = None;
            return Some(Why::Changed);
        }
        if seen.running {
            self.retry = None;
            return None;
        }
        let (at, gap) = self.retry.unwrap_or((now, POLL));
        if now < at {
            return None;
        }
        self.retry = Some((now + gap, (gap * 2.0).min(MAX_RETRY)));
        Some(Why::Stopped)
    }

    pub fn registered(&mut self, mut keys: Vec<DeviceKey>) {
        keys.sort_unstable();
        self.known = keys;
    }

    /// Seconds until `check` has something to do.
    pub fn wait(&self, now: f64) -> f64 {
        self.wake_due.map_or(POLL, |due| (due - now).clamp(0.0, POLL))
    }
}

fn register(w: &mut Watchdog, d: &mut impl Devices, why: Why) {
    let keys = d.register();
    let reason = match why {
        Why::Start => "at start",
        Why::Wake => "after wake",
        Why::Changed => "after a device came or went",
        Why::Stopped => "after a device stopped",
    };
    log::info!("haffa: registered {} multitouch device(s) {reason}", keys.len());
    if keys.is_empty() {
        log::info!("haffa: no trackpad, waiting for one");
    }
    w.registered(keys);
    if why == Why::Wake {
        d.check_access();
    }
}

/// Handles one signal, or one quiet period when there is none.
fn turn(w: &mut Watchdog, d: &mut impl Devices, s: Option<Signal>, now: f64) {
    let Some(s) = s else {
        if let Some(why) = w.check(now, || d.seen()) {
            register(w, d, why);
        }
        return;
    };
    match s {
        Signal::SystemSleep => {
            log::info!("haffa: going to sleep");
            d.rest();
        }
        Signal::SystemWake => log::info!("haffa: woke up"),
        Signal::ScreensSleep => log::info!("haffa: displays asleep"),
        Signal::ScreensWake => log::info!("haffa: displays awake"),
    }
    w.signal(s, now);
}

/// Registers the devices, then keeps them registered for as long as Haffa runs.
pub fn run(signals: Receiver<Signal>, mut d: impl Devices, clock: impl Fn() -> f64) {
    let mut w = Watchdog::default();
    register(&mut w, &mut d, Why::Start);
    loop {
        let wait = Duration::from_secs_f64(w.wait(clock()));
        let s = match signals.recv_timeout(wait) {
            Ok(s) => Some(s),
            Err(RecvTimeoutError::Timeout) => None,
            // Nobody can report sleep: keep looking at the device list, at the same pace.
            Err(RecvTimeoutError::Disconnected) => {
                std::thread::sleep(wait);
                None
            }
        };
        turn(&mut w, &mut d, s, clock());
    }
}

#[cfg(test)]
mod tests {
    use super::Signal::*;
    use super::*;
    use crate::engine::{Contact, Effect, Engine, Mods};
    use crate::settings::Settings;

    /// Stands in for MultitouchSupport: counts registrations per device.
    struct Fake {
        connected: Vec<DeviceKey>,
        live: Vec<DeviceKey>,
        running: bool,
        registrations: usize,
        access_checks: usize,
        engine: Engine,
        effects: Vec<Effect>,
    }

    impl Devices for Fake {
        fn seen(&mut self) -> Seen {
            Seen { keys: self.connected.clone(), running: self.running }
        }
        fn register(&mut self) -> Vec<DeviceKey> {
            self.live.clear();
            self.effects.extend(self.engine.reset());
            self.live.extend(&self.connected);
            self.registrations += 1;
            self.live.clone()
        }
        fn rest(&mut self) {
            self.effects.extend(self.engine.reset());
        }
        fn check_access(&mut self) {
            self.access_checks += 1;
        }
    }

    struct Mac {
        w: Watchdog,
        d: Fake,
        now: f64,
    }

    impl Mac {
        fn new(connected: &[DeviceKey]) -> Self {
            let d = Fake {
                connected: connected.to_vec(),
                live: vec![],
                running: true,
                registrations: 0,
                access_checks: 0,
                engine: Engine::new(),
                effects: vec![],
            };
            let mut m = Mac { w: Watchdog::default(), d, now: 0.0 };
            register(&mut m.w, &mut m.d, Why::Start);
            m.d.registrations = 0;
            m
        }
        fn signal(&mut self, s: Signal) {
            turn(&mut self.w, &mut self.d, Some(s), self.now);
        }
        /// Lets time pass the way `run` does.
        fn pass(&mut self, secs: f64) {
            let end = self.now + secs;
            loop {
                let next = self.now + self.w.wait(self.now);
                if next > end {
                    break;
                }
                self.now = next;
                turn(&mut self.w, &mut self.d, None, self.now);
            }
            self.now = end;
        }
    }

    const BUILT_IN: DeviceKey = (1, 100);

    #[test]
    fn one_wake_registers_exactly_once() {
        // Both orders the displays and the system can report in.
        for wake in [[SystemWake, ScreensWake], [ScreensWake, SystemWake]] {
            let mut m = Mac::new(&[BUILT_IN]);
            m.signal(ScreensSleep);
            m.signal(SystemSleep);
            m.signal(wake[0]);
            m.pass(0.2);
            m.signal(wake[1]);
            m.pass(30.0);
            assert_eq!(m.d.registrations, 1, "{wake:?}");
            assert_eq!(m.d.access_checks, 1);
            assert_eq!(m.d.live, [BUILT_IN]);
        }
    }

    #[test]
    fn displays_waking_late_is_still_the_same_wake() {
        let mut m = Mac::new(&[BUILT_IN]);
        m.signal(ScreensSleep);
        m.signal(SystemSleep);
        m.signal(SystemWake);
        m.pass(10.0);
        m.signal(ScreensWake);
        m.pass(10.0);
        assert_eq!(m.d.registrations, 1);
    }

    #[test]
    fn many_sleeps_never_pile_up_registrations() {
        let mut m = Mac::new(&[BUILT_IN]);
        for n in 1..=50 {
            m.signal(SystemSleep);
            m.signal(SystemWake);
            m.pass(5.0);
            assert_eq!(m.d.registrations, n);
            assert_eq!(m.d.live, [BUILT_IN], "one live registration");
        }
    }

    #[test]
    fn displays_sleeping_alone_registers_once_on_wake() {
        let mut m = Mac::new(&[BUILT_IN]);
        m.signal(ScreensSleep);
        m.pass(600.0);
        assert_eq!(m.d.registrations, 0);
        m.signal(ScreensWake);
        m.pass(30.0);
        assert_eq!(m.d.registrations, 1);
    }

    #[test]
    fn a_missed_wake_recovers() {
        let mut m = Mac::new(&[BUILT_IN]);
        m.signal(SystemSleep);
        m.pass(50.0);
        assert_eq!(m.d.registrations, 0);
        m.pass(20.0);
        assert_eq!(m.d.registrations, 1);
        m.pass(300.0);
        assert_eq!(m.d.registrations, 1);
    }

    #[test]
    fn disconnect_waits_and_reconnect_registers() {
        let mut m = Mac::new(&[BUILT_IN]);
        m.d.connected.clear();
        m.pass(4.0);
        assert_eq!((m.d.registrations, m.d.live.len()), (1, 0));
        // Nothing connected: no more than looking every few seconds.
        m.pass(600.0);
        assert_eq!(m.d.registrations, 1);
        assert_eq!(m.w.wait(m.now), POLL);
        m.d.connected.push((1, 101));
        m.pass(4.0);
        assert_eq!((m.d.registrations, m.d.live.clone()), (2, vec![(1, 101)]));
    }

    #[test]
    fn a_reconnect_between_two_looks_is_noticed() {
        let mut m = Mac::new(&[BUILT_IN, (2, 200)]);
        m.d.connected[1] = (2, 201); // same device id, new registry entry
        m.pass(4.0);
        assert_eq!(m.d.registrations, 1);
        m.d.connected.reverse(); // the order it is listed in means nothing
        m.pass(30.0);
        assert_eq!(m.d.registrations, 1);
    }

    #[test]
    fn a_device_that_will_not_run_is_retried_less_and_less() {
        let mut m = Mac::new(&[BUILT_IN]);
        m.d.running = false;
        m.pass(600.0);
        assert!((5..20).contains(&m.d.registrations), "{}", m.d.registrations);
        m.d.running = true;
        m.pass(6.0);
        let n = m.d.registrations;
        m.pass(300.0);
        assert_eq!(m.d.registrations, n);
    }

    #[test]
    fn sleeping_mid_slide_lets_go_and_the_next_slide_works() {
        let s = Settings::default();
        let mut m = Mac::new(&[BUILT_IN]);
        let slide = |m: &mut Mac, t0: f64| -> Vec<Effect> {
            (0..20)
                .flat_map(|i| {
                    let c = [Contact { id: 1, x: 0.98, y: 0.2 + i as f32 * 0.01 }];
                    m.d.engine.frame(&c, t0 + i as f64 * 0.01, Mods::default(), &s)
                })
                .collect()
        };
        let keys = |e: &[Effect]| e.iter().filter(|e| matches!(e, Effect::Key { .. })).count();
        let before = slide(&mut m, 0.0);
        assert!(keys(&before) > 0 && before.contains(&Effect::Freeze(true)));
        m.signal(SystemSleep);
        assert_eq!(m.d.effects, [Effect::Edge(None), Effect::Freeze(false)], "the pointer is let go before sleep");
        m.signal(SystemWake);
        m.pass(2.0);
        assert_eq!(m.d.effects.len(), 2, "already Idle: nothing to let go of twice");
        assert_eq!(keys(&slide(&mut m, 10.0)), keys(&before), "slides as if never asleep");
    }

    /// The real loop with a real channel. `--nocapture` shows the log lines of a sleep, a wake,
    /// a disconnect and a reconnect.
    #[test]
    fn the_loop_runs_a_sleep_and_a_reconnect() {
        struct Print;
        impl log::Log for Print {
            fn enabled(&self, _: &log::Metadata) -> bool {
                true
            }
            fn log(&self, r: &log::Record) {
                if r.target().ends_with("watchdog") {
                    println!("[{}] {}", r.level(), r.args());
                }
            }
            fn flush(&self) {}
        }
        let _ = log::set_logger(&Print).map(|_| log::set_max_level(log::LevelFilter::Info));

        use std::sync::{Arc, Mutex};
        struct Shared(Arc<Mutex<(Vec<DeviceKey>, usize)>>);
        impl Devices for Shared {
            fn seen(&mut self) -> Seen {
                Seen { keys: self.0.lock().unwrap().0.clone(), running: true }
            }
            fn register(&mut self) -> Vec<DeviceKey> {
                let mut s = self.0.lock().unwrap();
                s.1 += 1;
                s.0.clone()
            }
            fn rest(&mut self) {}
            fn check_access(&mut self) {}
        }
        let state = Arc::new(Mutex::new((vec![BUILT_IN], 0)));
        let (tx, rx) = std::sync::mpsc::channel();
        let d = Shared(state.clone());
        let t0 = std::time::Instant::now();
        std::thread::spawn(move || run(rx, d, move || t0.elapsed().as_secs_f64()));
        let until = |n: usize| {
            for _ in 0..1000 {
                if state.lock().unwrap().1 >= n {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("registration {n} never came");
        };
        until(1);
        for s in [ScreensSleep, SystemSleep, SystemWake, ScreensWake] {
            tx.send(s).unwrap();
        }
        until(2);
        state.lock().unwrap().0.clear();
        until(3);
        state.lock().unwrap().0.push((1, 101));
        until(4);
    }
}
