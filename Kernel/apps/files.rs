//! The file browser runs in a separate process. Only entry IDs and names
//! leave the app. The kernel manages access rights and current directories.
use super::*;
use crate::text::files as labels;
// Search only the list already displayed in this address space.
const FIND: u64 = 14;
fn fold(c: u64) -> u64 {
    if c >= 65 && c <= 90 {
        c + 32
    } else {
        c
    }
}
fn contains(text: u64, query: u64, len: u64) -> bool {
    let size = min(string(text), 15);
    let mut i = 0u64;
    while i + len <= size {
        let mut j = 0u64;
        while j < len && fold(byte(text + i + j)) == fold(byte(query + j)) {
            j = j + 1;
        }
        if j == len {
            return true;
        }
        i = i + 1;
    }
    false
}
fn title(op: u64) -> u64 {
    match op {
        MKFILE => labels::ADD_FILE.addr(),
        MKDIR => labels::ADD_FOLDER.addr(),
        RENAME => labels::RENAME.addr(),
        COPY => labels::COPY.addr(),
        CUT => labels::CUT.addr(),
        PASTE => labels::PASTE.addr(),
        REMOVE => labels::DELETE.addr(),
        _ => labels::OPEN.addr(),
    }
}
fn shortcut(k: u64) -> u64 {
    match k {
        110 => MKFILE,
        111 => MKDIR,
        114 => RENAME,
        99 => COPY,
        120 => CUT,
        118 => PASTE,
        102 => FIND,
        127 => REMOVE,
        8 => UP,
        13 => OPEN,
        _ => 0,
    }
}
fn message(status: u64) -> u64 {
    match status {
        2 => labels::CHECK_DESTINATION.addr(),
        3 => labels::SAVE_TEXT_FIRST.addr(),
        4 => labels::COPY_READY.addr(),
        5 => labels::PASTE_AT_DESTINATION.addr(),
        6 => labels::FOLDER_NOT_EMPTY.addr(),
        7 => labels::RESERVED_ENTRY.addr(),
        8 => labels::NO_MATCH.addr(),
        9 => labels::NEXT_MATCH_HINT.addr(),
        _ => ptr!(b"\0"),
    }
}
fn entry(ui: &App, i: u64) -> u64 {
    ui.d + 12288 + ITEM_BYTES * i
}
// Entry 0 is the fixed note at the root and the parent folder elsewhere.
// The title bar has a separate back button.
const TOOL: u64 = 126;
const TOP: u64 = 180;
const LIST_Y: u64 = TOP + 36;
const TILE_Y: u64 = TOP + 8;
const ROW: u64 = 42;
// At 520 pixels or taller, three rows fit with at least 68 pixels each.
// Keep the bottom action bar clear when the selection changes.
fn tile_height(h: u64) -> u64 {
    let room = h - 64 - 60 - 4 - TILE_Y;
    if room >= 204 {
        min(div(room, 3), 92)
    } else {
        min(div(room, 2), 92)
    }
}
const DANGER: u64 = 0xad3341;

fn actions(ui: &App, y: u64) -> u64 {
    let width = div(ui.w - 64, 4);
    let mut i = 0u64;
    while i < 4 {
        let x = 32 + i * width;
        let op = if i < 3 { RENAME + i } else { REMOVE };
        if ui.hit(x, y, width, 42) {
            return op;
        }
        if ui.ev == DRAW {
            ui.control(x + 2, y + 3, width - 4, 36, 9, INK);
            if i != 0 {
                ui.panel(x, y + 13, 1, 16, 0, LINE);
            }
            ui.center(
                x,
                y + 14,
                width,
                if op == REMOVE { DANGER } else { WHITE },
                title(op),
            );
        }
        i = i + 1;
    }
    0
}

