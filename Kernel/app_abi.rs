//! ABI between EL1 and isolated EL0 apps. Sizes and offsets are in bytes.
//! Each message and drawing command fits in a single 4 KiB page.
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
pub const SHOW_INFO: u64 = 6;
// Wheel direction in A (1 up, 2 down), detents in B (1..4).
pub const WEB_SCROLL: u64 = 7;

// Message header on page 0.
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
// Requests. EL1 alone authorizes each operation based on the sender.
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
pub const CAPTION: u64 = 4;
pub const CENTER: u64 = 5;
pub const HEADING: u64 = 6;
pub const EMBLEM: u64 = 7;
pub const SMALL: u64 = 8;
pub const STRONG: u64 = 9;
pub const TILE: u64 = 10;
pub const CONTROL: u64 = 11;

// Each agent request runs in a short-lived process separate from the
// parser and decoder. Offsets refer to page 0.
pub const PLANNER: u64 = 9;
pub const IS_GGUF: u64 = 128;
pub const IS_SEALED: u64 = 136;
pub const PLAN_OFFSET: u64 = 144;
pub const ASK: u64 = 20;
pub const STATUS: u64 = 21;
pub const LIST: u64 = 22;
pub const INSPECT: u64 = 23;
pub const NEW_DIR: u64 = 24;
pub const NEW_TEXT: u64 = 25;
pub const DESK: u64 = 26;
pub const OPEN_APP: u64 = 27;
pub const GUIDE: u64 = 28;
pub const END_CHAT: u64 = 29;
pub const INVALID: u64 = 30;
pub const BROWSE: u64 = 31;
pub const DOCUMENT_SIZE: u64 = 152;
pub const DOCUMENT_OFFSET: u64 = 160;
pub const PROJECT: u64 = 32;
pub const BUSY: u64 = 168;

// Window ID 6 is independent of the decoder process ID.
pub const WEB: u64 = 6;
// Drawing resource only. LumaFLY shares the Luma EL0 instance.
pub const FLY_ICON: u64 = 7;
pub const WEB_PROCESS: u64 = 10;
// Process 11 is reserved by the external application runtime (ASID 138).
pub const SCRIPT_A_PROCESS: u64 = 12;
pub const SCRIPT_B_PROCESS: u64 = 13;
pub const FETCH: u64 = 14;
pub const NETWORK: u64 = 176;
pub const JOB: u64 = 184;
pub const WATCH: u64 = 33;
pub const JOBS: u64 = 34;
pub const STOP: u64 = 35;
pub const DRAFT: u64 = 36;
pub const URL_LIMIT: u64 = 512;
// Transport, local file and asset limit. Only complete document responses
// can expand further in the browser's own address space. The HTML parser
// encodes a source offset in 20 bits.
pub const BODY_LIMIT: u64 = 262144;
pub const DOCUMENT_LIMIT: u64 = 1 << 20;
pub const WEB_BODY_PAGE: u64 = 32;
pub const WEB_PENDING: u64 = 232;
pub const WEB_LIVE: u64 = 240;
pub const WEB_CONNECT: u64 = 68;
pub const WEB_CANCEL: u64 = 69;
// Page numbers here are logical indices for Program::page. Above the
// guarded stack, three private L3 tables hold styles, assets, saved tabs
// and disposable decoder buffers. The active document stays below it.
pub const WEB_ENCODING: u64 = 320;
pub const WEB_GZIP: u64 = 1;
pub const WEB_LATIN1: u64 = 2;
pub const WEB_KIND: u64 = 264;
pub const WEB_PROOF: u64 = 272;
pub const WEB_LEFT: u64 = 304;
pub const WEB_RESULT: u64 = 312;
pub const WEB_DOCS: u64 = 280;
pub const WEB_ASSET: u64 = 70;
pub const WEB_ARRIVED: u64 = 71;
pub const WEB_BITMAP: u64 = 14;
pub const WEB_URL_PAGE: u64 = 29;
pub const WEB_EXTRA: u64 = WEB_BODY_PAGE + (DOCUMENT_LIMIT >> 12);
pub const WEB_BASE: u64 = 0x80200000;
pub const WEB_POST: u64 = 72;
pub const WEB_CLEAR: u64 = 73;
pub const WEB_POST_LEN: u64 = 328;
pub const WEB_POST_PAGE: u64 = 30;
pub const WEB_POST_LIMIT: u64 = 4096;
pub const WEB_COOKIES: u64 = 336;
pub const WEB_SLOT: u64 = 93;
pub const WEB_FETCH_TYPE: u64 = 352;
// A focused form may consume Tab locally. All other windows keep
// the desktop's normal window-switching behavior.
pub const WEB_FORM_FOCUS: u64 = 360;
pub const WEB_PIXELS: u64 = 20;
pub const WEB_LAYOUT: u64 = WEB_EXTRA + 3 * WEB_SLOT;
// One shared page of compiled CSS expressions for the active document.
pub const WEB_MATH: u64 = WEB_LAYOUT + 8;
pub const WEB_SAVED: u64 = WEB_MATH + 1;
pub const WEB_BUFFER: u64 = WEB_SAVED + 3 * (DOCUMENT_LIMIT >> 12);
pub const WEB_FETCH_API: u64 = 74;
pub const WEB_AUTHORIZE: u64 = 75;
pub const WEB_FETCH_PROMPT: u64 = 76;
pub const WEB_AUTH_PROMPT: u64 = 77;
pub const WEB_AUTH_CONFIRM: u64 = 78;
pub const WEB_AUTH_RESULT: u64 = 79;
pub const WEB_AUTH_CANCEL: u64 = 80;
pub const WEB_AUTH_BYTES: u64 = 544;
pub const WEB_REVIEW_CODE: u64 = 90;
pub const WEB_FETCH_KIND: u64 = 4;
pub const WEB_FETCH_LIMIT: u64 = 4096;
pub const WEB_PAGES: u64 = WEB_BUFFER + 64 + 64 + 96;
pub const WEB_TABLES: u64 = (WEB_PAGES - WEB_EXTRA + 511) >> 9;
// A portrait frame can contain 112 visible lines. During DRAW only, the
// decoder is inactive. Reuse 13 of its 96 scratch pages for 416 additional
// display commands. The kernel resets NPAINT on every new app event.
pub const WEB_PAINT: u64 = WEB_BUFFER + 64 + 64;
pub const WEB_MAX_CMDS: u64 = MAX_CMDS + 13 * 32;
pub const LOCAL_PAGE: u64 = 8;
pub const LOCAL_FILE: u64 = 9;
pub const PROGRESS: u64 = 192;
pub const TLS_OK: u64 = 200;

