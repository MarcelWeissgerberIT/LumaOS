use super::*;
use crate::{report, Format, Options, GIB};

type Fixture = BTreeMap<String, String>;

fn air() -> Hardware {
    Hardware {
        arm64: Some(true),
        vm: Some(false),
        model: Some("Mac16,12".into()),
        tree_model: Some("Mac16,12".into()),
        brand: Some("Apple M4".into()),
        cores: Some(10),
        target: Some("J713".into()),
        platform: Some("t8132".into()),
        chip: Some(0x8132),
        board: Some(0x2c),
        ram: Some(16 * GIB),
        page: Some(profile::PAGE),
        dram_base: Some(32 * GIB),
        dram_size: Some(16 * GIB),
        ..Hardware::default()
    }
}

fn xml(s: &str) -> String {
    format!(r#"<plist version="1.0"><dict>{s}</dict></plist>"#)
}
fn uuid(n: usize) -> String {
    format!("11111111-2222-3333-4444-{n:012x}")
}

fn fixture(extra: &[&str], separate: bool) -> Fixture {
    let mut files = Fixture::new();
    files.insert(format!("info -plist {DATA}"), xml(&format!(
        "<key>MountPoint</key><string>{DATA}</string><key>FilesystemType</key><string>apfs</string>
         <key>DeviceIdentifier</key><string>disk5s2</string><key>APFSContainerReference</key><string>disk5</string>
         <key>VolumeUUID</key><string>{}</string><key>APFSVolumeGroupID</key><string>{}</string>
         <key>APFSPhysicalStores</key><array><dict><key>APFSPhysicalStore</key><string>disk0s2</string></dict></array>",uuid(502),uuid(550))));
    let mut partitions = String::new();
    let mut layouts = vec![vec!["Private"]];
    if separate {
        layouts.push(extra.to_vec());
    } else {
        layouts[0].extend_from_slice(extra);
    }
    for (i, names) in layouts.iter().enumerate() {
        let store = format!("disk0s{}", i + 2);
        let container = format!("disk{}", i + 5);
        let store_id = uuid(40 + i);
        let base = (i + 5) * 100;
        let part=format!("<key>DeviceIdentifier</key><string>{store}</string><key>Content</key><string>Apple_APFS</string><key>DiskUUID</key><string>{store_id}</string>");
        partitions.push_str(&format!("<dict>{part}</dict>"));
        files.insert(format!("info -plist {store}"),xml(&format!(
            "{part}<key>APFSContainerReference</key><string>{container}</string><key>ParentWholeDisk</key><string>disk0</string>
             <key>PartitionMapPartition</key><true/><key>SolidState</key><true/><key>Internal</key><true/>")));
        let header =format!("<key>Containers</key><array><dict><key>ContainerReference</key><string>{container}</string><key>APFSContainerUUID</key><string>{}</string>",uuid(base));
        let mut volumes = String::new();
        let mut groups = String::new();
        let mut volume = |idx: usize, role: &str, label: &str| {
            let uid = uuid(base + idx);
            let device = format!("<key>DeviceIdentifier</key><string>{container}s{idx}</string>");
            volumes.push_str(&format!("<dict>{device}<key>Roles</key><array><string>{role}</string></array><key>APFSVolumeUUID</key><string>{uid}</string><key>Name</key><string>{label}</string></dict>"));
            format!("<dict>{device}<key>Role</key><string>{role}</string><key>DiskUUID</key><string>{uid}</string></dict>")
        };
        for (pair, name) in names.iter().enumerate() {
            let system = volume(pair * 2 + 1, "System", name);
            let data = volume(pair * 2 + 2, "Data", "UserData");
            groups.push_str(&format!("<dict><key>APFSVolumeGroupUUID</key><string>{}</string><key>Volumes</key><array>{system}{data}</array></dict>",uuid(base+50+pair)));
        }
        volume(11, "Preboot", "Private");
        volume(12, "Recovery", "Private");
        volume(13, "VM", "LumaOS");
        files.insert(format!("apfs list -plist {container}"),xml(&format!("{header}<key>PhysicalStores</key><array><dict>{part}</dict></array><key>Volumes</key><array>{volumes}</array></dict></array>")));
        files.insert(
            format!("apfs listVolumeGroups -plist {container}"),
            xml(&format!(
                "{header}<key>VolumeGroups</key><array>{groups}</array></dict></array>"
            )),
        );
    }
    files.insert("list -plist disk0".into(),xml(&format!(
        "<key>AllDisksAndPartitions</key><array><dict><key>Content</key><string>GUID_partition_scheme</string>
         <key>DeviceIdentifier</key><string>disk0</string><key>Partitions</key><array>{partitions}
         <dict><key>DeviceIdentifier</key><string>disk0s9</string><key>Content</key><string>Apple_APFS_Recovery</string></dict>
         </array></dict></array>")));
    files
}

fn evaluate(f: Fixture) -> Status {
    inspect(&air(), |args| {
        Some(
            f.get(&args.join(" "))
                .expect("unexpected diskutil probe")
                .clone(),
        )
    })
}

#[test]
fn targets_only_matching_air_before_disk_queries() {
    let mut hw = air();
    hw.model = Some("Mac17,10".into());
    assert_eq!(inspect(&hw, |_| panic!()), Status::OtherModel);
    assert_eq!(inspect(&Hardware::default(), |_| panic!()), Status::Profile);
    hw = air();
    hw.vm = Some(true);
    assert_eq!(inspect(&hw, |_| panic!()), Status::Profile);
    assert_eq!(inspect(&air(), |_| None), Status::Unknown);
}

#[test]
fn candidate_requires_a_distinct_paired_system() {
    for separate in [false, true] {
        let label = if separate {
            Location::Separate
        } else {
            Location::Shared
        };
        assert_eq!(
            evaluate(fixture(&["LumaOS"], separate)),
            Status::Candidate(label)
        );
        assert_eq!(
            evaluate(fixture(&["Work", "LumaOS"], separate)),
            Status::Candidate(label)
        );
        assert_eq!(
            evaluate(fixture(&["LumaOS", "LumaOS"], separate)),
            Status::Ambiguous
        );
        assert_eq!(
            evaluate(fixture(&["OtherOS", "LumaOS.app"], separate)),
            Status::Absent
        );
    }
    assert_eq!(evaluate(fixture(&[], false)), Status::Absent);
    let mut f = fixture(&[], false);
    let path = f.get_mut("apfs list -plist disk5").unwrap();
    *path = path
        .replace("Private", "LumaOS")
        .replace("UserData", "LumaOS");
    assert_eq!(evaluate(f), Status::Absent);
}

#[test]
fn matches_device_guid_and_group_in_the_same_container() {
    for (key, before, after, status) in [
        (
            "apfs list -plist disk6",
            ">Recovery<",
            ">VM<",
            Status::Incomplete,
        ),
        (
            "apfs list -plist disk6",
            ">Preboot<",
            ">VM<",
            Status::Incomplete,
        ),
        (
            "apfs list -plist disk6",
            ">VM<",
            ">Recovery<",
            Status::Incomplete,
        ),
        (
            "apfs listVolumeGroups -plist disk6",
            "disk6s2",
            "disk5s2",
            Status::Unknown,
        ),
        (
            "apfs listVolumeGroups -plist disk6",
            ">Data<",
            ">System<",
            Status::Unknown,
        ),
        (
            "apfs listVolumeGroups -plist disk6",
            &uuid(601),
            &uuid(602),
            Status::Unknown,
        ),
        (
            "apfs listVolumeGroups -plist disk6",
            &uuid(600),
            &uuid(500),
            Status::Unknown,
        ),
        (
            "apfs listVolumeGroups -plist disk6",
            &uuid(650),
            &uuid(550),
            Status::Unknown,
        ),
        (
            "apfs list -plist disk6",
            &uuid(601),
            "missing",
            Status::Unknown,
        ),
        (
            "apfs list -plist disk6",
            "disk6s1<",
            "disk6s2<",
            Status::Unknown,
        ),
        (
            "apfs list -plist disk6",
            "disk0s3",
            "disk1s3",
            Status::Unknown,
        ),
        (
            "apfs list -plist disk6",
            "<key>Volumes</key>",
            "<key>Volumes</key><array/><key>Volumes</key>",
            Status::Unknown,
        ),
        (
            "info -plist disk0s3",
            "<true/>",
            "<false/>",
            Status::Unknown,
        ),
        ("info -plist disk0s3", "disk6", "-all", Status::Unknown),
        ("list -plist disk0", "disk0s3", "disk1s3", Status::Unknown),
        (
            "apfs listVolumeGroups -plist disk5",
            &uuid(550),
            &uuid(560),
            Status::Unknown,
        ),
        (
            "info -plist /System/Volumes/Data",
            &uuid(502),
            &uuid(501),
            Status::Unknown,
        ),
    ] {
        let mut f = fixture(&["LumaOS"], true);
        let path = f.get_mut(key).unwrap();
        assert!(path.contains(before));
        *path = path.replace(before, after);
        assert_eq!(evaluate(f), status, "{key} {before}");
    }
    let mut f = fixture(&["LumaOS"], true);
    let g = f.get_mut("apfs listVolumeGroups -plist disk6").unwrap();
    let data = g
        .find("<dict><key>DeviceIdentifier</key><string>disk6s2")
        .unwrap();
    g.replace_range(data..data + g[data..].find("</dict>").unwrap() + 7, "");
    assert_eq!(evaluate(f), Status::Incomplete);
}

#[test]
fn scope_and_output_never_authorize_boot_or_expose_ids() {
    let options =
        |args: &str| Options::new().parse(args.split_ascii_whitespace().map(str::to_string));
    for allowed in [
        "--startup",
        "--startup --lang de --json",
        "--markdown --startup",
    ] {
        assert!(options(allowed).is_ok());
    }
    for invalid in [
        "--startup",
        "--brief",
        "--keyboard",
        "--usb",
        "--plan-gib 1",
        "--require-profile",
        "--luma-only",
    ] {
        assert!(options(&format!("--startup {invalid}")).is_err());
    }
    for status in [
        Status::OtherModel,
        Status::Profile,
        Status::Unknown,
        Status::Absent,
        Status::Incomplete,
        Status::Ambiguous,
        Status::Candidate(Location::Shared),
        Status::Candidate(Location::Separate),
    ] {
        let hw = air();
        let json = report::startup(&hw, status, "en", Format::Json);
        assert!(json.contains(status.key()));
        assert!(json.contains("\"assessment\": \"startup_layout\""));
        assert_eq!(
            json.contains("\"container_relation\": null"),
            status.location().is_none()
        );
        for key in [
            "boot_authorization_verified",
            "default_selection_verified",
            "physical_boot_verified",
            "installable",
        ] {
            assert!(json.contains(&format!("\"{key}\": false")));
        }
        for field in [
            "Private", "UserData", "disk0", "11111111", "serial", "ecid", "usb",
        ] {
            assert!(!json.contains(field));
        }
        for lang in ["en", "de", "fr", "it", "fi", "zh"] {
            assert!(report::help(lang).contains("--startup"));
            let md = report::startup(&hw, status, lang, Format::Markdown);
            assert!(md.starts_with("# LumaCheck"));
            for key in [status.key(), "startup_note", "notice", "blocked"] {
                assert!(md.contains(report::label(lang, key)));
            }
            if let Some(key) = status.location() {
                assert!(md.contains(report::label(lang, key)));
            }
        }
    }
}
