use super::*;

/// Физические клавиши раскладываются по матрице ZX Spectrum без зависимости
/// от активной раскладки: (полуряд, бит) совпадают с оригинальной схемой.
#[test]
fn matrix_map_covers_keyboard() {
    assert_eq!(matrix_pos(KeyCode::ShiftLeft), Some((0, 0)));
    assert_eq!(matrix_pos(KeyCode::KeyQ), Some((2, 0)));
    assert_eq!(matrix_pos(KeyCode::Digit1), Some((3, 0)));
    assert_eq!(matrix_pos(KeyCode::Enter), Some((6, 0)));
    assert_eq!(matrix_pos(KeyCode::Space), Some((7, 0)));
    assert_eq!(matrix_pos(KeyCode::KeyB), Some((7, 4)));
    // Вне матрицы (управление игрой) — ничего.
    assert_eq!(matrix_pos(KeyCode::ArrowUp), None);
    // F5/F9 removed from UI
    assert!(matrix_pos(KeyCode::F5).is_none());
    // Все 40 клавиш матрицы заданы и уникальны.
    assert_eq!(MATRIX_MAP.len(), 40);
    let mut seen = std::collections::HashSet::new();
    for &(code, row, bit) in MATRIX_MAP {
        assert!(
            row < 8 && bit < 5,
            "позиция вне матрицы: {code:?} ({row},{bit})"
        );
        assert!(seen.insert((row, bit)), "дубликат позиции {row},{bit}");
    }
    // Kempston: только стрелки. Огонь в оригинале — `A` в матрице ZX.
    assert_eq!(kempston_bit(KeyCode::ArrowRight), Some(0));
    assert_eq!(kempston_bit(KeyCode::ControlRight), None);
    assert_eq!(kempston_bit(KeyCode::Space), None);
}

/// `Alt+W` увеличивает множитель эмуляции, `Alt+S` уменьшает, `Alt+X`
/// включает/выключает последнее заданное значение. Без Alt те же клавиши не
/// должны менять множитель.
#[test]
fn alt_speed_hotkeys_adjust_multiplier() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    assert_eq!(app.speed_multiplier, 1);

    app.alt = true;
    app.key_event(KeyCode::KeyW, true, false);
    assert_eq!(app.speed_multiplier, 2);
    app.key_event(KeyCode::KeyW, true, false);
    assert_eq!(app.speed_multiplier, 3);

    // Автоповтор не разгоняет множитель.
    app.key_event(KeyCode::KeyW, true, true);
    assert_eq!(app.speed_multiplier, 3);

    app.key_event(KeyCode::KeyS, true, false);
    assert_eq!(app.speed_multiplier, 2);

    // Alt+X выключает и запоминает текущее значение.
    app.key_event(KeyCode::KeyX, true, false);
    assert_eq!(app.speed_multiplier, 1);

    // Повторный Alt+X возвращает последнее значение.
    app.key_event(KeyCode::KeyX, true, false);
    assert_eq!(app.speed_multiplier, 2);

    // Нижняя граница не уходит ниже x1.
    app.key_event(KeyCode::KeyS, true, false);
    app.key_event(KeyCode::KeyS, true, false);
    assert_eq!(app.speed_multiplier, 1);

    // Пока ускорение не задавали, Alt+X ничего не делает.
    let mut fresh = App::new(boot(), &opts);
    fresh.alt = true;
    fresh.key_event(KeyCode::KeyX, true, false);
    assert_eq!(fresh.speed_multiplier, 1);

    // Верхняя граница ограничена.
    for _ in 0..30 {
        app.key_event(KeyCode::KeyW, true, false);
    }
    assert_eq!(app.speed_multiplier, 10);

    // Без Alt обычные клавиши не влияют на множитель.
    app.alt = false;
    app.speed_multiplier = 1;
    app.key_event(KeyCode::KeyW, true, false);
    app.key_event(KeyCode::KeyS, true, false);
    app.key_event(KeyCode::KeyX, true, false);
    assert_eq!(app.speed_multiplier, 1);
}

/// `Alt+D` показывает и скрывает отладочную полосу; при старте её видимость
/// задаёт только `--debug`. Автоповтор не переключает полосу повторно.
#[test]
fn alt_d_toggles_debug_panel() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    assert!(!app.debug_panel);

    app.alt = true;
    app.key_event(KeyCode::KeyD, true, false);
    assert!(app.debug_panel);
    app.key_event(KeyCode::KeyD, true, true);
    assert!(app.debug_panel);
    app.key_event(KeyCode::KeyD, true, false);
    assert!(!app.debug_panel);

    // Без Alt `D` остаётся игровой клавишей и полосу не трогает.
    app.alt = false;
    app.key_event(KeyCode::KeyD, true, false);
    assert!(!app.debug_panel);

    // С `--debug` полоса видна сразу, но её можно скрыть.
    let mut debug_opts = test_options();
    debug_opts.debug = true;
    let mut debug_app = App::new(boot(), &debug_opts);
    assert!(debug_app.debug_panel);
    debug_app.alt = true;
    debug_app.key_event(KeyCode::KeyD, true, false);
    assert!(!debug_app.debug_panel);
}

