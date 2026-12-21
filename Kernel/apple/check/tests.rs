use super::*;

fn sample() -> Scan {
    Scan {
        only: false,
        hw: Hardware::default(),
        disk: Storage {
            apfs: Some(true),
            internal: Some(true),
            ssd: Some(true),
            writable: Some(true),
            total: Some(512 * GIB),
            free: Some(100 * GIB),
            ..Storage::default()
        },
        peer: Some(true),
        plan: Some(100 * GIB),
    }
}

#[test]
fn no_plan_implies_permission_to_resize() {
    let mut s = sample();
    assert_eq!(s.layout(), "observed");
    s.plan = Some(100 * GIB + 1);
    assert_eq!(s.layout(), "insufficient");
    s.disk.ssd = None;
    assert_eq!(s.layout(), "uncertain");
    s.disk.internal = Some(false);
    assert_eq!(s.layout(), "unsuitable");
    s.disk = Storage::default();
    assert_eq!(s.layout(), "uncertain");
    let json = report::json(&s);
    assert!(json.contains("\"shrinkable_bytes\": null"));
    assert!(json.contains("\"installable\": false"));
    assert!(json.contains("\"physical_boot_verified\": false"));
}

#[test]
fn recovery_roles_never_prove_standalone_readiness() {
    let mut s = sample();
    s.only = true;
    assert!(s.blockers().contains(&"apfs_roles_unconfirmed"));
    s.disk.system = Some(true);
    s.disk.recovery = Some(true);
    s.disk.preboot = Some(true);
    let json = report::json(&s);
    assert!(!json.contains("apfs_roles_unconfirmed"));
    assert!(json.contains("standalone_recovery_pending"));
    assert!(json.contains("\"standalone_ready\": false"));
    assert!(json.contains("\"assessment\": \"luma_only\""));
    assert!(options("--luma-only --require-profile").is_err());
    assert!(options("--brief --luma-only").is_err());
    assert!(options("--luma-only --json").unwrap().only);
}

#[test]
fn peer_cannot_grant_a_match_or_disclose_its_identity() {
    let mut s = sample();
    s.hw.model = Some("MacBookAir10,1".to_string());
    s.hw.arm64 = Some(true);
    let status = s.hw.status();
    assert_eq!(status, "missing_profile");
    let text = report::json(&s);
    assert!(text.contains("\"usb_mac_detected\": true"));
    assert!(text.contains("\"scope\": \"local_mac\""));
    s.peer = None;
    assert_eq!(s.hw.status(), status);
    assert_eq!(
        report::json(&s),
        text.replace("detected\": true", "detected\": null")
    );
}

#[test]
fn locale_keys_and_presentations() {
    fn keys(code: &str) -> Vec<&str> {
        let mut names = Vec::new();
        for row in report::strings(code).unwrap().lines() {
            let (key, value) = row.split_once('=').unwrap();
            assert!(!value.trim().is_empty() && !key.is_empty() && !names.contains(&key));
            names.push(key);
        }
        names
    }
    let en = keys("en");
    let s = sample();
    assert!(options("--brief --plan-gib 1").is_err());
    assert!(options("--brief --json").is_err());
    for lang in ["en", "de", "fr", "it", "fi", "zh"] {
        assert_eq!(keys(lang), en);
        let text = report::summary(&s, lang, true);
        let short = report::brief(&s.hw, lang);
        assert!(short.contains(report::label(lang, "blocked")));
        assert!(!short.contains("APFS"));
        assert!(text.starts_with("# LumaOS 0.9.6"));
        assert!(text.contains(report::label(lang, "peer_note")));
        assert!(text.contains(report::label(lang, "incomplete")));
        assert!(text.contains(report::label(lang, "blocked")));
        assert!(report::help(lang).contains("--plan-gib"));
    }
}

fn options(line: &str) -> Result<Options, ()> {
    let mut options = Options::new();
    options.parse(line.split_ascii_whitespace().map(str::to_string))?;
    Ok(options)
}

#[test]
fn cli_rejects_mutations_invalid_sizes_and_conflicts() {
    let opts = options("--lang fi --plan-gib 128 --markdown --require-profile").unwrap();
    assert_eq!(opts.lang, "fi");
    assert_eq!(opts.plan, Some(128 * GIB));
    assert_eq!(opts.format, Format::Markdown);
    assert!(opts.require_profile);
    for args in [
        "--install",
        "--resize",
        "--flash",
        "--disk disk0",
        "--output out",
        "--plan-gib",
        "--plan-gib 0",
        "--plan-gib 17179869184",
        "--plan-gib -1",
        "--plan-gib +1",
        "--json --markdown",
        "--lang xx",
        "--lang de --lang en",
    ] {
        assert!(options(args).is_err(), "{args}");
    }
}