// Small numbers share the proportional font used for entry names.
// Drawing operations copy each string immediately.
fn quantity(ui: &App, mut n: u64, suffix: u64) -> u64 {
    let end = ui.s + 144;
    let mut p = end;
    loop {
        let next = div(n, 10);
        p = p - 1;
        put(p, 48 + n - next * 10);
        n = next;
        if n == 0 {
            break;
        }
    }
    let mut i = 0u64;
    while byte(suffix + i) != 0 {
        put(end + i, byte(suffix + i));
        i = i + 1;
    }
    put(end + i, 0);
    p
}
fn size(ui: &App, n: u64) -> u64 {
    if n >= 1048576 {
        quantity(ui, n >> 20, labels::MEBIBYTES_SUFFIX.addr())
    } else if n >= 10000 {
        quantity(ui, n >> 10, labels::KIBIBYTES_SUFFIX.addr())
    } else {
        quantity(
            ui,
            n,
            if n == 1 {
                labels::BYTE_SUFFIX.addr()
            } else {
                labels::BYTES_SUFFIX.addr()
            },
        )
    }
}
fn kind(item: u64) -> u64 {
    if get(item + 16) != 0 {
        return FILES;
    }
    let n = min(string(item), 15);
    if n >= 5
        && (contains(item + n - 5, ptr!(b".html"), 5) || contains(item + n - 4, ptr!(b".htm"), 4))
    {
        return WEB;
    }
    NOTES
}
fn describe(item: u64, id: u64) -> u64 {
    match id {
        FILES => labels::TYPE_FOLDER.addr(),
        WEB => labels::TYPE_WEB_PAGE.addr(),
        _ if markdown::matches(item) => labels::TYPE_MARKDOWN.addr(),
        _ if get(item + 24) > 4096 => labels::TYPE_PREVIEW.addr(),
        _ if string(item) >= 4 && contains(item + string(item) - 4, ptr!(b".txt"), 4) => {
            labels::TYPE_TEXT_FILE.addr()
        }
        _ => labels::TYPE_FILE.addr(),
    }
}

fn input(ui: &App, x: u64, y: u64, width: u64, len: u64) {
    ui.panel(x, y, width, 38, 11, PEACH);
    ui.panel(x + 1, y + 1, width - 2, 36, 10, INK);
    if get(ui.s + 40) != 0 && len != 0 {
        ui.panel(x + 10, y + 8, len * 12 + 4, 22, 2, 0xcbece9);
    }
    ui.text(x + 12, y + 12, WHITE, ui.d + NEWNAME, len);
    ui.panel(x + 12 + 12 * len, y + 10, 2, 18, 1, PEACH);
}

fn tool(ui: &App, x: u64, y: u64, w: u64, p: u64, enabled: bool) {
    if enabled {
        ui.button(x, y, w, p, false);
    } else {
        ui.panel(x, y, w, 40, 12, LIT);
        ui.center(x, y + 13, w, SOFT, p);
    }
}
fn heading(ui: &App, nested: bool, mode: u64, len: u64, grid: bool, clip: u64) {
    let search = ui.w - 250;
    let enabled = mode == 0;
    let name = ui.d + NAME;
    if nested {
        tool(ui, 24, 70, 40, labels::PREVIOUS_ARROW.addr(), enabled);
        if string(name) * 28 + 98 <= search {
            ui.title(78, 78, WHITE, name);
        } else {
            ui.strong(78, 84, WHITE, name);
        }
    } else {
        ui.title(24, 78, WHITE, name);
    }
    if mode == FIND {
        input(ui, search, 71, 226, len);
    } else {
        ui.panel(search, 71, 226, 38, 11, LINE);
        if enabled {
            ui.control(search + 1, 72, 224, 36, 10, INK);
        } else {
            ui.panel(search + 1, 72, 224, 36, 10, INK);
        }
        label!(ui, search + 13, 84, SOFT, labels::SEARCH_FOLDER.ptr());
        ui.panel(ui.w - 55, 79, 22, 22, 5, LIT);
        ui.small(ui.w - 48, 85, SOFT, labels::SEARCH_SHORTCUT.addr());
    }
    tool(ui, 24, TOOL, 118, title(MKDIR), enabled);
    tool(ui, 150, TOOL, 104, title(MKFILE), enabled);
    if clip != 0 {
        tool(ui, 262, TOOL, 116, title(PASTE), enabled);
    }
    let x = ui.w - 192;
    ui.panel(x, TOOL, 168, 40, 12, LINE);
    if enabled {
        ui.control(if grid { x + 3 } else { x + 84 }, TOOL + 3, 81, 34, 9, LINE);
    }
    ui.panel(if grid { x + 84 } else { x + 3 }, TOOL + 3, 81, 34, 9, INK);
    ui.center(
        x + 3,
        TOOL + 13,
        81,
        if grid { SOFT } else { PEACH },
        labels::LIST_VIEW.addr(),
    );
    ui.center(
        x + 84,
        TOOL + 13,
        81,
        if grid { PEACH } else { SOFT },
        labels::GRID_VIEW.addr(),
    );
}

