//! Stack machine. Neither bytecode nor addresses can be supplied by a
//! program. Calls are iterative, including recursive guest functions.
use super::*;

// Keep sign and magnitude separate while checking operations. This covers
// the additional negative value of each signed type without relying on
// wrapping arithmetic or a platform-dependent signed divide instruction.
fn binary(dst: u64, op: u64, ty: u64, x: u64, y: u64) -> u64 {
    let nx = signed(ty) && x >= SIGN;
    let ny = signed(ty) && y >= SIGN;
    if op == EQ || op == NE || op == LE || op == GE || op == 60 || op == 62 {
        let lt = if nx && !ny {
            true
        } else if ny && !nx {
            false
        } else {
            x < y
        };
        let yes = match op {
            EQ => x == y,
            NE => x != y,
            LE => lt || x == y,
            GE => !lt,
            60 => lt,
            _ => !lt && x != y,
        };
        set(dst, if yes { 1 } else { 0 });
        return 0;
    }
    let a = if nx { negate(x) } else { x };
    let b = if ny { negate(y) } else { y };
    let mut negative = (nx && !ny) || (!nx && ny);
    let value = if op == 43 || op == 45 {
        let subtract = if op == 45 { !ny } else { ny };
        if (nx && subtract) || (!nx && !subtract) {
            negative = nx;
            if a > MAX - b {
                return 8;
            }
            a + b
        } else if a >= b {
            negative = nx;
            a - b
        } else {
            negative = subtract;
            b - a
        }
    } else if op == 42 {
        if b != 0 && a > div(limit(ty, negative), b) {
            return 8;
        }
        a * b
    } else if op == 47 || op == 37 {
        if b == 0 {
            return 9;
        }
        if nx && ny && a == limit(ty, true) && b == 1 {
            return 8;
        }
        let q = div(a, b);
        if op == 47 {
            q
        } else {
            negative = nx;
            a - b * q
        }
    } else {
        return 11;
    };
    if value > limit(ty, negative) {
        return 8;
    }
    set(dst, if negative { negate(value) } else { value });
    0
}

struct Output {
    start: u64,
    row: u64,
    col: u64,
}
impl Output {
    fn push(&mut self, c: u64) -> bool {
        if self.row >= 10 {
            return false;
        }
        if c == 10 {
            self.row = self.row + 1;
            self.col = 0;
        } else {
            if self.col >= 63 {
                return false;
            }
            ch(self.start + self.row * 64 + self.col, c);
            self.col = self.col + 1;
        }
        true
    }
    fn text(&mut self, p: u64, n: u64) -> bool {
        let mut i = 0u64;
        while i < n {
            if !self.push(get(p + i)) {
                return false;
            }
            i = i + 1;
        }
        true
    }
    fn value(&mut self, ty: u64, mut x: u64) -> bool {
        if ty == BOOL {
            return if x == 0 {
                self.text(b"false" as *const _ as u64, 5)
            } else {
                self.text(b"true" as *const _ as u64, 4)
            };
        }
        if signed(ty) && x >= SIGN {
            if !self.push(45) {
                return false;
            }
            x = negate(x);
        }
        let mut scale = 1u64;
        while div(x, scale) >= 10 {
            scale = scale * 10;
        }
        while scale != 0 {
            let d = div(x, scale);
            if !self.push(d + 48) {
                return false;
            }
            x = x - d * scale;
            scale = div(scale, 10);
        }
        true
    }
}

struct Machine {
    ip: u64,
    depth: u64,
    frames: u64,
    stack: u64,
    sp: u64,
}
impl Machine {
    fn enter(&mut self, c: &Compiler, index: u64, available: u64) -> bool {
        if index >= c.functions || self.depth >= 32 {
            return false;
        }
        let f = c.function(index);
        let argc = word(f + 24);
        if argc > available || argc > 8 {
            return false;
        }
        self.sp = self.sp - argc;
        let frame = self.frames + self.depth * 512;
        set(frame, self.ip);
        set(frame + 8, self.sp);
        set(frame + 16, word(f + 40));
        set(frame + 24, (1u64 << argc) - 1); // initialized slots
        copy(frame + 32, self.stack + self.sp * 8, argc * 8);
        self.ip = word(f + 48);
        self.depth = self.depth + 1;
        true
    }
    fn push(&mut self, value: u64) -> bool {
        if STACK + self.sp * 8 >= WORK_BYTES {
            return false;
        }
        set(self.stack + self.sp * 8, value);
        self.sp = self.sp + 1;
        true
    }
}

