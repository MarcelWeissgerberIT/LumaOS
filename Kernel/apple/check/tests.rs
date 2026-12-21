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
    assert!(text.contains("\"simulated_model\": null"));
    s.peer = None;
    assert_eq!(s.hw.status(), status);
    assert_eq!(
        report::json(&s),
        text.replace("detected\": true", "detected\": null")
    );
}

#[test]
fn local_profile_selects_the_correct_simulated_target() {
    let mut s = sample();
    for (model, cpu, board, platform, chip, board_id) in [
        ("Mac17,10", "Apple M5 Max", "K116c", "t6050", 0x6050, 6),
        ("Mac16,12", "Apple M4", "J713", "t8132", 0x8132, 0x2c),
    ] {
        s.hw = Hardware {
            arm64: Some(true),
            vm: Some(false),
            model: Some(model.into()),
            tree_model: Some(model.into()),
            brand: Some(cpu.into()),
            cores: Some(10),
            target: Some(board.into()),
            platform: Some(platform.into()),
            chip: Some(chip),
            board: Some(board_id),
            ram: Some(16 * GIB),
            page: Some(profile::PAGE),
            dram_base: Some(32 * GIB),
            dram_size: Some(16 * GIB),
            ..Hardware::default()
        };
        assert_eq!(s.hw.status(), "match");
        let json = report::json(&s);
        assert!(json.contains(&format!("\"simulated_model\": \"{model}\"")));
        assert!(json.contains("\"simulated_models\": [\"Mac17,10\", \"Mac16,12\"]"));
        let desc = format!("{model} · {cpu} · {board} · {platform}");
        assert!(report::summary(&s, "en", false).contains(&desc));
        s.hw.tree_model = Some("Mac11,1".into());
        assert!(report::json(&s).contains("\"simulated_model\": null"));
    }
}

#[test]
fn usb_only_reports_a_model_and_theoretical_target() {
    assert!(options("--usb --json").unwrap().usb);
    assert!(options("--markdown --lang zh --usb").unwrap().usb);
    for invalid in [
        "--usb",
        "--brief",
        "--require-profile",
        "--luma-only",
        "--plan-gib 1",
    ] {
        assert!(options(&format!("--usb {invalid}")).is_err());
    }
    let render = |model| report::usb(model, "en", Format::Json);
    let json = render(Some("Mac16,12"));
    assert!(json.contains("\"scope\": \"usb_mac\""));
    assert!(json.contains("\"model\": \"Mac16,12\""));
    assert!(json.contains("\"simulated_target_type\": \"J713\""));
    assert!(json.contains("\"simulated_processor\": \"Apple M4\""));
    for flag in ["profile_verified", "physical_boot_verified", "installable"] {
        assert!(json.contains(&format!("\"{flag}\": false")));
    }
    for local in [
        "Mac17,10",
        "memory",
        "apfs",
        "ecid",
        "serial",
        "macos",
        "board_id",
        "\"profile\"",
    ] {
        assert!(!json.contains(local));
    }
    assert!(render(Some("Mac17,10")).contains("Apple M5 Max"));
    assert!(render(Some("Mac11,1")).contains("\"simulated_model\": null"));
    assert!(render(None).contains("\"model\": null"));
    for lang in ["en", "de", "fr", "it", "fi", "zh"] {
        assert!(report::help(lang).contains("--usb"));
        let md = report::usb(Some("Mac16,12"), lang, Format::Markdown);
        assert!(md.starts_with("# LumaCheck"));
        assert!(md.contains(report::label(lang, "usb_note")));
        assert!(!md.contains("Mac17,10"));
        let missing = report::usb(None, lang, Format::Terminal);
        assert!(missing.contains(report::label(lang, "usb_unknown")));
    }
}

#[test]
fn keyboard_only_checks_local_transport() {
    use keyboard::Status::*;
    assert!(options("--keyboard --json").unwrap().keyboard);
    assert!(options("--lang it --keyboard --markdown").unwrap().keyboard);
    for invalid in [
        "--usb",
        "--keyboard",
        "--brief",
        "--require-profile",
        "--luma-only",
        "--plan-gib 1",
    ] {
        assert!(options(&format!("--keyboard {invalid}")).is_err());
    }
    let h = Hardware {
        model: Some("Mac16,12".into()),
        ..Hardware::default()
    };
    for status in [OtherModel, Profile, Path, Compatible, Observed] {
        let json = report::keyboard(&h, status, "en", Format::Json);
        assert!(json.contains("\"scope\": \"local_mac\""));
        assert!(json.contains("\"assessment\": \"keyboard_transport\""));
        assert!(json.contains(status.key()));
        assert_eq!(json.contains(keyboard::PATH), status == Observed);
        for key in [
            "keyboard_input_verified",
            "physical_boot_verified",
            "installable",
        ] {
            assert!(json.contains(&format!("\"{key}\": false")));
        }
        for key in ["usb", "apfs", "ecid", "serial", "dram", "nodes"] {
            assert!(!json.contains(key));
        }
        for lang in ["en", "de", "fr", "it", "fi", "zh"] {
            assert!(report::help(lang).contains("--keyboard"));
            let md = report::keyboard(&h, status, lang, Format::Markdown);
            assert!(md.starts_with("# LumaCheck"));
            assert!(md.contains(report::label(lang, status.key())));
            assert!(md.contains(report::label(lang, "keyboard_note")));
            assert_eq!(md.contains(keyboard::PATH), status == Observed);
        }
    }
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
        assert!(text.starts_with(&format!("# LumaOS {VERSION}")));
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
