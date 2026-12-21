//! LumaScript v1 runs in a fresh EL0 planner. Source stays on page 2.
//! Page 1 contains only typed values and bounded UTF-8 strings. The caller
//! discards it on error. No command strings, host calls or loops in scripts.
use super::*;
#[path = "script_panel.rs"]
mod panel;
use crate::script_abi as ls;

const MAX: u64 = 999999;
const INVALID_NUMBER: u64 = MAX + 1;
const DAY: u64 = 86400;

fn blank(c: u64) -> bool {
    c == 32 || c == 9
}

fn digit(c: u64) -> bool {
    c >= 48 && c <= 57
}

struct Span {
    p: u64,
    end: u64,
}
impl crate::lang::Copy for Span {}
const EMPTY: Span = Span { p: 0, end: 0 };

impl Span {
    fn len(self) -> u64 {
        self.end - self.p
    }

    fn equals(self, rhs: Span) -> bool {
        if self.len() != rhs.len() {
            return false;
        }
        let mut i = 0u64;
        while i < self.len() && byte(self.p + i) == byte(rhs.p + i) {
            i = i + 1;
        }
        i == self.len()
    }

    fn is(self, literal: u64) -> bool {
        self.equals(Span {
            p: literal,
            end: literal + string(literal),
        })
    }

    fn store(self, dst: u64) {
        let mut i = 0u64;
        while i < self.len() {
            put(dst + i, byte(self.p + i));
            i = i + 1;
        }
        put(dst + i, 0);
    }

    fn space(&mut self) {
        while self.p < self.end && blank(byte(self.p)) {
            self.p = self.p + 1;
        }
    }

    fn consume(&mut self, c: u64) -> bool {
        if self.p == self.end || byte(self.p) != c {
            return false;
        }
        self.p = self.p + 1;
        true
    }

    fn row(&mut self) -> Span {
        let start = self.p;
        while self.p < self.end && byte(self.p) != 10 && byte(self.p) != 13 {
            self.p = self.p + 1;
        }
        let line = Span {
            p: start,
            end: self.p,
        };
        self.consume(13);
        self.consume(10);
        line
    }

    // Reject malformed scalars and hidden controls even in comments and
    // prose. Tabs are separators only and never part of a quoted label.
    fn invalid_byte(self) -> u64 {
        let mut p = self.p;
        while p < self.end {
            let ch = utf8::decode(p, self.end - p);
            if (!utf8::printable(ch.code) && ch.code != 9)
                || (ch.len == 1 && byte(p) > 127)
                || (ch.code >= 0x200b && ch.code <= 0x200f)
                || ch.code == 0x2028
                || ch.code == 0x2029
                || ch.code == 0xfeff
            {
                return p;
            }
            p = p + ch.len;
        }
        self.end
    }

    fn word(&mut self) -> Span {
        let start = self.p;
        while self.p < self.end && !blank(byte(self.p)) {
            self.p = self.p + 1;
        }
        let token = Span {
            p: start,
            end: self.p,
        };
        self.space();
        token
    }

    // A caption occupies one token. All bytes already form valid UTF-8.
    fn quoted(&mut self, limit: u64, ascii: bool) -> Span {
        if !self.consume(34) {
            return EMPTY;
        }
        let start = self.p;
        let mut visible = false;
        while self.p < self.end && byte(self.p) != 34 {
            let c = byte(self.p);
            if c == 9 || (ascii && c > 126) {
                return EMPTY;
            }
            visible = visible || c != 32;
            self.p = self.p + 1;
        }
        let value = Span {
            p: start,
            end: self.p,
        };
        if !visible
            || value.len() > limit
            || !self.consume(34)
            || (self.p < self.end && !blank(byte(self.p)))
        {
            return EMPTY;
        }
        self.space();
        value
    }

