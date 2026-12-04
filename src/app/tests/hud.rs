use super::*;

/// Ускорение эмуляции рисуется зелёным в верхней левой клетке рамки,
/// а обычная скорость `x1` кадр не засоряет.
#[test]
fn speed_indicator_green_in_top_left_when_accelerated() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    let (w, h) = (1024usize, 768usize);
    app.state.screen = Screen::Flight;
    app.machine.hd.resize(w, h);

    let g = cockpit::panel_geometry(w as u32, h as u32);
    let view = g.view();
    let scale = (h as f32 / 300.0).floor().max(1.0) as usize;
    app.machine.hd.clear(display::TRANSPARENT);
    app.draw_speed_indicator();
    assert!(
        app.machine.hd.pixels().iter().all(|&p| p == display::TRANSPARENT),
        "индикатор нарисован при x1"
    );
    for multiplier in [2, 5, 10] {
        app.speed_multiplier = multiplier;
        app.machine.hd.clear(display::TRANSPARENT);
        app.draw_speed_indicator();
        let green: Vec<(usize, usize)> = app
            .machine
            .hd
            .pixels()
            .iter()
            .enumerate()
            .filter(|&(_, &p)| p == cockpit::DANGER_GREEN)
            .map(|(i, _)| (i % w, i / w))
            .collect();
        assert!(!green.is_empty(), "индикатор x{multiplier} не нарисован");
        assert!(
            app.machine.hd.pixels().iter().all(|&p| {
                p == display::TRANSPARENT || p == cockpit::DANGER_GREEN
            }),
            "индикатор x{multiplier} содержит другие цвета"
        );
        let (min_x, max_x) = green
            .iter()
            .fold((usize::MAX, 0), |(lo, hi), &(x, _)| (lo.min(x), hi.max(x)));
        let (min_y, max_y) = green
            .iter()
            .fold((usize::MAX, 0), |(lo, hi), &(_, y)| (lo.min(y), hi.max(y)));
        assert!(
            min_x >= view.x.max(0) as usize
                && max_x < (view.x + 4 * 8 * scale as i32).max(0) as usize,
            "индикатор x{multiplier} вышел за левую клетку рамки"
        );
        assert!(
            min_y >= view.y.max(0) as usize
                && max_y < (view.y + 2 * 8 * scale as i32).max(0) as usize,
            "индикатор x{multiplier} вышел за верхнюю строку рамки"
        );
    }
}

/// Индикатор множителя рисуется на всех экранах: в кокпите, на карте,
/// информационных экранах, заставке и на экране эмулятора.
#[test]
fn speed_indicator_visible_on_every_screen() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    let (w, h) = (1024usize, 768usize);
    app.machine.hd.resize(w, h);
    app.speed_multiplier = 5;

    let screens = [
        Screen::Flight,
        Screen::Animation(crate::state::Animation::Hyperspace),
        Screen::Intro,
        Screen::GalacticMap,
        Screen::EquipShop,
        Screen::PilotStatus,
        Screen::PlanetInfo,
        Screen::Market,
        Screen::Emulator(crate::state::OriginalScreen::FrontView),
    ];
    for screen in screens {
        app.state.screen = screen;
        app.machine.hd.clear(display::TRANSPARENT);
        app.draw_speed_indicator();
        assert!(
            app.machine.hd.pixels().contains(&cockpit::DANGER_GREEN),
            "индикатор не нарисован на экране {screen:?}"
        );
    }
}

/// На экране эмулятора рамку рисует Z80, поэтому множитель отодвинут от
/// края кадра дополнительной клеткой по обеим осям.
#[test]
fn speed_indicator_is_further_inset_in_emulator() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    let (w, h) = (1024usize, 768usize);
    app.machine.hd.resize(w, h);
    app.speed_multiplier = 2;

    let mut position = |screen: Screen| {
        app.state.screen = screen;
        app.machine.hd.clear(display::TRANSPARENT);
        app.draw_speed_indicator();
        app.machine
            .hd
            .pixels()
            .iter()
            .enumerate()
            .filter(|&(_, &p)| p == cockpit::DANGER_GREEN)
            .map(|(i, _)| (i % w, i / w))
            .min()
            .expect("индикатор не нарисован")
    };
    let (flight_x, flight_y) = position(Screen::Flight);
    let (emu_x, emu_y) = position(Screen::Emulator(crate::state::OriginalScreen::FrontView));
    assert!(emu_x > flight_x, "в эмуляторе множитель не сдвинулся вправо");
    assert!(emu_y > flight_y, "в эмуляторе множитель не сдвинулся вниз");
}

/// При отсчёте гиперпрычка множитель сдвигается вправо от числа в той же
/// строке, чтобы они не перекрывали друг друга.
#[test]
fn speed_indicator_moves_aside_for_countdown() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    let (w, h) = (1024usize, 768usize);
    app.machine.hd.resize(w, h);
    app.speed_multiplier = 2;

    let min_x = |app: &App<'_>| {
        app.machine
            .hd
            .pixels()
            .iter()
            .enumerate()
            .filter(|&(_, &p)| p == cockpit::DANGER_GREEN)
            .map(|(i, _)| i % w)
            .min()
            .expect("индикатор не нарисован")
    };
    app.draw_speed_indicator();
    let plain = min_x(&app);

    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 10;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_IND_DANGER] = 4;
    app.machine.hd.clear(display::TRANSPARENT);
    app.draw_speed_indicator();
    assert!(
        min_x(&app) > plain,
        "множитель не сдвинулся от отсчёта гиперпрыжка"
    );
}
