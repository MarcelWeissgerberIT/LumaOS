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
    let bytes = unsafe { std::slice::from_raw_parts(p as *const u8, n as usize) };
    let literal = unsafe { CStr::from_ptr(word as *const _) };
    if exact {
        bytes == literal.to_bytes()
    } else {
        bytes.starts_with(literal.to_bytes())
    }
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
        assert_eq!(identify(&url.replace(".com/", ".com:443/")), expected);
        assert_eq!(identify(&url.replace(".com/", ".com:0443/")), 0);
        assert_eq!(identify(&url.replace(".com/", ".com:4430/")), 0);
        assert_eq!(identify(&url.replace(".com/", ".com:443//")), 0);
        assert_eq!(identify(&format!("{url}/other")), 0);
        assert_eq!(identify(&url.replace(".com/", ".com.example/")), 0);
        assert_eq!(identify(&url.replace("https:", "http:")), 0);
        assert_eq!(identify(&url.replace(".com/", ".com:8443/")), 0);
    }
}
#[test]
fn explicit_query_mode_stays_in_the_google_code_flow() {
    let query = ("response_mode", "query");
    assert_ne!(mask(GOOGLE, &[query], false), 0);
    for mode in [
        "",
        "fragment",
        "form_post",
        "web_message",
        "query.jwt",
        "Query",
    ] {
        assert_eq!(mask(GOOGLE, &[("response_mode", mode)], false), 0);
    }
    assert_eq!(mask(GOOGLE, &[query, query], false), 0);
    assert_eq!(mask(GITHUB, &[query], false), 0);
    assert_eq!(mask(0, &[query], false), 0);
    assert_eq!(mask(GOOGLE, &[query], true), 0);
}
#[test]
fn separate_authorization_options() {
    let google = [
        ("access_type", "online"),
        ("include_granted_scopes", "true"),
        ("prompt", "consent select_account"),
        ("login_hint", "person@example.invalid"),
        ("hd", "example.invalid"),
        ("hl", "zh-Hans"),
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
    for locale in ["it", "fr-CA", "zh-Hant-HK", "es-419"] {
        assert_ne!(mask(GOOGLE, &[("hl", locale)], false), 0);
    }
    for locale in ["", "-en", "en-", "en--US", "0a", "de_DE", "en-abcdefghij"] {
        assert_eq!(mask(GOOGLE, &[("hl", locale)], false), 0);
    }
    for value in ["page", "popup", "touch", "wap"] {
        let params = [("display", value), ("enable_granular_consent", "true")];
        assert_ne!(mask(GOOGLE, &params, false), 0);
        assert_eq!(mask(GITHUB, &params, false), 0);
        assert_eq!(mask(0, &params, false), 0);
    }
    for option in [("display", "window"), ("enable_granular_consent", "yes")] {
        assert_eq!(mask(GOOGLE, &[option], false), 0);
    }
    assert_eq!(
        mask(GOOGLE, &[("display", "page"), ("display", "page")], false),
        0
    );
    assert_ne!(mask(GOOGLE, &[("hd", "*")], false), 0);
    assert_eq!(mask(GOOGLE, &[("hd", "*")], true), 0);
    for issuer in [GOOGLE, GITHUB, 0] {
        assert_eq!(
            mask(issuer, &[("client_secret", "not-a-request-field")], false),
            0
        );
        assert_eq!(mask(issuer, &[("prompt", "consent consent")], false), 0);
    }
}
#[test]
fn callback_distinguishes_denial_from_success() {
    let fields = [
        ("error_uri", "https://docs.github.com/en/apps/oauth-apps"),
        ("error_description", "You declined."),
        ("error", "access_denied"),
    ];
    let denial = mask(GITHUB, &fields, true);
    assert!(profiles::complete(denial | 1));
    assert!(!profiles::complete(denial));
    assert!(!profiles::complete(denial | 1 | 2));
    assert_eq!(mask(GOOGLE, &fields, true), 0);
    assert_eq!(mask(GITHUB, &[("error_uri", "//bad.invalid")], true), 0);
    assert_eq!(mask(GITHUB, &[("error_description", "bad\n")], true), 0);
    assert!(profiles::complete(
        mask(GOOGLE, &[("error", "login_required")], true) | 1
    ));
    assert_eq!(mask(GITHUB, &[("error", "login_required")], true), 0);
    let mixed = mask(GITHUB, &[("code", "a"), ("error_description", "no")], true);
    assert!(!profiles::complete(mixed | 1));
    assert!(!profiles::complete(1));
    assert!(profiles::complete(
        mask(GITHUB, &[("code", "ok")], true) | 1
    ));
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

// Run the actual guest state machine with an in-memory transport. This
// checks complete, provider-specific URLs without DNS, public requests,
// trust overrides or any production special case for loopback.
macro_rules! say {
    ($message:literal) => {};
}
#[path = "oauth.rs"]
mod oauth;

const SIZE: u64 = 16;
const METHOD: u64 = 88;
const PAYLOAD: u64 = 96;
const CROSS: u64 = 104;
const URL: u64 = 128;
const URL_LIMIT: u64 = 512;
const FLOW: u64 = 1024;
const POST_BODY: u64 = 4096;
const BODY: u64 = 8192;
const WEB_POST: u64 = 1;
const WEB_REVIEW_CODE: u64 = 600;
const CANCEL: u64 = 0;
struct Page {
    n: u64,
    status: u64,
}

fn set(p: u64, c: u64) {
    unsafe {
        *(p as *mut u8) = c as u8;
    }
}
fn at(p: u64) -> u64 {
    if p == CANCEL {
        return 0;
    }
    unsafe { *(p as *const u64) }
}
fn save(p: u64, value: u64) {
    unsafe {
        *(p as *mut u64) = value;
    }
}
fn text(p: u64, n: u64) -> String {
    let bytes = unsafe { std::slice::from_raw_parts(p as *const u8, n as usize) };
    std::str::from_utf8(bytes).unwrap().to_owned()
}
fn valid(p: u64, n: u64) -> bool {
    n > 0 && n <= URL_LIMIT && text(p, n).bytes().all(|c| c.is_ascii_graphic())
}
mod vault {
    pub fn copy(dst: u64, src: u64, n: u64) {
        unsafe {
            std::ptr::copy(src as *const u8, dst as *mut u8, n as usize);
        }
    }
    pub fn clear(p: u64, n: u64) {
        unsafe {
            std::ptr::write_bytes(p as *mut u8, 0, n as usize);
        }
    }
}
mod net {
    use super::*;
    use std::cell::RefCell;
    pub const AUTH_URL: u64 = 2048;
    thread_local! {
        static NEXT: RefCell<String> = RefCell::default();
        pub static FOLLOW: RefCell<std::collections::VecDeque<(u64, String)>> = RefCell::default();
        pub static REQUESTS: RefCell<Vec<String>> = RefCell::default();
    }
    pub fn time() -> u64 {
        1000
    }
    pub fn redirect(url: &str) {
        assert!(url.len() <= AUTH_URL as usize);
        NEXT.with(|slot| *slot.borrow_mut() = url.into());
    }
    pub fn location(dst: u64) -> u64 {
        NEXT.with(|slot| {
            let url = slot.take();
            let n = url.len() as u64;
            vault::copy(dst, url.as_ptr() as u64, n);
            n
        })
    }
    // URL resolution runs in the real HTTP parser in the ARM64 tests.
    // Hand the broker the corresponding absolute target here.
    pub fn navigation_location(dst: u64) -> u64 {
        location(dst)
    }
    pub fn redirect_status(code: u64) -> bool {
        matches!(code, 301 | 302 | 303 | 307 | 308)
    }
    // Only canonical HTTPS fixture URLs on default ports in this unit
    // test. Actual host/port checks run via test_zunder_oauth.py in QEMU.
    pub fn same_origin(a: u64, na: u64, b: u64, nb: u64) -> bool {
        let a = text(a, na);
        let b = text(b, nb);
        a.starts_with("https://")
            && b.starts_with("https://")
            && a[8..].split('/').next() == b[8..].split('/').next()
    }
}
fn download(url: u64, n: u64, destination: u64, secure: bool) -> Page {
    assert!(secure);
    let slot = destination - BODY;
    assert_eq!(at(slot + METHOD), 0);
    assert_eq!(at(slot + PAYLOAD), 0);
    if !oauth::provider(slot + FLOW) {
        assert_eq!(at(slot + CROSS), 1);
        assert!((FLOW..POST_BODY).all(|offset| get(slot + offset) == 0));
    }
    net::REQUESTS.with(|requests| requests.borrow_mut().push(text(url, n)));
    if let Some((status, target)) = net::FOLLOW.with(|list| list.borrow_mut().pop_front()) {
        net::redirect(&target);
        return Page { status, n: 0 };
    }
    Page { status: 200, n: 0 }
}
fn ceremony(provider: u64, answer: &str, accept: bool) {
    flow(provider, "opaque_test_state", Some(answer), accept);
}
fn flow(provider: u64, state: &str, answer: Option<&str>, accept: bool) {
    routed(provider, state, "", answer, accept, &[]);
}
fn begin_provider(
    memory: &mut [u64; 3072],
    provider: u64,
    state: &str,
    suffix: &str,
    rejected: bool,
) -> Option<(u64, &'static str)> {
    assert_eq!(FLOW + oauth::BYTES, POST_BODY);
    // All guest reads/writes land in two aligned, zeroed 12 KiB slots.
    let slot = memory.as_mut_ptr() as u64;
    let next = slot + 12288;
    let app = "https://studio.example/start";
    let callback = "https://studio.example/return";
    let encoded = suffix
        .replace('%', "%25")
        .replace('?', "%3F")
        .replace('&', "%26")
        .replace('=', "%3D")
        .replace('#', "%23");
    let (endpoint, extra, choose) = match provider {
        GOOGLE => (
            "https://accounts.google.com/o/oauth2/v2/auth",
            "response_type=code&response_mode=query&prompt=select_account&hl=zh-Hans&scope=openid+profile",
            "https://accounts.google.com/signin/chooser",
        ),
        GITHUB => (
            "https://github.com/login/oauth/authorize",
            "allow_signup=false&scope=read%3Auser&prompt=select_account",
            "https://github.com/login",
        ),
        _ => unreachable!(),
    };
    let grant = format!(
        "{endpoint}?client_id=client&{extra}&state={state}\
         &redirect_uri=https%3A%2F%2Fstudio.example%2Freturn{encoded}\
         &code_challenge={}&code_challenge_method=S256",
        "Z".repeat(43)
    );
    save(slot + SIZE, app.len() as u64);
    vault::copy(slot + URL, app.as_ptr() as u64, app.len() as u64);
    net::redirect(&grant);
    let dialog = oauth::review(slot, Page { status: 302, n: 0 });
    if rejected {
        assert_eq!(dialog.status, 7);
        assert!(!oauth::ready(slot + FLOW));
        assert!(net::REQUESTS.with(|log| log.take()).is_empty());
        return None;
    }
    assert_eq!(dialog.status, WEB_REVIEW_CODE);
    assert_eq!(
        text(slot + BODY, dialog.n),
        format!("{endpoint}\n{callback}")
    );
    assert!(oauth::ready(slot + FLOW));
    // The production broker moves only the flow to a fresh job between
    // review and approval. No pointer may outlive that first allocation.
    vault::copy(next + FLOW, slot + FLOW, oauth::BYTES);
    vault::clear(slot, 12288);
    let (slot, next) = (next, slot);
    save(slot + METHOD, 75); // WEB_AUTHORIZE
    oauth::activate(slot);
    assert_eq!(oauth::authorize(slot).status, 200);
    assert_eq!(net::REQUESTS.with(|log| log.take()), [grant]);
    assert_eq!(text(slot + URL, at(slot + SIZE)), endpoint);
    assert!((POST_BODY..BODY).all(|offset| get(slot + offset) == 0));
    save(next + SIZE, choose.len() as u64);
    vault::copy(next + URL, choose.as_ptr() as u64, choose.len() as u64);
    oauth::resume_get(next, slot, next + URL, choose.len() as u64);
    assert!(!oauth::provider(slot + FLOW));
    assert!(oauth::provider(next + FLOW));
    Some((next, choose))
}
fn routed(
    provider: u64,
    state: &str,
    suffix: &str,
    answer: Option<&str>,
    accept: bool,
    redirects: &[&str],
) {
    let mut memory = Box::new([0u64; 3072]);
    let Some((next, choose)) =
        begin_provider(&mut memory, provider, state, suffix, answer.is_none())
    else {
        return;
    };
    let answer = answer.unwrap();
    let callback = "https://studio.example/return";
    // Each synthetic user interaction gets one redirect then a 200 page.
    // Navigation must preserve the cumulative limit and hide parameters.
    // Exercise the last byte before the response body. The in-memory
    // transport leaves that body untouched, even at the full URL limit.
    set(next + BODY, 0xA5);
    for i in 0..16 {
        let mut step = format!("{choose}?step={i}");
        if i == 0 {
            step.push_str(&"A".repeat(net::AUTH_URL as usize - step.len()));
        }
        net::redirect(&step);
        assert_eq!(
            oauth::finish(next, [307, 308, 301, 302, 303][i % 5]).status,
            200
        );
        assert_eq!(net::REQUESTS.with(|log| log.take()), [step]);
        assert_eq!(text(next + URL, at(next + SIZE)), choose);
        assert_eq!(get(next + BODY), 0xA5);
    }
    if answer.is_empty() {
        net::redirect(choose);
        assert_eq!(oauth::finish(next, 307).status, 7);
        assert!(net::REQUESTS.with(|log| log.take()).is_empty());
        return;
    }
    let target = format!("{callback}?{answer}");
    // The consent POST has completed. The callback and any subsequent
    // requests must be fresh GETs with no provider permission or payload.
    save(next + METHOD, WEB_POST);
    save(next + PAYLOAD, 42);
    net::redirect(&target);
    net::FOLLOW.with(|list| {
        *list.borrow_mut() = redirects
            .iter()
            .zip([307, 308, 301, 302, 303])
            .map(|(s, code)| (code, s.to_string()))
            .collect();
    });
    let page = oauth::finish(next, 303);
    let requests = net::REQUESTS.with(|log| log.take());
    assert!(net::FOLLOW.with(|list| list.take()).is_empty());
    let mut expected = vec![target.as_str()];
    if accept {
        assert_eq!(page.status, 200);
        expected.extend(redirects);
        assert_eq!(requests, expected);
        let last = expected.last().unwrap().split('?').next().unwrap();
        assert_eq!(text(next + URL, at(next + SIZE)), last);
        assert!(!oauth::provider(next + FLOW));
        assert!((FLOW..BODY).all(|offset| get(next + offset) == 0));
        assert_eq!(get(next + BODY), 0xA5);
        net::redirect(&target);
        assert_eq!(oauth::finish(next, 303).status, 7);
        assert!(net::REQUESTS.with(|log| log.take()).is_empty());
    } else {
        assert_eq!(page.status, 7);
        if redirects.is_empty() {
            assert!(requests.is_empty());
        } else {
            expected.extend(&redirects[..redirects.len() - 1]);
            assert_eq!(requests, expected);
            assert!(!oauth::provider(next + FLOW));
        }
    }
}
#[test]
fn total_redirect_budget_is_preserved() {
    ceremony(GITHUB, "", false);
}
#[test]
fn provider_get_statuses_cannot_forward_a_post_or_trigger_a_callback() {
    for profile in [GOOGLE, GITHUB] {
        for code in [301, 307, 308] {
            for post in [false, true] {
                let mut memory = Box::new([0u64; 3072]);
                let (slot, local) =
                    begin_provider(&mut memory, profile, "opaque_test_state", "", false).unwrap();
                if post {
                    save(slot + METHOD, WEB_POST);
                    save(slot + PAYLOAD, 42);
                    net::redirect(local);
                } else {
                    net::redirect("https://studio.example/return?code=ok&state=opaque_test_state");
                }
                assert_eq!(oauth::finish(slot, code).status, 7);
                assert!(net::REQUESTS.with(|log| log.take()).is_empty());
            }
        }
    }
}
#[test]
fn provider_post_becomes_get_without_leaving_the_approved_origin() {
    for profile in [GOOGLE, GITHUB] {
        for bad in [
            "https://other.example/consent",
            "https://studio.example/return?state=opaque_test_state&code=ok",
            "https://github.com:8443/login",
            "https://accounts.google.com/../login",
            "https://github.com/login#fragment",
        ] {
            let mut memory = Box::new([0u64; 3072]);
            let (slot, local) =
                begin_provider(&mut memory, profile, "opaque_test_state", "", false).unwrap();
            save(slot + METHOD, WEB_POST);
            save(slot + PAYLOAD, 42);
            net::redirect(local);
            let step = format!("{local}?step=next");
            net::FOLLOW.with(|list| {
                *list.borrow_mut() = [(307, step.clone()), (308, bad.to_string())].into();
            });
            assert_eq!(oauth::finish(slot, 303).status, 7);
            assert_eq!(net::REQUESTS.with(|log| log.take()), [local, &step]);
            assert_eq!(text(slot + URL, at(slot + SIZE)), local);
        }
    }
}
#[test]
fn google_authorization_code_and_errors() {
    ceremony(
        GOOGLE,
        "state=opaque_test_state&code=4%2F0_code&scope=openid+profile\
         &iss=https%3A%2F%2Faccounts.google.com&authuser=0&prompt=consent",
        true,
    );
    ceremony(
        GOOGLE,
        "error=interaction_required&state=opaque_test_state",
        true,
    );
    ceremony(
        GOOGLE,
        "code=4%2F0_code&state=opaque_test_state&iss=https%3A%2F%2Fother.example",
        false,
    );
}
#[test]
fn google_nonce_accepts_escaped_base64_only_in_the_request() {
    let app = "https://studio.example/start";
    let base64 = "0123456789ABCDEF%2B%2F%3D%3D";
    for (provider, expected) in [
        ("https://accounts.google.com/o/oauth2/v2/auth", true),
        ("https://github.com/login/oauth/authorize", false),
        ("https://provider.example/authorize", false),
    ] {
        for (nonce, ok) in [
            ("0123456789ABCDEF-_", true),
            (base64, expected),
            ("0123456789ABCDEF+%2F", false),
            ("0123456789ABCDE%3DF", false),
            ("0123456789ABCDEF%26code%3Dx", false),
            ("0123456789ABCDEF&nonce=other", false),
            (&"A".repeat(513), false),
        ] {
            let mut job = vec![0u64; 1536];
            let slot = job.as_mut_ptr() as u64;
            save(slot + SIZE, app.len() as u64);
            vault::copy(slot + URL, app.as_ptr() as u64, app.len() as u64);
            net::redirect(&format!(
                "{provider}?client_id=client&response_type=code&state=opaque_test_state\
                 &redirect_uri=https%3A%2F%2Fstudio.example%2Freturn&code_challenge={}\
                 &code_challenge_method=S256&nonce={nonce}",
                "Z".repeat(43)
            ));
            let page = oauth::review(slot, Page { status: 302, n: 0 });
            assert_eq!(page.status, if ok { WEB_REVIEW_CODE } else { 7 });
        }
    }
    ceremony(
        GOOGLE,
        &format!("state=opaque_test_state&code=ok&nonce={base64}"),
        false,
    );
}
#[test]
fn github_authorization_code_and_errors() {
    ceremony(GITHUB, "code=test_code&state=opaque_test_state", true);
    ceremony(
        GITHUB,
        "error=access_denied&error_uri=%2Fapps%2Fhelp%2F%23access-denied\
         &error_description=Declined.&state=opaque_test_state",
        true,
    );
    ceremony(
        GITHUB,
        "code=test_code&state=opaque_test_state&error=access_denied",
        false,
    );
    ceremony(GITHUB, "code=4%2F0_code&state=opaque_test_state", false);
}

#[test]
fn opaque_state_retains_every_byte_across_documents() {
    for profile in [GOOGLE, GITHUB] {
        let payload = "A".repeat(1020);
        let state = format!("{payload}%2B%2F%3D%3D");
        let answer = format!("state={payload}%2b/==&code=ok");
        flow(profile, &state, Some(&answer), true);
        flow(profile, &state, Some(&answer.replace("%2b", "%2f")), false);
        flow(profile, &state, Some(&answer.replace("%2b", "+")), false);
        for bad in [
            "short",
            "unsafe_test_state%26code%3Dtest",
            "opaque_test_state%3Dseparated",
            "opaque_test_state%3D%3D%3D",
            "opaque_test_state%",
            &"A".repeat(1025),
        ] {
            flow(profile, bad, None, false);
        }
    }
}
#[test]
fn callback_matches_state_beyond_the_old_record_boundary() {
    for profile in [GOOGLE, GITHUB] {
        for size in [448, 449, 512, 513, 1024] {
            let prefix = "A".repeat(size - 1);
            let state = format!("{prefix}B");
            let ok = format!("state={state}&code=ok");
            flow(profile, &state, Some(&ok), true);
            for other in [prefix.clone(), format!("{prefix}C"), format!("{state}B")] {
                let wrong = format!("state={other}&code=ok");
                flow(profile, &state, Some(&wrong), false);
            }
            let duplicate = format!("{ok}&state=opaque_test_state");
            flow(profile, &state, Some(&duplicate), false);
        }
    }
}

#[test]
fn reserved_routing_fields_are_exact_and_private() {
    let state = "opaque_test_state";
    let route = "?provider=test&connection=web&tenant=studio&locale=fi";
    let result = "code=test_grant&state=opaque_test_state";
    for profile in [GOOGLE, GITHUB] {
        let reply = format!("{}&{result}", &route[1..]);
        routed(profile, state, route, Some(&reply), true, &[]);
        for altered in [
            result.to_owned(),
            reply.replace("studio", "other"),
            reply.replace("&locale=fi", "&locale=fi&locale=fi"),
            reply.replace("&locale=fi", "&locale=fi-x"),
            reply.replace(
                "provider=test&connection=web",
                "connection=web&provider=test",
            ),
            reply.replace("locale=fi&", "locale=fi?"),
        ] {
            routed(profile, state, route, Some(&altered), false, &[]);
        }
        for suffix in [
            "?",
            "?tenant=",
            "?tenant=x&",
            "?tenant=a&tenant=b",
            "?code=grant",
            "?state=app",
            "?connection=http://bad.invalid",
            "?locale=de#hidden",
            "?connection=web%26state%3Dcopy",
            "?unknown=field",
        ] {
            routed(profile, state, suffix, None, false, &[]);
        }
    }
}
#[test]
fn callback_dispatch_is_bound_to_the_reviewed_provider() {
    let state = "opaque_test_state";
    let ok = "code=test_grant&state=opaque_test_state";
    for (profile, name, other) in [(GOOGLE, "google", "github"), (GITHUB, "github", "google")] {
        for key in ["loginSocial", "authclient"] {
            let query = format!("{key}={name}&tenant=studio");
            let registered = format!("?{query}");
            let reply = format!("{query}&{ok}");
            routed(profile, state, &registered, Some(&reply), true, &[]);
            for bad in [
                format!("?{key}={other}"),
                format!("?{key}={name}.example"),
                format!("?{key}={name}&{key}={name}"),
                format!("?loginSocial={name}&authclient={name}"),
                format!("?provider={name}&{query}"),
                format!("?{query}&connection={other}"),
                format!("?{key}={name}%26state%3Dx"),
            ] {
                routed(profile, state, &bad, None, false, &[]);
            }
            for altered in [
                reply.replace(name, other),
                format!("{reply}&{key}={name}"),
                format!("tenant=studio&{ok}"),
            ] {
                routed(profile, state, &registered, Some(&altered), false, &[]);
            }
            let follow = format!("https://studio.example/finish?{query}");
            routed(profile, state, &registered, Some(&reply), false, &[&follow]);
        }
    }
    for key in ["loginSocial", "authclient"] {
        assert!(!profiles::selector(
            0,
            key.as_ptr() as u64,
            key.len() as u64,
            "google".as_ptr() as u64,
            6
        ));
    }
}
#[test]
fn app_completion_gets_have_no_authorization_permission() {
    let reply = Some("code=test_grant&state=opaque_test_state");
    let mut next = vec!["https://studio.example/session?tenant=studio"];
    for target in [
        "https://other.example/home",
        "https://studio.example/home?code=echo",
        "https://studio.example/home#section",
        "https://studio.example/../home",
    ] {
        next.push(target);
        routed(GOOGLE, "opaque_test_state", "", reply, false, &next);
        next.pop();
    }
    next.extend([
        "https://studio.example/post-login",
        "https://studio.example/start",
        "https://studio.example/dashboard?locale=fi",
    ]);
    routed(GITHUB, "opaque_test_state", "", reply, true, &next);
    next.push("https://studio.example/extra");
    routed(GITHUB, "opaque_test_state", "", reply, false, &next);
}
#[test]
fn temporary_and_permanent_app_redirects_preserve_origin_and_routing() {
    let reply = Some("code=test_grant&state=opaque_test_state");
    for profile in [GOOGLE, GITHUB] {
        let mut chain = Vec::new();
        for step in [
            "https://studio.example/a",
            "https://studio.example/b?tenant=home",
            "https://studio.example/c?locale=de",
        ] {
            for bad in [
                "http://studio.example/downgrade",
                "https://studio.example:8443/wrong-port",
                "https://github.com/login",
                "https://accounts.google.com/login",
                "https://studio.example/home?state=opaque_test_state",
                "https://studio.example/home?access_token=hidden",
                "https://studio.example/home?locale=en&locale=fr",
                "https://studio.example/home?authclient=github",
                "https://studio.example/a/../home",
            ] {
                chain.push(bad);
                routed(profile, "opaque_test_state", "", reply, false, &chain);
                chain.pop();
            }
            chain.push(step);
            routed(profile, "opaque_test_state", "", reply, true, &chain);
        }
    }
}
#[test]
fn github_configuration_errors_are_exclusive_to_github() {
    for name in ["application_suspended", "redirect_uri_mismatch"] {
        let reply = format!("error={name}&state=opaque_test_state&error_description=Check+the+configuration&error_uri=%2Fapps%2Fhelp");
        ceremony(GITHUB, &reply, true);
        ceremony(GITHUB, &format!("{reply}&code=unexpected"), false);
        ceremony(GOOGLE, &reply, false);
        assert_eq!(mask(GOOGLE, &[("error", name)], true), 0);
    }
}
#[test]
fn standard_authorization_errors_need_a_bound_callback() {
    for profile in [GOOGLE, GITHUB] {
        for error in [
            "access_denied",
            "invalid_request",
            "unauthorized_client",
            "unsupported_response_type",
            "invalid_scope",
            "server_error",
            "temporarily_unavailable",
        ] {
            let reply = format!("state=opaque_test_state&error={error}");
            ceremony(profile, &reply, true);
            ceremony(profile, &format!("{reply}&code=unexpected"), false);
            ceremony(profile, &format!("error={error}"), false);
            ceremony(profile, &format!("{reply}&error={error}"), false);
        }
        for error in ["invalid_grant", "unknown", "server_error%26code%3Dok"] {
            ceremony(
                profile,
                &format!("state=opaque_test_state&error={error}"),
                false,
            );
        }
    }
}
