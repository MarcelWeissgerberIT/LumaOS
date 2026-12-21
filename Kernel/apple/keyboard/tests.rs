//! Host tests for the same parser used in the freestanding kernel.
use super::Keyboard;

// A synthetic Keyboard application with report ID 9, modifier bits,
// a reserved byte, a six-key array, and one byte of ancillary input.
// The separate consumer application must not change the keyboard layout.
fn descriptor() -> Vec<u8> {
    vec![
        0x05, 1, 0x09, 6, 0xa1, 1, 0x85, 9, 0x05, 7, 0x19, 224, 0x29, 231, 0x15, 0, 0x25, 1, 0x75,
        1, 0x95, 8, 0x81, 2, 0x75, 8, 0x95, 1, 0x81, 1, 0x05, 8, 0x95, 1, 0x91, 2, 0x05, 7, 0x19,
        0, 0x29, 101, 0x15, 0, 0x25, 101, 0x75, 8, 0x95, 6, 0x81, 0, 0x05, 12, 0x09, 184, 0x75, 1,
        0x95, 1, 0x81, 2, 0x05, 255, 0x09, 3, 0x75, 7, 0x81, 2, 0xc0, 0x05, 12, 0x09, 1, 0xa1, 1,
        0x85, 33, 0x09, 179, 0x75, 1, 0x95, 1, 0x81, 2, 0xc0,
    ]
}

fn seal(frame: &mut [u8]) {
    let n = frame.len() - 4;
    let checksum = frame[..n].chunks_exact(4).fold(u32::MAX, |v, chunk| {
        v.wrapping_sub(u32::from_le_bytes(chunk.try_into().unwrap()))
    });
    frame[n..].copy_from_slice(&checksum.to_le_bytes());
}