pub(super) fn execute(c: &mut Compiler, out: u64) -> u64 {
    let mut m = Machine {
        ip: 0,
        depth: 0,
        frames: c.work + FRAMES,
        stack: c.work + STACK,
        sp: 0,
    };
    let mut output = Output {
        start: out,
        row: 0,
        col: 0,
    };
    if !m.enter(c, c.entry, 0) {
        return 11;
    }
    let mut fuel = MAX_STEPS;
    while m.depth != 0 {
        if fuel == 0 || m.ip >= c.pc {
            return 11;
        }
        fuel = fuel - 1;
        let ins = c.instruction(m.ip);
        m.ip = m.ip + 1;
        let meta = word(ins);
        let arg = word(ins + 8);
        let op = meta & 255;
        let ty = (meta >> 8) & 255;
        c.file = meta >> 32;
        c.line = (meta >> 16) & 65535;
        let frame = m.frames + (m.depth - 1) * 512;
        let base = word(frame + 8);
        if m.sp < base {
            return 11;
        }
        let available = m.sp - base;
        let top = m.stack + m.sp * 8;
        match op {
            CONST => {
                if !m.push(arg) {
                    return 11;
                }
            }
            STORE | LOAD => {
                if arg >= LOCAL_COUNT {
                    return 11;
                }
                let bit = 1u64 << arg;
                let slot = frame + 32 + arg * 8;
                let init = word(frame + 24);
                if op == STORE {
                    if available == 0 {
                        return 11;
                    }
                    set(slot, word(top - 8));
                    set(frame + 24, init | bit);
                    m.sp = m.sp - 1;
                } else if init & bit == 0 || !m.push(word(slot)) {
                    return 11;
                }
            }
            DROP => {
                if arg > available {
                    return 11;
                }
                m.sp = m.sp - arg;
            }
            CALL => {
                if !m.enter(c, arg, available) {
                    return 11;
                }
            }
            RET => {
                let results = if ty == UNIT { 0u64 } else { 1 };
                if ty != word(frame + 16) || available < results {
                    return 11;
                }
                // A return inside a nested if-expression can abandon
                // operands in this frame. Keep only the returned value.
                if available > results && results == 1 {
                    set(m.stack + base * 8, word(top - 8));
                }
                m.sp = base + results;
                m.ip = word(frame);
                m.depth = m.depth - 1;
            }
            JUMP => {
                m.ip = arg;
            }
            JZ => {
                if available == 0 {
                    return 11;
                }
                if word(top - 8) == 0 {
                    m.ip = arg;
                }
                m.sp = m.sp - 1;
            }
            NEG | 33 => {
                if available == 0 {
                    return 11;
                }
                let x = word(top - 8);
                if op == 33 {
                    set(top - 8, x ^ 1);
                } else {
                    if x == negate(limit(ty, true)) {
                        return 8;
                    }
                    set(top - 8, negate(x));
                }
            }
            TEXT => {
                if c.file >= c.count {
                    return 11;
                }
                let record = c.record(c.file);
                let offset = arg >> 16;
                let len = arg & 65535;
                if offset + len > word(record + 16) {
                    return 11;
                }
                if !output.text(record + 128 + offset, len) {
                    return 12;
                }
            }
            CHAR => {
                if !output.push(arg) {
                    return 12;
                }
            }
            PRINT => {
                if arg >= available {
                    return 11;
                }
                if !output.value(ty, word(top - 8 - arg * 8)) {
                    return 12;
                }
            }
            _ => {
                if available < 2 {
                    return 11;
                }
                let code = binary(top - 16, op, ty, word(top - 16), word(top - 8));
                if code != 0 {
                    return code;
                }
                m.sp = m.sp - 1;
            }
        }
    }
    0
}
