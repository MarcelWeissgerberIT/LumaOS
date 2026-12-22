//! Lexer, precedence parser and evaluator.
//! Parse skipped branches in full. Only registered source spans can run.
use super::values::truth;
use super::*;
#[path = "functions.rs"]
mod functions;

fn assignment(op: u64) -> bool {
    op == 61 || op == ADD || op == SUB || op == INC || op == DEC || op == COALESCE_ASSIGN
}

fn nullish(v: u64) -> bool {
    v == NULL || v == UNDEFINED
}

fn digit(c: u64) -> bool {
    c >= 48 && c <= 57
}
fn ident(c: u64) -> bool {
    (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95 || c == 36
}
fn precedence(t: u64) -> u64 {
    match t {
        OR | COALESCE => 1,
        AND => 2,
        EQ | NE | STRICT_EQ | STRICT_NE => 3,
        60 | 62 | LE | GE => 4,
        43 | 45 => 5,
        42 | 47 | 37 => 6,
        _ => 0,
    }
}
impl Engine {
    pub(super) fn seek(&mut self, p: u64) {
        self.p = p;
        self.next();
    }
    fn next(&mut self) {
        self.tok = 0;
        if self.err != 0 {
            return;
        }
        let before = self.p;
        while self.p < self.end {
            let at = self.p;
            let c = byte(at);
            self.p = at + 1;
            if c == 9 || c == 32 || c == 10 || c == 13 {
                continue;
            }
            let b = if self.p < self.end {
                byte(self.p)
            } else {
                0u64
            };
            if c == 47 && b == 47 {
                while self.p < self.end && byte(self.p) != 10 && byte(self.p) != 13 {
                    self.p = self.p + 1;
                }
                continue;
            }
            if c == 47 && b == 42 {
                self.p = self.p + 1;
                while self.p + 1 < self.end && !(byte(self.p) == 42 && byte(self.p + 1) == 47) {
                    self.p = self.p + 1;
                }
                if self.p + 1 >= self.end {
                    self.fail(ERROR);
                    return;
                }
                self.p = self.p + 2;
                continue;
            }
            self.start = at;
            if ident(c) {
                while self.p < self.end && (ident(byte(self.p)) || digit(byte(self.p))) {
                    self.p = self.p + 1;
                }
                if self.p - at > 64 {
                    self.fail(SPACE);
                    return;
                }
                self.tok = IDENT;
            } else if digit(c) {
                while self.p < self.end && digit(byte(self.p)) {
                    self.p = self.p + 1;
                }
                if self.p - at > 10 || (self.p - at > 1 && c == 48) {
                    self.fail(ERROR);
                    return;
                }
                self.tok = NUMBER_TOKEN;
            } else if quote(c) {
                while self.p < self.end && byte(self.p) != c {
                    let k = byte(self.p);
                    if k == 92 {
                        self.p = self.p + 1;
                    }
                    if self.p >= self.end || byte(self.p) < 32 || byte(self.p) == 127 {
                        self.fail(ERROR);
                        return;
                    }
                    if byte(self.p) >= 128 {
                        let scalar = utf8::decode(self.p, self.end - self.p);
                        if scalar.len == 1 || k == 92 {
                            self.fail(ERROR);
                            return;
                        }
                        self.p = self.p + scalar.len;
                    } else {
                        self.p = self.p + 1;
                    }
                }
                if self.p == self.end {
                    self.fail(ERROR);
                    return;
                }
                self.p = self.p + 1;
                self.tok = STRING_TOKEN;
            } else {
                if c < 33 || c > 126 {
                    self.fail(ERROR);
                    return;
                }
                self.tok = if c == 46 && b == 46 && self.p + 1 < self.end && byte(self.p + 1) == 46
                {
                    self.p = self.p + 1;
                    SPREAD
                } else if c == 61 && b == 61 {
                    EQ
                } else if c == 33 && b == 61 {
                    NE
                } else if c == 60 && b == 61 {
                    LE
                } else if c == 62 && b == 61 {
                    GE
                } else if c == 38 && b == 38 {
                    AND
                } else if c == 124 && b == 124 {
                    OR
                } else if c == 63 && b == 46 {
                    OPTIONAL
                } else if c == 63 && b == 63 {
                    COALESCE
                } else if c == 43 && b == 61 {
                    ADD
                } else if c == 45 && b == 61 {
                    SUB
                } else if c == 43 && b == 43 {
                    INC
                } else if c == 45 && b == 45 {
                    DEC
                } else if c == 61 && b == 62 {
                    ARROW
                } else {
                    c
                };
                if self.tok > 255 {
                    self.p = self.p + 1;
                    if (self.tok == EQ || self.tok == NE) && self.p < self.end && byte(self.p) == 61
                    {
                        self.tok = self.tok + 2;
                        self.p = self.p + 1;
                    } else if self.tok == COALESCE && self.p < self.end && byte(self.p) == 61 {
                        self.tok = COALESCE_ASSIGN;
                        self.p = self.p + 1;
                    }
                }
            }
            self.tick(3 + self.p - before);
            return;
        }
        self.start = self.end;
        self.tick(3 + self.p - before);
    }
    fn eat(&mut self, t: u64) -> bool {
        if self.tok != t {
            return false;
        }
        self.next();
        true
    }
    fn need(&mut self, t: u64) {
        if !self.eat(t) {
            self.fail(ERROR);
        }
    }
    fn word(&self, p: u64) -> bool {
        self.tok == IDENT && same(self.start, self.p - self.start, p, string(p))
    }
    fn named(&mut self, p: u64) -> bool {
        if !self.word(p) {
            return false;
        }
        self.next();
        true
    }
    fn valid_name(&self) -> bool {
        self.tok == IDENT
            && !self.word(ptr!(b"document\0"))
            && !self.word(ptr!(b"true\0"))
            && !self.word(ptr!(b"false\0"))
            && !self.word(ptr!(b"null\0"))
            && !self.word(ptr!(b"undefined\0"))
            && !self.word(ptr!(b"function\0"))
            && !self.word(ptr!(b"async\0"))
            && !self.word(ptr!(b"await\0"))
            && !self.word(ptr!(b"fetch\0"))
            && !self.word(ptr!(b"JSON\0"))
            && !self.word(ptr!(b"Array\0"))
            && !self.word(ptr!(b"Object\0"))
            && !self.word(ptr!(b"navigator\0"))
            && !self.word(ptr!(b"PublicKeyCredential\0"))
            && !self.word(ptr!(b"return\0"))
    }
    fn binding(&mut self, run: bool) -> u64 {
        if self.tok != IDENT {
            self.fail(ERROR);
            return 0;
        }
        let slot = if run {
            self.find(self.start, self.p - self.start)
        } else {
            0u64
        };
        self.next();
        if run && slot == 0 {
            self.fail(ERROR);
        }
        slot
    }
    fn reference(&mut self, depth: u64, run: bool) -> u64 {
        self.need(46);
        self.selector(depth, run)
    }
    fn selector(&mut self, depth: u64, run: bool) -> u64 {
        let all = self.named(ptr!(b"querySelectorAll\0"));
        let selector = all || self.named(ptr!(b"querySelector\0"));
        if !selector && !self.named(ptr!(b"getElementById\0")) {
            return self.fail(ERROR);
        }
        self.need(40);
        let id = self.expr(depth + 1, 1, run);
        self.need(41);
        if run && self.err == 0 {
            if selector {
                self.query(id, all)
            } else {
                self.lookup(id)
            }
        } else {
            ZERO
        }
    }
    fn literal_group(&mut self, depth: u64, run: bool, object: bool) -> u64 {
        let first = self.pairs;
        self.next();
        let close = if object { 125u64 } else { 93u64 };
        let mut merge = false;
        while self.err == 0 && self.tok != close {
            if self.eat(SPREAD) {
                let v = self.expr(depth + 1, 1, run);
                if run && self.err == 0 {
                    self.spread(v, object);
                    merge = object;
                }
                if !self.eat(44) {
                    break;
                }
                continue;
            }
            let mut key = UNDEFINED;
            let mut value = UNDEFINED;
            let mut shorthand = false;
            if object {
                if self.tok == IDENT {
                    key = text(self.start, self.p - self.start);
                    self.next();
                    if self.tok == 44 || self.tok == close {
                        shorthand = true;
                        if run {
                            let slot = self.find(key & MASK, size(key));
                            if slot == 0 {
                                return self.fail(ERROR);
                            }
                            value = get(slot + 16);
                        }
                    }
                } else if self.tok == STRING_TOKEN {
                    if run {
                        key = self.literal(self.start + 1, self.p - 1, false);
                    }
                    self.next();
                } else {
                    return self.fail(ERROR);
                }
                if !shorthand {
                    self.need(58);
                }
            }
            if !shorthand {
                value = self.expr(depth + 1, 1, run);
            }
            if run && self.err == 0 {
                self.push_pair(key, value);
            }
            if !self.eat(44) {
                break;
            }
        }
        self.need(close);
        if merge && self.err == 0 {
            self.order_keys(first);
        }
        let value = if run && self.err == 0 {
            self.aggregate(first, object)
        } else {
            ZERO
        };
        self.pairs = first;
        value
    }

    fn atom(&mut self, depth: u64, run: bool) -> u64 {
        let t = self.tok;
        if t == 33 || t == 43 || t == 45 {
            self.next();
            let v = self.expr(depth + 1, 7, run);
            if !run {
                return ZERO;
            }
            if t == 33 {
                return if truth(v) { FALSE } else { TRUE };
            }
            if v > 2 * ZERO {
                return self.fail(ERROR);
            }
            return if t == 45 { 2 * ZERO - v } else { v };
        }
        let mut v = ZERO;
        if self.eat(40) {
            v = self.expr(depth + 1, 1, run);
            self.need(41);
        } else if t == NUMBER_TOKEN {
            let mut i = self.start;
            let mut num = 0u64;
            while i < self.p {
                num = num * 10 + byte(i) - 48;
                i = i + 1;
            }
            if num > ZERO {
                return self.fail(SPACE);
            }
            v = ZERO + num;
            self.next();
        } else if t == STRING_TOKEN {
            if run {
                v = self.literal(self.start + 1, self.p - 1, false);
            }
            self.next();
        } else if t == 96 {
            v = self.template(depth, run);
        } else if t == 123 || t == 91 {
            v = self.literal_group(depth, run, t == 123);
        } else if self.named(ptr!(b"PublicKeyCredential\0")) {
            self.need(46);
            let op = if self.named(ptr!(b"parseCreationOptionsFromJSON\0")) {
                1u64
            } else if self.named(ptr!(b"parseRequestOptionsFromJSON\0")) {
                2
            } else {
                return self.fail(ERROR);
            };
            self.need(40);
            v = self.expr(depth + 1, 1, run);
            self.need(41);
            if run && self.err == 0 && !self.credential_options(v, op, 0) {
                return self.fail(ERROR);
            }
        } else if self.named(ptr!(b"Object\0")) {
            self.need(46);
            let method = if self.named(ptr!(b"keys\0")) {
                KEYS
            } else if self.named(ptr!(b"values\0")) {
                VALUES
            } else if self.named(ptr!(b"entries\0")) {
                ENTRIES
            } else if self.named(ptr!(b"fromEntries\0")) {
                FROM_ENTRIES
            } else if self.named(ptr!(b"hasOwn\0")) {
                HAS_OWN
            } else {
                return self.fail(ERROR);
            };
            self.need(40);
            let arg = self.expr(depth + 1, 1, run);
            let mut key = UNDEFINED;
            if method == HAS_OWN {
                self.need(44);
                key = self.expr(depth + 1, 1, run);
            }
            self.need(41);
            if run && self.err == 0 {
                v = self.object_method(arg, method, key);
            }
        } else if self.named(ptr!(b"Array\0")) {
            self.need(46);
            if !self.named(ptr!(b"isArray\0")) {
                return self.fail(ERROR);
            }
            self.need(40);
            let arg = self.expr(depth + 1, 1, run);
            self.need(41);
            if run && self.err == 0 {
                v = if self.array_value(arg) { TRUE } else { FALSE };
            }
        } else if self.named(ptr!(b"JSON\0")) {
            self.need(46);
            let parse = self.named(ptr!(b"parse\0"));
            if !parse && !self.named(ptr!(b"stringify\0")) {
                return self.fail(ERROR);
            }
            self.need(40);
            let value = self.expr(depth + 1, 1, run);
            self.need(41);
            if run && self.err == 0 {
                v = if parse {
                    self.parse_json(value)
                } else {
                    self.stringify(value)
                };
            }
        } else if self.named(ptr!(b"null\0")) {
            v = NULL;
        } else if self.named(ptr!(b"undefined\0")) {
            v = UNDEFINED;
        } else if self.named(ptr!(b"true\0")) {
            v = TRUE;
        } else if self.named(ptr!(b"false\0")) {
            v = FALSE;
        } else if self.request_start() {
            return self.chain(depth, run);
        } else if self.named(ptr!(b"document\0")) {
            v = self.reference(depth, run);
        } else {
            let slot = self.binding(run);
            if slot != 0 {
                v = get(slot + 16);
            }
        }
        // A nullish optional receiver skips the entire remaining chain,
        // including computed keys and arguments. Parentheses start a new one.
        let mut active = run;
        loop {
            let optional = self.eat(OPTIONAL);
            if optional && active && nullish(v) {
                v = UNDEFINED;
                active = false;
            }
            let run = active;
            if self.tok == 40 {
                let result = self.call(v, depth, run);
                if run {
                    v = result;
                }
                continue;
            }
            if self.eat(91) {
                let key = self.expr(depth + 1, 1, run);
                self.need(93);
                if run && self.err == 0 {
                    v = if dataset(v) {
                        self.data_property(v, key)
                    } else {
                        self.field(v, key)
                    };
                }
                continue;
            }
            if !optional && !self.eat(46) {
                break;
            }
            if !run && self.tok == IDENT {
                let name = self.start;
                self.next();
                if self.method_call() {
                    self.seek(name);
                    self.sequence_method(v, depth, false);
                }
            } else if self.word(ptr!(b"toJSON\0")) && v >= JSON && self.credential_result == v {
                self.next();
                self.eat(OPTIONAL);
                self.need(40);
                self.need(41);
            } else if run && v >= JSON && v < RESPONSE && self.tok == IDENT {
                let name = self.start;
                let key = text(name, self.p - name);
                self.next();
                if self.tok == 40
                    || (self.method_call()
                        && self.array_value(v)
                        && !same(name, size(key), ptr!(b"length"), 6))
                {
                    self.seek(name);
                    v = self.sequence_method(v, depth, run);
                } else {
                    v = self.field(v, key);
                }
            } else if dataset(v) && self.tok == IDENT {
                let key = text(self.start, self.p - self.start);
                self.next();
                v = self.data_property(v, key);
            } else if self.named(ptr!(b"dataset\0")) {
                if self.node(v) == 0 {
                    return ZERO;
                }
                v = DATASET + (v - NODE);
            } else if self.word(ptr!(b"status\0")) || self.word(ptr!(b"ok\0")) {
                if run {
                    v = self.status(v, self.word(ptr!(b"ok\0")));
                }
                self.next();
            } else if self.word(ptr!(b"text\0")) || self.word(ptr!(b"json\0")) {
                let json = self.word(ptr!(b"json\0"));
                self.next();
                self.eat(OPTIONAL);
                if self.eat(40) {
                    self.need(41);
                    if run && self.err == 0 {
                        v = self.consume(v, json);
                    }
                } else if run {
                    return self.fail(ERROR);
                }
            } else if self.named(ptr!(b"textContent\0")) || self.named(ptr!(b"innerText\0")) {
                if run {
                    let node = self.node(v);
                    v = self.content(node);
                }
            } else if class_list(v) {
                v = self.class_call(v, depth, run);
            } else if self.named(ptr!(b"classList\0")) {
                v = self.tokens(v);
            } else if self.word(ptr!(b"id\0")) || self.word(ptr!(b"className\0")) {
                let class = self.word(ptr!(b"className\0"));
                self.next();
                v = self.property_label(v, class);
            } else if self.named(ptr!(b"tagName\0")) {
                v = self.tag_name(v);
            } else if self.named(ptr!(b"addEventListener\0")) {
                let target = self.node(v);
                self.callback(target, true, false, depth, run);
                v = UNDEFINED;
            } else if self.named(ptr!(b"target\0")) || self.named(ptr!(b"currentTarget\0")) {
                if run {
                    v = self.event_target(v);
                }
            } else if self.named(ptr!(b"type\0")) {
                if run {
                    if v < EVENT || v > EVENT + 16 {
                        return self.fail(ERROR);
                    }
                    v = if v == EVENT + 16 {
                        text(ptr!(b"DOMContentLoaded"), 16)
                    } else {
                        text(ptr!(b"click"), 5)
                    };
                }
            } else if self.named(ptr!(b"length\0")) {
                if run {
                    v = if node_list(v) {
                        self.list_entry(v, UNSET, UNDEFINED)
                    } else {
                        self.units(v)
                    };
                }
            } else {
                v = self.sequence_method(v, depth, run);
            }
            // Distinguish an absent optional method from a method that
            // was actually invoked and returned undefined (e.g. [].at(0)).
            if v == UNSET {
                v = UNDEFINED;
                active = false;
            }
        }
        v
    }
    fn event_target(&mut self, event: u64) -> u64 {
        if event < EVENT || event >= EVENT + get(self.d + NODES) {
            return self.fail(ERROR);
        }
        NODE + (event - EVENT)
    }
    fn method_call(&mut self) -> bool {
        if self.tok != OPTIONAL {
            return self.tok == 40;
        }
        let start = self.start;
        self.next();
        let call = self.tok == 40;
        self.seek(start);
        call
    }
    fn method_start(&mut self) {
        self.eat(OPTIONAL);
        self.need(40);
    }
    fn class_op(&self) -> u64 {
        if self.word(ptr!(b"add\0")) {
            CLASS_ADD
        } else if self.word(ptr!(b"remove\0")) {
            CLASS_REMOVE
        } else if self.word(ptr!(b"toggle\0")) {
            CLASS_TOGGLE
        } else if self.word(ptr!(b"contains\0")) {
            CLASS_CONTAINS
        } else {
            0
        }
    }
    fn class_call(&mut self, list: u64, depth: u64, run: bool) -> u64 {
        let op = self.class_op();
        if op == 0 {
            return self.fail(ERROR);
        }
        self.next();
        self.method_start();
        let first = self.expr(depth + 1, 1, run);
        let second = if op != CLASS_CONTAINS && self.eat(44) {
            self.expr(depth + 1, 1, run)
        } else {
            UNSET
        };
        self.need(41);
        if !run || self.err != 0 {
            return UNDEFINED;
        }
        let result = self.update_token(list, op, first, second);
        if op != CLASS_TOGGLE && second != UNSET && self.err == 0 {
            self.update_token(list, op, second, UNSET);
        }
        result
    }
    fn sequence_method(&mut self, v: u64, depth: u64, run: bool) -> u64 {
        let has = self.named(ptr!(b"hasAttribute\0"));
        if has || self.named(ptr!(b"getAttribute\0")) {
            self.method_start();
            let key = self.expr(depth + 1, 1, run);
            self.need(41);
            if !run || self.err != 0 {
                return ZERO;
            }
            return self.data_attribute(v, key, has);
        }
        let matches = self.named(ptr!(b"matches\0"));
        if matches || self.named(ptr!(b"item\0")) {
            self.method_start();
            let arg = self.expr(depth + 1, 1, run);
            self.need(41);
            if !run || self.err != 0 {
                return ZERO;
            }
            return if matches {
                self.element_matches(v, arg)
            } else if arg <= 2 * ZERO {
                self.list_entry(v, arg, NULL)
            } else {
                self.fail(ERROR)
            };
        }
        let method = if self.named(ptr!(b"forEach\0")) {
            FOR_EACH
        } else if self.named(ptr!(b"map\0")) {
            MAP
        } else if self.named(ptr!(b"filter\0")) {
            FILTER
        } else if self.named(ptr!(b"find\0")) {
            FIND
        } else if self.named(ptr!(b"findIndex\0")) {
            FIND_INDEX
        } else if self.named(ptr!(b"some\0")) {
            SOME
        } else if self.named(ptr!(b"every\0")) {
            EVERY
        } else if self.named(ptr!(b"reduce\0")) {
            REDUCE
        } else if self.named(ptr!(b"flatMap\0")) {
            FLAT_MAP
        } else {
            0
        };
        if method != 0 {
            self.method_start();
            let f = self.array_callback(depth, run);
            let initial = if method == REDUCE && self.eat(44) {
                self.reduce_initial(f, depth, run)
            } else {
                UNSET
            };
            self.need(41);
            if !run || self.err != 0 {
                return ZERO;
            }
            let nodes = method == FOR_EACH && node_list(v);
            if !nodes && !self.array_value(v) {
                return self.fail(ERROR);
            }
            let first = self.pairs;
            let outer = self.iterating;
            self.iterating = true;
            let value = if nodes {
                self.visit_nodes(v, f)
            } else {
                self.array_apply(v, method, f, initial)
            };
            self.iterating = outer;
            self.pairs = first;
            return value;
        }
        if self.named(ptr!(b"join\0")) {
            self.method_start();
            let sep = if self.tok == 41 {
                UNDEFINED
            } else {
                self.expr(depth + 1, 1, run)
            };
            self.need(41);
            if !run || self.err != 0 {
                return ZERO;
            }
            if !self.array_value(v) {
                return self.fail(ERROR);
            }
            return self.array_join(v, sep);
        }
        let slice = self.named(ptr!(b"slice\0"));
        if slice || self.named(ptr!(b"split\0")) {
            self.method_start();
            let first = if self.tok == 41 {
                UNDEFINED
            } else {
                self.expr(depth + 1, 1, run)
            };
            let last = if self.eat(44) {
                self.expr(depth + 1, 1, run)
            } else {
                UNDEFINED
            };
            self.need(41);
            if !run || self.err != 0 {
                return ZERO;
            }
            return if slice {
                self.slice(v, first, last, false)
            } else {
                self.split(v, first, last)
            };
        }
        let at = self.named(ptr!(b"at\0"));
        let index = !at && self.named(ptr!(b"indexOf\0"));
        if at || index || self.named(ptr!(b"includes\0")) {
            self.method_start();
            let arg = self.expr(depth + 1, 1, run);
            self.need(41);
            if !run || self.err != 0 {
                return ZERO;
            }
            if v >= STR {
                return if at {
                    self.slice(v, arg, UNDEFINED, true)
                } else if index {
                    self.index_of(v, arg)
                } else {
                    self.matches(v, arg, false, false)
                };
            }
            if !self.array_value(v) {
                return self.fail(ERROR);
            }
            if at {
                if arg > 2 * ZERO {
                    return self.fail(ERROR);
                }
                let mut key = arg;
                if key < ZERO {
                    key = key + self.field(v, text(ptr!(b"length"), 6)) - ZERO;
                }
                return self.field(v, key);
            }
            let pos = self.array_index(v, arg);
            return if index {
                pos
            } else if pos == ZERO - 1 {
                FALSE
            } else {
                TRUE
            };
        }
        let trim = self.named(ptr!(b"trim\0"));
        let upper = !trim && self.named(ptr!(b"toUpperCase\0"));
        if trim || upper || self.named(ptr!(b"toLowerCase\0")) {
            self.method_start();
            self.need(41);
            if !run || self.err != 0 {
                return ZERO;
            }
            return if trim {
                self.trim(v)
            } else {
                self.change_case(v, upper)
            };
        }
        let prefix = self.named(ptr!(b"startsWith\0"));
        let suffix = !prefix && self.named(ptr!(b"endsWith\0"));
        if !prefix && !suffix {
            // A skipped chain still consumes arguments and validates syntax.
            if self.eat(IDENT)
                && (self.eat(OPTIONAL) || !run)
                && (!run || v >= STR || self.array_value(v))
            {
                self.call(UNDEFINED, depth, false);
                return UNSET;
            }
            return self.fail(ERROR);
        }
        self.method_start();
        let needle = self.expr(depth + 1, 1, run);
        self.need(41);
        if run && self.err == 0 {
            self.matches(v, needle, prefix, suffix)
        } else {
            ZERO
        }
    }
    fn expr(&mut self, depth: u64, min_prec: u64, run: bool) -> u64 {
        if self.err != 0 {
            return ZERO;
        }
        if depth > 20 {
            return self.fail(SPACE);
        }
        let mut v = self.atom(depth, run);
        let mut logical = 0u64;
        while self.err == 0 && precedence(self.tok) >= min_prec {
            let op = self.tok;
            // Mixing ?? with && or || requires explicit grouping. Both
            // logical operators stay outside the right operand of ??.
            if op == AND || op == OR || op == COALESCE {
                if logical != 0
                    && ((logical == COALESCE && op != COALESCE)
                        || (logical != COALESCE && op == COALESCE))
                {
                    return self.fail(ERROR);
                }
                logical = op;
            }
            self.next();
            let use_right = run
                && !(op == AND && !truth(v))
                && !(op == OR && truth(v))
                && !(op == COALESCE && !nullish(v));
            let next_prec = if op == COALESCE {
                3
            } else {
                precedence(op) + 1
            };
            let right = self.expr(depth + 1, next_prec, use_right);
            if op == COALESCE {
                if use_right {
                    v = right;
                }
            } else if run {
                v = self.calc(v, op, right);
            }
        }
        if min_prec == 1 && self.eat(63) {
            let yes = truth(v);
            let left = self.expr(depth + 1, 1, run && yes);
            self.need(58);
            let right = self.expr(depth + 1, 1, run && !yes);
            v = if yes { left } else { right };
        }
        v
    }
    fn template(&mut self, depth: u64, run: bool) -> u64 {
        // The token after an interpolation belongs to the literal, so resume
        // scanning at the byte after '}' without lexing through whitespace.
        let mut result = text(self.p, 0);
        while self.err == 0 {
            let from = self.p;
            let mut at = from;
            while at < self.end {
                let c = byte(at);
                if c == 96 || (c == 36 && at + 1 < self.end && byte(at + 1) == 123) {
                    break;
                }
                if c == 92 {
                    at = at + 1;
                }
                at = at + 1;
            }
            if at >= self.end {
                return self.fail(ERROR);
            }
            if !self.tick(at + 1 - from) {
                return ZERO;
            }
            if run && at > from {
                let piece = self.literal(from, at, false);
                result = if size(result) == 0 {
                    piece
                } else {
                    self.calc(result, 43, piece)
                };
            }
            if byte(at) == 96 {
                self.seek(at + 1);
                return result;
            }
            self.seek(at + 2);
            let value = self.expr(depth + 1, 1, run);
            if self.tok != 125 {
                return self.fail(ERROR);
            }
            if run {
                result = self.calc(result, 43, value);
            }
        }
        ZERO
    }
    fn declaration(&mut self, depth: u64, run: bool) {
        let constant = self.word(ptr!(b"const\0"));
        if depth != 0 && self.word(ptr!(b"var\0")) {
            self.fail(ERROR);
            return;
        }
        self.next();
        loop {
            if !self.valid_name() {
                self.fail(ERROR);
                return;
            }
            let name = self.start;
            let n = self.p - name;
            self.next();
            let value = if !constant && self.tok != 61 {
                UNDEFINED
            } else {
                self.need(61);
                if self.named(ptr!(b"async\0")) {
                    self.async_expression(depth, run)
                } else if self.named(ptr!(b"await\0")) {
                    if !self.awaiting {
                        self.fail(ERROR);
                        return;
                    }
                    if self.request_start() {
                        if !constant {
                            self.fail(ERROR);
                            return;
                        }
                        self.suspend(name, n, depth, run);
                        return;
                    }
                    let value = self.expr(depth + 1, 1, run);
                    if run && self.err == 0 {
                        if value != PROMISED {
                            self.fail(ERROR);
                            return;
                        }
                        if self.resolved == REJECTED {
                            self.returned = true;
                            self.result = REJECTED;
                            return;
                        }
                        self.resolved
                    } else {
                        ZERO
                    }
                } else if self.named(ptr!(b"function\0")) {
                    self.function(false, depth, run)
                } else if self.arrow() {
                    self.function(true, depth, run)
                } else {
                    self.expr(depth + 1, 1, run)
                }
            };
            if run && self.err == 0 {
                self.declare(name, n, value, constant);
            }
            if !self.eat(44) {
                break;
            }
        }
    }
    fn action(&mut self, depth: u64, run: bool) -> u64 {
        if self.request_start() {
            return self.chain(depth, run);
        }
        let mut slot = 0u64;
        let mut node = 0u64;
        let mut class_slot = 0u64;
        let mut v = ZERO;
        if self.named(ptr!(b"document\0")) {
            self.need(46);
            if self.named(ptr!(b"addEventListener\0")) {
                self.callback(0, true, true, depth, run);
                return UNDEFINED;
            }
            v = self.selector(depth, run);
        } else {
            slot = self.binding(run);
            if slot != 0 {
                v = get(slot + 16);
            }
        }
        // An indexed write may target a member's text, never the list
        // binding itself. In particular, do not treat list[i] as list.
        if self.eat(91) {
            let key = self.expr(depth + 1, 1, run);
            self.need(93);
            if run && self.err == 0 {
                if !node_list(v) {
                    return self.fail(ERROR);
                }
                v = self.field(v, key);
            }
            slot = 0;
            if self.tok != 46 && self.tok != OPTIONAL {
                return self.fail(ERROR);
            }
        }
        let optional = self.eat(OPTIONAL);
        if self.tok == 40 {
            let active = run && !(optional && nullish(v));
            let result = self.call(v, depth, active);
            return if active { result } else { UNDEFINED };
        }
        if optional {
            if self.named(ptr!(b"classList\0")) {
                self.need(46);
                let active = run && !nullish(v);
                let list = if active { self.tokens(v) } else { ZERO };
                return self.class_call(list, depth, active);
            }
            if !self.named(ptr!(b"addEventListener\0")) {
                return self.fail(ERROR);
            }
            let active = run && !nullish(v);
            let target = if active { self.node(v) } else { 0 };
            self.callback(target, true, false, depth, active);
            return UNDEFINED;
        }
        if self.eat(46) {
            if class_list(v) || (!run && self.class_op() != 0) {
                return self.class_call(v, depth, run);
            }
            if self.word(ptr!(b"forEach\0")) {
                return self.sequence_method(v, depth, run);
            }
            if self.word(ptr!(b"item\0")) {
                v = self.sequence_method(v, depth, run);
                self.need(46);
            }
            if self.named(ptr!(b"target\0")) || self.named(ptr!(b"currentTarget\0")) {
                self.need(46);
                if run {
                    v = self.event_target(v);
                }
            }
            if self.named(ptr!(b"classList\0")) {
                self.need(46);
                let list = if run { self.tokens(v) } else { ZERO };
                return self.class_call(list, depth, run);
            }
            if run && self.err == 0 {
                node = self.node(v);
            }
            if self.named(ptr!(b"onclick\0")) {
                self.callback(node, false, false, depth, run);
                return UNDEFINED;
            }
            if self.named(ptr!(b"addEventListener\0")) {
                self.callback(node, true, false, depth, run);
                return UNDEFINED;
            }
            let class = self.named(ptr!(b"className\0"));
            if !class && !self.named(ptr!(b"textContent\0")) && !self.named(ptr!(b"innerText\0")) {
                self.fail(ERROR);
                return UNDEFINED;
            }
            if class && node != 0 {
                class_slot = self.d + META + (v - NODE) * 16 + 8;
                if self.tok != 61 {
                    v = self.property_label(v, true);
                }
            } else if run && node != 0 && self.tok != 61 {
                v = self.content(node);
            }
        } else if run
            && (slot == 0 || (get(slot + 24) != 0 && !(self.tok == COALESCE_ASSIGN && !nullish(v))))
        {
            self.fail(ERROR);
            return UNDEFINED;
        }
        let op = self.tok;
        if !assignment(op) {
            self.fail(ERROR);
            return UNDEFINED;
        }
        self.next();
        if op == COALESCE_ASSIGN && !nullish(v) {
            self.expr(depth + 1, 1, false);
            return v;
        }
        let mut rhs = if op == INC || op == DEC {
            ZERO + 1
        } else {
            self.expr(depth + 1, 1, run)
        };
        if !run || self.err != 0 {
            return UNDEFINED;
        }
        if op != 61 && op != COALESCE_ASSIGN {
            if (op == INC || op == DEC) && v > 2 * ZERO {
                self.fail(ERROR);
                return UNDEFINED;
            }
            rhs = self.calc(v, if op == INC || op == ADD { 43 } else { 45 }, rhs);
        }
        if self.err != 0 {
            return UNDEFINED;
        }
        if class_slot != 0 {
            self.set_classes(class_slot, rhs);
        } else if node != 0 {
            let result = self.string(rhs);
            if self.err == 0 {
                set(node + 24, result);
            }
        } else if slot != 0 {
            set(slot + 16, rhs);
        } else {
            return self.fail(ERROR);
        }
        // A concise arrow returns the assignment value or, for postfix
        // increments and decrements, the value before the write.
        if op == INC || op == DEC {
            v
        } else {
            rhs
        }
    }
    fn simple(&mut self, depth: u64, run: bool) {
        if self.word(ptr!(b"let\0")) || self.word(ptr!(b"const\0")) || self.word(ptr!(b"var\0")) {
            self.declaration(depth, run);
        } else {
            self.action(depth, run);
        }
    }
    fn block(&mut self, depth: u64, run: bool) -> u64 {
        let vars = get(self.d + VARS);
        self.need(123);
        while self.err == 0 && self.tok != 0 && self.tok != 125 {
            self.statement(depth, run);
        }
        let end = self.start;
        self.need(125);
        set(self.d + VARS, vars);
        end
    }
    // Keep the iteration variable local. Even an empty or skipped loop
    // must parse the body once, without any writes or event bindings.
    fn for_of(&mut self, depth: u64, run: bool, name: u64, n: u64, constant: bool) {
        let sequence = self.expr(depth + 1, 1, run);
        self.need(41);
        let body = self.start;
        let vars = get(self.d + VARS);
        let mut cursor = 0u64;
        let mut item = if run && self.err == 0 {
            self.next_item(sequence, &mut cursor)
        } else {
            UNSET
        };
        if item == UNSET && self.err == 0 {
            self.block(depth + 1, false);
        }
        while item != UNSET && self.err == 0 {
            self.declare(name, n, item, constant);
            self.block(depth + 1, true);
            set(self.d + VARS, vars);
            if self.returned || self.err != 0 {
                break;
            }
            item = self.next_item(sequence, &mut cursor);
            if item != UNSET && self.err == 0 {
                self.seek(body);
            }
        }
    }
    fn repeat(&mut self, depth: u64, run: bool, classic: bool) {
        let vars = get(self.d + VARS);
        self.need(40);
        if classic {
            if self.word(ptr!(b"const\0")) || self.word(ptr!(b"let\0")) {
                let first = self.start;
                let constant = self.word(ptr!(b"const\0"));
                self.next();
                if self.valid_name() {
                    let name = self.start;
                    let n = self.p - name;
                    self.next();
                    if self.named(ptr!(b"of\0")) {
                        self.for_of(depth, run, name, n, constant);
                        return;
                    }
                }
                self.seek(first);
            }
            if self.tok != 59 {
                self.simple(depth + 1, run);
            }
            self.need(59);
        }
        let condition = self.start;
        while self.err == 0 {
            let yes = if classic && self.tok == 59 {
                true
            } else {
                truth(self.expr(depth + 1, 1, run))
            };
            let mut update = 0u64;
            if classic {
                self.need(59);
                if self.tok != 41 {
                    update = self.start;
                    self.action(depth + 1, false);
                }
            }
            self.need(41);
            self.block(depth + 1, run && yes);
            if !run || !yes || self.returned || self.err != 0 {
                break;
            }
            if update != 0 {
                self.seek(update);
                self.action(depth + 1, true);
                self.need(41);
            }
            self.seek(condition);
        }
        set(self.d + VARS, vars);
    }
    pub(super) fn statement(&mut self, depth: u64, run: bool) {
        if self.err != 0 {
            return;
        }
        if depth > 12 {
            self.fail(SPACE);
            return;
        }
        let run = run && !self.returned;
        if self.eat(59) {
            return;
        }
        if self.named(ptr!(b"async\0")) {
            if !self.named(ptr!(b"function\0")) {
                self.fail(ERROR);
                return;
            }
            self.named_function(depth, run, true);
        } else if self.named(ptr!(b"function\0")) {
            self.named_function(depth, run, false);
        } else if self.named(ptr!(b"throw\0")) {
            let reason = self.expr(depth + 1, 1, run);
            if self.tok != 0 && self.tok != 125 {
                self.need(59);
            }
            if run {
                if !self.settling || reason < STR {
                    self.fail(ERROR);
                    return;
                }
                self.returned = true;
                self.reason = reason;
                self.result = REJECTED;
            }
        } else if self.named(ptr!(b"return\0")) {
            if self.level == 0 && !self.parsing_body {
                self.fail(ERROR);
                return;
            }
            let value = if self.tok == 59 || self.tok == 125 || self.tok == 0 {
                UNDEFINED
            } else {
                self.expr(depth + 1, 1, run)
            };
            if self.tok != 0 && self.tok != 125 {
                self.need(59);
            }
            if run {
                self.returned = true;
                self.result = value;
            }
        } else if self.tok == 123 {
            self.block(depth + 1, run);
        } else if self.named(ptr!(b"if\0")) {
            self.need(40);
            let yes = truth(self.expr(depth + 1, 1, run));
            self.need(41);
            self.block(depth + 1, run && yes);
            if self.named(ptr!(b"else\0")) {
                if self.word(ptr!(b"if\0")) {
                    self.statement(depth + 1, run && !yes);
                } else {
                    self.block(depth + 1, run && !yes);
                }
            }
        } else if self.named(ptr!(b"while\0")) {
            self.repeat(depth, run, false);
        } else if self.named(ptr!(b"for\0")) {
            self.repeat(depth, run, true);
        } else {
            self.simple(depth, run);
            if self.tok != 0 && self.tok != 125 {
                self.need(59);
            }
        }
    }
}
