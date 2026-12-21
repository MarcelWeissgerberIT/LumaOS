//! Match the guest's framebuffer to the initial usable Cocoa full-screen
//! rectangle. Screen access stays in the Mac launcher, on the main thread.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub fn viewport() -> Option<(u32, u32)> {
    use std::ffi::{c_char, c_void};
    type Id = *mut c_void;
    #[repr(C)]
    struct Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    }
    #[repr(C)]
    struct Insets {
        top: f64,
        left: f64,
        bottom: f64,
        right: f64,
    }
    #[link(name = "AppKit", kind = "framework")]
    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn sel_registerName(name: *const c_char) -> Id;
        fn objc_msgSend();
        fn objc_autoreleasePoolPush() -> Id;
        fn objc_autoreleasePoolPop(pool: Id);
    }
    // SAFETY: Each selector has the exact signature used by its typed send
    // on Apple's ARM64 ABI. No Objective-C objects escape the pool. macOS
    // 11 lacks safeAreaInsets so first query respondsToSelector:.
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let send = objc_msgSend as *const ();
        let object: unsafe extern "C" fn(Id, Id) -> Id = std::mem::transmute(send);
        let screen = object(
            objc_getClass(c"NSScreen".as_ptr()),
            sel_registerName(c"mainScreen".as_ptr()),
        );
        let result = if screen.is_null() {
            None
        } else {
            let frame: unsafe extern "C" fn(Id, Id) -> Rect = std::mem::transmute(send);
            let area: unsafe extern "C" fn(Id, Id) -> Insets = std::mem::transmute(send);
            let responds: unsafe extern "C" fn(Id, Id, Id) -> bool = std::mem::transmute(send);
            let rect = frame(screen, sel_registerName(c"frame".as_ptr()));
            let key = sel_registerName(c"safeAreaInsets".as_ptr());
            let (mut width, mut height) = (rect.w, rect.h);
            if responds(
                screen,
                sel_registerName(c"respondsToSelector:".as_ptr()),
                key,
            ) {
                let margin = area(screen, key);
                width -= margin.left + margin.right;
                height -= margin.top + margin.bottom;
            }
            if width >= 320. && height >= 240. {
                Some((width.round() as u32, height.round() as u32))
            } else {
                None
            }
        };
        objc_autoreleasePoolPop(pool);
        result
    }
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
pub fn viewport() -> Option<(u32, u32)> {
    None
}
