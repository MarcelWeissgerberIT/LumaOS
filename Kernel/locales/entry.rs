//! Both translations live in read-only memory. Consult the current locale on
//! each lookup so a window can stay alive across a language change.
pub struct Entry {
    pub en: *const u8,
    pub de: *const u8,
    pub en_len: u64,
    pub de_len: u64,
}

impl Entry {
    #[inline(always)]
    pub fn ptr_for(self, id: u64) -> *const u8 {
        if id == 1 {
            self.de
        } else {
            self.en
        }
    }

    #[inline(always)]
    pub fn ptr(self) -> *const u8 {
        if crate::german() {
            self.de
        } else {
            self.en
        }
    }

    #[inline(always)]
    pub fn addr(self) -> u64 {
        self.ptr() as u64
    }

    #[inline(always)]
    pub fn len(self) -> u64 {
        if crate::german() {
            self.de_len
        } else {
            self.en_len
        }
    }
}

impl crate::lang::Copy for Entry {}
