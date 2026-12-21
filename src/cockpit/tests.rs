
use super::indicators::missile_icon_rect;
use super::labels::{SPEED_ICON, indicator_label};
use super::layout::{DANGER_ATTR, DANGER_SCREEN_ATTR};
use super::values::CompassGlyph;
use super::*;

/// Шрифт-заглушка: все знаки — сплошной прямоугольник.
fn font() -> Vec<u8> {
    vec![0xFFu8; 0x300]
}

/// Записать координаты объекта (X, Y, Z) в формате знак-величина.
fn put_crd(mem: &mut [u8], at: u16, x: i32, y: i32, z: i32) {
    let put = |mem: &mut [u8], at: u16, v: i32| {
        let sign = if v < 0 { 0x80 } else { 0 };
        let mag = v.unsigned_abs();
        mem[at as usize] = mag as u8;
        mem[at as usize + 1] = (mag >> 8) as u8;
        mem[at as usize + 2] = ((mag >> 16) as u8 & 0x7F) | sign;
    };
    put(mem, at, x);
    put(mem, at + 3, y);
    put(mem, at + 6, z);
}

/// Значения для тестов: пустые шкалы и полный запас ракет.
fn values(missiles: u8) -> CockpitValues {
    CockpitValues {
        left: [
            Indicator::Gauge(0),
            Indicator::Gauge(0),
            Indicator::Gauge(0),
            Indicator::Gauge(0),
            Indicator::Gauge(0),
            Indicator::Gauge(0),
            Indicator::Missiles(missiles),
        ],
        right: [Indicator::Gauge(0); PANEL_ROWS as usize],
        danger: Danger::Off,
        compass: Compass::centered(),
        compass_planet: CompassCircle::hidden(),
        compass_station: CompassCircle::hidden(),
        compass_sun: CompassCircle::hidden(),
        in_free_space: false,
        compass_free_ns: CompassCircle::hidden(),
        compass_free_we: CompassCircle::hidden(),
        compass_blink_phase: true,
        radar: RadarContacts::empty(),
        missile_mode: MissileMode::Idle,
        station_near: false,
        ecm_on: false,
        compass_map_x: 0,
        compass_map_y: 0,
        blink: true,
    }
}

fn draw(w: usize, h: usize) -> (Frame, CockpitGeom) {
    let mut f = Frame::new(w, h);
    let font = font();
    Cockpit::new().draw(
        &mut f,
        &font,
        CockpitStyle::NORMAL,
        &values(MISSILE_SLOTS as u8),
    );
    (f, panel_geometry(w as u32, h as u32))
}

/// Кокпит рисует главную рамку и рамку нижней части.
#[test]
fn cockpit_draws_main_and_panel_frames() {
    let (f, g) = draw(1280, 960);
    let main = g.main_frame();
    let panel = g.panel_frame();
    let px = |x: i32, y: i32| f.pixels()[y as usize * 1280 + x as usize];

    assert_eq!(
        px(main.x, main.y),
        FRAME_COLOR,
        "главная рамка не нарисована"
    );
    assert_eq!(
        px(main.x + main.w / 2, main.bottom()),
        FRAME_COLOR,
        "нижняя линия главной рамки не нарисована"
    );
    assert_eq!(
        px(panel.x, panel.y),
        FRAME_COLOR,
        "рамка нижней части не нарисована"
    );
    assert_eq!(
        px(panel.right(), panel.bottom()),
        FRAME_COLOR,
        "правый нижний угол нижней рамки не нарисован"
    );
}

/// Все отступы одинаковые: от краёв окна и между рамками.
#[test]
fn all_margins_are_equal() {
    let g = panel_geometry(1280, 960);
    let main = g.main_frame();
    let panel = g.panel_frame();
    // Отступ от краёв окна у обеих рамок.
    assert_eq!(main.x, g.margin, "главная рамка не на общем отступе слева");
    assert_eq!(main.y, g.margin, "главная рамка не на общем отступе сверху");
    assert_eq!(panel.x, g.margin, "нижняя рамка не на общем отступе слева");
    assert_eq!(
        g.width - 1 - panel.right(),
        g.margin,
        "нижняя рамка не на общем отступе справа"
    );
    assert_eq!(
        g.height - 1 - panel.bottom(),
        g.margin,
        "нижняя рамка не на общем отступе снизу"
    );
    // Зазор между главной рамкой и нижней — тот же отступ.
    let gap_rows = panel.y - main.bottom() - 1;
    assert_eq!(gap_rows, g.margin, "зазор между рамками не равен отступу");
    // И этот зазор действительно чёрный, а не общая линия.
    let (f, _) = draw(1280, 960);
    let mid_x = g.width / 2;
    for y in main.bottom() + 1..panel.y {
        assert_eq!(
            f.pixels()[y as usize * g.width as usize + mid_x as usize],
            BACKGROUND,
            "зазор между рамками не чёрный в строке {y}"
        );
    }
}

/// В панели по семь строк слева и справа: длинные клетки залиты, между
/// строками — белые разделители, у нижней строки разделитель — сама рамка.
#[test]
fn panel_has_seven_indicator_rows_on_both_sides() {
    let (f, g) = draw(1280, 960);
    let px = |x: i32, y: i32| f.pixels()[y as usize * 1280 + x as usize];
    for right in [false, true] {
        for row in 0..PANEL_ROWS {
            let bar = g.bar_cell(row, right);
            assert!(!bar.is_empty(), "пустая клетка {row} (right={right})");
            // Нижняя левая клетка разделена: центр полосы попадает в
            // чёрную клетку режима, поэтому проверяем позицию ракеты.
            let (px_x, px_y) = if !right && row == MISSILE_ROW {
                let slot = g.missile_cell(row, right);
                (slot.x + slot.w / 2, slot.y + slot.h / 2)
            } else {
                (bar.x + bar.w / 2, bar.y + bar.h / 2)
            };
            assert_eq!(
                px(px_x, px_y),
                BAR_RED,
                "клетка {row} (right={right}) не залита"
            );
            // Между строками — белая линия шириной с рамку.
            if row + 1 < PANEL_ROWS {
                let sep = g.row_separator(row);
                assert_eq!(
                    px(bar.x + bar.w / 2, sep.y + LINE / 2),
                    FRAME_COLOR,
                    "нет линии под строкой {row} (right={right})"
                );
            }
        }
    }
    // Нижняя строка опирается на нижнюю линию рамки панели.
    let inner = g.panel_inner();
    let last = g.side_row(PANEL_ROWS - 1);
    assert_eq!(
        last.y + last.h,
        inner.y + inner.h,
        "нижняя строка не доходит до рамки панели"
    );
}

/// Все семь строк боковых колонок одинаковой высоты, включая нижнюю.
#[test]
fn side_rows_have_equal_height() {
    let g = panel_geometry(1280, 960);
    let heights: Vec<i32> = (0..PANEL_ROWS).map(|r| g.side_row(r).h).collect();
    let min = *heights.iter().min().unwrap();
    let max = *heights.iter().max().unwrap();
    assert!(max - min <= 1, "строки разной высоты: {heights:?}");
    let inner = g.panel_inner();
    assert_eq!(g.side_row(0).y, inner.y, "первая строка не сверху панели");
    let last = g.side_row(PANEL_ROWS - 1);
    assert_eq!(
        last.y + last.h,
        inner.y + inner.h,
        "нижняя строка не доходит до рамки панели"
    );
    // Разделители стоят ровно между строками.
    for row in 0..PANEL_ROWS - 1 {
        let sep = g.row_separator(row);
        let next = g.side_row(row + 1);
        assert_eq!(sep.y, g.side_row(row).y + g.side_row(row).h);
        assert_eq!(sep.y + sep.h, next.y, "разрыв перед строкой {}", row + 1);
    }
}

/// Таблица с рамками: вертикальные разделители между всеми клетками,
/// горизонтальные — только в боковых колонках, центр — одна большая клетка.
#[test]
fn panel_is_a_table_with_borders() {
    let (f, g) = draw(1280, 960);
    let px = |x: i32, y: i32| f.pixels()[y as usize * 1280 + x as usize];
    let inner = g.panel_inner();
    let center = g.center_cell();
    assert!(!center.is_empty(), "центральная клетка пуста");
    assert_eq!(center.y, inner.y, "центр не начинается сверху панели");
    assert_eq!(
        center.y + center.h,
        inner.y + inner.h,
        "центр не занимает всю высоту панели"
    );
    // Вертикальные линии отделяют подпись, полосу и центр.
    for x in g.column_separators() {
        assert_eq!(
            px(x + LINE / 2, center.y + center.h / 2),
            FRAME_COLOR,
            "нет вертикального разделителя в x={x}"
        );
    }
    // В центре горизонтальных линий нет: радар рисует только свою клетку.
    let sample_x = (center.x + g.oval_radar_cell().x) / 2;
    for row in 0..PANEL_ROWS - 1 {
        let sep = g.row_separator(row);
        assert_eq!(
            px(sample_x, sep.y + LINE / 2),
            BACKGROUND,
            "горизонтальная линия пересекает центр (строка {row})"
        );
    }
}

