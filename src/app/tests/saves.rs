use super::*;

/// Деньги в редакторе — сумма двух половин блока командира. Стрелки и
/// ввод меняют её целиком и не затирают соседние поля (`PilotRnd`, груз).
#[test]
fn save_editor_cash_uses_both_halves() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    let p = save_layout_kladov().pilot_name as usize;
    app.machine.mem[p + 18..p + 20].copy_from_slice(&327u16.to_le_bytes());
    app.machine.mem[p + 20..p + 22].copy_from_slice(&9868u16.to_le_bytes());
    app.machine.mem[p + 22] = 0xA5; // PilotRnd
    app.machine.mem[p + 23] = 0x5A; // первый товар груза

    app.save_editor_open = true;
    app.save_editor_sel = 1;
    app.key_event(KeyCode::ArrowRight, true, false);
    assert_eq!(commander_cash_tenths(&app.machine.mem, p), 3_279_878);
    assert_eq!(
        u16::from_le_bytes([app.machine.mem[p + 18], app.machine.mem[p + 19]]),
        327
    );
    assert_eq!(
        u16::from_le_bytes([app.machine.mem[p + 20], app.machine.mem[p + 21]]),
        9878
    );

    app.key_event(KeyCode::Enter, true, false);
    for digit in "2500000".bytes() {
        let key = match digit {
            b'0' => KeyCode::Digit0,
            b'1' => KeyCode::Digit1,
            b'2' => KeyCode::Digit2,
            b'3' => KeyCode::Digit3,
            b'4' => KeyCode::Digit4,
            b'5' => KeyCode::Digit5,
            b'6' => KeyCode::Digit6,
            b'7' => KeyCode::Digit7,
            b'8' => KeyCode::Digit8,
            _ => KeyCode::Digit9,
        };
        app.key_event(key, true, false);
    }
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(commander_cash_tenths(&app.machine.mem, p), 2_500_000);
    assert_eq!(
        u16::from_le_bytes([app.machine.mem[p + 18], app.machine.mem[p + 19]]),
        250
    );
    assert_eq!(
        u16::from_le_bytes([app.machine.mem[p + 20], app.machine.mem[p + 21]]),
        0
    );
    assert_eq!(app.machine.mem[p + 22], 0xA5);
    assert_eq!(app.machine.mem[p + 23], 0x5A);

    // Слишком большая сумма ограничивается максимумом двух ячеек.
    app.key_event(KeyCode::Enter, true, false);
    for _ in 0..9 {
        app.key_event(KeyCode::Digit9, true, false);
    }
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(commander_cash_tenths(&app.machine.mem, p), MAX_CASH_TENTHS);
}

