use super::*;

/// Отсчёт гиперпрыжка не блокирует клавиши: F1 открывает вид, а когда
/// счётчик доходит до нуля, приложение само включает передний вид с
/// анимацией. Уже после начала анимации игровые клавиши не работают.
/// Кнопка ` действует и здесь — она показывает экран эмулятора вместо
/// родного ролика.
#[test]
fn jump_transition_opens_front_view_without_keys() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0x15;
    app.track_jump_countdown();

    app.key_event(KeyCode::F1, true, false);
    app.open_pending_flight();
    assert!(app.flight.active, "F1 не открыл вид во время отсчёта");
    assert!(
        !app.flight.in_animation_mode(),
        "отсчёт принят за анимацию"
    );

    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
    app.switch_to_flight_on_transition();
    app.flight.sync_transition_from_live(&app.machine.mem);
    assert!(app.flight.active, "анимация не оставила вид открытым");
    assert!(
        app.flight.in_animation_mode(),
        "тоннель не начался после обнуления счётчика"
    );
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Hyperspace),
        "прыжок показан не как гиперпереход"
    );
    assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);

    app.key_event(KeyCode::F2, true, false);
    assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.flight.active, "Backquote не показал экран эмулятора");
    assert!(app.emulator_transition_lock, "ролик может открыться повторно");
    app.switch_to_flight_on_transition();
    assert!(!app.flight.active, "ролик открылся после Backquote");
    app.key_event(KeyCode::F1, true, false);
    assert!(!app.flight.active, "F1 сработал во время анимации");
    app.key_event(KeyCode::Escape, true, false);
    assert!(!app.menu, "Esc открыл меню во время анимации");

    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.sync_emulator_transition_lock();
    assert!(!app.emulator_transition_lock, "блокировка не снялась");
    app.follow_flight_screen();
    app.ensure_native_flight_in_space();
    assert!(!app.flight.active, "экран эмулятора не сохранился после прыжка");
}

/// Если прыжок начался при открытом нативном виде, рендер не прячется, а
/// показывает сначала отсчёт, затем анимацию гиперперехода. Отсчёт не
/// меняет выбран вид, а с началом тоннеля доступен только передний вид.
#[test]
fn flight_stays_active_during_jump_transition() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;

    app.key_event(KeyCode::F4, true, false);
    assert!(app.flight.active);
    assert_eq!(app.flight.view_dir, flight::ViewDir::Right);

    // Начался отсчёт: флаги перехода уже взведены, но тоннеля ещё нет.
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0x15;
    app.track_jump_countdown();
    app.follow_flight_screen();
    assert!(app.flight.active, "вид закрылся на время прыжка");
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Hyperspace),
        "прыжок показан не как гиперпереход"
    );
    app.flight.sync_from_z80(&app.machine.mem);
    assert_eq!(
        app.flight.view_dir,
        flight::ViewDir::Right,
        "отсчёт сбросил выбранный вид"
    );
    assert!(!app.flight.in_animation_mode(), "отсчёт принят за анимацию");

    // Пока идёт отсчёт, вид переключается и не сбрасывает переход.
    app.key_event(KeyCode::F3, true, false);
    assert_eq!(app.flight.view_dir, flight::ViewDir::Left);
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Hyperspace),
        "смена вида сбросила отсчёт"
    );

    // Обнуление счётчика начинает тоннель и возвращает передний вид.
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
    app.switch_to_flight_on_transition();
    app.flight.sync_transition_from_live(&app.machine.mem);
    assert!(app.flight.in_animation_mode(), "тоннель не начался");
    assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);

    // Переключение вида во время анимации не допускается и не сбрасывает её.
    app.key_event(KeyCode::F2, true, false);
    assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Hyperspace),
        "смена вида сбросила переход"
    );

    // Прыжок закончился — нативный вид остаётся активным (в переднем виде).
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.follow_flight_screen();
    assert!(app.flight.active, "вид закрылся после прыжка");
    assert!(!app.flight.in_transition(), "переход не закончился");
    assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);
}

