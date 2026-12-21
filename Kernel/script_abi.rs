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

// Standalone script windows. Each receives only its own validated descriptor.
pub const WINDOW: u64 = 68;
pub const PREVIEW: u64 = 69;
pub const RICH: u64 = 3;
pub const LIST: u64 = 3;
pub const APPEND: u64 = 4;
pub const SHOW: u64 = 1;
pub const FIELD: u64 = 2;
pub const ROWS: u64 = 3;
// Window -> kernel operations (app_abi::OP, ARG). Slots and rows are one-based.
pub const ACT_BUTTON: u64 = 80;
pub const ACT_SAVE: u64 = 81;
pub const ACT_REMOVE: u64 = 82;
pub const ACT_RESET: u64 = 83;
pub const ACT_SOURCE: u64 = 84;

// Planner page 0. INPUTS is a 4 x 32 byte table indexed by variable,
// length u64 then up to 24 literal UTF-8 bytes. 0 means empty.
pub const EVENT_OP: u64 = 288;
pub const EVENT_ARG: u64 = 296;
pub const HAS_STATE: u64 = 304;
pub const INPUTS: u64 = 320;
pub const INPUT_BYTES: u64 = 128;
pub const SAVED: u64 = 512;

// Result page 1. KIND = RICH. TITLE, NAME, COUNT (buttons), MESSAGE,
// ROLLOVER as before. Controls follow declaration order.
pub const VAR_COUNT: u64 = 456;
pub const VARS: u64 = 464;
pub const VAR_SIZE: u64 = 80;
pub const VAR_TYPE: u64 = 0;
pub const VAR_VIEW: u64 = 8;
pub const VAR_NAME: u64 = 16;
pub const VAR_LABEL: u64 = 32;
pub const KEYS: u64 = 784;
pub const KEY_SIZE: u64 = 64;
pub const KEY_OP: u64 = 0;
pub const KEY_VAR: u64 = 8;
pub const KEY_LABEL: u64 = 16;
// Snapshot: 4 slots of 32 bytes (Int u64, Text NUL-terminated up to
// 24 bytes, List length u64) then 8 rows of NUL-terminated UTF-8.
pub const VALUES: u64 = 1040;
pub const SLOT: u64 = 32;
pub const ENTRIES: u64 = VALUES + 128;
pub const MAX_ROWS: u64 = 8;
pub const STATE_BYTES: u64 = 384;
// Storage choice only. A window cannot supply a path, DB key or owner ID.
pub const DATABASE: u64 = VALUES + STATE_BYTES;
pub const WINDOW_BYTES: u64 = DATABASE + 8;
pub const E_FORM: u64 = 14;
pub const E_FULL: u64 = 15;
pub const E_ROW: u64 = 16;
pub const START_OFFSET: u64 = 3200;
pub const END_OFFSET: u64 = 3208;
pub const PREVIEW_ID: u64 = 3216;
pub const ACT_CLOSE: u64 = 85;
