//! Тесты экрана статуса пилота.

use super::*;
use crate::state::MissionInfo;

/// Память с данными командира и галактикой (те же адреса, что у Кладова).
fn fake_mem() -> Vec<u8> {
    let mut m = vec![0u8; 0x10000];
    // Имя: «KRYTEN» и хвостовые пробелы, как в блоке `PilotName`.
    m[0xD054..0xD054 + 11].copy_from_slice(b"KRYTEN    \0");
    m[0xD05F] = 0; // PilotLegalStatus: чист
    m[0xD060..0xD063].copy_from_slice(&[0xC8, 0x00, 0x00]); // 200 очков в R0, R1/R2 нулевые
    m[0xD065] = 2; // номер галактики (0-based)
    m[0xD066..0xD068].copy_from_slice(&1u16.to_le_bytes()); // cash2
    m[0xD068..0xD06A].copy_from_slice(&2345u16.to_le_bytes()); // cash1
    m[0xD082] = 70; // топливо: 7.0 LY
    m[0xD090..0xD096].copy_from_slice(&[0x4A, 0x5A, 0x48, 0x02, 0x53, 0xB7]);
    m[0xD097] = 173; // Y системы (LAVE)
    m[0xD099] = 20; // X системы (LAVE)
    m[0xFDB3..0xFDB3 + 64]
        .copy_from_slice(b"ALLEXEGEZACEBISOUSESARMAINDIREA?ERATENBERALAVETIEDORQUANTEISRION");
    // Цель гиперпрыжка (DISO) — координаты берём из той же галактики.
    let planets = galaxy::planets([0x4A, 0x5A, 0x48, 0x02, 0x53, 0xB7]);
    let diso = planets
        .iter()
        .find(|p| galaxy::name(p.state, &m[0xFDB3..0xFDB3 + 64]) == "DISO")
        .expect("DISO в галактике");
    m[0xD0BB] = diso.x as u8;
    m[0xD0BC] = diso.y_raw as u8;
    m
}

fn opened() -> Status {
    opened_with(&fake_mem())
}

fn opened_with(mem: &[u8]) -> Status {
    let mut status = Status::new();
    status.open(mem, KLADOV_STATUS);
    status
}

#[test]
fn open_reads_commander_fields() {
    let status = opened();
    assert!(status.active);
    assert_eq!(status.info.name, "KRYTEN");
    assert_eq!(status.info.system, "Lave");
    assert_eq!(status.info.target, "Diso");
    assert_eq!(status.info.cash, 12345);
    assert_eq!(status.cash_text(), "1234.5 Cr");
    assert_eq!(status.info.fuel, 70);
    assert_eq!(status.fuel_text(), "7.0 Light Years");
    assert_eq!(status.legal_text(), "Clean");
    // 200 очков лежат в младшем байте: оригинал всё ещё печатает Harmless.
    assert_eq!(status.rating_text(), "Harmless");
}

/// Список оборудования — в порядке `Cmd_L_PilotInfo`: шесть флагов,
/// лазеры по креплениям, компьютер и устройство невидимости. Jammer
/// заменяет название ECM, как в original.
#[test]
fn open_reads_equipment_in_original_order() {
    let mut mem = fake_mem();
    for addr in [0xD085, 0xD088, 0xD08A, 0xD08B, 0xD08C, 0xD08D] {
        mem[addr] = 0xFF;
    }
    mem[0xD07D] = 1; // FRONT: pulse
    mem[0xD07E] = 2; // REAR: beam
    mem[0xD07F] = 0; // LEFT: нет лазера
    mem[0xD080] = 4; // RIGHT: mining
    mem[0xD086] = 1; // alien computer
    mem[0xD0B0] = 0xC0; // cloaking device + ECM Jammer
    let mut status = Status::new();
    status.open(&mem, KLADOV_STATUS);
    assert_eq!(
        status.info.equipment,
        [
            "E.C.M.System Jammer",
            "Fuel Scoops",
            "Energy Bomb",
            "Energy Unit",
            "Docking Computer",
            "Galactic Hyperspace",
            "Front Pulse Laser",
            "Rear Beam Laser",
            "Right Mining Laser",
            "Alien Computer",
            "Cloaking Device",
        ]
    );
}

