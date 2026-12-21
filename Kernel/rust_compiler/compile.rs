//! Pass one resolves the explicit module graph and signatures. Pass two
//! type-checks every reachable module and emits bytecode, including bodies
//! that main happens not to call. No VM runs until both passes succeed.
use super::*;
mod format;

const PARAMS: u64 = 8;
const NO_BINDING: u64 = LOCAL_COUNT;

fn precedence(op: u64) -> u64 {
    match op {
        OR => 1,
        AND => 2,
        EQ | NE | LE | GE | 60 | 62 => 3,
        43 | 45 => 4,
        42 | 47 | 37 => 5,
        _ => 0,
    }
}

impl Compiler {
    pub(super) fn compile(&mut self) {
        self.module(self.root, false);
        self.children(false);
        if self.error != 0 {
            return;
        }
        if self.entry == FUNCTIONS {
            self.file = self.root;
            self.fail_at(2, 1);
            return;
        }
        self.module(self.root, true);
        self.children(true);
    }

    fn children(&mut self, emit: bool) {
        let mut i = 0u64;
        while i < self.count && self.error == 0 {
            if self.modules & (1u64 << i) != 0 {
                self.module(i, emit);
            }
            i = i + 1;
        }
    }

    // Module names can select only a supplied sibling file. There is no
    // directory traversal, path parsing or implicit project-wide import.
    fn resolve(&self, p: u64, n: u64) -> u64 {
        let mut i = 0u64;
        while i < self.count {
            let name = self.record(i) + 32;
            if i != self.root
                && name_len(name) == n + 3
                && equal(name, p, n)
                && same(name + n, 3, b".rs")
            {
                return i;
            }
            i = i + 1;
        }
        self.count
    }

    fn module(&mut self, file: u64, emit: bool) {
        self.open(file);
        while self.error == 0 && self.token.kind != 0 {
            let public = self.keyword(b"pub");
            if self.keyword(b"mod") {
                let i = self.resolve(self.token.p, self.token.n);
                if file != self.root
                    || i == self.count
                    || (!emit && self.modules & (1u64 << i) != 0)
                {
                    self.fail(3);
                    return;
                }
                self.modules = self.modules | (1u64 << i);
                self.identifier();
                self.expect(59);
            } else if self.keyword(b"fn") {
                self.declaration(public, emit);
            } else {
                self.fail(1);
            }
        }
    }

    fn declared_type(&mut self) -> u64 {
        if self.keyword(b"bool") {
            return BOOL;
        }
        let ty = int_type(self.token.p, self.token.n);
        if ty == 0 {
            return self.fail(5);
        }
        self.next();
        ty
    }

    fn find(&self, file: u64, p: u64, n: u64) -> u64 {
        let mut i = 0u64;
        while i < self.functions {
            let f = self.function(i);
            if word(f + 16) == file && word(f + 8) == n && equal(word(f), p, n) {
                return i;
            }
            i = i + 1;
        }
        FUNCTIONS
    }

    fn local(&self, i: u64) -> u64 {
        self.work + LOCALS + i * 32
    }
    fn lookup(&self, p: u64, n: u64) -> u64 {
        let mut i = self.locals;
        while i != 0 {
            i = i - 1;
            let s = self.local(i);
            if word(s + 8) == n && equal(word(s), p, n) {
                return i;
            }
        }
        NO_BINDING
    }
    fn bind(&mut self, p: u64, n: u64, ty: u64, mutable: bool) {
        if self.error != 0 {
            return;
        }
        if self.locals >= LOCAL_COUNT {
            self.fail(10);
            return;
        }
        let s = self.local(self.locals);
        set(s, p);
        set(s + 8, n);
        set(s + 16, ty);
        set(s + 24, if mutable { 1 } else { 0 });
        self.locals = self.locals + 1;
    }