    // State initializers, comparisons and button operands all obey the
    // declared type. No implicit conversions between digits and strings.
    fn literal(&mut self, ty: u64, value: &mut Literal, allow_empty: bool) -> u64 {
        let quoted = self.len() > 0 && byte(self.p) == 34;
        if ty == ls::TEXT {
            if !quoted {
                return ls::E_TYPE;
            }
            if allow_empty && self.len() >= 2 && byte(self.p + 1) == 34 {
                self.p = self.p + 2;
                if self.len() > 0 && !blank(byte(self.p)) {
                    return ls::E_LABEL;
                }
                self.space();
                value.text = EMPTY;
                return ls::OK;
            }
            value.text = self.quoted(24, false);
            if value.text.len() == 0 {
                return ls::E_LABEL;
            }
        } else {
            if quoted {
                return ls::E_TYPE;
            }
            value.number = self.word().number();
            if value.number > MAX {
                return ls::E_VALUE;
            }
        }
        ls::OK
    }

    fn identifier(self, project: bool) -> bool {
        let limit = if project { 15 } else { 12 };
        if self.len() == 0 || self.len() > limit {
            return false;
        }
        let mut p = self.p;
        while p < self.end {
            let c = byte(p);
            if !(c >= 65 && c <= 90
                || c >= 97 && c <= 122
                || c == 95
                || (project && c == 45)
                || ((project || p != self.p) && digit(c)))
            {
                return false;
            }
            p = p + 1;
        }
        true
    }

    fn number(self) -> u64 {
        if self.len() == 0 || self.len() > 6 {
            return INVALID_NUMBER;
        }
        let mut p = self.p;
        let mut n = 0u64;
        while p < self.end {
            let c = byte(p);
            if !digit(c) {
                return INVALID_NUMBER;
            }
            n = n * 10 + c - 48;
            p = p + 1;
        }
        n
    }

    fn time(self, timer: u64) -> u64 {
        if timer == ls::DAILY || timer == ls::WEEKDAYS {
            if self.len() != 5 || byte(self.p + 2) != 58 {
                return DAY;
            }
            let h = Span {
                p: self.p,
                end: self.p + 2,
            }
            .number();
            let m = Span {
                p: self.p + 3,
                end: self.end,
            }
            .number();
            if h >= 24 || m >= 60 {
                return DAY;
            }
            return h * 3600 + m * 60;
        }
        if self.len() < 2 {
            return 0;
        }
        let n = Span {
            p: self.p,
            end: self.end - 1,
        }
        .number();
        if n > MAX {
            return 0;
        }
        let scale = match byte(self.end - 1) {
            115 => 1u64,
            109 => 60,
            104 => 3600,
            100 => DAY,
            119 => DAY * 7,
            _ => 0,
        };
        n * scale
    }
}

struct Literal {
    number: u64,
    text: Span,
}
const EMPTY_VALUE: Literal = Literal {
    number: 0,
    text: EMPTY,
};

struct Script {
    b: u64,
    name: Span,
    value: Literal,
    press: u64,
    condition: Literal,
    at_most: bool,
    message: Span,
    current: u64,
    condition_slot: u64,
    operand_slot: u64,
    required_fields: u64,
    selected_line: u64,
    line: u64,
    column: u64,
    stage: u64,
}

const HEADER: u64 = 0;
const STATE: u64 = 1;
const SHOW: u64 = 2;
const CONDITION: u64 = 3;
const BUTTON: u64 = 4;
const TIMER: u64 = 5;
const ACTION: u64 = 6;
const DONE: u64 = 7;
const PANEL: u64 = 8;

impl Script {
    // Text state is an index into this program's checked literals.
    // Zero denotes the initializer, 1..3 the corresponding button.
    fn selection(&self) -> u64 {
        if self.press == ls::RESTORE {
            self.current
        } else {
            self.press
        }
    }

