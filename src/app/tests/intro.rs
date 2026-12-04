use super::*;

/// The intro used to crash: a wrong `CP` corrupted the line-drawing clip
/// logic, the drawer walked out of the screen buffer and self-modified
/// code at 0xBAF7, after which the message printer recursed and leaked SP.
#[test]
fn intro_runs_without_corruption_or_leak() {
    let mut m = boot_kladov();
    m.counts.push((0x739E, 0)); // intro loop
    for _ in 0..60 {
        m.run_frame();
    }
    assert!(m.cpu.pc != 0, "CPU ran off the rails (pc=0)");
    assert!(m.cpu.sp >= 0x4000, "stack leaked: sp=0x{:04X}", m.cpu.sp);
}

/// На заставке нативные экраны не открываются: F6/F5 игнорируются, пока
/// игра проигрывает интро. F10 пуста и в эмулятор не передаётся.
#[test]
fn native_screens_blocked_on_intro() {
    let opts = kladov_options();
    let mut m = boot_kladov();
    let (intro, game) = scene_markers();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..30 {
        m.run_frame();
    }
    assert!(m.intro_seen, "заставка Кладова не распознана");
    let mut app = App::new(m, &opts);
    app.key_event(KeyCode::F6, true, false);
    assert!(
        !app.hdmap.active,
        "F6 не должен открываться на заставке Кладова"
    );
    app.key_event(KeyCode::F10, true, false);
    assert!(
        !app.hdmap.active,
        "F10 не должен открывать карту"
    );
    app.key_event(KeyCode::F5, true, false);
    assert!(
        !app.shop.active && !app.pending_shop,
        "F5 не должен открываться на заставке Кладова"
    );
    app.key_event(KeyCode::F1, true, false);
    assert!(
        !app.flight.active,
        "F1 не должен открывать экран полёта на заставке Кладова"
    );
}

/// Сброс флага заставки по входу в `GameMain`: как только игра вошла в
/// игровой цикл, нативные экраны снова доступны.
#[test]
fn native_screens_available_after_game_main() {
    // Кладова: интро взводит флаг, вход в `GameMain` его снимает.
    let opts = kladov_options();
    let mut m = boot_kladov();
    let (intro, game) = scene_markers();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..30 {
        m.run_frame();
    }
    assert!(m.intro_seen, "сначала должны быть на заставке");
    m.note_pc(game.unwrap());
    assert!(!m.intro_seen, "вход в GameMain не снял флаг заставки");
    let mut app = App::new(m, &opts);
    app.key_event(KeyCode::F6, true, false);
    assert!(
        app.hdmap.active,
        "после старта игры F6 должен открывать карту"
    );
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active, "повторный F6 не должен закрывать карту");
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.hdmap.active, "Esc не должен закрывать карту");
    app.close_hdmap();
    assert!(!app.hdmap.active, "подготовка: карта не закрылась");
    // F10 пуста: ни открывать карту, ни уходить в эмулятор.
    app.key_event(KeyCode::F10, true, false);
    assert!(!app.hdmap.active, "F10 не должен открывать карту");
    assert_eq!(app.pending_key, None, "F10 должен быть пустой клавишей");
}

/// Проверка на живом образе Кладова: пока не нажат SPACE, флаг заставки
/// держится; после старта игры (вход в `GameMain`) снимается.
#[test]
fn kladov_intro_clears_after_space() {
    let mut m = boot_kladov();
    let (intro, game) = scene_markers();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..30 {
        m.run_frame();
    }
    assert!(m.intro_seen, "должны быть на заставке");
    m.set_key(7, 0, true); // SPACE
    let mut cleared_at = None;
    for f in 0..3000 {
        m.run_frame();
        if !m.intro_seen {
            cleared_at = Some(f);
            break;
        }
    }
    assert!(
        cleared_at.is_some(),
        "SPACE не запустил игру (флаг не снят)"
    );
}

/// Точная логика «залипающего» флага заставки.
#[test]
fn intro_flag_is_sticky() {
    let mut m = Spectrum::new(None);
    m.intro_range = Some((0x1000, 0x1010));
    m.game_marker = Some(0x2000);
    m.note_pc(0x0800);
    assert!(!m.intro_seen, "флаг не должен взводиться вне диапазонов");
    m.note_pc(0x1005);
    assert!(m.intro_seen, "адрес интро должен взводить флаг");
    m.note_pc(0x0800);
    assert!(m.intro_seen, "флаг заставки должен «залипать»");
    m.note_pc(0x2000);
    assert!(!m.intro_seen, "вход в GameMain должен снимать флаг");
    m.note_pc(0x1010);
    assert!(m.intro_seen, "верхняя граница диапазона включается");
    m.note_pc(0x1011);
    assert!(m.intro_seen, "за верхней границей флаг держится");
}