/// Ширина и высота клеток задаются долями панели и легко меняются.
#[test]
fn indicator_size_follows_panel_fractions() {
    let g = panel_geometry(1280, 960);
    let inner = g.panel_inner();
    let bar = g.bar_cell(0, false);
    let label = g.label_cell(0, false);
    assert_eq!(bar.w, inner.w * BAR_WIDTH_FRAC / 100);
    assert_eq!(label.w, g.side_row(0).h * LABEL_WIDTH_PER_ROW_PCT / 100);
    assert!(bar.h > 0 && bar.h == g.side_row(0).h);
    // Клетки разделены вертикальной линией.
    assert_eq!(bar.x, label.x + label.w + LINE);
    // Справа — зеркально: подпись правее полосы.
    let rbar = g.bar_cell(0, true);
    let rlabel = g.label_cell(0, true);
    assert_eq!(rlabel.x, rbar.x + rbar.w + LINE);
    assert_eq!(rlabel.x + rlabel.w, inner.x + inner.w);
}

/// Нижняя левая клетка: четыре позиции ракет фиксированной ширины,
/// разделитель и клетка режима справа.
#[test]
fn missile_cell_has_four_fixed_slots_and_mode_cell() {
    let g = panel_geometry(1280, 960);
    let bar = g.bar_cell(MISSILE_ROW, false);
    let cell = g.missile_cell(MISSILE_ROW, false);
    let slot = g.missile_slot_width();
    assert_eq!(
        slot,
        g.side_row(MISSILE_ROW).h + LINE,
        "неверный шаг позиции ракеты"
    );
    assert_eq!(cell.w, slot * MISSILE_SLOTS, "не четыре позиции");
    assert_eq!(cell.x, bar.x);
    assert_eq!(cell.y, bar.y);
    assert_eq!(cell.h, bar.h);
    let mode = g.mode_cell(MISSILE_ROW, false);
    assert_eq!(
        mode.x,
        cell.x + cell.w + LINE,
        "клетка режима не сразу за ракетами"
    );
    assert_eq!(
        mode.x + mode.w,
        bar.x + bar.w,
        "клетка режима не доходит до края полосы"
    );
    assert!(mode.w > 0, "клетка режима пуста");
}

/// Ракеты — белые прямоугольники на красном фоне: максимум четыре,
/// слева направо. При уменьшении запаса правые пропадают, а фон остаётся.
#[test]
fn missiles_are_white_rectangles_on_red_background() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let cell = g.missile_cell(MISSILE_ROW, false);
    let pitch = g.missile_slot_width();
    let mode = g.mode_cell(MISSILE_ROW, false);
    for count in 0..=MISSILE_SLOTS as u8 + 1 {
        let mut f = Frame::new(1280, 960);
        Cockpit::new().draw(&mut f, &font, CockpitStyle::NORMAL, &values(count));
        let px = |x: i32, y: i32| f.pixels()[y as usize * 1280 + x as usize];
        let filled = (count as i32).min(MISSILE_SLOTS);
        let mid_y = cell.y + cell.h / 2;
        // Фон ракетной части красный, включая пустые позиции.
        assert_eq!(px(cell.x, mid_y), BAR_RED, "нет фона слева от ракет");
        assert_eq!(
            px(cell.x + cell.w - 1, mid_y),
            BAR_RED,
            "нет фона справа от ракет"
        );
        for i in 0..MISSILE_SLOTS {
            let icon = missile_icon_rect(cell, pitch, i);
            let whites = (icon.x..icon.x + icon.w)
                .flat_map(|x| (icon.y..icon.y + icon.h).map(move |y| (x, y)))
                .filter(|&(x, y)| px(x, y) == FRAME_COLOR)
                .count();
            if i < filled {
                assert!(icon.w > icon.h, "ракета не шире своей высоты");
                assert_eq!(
                    icon.h,
                    cell.h - 2 * LINE,
                    "высота ракеты не как у индикатора"
                );
                assert!(whites > 0, "ракета {i} не нарисована");
                assert_eq!(
                    px(icon.x, icon.y),
                    FRAME_COLOR,
                    "у ракеты {i} нет белой рамки"
                );
                assert_eq!(
                    px(icon.x + icon.w / 2, icon.y + icon.h / 2),
                    BAR_RED,
                    "середина ракеты {i} не красная"
                );
            } else {
                assert_eq!(whites, 0, "лишняя ракета {i} при запасе {count}");
            }
        }
        // Между ракетами и режимом — белый разделитель.
        assert_eq!(
            px(cell.x + cell.w + LINE / 2, mid_y),
            FRAME_COLOR,
            "нет разделителя перед клеткой режима"
        );
        // Клетка режима чёрная по всей площади.
        for y in mode.y..mode.y + mode.h {
            for x in mode.x..mode.x + mode.w {
                assert_eq!(
                    px(x, y),
                    BACKGROUND,
                    "клетка режима не чёрная ({x},{y}), ракет {count}"
                );
            }
        }
    }
}

/// Клетка справа от ракет заливается цветом состояния наведения: чёрная
/// вне поиска, зелёная после `T`, красная при захвате цели.
#[test]
fn missile_mode_cell_shows_targeting_colors() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let mode = g.mode_cell(MISSILE_ROW, false);
    for (state, color) in [
        (MissileMode::Idle, BACKGROUND),
        (MissileMode::Targeting, MISSILE_TARGET_GREEN),
        (MissileMode::Locked, MISSILE_LOCK_RED),
    ] {
        let mut values = values(MISSILE_SLOTS as u8);
        values.missile_mode = state;
        let mut f = Frame::new(1280, 960);
        Cockpit::new().draw(&mut f, &font, CockpitStyle::NORMAL, &values);
        let px = |x: i32, y: i32| f.pixels()[y as usize * 1280 + x as usize];
        for y in mode.y..mode.y + mode.h {
            for x in mode.x..mode.x + mode.w {
                assert_eq!(px(x, y), color, "клетка {state:?} не залита ({x},{y})");
            }
        }
    }
}

/// Шкала заполняется слева направо: пустая — весь фон полосы, полная —
/// вся ширина клетки.
#[test]
fn gauge_fills_bar_from_left() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let cell = g.bar_cell(0, false);
    let y = cell.y + cell.h / 2;
    let sample = |f: &Frame, x: i32| f.pixels()[y as usize * 1280 + x as usize];

    let mut v = values(MISSILE_SLOTS as u8);
    let mut f = Frame::new(1280, 960);
    Cockpit::new().draw(&mut f, &font, CockpitStyle::NORMAL, &v);
    assert_eq!(sample(&f, cell.x + cell.w / 2), BAR_RED, "0% не пустая");

    v.left[0] = Indicator::Gauge(GAUGE_MAX / 2);
    f = Frame::new(1280, 960);
    Cockpit::new().draw(&mut f, &font, CockpitStyle::NORMAL, &v);
    assert_eq!(
        sample(&f, cell.x + cell.w / 4),
        FRAME_COLOR,
        "нет заливки 50%"
    );
    assert_eq!(
        sample(&f, cell.x + cell.w * 3 / 4),
        BAR_RED,
        "заливка 50% ушла дальше середины"
    );

    v.left[0] = Indicator::Gauge(GAUGE_MAX);
    f = Frame::new(1280, 960);
    Cockpit::new().draw(&mut f, &font, CockpitStyle::NORMAL, &v);
    assert_eq!(
        sample(&f, cell.x + cell.w - 1),
        FRAME_COLOR,
        "100% не заполняет клетку"
    );
}

/// Значения не касаются верхней и нижней границы клетки: сверху и снизу
/// остаётся цветной отступ толщиной [`LINE`], как у рамки.
#[test]
fn indicators_keep_gap_from_cell_borders() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let mut v = values(MISSILE_SLOTS as u8);
    v.left[0] = Indicator::Gauge(GAUGE_MAX);
    v.right[1] = Indicator::Deflection(0);
    let mut f = Frame::new(1280, 960);
    Cockpit::new().draw(&mut f, &font, CockpitStyle::NORMAL, &v);
    let px = |x: i32, y: i32| f.pixels()[y as usize * 1280 + x as usize];

    let gauge = g.bar_cell(0, false);
    assert!(gauge.h > 2 * LINE, "клетка слишком низкая для отступа");
    let gx = gauge.x + gauge.w / 2;
    for d in 0..LINE {
        assert_eq!(px(gx, gauge.y + d), BAR_RED, "нет отступа сверху шкалы");
        assert_eq!(
            px(gx, gauge.y + gauge.h - 1 - d),
            BAR_RED,
            "нет отступа снизу шкалы"
        );
    }
    assert_eq!(
        px(gx, gauge.y + LINE),
        FRAME_COLOR,
        "заливка не начинается после отступа"
    );

    let mark = g.bar_cell(1, true);
    let mx = mark.x + mark.w / 2;
    for d in 0..LINE {
        assert_eq!(px(mx, mark.y + d), BAR_RED, "нет отступа сверху маркера");
        assert_eq!(
            px(mx, mark.y + mark.h - 1 - d),
            BAR_RED,
            "нет отступа снизу маркера"
        );
    }
    assert_eq!(
        px(mx, mark.y + LINE),
        FRAME_COLOR,
        "маркер не начинается после отступа"
    );
    assert_eq!(
        px(mx, mark.y + mark.h - 1 - LINE),
        FRAME_COLOR,
        "маркер не заканчивается до отступа"
    );
}

