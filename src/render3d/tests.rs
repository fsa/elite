//! Тесты заливки граней: стили и порядок перекрытия.

use crate::display::Frame;
use crate::shipdata::{self, Edge, EdgeStyle, Face, FaceStyle, Ship, Vertex};

use super::faces::{engine_core_color, face_color};
use super::{
    FLAME_COLOR, Rotation, SHIP_COLOR, SHIP_FACE_COLOR, SHIP_TINT_COUNT, THARGOID_PULSE_PERIOD,
    Screen, ShipTint, draw_ship_tinted, draw_ship_tinted_with_engine, line_hidden_width,
    thargoid_pulse_color, thargoid_pulse_phase_at,
};

/// Вход в станцию — чёрная поверхность, а не дыра, сквозь которую виден фон.
///
/// Грань входа (`+Z` модели) показана поворотом на 180°: в камере оригинала
/// объект стоит на `+Z`, поэтому к наблюдателю обращена нормаль `-Z`.
#[test]
fn station_opening_is_black() {
    let ship = shipdata::find("d_Coriolis").expect("модель станции не найдена");
    assert_eq!(ship.face_style(0), FaceStyle::Hull, "обычный стиль грани");
    assert_eq!(
        ship.face_style(14),
        FaceStyle::Color(0xFF00_0000),
        "вход должен иметь чёрный стиль"
    );

    let mut f = Frame::new(400, 400);
    f.clear(0xFFFF_0000); // контрастный фон: если дыра осталась, будет виден он
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 400.0,
        bx: 0.0,
        by: 0.0,
    };
    let rot = Rotation::axis_angle([0.0, 1.0, 0.0], std::f32::consts::PI);
    draw_ship_tinted(&mut f, ship, &rot, [0.0, 0.0, 512.0], &screen, SHIP_COLOR, None);

    assert_eq!(
        f.pixels()[200 * 400 + 200],
        0xFF00_0000,
        "центр входа должен быть чёрным"
    );
    assert_eq!(
        f.pixels()[200 * 400 + 250],
        SHIP_FACE_COLOR,
        "корпус вокруг входа должен остаться обычным"
    );
}

/// Вырезы Fer-de-Lance заливаются цветными поверхностями, а не чёрным фоном.
/// Верхняя пара — затемнённое стекло, нижний треугольник — тёплый металл.
#[test]
fn fer_de_lance_cutouts_are_filled() {
    const GLASS: u32 = 0xFF20_2E3A;
    const TITANIUM: u32 = 0xFF34_281C;

    let ship = shipdata::find("d_FerDeLance").expect("модель Fer-de-Lance не найдена");
    assert_eq!(ship.face_style(10), FaceStyle::Color(GLASS));
    assert_eq!(ship.face_style(11), FaceStyle::Color(GLASS));
    assert_eq!(ship.face_style(12), FaceStyle::Color(TITANIUM));

    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 400.0,
        bx: 0.0,
        by: 0.0,
    };
    let count = |rot: Rotation, color: u32| {
        let mut f = Frame::new(400, 400);
        f.clear(0xFFFF_0000); // контрастный фон: дыра осталась бы красной
        draw_ship_tinted(&mut f, ship, &rot, [0.0, 0.0, 512.0], &screen, SHIP_COLOR, None);
        f.pixels().iter().filter(|&&p| p == color).count()
    };
    let quarter = std::f32::consts::FRAC_PI_2;

    assert!(
        count(Rotation::axis_angle([1.0, 0.0, 0.0], -quarter), GLASS) > 0,
        "верхние вырезы должны быть залиты стеклом"
    );
    assert!(
        count(Rotation::axis_angle([1.0, 0.0, 0.0], quarter), TITANIUM) > 0,
        "нижний вырез должен быть залит тёплым металлом"
    );
}

/// Прямоугольное окно Adder заливается тем же затемнённым стеклом.
#[test]
fn adder_window_is_glass() {
    const GLASS: u32 = 0xFF20_2E3A;

    let ship = shipdata::find("d_Adder").expect("модель Adder не найдена");
    assert_eq!(ship.face_style(13), FaceStyle::Color(GLASS));

    let mut f = Frame::new(400, 400);
    f.clear(0xFFFF_0000); // контрастный фон: дыра осталась бы красной
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 400.0,
        bx: 0.0,
        by: 0.0,
    };
    let rot = Rotation::axis_angle([1.0, 0.0, 0.0], -std::f32::consts::FRAC_PI_2);
    draw_ship_tinted(&mut f, ship, &rot, [0.0, 0.0, 512.0], &screen, SHIP_COLOR, None);

    assert!(
        f.pixels().iter().any(|&p| p == GLASS),
        "окно должно быть залито стеклом"
    );
}

