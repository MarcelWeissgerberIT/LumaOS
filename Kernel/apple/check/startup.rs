//! Look for a separate, explicitly named System/Data pair on the same
//! internal SSD as the running Data volume. No mounts, file reads from a
//! candidate, boot policy access or selection of a default startup disk.
use super::{disk, member, partition, plist, Dict, Value, DATA};
use crate::{hardware::expected, probe, profile, Hardware};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Location {
    Shared,
    Separate,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    OtherModel,
    Profile,
    Unknown,
    Absent,
    Incomplete,
    Ambiguous,
    Candidate(Location),
}

impl Status {
    pub fn key(self) -> &'static str {
        match self {
            Self::OtherModel => "startup_other_model",
            Self::Profile => "startup_profile_unconfirmed",
            Self::Unknown => "startup_unknown",
            Self::Absent => "startup_absent",
            Self::Incomplete => "startup_incomplete",
            Self::Ambiguous => "startup_ambiguous",
            Self::Candidate(_) => "startup_candidate",
        }
    }

    pub fn location(self) -> Option<&'static str> {
        match self {
            Self::Candidate(Location::Shared) => Some("shared_container"),
            Self::Candidate(Location::Separate) => Some("separate_container"),
            _ => None,
        }
    }
}

pub fn detect(hw: &Hardware) -> Status {
    inspect(hw, |args| probe("/usr/sbin/diskutil", args))
}

fn inspect(hw: &Hardware, query: impl Fn(&[&str]) -> Option<String>) -> Status {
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
    inventory(query).unwrap_or(Status::Unknown)
}

fn objects<'a>(dict: &'a Dict, key: &str) -> Option<Vec<&'a Dict<'a>>> {
    dict.array(key)?
        .iter()
        .map(|value| match value {
            Value::Object(object) => Some(object),
            _ => None,
        })
        .collect()
}

fn single<'a>(dict: &'a Dict, key: &str) -> Option<&'a Dict<'a>> {
    match dict.array(key)? {
        [Value::Object(item)] => Some(item),
        _ => None,
    }
}

// Treat UUIDs as opaque internal join keys. Reject a missing, zero or
// malformed ID instead of equating two unknowns in separate inventories.
fn id(dict: &Dict, key: &str) -> Option<u128> {
    let value = dict.string(key)?;
    if value.len() != 36
        || !value.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
    {
        return None;
    }
    u128::from_str_radix(&value.replace('-', ""), 16)
        .ok()
        .filter(|n| *n != 0)
}

struct Running<'a> {
    container: &'a str,
    data: &'a str,
    volume: u128,
    group: u128,
}

#[derive(Default)]
struct Matches {
    named: usize,
    candidate: Option<Location>,
    active: bool,
    seen_groups: BTreeSet<u128>,
    seen_volumes: BTreeSet<u128>,
}

fn inventory(query: impl Fn(&[&str]) -> Option<String>) -> Option<Status> {
    let data_xml = query(&["info", "-plist", DATA])?;
    let data = plist(&data_xml)?;
    if data.string("MountPoint")? != DATA || data.string("FilesystemType")? != "apfs" {
        return None;
    }
    let current = Running {
        container: data.string("APFSContainerReference").filter(|s| disk(s))?,
        data: data.string("DeviceIdentifier")?,
        volume: id(&data, "VolumeUUID")?,
        group: id(&data, "APFSVolumeGroupID")?,
    };
    let store = single(&data, "APFSPhysicalStores")?
        .string("APFSPhysicalStore")
        .filter(|s| partition(s))?;
    let whole = store.rsplit_once('s')?.0;
    let map_xml = query(&["list", "-plist", whole])?;
    let map = plist(&map_xml)?;
    let drive = single(&map, "AllDisksAndPartitions")?;
    if drive.string("DeviceIdentifier")? != whole
        || drive.string("Content")? != "GUID_partition_scheme"
    {
        return None;
    }
    let mut result = Matches::default();
    let mut devices = BTreeSet::new();
    let mut containers = BTreeSet::new();
    let mut container_ids = BTreeSet::new();
    for part in objects(drive, "Partitions")? {
        let device = part
            .string("DeviceIdentifier")
            .filter(|s| member(s, whole))?;
        if !devices.insert(device) {
            return None;
        }
        // Excludes Apple_APFS_ISC, Apple_APFS_Recovery and non-APFS stores.
        if part.string("Content")? != "Apple_APFS" {
            continue;
        }
        // Bound subprocess count even for an unexpected partition map.
        if containers.len() >= 8 {
            return None;
        }
        let info_xml = query(&["info", "-plist", device])?;
        let physical = plist(&info_xml)?;
        let container = physical
            .string("APFSContainerReference")
            .filter(|s| disk(s))?;
        let store_id = id(part, "DiskUUID")?;
        if physical.string("DeviceIdentifier")? != device
            || physical.string("ParentWholeDisk")? != whole
            || physical.string("Content")? != "Apple_APFS"
            || id(&physical, "DiskUUID")? != store_id
            || !physical.flag("PartitionMapPartition")?
            || !physical.flag("Internal")?
            || !physical.flag("SolidState")?
            || (device == store) != (container == current.container)
            || !containers.insert(container.to_owned())
        {
            return None;
        }
        let list_xml = query(&["apfs", "list", "-plist", container])?;
        let list = plist(&list_xml)?;
        let item = single(&list, "Containers")?;
        let backing = single(item, "PhysicalStores")?;
        let container_id = id(item, "APFSContainerUUID")?;
        if item.string("ContainerReference")? != container
            || backing.string("DeviceIdentifier")? != device
            || id(backing, "DiskUUID")? != store_id
            || !container_ids.insert(container_id)
        {
            return None;
        }
        result.scan(item, &current, || {
            query(&["apfs", "listVolumeGroups", "-plist", container])
        })?;
    }
    if !result.active {
        return None;
    }
    Some(match (result.named, result.candidate) {
        (0, _) => Status::Absent,
        (1, Some(location)) => Status::Candidate(location),
        (1, None) => Status::Incomplete,
        _ => Status::Ambiguous,
    })
}

