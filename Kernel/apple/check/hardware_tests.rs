use super::*;

#[test]
fn product_is_a_firmware_label_only() {
    let data = "+-o product\n  \"product-name\" = <\"MacBook Air (M1, 2020)\">\n";
    assert_eq!(
        product_name(data).as_deref(),
        Some("MacBook Air (M1, 2020)")
    );
    assert!(product_name(&data.replace("product-name", "ComputerName")).is_none());
    assert!(product_name(&data.replace("MacBook Air (M1, 2020)", "Personal name")).is_none());
    assert!(product_name(&data.repeat(2)).is_none());
}

// Synthetic ioreg output. Tests never inspect the host running them.
const ROOT: &str = r#"+-o device-tree  <class IOPlatformExpertDevice>
  {
    "model" = <"Mac17,10">
    "target-type" = <"K116c">
    "platform-name" = <7436303530000000>
  }
"#;
const CHOSEN: &str = r#"+-o chosen@0  <class IORegistryEntry>
  {
    "chip-id" = <50600000>
    "board-id" = <06000000>
    "dram-base" = <0000000000010000>
    "dram-size" = <0000000020000000>
  }
"#;

const AIR_ROOT: &str = r#"+-o device-tree  <class IOPlatformExpertDevice>
  {
    "model" = <"Mac16,12">
    "target-type" = <"J713">
    "platform-name" = <7438313332000000000000000000000000000000000000000000000000000000>
  }
"#;
const AIR_CHOSEN: &str = r#"+-o chosen@0  <class IORegistryEntry>
  {
    "chip-id" = <32810000>
    "board-id" = <2c000000>
    "dram-base" = <0000000008000000>
    "dram-size" = <0000000004000000>
  }
"#;
fn air() -> Hardware {
    let mut h = Hardware {
        model: Some("Mac16,12".into()),
        product: product_name(
            "+-o product\n  \"product-name\" = <\"MacBook Air (13-inch, M4, 2025)\">\n",
        ),
        brand: Some("Apple M4".into()),
        arm64: Some(true),
        vm: Some(false),
        cores: Some(10),
        page: Some(16384),
        ram: Some(16 << 30),
        ..Hardware::default()
    };
    read_tree(&mut h, AIR_ROOT, AIR_CHOSEN);
    h
}

#[test]
fn air_13_m4_matches_the_complete_local_identity() {
    let mut h = air();
    assert_eq!(h.platform.as_deref(), Some("t8132"));
    assert_eq!(h.target.as_deref(), Some("J713"));
    assert_eq!((h.chip, h.board), (Some(0x8132), Some(0x2c)));
    assert_eq!(h.dram_size, Some(16 << 30));
    assert!(h.product.is_some());
    assert_eq!(h.status(), "match");
    h.product = Some("MacBook Air".into());
    assert_eq!(h.status(), "match");
    h.product = None;
    assert_eq!(h.status(), "match");
    h.brand = None;
    assert_eq!(h.status(), "incomplete");
}

const KEY_TREE: &str = "+-o Root\n  +-o device-tree\n    +-o arm-io@1\n    | +-o dockchannel-mtp@2\n    | | +-o mtp-transport\n    | |   +-o multi-touch\n    | |   +-o keyboard\n    | +-o mtp\n";

fn transport(name: &str) -> String {
    let id = match name {
        "dockchannel-mtp" => r#""dockchannel,t8002""#,
        "mtp-transport" => "6168742d68696265726e61746f7200",
        _ => panic!("unexpected property query"),
    };
    format!("+-o {name}@1\n  \"compatible\" = <{id}>\n")
}

#[test]
fn keyboard_path_is_scoped_to_j713() {
    use keyboard::{inspect, Status};
    let mut h = air();
    assert_eq!(
        inspect(&h, || Some(KEY_TREE.into()), transport),
        Status::Observed
    );
    let siblings = KEY_TREE.replace("multi-touch", "@0");
    assert_eq!(inspect(&h, || Some(siblings), transport), Status::Observed);
    h.board = Some(0x2e);
    assert_eq!(inspect(&h, || panic!(), |_| panic!()), Status::Profile);
    h.model = Some("Mac17,10".to_owned());
    assert_eq!(inspect(&h, || panic!(), |_| panic!()), Status::OtherModel);
    assert_eq!(
        inspect(&Hardware::default(), || panic!(), |_| panic!()),
        Status::Profile
    );
}

