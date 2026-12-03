//! Адреса блока командира и раскладка экрана закупки.

use crate::galaxy::{self, GalaxyLayout};

// ————— Смещения внутри блока командира —————

/// `PilotCash2low`: u16 LE, «тысячи» десятых (цена товара += `b0` сюда).
pub(super) const OFF_CASH2: usize = 18;
/// `PilotCash1`: u16 LE, «десятые» (0..9999, переполнение уходит в cash2).
pub(super) const OFF_CASH1: usize = 20;
/// `PilotFreeCargo`: свободные тонны трюма.
pub(super) const OFF_FREE_CARGO: usize = 40;
/// `PilotFrontLaser`: крепления лазеров FRONT/REAR/LEFT/RIGHT.
pub(super) const OFF_LASERS: usize = 41;
/// `Pilot_Fuel`.
pub(super) const OFF_FUEL: usize = 46;
/// `PilotMissiles`.
pub(super) const OFF_MISSILES: usize = 47;
/// `PilotMineralLife` (только у Кладова: конвертация миссионного отсека).
pub(super) const OFF_MINERAL: usize = 51;
/// Флаги товаров: номер товара `n` -> `pilot + 45 + n` (`sub_EB38`/`sub_B713`).
pub(super) const FLAG_BASE: usize = 45;
/// `byte_D08E` (у Кладова) — «<>0 есть Cobra Mk4», в проверке «установлено».
pub(super) const OFF_COBRA: usize = 58;
/// `PilotPlanetTechLvl`.
pub(super) const OFF_TECH: usize = 72;

/// Раскладка данных экрана закупки (адреса версии Кладова).
#[derive(Clone, Copy)]
pub struct ShopLayout {
    /// Адрес живого блока командира (`PilotName`).
    pub pilot: u16,
    /// База таблицы цен (14 записей по 3 байта).
    pub prices: u16,
    /// Адрес цены для номеров >= 15 (`loc_80B4`: `ld hl,667h`). Оригинал
    /// читает три байта прямо из ПЗУ; в стандартном 48K ROM это `21 00 00`,
    /// то есть 33000.0 CR.
    pub prices_high: u16,
    /// `IndDanger`: <>0 — в полёте, покупки запрещены.
    pub in_danger: u16,
    /// Производная переменная `Fuel = 2*fuel + fuel/4` (дальность прыжка).
    pub fuel_derived: u16,
    /// Раскладка галактики — имя текущей системы в шапке.
    pub galaxy: GalaxyLayout,
}

/// Раскладка версии Кладова (`zx_bin/kladov128.bin`).
pub const KLADOV_SHOP: ShopLayout = ShopLayout {
    pilot: 0xD054,
    prices: 0x705F,
    prices_high: 0x0667,
    in_danger: 0x7104,
    fuel_derived: 0x70EC,
    galaxy: galaxy::KLADOV_GALAXY,
};