// Goals and internal search in the short-lived EL0 planner.
pub const GOAL: u64 = 37;
pub const SEARCH: u64 = 38;
pub const PROJ_DIALOG: u64 = 39;

// Fixed local UI elements only. The guest cannot supply addresses.
pub const WELCOME: u64 = 208;
pub const APPEARANCE: u64 = 216;
pub const LANGUAGE: u64 = 224; // Index in locales/registry.json

// Read-only projection for System. Counts include private records. There
// are no keys, values, addresses or database operations in this view.
pub const DB_STATE: u64 = 232;
pub const DB_COUNT: u64 = 240;
pub const DB_CAPACITY: u64 = 248;
pub const DB_OFFLINE: u64 = 0;
pub const DB_READY: u64 = 1;
pub const DB_RECOVERED: u64 = 2;
pub const DB_DAMAGED: u64 = 3;
pub const DB_FULL: u64 = 4;
pub const APP_DATA: u64 = 0x80080000;
pub const CHANGE_STYLE: u64 = 40;
pub const CHANGE_LANGUAGE: u64 = 41;
pub const LANDSCAPE: u64 = 12;
pub const LUMAFLY: u64 = 42;
// EL1 asks Web to reserve a fresh tab (A = 1) before copying a local
// document. Only OP = FLOW_TAB acknowledges success. A = 0 cancels it.
pub const FLOW_TAB: u64 = 43;
// Files sends the selected row in ARG when its rename/delete dialog opens.
pub const FILE_GUARD: u64 = 44;
// System can acknowledge a Pulse notification. No process address or
// command, user text, model prompt or filesystem name crosses this ABI.
// 45 and 46 are reserved for LumaScript EVALUATE and RESULT.
pub const ACK_PULSE: u64 = 47;
pub const OPEN_PULSE: u64 = 48;
pub const PULSE_TAB: u64 = 3;
// The window manager renders this pane and owns the consent button.
pub const UPDATES_TAB: u64 = 4;
// System-only drawing command, no guest-supplied pointers or samples.
pub const PULSE_CHART: u64 = 13;
// Control requests carry the role in ARG and its current serial in LEN.
pub const PULSE_STOP: u64 = 49;
pub const PULSE_RESTART: u64 = 50;
pub const PULSE_CANCEL: u64 = 51;
pub const PULSE_DENIED: u64 = 52;
pub const PULSE_SELECT: u64 = 53;
pub const OPEN_DEVICES: u64 = 54;
pub const OPEN_HISTORY: u64 = 55;
pub const OPEN_RESOURCES: u64 = 56;
// System page 0. Only aggregate counters and a bounded list of fixed
// size rows, each smaller than the unused tail of this message page.
pub const PULSE_COUNT: u64 = 384;
pub const PULSE_ALERTS: u64 = 392;
pub const PULSE_MODEL: u64 = 400; // Last model size in bytes
pub const PULSE_TOKENS: u64 = 408;
pub const PULSE_RATE: u64 = 416; // Tenths of a token per second
pub const PULSE_WATCH: u64 = 424;
pub const PULSE_ALERT_ID: u64 = 432;
pub const PULSE_REASON: u64 = 440;
pub const PULSE_RUNS: u64 = 448;
pub const PULSE_MODEL_ID: u64 = 456;
pub const PULSE_WORKERS: u64 = 464;
// Four CPU readings in tenths of a percent, followed by session totals.
pub const PULSE_CPU: u64 = 472;
pub const PULSE_RESTARTS: u64 = 504;
pub const PULSE_BLOCKED: u64 = 512;
pub const PULSE_WINDOW_US: u64 = 520;
// Each row holds process type, calls, elapsed microseconds, private
// frames, state, threads, last duration, errors, CPU load, restarts,
// current instance serial and capabilities (stop/restart/dirty/stopped).
pub const PULSE_ROWS: u64 = 528;
pub const PULSE_STRIDE: u64 = 96;
pub const PULSE_LIMIT: u64 = 16;
pub const PULSE_PENDING: u64 = 2080;
pub const PULSE_TARGET: u64 = 2088;
pub const PULSE_SERIAL: u64 = 2096;
pub const PULSE_RESULT: u64 = 2104;
// CPU, system memory and AI in tenths of a percent. History stays in EL1.
pub const PULSE_VALUES: u64 = 2112;
pub const PULSE_POINTS: u64 = 2136;
pub const PULSE_SPAN: u64 = 2144;
pub const PULSE_TINY: u64 = 2152;
pub const PULSE_PEAKS: u64 = 2160;
// System memory in bytes. Reserved space excludes committed pages.
pub const PULSE_RAM_USED: u64 = 2184;
pub const PULSE_RAM_TOTAL: u64 = 2192;
pub const PULSE_RAM_RESERVED: u64 = 2200;
// Four u64 values each, in RX / TX / read / write order.
pub const PULSE_IO_RATES: u64 = 2208;
pub const PULSE_IO_TOTALS: u64 = 2240;
pub const PULSE_IO_PEAKS: u64 = 2272;
// Online network / block, valid GPU / NPU readings, GPU / NPU present.
pub const PULSE_DEVICES: u64 = 2304;
// Parts per million, meaningful only with the corresponding valid bit.
pub const PULSE_GPU: u64 = 2312;
pub const PULSE_NPU: u64 = 2320;
// In the same order as PULSE_ROWS. Sizes in bytes, four rates in B/s,
// four totals in bytes, and two reserved words. No addresses or paths.
pub const PULSE_RESOURCES: u64 = 2336;
pub const PULSE_RESOURCE_STRIDE: u64 = 96;
pub const PULSE_OPT_MODE: u64 = 3600;
pub const PULSE_OPT_REASON: u64 = 3608;
pub const PULSE_OPT_TARGET: u64 = 3616;
pub const PULSE_OPT_ACTIONS: u64 = 3624;
pub const FLY_PULSE: u64 = 3872;

