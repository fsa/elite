//! Тесты экрана закупки.

use super::Shop;
use super::items::{
    CARGO_BAY_ITEM, ENERGY_BOMB_ITEM, ESCAPE_POD_ITEM, FUEL_MAX, MISSILES_MAX, NAME_CHARS,
    PRICE_CHARS, SUPER_LASER_ITEM, SUPER_LASER_TYPE, TOAST_FRAMES, laser_name,
};
use super::layout::{
    KLADOV_SHOP, OFF_CASH1, OFF_CASH2, OFF_COBRA, OFF_FREE_CARGO, OFF_FUEL, OFF_LASERS,
    OFF_MINERAL, OFF_MISSILES, OFF_TECH,
};
use super::render::{BG, CURSOR_BG, FITTED_FG, FRAME, LABEL, WARN_BG, fmt_fuel, wrap};
use crate::cockpit::BAR_MAGENTA;
use crate::display::Frame;
use crate::flight::{Flight, Z80_COCKPIT_BAR_ATTR, Z80_ESCAPE_POD};

/// Блок командира и данные системы версии Кладова — как в снапшоте
/// `zx_src/kladov.snapshot` (tech=10, cash=327986.8, ракеты 4, топливо 70,
/// грузовой отсек 0xFF, ECM 0x7F, IndDanger=0, система LAVE).
fn fake_kladov_mem() -> Vec<u8> {
    let mut m = vec![0u8; 0x10000];
    let p = KLADOV_SHOP.pilot as usize;
    // Имя командира (не используется экраном, но блок должен быть похож).
    m[p..p + 10].copy_from_slice(b"JAMESON   ");
    // cash2 = 327 (0x0147), cash1 = 9868 (0x268C) -> 327986.8 CR.
    m[p + OFF_CASH2..p + OFF_CASH2 + 2].copy_from_slice(&327u16.to_le_bytes());
    m[p + OFF_CASH1..p + OFF_CASH1 + 2].copy_from_slice(&9868u16.to_le_bytes());
    m[p + OFF_FREE_CARGO] = 0x14; // 20 тонн
    m[p + OFF_LASERS] = 1; // FRONT: pulse
    m[p + OFF_FUEL] = FUEL_MAX;
    m[p + OFF_MISSILES] = MISSILES_MAX;
    m[p + OFF_LASERS + 3] = 0; // RIGHT: пусто
    m[p + 48] = 0xFF; // большой грузовой отсек — установлен
    m[p + 49] = 0x7F; // E.C.M. — установлен (по-кладовски)
    m[p + OFF_TECH] = 10;
    // Таблица цен на 0x705F (14 записей по 3 байта, как в kladov128.bin).
    let prices: [[u8; 3]; 14] = [
        [0x00, 0x00, 0x00], // FUEL: динамическая цена в среднем байте
        [0x00, 0x2C, 0x01], // 30.0
        [0x00, 0xA0, 0x0F], // 400.0
        [0x00, 0x70, 0x17], // 600.0
        [0x00, 0xA0, 0x0F], // 400.0 (pulse)
        [0x01, 0x00, 0x00], // 1000.0 (beam)
        [0x00, 0x82, 0x14], // 525.0
        [0x01, 0x00, 0x00], // 1000.0
        [0x00, 0x28, 0x23], // 900.0
        [0x01, 0x88, 0x13], // 1500.0
        [0x01, 0x88, 0x13], // 1500.0 (docking)
        [0x05, 0x00, 0x00], // 5000.0
        [0x06, 0x00, 0x00], // 6000.0 (military laser)
        [0x00, 0x40, 0x1F], // 800.0 (mining laser)
    ];
    let base = KLADOV_SHOP.prices as usize;
    for (i, rec) in prices.iter().enumerate() {
        m[base + i * 3..base + i * 3 + 3].copy_from_slice(rec);
    }
    m[base + 1] = 0x10; // динамическая цена топлива: 1.6 CR
    // Цена 15-го товара (`Super Laser`) в оригинале читается из ПЗУ
    // (`loc_80B4`: `ld hl,667h`); в 48K ROM там `21 00 00` = 33000.0 CR.
    let extra = KLADOV_SHOP.prices_high as usize;
    m[extra..extra + 3].copy_from_slice(&[0x21, 0x00, 0x00]);
    // Данные системы (LAVE) — из hdmap-тестов.
    let gl = KLADOV_SHOP.galaxy;
    m[gl.seed..gl.seed + 6].copy_from_slice(&[0x4A, 0x5A, 0x48, 0x02, 0x53, 0xB7]);
    m[gl.sys_y] = 173;
    m[gl.sys_x] = 20;
    m[gl.digraphs..gl.digraphs + 64]
        .copy_from_slice(b"ALLEXEGEZACEBISOUSESARMAINDIREA?ERATENBERALAVETIEDORQUANTEISRION");
    m[KLADOV_SHOP.in_danger as usize] = 0;
    m
}

