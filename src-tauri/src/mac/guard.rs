//! Calls into private Objective-C classes that can't crash Haffa. Every send checks that the
//! object responds to the selector and catches what it throws (helper/guard.m). The first
//! failure is logged and switches that one feature off; its callers then get `None` and fall
//! back, as they do on a Mac without the feature.

use objc2::runtime::AnyObject;
use std::ffi::{c_char, CStr};
use std::sync::atomic::{AtomicBool, Ordering};

type Id = *mut AnyObject;

extern "C" {
    fn haffa_responds(obj: Id, name: *const c_char) -> i32;
    fn haffa_send_id(obj: Id, name: *const c_char, out: *mut Id) -> i32;
    fn haffa_send_id_at(obj: Id, name: *const c_char, i: usize, out: *mut Id) -> i32;
    fn haffa_send_u64(obj: Id, name: *const c_char, out: *mut u64) -> i32;
    fn haffa_send_f32_for(obj: Id, name: *const c_char, key: u64, out: *mut f32) -> i32;
    fn haffa_send_set_f32_for(obj: Id, name: *const c_char, value: f32, key: u64, out: *mut bool) -> i32;
}

/// One feature that lives on a private class, on until a call to it fails.
pub struct Feature {
    name: &'static str,
    off: AtomicBool,
}

/// The sends are unsafe: `obj` must be null or a live object (or class), and a selector that
/// exists must take and return the types the method name says.
impl Feature {
    pub const fn new(name: &'static str) -> Self {
        Self { name, off: AtomicBool::new(false) }
    }

    pub fn is_off(&self) -> bool {
        self.off.load(Ordering::Relaxed)
    }

    /// Switches the feature off for good, saying why once.
    pub fn disable(&self, why: &str) {
        if !self.off.swap(true, Ordering::Relaxed) {
            log::warn!("haffa: {} off: {why}", self.name);
        }
    }

    fn run<T: Copy>(&self, sel: &CStr, mut out: T, send: impl FnOnce(&mut T) -> i32) -> Option<T> {
        if self.is_off() {
            return None;
        }
        let why = match send(&mut out) {
            0 => return Some(out),
            1 => "is missing",
            _ => "threw an exception",
        };
        self.disable(&format!("{} {why}", sel.to_string_lossy()));
        None
    }

    /// Checks a selector that will be needed later, without calling it.
    pub unsafe fn needs(&self, obj: Id, sel: &CStr) -> Option<()> {
        self.run(sel, (), |_| haffa_responds(obj, sel.as_ptr()))
    }

    pub unsafe fn id(&self, obj: Id, sel: &CStr) -> Option<Id> {
        self.run(sel, std::ptr::null_mut(), |o| haffa_send_id(obj, sel.as_ptr(), o))
    }

    pub unsafe fn id_at(&self, obj: Id, sel: &CStr, i: usize) -> Option<Id> {
        self.run(sel, std::ptr::null_mut(), |o| haffa_send_id_at(obj, sel.as_ptr(), i, o))
    }

    pub unsafe fn u64(&self, obj: Id, sel: &CStr) -> Option<u64> {
        self.run(sel, 0, |o| haffa_send_u64(obj, sel.as_ptr(), o))
    }

    /// `-(float)sel:(uint64_t)key`
    pub unsafe fn f32_for(&self, obj: Id, sel: &CStr, key: u64) -> Option<f32> {
        self.run(sel, 0.0, |o| haffa_send_f32_for(obj, sel.as_ptr(), key, o))
    }

    /// `-(BOOL)sel:(float)value for:(uint64_t)key`
    pub unsafe fn set_f32_for(&self, obj: Id, sel: &CStr, value: f32, key: u64) -> Option<bool> {
        self.run(sel, false, |o| haffa_send_set_f32_for(obj, sel.as_ptr(), value, key, o))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::{class, msg_send};

    fn empty_array() -> Id {
        unsafe { msg_send![class!(NSArray), new] }
    }

    #[test]
    fn a_selector_that_exists_is_called() {
        let f = Feature::new("test");
        unsafe {
            assert_eq!(f.u64(empty_array(), c"count"), Some(0));
            assert_eq!(f.needs(empty_array(), c"count"), Some(()));
        }
        assert!(!f.is_off());
    }

    #[test]
    fn a_missing_selector_switches_the_feature_off() {
        let f = Feature::new("test");
        let a = empty_array();
        unsafe {
            assert_eq!(f.f32_for(a, c"brightnessForKeyboardRenamedByApple:", 1), None);
            assert!(f.is_off());
            // Off stays off: nothing more is sent, not even a selector that exists.
            assert_eq!(f.u64(a, c"count"), None);
        }
        // Every kind of send has the same check.
        unsafe {
            assert_eq!(Feature::new("test").needs(a, c"nope"), None);
            assert_eq!(Feature::new("test").id(a, c"nope"), None);
            assert_eq!(Feature::new("test").id_at(a, c"nope:", 0), None);
            assert_eq!(Feature::new("test").u64(a, c"nope"), None);
            assert_eq!(Feature::new("test").set_f32_for(a, c"nope:for:", 0.5, 1), None);
        }
    }

    #[test]
    fn an_exception_switches_the_feature_off() {
        let f = Feature::new("test");
        // NSRangeException: would end the process without the guard.
        assert_eq!(unsafe { f.id_at(empty_array(), c"objectAtIndex:", 99) }, None);
        assert!(f.is_off());
    }

    #[test]
    fn one_feature_failing_leaves_others_on() {
        let (a, b) = (Feature::new("a"), Feature::new("b"));
        unsafe {
            assert_eq!(a.u64(std::ptr::null_mut(), c"count"), None);
            assert_eq!(b.u64(empty_array(), c"count"), Some(0));
        }
        assert!(a.is_off() && !b.is_off());
    }
}
