//! Narrow parameter profiles for authorization code flows. Only exact
//! HTTPS authorization endpoints select the corresponding provider.
//! The application server remains the OAuth client and checks the grant.
use super::{get, starts};

pub(super) const GOOGLE: u64 = 1;
pub(super) const GITHUB: u64 = 2;

pub(super) fn token(p: u64, n: u64, base64: bool) -> bool {
    let mut i = 0u64;
    while i < n {
        let c = get(p + i);
        if !(c >= 65 && c <= 90
            || c >= 97 && c <= 122
            || c >= 48 && c <= 57
            || c == 45
            || c == 95
            || (!base64 && (c == 46 || c == 126)))
        {
            return false;
        }
        i = i + 1;
    }
    n > 0
}

pub(super) fn identify(p: u64, n: u64) -> u64 {
    if starts(
        p,
        n,
        b"https://accounts.google.com/o/oauth2/v2/auth\0" as *const _ as u64,
        true,
    ) {
        GOOGLE
    } else if starts(
        p,
        n,
        b"https://github.com/login/oauth/authorize\0" as *const _ as u64,
        true,
    ) {
        GITHUB
    } else {
        0
    }
}

fn boolean(value: u64, n: u64) -> bool {
    starts(value, n, b"true\0" as *const _ as u64, true)
        || starts(value, n, b"false\0" as *const _ as u64, true)
}
fn digits(value: u64, n: u64) -> bool {
    let mut i = 0u64;
    while i < n {
        if get(value + i) < 48 || get(value + i) > 57 {
            return false;
        }
        i = i + 1;
    }
    n > 0
}
fn prompt(value: u64, n: u64) -> bool {
    if starts(value, n, b"none\0" as *const _ as u64, true) {
        return true;
    }
    let mut seen = 0u64;
    let mut p = value;
    let end = value + n;
    while p < end {
        let start = p;
        while p < end && get(p) != 32 {
            p = p + 1;
        }
        let bit = if starts(start, p - start, b"consent\0" as *const _ as u64, true) {
            1u64
        } else if starts(
            start,
            p - start,
            b"select_account\0" as *const _ as u64,
            true,
        ) {
            2
        } else {
            return false;
        };
        if seen & bit != 0 || p + 1 == end {
            return false;
        }
        seen = seen | bit;
        p = p + 1;
    }
    seen != 0
}
// One distinct bit per parameter. Zero always rejects the entire URL.
pub(super) fn option(provider: u64, key: u64, k: u64, value: u64, n: u64) -> u64 {
    if provider == GOOGLE {
        if starts(key, k, b"access_type\0" as *const _ as u64, true)
            && (starts(value, n, b"online\0" as *const _ as u64, true)
                || starts(value, n, b"offline\0" as *const _ as u64, true))
        {
            return 256;
        }
        if starts(key, k, b"include_granted_scopes\0" as *const _ as u64, true) && boolean(value, n)
        {
            return 512;
        }
        if starts(key, k, b"prompt\0" as *const _ as u64, true) && prompt(value, n) {
            return 1024;
        }
        if starts(key, k, b"hd\0" as *const _ as u64, true) && token(value, n, false) {
            return 2048;
        }
        if starts(key, k, b"login_hint\0" as *const _ as u64, true) && n <= 254 {
            return 4096;
        }
    } else if provider == GITHUB {
        if starts(key, k, b"allow_signup\0" as *const _ as u64, true) && boolean(value, n) {
            return 256;
        }
        if starts(key, k, b"prompt\0" as *const _ as u64, true)
            && starts(value, n, b"select_account\0" as *const _ as u64, true)
        {
            return 512;
        }
        if starts(key, k, b"login\0" as *const _ as u64, true) && token(value, n, false) {
            return 1024;
        }
    }
    0
}
pub(super) fn response(provider: u64, key: u64, k: u64, value: u64, n: u64) -> u64 {
    if starts(key, k, b"code\0" as *const _ as u64, true) {
        // Google authorization codes may contain a slash. No decoded
        // value is reconstructed as a URL or rendered in the browser.
        if provider == GOOGLE {
            let mut i = 0u64;
            while i < n {
                if get(value + i) != 47 && !token(value + i, 1, false) {
                    return 0;
                }
                i = i + 1;
            }
        } else if !token(value, n, false) {
            return 0;
        }
        return 2;
    }
    if starts(key, k, b"error\0" as *const _ as u64, true)
        && starts(value, n, b"access_denied\0" as *const _ as u64, true)
    {
        return 4;
    }
    if provider == GOOGLE {
        if starts(key, k, b"iss\0" as *const _ as u64, true)
            && starts(
                value,
                n,
                b"https://accounts.google.com\0" as *const _ as u64,
                true,
            )
        {
            return 8;
        }
        if starts(key, k, b"scope\0" as *const _ as u64, true) {
            return 16;
        }
        if starts(key, k, b"authuser\0" as *const _ as u64, true) && digits(value, n) {
            return 32;
        }
        if starts(key, k, b"prompt\0" as *const _ as u64, true) && prompt(value, n) {
            return 64;
        }
        if starts(key, k, b"hd\0" as *const _ as u64, true) && token(value, n, false) {
            return 128;
        }
    }
    0
}
