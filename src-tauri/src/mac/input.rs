//! Raw trackpad contacts from MultitouchSupport, fed into the gesture engine.

use super::ffi::*;
use super::output;
use crate::engine::{Contact, Effect};
use crate::settings::{Haptic, Settings};
use crate::watchdog::{self, DeviceKey, Devices, Seen};
use crate::Shared;
use parking_lot::Mutex;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();

/// A device this process holds one reference to.
struct Device {
    ptr: MTDeviceRef,
    key: DeviceKey,
    mouse: bool,
}
unsafe impl Send for Device {}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe { CFRelease(self.ptr as CFTypeRef) };
    }
}

static DEVICES: Mutex<Vec<Device>> = Mutex::new(Vec::new());

// Magic Mouse family ids; everything else MultitouchSupport reports is a trackpad.
const MOUSE_FAMILIES: [i32; 2] = [112, 113];

/// Seconds on a monotonic clock shared by frames and ticks.
pub fn now() -> f64 {
    static T0: OnceLock<Instant> = OnceLock::new();
    T0.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// The Magic Mouse is a small surface: wide edges, no corner or bottom strip.
fn mouse_settings(s: &Settings) -> Settings {
    Settings { edge_width: s.edge_width.max(0.2), quick_mute: false, media_strip: false, top_strip: false, ..s.clone() }
}

extern "C" fn on_frame(dev: MTDeviceRef, touches: *const MTTouch, n: i32, _ts: f64, _frame: i32) -> i32 {
    let Some(shared) = SHARED.get() else { return 0 };
    // A last frame from a device that was just let go of: not ours any more.
    let Some((id, mouse)) = DEVICES.lock().iter().find(|d| d.ptr == dev).map(|d| (d.key.0, d.mouse)) else { return 0 };

    let active = shared.active();
    let for_mouse;
    let settings = if mouse {
        if !active.settings.magic_mouse {
            return 0;
        }
        for_mouse = mouse_settings(&active.settings);
        &for_mouse
    } else {
        &active.settings
    };

    // States 3 (make touch) and 4 (touching) are fingers actually on the glass.
    let slice = if touches.is_null() || n <= 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(touches, n as usize) } };
    let contacts: Vec<Contact> = slice
        .iter()
        .filter(|t| t.state == 3 || t.state == 4)
        .map(|t| Contact { id: t.identifier, x: t.normalized.pos.x, y: t.normalized.pos.y })
        .collect();

    let mods = super::system::modifiers();
    let engine = if mouse { &shared.mouse_engine } else { &shared.engine };
    let (effects, status) = {
        let mut e = engine.lock();
        (e.frame(&contacts, now(), mods, settings), e.status())
    };
    if !mouse {
        shared.lab(|l| l.frame(&contacts, now(), status, settings));
    }
    if !effects.is_empty() {
        if !mouse {
            output::set_active_device(id);
        }
        apply(shared, effects);
    }
    if !mouse {
        let outs = shared.windows.lock().frame(&contacts, now(), settings, super::window::probe);
        if !outs.is_empty() {
            output::set_active_device(id);
            window_outs(shared, outs);
        }
    }
    0
}

fn window_outs(shared: &Arc<Shared>, outs: Vec<crate::windows::Out>) {
    use crate::windows::Out;
    for o in outs {
        match o {
            Out::Hold(on) => output::hold_scrolling(on),
            Out::Release => output::release_scrolling(),
            Out::Preview(dir) => {
                // A light tick each time the preview shows or changes, none when it hides.
                if dir.is_some() {
                    output::haptic(Haptic::Light.min(shared.settings.read().haptic));
                }
                super::window::preview(shared.clone(), dir);
            }
            Out::Act(action) => {
                output::haptic(shared.settings.read().haptic);
                super::window::perform(shared.clone(), action);
            }
        }
    }
}

