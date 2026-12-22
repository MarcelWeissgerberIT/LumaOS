//! A single deferred promise chain belongs to the active tab. The interpreter
//! only proposes a request. Confirmation, origin checks, transport and response
//! filtering belong to the browser and the kernel.
use super::*;

const STATUS: u64 = 0;
const PENDING: u64 = 8;
const COUNT: u64 = 16;
const FUNCTIONS: u64 = 24;
pub(super) const GENERATION: u64 = 32;
pub(super) const SIZE: u64 = 40;
const USED: u64 = 48;
const REQUESTS: u64 = 56;
const URL: u64 = 64; // 512 bytes
const STEPS: u64 = 576; // 8 pairs of fulfillment and rejection callbacks
const SLOTS: u64 = 832; // 16 * 48 byte function descriptors
pub(super) const SCRATCH: u64 = 2048;
pub(super) const BODY: u64 = 4096;
const MAX_REQUESTS: u64 = 8;
const MAX_STEPS: u64 = 8;
const FIRST_HANDLER: u64 = FUNC + 16;
// The first half of the review page belongs to browser chrome.
const POST: u64 = 8192 + 2048;
const POST_BYTES: u64 = POST + 8;
pub(super) const TEMP_OPTIONS: u64 = POST + 1040;
const OP: u64 = 704;
const NEXT: u64 = 712;
const LOCALS: u64 = SCRATCH + 1024; // count and up to 24 bindings, beyond JSON scratch
const PACKET_LEN: u64 = WEB_AUTH_BYTES;

pub(super) fn reset(ui: &App) {
    let area = assets::fetch_base(ui);
    wipe(area, area + 8192);
    wipe(area + POST, area + POST + 2048);
}

// A global cancellation can include background tabs. Their handlers must
// not run in the current document or be proposed again on restoration.
pub(super) fn discard(at: u64) {
    set(at + PENDING, 0);
    set(at + COUNT, 0);
    set(at + FUNCTIONS, 0);
    wipe(at + URL, at + BODY);
    wipe(at + POST, at + POST + 2048);
}

pub(super) fn pending(ui: &App) -> bool {
    on(ui) && get(assets::fetch_base(ui) + PENDING) != 0
}

pub(super) fn credential(ui: &App, dst: u64) -> u64 {
    let area = assets::fetch_base(ui);
    let op = get(area + OP);
    if !pending(ui) || (op != 1 && op != 2) {
        return 0;
    }
    copy(dst, area + POST_BYTES, PACKET_LEN);
    (op << 32) | PACKET_LEN
}
pub(super) fn target(ui: &App, dst: u64) -> u64 {
    let area = assets::fetch_base(ui);
    let len = get(area + PENDING);
    if !pending(ui) || get(area + OP) != 0 || len > URL_LIMIT {
        return 0;
    }
    copy(dst, area + URL, len);
    len
}
pub(super) fn post(ui: &App, dst: u64) -> u64 {
    let area = assets::fetch_base(ui);
    if !pending(ui) {
        return 0;
    }
    let meta = get(area + POST);
    let n = meta & MASK;
    if n > 1024 || meta >> 32 > 3 {
        return 0;
    }
    copy(dst, area + POST_BYTES, n);
    meta
}

// Exactly one reply consumes the proposal, including a refusal or cancellation.
// A failed transport cannot provide a body or read a previous one.
pub(super) fn respond(ui: &App, status: u64, src: u64, n: u64) {
    if !pending(ui) {
        return;
    }
    let mut js = engine(ui);
    let at = js.fetch;
    let credential = get(at + OP) != 0;
    set(at + OP, 0);
    set(at + PENDING, 0);
    wipe(at + POST, at + POST + 2048);
    set(at + USED, 0);
    set(at + STATUS, 0);
    set(at + SIZE, 0);
    let generation = get(at + GENERATION) + 1;
    set(at + GENERATION, generation);
    let mut rejected = true;
    let mut value = if credential {
        text(ptr!(b"NotAllowedError"), 15)
    } else {
        text(ptr!(b"TypeError"), 9)
    };
    wipe(at + BODY, at + BODY + 4096);
    if (status == 200
        || status == 201
        || status == 202
        || status == 204
        || status == 400
        || status == 401
        || status == 403
        || status == 404
        || status == 409
        || status == 422
        || status == 500)
        && n <= 4096
        && (n == 0 || src != 0)
    {
        let bom = if n >= 3 && byte(src) == 0xef && byte(src + 1) == 0xbb && byte(src + 2) == 0xbf {
            3u64
        } else {
            0u64
        };
        if n > bom {
            copy(at + BODY, src + bom, n - bom);
        }
        set(at + STATUS, status);
        set(at + SIZE, n - bom);
        if credential {
            if status == 200 {
                let v = js.json();
                if v >= JSON && v < RESPONSE && byte(at + BODY) == 123 {
                    value = v;
                    js.credential_result = v;
                    rejected = false;
                }
            }
        } else {
            value = RESPONSE + generation;
            rejected = false;
        }
    }
    js.settling = true;
    if rejected {
        // catch handlers run in their own frame, never in the paused one.
        wipe(at + LOCALS, at + BODY);
    }
    let mut i = get(at + NEXT);
    while i < get(at + COUNT) && js.err == 0 {
        let step = at + STEPS + i * 16;
        let callback = get(if rejected { step + 8 } else { step });
        if callback != 0 {
            js.resolved = UNDEFINED;
            js.reason = text(ptr!(b"TypeError"), 9);
            value = js.invoke(callback, value, UNDEFINED);
            if get(at + PENDING) != 0 {
                if value != SUSPENDED {
                    js.fail(ERROR);
                }
                // A suspended async function replaced its current handler.
                // A .then that returned a request proceeds to the next one.
                set(at + NEXT, if js.paused { i } else { i + 1 });
                break;
            }
            if value == PROMISED {
                value = js.resolved;
            }
            rejected = value == REJECTED;
            if rejected {
                value = js.reason;
            }
        }
        i = i + 1;
    }
    if rejected && get(at + PENDING) == 0 {
        js.fail(ERROR);
    }
    // Text is copied into the string store. Keep the body only if the
    // document retained a live JSON object/array for a later click.
    let mut retained = false;
    let mut index = 0u64;
    while index < get(ui.d + VARS) {
        let value = get(ui.d + VAR + index * 32 + 16);
        if value >= JSON && value < RESPONSE && ((value - JSON) >> 32) == generation {
            retained = true;
            break;
        }
        index = index + 1;
    }
    if get(at + PENDING) != 0 {
        set(ui.s + SCROLL, 0);
        finish(ui, &mut js);
        return;
    }
    if !retained {
        wipe(at + BODY, at + BODY + 4096);
        set(at + SIZE, 0);
    }
    discard(at);
    set(ui.s + SCROLL, 0);
    finish(ui, &mut js);
}