/// Долгое удержание Alt+W не должно превращаться в одиночную `W` в игре:
/// автоповтор горячей клавиши поглощается, а символ `W` остаётся отжатым.
#[test]
fn alt_hotkey_repeat_does_not_leak_letter_to_matrix() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.alt = true;

    // Первое нажатие меняет множитель.
    app.key_event(KeyCode::KeyW, true, false);
    assert_eq!(app.speed_multiplier, 2);
    assert!(!app.matrix[2][1], "W must not stay pressed in ZX matrix");

    // Автоповтор при удержании Alt+W не должен ни менять множитель, ни
    // отправлять `W` в игру.
    for _ in 0..10 {
        app.key_event(KeyCode::KeyW, true, true);
    }
    assert_eq!(app.speed_multiplier, 2);
    assert!(!app.matrix[2][1], "W must not leak to ZX matrix on repeat");
}

/// За один кадр показа выполняется ровно `speed_multiplier` кадров Z80.
#[test]
fn emulation_frames_follow_speed_multiplier() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    let now = Instant::now();
    for (multiplier, expected) in [(1, 1), (2, 2), (5, 5), (10, 10)] {
        app.speed_multiplier = multiplier;
        app.last_tick = now;
        app.z80_accum = super::Z80_FRAME_TIME;
        assert_eq!(
            app.take_emulation_frames(now),
            expected,
            "множитель x{multiplier} дал неверное число кадров Z80"
        );
    }
}

/// На экране эмулятора Enter остаётся игровой клавишей: повторное
/// нажатие не поднимает нативный инвентарь. Его открывает `F10`, а кнопка
/// `` ` `` уходит в эмулятор и возвращает именно инвентарь обратно.
#[test]
fn emulator_enter_goes_to_game_and_backquote_restores_inventory() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_INVENTORY;
    app.sync_state();
    app.handoff_to_emulator();
    assert!(app.station_emulator, "подготовка: эмулятор не включён");
    let (row, bit) = matrix_pos(KeyCode::Enter).expect("Enter в матрице");

    app.key_event(KeyCode::Enter, true, false);
    assert!(!app.inventory.is_active(), "Enter открыл нативный экран");
    app.apply_input();
    assert_eq!(app.machine.keyboard[row] & (1 << bit), 0, "Enter не дошёл до Z80");
    app.key_event(KeyCode::Enter, false, false);

    app.key_event(KeyCode::Enter, true, false);
    assert!(!app.inventory.is_active(), "повторный Enter всё же открыл инвентарь");
    app.apply_input();
    assert_eq!(app.machine.keyboard[row] & (1 << bit), 0, "Enter не ушёл в игру");
    app.key_event(KeyCode::Enter, false, false);

    app.key_event(KeyCode::F10, true, false);
    assert!(app.inventory.is_active(), "F10 не открыл инвентарь из эмулятора");

    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.inventory.is_active(), "` не скрыл инвентарь");
    assert!(app.station_emulator, "` не передал управление эмулятору");
    app.key_event(KeyCode::Backquote, true, false);
    assert!(app.inventory.is_active(), "` не вернул инвентарь");
    assert!(!app.station_emulator, "` не вернул нативный режим");
}

/// На экране эмулятора полёта оригинальные клавиши всегда уходят в игру,
/// даже когда Z80 уже показывает соответствующий экран. Нативный экран
/// открывают F-клавиши, а кнопка ` возвращает последний выбор.
#[test]
fn flight_emulator_letters_go_to_game_and_fn_keys_return() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.sync_state();

    app.key_event(KeyCode::F1, true, false);
    assert!(app.flight.active, "подготовка: нативный полёт не открылся");
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.flight.active, "Backquote не скрыл нативный полёт");
    assert!(app.flight_emulator, "Backquote не включил экран эмулятора");
    app.sync_state();
    let (row, bit) = matrix_pos(KeyCode::KeyL).expect("L в матрице");

    app.key_event(KeyCode::KeyL, true, false);
    assert!(!app.status.active, "L открыл нативный экран из эмулятора");
    app.apply_input();
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "L не дошёл до эмулятора"
    );
    app.key_event(KeyCode::KeyL, false, false);

    // После перехода Z80 на экран капитана повторное L всё равно игровое.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_PILOT_INFO;
    app.sync_state();
    app.key_event(KeyCode::KeyL, true, false);
    assert!(!app.status.active, "повторный L открыл нативный экран");
    app.apply_input();
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "повторный L не дошёл до эмулятора"
    );
    app.key_event(KeyCode::KeyL, false, false);

    // F9 открывает натив сразу, а ` из эмулятора возвращает экран капитана.
    app.key_event(KeyCode::F9, true, false);
    assert!(app.status.active, "F9 не открыл нативный экран из эмулятора");
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.status.active, "` не скрыл нативный экран");
    assert!(app.flight_emulator, "` не включил экран эмулятора");
    app.key_event(KeyCode::Backquote, true, false);
    assert!(app.status.active, "` не вернул экран капитана");
    assert!(!app.flight_emulator, "` не вернул нативный режим");
}