/// На заставке в меню паузы доступна только загрузка: сохранение отключено.
#[test]
fn intro_menu_allows_load_but_not_save() {
    let base = env!("CARGO_MANIFEST_DIR");
    let mut opts = test_options();
    opts.save = Some(format!("{base}/tmp/test_intro_load.zxelite"));
    // Создаём минимальный файл для загрузки.
    std::fs::create_dir_all(format!("{base}/tmp")).unwrap();
    std::fs::write(&opts.save.as_ref().unwrap(), vec![0u8; 0x68]).unwrap();

    let mut m = boot_kladov();
    let (intro, game) = scene_markers();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..120 {
        m.run_frame();
    }
    let mut app = App::new(m, &opts);
    app.machine.intro_seen = true;
    app.machine.save_requested = false;
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.menu);
    // На заставке «SAVE» остаётся видимым, но недоступным: цифра 2 и
    // стрелки его пропускают.
    app.key_event(KeyCode::Digit2, true, false);
    assert_eq!(
        app.menu_sel, 0,
        "цифра 2 не должна выбирать недоступный пункт"
    );
    app.key_event(KeyCode::ArrowDown, true, false);
    assert_eq!(app.menu_sel, 2, "стрелка должна перепрыгнуть через SAVE");
    for _ in 0..2 {
        app.key_event(KeyCode::ArrowDown, true, false);
    }
    assert_eq!(
        app.menu_sel, 3,
        "выбор не должен уходить ниже последнего пункта"
    );
    app.key_event(KeyCode::Digit4, true, false);
    assert_eq!(app.menu_sel, 3);
    // Enter на затемнённом пункте ничего не делает.
    app.menu_sel = 1;
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, false, false);
    assert!(app.menu, "недоступный пункт не должен закрывать меню");
    assert!(!app.machine.save_requested, "на заставке сохранять нельзя");
    assert!(
        !app.machine.load_requested,
        "недоступный пункт не загружает"
    );
    // Загрузка по цифре 3 открывает список пилотов.
    app.key_event(KeyCode::Digit3, true, false);
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, false, false);
    assert!(
        matches!(app.save_screen, Some(storage::SaveScreen::LoadPilots(_))),
        "загрузка должна открыть список пилотов"
    );
    // Подставляем пилота и его записи, выбираем пилота -> открывается список записей.
    let data = native::commander_snapshot(&mut app.machine, save_layout_kladov());
    app.save_screen = Some(storage::SaveScreen::LoadPilots(storage::PilotList {
        groups: vec![storage::PilotGroup {
            name: "TEST".to_string(),
            entries: vec![storage::Entry {
                name: "TEST".to_string(),
                comment: String::new(),
                saved_at: 0,
                data,
            }],
        }],
        sel: 0,
        status: String::new(),
    }));
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, false, false);
    assert!(
        matches!(app.save_screen, Some(storage::SaveScreen::Load(_))),
        "выбор пилота должен открыть таблицу загрузки"
    );
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, false, false);
    assert!(app.save_screen.is_none(), "загрузка должна закрыть экран");
    assert!(app.machine.load_requested, "загрузка не запрошена");
    assert!(app.loading, "во время загрузки должна быть заглушка");
}

/// Удаление из таблицы LOAD сначала просит подтверждение: `N` и `Esc`
/// отменяют его, `Y` удаляет запись только после запроса.
#[test]
fn delete_save_asks_confirmation() {
    let catalog =
        std::env::temp_dir().join(format!("elite-delete-confirm-{}.bin", std::process::id()));
    let _ = fs::remove_file(&catalog);
    storage::set_test_catalog(Some(catalog.clone()));
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    storage::save_to_catalog(&mut app.machine, "AAAA", "FIRST", save_layout_kladov()).unwrap();
    storage::save_to_catalog(&mut app.machine, "BBBB", "SECOND", save_layout_kladov()).unwrap();
    app.open_load_list();

    // Go into pilot's load list
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, false, false);

    fn state(app: &App<'_>) -> (bool, usize) {
        match &app.save_screen {
            Some(storage::SaveScreen::Load(list)) => (list.confirm_delete, list.sel),
            _ => panic!("таблица загрузки не открыта"),
        }
    }
    assert_eq!(state(&app), (false, 0));

    app.key_event(KeyCode::Delete, true, false);
    assert_eq!(
        state(&app),
        (true, 0),
        "Delete должен только запросить подтверждение"
    );
    assert_eq!(storage::read_entries_from(&catalog).unwrap().len(), 2);

    // Пока запрос открыт, выбор и загрузка не реагируют на клавиши.
    app.key_event(KeyCode::ArrowDown, true, false);
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(state(&app), (true, 0));
    assert!(matches!(app.save_screen, Some(storage::SaveScreen::Load(_))));
    assert!(!app.machine.load_requested);

    app.key_event(KeyCode::KeyN, true, false);
    assert_eq!(state(&app), (false, 0), "N должен отменить подтверждение");
    assert_eq!(storage::read_entries_from(&catalog).unwrap().len(), 2);

    app.key_event(KeyCode::Delete, true, false);
    app.key_event(KeyCode::Escape, true, false);
    assert_eq!(state(&app), (false, 0), "Esc должен отменить подтверждение");
    assert_eq!(storage::read_entries_from(&catalog).unwrap().len(), 2);

    app.key_event(KeyCode::Delete, true, false);
    app.key_event(KeyCode::KeyY, true, false);
    assert_eq!(state(&app).0, false, "после удаления запрос должен закрыться");
    assert_eq!(storage::read_entries_from(&catalog).unwrap().len(), 1);

    storage::set_test_catalog(None);
    let _ = fs::remove_file(&catalog);
}