    fn declaration(&mut self, line: &mut Span, start: u64, result: &mut u64) -> u64 {
        self.column = line.p - start + 1;
        let name = line.p;
        while line.p < line.end && byte(line.p) != 58 && !blank(byte(line.p)) {
            line.p = line.p + 1;
        }
        self.name = Span {
            p: name,
            end: line.p,
        };
        if !self.name.identifier(false) {
            return ls::E_NAME;
        }
        line.space();
        self.column = line.p - start + 1;
        if !line.consume(58) {
            return ls::E_TYPE;
        }
        line.space();
        self.column = line.p - start + 1;
        let ty = line.p;
        while line.p < line.end && byte(line.p) != 61 && !blank(byte(line.p)) {
            line.p = line.p + 1;
        }
        let declared = Span { p: ty, end: line.p };
        *result = if declared.is(ptr!(b"Int\0")) {
            ls::INT
        } else if declared.is(ptr!(b"Text\0")) {
            ls::TEXT
        } else if self.stage == PANEL && declared.is(ptr!(b"List\0")) {
            ls::LIST
        } else {
            return ls::E_TYPE;
        };
        line.space();
        self.column = line.p - start + 1;
        if !line.consume(61) {
            return ls::E_SYNTAX;
        }
        line.space();
        self.column = line.p - start + 1;
        ls::OK
    }

    fn comparison(&mut self, line: &mut Span, start: u64, ty: u64) -> u64 {
        let comparison = line.word();
        self.at_most = comparison.is(ptr!(b"<=\0"));
        let expected = if self.at_most || comparison.is(ptr!(b">=\0")) {
            ls::INT
        } else if comparison.is(ptr!(b"==\0")) {
            ls::TEXT
        } else {
            return ls::E_SYNTAX;
        };
        if ty != expected {
            return ls::E_TYPE;
        }
        self.column = line.p - start + 1;
        let error = line.literal(ty, &mut self.condition, self.stage == PANEL);
        if error != ls::OK {
            return error;
        }
        self.column = line.p - start + 1;
        self.message = line.quoted(32, false);
        if self.message.len() == 0 {
            return ls::E_LABEL;
        }
        ls::OK
    }

    fn button_header(&mut self, line: &mut Span, start: u64, i: u64, kind: &mut u64) -> u64 {
        let panel = self.stage == PANEL;
        let limit = if panel { 4u64 } else { 3u64 };
        let first = self.b
            + if panel {
                ls::KEYS + ls::KEY_LABEL
            } else {
                ls::BUTTONS
            };
        let stride = if panel { ls::KEY_SIZE } else { ls::STRIDE };
        if i >= limit {
            return ls::E_BUTTON;
        }
        self.column = line.p - start + 1;
        let label = line.quoted(32, false);
        if label.len() == 0 {
            return ls::E_LABEL;
        }
        let mut j = 0u64;
        while j < i {
            if label.is(first + j * stride) {
                return ls::E_BUTTON;
            }
            j = j + 1;
        }
        self.column = line.p - start + 1;
        let action = line.word();
        *kind = if action.is(ptr!(b"add\0")) {
            ls::ADD
        } else if action.is(ptr!(b"sub\0")) {
            ls::SUB
        } else if action.is(ptr!(b"set\0")) {
            ls::SET
        } else if panel && action.is(ptr!(b"append\0")) {
            ls::APPEND
        } else {
            return ls::E_ACTION;
        };
        label.store(first + i * stride);
        ls::OK
    }