#[test]
fn keyboard_requires_unique_ancestry() {
    use keyboard::{inspect, Status};
    let h = air();
    assert_eq!(inspect(&h, || None, |_| panic!()), Status::Path);
    for tree in [
        String::new(),
        KEY_TREE.repeat(2),
        KEY_TREE.replace("keyboard", "keyboard-alt"),
        KEY_TREE.replace("mtp-transport", "other"),
        KEY_TREE.replace("mtp-transport", "@0"),
        KEY_TREE.replace("| |   +-o keyboard", "| | +-o keyboard"),
        KEY_TREE.replace("multi-touch", "keyboard"),
        KEY_TREE.replace("+-o keyboard", "  +-o keyboard"),
        KEY_TREE.replace("+-o arm-io", " +-o arm-io"),
        KEY_TREE.replace("dockchannel-mtp", "dockchannel-aux"),
    ] {
        assert_eq!(inspect(&h, || Some(tree), |_| panic!()), Status::Path);
    }
}

#[test]
fn keyboard_rejects_missing_or_ambiguous_controller_ids() {
    use keyboard::{inspect, Status};
    let h = air();
    let tree = || Some(KEY_TREE.to_owned());
    for name in ["dockchannel-mtp", "mtp-transport"] {
        for bad in [
            String::new(),
            transport(name).repeat(2),
            transport(name).replace("compatible", "other"),
            transport(name).replace(name, "wrong"),
            format!("+-o {name}\n  \"compatible\" = <\"other\">\n"),
            format!("{}  \"compatible\" = <\"other\">\n", transport(name)),
        ] {
            let query = |n: &str| if n == name { bad.clone() } else { transport(n) };
            assert_eq!(inspect(&h, tree, query), Status::Compatible);
        }
    }
}

#[test]
fn air_sibling_models_and_partial_identities_cannot_match() {
    for (from, to) in [
        ("J713", "J715"),
        ("J713", "J713AP"),
        ("J713", "j713"),
        ("Mac16,12", "Mac16,13"),
        ("7438313332", "7438313432"),
    ] {
        let mut h = air();
        read_tree(&mut h, &AIR_ROOT.replace(from, to), AIR_CHOSEN);
        assert_eq!(h.status(), "conflict", "{to}");
    }
    for (from, to, result) in [
        ("2c000000", "2e000000", "conflict"),
        ("32810000", "42810000", "conflict"),
        ("board-id", "missing", "incomplete"),
        ("chip-id", "missing", "incomplete"),
    ] {
        let mut h = air();
        read_tree(&mut h, AIR_ROOT, &AIR_CHOSEN.replace(from, to));
        assert_eq!(h.status(), result, "{from}");
    }
    let mut sibling = air();
    sibling.model = Some("Mac16,13".into());
    sibling.tree_model = sibling.model.clone();
    assert_eq!(sibling.status(), "missing_profile");
    for product in [
        "MacBook Pro",
        "MacBook Air (15-inch, M4, 2025)",
        "MacBook Air (M1, 2020)",
    ] {
        let mut h = air();
        h.product = Some(product.into());
        assert_eq!(h.status(), "conflict", "{product}");
    }
    let mut h = air();
    h.brand = Some("Apple M4 Pro".into());
    assert_eq!(h.status(), "conflict");
    h.vm = Some(true);
    assert_eq!(h.status(), "virtual");
}

#[test]
fn air_checks_reported_memory_range_without_assuming_a_capacity() {
    let mut h = air();
    h.ram = Some(24 << 30);
    assert_eq!(h.status(), "memory");
    h.dram_size = h.ram;
    assert_eq!(h.status(), "match");
    h.page = Some(4096);
    assert_eq!(h.status(), "memory");
    h.page = Some(16384);
    h.dram_base = Some(1);
    assert_eq!(h.status(), "memory");
}

