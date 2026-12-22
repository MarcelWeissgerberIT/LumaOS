//! VirtIO 1.3 §5.1. Queue 0 receives, queue 1 transmits. One receive buffer
//! per packet, no offloads or interrupts. Ethernet without VLANs.
use super::*;

const RX: u64 = BASE;
const TX: u64 = BASE + 12288;
const N: u64 = 32;
const RING_BUF: u64 = BASE + 0x10000;
const STRIDE: u64 = 2048;
const HDR: u64 = 12;
const ETH: u64 = 14;
const HAVE_MAC: u64 = 1 << 5;

pub(super) fn start(dev: u64) -> bool {
    if !virtio::init_queues(dev, RX, N, HAVE_MAC, true) {
        return false;
    }
    let generation = virtio::reg(dev, 0xfc);
    copy(MAC, dev + 0x100, 6);
    if generation != virtio::reg(dev, 0xfc) || b(MAC) & 1 != 0 {
        return false;
    }
    let mut i = 0u64;
    while i < N {
        virtio::desc(RX, i, RING_BUF + i * STRIDE, STRIDE, 2, 0);
        virtio::submit(RX, i, N);
        i = i + 1;
    }
    virtio::kick(dev);
    true
}

fn transmit(n: u64) -> bool {
    if n < ETH || n > 1514 || !online() {
        return false;
    }
    let dev = at(DEVICE);
    let mut i = 0u64;
    while i < HDR {
        set(OUT - HDR + i, 0);
        i = i + 1;
    }
    i = n;
    while i < 60 {
        set(OUT + i, 0);
        i = i + 1;
    }
    copy(OUT + 6, MAC, 6);
    virtio::desc(TX, 0, OUT - HDR, i + HDR, 0, 0);
    virtio::submit(TX, 0, N);
    virtio::notify(dev, 1);
    let deadline = ticks() + (second() >> 2);
    // A desktop repaint can outlast the remaining time slice while
    // the NIC completes this descriptor. Poll once on resumption before
    // considering the device lost. Do not retry the transmitted frame.
    loop {
        let done = virtio::pop(dev, TX, N);
        if done != 0 {
            if done == 1 {
                // Count the completed frame including Ethernet padding,
                // excluding the VirtIO transport header.
                crate::pulse_io::completed(crate::pulse_io::TX, i);
                return true;
            }
            break;
        }
        if ticks() >= deadline {
            break;
        }
        crate::browser::cooperate();
        idle();
    }
    // Never reuse the buffer while DMA status is unknown.
    save(DEVICE, 0);
    virtio::set(dev, 0x70, 0);
    false
}

fn receive(deadline: u64) -> u64 {
    let dev = at(DEVICE);
    if dev == 0 {
        return 0;
    }
    while ticks() < deadline && !crate::browser::cooperate() {
        let done = virtio::pop(dev, RX, N);
        if done == 0 {
            idle();
            continue;
        }
        let id = (done & MASK) - 1;
        let size = done >> 32;
        let start = RING_BUF + id * STRIDE;
        let ok = size >= HDR + ETH && size <= HDR + 1514 && b(start) == 0 && b(start + 1) == 0;
        if ok {
            copy(IN, start + HDR, size - HDR);
        }
        virtio::submit(RX, id, N);
        virtio::kick(dev);
        if ok {
            crate::pulse_io::completed(crate::pulse_io::RX, size - HDR);
            return size - HDR;
        }
    }
    0
}

fn arp(target: u64, reply: bool) -> bool {
    let a = OUT + ETH;
    if reply {
        copy(OUT, IN + 6, 6);
        copy(a + 18, IN + 6, 6);
    } else {
        let mut i = 0u64;
        while i < 6 {
            set(OUT + i, 255);
            set(a + 18 + i, 0);
            i = i + 1;
        }
    }
    put16(OUT + 12, 0x806);
    put32(a, 0x0001_0800);
    put16(a + 4, 0x0604);
    put16(a + 6, if reply { 2 } else { 1 });
    copy(a + 8, MAC, 6);
    put32(a + 14, OUR_IP);
    put32(a + 24, target);
    transmit(42)
}