/// Индикатор влево/вправо ставит маркер по центру или сдвигает его.
#[test]
fn deflection_marker_moves_left_and_right() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let cell = g.bar_cell(1, true);
    let y = cell.y + cell.h / 2;
    let marker_center = |f: &Frame| {
        let xs: Vec<i32> = (cell.x..cell.x + cell.w)
            .filter(|&x| f.pixels()[y as usize * 1280 + x as usize] == FRAME_COLOR)
            .collect();
        assert!(!xs.is_empty(), "маркер не нарисован");
        (xs[0] + xs[xs.len() - 1]) / 2
    };
    let draw = |value: i8| {
        let mut v = values(MISSILE_SLOTS as u8);
        v.right[1] = Indicator::Deflection(value);
        let mut f = Frame::new(1280, 960);
        Cockpit::new().draw(&mut f, &font, CockpitStyle::NORMAL, &v);
        f
    };
    let center = cell.x + cell.w / 2;
    let neutral = draw(0);
    assert!(
        (marker_center(&neutral) - center).abs() <= 1,
        "нейтральное положение не по центру"
    );
    assert!(
        marker_center(&draw(-DEFLECTION_MAX)) < center,
        "маркер не ушёл влево"
    );
    assert!(
        marker_center(&draw(DEFLECTION_MAX)) > center,
        "маркер не ушёл вправо"
    );
}

/// Раскладка читает все значения из памяти и ограничивает их диапазоны.
#[test]
fn layout_reads_all_indicators_from_memory() {
    let l = KLADOV_COCKPIT;
    let mut mem = vec![0u8; 0x10000];
    mem[l.shield_front as usize] = 10;
    mem[l.shield_rear as usize] = 20;
    mem[l.fuel as usize] = 30;
    mem[l.temperature as usize] = 40;
    mem[l.laser_temp as usize] = 50;
    mem[l.altitude as usize] = 0xFF; // больше максимума — обрезается
    mem[l.speed as usize] = 65;
    mem[l.rotate_lr as usize] = 0x15;
    mem[l.rotate_du as usize] = 0x10;
    mem[l.shield_unit1 as usize] = 0xA0;
    mem[l.shield_unit1 as usize + 2] = 0x80;
    mem[l.shield_unit1 as usize + 4] = 0x40;
    mem[l.shield_unit1 as usize + 6] = 0;
    mem[l.missiles as usize] = 9; // больше четырёх — обрезается
    mem[l.missile_state as usize] = 2; // цель в перекрестии
    let v = l.read(&mem);
    assert_eq!(
        v.left,
        [
            Indicator::Gauge(10),
            Indicator::Gauge(20),
            Indicator::Gauge(30),
            Indicator::Gauge(40),
            Indicator::Gauge(50),
            Indicator::Gauge(GAUGE_MAX),
            Indicator::Missiles(MISSILE_SLOTS as u8),
        ]
    );
    assert_eq!(
        v.right,
        [
            Indicator::Gauge(65),
            Indicator::Deflection(0),
            Indicator::Deflection(-5),
            Indicator::Gauge(0xA0),
            Indicator::Gauge(0x80),
            Indicator::Gauge(0x40),
            Indicator::Gauge(0),
        ]
    );
    assert_eq!(v.missile_mode, MissileMode::Locked);
}

/// `Missile1` превращается в состояние наведения: `1` — поиск после `T`,
/// `2` — цель в перекрестии. Посторонние значения трактуются как выключенное
/// наведение, как и в оригинале, где они не встречаются.
#[test]
fn layout_reads_missile_targeting_state() {
    let l = KLADOV_COCKPIT;
    let mut mem = vec![0u8; 0x10000];
    for (value, expected) in [
        (0, MissileMode::Idle),
        (1, MissileMode::Targeting),
        (2, MissileMode::Locked),
        (3, MissileMode::Idle),
    ] {
        mem[l.missile_state as usize] = value;
        assert_eq!(l.read(&mem).missile_mode, expected, "Missile1 = {value}");
    }
}

/// Верхние кружки стоят в центральной клетке: опасность слева, компас
/// справа, оба прижаты к верхнему краю.
#[test]
fn danger_and_compass_are_in_top_corners_of_center() {
    let g = panel_geometry(1280, 960);
    let center = g.center_cell();
    let danger = g.danger_cell();
    let compass = g.compass_cell();
    for (name, cell) in [("опасность", danger), ("компас", compass)] {
        assert!(!cell.is_empty(), "{name}: пустая клетка");
        assert_eq!(cell.w, cell.h, "{name}: клетка не квадратная");
        assert!(cell.x >= center.x, "{name}: левее центра");
        assert!(
            cell.x + cell.w <= center.x + center.w,
            "{name}: правее центра"
        );
        assert!(cell.y >= center.y, "{name}: выше центра");
    }
    assert!(
        danger.x + danger.w < compass.x,
        "кружки перекрываются или стоят не по краям"
    );
}

/// Индикатор опасности — залитый круг цвета `IndDanger`; мигающий
/// красный пропадает в выключенной фазе.
#[test]
fn danger_indicator_uses_original_colors() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let cell = g.danger_cell();
    let sample = |f: &Frame| {
        f.pixels()[(cell.y + cell.h / 2) as usize * 1280 + (cell.x + cell.w / 2) as usize]
    };
    let draw = |danger: Danger, blink: bool| {
        let mut v = values(MISSILE_SLOTS as u8);
        v.danger = danger;
        v.blink = blink;
        let mut f = Frame::new(1280, 960);
        Cockpit::new().draw(&mut f, &font, CockpitStyle::NORMAL, &v);
        f
    };
    assert_eq!(sample(&draw(Danger::Off, true)), BACKGROUND);
    assert_eq!(sample(&draw(Danger::Green, true)), DANGER_GREEN);
    assert_eq!(sample(&draw(Danger::Yellow, true)), DANGER_YELLOW);
    assert_eq!(sample(&draw(Danger::Red, true)), DANGER_COLOR);
    assert_eq!(sample(&draw(Danger::BlinkingRed, true)), DANGER_COLOR);
    assert_eq!(
        sample(&draw(Danger::BlinkingRed, false)),
        BACKGROUND,
        "мигающий красный не погас"
    );
}

/// Полукруг опасности на вспомогательных экранах: нижняя половина кружка с
/// центром на верхней линии рамки, цвет и размер — как у индикатора на радаре.
#[test]
fn danger_half_circle_sits_on_screen_frame() {
    let (w, h) = (1024u32, 768u32);
    let g = panel_geometry(w, h);
    let r = super::danger::radius(g.danger_cell());
    let right = g.margin + (w as i32 - 2 * g.margin) - LINE;
    let cx = right - (r * 23 / 7);
    let mem = |attr: u8| {
        let mut m = vec![0u8; 0x10000];
        m[DANGER_ATTR as usize] = attr;
        m[0x7104] = 1; // не пристыкован
        m
    };
    let render = |attr: u8| {
        let mut f = Frame::new(w as usize, h as usize);
        draw_danger_half(&mut f, &mem(attr), g.margin, LINE);
        f
    };
    let f = render(0x04);
    let px = |x: i32, y: i32| f.pixels()[y as usize * w as usize + x as usize];
    assert_eq!(px(cx, g.margin), DANGER_GREEN, "полукруг не на рамке");
    // Всё выше рамки отсечено.
    for y in 0..g.margin {
        for x in 0..w as i32 {
            assert_eq!(px(x, y), 0, "полукруг вышел за рамку");
        }
    }
    // Нижняя точка уже верхней, ниже полукруга ничего нет.
    assert_eq!(px(cx, g.margin + r), DANGER_GREEN);
    assert_ne!(px(cx - r, g.margin + r), DANGER_GREEN);
    assert_ne!(px(cx, g.margin + r + 1), DANGER_GREEN);
    // Цвет следует индикатору опасности, погашенный не рисуется.
    assert!(render(0x06).pixels().contains(&DANGER_YELLOW));
    assert!(render(0x02).pixels().contains(&DANGER_COLOR));
    assert!(!render(0x00).pixels().contains(&DANGER_GREEN));

    // На вспомогательных экранах (`WhatOnScreen >= 4`) цвет кружка лежит по
    // адресу `0x583C`, а `0x5A28` занят атрибутами текста самого экрана.
    let screen_mem = |attr: u8| {
        let mut m = vec![0u8; 0x10000];
        m[crate::flight::Z80_WHAT_ON_SCREEN] = crate::flight::Z80_SCREEN_PILOT_INFO;
        m[DANGER_SCREEN_ATTR as usize] = attr;
        m[DANGER_ATTR as usize] = 0x07; // белый текст экрана капитана
        m[0x7104] = 1; // не пристыкован
        m
    };
    let screen_render = |attr: u8| {
        let mut f = Frame::new(w as usize, h as usize);
        draw_danger_half(&mut f, &screen_mem(attr), g.margin, LINE);
        f
    };
    assert!(
        screen_render(0x04).pixels().contains(&DANGER_GREEN),
        "цвет кружка не прочитан с экрана"
    );
    // На карте (`WhatOnScreen < 9`) к цвету добавлен бит бумаги: 0x14.
    assert!(screen_render(0x14).pixels().contains(&DANGER_GREEN));
    assert!(
        !screen_render(0x07).pixels().contains(&DANGER_GREEN),
        "атрибут текста принят за кружок опасности"
    );
}

