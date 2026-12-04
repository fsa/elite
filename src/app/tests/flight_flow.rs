use super::*;

/// F1 включает нативный экран полёта и одновременно отдаёт игре клавишу 1.
/// F1-4 под полётом — это клавиши 1-4 оригинала (виды), а `1` возвращает
/// ZX-кадр; Esc открывает меню паузы.
#[test]
fn f1_opens_and_closes_flight() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    assert!(!app.flight.active);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.sync_state();
    app.key_event(KeyCode::F1, true, false);
    assert!(app.flight.active, "F1 не открыл экран полёта");
    assert!(!app.hdmap.active && !app.shop.active);
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "F1 не передал игре клавишу 1 (бит нажатия должен быть сброшен)"
    );

    // Под экраном продолжает работать Z80, поэтому ввод должен доходить
    // до эмулятора.
    app.key_event(KeyCode::KeyS, true, false);
    app.apply_input();
    assert_eq!(
        app.machine.keyboard[1] & 0x02,
        0,
        "ввод не дошёл до эмулятора под экраном полёта"
    );
    app.key_event(KeyCode::KeyS, false, false);

    // F2-F4 — виды назад/влево/вправо и клавиши 2-4 оригинала. Это
    // работает только в полёте: на станции цифры 2/3 подавлены.
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.key_event(KeyCode::F2, true, false);
    assert_eq!(app.flight.view_dir, flight::ViewDir::Back);
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::Digit2).expect("2 в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "F2 не передал игре клавишу 2"
    );
    // Поверх полёта карта тоже открывается: полёт остаётся под ней и
    // продолжается после закрытия карты.
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active, "F6 не открыл карту поверх полёта");
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active, "F6 не должен закрывать карту");
    assert!(app.flight.active, "F6 выключил полёт под картой");
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.hdmap.active, "Esc не должен закрывать карту");
    // Esc открыл меню: закрываем его, чтобы F4 дошёл до переключения
    // экрана, а не до пунктов меню.
    app.key_event(KeyCode::Escape, true, false);
    assert!(!app.menu, "повторный Esc не закрыл меню");
    // F4 — переход к другому экрану (виду вправо), он закрывает карту.
    app.key_event(KeyCode::F4, true, false);
    assert!(!app.hdmap.active, "F4 не переключил экран");
    assert!(app.flight.active, "закрытие карты выключило полёт");

    // Esc — пауза, но экран остаётся выбранным; Esc снова — продолжить.
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.menu && app.flight.active, "Esc не открыл меню");
    app.key_event(KeyCode::Escape, true, false);
    assert!(!app.menu && app.flight.active, "Esc не вернул в полёт");

    // `Backquote` — назад к Z80-кадру.
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.flight.active, "Backquote не закрыл экран полёта");

    // F1 снова включает экран полёта (и остаётся включённым).
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.key_event(KeyCode::F1, true, false);
    assert!(app.flight.active);
    app.key_event(KeyCode::F1, true, false);
    assert!(
        app.flight.active,
        "F1 должен включать рендер, а не закрывать"
    );
}

/// Когда Z80 уходит с вида из кабины (карта по `O`, инвентарь по `Enter`
/// и т.п.), нативный вид закрывается и показывается настоящий экран игры.
#[test]
fn flight_closes_when_z80_leaves_cockpit_view() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    // Ставим игру «в полёт»: на станции `F1` — это команда вылета, и
    // нативный вид включается только после её анимации.
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.key_event(KeyCode::F1, true, false);
    assert!(app.flight.active);
    // Экран станции до первого полётного вида не закрывает нативный вид:
    // так идёт анимация вылета после запуска.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.follow_flight_screen();
    assert!(app.flight.active, "станция закрыла вид во время вылета");
    // Любой другой неполётный экран закрывает сразу, даже если полётный
    // вид ещё не успел появиться.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 4;
    app.follow_flight_screen();
    assert!(
        !app.flight.active,
        "меню покупки осталось под нативным видом"
    );

    // Первый полётный экран взводит «нативный вид уже видел полёт».
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.key_event(KeyCode::F1, true, false);
    assert!(app.flight.active);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.follow_flight_screen();
    assert!(app.flight.active);
    // Карта/инвентарь оригинала — нативный вид больше не нужен.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 8;
    app.follow_flight_screen();
    assert!(!app.flight.active, "карта открылась под нативным видом");
}

