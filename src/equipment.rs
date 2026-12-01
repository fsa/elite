//! Счётчики оборудования в блоке командира (`PilotName`).
//!
//! Общая расшифровка ячеек `PilotECMSystem`, `PilotFuelScoops`,
//! `PilotEnergyBomb`, `PilotEnergyUnit`, `PilotDockingComputer`,
//! `PilotGalacticHyper` и `PilotLargeCargo`. Её используют страница капитана
//! (`Cmd_L_PilotInfo`) и нативный магазин (`Cmd_4_EquipShip`), поэтому формула
//! живёт в одном месте.

/// Предел одинаковых устройств у Cobra Mk III (`byte_D08E == 0`).
pub(crate) const MK3_MAX_UNITS: u8 = 1;
/// Предел одинаковых устройств у Cobra Mk IV (`byte_D08E != 0`).
pub(crate) const MK4_MAX_UNITS: u8 = 4;

/// `byte_D08E` (`PilotName + 0x3A`): `<>0` — Cobra Mk IV.
pub(crate) fn is_cobra_mk4(marker: u8) -> bool {
    marker != 0
}

/// Сколько одинаковых устройств разрешено на текущем корабле.
pub(crate) fn max_units(cobra_mk4: bool) -> u8 {
    if cobra_mk4 {
        MK4_MAX_UNITS
    } else {
        MK3_MAX_UNITS
    }
}

/// Вместимость трюма по `SetMaxTonnage` (`0x80BE`).
///
/// Original: `b = PilotLargeCargo - 1`, `a = 5`, затем `add a,15 / inc b /
/// jr nz` — то есть `a = 5 + 15*n` по модулю 256, где `n` — число итераций
/// (`256 - b`, а при `b == 0` — 256). Штатные счётчики дают 20, 35, 50, 65 и
/// 80 тонн для `0`, `FF`, `FE`, `FD` и `FC`. Формула повторяет и вырожденные
/// значения из редактированных сейвов, чтобы вместимость совпадала с Z80.
pub(crate) fn max_tonnage(large_cargo: u8) -> u8 {
    let b = large_cargo.wrapping_sub(1);
    let n: u16 = if b == 0 { 256 } else { 256 - b as u16 };
    (5u16.wrapping_add(15 * n) & 0xFF) as u8
}

/// Число устройств в ячейке оборудования.
///
/// `Cmd_L_PilotInfo` перед печатью делает `set 7,b`, а затем `ld a,30h / sub b`:
/// для корректных ячеек получается ASCII-цифра. Так `0x7F` (неактивная ECM) и
/// `0xFF` (активная) дают `1`, `0xFE/0xFD/0xFC` — `2/3/4`. Положительные значения
/// из кастомных сейвов читаем как число (`0x04` — четыре). Код со старшим битом
/// вне диапазона цифр (`0xF4`) означает двенадцать по той же формуле.
pub(crate) fn count(flag: u8) -> u8 {
    if flag == 0 {
        return 0;
    }
    let encoded = flag | 0x80;
    let original = 0x30u8.wrapping_sub(encoded);
    if original.is_ascii_digit() {
        original - b'0'
    } else if flag & 0x80 != 0 {
        // Код со старшим битом, но больше девяти устройств: original вывел бы
        // токен вместо цифры, а нативный экран показывает закодированное число.
        0u8.wrapping_sub(encoded)
    } else {
        flag.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_counter_encodings() {
        assert_eq!(count(0x00), 0);
        assert_eq!(count(0x7F), 1);
        assert_eq!(count(0xFF), 1);
        assert_eq!(count(0xFE), 2);
        assert_eq!(count(0xFD), 3);
        assert_eq!(count(0xFC), 4);
        assert_eq!(count(0x7E), 2);
        assert_eq!(count(0x7C), 4);
    }

    #[test]
    fn custom_positive_and_wide_values() {
        assert_eq!(count(0x04), 4);
        assert_eq!(count(0x01), 1);
        assert_eq!(count(0xF4), 12);
    }

    #[test]
    fn max_tonnage_matches_set_max_tonnage() {
        assert_eq!(max_tonnage(0x00), 20);
        assert_eq!(max_tonnage(0xFF), 35);
        assert_eq!(max_tonnage(0xFE), 50);
        assert_eq!(max_tonnage(0xFD), 65);
        assert_eq!(max_tonnage(0xFC), 80);
        // Вырожденные значения повторяют Z80, а не трактуются как число.
        assert_eq!(max_tonnage(0x01), 5);
        assert_eq!(max_tonnage(0xEE), 34);
    }

    #[test]
    fn limits_depend_on_ship_marker() {
        assert_eq!(max_units(is_cobra_mk4(0)), MK3_MAX_UNITS);
        assert_eq!(max_units(is_cobra_mk4(0xFD)), MK4_MAX_UNITS);
        // Кастомные сейвы используют `1` как булев признак Cobra Mk IV.
        assert_eq!(max_units(is_cobra_mk4(1)), MK4_MAX_UNITS);
    }
}