/// На станции в режиме эмулятора оригинальные клавиши тоже идут в игру:
/// даже на экране капитана повторное `L` не забирает управление. ` по
/// возврату открывает заранее выбранный нативный экран.
#[test]
fn station_emulator_letters_go_to_game_and_backquote_restores_screen() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.sync_state();
    app.handoff_to_emulator();
    assert!(app.station_emulator, "подготовка: эмулятор не включён");
    app.sync_state();

    app.key_event(KeyCode::KeyL, true, false);
    assert!(!app.status.active, "L открыл нативный экран");
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::KeyL).expect("L в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "L не дошёл до эмулятора станции"
    );
    app.key_event(KeyCode::KeyL, false, false);

    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_PILOT_INFO;
    app.sync_state();
    app.key_event(KeyCode::KeyL, true, false);
    assert!(!app.status.active, "повторный L открыл нативный экран");
    app.apply_input();
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "повторный L не дошёл до эмулятора"
    );
    app.key_event(KeyCode::KeyL, false, false);

    // F9 возвращает управление нативному экрану сразу.
    app.key_event(KeyCode::F9, true, false);
    assert!(app.status.active, "F9 не открыл экран капитана");
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.status.active, "` не скрыл экран капитана");
    app.key_event(KeyCode::Backquote, true, false);
    assert!(app.status.active, "` не вернул экран капитана");
    assert!(app.pending_station_native.is_none());
}

/// Кнопка ` возвращает из эмулятора именно тот нативный экран, который
/// был выбран перед уходом: масштаб карты, закупку и направление вида.
#[test]
fn backquote_restores_last_native_screen() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.sync_state();

    app.key_event(KeyCode::KeyO, true, false);
    assert!(app.hdmap.active, "O не открыл карту");
    assert_eq!(app.hdmap.mode(), hdmap::MapMode::Local);
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.hdmap.active && app.station_emulator);
    app.key_event(KeyCode::Backquote, true, false);
    assert!(app.hdmap.active, "` не вернул карту");
    assert_eq!(app.hdmap.mode(), hdmap::MapMode::Local, "` сбросил масштаб карты");
    assert!(app.station_native, "` не вернул управление нативному экрану");

    app.key_event(KeyCode::F4, true, false);
    assert!(app.shop.active, "F4 не открыл закупку");
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.shop.active && app.station_emulator);
    app.key_event(KeyCode::Backquote, true, false);
    assert!(app.shop.active, "` не вернул закупку");

    app.shop.close();
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.key_event(KeyCode::F4, true, false);
    assert!(app.flight.active, "F4 не открыл вид полёта");
    assert_eq!(app.flight.view_dir, flight::ViewDir::Right);
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.flight.active && app.flight_emulator);
    app.key_event(KeyCode::Backquote, true, false);
    assert!(app.flight.active, "` не вернул вид полёта");
    assert_eq!(app.flight.view_dir, flight::ViewDir::Right, "` сбросил вид");
}

/// F10 открывает нативный инвентарь из любого режима, в том числе из
/// эмулятора; повторное нажатие не закрывает экран.
#[test]
fn f10_opens_inventory_from_emulator() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.sync_state();

    app.key_event(KeyCode::KeyP, true, false);
    assert!(app.sysinfo.active, "P не открыл данные о планете");
    app.key_event(KeyCode::Backquote, true, false);
    assert!(app.station_emulator, "подготовка: эмулятор не включён");
    app.key_event(KeyCode::F10, true, false);
    assert!(app.inventory.is_active(), "F10 не открыл инвентарь из эмулятора");
    assert_eq!(app.pending_key, None, "F10 ушёл в игру");

    app.key_event(KeyCode::F10, true, false);
    assert!(app.inventory.is_active(), "повторный F10 закрыл инвентарь");
}