/// Стрелка Krait заливается тёплым металлом с обеих сторон изгиба корпуса.
#[test]
fn krait_arrow_is_titanium() {
    const TITANIUM: u32 = 0xFF34_281C;

    let ship = shipdata::find("d_Krait").expect("модель Krait не найдена");
    assert_eq!(ship.face_style(8), FaceStyle::Color(TITANIUM));
    assert_eq!(ship.face_style(9), FaceStyle::Color(TITANIUM));

    let mut f = Frame::new(400, 400);
    f.clear(0xFFFF_0000); // контрастный фон: незакрытый вырез остался бы красным
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 400.0,
        bx: 0.0,
        by: 0.0,
    };
    let rot = Rotation::axis_angle([1.0, 0.0, 0.0], -std::f32::consts::FRAC_PI_2);
    draw_ship_tinted(&mut f, ship, &rot, [0.0, 0.0, 512.0], &screen, SHIP_COLOR, None);

    let (mut left, mut right) = (0, 0);
    for (i, &p) in f.pixels().iter().enumerate() {
        if p == TITANIUM {
            if i % 400 < 200 {
                left += 1;
            } else {
                right += 1;
            }
        }
    }
    assert!(left > 0 && right > 0, "стрелка должна быть залита с обеих сторон изгиба: {left}/{right}");
}

/// Треугольники в носу Scout заливаются тёплым металлом.
#[test]
fn scout_nose_triangles_are_titanium() {
    const TITANIUM: u32 = 0xFF34_281C;

    let ship = shipdata::find("stru_63AF").expect("модель Scout не найдена");
    assert_eq!(ship.face_style(12), FaceStyle::Color(TITANIUM));
    assert_eq!(ship.face_style(13), FaceStyle::Color(TITANIUM));

    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 400.0,
        bx: 0.0,
        by: 0.0,
    };
    let count = |rot: Rotation| {
        let mut f = Frame::new(400, 400);
        f.clear(0xFFFF_0000); // контрастный фон: незакрытый вырез остался бы красным
        draw_ship_tinted(&mut f, ship, &rot, [0.0, 0.0, 512.0], &screen, SHIP_COLOR, None);
        f.pixels().iter().filter(|&&p| p == TITANIUM).count()
    };

    let pi = std::f32::consts::PI;
    let quarter = std::f32::consts::FRAC_PI_2;
    assert!(
        count(Rotation::axis_angle([0.0, 1.0, 0.0], pi)) > 0,
        "передний треугольник должен быть залит тёплым металлом"
    );
    assert!(
        count(Rotation::axis_angle([1.0, 0.0, 0.0], -quarter)) > 0,
        "верхний треугольник должен быть залит тёплым металлом"
    );
}

/// Ромб в корме Scout — уже существующая грань `11`: двигатель получается
/// только сменой стиля поверхности. Scout быстрый, поэтому сопло красное.
#[test]
fn scout_rear_rhombus_is_engine() {
    let ship = shipdata::find("stru_63AF").expect("модель Scout не найдена");
    assert_eq!(ship.face_style(11), FaceStyle::EngineGlowRed);

    let mut f = Frame::new(400, 400);
    f.clear(0xFFFF_0000);
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 1000.0,
        bx: 0.0,
        by: 0.0,
    };
    draw_ship_tinted(
        &mut f,
        ship,
        &Rotation::identity(),
        [0.0, 0.0, 512.0],
        &screen,
        SHIP_COLOR,
        None,
    );
    let glow = f.pixels().iter().any(|&c| {
        let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
        (c >> 24) == 0xFF && r > g + 20 && r > b + 20 && r > 50
    });
    assert!(glow, "ромб в корме не светится");
}

/// Обломки корабля (`d_Alloys`) в ROM не имеют нормалей, поэтому без
/// добавленных граней они оставались белым каркасом. Теперь они заливаются
/// обычным цветом корпуса — в том числе после поворота на 180°.
#[test]
fn ship_debris_is_filled_with_hull_color() {
    let ship = shipdata::find("d_Alloys").expect("модель обломков не найдена");
    assert_eq!(ship.faces.len(), 2, "у обломков должны быть две стороны");
    assert_eq!(ship.face_style(0), FaceStyle::Hull, "стиль по умолчанию");

    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 1000.0,
        bx: 0.0,
        by: 0.0,
    };
    for rot in [
        Rotation::identity(),
        Rotation::axis_angle([0.0, 1.0, 0.0], std::f32::consts::PI),
    ] {
        let mut f = Frame::new(400, 400);
        f.clear(0xFFFF_0000);
        draw_ship_tinted(&mut f, ship, &rot, [0.0, 0.0, 512.0], &screen, SHIP_COLOR, None);
        assert_eq!(
            f.pixels()[200 * 400 + 200],
            SHIP_FACE_COLOR,
            "центр обломка должен быть залит цветом корабля"
        );
    }
}

