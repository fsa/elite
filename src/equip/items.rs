//! Товары экрана закупки: список, типы, названия и константы.

/// Товар списка закупки (номер 1..15).
pub(super) struct Item {
    /// Оригинальное название (токены `0x69..0x76`, у 15-го — своя подпись).
    pub(super) name: &'static str,
    /// Короткая подсказка (современное дополнение к оригинальному списку).
    pub(super) desc: &'static str,
    pub(super) kind: Kind,
}

/// Тип товара — определяет поведение покупки.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    /// Топливо: заправка до 70, обнуление динамической цены.
    Fuel,
    /// Ракета: +1, максимум 4.
    Missile,
    /// Большой грузовой отсек: +15 тонн.
    Bay,
    /// Обычный флаг в блоке командира.
    Flag,
    /// Лазер указанного типа (1..4 или `0x42` у Super Laser) — с выбором
    /// крепления.
    Laser(u8),
}

/// Список товаров в порядке оригинала (как в `Cmd_4_EquipShip`).
///
/// Последний товар — `Super Laser`: оригинал не печатает его в списке
/// (`byte_EB5E` ограничено 14), но принимает номер 15 на планете с
/// `TechLvl >= 14` (`sub_D8CE`) и пишет в крепление код `0x42`.
pub(super) const ITEMS: [Item; MAX_ITEMS] = [
    Item { name: "Fuel", desc: "refill the fuel tank", kind: Kind::Fuel },
    Item { name: "Missile", desc: "one more missile (max 4)", kind: Kind::Missile },
    Item { name: "Large Cargo Bay", desc: "+15 tons of cargo space", kind: Kind::Bay },
    Item { name: "E.C.M. System", desc: "defends against missiles", kind: Kind::Flag },
    Item { name: "Extra Pulse Lasers", desc: "cheap lasers", kind: Kind::Laser(1) },
    Item { name: "Extra Beam Lasers", desc: "fast lasers", kind: Kind::Laser(2) },
    Item { name: "Fuel Scoops", desc: "collect floating cargo", kind: Kind::Flag },
    Item { name: "Escape Pod", desc: "survive ship destruction", kind: Kind::Flag },
    Item { name: "Energy Bomb", desc: "dump all energy at once", kind: Kind::Flag },
    Item { name: "Energy Unit", desc: "recharge energy faster", kind: Kind::Flag },
    Item { name: "Docking Computer", desc: "automatic docking", kind: Kind::Flag },
    Item { name: "Galactic Hyperspace", desc: "jump to another galaxy", kind: Kind::Flag },
    Item { name: "Military Laser", desc: "powerful lasers", kind: Kind::Laser(3) },
    Item { name: "Mining Laser", desc: "lasers for asteroid mining", kind: Kind::Laser(4) },
    Item { name: "Super Laser", desc: "the ultimate weapon", kind: Kind::Laser(SUPER_LASER_TYPE) },
];

/// Тип лазера, который оригинал печатает как `SUPER LASER` (`sub_F07A`).
pub(super) const SUPER_LASER_TYPE: u8 = 0x42;
/// Номер товара `Super Laser` (скрытый 15-й пункт).
pub(super) const SUPER_LASER_ITEM: u8 = 15;
/// Минимальный технический уровень, на котором `sub_D8CE` разрешает товар 15:
/// `tech+1 >= 15`, то есть `tech >= 14`.
pub(super) const SUPER_LASER_TECH: u8 = 14;

/// Номер товара «Escape Pod». Его флаг определяет цвет полос кокпита.
#[allow(dead_code)] // используют тесты
pub(super) const ESCAPE_POD_ITEM: u8 = 8;
/// Номер товара «Energy Bomb» (`PilotEnergyBomb`).
pub(super) const ENERGY_BOMB_ITEM: u8 = 9;

/// Крепления лазера: `pilot+41+индекс` (PilotFrontLaser и далее).
pub(super) const MOUNTS: [&str; 4] = ["Front", "Rear", "Left", "Right"];
/// Названия типов лазеров (0 — нет лазера).
pub(super) const LASER_NAMES: [&str; 5] = ["-", "Pulse", "Beam", "Military", "Mining"];

/// Название типа лазера из байта памяти. `sub_F07A` печатает `SUPER LASER`
/// для любого значения начиная с 5, включая штатный код `0x42` из товара 15.
pub(super) fn laser_name(t: u8) -> &'static str {
    LASER_NAMES.get(t as usize).copied().unwrap_or("Super")
}
/// Товары-лазеры по типу лазера (1..4) — из них оригиналы возвращают цену
/// при замене (`loc_FD87+2` = `{5, 6, 13, 14}`).
pub(super) const LASER_ITEMS: [u8; 5] = [0, 5, 6, 13, 14];

/// Максимум товаров в списке вместе со скрытым `Super Laser` (номер 15).
pub(super) const MAX_ITEMS: usize = SUPER_LASER_ITEM as usize;
/// Полный обычный список оригинала: 14 записей. При `tech+3 >= 12`
/// `Cmd_4_EquipShip` печатает сразу 14 товаров (`add a,3; cp 0Ch; ld a,0Eh`).
pub(super) const LIST_MAX: usize = 14;
/// Номер товара «Large Cargo Bay» (`PilotLargeCargo`).
pub(super) const CARGO_BAY_ITEM: u8 = 3;
/// Полный бак (SetPilotFuel: `ld a,46h; call SetPilotFuel`).
pub(super) const FUEL_MAX: u8 = 70;
/// Максимум ракет (`cp 4; jp nc`).
pub(super) const MISSILES_MAX: u8 = 4;
/// Тонн добавляет большой грузовой отсек (`add a,0Fh`).
pub(super) const BAY_TONS: u8 = 15;
/// Ширина колонки названий: самое длинное — «Galactic Hyperspace» (19).
pub(super) const NAME_CHARS: i32 = 19;
/// Ширина колонки цены: влезает и «6000.0», и «FITTED».
pub(super) const PRICE_CHARS: i32 = 7;
/// Ширина списка в символах: рамка + номер 2 + зазор + имя 19 + зазор +
/// цена 7 + отступ (см. `Shop::geo`).
pub(super) const LIST_CHARS: i32 = 1 + 2 + 1 + NAME_CHARS + 1 + PRICE_CHARS + 1;
/// Сколько кадров показывается тост (~5 с при 50 к/с).
pub(super) const TOAST_FRAMES: u32 = 250;
