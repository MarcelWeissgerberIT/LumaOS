//! All app requests for actions pass through this service.
//! The caller knows the sender, window geometry and active document.
//! Apps cannot impersonate another app or pass a pointer.
use super::*;
use crate::memory::{byte, put, read, write};
use crate::script_abi as ls;
use crate::{agent, lumafs, pulse_resources, tasks};
fn val(a: u64) -> u64 {
    unsafe { read(a) }
}
fn set(a: u64, v: u64) {
    unsafe {
        write(a, v);
    }
}
fn string(p: u64, src: u64) {
    let mut n = 0u64;
    unsafe {
        while n < 15 && byte(src + n) != 0 {
            put(p + n, byte(src + n));
            n = n + 1;
        }
        put(p + n, 0);
    }
}
fn name_at(p: u64, id: u64) {
    let n = lumafs::name(id, p, 15);
    unsafe {
        put(p + if n > 15 { 0u64 } else { n }, 0);
    }
}
fn enabled(b: bool) -> u64 {
    if b {
        1u64
    } else {
        0u64
    }
}
impl Window {
    pub(super) fn send(&mut self, ev: u64, a: u64, b: u64, focused: bool, free: u64) -> u64 {
        if self.failed || self.stopped() {
            return 0;
        }
        self.header(ev, a, b, focused, free);
        self.run_event(ev)
    }
    pub(super) fn header(&self, ev: u64, a: u64, b: u64, focused: bool, free: u64) {
        let d = self.proc.page(0);
        set(d + EVENT, ev);
        set(d + LANGUAGE, crate::language_id());
        set(d + WIDTH_IN, self.w);
        set(d + HEIGHT_IN, self.h);
        set(d + A, a);
        set(d + B, b);
        set(d + ACTIVE, enabled(focused));
        set(d + FREE, free);
        set(d + ONLINE, enabled(lumafs::persistent()));
        set(d + NETWORK, crate::browser::network());
        if self.proc.mode() == WEB_PROCESS {
            set(d + WEB_COOKIES, enabled(crate::net::has_cookies()));
        }
        set(d + IS_SEALED, enabled(lumafs::encrypted()));
        set(d + OP, 0);
        set(d + NPAINT, 0);
    }
    fn command_limit(&self) -> u64 {
        // Only a browser owns the additional private scratch pages.
        if self.proc.mode() == WEB_PROCESS && val(self.proc.page(0) + EVENT) == DRAW {
            WEB_MAX_CMDS
        } else {
            MAX_CMDS
        }
    }
    fn command(&self, i: u64) -> u64 {
        let page = if i < MAX_CMDS {
            5 + (i >> 5)
        } else {
            WEB_PAINT + ((i - MAX_CMDS) >> 5)
        };
        self.proc.page(page) + (i & 31) * CMD_BYTES
    }
    pub(super) fn control_at(&self, x: u64, y: u64) -> u64 {
        if self.failed || self.stopped() {
            return 0;
        }
        let mut i = val(self.proc.page(0) + NPAINT);
        if i > self.command_limit() {
            return 0;
        }
        while i > 0 {
            i = i - 1;
            let at = self.command(i);
            let header = val(at);
            if header & 65535 == CONTROL {
                let arg = val(at + 16);
                if inside(
                    x,
                    y,
                    (header >> 16) & 65535,
                    (header >> 32) & 65535,
                    arg & 65535,
                    (arg >> 16) & 65535,
                ) {
                    return i + 1;
                }
            }
        }
        0
    }
    pub(super) fn content(&self, hover: u64) {
        let d = self.proc.page(0);
        if self.failed {
            label!(self.x + 22, self.y + 98, PEACH, desktop::APP_STOPPED.ptr());
            return;
        }
        let count = val(d + NPAINT);
        if count > self.command_limit() {
            return;
        }
        let mut i = 0u64;
        while i < count {
            let at = self.command(i);
            let header = val(at);
            let x = (header >> 16) & 65535;
            let y = (header >> 32) & 65535;
            let c = val(at + 8) & 0xffffff;
            let arg = val(at + 16);
            let left = self.x + x;
            let top = self.y + y;
            if x >= 4 && y >= 58 && x < self.w - 4 && y + 19 <= self.h - 6 {
                let avail = self.w - x - 4;
                match header & 65535 {
                    LABEL => {
                        if arg <= TEXT_BYTES {
                            fixed(left, top, at + 24, arg, c, avail);
                        }
                    }
                    CAPTION | CENTER | HEADING => {
                        let n = arg & 65535;
                        let area = arg >> 16;
                        let big = header & 65535 == HEADING;
                        if n <= TEXT_BYTES && (!big || (y >= 60 && y + 33 <= self.h - 6)) {
                            let pixels = width(at + 24, n, big);
                            if header & 65535 == CENTER {
                                if area <= avail && area >= pixels {
                                    words(left + ((area - pixels) >> 1), top, at + 24, n, c, false);
                                }
                            } else if pixels <= avail {
                                words(left, top, at + 24, n, c, big);
                            } else {
                                fixed(left, top, at + 24, n, c, avail);
                            }
                        }
                    }
                    SMALL | STRONG => {
                        let n = arg & 65535;
                        let style = if header & 65535 == SMALL {
                            DETAIL
                        } else {
                            BOLD
                        };
                        if n <= TEXT_BYTES && measure(at + 24, n, style) <= avail {
                            styled(left, top, at + 24, n, c, style);
                        }
                    }
                    WEB_BITMAP => {
                        let w = arg & 65535;
                        let h = (arg >> 16) & 65535;
                        let offset = arg >> 32;
                        // Only the three bounded, private bitmap areas are
                        // readable. No guest address reaches the compositor.
                        if self.proc.mode() == WEB_PROCESS
                            && c < 3
                            && w > 0
                            && w <= avail
                            && h > 0
                            && y >= 149
                            && y + h <= self.h - 60
                            && offset + w * h <= 65536
                        {
                            let page = WEB_EXTRA + c * WEB_SLOT + WEB_PIXELS;
                            crate::paint::bitmap(&self.proc, page, offset, left, top, w, h);
                        }
                    }
                    PULSE_CHART => {
                        let w = arg & 65535;
                        let h = (arg >> 16) & 65535;
                        let series = arg >> 32;
                        if self.proc.mode() == SYSTEM_APP
                            && val(self.proc.page(1)) == PULSE_TAB
                            && w >= 70
                            && w <= avail
                            && w <= 1200
                            && h >= 18
                            && h <= 160
                            && y + h <= self.h - 6
                            && series < 7
                        {
                            crate::paint::chart(left, top, w, h, c, series);
                        }
                    }
                    LANDSCAPE => {
                        let w = arg & 65535;
                        let h = (arg >> 16) & 65535;
                        if w >= 100
                            && w <= avail
                            && h >= 60
                            && h <= 200
                            && y + h <= self.h - 6
                            && arg >> 32 <= 1
                        {
                            preview(left, top, w, h, arg >> 32 == 1);
                        }
                    }
                    TILE => {
                        let size = arg & 65535;
                        let icon = arg >> 16;
                        if size >= 16
                            && size <= 56
                            && size <= avail
                            && y + size <= self.h - 6
                            && icon >= 1
                            && (icon <= WEB || icon == FLY_ICON)
                        {
                            tile(left, top, size, icon);
                        }
                    }
                    EMBLEM => {
                        if avail >= 24 && y + 24 <= self.h - 6 && arg <= WEB {
                            emblem(left, top, arg, c);
                        }
                    }
                    PANEL | CONTROL => {
                        let w = arg & 65535;
                        let h = (arg >> 16) & 65535;
                        let r = arg >> 32;
                        if w <= avail && y + h <= self.h - 6 && r <= 20 && r * 2 <= w && r * 2 <= h
                        {
                            let hilite = header & 65535 == CONTROL && hover == i + 1;
                            panel(
                                left,
                                top,
                                w,
                                h,
                                r,
                                if hilite { mix(c, 0x135e68, 38) } else { c },
                            );
                        }
                    }
                    NUMBER => {
                        let mut n = arg;
                        let mut need = 12u64;
                        while n >= 10 {
                            n = div(n, 10);
                            need = need + 12;
                        }
                        if need <= avail {
                            number(left, top, arg, c);
                        }
                    }
                    _ => {}
                }
            }
            i = i + 1;
        }
    }
}
impl Desktop {
    pub(super) fn home(&mut self, free: u64) {
        let n = crate::browser::home(&self.web.proc);
        self.web.send(LOAD, n, LOCAL_PAGE, false, free);
    }
    pub(super) fn load(&mut self, id: u64) -> bool {
        self.load_at(id, 0, false)
    }
    pub(super) fn open_script_source(
        &mut self,
        file: u64,
        frames: &mut Frames,
        kernel: u64,
    ) -> bool {
        if !self.start_window(NOTES, frames, kernel, true) {
            return false;
        }
        let dirty = val(self.notes.proc.page(0) + UNSAVED) != 0;
        if self.notes.failed || (dirty && self.document != file) {
            return false;
        }
        if !dirty && !self.load(file) {
            return false;
        }
        self.raise(NOTES);
        true
    }
    fn load_at(&mut self, id: u64, offset: u64, flow: bool) -> bool {
        if self.notes.failed || self.notes.stopped() {
            return false;
        }
        let page = self.notes.proc.page(2);
        // Keep the existing document if the read result is invalid.
        let temp = self.notes.proc.page(4);
        let size = if id == 0 { 0u64 } else { lumafs::size(id) };
        // A handoff from Files or LumaFLY reads into the editor's process.
        let previous = pulse_resources::enter(self.notes.proc.mode());
        let mut complete = true;
        let len = if id == 0 {
            if lumafs::persistent() {
                lumafs::load_note(temp, 4096)
            } else {
                0u64
            }
        } else if size > 4096 && offset < size {
            let count = if size - offset > 4096 {
                4096u64
            } else {
                size - offset
            };
            let got = lumafs::read_at(id, temp, count, offset);
            complete = got == count;
            got
        } else {
            lumafs::read_file(id, temp, 4096)
        };
        pulse_resources::leave(previous);
        if !complete || len > 4096 {
            return false;
        }
        let mut i = 0u64;
        while i < 4096 {
            unsafe {
                let c = if i < len { byte(temp + i) } else { 0u64 };
                put(
                    page + i,
                    if size > 4096 && c != 10 && (c < 32 || c > 126) {
                        46
                    } else {
                        c
                    },
                );
                put(temp + i, 0);
            }
            i = i + 1;
        }
        self.document = id;
        self.offset = offset;
        // LOAD chooses the editor position using the new file's extension.
        self.prepare(NOTES);
        set(self.notes.proc.page(0) + DOCUMENT_SIZE, size);
        set(self.notes.proc.page(0) + DOCUMENT_OFFSET, offset);
        self.notes
            .send(LOAD, len, if flow { LUMAFLY } else { 0 }, false, 0);
        say!(b"WM LOAD bytes=\0");
        crate::hex(len);
        crate::newline();
        !self.notes.failed
    }
    fn load_html(&mut self, id: u64, new_tab: bool) -> bool {
        if self.web.stopped()
            || self.web.failed
            || (new_tab && self.web.send(FLOW_TAB, 1, 0, false, 0) != FLOW_TAB)
        {
            return false;
        }
        let previous = pulse_resources::enter(self.web.proc.mode());
        let bytes = crate::browser::file(&self.web.proc, id);
        pulse_resources::leave(previous);
        if bytes > BODY_LIMIT {
            if new_tab {
                self.web.send(FLOW_TAB, 0, 0, false, 0);
            }
            return false;
        }
        set(self.web.proc.page(0) + TLS_OK, 0);
        self.web.send(LOAD, bytes, LOCAL_FILE, false, 0);
        !self.web.failed
    }
    // Called synchronously after a foreground request. Only the agent's
    // verified result can supply these IDs, never a request from an app.
    fn show_flow(&mut self, target: u64, frames: &mut Frames, kernel: u64) -> bool {
        let folder = target & 255;
        let note = (target >> 8) & 255;
        let web = target >> 16;
        if !lumafs::encrypted()
            || folder == 0
            || !lumafs::is_dir(folder)
            || lumafs::parent(folder) != 0
            || lumafs::parent(note) != folder
            || lumafs::is_dir(note)
            || lumafs::size(note) > 4096
            || (web != 0
                && (web > 255
                    || lumafs::parent(web) != folder
                    || !crate::browser::html_file(web)
                    || lumafs::is_dir(web)))
        {
            say!(b"WM FLOW INVALID\r\n\0");
            return false;
        }
        self.drag = NONE;
        let mut complete = true;
        if self.start_window(FILES, frames, kernel, true)
            && !self.files.failed
            && val(self.files.proc.page(0) + MODAL) == 0
        {
            self.folder = folder;
            self.prepare(FILES);
            self.files.send(REPLY, 1, 1, false, frames.free);
            if !self.files.failed {
                self.snap(FILES, true);
                self.raise(FILES);
            }
        } else {
            say!(b"WM FLOW KEEP FILES\r\n\0");
            complete = false;
        }
        if self.start_window(NOTES, frames, kernel, true)
            && !self.notes.failed
            && val(self.notes.proc.page(0) + UNSAVED) == 0
            && self.load_at(note, 0, true)
        {
            self.snap(NOTES, false);
            self.raise(NOTES);
        } else {
            say!(b"WM FLOW KEEP NOTES\r\n\0");
            complete = false;
        }
        if web != 0 {
            if self.start_window(WEB, frames, kernel, true) && self.load_html(web, true) {
                self.snap(WEB, true);
                self.raise(WEB);
                say!(b"WM FLOW WEB\r\n\0");
            } else {
                say!(b"WM FLOW KEEP WEB\r\n\0");
                complete = false;
            }
        }
        if complete && !self.files.failed {
            // Hide the launcher behind the pair. F5 restores the same session and receipt.
            self.hide(LUMA);
            say!(b"WM FLOW READY\r\n\0");
            true
        } else {
            self.raise(LUMA);
            say!(b"WM FLOW PARTIAL\r\n\0");
            false
        }
    }
    pub(super) fn pulse_visible(&self) -> bool {
        self.system.order != 0
            && self.system.desk == self.desk
            && !self.system.failed
            && val(self.system.proc.page(1)) == PULSE_TAB
    }
    pub(super) fn open_pulse(&mut self, free: u64) {
        self.open_panel(free, OPEN_PULSE);
    }
    fn open_panel(&mut self, free: u64, panel: u64) {
        // Open the monitor with all columns on its first direct launch.
        // Keep any placement, snap or size the user has chosen.
        if self.system.order == 0
            && self.system.x == 575
            && self.system.y == 133
            && self.system.w == 584
            && self.system.h == 403
        {
            self.system.x = 200;
            self.system.y = 72;
            self.system.w = 960;
            self.system.h = 600;
        }
        self.raise(SYSTEM_APP);
        self.system.send(SHOW_INFO, PULSE_TAB, panel, true, free);
        say!(b"WM PULSE\r\n\0");
    }
    pub(super) fn prepare(&self, id: u64) {
        if self.window(id).stopped() {
            return;
        }
        if id == SYSTEM_APP {
            use crate::lumadb as db;
            let d = self.system.proc.page(0);
            if self.pulse_visible() {
                crate::pulse::project(d);
                self.project_controls(d);
            }
            set(
                d + APPEARANCE,
                self.appearance | if has_evening() { 4 } else { 0 },
            );
            let state = match db::status() {
                // A completely used allocation may still grow on an expanded volume.
                db::OK if db::full() => DB_FULL,
                db::OK if db::recovered() => DB_RECOVERED,
                db::OK => DB_READY,
                db::OFFLINE => DB_OFFLINE,
                _ => DB_DAMAGED,
            };
            let readable = state == DB_READY || state == DB_RECOVERED || state == DB_FULL;
            set(d + DB_STATE, state);
            set(d + DB_COUNT, if readable { db::count() } else { 0 });
            set(d + DB_CAPACITY, if readable { db::capacity() } else { 0 });
        }
        if id == LUMA {
            agent::fly_view(self.agent.proc.page(0));
            set(
                self.agent.proc.page(0) + FLY_PULSE,
                crate::pulse_watch::pending(),
            );
            set(self.agent.proc.page(0) + JOB, agent::job());
            set(self.agent.proc.page(0) + PROGRESS, agent::progress());
            set(self.agent.proc.page(0) + IS_GGUF, crate::program::gguf());
        } else if id == NOTES {
            let name = self.notes.proc.page(0) + NAME;
            self.prepare_project();
            if self.document == 0 {
                string(name, lumafs::built_in_note().name);
            } else {
                name_at(name, self.document);
            }
        } else if id == FILES {
            let d = self.files.proc.page(0);
            let list = self.files.proc.page(3);
            let online = lumafs::persistent();
            let count = if online {
                lumafs::count(self.folder)
            } else {
                0u64
            };
            set(d + CLIP, self.clip);
            if self.clip != 0 && online {
                name_at(d + NAME + 32, self.source);
            }
            if self.folder == 0 {
                string(d + NAME, desktop::MY_FILES.addr());
                let note = lumafs::built_in_note();
                string(list, note.name);
                set(list + 16, 0);
                set(
                    list + 24,
                    if online {
                        lumafs::file_length(note.name, note.len)
                    } else {
                        0
                    },
                );
            } else {
                if online {
                    name_at(d + NAME, self.folder);
                }
                string(list, b"..\0" as *const _ as u64);
                set(list + 16, 1);
            }
            let mut i = 0u64;
            while i < count && i < 126 {
                let node = lumafs::item(self.folder, i);
                let row = list + (i + 1) * ITEM_BYTES;
                name_at(row, node);
                set(row + 16, enabled(lumafs::is_dir(node)));
                set(row + 24, lumafs::size(node));
                i = i + 1;
            }
            set(d + COUNT, i + 1);
        }
    }
    // Status codes 1 success, 2 error, 3 unsaved text, 4/5 clipboard,
    // 6 nonempty folder, 7 protected entry.
    fn manage(&mut self, op: u64, index: u64, n: u64, frames: &mut Frames, kernel: u64) -> u64 {
        if index >= 127 || n > 15 {
            return 2;
        }
        let path = self.files.proc.page(0) + NEWNAME;
        let dirty = !self.notes.stopped() && val(self.notes.proc.page(0) + UNSAVED) != 0;
        if op == OPEN && index == 0 && self.folder == 0 {
            if !self.start_window(NOTES, frames, kernel, true) {
                return 2;
            }
            if self.document != 0 && dirty {
                return 3;
            }
            if self.document != 0 && !self.load(0) {
                return 2;
            }
            self.raise(NOTES);
            return 1;
        }
        if !lumafs::persistent() {
            return 2;
        }
        let folder = self.folder;
        if op == UP || (op == OPEN && index == 0) {
            if folder != 0 {
                self.folder = lumafs::parent(folder);
            }
            return 1;
        }
        if op == MKDIR || op == MKFILE {
            return if n > 0 && lumafs::create(folder, path, n, op == MKDIR) != 0 {
                1
            } else {
                2
            };
        }
        if op == PASTE {
            let ok = if self.clip == COPY {
                n > 0 && lumafs::copy_to(self.source, folder, path, n) != 0
            } else {
                self.clip == CUT && lumafs::move_to(self.source, folder)
            };
            if !ok {
                return 2;
            }
            self.clip = 0;
            self.source = 0;
            return 1;
        }
        if index == 0 {
            return 7;
        }
        if index > lumafs::count(folder) {
            return 2;
        }
        let id = lumafs::item(folder, index - 1);
        if id == 0 {
            return 2;
        }
        // A newly published file can take a lower free ID and shift the
        // visible rows while a confirmation is open. Never retarget an edit.
        if (op == REMOVE || op == RENAME)
            && (op != self.pending_op
                || id != self.pending_id
                || lumafs::generation(id) != self.pending_life)
        {
            say!(b"WM FS STALE\r\n\0");
            return 2;
        }
        let dir = lumafs::is_dir(id);
        if op == OPEN {
            if dir {
                self.folder = id;
            } else if crate::browser::html_file(id) {
                if !self.start_window(WEB, frames, kernel, true) || !self.load_html(id, false) {
                    return 2;
                }
                self.raise(WEB);
                say!(b"WM WEB LumaFS\r\n\0");
            } else {
                if self.document != id && dirty {
                    return 3;
                }
                if !self.start_window(NOTES, frames, kernel, true)
                    || (self.document != id && !self.load(id))
                {
                    return 2;
                }
                self.raise(NOTES);
            }
        } else if op == RENAME {
            if n == 0 || !lumafs::rename(id, path, n) {
                return 2;
            }
        } else if op == COPY || op == CUT {
            self.clip = op;
            self.source = id;
            return if op == COPY { 4 } else { 5 };
        } else if op == REMOVE {
            if dir && lumafs::count(id) != 0 {
                return 6;
            }
            if id == self.document && dirty {
                return 3;
            }
            if !lumafs::remove(id) {
                return 2;
            }
            if id == self.source {
                self.clip = 0;
                self.source = 0;
            }
            if id == self.document {
                self.load(0);
            }
        } else {
            return 2;
        }
        1
    }
    fn auth_review(&mut self, free: u64) {
        let d = self.web.proc.page(0);
        let ok = crate::browser::auth_prompt(&self.web.proc, val(d + ARG), val(d + LEN));
        crate::vault::clear(self.web.proc.page(WEB_POST_PAGE), 4096);
        set(d + WEB_PROOF, 0);
        if ok {
            say!(b"ZUNDER WEBAUTHN REVIEW\r\n\0");
        } else {
            self.web.send(WEB_AUTH_RESULT, 0, 0, false, free);
            say!(b"ZUNDER WEBAUTHN REFUSED\r\n\0");
        }
    }

