#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rank {
    Lieutenant,
    Captain,
    Major,
    Colonel,
    General
}

impl Rank {
    pub fn from_value(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Lieutenant),
            2 => Some(Self::Captain),
            3 => Some(Self::Major),
            4 => Some(Self::Colonel),
            5..=7 => Some(Self::General),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Lieutenant => "Lieutenant",
            Self::Captain => "Captain",
            Self::Major => "Major",
            Self::Colonel => "Colonel",
            Self::General => "General",
        }
    }
}