/// Настоящий прыжок: после сброса флагов снимок сцены ещё несколько кадров
/// хранит переход. Нативный вид не должен закрываться и открываться заново —
/// это сбрасывает скорость и звёздное поле, и планета на выходе сменяется
/// быстрым пролётом звёзд.
#[test]
fn hyperspace_exit_keeps_native_view_until_snapshot_catches_up() {
    // `byte_9522` из `sub_96A9`: звук выхода ещё идёт — управление не передано.
    const EXIT_SFX_STATE: usize = 0x9522;
    let opts = test_options();
    let mut m = boot();
    m.intro_range = Some((0x739E, 0x73FD));
    m.game_marker = Some(0x7471);
    m.snapshot_marker = Some(0x81A9);
    m.transition_snapshot_marker = Some(world::transition_snapshot_marker());
    for _ in 0..30 {
        m.run_frame();
    }
    native::start_game(&mut m, native::KLADOV_SAVE);
    for _ in 0..4000 {
        m.run_frame();
        if !m.intro_seen {
            break;
        }
    }
    for _ in 0..20 {
        m.run_frame();
    }
    m.mem[0xFC0A] |= 1;
    for _ in 0..1240 {
        m.run_frame();
    }
    let mut app = App::new(m, &opts);
    app.sync_state();
    app.show_flight(flight::ViewDir::Forward);
    app.sync_state();

    app.machine.mem[0xD082] = 0x46;
    app.machine.mem[0xD08D] = 1;
    for key in [KeyCode::KeyG, KeyCode::KeyH] {
        if let Some((row, bit)) = matrix_pos(key) {
            app.matrix[row][bit as usize] = true;
        }
    }
    let mut keys_released = false;
    let mut exit_frame = None;
    let mut tunnel_frames = 0;
    let mut saw_post_warp_hold = false;
    for i in 0..1400 {
        app.forward_input();
        app.machine.run_frames(1);
        if !keys_released && app.machine.mem[flight::Z80_JUMP_COUNTDOWN] > 0 {
            for key in [KeyCode::KeyG, KeyCode::KeyH] {
                if let Some((row, bit)) = matrix_pos(key) {
                    app.matrix[row][bit as usize] = false;
                }
            }
            app.key_event(KeyCode::F3, false, false);
            keys_released = true;
        }
        app.switch_to_flight_on_transition();
        app.sync_flight_after_frames(1);
        app.track_jump_countdown();
        app.ensure_native_flight_in_space();
        app.sync_state();

        let active = app.machine.mem[flight::Z80_JUMP_DOCKING] != 0
            || app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] != 0;
        if active && app.machine.mem[flight::Z80_JUMP_COUNTDOWN] == 0 {
            tunnel_frames += 1;
        }
        saw_post_warp_hold |= app.flight.post_warp_view_held();
        if exit_frame.is_none() && keys_released && !active {
            exit_frame = Some(i);
        }
        if let Some(start) = exit_frame {
            if app.machine.mem[EXIT_SFX_STATE] != 0 {
                assert!(
                    app.flight.post_warp_view_held(),
                    "фиксация снята во время звука на кадре +{}",
                    i - start
                );
            }
            assert!(
                app.flight.active,
                "нативный вид закрылся на кадре +{} после выхода",
                i - start
            );
            assert_eq!(
                app.flight.view_dir,
                flight::ViewDir::Forward,
                "вид ушёл вбок на кадре +{} после выхода",
                i - start
            );
            assert!(
                app.flight.transition_kind().is_none(),
                "переход не закончился на выходе"
            );
            if i - start > 80 {
                assert!(tunnel_frames > 100, "тоннель не проигрался до конца");
                assert!(saw_post_warp_hold, "устаревший снимок не был замечен");
                assert_eq!(app.machine.mem[EXIT_SFX_STATE], 0, "звук не закончился");
                assert!(
                    !app.flight.post_warp_view_held(),
                    "фиксация залипла после получения управления"
                );
                return;
            }
        }
    }
    panic!("no exit");
}