/// После гибели игра уходит на заставку (`loc_739E`), снова выставляя
/// `WhatOnScreen = 0`. До этого нативный вид должен оставаться на экране
/// с надписью «Game Over», а на заставке — закрыться.
#[test]
fn flight_closes_when_game_returns_to_title() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.key_event(KeyCode::F1, true, false);
    assert!(app.flight.active);

    // Гибель: оригинал ещё держит вид из кабины (`WhatOnScreen = 0`).
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_PLAYER_GAME_OVER] = 1;
    app.follow_flight_screen();
    assert!(app.flight.active, "вид закрылся во время Game Over");

    // Оригинал на заставке: `WhatOnScreen = 0`, но это уже не кабина.
    app.machine.intro_seen = true;
    app.follow_flight_screen();
    assert!(
        !app.flight.active,
        "нативный вид остался поверх заставки"
    );
}

#[test]
fn game_over_clears_ship_rotation() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.key_event(KeyCode::F1, true, false);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_PLAYER_GAME_OVER] = 1;
    app.machine.mem[flight::Z80_HIGH_ANGLE_LR] = 0x40;
    app.machine.mem[flight::Z80_HIGH_ANGLE_DU] = 0x84;

    app.sync_flight_after_frames(1);

    assert_eq!(
        app.machine.mem[flight::Z80_HIGH_ANGLE_LR],
        0,
        "крен после гибели не обнулён"
    );
    assert_eq!(
        app.machine.mem[flight::Z80_HIGH_ANGLE_DU],
        0,
        "тангаж после гибели не обнулён"
    );
}

/// `F1` на станции — родная команда вылета. Нативный вид включается уже
/// во время перехода и проигрывает свою анимацию вылета.
#[test]
fn f1_at_station_plays_native_launch() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    // Станционный экран оригинала.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;

    app.key_event(KeyCode::F1, true, false);
    assert!(app.flight.active, "F1 не открыл нативный вид на станции");
    assert!(app.pending_launch, "F1 на станции не запомнил вылет");
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "F1 на станции не передал игре клавишу 1"
    );

    // Идёт вылет: Z80 уже в полёте, но держит флаги перехода.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 4;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.switch_to_flight_on_transition();
    assert!(app.flight.active, "F1 не открыл нативный вид на вылете");
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Launch),
        "вылет показан не как вылет"
    );

    // Переход закончился — остаётся обычный вид вперёд.
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.follow_flight_screen();
    assert!(app.flight.active, "вид закрылся после вылета");
    assert!(
        !app.flight.in_transition(),
        "анимация вылета не закончилась"
    );
    assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);
}

/// Возврат из Z80-экрана (инвентарь по `Enter`): `F1` должен сразу
/// вернуть игру в кабину и включить нативный вид, а не требовать второго
/// нажатия.
#[test]
fn f1_returns_from_z80_screen_in_one_press() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    // Игра в полёте, но открыт родной экран (например, инвентарь).
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 8;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    assert!(!app.flight.active);

    app.key_event(KeyCode::F1, true, false);
    assert!(!app.flight.active, "вид открылся поверх Z80-экрана");
    assert_eq!(
        app.pending_flight,
        Some(flight::ViewDir::Forward),
        "F1 не запомнил вид для возврата"
    );
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "F1 не передал игре клавишу 1 (бит нажатия должен быть сброшен)"
    );

    // Z80 обработал клавишу и снова показывает кабину.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.open_pending_flight();
    assert!(
        app.flight.active,
        "первый F1 не вернул нативный вид без повторного нажатия"
    );
    assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);
}