    // Signature: source span, owning file, arity, packed argument types,
    // result type, bytecode entry point and module visibility.
    fn declaration(&mut self, public: bool, emit: bool) {
        let p = self.token.p;
        let n = self.token.n;
        let line = self.token.line;
        let entry = self.file == self.root && self.is(b"main");
        self.identifier();
        self.expect(40);
        self.locals = 0;
        let mut types = 0u64;
        while self.error == 0 && self.token.kind != 41 {
            if self.locals == PARAMS {
                self.fail(10);
                return;
            }
            let mutable = self.keyword(b"mut");
            let key = self.token.p;
            let len = self.token.n;
            if self.lookup(key, len) != NO_BINDING {
                self.fail(4);
                return;
            }
            self.identifier();
            self.expect(58);
            let ty = self.declared_type();
            types = types | (ty << (8 * self.locals));
            self.bind(key, len, ty, mutable);
            if !self.eat(44) {
                break;
            }
        }
        self.expect(41);
        self.result = if !self.eat(ARROW) {
            UNIT
        } else if self.eat(40) {
            self.expect(41);
            UNIT
        } else {
            self.declared_type()
        };
        if self.error != 0 {
            return;
        }
        if entry && (self.result != UNIT || self.locals != 0) {
            self.fail_at(2, line);
            return;
        }
        let index = self.find(self.file, p, n);
        if emit {
            if index == FUNCTIONS {
                self.fail_at(4, line);
                return;
            }
            set(self.function(index) + 48, self.pc);
            let ty = self.block(self.result, 0);
            if ty != NEVER && ty != self.result {
                self.fail_at(5, line);
            }
            self.emit(RET, self.result, 0, line);
            return;
        }
        if index != FUNCTIONS {
            self.fail_at(4, line);
            return;
        }
        if self.functions == FUNCTIONS {
            self.fail_at(10, line);
            return;
        }
        if entry {
            self.entry = self.functions;
        }
        let f = self.function(self.functions);
        self.functions = self.functions + 1;
        set(f, p);
        set(f + 8, n);
        set(f + 16, self.file);
        set(f + 24, self.locals);
        set(f + 32, types);
        set(f + 40, self.result);
        set(f + 56, if public { 1 } else { 0 });
        self.expect(123);
        let mut depth = 1u64;
        while depth != 0 && self.error == 0 {
            if self.token.kind == 0 {
                self.fail(1);
                return;
            }
            if self.token.kind == 123 {
                depth = depth + 1;
            }
            if self.token.kind == 125 {
                depth = depth - 1;
            }
            self.next();
        }
    }

    fn emit(&mut self, op: u64, ty: u64, value: u64, line: u64) {
        if self.error != 0 {
            return;
        }
        if CODE + self.pc * 16 >= FRAMES {
            self.fail_at(10, line);
            return;
        }
        let slot = self.instruction(self.pc);
        set(slot, op | (ty << 8) | (line << 16) | (self.file << 32));
        set(slot + 8, value);
        self.pc = self.pc + 1;
    }
    fn patch(&mut self, branch: u64) {
        if self.error == 0 && branch < self.pc {
            set(self.instruction(branch) + 8, self.pc);
        }
    }

    fn binding(&mut self, depth: u64) {
        let mutable = self.keyword(b"mut");
        let p = self.token.p;
        let n = self.token.n;
        let line = self.token.line;
        self.identifier();
        let expected = if self.eat(58) {
            self.declared_type()
        } else {
            UNIT
        };
        self.expect(61);
        let ty = self.expr(expected, 1, depth + 1);
        if ty == UNIT || ty == NEVER || (expected != UNIT && ty != expected) {
            self.fail_at(5, line);
            return;
        }
        self.expect(59);
        self.emit(STORE, ty, self.locals, line);
        self.bind(p, n, ty, mutable);
    }

    fn assignment(&mut self, depth: u64) {
        let s = self.lookup(self.token.p, self.token.n);
        let line = self.token.line;
        if s == NO_BINDING {
            self.fail(4);
            return;
        }
        let ty = word(self.local(s) + 16);
        if word(self.local(s) + 24) == 0 {
            self.fail(5);
            return;
        }
        self.next();
        let op = self.token.kind;
        self.next();
        if op != 61 {
            if ty == BOOL {
                self.fail_at(5, line);
                return;
            }
            self.emit(LOAD, ty, s, line);
        }
        if self.expr(ty, 1, depth + 1) != ty {
            self.fail_at(5, line);
            return;
        }
        self.expect(59);
        if op != 61 {
            self.emit(op - ASSIGN, ty, 0, line);
        }
        self.emit(STORE, ty, s, line);
    }

    // Both endpoints are evaluated once, before introducing the loop
    // binding. A separate hidden slot keeps the upper bound immutable.
    fn range(&mut self, line: u64, depth: u64) {
        let p = self.token.p;
        let n = self.token.n;
        self.identifier();
        if !self.keyword(b"in") {
            self.fail(1);
            return;
        }
        let ty = self.expr(UNIT, 1, depth + 1);
        let inclusive = self.eat(INCLUSIVE);
        if !inclusive {
            self.expect(RANGE);
        }
        if ty <= BOOL || ty == NEVER || self.expr(ty, 1, depth + 1) != ty {
            self.fail_at(5, line);
            return;
        }
        let i = self.locals;
        self.bind(p, n, ty, false);
        self.bind(0, 0, ty, false);
        self.emit(STORE, ty, i + 1, line);
        self.emit(STORE, ty, i, line);
        let start = self.pc;
        self.emit(LOAD, ty, i, line);
        self.emit(LOAD, ty, i + 1, line);
        self.emit(if inclusive { LE } else { 60 }, ty, 0, line);
        let done = self.pc;
        self.emit(JZ, BOOL, 0, line);
        let body = self.block(UNIT, depth + 1);
        self.locals = i;
        if body != UNIT && body != NEVER {
            self.fail_at(5, line);
            return;
        }
        // Avoid adding one to an inclusive endpoint such as 255u8.
        let mut last = done;
        if inclusive {
            self.emit(LOAD, ty, i, line);
            self.emit(LOAD, ty, i + 1, line);
            self.emit(NE, ty, 0, line);
            last = self.pc;
            self.emit(JZ, BOOL, 0, line);
        }
        self.emit(LOAD, ty, i, line);
        self.emit(CONST, ty, 1, line);
        self.emit(43, ty, 0, line);
        self.emit(STORE, ty, i, line);
        self.emit(JUMP, UNIT, start, line);
        self.patch(done);
        if inclusive {
            self.patch(last);
        }
    }

