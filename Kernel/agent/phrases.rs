//! Dieselbe kleine Grammatik läuft im EL0-Planer und bei der Prüfung in EL1.
//! Das Ergebnis enthält nur Absicht und Beginn des Arguments im Original.
use super::token_byte;
pub const PICK: u64 = 1;
pub const SHOW: u64 = 2;
pub const FORGET: u64 = 3;
pub const FIND: u64 = 4;
pub const MORE: u64 = 5;
pub const HIT: u64 = 6;
pub const READ: u64 = 7;
pub const CONTINUE: u64 = 8;
pub const AGAIN: u64 = 9;
pub const NOTE: u64 = 10;
pub const BACKUP: u64 = 11;
pub const PREVIOUS: u64 = 12;
pub const FIND_IN: u64 = 13;
pub const PICK_AFTER: u64 = 14;
fn skip(p: u64, n: u64, mut i: u64) -> u64 {
    while i < n && token_byte(p + i) == 32 {
        i = i + 1;
    }
    i
}
fn prefix(p: u64, n: u64, mut i: u64, phrase: u64) -> u64 {
    let mut j = 0u64;
    while token_byte(phrase + j) != 0 {
        if i >= n {
            return 0;
        }
        let c = token_byte(p + i);
        let lower = if c >= 65 && c <= 90 { c + 32 } else { c };
        if token_byte(phrase + j) != lower {
            return 0;
        }
        if c == 32 {
            i = skip(p, n, i);
        } else {
            i = i + 1;
        }
        j = j + 1;
    }
    if i < n && token_byte(p + i) != 32 && token_byte(p + i) != 63 {
        return 0;
    }
    skip(p, n, i)
}

pub fn parse(p: u64, n: u64) -> u64 {
    let mut i = skip(p, n, 0);
    if i < n && token_byte(p + i) == 47 {
        i = skip(p, n, i + 1);
    }
    let please = prefix(p, n, i, b"bitte\0" as *const _ as u64);
    if please != 0 {
        i = please;
    }
    let after = prefix(p, n, i, b"projekt\0" as *const _ as u64);
    if after != 0 {
        let mut end = n;
        while end > after && (token_byte(p + end - 1) == 32 || token_byte(p + end - 1) == 63) {
            end = end - 1;
        }
        if end >= after + 8
            && token_byte(p + end - 8) == 32
            && prefix(p, end, end - 7, b"oeffnen\0" as *const _ as u64) == end
        {
            return PICK_AFTER | (after << 8);
        }
    }
    macro_rules! phrase {
        ($action:expr,$args:expr,$($word:literal),+) => {
            $(
                let at=prefix(p,n,i,$word as *const _ as u64);
                if at!=0 && ($args || at==n || (at+1==n && token_byte(p+at)==63)) {
                    return $action|(at<<8);
                }
            )+
        };
    }
    phrase!(
        PICK,
        true,
        b"oeffne projekt\0",
        b"oeffne das projekt\0",
        b"arbeite mit projekt\0",
        b"arbeite im projekt\0",
        b"arbeite mit\0",
        b"nutze projekt\0",
        b"wechsle zu projekt\0",
        b"zeige projekt\0"
    );
    phrase!(
        SHOW,
        false,
        b"zeige das projekt\0",
        b"zeige mir das projekt\0",
        b"welches projekt ist aktiv\0",
        b"was ist im projekt\0",
        b"zeige die dateien\0"
    );
    phrase!(
        FORGET,
        false,
        b"vergiss das projekt\0",
        b"vergiss projekt\0",
        b"kontext loeschen\0"
    );
    phrase!(
        AGAIN,
        false,
        b"erneut suchen\0",
        b"nochmal suchen\0",
        b"suche erneut\0"
    );
    phrase!(
        FIND_IN,
        true,
        b"was steht im projekt\0",
        b"suche im projekt\0"
    );
    phrase!(
        FIND,
        true,
        b"wo finde ich\0",
        b"was sagt das projekt zu\0",
        b"was steht zu\0",
        b"was steht ueber\0",
        b"was wissen wir ueber\0",
        b"was findest du zu\0",
        b"gibt es etwas zu\0",
        b"suche nach\0",
        b"suche\0",
        b"finde\0",
        b"wo steht\0",
        b"und zu\0",
        b"und\0"
    );
    phrase!(
        MORE,
        false,
        b"mehr\0",
        b"mehr treffer\0",
        b"weitere treffer\0"
    );
    phrase!(PREVIOUS, false, b"vorige treffer\0", b"zurueck\0");
    phrase!(
        HIT,
        true,
        b"lies treffer\0",
        b"zeige treffer\0",
        b"treffer\0"
    );
    phrase!(CONTINUE, false, b"lies weiter\0", b"weiterlesen\0");
    phrase!(
        READ,
        true,
        b"lies die datei\0",
        b"lies datei\0",
        b"zeige mir die datei\0"
    );
    phrase!(NOTE, true, b"erstelle eine notiz\0", b"notiere\0");
    phrase!(
        BACKUP,
        false,
        b"sichere dieses projekt\0",
        b"sichere das projekt\0"
    );
    0
}
