//! ABI zwischen EL1 und den fünf EL0-Apps. Größen und Offsets sind Bytes.
//! Jede Nachricht und jeder Zeichenauftrag liegt in genau einer 4-KiB-Seite.
pub const NOTES: u64 = 1;
pub const SYSTEM_APP: u64 = 2;
pub const HELP: u64 = 3;
pub const FILES: u64 = 4;
pub const LUMA: u64 = 5;
pub const LM: u64 = 6;
pub const DRAW: u64 = 1;
pub const KEY: u64 = 2;
pub const CLICK: u64 = 3;
pub const REPLY: u64 = 4;
pub const LOAD: u64 = 5;
// Kopf der Nachricht in Seite 0.
pub const EVENT: u64 = 0;
pub const WIDTH_IN: u64 = 8;
pub const HEIGHT_IN: u64 = 16;
pub const A: u64 = 24;
pub const B: u64 = 32;
pub const ONLINE: u64 = 40;
pub const ACTIVE: u64 = 48;
pub const FREE: u64 = 56;
pub const OP: u64 = 64;
pub const ARG: u64 = 72;
pub const LEN: u64 = 80;
pub const NPAINT: u64 = 88;
pub const UNSAVED: u64 = 96;
pub const COUNT: u64 = 104;
pub const CLIP: u64 = 112;
pub const MODAL: u64 = 120;
pub const NAME: u64 = 256;
pub const NEWNAME: u64 = 320;
// Aufrufe. Nur EL1 entscheidet anhand des Senders über die Ausführung.
pub const LAUNCH: u64 = 1;
pub const SAVE: u64 = 2;
pub const GENERATE: u64 = 3;
pub const CLASSIFY: u64 = 4;
pub const OPEN: u64 = 5;
pub const MKFILE: u64 = 6;
pub const MKDIR: u64 = 7;
pub const RENAME: u64 = 8;
pub const COPY: u64 = 9;
pub const CUT: u64 = 10;
pub const PASTE: u64 = 11;
pub const REMOVE: u64 = 12;
pub const UP: u64 = 13;

pub const ITEM_BYTES: u64 = 32;
pub const CMD_BYTES: u64 = 128;
pub const MAX_CMDS: u64 = 96;
pub const TEXT_BYTES: u64 = 104;
pub const LABEL: u64 = 1;
pub const PANEL: u64 = 2;
pub const NUMBER: u64 = 3;