fn address(n: u64) -> u64 {
    let a = IN + ETH;
    if n < 42
        || u16be(IN + 12) != 0x806
        || u32be(a) != 0x0001_0800
        || u16be(a + 4) != 0x0604
        || u32be(a + 24) != OUR_IP
        || !eq(IN + 6, a + 8, 6)
        || b(a + 8) & 1 != 0
    {
        return 0;
    }
    let ip = u32be(a + 14);
    if u16be(a + 6) == 1 {
        arp(ip, true);
    }
    if u16be(a + 6) == 2 && eq(a + 18, MAC, 6) && eq(IN, MAC, 6) {
        ip
    } else {
        0
    }
}

pub(super) fn route(peer: u64) -> bool {
    let hop = if peer >> 8 == OUR_IP >> 8 {
        peer
    } else {
        GATEWAY
    };
    let mut attempts = 0u64;
    while attempts < 3 && !crate::browser::cooperate() {
        if !arp(hop, false) {
            return false;
        }
        let limit = ticks() + (second() >> 1);
        while ticks() < limit {
            let n = receive(limit);
            if n == 0 {
                break;
            }
            if address(n) == hop {
                copy(ROUTER, IN + 6, 6);
                return true;
            }
        }
        attempts = attempts + 1;
    }
    false
}

// Internet checksum for even and odd byte counts.
fn checksum(addr: u64, n: u64, mut sum: u64) -> u64 {
    let mut i = 0u64;
    while i + 1 < n {
        sum = sum + u16be(addr + i);
        i = i + 2;
    }
    if i < n {
        sum = sum + (b(addr + i) << 8);
    }
    while sum > 65535 {
        sum = (sum & 65535) + (sum >> 16);
    }
    65535 - sum
}
fn pseudo(peer: u64, proto: u64, n: u64) -> u64 {
    (OUR_IP >> 16) + (OUR_IP & 65535) + (peer >> 16) + (peer & 65535) + proto + n
}

pub(super) const PAYLOAD: u64 = OUT + ETH + 20;
pub(super) fn send(peer: u64, proto: u64, n: u64) -> bool {
    if n < 8 || n > 1480 {
        return false;
    }
    copy(OUT, ROUTER, 6);
    put16(OUT + 12, 0x800);
    let ip = OUT + ETH;
    put16(ip, 0x4500);
    put16(ip + 2, n + 20);
    put16(ip + 4, at(ID));
    save(ID, (at(ID) + 1) & 65535);
    put16(ip + 6, 0x4000);
    set(ip + 8, 64);
    set(ip + 9, proto);
    put16(ip + 10, 0);
    put32(ip + 12, OUR_IP);
    put32(ip + 16, peer);
    put16(ip + 10, checksum(ip, 20, 0));
    let offset = if proto == 6 { 16u64 } else { 6u64 };
    put16(PAYLOAD + offset, 0);
    let check = checksum(PAYLOAD, n, pseudo(peer, proto, n));
    put16(
        PAYLOAD + offset,
        if check == 0 && proto == 17 {
            65535
        } else {
            check
        },
    );
    transmit(ETH + 20 + n)
}

// Return only validated unfragmented IP packets from the peer.
pub(super) fn packet(peer: u64, proto: u64, deadline: u64, data: &mut u64) -> u64 {
    while ticks() < deadline {
        let n = receive(deadline);
        if n == 0 {
            return 0;
        }
        if u16be(IN + 12) == 0x806 {
            address(n);
            continue;
        }
        if n < ETH + 20 || !eq(IN, MAC, 6) || u16be(IN + 12) != 0x800 {
            continue;
        }
        let ip = IN + ETH;
        let ihl = (b(ip) & 15) << 2;
        let total = u16be(ip + 2);
        if b(ip) >> 4 != 4
            || ihl < 20
            || total < ihl + 8
            || total > n - ETH
            || u16be(ip + 6) & 0xbfff != 0
            || b(ip + 9) != proto
            || u32be(ip + 12) != peer
            || u32be(ip + 16) != OUR_IP
            || checksum(ip, ihl, 0) != 0
        {
            continue;
        }
        let addr = ip + ihl;
        let len = total - ihl;
        if proto == 6 && len < 20 {
            continue;
        }
        if !(proto == 17 && u16be(addr + 6) == 0)
            && checksum(addr, len, pseudo(peer, proto, len)) != 0
        {
            continue;
        }
        *data = addr;
        return len;
    }
    0
}