/// На заставке работает только SPACE: остальные клавиши (в т.ч. F6/F4)
/// игнорируются и в эмулятор не уходят. SPACE запускает игру родным путём.
#[test]
fn intro_accepts_only_space() {
    let opts = test_options();
    let mut m = boot();
    let (intro, game) = scene_markers();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..30 {
        m.run_frame();
    }
    assert!(m.intro_seen, "интро не распознано");
    let mut app = App::new(m, &opts);
    // Лишние клавиши на заставке ничего не делают.
    app.key_event(KeyCode::F5, true, false);
    app.key_event(KeyCode::F9, true, false);
    app.key_event(KeyCode::F6, true, false);
    app.key_event(KeyCode::F4, true, false);
    app.key_event(KeyCode::Digit1, true, false);
    app.key_event(KeyCode::KeyO, true, false);
    assert!(!app.menu, "лишние клавиши не должны открывать меню");
    assert!(!app.hdmap.active && !app.shop.active && !app.pending_shop);
    assert!(app.machine.intro_seen, "игра должна остаться на заставке");
    // Esc открывает меню паузы (в нём сохранить недоступно).
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.menu, "Esc на заставке должен открывать меню");
    app.key_event(KeyCode::Escape, true, false);
    assert!(!app.menu, "Esc должен закрывать меню");
    // SPACE запускает игру: хук переводит Z80 на ветку переинициализации,
    // она зовёт `InitGame`, печатает станцию и уходит в `GameMain`.
    native::start_game(&mut app.machine, save_layout_kladov());
    let mut cleared = false;
    for _ in 0..5000 {
        app.machine.run_frame();
        if !app.machine.intro_seen {
            cleared = true;
            break;
        }
    }
    assert!(cleared, "SPACE не запустил игру");
}

/// Готовый cold-образ ставит машину на `0x7394`, но игра должна начинаться
/// на заставке. Нативный режим станции включается только после `Space` и
/// выхода Z80 из заставки. Конфигурация сохранения ставится до запуска игры,
/// чтобы на станции можно было сразу сохраниться.
#[test]
fn cold_start_image_reaches_intro() {
    let opts = test_options();
    let machine = crate::boot::machine(&opts);
    assert_eq!(machine.cpu.pc, crate::boot::GAME_ENTRY);
    assert_eq!(machine.cpu.sp, 0x4120);
    assert_eq!(machine.cpu.i, 0xFD);
    assert_eq!(machine.cpu.ix, 0x6170);
    assert!(machine.intro_seen);
    assert!(
        machine.hooks.contains_key(&save_layout_kladov().menu_save_load),
        "конфигурация сохранения должна быть установлена до старта"
    );
}

#[test]
fn cold_start_shows_intro_and_space_enters_station() {
    let opts = test_options();
    let mut app = App::new(crate::boot::machine(&opts), &opts);
    let layout = save_layout_kladov();
    assert!(
        app.machine.hooks.contains_key(&layout.menu_save_load),
        "конфигурация сохранения должна быть установлена до старта"
    );
    assert!(
        app.machine.intro_seen,
        "холодный старт должен находиться в режиме заставки"
    );
    assert!(
        !app.station_native,
        "станция не должна захватывать управление до заставки"
    );
    assert_eq!(app.game_state().screen, Screen::Intro);

    // Без `Space` игра остаётся на заставке, сколько её ни прогоняй.
    for _ in 0..120 {
        app.machine.run_frame();
    }
    app.maybe_enter_native_station();
    app.sync_state();
    assert!(app.machine.intro_seen, "заставка самовольно закончилась");
    assert_eq!(app.game_state().screen, Screen::Intro);
    assert!(!app.station_native);

    // `Space` уводит Z80 на ветку старта; после `GameMain` станция сама
    // переходит в нативный режим.
    app.key_event(KeyCode::Space, true, false);
    let mut started = false;
    for _ in 0..5000 {
        app.machine.run_frame();
        if !app.machine.intro_seen {
            started = true;
            break;
        }
    }
    assert!(started, "`Space` не запустил игру");
    app.maybe_enter_native_station();
    assert!(
        app.pending_station_native.is_some(),
        "перед заморозкой Z80 должен быть запрос на `L`"
    );
    assert_eq!(
        app.pending_key,
        matrix_pos(KeyCode::KeyL),
        "в эмулятор должна уйти клавиша `L`"
    );
    // как кадр с `L` делает `frame()`: сначала ввод в матрицу, затем Z80
    app.forward_input();
    let (row, bit) = matrix_pos(KeyCode::KeyL).expect("L в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "`L` не дошёл до эмулятора"
    );
    app.machine.run_frame();
    app.open_pending_status();
    app.finish_pending_station_native();
    app.sync_state();
    assert!(
        app.station_native,
        "после `Space` станция должна стать нативной"
    );
    assert!(
        app.status.active || app.market.native || app.hdmap.active || app.shop.active,
        "на станции должен быть открыт нативный экран"
    );
}