/// Cobra Mk IV (`byte_D08E`) добавляет строку типа и счётчики перед флагами
/// оборудования. Original нормализует ячейку через `set 7`: `7F`/`FF` — одна,
/// `FE` — две, `FD` — три, `FC` — четыре. Лазеры и компьютер остаются без числа.
#[test]
fn cobra_mk4_adds_ship_type_and_equipment_counts() {
    let mut mem = fake_mem();
    mem[0xD08E] = 0xFD; // маркер Cobra Mk IV (`sub_5FA1` пишет 0xFD)
    mem[0xD085] = 0x7F; // ECM: 1 (бит 7 снят после стыковки)
    mem[0xD088] = 0xFD; // Fuel Scoops: 3
    mem[0xD08A] = 0xFE; // Energy Bomb: 2
    mem[0xD08B] = 0xFC; // Energy Unit: 4
    mem[0xD07D] = 1; // FRONT: pulse
    mem[0xD086] = 1; // Alien Computer
    let status = opened_with(&mem);
    assert!(status.info.cobra_mk4);
    assert_eq!(
        status.info.equipment,
        [
            "1 E.C.M.System",
            "3 Fuel Scoops",
            "2 Energy Bomb",
            "4 Energy Unit",
            "Front Pulse Laser",
            "Alien Computer",
        ]
    );
}

/// Активная ECM (`0xFF`) и неактивная (`0x7F`) — всё та же одна единица.
#[test]
fn cobra_mk4_active_ecm_prints_one() {
    let mut mem = fake_mem();
    mem[0xD08E] = 0xFD;
    mem[0xD085] = 0xFF;
    let status = opened_with(&mem);
    assert_eq!(status.info.equipment, ["1 E.C.M.System"]);
}

/// Для Cobra Mk III страница не меняется: счётчики не печатаются даже тогда,
/// когда в ячейке лежит несколько устройств.
#[test]
fn cobra_mk3_keeps_plain_equipment_names() {
    let mut mem = fake_mem();
    mem[0xD085] = 0xFF;
    mem[0xD08B] = 0xFC;
    let status = opened_with(&mem);
    assert!(!status.info.cobra_mk4);
    assert_eq!(status.info.equipment, ["E.C.M.System", "Energy Unit"]);
}

/// Код со старшим битом вне диапазона ASCII-цифр (`0xF4`) расшифровывается
/// по той же формуле: `0x100 - 0xF4` — двенадцать устройств.
#[test]
fn cobra_mk4_decodes_out_of_range_count() {
    let mut mem = fake_mem();
    mem[0xD08E] = 1;
    mem[0xD08B] = 0xF4;
    let status = opened_with(&mem);
    assert_eq!(status.info.equipment, ["12 Energy Unit"]);
}

/// Положительные значения из кастомных сейвов читаются как число устройств.
#[test]
fn cobra_mk4_accepts_positive_counts() {
    let mut mem = fake_mem();
    mem[0xD08E] = 1;
    mem[0xD08B] = 4;
    let status = opened_with(&mem);
    assert_eq!(status.info.equipment, ["4 Energy Unit"]);
}

/// Строка типа — первая в списке параметров; остальные поля сдвигаются на строку вниз.
#[test]
fn cobra_ship_type_is_the_first_parameter_row() {
    let mut mem = fake_mem();
    mem[0xD08E] = 0xFD;
    let status = opened_with(&mem);
    let font = vec![0xFFu8; 0x300];
    let mut f = Frame::new(1024, 768);
    status.draw(&mut f, &font, &[]);

    let l = draw::layout(1024, 768);
    let x = l.margin + l.frame + 8 * l.text as i32;
    let vx = x + "Ship Type".len() as i32 * 8 * l.text as i32;
    let width = f.width as usize;
    let px = |x: i32, y: i32| f.pixels()[y as usize * width + x as usize];
    // Двоеточие после `Ship Type` — белое, как у остальных параметров.
    assert_eq!(px(vx, l.first_row_y), crate::cockpit::FRAME_COLOR);
}