/// При сохранении первая строка списка создаёт новый слот: Enter по ней
/// открывает форму, а перезапись начинается только со второй строки.
#[test]
fn save_choice_new_slot_is_first_row() {
    let catalog =
        std::env::temp_dir().join(format!("elite-save-choice-{}.bin", std::process::id()));
    let _ = fs::remove_file(&catalog);
    storage::set_test_catalog(Some(catalog.clone()));
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    storage::save_to_catalog(&mut app.machine, "AAAA", "FIRST", save_layout_kladov()).unwrap();
    storage::save_to_catalog(&mut app.machine, "BBBB", "SECOND", save_layout_kladov()).unwrap();

    app.open_save_prompt();
    match &app.save_screen {
        Some(storage::SaveScreen::SaveChoice(list)) => {
            assert_eq!(list.sel, 0, "новый слот должен быть выбран первым");
            assert_eq!(list.entries.len(), 2);
        }
        _ => panic!("не открылся выбор слота сохранения"),
    }

    app.key_event(KeyCode::Enter, true, false);
    assert!(
        matches!(app.save_screen, Some(storage::SaveScreen::Save(_))),
        "Enter по первой строке должен открыть форму нового сохранения"
    );
    assert_eq!(storage::read_entries_from(&catalog).unwrap().len(), 2);

    app.key_event(KeyCode::Escape, true, false);
    app.open_save_prompt();
    app.key_event(KeyCode::ArrowDown, true, false);
    match &app.save_screen {
        Some(storage::SaveScreen::SaveChoice(list)) => {
            assert_eq!(list.sel, 1);
            assert!(!list.confirm_overwrite);
        }
        _ => panic!("выбор слота закрылся после стрелки"),
    }
    app.key_event(KeyCode::Enter, true, false);
    match &app.save_screen {
        Some(storage::SaveScreen::SaveChoice(list)) => {
            assert!(list.confirm_overwrite, "Enter по записи должен требовать перезаписи");
        }
        _ => panic!("подтверждение перезаписи закрыло экран"),
    }
    assert_eq!(storage::read_entries_from(&catalog).unwrap().len(), 2);

    // Сокращение `N` по-прежнему открывает форму нового сохранения.
    app.key_event(KeyCode::Escape, true, false);
    app.key_event(KeyCode::KeyN, true, false);
    assert!(matches!(app.save_screen, Some(storage::SaveScreen::Save(_))));

    storage::set_test_catalog(None);
    let _ = fs::remove_file(&catalog);
}

/// Esc в таблице загрузки и в выборе слота сохранения должен отменять
/// экран, не запуская загрузку/перезапись и не оставляя игру в меню.
#[test]
fn escape_cancels_load_and_save_lists() {
    let catalog =
        std::env::temp_dir().join(format!("elite-save-escape-{}.bin", std::process::id()));
    let _ = fs::remove_file(&catalog);
    storage::set_test_catalog(Some(catalog.clone()));
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    storage::save_to_catalog(&mut app.machine, "AAAA", "FIRST", save_layout_kladov()).unwrap();

    app.open_load_list();
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.save_screen.is_none(), "Esc не закрыл таблицу загрузки");
    assert!(!app.menu, "Esc оставил меню открытым");
    assert!(!app.machine.load_requested, "Esc запустил загрузку");
    assert!(!app.loading, "Esc показал заглушку загрузки");

    app.open_save_prompt();
    assert!(matches!(app.save_screen, Some(storage::SaveScreen::SaveChoice(_))));
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.save_screen.is_none(), "Esc не закрыл выбор слота");
    assert!(!app.menu, "Esc оставил меню открытым");
    assert_eq!(storage::read_entries_from(&catalog).unwrap().len(), 1);

    // В пустом каталоге сразу открывается форма: Esc должен закрыть и её.
    let _ = fs::remove_file(&catalog);
    app.open_save_prompt();
    assert!(matches!(app.save_screen, Some(storage::SaveScreen::Save(_))));
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.save_screen.is_none(), "Esc не закрыл форму сохранения");

    storage::set_test_catalog(None);
    let _ = fs::remove_file(&catalog);
}