/// Два треугольника в основании Viper — двигатели: они заливаются красным
/// сиянием быстрого корабля. Вид сзади задан единичным поворотом: нормаль `-Z`
/// обращена к камере, объект стоит на `+Z`.
#[test]
fn viper_base_triangles_are_engines() {
    let ship = shipdata::find("d_Viper").expect("модель Viper не найдена");
    assert_eq!(ship.face_style(7), FaceStyle::EngineGlowRed);
    assert_eq!(ship.face_style(8), FaceStyle::EngineGlowRed);

    let mut f = Frame::new(400, 400);
    f.clear(0xFFFF_0000); // контрастный фон: непрозрачность заливки видна сразу
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 1000.0,
        bx: 0.0,
        by: 0.0,
    };
    draw_ship_tinted(
        &mut f,
        ship,
        &Rotation::identity(),
        [0.0, 0.0, 512.0],
        &screen,
        SHIP_COLOR,
        None,
    );

    // Цвет сияния пульсирует, но всегда остаётся красным; корпус и фон
    // таким не станут. Точки лежат внутри левого и правого треугольников.
    let is_glow = |x: usize, y: usize| {
        let c = f.pixels()[y * 400 + x];
        let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
        (c >> 24) == 0xFF && r > g + 20 && r > b + 20 && r > 50
    };
    assert!(is_glow(166, 200), "левый двигатель не светится");
    assert!(is_glow(234, 200), "правый двигатель не светится");
}

/// Прямоугольник в основании Sidewinder — двигатель быстрого корабля: он
/// заливается красным сиянием, а задняя грань вокруг него остаётся корпусом.
/// Контур выреза сохраняется: рёбра принадлежат и задней грани, и грани двигателя.
#[test]
fn sidewinder_base_rectangle_is_engine() {
    let ship = shipdata::find("dSidewinderH").expect("модель Sidewinder не найдена");
    assert_eq!(ship.face_style(7), FaceStyle::EngineGlowRed);

    let mut f = Frame::new(400, 400);
    f.clear(0xFFFF_0000);
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 1000.0,
        bx: 0.0,
        by: 0.0,
    };
    draw_ship_tinted(
        &mut f,
        ship,
        &Rotation::identity(),
        [0.0, 0.0, 512.0],
        &screen,
        SHIP_COLOR,
        None,
    );

    let c = f.pixels()[200 * 400 + 200];
    let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
    assert!(
        (c >> 24) == 0xFF && r > g + 20 && r > b + 20 && r > 50,
        "двигатель не светится: {c:08X}"
    );
    assert_eq!(
        f.pixels()[175 * 400 + 200],
        SHIP_FACE_COLOR,
        "задняя грань вокруг двигателя должна остаться корпусом"
    );
}

/// Ромб в основании Asp MK II — красный двигатель самого быстрого корабля,
/// задняя грань вокруг него остаётся обычным корпусом. Рёбра ромба входят
/// и в эту грань, и в грань 11, поэтому вырез в контуре сохраняется.
#[test]
fn asp_base_rhombus_is_engine() {
    let ship = shipdata::find("d_ASP").expect("модель Asp MK II не найдена");
    assert_eq!(ship.face_style(12), FaceStyle::EngineGlowRed);

    let mut f = Frame::new(400, 400);
    f.clear(0xFFFF_0000);
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 1000.0,
        bx: 0.0,
        by: 0.0,
    };
    draw_ship_tinted(
        &mut f,
        ship,
        &Rotation::identity(),
        [0.0, 0.0, 512.0],
        &screen,
        SHIP_COLOR,
        None,
    );

    let c = f.pixels()[196 * 400 + 200];
    let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
    assert!(
        (c >> 24) == 0xFF && r > g + 20 && r > b + 20 && r > 50,
        "двигатель не светится: {c:08X}"
    );
    assert_eq!(
        f.pixels()[180 * 400 + 200],
        SHIP_FACE_COLOR,
        "задняя грань вокруг ромба должна остаться корпусом"
    );
}

