//! Host tests for the same provider rules compiled into the guest.
//! rustc --edition=2021 --test browser/test_providers.rs -o build/providers
#[path = "providers.rs"]
mod profiles;
use profiles::{GITHUB, GOOGLE};
use std::ffi::CStr;

// These two adapters replace EL1 byte access and comparison of a span
// with a NUL-terminated constant. All input spans below borrow live strings.
fn get(p: u64) -> u64 {
    unsafe { *(p as *const u8) as u64 }
}
fn starts(p: u64, n: u64, word: u64, exact: bool) -> bool {
    assert!(exact);
    let bytes = unsafe { std::slice::from_raw_parts(p as *const u8, n as usize) };
    let literal = unsafe { CStr::from_ptr(word as *const _) };
    bytes == literal.to_bytes()
}
fn identify(url: &str) -> u64 {
    profiles::identify(url.as_ptr() as u64, url.len() as u64)
}
fn mask(provider: u64, params: &[(&str, &str)], reply: bool) -> u64 {
    let parse = if reply {
        profiles::response
    } else {
        profiles::option
    };
    let mut bits = 0;
    for &(k, v) in params {
        let id = parse(
            provider,
            k.as_ptr() as u64,
            k.len() as u64,
            v.as_ptr() as u64,
            v.len() as u64,
        );
        if id == 0 || bits & id != 0 {
            return 0;
        }
        bits |= id;
    }
    bits
}
#[test]
fn endpoint_matches_the_whole_path() {
    for (url, expected) in [
        ("https://accounts.google.com/o/oauth2/v2/auth", GOOGLE),
        ("https://github.com/login/oauth/authorize", GITHUB),
    ] {
        assert_eq!(identify(url), expected);
        assert_eq!(identify(&format!("{url}/other")), 0);
        assert_eq!(identify(&url.replace(".com/", ".com.example/")), 0);
        assert_eq!(identify(&url.replace("https:", "http:")), 0);
        assert_eq!(identify(&url.replace(".com/", ".com:8443/")), 0);
    }
}
#[test]
fn separate_authorization_options() {
    let google = [
        ("access_type", "online"),
        ("include_granted_scopes", "true"),
        ("prompt", "consent select_account"),
        ("login_hint", "person@example.invalid"),
        ("hd", "example.invalid"),
    ];
    let github = [
        ("allow_signup", "false"),
        ("login", "example"),
        ("prompt", "select_account"),
    ];
    assert_ne!(mask(GOOGLE, &google, false), 0);
    assert_ne!(mask(GITHUB, &github, false), 0);
    assert_eq!(mask(GITHUB, &google, false), 0);
    assert_eq!(mask(GOOGLE, &github, false), 0);
    for issuer in [GOOGLE, GITHUB, 0] {
        assert_eq!(
            mask(issuer, &[("client_secret", "not-a-request-field")], false),
            0
        );
        assert_eq!(mask(issuer, &[("prompt", "consent consent")], false), 0);
    }
}
#[test]
fn decoded_callback_fields_are_bound_to_issuer() {
    let reply = [
        ("code", "4/0_sample-code"),
        ("iss", "https://accounts.google.com"),
        ("authuser", "0"),
        ("prompt", "consent"),
        ("scope", "openid profile email"),
        ("hd", "example.invalid"),
    ];
    assert_eq!(mask(GOOGLE, &reply, true) & 7, 2);
    assert_eq!(mask(GITHUB, &reply, true), 0);
    assert_eq!(mask(0, &reply, true), 0);
    assert_eq!(
        mask(
            GOOGLE,
            &[("iss", "https://accounts.google.com.example")],
            true
        ),
        0
    );
    assert_eq!(mask(GOOGLE, &[("authuser", "not-a-number")], true), 0);
    assert_eq!(mask(GITHUB, &[("code", "example_code")], true), 2);
    for issuer in [GOOGLE, GITHUB, 0] {
        assert_eq!(mask(issuer, &[("error", "access_denied")], true), 4);
        assert_eq!(mask(issuer, &[("code", "a"), ("code", "b")], true), 0);
        assert_eq!(mask(issuer, &[("access_token", "not-a-code")], true), 0);
    }
}