/// Запрос вылета, оставшийся после предыдущей станции, не должен
/// переклассифицировать новый гиперпрыжок в ролик вылета. Иначе боковой
/// вид, выбранный во время отсчёта, остаётся и после тоннеля, и звёзды
/// идут поперёк экрана.
#[test]
fn lingering_launch_request_does_not_turn_jump_into_launch() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;

    app.key_event(KeyCode::F4, true, false);
    assert_eq!(app.flight.view_dir, flight::ViewDir::Right);
    // Нативный запрос вылета ещё не сброшен после предыдущей станции.
    app.pending_launch = true;

    app.machine.mem[flight::Z80_JUMP_DOCKING] = 2;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0x15;
    app.track_jump_countdown();
    app.follow_flight_screen();
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Hyperspace),
        "прыжок с оставшимся запросом вылета показан как вылет"
    );
    assert_eq!(
        app.flight.view_dir,
        flight::ViewDir::Right,
        "отсчёт не должен сбрасывать выбранный вид"
    );

    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
    app.switch_to_flight_on_transition();
    app.flight.sync_transition_from_live(&app.machine.mem);
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Hyperspace),
        "тоннель заменён роликом вылета"
    );
    assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);

    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.follow_flight_screen();
    assert!(!app.flight.in_transition(), "прыжок не закончился");
    assert_eq!(
        app.flight.view_dir,
        flight::ViewDir::Forward,
        "после прыжка остался боковой вид"
    );
}

/// Стыковка при открытом нативном виде: рендер показывает тоннель, а
/// после посадки закрывается и не оставляет запроса на возврат.
#[test]
fn flight_request_cleared_after_docking() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;

    app.key_event(KeyCode::F1, true, false);
    assert!(app.flight.active);
    // Даём рендеру увидеть настоящий полётный экран.
    app.follow_flight_screen();

    // Стыковка: тоннель, затем станционный экран.
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.follow_flight_screen();
    assert!(app.flight.active, "вид закрылся на время стыковки");
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Docking),
        "стыковка показана не как стыковка"
    );

    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.follow_flight_screen();
    app.open_pending_flight();
    assert!(!app.flight.active, "вид включился на станции");
    assert!(app.pending_flight.is_none(), "запрос вида пережил стыковку");
}

/// После стыковки Z80 сбрасывает флаги перехода раньше, чем уходит с
/// кабинного экрана. Пока он там, нативный вид обязан оставаться чёрным,
/// а не рисовать планету и станцию «насквозь».
#[test]
fn docking_blackout_lasts_until_z80_leaves_cockpit() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
    app.flight.open(0);
    app.follow_flight_screen();

    app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.follow_flight_screen();
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Docking),
        "стыковка не распознана"
    );

    // Оригинал сбросил флаги перехода, но ещё держит кабину и даже не
    // успел записать `IndDanger = 0`. Затемнение не должно зависеть от
    // этой ячейки: иначе последующая обычная сцена выглядит как космос.
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.follow_flight_screen();
    assert!(app.flight.active, "вид закрылся до информационного экрана");
    assert!(app.flight.docking_blackout, "после стыковки нет затемнения");

    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.follow_flight_screen();
    assert!(app.flight.docking_blackout, "затемнение снято раньше экрана");

    let (w, h) = (256usize * 5, 192usize * 5);
    let g = cockpit::panel_geometry(w as u32, h as u32);
    app.machine.hd.resize(w, h);
    app.machine.hd.clear(display::TRANSPARENT);
    app.flight.draw(&mut app.machine.hd, &g, ZX_FONT);
    let view = g.view();
    for y in view.y..view.y + view.h {
        for x in view.x..view.x + view.w {
            assert_eq!(
                app.machine.hd.pixels()[y as usize * w + x as usize],
                0xFF00_0000,
                "в виде после стыковки рисуется не фон ({x},{y})"
            );
        }
    }

    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.follow_flight_screen();
    assert!(!app.flight.active, "вид не закрылся на станционном экране");
    assert!(!app.flight.docking_blackout, "затемнение не снято");
}

