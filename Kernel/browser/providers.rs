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
    ) || starts(
        p,
        n,
        b"https://accounts.google.com:443/o/oauth2/v2/auth\0" as *const _ as u64,
        true,
    ) {
        GOOGLE
    } else if starts(
        p,
        n,
        b"https://github.com/login/oauth/authorize\0" as *const _ as u64,
        true,
    ) || starts(
        p,
        n,
        b"https://github.com:443/login/oauth/authorize\0" as *const _ as u64,
        true,
    ) {
        GITHUB
    } else {
        0
    }
}

// Registered app callbacks may dispatch by a named provider. The value
// must agree with the reviewed authorization endpoint, never a URL or
// another application-supplied destination.
pub(super) fn selector(provider: u64, key: u64, k: u64, value: u64, n: u64) -> bool {
    (starts(key, k, b"loginSocial\0" as *const _ as u64, true)
        || starts(key, k, b"authclient\0" as *const _ as u64, true))
        && ((provider == GOOGLE && starts(value, n, b"google\0" as *const _ as u64, true))
            || (provider == GITHUB && starts(value, n, b"github\0" as *const _ as u64, true)))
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
// A subset of BCP 47 for Google's sign-in language hint. The primary
// language must use letters, the remaining subtags may include digits.
fn language(value: u64, n: u64) -> bool {
    let mut p = value;
    let end = value + n;
    if n < 2 || n > 63 {
        return false;
    }
    let mut first = true;
    loop {
        let start = p;
        while p < end && get(p) != 45 {
            let c = get(p);
            if !(c >= 65 && c <= 90 || c >= 97 && c <= 122 || (!first && c >= 48 && c <= 57)) {
                return false;
            }
            p = p + 1;
        }
        let length = p - start;
        if length == 0 || length > 8 || (first && length < 2) {
            return false;
        }
        if p == end {
            return true;
        }
        first = false;
        p = p + 1;
    }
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
        // Some OIDC clients explicitly specify the default for code.
        // Keep the response on the original HTTPS query callback.
        if starts(key, k, b"response_mode\0" as *const _ as u64, true)
            && starts(value, n, b"query\0" as *const _ as u64, true)
        {
            return 65536;
        }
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
        if starts(key, k, b"hd\0" as *const _ as u64, true)
            && (token(value, n, false) || (n == 1 && get(value) == 42))
        {
            return 2048;
        }
        if starts(key, k, b"login_hint\0" as *const _ as u64, true) && n <= 254 {
            return 4096;
        }
        if starts(key, k, b"hl\0" as *const _ as u64, true) && language(value, n) {
            return 8192;
        }
        // Display preferences are passed through as hints. Even "popup"
        // continues in the same tab, under the same return permission.
        if starts(key, k, b"display\0" as *const _ as u64, true)
            && (starts(value, n, b"page\0" as *const _ as u64, true)
                || starts(value, n, b"popup\0" as *const _ as u64, true)
                || starts(value, n, b"touch\0" as *const _ as u64, true)
                || starts(value, n, b"wap\0" as *const _ as u64, true))
        {
            return 16384;
        }
        if starts(
            key,
            k,
            b"enable_granular_consent\0" as *const _ as u64,
            true,
        ) && boolean(value, n)
        {
            return 32768;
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
const DESCRIPTION: u64 = 256;
const ERROR_URI: u64 = 512;

// Require the original state plus exactly one result, irrespective of
// field order. Error metadata is never part of a successful response.
pub(super) fn complete(seen: u64) -> bool {
    if seen & 7 == 3 {
        return seen & (DESCRIPTION | ERROR_URI) == 0;
    }
    // An issuer may identify itself even on an error.
    seen & 7 == 5 && seen & (16 | 32 | 64 | 128) == 0
}
pub(super) fn response(provider: u64, key: u64, k: u64, value: u64, n: u64) -> u64 {
    if n == 0 {
        return 0;
    }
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
    if starts(key, k, b"error\0" as *const _ as u64, true) {
        // RFC 6749 §4.1.2.1. Return a failure to the original client with
        // matching state. Never retry a failed grant on the user's behalf.
        if starts(value, n, b"access_denied\0" as *const _ as u64, true)
            || starts(value, n, b"invalid_request\0" as *const _ as u64, true)
            || starts(value, n, b"unauthorized_client\0" as *const _ as u64, true)
            || starts(
                value,
                n,
                b"unsupported_response_type\0" as *const _ as u64,
                true,
            )
            || starts(value, n, b"invalid_scope\0" as *const _ as u64, true)
            || starts(value, n, b"server_error\0" as *const _ as u64, true)
            || starts(
                value,
                n,
                b"temporarily_unavailable\0" as *const _ as u64,
                true,
            )
            || (provider == GITHUB
                && (starts(
                    value,
                    n,
                    b"application_suspended\0" as *const _ as u64,
                    true,
                ) || starts(
                    value,
                    n,
                    b"redirect_uri_mismatch\0" as *const _ as u64,
                    true,
                )))
            || (provider == GOOGLE
                && (starts(value, n, b"login_required\0" as *const _ as u64, true)
                    || starts(value, n, b"interaction_required\0" as *const _ as u64, true)
                    || starts(
                        value,
                        n,
                        b"account_selection_required\0" as *const _ as u64,
                        true,
                    )
                    || starts(value, n, b"consent_required\0" as *const _ as u64, true)))
        {
            return 4;
        }
        return 0;
    }
    if starts(key, k, b"error_description\0" as *const _ as u64, true) {
        let mut i = 0u64;
        while i < n {
            let c = get(value + i);
            if c < 32 || c > 126 || c == 34 || c == 92 {
                return 0;
            }
            i = i + 1;
        }
        return DESCRIPTION;
    }
    // This is opaque error metadata passed to the verified callback.
    // Never open the help link or substitute it for a redirect target.
    if provider == GITHUB
        && starts(key, k, b"error_uri\0" as *const _ as u64, true)
        && (starts(value, n, b"/apps/\0" as *const _ as u64, false)
            || starts(
                value,
                n,
                b"https://docs.github.com/\0" as *const _ as u64,
                false,
            ))
    {
        return ERROR_URI;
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