fn opened() -> (Shop, Vec<u8>) {
    let mem = fake_kladov_mem();
    let mut shop = Shop::new();
    shop.open(&mem, KLADOV_SHOP);
    shop.win_w = 1280;
    shop.win_h = 720;
    (shop, mem)
}

/// Открыть магазин в режиме Cobra Mk IV. `marker` — значение `byte_D08E`:
/// original пишет `0xFD`, кастомные сейвы используют `1` как булев признак.
fn opened_cobra(marker: u8) -> (Shop, Vec<u8>) {
    let (mut shop, mut mem) = opened();
    let p = shop.pilot();
    mem[p + OFF_COBRA] = marker;
    mem[shop.flag_addr(CARGO_BAY_ITEM)] = 0;
    mem[p + OFF_FREE_CARGO] = 20;
    shop.refresh(&mem);
    (shop, mem)
}

fn cash_at(mem: &[u8], pilot: u16) -> u32 {
    let p = pilot as usize;
    let c2 = u16::from_le_bytes([mem[p + OFF_CASH2], mem[p + OFF_CASH2 + 1]]) as u32;
    let c1 = u16::from_le_bytes([mem[p + OFF_CASH1], mem[p + OFF_CASH1 + 1]]) as u32;
    c2 * 10000 + c1
}

fn cash_of(mem: &[u8]) -> u32 {
    cash_at(mem, KLADOV_SHOP.pilot)
}

/// Экран открывается по данным командира: список из tech+3 товаров
/// (при `tech+3 >= 12` — весь обычный список из 14), установленное
/// оборудование помечено, деньги и система — из памяти.
#[test]
fn open_reads_commander_and_lists_items() {
    let (shop, _mem) = opened();
    assert!(shop.active);
    // tech=10: tech+3 >= 12, поэтому печатаются все 14 обычных товаров.
    assert_eq!(shop.rows, (1..=14).collect::<Vec<u8>>());
    assert_eq!(shop.cash, 327 * 10000 + 9868);
    assert_eq!(shop.system, "LAVE");
    assert!(shop.fitted[3], "грузовой отсек должен быть установлен");
    assert!(shop.fitted[4], "ECM должен быть установлен");
    assert!(!shop.fitted[11], "докинг-компьютер не установлен");
    assert_eq!(shop.missiles, MISSILES_MAX);
    assert!(!shop.in_flight);
}

/// Граница длины списка (`0xE990..0xE99B`): пока `tech+3 < 12`, печатается
/// `tech+3` товаров; при `tech+3 >= 12` оригинал сразу берёт 14.
#[test]
fn list_length_jumps_to_14_when_tech_plus_3_reaches_12() {
    let (mut shop, mut mem) = opened();
    let p = shop.pilot();
    for (tech, want) in [(0u8, 3u8), (8, 11), (9, 14), (13, 14)] {
        mem[p + OFF_TECH] = tech;
        shop.refresh(&mem);
        assert_eq!(shop.rows, (1..=want).collect::<Vec<u8>>(), "tech {tech}");
    }
}

/// Покупка докинг-компьютера (1500.0): флаг установлен, деньги списаны;
/// повторная покупка — «ALREADY FITTED» без списания.
#[test]
fn buy_docking_computer_writes_flag_and_cash() {
    let (mut shop, mut mem) = opened();
    let before = cash_of(&mem);
    shop.buy_number(&mut mem, 11);
    assert_eq!(mem[shop.flag_addr(11)], 0xFF, "флаг не записан");
    assert_eq!(cash_of(&mem), before - 15000);
    assert!(shop.fitted[11]);
    assert_eq!(shop.toast_text(), None);
    // Повторно — уже установлено, деньги не трогаем.
    shop.buy_number(&mut mem, 11);
    assert_eq!(
        shop.toast_text(),
        Some("Docking Computer already fitted")
    );
    assert_eq!(cash_of(&mem), before - 15000);
}