/// Кнопки управления кораблём уходят в эмулятор из нативного вида полёта
/// и с экрана эмулятора в полёте. Под нативной картой Z80 продолжает
/// работать, но стрельба и движение корабля должны быть остановлены.
#[test]
fn ship_controls_reach_emulator_in_flight_views() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.sync_state();

    let (fire_row, fire_bit) = matrix_pos(KeyCode::Space).expect("Space в матрице");
    let (pitch_row, pitch_bit) = matrix_pos(KeyCode::KeyS).expect("S в матрице");

    // Нативный полёт: управление идёт в игру.
    app.key_event(KeyCode::F1, true, false);
    app.key_event(KeyCode::Space, true, false);
    app.key_event(KeyCode::KeyS, true, false);
    app.apply_input();
    assert_eq!(app.machine.keyboard[fire_row] & (1 << fire_bit), 0);
    assert_eq!(app.machine.keyboard[pitch_row] & (1 << pitch_bit), 0);
    app.key_event(KeyCode::Space, false, false);
    app.key_event(KeyCode::KeyS, false, false);

    // Экран эмулятора в полёте: управление кораблём тоже идёт в игру.
    app.key_event(KeyCode::Backquote, true, false);
    assert!(app.flight_emulator && !app.flight.active);
    app.key_event(KeyCode::Space, true, false);
    app.key_event(KeyCode::ArrowUp, true, false);
    app.apply_input();
    assert_eq!(
        app.machine.keyboard[fire_row] & (1 << fire_bit),
        0,
        "огонь не дошёл до эмулятора"
    );
    assert_ne!(app.machine.kempston, 0, "джойстик не дошёл до эмулятора");
    app.key_event(KeyCode::Space, false, false);
    app.key_event(KeyCode::ArrowUp, false, false);

    // Вернуться в нативный полёт и открыть карту поверх него: под
    // информационным экраном кнопки управления в игру не идут.
    app.key_event(KeyCode::F1, true, false);
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active, "подготовка: карта не открылась");
    app.key_event(KeyCode::Space, true, false);
    app.key_event(KeyCode::ArrowUp, true, false);
    app.apply_input();
    assert_ne!(
        app.machine.keyboard[fire_row] & (1 << fire_bit),
        0,
        "огонь ушёл в эмулятор под картой"
    );
    assert_eq!(
        app.machine.kempston, 0,
        "джойстик ушёл в эмулятор под картой"
    );
    assert!(
        app.matrix[fire_row][fire_bit as usize],
        "карта должна сама видеть удержанный Space"
    );
}

/// Кнопка огня доходит до Z80 в каждом из четырёх видов кабины: лазер может
/// стоять в любом креплении, и нативный слой не должен фильтровать ввод.
#[test]
fn fire_key_reaches_emulator_in_all_cockpit_views() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.sync_state();
    app.key_event(KeyCode::F1, true, false);

    let (fire_row, fire_bit) = matrix_pos(KeyCode::KeyA).expect("A в матрице");
    for view in [KeyCode::F1, KeyCode::F2, KeyCode::F3, KeyCode::F4] {
        app.key_event(view, true, false);
        app.key_event(KeyCode::KeyA, true, false);
        app.apply_input();
        assert_eq!(
            app.machine.keyboard[fire_row] & (1 << fire_bit),
            0,
            "огонь не дошёл до Z80 в виде {view:?}"
        );
        app.key_event(KeyCode::KeyA, false, false);
    }
}

/// На экране эмулятора в полёте кнопки управления кораблём уходят в игру,
/// как и обычные игровые клавиши.
#[test]
fn emulator_screen_passes_ship_controls_in_flight() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.sync_state();
    app.key_event(KeyCode::F1, true, false);
    app.key_event(KeyCode::Backquote, true, false);
    assert!(
        app.flight_emulator && !app.flight.active,
        "подготовка: экран эмулятора не включён"
    );
    app.sync_state();

    app.key_event(KeyCode::Space, true, false);
    app.key_event(KeyCode::ArrowUp, true, false);
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::Space).expect("Space в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "огонь не дошёл до эмулятора"
    );
    assert_ne!(app.machine.kempston, 0, "джойстик не дошёл до эмулятора");

    // Обычная игровая клавиша продолжает доходить до Z80.
    app.key_event(KeyCode::KeyL, true, false);
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::KeyL).expect("L в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "L не дошёл до эмулятора"
    );
}

/// На станции F1 отдаёт эмулятору вылет (клавиша 1), F4 открывает
/// нативную закупку, а F5 — инвентарь, без передачи клавиш Z80. F2/F3
/// остаются пустыми: их цифры не уходят в эмулятор.
#[test]
fn function_keys_send_original_number_keys() {
    let opts = test_options();
    // F1 -> 1
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.key_event(KeyCode::F1, true, false);
    assert!(!app.station_native, "F1 не передал управление эмулятору");
    assert!(app.station_emulator, "F1 не включил режим эмулятора");
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "F1 не передал игре Digit1"
    );

    // F4 — нативная закупка, без клавиши L в эмулятор.
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.key_event(KeyCode::F4, true, false);
    assert!(app.shop.active, "F4 не открыл закупку");
    assert!(app.station_native, "F4 не оставил станцию в нативном режиме");
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::KeyL).expect("L в матрице");
    assert_ne!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "F4 не должен передавать игре KeyL"
    );
    assert_eq!(app.pending_key, None, "F4 оставил отложенную клавишу");

    for fkey in [KeyCode::F2, KeyCode::F3] {
        let mut app = App::new(boot(), &opts);
        app.machine.intro_seen = false;
        app.machine.mem[flight::Z80_IND_DANGER] = 0;
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
        app.key_event(fkey, true, false);
        assert!(app.station_native, "{fkey:?} не должен отдавать управление");
        assert!(!app.station_emulator, "{fkey:?} включил эмулятор");
        app.apply_input();
        let digit = match fkey {
            KeyCode::F2 => KeyCode::Digit2,
            KeyCode::F3 => KeyCode::Digit3,
            _ => unreachable!(),
        };
        let (row, bit) = matrix_pos(digit).expect("цифра в матрице");
        assert_ne!(
            app.machine.keyboard[row] & (1 << bit),
            0,
            "{fkey:?} не должен передавать игре {digit:?}"
        );
        assert_eq!(app.pending_key, None, "{fkey:?} оставил отложенную клавишу");
    }
}