/// Пока снимок сцены не догнал живую память, конец кадра не должен брать
/// вид из `WhatOnScreen` и сбрасывать скорость с полем звёзд.
#[test]
fn hyperspace_exit_keeps_forward_view_until_snapshot_catches_up() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.show_flight(flight::ViewDir::Forward);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;

    app.key_event(KeyCode::F4, true, false);
    assert_eq!(app.flight.view_dir, flight::ViewDir::Right);

    // Игрок выбрал боковой вид во время отсчёта.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 2;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 2;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0x15;
    app.track_jump_countdown();
    app.follow_flight_screen();
    assert_eq!(
        app.flight.view_dir,
        flight::ViewDir::Right,
        "отсчёт не должен сбрасывать выбранный вид"
    );

    // Тоннель всегда передний.
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
    app.switch_to_flight_on_transition();
    app.flight.sync_transition_from_live(&app.machine.mem);
    assert!(app.flight.in_animation_mode(), "тоннель не начался");
    assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);

    // Живые флаги сброшены, но снимок ещё держит переход и боковой вид.
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    let mut stale_scene = vec![0u8; app.machine.mem.len()];
    stale_scene[flight::Z80_WHAT_ON_SCREEN] = 2;
    stale_scene[flight::Z80_JUMP_DOCKING] = 2;
    stale_scene[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.flight
        .follow_z80_screen(&app.machine.mem, &stale_scene, false);
    assert!(app.flight.active, "вид закрылся по устаревшему снимку");
    assert!(app.flight.post_warp_view_held(), "фиксация не взведена");
    app.ensure_native_flight_in_space();
    app.key_event(KeyCode::F3, true, false);
    assert_eq!(
        app.flight.view_dir,
        flight::ViewDir::Forward,
        "вид ушёл вбок до обновления снимка"
    );

    // Когда снимок догнал живую память, выбор `WhatOnScreen` снова вступает в силу.
    app.flight
        .follow_z80_screen(&app.machine.mem, &app.machine.mem, false);
    assert!(
        !app.flight.post_warp_view_held(),
        "фиксация залипла после обновления снимка"
    );
    app.ensure_native_flight_in_space();
    assert_eq!(app.flight.view_dir, flight::ViewDir::Left);
}

/// Гиперпрыжок, начатый под нативным экраном: отсчёт идёт в эмуляторе,
/// экран не закрывается, а к началу тоннеля включается вид F1 с нативной
/// анимацией прыжка.
#[test]
fn jump_countdown_under_native_screen_switches_to_f1() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_MARKET;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.key_event(KeyCode::F8, true, false);
    assert!(app.market.native);

    // Z80 начал отсчёт, но его экранная переменная уже ушла в кабину.
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0x15;
    app.track_jump_countdown();
    assert!(app.saw_jump_countdown);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.follow_native_screens();
    app.switch_to_flight_on_transition();
    assert!(app.market.native, "рынок закрылся во время отсчёта");
    assert!(!app.flight.active, "вид F1 открылся до конца отсчёта");

    // Отсчёт не мешает переключать нативные экраны вручную.
    app.key_event(KeyCode::F7, true, false);
    assert!(app.sysinfo.active, "F7 не открыл экран во время отсчёта");
    assert!(!app.market.native, "рынок остался поверх нового экрана");
    app.follow_native_screens();
    assert!(app.sysinfo.active, "экран сам закрылся во время отсчёта");
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active, "F6 не открыл карту во время отсчёта");
    assert!(!app.sysinfo.active, "прошлый экран остался под картой");

    // Счётчик обнулился — пора переключаться на анимацию гиперпрыжка.
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
    app.switch_to_flight_on_transition();
    assert!(app.flight.active, "не открылся нативный вид F1");
    assert!(!app.market.native, "рынок остался поверх полёта");
    assert!(!app.hdmap.active, "карта осталась поверх полёта");
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Hyperspace),
        "переход показан не как гиперпрыжок"
    );
}

/// Карта, открытая из кабины, оставляет нативный полёт активным. В момент
/// тоннеля карту всё равно нужно снять: она выигрывает по приоритету
/// экрана, и иначе анимация остаётся невидимой.
#[test]
fn jump_countdown_under_map_from_cockpit_shows_animation() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.flight.open(0);
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active);
    assert!(app.flight.active, "подготовка: кабина закрылась под картой");

    app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0x15;
    app.track_jump_countdown();
    app.switch_to_flight_on_transition();
    assert!(app.hdmap.active, "карта закрылась во время отсчёта");
    assert!(
        !app.flight.in_animation_mode(),
        "тоннель начался до конца отсчёта"
    );

    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
    app.switch_to_flight_on_transition();
    assert!(app.flight.active, "нативный вид не открылся");
    assert!(!app.hdmap.active, "карта осталась поверх анимации");
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Hyperspace),
        "переход показан не как гиперпрыжок"
    );
    assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);
}