/// Без Jammer original печатает обычное `E.C.M.System`.
#[test]
fn ecm_without_jammer_keeps_original_name() {
    let mut mem = fake_mem();
    mem[0xD085] = 0xFF;
    let status = opened_with(&mem);
    assert_eq!(status.info.equipment, ["E.C.M.System"]);
}

/// Jammer заменяет только название: код `0x7F` в ECM всё ещё означает одно
/// устройство. Original делает `set 7` перед счётчиком, поэтому `127` здесь
/// не должен попадать на экран.
#[test]
fn cobra_mk4_jammer_prints_one_not_127() {
    let mut mem = fake_mem();
    mem[0xD08E] = 0xFD;
    mem[0xD085] = 0x7F; // неактивная ECM с Jammer из 3-й миссии
    mem[0xD0B0] = 0x80; // бит 7 PilotExtWeapon — Jammer
    let status = opened_with(&mem);
    assert_eq!(status.info.equipment, ["1 E.C.M.System Jammer"]);
}

/// Jammer без ECM не добавляет строку: original пропускает пустой флаг.
#[test]
fn jammer_without_ecm_prints_nothing() {
    let mut mem = fake_mem();
    mem[0xD0B0] = 0x80;
    let status = opened_with(&mem);
    assert!(status.info.equipment.is_empty());
}

/// Без оборудования список пуст, но заголовок на экране остаётся.
#[test]
fn no_equipment_gives_empty_list() {
    assert!(opened().info.equipment.is_empty());
}

/// Блок оборудования белый и начинается через пустую строку после рейтинга.
#[test]
fn equipment_block_is_white_after_blank_line() {
    let mut mem = fake_mem();
    mem[0xD085] = 0xFF;
    mem[0xD07D] = 1;
    let mut status = Status::new();
    status.open(&mem, KLADOV_STATUS);
    let font = vec![0xFFu8; 0x300];
    let mut f = Frame::new(1024, 768);
    status.draw(&mut f, &font, &[]);

    let l = draw::layout(1024, 768);
    let x = l.margin + l.frame + 8 * l.text as i32;
    let row_h = l.line + l.line / 2;
    let blank_y = l.first_row_y + 6 * row_h;
    let heading_y = l.first_row_y + 7 * row_h;
    let item_y = l.first_row_y + 8 * row_h;
    let width = f.width as usize;
    let px = |x: i32, y: i32| f.pixels()[y as usize * width + x as usize];
    // Строка между рейтингом и заголовком пустая.
    assert_eq!(px(x, blank_y), 0xFF00_0000, "нет пустой строки");
    // Заголовок и список — белые, предметы с отступом в 5 символов.
    assert_eq!(px(x, heading_y), crate::cockpit::FRAME_COLOR, "заголовок");
    assert_eq!(
        px(x + 5 * 8 * l.text as i32, item_y),
        crate::cockpit::FRAME_COLOR,
        "предмет списка"
    );
}

/// Пороги правового статуса — как в `Cmd_L_PilotInfo`: `0` — чист,
/// `< 0x32` — нарушитель, дальше — беглец.
#[test]
fn legal_status_names_follow_the_game() {
    let mut status = opened();
    for (value, name) in [
        (0, "Clean"),
        (1, "Offender"),
        (0x31, "Offender"),
        (0x32, "Fugitive"),
        (0xFF, "Fugitive"),
    ] {
        status.info.legal = value;
        assert_eq!(status.legal_text(), name, "legal={value}");
    }
}

/// При нулевом `PilotRating2` пороги берутся из `byte_F0AE` и сравниваются
/// с `PilotRating1`. Младший байт в звание не входит.
#[test]
fn rating_names_follow_byte_f0ae() {
    for (r1, name) in [
        (0, "Harmless"),
        (7, "Harmless"),
        (8, "Mostly Harmless"),
        (15, "Mostly Harmless"),
        (16, "Poor"),
        (32, "Average"),
        (64, "Above Average"),
        (128, "Competent"),
        (254, "Competent"),
        (255, "Dangerous"),
    ] {
        let mut mem = fake_mem();
        mem[0xD061] = r1; // PilotRating1
        let mut status = Status::new();
        status.open(&mem, KLADOV_STATUS);
        assert_eq!(status.rating_text(), name, "R1={r1}");
    }
}