/// Покупка спасательной капсулы ставит флаг `PilotEscapePod`. Оригинал
/// перекрашивает панель при следующем вылете (`sub_9946`), а нативный цвет
/// читает записанный им экранный атрибут.
#[test]
fn escape_pod_purchase_prepares_magenta_cockpit_on_launch() {
    let (mut shop, mut mem) = opened();
    let before = cash_of(&mem);
    assert_eq!(mem[Z80_ESCAPE_POD], 0, "предусловие: капсулы нет");

    shop.buy_number(&mut mem, ESCAPE_POD_ITEM);

    assert_eq!(mem[shop.flag_addr(ESCAPE_POD_ITEM)], 0xFF, "флаг не записан");
    assert_eq!(shop.flag_addr(ESCAPE_POD_ITEM), Z80_ESCAPE_POD);
    assert_eq!(cash_of(&mem), before - 10000);

    // Так `sub_9946` отметил бы панель при вылете с установленной капсулой.
    mem[Z80_COCKPIT_BAR_ATTR] = 0x1F;
    let mut flight = Flight::new();
    flight.sync_from_z80(&mem);
    assert_eq!(flight.cockpit_bar_color(), BAR_MAGENTA);
}

/// Ракет больше четырёх нельзя («ALL PRESENT» в оригинале) — без оплаты.
#[test]
fn missiles_full_refused_without_payment() {
    let (mut shop, mut mem) = opened();
    let before = cash_of(&mem);
    shop.buy_number(&mut mem, 2);
    assert_eq!(shop.toast_text(), Some("Missiles full (4/4)"));
    assert_eq!(cash_of(&mem), before, "деньги не должны списаться");
    // Товар 2 — ракета: `pilot+45+2 = pilot+47` совпадает с PilotMissiles.
    assert_eq!(mem[shop.flag_addr(2)], MISSILES_MAX, "предусловие: 4 ракеты");
    // Мало ракет — покупка работает.
    mem[shop.pilot() + OFF_MISSILES] = 3;
    shop.refresh(&mem);
    shop.buy_number(&mut mem, 2);
    assert_eq!(mem[shop.pilot() + OFF_MISSILES], 4);
    assert_eq!(cash_of(&mem), before - 300, "МИССИЛА стоит 30.0");
}

/// Нехватка денег: тост и никаких изменений (оригинал при этом терял
/// деньги — см. комментарий к модулю).
#[test]
fn not_enough_cash_is_refused() {
    let (mut shop, mut mem) = opened();
    let p = shop.pilot();
    // Маленькие деньги: 50.0 CR.
    mem[p + OFF_CASH2..p + OFF_CASH2 + 2].copy_from_slice(&0u16.to_le_bytes());
    mem[p + OFF_CASH1..p + OFF_CASH1 + 2].copy_from_slice(&500u16.to_le_bytes());
    shop.refresh(&mem);
    shop.buy_number(&mut mem, 13); // MILITARY LASER, 6000.0
    assert_eq!(shop.toast_text(), Some("Not enough cash"));
    assert_eq!(cash_of(&mem), 500);
    assert_eq!(mem[shop.flag_addr(13)], 0, "лазер не должен записаться");
}

/// Заправка: топливо до 70, динамическая цена обнуляется, производная
/// переменная Fuel пересчитана (`2*fuel + fuel/4` = 157).
#[test]
fn fuel_purchase_refills_and_zeroes_price() {
    let (mut shop, mut mem) = opened();
    let p = shop.pilot();
    mem[p + OFF_FUEL] = 50;
    mem[KLADOV_SHOP.prices as usize + 1] = 0x10; // 1.6 CR
    shop.refresh(&mem);
    let before = cash_of(&mem);
    shop.buy_number(&mut mem, 1);
    assert_eq!(mem[p + OFF_FUEL], FUEL_MAX);
    assert_eq!(mem[KLADOV_SHOP.prices as usize + 1], 0, "цена не обнулена");
    assert_eq!(
        cash_of(&mem),
        before - 16,
        "списана динамическая цена 1.6 CR"
    );
    assert_eq!(mem[KLADOV_SHOP.fuel_derived as usize], 2 * 70 + 70 / 4);
    assert_eq!(shop.toast_text(), Some("Fuel tank full"));
}