/// Два треугольника в основании Krait — двигатели: они заливаются сиянием,
/// а рёбра остаются в задних гранях 4/5, поэтому видимость каркаса не меняется.
#[test]
fn krait_base_triangles_are_engines() {
    let ship = shipdata::find("d_Krait").expect("модель Krait не найдена");
    assert_eq!(ship.face_style(6), FaceStyle::EngineGlow);
    assert_eq!(ship.face_style(7), FaceStyle::EngineGlow);

    let mut f = Frame::new(400, 400);
    f.clear(0xFFFF_0000);
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 1000.0,
        bx: 0.0,
        by: 0.0,
    };
    draw_ship_tinted(
        &mut f,
        ship,
        &Rotation::identity(),
        [0.0, 0.0, 512.0],
        &screen,
        SHIP_COLOR,
        None,
    );

    let is_glow = |x: usize, y: usize| {
        let c = f.pixels()[y * 400 + x];
        let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
        (c >> 24) == 0xFF && b > g + 10 && g > r + 10 && b > 50
    };
    assert!(is_glow(148, 200), "левый двигатель не светится");
    assert!(is_glow(252, 200), "правый двигатель не светится");
}

/// Центральный ромб в корме Python — янтарный двигатель медленного, но
/// грузового и мощного корабля. Задняя грань вокруг него остаётся корпусом,
/// а рёбра ромба видны как обводка и входят и в грань 12, и в грань 13.
#[test]
fn python_rear_rhombus_is_engine() {
    let ship = shipdata::find("d_Python1").expect("модель Python не найдена");
    assert_eq!(ship.face_style(13), FaceStyle::EngineGlowAmber);
    let pirate = shipdata::find("d_Python2").expect("модель Python (Pirate) не найдена");
    assert_eq!(pirate.face_style(13), FaceStyle::EngineGlowAmber);
    for e in ship.edges.iter().filter(|e| e.v[0] >= 11 || e.v[1] >= 11) {
        assert_ne!(
            e.lod & 0x1F,
            0,
            "обводка двигателя не должна быть конструктивной"
        );
        assert_eq!(
            e.faces, 0xcd,
            "рёбра должны входить и в корму, и в двигатель"
        );
    }

    let mut f = Frame::new(400, 400);
    f.clear(0xFFFF_0000);
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 1000.0,
        bx: 0.0,
        by: 0.0,
    };
    draw_ship_tinted(
        &mut f,
        ship,
        &Rotation::identity(),
        [0.0, 0.0, 512.0],
        &screen,
        SHIP_COLOR,
        None,
    );

    let c = f.pixels()[200 * 400 + 200];
    let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
    assert!(
        (c >> 24) == 0xFF && r > g + 20 && g > b + 20 && r > 50,
        "янтарный двигатель не светится: {c:08X}"
    );
    assert_eq!(
        f.pixels()[150 * 400 + 200],
        SHIP_FACE_COLOR,
        "задняя грань вокруг ромба должна остаться корпусом"
    );
    assert_eq!(
        f.pixels()[183 * 400 + 165],
        SHIP_COLOR,
        "ромб должен получить видимую обводку каркаса"
    );
}

/// Задняя грань Fer-de-Lance — двигатель без новой геометрии: стиль получает
/// уже существующая грань 3, а её рёбра остаются обычным каркасом.
#[test]
fn fer_de_lance_rear_face_is_engine() {
    let ship = shipdata::find("d_FerDeLance").expect("модель Fer-de-Lance не найдена");
    assert_eq!(ship.face_style(3), FaceStyle::EngineGlow);

    let mut f = Frame::new(400, 400);
    f.clear(0xFFFF_0000);
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 1000.0,
        bx: 0.0,
        by: 0.0,
    };
    draw_ship_tinted(
        &mut f,
        ship,
        &Rotation::identity(),
        [0.0, 0.0, 512.0],
        &screen,
        SHIP_COLOR,
        None,
    );

    let c = f.pixels()[215 * 400 + 200];
    let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
    assert!(
        (c >> 24) == 0xFF && b > g + 10 && g > r + 10 && b > 50,
        "корма не светится: {c:08X}"
    );
}

