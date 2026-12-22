//! Launcher, workspaces and app search. Search checks local app names,
//! keeps input on the current desktop and never forwards keystrokes to
//! an application window.
use super::*;

pub(super) const APPS_X: u64 = (WIDTH - PITCH * DOCK_COUNT) >> 1;
pub(super) const DOCK_COUNT: u64 = WEB + 1;
pub(super) const FLY_INDEX: u64 = 1;
pub(super) fn dock_target(index: u64) -> u64 {
    if index == FLY_INDEX {
        LUMA
    } else {
        dock(if index > FLY_INDEX { index - 1 } else { index })
    }
}
pub(super) const APPS_Y: u64 = 684;
pub(super) const PITCH: u64 = 70;
pub(super) const TABS_X: u64 = 515;
pub(super) const TAB_W: u64 = 110;
const FIND_X: u64 = 398;
const FIND_Y: u64 = 164;
const ROW: u64 = 57;
const FIRST: u64 = FIND_Y + 86;

pub(super) fn button_at(x: u64, y: u64, w: u64) -> u64 {
    if y < 9 || y >= 45 || x < w - 171 || x >= w - 11 {
        return 0;
    }
    div(x + 171 - w, 40) + 1
}
fn shortcut(id: u64) -> u64 {
    match id {
        1 => desktop::NOTES_SHORTCUT.addr(),
        2 => desktop::SYSTEM_SHORTCUT.addr(),
        3 => desktop::HELP_SHORTCUT.addr(),
        4 => desktop::FILES_SHORTCUT.addr(),
        5 => desktop::LUMA_SHORTCUT.addr(),
        _ => desktop::WEB_SHORTCUT.addr(),
    }
}
fn space(id: u64) -> u64 {
    match id {
        1 => desktop::WORKSPACE_STUDIO.addr(),
        2 => desktop::WORKSPACE_CODE.addr(),
        _ => desktop::WORKSPACE_MODELS.addr(),
    }
}
fn lower(c: u64) -> u64 {
    if c >= 65 && c <= 90 {
        c + 32
    } else {
        c
    }
}
fn key_matches(id: u64, query: u64) -> bool {
    // Keep an ASCII alias for keyboards without a matching input method.
    prefix(name(id), query)
        || prefix(app_name(id).ptr_for(0) as u64, query)
        || (id == WEB
            && (prefix(crate::text::phrases::WEB.addr(), query)
                || prefix(crate::text::phrases::WEB.ptr_for(0) as u64, query)
                || prefix(crate::text::phrases::BROWSER.addr(), query)))
}
fn prefix(mut p: u64, query: u64) -> bool {
    let mut i = 0u64;
    let mut q = query;
    while i < 8 && q != 0 {
        let c = unsafe { crate::memory::byte(p) };
        if c == 0 || lower(c) != (q & 255) {
            return false;
        }
        q = q >> 8;
        i = i + 1;
        p = p + 1;
    }
    true
}
fn match_at(query: u64, mut index: u64) -> u64 {
    let mut i = 0u64;
    while i < WEB {
        let id = dock(i);
        if key_matches(id, query) {
            if index == 0 {
                return id;
            }
            index = index - 1;
        }
        i = i + 1;
    }
    0
}
fn match_count(query: u64) -> u64 {
    let mut i = 0u64;
    while i < WEB && match_at(query, i) != 0 {
        i = i + 1;
    }
    i
}
fn centered_style(x: u64, y: u64, w: u64, title: u64, color: u64, style: u64) {
    let n = measure(title, 32, style);
    if n <= w {
        styled(x + ((w - n) >> 1), y, title, 32, color, style);
    }
}
fn network_label(net: u64) -> u64 {
    match net {
        2 => desktop::WIFI.addr(),
        3 => desktop::MAC_WIFI.addr(),
        1 => desktop::NETWORK.addr(),
        _ => desktop::OFFLINE.addr(),
    }
}
fn status_left(status: u64, minute: u64) -> u64 {
    let end = if minute < 1440 { 1242 } else { 1330 };
    end - measure(status, 16, REGULAR)
}
impl Desktop {
    pub(super) fn toggle_search(&mut self) {
        self.leave_full();
        self.control.clear();
        self.search = !self.search;
        self.query = 0;
        self.selected = 0;
        self.drag = NONE;
        if self.search {
            say!(b"WM SEARCH\r\n\0");
        }
    }
    fn choose(&mut self, index: u64, frames: &mut Frames, kernel: u64) {
        let id = match_at(self.query, index);
        if id != 0 {
            self.toggle_search();
            self.launch(id, frames, kernel);
        }
    }
    pub(super) fn search_key(&mut self, k: u64, frames: &mut Frames, kernel: u64) {
        let count = match_count(self.query);
        if k == 27 {
            self.toggle_search();
        } else if k == 13 {
            self.choose(self.selected, frames, kernel);
        } else if k == 141 && count != 0 {
            self.selected = if self.selected > 0 {
                self.selected - 1
            } else {
                count - 1
            };
        } else if (k == 143 || k == 9) && count != 0 {
            self.selected = if self.selected + 1 < count {
                self.selected + 1
            } else {
                0
            };
        } else if k == 8 || (k >= 32 && k <= 126) {
            let mut n = 0u64;
            while n < 8 && self.query >> (n * 8) != 0 {
                n = n + 1;
            }
            if k == 8 {
                if n > 0 {
                    self.query = self.query & ((1 << ((n - 1) * 8)) - 1);
                }
            } else if n < 8 {
                self.query = self.query | (lower(k) << (n * 8));
            }
            self.selected = 0;
        }
    }
    fn search_index(&self) -> u64 {
        if inside(
            self.mx,
            self.my,
            FIND_X + 12,
            FIRST,
            540,
            ROW * match_count(self.query),
        ) {
            return 1 + div(self.my - FIRST, ROW);
        }
        0
    }
    pub(super) fn search_click(&mut self, frames: &mut Frames, kernel: u64) {
        let target = self.search_index();
        if target != 0 {
            self.choose(target - 1, frames, kernel);
        } else if !inside(self.mx, self.my, FIND_X, FIND_Y, 564, self.search_height())
            || inside(self.mx, self.my, FIND_X + 494, FIND_Y + 19, 50, 40)
        {
            self.toggle_search();
        }
    }
    fn search_height(&self) -> u64 {
        let n = match_count(self.query);
        102 + ROW * (if n == 0 { 1 } else { n })
    }
    pub(super) fn draw_search(&self) {
        if !self.search {
            return;
        }
        let x = FIND_X;
        let y = FIND_Y;
        let h = self.search_height();
        shade(0, 0, WIDTH, HEIGHT, 0x081f2e, 122);
        shadow(x, y, 564, h, 24);
        glass(x, y, 564, h, 24, CARD, 224);
        lens(x + 12, y + 12, 540, 56, 16, INK, 200);
        tile(x + 24, y + 22, 36, LUMA);
        if self.query == 0 {
            label!(x + 84, y + 34, SOFT, desktop::SEARCH_PLACEHOLDER.ptr());
        } else {
            styled(
                x + 80,
                y + 34,
                &self.query as *const _ as u64,
                8,
                WHITE,
                BOLD,
            );
        }
        let length = measure(&self.query as *const _ as u64, 8, BOLD);
        panel(
            x + 76 + length + if length == 0 { 0 } else { 8 },
            y + 30,
            2,
            20,
            1,
            MINT,
        );
        panel(x + 494, y + 27, 46, 26, 8, LIT);
        centered_style(
            x + 494,
            y + 34,
            46,
            desktop::ESCAPE_KEY.addr(),
            SOFT,
            DETAIL,
        );
        let mut i = 0u64;
        let count = match_count(self.query);
        if count == 0 {
            label!(x + 30, FIRST + 21, SOFT, desktop::SEARCH_EMPTY.ptr());
        }
        while i < count {
            let id = match_at(self.query, i);
            let top = FIRST + ROW * i;
            let selected = i == self.selected;
            if selected {
                panel(x + 12, top, 540, 54, 14, 0x0d625e);
            } else if i + 1 == self.search_index() {
                lens(x + 12, top, 540, 54, 14, INK, 142);
            }
            tile(x + 24, top + 9, 36, id);
            styled(
                x + 80,
                top + 21,
                name(id),
                24,
                if selected { INK } else { WHITE },
                BOLD,
            );
            let win = self.window(id);
            let color = if selected { 0xd9fcf6 } else { SOFT };
            if win.order != 0 {
                styled(x + 392, top + 22, space(win.desk), 24, color, DETAIL);
            }
            panel(
                x + 494,
                top + 14,
                46,
                26,
                8,
                if selected { 0x327a76 } else { INK },
            );
            centered_style(x + 494, top + 22, 46, shortcut(id), color, DETAIL);
            i = i + 1;
        }
    }
    pub(super) fn hover(&self) -> u64 {
        let x = self.mx;
        let y = self.my;
        if !self.full() {
            if login::active() && inside(self.mx, self.my, 177, 10, 42, 42) {
                return 16;
            }
            if self.search {
                return 40 + self.search_index();
            }
            if inside(x, y, APPS_X, APPS_Y, PITCH * DOCK_COUNT, 70) {
                return 1 + div(x - APPS_X, PITCH);
            }
            if inside(x, y, TABS_X, 10, 3 * TAB_W, 42) {
                return 11 + div(x - TABS_X, TAB_W);
            }
            if inside(x, y, 16, 10, 148, 42) {
                return 14;
            }
            if inside(x, y, 1068, 10, 276, 42)
                && x + 38 >= status_left(network_label(crate::browser::network()), local_minute())
            {
                return 15;
            }
        }
        let win = self.window(self.front());
        if self.front() != 0 && inside(x, y, win.x, win.y, win.w, win.h) {
            let a = x - win.x;
            let b = y - win.y;
            if self.front() == WEB && passkey::hit(a, b, win.w) {
                return 27;
            }
            if self.front() == WEB && fullscreen::hit(a, b, win.w) {
                return 28;
            }
            let handle = button_at(a, b, win.w);
            if handle != 0 {
                return 20 + handle;
            }
            if !self.full() && a + 28 >= win.w && b + 28 >= win.h {
                return 25;
            }
            if self.front() == SYSTEM_APP && win.updates_open() && self.updates.hit(win, x, y) {
                return updates::HOVER;
            }
            let hot = win.control_at(a, b);
            if hot != 0 {
                return 100 + hot;
            }
        }
        0
    }
    pub(super) fn draw_bar(&self) {
        let hot = self.hover();
        glass(
            16,
            10,
            148,
            42,
            21,
            0x092536,
            if hot == 14 || self.search { 194 } else { 102 },
        );
        emblem(27, 19, 0, INK);
        styled(
            61,
            25,
            desktop::OS_NAME.addr(),
            desktop::OS_NAME.len(),
            INK,
            BOLD,
        );
        // The small app grid opens the same view as Ctrl+Space.
        if hot == 14 || self.search {
            lens(130, 16, 30, 30, 15, 0x84f0e2, 60);
        }
        let mut i = 0u64;
        while i < 4 {
            panel(140 + (i & 1) * 6, 26 + (i >> 1) * 6, 4, 4, 1, INK);
            i = i + 1;
        }
        glass(TABS_X - 3, 10, TAB_W * 3 + 6, 42, 21, 0x092536, 150);
        i = 0;
        while i < 3 {
            let left = TABS_X + TAB_W * i;
            let active = self.desk == i + 1;
            if active {
                lens(left + 2, 15, TAB_W - 4, 32, 16, 0xe7fffa, 246);
            } else if hot == 11 + i {
                lens(left + 2, 15, TAB_W - 4, 32, 16, 0x98f5ef, 49);
            }
            // A dot marks workspaces that contain open windows, even
            // when the user has switched to a different workspace.
            let label = space(i + 1);
            let style = if active { BOLD } else { REGULAR };
            let mut j = 1u64;
            while j <= SCRIPT_B {
                let win = self.window(j);
                if win.order != 0 && win.desk == i + 1 {
                    break;
                }
                j = j + 1;
            }
            let width = measure(label, 32, style);
            let inset = if j <= SCRIPT_B && width + 30 <= TAB_W {
                14
            } else {
                0
            };
            if inset != 0 {
                panel(
                    left + ((TAB_W - width - inset) >> 1),
                    28,
                    6,
                    6,
                    3,
                    if active { MINT } else { 0x8af5df },
                );
            }
            centered_style(
                left + inset,
                25,
                TAB_W - inset,
                label,
                if active { 0x153543 } else { INK },
                style,
            );
            i = i + 1;
        }
        let minute = local_minute();
        if login::active() {
            let hot_lock = inside(self.mx, self.my, 177, 10, 42, 42);
            glass(
                177,
                10,
                42,
                42,
                21,
                0x092536,
                if hot_lock { 224 } else { 158 },
            );
            // A closed shackle in the same profile as the top bar buttons.
            panel(192, 20, 12, 14, 6, INK);
            panel(194, 22, 8, 10, 4, 0x1e3e52);
            panel(189, 28, 18, 13, 4, INK);
            panel(196, 31, 4, 7, 2, 0x1e3e52);
        }
        let net = crate::browser::network();
        let status = network_label(net);
        let left = status_left(status, minute);
        glass(
            left - 38,
            10,
            1344 + 38 - left,
            42,
            21,
            0x092536,
            if hot == 15 { 200 } else { 125 },
        );
        emblem(
            left - 30,
            19,
            WEB,
            if net >= 1 && net <= 3 { 0x98ffe8 } else { INK },
        );
        styled(left, 25, status, 16, INK, REGULAR);
        if minute < 1440 {
            rect(1257, 23, 1, 16, 0x8eacad);
            clock(1272, 25, minute);
        }
    }
    // Hover previews use EL1 geometry and app icons only. Never copy a
    // window surface, ask hidden apps to redraw or reveal document titles.
    fn preview_workspace(&self, desk: u64) {
        let x = TABS_X + (desk - 1) * TAB_W + (TAB_W >> 1) - 136;
        let y = 70u64;
        shadow(x - 9, y - 9, 290, 171, 20);
        glass(x - 9, y - 9, 290, 171, 20, 0x0b2436, 212);
        preview(x, y, 272, 153, self.appearance & 1 != 0);
        let mut order = 0u64;
        loop {
            let mut id = NONE;
            let mut next = self.serial + 1;
            let mut i = 1u64;
            while i <= SCRIPT_B {
                let win = self.window(i);
                if win.desk == desk && win.order > order && win.order < next {
                    id = i;
                    next = win.order;
                }
                i = i + 1;
            }
            if id == NONE {
                break;
            }
            let win = self.window(id);
            let left = x + div(win.x, 5);
            let top = y + div(win.y, 5);
            let w = div(win.w, 5);
            let h = div(win.h, 5);
            panel(left, top + 2, w, h, 7, 0x254556);
            panel(left, top, w, h, 7, 0xf6fbfd);
            panel(left + 3, top + 12, w - 6, h - 15, 5, 0xd8e8ed);
            let app = if is_script(id) || (id == LUMA && self.luma_index() == FLY_INDEX) {
                FLY_ICON
            } else {
                id
            };
            tile(left + ((w - 26) >> 1), top + ((h - 16) >> 1), 26, app);
            order = next;
        }
    }
    pub(super) fn draw_dock(&self) {
        let hot = self.hover();
        if hot >= 11 && hot <= 13 && self.desk != hot - 10 && !self.down {
            self.preview_workspace(hot - 10);
        }
        let front = self.front();
        let y = APPS_Y;
        let w = PITCH * DOCK_COUNT;
        shadow(APPS_X - 10, y, w + 20, 72, 25);
        glass(APPS_X - 10, y, w + 20, 72, 25, 0x0b2536, 155);
        // Distinguish the two assistants and system tools from the work apps.
        shade(APPS_X + 2 * PITCH, y + 18, 1, 33, INK, 82);
        shade(APPS_X + 5 * PITCH, y + 18, 1, 33, INK, 82);
        let mut i = 0u64;
        while i < DOCK_COUNT {
            let id = dock_target(i);
            let fly = i == FLY_INDEX;
            let win = self.window(id);
            let left = APPS_X + i * PITCH;
            let over = hot == i + 1;
            let open =
                win.order != 0 && win.desk == self.desk && (id != LUMA || self.luma_index() == i);
            if open && id == front {
                lens(left + 5, y + 4, 60, 64, 18, 0xa2f9ef, 48);
            }
            let size = if over { 56 } else { 48 };
            let tx = left + ((PITCH - size) >> 1);
            let ty = if over { y - 2 } else { y + 9 };
            if over {
                shadow(left + 35 - 66, y - 48, 132, 34, 14);
                glass(left + 35 - 66, y - 48, 132, 34, 14, 0x122933, 226);
                if fly {
                    centered_style(
                        left + 35 - 66,
                        y - 37,
                        132,
                        desktop::FLY_NAME.addr(),
                        INK,
                        BOLD,
                    );
                } else {
                    centered_style(left + 35 - 66, y - 37, 94, name(id), INK, BOLD);
                    centered_style(left + 35 + 24, y - 36, 36, shortcut(id), 0xc7e4ea, DETAIL);
                }
            }
            tile(tx, ty, size, if fly { FLY_ICON } else { id });
            if fly {
                let due = crate::agent::fly_due()
                    + if crate::pulse_watch::pending() > 0 {
                        1
                    } else {
                        0
                    };
                if due > 0 {
                    panel(tx + size - 15, ty - 3, 21, 21, 10, 0xb64031);
                    number(tx + size - 11, ty + 1, due, INK);
                }
            }
            if open {
                let w = if id == front { 22 } else { 6 };
                panel(
                    left + ((PITCH - w) >> 1),
                    y + 60,
                    w,
                    4,
                    2,
                    if id == front { 0x9ffff0 } else { INK },
                );
            }
            i = i + 1;
        }
    }
}
fn clock(mut x: u64, y: u64, minute: u64) {
    let h = div(minute, 60);
    let m = minute - h * 60;
    let mut i = 0u64;
    while i < 5 {
        let digit = match i {
            0 => 48 + div(h, 10),
            1 => 48 + h - 10 * div(h, 10),
            2 => 58,
            3 => 48 + div(m, 10),
            _ => 48 + m - 10 * div(m, 10),
        };
        styled(x, y, &digit as *const _ as u64, 1, INK, BOLD);
        x = x + if i == 2 { 5 } else { 11 };
        i = i + 1;
    }
}
