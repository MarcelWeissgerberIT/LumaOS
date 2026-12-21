//! Series stay in EL1. System provides only its chart rectangle and color.
//! Coordinates use 8 fractional bits. Interpolate between measured samples
//! and cover the entire stroke even when adjacent points share a column.
use super::{blend, div, panel, shade, HEIGHT, INK, SOFT, WIDTH};
use crate::pulse_history as history;

fn distance(a: u64, b: u64) -> u64 {
    if a > b {
        a - b
    } else {
        b - a
    }
}
fn interpolate(a: u64, b: u64, x: u64, len: u64) -> u64 {
    if len == 0 {
        return b;
    }
    div(a * (len - x) + b * x, len)
}
fn vertical(rise: u64, max: u64, range: u64, v: u64) -> u64 {
    (6 << 8) + div(rise * (max - v), range)
}
fn stroke(x: u64, top: u64, y: u64, prev: u64, color: u64) {
    // Smooth a steep stroke along its major axis.
    let length = distance(y, prev);
    let steps = 1 + (length >> 8);
    let mut i = 0u64;
    while i <= steps {
        let v = interpolate(prev, y, i, steps) + (top << 8);
        let u = (x << 8) - 256 + div(i * 256, steps);
        let mut row = (v >> 8) - 1;
        while row <= (v >> 8) + 2 {
            let mut col = (u >> 8) - 1;
            while col <= (u >> 8) + 2 {
                let dx = distance(col << 8, u);
                let dy = distance(row << 8, v);
                let d = dx * dx + dy * dy;
                if d < 147456 {
                    blend(
                        col,
                        row,
                        color,
                        if d < 36864 { 255 } else { (147456 - d) >> 9 },
                    );
                }
                col = col + 1;
            }
            row = row + 1;
        }
        i = i + 1;
    }
}
pub fn chart(x: u64, y: u64, w: u64, h: u64, color: u64, series: u64) {
    if series >= 3 || w < 70 || h < 18 || w > WIDTH || h > HEIGHT || x > WIDTH - w || y > HEIGHT - h
    {
        return;
    }
    let n = history::count();
    let across = w - 12;
    let rise = (h - 12) << 8;
    let mut guide = 0u64;
    while guide < 3 {
        shade(
            x + 5,
            y + 6 + ((rise * guide) >> 9),
            across + 2,
            1,
            SOFT,
            26,
        );
        guide = guide + 1;
    }
    if n == 0 {
        return;
    }

    let max = history::peak(series);
    let mut min = 0u64;
    // RAM has a persistent baseline. Show its working range with a
    // minimum scale of 0.1 percentage points to avoid amplifying noise.
    if series == 1 && max > 1000 {
        min = max - 1000;
        let mut i = 0u64;
        while i < n {
            let v = history::value(i, series);
            if v < min {
                min = v;
            }
            i = i + 1;
        }
    }
    let range = if max == min { 1 } else { max - min };
    let span = history::span() - history::duration(0);
    let mut prev = if max == 0 {
        (h - 6) << 8
    } else {
        vertical(rise, max, range, history::value(0, series))
    };
    let mut last_x = 0u64;
    let mut elapsed = 0u64;
    let mut i = 1u64;
    while i < n {
        elapsed = elapsed + history::duration(i);
        let right = if i + 1 == n {
            across
        } else {
            div(elapsed * across, span)
        };
        let next = if max == 0 {
            prev
        } else {
            vertical(rise, max, range, history::value(i, series))
        };
        let width = right - last_x;
        let mut j = if width == 0 { 0u64 } else { 1u64 };
        let mut last_y = prev;
        while j <= width {
            let pos = interpolate(prev, next, j, width);
            let col = x + 6 + last_x + j;
            let mut row = (pos >> 8) + 1;
            while row < h - 4 {
                blend(col, y + row, color, div(70 * (h - 4 - row), h - 4));
                row = row + 1;
            }
            stroke(col, y, pos, last_y, color);
            last_y = pos;
            j = j + 1;
        }
        last_x = right;
        prev = next;
        i = i + 1;
    }
    // A single real point before a second interval is available.
    let right = x + w - 6;
    let top = y + ((prev + 128) >> 8);
    panel(right - 5, top - 5, 10, 10, 5, INK);
    panel(right - 3, top - 3, 6, 6, 3, color);
}