    fn statement(&mut self, mut line: Span, start: u64) -> u64 {
        let op = line.word();
        let b = self.b;
        match self.stage {
            HEADER => {
                let kind = if op.is(ptr!(b"app\0")) {
                    self.stage = STATE;
                    ls::APP
                } else if op.is(ptr!(b"window\0")) {
                    self.stage = PANEL;
                    ls::RICH
                } else if op.is(ptr!(b"automation\0")) {
                    self.stage = TIMER;
                    ls::AUTOMATION
                } else {
                    return ls::E_SYNTAX;
                };
                self.column = line.p - start + 1;
                let title = line.quoted(32, false);
                if title.len() == 0 {
                    return ls::E_LABEL;
                }
                title.store(b + ls::TITLE);
                set(b + ls::KIND, kind);
            }
            STATE => {
                if !op.is(ptr!(b"state\0")) {
                    return ls::E_ORDER;
                }
                let mut ty = 0u64;
                let error = self.declaration(&mut line, start, &mut ty);
                if error != ls::OK {
                    return error;
                }
                let error = line.literal(ty, &mut self.value, false);
                if error != ls::OK {
                    return error;
                }
                self.name.store(b + ls::NAME);
                set(b + ls::TYPE, ty);
                self.stage = SHOW;
            }
            SHOW | PANEL if op.is(ptr!(b"reset\0")) => {
                if get(b + ls::ROLLOVER) != 0 {
                    return ls::E_ORDER;
                }
                self.column = line.p - start + 1;
                if !line.word().is(ptr!(b"daily\0")) {
                    return ls::E_TIME;
                }
                set(b + ls::ROLLOVER, 1);
            }
            PANEL => {
                let error = self.panel_statement(op, &mut line, start);
                if error != ls::OK {
                    return error;
                }
            }
            SHOW => {
                if !op.is(ptr!(b"show\0")) {
                    return ls::E_ORDER;
                }
                self.column = line.p - start + 1;
                let label = line.quoted(32, false);
                if label.len() == 0 {
                    return ls::E_LABEL;
                }
                label.store(b + ls::LABEL);
                self.column = line.p - start + 1;
                if !self.name.equals(line.word()) {
                    return ls::E_REF;
                }
                self.stage = CONDITION;
            }
            CONDITION if op.is(ptr!(b"when\0")) => {
                self.column = line.p - start + 1;
                if !self.name.equals(line.word()) {
                    return ls::E_REF;
                }
                self.column = line.p - start + 1;
                let ty = get(b + ls::TYPE);
                let error = self.comparison(&mut line, start, ty);
                if error != ls::OK {
                    return error;
                }
                self.stage = BUTTON;
            }
            CONDITION | BUTTON => {
                if !op.is(ptr!(b"button\0")) {
                    return ls::E_ORDER;
                }
                let i = get(b + ls::COUNT);
                let mut kind = 0u64;
                let error = self.button_header(&mut line, start, i, &mut kind);
                if error != ls::OK {
                    return error;
                }
                let ty = get(b + ls::TYPE);
                if ty == ls::TEXT && kind != ls::SET {
                    return ls::E_TYPE;
                }
                self.column = line.p - start + 1;
                if !self.name.equals(line.word()) {
                    return ls::E_REF;
                }
                self.column = line.p - start + 1;
                let mut operand = EMPTY_VALUE;
                let error = line.literal(ty, &mut operand, false);
                if error != ls::OK {
                    return error;
                }
                // Keep a private span only for the selected string. No
                // source address or inactive Text operand leaves EL0.
                if ty == ls::TEXT && self.selection() == i + 1 {
                    self.value.text = operand.text;
                }
                set(b + ls::BUTTON_OP + i * 8, kind);
                set(b + ls::OPERAND + i * 8, operand.number);
                set(b + ls::COUNT, i + 1);
                if self.press == i + 1 {
                    self.selected_line = self.line;
                }
                self.stage = BUTTON;
            }
            TIMER => {
                let timer = if op.is(ptr!(b"in\0")) {
                    ls::ONCE
                } else if op.is(ptr!(b"every\0")) {
                    ls::EVERY
                } else if op.is(ptr!(b"daily\0")) {
                    ls::DAILY
                } else if op.is(ptr!(b"weekdays\0")) {
                    ls::WEEKDAYS
                } else {
                    return ls::E_TIME;
                };
                self.column = line.p - start + 1;
                let seconds = line.word().time(timer);
                if timer == ls::ONCE || timer == ls::EVERY {
                    if seconds < 5 || seconds > 365 * DAY || (timer == ls::EVERY && seconds < 60) {
                        return ls::E_TIME;
                    }
                } else if seconds >= DAY {
                    return ls::E_TIME;
                }
                set(b + ls::TIMER, timer);
                set(b + ls::TIME, seconds);
                self.stage = ACTION;
            }
            ACTION => {
                let action = if op.is(ptr!(b"remind\0")) {
                    ls::REMIND
                } else if op.is(ptr!(b"review\0")) {
                    ls::REVIEW
                } else if op.is(ptr!(b"handoff\0")) {
                    ls::HANDOFF
                } else {
                    return ls::E_ACTION;
                };
                self.column = line.p - start + 1;
                let target = if action == ls::REMIND {
                    let text = line.quoted(48, true);
                    if text.len() == 0 {
                        return ls::E_LABEL;
                    }
                    text
                } else {
                    let project = line.word();
                    if !project.identifier(true) {
                        return ls::E_NAME;
                    }
                    project
                };
                target.store(b + ls::TARGET);
                set(b + ls::ACTION, action);
                self.stage = DONE;
            }
            _ => return ls::E_ORDER,
        }
        if line.len() != 0 {
            self.column = line.p - start + 1;
            return ls::E_SYNTAX;
        }
        ls::OK
    }

