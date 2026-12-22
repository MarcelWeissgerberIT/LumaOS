//! Top-level functions are immutable source spans, never executable pointers.
//! A call reparses its own span with the caller's remaining fuel and string
//! space. Inline array callbacks can also see their immediate lexical scope.
use super::*;

const BLOCK: u64 = 1;
const EXPRESSION: u64 = 2;
const ACTION: u64 = 3;
const ASYNC: u64 = 4;
const RESUME: u64 = 5;
const MAX_CALLS: u64 = 4;
const MAX_FUNCTIONS: u64 = 16;
const TOP_LEVEL: u64 = 0;
const PROMISE_HANDLER: u64 = 1;
const INLINE: u64 = FUNC + 32; // never exposed as a script value

impl Engine {
    fn parameter(&mut self) -> u64 {
        if !self.valid_name() {
            return self.fail(ERROR);
        }
        let name = self.keep(self.start) | ((self.p - self.start) << 40);
        self.next();
        name
    }

    // Only look ahead far enough for "(a, b) =>" or "a =>". All scanned
    // tokens still cost fuel, including when parsing ordinary expressions.
    pub(super) fn arrow(&mut self) -> bool {
        if self.tok != IDENT && self.tok != 40 {
            return false;
        }
        let start = self.start;
        if self.eat(40) {
            if self.eat(IDENT) && self.eat(44) {
                self.eat(IDENT);
            }
            if !self.eat(41) {
                self.seek(start);
                return false;
            }
        } else {
            self.next();
        }
        let yes = self.tok == ARROW;
        self.seek(start);
        yes
    }

    pub(super) fn function(&mut self, arrow: bool, depth: u64, run: bool) -> u64 {
        self.definition(arrow, depth, run, TOP_LEVEL, false)
    }

    pub(super) fn async_expression(&mut self, depth: u64, run: bool) -> u64 {
        let arrow = !self.named(ptr!(b"function\0"));
        self.definition(arrow, depth, run, TOP_LEVEL, true)
    }

    fn definition(
        &mut self,
        arrow: bool,
        depth: u64,
        run: bool,
        kind: u64,
        asynchronous: bool,
    ) -> u64 {
        if kind == TOP_LEVEL && (depth != 0 || self.level != 0 || self.parsing_body) {
            return self.fail(ERROR);
        }
        let mut a = 0u64;
        let mut b = 0u64;
        if self.eat(40) {
            if self.tok != 41 {
                a = self.parameter();
                if self.eat(44) {
                    b = self.parameter();
                }
            }
            self.need(41);
        } else if arrow {
            a = self.parameter();
        } else {
            return self.fail(ERROR);
        }
        if arrow {
            self.need(ARROW);
        }
        let nested = self.parsing_body;
        self.parsing_body = true;
        // Inline expressions may contain further callbacks. Keep the
        // parser's depth bound even in skipped branches.
        let body_depth = if kind == INLINE { depth + 1 } else { 1 };
        let mut start = self.start;
        let end: u64;
        let mode: u64;
        if asynchronous {
            if a != 0 || self.tok != 123 {
                return self.fail(ERROR);
            }
            self.async_body(false);
            end = self.start;
            mode = ASYNC;
        } else if self.tok == 123 {
            start = self.p;
            end = self.block(body_depth, false);
            mode = BLOCK;
        } else if arrow {
            self.expr(body_depth, 1, false);
            if assignment(self.tok) {
                // A concise handler may be a single write or increment.
                self.seek(start);
                self.action(body_depth, false);
                mode = ACTION;
            } else {
                mode = EXPRESSION;
            }
            end = self.start;
        } else {
            return self.fail(ERROR);
        }
        self.parsing_body = nested;
        if !run || self.err != 0 {
            return ZERO;
        }
        let token: u64;
        let f: u64;
        if kind == INLINE {
            if self.level >= MAX_CALLS {
                return self.fail(SPACE);
            }
            token = INLINE;
            f = self.d + INLINE_FUNCTION + self.level * 48;
        } else if kind == PROMISE_HANDLER {
            token = self.reserve_handler();
            f = self.handler(token);
            if f == 0 {
                return self.fail(SPACE);
            }
        } else {
            let i = get(self.d + FUNCTIONS);
            if i >= MAX_FUNCTIONS {
                return self.fail(SPACE);
            }
            token = FUNC + i;
            f = self.d + FUNCTION + i * 48;
            set(self.d + FUNCTIONS, i + 1);
        }
        set(f, self.keep(start));
        set(f + 8, self.keep(end));
        set(f + 16, mode);
        set(f + 24, a);
        set(f + 32, b);
        token
    }