impl Matches {
    fn scan(
        &mut self,
        item: &Dict,
        current: &Running,
        groups: impl FnOnce() -> Option<String>,
    ) -> Option<()> {
        let container = item.string("ContainerReference")?;
        let shared = container == current.container;
        let mut volumes = BTreeMap::new();
        let mut named = BTreeSet::new();
        let (mut preboot, mut recovery) = (0, 0);
        for volume in objects(item, "Volumes")? {
            let device = volume
                .string("DeviceIdentifier")
                .filter(|s| member(s, container))?;
            let uuid = id(volume, "APFSVolumeUUID")?;
            let role = match volume.array("Roles")? {
                [] => "",
                [Value::String(role)]
                    if !role.is_empty() && role.trim() == *role && !role.contains('&') =>
                {
                    *role
                }
                _ => return None,
            };
            if volumes.insert(device, (uuid, role)).is_some() || !self.seen_volumes.insert(uuid) {
                return None;
            }
            match role {
                "System" if volume.string("Name")? == "LumaOS" => {
                    named.insert(device);
                }
                "Preboot" => preboot += 1,
                "Recovery" => recovery += 1,
                _ => {}
            }
        }
        if named.is_empty() && !shared {
            return Some(());
        }
        // diskutil apfs list describes per-volume roles but not group
        // membership. Join against a second, container-scoped snapshot.
        let group_xml = groups()?;
        let list = plist(&group_xml)?;
        let grouped = single(&list, "Containers")?;
        if grouped.string("ContainerReference")? != container
            || id(grouped, "APFSContainerUUID")? != id(item, "APFSContainerUUID")?
        {
            return None;
        }
        let mut assigned = BTreeSet::new();
        for group in objects(grouped, "VolumeGroups")? {
            let group_id = id(group, "APFSVolumeGroupUUID")?;
            if !self.seen_groups.insert(group_id) {
                return None;
            }
            let mut system = None;
            let mut data = None;
            for member in objects(group, "Volumes")? {
                let name = member.string("DeviceIdentifier")?;
                let role = member.string("Role")?;
                if !assigned.insert(name)
                    || volumes.get(name) != Some(&(id(member, "DiskUUID")?, role))
                {
                    return None;
                }
                match role {
                    "System" if system.is_none() => system = Some(name),
                    "Data" if data.is_none() => data = Some(name),
                    _ => return None,
                }
            }
            if group_id == current.group {
                if !shared
                    || data != Some(current.data)
                    || volumes.get(current.data) != Some(&(current.volume, "Data"))
                {
                    return None;
                }
                named.remove(system?);
                self.active = true;
            } else if system.is_some_and(|s| named.contains(s))
                && data.is_some()
                && preboot == 1
                && recovery == 1
            {
                self.candidate = Some(if shared {
                    Location::Shared
                } else {
                    Location::Separate
                });
            }
        }
        self.named += named.len();
        Some(())
    }
}

#[cfg(test)]
#[path = "startup_tests.rs"]
mod tests;
