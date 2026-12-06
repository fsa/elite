use std::fmt;

impl fmt::Display for Equipment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:width$}", self.name(), width = f.width().unwrap_or(0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Equipment {
    LargeCargoBay,
    EcmSystem,
    FuelScoops,
    EscapePod,
    EnergyBomb,
    EnergyUnit,
    DockingComputer,
    GalacticHyperspace,
}

impl Equipment {
    pub fn all() -> impl Iterator<Item = Self> {
        [
            Self::LargeCargoBay,
            Self::EcmSystem,
            Self::FuelScoops,
            Self::EscapePod,
            Self::EnergyBomb,
            Self::EnergyUnit,
            Self::DockingComputer,
            Self::GalacticHyperspace,
        ]
        .into_iter()
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::LargeCargoBay => "Large Cargo Bay",
            Self::EcmSystem => "E.C.M. System",
            Self::FuelScoops => "Fuel Scoops",
            Self::EscapePod => "Escape Pod",
            Self::EnergyBomb => "Energy Bomb",
            Self::EnergyUnit => "Energy Unit",
            Self::DockingComputer => "Docking Computer",
            Self::GalacticHyperspace => "Galactic Hyperspace",
        }
    }
}