/// Две маленькие фигуры внутри кормы Adder — двигатели. Они не заменяют
/// всю заднюю грань: корпус между соплами остаётся обычным, а обводка
/// рёбер видна, как у Python.
#[test]
fn adder_rear_has_two_engine_figures() {
    let ship = shipdata::find("d_Adder").expect("модель Adder не найдена");
    assert_eq!(ship.faces.len(), 16);
    assert_eq!(ship.face_style(14), FaceStyle::EngineGlow);
    assert_eq!(ship.face_style(15), FaceStyle::EngineGlow);
    for e in ship.edges.iter().filter(|e| e.v[0] >= 18 || e.v[1] >= 18) {
        assert_ne!(e.lod & 0x1F, 0, "обводка сопла не должна быть конструктивной");
        assert!(
            matches!(e.faces, 0xce | 0xfc),
            "ребро должно входить и в корму, и в сопло"
        );
    }

    let mut f = Frame::new(400, 400);
    f.clear(0xFFFF_0000);
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 1000.0,
        bx: 0.0,
        by: 0.0,
    };
    draw_ship_tinted(
        &mut f,
        ship,
        &Rotation::identity(),
        [0.0, 0.0, 512.0],
        &screen,
        SHIP_COLOR,
        None,
    );

    let is_glow = |x: usize| {
        let c = f.pixels()[200 * 400 + x];
        let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
        (c >> 24) == 0xFF && b > g + 10 && g > r + 10 && b > 50
    };
    let mut runs = Vec::new();
    let mut start = None;
    for x in 0..400 {
        if is_glow(x) {
            start.get_or_insert(x);
        } else if let Some(s) = start.take() {
            if x - s >= 3 {
                runs.push((s, x));
            }
        }
    }
    if let Some(s) = start {
        if 400 - s >= 3 {
            runs.push((s, 400));
        }
    }
    assert_eq!(runs.len(), 2, "на корме должно быть два отдельных сопла: {runs:?}");
    let mid = (runs[0].1 + runs[1].0) / 2;
    assert_eq!(
        f.pixels()[200 * 400 + mid],
        SHIP_FACE_COLOR,
        "корпус между соплами должен остаться обычным"
    );
}

/// Двигатель — тёмная грань с маленькой яркой сердцевиной, а не однотонное
/// светящееся пятно. Ядро всегда ярче грани, поэтому читается как работа
/// сопла даже на тёмном фоне.
#[test]
fn engine_glow_has_small_bright_core() {
    let base = face_color(FaceStyle::EngineGlow, None, 0.0);
    let core = engine_core_color(0.0, 1.0, FaceStyle::EngineGlow);
    let blue = |c: u32| c & 0xFF;
    assert!(
        blue(core) > blue(base) + 80,
        "сердцевина должна быть заметно ярче грани: {core:08X} vs {base:08X}"
    );

    // Viper теперь красный, поэтому яркое синее ядро проверяем на корабле
    // с обычным синим соплом.
    let ship = shipdata::find("d_FerDeLance").expect("модель Fer-de-Lance не найдена");
    let mut f = Frame::new(400, 400);
    f.clear(0xFFFF_0000);
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 1000.0,
        bx: 0.0,
        by: 0.0,
    };
    draw_ship_tinted_with_engine(
        &mut f,
        ship,
        &Rotation::identity(),
        [0.0, 0.0, 512.0],
        &screen,
        SHIP_COLOR,
        None,
        1.0,
    );
    let is_core = |c: u32| {
        let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
        // грань даёт не больше 108 в синем канале, ядро — не меньше 140;
        // белые рёбра тоже яркие, но у них все каналы равны
        b > 130 && b > g + 10 && g > r + 10
    };
    let bright = (180..=220).any(|y| {
        (140..=260).any(|x| is_core(f.pixels()[y * 400 + x]))
    });
    assert!(bright, "яркая сердцевина двигателя не отрисовалась");
}

/// Оперение ракеты — отдельные грани, а не прозрачные рёбра чужих граней.
/// Два противоположных пера лежат в одной плоскости, поэтому проверяем
/// заливку с обеих сторон этой плоскости.
#[test]
fn missile_fins_are_filled() {
    let ship = shipdata::find("d_Missile").expect("модель ракеты не найдена");
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 1000.0,
        bx: 0.0,
        by: 0.0,
    };
    let render = |angle: f32| {
        let rot = Rotation::axis_angle([0.0, 1.0, 0.0], angle);
        let mut f = Frame::new(400, 400);
        f.clear(0xFFFF_0000);
        draw_ship_tinted(&mut f, ship, &rot, [0.0, 0.0, 512.0], &screen, SHIP_COLOR, None);
        f
    };

    // Маленькие треугольники за задним срезом корпуса: без нормалей оперения
    // там оставался бы фон.
    let front = render(std::f32::consts::FRAC_PI_4);
    for &(x, y) in &[(110, 179), (110, 220)] {
        assert_eq!(
            front.pixels()[y * 400 + x],
            SHIP_FACE_COLOR,
            "перо ({x},{y}) не залито"
        );
    }

    let back = render(-std::f32::consts::FRAC_PI_4);
    let fin_pixels = (0..180)
        .flat_map(|y| (270..400).map(move |x| (x, y)))
        .filter(|&(x, y)| back.pixels()[y * 400 + x] == SHIP_FACE_COLOR)
        .count();
    assert!(fin_pixels > 0, "перо не залито с другой стороны плоскости");
}