/// При ненулевом `PilotRating2` пороги берутся из `byte_F0B4` и сравниваются
/// с ним самим, как в `Cmd_L_PilotInfo`.
#[test]
fn rating_names_follow_byte_f0b4() {
    for (r2, name) in [
        (1, "Competent"),
        (2, "Dangerous"),
        (9, "Dangerous"),
        (10, "Deadly"),
        (24, "Deadly"),
        (25, "---- E L I T E ----"),
    ] {
        let mut mem = fake_mem();
        mem[0xD061] = 0xFF; // R1 больше не влияет на выбор названия
        mem[0xD062] = r2; // PilotRating2
        let mut status = Status::new();
        status.open(&mem, KLADOV_STATUS);
        assert_eq!(status.rating_text(), name, "R2={r2}");
    }
}

/// Ранг войны берётся из битов 3..1 `PilotRating2` и печатается только вместе с
/// войной, как в `sub_D755`. Бит 6 добавляет `(In Reserve)`.
#[test]
fn war_rank_follows_sub_d755() {
    for (r2, expected) in [
        (0x83, Some("Lieutenant")),
        (0x85, Some("Captain")),
        (0x87, Some("Major")),
        (0x89, Some("Colonel")),
        (0x8B, Some("General")),
        (0xC7, Some("Major (In Reserve)")),
    ] {
        let mut mem = fake_mem();
        mem[0xD062] = r2;
        mem[0xD08F] = 0x82; // война идёт
        assert_eq!(
            opened_with(&mem).info.rank.as_deref(),
            expected,
            "R2={r2:#04x}"
        );
    }
}

/// `sub_D755` не печатает ранг, если войны нет, бит 7 снят или стадия нулевая.
#[test]
fn war_rank_is_hidden_without_war_or_stage() {
    let mut mem = fake_mem();
    mem[0xD062] = 0x87;
    assert_eq!(opened_with(&mem).info.rank, None, "войны нет");

    mem[0xD08F] = 0x82;
    mem[0xD062] = 0x81;
    assert_eq!(opened_with(&mem).info.rank, None, "ранг ещё не получен");

    mem[0xD062] = 0x07;
    assert_eq!(opened_with(&mem).info.rank, None, "бит 7 снят");
}

/// Ранг занимает строку между рейтингом и оборудованием; отступ EQUIPMENT не меняется.
#[test]
fn rank_row_sits_between_rating_and_equipment() {
    let mut mem = fake_mem();
    mem[0xD062] = 0x87;
    mem[0xD08F] = 0x82;
    mem[0xD085] = 0xFF;
    let status = opened_with(&mem);
    let font = vec![0xFFu8; 0x300];
    let mut f = Frame::new(1024, 768);
    status.draw(&mut f, &font, &[]);

    let l = draw::layout(1024, 768);
    let x = l.margin + l.frame + 8 * l.text as i32;
    let row_h = l.line + l.line / 2;
    let rank_y = l.first_row_y + 6 * row_h;
    let vx = x + "Rank".len() as i32 * 8 * l.text as i32;
    let width = f.width as usize;
    let px = |x: i32, y: i32| f.pixels()[y as usize * width + x as usize];
    assert_eq!(px(vx, rank_y), crate::cockpit::FRAME_COLOR, "строка Rank");
    assert_eq!(px(x, rank_y + row_h), 0xFF00_0000, "пустая строка");
    assert_eq!(
        px(x, rank_y + 2 * row_h),
        crate::cockpit::FRAME_COLOR,
        "заголовок EQUIPMENT:"
    );
    assert_eq!(
        px(x + 5 * 8 * l.text as i32, rank_y + 3 * row_h),
        crate::cockpit::FRAME_COLOR,
        "предмет списка с прежним отступом"
    );
}