    pub(super) fn browser_reply(&mut self, n: u64, status: u64, free: u64) {
        let d = self.web.proc.page(0);
        let kind = val(d + WEB_KIND);
        let focus = self.front() == WEB;
        if kind == 0 {
            self.web.send(REPLY, n, status, focus, free);
            return;
        }
        // Snapshot the permit before entering EL0. A response can request
        // another asset in this exact batch, never a new page or origin.
        let token = val(d + WEB_PROOF);
        let left = val(d + WEB_LEFT);
        set(d + WEB_RESULT, 0);
        let op = self.web.send(WEB_ARRIVED, n, status, focus, free);
        if op == WEB_AUTH_PROMPT {
            self.auth_review(free);
        } else if op == WEB_FETCH_PROMPT {
            say!(b"ZUNDER FETCH REVIEW\r\n\0");
        } else if kind == WEB_FETCH_KIND {
            return;
        } else if op == WEB_ASSET {
            let code = crate::browser::asset(&self.web.proc, kind, token, left);
            if code != 0 {
                set(d + WEB_LEFT, 0);
                self.web.send(WEB_ARRIVED, 0, code, focus, free);
            }
        } else if val(d + WEB_RESULT) == 1 {
            say!(b"ZUNDER IMAGE PASS\r\n\0");
        } else if val(d + WEB_RESULT) == 2 {
            say!(b"ZUNDER SCRIPT PASS\r\n\0");
        } else if val(d + WEB_RESULT) == 3 {
            say!(b"ZUNDER CSS PASS\r\n\0");
        } else {
            say!(b"ZUNDER ASSET BLOCKED\r\n\0");
        }
    }