/// Лазер: крепление выбирается после покупки, старый лазер снимается и
/// его полная цена возвращается.
#[test]
fn laser_mount_replaces_and_refunds_old() {
    let (mut shop, mut mem) = opened();
    let p = shop.pilot();
    assert_eq!(mem[p + OFF_LASERS], 1, "предусловие: FRONT = pulse");
    let before = cash_of(&mem);
    shop.buy_number(&mut mem, 6); // EXTRA BEAM LASERS, 1000.0
    assert!(shop.mount.is_some(), "должно открыться окно крепления");
    assert_eq!(cash_of(&mem), before, "до выбора крепления не платим");
    shop.choose_mount(&mut mem, 0); // FRONT
    assert_eq!(mem[p + OFF_LASERS], 2, "слот не обновлён");
    // Заплатили 1000.0 за beam, вернули полную цену pulse (400.0).
    assert_eq!(cash_of(&mem), before - 10000 + 4000);
    assert_eq!(
        shop.toast_text(),
        Some("Beam laser mounted front")
    );
    // Пустое крепление: деньги списаны, возврата нет.
    let before = cash_of(&mem);
    shop.buy_number(&mut mem, 5); // PULSE, 400.0
    shop.choose_mount(&mut mem, 3); // RIGHT
    assert_eq!(mem[p + OFF_LASERS + 3], 1);
    assert_eq!(cash_of(&mem), before - 4000);
}

/// Отмена окна крепления не списывает денег.
#[test]
fn cancelled_mount_charges_nothing() {
    let (mut shop, mut mem) = opened();
    let before = cash_of(&mem);
    shop.buy_number(&mut mem, 5);
    assert!(shop.mount.is_some());
    shop.cancel_mount();
    assert!(shop.mount.is_none());
    assert_eq!(cash_of(&mem), before);
}

/// Скрытый 15-й товар `Super Laser`: оригинал принимает его на планете с
/// `TechLvl >= 14` (`sub_D8CE`) и пишет в крепление код `0x42`, который
/// страница капитана печатает как `SUPER LASER`. Нативный магазин показывает
/// его последней строкой и не паникует при отображении типа.
#[test]
fn super_laser_is_sold_on_high_tech_planet() {
    for tech in [14u8, 15] {
        let (mut shop, mut mem) = opened();
        let p = shop.pilot();
        mem[p + OFF_TECH] = tech;
        shop.refresh(&mem);
        assert_eq!(
            shop.rows,
            (1..=SUPER_LASER_ITEM).collect::<Vec<u8>>(),
            "tech {tech}"
        );

        let before = cash_of(&mem);
        shop.buy_number(&mut mem, SUPER_LASER_ITEM);
        assert!(shop.mount.is_some());
        shop.choose_mount(&mut mem, 3); // RIGHT пуст: возврата за старый лазер нет
        assert_eq!(mem[p + OFF_LASERS + 3], SUPER_LASER_TYPE);
        assert_eq!(cash_of(&mem), before - 330000, "цена 33000.0 CR");
        assert_eq!(shop.toast_text(), Some("Super laser mounted right"));
    }
    let (mut shop, mut mem) = opened();
    let p = shop.pilot();
    mem[p + OFF_TECH] = 13;
    shop.refresh(&mem);
    assert_eq!(shop.rows, (1..=14).collect::<Vec<u8>>());
    shop.buy_number(&mut mem, SUPER_LASER_ITEM);
    assert_eq!(shop.toast_text(), Some("No such item"));
    assert_eq!(laser_name(SUPER_LASER_TYPE), "Super");
}