/// Ближняя грань со своим цветом перекрывает дальную, даже если в списке
/// граней она идёт первой.
#[test]
fn nearer_face_color_wins_over_farther_one() {
    const NEAR: u32 = 0xFF0000FF;
    static VERTS: [Vertex; 8] = [
        Vertex { x: -20, y: -20, z: -100, lod: 0x1F, faces: [0, 0] },
        Vertex { x: 20, y: -20, z: -100, lod: 0x1F, faces: [0, 0] },
        Vertex { x: 20, y: 20, z: -100, lod: 0x1F, faces: [0, 0] },
        Vertex { x: -20, y: 20, z: -100, lod: 0x1F, faces: [0, 0] },
        Vertex { x: -30, y: -30, z: 100, lod: 0x1F, faces: [1, 1] },
        Vertex { x: 30, y: -30, z: 100, lod: 0x1F, faces: [1, 1] },
        Vertex { x: 30, y: 30, z: 100, lod: 0x1F, faces: [1, 1] },
        Vertex { x: -30, y: 30, z: 100, lod: 0x1F, faces: [1, 1] },
    ];
    static FACES: [Face; 2] = [
        Face { nx: 0, ny: 0, nz: -100, flags: 0 },
        Face { nx: 0, ny: 0, nz: -100, flags: 0 },
    ];
    static EDGES: [Edge; 8] = [
        Edge { lod: 0x1F, v: [0, 1], faces: 0x00 },
        Edge { lod: 0x1F, v: [1, 2], faces: 0x00 },
        Edge { lod: 0x1F, v: [2, 3], faces: 0x00 },
        Edge { lod: 0x1F, v: [3, 0], faces: 0x00 },
        Edge { lod: 0x1F, v: [4, 5], faces: 0x11 },
        Edge { lod: 0x1F, v: [5, 6], faces: 0x11 },
        Edge { lod: 0x1F, v: [6, 7], faces: 0x11 },
        Edge { lod: 0x1F, v: [7, 4], faces: 0x11 },
    ];
    static SHIP: Ship = Ship {
        name: "two faces",
        full_name: "Two Faces",
        addr: 0,
        category: 0,
        tintable: true,
        stats: unsafe { std::mem::zeroed() },
        vertices: &VERTS,
        edges: &EDGES,
        faces: &FACES,
        face_styles: &[(0, FaceStyle::Color(NEAR))],
        edge_styles: &[],
    };

    let mut f = Frame::new(200, 200);
    f.clear(0xFFFF_0000);
    let screen = Screen {
        cx: 100.0,
        cy: 100.0,
        k: 2000.0,
        bx: 0.0,
        by: 0.0,
    };
    draw_ship_tinted(
        &mut f,
        &SHIP,
        &Rotation::identity(),
        [0.0, 0.0, 512.0],
        &screen,
        SHIP_COLOR,
        None,
    );

    assert_eq!(
        f.pixels()[100 * 200 + 100],
        NEAR,
        "ближняя грань должна перекрывать дальную"
    );
}

#[test]
fn tint_keeps_original_brightness_and_changes_all_hull_faces() {
    assert_eq!(
        SHIP_FACE_COLOR, 0xFF14_1820,
        "базовая заливка должна остаться тёмной"
    );

    let tint = ShipTint::from_seed(5);
    let hull = tint.apply(SHIP_FACE_COLOR);
    assert_eq!(hull >> 24, 0xFF, "альфа не должна меняться");
    let sum = |c: u32| ((c >> 16) & 0xFF) + ((c >> 8) & 0xFF) + (c & 0xFF);
    assert!(
        sum(hull) <= sum(SHIP_FACE_COLOR) + 1,
        "оттенок не должен делать корпус ярче: {} → {}",
        sum(SHIP_FACE_COLOR),
        sum(hull)
    );
    let max_delta = [16, 8, 0]
        .iter()
        .map(|&shift| {
            ((SHIP_FACE_COLOR >> shift) & 0xFF).abs_diff((hull >> shift) & 0xFF)
        })
        .max()
        .expect("три канала есть всегда");
    assert!(
        max_delta >= 10,
        "оттенок должен быть заметен на тёмном металле: {hull:08X}"
    );
    assert_ne!(hull, SHIP_FACE_COLOR, "корпус должен получить оттенок");

    let edges = tint.apply(SHIP_COLOR);
    assert_ne!(edges, SHIP_COLOR, "рёбра тоже должны получить оттенок");
    assert!(
        [16, 8, 0]
            .iter()
            .all(|&shift| ((edges >> shift) & 0xFF) >= 200),
        "рёбра должны остаться почти белыми: {edges:08X}"
    );
    assert_eq!(
        tint.apply(0xFF00_0000),
        0xFF00_0000,
        "чёрный вход в станцию должен остаться чёрным"
    );
    assert_ne!(
        ShipTint::from_seed(0).apply(SHIP_FACE_COLOR),
        ShipTint::from_seed(4).apply(SHIP_FACE_COLOR),
        "разные номера тона должны давать разные оттенки"
    );
}