/// После посадки снимок сцены сбрасывается: пока станция заморожена, он
/// хранил бы вид до стыковки и подменил бы сцену после вылета.
#[test]
fn docking_drops_stale_scene_snapshot() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.was_at_station = false;
    let marker = crate::world::snapshot_marker();
    app.machine.snapshot_marker = Some(marker);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x11;
    app.machine.note_pc(marker);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x22;
    assert_eq!(
        app.machine.game_state()[flight::Z80_WHAT_ON_SCREEN],
        0x11,
        "снимок до посадки ещё не сброшен"
    );

    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_PILOT_INFO;
    app.sync_docking_snapshot();
    assert!(!app.machine.game_snapshot_valid, "посадка не сбросила снимок");
    assert_eq!(
        app.machine.game_state()[flight::Z80_WHAT_ON_SCREEN],
        flight::Z80_SCREEN_PILOT_INFO,
        "после сброса рендер видит живую память"
    );
    app.sync_docking_snapshot();
    assert!(app.was_at_station, "признак станции не сохранился");
}

/// Снимок, снятый на станции перед нажатием `F1`, не должен доживать до
/// конца вылета: ролик не возвращается в `PrintCompass`, и первый обычный
/// кадр полёта иначе показал бы сцену посадки.
#[test]
fn launch_drops_stale_scene_snapshot() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    let marker = crate::world::snapshot_marker();
    app.machine.snapshot_marker = Some(marker);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x11;
    app.machine.note_pc(marker);
    assert!(app.machine.game_snapshot_valid, "снимок не снят");
    assert_eq!(
        app.machine.game_state()[flight::Z80_WHAT_ON_SCREEN],
        0x11,
        "снимок должен хранить сцену посадки"
    );

    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
    app.pending_launch = true;
    app.switch_to_flight_on_transition();
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Launch),
        "вылет не начался"
    );
    app.sync_flight_after_frames(1);
    assert!(!app.machine.game_snapshot_valid, "вылет не сбросил старый снимок");
    assert_eq!(
        app.machine.game_state()[flight::Z80_WHAT_ON_SCREEN],
        0x0B,
        "после сброса нужна живая память"
    );
}

/// `F1` на станции должен запускать вылет, даже если кадр рендера попал
/// между фиксированными кадрами Z80. Раньше одноразовая клавиша `1`
/// переносилась в матрицу на каждом кадре рендера и стиралась следующим
/// кадром до шага эмуляции: игра оставалась на станции, а приложение
/// показывало экран эмулятора вместо нативного вылета.
#[test]
fn f1_launch_survives_frame_without_z80_step() {
    let opts = kladov_options();
    let mut m = boot_kladov();
    let (intro, game) = scene_markers();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..30 {
        m.run_frame();
    }
    native::start_game(&mut m, save_layout_kladov());
    for _ in 0..1500 {
        m.run_frame();
    }
    let mut app = App::new(m, &opts);
    app.key_event(KeyCode::F1, true, false);
    assert!(!app.station_native, "F1 не снял нативный режим станции");
    assert!(app.pending_launch, "F1 не запомнил вылет");
    // Нативный вид открывается сразу, до шага Z80: кадр между нажатием и
    // эмуляцией не показывает ни эмулятор, ни экран капитана.
    app.sync_state();
    assert_eq!(
        app.state.screen,
        crate::state::Screen::Flight,
        "F1 не открыл нативный вид до начала вылета"
    );

    // Кадр рендера без шага Z80: ввод не переносится в эмулятор, но
    // отложенная клавиша и запрос вылета должны сохраниться.
    app.machine.release_all_keys();
    assert!(
        app.pending_key.is_some(),
        "клавиша 1 потерялась до шага Z80"
    );
    assert!(app.pending_launch, "запрос вылета потерялся до шага Z80");

    // Следующий кадр рендера уже выполняет кадр Z80.
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "F1 не передал игре клавишу 1 (бит нажатия должен быть сброшен)"
    );
    app.machine.run_frame();
    app.switch_to_flight_on_transition();
    app.open_pending_flight();
    assert!(app.flight.active, "вылет не начался после кадра без Z80");
    assert_eq!(app.flight.transition_kind(), Some(flight::TransitionKind::Launch));
}