pub fn apply(shared: &Shared, effects: Vec<Effect>) {
    let mut changed = false;
    for e in effects {
        match e {
            Effect::Key { key, quarter } => {
                use crate::engine::Key::*;
                let level = matches!(key, VolumeUp | VolumeDown | BrightnessUp | BrightnessDown | KeyboardUp | KeyboardDown);
                if !level {
                    log::info!("haffa: key {key:?}");
                }
                output::hide_pointer();
                let (direct, monitors) = {
                    let s = shared.settings.read();
                    (s.level_hud, s.external_monitors)
                };
                // Set it directly and show Haffa's HUD; anything that can't be set that way
                // gets the key, and macOS's HUD.
                use super::levels::Outcome;
                match if level { super::levels::step(key, quarter, direct, monitors) } else { Outcome::Key } {
                    Outcome::Shown(h) => shared.show_hud(h),
                    Outcome::Later => {} // BetterDisplay reports the level; the HUD shows then
                    Outcome::Key => {
                        // A monitor app may handle this key: show its OSD broadcast if one follows.
                        if level {
                            super::betterdisplay::note_key();
                        }
                        if matches!(key, PlayPause | Next | Previous) {
                            super::media::when_something_is_open(move || output::post_key(key, quarter));
                        } else {
                            output::post_key(key, quarter)
                        }
                    }
                }
                changed = true;
            }
            Effect::Haptic(h) => output::haptic(h),
            Effect::HapticDouble => {
                output::haptic(Haptic::Strong);
                std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_millis(70));
                    output::haptic(Haptic::Strong);
                });
            }
            Effect::Freeze(on) => output::freeze(on),
            Effect::SuppressClicks => output::suppress_clicks_for(0.35),
            Effect::Edge(c) => shared.notify_edge(c),
            Effect::Action(a) => super::actions::run(a, &shared.settings.read()),
            Effect::CornerFired(k) => shared.notify_corner(k),
            Effect::ScrubStart => super::media::scrub_start(),
            Effect::MediaTap { key, held } => {
                // A real click while that finger was down (a thumb pressing the trackpad's
                // bottom edge): it was a click, not a tap on the player buttons.
                if output::clicked_within(held + 0.05) {
                    log::info!("haffa: bottom tap was a click, ignored");
                } else {
                    log::info!("haffa: bottom tap {key:?}");
                    super::media::button(key);
                }
            }
            Effect::Scrub { delta, fine } => {
                output::hide_pointer();
                super::media::scrub(delta, fine, shared.settings.read().level_hud);
            }
        }
    }
    if changed {
        shared.notify_levels();
    }
}

fn device_list(mt: &Multitouch) -> Vec<Device> {
    let mut out = Vec::new();
    unsafe {
        let list = (mt.create_list)();
        if list.is_null() {
            return out;
        }
        for i in 0..CFArrayGetCount(list) {
            let ptr = CFArrayGetValueAtIndex(list, i) as MTDeviceRef;
            if ptr.is_null() {
                continue;
            }
            CFRetain(ptr as CFTypeRef);
            let mut id = 0u64;
            if let Some(f) = mt.get_device_id {
                f(ptr, &mut id);
            }
            let mut family = 0i32;
            if let Some(f) = mt.get_family_id {
                f(ptr, &mut family);
            }
            let mut entry = 0u64;
            if let Some(service) = mt.get_service.map(|f| f(ptr)).filter(|s| *s != 0) {
                IORegistryEntryGetRegistryEntryID(service, &mut entry);
            }
            out.push(Device { ptr, key: (id, entry), mouse: MOUSE_FAMILIES.contains(&family) });
        }
        CFRelease(list);
    }
    out
}

fn keys(v: &[Device]) -> Vec<DeviceKey> {
    v.iter().map(|d| d.key).collect()
}

/// The real devices, for the watchdog. Only its thread uses this.
struct Trackpads {
    mt: &'static Multitouch,
    shared: Arc<Shared>,
}

impl Devices for Trackpads {
    fn seen(&mut self) -> Seen {
        let fresh = device_list(self.mt);
        let running = self.mt.is_running.is_none_or(|f| DEVICES.lock().iter().all(|d| unsafe { f(d.ptr) }));
        Seen { keys: keys(&fresh), running }
    }