/// Компас: кольцо и указатель, который смещается по координатам цели.
#[test]
fn compass_ring_and_pointer_follow_target() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let cell = g.compass_cell();
    let unit = (cell.w.min(cell.h) / 20).max(1);
    let cx = cell.x + cell.w / 2;
    let cy = cell.y + cell.h / 2;
    let radius = (cell.w.min(cell.h) / 2 - 1).max(1);
    let draw = |compass: Compass| {
        let mut v = values(MISSILE_SLOTS as u8);
        v.compass = compass;
        let mut f = Frame::new(1280, 960);
        Cockpit::new().draw(&mut f, &font, CockpitStyle::NORMAL, &v);
        f
    };
    let px = |f: &Frame, x: i32, y: i32| f.pixels()[y as usize * 1280 + x as usize];

    // Кольцо нарисовано по краям кружка.
    let ring = draw(Compass::centered());
    assert_eq!(px(&ring, cx + radius, cy), FRAME_COLOR, "нет кольца");
    assert_eq!(px(&ring, cx - radius, cy), FRAME_COLOR, "нет кольца");

    // Скрытый указатель: остаётся только кольцо, как на заставке ZX.
    let hidden = draw(Compass::hidden());
    assert_eq!(px(&hidden, cx + radius, cy), FRAME_COLOR, "нет кольца");
    assert_eq!(px(&hidden, cx, cy), BACKGROUND, "указатель не скрыт");

    // Заполненный указатель: в центре зелёный круг планеты.
    let filled = draw(Compass::centered());
    assert_eq!(
        px(&filled, cx, cy),
        COMPASS_PLANET,
        "заполненный указатель не нарисован"
    );
    // Полый указатель: в центре дырка.
    let empty = draw(Compass {
        x: 0,
        y: 0,
        glyph: CompassGlyph::Empty,
        visible: true,
    });
    assert_eq!(
        px(&empty, cx, cy),
        BACKGROUND,
        "полый указатель не имеет дырки"
    );

    // Смещение вправо/влево и вверх.
    let right = draw(Compass {
        x: 4,
        y: 0,
        glyph: CompassGlyph::Filled,
        visible: true,
    });
    assert_eq!(px(&right, cx + 4 * unit, cy), COMPASS_PLANET);
    assert_eq!(
        px(&right, cx - 4 * unit, cy),
        BACKGROUND,
        "указатель не ушёл вправо"
    );
    let left = draw(Compass {
        x: -4,
        y: 0,
        glyph: CompassGlyph::Filled,
        visible: true,
    });
    assert_eq!(px(&left, cx - 4 * unit, cy), COMPASS_PLANET);
    let up = draw(Compass {
        x: 0,
        y: 4,
        glyph: CompassGlyph::Filled,
        visible: true,
    });
    assert_eq!(
        px(&up, cx, cy - 4 * unit),
        COMPASS_PLANET,
        "положительный y должен уводить указатель вверх"
    );
    assert_eq!(px(&up, cx, cy + 4 * unit), BACKGROUND);
}

/// Оригинальные стилизованные буквы направлений (4x8), как в старом компасе.
const GLYPH_N: [u8; 4] = [0x09, 0x1A, 0x2C, 0x48];
const GLYPH_S: [u8; 4] = [0x0E, 0x10, 0x08, 0x70];
const GLYPH_W: [u8; 4] = [0x41, 0x82, 0xB4, 0x58];
const GLYPH_E: [u8; 4] = [0x0E, 0x1C, 0x20, 0x1C];

/// Проверить растр буквы в заданной позиции компаса.
fn assert_compass_glyph_at(
    f: &Frame,
    cx: i32,
    cy: i32,
    unit: i32,
    px: i8,
    py: i8,
    color: u32,
    glyph: &[u8; 4],
) {
    let x0 = cx + px as i32 * unit - 4 * unit;
    let y0 = cy - py as i32 * unit - 2 * unit;
    for (row, bits) in glyph.iter().enumerate() {
        for col in 0..8 {
            let expected = if bits & (0x80 >> col) != 0 {
                color
            } else {
                BACKGROUND
            };
            let actual = f.pixels()[(y0 + row as i32 * unit) as usize * 1280
                + (x0 + col as i32 * unit) as usize];
            assert_eq!(actual, expected, "glyph pixel row={row}, col={col}");
        }
    }
}

/// В межпланетном пространстве компас показывает растры `N/S/W/E` по логике
/// планета/солнце: два направления, впереди/позади, но вместо кругов буквы.
/// Источник позиции — старый указатель компаса (`compass.x/y`), поэтому знаки
/// двигаются по кольцу при вращении. В каждый момент видны оба знака: N/S и W/E.
/// In free space the compass shows N/S and W/E target-system markers at once.
/// They come from the original phantom compass objects (`fsSunCrd*`/`fsPlCrd*`)
/// projected like planet/sun compass dots, so they move around the compass.
#[test]
fn compass_in_free_space_draws_direction_letters() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let cell = g.compass_cell();
    let unit = (cell.w.min(cell.h) / 20).max(1);
    let cx = cell.x + cell.w / 2;
    let cy = cell.y + cell.h / 2;
    let draw = |ns_x: i8, ns_y: i8, ns_behind: bool, we_x: i8, we_y: i8, we_behind: bool| {
        let mut v = values(MISSILE_SLOTS as u8);
        v.in_free_space = true;
        v.compass_free_ns = CompassCircle { x: ns_x, y: ns_y, behind: ns_behind, visible: true };
        v.compass_free_we = CompassCircle { x: we_x, y: we_y, behind: we_behind, visible: true };
        v.compass_blink_phase = true;
        let mut f = Frame::new(1280, 960);
        Cockpit::new().draw(&mut f, &font, CockpitStyle::NORMAL, &v);
        f
    };

    let ne = draw(0, 6, false, 5, 0, false);
    assert_compass_glyph_at(&ne, cx, cy, unit, 0, 6, super::compass::COMPASS_NORTH, &GLYPH_N);
    assert_compass_glyph_at(&ne, cx, cy, unit, 5, 0, super::compass::COMPASS_WEST, &GLYPH_W);

    let sw = draw(0, -5, true, -6, 0, true);
    assert_compass_glyph_at(&sw, cx, cy, unit, 0, -5, super::compass::COMPASS_SOUTH, &GLYPH_S);
    assert_compass_glyph_at(&sw, cx, cy, unit, -6, 0, super::compass::COMPASS_EAST, &GLYPH_E);

    for f in [&ne, &sw] {
        assert!(!f.pixels().contains(&COMPASS_PLANET));
        assert!(!f.pixels().contains(&COMPASS_STATION));
    }
}
#[test]
fn compass_free_space_blinks_only_on_diagonal_overlap() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let cell = g.compass_cell();
    let unit = (cell.w.min(cell.h) / 20).max(1);
    let cx = cell.x + cell.w / 2;
    let cy = cell.y + cell.h / 2;
    let draw = |ns: CompassCircle, we: CompassCircle, phase: bool| {
        let mut v = values(MISSILE_SLOTS as u8);
        v.in_free_space = true;
        v.compass_free_ns = ns;
        v.compass_free_we = we;
        v.compass_blink_phase = phase;
        let mut f = Frame::new(1280, 960);
        Cockpit::new().draw(&mut f, &font, CockpitStyle::NORMAL, &v);
        f
    };

    let both = draw(
        CompassCircle { x: 0, y: 6, behind: false, visible: true },
        CompassCircle { x: 6, y: 0, behind: false, visible: true },
        true,
    );
    assert_compass_glyph_at(&both, cx, cy, unit, 0, 6, super::compass::COMPASS_NORTH, &GLYPH_N);
    assert_compass_glyph_at(&both, cx, cy, unit, 6, 0, super::compass::COMPASS_WEST, &GLYPH_W);

    // Real overlap: show one marker per phase (no mixed overlap colors).
    let phase_on = draw(
        CompassCircle { x: 3, y: 3, behind: false, visible: true },
        CompassCircle { x: 3, y: 3, behind: false, visible: true },
        true,
    );
    let phase_off = draw(
        CompassCircle { x: 3, y: 3, behind: false, visible: true },
        CompassCircle { x: 3, y: 3, behind: false, visible: true },
        false,
    );
    let x0 = cx + 3 * unit - 4 * unit;
    let y0 = cy - 3 * unit - 2 * unit;
    let idx = (y0 as usize) * 1280 + (x0 + 7 * unit) as usize;
    assert_eq!(phase_on.pixels()[idx], super::compass::COMPASS_NORTH);
    assert_eq!(phase_off.pixels()[idx], super::compass::COMPASS_WEST);
    assert!(phase_on.pixels().contains(&super::compass::COMPASS_NORTH));
    assert!(!phase_on.pixels().contains(&super::compass::COMPASS_WEST));
    assert!(phase_off.pixels().contains(&super::compass::COMPASS_WEST));
    assert!(!phase_off.pixels().contains(&super::compass::COMPASS_NORTH));
}
/// ����?��?�ؐ�'�<�?����' �Ő�>�? �?���?: �'���� �?���'��?�?�<�� �?��? �?�?�?�����?����' �? �?��?���?�?�? Z80.
#[test]
fn compass_reads_pointer_from_memory() {
    let l = KLADOV_COCKPIT;
    let mut mem = vec![0u8; 0x10000];
    mem[crate::flight::Z80_WHAT_ON_SCREEN as usize] = 0;

    // Смещения хранятся в знак-величине.
    mem[l.compass_x as usize] = 0x86; // -6
    mem[l.compass_y as usize] = 4;
    mem[l.compass_type as usize] = 1; // полый указатель (цель позади)
    let v = l.read(&mem);
    assert_eq!(v.compass.x, -6);
    assert_eq!(v.compass.y, 4);
    assert_eq!(v.compass.glyph, CompassGlyph::Empty);

    mem[l.compass_type as usize] = 0; // заполненный
    assert_eq!(l.read(&mem).compass.glyph, CompassGlyph::Filled);

    // На информационных экранах оригинал не печатает указатель.
    mem[crate::flight::Z80_WHAT_ON_SCREEN as usize] = 7;
    assert_eq!(l.read(&mem).compass, Compass::hidden());
}