impl Engine {
    pub(super) fn new_request(&self) -> bool {
        get(self.fetch + PENDING) != 0
    }

    pub(super) fn save_locals(&mut self, first: u64) {
        let n = get(self.d + VARS) - first;
        if n > 24 {
            self.fail(SPACE);
            return;
        }
        let p = self.fetch + LOCALS;
        set(p, n);
        if n != 0 {
            copy(p + 8, self.d + VAR + first * 32, n * 32);
        }
    }

    pub(super) fn restore_locals(&mut self) {
        let p = self.fetch + LOCALS;
        let n = get(p);
        if n == 0 {
            return;
        }
        let first = get(self.d + VARS);
        if n > 24 || first + n > 24 {
            self.fail(SPACE);
            return;
        }
        copy(self.d + VAR + first * 32, p + 8, n * 32);
        set(self.d + VARS, first + n);
        wipe(p, p + 8 + n * 32);
    }

    fn begin_request(&mut self) -> bool {
        let requests = get(self.fetch + REQUESTS);
        if requests >= MAX_REQUESTS {
            self.fail(SPACE);
            return false;
        }
        if self.iterating || get(self.d + TLS_OK) != 1 || self.new_request() {
            self.fail(ERROR);
            return false;
        }
        set(self.fetch + REQUESTS, requests + 1);
        if !self.settling {
            set(self.fetch + COUNT, 0);
            set(self.fetch + FUNCTIONS, 0);
            set(self.fetch + NEXT, 0);
        }
        true
    }

    pub(super) fn auth_proposal(&mut self, op: u64, options: u64) {
        if !self.begin_request() || !self.credential_options(options, op, self.fetch + POST_BYTES) {
            self.fail(ERROR);
            return;
        }
        set(self.fetch + OP, op);
        set(self.fetch + PENDING, PACKET_LEN);
    }

    pub(super) fn proposal(&mut self, url: u64, options: u64) {
        if !self.begin_request()
            || get(self.fetch + PENDING) != 0
            || url < STR
            || size(url) == 0
            || size(url) > URL_LIMIT
        {
            self.fail(ERROR);
            return;
        }
        let body = if options == UNDEFINED {
            0
        } else {
            self.options(options, self.fetch + POST_BYTES)
        };
        if self.err != 0 {
            return;
        }
        set(self.fetch + POST, body);
        copy(self.fetch + URL, url & MASK, size(url));
        set(self.fetch + PENDING, size(url));
    }

    pub(super) fn step(&mut self, success: u64, failure: u64) {
        let count = get(self.fetch + COUNT);
        if count >= MAX_STEPS {
            self.fail(SPACE);
            return;
        }
        let slot = self.fetch + STEPS + count * 16;
        set(slot, success);
        set(slot + 8, failure);
        set(self.fetch + COUNT, count + 1);
    }

    pub(super) fn reserve_handler(&mut self) -> u64 {
        let n = get(self.fetch + FUNCTIONS);
        if n >= 2 * MAX_STEPS {
            self.fail(SPACE);
            return 0;
        }
        set(self.fetch + FUNCTIONS, n + 1);
        FIRST_HANDLER + n
    }

    pub(super) fn handler(&self, value: u64) -> u64 {
        if value < FIRST_HANDLER || value - FIRST_HANDLER >= get(self.fetch + FUNCTIONS) {
            return 0;
        }
        self.fetch + SLOTS + (value - FIRST_HANDLER) * 48
    }

    pub(super) fn valid_response(&self, value: u64) -> bool {
        self.settling && value == RESPONSE + get(self.fetch + GENERATION)
    }

    pub(super) fn status(&mut self, value: u64, ok: bool) -> u64 {
        if !self.valid_response(value) {
            return self.fail(ERROR);
        }
        let code = get(self.fetch + STATUS);
        if !ok {
            ZERO + code
        } else if code >= 200 && code < 300 {
            TRUE
        } else {
            FALSE
        }
    }

    // Reading the body also returns a promise. Only the next continuation
    // sees its fulfillment value. No JS property exposes the backing bytes.
    pub(super) fn consume(&mut self, value: u64, json: bool) -> u64 {
        if !self.valid_response(value) {
            return self.fail(ERROR);
        }
        if get(self.fetch + USED) != 0 {
            self.reason = text(ptr!(b"TypeError"), 9);
            self.resolved = REJECTED;
            return PROMISED;
        }
        self.resolved = if json {
            self.reason = text(ptr!(b"SyntaxError"), 11);
            self.json()
        } else {
            self.plain(self.fetch + BODY, get(self.fetch + SIZE))
        };
        set(self.fetch + USED, 1);
        PROMISED
    }
}