    pub(super) fn named_function(&mut self, depth: u64, run: bool, asynchronous: bool) {
        if !self.valid_name() {
            self.fail(ERROR);
            return;
        }
        let start = self.start;
        let len = self.p - start;
        self.next();
        let value = self.definition(false, depth, run, TOP_LEVEL, asynchronous);
        if run && self.err == 0 {
            self.declare(start, len, value, false);
        }
    }

    pub(super) fn call(&mut self, f: u64, depth: u64, run: bool) -> u64 {
        self.need(40);
        let mut a = UNDEFINED;
        let mut b = UNDEFINED;
        if self.tok != 41 {
            a = self.expr(depth + 1, 1, run);
            if self.eat(44) {
                b = self.expr(depth + 1, 1, run);
            }
        }
        self.need(41);
        if run && self.err == 0 {
            self.invoke(f, a, b)
        } else {
            ZERO
        }
    }

    fn bind_parameter(&mut self, param: u64, value: u64) {
        if param == 0 || self.err != 0 {
            return;
        }
        let p = self.restore(param & 0x1ffffffff);
        let n = param >> 40;
        if n == 0 || n > 64 || !self.valid_span(p, p + n) {
            self.fail(ERROR);
            return;
        }
        self.declare(p, n, value, false);
    }

    fn callable(&self, value: u64) -> bool {
        value >= FUNC && value - FUNC < get(self.d + FUNCTIONS)
    }

    pub(in super::super) fn dispatch(&mut self, handler: u64, event: u64) {
        self.invoke(handler, event, UNDEFINED);
    }

    pub(in super::super) fn invoke(&mut self, value: u64, a: u64, b: u64) -> u64 {
        let inline = value == INLINE && self.iterating;
        let f = if inline {
            self.d + INLINE_FUNCTION + self.level * 48
        } else if self.callable(value) {
            self.d + FUNCTION + (value - FUNC) * 48
        } else if self.settling {
            self.handler(value)
        } else {
            0
        };
        if f == 0 {
            return self.fail(ERROR);
        }
        if self.level >= MAX_CALLS {
            return self.fail(SPACE);
        }
        let start = self.restore(get(f));
        let end = self.restore(get(f + 8));
        if !self.valid_span(start, end) || !self.tick(8) {
            return self.fail(ERROR);
        }
        let saved_p = self.p;
        let saved_start = self.start;
        let saved_end = self.end;
        let saved_token = self.tok;
        let previous_floor = self.floor;
        let previous_scope = self.scope;
        let previous_awaiting = self.awaiting;
        let vars = get(self.d + VARS);
        if self.level == 0 {
            self.globals = vars;
        }
        self.floor = vars;
        if !inline {
            self.scope = vars;
        }
        self.level = self.level + 1;
        self.result = UNDEFINED;
        let mode = get(f + 16);
        self.awaiting = mode == RESUME;
        if mode == RESUME {
            self.restore_locals();
            self.resume = f;
        }
        let bound = get(self.d + VARS);
        self.bind_parameter(get(f + 24), a);
        self.bind_parameter(get(f + 32), b);
        if mode == RESUME && self.err == 0 {
            set(self.d + VAR + bound * 32 + 24, 1);
        }
        let result = if mode == ASYNC {
            self.end = end;
            self.seek(start);
            self.async_body(true);
            UNDEFINED
        } else if mode == BLOCK || mode == RESUME {
            self.range(start, end);
            self.result
        } else {
            self.end = end;
            self.seek(start);
            let result = if mode == ACTION {
                self.action(1, true)
            } else {
                self.expr(1, 1, true)
            };
            if self.tok != 0 {
                self.fail(ERROR);
            }
            result
        };
        if mode == RESUME && self.paused && result == SUSPENDED {
            self.save_locals(vars);
        }
        set(self.d + VARS, vars);
        self.level = self.level - 1;
        self.floor = previous_floor;
        self.scope = previous_scope;
        self.awaiting = previous_awaiting;
        self.result = UNDEFINED;
        self.returned = false;
        self.p = saved_p;
        self.start = saved_start;
        self.end = saved_end;
        self.tok = if self.err == 0 { saved_token } else { 0 };
        result
    }

    pub(super) fn array_callback(&mut self, depth: u64, run: bool) -> u64 {
        self.callback_value(depth, run, INLINE)
    }

