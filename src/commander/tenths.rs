use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tenths(pub(crate) u32);

impl Tenths {
    pub fn whole(self) -> u32 {
        self.0 / 10
    }

    pub fn fraction(self) -> u8 {
        (self.0 % 10) as u8
    }

    #[allow(dead_code)]
    pub fn as_tenths(self) -> u32 {
        self.0
    }
}

impl fmt::Display for Tenths {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.whole(), self.fraction())
    }
}