use super::*;

/// На станции `G`/`H` показывают нативный экран `DOCKED` со звуком:
/// эмулятор остаётся замороженным, а открытый нативный экран не закрывается.
#[test]
fn g_and_h_on_station_show_native_docked() {
    let opts = test_options();
    for key in [KeyCode::KeyG, KeyCode::KeyH] {
        let mut app = App::new(boot(), &opts);
        app.machine.intro_seen = false;
        app.machine.mem[flight::Z80_IND_DANGER] = 0;
        app.key_event(KeyCode::F6, true, false);
        assert!(app.hdmap.active, "подготовка: карта не открылась");

        app.key_event(key, true, false);
        assert!(app.docked.is_active(), "{key:?} не показал заглушку DOCKED");
        assert!(app.sfx.is_playing(), "{key:?} не проиграл звук DOCKED");
        assert!(app.station_native, "{key:?} снял нативный режим станции");
        assert!(!app.station_emulator, "{key:?} включил эмулятор");
        assert!(app.hdmap.active, "{key:?} закрыл нативный экран");
        assert_eq!(app.pending_key, None, "{key:?} ушёл в эмулятор");
    }
}

/// Left Shift включает паузу Кладова в игре. Пока она активна, сервисные
/// клавиши меняют память Z80, а Space возвращает игру в обычный режим с
/// сохранёнными настройками. Замороженный эмулятор ввод не получает.
#[test]
fn left_shift_enters_kladov_pause_and_space_applies_settings() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.maybe_enter_native_station();
    assert!(app.station_native, "подготовка: станция не в нативном режиме");

    let flags0 = app.machine.mem[flight::Z80_FLAGS_SETUP];
    let scanner0 = app.machine.mem[flight::Z80_SCANNER_MODE];

    // В обычном режиме клавиши настроек настройки не меняют.
    app.key_event(KeyCode::KeyY, true, false);
    assert_eq!(app.machine.mem[flight::Z80_FLAGS_SETUP], flags0);

    app.key_event(KeyCode::ShiftLeft, true, false);
    assert!(app.pause_active, "Shift не включил паузу");
    assert_ne!(
        app.machine.mem[flight::Z80_CONTROL_KEY2] & 0x80,
        0,
        "флаг паузы не выставлен в памяти Z80"
    );
    app.apply_input();
    for (row, bits) in app.machine.keyboard.iter().enumerate() {
        assert_eq!(*bits, 0xFF, "ряд {row} получил ввод в паузе");
    }
    assert_eq!(app.pending_key, None, "пауза оставила pending_key");

    // `Y` и `L`: маска настроек и вид радара меняются сразу.
    app.key_event(KeyCode::KeyY, true, false);
    assert_eq!(
        app.machine.mem[flight::Z80_FLAGS_SETUP],
        flags0 ^ 0x20,
        "Y не переключил инверсию тангажа"
    );
    app.key_event(KeyCode::KeyL, true, false);
    assert_eq!(
        app.machine.mem[flight::Z80_SCANNER_MODE],
        scanner0 ^ 7,
        "L не переключила локатор в памяти Z80"
    );
    assert_eq!(
        app.radar_view,
        flight::z80_radar_view(&app.machine.mem),
        "нативный радар не последовал за эмулятором"
    );

    app.key_event(KeyCode::Space, true, false);
    assert!(!app.pause_active, "Space не закрыл паузу");
    assert_eq!(
        app.machine.mem[flight::Z80_CONTROL_KEY2] & 0x80,
        0,
        "Space не снял флаг паузы"
    );
    assert_eq!(
        app.machine.mem[flight::Z80_FLAGS_SETUP],
        flags0 ^ 0x20,
        "настройки потерялись при выходе из паузы"
    );
    assert_eq!(
        app.radar_view,
        flight::z80_radar_view(&app.machine.mem),
        "радар не сохранил режим после выхода из паузы"
    );
}