/// `F1` из нативной закупки закрывает окно, открывает нативный вид и
/// отправляет клавишу `1` в Z80.
#[test]
fn f1_launch_from_shop_closes_shop_and_sends_key() {
    let opts = kladov_options();
    let mut m = boot_kladov();
    let (intro, game) = scene_markers();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..30 {
        m.run_frame();
    }
    native::start_game(&mut m, save_layout_kladov());
    for _ in 0..1500 {
        m.run_frame();
    }
    let mut app = App::new(m, &opts);
    app.open_shop();
    assert!(app.shop.active, "закупка не открылась");
    app.sync_state();
    assert_eq!(app.state.screen, crate::state::Screen::EquipShop);

    app.key_event(KeyCode::F1, true, false);
    app.sync_state();
    assert!(!app.shop.active, "F1 не закрыл закупку");
    assert!(app.flight.active, "F1 из закупки не открыл нативный вид");
    assert_eq!(
        app.state.screen,
        crate::state::Screen::Flight,
        "F1 из закупки не переключил экран на полёт"
    );
    assert!(app.pending_launch, "F1 из закупки не запомнил вылет");

    // Ветка закупки в `App::frame` передаёт одноразовую клавишу до шага Z80.
    app.forward_pending_key();
    let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "F1 из закупки не передал игре клавишу 1"
    );
    app.machine.run_frame();
    app.switch_to_flight_on_transition();
    assert!(app.flight.active, "вылет из закупки не начался");
    assert_eq!(app.flight.transition_kind(), Some(flight::TransitionKind::Launch));
    assert!(!app.shop.active, "закупка не закрылась при вылете");
}

/// `F1` закрывает любое нативное окно станции, сразу открывает вид F1 и
/// передаёт игре клавишу `1`: окно не должно остаться поверх вылета.
#[test]
fn f1_launch_closes_every_station_overlay() {
    let opts = kladov_options();
    for overlay in 0..8 {
        let mut app = station_app(&opts);
        match overlay {
            0 => app.open_shop(),
            1 => app.open_inventory(),
            2 => app.open_status(),
            3 => app.open_planet_info(),
            4 => app.open_market(),
            5 => app.open_sysinfo(),
            6 => app.open_hdmap(),
            7 => app.docked.show(),
            _ => unreachable!(),
        }
        app.sync_state();
        assert_ne!(
            app.state.screen,
            crate::state::Screen::Flight,
            "подготовка: окно {overlay} не открылось"
        );

        app.key_event(KeyCode::F1, true, false);
        app.sync_state();
        assert_eq!(
            app.state.screen,
            crate::state::Screen::Flight,
            "F1 не открыл вид F1 из окна {overlay}"
        );
        assert!(
            !app.shop.active
                && !app.inventory.is_active()
                && !app.status.active
                && !app.sysinfo.active
                && !app.market.native
                && !app.hdmap.active
                && !app.docked.is_active(),
            "F1 оставил окно {overlay} открытым"
        );
        assert!(app.pending_launch, "F1 из окна {overlay} не запомнил вылет");
        assert!(
            app.pending_key.is_some(),
            "F1 из окна {overlay} не подготовил клавишу 1"
        );

        app.apply_input();
        let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
        assert_eq!(
            app.machine.keyboard[row] & (1 << bit),
            0,
            "F1 из окна {overlay} не передал игре клавишу 1"
        );
        // Синтетическая станция не исполняет код вылета, поэтому флаги
        // перехода ставим так же, как это сделал бы Z80.
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.machine.mem[flight::Z80_IND_DANGER] = 4;
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
        app.switch_to_flight_on_transition();
        assert_eq!(
            app.flight.transition_kind(),
            Some(flight::TransitionKind::Launch),
            "вылет из окна {overlay} показан не как вылет"
        );
    }
}