    fn register(&mut self) -> Vec<DeviceKey> {
        // Taken out first: on_frame takes this lock, and stopping a device can wait for it.
        let old = std::mem::take(&mut *DEVICES.lock());
        for d in &old {
            unsafe {
                (self.mt.unregister)(d.ptr, on_frame);
                (self.mt.stop)(d.ptr);
            }
        }
        drop(old);
        self.rest();
        output::drop_actuators();

        let fresh = device_list(self.mt);
        let found = keys(&fresh);
        let ptrs: Vec<MTDeviceRef> = fresh.iter().map(|d| d.ptr).collect();
        // Listed before they start, so on_frame knows them from the first frame. Only this
        // thread ever empties the list, so the pointers stay good here.
        *DEVICES.lock() = fresh;
        for ptr in ptrs {
            let r = unsafe {
                (self.mt.register)(ptr, on_frame);
                (self.mt.start)(ptr, 0)
            };
            if r != 0 {
                log::warn!("haffa: a multitouch device didn't start ({r:#x})");
            }
        }
        found
    }

    fn rest(&mut self) {
        let mut effects = self.shared.engine.lock().reset();
        effects.extend(self.shared.mouse_engine.lock().reset());
        apply(&self.shared, effects);
        let outs = self.shared.windows.lock().reset();
        window_outs(&self.shared, outs);
    }

    fn check_access(&mut self) {
        if !super::system::trusted() {
            log::warn!("haffa: Accessibility is not granted, gestures can't act until it is");
        } else if output::revive_event_tap() {
            log::info!("haffa: event tap was off after wake, switched back on");
        }
    }
}

