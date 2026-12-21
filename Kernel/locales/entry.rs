//! Every entry starts with one little-endian (offset, length) pair per locale.
//! All offsets point into the same immutable object. The index comes from the
//! kernel or the ELF environment, so always bound it before accessing the table.
pub struct Entry {
    pub data: *const u8,
}

impl Entry {
    fn field(self, id: u64, offset: u64) -> u64 {
        let slot = if id < super::COUNT { id } else { 0 };
        let p = self.data as u64 + slot * 4 + offset;
        unsafe { *(p as *const u8) as u64 | ((*((p + 1) as *const u8) as u64) << 8) }
    }
    pub fn ptr_for(self, id: u64) -> *const u8 {
        (self.data as u64 + self.field(id, 0)) as *const u8
    }
    pub fn ptr(self) -> *const u8 {
        self.ptr_for(crate::language_id())
    }
    pub fn addr(self) -> u64 {
        self.ptr() as u64
    }
    pub fn len(self) -> u64 {
        self.field(crate::language_id(), 2)
    }
}

impl crate::lang::Copy for Entry {}