/// Повреждённый блок командира не должен ломать экран: имя обрезается по
/// `NUL`, непечатаемые байты заменяются.
#[test]
fn broken_name_is_safe_to_show() {
    let mut mem = fake_mem();
    mem[0xD054..0xD054 + 11].copy_from_slice(b"AB\x01CD\0  \0  ");
    let mut status = Status::new();
    status.open(&mem, KLADOV_STATUS);
    assert_eq!(status.info.name, "AB?CD");
}

/// Рамка и её отступы совпадают с кокпитом и картой галактики.
#[test]
fn frame_matches_cockpit_geometry() {
    for &(w, h) in &[
        (640u32, 480u32),
        (1024, 768),
        (1280, 720),
        (1920, 1080),
        (3840, 2160),
    ] {
        let l = draw::layout(w, h);
        let g = crate::cockpit::panel_geometry(w, h);
        let main = g.main_frame();
        assert_eq!(l.frame, crate::cockpit::LINE, "{w}x{h}: толщина линии");
        assert_eq!(l.margin, g.margin, "{w}x{h}: отступ от края");
        assert_eq!(l.margin, main.x, "{w}x{h}: левая рамка кокпита");
        assert_eq!(l.margin, main.y, "{w}x{h}: верхняя рамка кокпита");
        assert_eq!(main.w, w as i32 - 2 * l.margin, "{w}x{h}: ширина рамки");
        // Шесть полей, две строки миссий, пустая строка, заголовок и 12 строк
        // оборудования не заходят за нижнюю рамку. Cobra Mk IV добавляет ещё
        // одну строку типа корабля.
        let row_h = l.line + l.line / 2;
        assert!(
            l.first_row_y + 21 * row_h + l.line < h as i32 - l.margin - l.frame,
            "{w}x{h}: содержимое выходит за рамку"
        );
        assert!(
            l.first_row_y + 22 * row_h + l.line < h as i32 - l.margin - l.frame,
            "{w}x{h}: Cobra Mk IV не помещается в рамку"
        );
    }
}

/// Экран залит непрозрачным фоном, рамка белая, заголовок по центру.
/// `ELITE_DUMP_STATUS=<file>` сохраняет кадр в PPM для визуальной проверки.
#[test]
fn draw_fills_layer_and_centers_title() {
    let status = opened();
    let font = vec![0xFFu8; 0x300];
    let mut f = Frame::new(1024, 768);
    status.draw(&mut f, &font, &[]);
    assert!(f.pixels().iter().all(|&p| p != 0), "layer not opaque");

    let l = draw::layout(1024, 768);
    // Угол внешней рамки — белый.
    assert_eq!(
        f.pixels()[(l.margin as usize) * 1024 + l.margin as usize],
        crate::cockpit::FRAME_COLOR,
        "рамка не нарисована"
    );
    // Заголовок — голубой, по центру.
    let title = "COMMANDER KRYTEN";
    let inner_x = l.margin + l.frame;
    let inner_w = 1024 - 2 * inner_x;
    let tw = title.len() as i32 * 8 * l.text as i32;
    let tx = inner_x + (inner_w - tw) / 2;
    assert_eq!(
        f.pixels()[l.title_y as usize * 1024 + tx as usize],
        0xFF00_D7D7,
        "заголовок не по центру или не голубой"
    );
    // Красной шапки у экрана больше нет.
    assert!(
        !f.pixels().iter().any(|&p| p == crate::cockpit::BAR_RED),
        "лишняя красная шапка"
    );
    // Текст даёт заметное число пикселей.
    let lit = f.pixels().iter().filter(|&&p| p != 0xFF00_0000).count();
    assert!(lit > 500, "текста слишком мало: {lit}");
    if let Ok(path) = std::env::var("ELITE_DUMP_STATUS") {
        let mut g = Frame::new(1024, 768);
        status.draw(&mut g, crate::font::ZX_FONT, &[]);
        crate::headless::write_ppm(&path, g.pixels(), 1024, 768);
    }
}

