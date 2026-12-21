//! LumaScript runs in a fresh planner process. EL1 supplies only a source
//! page and scalar inputs. Results are offsets into the private result page,
//! never pointers. Only the validated prefix is sent to the desktop.
pub const EVALUATE: u64 = 45;
pub const RESULT: u64 = 46;
pub const EDIT: u64 = 256;
pub const PRESENT: u64 = 64;
pub const RETRY: u64 = 65;
pub const STUDIO: u64 = 66;
pub const LIBRARY: u64 = 67;
pub const ITEMS: u64 = 64;
pub const ITEM_SIZE: u64 = 24;
pub const MAX_ITEMS: u64 = 42;

// Page 0. Source length uses app_abi::LEN. Source occupies page 2.
pub const PRESS: u64 = 256;
// Restore a value supplied by the kernel without applying a button action.
pub const RESTORE: u64 = 4;
pub const CURRENT: u64 = 264;
pub const LINE: u64 = 272;
pub const COLUMN: u64 = 280;

// Page 1. The desktop receives a copy on its own page 3.
pub const KIND: u64 = 0;
pub const VALUE: u64 = 8;
pub const COUNT: u64 = 16;
pub const TIMER: u64 = 24;
pub const TIME: u64 = 32;
pub const ACTION: u64 = 40;
pub const BUTTON_OP: u64 = 48;
pub const OPERAND: u64 = 72;
pub const NAME: u64 = 96;
pub const STRIDE: u64 = 40;
pub const TITLE: u64 = 112;
pub const LABEL: u64 = 152;
pub const MESSAGE: u64 = 192;
pub const BUTTONS: u64 = 232;
pub const TARGET: u64 = 352;
pub const TYPE: u64 = 408;
pub const DISPLAY: u64 = 416;
pub const ROLLOVER: u64 = 448;
pub const BYTES: u64 = 456;
pub const INITIAL: u64 = 1000000;
pub const INT: u64 = 1;
pub const TEXT: u64 = 2;

pub const APP: u64 = 1;
pub const AUTOMATION: u64 = 2;
pub const ADD: u64 = 1;
pub const SUB: u64 = 2;
pub const SET: u64 = 3;
pub const ONCE: u64 = 1;
pub const EVERY: u64 = 2;
pub const DAILY: u64 = 3;
pub const WEEKDAYS: u64 = 4;
pub const REMIND: u64 = 1;
pub const REVIEW: u64 = 2;
pub const HANDOFF: u64 = 3;

pub const OK: u64 = 0;
pub const E_BLOCK: u64 = 1;
pub const E_SYNTAX: u64 = 2;
pub const E_TYPE: u64 = 3;
pub const E_NAME: u64 = 4;
pub const E_VALUE: u64 = 5;
pub const E_REF: u64 = 6;
pub const E_BUTTON: u64 = 7;
pub const E_TIME: u64 = 8;
pub const E_ACTION: u64 = 9;
pub const E_RANGE: u64 = 10;
pub const E_ORDER: u64 = 11;
pub const E_LABEL: u64 = 12;
pub const E_SIZE: u64 = 13;
