//! Correlate a single Apple USB node with a single CoreDevice record.
//! Only the public product type leaves this module. No pairing or device commands.
use super::{hardware::apple_model, probe};

pub fn detect() -> Option<String> {
    let id = usb_id(&probe(
        "/usr/sbin/ioreg",
        &["-p", "IOUSB", "-r", "-n", "Mac", "-d", "1", "-l", "-w", "0"],
    )?)?;
    // Older tools without these precise columns simply leave the model unknown.
    let row = probe(
        "/usr/bin/devicectl",
        &[
            "list",
            "devices",
            "--filter",
            "Platform BEGINSWITH 'mac'",
            "--timeout",
            "5",
            "--hide-default-columns",
            "--hide-headers",
            "--columns",
            "properties.hardware.productType",
            "properties.hardware.ecid",
            "properties.state.bootState",
        ],
    )?;
    model(id, &row)
}

// Require an exact decimal integer. Never coerce via a floating-point number.
fn decimal(value: &str) -> Option<u64> {
    if value.starts_with('0') || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

fn usb_id(report: &str) -> Option<u64> {
    let device = report.trim().strip_prefix("+-o Mac@")?.strip_suffix('}')?;
    if device.contains("+-o ") {
        return None;
    }
    let field = |key: &str| {
        let mut values = device.lines().filter_map(|line| {
            let (name, value) = line.trim().strip_prefix('"')?.split_once("\" = ")?;
            (name == key).then_some(value)
        });
        let value = values.next()?;
        values.next().is_none().then_some(value)
    };
    if field("idVendor")? != "1452" || field("USB Product Name")? != "\"Mac\"" {
        return None;
    }
    decimal(field("UsbAppleDeviceECID")?)
}

fn model(id: u64, rows: &str) -> Option<String> {
    let mut lines = rows.lines().filter(|s| !s.trim().is_empty());
    let mut fields = lines.next()?.split_ascii_whitespace();
    let product = fields.next()?;
    if lines.next().is_some()
        || decimal(fields.next()?)? != id
        || fields.next()? != "booted"
        || fields.next().is_some()
        || !apple_model(product)
        || product.starts_with("VirtualMac")
    {
        return None;
    }
    let (family, revision) = product.split_once(',')?;
    let major = family.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let valid = |part: &str| part.len() <= 2 && decimal(part).is_some();
    (valid(major) && valid(revision)).then(|| product.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NODE: &str = r#"+-o Mac@100
    {
      "idVendor" = 1452
      "USB Product Name" = "Mac"
      "UsbAppleDeviceECID" = 9007199254740993
    }"#;
    const ROW: &str = "Mac16,12   9007199254740993   booted\n";

    #[test]
    fn one_physical_match() {
        let id = usb_id(NODE).unwrap();
        assert_eq!(model(id, ROW).as_deref(), Some("Mac16,12"));
        let laptop = ROW.replace("Mac16,12", "MacBookAir10,1");
        assert_eq!(model(id, &laptop).as_deref(), Some("MacBookAir10,1"));
    }

    #[test]
    fn reject_ambiguous_or_invalid_usb() {
        assert!(usb_id(&NODE.repeat(2)).is_none());
        assert!(usb_id(&NODE.replace("1452", "1453")).is_none());
        assert!(usb_id(&NODE.replace("UsbAppleDeviceECID", "Other")).is_none());
        assert!(usb_id(&NODE.replace("\"Mac\"", "\"Phone\"")).is_none());
        assert!(usb_id(&NODE.replace('}', "\"idVendor\" = 1452\n}")).is_none());
        for value in ["", "0", "01", "+1", "1.0", "18446744073709551616"] {
            assert!(usb_id(&NODE.replace("9007199254740993", value)).is_none());
        }
    }

    #[test]
    fn reject_stale_ambiguous_or_unexpected_device_rows() {
        let id = usb_id(NODE).unwrap();
        assert!(model(id - 1, ROW).is_none());
        assert!(model(id, &ROW.repeat(2)).is_none());
        assert!(model(id, &ROW.replace("booted", "unknown")).is_none());
        assert!(model(id, &ROW.replace("booted", "booted extra")).is_none());
        for fake in [
            "VirtualMac2,1",
            "Mac016,12",
            "Mac1,0",
            "iPhone1,1",
            "Mac1,1/",
        ] {
            assert!(model(id, &ROW.replace("Mac16,12", fake)).is_none());
        }
    }
}