/// Загрузка из меню с заставки доводит игру до станции, и после неё
/// клавиши снова управляют игрой, а не остаются в нативном экране.
#[test]
fn menu_load_from_intro_leaves_station_playable() {
    let base = env!("CARGO_MANIFEST_DIR");
    let dir = format!("{base}/tmp");
    fs::create_dir_all(&dir).unwrap();
    let path = format!("{dir}/app_load_intro.zxelite");

    // Готовим сохранение: стартуем и сохраняемся на станции.
    let (intro, game) = scene_markers();
    let mut src = boot_kladov();
    src.intro_range = intro;
    src.game_marker = game;
    for f in 0..900u64 {
        src.release_all_keys();
        if f >= 30 && f % 16 < 6 {
            src.set_key(7, 0, true); // SPACE
        }
        src.run_frame();
    }
    assert_eq!(src.mem[0x7104], 0, "подготовка: не на станции");
    native::commander_save(&mut src, &path, save_layout_kladov()).unwrap();

    // Свежий запуск: заставка, меню паузы, пункт «загрузить».
    let mut m = boot_kladov();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..60 {
        m.run_frame();
    }
    assert!(m.intro_seen, "подготовка: нет заставки");
    let opts = test_options();
    let mut app = App::new(m, &opts);
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.menu, "Esc не открыл меню");
    app.menu_sel = 2;
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, false, false);
    assert!(
        matches!(app.save_screen, Some(storage::SaveScreen::LoadPilots(_))),
        "меню должно открыть список пилотов"
    );
    // Берём запись из подготовленного файла и выбираем её в таблице.
    let entry = storage::entry_from_save_file(std::path::Path::new(&path)).unwrap();
    app.save_screen = Some(storage::SaveScreen::LoadPilots(storage::PilotList {
        groups: vec![storage::PilotGroup {
            name: entry.name.clone(),
            entries: vec![entry.clone()],
        }],
        sel: 0,
        status: String::new(),
    }));
    // enter pilot -> opens load list
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, false, false);
    assert!(
        matches!(app.save_screen, Some(storage::SaveScreen::Load(_))),
        "выбор пилота должен открыть таблицу загрузки"
    );
    // select entry
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, false, false);
    assert!(app.save_screen.is_none(), "загрузка должна закрыть экран");
    assert!(app.machine.load_requested, "загрузка не запрошена");
    assert!(app.loading, "во время загрузки должна быть заглушка");

    // Даём игре дойти до станции.
    for _ in 0..900u64 {
        app.machine.release_all_keys();
        app.machine.run_frame();
    }
    app.enter_native_station();
    app.sync_loading_overlay();
    assert!(!app.loading, "после загрузки заглушка должна исчезнуть");
    let _ = fs::remove_file(&path);
    assert!(!app.machine.intro_seen, "после загрузки осталась заставка");
    assert_eq!(app.machine.mem[0x7104], 0, "после загрузки не станция");
    assert_eq!(
        app.machine.mem[0x70E3], 0x0B,
        "после загрузки не станционный экран"
    );

    // Управление работает: клавиша `1` запускает вылет.
    app.key_event(KeyCode::Digit1, true, false);
    for f in 0..900u64 {
        app.apply_input();
        if f == 2 {
            app.key_event(KeyCode::Digit1, false, false);
        }
        app.machine.run_frame();
    }
    assert_ne!(
        app.machine.mem[0x7104], 0,
        "после загрузки клавиша вылета не работает"
    );
}

