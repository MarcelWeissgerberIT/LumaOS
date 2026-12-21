// Offline UI with one command stream, no system calls and no imports.
#[macro_use]
mod language;

#[allow(dead_code)]
mod console;
mod policy;
mod studio;
mod system;
use std::cell::RefCell;
struct Web {
    app: console::Console,
    input: String,
    output: String,
}
impl Web {
    fn new() -> Self {
        Self {
            app: console::Console::new(),
            input: String::new(),
            output: String::new(),
        }
    }
}
thread_local! {
    static DATA: RefCell<Web> = RefCell::new(Web::new());
}

// Two-byte ISO 639-1 code from the active catalog, valid for the instance lifetime.
#[unsafe(no_mangle)]
pub extern "C" fn language_code() -> *const u8 {
    language::current().as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn reset() {
    DATA.set(Web::new());
}

#[unsafe(no_mangle)]
pub extern "C" fn key(c: u32) {
    DATA.with_borrow_mut(|w| {
        if w.input.len() <= 96 {
            w.input.push(char::from_u32(c).unwrap_or('\0'));
        }
    });
}
#[unsafe(no_mangle)]
pub extern "C" fn run() -> usize {
    DATA.with_borrow_mut(|w| {
        w.output = w.app.execute(&w.input);
        w.input.clear();
        w.output.len()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn ptr() -> *const u8 {
    DATA.with_borrow(|w| w.output.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn phase() -> u32 {
    DATA.with_borrow(|w| w.app.state.phase as u32)
}
#[unsafe(no_mangle)]
pub extern "C" fn stopped() -> u32 {
    DATA.with_borrow(|w| w.app.state.stopped as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn stage() -> u32 {
    DATA.with_borrow(|w| w.app.assistant.stage as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn app_state() -> u32 {
    DATA.with_borrow(|w| w.app.studio.state())
}
