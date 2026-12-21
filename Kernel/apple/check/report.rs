//! Render only the selected fields. Never pass command output, volume names,
//! addresses or hardware serials to the presentation layer.
use super::{hardware::expected, keyboard, profile, startup, Format, Hardware, Scan, GIB, VERSION};
use std::fmt::Write;

pub fn strings(code: &str) -> Option<&'static str> {
    Some(match code {
        "en" => include_str!("strings/en.lang"),
        "de" => include_str!("strings/de.lang"),
        "fr" => include_str!("strings/fr.lang"),
        "it" => include_str!("strings/it.lang"),
        "fi" => include_str!("strings/fi.lang"),
        "zh" => include_str!("strings/zh.lang"),
        _ => return None,
    })
}
pub fn label(code: &str, key: &str) -> &'static str {
    let lookup = |pack: &'static str| {
        pack.lines()
            .filter_map(|s| s.split_once('='))
            .find_map(|(k, v)| (key == k).then_some(v))
    };
    strings(code)
        .and_then(lookup)
        .or_else(|| lookup(strings("en").unwrap()))
        .expect("missing label")
}

pub fn help(lang: &str) -> String {
    let mut out = format!(
        "LumaCheck {VERSION} · {}\n{}\n\n{}  LumaCheck [OPTIONS]\n",
        label(lang, "title"),
        label(lang, "notice"),
        label(lang, "usage")
    );
    for (flag, key) in [
        ("--lang en|de|fr|it|fi|zh", "help_lang"),
        ("--plan-gib N", "help_plan"),
        ("--markdown", "help_md"),
        ("--brief", "help_brief"),
        ("--json", "help_json"),
        ("--require-profile", "help_require"),
        ("--luma-only", "help_only"),
        ("--usb", "help_usb"),
        ("--keyboard", "help_keyboard"),
        ("--startup", "help_startup"),
        ("--help", "help_help"),
    ] {
        writeln!(out, "  {flag:26} {}", label(lang, key)).unwrap();
    }
    out
}

// These fields describe simulated targets. Only a local scan can validate
// the hardware profile, even if a USB model has a known kernel target.
struct Target {
    model: &'static [u8],
    board: &'static [u8],
    platform: &'static [u8],
    processor: &'static str,
}

const TARGETS: &[Target] = &[
    Target {
        model: profile::MODEL,
        board: profile::TARGET,
        platform: profile::PLATFORM,
        processor: "Apple M5 Max",
    },
    Target {
        model: profile::AIR_MODEL,
        board: profile::AIR_TARGET,
        platform: profile::AIR_PLATFORM,
        processor: "Apple M4",
    },
];

impl Target {
    fn find(model: Option<&str>) -> Option<&'static Self> {
        TARGETS.iter().find(|t| Some(expected(t.model)) == model)
    }

    fn local(hw: &Hardware) -> Option<&'static Self> {
        match hw.status() {
            "conflict" | "virtual" | "unsupported" => None,
            _ => Self::find(hw.model.as_deref()),
        }
    }

    fn description(&self) -> String {
        format!(
            "{} · {} · {} · {}",
            expected(self.model),
            self.processor,
            expected(self.board),
            expected(self.platform)
        )
    }
}

pub fn usb(model: Option<&str>, lang: &str, format: Format) -> String {
    let target = Target::find(model);
    if format == Format::Json {
        return object(&[
            ("schema", "1".into()),
            ("lumaos", quoted(VERSION)),
            ("scope", quoted("usb_mac")),
            ("assessment", quoted("model_only")),
            ("model", optional(model)),
            (
                "simulated_model",
                optional(target.map(|t| expected(t.model))),
            ),
            (
                "simulated_target_type",
                optional(target.map(|t| expected(t.board))),
            ),
            (
                "simulated_platform",
                optional(target.map(|t| expected(t.platform))),
            ),
            ("simulated_processor", optional(target.map(|t| t.processor))),
            ("profile_verified", "false".into()),
            ("physical_boot_verified", "false".into()),
            ("installable", "false".into()),
        ]);
    }
    let l = |key| label(lang, key);
    let heading = if format == Format::Markdown { "# " } else { "" };
    let mut out = format!(
        "{heading}LumaCheck {VERSION} · USB · {}\n\n",
        model.unwrap_or(l("unknown"))
    );
    match target {
        Some(t) => writeln!(out, "{} · {}", l("target"), t.description()),
        None if model.is_some() => writeln!(out, "{}", l("missing_profile")),
        None => writeln!(out, "{}", l("usb_unknown")),
    }
    .unwrap();
    writeln!(
        out,
        "\n{}\n\n{} · {}",
        l("usb_note"),
        l("native"),
        l("blocked")
    )
    .unwrap();
    out
}

