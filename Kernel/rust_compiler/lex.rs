//! A token is a bounded span of one input file. No identifier or string
//! is copied to a fixed-size token buffer.
use super::{equal, get, Compiler};

pub(super) const IDENT: u64 = 128;
pub(super) const NUMBER: u64 = 129;
pub(super) const STRING: u64 = 130;
pub(super) const PATH: u64 = 131;
pub(super) const ARROW: u64 = 132;
pub(super) const EQ: u64 = 133;
pub(super) const NE: u64 = 134;
pub(super) const LE: u64 = 135;
pub(super) const GE: u64 = 136;
pub(super) const AND: u64 = 137;
pub(super) const OR: u64 = 138;
pub(super) const RANGE: u64 = 139;
pub(super) const INCLUSIVE: u64 = 140;
pub(super) const ASSIGN: u64 = 256;
const BAD: u64 = 255;

pub(super) struct Token {
    pub p: u64,
    pub n: u64,
    pub line: u64,
    pub kind: u64,
}

fn letter(c: u64) -> bool {
    c == 95 || (c | 32) >= 97 && (c | 32) <= 122
}
fn digit(c: u64) -> bool {
    c >= 48 && c <= 57
}

pub(super) fn same<const N: usize>(p: u64, n: u64, text: &[u8; N]) -> bool {
    n == N as u64 && equal(p, text as *const _ as u64, n)
}

fn scan(mut p: u64, end: u64, mut line: u64) -> Token {
    while p < end {
        let c = get(p);
        if c == 32 || c == 9 || c == 10 || c == 13 {
            if c == 10 {
                line = line + 1;
            }
            p = p + 1;
        } else if c == 47 && p + 1 < end && get(p + 1) == 47 {
            while p < end && get(p) != 10 {
                p = p + 1;
            }
        } else if c == 47 && p + 1 < end && get(p + 1) == 42 {
            let start = line;
            p = p + 2;
            let mut depth = 1u64;
            while depth > 0 && p < end {
                if get(p) == 47 && p + 1 < end && get(p + 1) == 42 {
                    depth = depth + 1;
                    p = p + 2;
                } else if get(p) == 42 && p + 1 < end && get(p + 1) == 47 {
                    depth = depth - 1;
                    p = p + 2;
                } else {
                    if get(p) == 10 {
                        line = line + 1;
                    }
                    p = p + 1;
                }
            }
            if depth != 0 {
                return Token {
                    p,
                    n: 0,
                    line: start,
                    kind: BAD,
                };
            }
        } else {
            break;
        }
    }
    if p == end {
        return Token {
            p,
            n: 0,
            line,
            kind: 0,
        };
    }
    let c = get(p);
    let mut next = p + 1;
    let kind = if letter(c) || digit(c) {
        while next < end && (letter(get(next)) || digit(get(next))) {
            next = next + 1;
        }
        if digit(c) {
            NUMBER
        } else {
            IDENT
        }
    } else if c == 34 {
        while next < end && get(next) != 34 {
            if get(next) < 32 || get(next) == 127 {
                break;
            }
            if get(next) == 92 {
                next = next + 1;
                if next == end || get(next) < 32 {
                    break;
                }
            }
            next = next + 1;
        }
        if next < end && get(next) == 34 {
            next = next + 1;
            STRING
        } else {
            BAD
        }
    } else if c < 32 || c >= 127 {
        BAD
    } else {
        let d = if next < end { get(next) } else { 0 };
        let k = if c == 58 && d == 58 {
            PATH
        } else if c == 45 && d == 62 {
            ARROW
        } else if c == 38 && d == 38 {
            AND
        } else if c == 124 && d == 124 {
            OR
        } else if c == 46 && d == 46 {
            if next + 1 < end && get(next + 1) == 61 {
                next = next + 1;
                INCLUSIVE
            } else {
                RANGE
            }
        } else if d == 61 {
            match c {
                61 => EQ,
                33 => NE,
                60 => LE,
                62 => GE,
                43 | 45 | 42 | 47 | 37 => ASSIGN + c,
                _ => c,
            }
        } else {
            c
        };
        if k != c {
            next = next + 1;
        }
        k
    };
    Token {
        p,
        n: next - p,
        line,
        kind,
    }
}

pub(super) fn int_type(p: u64, n: u64) -> u64 {
    if n < 2 {
        return 0;
    }
    let signed = get(p) == 105;
    if !signed && get(p) != 117 {
        return 0;
    }
    let bits = if same(p + 1, n - 1, b"8") {
        2u64
    } else if same(p + 1, n - 1, b"16") {
        4
    } else if same(p + 1, n - 1, b"32") {
        6
    } else if same(p + 1, n - 1, b"64") {
        8
    } else if same(p + 1, n - 1, b"size") {
        10
    } else {
        return 0;
    };
    if signed {
        bits
    } else {
        bits + 1
    }
}

impl Compiler {
    pub(super) fn open(&mut self, file: u64) {
        self.file = file;
        let r = self.record(file);
        let start = r + 128;
        self.end = start + super::word(r + 16);
        self.token = scan(start, self.end, 1);
        if self.token.kind == BAD {
            self.fail(1);
        }
    }
    pub(super) fn peek(&self) -> u64 {
        scan(self.token.p + self.token.n, self.end, self.token.line).kind
    }
    pub(super) fn next(&mut self) {
        if self.error != 0 {
            return;
        }
        self.token = scan(self.token.p + self.token.n, self.end, self.token.line);
        if self.token.kind == BAD {
            self.fail(1);
        }
    }
    pub(super) fn eat(&mut self, kind: u64) -> bool {
        if self.error != 0 || self.token.kind != kind {
            return false;
        }
        self.next();
        true
    }
    pub(super) fn expect(&mut self, kind: u64) {
        if !self.eat(kind) {
            self.fail(1);
        }
    }
    pub(super) fn is<const N: usize>(&self, text: &[u8; N]) -> bool {
        self.token.kind == IDENT && same(self.token.p, self.token.n, text)
    }
    pub(super) fn keyword<const N: usize>(&mut self, text: &[u8; N]) -> bool {
        if self.error != 0 || !self.is(text) {
            return false;
        }
        self.next();
        true
    }
    pub(super) fn identifier(&mut self) {
        if self.token.kind != IDENT
            || self.is(b"fn")
            || self.is(b"let")
            || self.is(b"mut")
            || self.is(b"pub")
            || self.is(b"mod")
            || self.is(b"if")
            || self.is(b"else")
            || self.is(b"while")
            || self.is(b"for")
            || self.is(b"in")
            || self.is(b"true")
            || self.is(b"false")
            || self.is(b"return")
        {
            self.fail(1);
        } else {
            self.next();
        }
    }
}