/// На нативной станции F1 с открытой карты запускает вылет и отдаёт
/// эмулятору клавишу 1. F4 переключает на нативную закупку сразу. F2/F3
/// остаются пустыми.
#[test]
fn map_function_keys_forward_original_keys() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active);
    app.key_event(KeyCode::F1, true, false);
    assert!(!app.hdmap.active, "F1 не закрыл карту");
    assert!(!app.station_native, "F1 не передал управление эмулятору");
    assert!(app.station_emulator, "F1 не включил режим эмулятора");
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "F1 на карте не передал игре клавишу 1"
    );

    // F4 закрывает карту и открывает нативную закупку без передачи L.
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active);
    app.key_event(KeyCode::F4, true, false);
    assert!(!app.hdmap.active, "F4 не закрыл карту");
    assert!(app.shop.active, "F4 не открыл закупку");
    assert!(app.station_native, "F4 не оставил нативный режим");
    assert_eq!(app.pending_key, None, "F4 передал клавишу эмулятору");

    // F2/F3 на станции не передают цифры; открытая карта при этом
    // остаётся — эти клавиши здесь просто не реализованы.
    for fkey in [KeyCode::F2, KeyCode::F3] {
        let mut app = App::new(boot(), &opts);
        app.machine.intro_seen = false;
        app.machine.mem[flight::Z80_IND_DANGER] = 0;
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
        app.key_event(KeyCode::F6, true, false);
        assert!(app.hdmap.active);
        app.key_event(fkey, true, false);
        assert!(app.hdmap.active, "{fkey:?} закрыл карту");
        assert!(app.station_native, "{fkey:?} отдал управление эмулятору");
        app.apply_input();
        let digit = match fkey {
            KeyCode::F2 => KeyCode::Digit2,
            KeyCode::F3 => KeyCode::Digit3,
            _ => unreachable!(),
        };
        let (row, bit) = matrix_pos(digit).expect("цифра в матрице");
        assert_ne!(
            app.machine.keyboard[row] & (1 << bit),
            0,
            "{fkey:?} на карте не должен передавать игре {digit:?}"
        );
    }
}

/// Под картой посторонние клавиши не должны закрывать её и уходить в Z80:
/// эмулятор продолжает полёт, но все нажатия принадлежат нативному экрану.
#[test]
fn map_keeps_foreign_and_control_keys_out_of_emulator_in_flight() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.key_event(KeyCode::F1, true, false);
    assert!(app.flight.active, "подготовка: полёт не открылся");
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active, "подготовка: карта не открылась");

    for code in [KeyCode::KeyT, KeyCode::KeyF, KeyCode::Digit9, KeyCode::KeyQ] {
        app.key_event(code, true, false);
        assert!(app.hdmap.active, "{code:?} закрыл карту");
        assert_eq!(app.pending_key, None, "{code:?} оставил отложенную клавишу");
        app.apply_input();
        let (row, bit) = matrix_pos(code).expect("клавиша в матрице");
        assert_ne!(
            app.machine.keyboard[row] & (1 << bit),
            0,
            "{code:?} ушёл в эмулятор под картой"
        );
        app.key_event(code, false, false);
    }

    // Управление картой работает, но тоже не протекает в эмулятор.
    for code in [KeyCode::KeyD, KeyCode::KeyB] {
        app.key_event(code, true, false);
        assert!(app.hdmap.active, "{code:?} закрыл карту");
        app.apply_input();
        let (row, bit) = matrix_pos(code).expect("клавиша в матрице");
        assert_ne!(
            app.machine.keyboard[row] & (1 << bit),
            0,
            "{code:?} ушёл в эмулятор под картой"
        );
        app.key_event(code, false, false);
    }
    app.key_event(KeyCode::ArrowRight, true, false);
    assert!(app.kempston[0], "стрелка должна двигать курсор карты");
    app.apply_input();
    assert_eq!(app.machine.kempston, 0, "стрелка ушла в джойстик Z80");
    app.key_event(KeyCode::ArrowRight, false, false);

    // Enter на карте открывает инвентарь, а не выбирает планету. Нажатие
    // тоже не должно уходить в Z80.
    app.key_event(KeyCode::Enter, true, false);
    assert!(!app.hdmap.active, "Enter не закрыл карту");
    assert!(app.inventory.is_active(), "Enter не открыл инвентарь");
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::Enter).expect("Enter в матрице");
    assert_ne!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "Enter ушёл в эмулятор с карты"
    );
    app.key_event(KeyCode::Enter, false, false);
}