/// Повторная загрузка из нативного режима станции: заглушка должна сняться,
/// а Z80 — дойти до хука, не оставаясь замороженным под `LOADING`.
#[test]
fn repeated_load_from_native_station_clears_loading() {
    let base = env!("CARGO_MANIFEST_DIR");
    let dir = format!("{base}/tmp");
    fs::create_dir_all(&dir).unwrap();
    let path = format!("{dir}/app_reload_native.zxelite");
    let (intro, game) = scene_markers();
    let mut src = boot_kladov();
    src.intro_range = intro;
    src.game_marker = game;
    for f in 0..900u64 {
        src.release_all_keys();
        if f >= 30 && f % 16 < 6 {
            src.set_key(7, 0, true); // SPACE
        }
        src.run_frame();
    }
    assert_eq!(src.mem[0x7104], 0, "подготовка: не на станции");
    native::commander_save(&mut src, &path, save_layout_kladov()).unwrap();
    let entry = storage::entry_from_save_file(std::path::Path::new(&path)).unwrap();

    let mut m = boot_kladov();
    m.intro_range = intro;
    m.game_marker = game;
    let opts = test_options();
    let mut app = App::new(m, &opts);
    let list = || storage::SaveScreen::Load(storage::LoadList {
        entries: vec![entry.clone()],
        sel: 0,
        status: String::new(),
        confirm_delete: false,
        confirm_overwrite: false,
        pilot_name: None,
    });

    // Первая загрузка с заставки и возврат в нативный режим станции.
    app.save_screen = Some(list());
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, false, false);
    for _ in 0..900u64 {
        app.machine.release_all_keys();
        app.machine.run_frame();
        app.sync_loading_overlay();
    }
    assert!(!app.loading, "первая загрузка оставила заглушку");
    assert!(!app.machine.intro_seen, "после загрузки осталась заставка");
    assert_eq!(app.machine.mem[0x7104], 0, "после загрузки не станция");
    app.enter_native_station();
    assert!(app.station_native, "подготовка: нет нативной станции");

    // Повторная загрузка уже из нативного режима.
    app.save_screen = Some(list());
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, false, false);
    assert!(app.loading, "повторная загрузка не показала заглушку");
    assert!(
        !app.station_native,
        "нативный захват снят — Z80 не дойдёт до хука"
    );
    assert!(app.pending_station_native.is_none());
    // Начало кадра под заглушкой не должно снова заморозить Z80.
    app.maybe_enter_native_station();
    assert!(app.pending_station_native.is_none());

    for _ in 0..900u64 {
        app.machine.release_all_keys();
        app.machine.run_frame();
        app.maybe_enter_native_station();
        app.sync_loading_overlay();
    }
    assert!(
        !app.machine.load_requested,
        "хук повторной загрузки не сработал"
    );
    assert!(!app.loading, "заглушка повторной загрузки не снялась");
    app.maybe_enter_native_station();
    assert!(app.pending_station_native.is_some());
    app.machine.release_all_keys();
    app.machine.run_frame();
    app.finish_pending_station_native();
    assert!(app.station_native, "нативная станция не вернулась");

    let _ = fs::remove_file(&path);
}