pub fn keyboard(hw: &Hardware, status: keyboard::Status, lang: &str, format: Format) -> String {
    let path = (status == keyboard::Status::Observed).then_some(keyboard::PATH);
    if format == Format::Json {
        return object(&[
            ("schema", "1".into()),
            ("lumaos", quoted(VERSION)),
            ("scope", quoted("local_mac")),
            ("assessment", quoted("keyboard_transport")),
            ("model", optional(hw.model.as_deref())),
            ("profile", quoted(hw.status())),
            ("keyboard_status", quoted(status.key())),
            ("keyboard_path", optional(path)),
            ("keyboard_input_verified", "false".into()),
            ("physical_boot_verified", "false".into()),
            ("installable", "false".into()),
        ]);
    }
    let l = |key| label(lang, key);
    let prefix = if format == Format::Markdown { "# " } else { "" };
    let mut out = format!(
        "{prefix}LumaCheck {VERSION} · {} · {}\n\n{}\n\n{}\n",
        l("keyboard"),
        hw.model.as_deref().unwrap_or(l("unknown")),
        l("local"),
        l(status.key())
    );
    if let Some(path) = path {
        writeln!(out, "\n{path}").unwrap();
    }
    writeln!(
        out,
        "\n{}\n\n{} · {}",
        l("keyboard_note"),
        l("native"),
        l("blocked")
    )
    .unwrap();
    out
}

pub fn startup(hw: &Hardware, status: startup::Status, lang: &str, format: Format) -> String {
    if format == Format::Json {
        return object(&[
            ("schema", "1".into()),
            ("lumaos", quoted(VERSION)),
            ("scope", quoted("local_mac")),
            ("assessment", quoted("startup_layout")),
            ("model", optional(hw.model.as_deref())),
            ("profile", quoted(hw.status())),
            ("startup_status", quoted(status.key())),
            ("container_relation", optional(status.location())),
            ("boot_authorization_verified", "false".into()),
            ("default_selection_verified", "false".into()),
            ("physical_boot_verified", "false".into()),
            ("installable", "false".into()),
        ]);
    }
    let l = |key| label(lang, key);
    let prefix = if format == Format::Markdown { "# " } else { "" };
    let mut out = format!(
        "{prefix}LumaCheck {VERSION} · {} · {}\n\n{}\n\n{}\n",
        l("startup"),
        hw.model.as_deref().unwrap_or(l("unknown")),
        l("notice"),
        l(status.key())
    );
    if let Some(location) = status.location() {
        writeln!(out, "{}", l(location)).unwrap();
    }
    writeln!(
        out,
        "\n{}\n\n{} · {}",
        l("startup_note"),
        l("native"),
        l("blocked")
    )
    .unwrap();
    out
}

fn capacity(n: u64) -> String {
    // Truncate rather than rounding up an estimate of free storage.
    if n % GIB == 0 {
        format!("{} GiB", n / GIB)
    } else {
        format!("{}.{:02} GiB", n / GIB, (n % GIB) * 100 / GIB)
    }
}

pub fn brief(h: &super::Hardware, lang: &str) -> String {
    let val = |s: &Option<String>| s.as_deref().unwrap_or("—").to_owned();
    let id = |v: Option<u64>| v.map_or_else(|| "—".to_string(), |n| format!("0x{n:x}"));
    format!(
        "LumaCheck {VERSION} · {} · {} · {} · {} [{}] · {} [{}]\n{}\n{} · {}\n",
        val(&h.product),
        val(&h.model),
        val(&h.brand),
        val(&h.target),
        id(h.board),
        val(&h.platform),
        id(h.chip),
        label(lang, h.status()),
        label(lang, "native"),
        label(lang, "blocked")
    )
}