/// На станции в режиме эмулятора стрелки двигают курсор родной карты.
/// Оригинал читает направление из матрицы (`N`/`M`/`X`/`S`), поэтому
/// стрелки дублируются в неё, но в Kempston на станции не уходят.
#[test]
fn station_emulator_arrows_move_z80_map_cursor() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.close_status();
    app.sync_state();
    app.handoff_to_emulator();
    assert!(app.station_emulator, "подготовка: эмулятор не активен");

    // Z80 показывает карту галактики.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_GALAXY_MAP;
    let (m_row, m_bit) = matrix_pos(KeyCode::KeyM).expect("M в матрице");
    app.key_event(KeyCode::ArrowRight, true, false);
    app.apply_input();
    assert_eq!(
        app.machine.keyboard[m_row] & (1 << m_bit),
        0,
        "стрелка вправо не нажала M для курсора карты"
    );
    assert_ne!(
        app.machine.kempston & 0x01,
        0,
        "на экране эмулятора Kempston должен уходить игре"
    );

    app.key_event(KeyCode::ArrowRight, false, false);
    app.apply_input();
    assert_ne!(
        app.machine.keyboard[m_row] & (1 << m_bit),
        0,
        "M осталась зажатой после отпускания стрелки"
    );

    // Прямые клавиши оригинала тоже доходят до курсора: на локальной
    // карте `N` — это движение влево.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_LOCAL_MAP;
    let (n_row, n_bit) = matrix_pos(KeyCode::KeyN).expect("N в матрице");
    app.key_event(KeyCode::KeyN, true, false);
    app.apply_input();
    assert_eq!(
        app.machine.keyboard[n_row] & (1 << n_bit),
        0,
        "N не дошла до курсора локальной карты"
    );
    app.key_event(KeyCode::KeyN, false, false);

    // Вне карты на экране эмулятора в Z80 уходят все клавиши матрицы,
    // включая управление кораблём, и Kempston. Экраны оригинала сами
    // решают, что из этого использовать.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_PILOT_INFO;
    let (s_row, s_bit) = matrix_pos(KeyCode::KeyS).expect("S в матрице");
    app.key_event(KeyCode::KeyS, true, false);
    app.apply_input();
    assert_eq!(
        app.machine.keyboard[s_row] & (1 << s_bit),
        0,
        "S не дошла до Z80 на экране эмулятора"
    );
    app.key_event(KeyCode::KeyS, false, false);

    app.key_event(KeyCode::ArrowRight, true, false);
    app.apply_input();
    assert_ne!(
        app.machine.kempston & 0x01,
        0,
        "вне карты Kempston всё равно должен уходить игре"
    );
    assert_ne!(
        app.machine.keyboard[m_row] & (1 << m_bit),
        0,
        "стрелка нажала M вне карты"
    );
}

/// Под экраном полёта эмулятор продолжает работать, поэтому ввод
/// обязательно должен доходить до Z80-игры (иначе полёт «зависает»).
#[test]
fn flight_forwards_input_to_emulator() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.sync_state();
    app.key_event(KeyCode::F1, true, false);
    assert!(app.flight.active);
    // S — тангаж вверх в матрице (полуряд 1, бит 1).
    app.key_event(KeyCode::KeyS, true, false);
    app.forward_input();
    assert_eq!(
        app.machine.keyboard[1] & 0x02,
        0,
        "клавиша не дошла до эмулятора"
    );
    // Отпускание обязано снять клавишу.
    app.key_event(KeyCode::KeyS, false, false);
    app.forward_input();
    assert_eq!(app.machine.keyboard[1] & 0x02, 0x02);
    // Джойстик тоже передаётся.
    app.key_event(KeyCode::ArrowUp, true, false);
    app.forward_input();
    assert_eq!(app.machine.kempston & 0x08, 0x08, "Kempston не дошёл");
}

