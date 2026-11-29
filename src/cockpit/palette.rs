//! Палитра кокпита и цвета в зависимости от типа корабля.
//!
//! Здесь только цвета: сами индикаторы и геометрия о них не знают и получают
//! готовый [`CockpitStyle`] от вызывающего кода.

/// Цвет линий кокпита — «белый» ZX (ink 7), как в оригинальном растре.
pub const FRAME_COLOR: u32 = 0xFFD7_D7D7;
/// Красный индикатор опасности и цвет рамки при попадании.
pub const DANGER_COLOR: u32 = 0xFFFF_4040;
/// Зелёный индикатор опасности (`IndDanger = 0x04`).
pub const DANGER_GREEN: u32 = 0xFF00_D700;
/// Жёлтый индикатор опасности (`IndDanger = 0x06`).
pub const DANGER_YELLOW: u32 = 0xFFD7_D700;
/// Фон кокпита (paper 0).
pub const BACKGROUND: u32 = 0xFF00_0000;
/// Зелёный круг планеты на компасе.
pub const COMPASS_PLANET: u32 = 0xFF00_D700;
/// Синеватый металлический круг станции на компасе.
/// Цвет намеренно не из палитры ZX: станция должна читаться отдельно от тел.
pub const COMPASS_STATION: u32 = 0xFF4A_A8_FF;
/// Белый круг солнца на компасе.
pub const COMPASS_SUN: u32 = FRAME_COLOR;
/// Цвет длинных клеток без спасательной капсулы — красный (ZX paper 2).
pub const BAR_RED: u32 = 0xFFD7_0000;
/// Цвет длинных клеток при вылете со спасательной капсулой — фиолетовый (ZX paper 3).
pub const BAR_MAGENTA: u32 = 0xFFD7_00D7;
/// Зелёная клетка наведения ракеты (`Missile1 == 1`, ZX paper 4).
pub const MISSILE_TARGET_GREEN: u32 = 0xFF00_D700;
/// Красная клетка захваченной цели (`Missile1 == 2`, ZX paper 2).
pub const MISSILE_LOCK_RED: u32 = BAR_RED;

/// Цвета кокпита: линии рамки вида, линии панели и фон длинных клеток.
///
/// `line` и `panel_line` разделены намеренно: во время первой миссии рамка
/// обзорного окна красная, а нижняя панель остаётся белой и краснеет только
/// на вспышку попадания.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CockpitStyle {
    /// Цвет главной рамки вокруг обзорного окна.
    pub line: u32,
    /// Цвет рамки и линий нижней панели.
    pub panel_line: u32,
    pub bar: u32,
}

impl CockpitStyle {
    /// Обычный корабль и заставка: белые линии, красные полосы.
    pub const NORMAL: CockpitStyle = CockpitStyle {
        line: FRAME_COLOR,
        panel_line: FRAME_COLOR,
        bar: BAR_RED,
    };
    /// Вылет со спасательной капсулой: белые линии, фиолетовые полосы.
    ///
    /// Пока используется только в тестах: боевой код выбирает цвет полос
    /// отдельно (`Flight::cockpit_bar_color`).
    #[allow(dead_code)]
    pub const ESCAPE_POD: CockpitStyle = CockpitStyle {
        line: FRAME_COLOR,
        panel_line: FRAME_COLOR,
        bar: BAR_MAGENTA,
    };
}

impl Default for CockpitStyle {
    fn default() -> Self {
        Self::NORMAL
    }
}
