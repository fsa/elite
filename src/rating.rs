//! Боевой рейтинг версии Кладова и его печатное название.
//!
//! Оригинал (`Cmd_L_PilotInfo`, `RAM:EFE0`) не складывает `PilotRating0..2`
//! в одно число. Он смотрит на третий байт (`PilotRating2`): если он нулевой,
//! пороги сравниваются со вторым байтом (`PilotRating1`); иначе пороги
//! сравниваются уже с `PilotRating2`. Начальный индекс названия в первом
//! случае `Harmless`, во втором — `Competent`. Поэтому очки из
//! `PilotRating0..1` сами по себе не определяют звание: радикально
//! неверно трактовать их как младшие 16 бит числа и сравнивать с
//! порогами `8/16/32/…/6400` — так безобидный пилот быстро становится
//! «Dangerous».
//!
//! Таблицы порогов из оригинала: `byte_F0AE = 08 10 20 40 80 FF`,
//! `byte_F0B4 = 02 0A 19 FF`. Индексы названий — сообщения `0x87..0x8F`
//! таблицы `word_F11A`. Последнее — это заголовок заставки: original
//! экономит байты и использует уже нарисованный на титре текст как звание
//! `Elite`. Нативный код копирует эту строку дословно, а не читает её из
//! экрана или эмулятора.

/// Очки боя из `PilotRating0..1` (`u16`, little-endian).
///
/// `PilotRating2` в них не входит: оригинал использует этот байт отдельно
/// и не как обычный старший байт счётчика.
pub fn score(bytes: &[u8]) -> u32 {
    u16::from_le_bytes([byte(bytes, 0), byte(bytes, 1)]) as u32
}

/// Значение, с которым оригинал сравнивает пороги: `PilotRating2`, если оно
/// ненулевое, иначе `PilotRating1`.
///
/// Именно это число, а не [`score`], определяет звание. В отладочной панели
/// и редакторе сейва показывается оно, чтобы число и название рейтинга
/// соответствовали одному и тому же правилу.
pub fn source_value(bytes: &[u8]) -> u8 {
    let r2 = byte(bytes, 2);
    if r2 != 0 {
        r2
    } else {
        byte(bytes, 1)
    }
}

/// Индекс названия рейтинга, который печатает `Cmd_L_PilotInfo`.
///
/// `0` — `Harmless`, `1` — `Mostly Harmless`, …, `8` — сообщение `0x8F`,
/// совпадающее с заголовком заставки.
pub fn tier(bytes: &[u8]) -> u8 {
    const R1_THRESHOLDS: [u8; 6] = [8, 16, 32, 64, 128, 255];
    const R2_THRESHOLDS: [u8; 4] = [2, 10, 25, 255];

    let value = source_value(bytes);
    if byte(bytes, 2) == 0 {
        R1_THRESHOLDS
            .iter()
            .take_while(|&&threshold| value >= threshold)
            .count() as u8
    } else {
        5 + R2_THRESHOLDS
            .iter()
            .take_while(|&&threshold| value >= threshold)
            .count() as u8
    }
}

/// Число и название рейтинга в том виде, в каком их показывает оригинал.
pub fn label(bytes: &[u8]) -> String {
    format!("{} {}", source_value(bytes), name(tier(bytes)))
}

/// Сообщение `0x8F` первой таблицы — тот же текст, что заголовок заставки.
/// Скопирован оттуда дословно: original использует его для звания Elite,
/// чтобы не хранить отдельную надпись.
const ELITE_TITLE: &str = "---- E L I T E ----";

/// Название рейтинга по индексу из [`tier`].
pub fn name(tier: u8) -> &'static str {
    match tier {
        0 => "Harmless",
        1 => "Mostly Harmless",
        2 => "Poor",
        3 => "Average",
        4 => "Above Average",
        5 => "Competent",
        6 => "Dangerous",
        7 => "Deadly",
        _ => ELITE_TITLE,
    }
}

/// Смещение `PilotRating0..2` от начала блока командира.
pub const COMMANDER_OFFSET: usize = 0x0C;