    pub(super) fn dispatch(
        &mut self,
        id: u64,
        ev: u64,
        a: u64,
        b: u64,
        frames: &mut Frames,
        kernel: u64,
    ) {
        if id == 0
            || id > SCRIPT_B
            || (is_script(id) && self.script(id).file == 0)
            || self.window(id).stopped()
            || self.window(id).failed
        {
            return;
        }
        let monitor =
            id == SYSTEM_APP && self.front() == id && self.pulse_visible() && !self.search;
        self.prepare(id);
        let confirming_close = is_script(id)
            && ev == CLICK
            && self.script(id).dirty()
            && val(self.window(id).proc.page(0) + MODAL) == ls::ACT_CLOSE;
        let op = self.edit_window(id).send(ev, a, b, true, frames.free);
        if monitor && self.control_input(ev, a, b, op, frames, kernel) {
            return;
        }
        if id == FILES {
            let d = self.files.proc.page(0);
            let mode = val(d + MODAL);
            if mode != self.pending_op {
                self.pending_op = 0;
            }
            if op == FILE_GUARD {
                let row = val(d + ARG);
                self.pending_op = 0;
                if (mode == REMOVE || mode == RENAME) && row > 0 && row < 127 {
                    self.pending_id = lumafs::item(self.folder, row - 1);
                    self.pending_life = lumafs::generation(self.pending_id);
                    self.pending_op = mode;
                }
                return;
            }
        }
        if op == 0 {
            return;
        }
        let d = self.window(id).proc.page(0);
        let arg = val(d + ARG);
        let n = val(d + LEN);
        if is_script(id) {
            if confirming_close && op == ls::ACT_CLOSE && arg == 0 && n == 0 {
                self.close(id, frames);
            } else {
                self.script_request(id, op, arg, n, frames, kernel);
            }
            return;
        }
        let src = self.window(id).proc.page(2);
        if id == SYSTEM_APP
            && op == ACK_PULSE
            && self.pulse_visible()
            && (ev == CLICK || (ev == KEY && a == 13))
            && arg == 0
            && n == 0
        {
            crate::pulse_watch::ack();
            return;
        }
        if id == LUMA
            && op == OPEN_PULSE
            && ev == CLICK
            && arg == 0
            && n == 0
            && crate::pulse_watch::pending() != 0
        {
            self.open_pulse(frames.free);
            return;
        }
        if id == SYSTEM_APP
            && op == CHANGE_LANGUAGE
            && n == 0
            && arg < crate::text::COUNT
            && (ev == CLICK || (ev == KEY && a == crate::text::key(arg)))
        {
            crate::set_language(arg);
            say!(b"WM LANGUAGE id=\0");
            crate::hex(arg);
            crate::newline();
            return;
        }
        if id == SYSTEM_APP && op == CHANGE_STYLE && ev == CLICK && arg < 4 {
            if arg & 1 == 0 || has_evening() {
                if arg & 1 != self.appearance & 1 {
                    wallpaper(arg & 1 != 0);
                }
                self.appearance = arg;
                say!(b"WM STYLE id=\0");
                crate::hex(arg);
                crate::newline();
            }
            return;
        }
        if op == LAUNCH
            && ((id == LUMA && ((arg >= 1 && arg <= 4) || arg == WEB))
                || (id == HELP && arg == LUMA)
                || (id == NOTES && arg == FILES && ev == CLICK && self.front() == NOTES))
        {
            self.launch(arg, frames, kernel);
            return;
        }
        let mut reply = 0u64;
        let mut extra = 0u64;
        if id == NOTES
            && self.front() == NOTES
            && op >= CODE_RUN
            && op <= CODE_FILE_OPEN
            && (ev == KEY || ev == CLICK)
            && n <= 4096
            && (self.document == 0 || lumafs::size(self.document) <= 4096)
        {
            let previous = pulse_resources::enter(self.notes.proc.mode());
            reply = enabled(self.code_request(op, arg, n, frames, kernel));
            pulse_resources::leave(previous);
            extra = op;
            say!(b"WM CODE op=\0");
            crate::hex(op);
            say!(b" status=\0");
            crate::hex(reply);
            crate::newline();
        } else if id == WEB
            && op == WEB_CLEAR
            && self.front() == WEB
            && ((ev == KEY && a == 11)
                || (ev == CLICK
                    && self.web.w >= 790
                    && a >= self.web.w - 350
                    && a < self.web.w - 120
                    && b >= 116
                    && b < 147))
        {
            crate::browser::stop(&self.web.proc);
            say!(b"ZUNDER COOKIES CLEARED\r\n\0");
            return;
        } else if id == WEB && op == WEB_AUTH_PROMPT {
            self.auth_review(frames.free);
            return;
        } else if id == WEB && (op == WEB_AUTH_CONFIRM || op == WEB_AUTH_CANCEL) {
            // Space is separate from the Enter key that submits a POST.
            let approved = op == WEB_AUTH_CONFIRM
                && self.front() == WEB
                && ((ev == KEY && a == 32)
                    || (ev == CLICK
                        && a >= self.web.w - 184
                        && a < self.web.w - 40
                        && b >= self.web.h - 116
                        && b < self.web.h - 76));
            let size = crate::browser::auth_finish(&self.web.proc, approved);
            set(d + WEB_PROOF, 0);
            if op == WEB_AUTH_CONFIRM {
                if size != 0 {
                    say!(b"ZUNDER WEBAUTHN COMPLETE\r\n\0");
                } else {
                    say!(b"ZUNDER WEBAUTHN REFUSED\r\n\0");
                }
                let next = self.web.send(WEB_AUTH_RESULT, size, 0, true, frames.free);
                if next == WEB_FETCH_PROMPT {
                    say!(b"ZUNDER FETCH REVIEW\r\n\0");
                } else if next == WEB_AUTH_PROMPT {
                    self.auth_review(frames.free);
                }
            } else {
                say!(b"ZUNDER WEBAUTHN CANCEL\r\n\0");
            }
            return;
        } else if id == WEB && op == WEB_FETCH_PROMPT {
            say!(b"ZUNDER FETCH REVIEW\r\n\0");
            return;
        } else if id == WEB && (op == WEB_AUTHORIZE || op == WEB_FETCH_API) {
            let confirm = self.front() == WEB
                && ((ev == KEY && a == 13)
                    || (ev == CLICK
                        && a >= self.web.w - 100
                        && a < self.web.w - 20
                        && b >= 70
                        && b < 110));
            let status = if confirm {
                crate::browser::approved(&self.web.proc, arg, n, op)
            } else {
                7
            };
            if op == WEB_FETCH_API {
                crate::vault::clear(self.web.proc.page(WEB_POST_PAGE), WEB_POST_LIMIT);
                set(d + WEB_POST_LEN, 0);
                set(d + WEB_FETCH_TYPE, 0);
            }
            set(d + WEB_PROOF, 0);
            if status == 0 {
                return;
            }
            if op == WEB_FETCH_API {
                set(d + WEB_KIND, WEB_FETCH_KIND);
                self.web.send(WEB_ARRIVED, 0, status, true, frames.free);
                return;
            }
            set(d + TLS_OK, 0);
            reply = 0;
            extra = status;
        } else if id == WEB && op == WEB_POST {
            let confirm = self.front() == WEB
                && ((ev == KEY && a == 13)
                    || (ev == CLICK
                        && a >= self.web.w - 100
                        && a < self.web.w - 20
                        && b >= 70
                        && b < 110));
            let status = if confirm {
                crate::browser::post(&self.web.proc, arg, n)
            } else {
                7
            };
            crate::vault::clear(self.web.proc.page(WEB_POST_PAGE), WEB_POST_LIMIT);
            set(d + WEB_POST_LEN, 0);
            set(d + WEB_PROOF, 0);
            if status == 0 {
                return;
            }
            set(d + TLS_OK, 0);
            reply = 0;
            extra = status;
        } else if id == WEB && op == WEB_ASSET && self.front() == WEB {
            // New optional network access requires a foreground gesture.
            let kind = if (ev == KEY && a == 19)
                || (ev == CLICK
                    && self.web.w >= 790
                    && a >= self.web.w - 554
                    && a < self.web.w - 426
                    && b >= self.web.h - 45
                    && b < self.web.h - 13)
            {
                3
            } else if ev == KEY && a == 134 {
                2
            } else if (ev == KEY && a == 135) || (ev == CLICK && b >= 154 && b < self.web.h - 60) {
                1
            } else {
                0
            };
            let code = crate::browser::asset(&self.web.proc, kind, val(d + WEB_PROOF), 4);
            if code != 0 {
                set(d + WEB_LEFT, 0);
                self.web.send(WEB_ARRIVED, 0, code, true, frames.free);
                say!(b"ZUNDER ASSET BLOCKED\r\n\0");
            }
            return;
        } else if id == WEB
            && self.front() == WEB
            && op == WEB_CONNECT
            && ev == CLICK
            && a >= self.web.w - 198
            && a < self.web.w - 20
            && b >= self.web.h - 48
            && b < self.web.h - 10
            && n == 0
            && ((arg == 1 && crate::browser::network() == 4)
                || (arg == 0 && crate::browser::network() == 1))
        {
            if arg == 0 {
                crate::browser::stop(&self.web.proc);
                say!(b"ZUNDER OFFLINE\r\n\0");
            } else {
                say!(b"ZUNDER ONLINE\r\n\0");
            }
            crate::net::enable(arg == 1);
            return;
        } else if id == WEB
            && op == FETCH
            && (ev == CLICK || (ev == KEY && (a == 13 || a == 140 || a == 142)))
        {
            if arg == 0 {
                set(d + WEB_PROOF, 0);
                let page = crate::browser::fetch(&self.web.proc, n, false);
                reply = page.n;
                extra = page.status;
            } else {
                let explicit = self.front() == WEB
                    && ((ev == KEY && a == 13)
                        || (ev == CLICK
                            && a >= self.web.w - 100
                            && a < self.web.w - 20
                            && b >= 70
                            && b < 110));
                let status = if explicit {
                    crate::browser::enqueue(&self.web.proc, arg, n)
                } else {
                    7
                };
                set(d + WEB_PROOF, 0);
                if status == 0 {
                    return;
                }
                set(d + TLS_OK, 0);
                reply = 0;
                extra = status;
            }
        } else if id == NOTES
            && op == BROWSE
            && self.document != 0
            && lumafs::size(self.document) > 4096
        {
            let size = lumafs::size(self.document);
            let next = if arg == 0 && self.offset >= 4096 {
                self.offset - 4096
            } else if arg == 1 && self.offset + 4096 < size {
                self.offset + 4096
            } else {
                return;
            };
            if self.load_at(self.document, next, false) {
                return;
            }
        } else if id == NOTES
            && op == SAVE
            && n <= 4096
            && (self.document == 0 || lumafs::size(self.document) <= 4096)
        {
            let previous = pulse_resources::enter(self.notes.proc.mode());
            let ok = if self.document == 0 {
                lumafs::save_note(src, n)
            } else {
                lumafs::write_file(self.document, src, n)
            };
            pulse_resources::leave(previous);
            if ok {
                reply = 1;
                say!(b"WM SAVED bytes=\0");
                crate::hex(n);
                crate::newline();
            } else {
                say!(b"WM SAVE DENIED\r\n\0");
            }
        } else if id == LUMA && op == GENERATE && n <= 128 {
            if crate::program::gguf() != 0 {
                set(d + BUSY, 1);
                self.draw(frames.free);
                set(self.agent.proc.page(0) + BUSY, 0);
                if self.agent.failed {
                    return;
                }
            }
            let src = self.agent.proc.page(2);
            let previous = pulse_resources::enter(self.agent.proc.mode());
            let result = agent::handle(frames, kernel, src, n, self.agent.proc.page(4), true);
            pulse_resources::leave(previous);
            reply = if result.n == 0 { 257 } else { result.n };
            if result.kind == ASK {
                say!(b"WM TEXT bytes=\0");
                crate::hex(result.n);
                crate::newline();
            } else {
                say!(b"WM AGENT op=\0");
                crate::hex(result.kind);
                say!(b" bytes=\0");
                crate::hex(result.n);
                crate::newline();
                if result.kind == OPEN_PULSE
                    || result.kind == OPEN_HISTORY
                    || result.kind == OPEN_DEVICES
                    || result.kind == OPEN_RESOURCES
                {
                    self.open_panel(frames.free, result.kind);
                } else if result.kind == ls::RESULT {
                    if result.target == ls::WINDOW {
                        let error = self.open_script(frames, kernel);
                        if error == 0 {
                            extra = ls::WINDOW;
                        } else {
                            reply = error;
                        }
                    } else if result.target == ls::PRESENT
                        || result.target == ls::LIBRARY
                        || result.target == ls::PREVIEW
                    {
                        agent::script_view(self.agent.proc.page(3), result.target);
                        extra = result.target;
                    } else if result.target == ls::RETRY || result.target == ls::STUDIO {
                        extra = result.target;
                    } else if result.target > ls::EDIT && result.target < ls::EDIT + 256 {
                        let file = result.target - ls::EDIT;
                        if !self.open_script_source(file, frames, kernel) {
                            let kept = crate::text::fly::FLOW_KEPT;
                            reply = kept.len();
                            crate::vault::copy(self.agent.proc.page(4), kept.addr(), reply);
                        }
                    }
                } else if result.kind == PROJECT
                    && result.target != 0
                    && self.start_window(FILES, frames, kernel, true)
                {
                    self.folder = result.target;
                    self.pending_op = 0;
                    self.files.send(REPLY, 1, 1, false, frames.free);
                    self.show_project();
                } else if result.kind == LUMAFLY && result.target != 0 {
                    if !self.show_flow(result.target, frames, kernel) {
                        let notice = crate::text::fly::FLOW_KEPT;
                        if reply + 1 + notice.len() <= 256 {
                            let at = self.agent.proc.page(4) + reply;
                            unsafe {
                                put(at, 10);
                            }
                            crate::vault::copy(at + 1, notice.addr(), notice.len());
                            reply = reply + 1 + notice.len();
                        }
                    }
                } else if result.kind == OPEN_APP && result.target != 0 && result.target <= WEB {
                    self.launch(result.target, frames, kernel);
                } else if result.kind == DESK && result.target != 0 {
                    self.switch(result.target);
                } else if result.kind == END_CHAT {
                    self.hide(LUMA);
                }
            }
        } else if id == LUMA && op == CLASSIFY && n <= 64 {
            let found = tasks::infer(frames, kernel, src, n);
            extra = if found == 0 { 6 } else { found };
            say!(b"WM INTENT id=\0");
            crate::hex(found);
            crate::newline();
        } else if id == FILES && op >= OPEN && op <= UP {
            let prev = self.folder;
            let previous = pulse_resources::enter(self.files.proc.mode());
            reply = self.manage(op, arg, n, frames, kernel);
            pulse_resources::leave(previous);
            self.pending_op = 0;
            extra = enabled(prev != self.folder);
            say!(b"WM FS op=\0");
            crate::hex(op);
            say!(b" status=\0");
            crate::hex(reply);
            crate::newline();
        } else {
            say!(b"WM DENIED\r\n\0");
            return;
        }
        self.edit_window(id)
            .send(REPLY, reply, extra, true, frames.free);
    }
}