    fn block(&mut self, expected: u64, depth: u64) -> u64 {
        if depth >= MAX_DEPTH {
            return self.fail(10);
        }
        self.expect(123);
        let scope = self.locals;
        let mut tail = UNIT;
        while self.error == 0 && self.token.kind != 125 {
            let line = self.token.line;
            if self.eat(59) {
                continue;
            }
            if self.keyword(b"let") {
                self.binding(depth);
                continue;
            }
            if self.keyword(b"for") {
                self.range(line, depth);
                continue;
            }
            if self.keyword(b"return") {
                let ty = if self.token.kind == 59 || self.token.kind == 125 {
                    UNIT
                } else {
                    self.expr(self.result, 1, depth + 1)
                };
                if ty != self.result {
                    self.fail_at(5, line);
                }
                self.eat(59);
                self.emit(RET, ty, 0, line);
                tail = NEVER;
                break;
            }
            if self.keyword(b"while") {
                let start = self.pc;
                if self.expr(BOOL, 1, depth + 1) != BOOL {
                    return self.fail_at(5, line);
                }
                let done = self.pc;
                self.emit(JZ, BOOL, 0, line);
                let body = self.block(UNIT, depth + 1);
                if body != UNIT && body != NEVER {
                    return self.fail_at(5, line);
                }
                self.emit(JUMP, UNIT, start, line);
                self.patch(done);
                continue;
            }
            if self.token.kind == IDENT && (self.peek() == 61 || self.peek() >= ASSIGN) {
                self.assignment(depth);
                continue;
            }
            let conditional = self.is(b"if");
            let ty = self.expr(expected, 1, depth + 1);
            if self.eat(59) {
                if ty != UNIT && ty != NEVER {
                    self.emit(DROP, ty, 1, line);
                }
            } else if self.token.kind == 125 {
                tail = ty;
                break;
            } else if !conditional || (ty != UNIT && ty != NEVER) {
                return self.fail(1);
            }
        }
        self.expect(125);
        self.locals = scope;
        tail
    }

    fn conditional(&mut self, expected: u64, line: u64, depth: u64) -> u64 {
        if self.expr(BOOL, 1, depth + 1) != BOOL {
            return self.fail_at(5, line);
        }
        let skip = self.pc;
        self.emit(JZ, BOOL, 0, line);
        let yes = self.block(expected, depth + 1);
        let done = self.pc;
        self.emit(JUMP, UNIT, 0, line);
        self.patch(skip);
        let no = if !self.keyword(b"else") {
            UNIT
        } else if self.is(b"if") {
            self.expr(expected, 1, depth + 1)
        } else {
            self.block(expected, depth + 1)
        };
        self.patch(done);
        if yes == NEVER {
            no
        } else if no == NEVER || yes == no {
            yes
        } else {
            self.fail_at(5, line)
        }
    }

    fn literal(&mut self, expected: u64, negative: bool) -> u64 {
        let line = self.token.line;
        let mut p = self.token.p;
        let end = p + self.token.n;
        let mut value = 0u64;
        while p < end {
            let c = get(p);
            if c != 95 {
                if c < 48 || c > 57 {
                    break;
                }
                let d = c - 48;
                if value > div(MAX - d, 10) {
                    return self.fail(8);
                }
                value = value * 10 + d;
            }
            p = p + 1;
        }
        let ty = if p != end {
            int_type(p, end - p)
        } else if expected > BOOL && expected < NEVER {
            expected
        } else {
            I32
        };
        if ty == UNIT || (negative && !signed(ty)) {
            return self.fail(5);
        }
        if value > limit(ty, negative) {
            return self.fail(8);
        }
        self.emit(
            CONST,
            ty,
            if negative { negate(value) } else { value },
            line,
        );
        self.next();
        ty
    }