// In grid view keep the start of the name and the file extension visible.
// Show the full name of the selected item in the status bar when necessary.
fn tile_name(ui: &App, item: u64, w: u64) -> u64 {
    let n = min(string(item), 15);
    let mut i = 0u64;
    let mut used = 0u64;
    while i < n {
        used = used + widths::advance(byte(item + i));
        i = i + 1;
    }
    if used + 16 <= w || n <= 6 {
        return item;
    }
    let out = ui.s + 192;
    used = 16 + 3 * widths::advance(46);
    i = n - 5;
    while i < n {
        used = used + widths::advance(byte(item + i));
        i = i + 1;
    }
    i = 0;
    while i < n - 5 && used + widths::advance(byte(item + i)) <= w {
        put(out + i, byte(item + i));
        used = used + widths::advance(byte(item + i));
        i = i + 1;
    }
    let mut j = 0u64;
    while j < 8 {
        put(out + i + j, if j < 3 { 46 } else { byte(item + n + j - 8) });
        j = j + 1;
    }
    put(out + i + 8, 0);
    out
}
fn row(ui: &App, item: u64, x: u64, y: u64, w: u64, grid: bool, selected: bool) {
    let id = kind(item);
    let h = if grid { tile_height(ui.h) - 4 } else { ROW - 2 };
    let tint = if !selected {
        INK
    } else if get(ui.d + ACTIVE) != 0 {
        0xdaf0ed
    } else {
        LIT
    };
    if get(ui.d + MODAL) == 0 {
        ui.control(x, y, w, h, 10, tint);
    } else if selected {
        ui.panel(x, y, w, h, 10, tint);
    }
    if grid {
        let size = if h < 74 { 34 } else { 40 };
        let top = y + ((h - size - 21) >> 1);
        ui.icon(x + ((w - size) >> 1), top, size, id);
        ui.center(x, top + size + 5, w, WHITE, tile_name(ui, item, w));
        return;
    }
    ui.icon(x + 11, y + 6, 28, id);
    if selected {
        ui.strong(x + 50, y + 14, WHITE, item);
    } else {
        ui.label(x + 50, y + 14, WHITE, item);
    }
    ui.label(ui.w - 254, y + 14, SOFT, describe(item, id));
    if id != FILES {
        ui.label(ui.w - 123, y + 14, SOFT, size(ui, get(item + 24)));
    } else {
        label!(ui, ui.w - 60, y + 14, SOFT, labels::NEXT_ARROW.ptr());
    }
}
pub fn update(ui: &App) {
    // The first reply can arrive before the first file list.
    let count = min(get(ui.d + COUNT), 127);
    let nested = count > 0 && get(entry(ui, 0) + 16) != 0;
    let first = if nested { 1u64 } else { 0u64 };
    let total = count - first;
    let s = ui.s;
    let foot = ui.h - 64;
    let name = ui.d + NEWNAME;
    let proposal = s + 256;
    let edit_y = foot - 60;
    let grid = get(s + 56) == 1;
    // Reserve three drawing commands per cell for up to five columns
    // and three rows, leaving space for dialogs, clipboard and navigation.
    let cols = if grid { min(div(ui.w - 60, 174), 5) } else { 1 };
    let cell = div(ui.w - 60, cols);
    let top = if grid { TILE_Y } else { LIST_Y };
    let pitch = if grid { tile_height(ui.h) } else { ROW };
    let rows = div(edit_y - 4 - top, pitch);
    let mut index = min(get(s), if count == 0 { 0u64 } else { count - 1 });
    if total > 0 && index < first {
        index = first;
    }
    let mut mode = get(s + 8);
    let mut len = get(s + 16);
    // Both the hint and Enter use the same name. A 12-byte stem plus
    // .txt can fit after normalization. Keep one more byte for overflow.
    let input_limit = if mode == MKFILE { 17 } else { 15 };
    let proposed = if mode == MKFILE {
        proposed_name(name, len, proposal)
    } else {
        0
    };
    let mut status = get(s + 24);
    let mut start = get(s + 32);
    let clip = get(ui.d + CLIP);
    if ui.ev == REPLY {
        status = ui.a;
        if ui.b != 0 {
            index = 0;
            start = 0;
        }
        mode = 0;
        len = 0;
    } else if mode != 0 {
        if ui.key(27) || ui.hit(ui.w - 272, foot, 112, 40) {
            mode = 0;
            len = 0;
            status = 0;
        } else if ui.key(13) || ui.hit(ui.w - 150, foot, 128, 40) {
            if mode == FIND && len > 0 {
                let mut j = 0u64;
                while j < len {
                    put(s + 64 + j, byte(name + j));
                    j = j + 1;
                }
                set(s + 48, len);
                status = 8;
                let mut n = index;
                let mut left = count;
                while left > 0 {
                    n = if n + 1 < count { n + 1 } else { 0u64 };
                    let item = entry(ui, n);
                    if (n != 0 || get(item + 16) == 0) && contains(item, name, len) {
                        index = n;
                        status = 9;
                        break;
                    }
                    left = left - 1;
                }
                mode = 0;
                len = 0;
            } else if mode == MKFILE {
                if proposed > 0 && proposed <= 15 {
                    let mut i = 0u64;
                    while i <= proposed {
                        put(name + i, byte(proposal + i));
                        i = i + 1;
                    }
                    ui.request(mode, index, proposed);
                }
            } else if mode == REMOVE || len > 0 {
                ui.request(mode, index, len);
            }
        } else if mode != REMOVE && ui.ev == KEY {
            if get(s + 40) != 0 && ui.a >= 32 && ui.a <= 126 {
                len = 0;
            }
            set(s + 40, 0);
            if ui.a == 8 && len > 0 {
                len = len - 1;
                put(name + len, 0);
            } else if ui.a >= 32 && ui.a <= 126 && len < input_limit {
                put(name + len, ui.a);
                len = len + 1;
            }
        }
    } else {
        let previous = index;
        let mut op = 0u64;
        if ui.ev == KEY {
            if ui.a == 103 {
                // G switches between list and grid view.
                set(s + 56, if grid { 0 } else { 1 });
            } else if ui.a == 141 && index >= first + cols {
                index = index - cols;
            } else if ui.a == 143 && index + cols < count {
                index = index + cols;
            } else if grid && ui.a == 140 && index > first {
                index = index - 1;
            } else if grid && ui.a == 142 && index + 1 < count {
                index = index + 1;
            }
            op = shortcut(ui.a);
        } else if ui.hit(ui.w - 250, 71, 226, 38) {
            op = FIND;
        } else if nested && ui.hit(24, 70, 40, 40) {
            op = UP;
        } else if ui.hit(24, TOOL, 118, 40) {
            op = MKDIR;
        } else if ui.hit(150, TOOL, 104, 40) {
            op = MKFILE;
        } else if clip != 0 && ui.hit(262, TOOL, 116, 40) {
            op = PASTE;
        } else if ui.hit(ui.w - 192, TOOL, 168, 40) {
            set(s + 56, if ui.a >= ui.w - 108 { 1 } else { 0 });
        } else if ui.hit(ui.w - 151, foot, 128, 40) {
            op = OPEN;
        } else if total > rows * cols && ui.hit(ui.w - 30, top, 8, rows * pitch) {
            let at = div((ui.b - top) * total, rows * pitch);
            index = first + min(at, total - 1);
        } else if ui.hit(30, top, cell * cols, rows * pitch) {
            let n = first + (start + div(ui.b - top, pitch)) * cols + div(ui.a - 30, cell);
            if n < count {
                if index == n {
                    op = OPEN;
                }
                index = n;
            }
        } else if ui.hit(ui.w - 245, foot, 84, 40) {
            if ui.a < ui.w - 203 && index > first {
                index = index - 1;
            } else if ui.a >= ui.w - 203 && index + 1 < count {
                index = index + 1;
            }
        } else if index != 0 {
            op = actions(ui, edit_y);
        }
        if previous != index {
            status = 0;
        }
        if op != 0 {
            status = 0;
            if index == 0 && (op == RENAME || op == CUT || op == COPY || op == REMOVE) {
                status = 7;
            } else if op == MKDIR
                || op == FIND
                || op == MKFILE
                || op == RENAME
                || op == REMOVE
                || (op == PASTE && clip == COPY)
            {
                mode = op;
                len = 0;
                set(s + 40, 0);
                if op == REMOVE || op == RENAME {
                    ui.request(FILE_GUARD, index, 0);
                }
                if op == PASTE || op == RENAME || op == FIND {
                    let source = if op == FIND {
                        s + 64
                    } else if op == PASTE {
                        ui.d + NAME + 32
                    } else {
                        entry(ui, index)
                    };
                    len = if op == FIND {
                        get(s + 48)
                    } else {
                        min(string(source), 15)
                    };
                    set(s + 40, 1);
                    let mut j = 0u64;
                    while j < len {
                        put(name + j, byte(source + j));
                        j = j + 1;
                    }
                }
            } else {
                ui.request(op, index, 0);
            }
        }
    }
    let lines = div(total + cols - 1, cols);
    let selected = if index < first {
        0
    } else {
        div(index - first, cols)
    };
    start = min(start, if lines > rows { lines - rows } else { 0 });
    if selected < start {
        start = selected;
    } else if selected >= start + rows {
        start = selected + 1 - rows;
    }
    set(ui.d + MODAL, mode);
    set(s, index);
    set(s + 8, mode);
    set(s + 16, len);
    set(s + 24, status);
    set(s + 32, start);
    if ui.ev != DRAW {
        return;
    }
    heading(ui, nested, mode, len, grid, clip);
    ui.panel(22, TOP, ui.w - 44, foot - TOP - 14, 14, INK);
    if total == 0 {
        let mid = ui.w >> 1;
        let y = (TOP + edit_y) >> 1;
        ui.icon(mid - 20, y - 34, 40, FILES);
        ui.center(24, y + 20, ui.w - 48, SOFT, labels::EMPTY_FOLDER.addr());
    } else {
        if !grid {
            ui.small(42, TOP + 12, SOFT, labels::NAME.addr());
            ui.small(ui.w - 254, TOP + 12, SOFT, labels::TYPE.addr());
            ui.small(ui.w - 123, TOP + 12, SOFT, labels::SIZE.addr());
        }
        let mut i = 0u64;
        while i < rows * cols && i + start * cols < total {
            let n = first + i + start * cols;
            let line = div(i, cols);
            let col = i - line * cols;
            row(
                ui,
                entry(ui, n),
                30 + col * cell,
                top + line * pitch,
                if grid { cell - 4 } else { cell },
                grid,
                n == index,
            );
            i = i + 1;
        }
        if lines > rows {
            let rail = rows * pitch;
            let thumb = 18 + div((rail - 18) * rows, lines);
            let offset = div((rail - thumb) * start, lines - rows);
            ui.control(ui.w - 28, top + offset, 4, thumb, 2, SOFT);
        }
    }
    let dialog = mode != 0 && mode != FIND;
    if dialog || (index != 0 && mode == 0) {
        ui.panel(40, edit_y - 2, ui.w - 80, 1, 0, LINE);
    }
    if dialog {
        let hint = match mode {
            RENAME => title(RENAME),
            PASTE => labels::CREATE_COPY.addr(),
            MKDIR => labels::NEW_FOLDER.addr(),
            MKFILE => labels::NEW_FILE.addr(),
            _ => labels::CONFIRM_DELETE.addr(),
        };
        ui.strong(
            42,
            edit_y + 14,
            if mode == REMOVE { DANGER } else { WHITE },
            hint,
        );
        if mode == REMOVE {
            ui.label(198, edit_y + 14, WHITE, entry(ui, index));
        } else {
            input(ui, 198, edit_y + 2, ui.w - 238, len);
        }
    } else if index != 0 && mode == 0 {
        actions(ui, edit_y);
    }
    if mode != 0 {
        let valid = proposed > 0 && proposed <= 15;
        if valid {
            ui.small(25, foot + 4, SOFT, labels::SAVE_AS.addr());
            ui.strong(25, foot + 22, PEACH, proposal);
        } else {
            ui.small(
                25,
                foot + 15,
                if proposed > 15 { DANGER } else { SOFT },
                match mode {
                    REMOVE => labels::DELETE_PERMANENTLY.addr(),
                    FIND => labels::SEARCH_BY_NAME.addr(),
                    MKFILE if proposed == 0 => labels::MD_DEFAULT.addr(),
                    MKFILE if len != proposed => labels::MD_LIMIT.addr(),
                    _ => labels::NAME_LIMIT.addr(),
                },
            );
        }
        ui.button(ui.w - 272, foot, 112, labels::CANCEL.addr(), false);
        let x = ui.w - 150;
        if mode == REMOVE {
            ui.control(x, foot, 128, 40, 11, DANGER);
            ui.center(x, foot + 13, 128, INK, title(REMOVE));
        } else {
            ui.button(
                x,
                foot,
                128,
                match mode {
                    FIND => labels::SEARCH.addr(),
                    MKFILE | MKDIR => labels::CREATE.addr(),
                    RENAME => title(RENAME),
                    _ => title(PASTE),
                },
                mode != MKFILE || valid,
            );
        }
    } else {
        if status > 1 {
            let error = status == 2 || status == 3 || status == 6 || status == 7 || status == 8;
            ui.label(
                24,
                foot + 13,
                if error { DANGER } else { MINT },
                message(status),
            );
        } else if grid && total > 0 && tile_name(ui, entry(ui, index), cell - 4) != entry(ui, index)
        {
            ui.label(24, foot + 13, SOFT, entry(ui, index));
        } else {
            let suffix = if total == 1 {
                labels::ENTRY_SUFFIX.addr()
            } else {
                labels::ENTRIES_SUFFIX.addr()
            };
            ui.label(24, foot + 13, SOFT, quantity(ui, total, suffix));
        }
        if total > 1 {
            ui.panel(ui.w - 245, foot, 80, 40, 11, LIT);
            if index > first {
                ui.control(ui.w - 243, foot + 2, 36, 36, 9, LIT);
            }
            if index + 1 < count {
                ui.control(ui.w - 203, foot + 2, 36, 36, 9, LIT);
            }
            ui.panel(ui.w - 206, foot + 10, 1, 20, 0, LINE);
            ui.center(
                ui.w - 245,
                foot + 13,
                39,
                if index > first { WHITE } else { SOFT },
                labels::PREVIOUS_ARROW.addr(),
            );
            ui.center(
                ui.w - 204,
                foot + 13,
                39,
                if index + 1 < count { WHITE } else { SOFT },
                labels::NEXT_ARROW.addr(),
            );
        }
        ui.button(
            ui.w - 151,
            foot,
            128,
            if total == 0 {
                labels::BACK.addr()
            } else {
                title(OPEN)
            },
            true,
        );
    }
}
