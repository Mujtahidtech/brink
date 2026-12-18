//! Sleep and wake, as NSWorkspace reports them.

use crate::watchdog::Signal;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{class, define_class, msg_send, sel, ClassType};
use std::sync::OnceLock;

// The notification names (AppKit).
extern "C" {
    static NSWorkspaceWillSleepNotification: *mut AnyObject;
    static NSWorkspaceDidWakeNotification: *mut AnyObject;
    static NSWorkspaceScreensDidSleepNotification: *mut AnyObject;
    static NSWorkspaceScreensDidWakeNotification: *mut AnyObject;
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
}