/// В нативном режиме станции оригинальные клавиши открывают нативные
/// экраны, а единственный выход в эмулятор — `Backquote`. Клавиши вне
/// станционного списка не попадают в замороженный Z80, а управление
/// нативных экранов продолжает работать локально.
#[test]
fn station_keys_open_native_screens_and_backquote_leaves_emulator() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;

    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active);
    assert!(app.station_native);

    // `T` — игровая клавиша вне станционного списка: в нативном режиме
    // она не должна закрывать карту или уходить в эмулятор.
    app.key_event(KeyCode::KeyT, true, false);
    assert!(app.hdmap.active, "не-станционная клавиша закрыла карту");
    assert!(app.station_native, "не-станционная клавиша отдала управление");
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::KeyT).expect("T в матрице");
    assert_ne!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "не-станционная клавиша ушла в замороженный эмулятор"
    );
    app.key_event(KeyCode::KeyT, false, false);

    // Управляющие клавиши карты продолжают работать.
    app.key_event(KeyCode::ArrowRight, true, false);
    assert!(app.hdmap.active, "стрелка не должна закрывать карту");
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.menu, "Esc должен открывать меню");
    assert!(app.hdmap.active, "Esc не должен закрывать карту");
    app.key_event(KeyCode::Escape, true, false);
    app.key_event(KeyCode::Space, true, false);
    assert!(
        app.hdmap.active,
        "Space должен листать карту, а не закрывать"
    );
    app.key_event(KeyCode::Space, true, true);
    assert!(
        app.hdmap.active,
        "автоповтор Space не должен закрывать карту"
    );

    // `L` — нативная альтернатива экрана капитана: карта закрывается,
    // управление остаётся у нативного режима станции.
    app.key_event(KeyCode::KeyL, true, false);
    assert!(!app.hdmap.active, "L не закрыл карту");
    assert!(app.status.active, "L не открыл экран капитана");
    assert!(app.station_native, "L отдал управление эмулятору");
    assert!(!app.station_emulator, "L включил эмулятор");
    assert_eq!(app.pending_key, None, "L оставил отложенную клавишу");

    // `O` — тот же нативный экран карты в детальном масштабе.
    app.key_event(KeyCode::KeyO, true, false);
    assert!(app.hdmap.active, "O не открыл карту");
    assert!(!app.status.active, "O не закрыл экран капитана");
    assert_eq!(app.hdmap.mode(), hdmap::MapMode::Local);
    assert!(app.station_native, "O отдал управление эмулятору");

    // `Backquote` — единственный выход: все нативные экраны закрываются,
    // эмулятор снимается с паузы без единой игровой клавиши.
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.hdmap.active, "Backquote не закрыл карту");
    assert!(!app.station_native, "Backquote не снял нативный режим");
    assert!(app.station_emulator, "Backquote не включил эмулятор");
    assert_eq!(app.pending_key, None, "Backquote отправил клавишу в игру");
}

/// ` снимает паузу Кладова, меню Esc и редактор сейва: все они держат Z80
/// замороженным, поэтому выход в эмулятор должен закрывать и их.
#[test]
fn backquote_leaves_pause_menu_and_save_editor() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.sync_state();

    app.enter_pause();
    assert!(app.pause_active);
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.pause_active, "Backquote не снял паузу");
    assert!(app.station_emulator || app.flight_emulator);

    app.menu = true;
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.menu, "Backquote не закрыл меню");

    app.save_editor_open = true;
    app.save_editor_editing = true;
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.save_editor_open, "Backquote не закрыл редактор");
    assert!(!app.save_editor_editing, "редактор остался в режиме ввода");

    app.docked.show();
    assert!(app.docked.is_active());
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.docked.is_active(), "Backquote не закрыл DOCKED");

    app.open_hdmap();
    assert!(app.hdmap.active, "подготовка: карта не открылась");
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.hdmap.active, "Backquote не закрыл карту");
}

/// Открытие нативного экрана из эмулятора сначала посылает оригиналу `L`.
/// Только после этого Z80 замораживается, а только что открытый экран
/// остаётся активным.
#[test]
fn opening_native_station_screen_sends_l_first() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    // Имитируем режим покупки: `L` должен вывести оригинал отсюда.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 4;
    app.handoff_to_emulator();
    assert!(app.station_emulator);
    assert!(!app.station_native);

    app.key_event(KeyCode::F8, true, false);
    assert!(app.market.native, "F8 не открыл нативный рынок");
    assert!(
        !app.station_native,
        "нативный режим не должен замораживать Z80 до `L`"
    );
    assert!(app.pending_station_native.is_some());
    assert_eq!(
        app.pending_key,
        matrix_pos(KeyCode::KeyL),
        "в эмулятор должна уйти клавиша `L`"
    );

    app.forward_input();
    let (row, bit) = matrix_pos(KeyCode::KeyL).expect("L в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "`L` не дошёл до эмулятора"
    );
    app.machine.run_frame();
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_PILOT_INFO;
    // Пока `L` не обработан, смена экрана Z80 не должна закрыть экран.
    app.follow_native_screens();
    assert!(app.market.native, "рынок закрылся до входа в нативный режим");

    app.finish_pending_station_native();
    assert!(app.station_native, "нативный режим не включился после `L`");
    assert!(!app.station_emulator);
    assert!(app.market.native, "вход в станцию закрыл открытый экран");
    assert_eq!(app.pending_key, None);
}