/// Загрузка из нативного полёта: под `LOADING` не должен открываться
/// нативный вид, иначе после хука он блокирует вход в нативную станцию,
/// страницу капитана и вылет по первой же клавише `1`.
#[test]
fn load_from_native_flight_returns_to_commander_page() {
    let base = env!("CARGO_MANIFEST_DIR");
    let dir = format!("{base}/tmp");
    fs::create_dir_all(&dir).unwrap();
    let path = format!("{dir}/app_load_flight.zxelite");
    let (intro, game) = scene_markers();

    // Готовим сохранение на станции.
    let mut src = boot_kladov();
    src.intro_range = intro;
    src.game_marker = game;
    for f in 0..900u64 {
        src.release_all_keys();
        if f >= 30 && f % 16 < 6 {
            src.set_key(7, 0, true); // SPACE
        }
        src.run_frame();
    }
    assert_eq!(src.mem[0x7104], 0, "подготовка: не на станции");
    native::commander_save(&mut src, &path, save_layout_kladov()).unwrap();
    let entry = storage::entry_from_save_file(std::path::Path::new(&path)).unwrap();

    // Приложение в нативном полёте: проходим интро, вылетаем со станции
    // и ждём конца родной анимации вылета.
    let mut m = boot_kladov();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..30 {
        m.run_frame();
    }
    native::start_game(&mut m, save_layout_kladov());
    for _ in 0..1500 {
        m.run_frame();
    }
    let opts = test_options();
    let mut app = App::new(m, &opts);
    app.key_event(KeyCode::F1, true, false);
    app.forward_pending_key();
    for f in 0..5000u64 {
        app.machine.run_frame();
        app.switch_to_flight_on_transition();
        app.follow_flight_screen();
        if f == 2 {
            app.key_event(KeyCode::F1, false, false);
        }
        if !flight::z80_is_docked(&app.machine.mem)
            && !flight::z80_in_transition(&app.machine.mem)
            && !app.flight.in_animation_mode()
        {
            break;
        }
    }
    app.ensure_native_flight_in_space();
    app.sync_state();
    assert!(
        !flight::z80_is_docked(&app.machine.mem),
        "подготовка: корабль не вылетел"
    );
    assert!(app.flight.active, "подготовка: нет нативного полёта");
    assert_eq!(app.state.screen, Screen::Flight, "подготовка: нет полёта");

    // Загружаем запись из таблицы.
    app.save_screen = Some(storage::SaveScreen::Load(storage::LoadList {
        entries: vec![entry],
        sel: 0,
        status: String::new(),
        confirm_delete: false,
        confirm_overwrite: false,
        pilot_name: None,
    }));
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, false, false);
    assert!(app.loading, "загрузка не показала заглушку");
    assert!(!app.flight.active, "загрузка не закрыла нативный полёт");
    // Пока Z80 не дошёл до хука, он ещё стоит в кабине: автооткрытие
    // нативного вида здесь и создавало залипший экран полёта.
    app.ensure_native_flight_in_space();
    assert!(
        !app.flight.active,
        "под LOADING открылся нативный вид полёта"
    );

    // Повторяем шаги кадра до хука и входа в нативную станцию.
    for _ in 0..900u64 {
        app.maybe_enter_native_station();
        app.ensure_native_flight_in_space();
        app.sync_state();
        if app.loading {
            app.machine.release_all_keys();
        } else {
            app.apply_input();
        }
        app.machine.run_frame();
        app.finish_pending_station_native();
        app.sync_loading_overlay();
        if app.station_native {
            break;
        }
    }
    assert!(!app.loading, "заглушка загрузки не снялась");
    assert!(!app.machine.intro_seen, "после загрузки осталась заставка");
    assert_eq!(app.machine.mem[0x7104], 0, "после загрузки не станция");
    assert_eq!(
        app.machine.mem[0x70E3], 0x0B,
        "после загрузки не станционный экран"
    );
    assert!(!app.flight.active, "нативный полёт остался поверх станции");
    assert!(app.station_native, "нативная станция не включилась");
    assert!(app.status.active, "страница капитана не открылась");
    app.sync_state();
    assert_eq!(
        app.state.screen,
        Screen::PilotStatus,
        "после загрузки показан не экран капитана"
    );

    // Первое нажатие `1` после загрузки запускает вылет.
    app.key_event(KeyCode::Digit1, true, false);
    assert!(!app.station_native, "вылет не вернул управление эмулятору");
    assert!(app.flight.active, "нативный вид вылета не открылся");
    for f in 0..900u64 {
        app.sync_state();
        app.apply_input();
        if f == 2 {
            app.key_event(KeyCode::Digit1, false, false);
        }
        app.machine.run_frame();
    }
    assert_ne!(
        app.machine.mem[0x7104], 0,
        "вылет после загрузки не работает"
    );

    let _ = fs::remove_file(&path);
}

/// `D` на экране загрузки открывает read-only детали выбранного сохранения,
/// а `Esc` возвращает к той же таблице.
#[test]
fn details_action_opens_and_returns_to_load_list() {
    let catalog = std::env::temp_dir().join(format!(
        "elite-save-details-{}.bin",
        std::process::id()
    ));
    let _ = fs::remove_file(&catalog);
    storage::set_test_catalog(Some(catalog.clone()));
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    storage::save_to_catalog(
        &mut app.machine,
        "AAAA",
        "DETAILS",
        save_layout_kladov(),
    )
    .unwrap();

    app.open_load_list();
    // enter pilot list -> open entries list
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, false, false);
    app.key_event(KeyCode::KeyD, true, false);
    match &app.save_screen {
        Some(storage::SaveScreen::Details(details)) => {
            assert_eq!(details.entry.name, "AAAA");
            assert!(details
                .rows
                .iter()
                .any(|(label, value)| label == "Pilot Name" && value == "AAAA"));
            assert!(details.rows.iter().any(|(label, _)| label == "Rating"));
            assert!(!details.rows.is_empty());
        }
        _ => panic!("D должен открыть детали сохранения"),
    }

    app.key_event(KeyCode::Escape, true, false);
    assert!(matches!(
        app.save_screen,
        Some(storage::SaveScreen::Load(_))
    ));

    storage::set_test_catalog(None);
    let _ = fs::remove_file(&catalog);
}
