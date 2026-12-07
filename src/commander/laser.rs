#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Laser {
    Pulse,
    Beam,
    Military,
    Mining,
    Super,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaserPosition {
    Front,
    Rear,
    Left,
    Right,
}

impl Laser {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pulse => "Pulse Laser",
            Self::Beam => "Beam Laser",
            Self::Military => "Military Laser",
            Self::Mining => "Mining Laser",
            Self::Super => "Super Laser",
        }
    }
}

impl LaserPosition {
    pub fn name(self) -> &'static str {
        match self {
            Self::Front => "Front",
            Self::Rear => "Rear",
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }
}