/// Оригинальные станционные цифры и буквы открывают те же нативные
/// экраны, что и F-клавиши, и не передают ничего в эмулятор.
#[test]
fn station_keys_map_to_native_screens() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;

    for code in [KeyCode::Digit2, KeyCode::Digit3, KeyCode::KeyK] {
        app.key_event(code, true, false);
        assert!(app.market.native, "{code:?} не открыл рынок");
        assert!(app.station_native, "{code:?} отдал управление эмулятору");
        assert_eq!(app.pending_key, None, "{code:?} отправил клавишу в игру");
        app.key_event(code, false, false);
    }

    app.key_event(KeyCode::Digit4, true, false);
    assert!(app.shop.active, "4 не открыл закупку");
    assert!(!app.market.native, "4 не закрыл рынок");
    assert!(app.station_native, "4 отдал управление эмулятору");
    app.key_event(KeyCode::Digit4, false, false);

    app.key_event(KeyCode::KeyP, true, false);
    assert!(app.sysinfo.active, "P не открыл данные о планете");
    assert!(!app.shop.active, "P не закрыл закупку");
    app.key_event(KeyCode::KeyP, false, false);

    app.key_event(KeyCode::KeyI, true, false);
    assert!(app.hdmap.active, "I не открыл карту");
    assert_eq!(app.hdmap.mode(), hdmap::MapMode::Galaxy);
    assert!(!app.sysinfo.active, "I не закрыл данные о планете");
    app.key_event(KeyCode::KeyI, false, false);

    app.key_event(KeyCode::KeyO, true, false);
    assert_eq!(
        app.hdmap.mode(),
        hdmap::MapMode::Local,
        "O не переключил масштаб карты"
    );
    app.key_event(KeyCode::KeyO, false, false);

    // `Left Ctrl` — родная клавиша паузы: открывается нативное меню.
    app.key_event(KeyCode::ControlLeft, true, false);
    assert!(app.menu, "Left Ctrl не открыл меню паузы");
    assert!(app.station_native, "Left Ctrl отдал управление эмулятору");
    app.key_event(KeyCode::Escape, true, false);
    assert!(!app.menu, "Esc не закрыл меню");
}

/// Right Shift сохраняет блок командира нативно: эмулятор остаётся
/// замороженным, а файл появляется без передачи клавиши в Z80.
#[test]
fn right_shift_saves_natively_on_station() {
    let catalog =
        std::env::temp_dir().join(format!("elite-station-catalog-{}.bin", std::process::id()));
    let _ = fs::remove_file(&catalog);
    storage::set_test_catalog(Some(catalog.clone()));
    let opts = test_options();

    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.maybe_enter_native_station();
    assert!(
        app.station_native,
        "подготовка: станция не в нативном режиме"
    );

    app.state.system = "Lave".to_string();
    app.key_event(KeyCode::ShiftRight, true, false);
    let comment = match &app.save_screen {
        Some(storage::SaveScreen::Save(prompt)) => prompt.comment.clone(),
        _ => panic!("Right Shift не открыл приглашение сохранения"),
    };
    assert_eq!(comment, "Lave", "в комментарий не подставлена планета");
    // Подтверждаем имя и подставленный комментарий — запись идёт в каталог.
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, true, false);
    assert!(catalog.exists(), "Right Shift не создал запись в каталоге");
    let entries = storage::read_entries_from(&catalog).unwrap();
    assert_eq!(entries.len(), 1, "в каталоге не одна запись");
    assert_eq!(entries[0].comment, "Lave", "планета не попала в запись");
    assert!(app.station_native, "Right Shift отдал управление эмулятору");
    assert!(!app.station_emulator, "Right Shift включил эмулятор");
    assert_eq!(app.pending_key, None, "Right Shift отправил клавишу в игру");
    storage::set_test_catalog(None);
    let _ = fs::remove_file(&catalog);
}

/// Отладочный чит Alt+A восполняет щиты и энергию, но не посылает `A` в
/// игру: иначе корабль выстрелил бы лазером. Вне `--debug` комбинация
/// остаётся обычной клавишей.
#[test]
fn debug_alt_a_refills_energy_without_shooting() {
    let opts = Options {
        debug: true,
        ..test_options()
    };
    let mut app = App::new(boot(), &opts);
    let l = cockpit::KLADOV_COCKPIT;
    for addr in [
        l.shield_front,
        l.shield_rear,
        l.shield_unit1,
        l.shield_unit1 + 2,
        l.shield_unit1 + 4,
        l.shield_unit1 + 6,
    ] {
        app.machine.mem[addr as usize] = 1;
    }
    app.machine.mem[0x9CA3] = 0x40;
    app.machine.mem[0x9CA4] = 0x40;
    app.alt = true;

    app.key_event(KeyCode::KeyA, true, false);
    for addr in [
        l.shield_front,
        l.shield_rear,
        l.shield_unit1,
        l.shield_unit1 + 2,
        l.shield_unit1 + 4,
        l.shield_unit1 + 6,
    ] {
        assert_eq!(app.machine.mem[addr as usize], 0xA0, "шкала {addr:#06X} не полная");
    }
    assert_eq!(app.machine.mem[0x9CA3], 0);
    assert_eq!(app.machine.mem[0x9CA4], 0);
    let (row, bit) = matrix_pos(KeyCode::KeyA).unwrap();
    assert!(!app.matrix[row][bit as usize], "A ушла в матрицу Z80");

    let plain_opts = test_options();
    let mut plain = App::new(boot(), &plain_opts);
    plain.machine.mem[l.shield_front as usize] = 1;
    plain.alt = true;
    plain.key_event(KeyCode::KeyA, true, false);
    assert_eq!(plain.machine.mem[l.shield_front as usize], 1, "чит сработал без --debug");
}
