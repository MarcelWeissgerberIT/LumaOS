//! Window descriptors are built in declaration order. References are
//! one-based (zero means absent), never addresses in the source page.
//! A failed evaluation discards the entire scratch page, including edits.
use super::*;

const LIMIT: u64 = 4;
const TEXT_LIMIT: u64 = 24;

fn variable(b: u64, index: u64) -> u64 {
    b + ls::VARS + (index - 1) * ls::VAR_SIZE
}

fn slot(b: u64, index: u64) -> u64 {
    b + ls::VALUES + (index - 1) * ls::SLOT
}

fn lookup(b: u64, name: Span) -> u64 {
    let mut i = 1u64;
    while i <= get(b + ls::VAR_COUNT) {
        if name.is(variable(b, i) + ls::VAR_NAME) {
            return i;
        }
        i = i + 1;
    }
    0
}

fn list_index(b: u64) -> u64 {
    let mut i = 1u64;
    while i <= get(b + ls::VAR_COUNT) {
        if get(variable(b, i) + ls::VAR_TYPE) == ls::LIST {
            return i;
        }
        i = i + 1;
    }
    0
}

// Scan at most one slot, including the mandatory terminator. A missing
// terminator produces an overlong span, rejected before it can be copied.
fn text(p: u64) -> Span {
    let mut end = p;
    while end - p <= TEXT_LIMIT && byte(end) != 0 {
        end = end + 1;
    }
    Span { p, end }
}

fn valid(value: Span, row: bool) -> bool {
    if value.len() > TEXT_LIMIT || value.invalid_byte() != value.end {
        return false;
    }
    let mut visible = false;
    let mut p = value.p;
    while p < value.end {
        if byte(p) == 9 {
            return false;
        }
        visible = visible || byte(p) != 32;
        p = p + 1;
    }
    !row || visible
}

// Never retain suffix bytes from a previous, longer value. In particular
// an appended form field is cleared even in the persistent snapshot.
fn store(value: Span, dst: u64) {
    value.store(dst);
    let mut i = value.len() + 1;
    while i < ls::SLOT {
        put(dst + i, 0);
        i = i + 1;
    }
}

impl Script {
    fn panel_state(&mut self, line: &mut Span, start: u64) -> u64 {
        let b = self.b;
        let i = get(b + ls::VAR_COUNT) + 1;
        if i > LIMIT {
            return ls::E_SIZE;
        }
        let column = line.p - start + 1;
        let mut ty = 0u64;
        let error = self.declaration(line, start, &mut ty);
        if error != ls::OK {
            return error;
        }
        if lookup(b, self.name) != 0 {
            self.column = column;
            return ls::E_NAME;
        }
        if ty == ls::LIST {
            if list_index(b) != 0 || !line.word().is(ptr!(b"[]\0")) {
                return ls::E_TYPE;
            }
        } else {
            let mut initial = EMPTY_VALUE;
            let error = line.literal(ty, &mut initial, true);
            if error != ls::OK {
                return error;
            }
            if ty == ls::TEXT {
                initial.text.store(slot(b, i));
            } else {
                set(slot(b, i), initial.number);
            }
        }
        let v = variable(b, i);
        self.name.store(v + ls::VAR_NAME);
        if i == 1 {
            self.name.store(b + ls::NAME);
        }
        set(v + ls::VAR_TYPE, ty);
        set(b + ls::VAR_COUNT, i);
        ls::OK
    }

    fn panel_button(&mut self, line: &mut Span, start: u64) -> u64 {
        let b = self.b;
        let n = get(b + ls::COUNT);
        let mut action = 0u64;
        let error = self.button_header(line, start, n, &mut action);
        if error != ls::OK {
            return error;
        }
        self.column = line.p - start + 1;
        let target = lookup(b, line.word());
        if target == 0 {
            return ls::E_REF;
        }
        let ty = get(variable(b, target) + ls::VAR_TYPE);
        if (action == ls::APPEND && ty != ls::LIST)
            || (action != ls::APPEND && ty == ls::LIST)
            || (ty == ls::TEXT && action != ls::SET)
        {
            return ls::E_TYPE;
        }
        self.column = line.p - start + 1;
        let mut probe = *line;
        let name = probe.word();
        let mut source = 0u64;
        let mut operand = EMPTY_VALUE;
        if name.identifier(false) {
            source = lookup(b, name);
            if source == 0 {
                return ls::E_REF;
            }
            let expected = if action == ls::APPEND { ls::TEXT } else { ty };
            if get(variable(b, source) + ls::VAR_TYPE) != expected {
                return ls::E_TYPE;
            }
            // The field's display line can appear later in the block.
            self.required_fields = self.required_fields | (1u64 << source);
            *line = probe;
        } else {
            if action == ls::APPEND {
                return ls::E_REF;
            }
            let error = line.literal(ty, &mut operand, true);
            if error != ls::OK {
                return error;
            }
        }
        let key = b + ls::KEYS + n * ls::KEY_SIZE;
        set(key + ls::KEY_OP, action);
        set(key + ls::KEY_VAR, target);
        set(b + ls::COUNT, n + 1);
        let d = b - 4096;
        if get(d + ls::EVENT_OP) == ls::ACT_BUTTON && get(d + ls::EVENT_ARG) == n + 1 {
            self.selected_line = self.line;
            self.operand_slot = source;
            self.value = operand;
        }
        ls::OK
    }

