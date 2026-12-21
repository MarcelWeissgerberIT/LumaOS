//! Read-only preflight of the mounted Data volume and its physical APFS store.
//! Free space is shared by the container. It does not predict resize limits.
use std::collections::{BTreeMap, BTreeSet};

#[path = "startup.rs"]
pub mod startup;

const DATA: &str = "/System/Volumes/Data";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Storage {
    pub apfs: Option<bool>,
    pub internal: Option<bool>,
    pub ssd: Option<bool>,
    pub writable: Option<bool>,
    pub total: Option<u64>,
    pub free: Option<u64>,
    pub system: Option<bool>,
    pub preboot: Option<bool>,
    pub recovery: Option<bool>,
}

fn info(target: &str) -> Option<String> {
    super::probe("/usr/sbin/diskutil", &["info", "-plist", target])
}

pub fn detect() -> Storage {
    info(DATA)
        .map(|p| {
            inspect_data(&p, info, |container| {
                super::probe("/usr/sbin/diskutil", &["apfs", "list", "-plist", container])
            })
        })
        .unwrap_or_default()
}

fn inspect_data(
    xml: &str,
    backing: impl FnOnce(&str) -> Option<String>,
    listing: impl FnOnce(&str) -> Option<String>,
) -> Storage {
    let mut result = Storage::default();
    let Some(volume) = plist(xml) else {
        return result;
    };
    if volume.string("MountPoint") != Some(DATA) {
        return result;
    }
    result.apfs = volume
        .string("FilesystemType")
        .filter(|s| !s.is_empty())
        .map(|s| s.eq_ignore_ascii_case("apfs"));
    result.writable = match (
        volume.flag("WritableVolume"),
        volume.flag("WritableMedia"),
        volume.flag("Writable"),
    ) {
        (Some(false), _, _) | (_, Some(false), _) | (_, _, Some(false)) => Some(false),
        (Some(true), Some(true), Some(true)) => Some(true),
        _ => None,
    };
    if result.apfs != Some(true) {
        return result;
    }
    if volume.flag("APFSSnapshot") == Some(true) || volume.flag("Locked") == Some(true) {
        result.writable = Some(false);
    }
    // Never substitute volume estimates, purgeable bytes or the disk's raw size.
    result.total = volume.number("APFSContainerSize").filter(|&n| n > 0);
    if let Some(total) = result.total {
        result.free = volume.number("APFSContainerFree").filter(|&n| n <= total);
    }

    let Some(container) = volume
        .string("APFSContainerReference")
        .filter(|id| disk(id))
    else {
        return result;
    };
    if let Some(data) = volume
        .string("DeviceIdentifier")
        .filter(|id| member(id, container))
    {
        if let Some([system, preboot, recovery]) =
            listing(container).and_then(|s| roles(&s, container, data))
        {
            result.system = Some(system);
            result.preboot = Some(preboot);
            result.recovery = Some(recovery);
        }
    }

    // Only the single-store topology has unambiguous backing here. Do not
    // rely on the synthetic volume's Internal or SolidState flags alone.
    let Some(Value::Array(stores)) = volume.0.get("APFSPhysicalStores") else {
        return result;
    };
    let [Value::Object(store)] = stores.as_slice() else {
        return result;
    };
    let Some(id) = store.string("APFSPhysicalStore").filter(|id| partition(id)) else {
        return result;
    };
    let Some(xml) = backing(id) else {
        return result;
    };
    let Some(physical) = plist(&xml) else {
        return result;
    };
    if physical.string("DeviceIdentifier") != Some(id)
        || physical.string("APFSContainerReference") != Some(container)
        || physical.string("Content") != Some("Apple_APFS")
        || physical.flag("PartitionMapPartition") != Some(true)
    {
        return result;
    }
    let confirmed = |key| {
        let value = physical.flag(key)?;
        if volume.0.contains_key(key) && volume.flag(key) != Some(value) {
            return None;
        }
        Some(value)
    };
    result.internal = confirmed("Internal");
    result.ssd = confirmed("SolidState");
    if physical.flag("WritableMedia") == Some(false) {
        result.writable = Some(false);
    }
    result
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
fn disk(id: &str) -> bool {
    id.strip_prefix("disk").is_some_and(digits)
}
fn partition(id: &str) -> bool {
    id.rsplit_once('s')
        .is_some_and(|(dev, part)| disk(dev) && digits(part))
}
fn member(id: &str, container: &str) -> bool {
    id.rsplit_once('s')
        .is_some_and(|(dev, part)| dev == container && digits(part))
}

// Presence is container-wide. This cannot identify the active system
// volume group, verify boot files or establish whether Recovery works.
fn roles(xml: &str, container: &str, data: &str) -> Option<[bool; 3]> {
    let root = plist(xml)?;
    let [Value::Object(item)] = root.array("Containers")? else {
        return None;
    };
    if item.string("ContainerReference") != Some(container) {
        return None;
    }
    let mut ids = BTreeSet::new();
    let mut found = [false; 3];
    for volume in item.array("Volumes")? {
        let Value::Object(volume) = volume else {
            return None;
        };
        let id = volume.string("DeviceIdentifier")?;
        if !member(id, container) || !ids.insert(id) {
            return None;
        }
        let roles = volume.array("Roles")?;
        if id == data && !matches!(roles, [Value::String("Data")]) {
            return None;
        }
        for role in roles {
            let Value::String(role) = role else {
                return None;
            };
            if role.is_empty() || role.trim() != *role || role.contains('&') {
                return None;
            }
            if let Some(index) = ["System", "Preboot", "Recovery"]
                .iter()
                .position(|name| name.eq_ignore_ascii_case(role))
            {
                if roles.len() != 1 {
                    return None;
                }
                found[index] = true;
            }
        }
    }
    ids.contains(data).then_some(found)
}

// Accept diskutil's XML plist subset only. No entity expansion, DTD
// processing, text search through nested objects or duplicate dictionary keys.
// All strings are temporary borrows from the size-limited probe response.
struct Dict<'a>(BTreeMap<&'a str, Value<'a>>);
enum Value<'a> {
    Object(Dict<'a>),
    Array(Vec<Value<'a>>),
    String(&'a str),
    Integer(&'a str),
    Flag(bool),
    Other,
}
impl<'a> Dict<'a> {
    fn array(&self, key: &str) -> Option<&[Value<'a>]> {
        match self.0.get(key)? {
            Value::Array(values) => Some(values),
            _ => None,
        }
    }
    fn string(&self, key: &str) -> Option<&str> {
        match self.0.get(key)? {
            Value::String(s) => Some(s),
            _ => None,
        }
    }
    fn flag(&self, key: &str) -> Option<bool> {
        match self.0.get(key)? {
            Value::Flag(b) => Some(*b),
            _ => None,
        }
    }
    fn number(&self, key: &str) -> Option<u64> {
        match self.0.get(key)? {
            Value::Integer(n) if digits(n) => n.parse().ok(),
            _ => None,
        }
    }
}

fn take(s: &mut &str, tag: &str) -> bool {
    if let Some(rest) = s.trim_start().strip_prefix(tag) {
        *s = rest;
        true
    } else {
        false
    }
}
fn text<'a>(s: &mut &'a str, end: &str) -> Option<&'a str> {
    let (value, rest) = s.split_once(end)?;
    if value.contains('<') {
        return None;
    }
    *s = rest;
    Some(value)
}
fn value<'a>(s: &mut &'a str, depth: u8) -> Option<Value<'a>> {
    if depth > 8 {
        return None;
    }
    if take(s, "<dict>") {
        let mut map = BTreeMap::new();
        while !take(s, "</dict>") {
            if !take(s, "<key>") {
                return None;
            }
            let key = text(s, "</key>")?;
            if key.contains('&') || map.insert(key, value(s, depth + 1)?).is_some() {
                return None;
            }
        }
        Some(Value::Object(Dict(map)))
    } else if take(s, "<array/>") {
        Some(Value::Array(Vec::new()))
    } else if take(s, "<array>") {
        let mut items = Vec::new();
        while !take(s, "</array>") {
            items.push(value(s, depth + 1)?);
        }
        Some(Value::Array(items))
    } else if take(s, "<true/>") {
        Some(Value::Flag(true))
    } else if take(s, "<false/>") {
        Some(Value::Flag(false))
    } else if take(s, "<string>") {
        Some(Value::String(text(s, "</string>")?))
    } else if take(s, "<integer>") {
        Some(Value::Integer(text(s, "</integer>")?))
    } else if take(s, "<data>") {
        text(s, "</data>")?;
        Some(Value::Other)
    } else if ["<dict/>", "<string/>", "<data/>"]
        .iter()
        .any(|tag| take(s, tag))
    {
        Some(Value::Other)
    } else {
        None
    }
}
fn plist(mut s: &str) -> Option<Dict<'_>> {
    take(&mut s, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    take(
        &mut s,
        r#"<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">"#,
    );
    if !take(&mut s, r#"<plist version="1.0">"#) {
        return None;
    }
    let Value::Object(root) = value(&mut s, 0)? else {
        return None;
    };
    (take(&mut s, "</plist>") && s.trim().is_empty()).then_some(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn inspect(xml: &str, backing: impl FnOnce(&str) -> Option<String>) -> Storage {
        inspect_data(xml, backing, |_| None)
    }
    const VOLUME: &str = r#"<plist version="1.0"><dict>
       <key>MountPoint</key><string>/System/Volumes/Data</string>
       <key>FilesystemType</key><string>apfs</string>
       <key>APFSContainerReference</key><string>disk7</string>
       <key>APFSContainerSize</key><integer>5000</integer>
       <key>APFSContainerFree</key><integer>1234</integer>
       <key>FreeSpace</key><integer>4999</integer>
       <key>WritableMedia</key><true/><key>Writable</key><true/>
       <key>WritableVolume</key><true/><key>Internal</key><true/>
       <key>SolidState</key><true/>
       <key>APFSPhysicalStores</key><array><dict>
         <key>APFSPhysicalStore</key><string>disk1s2</string>
       </dict></array>
    </dict></plist>"#;
    const STORE: &str = r#"<plist version="1.0"><dict>
       <key>APFSContainerReference</key><string>disk7</string>
       <key>DeviceIdentifier</key><string>disk1s2</string>
       <key>Content</key><string>Apple_APFS</string>
       <key>PartitionMapPartition</key><true/>
       <key>WritableVolume</key><false/>
       <key>Internal</key><true/><key>SolidState</key><true/>
    </dict></plist>"#;

    #[test]
    fn checks_real_store_and_container_metrics() {
        let found = inspect(VOLUME, |id| {
            assert_eq!(id, "disk1s2");
            Some(STORE.to_owned())
        });
        assert_eq!(
            found,
            Storage {
                apfs: Some(true),
                internal: Some(true),
                ssd: Some(true),
                writable: Some(true),
                total: Some(5000),
                free: Some(1234),
                ..Storage::default()
            }
        );
        let locked = VOLUME.replace(
            "WritableVolume</key><true/>",
            "WritableVolume</key><false/>",
        );
        assert_eq!(inspect(&locked, |_| None).writable, Some(false));
    }
    #[test]
    fn virtual_flags_cannot_confirm_backing() {
        for store in [
            None,
            Some(STORE.replace("disk7", "disk8")),
            Some(STORE.replace("disk1s2", "disk1s3")),
            Some(STORE.replace("<true/>", "<false/>")),
        ] {
            let found = inspect(VOLUME, |_| store);
            assert_eq!((found.internal, found.ssd), (None, None));
        }
        for volume in [
            VOLUME.replace("disk1s2", "-help"),
            VOLUME.replace("disk1s2", "disk1s2s3"),
            VOLUME.replace("</array>", "<dict/></array>"),
        ] {
            assert_eq!(inspect(&volume, |_| panic!()).internal, None);
        }
    }
    #[test]
    fn no_estimates_or_overflow() {
        for volume in [
            VOLUME.replace("1234", "5001"),
            VOLUME.replace("1234", "-1"),
            VOLUME.replace("1234", "18446744073709551616"),
            VOLUME.replace("APFSContainerFree", "VolumeFreeSpace"),
        ] {
            assert_eq!(inspect(&volume, |_| None).free, None);
        }
        assert_eq!(
            inspect(&VOLUME.replace("1234", "0"), |_| None).free,
            Some(0)
        );
        let other = inspect(&VOLUME.replace("apfs", "hfs"), |_| panic!());
        assert_eq!(
            (other.apfs, other.total, other.free),
            (Some(false), None, None)
        );
    }
    #[test]
    fn rejects_ambiguous_documents() {
        for volume in [
            VOLUME.replace("FreeSpace", "APFSContainerFree"),
            VOLUME.replace(DATA, "/"),
            VOLUME.replace("</array>", ""),
            format!("{VOLUME}{VOLUME}"),
            VOLUME.replace("<true/>", &"<array>".repeat(100)),
        ] {
            assert_eq!(inspect(&volume, |_| panic!()), Storage::default());
        }
    }
    const LIST: &str = r#"<plist version="1.0"><dict><key>Containers</key><array><dict>
      <key>ContainerReference</key><string>disk7</string><key>Volumes</key><array>
      <dict><key>DeviceIdentifier</key><string>disk7s1</string><key>Roles</key><array><string>Data</string></array></dict>
      <dict><key>DeviceIdentifier</key><string>disk7s2</string><key>Roles</key><array><string>System</string></array></dict>
      <dict><key>DeviceIdentifier</key><string>disk7s3</string><key>Roles</key><array><string>Preboot</string></array></dict>
      <dict><key>DeviceIdentifier</key><string>disk7s4</string><key>Roles</key><array><string>Recovery</string></array></dict>
    </array></dict></array></dict></plist>"#;
    #[test]
    fn only_observes_roles_in_running_data_container() {
        let volume = VOLUME.replace(
            "<key>MountPoint",
            "<key>DeviceIdentifier</key><string>disk7s1</string><key>MountPoint",
        );
        let s = inspect_data(
            &volume,
            |_| None,
            |id| {
                assert_eq!(id, "disk7");
                Some(LIST.to_owned())
            },
        );
        assert_eq!(
            (s.system, s.preboot, s.recovery),
            (Some(true), Some(true), Some(true))
        );
        let without = LIST.replace("<array><string>Recovery</string></array>", "<array/>");
        assert_eq!(
            roles(&without, "disk7", "disk7s1"),
            Some([true, true, false])
        );
        for invalid in [
            volume.replace("disk7s1", "disk8s1"),
            volume.replace("disk7", "-all"),
        ] {
            assert_eq!(inspect_data(&invalid, |_| None, |_| panic!()).system, None);
        }
    }
    #[test]
    fn ambiguous_listing_does_not_imply_absence() {
        for listing in [
            LIST.replace("disk7s1", "disk7s8"),
            LIST.replace("disk7s2", "disk7s1"),
            LIST.replace("disk7s4", "disk8s4"),
            LIST.replace(">Data<", ">VM<"),
            LIST.replace(">disk7<", ">disk8<"),
            LIST.replace("Roles", "Name"),
            LIST.replace("<string>System</string>", "<true/>"),
            LIST.replace(
                "</dict></array></dict></plist>",
                "</dict><dict/></array></dict></plist>",
            ),
        ] {
            assert_eq!(roles(&listing, "disk7", "disk7s1"), None);
        }
    }
}