#[test]
fn tints_use_only_red_green_and_blue_hues() {
    let channels = |c: u32| [(c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF];
    let base = channels(SHIP_FACE_COLOR);
    let mut raised = [false; 3];
    for id in 0..SHIP_TINT_COUNT {
        let tinted = channels(ShipTint::from_seed(id).apply(SHIP_FACE_COLOR));
        let up: Vec<usize> = (0..3).filter(|&i| tinted[i] > base[i]).collect();
        assert_eq!(
            up.len(),
            1,
            "тон {id} смешивает несколько каналов: {tinted:?}"
        );
        raised[up[0]] = true;
        assert!(
            tinted.iter().sum::<u32>() <= base.iter().sum::<u32>(),
            "тон {id} делает корпус ярче"
        );
    }
    assert!(
        raised.iter().all(|&seen| seen),
        "палитра должна содержать красный, зелёный и синий: {raised:?}"
    );
}

#[test]
fn tint_does_not_touch_engines() {
    let tint = ShipTint::from_seed(3);
    assert_eq!(
        face_color(FaceStyle::Hull, Some(tint), 0.0),
        tint.apply(SHIP_FACE_COLOR)
    );
    assert_eq!(
        face_color(FaceStyle::Color(0xFF12_3456), Some(tint), 0.0),
        tint.apply(0xFF12_3456)
    );
    assert_eq!(
        face_color(FaceStyle::Flame, Some(tint), 0.0),
        FLAME_COLOR,
        "пламя двигателя не красится"
    );
    assert_eq!(
        face_color(FaceStyle::EngineGlow, Some(tint), 0.7),
        face_color(FaceStyle::EngineGlow, None, 0.7),
        "сияние двигателя не красится"
    );
    assert_eq!(
        face_color(FaceStyle::EngineGlowRed, Some(tint), 0.7),
        face_color(FaceStyle::EngineGlowRed, None, 0.7),
        "красное сопло ракеты тоже не красится"
    );
    assert_eq!(
        face_color(FaceStyle::EngineGlowAmber, Some(tint), 0.7),
        face_color(FaceStyle::EngineGlowAmber, None, 0.7),
        "янтарное сопло Python тоже не красится"
    );
}

/// Задняя грань ракеты — красное сопло: та же схема, что у синих двигателей,
/// но в другой палитре, с ярким красным ядром.
#[test]
fn missile_rear_face_is_red_engine() {
    let ship = shipdata::find("d_Missile").expect("модель ракеты не найдена");
    assert_eq!(ship.face_style(8), FaceStyle::EngineGlowRed);

    let base = face_color(FaceStyle::EngineGlowRed, None, 0.0);
    let core = engine_core_color(0.0, 1.0, FaceStyle::EngineGlowRed);
    let red = |c: u32| (c >> 16) & 0xFF;
    let green = |c: u32| (c >> 8) & 0xFF;
    let blue = |c: u32| c & 0xFF;
    assert!(
        red(core) > red(base) + 80,
        "ядро должно быть заметно ярче грани: {core:08X} vs {base:08X}"
    );
    assert!(
        red(base) > green(base) + 20 && red(base) > blue(base) + 20,
        "грань сопла должна быть красной: {base:08X}"
    );
    assert!(
        red(core) > green(core) + 40 && red(core) > blue(core) + 40,
        "ядро сопла должно быть красным: {core:08X}"
    );

    let mut f = Frame::new(400, 400);
    f.clear(0xFFFF_0000);
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 1000.0,
        bx: 0.0,
        by: 0.0,
    };
    draw_ship_tinted_with_engine(
        &mut f,
        ship,
        &Rotation::identity(),
        [0.0, 0.0, 512.0],
        &screen,
        SHIP_COLOR,
        None,
        1.0,
    );
    let c = f.pixels()[200 * 400 + 200];
    assert!(
        red(c) > green(c) + 20 && red(c) > blue(c) + 20 && red(c) > 80,
        "сопло ракеты должно гореть красным: {c:08X}"
    );
}

/// Быстрые корабли (`max_speed >= 32`) получили красные сопла, как у ракеты.
/// Порог зафиксирован в тесте, чтобы цвета не расходились между моделями.
#[test]
fn fast_ships_have_red_engines() {
    for name in [
        "d_ASP",
        "dSidewinderH",
        "d_Viper",
        "stru_6398",
        "stru_63AF",
    ] {
        let ship = shipdata::find(name).expect("быстрая модель не найдена");
        assert!(ship.stats.max_speed >= 32, "{name} не быстрый");
        assert!(
            ship.face_styles
                .iter()
                .any(|&(_, style)| style == FaceStyle::EngineGlowRed),
            "{name}: ожидалось красное сопло"
        );
    }
}