    fn call(&mut self, index: u64, line: u64, depth: u64) -> u64 {
        if index == FUNCTIONS {
            return self.fail_at(4, line);
        }
        let f = self.function(index);
        if word(f + 16) != self.file && word(f + 56) == 0 {
            return self.fail_at(4, line);
        }
        let argc = word(f + 24);
        let mut n = 0u64;
        self.expect(40);
        while self.error == 0 && self.token.kind != 41 {
            if n == argc {
                return self.fail_at(6, line);
            }
            let ty = (word(f + 32) >> (n * 8)) & 255;
            if self.expr(ty, 1, depth + 1) != ty {
                return self.fail_at(5, line);
            }
            n = n + 1;
            if !self.eat(44) {
                break;
            }
        }
        self.expect(41);
        if n != argc {
            return self.fail_at(6, line);
        }
        let result = word(f + 40);
        self.emit(CALL, result, index, line);
        result
    }

    fn variable(&mut self, p: u64, n: u64, line: u64) -> u64 {
        let s = self.lookup(p, n);
        if s == NO_BINDING {
            return self.fail_at(4, line);
        }
        let ty = word(self.local(s) + 16);
        self.emit(LOAD, ty, s, line);
        ty
    }

    fn primary(&mut self, expected: u64, depth: u64) -> u64 {
        let line = self.token.line;
        if self.eat(40) {
            let ty = self.expr(expected, 1, depth + 1);
            self.expect(41);
            return ty;
        }
        if self.keyword(b"if") {
            return self.conditional(expected, line, depth);
        }
        if self.token.kind == NUMBER {
            return self.literal(expected, false);
        }
        if self.eat(45) {
            if self.token.kind == NUMBER {
                return self.literal(expected, true);
            }
            let ty = self.expr(expected, 6, depth + 1);
            if !signed(ty) {
                return self.fail_at(5, line);
            }
            self.emit(NEG, ty, 0, line);
            return ty;
        }
        if self.eat(33) {
            if self.expr(BOOL, 6, depth + 1) != BOOL {
                return self.fail_at(5, line);
            }
            self.emit(33, BOOL, 0, line);
            return BOOL;
        }
        if self.is(b"true") || self.is(b"false") {
            self.emit(CONST, BOOL, if self.is(b"true") { 1 } else { 0 }, line);
            self.next();
            return BOOL;
        }
        if self.token.kind != IDENT {
            return self.fail(1);
        }
        if (self.is(b"println") || self.is(b"print")) && self.peek() == 33 {
            return self.printing(self.is(b"println"), line, depth);
        }
        let p = self.token.p;
        let n = self.token.n;
        self.identifier();
        if self.eat(PATH) {
            let module = self.resolve(p, n);
            if self.file != self.root
                || module == self.count
                || self.modules & (1u64 << module) == 0
            {
                return self.fail_at(3, line);
            }
            let id = self.find(module, self.token.p, self.token.n);
            self.identifier();
            self.call(id, line, depth)
        } else if self.token.kind == 40 {
            self.call(self.find(self.file, p, n), line, depth)
        } else {
            self.variable(p, n, line)
        }
    }

    fn expr(&mut self, expected: u64, min: u64, depth: u64) -> u64 {
        if self.error != 0 {
            return UNIT;
        }
        if depth >= MAX_DEPTH {
            return self.fail(10);
        }
        let mut ty = self.primary(expected, depth);
        let mut compared = false;
        while self.error == 0 {
            let op = self.token.kind;
            let level = precedence(op);
            if level < min {
                break;
            }
            let line = self.token.line;
            if op == AND || op == OR {
                if ty != BOOL {
                    return self.fail(5);
                }
                self.next();
                // JZ pops the left operand. Only evaluate the right
                // operand if the left did not determine the result.
                if op == OR {
                    self.emit(33, BOOL, 0, line);
                }
                let skip = self.pc;
                self.emit(JZ, BOOL, 0, line);
                if self.expr(BOOL, level + 1, depth + 1) != BOOL {
                    return self.fail_at(5, line);
                }
                let done = self.pc;
                self.emit(JUMP, UNIT, 0, line);
                self.patch(skip);
                self.emit(CONST, BOOL, if op == OR { 1 } else { 0 }, line);
                self.patch(done);
                compared = false;
                continue;
            }
            if compared || ty == UNIT || ty == NEVER || (ty == BOOL && op != EQ && op != NE) {
                return self.fail(5);
            }
            self.next();
            let rhs = self.expr(ty, level + 1, depth + 1);
            if rhs != ty {
                return self.fail_at(5, line);
            }
            self.emit(op, ty, 0, line);
            if level == 3 {
                ty = BOOL;
                compared = true;
            }
        }
        ty
    }
}
