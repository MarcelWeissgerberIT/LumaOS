//! Reine Sicht auf die freigegebenen Pfade. Kein Zugriff auf .git und
//! keine nachträgliche Auflösung von Objektnamen oder Referenzen.
use super::*;

fn count(mut p: u64, end: u64) -> u64 {
    let mut lines = 0u64;
    while p < end {
        p = line_end(p, end) + 1;
        lines = lines + 1;
    }
    lines
}
fn block(m: u64, mut p: u64, end: u64, sign: u64) {
    while p < end && word(m + FAILED) == 0 {
        let stop = line_end(p, end);
        text(m, sign);
        emit(m, p, stop - p);
        msg!(m, b"\n\0");
        if stop == end {
            msg!(m, b"\\ No newline at end of file\n\0");
        }
        p = stop + 1;
    }
}
fn span(m: u64, skip: u64, n: u64) {
    number(m, if n == 0 { skip } else { skip + 1 });
    msg!(m, b",\0");
    number(m, n);
}
// Ein zusammenhängender Unified-Diff ohne Kontext. Alle übereinstimmenden
// ganzen Zeilen am Anfang und Ende entfallen. Kein quadratischer Speicher.
fn diff(m: u64, d: u64) -> bool {
    if word(d + 32) == 0 {
        if byte(d + 48) == 63 {
            msg!(m, b"Untracked, kein Indexeintrag: \0");
        } else {
            msg!(m, b"Indexbasis nicht verfuegbar: \0");
        }
        path(m, d);
        msg!(m, b"\n\0");
        return true;
    }
    let old = m + INDEX;
    let new = m + WORK;
    let a = word(d + 40);
    let b = word(d + 16);
    if !load(old, d + 24) || !load(new, d) {
        return false;
    }
    let mut i = 0u64;
    let mut prefix = 0u64;
    let mut lines = 0u64;
    while i < a && i < b && byte(old + i) == byte(new + i) {
        if byte(old + i) == 10 {
            prefix = i + 1;
            lines = lines + 1;
        }
        i = i + 1;
    }
    if i == a && i == b {
        return true;
    }
    let mut suffix = 0u64;
    i = 0;
    while i < a - prefix && i < b - prefix && byte(old + a - i - 1) == byte(new + b - i - 1) {
        i = i + 1;
        if (a == i || byte(old + a - i - 1) == 10) && (b == i || byte(new + b - i - 1) == 10) {
            suffix = i;
        }
    }
    let old_end = old + a - suffix;
    let new_end = new + b - suffix;
    msg!(m, b"diff --git a/\0");
    path(m, d);
    msg!(m, b" b/\0");
    path(m, d);
    msg!(m, b"\n--- a/\0");
    path(m, d);
    msg!(m, b"\n+++ b/\0");
    path(m, d);
    msg!(m, b"\n@@ -\0");
    span(m, lines, count(old + prefix, old_end));
    msg!(m, b" +\0");
    span(m, lines, count(new + prefix, new_end));
    msg!(m, b" @@\n\0");
    block(m, old + prefix, old_end, ptr!(b"-\0"));
    block(m, new + prefix, new_end, ptr!(b"+\0"));
    true
}
fn changes(m: u64, short: bool) {
    if !short {
        msg!(m, b"Freigegebene Pfade (Index, Arbeitsbaum)\n\0");
    }
    let mut d = m + FILES;
    while d < limit(m) && word(m + FAILED) == 0 {
        let x = byte(d + 49);
        let y = byte(d + 48);
        if x != 32 || y != 32 {
            if y == 63 && x == 32 {
                msg!(m, b"??\0");
            } else {
                emit(m, d + 49, 1);
                emit(m, d + 48, 1);
            }
            msg!(m, b" \0");
            path(m, d);
            msg!(m, b"\n\0");
        }
        d = d + SIZE;
    }
}
pub(super) fn command(m: u64, cmd: u64) -> u64 {
    let args = split(cmd);
    let t = m + TREE;
    if word(t + 16) == 0 {
        return error(m, ptr!(b"Git ist nicht freigegeben.\0"));
    }
    if equal(cmd, ptr!(b"status\0")) {
        let short = equal(args, ptr!(b"--short\0"));
        if !short && byte(args) != 0 {
            return invalid(m);
        }
        changes(m, short);
    } else if equal(cmd, ptr!(b"diff\0")) {
        if byte(args) != 0 {
            let d = lookup(m, args);
            if d == 0 {
                return missing(m);
            }
            if !diff(m, d) {
                return bad_data(m);
            }
        } else {
            let mut d = m + FILES;
            while d < limit(m) && word(m + FAILED) == 0 {
                if !diff(m, d) {
                    return bad_data(m);
                }
                d = d + SIZE;
            }
        }
    } else if equal(cmd, ptr!(b"rev-parse\0")) && equal(args, ptr!(b"HEAD\0")) {
        if byte(t + 288) == 0 {
            return error(m, ptr!(b"Kein HEAD vorhanden.\0"));
        }
        text(m, t + 288);
        msg!(m, b"\n\0");
    } else if equal(cmd, ptr!(b"log\0")) && (byte(args) == 0 || equal(args, ptr!(b"--oneline\0"))) {
        // Die Aufnahme enthält ausschließlich freigegebene Commit-IDs.
        let history = t + 352;
        let n = length(history);
        if n == 0 {
            return error(m, ptr!(b"Keine Historie verfuegbar.\0"));
        }
        emit(m, history, n);
        if byte(history + n - 1) != 10 {
            msg!(m, b"\n\0");
        }
    } else if equal(cmd, ptr!(b"branch\0")) && byte(args) == 0 {
        msg!(m, b"* \0");
        if byte(t + 32) == 0 {
            msg!(m, b"(HEAD detached)\0");
        } else {
            text(m, t + 32);
        }
        msg!(m, b"\n\0");
    } else if equal(cmd, ptr!(b"ls-files\0")) && byte(args) == 0 {
        let mut d = m + FILES;
        while d < limit(m) && word(m + FAILED) == 0 {
            let y = byte(d + 48);
            if y == 32 || y == 77 {
                path(m, d);
                msg!(m, b"\n\0");
            }
            d = d + SIZE;
        }
    } else {
        return invalid(m);
    }
    0
}