/// Альтернативный компас считает круги по всем 24 битам координат.
#[test]
fn compass_reads_circles_from_coordinates() {
    let l = KLADOV_COCKPIT;
    let mut mem = vec![0u8; 0x10000];
    mem[crate::flight::Z80_WHAT_ON_SCREEN as usize] = 0;

    put_crd(&mut mem, l.sun_crd, 0x1_4000, 0, 0);
    put_crd(&mut mem, l.planet_crd, 0, -0x4000, -1);
    let station = l.coriolis_slot as usize;
    put_crd(&mut mem, l.coriolis_slot, 0x4000, 0, 0x4000);
    mem[station + 0x22] = 1;
    let v = l.read(&mem);
    // Ограничитель не даёт кругу выйти за кольцо компаса.
    assert_eq!(v.compass_sun.x, 7);
    assert!(!v.compass_sun.behind);
    assert_eq!(v.compass_planet.y, -7);
    assert!(v.compass_planet.behind);
    assert!(v.compass_station.visible);
    assert_eq!(v.compass_station.x, 5);
    assert!(!v.compass_station.behind);

    // В космосе нет ни солнца, ни планеты: круги не показываются,
    // обычный компас переключается на знаки «стороны света».
    mem[l.in_free_space as usize] = 1;
    let v = l.read(&mem);
    assert!(v.in_free_space);
    assert_eq!(v.compass_sun, CompassCircle::hidden());
    assert_eq!(v.compass_planet, CompassCircle::hidden());
    assert_eq!(v.compass_station, CompassCircle::hidden());

    // Обычный указатель по-прежнему берётся из готовых переменных PrintCompass.
    // В космосе `sub_6F29` выбирает «стороны света» по байту `sub_FD02+1`.
    mem[l.compass_type as usize] = 1;
    assert_eq!(l.read(&mem).compass.glyph, CompassGlyph::SunBack);
    mem[0xFD03] = 9;
    assert_eq!(l.read(&mem).compass.glyph, CompassGlyph::PlanetBack);
    mem[0xFD03] = 0;

    mem[station + 0x22] = 0;
    assert!(!l.read(&mem).compass_station.visible);

    mem[crate::flight::Z80_WHAT_ON_SCREEN as usize] = 7;
    let v = l.read(&mem);
    assert_eq!(v.compass_sun, CompassCircle::hidden());
    assert_eq!(v.compass_planet, CompassCircle::hidden());
    assert_eq!(v.compass_station, CompassCircle::hidden());
}

/// Разделённые круги рисуются одновременно; C только включает солнце.
#[test]
fn compass_draws_colored_bodies_without_blinking() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let cell = g.compass_cell();
    let unit = (cell.w.min(cell.h) / 20).max(1);
    let cx = cell.x + cell.w / 2;
    let cy = cell.y + cell.h / 2;
    let circle = |x, y, behind| CompassCircle {
        x,
        y,
        behind,
        visible: true,
    };
    let draw = |view, station| {
        let mut v = values(MISSILE_SLOTS as u8);
        v.compass = Compass {
            x: 0,
            y: 8,
            glyph: CompassGlyph::Filled,
            visible: true,
        };
        v.station_near = station;
        v.compass_planet = circle(-4, 0, false);
        v.compass_station = circle(0, -4, true);
        v.compass_sun = circle(4, 0, false);
        let mut f = Frame::new(1280, 960);
        Cockpit::new().draw_with_geom_views(
            &mut f,
            &g,
            &font,
            CockpitStyle::NORMAL,
            &v,
            RadarView::Classic,
            view,
        );
        f
    };
    let px = |f: &Frame, x: i32, y: i32| f.pixels()[y as usize * 1280 + x as usize];
    let planet_px = (cx - 4 * unit, cy);
    let station_px = (cx, cy + 4 * unit);
    let body_radius = unit * 5 / 2;
    let station_rim = (cx + body_radius, cy + 4 * unit);
    let sun_px = (cx + 4 * unit, cy);
    let pointer_px = (cx, cy - 9 * unit);

    // Обычный режим: планета зелёная, а при появлении станции тот же круг
    // становится синеватым — как круг станции в дополнительном режиме.
    let normal = draw(CompassView::Pointer, false);
    assert_eq!(px(&normal, pointer_px.0, pointer_px.1), COMPASS_PLANET);
    assert_eq!(px(&normal, planet_px.0, planet_px.1), BACKGROUND);
    assert_eq!(px(&normal, station_px.0, station_px.1), BACKGROUND);
    assert_eq!(px(&normal, sun_px.0, sun_px.1), BACKGROUND);
    let station_mode = draw(CompassView::Pointer, true);
    assert_eq!(
        px(&station_mode, pointer_px.0, pointer_px.1),
        COMPASS_STATION
    );
    let bodies_station = draw(CompassView::Bodies, true);
    assert_eq!(
        px(&bodies_station, pointer_px.0, pointer_px.1),
        COMPASS_STATION,
        "у станции оба режима должны показывать один и тот же круг"
    );
    assert_eq!(
        px(&bodies_station, sun_px.0, sun_px.1),
        BACKGROUND,
        "у станции солнце не показывается"
    );
    assert_eq!(
        px(&bodies_station, planet_px.0, planet_px.1),
        BACKGROUND,
        "у станции планета не показывается"
    );

    // Станция в слоте, но компас ещё не переключился на неё: дополнительный
    // режим по-прежнему показывает только её.
    let bodies = draw(CompassView::Bodies, false);
    assert_eq!(px(&bodies, pointer_px.0, pointer_px.1), BACKGROUND);
    assert_eq!(px(&bodies, planet_px.0, planet_px.1), BACKGROUND);
    assert_eq!(px(&bodies, station_px.0, station_px.1), BACKGROUND);
    assert_eq!(px(&bodies, station_rim.0, station_rim.1), COMPASS_STATION);
    assert_eq!(px(&bodies, sun_px.0, sun_px.1), BACKGROUND);

    // Без станции дополнительный режим показывает планету и солнце.
    let mut v = values(MISSILE_SLOTS as u8);
    v.compass_planet = circle(-4, 0, false);
    v.compass_sun = circle(4, 0, false);
    let mut f = Frame::new(1280, 960);
    Cockpit::new().draw_with_geom_views(
        &mut f,
        &g,
        &font,
        CockpitStyle::NORMAL,
        &v,
        RadarView::Classic,
        CompassView::Bodies,
    );
    assert_eq!(px(&f, sun_px.0, sun_px.1), COMPASS_SUN);
    assert_eq!(px(&f, planet_px.0, planet_px.1), COMPASS_PLANET);
    assert_eq!(px(&f, station_rim.0, station_rim.1), BACKGROUND);
}