/// В полёте (IndDanger <> 0) экран открывается, но покупки запрещены.
#[test]
fn in_flight_blocks_purchases() {
    let (mut shop, mut mem) = opened();
    mem[KLADOV_SHOP.in_danger as usize] = 4;
    shop.refresh(&mem);
    let before = cash_of(&mem);
    shop.buy_number(&mut mem, 11);
    assert!(shop.in_flight);
    assert_eq!(
        shop.toast_text(),
        Some("Dock at a station to buy equipment")
    );
    assert_eq!(cash_of(&mem), before);
    assert_eq!(mem[shop.flag_addr(11)], 0);
}

/// Мышь: наведение подсвечивает строку, клик покупает её.
#[test]
fn mouse_hover_and_click_buy_row() {
    let (mut shop, mut mem) = opened();
    let g = shop.geo();
    // Строка 0 (FUEL), центр.
    let y = g.list_y as f64 + g.row_h as f64 / 2.0;
    shop.point_at((g.x0 + 10) as f64, y);
    assert_eq!(shop.hover, Some(0));
    // Наводимся на докинг-компьютер (строка 10) и кликаем.
    let y = g.list_y as f64 + 10.5 * g.row_h as f64;
    shop.point_at((g.x0 + 10) as f64, y);
    assert_eq!(shop.hover, Some(10));
    let before = cash_of(&mem);
    shop.click(&mut mem);
    assert_eq!(cash_of(&mem), before - 15000);
    // Вне списка курсор не выставляется.
    shop.point_at(0.0, y);
    assert_eq!(shop.hover, None);
}

/// Клавиатура: стрелки выбирают строку, Enter покупает выбранную; в окне
/// крепления цифры 1-4 выбирают слот (0-3 принимаются для совместимости).
#[test]
fn enter_buys_selected_row_and_mount_digit_selects_slot() {
    let (mut shop, mut mem) = opened();
    // Строка 0 = FUEL (динамическая цена 1.6 в fake mem).
    let before = cash_of(&mem);
    shop.confirm(&mut mem);
    assert_eq!(
        cash_of(&mem),
        before - 16,
        "Enter должен купить выбранную строку"
    );

    // Товар 5 (PULSE LASER) — 5-я строка в списке 1..=13.
    shop.move_selection(4);
    assert_eq!(shop.cursor, 4);
    let before = cash_of(&mem);
    shop.confirm(&mut mem);
    assert!(shop.mount.is_some(), "должно открыться окно крепления");
    // Цифры вне 1-4/0 игнорируются, 4 выбирает RIGHT.
    shop.input_digit(&mut mem, 9);
    assert!(shop.mount.is_some());
    shop.input_digit(&mut mem, 4);
    assert!(shop.mount.is_none());
    assert_eq!(mem[shop.pilot() + OFF_LASERS + 3], 1);
    assert_eq!(cash_of(&mem), before - 4000);
}

/// Слой рисуется непрозрачно: есть шапка, строки, панель и помощь.
#[test]
fn draw_fills_layer() {
    let (mut shop, mem) = opened();
    let font = vec![0xFFu8; 0x300];
    let mut f = Frame::new(1280, 720);
    shop.draw(&mut f, &font, &mem);
    assert!(f.pixels().iter().all(|&p| p != 0), "слой не непрозрачный");
    let distinct: std::collections::HashSet<u32> =
        f.pixels().iter().copied().collect();
    // Общая палитра: фон, рамка/значения, подписи и подсветка выбранной
    // строки. Остальные оттенки появляются вместе с тостом и модальным окном.
    assert!(
        [BG, FRAME, LABEL, CURSOR_BG]
            .iter()
            .all(|c| distinct.contains(c)),
        "в палитре не хватает общих цветов: {distinct:X?}"
    );
    // Крепление лазера FRONT = PULSE на панели корабля.
    assert!(f.pixels().iter().any(|&p| p == FITTED_FG));
    // Тост рисуется и гаснет через несколько кадров (ракеты уже полны —
    // покупка отклоняется с сообщением, память не меняется).
    shop.buy_number(&mut { fake_kladov_mem() }, 2);
    assert_eq!(shop.toast_text(), Some("Missiles full (4/4)"));
    shop.draw(&mut f, &font, &mem);
    assert!(f.pixels().iter().any(|&p| p == WARN_BG), "нет панели тоста");
    for _ in 0..TOAST_FRAMES {
        shop.draw(&mut f, &font, &mem);
    }
    assert_eq!(shop.toast_text(), None, "тост не погас");
}