/// После окончания отсчёта прыжок не принимается за вылет/стыковку:
/// после обнуления `JumpCountdown` флаги Z80 у них одинаковые.
#[test]
fn jump_after_countdown_keeps_hyperspace_kind() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0x15;
    app.track_jump_countdown();

    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
    app.key_event(KeyCode::F1, true, false);
    assert!(!app.flight.active, "F1 сработал во время перехода");
    app.switch_to_flight_on_transition();
    assert!(app.flight.active);
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Hyperspace),
        "гиперпрыжок перепутан со стыковкой"
    );
}

/// Красный кокпит должен дожить до конца тоннеля. `HyperspaceBegin`
/// обнуляет `PilotMission1` до старта анимации, поэтому один `GameState`
/// здесь ненадёжен: нужна защёлка на время перехода.
#[test]
fn mission_tint_survives_hyperspace_until_native_transition_ends() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0x15;
    app.machine.mem[0xD081] = 1;
    app.missions.update(&app.machine.mem);
    app.track_jump_countdown();
    assert!(app.missions.nova_active(), "защёлка не взвелась на отсчёте");

    // Original гасит оба флага миссии перед тоннелем.
    app.machine.mem[0xD081] = 0;
    app.machine.mem[0xD0BA] = 0;
    app.missions.update(&app.machine.mem);
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
    app.switch_to_flight_on_transition();
    assert_eq!(
        app.flight.transition_kind(),
        Some(flight::TransitionKind::Hyperspace)
    );
    assert!(app.missions.nova_active(), "защёлка сбросилась в тоннеле");

    // Живые флаги Z80 сбрасываются раньше, чем нативная анимация кончается.
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.sync_emulator_transition_lock();
    assert!(app.missions.nova_active(), "защёлка сбросилась до конца ролика");

    app.flight.close();
    app.sync_emulator_transition_lock();
    assert!(!app.missions.nova_active(), "защёлка не снялась после ролика");
}

/// Отсчёт виден на любом нативном информационном экране: только число
/// в левом верхнем углу, без пункта назначения.
#[test]
fn jump_countdown_overlay_draws_number_on_info_screen() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0x15;
    let (w, h) = (1024usize, 768usize);
    app.machine.hd.resize(w, h);
    app.machine.hd.clear(display::TRANSPARENT);

    app.draw_jump_countdown();
    let g = cockpit::panel_geometry(w as u32, h as u32);
    let scale = (h as f32 / 300.0).floor().max(1.0) as usize;
    let x = (g.margin + cockpit::LINE.max(1) + 8 * scale as i32) as usize;
    let y = x;
    let mut drawn = false;
    for py in y..y + 8 * scale {
        for px in x..x + 16 * scale {
            if app.machine.hd.pixels()[py * w + px] != display::TRANSPARENT {
                drawn = true;
            }
        }
    }
    assert!(drawn, "отсчёт не нарисован в левом верхнем углу");

    app.machine.hd.clear(display::TRANSPARENT);
    app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
    app.draw_jump_countdown();
    assert!(
        app.machine.hd
            .pixels()
            .iter()
            .all(|&p| p == display::TRANSPARENT),
        "отсчёт нарисован после обнуления счётчика"
    );
}

/// Под картой `G` доходит до эмулятора одной клавишей, не закрывая карту;
/// сам тоннель переключит экран на `F1`.
#[test]
fn jump_key_under_map_keeps_map_open() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active);

    app.key_event(KeyCode::KeyG, true, false);
    assert!(app.hdmap.active, "карта закрылась при нажатии G");
    let (row, bit) = matrix_pos(KeyCode::KeyG).expect("G в матрице");
    assert_eq!(app.pending_key, Some((row, bit)), "G не дошёл до эмулятора");
    app.forward_pending_key();
    assert_eq!(app.machine.keyboard[row] & (1 << bit), 0);
    assert_eq!(app.pending_key, None);
}
