// Each terminal process and WebAssembly instance has its own language.
use std::cell::Cell;
thread_local! {
    static CURRENT: Cell<&'static str> = const { Cell::new("en") };
}

pub fn current() -> &'static str {
    CURRENT.get()
}

// Keep each format string literal so rustc checks its named placeholders.
macro_rules! render {
    ($lang:ident, $id:ident, ()) => { crate::language::$lang::text!($id) };
    ($lang:ident, $id:ident, ($($args:tt)+)) => {
        format!(crate::language::$lang::text!($id), $($args)+)
    };
}

macro_rules! catalogs {
    ($($lang:ident),+) => {
        $(
            pub(crate) mod $lang {
                include!(concat!("locales/", stringify!($lang), ".inc"));
                pub(crate) use text;
            }
        )+

        pub fn set(code: &str) -> bool {
            match code {
                $(stringify!($lang) => CURRENT.set(stringify!($lang)),)+
                _ => return false,
            }
            true
        }

        macro_rules! translated {
            ($id:ident, $args:tt) => {
                match crate::language::current() {
                    $(stringify!($lang) => render!($lang, $id, $args),)+
                    _ => unreachable!(),
                }
            };
        }
    };
}

catalogs!(en, de, zh, fr, it, fi);

macro_rules! text {
    ($id:ident) => {
        translated!($id, ())
    };
}

macro_rules! format_text {
    ($id:ident, $($args:tt)+) => { translated!($id, ($($args)+)) };
}
