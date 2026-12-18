//! Sleep and wake, and the app in front, as NSWorkspace reports them.

use crate::watchdog::Signal;
use crate::AppInfo;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{class, define_class, msg_send, sel, ClassType};
use objc2_foundation::NSString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

// The notification names (AppKit).
extern "C" {
    static NSWorkspaceWillSleepNotification: *mut AnyObject;
    static NSWorkspaceDidWakeNotification: *mut AnyObject;
    static NSWorkspaceScreensDidSleepNotification: *mut AnyObject;
    static NSWorkspaceScreensDidWakeNotification: *mut AnyObject;
    static NSWorkspaceDidActivateApplicationNotification: *mut AnyObject;
    static NSWorkspaceApplicationKey: *mut AnyObject;
}

static ON_SIGNAL: OnceLock<Box<dyn Fn(Signal) + Send + Sync>> = OnceLock::new();

fn report(s: Signal) {
    if let Some(f) = ON_SIGNAL.get() {
        f(s);
    }
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and Observer does not implement Drop.
    #[unsafe(super(NSObject))]
    #[name = "HaffaSleepObserver"]
    struct Observer;

    impl Observer {
        #[unsafe(method(systemSleeps:))]
        fn system_sleeps(&self, _n: *mut AnyObject) {
            report(Signal::SystemSleep);
        }
        #[unsafe(method(systemWoke:))]
        fn system_woke(&self, _n: *mut AnyObject) {
            report(Signal::SystemWake);
        }
        #[unsafe(method(screensSlept:))]
        fn screens_slept(&self, _n: *mut AnyObject) {
            report(Signal::ScreensSleep);
        }
        #[unsafe(method(screensWoke:))]
        fn screens_woke(&self, _n: *mut AnyObject) {
            report(Signal::ScreensWake);
        }
    }
);

unsafe fn center() -> *mut AnyObject {
    let ws: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
    msg_send![ws, notificationCenter]
}

/// Calls `f` on every sleep and wake, on the main thread, so it must return at once. Call on
/// the main thread; only the first call counts.
pub fn observe(f: impl Fn(Signal) + Send + Sync + 'static) {
    if ON_SIGNAL.set(Box::new(f)).is_err() {
        return;
    }
    unsafe {
        let observer: Retained<Observer> = msg_send![Observer::class(), new];
        let center = center();
        for (selector, name) in [
            (sel!(systemSleeps:), NSWorkspaceWillSleepNotification),
            (sel!(systemWoke:), NSWorkspaceDidWakeNotification),
            (sel!(screensSlept:), NSWorkspaceScreensDidSleepNotification),
            (sel!(screensWoke:), NSWorkspaceScreensDidWakeNotification),
        ] {
            let _: () = msg_send![center, addObserver: &*observer, selector: selector, name: name, object: std::ptr::null::<AnyObject>()];
        }
        // The center doesn't retain its observers; this one listens for Haffa's whole life.
        std::mem::forget(observer);
    }
}

// ---------- the app in front ----------

static ON_FRONT: OnceLock<Box<dyn Fn(Option<String>) + Send + Sync>> = OnceLock::new();

define_class!(
    // SAFETY: NSObject has no subclassing requirements and FrontObserver does not implement Drop.
    #[unsafe(super(NSObject))]
    #[name = "HaffaFrontObserver"]
    struct FrontObserver;

    impl FrontObserver {
        #[unsafe(method(activated:))]
        fn activated(&self, note: *mut AnyObject) {
            unsafe {
                let info: *mut AnyObject = msg_send![note, userInfo];
                if !info.is_null() {
                    report_front(msg_send![info, objectForKey: NSWorkspaceApplicationKey]);
                }
            }
        }
    }
);

/// `app`: an NSRunningApplication, or null.
unsafe fn report_front(app: *mut AnyObject) {
    let Some(f) = ON_FRONT.get() else { return };
    if app.is_null() {
        return f(None);
    }
    let me: *mut AnyObject = msg_send![class!(NSRunningApplication), currentApplication];
    let own: bool = msg_send![app, isEqual: me];
    // Haffa's own panel floats over the app being used, so that app's profile stays.
    if !own {
        f(text(msg_send![app, bundleIdentifier]));
    }
}

fn text(s: Option<Retained<NSString>>) -> Option<String> {
    s.map(|s| s.to_string())
}

/// Calls `f` with the bundle ID of the app in front, now and each time another one comes to the
/// front, on the main thread. Needs no permission. Call on the main thread; only the first call
/// counts.
pub fn observe_front(f: impl Fn(Option<String>) + Send + Sync + 'static) {
    if ON_FRONT.set(Box::new(f)).is_err() {
        return;
    }
    unsafe {
        let observer: Retained<FrontObserver> = msg_send![FrontObserver::class(), new];
        let _: () = msg_send![center(), addObserver: &*observer, selector: sel!(activated:), name: NSWorkspaceDidActivateApplicationNotification, object: std::ptr::null::<AnyObject>()];
        std::mem::forget(observer); // as in `observe`
        let ws: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        report_front(msg_send![ws, frontmostApplication]);
    }
}

/// The apps to pick from: running ones with a window or Dock icon first, then the installed
/// ones, each by name.
pub fn apps() -> Vec<AppInfo> {
    let mut all = autoreleasepool(|_| unsafe { running() });
    let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Applications"));
    let dirs = ["/Applications", "/Applications/Utilities", "/System/Applications", "/System/Applications/Utilities"];
    for dir in dirs.into_iter().map(PathBuf::from).chain(home) {
        all.extend(autoreleasepool(|_| installed(&dir)));
    }
    tidy(all)
}