fn fixture(root: &str, chosen: &str) -> Hardware {
    let mut h = Hardware {
        model: Some("Mac17,10".into()),
        brand: Some("Apple M5 Max".into()),
        arm64: Some(true),
        vm: Some(false),
        cores: Some(18),
        page: Some(16384),
        ram: Some(128 << 30),
        ..Hardware::default()
    };
    read_tree(&mut h, root, chosen);
    h
}

#[test]
fn matching_identity_decodes_padded_strings_and_little_endian_cells() {
    let h = fixture(ROOT, CHOSEN);
    assert_eq!(h.platform.as_deref(), Some("t6050"));
    assert_eq!((h.chip, h.board), (Some(0x6050), Some(6)));
    assert_eq!((h.dram_base, h.dram_size), (Some(1 << 40), Some(128 << 30)));
    assert_eq!(h.status(), "match");
}

#[test]
fn apple_generations_do_not_imply_a_matching_board() {
    for (model, brand) in [
        ("MacBookAir10,1", "Apple M1"),
        ("Mac14,5", "Apple M2 Max"),
        ("Mac15,6", "Apple M3 Pro"),
        ("Mac16,1", "Apple M4"),
        ("Mac17,11", "Apple M5 Max"),
        ("Mac99,99", "Apple M99 Ultra"),
    ] {
        assert!(apple_model(model) && cpu_name(brand));
        let mut h = fixture(&ROOT.replace("Mac17,10", model), CHOSEN);
        h.model = Some(model.into());
        h.brand = Some(brand.into());
        assert_eq!(h.status(), "missing_profile", "{model}");
    }
}

#[test]
fn intel_and_virtual_hosts_are_never_matches() {
    let mut h = fixture(ROOT, CHOSEN);
    h.arm64 = Some(false);
    assert_eq!(h.status(), "unsupported");
    h.arm64 = Some(true);
    let intel = "Intel(R) Core(TM) i7-8700B CPU @ 3.20GHz";
    assert!(cpu_name(intel));
    h.brand = Some(intel.into());
    assert_eq!(h.status(), "unsupported");
    let mut h = fixture(ROOT, CHOSEN);
    h.vm = Some(true);
    assert_eq!(h.status(), "virtual");
    h.vm = None;
    assert!(apple_model("VirtualMac2,1"));
    h.model = Some("VirtualMac2,1".into());
    assert_eq!(h.status(), "virtual");
}

#[test]
fn unknown_and_malformed_host_strings_are_filtered() {
    for model in [
        "",
        "Mac,10",
        "Mac17,",
        "Mac17,1,0",
        "Mac17,10\n",
        "Other17,10",
    ] {
        assert!(!apple_model(model), "{model}");
    }
    for cpu in [
        "",
        "Unknown",
        "Apple M",
        "Apple M123",
        "Apple M5 Max!",
        "Intel\n",
    ] {
        assert!(!cpu_name(cpu), "{cpu}");
    }
}

#[test]
fn each_required_field_must_be_present() {
    assert_eq!(Hardware::default().status(), "incomplete");
    macro_rules! missing {
        ($($field:ident),+) => {$({
            let mut h = fixture(ROOT, CHOSEN);
            h.$field = None;
            assert_eq!(h.status(), "incomplete", stringify!($field));
        })+};
    }
    missing!(
        model, brand, arm64, vm, cores, ram, page, tree_model, target, platform, chip, board,
        dram_base, dram_size
    );
}

#[test]
fn system_and_device_tree_must_agree_with_the_profile() {
    for (old, new) in [
        ("Mac17,10", "Mac17,11"),
        ("K116c", "K116a"),
        ("7436303530", "7436303430"),
    ] {
        assert_eq!(
            fixture(&ROOT.replace(old, new), CHOSEN).status(),
            "conflict"
        );
    }
    for (old, new) in [("<50600000>", "<40600000>"), ("<06000000>", "<07000000>")] {
        assert_eq!(
            fixture(ROOT, &CHOSEN.replace(old, new)).status(),
            "conflict"
        );
    }
    let mut h = fixture(ROOT, CHOSEN);
    h.brand = Some("Apple M5 Pro".into());
    assert_eq!(h.status(), "conflict");
}