/// Starts listening and keeps at it: trackpads come and go (Bluetooth Magic Trackpad), and
/// after sleep a device can silently deliver nothing (see watchdog.rs). Call once, on the main
/// thread.
pub fn start(shared: Arc<Shared>) -> bool {
    let Some(mt) = multitouch() else {
        log::error!("haffa: MultitouchSupport unavailable");
        return false;
    };
    if SHARED.set(shared.clone()).is_err() {
        return true;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    super::workspace::observe(move |s| {
        let _ = tx.send(s);
    });
    let ticker = shared.clone();
    std::thread::Builder::new()
        .name("haffa-tick".into())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_millis(50));
            let active = ticker.active();
            let s = &active.settings;
            let t = now();
            let (mut effects, status) = {
                let mut e = ticker.engine.lock();
                (e.tick(t, s), e.status())
            };
            ticker.lab(|l| l.tick(t, status, s));
            effects.extend(ticker.mouse_engine.lock().tick(t, &mouse_settings(s)));
            if !effects.is_empty() {
                apply(&ticker, effects);
            }
            let outs = ticker.windows.lock().tick(t);
            if !outs.is_empty() {
                window_outs(&ticker, outs);
            }
        })
        .ok();
    std::thread::Builder::new().name("haffa-devices".into()).spawn(move || watchdog::run(rx, Trackpads { mt, shared }, now)).ok();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" {
        fn CFArrayCreateMutable(alloc: CFTypeRef, cap: isize, callbacks: CFTypeRef) -> CFTypeRef;
        fn CFArrayAppendValue(a: CFTypeRef, v: CFTypeRef);
        fn CFGetRetainCount(cf: CFTypeRef) -> isize;
        static kCFTypeArrayCallBacks: std::ffi::c_void;
    }

    /// A MultitouchSupport that only keeps count. Its "devices" are plain CF objects, new ones
    /// for every list, like the real one's.
    #[derive(Default)]
    struct Log {
        registered: Vec<usize>,
        started: Vec<usize>,
        made: Vec<usize>,
        registrations: usize,
        connected: usize,
    }
    static LOG: Mutex<Option<Log>> = Mutex::new(None);
    fn log<R>(f: impl FnOnce(&mut Log) -> R) -> R {
        f(LOG.lock().get_or_insert_with(Log::default))
    }
    unsafe fn new_object() -> CFTypeRef {
        CFArrayCreateMutable(std::ptr::null(), 0, &kCFTypeArrayCallBacks as *const _ as CFTypeRef)
    }
    unsafe extern "C" fn create_list() -> CFArrayRef {
        let list = new_object();
        for _ in 0..log(|l| l.connected) {
            let d = new_object();
            CFArrayAppendValue(list, d); // the test keeps its own reference, to count with
            log(|l| l.made.push(d as usize));
        }
        list
    }
    unsafe extern "C" fn register(d: MTDeviceRef, _: MTContactCallback) {
        log(|l| {
            l.registrations += 1;
            l.registered.push(d as usize)
        });
    }
    unsafe extern "C" fn unregister(d: MTDeviceRef, _: MTContactCallback) {
        log(|l| l.registered.retain(|x| *x != d as usize));
    }
    unsafe extern "C" fn start(d: MTDeviceRef, _: i32) -> i32 {
        log(|l| l.started.push(d as usize));
        0
    }
    unsafe extern "C" fn stop(d: MTDeviceRef) -> i32 {
        // As the real one may: wait for a frame that is being delivered. Hangs if the caller
        // still holds the device list.
        std::thread::spawn(|| drop(DEVICES.lock())).join().unwrap();
        log(|l| l.started.retain(|x| *x != d as usize));
        0
    }
    static FAKE: Multitouch = Multitouch {
        create_list,
        register,
        unregister,
        start,
        stop,
        is_running: None,
        is_builtin: None,
        get_device_id: None,
        get_family_id: None,
        get_service: None,
        actuator_create: None,
        actuator_open: None,
        actuator_actuate: None,
    };

    /// The whole way from "this app came to the front" to what a gesture does, on one engine
    /// that is never restarted.
    #[test]
    fn switching_apps_switches_what_a_corner_does() {
        use crate::engine::{Key, Mods};
        use crate::profiles::Profile;
        use crate::settings::CornerAction;
        let profile = |v| serde_json::from_value::<Profile>(v).unwrap();
        let mut s = Settings::default();
        s.put_profile(None, profile(serde_json::json!({ "bundleId": "com.apple.Safari", "corners": { "topRight": "spotlight" } })))
            .unwrap();
        s.put_profile(None, profile(serde_json::json!({ "bundleId": "com.apple.dt.Xcode", "enabled": false }))).unwrap();
        let shared = Shared::new(s);
        let mut t = 0.0;
        let mut double_tap = || -> Vec<Effect> {
            let mut all = Vec::new();
            for _ in 0..2 {
                for (contacts, dt) in [(vec![Contact { id: 1, x: 0.95, y: 0.95 }], 0.05), (vec![], 0.1)] {
                    all.extend(shared.engine.lock().frame(&contacts, t, Mods::default(), &shared.active().settings));
                    t += dt;
                }
            }
            t += 1.0;
            all.into_iter().filter(|e| matches!(e, Effect::Key { .. } | Effect::Action(_))).collect()
        };
        let mute = Effect::Key { key: Key::Mute, quarter: false };
        let front = |id: &str| shared.set_front(Some(id.into()));

        assert_eq!(double_tap(), [mute], "global before any app is known");
        front("com.apple.Safari");
        assert_eq!(double_tap(), [Effect::Action(CornerAction::Spotlight)]);
        front("com.apple.mail");
        assert_eq!(double_tap(), [mute], "no profile: global");
        front("com.apple.dt.Xcode");
        assert_eq!(double_tap(), [], "switched off in this app");
        front("com.apple.Safari");
        shared.settings.write().remove_profile("com.apple.Safari");
        shared.refresh();
        assert_eq!(double_tap(), [mute], "deleting a profile works at once too");
    }

    #[test]
    fn wakes_and_reconnects_leave_one_registration_and_no_leaks() {
        let shared = Arc::new(Shared::new(Settings::default()));
        let mut t = Trackpads { mt: &FAKE, shared };
        let live = || log(|l| (l.registered.len(), l.started.len(), l.registrations));

        log(|l| l.connected = 1);
        for n in 1..=20 {
            assert_eq!(t.register().len(), 1);
            assert_eq!(live(), (1, 1, n), "registered once, and the last one let go");
            t.seen();
        }
        // Unplugged, then back.
        log(|l| l.connected = 0);
        assert!(t.register().is_empty());
        assert_eq!(live(), (0, 0, 20));
        log(|l| l.connected = 2);
        assert_eq!(t.register().len(), 2);
        assert_eq!(live(), (2, 2, 22));
        log(|l| l.connected = 0);
        t.register();
        let made = log(|l| std::mem::take(&mut l.made));
        assert!(made.len() > 40);
        for d in made {
            assert_eq!(unsafe { CFGetRetainCount(d as CFTypeRef) }, 1, "only the test still holds it");
            unsafe { CFRelease(d as CFTypeRef) };
        }
    }
}
