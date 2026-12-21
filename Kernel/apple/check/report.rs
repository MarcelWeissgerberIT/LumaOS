//! Render only the selected fields. Never pass command output, volume names,
//! addresses or hardware serials to the presentation layer.
use super::{hardware::expected, profile, Scan, GIB, VERSION};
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
        ("--help", "help_help"),
    ] {
        writeln!(out, "  {flag:26} {}", label(lang, key)).unwrap();
    }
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
        &format!(
            "{} · {} · {}",
            expected(profile::MODEL),
            expected(profile::TARGET),
            expected(profile::PLATFORM)
        ),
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
pub fn json(scan: &Scan) -> String {
    let h = &scan.hw;
    let d = scan.disk;
    let text = |s: &Option<String>| s.as_deref().map_or_else(|| "null".to_owned(), quoted);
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
        ("simulated_model", quoted(expected(profile::MODEL))),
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
    let lines = props
        .iter()
        .map(|(key, v)| format!("  \"{key}\": {v}"))
        .collect::<Vec<_>>()
        .join(",\n");
    format!("{{\n{lines}\n}}\n")
}