fn packet(interface: u8, payload: &[u8]) -> Vec<u8> {
    let mut result = vec![8, 0x12, 0, 0, 44, interface, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    result[10..12].copy_from_slice(&(payload.len() as u16).to_le_bytes());
    result.extend_from_slice(payload);
    while result.len() % 4 != 0 {
        result.push(0);
    }
    let n = result.len() - 8;
    result[2..4].copy_from_slice(&(n as u16).to_le_bytes());
    result.extend([0; 4]);
    seal(&mut result);
    result
}

fn block(kind: u16, data: &[u8]) -> Vec<u8> {
    [
        kind.to_le_bytes().as_slice(),
        &(data.len() as u16).to_le_bytes(),
        data,
    ]
    .concat()
}

fn declaration(interface: u8, descriptor: &[u8]) -> Vec<u8> {
    let mut payload = vec![0xf0, 1, 0, interface];
    payload.extend_from_slice(b"keyboard");
    payload.resize(22, 0);
    payload.extend(block(7, b"synthetic"));
    payload.extend(block(0, descriptor));
    payload.extend(block(2, &[0; 6]));
    payload
}

fn feed(kb: &mut Keyboard, frame: &[u8]) -> u64 {
    unsafe { kb.feed(frame.as_ptr() as u64, frame.len() as u64) }
}

fn start(interface: u8, desc: &[u8]) -> Keyboard {
    let mut kb = Keyboard::new();
    assert_eq!(feed(&mut kb, &packet(0, &declaration(interface, desc))), 1);
    assert!(!kb.ready());
    assert_eq!(feed(&mut kb, &packet(0, &[0xf1, interface, 0, 0])), 1);
    assert!(kb.ready());
    kb
}

fn keys(modifiers: u8, first: u8, second: u8) -> Vec<u8> {
    packet(7, &[9, modifiers, 0, first, second, 0, 0, 0, 0, 0])
}

#[test]
fn report_state_uses_sets_and_releases_keys() {
    let mut kb = start(7, &descriptor());
    assert_eq!(feed(&mut kb, &keys(0, 0, 0)), 1);
    assert!(!kb.pressed());
    assert_eq!(feed(&mut kb, &keys(2, 4, 5)), 2);
    assert_eq!(kb.count(), 3);
    assert!(kb.down(4) && kb.down(5) && kb.down(0xe1) && kb.pressed());
    assert!(!kb.down(6) && !kb.down(0xe0) && !kb.down(0));
    assert_eq!(feed(&mut kb, &keys(2, 5, 4)), 1);
    assert_eq!(feed(&mut kb, &keys(2, 5, 6)), 2);
    assert!(!kb.down(4) && kb.down(6));
    assert_eq!(feed(&mut kb, &keys(2, 5, 0)), 3);
    assert_eq!(kb.count(), 2);
    assert_eq!(feed(&mut kb, &keys(0, 0, 0)), 3);
    assert_eq!(kb.count(), 0);
    assert!(!kb.pressed() && !kb.down(5) && !kb.down(0xe1));
    assert_eq!(feed(&mut kb, &keys(255, 0, 0)), 2);
    assert_eq!(kb.count(), 8);
}

#[test]
fn interface_is_learned_and_never_rebound_mid_session() {
    let mut kb = Keyboard::new();
    assert_eq!(feed(&mut kb, &packet(0, &[0xf1, 7])), 0);
    assert_eq!(feed(&mut kb, &keys(0, 4, 0)), 0);
    let init = packet(0, &declaration(7, &descriptor()));
    assert_eq!(feed(&mut kb, &init), 1);
    assert_eq!(feed(&mut kb, &keys(0, 4, 0)), 0);
    assert_eq!(feed(&mut kb, &packet(0, &[0xf1, 8])), 0);
    assert!(!kb.ready());
    assert_eq!(feed(&mut kb, &packet(0, &[0xf1, 7])), 1);
    assert_eq!(feed(&mut kb, &packet(0, &declaration(4, &descriptor()))), 0);
    assert_eq!(feed(&mut kb, &keys(0, 4, 0)), 2);
    assert_eq!(feed(&mut kb, &init), 0);
    assert!(kb.down(4));
    let mut other = start(2, &descriptor());
    assert_eq!(feed(&mut other, &keys(0, 4, 0)), 0);
    assert_eq!(
        feed(&mut other, &packet(2, &[9, 0, 0, 4, 0, 0, 0, 0, 0, 0])),
        2
    );
}

#[test]
fn invalid_report_retains_the_last_valid_snapshot() {
    let mut kb = start(7, &descriptor());
    assert_eq!(feed(&mut kb, &keys(0, 4, 0)), 2);
    for report in [
        keys(0, 1, 0),
        keys(0, 2, 0),
        keys(0, 3, 0),
        keys(0, 6, 6),
        keys(0, 102, 0),
        packet(7, &[33; 10]),
        packet(7, &[9; 9]),
        packet(7, &[9; 11]),
        packet(8, &[9, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
    ] {
        assert_eq!(feed(&mut kb, &report), 0);
        assert!(kb.down(4) && kb.count() == 1);
    }
    assert_eq!(feed(&mut kb, &keys(0, 0, 0)), 3);
}

#[test]
fn invalid_frames_do_not_change_state() {
    let mut kb = start(7, &descriptor());
    let press = keys(1, 48, 0);
    for cut in 0..press.len() {
        assert_eq!(feed(&mut kb, &press[..cut]), 0);
    }
    for i in 0..press.len() {
        let mut bad = press.clone();
        bad[i] ^= 1;
        assert_eq!(feed(&mut kb, &bad), 0);
    }
    for (offset, byte) in [
        (0, 3),
        (1, 0x11),
        (2, 0),
        (5, 16),
        (6, 2),
        (8, 128),
        (9, 1),
        (10, 255),
        (11, 5),
        (12, 1),
        (26, 4),
    ] {
        let mut bad = press.clone();
        bad[offset] = byte;
        seal(&mut bad);
        assert_eq!(feed(&mut kb, &bad), 0);
    }
    assert_eq!(feed(&mut kb, &[press.clone(), press.clone()].concat()), 0);
    assert_eq!(feed(&mut kb, &vec![0; 4100]), 0);
    assert!(!kb.pressed());
    let unaligned = [vec![0], press].concat();
    assert_eq!(feed(&mut kb, &unaligned[1..]), 2);
}

#[test]
fn declaration_is_atomic_and_requires_correct_name_and_boundaries() {
    let init = declaration(7, &descriptor());
    let mut kb = Keyboard::new();
    for cut in 0..init.len() {
        assert_eq!(feed(&mut kb, &packet(0, &init[..cut])), 0);
    }
    for (offset, byte) in [
        (0, 0x91),
        (3, 0),
        (3, 16),
        (4, 1),
        (12, 1),
        (20, 1),
        (24, 255),
    ] {
        let mut bad = init.clone();
        bad[offset] = byte;
        assert_eq!(feed(&mut kb, &packet(0, &bad)), 0);
    }
    let mut dup = init.clone();
    dup.splice(22..22, block(0, &descriptor()));
    assert_eq!(feed(&mut kb, &packet(0, &dup)), 0);
    assert_eq!(feed(&mut kb, &packet(0, &init)), 1);
}

#[test]
fn descriptor_scope_limits_and_item_bounds() {
    let mut kb = Keyboard::new();
    let desc = descriptor();
    for (offset, byte) in [(1, 2), (3, 5), (5, 2), (7, 0), (11, 3), (21, 9), (23, 1)] {
        let mut bad = desc.clone();
        bad[offset] = byte;
        assert_eq!(feed(&mut kb, &packet(0, &declaration(7, &bad))), 0);
    }
    let mut reused = desc.clone();
    let last_id = reused.iter().rposition(|b| *b == 0x85).unwrap();
    reused[last_id + 1] = 9;
    for bad in [
        vec![],
        vec![0xfe],
        vec![0xc0],
        vec![0x27, 1, 2, 3],
        reused,
        desc[..desc.len() - 1].to_vec(),
        [desc.clone(), desc.clone()].concat(),
    ] {
        assert_eq!(feed(&mut kb, &packet(0, &declaration(7, &bad))), 0);
    }
    assert_eq!(feed(&mut kb, &packet(0, &declaration(7, &desc))), 1);
}

#[test]
fn unnumbered_report_with_variable_array_width() {
    let desc = vec![
        0x05, 1, 0x09, 6, 0xa1, 1, 0x05, 7, 0x19, 224, 0x29, 231, 0x15, 0, 0x25, 1, 0x75, 1, 0x95,
        8, 0x81, 2, 0x19, 0, 0x29, 255, 0x26, 255, 0, 0x95, 8, 0x75, 8, 0x81, 0, 0xc0,
    ];
    let mut kb = start(15, &desc);
    assert_eq!(
        feed(&mut kb, &packet(15, &[1, 4, 5, 6, 7, 8, 9, 10, 11])),
        2
    );
    assert!(kb.down(11) && kb.count() == 9);
    assert_eq!(feed(&mut kb, &packet(15, &[0, 0, 0, 0, 0, 0, 0, 0, 0])), 3);
    assert!(!kb.down(11) && !kb.pressed());
}

#[test]
fn frame_size_limit_includes_header_and_checksum() {
    let mut kb = Keyboard::new();
    let make = |bytes: usize| {
        let mut data = declaration(7, &descriptor());
        let fill = bytes - 20 - data.len() - 4;
        data.splice(22..22, block(7, &vec![0; fill]));
        packet(0, &data)
    };
    assert_eq!(feed(&mut kb, &make(4100)), 0);
    assert_eq!(feed(&mut kb, &make(4096)), 1);
}

#[test]
fn ancillary_input_and_feature_reports_have_independent_offsets() {
    let mut desc = descriptor();
    desc.extend([
        0x06, 0x01, 0xff, 0x09, 1, 0xa1, 1, 0x85, 82, 0x75, 8, 0x95, 64, 0x81, 2, 0x76, 0, 64,
        0x95, 2, 0xb1, 1, 0xc0,
    ]);
    let mut kb = start(12, &desc);
    assert_eq!(
        feed(&mut kb, &packet(12, &[9, 0, 0, 0, 0, 0, 0, 0, 0, 255])),
        1
    );
    assert!(!kb.pressed());
    assert_eq!(
        feed(&mut kb, &packet(12, &[9, 1, 0, 67, 0, 0, 0, 0, 0, 255])),
        2
    );
    assert_eq!(feed(&mut kb, &packet(12, &[82; 65])), 0);
    assert!(kb.down(67) && kb.down(224));
}