pub fn summary(scan: &Scan, lang: &str, markdown: bool) -> String {
    let h = &scan.hw;
    let d = scan.disk;
    let l = |key: &str| label(lang, key);
    let unknown = l("unknown");
    let value = |s: Option<String>| s.unwrap_or_else(|| unknown.to_owned());
    let yes = |flag: Option<bool>| match flag {
        Some(true) => l("yes"),
        Some(false) => l("no"),
        None => unknown,
    };
    let prefix = if markdown { "# " } else { "" };
    let sub = if markdown { "## " } else { "" };
    let mut out = format!(
        "{prefix}LumaOS {VERSION} · LumaCheck\n\n{}\n{}\n{}\n",
        l("title"),
        l("notice"),
        l("local")
    );
    if scan.only {
        writeln!(
            out,
            "\n{sub}{} · {}\n\n{}",
            l("only"),
            l("blocked"),
            l("check_only")
        )
        .unwrap();
    }
    if scan.peer == Some(true) {
        writeln!(out, "\n{sub}{}\n\n{}", l("peer"), l("peer_note")).unwrap();
    }
    writeln!(
        out,
        "\n{sub}{} · {}\n\n{}",
        l("status"),
        h.model.as_deref().unwrap_or(unknown),
        l(h.status())
    )
    .unwrap();
    let row = |out: &mut String, k: &str, v: &str| {
        let name = l(k);
        if markdown {
            writeln!(out, "- **{name}**  {v}").unwrap();
        } else {
            writeln!(out, "  {name:26} {v}").unwrap();
        }
    };
    writeln!(out, "\n{sub}{}\n", l("host")).unwrap();
    if let Some(name) = &h.product {
        row(&mut out, "model", name);
    }
    row(&mut out, "version", h.version.as_deref().unwrap_or(unknown));
    row(&mut out, "cpu", h.brand.as_deref().unwrap_or(unknown));
    row(&mut out, "cores", &value(h.cores.map(|n| n.to_string())));
    row(&mut out, "ram", &value(h.ram.map(capacity)));
    row(&mut out, "page", &value(h.page.map(|n| format!("{n} B"))));
    writeln!(out, "\n{sub}{}\n", l("firmware")).unwrap();
    row(
        &mut out,
        "model",
        h.tree_model.as_deref().unwrap_or(unknown),
    );
    row(
        &mut out,
        "board",
        &format!(
            "{} · {}",
            h.target.as_deref().unwrap_or(unknown),
            value(h.board.map(|n| format!("0x{n:x}")))
        ),
    );
    row(
        &mut out,
        "platform",
        &format!(
            "{} · {}",
            h.platform.as_deref().unwrap_or(unknown),
            value(h.chip.map(|n| format!("0x{n:x}")))
        ),
    );
    row(&mut out, "dram", &value(h.dram_size.map(capacity)));
    row(
        &mut out,
        "nodes",
        &value(
            h.nodes
                .as_ref()
                .filter(|n| !n.is_empty())
                .map(|n| n.join(", ")),
        ),
    );
    row(
        &mut out,
        "target",
        &value(Target::local(h).map(Target::description)),
    );
    row(
        &mut out,
        "targets",
        &TARGETS
            .iter()
            .map(|t| expected(t.model))
            .collect::<Vec<_>>()
            .join(" · "),
    );
    writeln!(out, "\n{sub}{}\n", l("disk")).unwrap();
    for (name, flag) in [
        ("apfs", d.apfs),
        ("internal", d.internal),
        ("ssd", d.ssd),
        ("writable", d.writable),
    ] {
        row(&mut out, name, yes(flag));
    }
    row(&mut out, "capacity", &value(d.total.map(capacity)));
    row(&mut out, "free", &value(d.free.map(capacity)));
    if let Some(plan) = scan.plan {
        row(&mut out, "plan", &capacity(plan));
    }
    row(&mut out, "layout", l(scan.layout()));
    writeln!(out, "\n{}", l("space_note")).unwrap();
    writeln!(out, "\n{sub}{}\n", l("roles")).unwrap();
    for (name, flag) in [
        ("System", d.system),
        ("Preboot", d.preboot),
        ("Recovery", d.recovery),
    ] {
        if markdown {
            writeln!(out, "- **{name}**  {}", yes(flag)).unwrap();
        } else {
            writeln!(out, "  {name:26} {}", yes(flag)).unwrap();
        }
    }
    writeln!(out, "\n{}", l("roles_note")).unwrap();
    writeln!(
        out,
        "\n{sub}{} · {}\n\n{}\n{}\n\n{}",
        l("native"),
        l("blocked"),
        l("reason"),
        if scan.only {
            l("firmware_note")
        } else {
            l("next")
        },
        l("privacy")
    )
    .unwrap();
    out
}

fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\0'..='\u{1f}' => write!(out, "\\u{:04x}", c as u32).unwrap(),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
fn number<T: std::fmt::Display>(n: Option<T>) -> String {
    n.map_or_else(|| "null".to_owned(), |v| v.to_string())
}
fn optional(value: Option<&str>) -> String {
    value.map_or_else(|| "null".to_owned(), quoted)
}
pub fn json(scan: &Scan) -> String {
    let h = &scan.hw;
    let d = scan.disk;
    let text = |s: &Option<String>| optional(s.as_deref());
    let nodes = h.nodes.as_ref().map_or_else(
        || "null".to_owned(),
        |names| {
            let list = names
                .iter()
                .map(|n| quoted(n))
                .collect::<Vec<_>>()
                .join(", ");
            format!("[{list}]")
        },
    );
    let blockers = scan
        .blockers()
        .into_iter()
        .map(quoted)
        .collect::<Vec<_>>()
        .join(", ");
    let props = [
        ("schema", "1".into()),
        ("lumaos", quoted(VERSION)),
        ("scope", quoted("local_mac")),
        (
            "assessment",
            quoted(if scan.only { "luma_only" } else { "preflight" }),
        ),
        ("usb_mac_detected", number(scan.peer)),
        ("macos", text(&h.version)),
        ("arm64", number(h.arm64)),
        ("virtual_machine", number(h.vm)),
        ("model", text(&h.model)),
        ("product", text(&h.product)),
        ("processor", text(&h.brand)),
        ("physical_cores", number(h.cores)),
        ("memory_bytes", number(h.ram)),
        ("page_bytes", number(h.page)),
        ("tree_model", text(&h.tree_model)),
        ("target_type", text(&h.target)),
        ("platform", text(&h.platform)),
        ("chip_id", number(h.chip)),
        ("board_id", number(h.board)),
        ("dram_bytes", number(h.dram_size)),
        ("nodes", nodes),
        (
            "simulated_model",
            optional(Target::local(h).map(|t| expected(t.model))),
        ),
        (
            "simulated_models",
            format!(
                "[{}]",
                TARGETS
                    .iter()
                    .map(|t| quoted(expected(t.model)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ),
        ("profile", quoted(h.status())),
        ("apfs", number(d.apfs)),
        ("internal", number(d.internal)),
        ("ssd", number(d.ssd)),
        ("writable", number(d.writable)),
        ("apfs_total_bytes", number(d.total)),
        ("apfs_free_bytes", number(d.free)),
        ("plan_bytes", number(scan.plan)),
        ("storage_check", quoted(scan.layout())),
        ("apfs_system", number(d.system)),
        ("apfs_preboot", number(d.preboot)),
        ("apfs_recovery", number(d.recovery)),
        ("standalone_blockers", format!("[{blockers}]")),
        ("standalone_ready", "false".into()),
        ("shrinkable_bytes", "null".into()),
        ("physical_boot_verified", "false".into()),
        ("installable", "false".into()),
    ];
    object(&props)
}

fn object(props: &[(&str, String)]) -> String {
    let lines = props
        .iter()
        .map(|(key, v)| format!("  \"{key}\": {v}"))
        .collect::<Vec<_>>()
        .join(",\n");
    format!("{{\n{lines}\n}}\n")
}