/// При подлёте к станции дополнительный режим показывается так же, как
/// обычный, даже если слот `objCoriolis` ещё пуст.
#[test]
fn compass_bodies_switches_to_station_when_near() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let cell = g.compass_cell();
    let unit = (cell.w.min(cell.h) / 20).max(1);
    let cx = cell.x + cell.w / 2;
    let cy = cell.y + cell.h / 2;
    let circle = |x: i8| CompassCircle {
        x,
        y: 0,
        behind: false,
        visible: true,
    };
    let draw = |view| {
        let mut v = values(MISSILE_SLOTS as u8);
        v.compass = Compass {
            x: 0,
            y: 6,
            glyph: CompassGlyph::Filled,
            visible: true,
        };
        v.station_near = true;
        v.compass_planet = circle(-4);
        v.compass_sun = circle(4);
        let mut f = Frame::new(1280, 960);
        Cockpit::new().draw_with_geom_views(
            &mut f,
            &g,
            &font,
            CockpitStyle::NORMAL,
            &v,
            RadarView::Classic,
            view,
        );
        f
    };
    let px = |f: &Frame, x: i32, y: i32| f.pixels()[y as usize * 1280 + x as usize];
    let station = (cx, cy - 6 * unit);
    let pointer = draw(CompassView::Pointer);
    let bodies = draw(CompassView::Bodies);

    assert_eq!(px(&pointer, station.0, station.1), COMPASS_STATION);
    assert_eq!(
        px(&bodies, station.0, station.1),
        COMPASS_STATION,
        "компас в режиме планеты+солнца не показал станцию"
    );
    assert_eq!(px(&bodies, cx - 4 * unit, cy), BACKGROUND);
    assert_eq!(px(&bodies, cx + 4 * unit, cy), BACKGROUND);
}

/// При наложении солнца и планеты меняется только их порядок: в общей
/// области попеременно виден зелёный и белый круг.
#[test]
fn compass_blinks_only_when_sun_and_planet_overlap() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let cell = g.compass_cell();
    let unit = (cell.w.min(cell.h) / 20).max(1);
    let cx = cell.x + cell.w / 2;
    let cy = cell.y + cell.h / 2;
    let circle = |x, behind| CompassCircle {
        x,
        y: 0,
        behind,
        visible: true,
    };
    let draw = |phase, planet_x, sun_x| {
        let mut v = values(MISSILE_SLOTS as u8);
        v.compass_planet = circle(planet_x, false);
        v.compass_sun = circle(sun_x, false);
        v.compass_blink_phase = phase;
        let mut f = Frame::new(1280, 960);
        Cockpit::new().draw_with_geom_views(
            &mut f,
            &g,
            &font,
            CockpitStyle::NORMAL,
            &v,
            RadarView::Classic,
            CompassView::Bodies,
        );
        f
    };
    let px = |f: &Frame, x: i32, y: i32| f.pixels()[y as usize * 1280 + x as usize];
    let middle = (cx, cy);

    // Центры на расстоянии двух пикселей: круги накладываются.
    let sun_on_top = draw(true, -1, 1);
    assert_eq!(px(&sun_on_top, middle.0, middle.1), COMPASS_SUN);
    let planet_on_top = draw(false, -1, 1);
    assert_eq!(px(&planet_on_top, middle.0, middle.1), COMPASS_PLANET);

    // Без наложения фаза ничего не меняет: солнце остаётся на своём месте.
    let apart = draw(false, -4, 4);
    assert_eq!(px(&apart, cx + 4 * unit, cy), COMPASS_SUN);
    let mut apart_values = values(MISSILE_SLOTS as u8);
    apart_values.compass_planet = circle(-4, false);
    apart_values.compass_sun = circle(4, false);
    assert!(!apart_values.compass_bodies_overlap());
}

/// Цвет индикатора опасности берётся из экранного атрибута.
#[test]
fn danger_reads_screen_attribute() {
    let l = KLADOV_COCKPIT;
    let mut mem = vec![0u8; 0x10000];

    // Цвет опасности берётся с экрана: `PrintIndDanger` пишет в атрибут
    // текущую фазу (мигающий красный — это чередование 0x02 и 0x00).
    mem[DANGER_ATTR as usize] = 0x06;
    assert_eq!(l.read(&mem).danger, Danger::Yellow);
    mem[DANGER_ATTR as usize] = 0x02;
    assert_eq!(l.read(&mem).danger, Danger::Red);
    mem[DANGER_ATTR as usize] = 0x00;
    assert_eq!(l.read(&mem).danger, Danger::Off);

    // Переменная `IndDanger` к концу кадра уже сброшена в «зелёный»
    // (`PrintIndDanger` делает это после печати), поэтому она не должна
    // перекрывать реально показанный на экране красный.
    mem[0x7104] = 0x04;
    mem[DANGER_ATTR as usize] = 0x02;
    assert_eq!(l.read(&mem).danger, Danger::Red);
}

/// Радар читает тот же набор слотов, что и оригинальный сканер:
/// станция, шесть основных слотов и ракета. Пустые слоты пропускаются.
#[test]
fn layout_reads_radar_contacts_from_slots() {
    const OENERG: usize = 0x22;
    const SLOT: u16 = 0x27;
    let l = KLADOV_COCKPIT;
    let mut mem = vec![0u8; 0x10000];

    // Пустая память — ни одного контакта.
    assert!(
        l.read(&mem).radar.as_slice().is_empty(),
        "радар не пуст без объектов"
    );

    // Станция справа и впереди.
    mem[l.coriolis_slot as usize + OENERG] = 0x50;
    put_crd(&mut mem, l.coriolis_slot, 1000, 0, 2000);

    // Заняты нулевой и пятый слоты кораблей, остальные пусты.
    mem[l.ship_slot0 as usize + OENERG] = 1;
    put_crd(&mut mem, l.ship_slot0, -3000, 500, 100);
    let fifth = l.ship_slot0 + 5 * SLOT;
    mem[fifth as usize + OENERG] = 1;
    put_crd(&mut mem, fifth, 0, 0, -4000);

    // Ракета.
    mem[l.missile_slot as usize + OENERG] = 1;
    put_crd(&mut mem, l.missile_slot, 100, -200, 300);

    let radar = l.read(&mem).radar;
    let c = radar.as_slice();
    assert_eq!(c.len(), 4, "прочитаны не все контакты");
    assert_eq!(c[0].kind, RadarContactKind::Station);
    assert_eq!((c[0].x, c[0].y, c[0].z), (1000, 0, 2000));
    assert_eq!(c[1].kind, RadarContactKind::Ship);
    assert_eq!(
        (c[1].x, c[1].y, c[1].z),
        (-3000, 500, 100),
        "неверные координаты или знак"
    );
    assert_eq!(c[2].kind, RadarContactKind::Ship);
    assert_eq!((c[2].x, c[2].y, c[2].z), (0, 0, -4000));
    assert_eq!(c[3].kind, RadarContactKind::Missile);
    assert_eq!((c[3].x, c[3].y, c[3].z), (100, -200, 300));
}

/// В снимок радара помещаются все восемь слотов без потерь.
#[test]
fn radar_holds_all_eight_slots() {
    const OENERG: usize = 0x22;
    const SLOT: u16 = 0x27;
    let l = KLADOV_COCKPIT;
    let mut mem = vec![0u8; 0x10000];
    mem[l.coriolis_slot as usize + OENERG] = 1;
    for i in 0..6u16 {
        mem[(l.ship_slot0 + i * SLOT) as usize + OENERG] = 1;
    }
    mem[l.missile_slot as usize + OENERG] = 1;
    assert_eq!(l.read(&mem).radar.as_slice().len(), 8);
}

/// Кокпит рисует овальный радар и показывает на нём контакты.
#[test]
fn cockpit_draws_radar_with_contacts() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let count = |f: &Frame, cell: Rect| {
        let mut n = 0;
        for y in cell.y..cell.y + cell.h {
            for x in cell.x..cell.x + cell.w {
                if f.pixels()[y as usize * 1280 + x as usize] != BACKGROUND {
                    n += 1;
                }
            }
        }
        n
    };
    let mut v = values(MISSILE_SLOTS as u8);
    let mut empty = Frame::new(1280, 960);
    Cockpit::new().draw(&mut empty, &font, CockpitStyle::NORMAL, &v);
    let oval = g.oval_radar_cell();
    let oval_before = count(&empty, oval);
    assert!(oval_before > 0, "радар не нарисован");

    v.radar.push(RadarContact {
        x: 0x2000,
        y: 0,
        z: 0,
        kind: RadarContactKind::Ship,
        slot: 0,
    });
    let mut full = Frame::new(1280, 960);
    Cockpit::new().draw(&mut full, &font, CockpitStyle::NORMAL, &v);
    assert!(
        count(&full, oval) > oval_before,
        "радар не показал контакт"
    );
}

