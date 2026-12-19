//! Minimale Definitionen für den gewählten no_core-Compiler.
//! Die Operationen auf u64 werden vom Compiler als CPU-Operationen erzeugt.
//! Kein allgemeines Trait-System und kein eigener Ersatz für libcore.
#[lang = "sized"]
pub trait Sized {}
#[lang = "copy"]
pub trait Copy {}
impl Copy for bool {}
impl Copy for u8 {}
impl Copy for u32 {}
impl Copy for u64 {}
impl Copy for usize {}
impl<T: ?Sized> Copy for &T {}
impl<T: ?Sized> Copy for *const T {}
impl<T: ?Sized> Copy for *mut T {}
#[lang = "legacy_receiver"]
pub trait LegacyReceiver {}
impl<T: ?Sized> LegacyReceiver for &mut T {}
impl<T: ?Sized> LegacyReceiver for &T {}
#[lang = "freeze"]
pub unsafe auto trait Freeze {}
#[lang = "unpin"]
pub auto trait Unpin {}

macro_rules! op {
    ($lang:literal, $trait:ident, $func:ident, $sym:tt) => {
        #[lang=$lang]
        pub trait $trait<Rhs=Self> {type Output; fn $func(self, rhs:Rhs)->Self::Output;}
        impl $trait for u64 {
            type Output = u64;
            fn $func(self, rhs:u64)->u64 { self $sym rhs }
        }
    };
}
op!("add", Add, add, +);
op!("sub", Sub, sub, -);
op!("mul", Mul, mul, *);
op!("bitand", BitAnd, bitand, &);
op!("bitor", BitOr, bitor, |);
op!("shl", Shl, shl, <<);
op!("shr", Shr, shr, >>);

#[lang = "not"]
pub trait Not {
    type Output;
    fn not(self) -> Self::Output;
}
impl Not for bool {
    type Output = bool;
    fn not(self) -> bool {
        !self
    }
}
#[lang = "eq"]
pub trait PartialEq<Rhs: ?Sized = Self> {
    fn eq(&self, other: &Rhs) -> bool;
    fn ne(&self, other: &Rhs) -> bool;
}
impl PartialEq for u64 {
    fn eq(&self, o: &u64) -> bool {
        *self == *o
    }
    fn ne(&self, o: &u64) -> bool {
        *self != *o
    }
}
#[lang = "partial_ord"]
pub trait PartialOrd<Rhs: ?Sized = Self>: PartialEq<Rhs> {
    fn lt(&self, other: &Rhs) -> bool;
    fn le(&self, other: &Rhs) -> bool;
    fn gt(&self, other: &Rhs) -> bool;
    fn ge(&self, other: &Rhs) -> bool;
}
impl PartialOrd for u64 {
    fn lt(&self, o: &u64) -> bool {
        *self < *o
    }
    fn le(&self, o: &u64) -> bool {
        *self <= *o
    }
    fn gt(&self, o: &u64) -> bool {
        *self > *o
    }
    fn ge(&self, o: &u64) -> bool {
        *self >= *o
    }
}

// Muster mit benannten u64-Konstanten, etwa die Fenster-IDs.
#[lang = "structural_peq"]
pub trait StructuralPartialEq {}
impl StructuralPartialEq for u64 {}
