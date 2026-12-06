use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Commodity {
    Food,
    Textiles,
    Radioactives,
    Slaves,
    LiquorWines,
    Luxuries,
    Narcotics,
    Computers,
    Machinery,
    Alloys,
    Firearms,
    Furs,
    Minerals,
    Gold,
    Platinum,
    GemStones,
    AlienItems,
}

impl Commodity {
    pub fn index(self) -> usize {
        match self {
            Self::Food => 0,
            Self::Textiles => 1,
            Self::Radioactives => 2,
            Self::Slaves => 3,
            Self::LiquorWines => 4,
            Self::Luxuries => 5,
            Self::Narcotics => 6,
            Self::Computers => 7,
            Self::Machinery => 8,
            Self::Alloys => 9,
            Self::Firearms => 10,
            Self::Furs => 11,
            Self::Minerals => 12,
            Self::Gold => 13,
            Self::Platinum => 14,
            Self::GemStones => 15,
            Self::AlienItems => 16,
        }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        [
            Self::Food,
            Self::Textiles,
            Self::Radioactives,
            Self::Slaves,
            Self::LiquorWines,
            Self::Luxuries,
            Self::Narcotics,
            Self::Computers,
            Self::Machinery,
            Self::Alloys,
            Self::Firearms,
            Self::Furs,
            Self::Minerals,
            Self::Gold,
            Self::Platinum,
            Self::GemStones,
            Self::AlienItems,
        ]
        .into_iter()
    }
}

impl fmt::Display for Commodity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Food => "Food",
            Self::Textiles => "Textiles",
            Self::Radioactives => "Radioactives",
            Self::Slaves => "Slaves",
            Self::LiquorWines => "Liquor/Wines",
            Self::Luxuries => "Luxuries",
            Self::Narcotics => "Narcotics",
            Self::Computers => "Computers",
            Self::Machinery => "Machinery",
            Self::Alloys => "Alloys",
            Self::Firearms => "Firearms",
            Self::Furs => "Furs",
            Self::Minerals => "Minerals",
            Self::Gold => "Gold",
            Self::Platinum => "Platinum",
            Self::GemStones => "Gem-Stones",
            Self::AlienItems => "Alien Items",
        };

        write!(f, "{name:width$}", width = f.width().unwrap_or(0))
    }
}