/// Заставка показывает те же показания, что и титульный экран ZX, кроме
/// компаса: там на витрине в центре рисуется станция.
#[test]
fn splash_values_match_zx_title_screen() {
    let a = CockpitValues::for_splash();
    assert_eq!(a, CockpitValues::for_splash(), "заставка будет мерцать");
    assert_eq!(
        a.left,
        [
            Indicator::Gauge(0x80),
            Indicator::Gauge(0x3C),
            Indicator::Gauge(0x9C),
            Indicator::Gauge(0x10),
            Indicator::Gauge(0x04),
            Indicator::Gauge(0x9C),
            Indicator::Missiles(0),
        ],
        "левые индикаторы заставки разошлись с ZX"
    );
    assert_eq!(
        a.right,
        [
            Indicator::Gauge(0x00),
            Indicator::Deflection(0),
            Indicator::Deflection(-8),
            Indicator::Gauge(0x88),
            Indicator::Gauge(0xA0),
            Indicator::Gauge(0xA0),
            Indicator::Gauge(0xA0),
        ],
        "правые индикаторы заставки разошлись с ZX"
    );
    assert_eq!(
        a.danger,
        Danger::Off,
        "на титульном экране ZX индикатор опасности не горит"
    );
    assert_eq!(a.compass, Compass::centered());
    assert_eq!(
        a.compass_station,
        CompassCircle {
            x: 0,
            y: 0,
            behind: false,
            visible: true,
        },
        "на заставке станция должна быть в центре компаса и впереди"
    );
    assert_eq!(a.radar, RadarContacts::empty());
    assert!(
        a.station_near && a.ecm_on,
        "на титульном экране ZX горят оба символа ES"
    );

    // Пара `ES` действительно рисуется: `E` — ECM, `S` — станция рядом.
    let g = panel_geometry(1280, 960);
    let mut f = Frame::new(1280, 960);
    Cockpit::new().draw(&mut f, &font(), CockpitStyle::NORMAL, &a);
    let compass = g.compass_cell();
    let cx = compass.x + compass.w / 2;
    let cy = compass.y + compass.h / 2;
    assert_eq!(
        f.pixels()[cy as usize * 1280 + cx as usize],
        COMPASS_STATION,
        "в центре компаса заставки нет залитого круга станции"
    );
    let lit = |cell: Rect| {
        let mut n = 0;
        for y in cell.y..cell.y + cell.h {
            for x in cell.x..cell.x + cell.w {
                if f.pixels()[y as usize * 1280 + x as usize] == FRAME_COLOR {
                    n += 1;
                }
            }
        }
        n
    };
    assert!(lit(g.ecm_cell()) > 0, "на заставке не нарисована E");
    assert!(lit(g.station_cell()) > 0, "на заставке не нарисована S");
    for indicator in a.left.iter().chain(a.right.iter()) {
        match *indicator {
            Indicator::Gauge(v) => assert!(v <= GAUGE_MAX),
            Indicator::Deflection(v) => {
                assert!(v.abs() <= DEFLECTION_MAX)
            }
            Indicator::Missiles(v) => assert!(v <= MISSILE_SLOTS as u8),
            Indicator::Empty => {}
        }
    }
}

/// При смене соотношения сторон клетка с текстом не меняется, а полосы
/// и центральная клетка растягиваются по ширине окна.
#[test]
fn label_cell_width_does_not_follow_aspect_ratio() {
    let narrow = panel_geometry(1280, 960);
    let wide = panel_geometry(1706, 960);
    assert_eq!(
        narrow.label_width(),
        wide.label_width(),
        "клетка с текстом растянулась вместе с окном"
    );
    assert!(
        wide.bar_width() > narrow.bar_width(),
        "длинная клетка-полоса не растянулась"
    );
    assert!(
        wide.center_cell().w > narrow.center_cell().w,
        "центральная клетка не растянулась"
    );
    // При изменении высоты окна клетка с текстом масштабируется вместе
    // со строками.
    let taller = panel_geometry(1280, 1080);
    assert!(taller.label_width() > narrow.label_width());
}

/// Подписи повторяют оригинальную панель: слева шесть обозначений и
/// значок скорости, справа `SP`, `RL`, `DC` и номера энергоблоков.
#[test]
fn indicator_labels_match_original() {
    assert_eq!(
        LEFT_LABELS,
        [
            Some("FS"),
            Some("AS"),
            Some("FU"),
            Some("CT"),
            Some("LT"),
            Some("AL"),
            None
        ]
    );
    assert_eq!(
        RIGHT_LABELS,
        [
            Some("SP"),
            Some("RL"),
            Some("DC"),
            Some("1"),
            Some("2"),
            Some("3"),
            Some("4")
        ]
    );
    assert_eq!(
        indicator_label(PANEL_ROWS - 1, false),
        None,
        "слева снизу должен быть значок скорости"
    );
    assert!(
        !LEFT_LABELS
            .iter()
            .flatten()
            .chain(RIGHT_LABELS.iter().flatten())
            .any(|s| *s == "XX"),
        "в панели осталась заглушка XX"
    );
}

/// Подписи и значок скорости рисуются белым по чёрному фону, а не по полосе.
#[test]
fn indicator_labels_are_on_black_background() {
    // Шрифт с единственным горящим пикселем в каждом знаке: так легко
    // посчитать, сколько пикселей занимает каждая подпись.
    let mut font = vec![0u8; 0x300];
    for ch in 0x20..0x80u8 {
        font[(ch - 0x20) as usize * 8] = 0x80;
    }
    let mut f = Frame::new(1280, 960);
    Cockpit::new().draw(
        &mut f,
        &font,
        CockpitStyle::NORMAL,
        &values(MISSILE_SLOTS as u8),
    );
    let g = panel_geometry(1280, 960);
    for right in [false, true] {
        for row in 0..PANEL_ROWS {
            let area = g.label_cell(row, right);
            let mut lit = 0;
            for y in area.y..area.y + area.h {
                for x in area.x..area.x + area.w {
                    let p = f.pixels()[y as usize * 1280 + x as usize];
                    if p == FRAME_COLOR {
                        lit += 1;
                    } else {
                        assert_eq!(p, BACKGROUND, "подпись не на чёрном фоне");
                    }
                }
            }
            match indicator_label(row, right) {
                Some(label) => {
                    let chars = label.len() as i32;
                    let scale = (area.h / 8).min(area.w / (8 * chars).max(1)).max(1);
                    assert_eq!(
                        lit as i32,
                        chars * scale * scale,
                        "подпись {label} не нарисована (right={right}, row={row})"
                    );
                }
                None => {
                    let scale = (area.h / 8).min(area.w / 12).max(1);
                    let ink: i32 = SPEED_ICON.iter().map(|b| b.count_ones() as i32).sum();
                    assert_eq!(
                        lit as i32,
                        ink * scale * scale,
                        "значок скорости не нарисован (right={right}, row={row})"
                    );
                }
            }
        }
    }
}

/// Цвет длинных клеток зависит от спасательной капсулы: без неё красный,
/// с капсулой — фиолетовый.
#[test]
fn bar_color_follows_escape_pod() {
    let font = font();
    let g = panel_geometry(1280, 960);
    let bar = g.bar_cell(0, false);
    let mut splash = Frame::new(1280, 960);
    Cockpit::new().draw(
        &mut splash,
        &font,
        CockpitStyle::NORMAL,
        &values(MISSILE_SLOTS as u8),
    );
    assert_eq!(
        splash.pixels()[(bar.y + bar.h / 2) as usize * 1280 + (bar.x + bar.w / 2) as usize],
        BAR_RED,
        "на заставке полосы должны быть красными"
    );
    let mut with_pod = Frame::new(1280, 960);
    Cockpit::new().draw(
        &mut with_pod,
        &font,
        CockpitStyle::ESCAPE_POD,
        &values(MISSILE_SLOTS as u8),
    );
    assert_eq!(
        with_pod.pixels()[(bar.y + bar.h / 2) as usize * 1280 + (bar.x + bar.w / 2) as usize],
        BAR_MAGENTA,
        "с капсулой полосы должны быть фиолетовыми"
    );
}

/// Нижняя часть непрозрачна по всей своей площади (закрывает подложку).
#[test]
fn cockpit_is_drawn_and_opaque() {
    let (f, g) = draw(1680, 1050);
    for y in g.panel_y..1050 {
        for x in 0..1680 {
            assert_ne!(
                f.pixels()[y as usize * 1680 + x as usize],
                0,
                "прозрачный пиксель панели ({x},{y})"
            );
        }
    }
}