    pub(super) fn panel_statement(&mut self, op: Span, line: &mut Span, start: u64) -> u64 {
        if op.is(ptr!(b"database\0")) {
            if get(self.b + ls::DATABASE) != 0
                || get(self.b + ls::VAR_COUNT) != 0
                || get(self.b + ls::ROLLOVER) != 0
            {
                return ls::E_ORDER;
            }
            self.column = line.p - start + 1;
            if !line.word().is(ptr!(b"local\0")) {
                return ls::E_SYNTAX;
            }
            set(self.b + ls::DATABASE, 1);
            return ls::OK;
        }
        if op.is(ptr!(b"state\0")) {
            return self.panel_state(line, start);
        }
        if op.is(ptr!(b"button\0")) {
            return self.panel_button(line, start);
        }
        self.column = line.p - start + 1;
        if op.is(ptr!(b"when\0")) {
            if self.condition_slot != 0 {
                return ls::E_ORDER;
            }
            let i = lookup(self.b, line.word());
            if i == 0 {
                return ls::E_REF;
            }
            self.condition_slot = i;
            self.column = line.p - start + 1;
            return self.comparison(line, start, get(variable(self.b, i) + ls::VAR_TYPE));
        }
        let view = if op.is(ptr!(b"field\0")) {
            ls::FIELD
        } else if op.is(ptr!(b"list\0")) {
            ls::ROWS
        } else if op.is(ptr!(b"show\0")) {
            ls::SHOW
        } else {
            return ls::E_ORDER;
        };
        let label = line.quoted(32, false);
        if label.len() == 0 {
            return ls::E_LABEL;
        }
        self.column = line.p - start + 1;
        let i = lookup(self.b, line.word());
        if i == 0 {
            return ls::E_REF;
        }
        let v = variable(self.b, i);
        if get(v + ls::VAR_VIEW) != 0 {
            return ls::E_ORDER;
        }
        let ty = get(v + ls::VAR_TYPE);
        if (view == ls::ROWS && ty != ls::LIST) || (view != ls::ROWS && ty == ls::LIST) {
            return ls::E_TYPE;
        }
        set(v + ls::VAR_VIEW, view);
        label.store(v + ls::VAR_LABEL);
        ls::OK
    }

    fn panel_action(&mut self, arg: u64) -> u64 {
        let b = self.b;
        if arg == 0 || arg > get(b + ls::COUNT) {
            return ls::E_BUTTON;
        }
        self.line = self.selected_line;
        let key = b + ls::KEYS + (arg - 1) * ls::KEY_SIZE;
        let action = get(key + ls::KEY_OP);
        let index = get(key + ls::KEY_VAR);
        let dst = slot(b, index);
        let source = self.operand_slot;
        if action == ls::APPEND {
            let n = get(dst);
            if n >= ls::MAX_ROWS {
                return ls::E_FULL;
            }
            let field = slot(b, source);
            let value = text(field);
            if !valid(value, true) {
                return ls::E_FORM;
            }
            store(value, b + ls::ENTRIES + n * ls::SLOT);
            set(dst, n + 1);
            store(EMPTY, field);
        } else if get(variable(b, index) + ls::VAR_TYPE) == ls::TEXT {
            let value = if source == 0 {
                self.value.text
            } else {
                text(slot(b, source))
            };
            store(value, dst);
        } else {
            let value = get(dst);
            let amount = if source == 0 {
                self.value.number
            } else {
                get(slot(b, source))
            };
            let result = match action {
                ls::ADD if amount <= MAX - value => value + amount,
                ls::SUB if amount <= value => value - amount,
                ls::SET => amount,
                _ => return ls::E_RANGE,
            };
            set(dst, result);
        }
        ls::OK
    }

