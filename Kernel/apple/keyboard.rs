//! Receive one Apple MTP DockChannel HID frame at a time.
//! The caller owns transport startup, framing, and reset. The decoder keeps
//! only the negotiated layout and the current set of held keys.

const FRAME_LIMIT: u64 = 4096;
const NONE: u64 = 0x10000;

// The only address constructor is the unsafe entry point in Keyboard::feed.
// Every later offset is checked against the length of the original frame.
struct Frame {
    base: u64,
    len: u64,
}

impl Frame {
    fn byte(&self, offset: u64) -> u64 {
        if offset >= self.len {
            return NONE;
        }
        unsafe { *((self.base + offset) as *const u8) as u64 }
    }

    fn half(&self, offset: u64) -> u64 {
        self.byte(offset) | (self.byte(offset + 1) << 8)
    }

    fn valid(&self) -> bool {
        // Outer length excludes the eight-byte header and four-byte checksum.
        // Inner length excludes the eight-byte subheader and alignment padding.
        if self.byte(0) != 8
            || self.byte(1) != 0x12
            || self.half(2) + 12 != self.len
            || self.byte(5) >= 16
            || self.half(6) != 0
            || self.half(8) != 0
            || self.half(12) != 0
            || self.half(14) != 0
        {
            return false;
        }
        let end = 16 + self.half(10);
        if end == 16 || end > self.len - 4 || self.len - 4 - end > 3 {
            return false;
        }
        let mut i = end;
        while i < self.len - 4 {
            if self.byte(i) != 0 {
                return false;
            }
            i = i + 1;
        }
        let mut sum = 0u64;
        i = 0;
        while i < self.len {
            sum = sum + self.half(i) + (self.half(i + 2) << 16);
            i = i + 4;
        }
        sum & 0xffffffff == 0xffffffff
    }
}

struct Layout {
    id: u64,
    bytes: u64,
    modifiers: u64,
    array: u64,
    slots: u64,
    last: u64,
}

impl Layout {
    fn empty() -> Self {
        Self {
            id: 0,
            bytes: 0,
            modifiers: NONE,
            array: NONE,
            slots: 0,
            last: 0,
        }
    }

    // HID short items. Require a keyboard application with a modifier field
    // and one byte-aligned key array. Count all its input bits, including
    // consumer/vendor fields. Output and feature items have separate offsets.
    fn parse(&mut self, frame: &Frame, mut pos: u64, end: u64) -> bool {
        let mut page = 0u64;
        let mut usage = NONE;
        let mut minimum = NONE;
        let mut maximum = NONE;
        let mut logical_min = 0u64;
        let mut logical_max = 0u64;
        let mut size = 0u64;
        let mut count = 0u64;
        let mut id = 0u64;
        let mut depth = 0u64;
        let mut keyboard = false;
        let mut found = false;
        let mut bits = 0u64;
        while pos < end {
            let item = frame.byte(pos);
            let width = (1u64 << (item & 3)) >> 1;
            pos = pos + 1;
            if end - pos < width {
                return false;
            }
            let mut value = 0u64;
            let mut i = 0u64;
            while i < width {
                value = value | (frame.byte(pos + i) << (8 * i));
                i = i + 1;
            }
            pos = pos + width;
            let tag = item & 0xfc;
            if tag != 0xc0 && width == 0 {
                return false;
            }
            match tag {
                0x04 => page = value,
                0x08 => usage = value,
                0x14 => logical_min = value,
                0x18 => minimum = value,
                0x24 => logical_max = value,
                0x28 => maximum = value,
                0x34 | 0x44 | 0x54 | 0x64 => {} // physical limits and units
                0x74 => size = value,
                0x84 => {
                    if width != 1 || value == 0 || (bits != 0 && self.id == 0) {
                        return false;
                    }
                    id = value;
                }
                0x94 => count = value,
                0xa0 => {
                    if depth == 0 {
                        keyboard = page == 1 && usage == 6 && value == 1;
                        if keyboard {
                            if found {
                                return false;
                            }
                            found = true;
                        }
                    }
                    depth = depth + 1;
                    if depth > 8 {
                        return false;
                    }
                }
                0xc0 => {
                    if width != 0 || depth == 0 {
                        return false;
                    }
                    depth = depth - 1;
                    if depth == 0 {
                        keyboard = false;
                    }
                }
                0x80 => {
                    if depth == 0 || size == 0 || count == 0 {
                        return false;
                    }
                    if !keyboard {
                        // Only accept a keyboard as the first input collection.
                        // A later collection cannot extend this report.
                        if bits == 0 || id == self.id {
                            return false;
                        }
                    } else {
                        if bits == 0 {
                            self.id = id;
                        }
                        if id != self.id || size > 64 || count > 512 || bits + size * count > 512 {
                            return false;
                        }
                        if page == 7 && (value & 1) == 0 {
                            if bits & 7 != 0 || logical_min != 0 {
                                return false;
                            }
                            if value == 2
                                && size == 1
                                && count == 8
                                && minimum == 0xe0
                                && maximum == 0xe7
                                && logical_max == 1
                                && self.modifiers == NONE
                            {
                                self.modifiers = bits >> 3;
                            } else if value == 0
                                && size == 8
                                && count <= 8
                                && minimum == 0
                                && maximum >= 4
                                && maximum <= 255
                                && logical_max == maximum
                                && self.array == NONE
                            {
                                self.array = bits >> 3;
                                self.slots = count;
                                self.last = maximum;
                            } else {
                                return false;
                            }
                        }
                        bits = bits + size * count;
                    }
                }
                0x90 | 0xb0 => {
                    if depth == 0 {
                        return false;
                    }
                }
                _ => return false,
            }
            if item & 12 == 0 {
                usage = NONE;
                minimum = NONE;
                maximum = NONE;
            }
        }
        self.bytes = (bits + 7) >> 3;
        depth == 0 && self.modifiers != NONE && self.array != NONE
    }
}