/// Нативная заставка рисуется в HD-слой во всё окно: непрозрачный фон,
/// заголовок и подсказки, вращающаяся фигура. `ELITE_DUMP_SPLASH=<file>`
/// сохраняет слой в PPM для визуальной проверки.
#[test]
fn splash_overlay_renders() {
    let mut hd = display::Frame::new(256 * 5, 192 * 5);
    let font = ZX_FONT;
    let st = splash::Splash::new();
    st.draw(&mut hd, font);
    // Фон полностью непрозрачный.
    assert_eq!(hd.pixels()[0], 0xFF00_0000, "фон заставки не непрозрачный");
    // Заголовок «---- E L I T E ----» и приглашение нарисованы
    // белым цветом; лишних надписей на заставке нет.
    let white = hd.pixels().iter().filter(|&&p| p == 0xFFD7_D7D7).count();
    let grey = hd.pixels().iter().filter(|&&p| p == 0xFF90_9090).count();
    assert!(white > 1300, "надписи заставки не нарисованы: {white}");
    assert_eq!(grey, 0, "на заставке остались лишние надписи: {grey}");
    if let Ok(path) = env::var("ELITE_DUMP_SPLASH") {
        write_ppm(&path, hd.pixels(), 256 * 5, 192 * 5);
    }
}

/// Нативный кокпит: панель рисуется под заставкой (пока игра не
/// запущена). `ELITE_DUMP_COCKPIT=<file>` сохраняет заставку вместе с
/// панелью в PPM для визуальной проверки.
#[test]
fn cockpit_overlay_renders() {
    let base = env!("CARGO_MANIFEST_DIR");
    let font = ZX_FONT;
    let (w, h) = (256 * 5, 192 * 5);
    let mut hd = display::Frame::new(w, h);
    let g = cockpit::panel_geometry(w as u32, h as u32);
    // Заставка в верхней области, кокпит — вокруг неё и внизу (как в
    // игровом цикле).
    splash::Splash::new().draw_in(&mut hd, font, &g);
    cockpit::Cockpit::new().draw(
        &mut hd,
        font,
        cockpit::CockpitStyle::NORMAL,
        &cockpit::CockpitValues::for_splash(),
    );
    // Панель непрозрачна.
    for y in g.panel_y..h as i32 {
        for x in 0..w {
            assert_ne!(
                hd.pixels()[y as usize * w + x],
                0,
                "прозрачный пиксель панели ({x},{y})"
            );
        }
    }
    if let Ok(path) = env::var("ELITE_DUMP_COCKPIT") {
        std::fs::create_dir_all(format!("{base}/tmp")).unwrap();
        write_ppm(&path, hd.pixels(), w, h);
    }
}

/// Стартовая загрузка сразу включает заглушку вместо интро эмулятора.
#[test]
fn startup_save_shows_loading_overlay() {
    let mut m = boot_kladov();
    m.load_requested = true;
    let opts = test_options();
    let app = App::new(m, &opts);
    assert!(app.loading, "стартовая загрузка должна показывать LOADING");
    assert!(app.splash_emulator, "титр при загрузке не нужен");
}