    pub(super) fn panel_finish(&mut self) -> u64 {
        let b = self.b;
        let d = b - 4096;
        let count = get(b + ls::VAR_COUNT);
        let op = get(d + ls::EVENT_OP);
        let arg = get(d + ls::EVENT_ARG);
        let mut i = 1u64;
        let mut interactive = get(b + ls::COUNT) > 0;
        while i <= count {
            let view = get(variable(b, i) + ls::VAR_VIEW);
            if view == 0 {
                return ls::E_ORDER;
            }
            if view != ls::FIELD && self.required_fields & (1u64 << i) != 0 {
                return ls::E_REF;
            }
            interactive = interactive || view != ls::SHOW;
            i = i + 1;
        }
        if count == 0 || !interactive {
            return ls::E_ORDER;
        }
        if op != ls::ACT_RESET {
            let error = restore(b, d, count);
            if error != ls::OK {
                return error;
            }
        }
        if op == ls::ACT_BUTTON || op == ls::ACT_SAVE {
            if op == ls::ACT_SAVE
                && (arg > count || (arg > 0 && get(variable(b, arg) + ls::VAR_VIEW) != ls::FIELD))
            {
                return ls::E_FORM;
            }
            let error = fields(b, d, count);
            if error != ls::OK {
                return error;
            }
            if op == ls::ACT_BUTTON {
                let error = self.panel_action(arg);
                if error != ls::OK {
                    return error;
                }
            }
        } else if op == ls::ACT_REMOVE {
            let error = remove(b, arg);
            if error != ls::OK {
                return error;
            }
        } else if (op != 0 && op != ls::ACT_RESET) || arg != 0 {
            return ls::E_ACTION;
        }
        if self.condition_slot != 0 {
            let p = slot(b, self.condition_slot);
            let matches = if get(variable(b, self.condition_slot) + ls::VAR_TYPE) == ls::TEXT {
                text(p).equals(self.condition.text)
            } else if self.at_most {
                get(p) <= self.condition.number
            } else {
                get(p) >= self.condition.number
            };
            if matches {
                self.message.store(b + ls::MESSAGE);
            }
        }
        ls::OK
    }
}

// HAS_STATE 1 restores the complete snapshot. Values 2..5 restore
// only its first 1..4 slots after EL1 confirms an append-only extension.
fn restore(b: u64, d: u64, count: u64) -> u64 {
    let mode = get(d + ls::HAS_STATE);
    if mode == 0 {
        return ls::OK;
    }
    let prefix = if mode == 1 { count } else { mode - 1 };
    if prefix > count {
        return ls::E_FORM;
    }
    let saved = d + ls::SAVED;
    let mut i = 1u64;
    while i <= prefix {
        let src = saved + (i - 1) * ls::SLOT;
        let dst = slot(b, i);
        let ty = get(variable(b, i) + ls::VAR_TYPE);
        if ty == ls::TEXT {
            let value = text(src);
            if !valid(value, false) {
                return ls::E_FORM;
            }
            store(value, dst);
        } else if ty == ls::INT {
            if get(src) > MAX {
                return ls::E_RANGE;
            }
            set(dst, get(src));
        } else {
            let n = get(src);
            if n > ls::MAX_ROWS {
                return ls::E_ROW;
            }
            let mut j = 0u64;
            while j < n {
                let offset = j * ls::SLOT;
                let value = text(saved + ls::ENTRIES - ls::VALUES + offset);
                if !valid(value, true) {
                    return ls::E_ROW;
                }
                store(value, b + ls::ENTRIES + offset);
                j = j + 1;
            }
            set(dst, n);
        }
        i = i + 1;
    }
    ls::OK
}

fn fields(b: u64, d: u64, count: u64) -> u64 {
    let mut i = 1u64;
    while i <= count {
        let v = variable(b, i);
        if get(v + ls::VAR_VIEW) == ls::FIELD {
            let src = d + ls::INPUTS + (i - 1) * ls::SLOT;
            let n = get(src);
            if n > TEXT_LIMIT {
                return ls::E_FORM;
            }
            let value = Span {
                p: src + 8,
                end: src + 8 + n,
            };
            if get(v + ls::VAR_TYPE) == ls::TEXT {
                if !valid(value, false) {
                    return ls::E_FORM;
                }
                store(value, slot(b, i));
            } else {
                let number = value.number();
                if number > MAX {
                    return ls::E_FORM;
                }
                set(slot(b, i), number);
            }
        }
        i = i + 1;
    }
    ls::OK
}

fn remove(b: u64, row: u64) -> u64 {
    let i = list_index(b);
    if i == 0 {
        return ls::E_ROW;
    }
    let dst = slot(b, i);
    let n = get(dst);
    if row == 0 || row > n {
        return ls::E_ROW;
    }
    let mut j = row;
    while j < n {
        let src = b + ls::ENTRIES + j * ls::SLOT;
        store(text(src), src - ls::SLOT);
        j = j + 1;
    }
    store(EMPTY, b + ls::ENTRIES + (n - 1) * ls::SLOT);
    set(dst, n - 1);
    ls::OK
}