pub struct Keyboard {
    interface: u64,
    layout: Layout,
    online: bool,
    modifiers: u64,
    keys: u64,
    held: u64,
}

impl Keyboard {
    pub fn new() -> Self {
        Self {
            interface: 0,
            layout: Layout::empty(),
            online: false,
            modifiers: 0,
            keys: 0,
            held: 0,
        }
    }

    pub fn ready(&self) -> bool {
        self.online
    }

    pub fn count(&self) -> u64 {
        self.held
    }

    pub fn pressed(&self) -> bool {
        self.count() != 0
    }

    // Query a HID keyboard-page usage in the current snapshot.
    pub fn down(&self, usage: u64) -> bool {
        if usage >= 0xe0 && usage <= 0xe7 {
            return self.modifiers & (1u64 << (usage - 0xe0)) != 0;
        }
        usage >= 4 && usage <= self.layout.last && contains(self.keys, usage)
    }

    fn control(&mut self, frame: &Frame, size: u64) -> u64 {
        let event = frame.byte(16);
        if event == 0xf1 {
            if (size != 2 && size != 4)
                || self.interface == 0
                || frame.byte(17) != self.interface
                || self.online
            {
                return 0;
            }
            self.online = true;
            return 1;
        }
        // Accept one self-contained keyboard declaration per transport session.
        // A report from another interface must never steal the active binding.
        if event != 0xf0
            || size < 26
            || self.interface != 0
            || frame.byte(17) > 1
            || frame.byte(18) != 0
            || frame.half(36) != 0
        {
            return 0;
        }
        let interface = frame.byte(19);
        if interface == 0 || interface >= 16 {
            return 0;
        }
        let name = b"keyboard\0\0\0\0\0\0\0\0" as *const _ as u64;
        let mut i = 0u64;
        while i < 16 {
            if frame.byte(20 + i) != unsafe { *((name + i) as *const u8) as u64 } {
                return 0;
            }
            i = i + 1;
        }
        let end = 16 + size;
        let mut pos = 38u64;
        let mut layout = Layout::empty();
        while end - pos >= 4 {
            let kind = frame.half(pos);
            let length = frame.half(pos + 2);
            pos = pos + 4;
            if length > end - pos {
                return 0;
            }
            if kind == 0 {
                if layout.bytes != 0 || !layout.parse(frame, pos, pos + length) {
                    return 0;
                }
            } else if kind == 2 {
                if pos + length != end || (length != 0 && length != 6) || layout.bytes == 0 {
                    return 0;
                }
                self.interface = interface;
                // An aggregate copy here would call a hosted memcpy.
                self.layout.id = layout.id;
                self.layout.bytes = layout.bytes;
                self.layout.modifiers = layout.modifiers;
                self.layout.array = layout.array;
                self.layout.slots = layout.slots;
                self.layout.last = layout.last;
                return 1;
            }
            pos = pos + length;
        }
        0
    }

    fn report(&mut self, frame: &Frame, size: u64) -> u64 {
        if !self.ready() || frame.byte(5) != self.interface {
            return 0;
        }
        let mut base = 16u64;
        if self.layout.id != 0 {
            if frame.byte(base) != self.layout.id {
                return 0;
            }
            base = base + 1;
        }
        if 16 + size != base + self.layout.bytes {
            return 0;
        }
        let modifiers = frame.byte(base + self.layout.modifiers);
        let mut fresh = (modifiers & self.modifiers) != modifiers;
        let mut count = 0u64;
        let mut i = 0u64;
        while i < 8 {
            count = count + ((modifiers >> i) & 1);
            i = i + 1;
        }
        let mut keys = 0u64;
        i = 0;
        while i < self.layout.slots {
            let usage = frame.byte(base + self.layout.array + i);
            if usage != 0 {
                // ErrorRollOver, POSTFail and ErrorUndefined are not keys.
                if usage < 4
                    || usage > self.layout.last
                    || (usage >= 0xe0 && usage <= 0xe7)
                    || contains(keys, usage)
                {
                    return 0;
                }
                fresh = fresh || !self.down(usage);
                keys = keys | (usage << (8 * i));
                count = count + 1;
            }
            i = i + 1;
        }
        let released = count < self.held;
        self.modifiers = modifiers;
        self.keys = keys;
        self.held = count;
        if fresh {
            2
        } else if released {
            3
        } else {
            1
        }
    }

    /// Consume one complete snapshot. Returns 0 on rejection, 1 for a control
    /// message or unchanged snapshot, 2 for a new press, 3 for release only.
    /// A simultaneous release and press returns 2. Query down() for the new set.
    ///
    /// # Safety
    /// The caller must supply len readable, stable bytes at ptr for this call.
    /// After transport loss discard the decoder and create a fresh Keyboard.
    pub unsafe fn feed(&mut self, ptr: u64, len: u64) -> u64 {
        if len < 24
            || len > FRAME_LIMIT
            || len & 3 != 0
            || ptr == 0
            || ptr > 0xffffffffffffffff - len
        {
            return 0;
        }
        let frame = Frame { base: ptr, len };
        if !frame.valid() {
            return 0;
        }
        let size = frame.half(10);
        if frame.byte(5) == 0 {
            self.control(&frame, size)
        } else {
            self.report(&frame, size)
        }
    }
}

fn contains(mut packed: u64, usage: u64) -> bool {
    while packed != 0 {
        if packed & 255 == usage {
            return true;
        }
        packed = packed >> 8;
    }
    false
}

#[cfg(test)]
#[path = "keyboard/tests.rs"]
mod tests;