#[test]
fn ambiguous_nodes_and_duplicate_properties_are_rejected() {
    for root in [
        ROOT.repeat(2),
        ROOT.replace("device-tree", "other"),
        format!("{ROOT}  \"model\" = <\"Mac17,10\">"),
    ] {
        assert_eq!(fixture(&root, CHOSEN).status(), "incomplete");
    }
    for chosen in [
        CHOSEN.repeat(2),
        CHOSEN.replace("chosen", "chosen-other"),
        format!("{CHOSEN}  \"chip-id\" = <50600000>"),
    ] {
        assert_eq!(fixture(ROOT, &chosen).status(), "incomplete");
    }
}

#[test]
fn malformed_strings_and_wrong_cell_widths_are_not_truncated() {
    for bad in [
        "",
        "ff00",
        "7436303530",
        "743630353000ff00",
        "x0",
        "aa0",
        "é",
    ] {
        let root = ROOT.replace("7436303530000000", bad);
        assert_eq!(fixture(&root, CHOSEN).status(), "incomplete", "{bad}");
    }
    assert!(bytes(&"00".repeat(65)).is_none());
    for (old, bad) in [
        ("<50600000>", "<506000>"),
        ("<06000000>", "<0600000000>"),
        ("<06000000>", "6"),
        ("<0000000000010000>", "<00000000000100>"),
        ("<0000000020000000>", "<000000002000000000>"),
    ] {
        assert_eq!(
            fixture(ROOT, &CHOSEN.replace(old, bad)).status(),
            "incomplete"
        );
    }
}

#[test]
fn dram_range_page_and_system_memory_are_checked() {
    let mut h = fixture(ROOT, CHOSEN);
    h.ram = Some(64 << 30);
    assert_eq!(h.status(), "memory");
    h.ram = h.dram_size;
    h.page = Some(4096);
    assert_eq!(h.status(), "memory");
    h.page = Some(16384);
    let end = 1 << 42;
    for (base, size, status) in [
        (end - 16384, 16384, "match"),
        (end - 16384, 32768, "memory"),
        (end, 16384, "memory"),
        (1, 16384, "memory"),
        (0, 16385, "memory"),
        (0, 0, "memory"),
        (16384, u64::MAX - 16383, "memory"),
    ] {
        h.dram_base = Some(base);
        h.dram_size = Some(size);
        h.ram = Some(size);
        assert_eq!(h.status(), status, "{base:#x} + {size:#x}");
    }
}

#[test]
fn only_exact_allowlisted_node_names_are_kept_once() {
    let tree = "+-o device-tree\n  +-o wlan@0\n  | +-o aic@1\n  +-o wlan@1\n  \
                +-o centauri-alpha <class IORegistryEntry>\n  +-o wifi-test\n  +-o unknown\n";
    assert_eq!(nodes(tree), Some(vec!["aic", "centauri-alpha", "wlan"]));
    assert_eq!(nodes("+-o device-tree\n  +-o other"), Some(vec![]));
    assert_eq!(nodes("+-o other\n  +-o wifi"), None);
}

#[test]
fn usb_peer_requires_vendor_and_product_on_the_same_device() {
    let usb = "+-o Mac@1\n  \"idVendor\" = 1452\n  \"USB Product Name\" = \"Mac\"\n";
    assert_eq!(peer(usb), Some(true));
    assert_eq!(peer(" \n"), Some(false));
    assert_eq!(peer(&usb.replace("1452", "0")), None);
    assert_eq!(peer(&usb.replace("Mac@1", "Other@1")), None);
    assert_eq!(peer(&usb.replace("1452\n", "1452\n+-o Mac@2\n")), None);
}