/// Три байта рейтинга из блока командира.
pub fn commander_bytes(block: &[u8]) -> &[u8] {
    block.get(COMMANDER_OFFSET..COMMANDER_OFFSET + 3).unwrap_or(&[])
}

/// Число и название рейтинга из блока командира.
pub fn commander_label(block: &[u8]) -> String {
    label(commander_bytes(block))
}

/// Очки боя из блока командира (`PilotRating0..1`).
pub fn commander_score(block: &[u8]) -> u32 {
    score(commander_bytes(block))
}

/// Индекс звания из блока командира.
pub fn commander_tier(block: &[u8]) -> u8 {
    tier(commander_bytes(block))
}

fn byte(bytes: &[u8], index: usize) -> u8 {
    bytes.get(index).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(r0: u8, r1: u8, r2: u8) -> &'static str {
        name(tier(&[r0, r1, r2]))
    }

    /// При нулевом `PilotRating2` оригинал сравнивает с порогами только
    /// `PilotRating1`. Младший байт в звание не входит.
    #[test]
    fn r1_thresholds_come_from_byte_f0ae() {
        for (r1, expected) in [
            (0, "Harmless"),
            (7, "Harmless"),
            (8, "Mostly Harmless"),
            (15, "Mostly Harmless"),
            (16, "Poor"),
            (31, "Poor"),
            (32, "Average"),
            (63, "Average"),
            (64, "Above Average"),
            (127, "Above Average"),
            (128, "Competent"),
            (254, "Competent"),
            (255, "Dangerous"),
        ] {
            assert_eq!(text(0, r1, 0), expected, "R1={r1}");
            assert_eq!(text(0xFF, r1, 0), expected, "R0 не влияет: R1={r1}");
        }
    }

    /// При ненулевом `PilotRating2` пороги сравниваются с ним, а отсчёт
    /// названий начинается с `Competent` (`byte_F0B4`).
    #[test]
    fn r2_thresholds_come_from_byte_f0b4() {
        for (r2, expected) in [
            (1, "Competent"),
            (2, "Dangerous"),
            (9, "Dangerous"),
            (10, "Deadly"),
            (24, "Deadly"),
            (25, ELITE_TITLE),
            (0xFF, ELITE_TITLE),
        ] {
            assert_eq!(text(0, 0, r2), expected, "R2={r2}");
            assert_eq!(text(0, 0xFF, r2), expected, "R1 не влияет: R2={r2}");
        }
    }

    /// Для верхнего звания original использует уже нарисованный на заставке
    /// текст: сообщение `0x8F` первой таблицы — `---- E L I T E ----`.
    #[test]
    fn elite_rating_reuses_splash_title() {
        assert_eq!(ELITE_TITLE, "---- E L I T E ----");
        assert_eq!(name(8), ELITE_TITLE);
        assert_eq!(label(&[0, 0, 25]), "25 ---- E L I T E ----");
    }

    /// Несколько перелётов дают очки в младших байтах; звание при этом
    /// остаётся безобидным, пока `PilotRating1` не перешагнёт порог.
    #[test]
    fn a_few_flights_do_not_make_pilot_dangerous() {
        assert_eq!(score(&[0xC8, 0x00, 0x00]), 200);
        assert_eq!(text(0xC8, 0x00, 0x00), "Harmless");
        assert_eq!(text(0xFF, 0x07, 0x00), "Harmless");
    }

    /// Отладочная панель и редактор сейва показывают то же число, которое
    /// оригинал сравнивает с порогами, а не очки из `PilotRating0..1`.
    #[test]
    fn label_uses_the_same_byte_as_tier() {
        assert_eq!(label(&[0xC8, 0x00, 0x00]), "0 Harmless");
        assert_eq!(label(&[0xC8, 0x20, 0x00]), "32 Average");
        assert_eq!(label(&[0x00, 0xFF, 0x00]), "255 Dangerous");
        assert_eq!(source_value(&[0x00, 0xFF, 0x00]), 255);
        assert_eq!(label(&[0xFF, 0xFF, 0x01]), "1 Competent");
        assert_eq!(label(&[0xFF, 0xFF, 0x0A]), "10 Deadly");
        assert_eq!(source_value(&[0xFF, 0xFF, 0x0A]), 10);
    }
}