/// Экран закупки оформлен как остальные нативные экраны: чёрный фон, белая
/// рамка с общим отступом и двухцветный заголовок.
#[test]
fn draw_uses_common_screen_frame() {
    let (mut shop, mem) = opened();
    let g = shop.geo();
    let font = vec![0xFFu8; 0x300];
    let mut f = Frame::new(1280, 720);
    shop.draw(&mut f, &font, &mem);

    let px = |x: usize, y: usize| f.pixels()[y * f.width + x];
    let m = crate::cockpit::panel_geometry(1280, 720).margin as usize;
    let t = crate::cockpit::LINE as usize;
    assert_eq!(px(0, 0), BG, "фон должен быть чёрным");
    for x in m..(1280 - m) {
        assert_eq!(px(x, m), FRAME, "нет верхней линии рамки");
        assert_eq!(px(x, 720 - m - 1), FRAME, "нет нижней линии рамки");
    }
    for y in m..(720 - m) {
        assert_eq!(px(m, y), FRAME, "нет левой линии рамки");
        assert_eq!(px(1280 - m - 1, y), FRAME, "нет правой линии рамки");
    }
    // Толщина рамки — та же, что у кокпита; сразу за ней идёт фон.
    assert_eq!(px(m + t - 1, m + t - 1), FRAME);
    assert_eq!(px(m + t, m + t), BG);

    // Внутренних рамок списка нет: выделение первой строки начинается сразу
    // от левого края списка.
    assert_eq!(
        px(g.x0 as usize, (g.list_y + 1) as usize),
        CURSOR_BG,
        "выделение должно начинаться от края списка"
    );

    // Заголовок: верх глифов белый, низ — голубой, как на экране цен.
    let title_ts = g.ts;
    let tx = ((1280 - "EQUIP SHIP".len() * 8 * title_ts) / 2) as usize;
    assert_eq!(px(tx, g.title_y as usize + 1), FRAME);
    assert_eq!(px(tx, (g.title_y + 4 * title_ts as i32) as usize), LABEL);
}

/// Раскладка: колонка цен не налезает на имена, панель корабля получает
/// заметную часть ширины, а топливо показывается в световых годах
/// (байт `70` = 7.0 св. года, как в оригинале).
#[test]
fn layout_has_room_for_prices_and_panel() {
    let (mut shop, _mem) = opened();
    shop.win_w = 1024;
    shop.win_h = 768;
    let g = shop.geo();
    let name_right = g.x_name + NAME_CHARS * g.ch;
    let price_left = g.x_price - PRICE_CHARS * g.ch;
    assert!(
        price_left >= name_right + g.ch,
        "цена налезает на название: {price_left} < {name_right}"
    );
    assert!(
        g.panel_w >= 20 * g.ch as usize,
        "панель слишком узкая: {}px",
        g.panel_w
    );
    assert_eq!(fmt_fuel(70), "7.0");
    assert_eq!(fmt_fuel(0), "0.0");
    assert_eq!(fmt_fuel(35), "3.5");
    assert!(wrap("survive ship destruction", 20).len() >= 2);
}

/// Cobra Mk IV принимает до четырёх грузовых отсеков: счётчик идёт
/// `FF -> FE -> FD -> FC`, свободный трюм растёт на 15, а вместимость
/// пересчитывается по числу отсеков (20/35/50/65/80). Штатный маркер `0xFD`
/// и булев `1` из кастомных сейвов ведут себя одинаково.
#[test]
fn cobra_mk4_buys_four_cargo_bays() {
    for marker in [0xFD, 0x01] {
        let (mut shop, mut mem) = opened_cobra(marker);
        let bay = shop.flag_addr(CARGO_BAY_ITEM);
        let before = cash_of(&mem);
        assert_eq!(shop.cargo_cap, 20, "marker {marker:#x}");
        assert!(!shop.fitted[CARGO_BAY_ITEM as usize]);

        for n in 1..=4u8 {
            shop.buy_number(&mut mem, CARGO_BAY_ITEM);
            assert_eq!(mem[bay], 0u8.wrapping_sub(n), "marker {marker:#x}");
            assert_eq!(shop.units(&mem, CARGO_BAY_ITEM), n);
            assert_eq!(shop.free_cargo, 20 + 15 * n);
            assert_eq!(shop.cargo_cap, 20 + 15 * n);
            assert_eq!(shop.fitted[CARGO_BAY_ITEM as usize], n == 4);
        }
        assert_eq!(before - cash_of(&mem), 4 * 4000, "четыре отсека");

        let after = cash_of(&mem);
        shop.buy_number(&mut mem, CARGO_BAY_ITEM);
        assert_eq!(
            shop.toast_text(),
            Some("Large Cargo Bay already fitted")
        );
        assert_eq!(cash_of(&mem), after, "пятый отсек не оплачивается");
        assert_eq!(mem[bay], 0xFC);
    }
}

