//! Read-only J713 device-tree check. No HID service, key events or device I/O.
use super::{data_string, entry, expected, identity, one_node, profile, topology, Hardware};

pub const PATH: &str = "/arm-io/dockchannel-mtp/mtp-transport/keyboard";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    OtherModel,
    Profile,
    Path,
    Compatible,
    Observed,
}

impl Status {
    pub fn key(self) -> &'static str {
        match self {
            Self::OtherModel => "keyboard_other_model",
            Self::Profile => "keyboard_profile_unconfirmed",
            Self::Path => "keyboard_path_unconfirmed",
            Self::Compatible => "keyboard_compatible_unconfirmed",
            Self::Observed => "keyboard_observed",
        }
    }
}

// IODeviceTree lists two columns per level. Retain the actual chain of
// parents, so identically named entries in unrelated branches cannot match.
fn has_path(tree: &str) -> bool {
    let required = [
        "Root",
        "device-tree",
        "arm-io",
        "dockchannel-mtp",
        "mtp-transport",
        "keyboard",
    ];
    let mut stack = Vec::new();
    let mut seen = [false; 6];
    for line in tree.lines() {
        let Some((indent, node)) = line.split_once("+-o ") else {
            return false;
        };
        let depth = indent.len() / 2;
        if depth > 64
            || depth > stack.len()
            || indent.len() % 2 != 0
            || !indent
                .as_bytes()
                .chunks_exact(2)
                .all(|s| s == b"| " || s == b"  ")
        {
            return false;
        }
        // Some unrelated subtrees contain address-only entries ("@0").
        // Keep their depth, but they can never match a named parent.
        let name = node.split(['@', ' ']).next().unwrap_or("");
        if (name.is_empty() && !node.starts_with('@')) || (depth == 0 && name != required[0]) {
            return false;
        }
        stack.truncate(depth);
        stack.push(name);
        if let Some(i) = required.iter().position(|&n| n == name) {
            if seen[i] || stack != required[..=i] {
                return false;
            }
            seen[i] = true;
        }
    }
    seen.iter().all(|&b| b)
}

pub(super) fn inspect(
    hw: &Hardware,
    tree: impl FnOnce() -> Option<String>,
    property: impl Fn(&str) -> String,
) -> Status {
    if hw
        .model
        .as_deref()
        .is_some_and(|s| s != expected(profile::AIR_MODEL))
    {
        return Status::OtherModel;
    }
    if hw.status() != "match" {
        return Status::Profile;
    }
    if !tree().as_deref().is_some_and(has_path) {
        return Status::Path;
    }
    // Use fixed property queries only after confirming the local Air. Do not
    // read keyboard properties, user layout or HID reports.
    for (name, compatible) in [
        ("dockchannel-mtp", "dockchannel,t8002"),
        ("mtp-transport", "aht-hibernator"),
    ] {
        let text = property(name);
        if one_node(&text, name)
            .and_then(|n| data_string(n, "compatible"))
            .as_deref()
            != Some(compatible)
        {
            return Status::Compatible;
        }
    }
    Status::Observed
}

pub fn detect() -> (Hardware, Status) {
    let hw = identity();
    let status = inspect(&hw, topology, entry);
    (hw, status)
}