/// Кокпит растянут на всю ширину окна и прижат к нижнему краю.
#[test]
fn cockpit_spans_full_width_but_is_compact() {
    let (f, g) = draw(1680, 1050);
    let mid = (g.panel_y + g.panel_h / 2) as usize * 1680;
    assert_ne!(f.pixels()[mid], 0, "левый край панели пуст");
    assert_ne!(f.pixels()[mid + 1679], 0, "правый край панели пуст");
    assert!(g.panel_h < 1050 / 3, "панель всё ещё занимает треть экрана");
    assert!(g.panel_h > 0);
    assert_eq!(g.panel_y + g.panel_h, 1050, "панель не прижата к низу окна");
}

/// Панель занимает только часть окна: над ней остаётся область заставки.
#[test]
fn cockpit_leaves_room_for_splash_title() {
    let g = panel_geometry(1920, 1080);
    assert!(g.panel_y > 1080 / 2, "под панель не осталось места");
    assert_eq!(g.panel_y + g.panel_h, 1080);
    assert!(g.cell >= 1, "знакомест должен быть не нулевым");
}

/// Цвет линий можно переопределить (красная рамка при попадании).
#[test]
fn cockpit_line_color_can_change() {
    let mut f = Frame::new(1280, 960);
    let font = font();
    Cockpit::new().draw(
        &mut f,
        &font,
        CockpitStyle {
            line: DANGER_COLOR,
            panel_line: DANGER_COLOR,
            bar: BAR_RED,
        },
        &values(MISSILE_SLOTS as u8),
    );
    let g = panel_geometry(1280, 960);
    let main = g.main_frame();
    let panel = g.panel_frame();
    assert_eq!(
        f.pixels()[main.y as usize * 1280 + main.x as usize],
        DANGER_COLOR
    );
    assert_eq!(
        f.pixels()[panel.y as usize * 1280 + panel.x as usize],
        DANGER_COLOR
    );
}

/// Во время миссии только рамка вида красная, панель остаётся белой.
#[test]
fn panel_lines_can_stay_white_while_main_frame_is_red() {
    let mut f = Frame::new(1280, 960);
    let font = font();
    Cockpit::new().draw(
        &mut f,
        &font,
        CockpitStyle {
            line: DANGER_COLOR,
            panel_line: FRAME_COLOR,
            bar: BAR_RED,
        },
        &values(MISSILE_SLOTS as u8),
    );
    let g = panel_geometry(1280, 960);
    let main = g.main_frame();
    let panel = g.panel_frame();
    assert_eq!(
        f.pixels()[main.y as usize * 1280 + main.x as usize],
        DANGER_COLOR
    );
    assert_eq!(
        f.pixels()[panel.y as usize * 1280 + panel.x as usize],
        FRAME_COLOR
    );
    let separator = g.row_separator(0);
    assert_eq!(
        f.pixels()[separator.y as usize * 1280 + separator.x as usize],
        FRAME_COLOR
    );
}

/// Стиль оригинала: фон панели чёрный, линии светлые, длинные клетки
/// красные (заставка и корабль без спасательной капсулы).
#[test]
fn cockpit_style_matches_original() {
    let (f, g) = draw(1280, 960);
    let (mut black, mut light, mut red) = (0usize, 0usize, 0usize);
    for y in g.panel_y..960 {
        for x in 0..1280 {
            match f.pixels()[y as usize * 1280 + x as usize] {
                BACKGROUND => black += 1,
                FRAME_COLOR => light += 1,
                BAR_RED => red += 1,
                _ => {}
            }
        }
    }
    assert!(black > 0, "нет чёрного фона панели");
    assert!(light > 0, "панель не содержит белых линий");
    assert!(red > 0, "нет красных клеток");
    assert!(black > light + red, "панель слишком заполнена");
}

/// Флаги `S` (станция рядом) и `E` (ECM) читаются из памяти версии Кладова.
#[test]
fn layout_reads_station_and_ecm_flags() {
    let l = KLADOV_COCKPIT;
    let mut mem = vec![0u8; 0x10000];
    let v = l.read(&mem);
    assert!(!v.station_near, "станция не должна быть рядом на старте");
    assert!(!v.ecm_on, "ECM не должна работать на старте");

    mem[l.coriolis_near as usize] = 1;
    let v = l.read(&mem);
    assert!(v.station_near, "флаг близости станции не прочитан");
    assert!(!v.ecm_on);

    mem[l.coriolis_near as usize] = 0;
    mem[l.ecm_time as usize] = 7;
    let v = l.read(&mem);
    assert!(!v.station_near);
    assert!(v.ecm_on, "время работы ECM не прочитано");
}

/// `E` и `S` стоят рядом как `ES`, а `S` центрирована по воображаемому
/// нижнему кружку под компасом. Самих нижних кружков нет.
#[test]
fn status_pair_centers_s_under_compass() {
    for (w, h) in [(1280, 960), (640, 480), (256, 192), (1920, 1080)] {
        let g = panel_geometry(w, h);
        let ecm = g.ecm_cell();
        let station = g.station_cell();
        let center = g.center_cell();
        let radar = g.oval_radar_cell();
        let danger = g.danger_cell();
        let compass = g.compass_cell();
        assert!(!ecm.is_empty(), "{w}x{h}: пустая клетка E");
        assert!(!station.is_empty(), "{w}x{h}: пустая клетка S");
        assert_eq!(ecm.y, station.y, "{w}x{h}: символы на разной высоте");
        assert_eq!(ecm.h, station.h, "{w}x{h}: символы разной высоты");
        assert_eq!(
            ecm.right() + 1,
            station.x,
            "{w}x{h}: E должна быть слева от S без зазора"
        );
        assert_eq!(
            station.x + station.w / 2,
            compass.x + compass.w / 2,
            "{w}x{h}: S не по центру воображаемого кружка под компасом"
        );
        assert_eq!(
            center.y + center.h - (station.y + station.h / 2),
            compass.y + compass.h / 2 - center.y,
            "{w}x{h}: S не зеркальна компас по вертикали"
        );
        assert!(
            ecm.w >= danger.w / 2,
            "{w}x{h}: буквы слишком мелкие ({})",
            ecm.w
        );
        assert!(ecm.x >= center.x, "{w}x{h}: пара ES левее центра");
        assert!(
            station.right() <= center.x + center.w - 1,
            "{w}x{h}: пара ES правее центра"
        );
        assert!(ecm.x >= radar.right(), "{w}x{h}: пара ES перекрывает радар");
    }
}

/// Неактивный символ не рисуется, активный — на своём месте в паре `ES`.
#[test]
fn ecm_and_station_symbols_follow_flags() {
    let g = panel_geometry(1280, 960);
    let ecm_cell = g.ecm_cell();
    let station_cell = g.station_cell();
    let lit = |f: &Frame, cell: Rect| {
        let mut n = 0;
        for y in cell.y..cell.y + cell.h {
            for x in cell.x..cell.x + cell.w {
                if f.pixels()[y as usize * 1280 + x as usize] == FRAME_COLOR {
                    n += 1;
                }
            }
        }
        n
    };
    let draw = |station_near: bool, ecm_on: bool| {
        let mut f = Frame::new(1280, 960);
        let mut v = values(MISSILE_SLOTS as u8);
        v.station_near = station_near;
        v.ecm_on = ecm_on;
        Cockpit::new().draw(&mut f, &font(), CockpitStyle::NORMAL, &v);
        f
    };

    let none = draw(false, false);
    assert_eq!(lit(&none, ecm_cell), 0, "E без ECM");
    assert_eq!(lit(&none, station_cell), 0, "S без станции");

    let ecm = draw(false, true);
    assert!(lit(&ecm, ecm_cell) > 0, "E не нарисован");
    assert_eq!(lit(&ecm, station_cell), 0, "S нарисован без станции");

    let station = draw(true, false);
    assert_eq!(lit(&station, ecm_cell), 0, "E без ECM");
    assert!(lit(&station, station_cell) > 0, "S не нарисован");

    let both = draw(true, true);
    assert!(lit(&both, ecm_cell) > 0, "E не нарисован");
    assert!(lit(&both, station_cell) > 0, "S не нарисован");
}

/// Геометрия не выходит за пределы окна.
#[test]
fn cockpit_panel_fits_window() {
    let g = panel_geometry(1920, 1080);
    assert!(g.panel_y >= 0, "панель начинается выше окна");
    assert!(g.panel_y + g.panel_h <= 1080, "панель выходит за окно");
    assert_eq!(g.width, 1920);
    let view = g.view();
    assert!(!view.is_empty(), "область вида пуста");
    assert_eq!(view.x, g.margin + LINE);
    assert_eq!(view.bottom(), g.main_frame().bottom() - LINE);
}