/// Обычные флаги у Cobra Mk IV тоже покупаются до четырёх штук; только
/// четвёртая ячейка `0xFC` считается пределом.
#[test]
fn cobra_mk4_allows_four_flags() {
    for marker in [0xFD, 0x01] {
        let (mut shop, mut mem) = opened_cobra(marker);
        let dock = shop.flag_addr(11);
        let before = cash_of(&mem);
        assert_eq!(mem[dock], 0);

        for n in 1..=4u8 {
            shop.buy_number(&mut mem, 11);
            assert_eq!(mem[dock], 0u8.wrapping_sub(n), "marker {marker:#x}");
            assert_eq!(shop.units(&mem, 11), n);
            assert_eq!(shop.fitted[11], n == 4);
        }
        assert_eq!(before - cash_of(&mem), 4 * 15000);

        let after = cash_of(&mem);
        shop.buy_number(&mut mem, 11);
        assert_eq!(
            shop.toast_text(),
            Some("Docking Computer already fitted")
        );
        assert_eq!(cash_of(&mem), after);
        assert_eq!(mem[dock], 0xFC);
    }
}

/// Панель корабля показывает Energy Bomb: у Mk III — только наличие,
/// у Mk IV — количество и предел (до четырёх).
#[test]
fn ship_panel_shows_energy_bomb_status_and_count() {
    let (mut shop, mut mem) = opened();
    assert_eq!(shop.energy_bomb_text(&mem), "No");
    shop.buy_number(&mut mem, ENERGY_BOMB_ITEM);
    assert_eq!(shop.energy_bomb_text(&mem), "Yes");
    assert_eq!(shop.units(&mem, ENERGY_BOMB_ITEM), 1);
    // На Mk III второй заряд купить нельзя.
    let after = cash_of(&mem);
    shop.buy_number(&mut mem, ENERGY_BOMB_ITEM);
    assert_eq!(shop.toast_text(), Some("Energy Bomb already fitted"));
    assert_eq!(cash_of(&mem), after);

    let (mut shop, mut mem) = opened_cobra(0xFD);
    assert_eq!(shop.energy_bomb_text(&mem), "0/4");
    for n in 1..=4u8 {
        shop.buy_number(&mut mem, ENERGY_BOMB_ITEM);
        assert_eq!(shop.energy_bomb_text(&mem), format!("{n}/4"));
    }
    assert!(shop.fitted[ENERGY_BOMB_ITEM as usize]);
}

/// ECM после стыковки хранится как `0x7F` (бит 7 снят). Покупки сохраняют
/// этот вид: `0x7E`, `0x7D`, `0x7C`; на `0x7C` достигается предел четырёх.
#[test]
fn cobra_mk4_ecm_keeps_docked_bit_until_limit() {
    for marker in [0xFD, 0x01] {
        let (mut shop, mut mem) = opened_cobra(marker);
        let ecm = shop.flag_addr(4);
        assert_eq!(mem[ecm], 0x7F);
        assert_eq!(shop.units(&mem, 4), 1);
        assert!(!shop.fitted[4]);

        for n in 1..=3u8 {
            shop.buy_number(&mut mem, 4);
            assert_eq!(mem[ecm], 0x7F - n);
            assert_eq!(shop.units(&mem, 4), n + 1);
        }
        assert_eq!(mem[ecm], 0x7C);
        assert!(shop.fitted[4]);
    }
}