fn tidy(mut all: Vec<AppInfo>) -> Vec<AppInfo> {
    all.sort_by_key(|a| (!a.running, a.name.to_lowercase(), a.bundle_id.to_ascii_lowercase()));
    let mut seen = std::collections::HashSet::new();
    all.retain(|a| a.bundle_id != crate::settings::HAFFA_ID && seen.insert(a.bundle_id.to_ascii_lowercase()));
    all
}

unsafe fn running() -> Vec<AppInfo> {
    const REGULAR: isize = 0; // NSApplicationActivationPolicyRegular
    let ws: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
    let list: *mut AnyObject = msg_send![ws, runningApplications];
    let n: usize = msg_send![list, count];
    let app = |i: usize| -> Option<AppInfo> {
        let app: *mut AnyObject = msg_send![list, objectAtIndex: i];
        let policy: isize = msg_send![app, activationPolicy];
        let bundle_id = text(msg_send![app, bundleIdentifier])?;
        let name = text(msg_send![app, localizedName]).unwrap_or_else(|| bundle_id.clone());
        (policy == REGULAR).then_some(AppInfo { bundle_id, name, running: true })
    };
    (0..n).filter_map(app).collect()
}

/// The apps directly in a folder. Reads each one's Info.plist and nothing else.
fn installed(dir: &Path) -> Vec<AppInfo> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let app = |p: PathBuf| -> Option<AppInfo> {
        if p.extension()? != "app" {
            return None;
        }
        let name = p.file_stem()?.to_str()?.to_string();
        let plist = NSString::from_str(p.join("Contents/Info.plist").to_str()?);
        let bundle_id = unsafe {
            let info: *mut AnyObject = msg_send![class!(NSDictionary), dictionaryWithContentsOfFile: &*plist];
            if info.is_null() {
                return None;
            }
            let id: *mut AnyObject = msg_send![info, objectForKey: &*NSString::from_str("CFBundleIdentifier")];
            if id.is_null() {
                return None;
            }
            let is_text: bool = msg_send![id, isKindOfClass: class!(NSString)];
            is_text.then(|| text(msg_send![id, description]))??
        };
        Some(AppInfo { bundle_id, name, running: false })
    };
    entries.flatten().filter_map(|e| app(e.path())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Posts the real notification names to this process's own workspace center (nothing
    /// sleeps) and checks that each arrives once, as the right signal.
    #[test]
    fn notifications_become_signals() {
        let (tx, rx) = std::sync::mpsc::channel();
        let tx2 = tx.clone();
        observe(move |s| tx.send(s).unwrap());
        observe(move |s| tx2.send(s).unwrap()); // ignored: no second observer
        unsafe {
            for name in [
                NSWorkspaceScreensDidSleepNotification,
                NSWorkspaceWillSleepNotification,
                NSWorkspaceDidWakeNotification,
                NSWorkspaceScreensDidWakeNotification,
            ] {
                let _: () = msg_send![center(), postNotificationName: name, object: std::ptr::null::<AnyObject>()];
            }
        }
        let got: Vec<Signal> = rx.try_iter().collect();
        assert_eq!(got, [Signal::ScreensSleep, Signal::SystemSleep, Signal::SystemWake, Signal::ScreensWake]);
    }

    /// Posts the real notification with this Mac's own running apps in it (nothing is brought to
    /// the front) and checks that the bundle ID arrives, and that Haffa itself is left out.
    #[test]
    fn an_activated_app_is_reported_by_bundle_id() {
        let (tx, rx) = std::sync::mpsc::channel();
        observe_front(move |id| tx.send(id).unwrap());
        while rx.try_recv().is_ok() {} // whatever is in front while the test runs
        let post = |app: *mut AnyObject| unsafe {
            let info: *mut AnyObject = msg_send![class!(NSDictionary), dictionaryWithObject: app, forKey: NSWorkspaceApplicationKey];
            let _: () = msg_send![center(), postNotificationName: NSWorkspaceDidActivateApplicationNotification, object: std::ptr::null::<AnyObject>(), userInfo: info];
        };
        unsafe {
            let ws: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
            let list: *mut AnyObject = msg_send![ws, runningApplications];
            let n: usize = msg_send![list, count];
            for i in 0..n.min(5) {
                let app: *mut AnyObject = msg_send![list, objectAtIndex: i];
                post(app);
                assert_eq!(rx.try_recv(), Ok(text(msg_send![app, bundleIdentifier])));
            }
            let me: *mut AnyObject = msg_send![class!(NSRunningApplication), currentApplication];
            post(me);
            assert!(rx.try_recv().is_err(), "the panel doesn't change the profile");
        }
    }

    #[test]
    fn installed_apps_are_found_by_bundle_id() {
        let all = installed(Path::new("/System/Applications"));
        assert!(all.iter().any(|a| a.bundle_id == "com.apple.calculator" && a.name == "Calculator"), "{all:?}");
        assert!(installed(Path::new("/nowhere")).is_empty());
    }

    #[test]
    fn each_app_is_offered_once_running_ones_first() {
        let app = |id: &str, name: &str, running| AppInfo { bundle_id: id.into(), name: name.into(), running };
        let all = vec![
            app("a.zed", "Zed", true),
            app("a.mail", "mail", true),
            app("A.Mail", "Mail", false),
            app("a.app", "App", false),
            app("tech.mujtahid.haffa", "Haffa", false),
        ];
        assert_eq!(tidy(all), [app("a.mail", "mail", true), app("a.zed", "Zed", true), app("a.app", "App", false)]);
    }
}
