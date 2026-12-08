#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rating {
    Harmless,
    MostlyHarmless,
    Poor,
    Average,
    AboveAverage,
    Competent,
    Dangerous,
    Deadly,
    Elite,
}

#[allow(dead_code)]
impl Rating {
    pub fn from_points(points: u32) -> Self {
        match points {
            0..=2_303 => Self::Harmless,
            2_304..=4_351 => Self::MostlyHarmless,
            4_352..=8_447 => Self::Poor,
            8_448..=16_639 => Self::Average,
            16_640..=33_023 => Self::AboveAverage,
            33_024..=196_607 => Self::Competent,
            196_608..=720_895 => Self::Dangerous,
            720_896..=1_703_935 => Self::Deadly,
            _ => Self::Elite,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Harmless => "Harmless",
            Self::MostlyHarmless => "Mostly Harmless",
            Self::Poor => "Poor",
            Self::Average => "Average",
            Self::AboveAverage => "Above Average",
            Self::Competent => "Competent",
            Self::Dangerous => "Dangerous",
            Self::Deadly => "Deadly",
            Self::Elite => "ELITE",
        }
    }
}