/// Положительные значения из кастомных сейвов (`0x04` — четыре устройства)
/// читаются как количество: при пределе четырёх покупка не меняет ни ячейку,
/// ни деньги.
#[test]
fn cobra_mk4_positive_flag_count_is_at_limit() {
    let (mut shop, mut mem) = opened_cobra(0x01);
    let unit = shop.flag_addr(10);
    mem[unit] = 4;
    shop.refresh(&mem);
    assert_eq!(shop.units(&mem, 10), 4);
    assert!(shop.fitted[10]);

    let before = cash_of(&mem);
    shop.buy_number(&mut mem, 10);
    assert_eq!(shop.toast_text(), Some("Energy Unit already fitted"));
    assert_eq!(cash_of(&mem), before);
    assert_eq!(mem[unit], 4);
}

/// Вместимость трюма считается по счётчику отсеков, даже если магазин ещё
/// не открывали на покупку. Вырожденные значения повторяют формулу
/// `SetMaxTonnage`, а не трактуются как «число отсеков».
#[test]
fn cargo_cap_reads_bay_counter() {
    for (marker, flag, cap) in [
        (0x00, 0x00, 20),
        (0x00, 0xFF, 35),
        (0xFD, 0xFF, 35),
        (0xFD, 0xFE, 50),
        (0xFD, 0xFD, 65),
        (0xFD, 0xFC, 80),
        (0x01, 0xFC, 80),
        (0x01, 0x01, 5),
        (0x01, 0xEE, 34),
    ] {
        let (mut shop, mut mem) = opened_cobra(marker);
        mem[shop.flag_addr(CARGO_BAY_ITEM)] = flag;
        shop.refresh(&mem);
        assert_eq!(shop.cargo_cap, cap, "marker {marker:#x}, flag {flag:#x}");
    }
}

/// Миссионная метка отсека `0x59` (`sub_6FFB`) превращается в настоящий
/// отсек: минеральная жизнь снимается, счётчик становится `FE` (два отсека),
/// потому что покупка добавляет ещё один к уже отмеченному.
#[test]
fn cobra_mk4_mission_bay_marker_becomes_real_bay() {
    let (mut shop, mut mem) = opened_cobra(0x01);
    let p = shop.pilot();
    let bay = shop.flag_addr(CARGO_BAY_ITEM);
    mem[bay] = 0x59;
    mem[p + OFF_MINERAL] = 1;
    mem[p + OFF_FREE_CARGO] = 20;
    shop.refresh(&mem);
    assert_eq!(shop.units(&mem, CARGO_BAY_ITEM), 1);
    assert!(!shop.fitted[CARGO_BAY_ITEM as usize]);

    shop.buy_number(&mut mem, CARGO_BAY_ITEM);
    assert_eq!(mem[bay], 0xFE);
    assert_eq!(mem[p + OFF_MINERAL], 0);
    assert_eq!(shop.free_cargo, 35);
    assert_eq!(shop.cargo_cap, 50);
}

/// Отладочный дамп экрана в `tmp/equip.ppm` по данным образа Кладова:
/// `cargo test --release dump_equip -- --ignored`, затем, например,
/// `python3 -c '...'` или любой просмотрщик PPM.
#[test]
#[ignore]
fn dump_equip_to_tmp() {
    let base = env!("CARGO_MANIFEST_DIR");
    let rom = std::fs::read(format!("{base}/zx_bin/48.rom")).expect("zx_bin/48.rom");
    let mut machine = crate::machine::Spectrum::new(Some(&rom));
    crate::boot::load_kladov_image(&mut machine);
    let mem = &machine.mem;
    let mut shop = Shop::new();
    shop.open(mem, KLADOV_SHOP);
    let font = crate::font::ZX_FONT;
    let mut f = Frame::new(1280, 720);
    shop.draw(&mut f, font, mem);
    let mut out = Vec::with_capacity(f.width * f.height * 3 + 32);
    out.extend_from_slice(format!("P6\n{} {}\n255\n", f.width, f.height).as_bytes());
    for &p in f.pixels() {
        out.push((p >> 16) as u8);
        out.push((p >> 8) as u8);
        out.push(p as u8);
    }
    std::fs::write("tmp/equip.ppm", out).expect("write tmp/equip.ppm");
}