    // An expression such as xs.reduce(fn, ys.map(g)[0]) evaluates g at
    // the same call level as fn. Protect the outer inline source span
    // while evaluating the seed, without consuming another call level.
    pub(super) fn reduce_initial(&mut self, f: u64, depth: u64, run: bool) -> u64 {
        if f != INLINE || !run || self.err != 0 {
            return self.expr(depth + 1, 1, run);
        }
        let p = self.d + INLINE_FUNCTION + self.level * 48;
        let start = get(p);
        let end = get(p + 8);
        let mode = get(p + 16);
        let a = get(p + 24);
        let b = get(p + 32);
        let seed = self.expr(depth + 1, 1, true);
        set(p, start);
        set(p + 8, end);
        set(p + 16, mode);
        set(p + 24, a);
        set(p + 32, b);
        seed
    }

    fn callback_value(&mut self, depth: u64, run: bool, kind: u64) -> u64 {
        if self.named(ptr!(b"function\0")) {
            self.definition(false, depth, run, kind, false)
        } else if self.arrow() {
            self.definition(true, depth, run, kind, false)
        } else {
            let slot = self.binding(run);
            if slot == 0 {
                ZERO
            } else {
                let f = get(slot + 16);
                if self.callable(f)
                    && (kind != INLINE || get(self.d + FUNCTION + (f - FUNC) * 48 + 16) != ASYNC)
                {
                    f
                } else {
                    self.fail(ERROR)
                }
            }
        }
    }

    pub(super) fn request_start(&self) -> bool {
        self.word(ptr!(b"fetch\0")) || self.word(ptr!(b"navigator\0"))
    }

    fn request_arguments(&mut self, depth: u64, run: bool) {
        if self.named(ptr!(b"navigator\0")) {
            self.need(46);
            if !self.named(ptr!(b"credentials\0")) {
                self.fail(ERROR);
                return;
            }
            self.need(46);
            let op = if self.named(ptr!(b"create\0")) {
                1u64
            } else if self.named(ptr!(b"get\0")) {
                2
            } else {
                self.fail(ERROR);
                return;
            };
            self.need(40);
            let options = self.expr(depth + 1, 1, run);
            self.need(41);
            if run && self.err == 0 {
                self.auth_proposal(op, options);
            }
            return;
        }
        if !self.named(ptr!(b"fetch\0")) {
            self.fail(ERROR);
            return;
        }
        self.need(40);
        let url = self.expr(depth + 1, 1, run);
        let options = if self.eat(44) {
            self.expr(depth + 1, 1, run)
        } else {
            UNDEFINED
        };
        self.need(41);
        if run && self.err == 0 {
            self.proposal(url, options);
        }
    }

    fn continuation_span(&mut self, start: u64, end: u64, param: u64, mode: u64) -> u64 {
        let value = self.reserve_handler();
        let f = self.handler(value);
        if f == 0 || !self.valid_span(start, end) {
            return self.fail(ERROR);
        }
        set(f, self.keep(start));
        set(f + 8, self.keep(end));
        set(f + 16, mode);
        set(f + 24, param);
        set(f + 32, 0);
        value
    }

    // Resume at the statement after the new await. Only a top-level
    // const declaration can suspend a second time. No loop or call stack
    // is persisted, and each operation requires a fresh browser decision.
    pub(super) fn suspend(&mut self, name: u64, n: u64, depth: u64, run: bool) {
        if (run && (depth != 0 || self.level != 1 || self.resume == 0)) || (!run && depth > 1) {
            self.fail(ERROR);
            return;
        }
        self.request_arguments(depth, run);
        if self.tok != 59 {
            self.fail(ERROR);
            return;
        }
        if run && self.err == 0 {
            set(self.resume, self.keep(self.p));
            set(self.resume + 24, self.keep(name) | (n << 40));
            self.returned = true;
            self.paused = true;
            self.result = SUSPENDED;
        }
    }