/// После явного выхода в эмулятор на станции `F1` должен открыть нативный
/// вид и отправить клавишу `1`, а не оставить экран Z80.
#[test]
fn f1_after_emulator_handoff_opens_native_flight_and_sends_key() {
    let opts = kladov_options();
    let mut m = boot_kladov();
    let (intro, game) = scene_markers();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..30 {
        m.run_frame();
    }
    native::start_game(&mut m, save_layout_kladov());
    for _ in 0..1500 {
        m.run_frame();
    }
    let mut app = App::new(m, &opts);
    app.handoff_to_emulator();
    app.sync_state();
    assert!(matches!(
        app.state.screen,
        crate::state::Screen::Emulator(_)
    ));

    app.key_event(KeyCode::F1, true, false);
    app.sync_state();
    assert_eq!(
        app.state.screen,
        crate::state::Screen::Flight,
        "F1 после выхода в эмулятор не открыл нативный вид"
    );
    assert!(app.flight.active, "F1 не открыл полёт после выхода в эмулятор");
    assert!(app.station_emulator, "F1 не запустил эмулятор");
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "F1 после выхода в эмулятор не отправил клавишу 1"
    );
    app.machine.run_frame();
    app.switch_to_flight_on_transition();
    assert!(app.flight.active, "вылет после выхода в эмулятор не начался");
    assert_eq!(app.flight.transition_kind(), Some(flight::TransitionKind::Launch));
}

/// Реальная игра: `F1` на станции запускает вылет, нативный рендер
/// включается уже во время перехода и показывает свою анимацию вылета.
#[test]
fn real_launch_shows_native_transition() {
    let opts = kladov_options();
    let mut m = boot_kladov();
    let (intro, game) = scene_markers();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..30 {
        m.run_frame();
    }
    native::start_game(&mut m, save_layout_kladov());
    // Даём игре дойти до станции.
    for _ in 0..1500 {
        m.run_frame();
    }
    assert_eq!(
        m.mem[flight::Z80_IND_DANGER],
        0,
        "игра не оказалась на станции"
    );
    assert_eq!(
        m.mem[flight::Z80_WHAT_ON_SCREEN],
        0x0B,
        "игра не на станционном экране"
    );

    let mut app = App::new(m, &opts);
    app.key_event(KeyCode::F1, true, false);
    assert!(app.flight.active, "F1 не открыл нативный вид сразу");
    assert!(
        app.flight.transition_kind().is_none(),
        "анимация вылета началась до шага Z80"
    );
    app.apply_input();

    // Ждём, пока оригинал начнёт переход вылета: нативный вид уже открыт,
    // остаётся запустить анимацию, не дожидаясь её конца.
    let mut frames = 0;
    while frames < 1500 && app.flight.transition_kind().is_none() {
        app.machine.run_frame();
        // Как в настоящем кадре: приложение распознаёт переход и запускает
        // анимацию сразу с первым шагом Z80.
        app.switch_to_flight_on_transition();
        app.open_pending_flight();
        frames += 1;
    }
    assert!(app.flight.active, "F1 не включил вид во время вылета");
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Launch),
        "вылет показан не как вылет"
    );
    assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);

    // Переход заканчивается — остаётся обычный нативный полёт.
    let mut frames = 0;
    while frames < 1500 && app.flight.in_transition() {
        app.machine.run_frame();
        app.follow_flight_screen();
        frames += 1;
    }
    assert!(
        !app.flight.in_transition(),
        "анимация вылета не закончилась"
    );
    assert!(app.flight.active, "вид закрылся после вылета");
}