    // Dispatch only once, after every line and the closing fence validated.
    fn finish(&mut self) -> u64 {
        let b = self.b;
        self.column = 1;
        if self.stage == PANEL {
            return self.panel_finish();
        }
        if self.stage == DONE {
            return if self.press == 0 {
                ls::OK
            } else {
                ls::E_BUTTON
            };
        }
        if (self.stage != BUTTON && self.stage != CONDITION) || get(b + ls::COUNT) == 0 {
            return ls::E_ORDER;
        }
        let count = get(b + ls::COUNT);
        if self.press != ls::RESTORE && self.press > count {
            return ls::E_BUTTON;
        }
        if get(b + ls::TYPE) == ls::TEXT {
            if self.press != 0 && self.current > count {
                return ls::E_RANGE;
            }
            set(b + ls::VALUE, self.selection());
            self.value.text.store(b + ls::DISPLAY);
            if self.message.len() > 0 && self.value.text.equals(self.condition.text) {
                self.message.store(b + ls::MESSAGE);
            }
            return ls::OK;
        }
        // A button pressed after local midnight applies to the declared
        // initializer, even if the app has stayed open across the date change.
        let fresh = self.current == ls::INITIAL && get(b + ls::ROLLOVER) == 1;
        let mut value = if self.press == 0 || fresh {
            self.value.number
        } else {
            self.current
        };
        if value > MAX {
            return ls::E_RANGE;
        }
        if self.press != 0 && self.press != ls::RESTORE {
            self.line = self.selected_line;
            let index = 8 * (self.press - 1);
            let amount = get(b + ls::OPERAND + index);
            value = match get(b + ls::BUTTON_OP + index) {
                ls::ADD if amount <= MAX - value => value + amount,
                ls::SUB if amount <= value => value - amount,
                ls::SET => amount,
                _ => return ls::E_RANGE,
            };
        }
        set(b + ls::VALUE, value);
        let matches = if self.at_most {
            value <= self.condition.number
        } else {
            value >= self.condition.number
        };
        if self.message.len() > 0 && matches {
            self.message.store(b + ls::MESSAGE);
        }
        ls::OK
    }