/// Остальные клавиши паузы повторяют таблицы `ScanKeyInPause`: маска
/// настроек, поворот лазеров и карты, компас и блок сервисных клавиш.
#[test]
fn pause_service_keys_match_kladov_tables() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.key_event(KeyCode::ShiftLeft, true, false);
    assert!(app.pause_active, "подготовка: пауза не открылась");

    let flags = flight::Z80_FLAGS_SETUP;
    app.machine.mem[flags] = 0;
    for (key, bit) in [
        (KeyCode::KeyB, 0x10),
        (KeyCode::KeyD, 0x08),
        (KeyCode::KeyF, 0x40),
        (KeyCode::KeyR, 0x04),
        (KeyCode::KeyY, 0x20),
        (KeyCode::KeyS, 0x80),
    ] {
        app.key_event(key, true, false);
        assert_eq!(app.machine.mem[flags], bit, "{key:?} не взвёл бит {bit:02X}");
        app.key_event(key, true, false);
        assert_eq!(app.machine.mem[flags], 0, "{key:?} не сбросил бит {bit:02X}");
    }

    // `K` XOR-ит станину полным FlagsSetUp, но только если её младшие
    // два бита уже ненулевые.
    app.machine.mem[flags] = 0x8C;
    app.machine.mem[flight::Z80_MAP_ROTATION] = 1;
    app.key_event(KeyCode::KeyK, true, false);
    assert_eq!(app.machine.mem[flight::Z80_MAP_ROTATION], 1 ^ 0x8C);
    app.machine.mem[flight::Z80_MAP_ROTATION] = 0;
    app.key_event(KeyCode::KeyK, true, false);
    assert_eq!(app.machine.mem[flight::Z80_MAP_ROTATION], 0);

    // `C` переключает бит 1 ячейки компаса, а не биты FlagsSetUp.
    let compass0 = app.compass_view;
    app.machine.mem[flight::Z80_COMPASS_FLAG] = 0;
    app.key_event(KeyCode::KeyC, true, false);
    assert_eq!(app.machine.mem[flight::Z80_COMPASS_FLAG], 2);
    assert_ne!(app.compass_view, compass0);

    // `A` работает только на Cobra Mk IV и меняет пары лазеров местами.
    let base = flight::Z80_LASER_MOUNTS;
    app.machine.mem[flight::Z80_COBRA_MK4] = 1;
    app.machine.mem[base..base + 4].copy_from_slice(&[1, 2, 3, 4]);
    app.key_event(KeyCode::KeyA, true, false);
    assert_eq!(&app.machine.mem[base..base + 4], &[3u8, 4, 1, 2][..]);
    app.machine.mem[flight::Z80_COBRA_MK4] = 0;
    app.machine.mem[base..base + 4].copy_from_slice(&[1, 2, 3, 4]);
    app.key_event(KeyCode::KeyA, true, false);
    assert_eq!(&app.machine.mem[base..base + 4], &[1u8, 2, 3, 4][..]);

    // `Q` записывает FlagsSetUp в блок сервисных клавиш и не выходит из паузы.
    app.machine.mem[flags] = 0x8C;
    app.key_event(KeyCode::KeyQ, true, false);
    for addr in flight::Z80_CONTROL_KEY1..flight::Z80_PRESS_KEY_SYMBOL {
        assert_eq!(app.machine.mem[addr], 0x8C, "адрес {addr:04X} не записан Q");
    }
    assert_eq!(app.machine.mem[flight::Z80_PRESS_KEY_SYMBOL], 0xFF);
    assert!(app.pause_active, "Q закрыл паузу");

    // `Space` обнуляет блок и выходит из паузы.
    app.key_event(KeyCode::Space, true, false);
    assert!(!app.pause_active);
    for addr in flight::Z80_CONTROL_KEY1..flight::Z80_PRESS_KEY_SYMBOL {
        assert_eq!(app.machine.mem[addr], 0, "адрес {addr:04X} не очищен Space");
    }
}

/// Пауза доступна не только в нативном режиме станции, но и в полёте,
/// включая экран эмулятора после `Backquote`.
#[test]
fn pause_works_in_flight() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.key_event(KeyCode::F1, true, false);
    assert!(app.flight.active, "подготовка: вид полёта не открылся");

    app.key_event(KeyCode::ShiftLeft, true, false);
    assert!(app.pause_active, "Shift не включил паузу в полёте");
    app.key_event(KeyCode::Space, true, false);
    assert!(!app.pause_active, "Space не закрыл паузу в полёте");

    app.key_event(KeyCode::Backquote, true, false);
    assert!(app.flight_emulator, "подготовка: экран эмулятора не включён");
    app.key_event(KeyCode::ShiftLeft, true, false);
    assert!(app.pause_active, "Shift не включил паузу на экране эмулятора");
    app.key_event(KeyCode::Space, true, false);
    assert!(!app.pause_active, "Space не закрыл паузу на экране эмулятора");
}

/// В нативном режиме станции эмулятор продолжает работать, но игровой ввод
/// в него не передаётся. Отложенная клавиша (например F1) может быть подана.
#[test]
fn station_native_blocks_input_but_runs_emulator() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.maybe_enter_native_station();
    assert!(app.station_native, "подготовка: станция не в нативном режиме");

    app.matrix[1][1] = true; // S
    app.kempston = [true, true, true, true];
    app.pending_key = None;

    app.apply_input();
    assert_eq!(app.machine.kempston, 0, "джойстик ушёл в эмулятор на станции");
    for (row, &bits) in app.machine.keyboard.iter().enumerate() {
        assert_eq!(bits, 0xFF, "ряд {row} клавиатуры ушёл в эмулятор на станции");
    }

    app.pending_key = Some((1, 1));
    app.forward_pending_key();
    let (row, bit) = (1usize, 1u8);
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "отложенная клавиша не дошла до Z80"
    );
}