/// В настоящем полёте `F4` — это оригинальный вид вправо, а не закупка.
#[test]
fn f4_in_flight_does_not_open_shop() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;

    app.key_event(KeyCode::F4, true, false);
    assert!(app.flight.active, "F4 не включил нативный вид");
    assert!(!app.shop.active, "F4 открыл закупку в полёте");
    assert_eq!(app.flight.view_dir, flight::ViewDir::Right);
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::Digit4).expect("4 в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "F4 в полёте не передал игре клавишу 4"
    );
}

/// `F2`-`F4` в полёте переключают нативные виды назад/влево/вправо.
#[test]
fn f2_f4_in_flight_switch_views() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;

    for (fkey, view) in [
        (KeyCode::F1, flight::ViewDir::Forward),
        (KeyCode::F2, flight::ViewDir::Back),
        (KeyCode::F3, flight::ViewDir::Left),
        (KeyCode::F4, flight::ViewDir::Right),
    ] {
        app.key_event(fkey, true, false);
        assert!(app.flight.active, "{fkey:?} не открыл нативный вид");
        assert_eq!(app.flight.view_dir, view, "{fkey:?}: не тот вид");
        assert!(!app.shop.active, "{fkey:?} открыл закупку");
    }
}

/// Цвет планеты для экрана полёта берётся из памяти игры.
#[test]
fn current_planet_color_reads_live_memory() {
    let m = boot();
    let color = current_planet_color(&m.mem);
    assert_eq!(color >> 24, 0xFF, "цвет планеты должен быть непрозрачным");
}

/// `JumpCounter+1` бит 7 — маркер выдачи миссии после гиперпрыжка
/// (`loc_DE2F`). В галактике 0 original пропускает выдачу, поэтому
/// тестовая отгрузка должна стартовать в галактике 1.
#[test]
fn jump_issues_mission1_from_save_flag() {
    for (galaxy, expected) in [(0u8, 0u8), (1, 1)] {
        let mut m = boot_kladov();
        m.mem[0xD062] = 0x80; // PilotRating2
        m.mem[0xD063] = 0x00; // JumpCounter
        m.mem[0xD064] = 0x80; // JumpCounter+1: маркер миссии
        m.mem[0xD065] = galaxy; // PilotNumGalaxy
        m.mem[0xD081] = 0x00; // PilotMission1
        m.mem[0xD0B0] = 0x00; // PilotExtWeapon
        m.cpu.pc = 0xDDF7; // loc_DDF7

        let mut cpu = std::mem::take(&mut m.cpu);
        for _ in 0..40 {
            cpu.step(&mut m);
            if m.mem[0xD081] != 0 {
                break;
            }
        }
        m.cpu = cpu;
        assert_eq!(m.mem[0xD081], expected,
            "галактика {galaxy}: миссия не выдалась как ожидалось");
    }
}

/// Стыковка и вылет из любого экрана включают передний вид и анимацию.
#[test]
fn docking_and_launch_switch_to_front_view_from_other_screens() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
    // В кадре состояние до эмуляции уже показывает космос — по нему и
    // отличаем стыковку от вылета.
    app.sync_state();
    app.switch_to_flight_on_transition();
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Docking),
        "стыковка не показана анимацией"
    );
    assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);

    app.flight.close();
    // При вылете оригинал сразу пишет `IndDanger = 4`, поэтому саму
    // команду вылета запоминает приложение — по ней и выбираем анимацию.
    app.machine.mem[flight::Z80_IND_DANGER] = 4;
    app.pending_launch = true;
    app.flight_emulator = true;
    app.switch_to_flight_on_transition();
    assert!(app.flight.active, "вылет не открыл нативный вид из эмулятора");
    assert!(!app.flight_emulator);
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Launch),
        "вылет показан не как вылет"
    );
    assert!(!app.pending_launch, "запрос вылета не был израсходован");
    assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);
}