    // Initial const bindings let a handler normalize and validate its
    // options before the first await. Subsequent awaits reuse the same
    // continuation while the optional catch remains on the chain.
    fn async_body(&mut self, run: bool) {
        if self.parsing_chain || self.settling {
            self.fail(ERROR);
            return;
        }
        self.parsing_chain = true;
        self.need(123);
        let guarded = self.named(ptr!(b"try\0"));
        if guarded {
            self.need(123);
        }
        let mut name;
        loop {
            if !self.named(ptr!(b"const\0")) {
                self.fail(ERROR);
                return;
            }
            name = self.parameter();
            self.need(61);
            if self.named(ptr!(b"await\0")) {
                break;
            }
            let value = self.expr(1, 1, run);
            self.need(59);
            if run && self.err == 0 {
                let p = self.restore(name & 0x1ffffffff);
                self.declare(p, name >> 40, value, true);
            }
        }
        self.request_arguments(1, run);
        self.need(59);
        let start = self.start;
        self.awaiting = true;
        while self.err == 0 && self.tok != 0 && self.tok != 125 {
            self.statement(1, false);
        }
        self.awaiting = false;
        let end = self.start;
        self.need(125);
        if run && self.err == 0 {
            let success = self.continuation_span(start, end, name, RESUME);
            self.step(success, 0);
            self.save_locals(self.floor);
        }
        if guarded {
            if !self.named(ptr!(b"catch\0")) {
                self.fail(ERROR);
                return;
            }
            self.need(40);
            let error = self.parameter();
            self.need(41);
            let start = self.p;
            let end = self.block(1, false);
            self.need(125);
            if run && self.err == 0 {
                let failure = self.continuation_span(start, end, error, BLOCK);
                self.step(0, failure);
            }
        }
        self.parsing_chain = false;
    }

    // The entire chain must parse before the page can request a review.
    // Unknown options are rejected before exposing a pending request.
    pub(super) fn chain(&mut self, depth: u64, run: bool) -> u64 {
        if (self.parsing_chain && self.parsing_body && !run) || self.settling {
            // A callback may return a request to the existing chain. This
            // does not allow detached requests or nested promise handlers.
            self.request_arguments(depth, run);
            return SUSPENDED;
        }
        if self.parsing_chain {
            return self.fail(ERROR);
        }
        self.parsing_chain = true;
        self.request_arguments(depth, run);
        let mut steps = 0u64;
        while self.eat(46) {
            let then = self.named(ptr!(b"then\0"));
            if !then && !self.named(ptr!(b"catch\0")) {
                return self.fail(ERROR);
            }
            self.need(40);
            let first = self.callback_value(depth, run, PROMISE_HANDLER);
            let success = if then { first } else { 0 };
            let failure = if !then {
                first
            } else if self.eat(44) {
                self.callback_value(depth, run, PROMISE_HANDLER)
            } else {
                0
            };
            self.need(41);
            if run && self.err == 0 {
                self.step(success, failure);
            }
            steps = steps + 1;
        }
        if steps == 0 {
            self.fail(ERROR);
        }
        self.parsing_chain = false;
        UNDEFINED
    }

    pub(super) fn callback(&mut self, node: u64, event: bool, ready: bool, depth: u64, run: bool) {
        if event {
            self.need(40);
            let name = if ready {
                ptr!(b"DOMContentLoaded\0")
            } else {
                ptr!(b"click\0")
            };
            if self.tok != STRING_TOKEN
                || !same(self.start + 1, self.p - self.start - 2, name, string(name))
            {
                self.fail(ERROR);
                return;
            }
            self.next();
            self.need(44);
        } else {
            self.need(61);
        }
        let handler = if self.named(ptr!(b"async\0")) {
            self.async_expression(depth, run)
        } else if self.named(ptr!(b"function\0")) {
            self.function(false, depth, run)
        } else if self.arrow() {
            self.function(true, depth, run)
        } else {
            let slot = self.binding(run);
            if slot == 0 {
                ZERO
            } else {
                get(slot + 16)
            }
        };
        if event {
            self.need(41);
        }
        if !run || self.err != 0 {
            return;
        }
        if !self.callable(handler) {
            self.fail(ERROR);
            return;
        }
        if ready {
            if self.level != 0 || get(self.d + READY) != 0 {
                self.fail(ERROR);
            } else {
                set(self.d + READY, handler);
            }
            return;
        }
        if node == 0 || get(node + 32) != 1 {
            self.fail(ERROR);
            return;
        }
        // Two listeners preserve registration order. Field 56 records the
        // onclick position so reassignment does not add another listener.
        let first = get(node + 40);
        let second = get(node + 48);
        let assigned = get(node + 56);
        if !event && assigned != 0 {
            set(node + assigned, handler);
            return;
        }
        if event && ((first == handler && assigned != 40) || (second == handler && assigned != 48))
        {
            return;
        }
        let field = if first == 0 { 40u64 } else { 48u64 };
        if second != 0 {
            self.fail(SPACE);
            return;
        }
        set(node + field, handler);
        if !event {
            set(node + 56, field);
        }
    }
}
