use super::*;
use crate::cockpit;
use crate::display::Frame;
use crate::font::ZX_FONT;

/// Экран читает original-поля из живой памяти: флаги, 17 ячеек груза,
/// состояние минеральной жизни, а также топливо и деньги из блока командира.
#[test]
fn open_reads_original_inventory_fields() {
    let mut mem = vec![0u8; 0xE000];
    let pilot = 0xD054usize;
    // 1234.5 кредита = 12345 десятых: cash2 = 1, cash1 = 2345.
    mem[pilot + 18..pilot + 20].copy_from_slice(&1u16.to_le_bytes());
    mem[pilot + 20..pilot + 22].copy_from_slice(&2345u16.to_le_bytes());
    mem[pilot + OFF_FUEL] = 70;
    mem[pilot + OFF_LARGE_CARGO] = 1;
    mem[pilot + OFF_EXT_WEAPON] = PASSENGERS_BIT | 0x01;
    mem[pilot + OFF_CARGO] = 2;
    mem[pilot + OFF_CARGO + MINERALS] = 4;
    mem[pilot + OFF_MINERAL_LIFE] = 1;

    let mut inv = Inventory::new();
    inv.open(&mem, pilot as u16);
    assert!(inv.is_active());
    assert_eq!(inv.fuel(), 70);
    assert_eq!(inv.cash_tenths(), 12_345);
    assert!(inv.large_cargo(), "флаг Large Cargo Bay не прочитан");
    assert!(inv.passengers(), "бит 5 PilotExtWeapon не прочитан");
    assert_eq!(inv.cargo()[0], 2);
    assert_eq!(inv.cargo()[1], 0);
    assert_eq!(inv.cargo()[MINERALS], 4);

    inv.close();
    assert!(!inv.is_active());
}

/// Original печатает Fuel, Cash, пустую строку, синюю Large Cargo Bay и
/// затем груз; никаких System и имён системы на этом экране нет.
#[test]
fn rows_follow_original_and_skip_empty_cargo() {
    let mut mem = vec![0u8; 0xE000];
    let pilot = 0xD054usize;
    mem[pilot + OFF_FUEL] = 70;
    mem[pilot + 20..pilot + 22].copy_from_slice(&1000u16.to_le_bytes());
    mem[pilot + OFF_LARGE_CARGO] = 1;
    mem[pilot + OFF_CARGO] = 2;
    mem[pilot + OFF_CARGO + MINERALS] = 4;
    mem[pilot + OFF_MINERAL_LIFE] = 1;

    let mut inv = Inventory::new();
    inv.open(&mem, pilot as u16);
    let rows = inv.rows();

    assert_eq!(rows[0], Row::Pair("Fuel".to_string(), "7.0 Light Years".to_string()));
    assert_eq!(rows[1], Row::Pair("Cash".to_string(), "100.0 Cr".to_string()));
    assert_eq!(rows[2], Row::Blank);
    assert!(rows.contains(&Row::Blue("Large Cargo Bay".to_string())));
    assert!(rows.contains(&Row::Good("Food".to_string(), "2t".to_string())));
    assert!(rows.contains(&Row::Good(
        "Mineral Life".to_string(),
        "4t".to_string()
    )));
    assert!(
        !rows
            .iter()
            .any(|row| matches!(row, Row::Good(name, _) if name == "Textiles")),
        "пустая ячейка груза не должна печататься"
    );
    assert!(
        !rows.iter().any(|row| matches!(row, Row::Plain(s) if s.contains("System") || s.contains("Market"))),
        "System и Market Prices не должны печататься"
    );
    assert!(
        !rows.iter().any(|row| matches!(row, Row::Plain(s) if s == "Passengers")),
        "без пассажиров original печатает груз"
    );
}

/// Без флагов original оставляет пустую строку после Cash и не печатает
/// ни Large Cargo Bay, ни груз.
#[test]
fn rows_omit_optional_lines_without_flags() {
    let mem = vec![0u8; 0xE000];
    let mut inv = Inventory::new();
    inv.open(&mem, 0xD054);
    let rows = inv.rows();

    assert_eq!(rows, vec![
        Row::Pair("Fuel".to_string(), "0.0 Light Years".to_string()),
        Row::Pair("Cash".to_string(), "0.0 Cr".to_string()),
        Row::Blank,
    ]);
}

/// `sub_7A27` выбирает `REFUGEES` или `DESCENT` по войне и рангу; список
/// груза в этом случае не печатается.
#[test]
fn passenger_row_chooses_refugees_or_descent() {
    let mut mem = vec![0u8; 0xE000];
    let pilot = 0xD054usize;
    mem[pilot + OFF_EXT_WEAPON] = PASSENGERS_BIT;
    mem[pilot + OFF_CARGO] = 2;

    let mut inv = Inventory::new();
    inv.open(&mem, pilot as u16);
    let rows = inv.rows();
    assert!(rows.contains(&Row::Plain("Refugees".to_string())));
    assert!(!rows.iter().any(|row| matches!(row, Row::Good(name, _) if name == "Food")));

    mem[pilot + OFF_TARGON_WAR] = 3;
    mem[pilot + OFF_RATING2] = DESCENT_RATING;
    inv.open(&mem, pilot as u16);
    let rows = inv.rows();
    assert!(rows.contains(&Row::Plain("Descent".to_string())));
    assert!(!rows.contains(&Row::Plain("Refugees".to_string())));
}

