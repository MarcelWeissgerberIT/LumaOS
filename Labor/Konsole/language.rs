// Each terminal process and WebAssembly instance has its own language.
use std::cell::Cell;
thread_local! {
    static GERMAN: Cell<bool> = const { Cell::new(false) };
}

pub fn german() -> bool {
    GERMAN.get()
}

pub fn set_german(value: bool) {
    GERMAN.set(value);
}

pub(crate) mod en {
    include!("locales/en.inc");
    pub(crate) use text;
}

pub(crate) mod de {
    include!("locales/de.inc");
    pub(crate) use text;
}

macro_rules! text {
    ($id:ident) => {
        if crate::language::german() {
            crate::language::de::text!($id)
        } else {
            crate::language::en::text!($id)
        }
    };
}

// Keep both format strings as literals so rustc checks each placeholder.
macro_rules! format_text {
    ($id:ident, $($args:tt)*) => {
        if crate::language::german() {
            format!(crate::language::de::text!($id), $($args)*)
        } else {
            format!(crate::language::en::text!($id), $($args)*)
        }
    };
}