    // Locate the entire block before parsing any of it. Track other fences
    // by marker and width so examples inside them always stay inert.
    fn parse(&mut self, p: u64, end: u64) -> u64 {
        let mut document = Span { p, end };
        if document.len() >= 3 && byte(p) == 239 && byte(p + 1) == 187 && byte(p + 2) == 191 {
            document.p = p + 3;
        }
        let mut marker = 0u64;
        let mut width = 0u64;
        let mut opening = 0u64;
        let mut script = false;
        let mut block = EMPTY;
        let mut first_line = 0u64;
        while document.len() > 0 {
            self.line = self.line + 1;
            let mut line = document.row();
            let start = line.p;
            let invalid = line.invalid_byte();
            if invalid != line.end {
                self.column = invalid - start + 1;
                return if script { ls::E_LABEL } else { ls::E_SYNTAX };
            }
            line.space();
            if line.len() == 0 {
                continue;
            }
            let first = byte(line.p);
            if first != 96 && first != 126 {
                continue;
            }
            self.column = line.p - start + 1;
            let mut tail = line;
            while tail.consume(first) {}
            let n = tail.p - line.p;
            if n < 3 {
                continue;
            }
            tail.space();
            let tag = tail.word();
            let mut indent = start;
            while indent < line.p && byte(indent) == 32 {
                indent = indent + 1;
            }
            let top = indent == line.p && self.column <= 4;
            if marker == 0 {
                marker = first;
                width = n;
                opening = self.line;
                script = first == 96 && n == 3 && tag.is(ptr!(b"lumascript\0"));
                if script {
                    if first_line != 0 || !top || tail.len() != 0 {
                        return ls::E_BLOCK;
                    }
                    block.p = document.p;
                    first_line = self.line;
                }
            } else if top && first == marker && n >= width && tag.len() == 0 {
                if script {
                    if n != width {
                        return ls::E_BLOCK;
                    }
                    block.end = start;
                }
                marker = 0;
                script = false;
            } else if script {
                return ls::E_BLOCK;
            }
        }
        if marker != 0 || first_line == 0 {
            self.line = if marker != 0 { opening } else { 1 };
            self.column = 1;
            return ls::E_BLOCK;
        }
        self.line = first_line;
        let mut keyword = 0u64;
        while block.len() > 0 {
            self.line = self.line + 1;
            let mut line = block.row();
            let start = line.p;
            line.space();
            if line.len() == 0 || (line.len() >= 2 && byte(line.p) == 47 && byte(line.p + 1) == 47)
            {
                continue;
            }
            self.column = line.p - start + 1;
            if self.stage == HEADER {
                keyword = line.p - p;
            }
            let error = self.statement(line, start);
            if error != ls::OK {
                return error;
            }
        }
        self.line = self.line + 1;
        let result = self.finish();
        // Keep the extension splice points tied to the exact block that
        // passed the Markdown, type and action checks above.
        if result == ls::OK && get(self.b + ls::KIND) != ls::AUTOMATION {
            set(self.b - 4096 + ls::START_OFFSET, keyword);
            set(self.b - 4096 + ls::END_OFFSET, block.end - p);
        }
        result
    }
}

pub fn evaluate(d: u64) -> u64 {
    let len = get(d + LEN);
    set(d + ls::LINE, 1);
    set(d + ls::COLUMN, 1);
    set(d + ls::START_OFFSET, 0);
    set(d + ls::END_OFFSET, 0);
    if len == 0 || len > 4096 {
        return ls::E_SIZE;
    }
    let mut script = Script {
        b: d + 4096,
        name: EMPTY,
        value: EMPTY_VALUE,
        press: get(d + ls::PRESS),
        condition: EMPTY_VALUE,
        at_most: false,
        message: EMPTY,
        current: get(d + ls::CURRENT),
        condition_slot: 0,
        operand_slot: 0,
        required_fields: 0,
        selected_line: 0,
        line: 0,
        column: 1,
        stage: HEADER,
    };
    let result = script.parse(d + 8192, d + 8192 + len);
    if result != ls::OK {
        set(d + ls::LINE, script.line);
        set(d + ls::COLUMN, script.column);
    }
    result
}
