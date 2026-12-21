//! Lower print! and println! to fixed text spans and typed operand reads.
//! Evaluate all arguments left-to-right before writing the first character.
use super::*;

impl Compiler {
    fn text_span(&mut self, p: u64, n: u64, line: u64) {
        if n == 0 {
            return;
        }
        let offset = p - (self.record(self.file) + 128);
        self.emit(TEXT, UNIT, (offset << 16) | n, line);
    }

    pub(super) fn printing(&mut self, newline: bool, line: u64, depth: u64) -> u64 {
        self.next();
        self.expect(33);
        self.expect(40);
        if newline && self.eat(41) {
            self.emit(CHAR, UNIT, 10, line);
            return UNIT;
        }
        if self.token.kind != STRING {
            return self.fail_at(7, line);
        }
        let mut p = self.token.p + 1;
        let end = p + self.token.n - 2;
        self.next();
        let mut argc = 0u64;
        let mut types = 0u64;
        while self.eat(44) && self.token.kind != 41 {
            if argc == PARAMS {
                return self.fail_at(10, line);
            }
            let ty = self.expr(UNIT, 1, depth + 1);
            if ty == UNIT || ty == NEVER {
                return self.fail_at(5, line);
            }
            types = types | (ty << (8 * argc));
            argc = argc + 1;
        }
        self.expect(41);
        let mut arg = 0u64;
        let mut start = p;
        while p < end && self.error == 0 {
            let c = get(p);
            if c != 92 && c != 123 && c != 125 {
                let scalar = crate::utf8::decode(p, end - p);
                if (c >= 128 && scalar.len == 1) || !crate::utf8::printable(scalar.code) {
                    return self.fail_at(7, line);
                }
                p = p + scalar.len;
                continue;
            }
            self.text_span(start, p - start, line);
            p = p + 1;
            if p == end {
                return self.fail_at(7, line);
            }
            let d = get(p);
            if c == 92 {
                if d != 110 && d != 34 && d != 92 {
                    return self.fail_at(7, line);
                }
                self.emit(CHAR, UNIT, if d == 110 { 10 } else { d }, line);
            } else if c == d {
                self.emit(CHAR, UNIT, c, line);
            } else if c == 125 {
                return self.fail_at(7, line);
            } else if d == 125 {
                if arg >= argc {
                    return self.fail_at(7, line);
                }
                let ty = (types >> (arg * 8)) & 255;
                self.emit(PRINT, ty, argc - arg - 1, line);
                arg = arg + 1;
            } else {
                let name = p;
                while p < end && get(p) != 125 {
                    p = p + 1;
                }
                if p == end {
                    return self.fail_at(7, line);
                }
                let ty = self.variable(name, p - name, line);
                self.emit(PRINT, ty, 0, line);
                self.emit(DROP, ty, 1, line);
            }
            p = p + 1;
            start = p;
        }
        if arg != argc {
            return self.fail_at(7, line);
        }
        self.text_span(start, end - start, line);
        if argc != 0 {
            self.emit(DROP, UNIT, argc, line);
        }
        if newline {
            self.emit(CHAR, UNIT, 10, line);
        }
        UNIT
    }
}