// Notes and Luma Code share the editor on page 2. EL1 writes up to ten
// NUL-terminated result lines on page 4, with a 64-byte stride. Git
// revisions start at 1. GIT_LOG with ARG = 0 starts at the latest revision.
pub const CODE_RUN: u64 = 57;
pub const GIT_STATUS: u64 = 58;
pub const GIT_COMMIT: u64 = 59;
pub const GIT_LOG: u64 = 60;
pub const GIT_DIFF: u64 = 61;
pub const GIT_EXPORT: u64 = 62;
pub const GIT_RESTORE: u64 = 63;

// Notes can enumerate the current project or request a new root project.
// The kernel owns selection and authorization. OPEN takes one listed ID,
// NEW takes a bounded NUL-terminated leaf name on page 0, never a path.
// A successful switch sends LOAD for the new editor contents before REPLY.
pub const CODE_PROJECT_LIST: u64 = 64;
pub const CODE_PROJECT_NEW: u64 = 65;
pub const CODE_FILE_NEW: u64 = 66;
pub const CODE_FILE_OPEN: u64 = 67;
pub const CODE_INPUT_NAME: u64 = 608; // 15 ASCII characters and NUL
pub const CODE_FOLDER: u64 = 640; // current name, empty outside a project
pub const CODE_FILE_COUNT: u64 = 656;
pub const CODE_FILES: u64 = 672; // each row contains name[16], id: u64
pub const CODE_FILE_STRIDE: u64 = 24;
pub const CODE_FILE_LIMIT: u64 = 8;
pub const CODE_VIEW: u64 = 64; // Page 1. Zero selects Notes, otherwise Luma Code.