/// `sub_5E1A` original меняет имя `MINERALS` по состоянию минеральной жизни:
/// живая жизнь даёт `Mineral Life`, иначе остаётся `Minerals`.
#[test]
fn mineral_cargo_name_depends_on_life_state() {
    assert_eq!(cargo_name(MINERALS, 4, 1), "Mineral Life");
    assert_eq!(cargo_name(MINERALS, 4, 3), "Mineral Life");
    assert_eq!(cargo_name(MINERALS, 4, 0xFF), "Minerals");
    assert_eq!(cargo_name(MINERALS, 2, 1), "Minerals");
    assert_eq!(cargo_name(MINERALS, 4, 0), "Minerals");
    assert_eq!(cargo_name(0, 2, 0xFF), "Food");
}

/// `sub_E31E` печатает после числа единицу груза строчными: `t`, `kg` или `g`.
#[test]
fn cargo_quantities_include_original_units() {
    assert_eq!(cargo_unit(0), "t");
    assert_eq!(cargo_unit(MINERALS), "t");
    assert_eq!(cargo_unit(13), "kg");
    assert_eq!(cargo_unit(14), "kg");
    assert_eq!(cargo_unit(15), "g");
    assert_eq!(cargo_unit(16), "t");

    let mut mem = vec![0u8; 0xE000];
    let pilot = 0xD054usize;
    mem[pilot + OFF_CARGO + 13] = 2;
    mem[pilot + OFF_CARGO + 15] = 3;
    let mut inv = Inventory::new();
    inv.open(&mem, pilot as u16);
    let rows = inv.rows();
    assert!(rows.contains(&Row::Good("Gold".to_string(), "2kg".to_string())));
    assert!(rows.contains(&Row::Good("Gem-Stones".to_string(), "3g".to_string())));
}

/// Имена товаров рисуются белым: в original они идут вместе с числом, а не
/// голубыми подписями параметров вроде Fuel и Cash.
#[test]
fn goods_names_are_white() {
    let mut mem = vec![0u8; 0xE000];
    let pilot = 0xD054usize;
    mem[pilot + OFF_CARGO] = 2; // Food
    let mut inv = Inventory::new();
    inv.open(&mem, pilot as u16);

    let mut hd = Frame::new(1280, 960);
    inv.draw(&mut hd, ZX_FONT);
    let px = hd.pixels();

    let text = (960f32 / 300.0).floor().max(1.0) as usize;
    let cell = 8 * text as i32;
    let frame_line = cockpit::LINE.max(1);
    let margin = cockpit::panel_geometry(1280, 960).margin;
    let x = margin + frame_line + cell;
    let row_h = cell + cell / 2;
    // Fuel, Cash, пустая строка и первая строка груза.
    let y = margin + frame_line + cell + 2 * cell + 3 * row_h;

    let mut white = false;
    let mut cyan = false;
    for yy in y..(y + cell) {
        for xx in x..(x + 4 * cell) {
            match px[yy as usize * hd.width + xx as usize] {
                FRAME => white = true,
                LABEL => cyan = true,
                _ => {}
            }
        }
    }
    assert!(white, "имя Food не нарисовано белым");
    assert!(!cyan, "имя Food нарисовано голубым");
}

/// Заголовок по центру и двухцветный, параметры с большой буквы, рамка не
/// заходит за край.
#[test]
fn draw_uses_centered_two_tone_title_and_capitalized_labels() {
    let mut mem = vec![0u8; 0xE000];
    let pilot = 0xD054usize;
    mem[pilot + 20..pilot + 22].copy_from_slice(&1000u16.to_le_bytes());
    mem[pilot + OFF_FUEL] = 70;
    let mut inv = Inventory::new();
    inv.open(&mem, pilot as u16);

    let mut hd = Frame::new(1280, 960);
    inv.draw(&mut hd, ZX_FONT);
    let px = hd.pixels();
    let at = |x: usize, y: usize| px[y * hd.width + x];

    let text = (960f32 / 300.0).floor().max(1.0) as usize;
    let cell = 8 * text as i32;
    let frame_line = cockpit::LINE.max(1);
    let margin = cockpit::panel_geometry(1280, 960).margin;
    let inner_x = margin + frame_line;
    let inner_w = 1280 - 2 * inner_x;
    let title = "INVENTORY";
    let tw = title.len() as i32 * cell;
    let tx = inner_x + (inner_w - tw) / 2;
    let ty = inner_x + cell;

    let has_color = |color: u32, from: i32, to: i32| {
        (from..to).any(|yy| (tx..tx + tw).any(|xx| at(xx as usize, yy as usize) == color))
    };
    assert!(
        has_color(FRAME, ty, ty + cell / 2),
        "нет белой половины заголовка"
    );
    assert!(
        has_color(LABEL, ty + cell / 2, ty + cell),
        "нет голубой половины заголовка"
    );

    // Столбцы заголовка симметричны относительно центра экрана.
    assert_eq!(tx - inner_x, inner_x + inner_w - (tx + tw));

    assert!(px.contains(&LABEL), "нет подписей полей");
    assert_eq!(px[0], BG, "рамка не должна заходить за край");
}