/// На заставке Кладова `SPACE` запускает игру: хук на точках цикла
/// заставки уводит Z80 на ветку старта. Она сама вызывает
/// `Cmd_L_PilotInfo`, поэтому эмулятор выходит в режим капитана без
/// клавиши `L`. Нативная страница капитана открывается только после того,
/// как эмулятор действительно перешёл в режим игры.
#[test]
fn kladov_intro_space_shows_captain_page() {
    let opts = test_options();
    let mut m = boot_kladov();
    let (intro, gs) = scene_markers();
    m.intro_range = intro;
    m.game_marker = gs;
    for _ in 0..120 {
        m.run_frame();
    }
    assert!(m.intro_seen, "заставка Кладова не распознана");
    let mut app = App::new(m, &opts);
    app.key_event(KeyCode::Space, true, false);
    assert!(app.pending_status, "SPACE не запросил страницу капитана");
    let mut started = false;
    for _ in 0..300 {
        // Так же, как кадр заставки делает до и после прогона эмулятора.
        // Важно: закрытие экранов на заставке не должно сбрасывать
        // отложенный запрос — иначе нативный экран не откроется.
        if app.machine.intro_seen {
            app.close_intro_screens();
        }
        app.machine.run_frame();
        app.open_pending_status();
        if !app.machine.intro_seen {
            started = true;
            break;
        }
    }
    assert!(started, "SPACE не перевёл эмулятор в режим игры");
    assert_eq!(
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN],
        flight::Z80_SCREEN_PILOT_INFO,
        "эмулятор сам не вышел на экран капитана"
    );
    assert!(app.status.active, "нативная страница капитана не открылась");
    app.sync_state();
    assert_eq!(app.game_state().screen, Screen::PilotStatus);
    // Сам `Space` не должен дойти до игры как её собственная клавиша.
    app.apply_input();
    assert_ne!(app.machine.keyboard[7] & 1, 0, "SPACE ушёл в игру");
}

/// Стрелки на заставке: ◄/► переключают корабль, ▲/▼ в `--debug`
/// наклоняют его. Наклон работает и на автоповторе, но не в обычной
/// заставке, и ни одна стрелка не уходит в Z80.
#[test]
fn splash_arrows_control_debug_view() {
    let opts = Options {
        debug: true,
        ..test_options()
    };
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = true;
    app.sync_state();
    for _ in 0..30 {
        app.splash.tick();
    }

    let spun = app.splash.rotation();
    app.key_event(KeyCode::ArrowUp, true, false);
    let tilted = app.splash.rotation();
    assert_ne!(spun.m, tilted.m, "▲ не наклонил корабль");

    // Удержание стрелки приходит как повторные нажатия.
    app.key_event(KeyCode::ArrowDown, true, true);
    assert_ne!(
        tilted.m,
        app.splash.rotation().m,
        "автоповтор ▼ не наклонил корабль"
    );

    let intro = splash::Splash::new().rotation();
    app.key_event(KeyCode::ArrowRight, true, false);
    assert_eq!(
        intro.m,
        app.splash.rotation().m,
        "► не сбросил ракурс на стартовый"
    );
    let cycled = app.splash.rotation();
    app.key_event(KeyCode::ArrowRight, true, true);
    assert_eq!(
        cycled.m,
        app.splash.rotation().m,
        "автоповтор ► не должен переключать корабль"
    );
    for code in [
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
    ] {
        app.key_event(code, false, false);
        assert_eq!(
            kempston_bit(code).map(|bit| app.kempston[bit as usize]),
            Some(false),
            "{code:?} ушла в джойстик Z80"
        );
    }

    let plain_opts = test_options();
    let mut plain = App::new(boot(), &plain_opts);
    plain.machine.intro_seen = true;
    plain.sync_state();
    let before = plain.splash.rotation();
    plain.key_event(KeyCode::ArrowUp, true, false);
    plain.key_event(KeyCode::ArrowDown, true, true);
    assert_eq!(
        before.m,
        plain.splash.rotation().m,
        "▲/▼ не должны работать вне отладочной заставки"
    );
}

/// Кнопка ` есть и на заставке: она переключает нативный титр и родное
/// интро. Z80 продолжает играть заставку в обоих состояниях, а SPACE по-прежнему
/// запускает игру через нативные хуки.
#[test]
fn backquote_toggles_splash_and_emulator_intro() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = true;
    app.sync_state();
    assert_eq!(app.state.screen, Screen::Intro);

    app.key_event(KeyCode::Backquote, true, false);
    assert!(app.splash_emulator, "Backquote не показал интро эмулятора");
    app.sync_state();
    assert!(
        matches!(app.state.screen, Screen::Emulator(_)),
        "экран эмулятора не стал активным на заставке"
    );

    // Меню, открытое поверх родного интро, тоже снимается при возврате.
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.menu, "подготовка: меню не открылось");
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.splash_emulator, "повторный Backquote не вернул титр");
    assert!(!app.menu, "Backquote не закрыл меню на заставке");
    app.sync_state();
    assert_eq!(app.state.screen, Screen::Intro);
}