/// Все поля снимка доступны редактору отгрузок: пассажиры, ASP, Jammer, ранг.
#[test]
fn mission_rows_show_active_states() {
    let m = MissionInfo {
        mission1_in_flight: 1,
        mission2: 1,
        mission3: 3,
        ext_weapon: 0x20,
        mineral_life: 3,
        targon_war: 0x82,
        rating2: 0x87,
        war_progress: 0x10,
        cargo_found: 0xF082,
        ..Default::default()
    };
    let rows: Vec<_> = m.rows().into_iter().map(|(k, v)| (k, v)).collect();
    assert_eq!(rows.len(), 10, "в редакторе должны быть все поля MissionInfo");
    assert_eq!(rows[0].1, "passengers aboard");
    assert_eq!(rows[1].1, "1");
    assert_eq!(rows[2].1, "active");
    assert_eq!(rows[3].1, "active");
    assert_eq!(rows[6].1, "active (82)");
    assert_eq!(rows[9].1, "F082");
}

/// Завершённые миссии и конец войны распознаются по битам и значениям полей.
#[test]
fn mission_rows_show_completed_states() {
    let m = MissionInfo {
        mission2: 3,
        ext_weapon: 0x09,
        targon_war: 0x01,
        ..Default::default()
    };
    let rows = m.rows();
    assert_eq!(rows[0].1, "completed");
    assert_eq!(rows[2].1, "destroyed");
    assert_eq!(rows[3].1, "completed");
    assert_eq!(rows[6].1, "ended (01)");
    let empty = MissionInfo::default().rows();
    assert_eq!(empty[0].1, "none");
    assert_eq!(empty[2].1, "none");
    assert_eq!(empty[3].1, "none");
    assert_eq!(empty[6].1, "none (00)");
}

/// Сообщения миссий публикуются под оборудованием, а не рядом с основной
/// информацией: предложение красное, сдача — то же название синим.
#[test]
fn mission_notices_are_drawn_below_equipment() {
    let status = opened();
    let font = crate::font::ZX_FONT;
    let l = draw::layout(1024, 768);
    let row_h = l.line + l.line / 2;
    let equipment_y = l.first_row_y + 7 * row_h;
    // Заголовок equipment на строке 7; список пуст; одна пустая строка перед
    // сообщениями — значит первое сообщение начинается на строке 9.
    let notice_y = l.first_row_y + (7 + 2 + status.info.equipment.len() as i32) * row_h;
    let width = 1024usize;

    let mut offer = Frame::new(1024, 768);
    status.draw(&mut offer, font, &[MissionNotice::offer()]);
    let red_above = offer.pixels()[..(notice_y as usize) * width]
        .iter()
        .filter(|&&p| p == 0xFFD7_0000)
        .count();
    let red_below = offer.pixels()[(notice_y as usize) * width..]
        .iter()
        .filter(|&&p| p == 0xFFD7_0000)
        .count();
    assert_eq!(red_above, 0, "предложение миссии сдвинуло блок оборудования");
    assert!(red_below > 0, "красного предложения под оборудованием нет");

    let mut unload = Frame::new(1024, 768);
    status.draw(&mut unload, font, &[MissionNotice::unload()]);
    let blue_above = unload.pixels()[..(notice_y as usize) * width]
        .iter()
        .filter(|&&p| p == 0xFF00_00D7)
        .count();
    let blue_below = unload.pixels()[(notice_y as usize) * width..]
        .iter()
        .filter(|&&p| p == 0xFF00_00D7)
        .count();
    assert_eq!(blue_above, 0, "синее сообщение залезло в основную информацию");
    assert!(blue_below > 0, "синего сообщения о сдаче нет");

    // Заголовок сообщения — в нижней части экрана, после equipment.
    assert!(notice_y > equipment_y, "сообщение не перенесено вниз");
}

/// Закрытый экран не мешает игре: `close` только снимает флаг.
#[test]
fn close_deactivates_screen() {
    let mut status = opened();
    status.close();
    assert!(!status.active);
}