/// Две линии `d_Targon` и одна `stru_6381` — единственные декоративные рёбра.
#[test]
fn thargoid_decorative_edges_are_marked() {
    let targon = shipdata::find("d_Targon").expect("модель таргоида не найдена");
    assert_eq!(targon.edge_style(24), EdgeStyle::ThargoidPulse);
    assert_eq!(targon.edge_style(25), EdgeStyle::ThargoidPulse);
    assert_eq!(
        targon.edge_style(0),
        EdgeStyle::Normal,
        "обычный каркас не тронут"
    );

    let heavy = shipdata::find("stru_6381").expect("модель тяжёлого таргоида не найдена");
    assert_eq!(heavy.edge_style(18), EdgeStyle::ThargoidPulse);
    assert_eq!(
        heavy.edge_style(17),
        EdgeStyle::Normal,
        "обычный каркас не тронут"
    );

    let thargon = shipdata::find("dTargletH").expect("модель тарглета не найдена");
    assert!(
        thargon.edge_styles.is_empty(),
        "у тарглета нет декоративных линий"
    );
}

/// Пульсация — плавный красный цикл заданной длительности, от яркого до
/// тёмного, но различимого на фоне корпуса.
#[test]
fn thargoid_pulse_is_red_and_periodic() {
    let channels = |c: u32| ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
    let bright = thargoid_pulse_color(thargoid_pulse_phase_at(0.0));
    let dark = thargoid_pulse_color(thargoid_pulse_phase_at(THARGOID_PULSE_PERIOD / 2.0));
    let next_bright = thargoid_pulse_color(thargoid_pulse_phase_at(THARGOID_PULSE_PERIOD));

    assert_eq!(bright >> 24, 0xFF, "альфа не должна меняться");
    let (r, g, b) = channels(bright);
    assert!(
        r > 200 && r > g + 100 && r > b + 100,
        "яркая фаза должна быть красной: {bright:08X}"
    );
    let (r, g, b) = channels(dark);
    assert!(
        (80..=96).contains(&r) && g <= 12 && b <= 10,
        "тёмная фаза должна оставаться видимой на корпусе: {dark:08X}"
    );
    assert!(
        r > ((SHIP_FACE_COLOR >> 16) & 0xFF) + 20,
        "минимум должен быть светлее красного канала корпуса"
    );
    assert_eq!(
        bright, next_bright,
        "полный цикл должен длиться 0,75 секунды"
    );
}

/// Толстая линия занимает три пикселя в поперечнике, а не один.
#[test]
fn pulse_line_is_three_pixels_wide() {
    const COLOR: u32 = 0xFF59_0907;
    let mut f = Frame::new(12, 12);
    f.clear(0xFF00_0000);
    let scr = [(6.0f32, 6.0f32, 0.01f32); 1];
    line_hidden_width(&mut f, &[], &scr, scr[0], scr[0], COLOR, 3);

    for y in 5..=7 {
        for x in 5..=7 {
            assert_eq!(
                f.pixels()[y * 12 + x],
                COLOR,
                "пиксель ({x},{y}) должен входить в толстую линию"
            );
        }
    }
    assert_eq!(
        f.pixels()[4 * 12 + 4],
        0xFF00_0000,
        "линия не должна быть шире трёх пикселей"
    );
}

/// Задняя грань таргоидов показывает декоративные линии красными даже на
/// тёмной фазе: обычные рёбра белые, а заливка корпуса синее красного.
#[test]
fn thargoid_lines_are_drawn_red() {
    let screen = Screen {
        cx: 200.0,
        cy: 200.0,
        k: 1000.0,
        bx: 0.0,
        by: 0.0,
    };
    let rot = Rotation::axis_angle([0.0, 1.0, 0.0], -std::f32::consts::FRAC_PI_2);
    let red_pixels = |name: &str| {
        let ship = shipdata::find(name).expect("модель таргоида не найдена");
        let mut f = Frame::new(400, 400);
        f.clear(0xFF00_00FF); // синий фон: красная линия на нём заметна
        draw_ship_tinted(
            &mut f,
            ship,
            &rot,
            [0.0, 0.0, 512.0],
            &screen,
            SHIP_COLOR,
            None,
        );
        f.pixels()
            .iter()
            .filter(|&&c| {
                let (r, g, b) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
                r > 5 && r > g + 5 && r > b + 5
            })
            .count()
    };

    assert!(red_pixels("d_Targon") > 0, "две линии не отрисовались");
    assert!(red_pixels("stru_6381") > 0, "одна линия не отрисовалась");
}
