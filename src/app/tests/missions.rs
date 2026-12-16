use super::*;

/// Покупка на рынке отправляет original клавишу `2`; original сам
/// показывает вопрос, нативный слой рисует `Y/N` поверх рынка.
#[test]
fn market_buy_accepts_first_mission() {
    let opts = test_options();
    let mut app = App::new(docked_machine(), &opts);
    prepare_nova_trigger(&mut app);
    open_native_market(&mut app);
    assert_eq!(
        app.mission_action(),
        Some(crate::status::MissionAction::Offer)
    );
    assert_eq!(app.machine.mem[0xD06B], 7, "трюм заблокирован до согласия");

    app.key_event(KeyCode::ArrowRight, true, false);
    assert!(app.market_mission.is_some(), "сеанс миссии не начался");
    for _ in 0..40 {
        app.step_market_mission(1);
        if app.mission_prompt.is_some() {
            break;
        }
    }
    let prompt = app.mission_prompt.expect("нативный запрос миссии не показан");
    assert!(prompt.accept, "по умолчанию выбрано Y");
    assert!(!prompt.marines, "ранг 0 предлагает беженцев");
    assert!(app.market.native, "нативный рынок закрылся под диалогом");

    app.key_event(KeyCode::Enter, true, false);
    for _ in 0..40 {
        app.step_market_mission(1);
        if app.market_mission.is_none() {
            break;
        }
    }
    assert!(app.market_mission.is_none(), "сеанс миссии не завершился");
    assert!(app.mission_prompt.is_none(), "диалог не закрылся");
    app.sync_state();
    assert_eq!(app.game_state().screen, Screen::Inventory);
    assert!(
        app.inventory.is_active(),
        "нативный инвентарь не открылся после миссии"
    );
    assert_ne!(
        app.machine.mem[0xD0B0] & 0x20,
        0,
        "original не поставил бит 5 при согласии"
    );
    assert_eq!(app.machine.mem[0xD06B], 0, "трюм не очищен при посадке");
}

/// Отказ в диалоге не занимает трюм и возвращает в инвентарь.
#[test]
fn market_buy_refuses_first_mission() {
    let opts = test_options();
    let mut app = App::new(docked_machine(), &opts);
    prepare_nova_trigger(&mut app);
    open_native_market(&mut app);

    app.key_event(KeyCode::ArrowRight, true, false);
    for _ in 0..40 {
        app.step_market_mission(1);
        if app.mission_prompt.is_some() {
            break;
        }
    }
    assert!(app.mission_prompt.is_some(), "нативный запрос миссии не показан");
    app.key_event(KeyCode::ArrowRight, true, false);
    assert!(
        !app.mission_prompt.expect("диалог закрылся").accept,
        "стрелка не переключила выбор на N"
    );
    app.key_event(KeyCode::Enter, true, false);
    for _ in 0..40 {
        app.step_market_mission(1);
        if app.market_mission.is_none() {
            break;
        }
    }
    assert!(app.market_mission.is_none(), "сеанс миссии не завершился");
    assert_eq!(
        app.machine.mem[0xD0B0] & 0x20,
        0,
        "original занял трюм после отказа"
    );
    assert_eq!(app.machine.mem[0xD06B], 7, "груз пропал после отказа");
}

/// Открытие рынка с беженцами сразу отправляет original клавишу `3`;
/// original сам снимает пассажиров, печатает благодарность и вызывает
/// `SetMaxTonnage`, а нативный слой перехватывает окно.
#[test]
fn market_open_completes_first_mission() {
    let opts = test_options();
    let mut app = App::new(docked_machine(), &opts);
    prepare_nova_trigger(&mut app);
    // Следующий прыжок снял `PilotMission1`, но пассажиры ещё в трюме.
    app.machine.mem[0xD081] = 0;
    app.machine.mem[0xD0B0] = 0x21;
    // Вне зоны активных боёв `sub_7FA1` разрешает сдачу беженцев.
    app.machine.mem[0xD097] = 0;
    app.machine.invalidate_game_snapshot();
    assert_eq!(
        app.mission_action(),
        Some(crate::status::MissionAction::Unload)
    );

    open_native_market(&mut app);
    assert!(
        app.market_mission.is_some(),
        "открытие рынка не запустило сдачу беженцев"
    );
    for _ in 0..320 {
        app.step_market_mission(1);
        if app.mission_complete_prompt.is_some() {
            break;
        }
    }
    assert!(
        app.mission_complete_prompt.is_some(),
        "окно благодарности не показано"
    );

    app.key_event(KeyCode::Enter, true, false);
    for _ in 0..300 {
        app.step_market_mission(1);
        if app.market_mission.is_none() {
            break;
        }
    }
    assert!(app.market_mission.is_none(), "сеанс сдачи не завершился");
    assert!(app.mission_complete_prompt.is_none(), "окно не закрылось");
    app.sync_state();
    assert_eq!(app.game_state().screen, Screen::Inventory);
    assert_eq!(app.machine.mem[0xD081], 0, "признак миссии не снят");
    assert_eq!(app.machine.mem[0xD0B0] & 0x20, 0, "пассажиры остались в трюме");
    assert_ne!(app.machine.mem[0xD0B0] & 0x01, 0, "маркер миссии потерян");
    assert_eq!(app.machine.mem[0xD07A], 100, "камни не начислены");
    assert_ne!(
        app.machine.mem[0xD07C], 0,
        "original не восстановил свободный трюм"
    );
}

/// Открытие рынка сразу после загрузки: станция ещё инициализируется, и
/// первый `3` может потеряться. Сеанс обязан повторить импульс, а не отдать
/// сдачу нативному рынку.
#[test]
fn market_open_immediately_after_load_retries_unload() {
    let base = env!("CARGO_MANIFEST_DIR");
    let dir = format!("{base}/tmp");
    fs::create_dir_all(&dir).unwrap();
    let path = format!("{dir}/app_nova_unload_after_load.zxelite");
    let (intro, game) = scene_markers();

    // Сейв уже после доставки: `PilotMission1` снят, беженцы ещё в трюме.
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
    src.mem[0xD081] = 0;
    src.mem[0xD0B0] = 0x21;
    src.mem[0xD08F] = 0;
    src.mem[0xD097] = 0;
    native::commander_save(&mut src, &path, save_layout_kladov()).unwrap();
    let saved = std::fs::read(&path).unwrap();
    println!("saved ext offset5C={:02X}", saved[0x5C]);
    let entry = storage::entry_from_save_file(std::path::Path::new(&path)).unwrap();

    let mut m = boot_kladov();
    m.intro_range = intro;
    m.game_marker = game;
    let opts = test_options();
    let mut app = App::new(m, &opts);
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

    // Как только станция стала нативной, сразу открываем рынок — без
    // ожидания нескольких сотен кадров, за которые она «успокаивается».
    let mut opened = false;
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
            println!(
                "after-load ext={:02X} m1={:02X} m1f={:02X} war={:02X}",
                app.machine.mem[0xD0B0],
                app.machine.mem[0xD081],
                app.machine.mem[0xD0BA],
                app.machine.mem[0xD08F]
            );
            app.key_event(KeyCode::F8, true, false);
            app.machine.run_frame();
            app.finish_pending_station_native();
            opened = true;
            break;
        }
    }
    assert!(opened && app.market.native, "рынок не открылся");
    assert!(app.market_mission.is_some(), "сдача не запустилась");

    for i in 0..1500 {
        app.step_market_mission(1);
        if i % 100 == 0 || app.market_mission.is_none() {
            println!(
                "i={i} session={} step={:?} attempts={} frames={} ext={:02X} m1={:02X} action={:?} prompt={}",
                app.market_mission.is_some(),
                app.market_mission.map(|s| s.step),
                app.market_mission.map(|s| s.attempts).unwrap_or(0),
                app.market_mission.map(|s| s.frames).unwrap_or(0),
                app.machine.mem[0xD0B0],
                app.machine.mem[0xD081],
                app.mission_action(),
                app.mission_complete_prompt.is_some()
            );
        }
        if app.mission_complete_prompt.is_some() || app.market_mission.is_none() {
            break;
        }
    }
    assert!(
        app.mission_complete_prompt.is_some(),
        "окно благодарности не показано после загрузки"
    );
    assert_eq!(
        app.machine.mem[0xD0B0] & 0x20,
        0,
        "original не снял пассажиров после загрузки"
    );
    let _ = fs::remove_file(&path);
}

/// Беженцы в трюме, но миссия ещё не завершена: `PilotMission1` снимается
/// только на следующем прыжке, поэтому рынок открывается обычно.
#[test]
fn market_open_without_unload_stays_native() {
    let opts = test_options();
    let mut app = App::new(docked_machine(), &opts);
    prepare_nova_trigger(&mut app);
    app.machine.mem[0xD081] = 1;
    app.machine.mem[0xD0B0] = 0x21;
    app.machine.mem[0xD08F] = 0;
    app.machine.invalidate_game_snapshot();

    open_native_market(&mut app);
    assert!(app.market_mission.is_none(), "рынок сам начал сдачу");
    assert!(app.mission_complete_prompt.is_none());
}

/// Война ещё не началась, но original всё равно сдаёт беженцев: `sub_7FA1`
/// выходит по `ret c` с `Z = 0`, а `Cmd_3_SellProducrs` проверяет `Z`.
#[test]
fn market_open_unloads_without_targon_war() {
    let opts = test_options();
    let mut app = App::new(docked_machine(), &opts);
    prepare_nova_trigger(&mut app);
    app.machine.mem[0xD081] = 0;
    app.machine.mem[0xD0B0] = 0x21;
    app.machine.mem[0xD08F] = 0;
    app.machine.invalidate_game_snapshot();
    assert_eq!(
        app.mission_action(),
        Some(crate::status::MissionAction::Unload)
    );

    open_native_market(&mut app);
    assert!(
        app.market_mission.is_some(),
        "рынок не начал сдачу без войны"
    );
    for _ in 0..320 {
        app.step_market_mission(1);
        if app.mission_complete_prompt.is_some() {
            break;
        }
    }
    assert!(
        app.mission_complete_prompt.is_some(),
        "окно благодарности не показано без войны"
    );
    assert!(
        app.machine.mem[0xD0B0] & 0x20 == 0,
        "original не снял пассажиров без войны"
    );
}

/// Обычная сделка без миссии не запускает сеанс: рынок остаётся рабочим.
#[test]
fn market_trade_without_mission_stays_native() {
    let opts = test_options();
    let mut app = App::new(docked_machine(), &opts);
    prepare_nova_trigger(&mut app);
    app.machine.mem[0xD081] = 0;
    app.machine.mem[0xD0B0] = 0;
    app.machine.invalidate_game_snapshot();
    open_native_market(&mut app);
    assert_eq!(app.mission_action(), None);

    app.key_event(KeyCode::ArrowRight, true, false);
    assert!(app.market_mission.is_none(), "сеанс миссии начался без миссии");
    assert!(app.mission_prompt.is_none(), "рынок показал запрос миссии");
}

/// Таблица миссий не перехватывает `2` в эмуляторе станции.
#[test]
fn emulator_digit2_does_not_start_mission() {
    let opts = test_options();
    let mut app = App::new(docked_machine(), &opts);
    prepare_nova_trigger(&mut app);

    app.key_event(KeyCode::Backquote, true, false);
    assert!(app.station_emulator, "эмулятор станции не включён");
    app.machine.run_frame();
    app.key_event(KeyCode::Digit2, true, false);
    assert!(app.market_mission.is_none(), "`2` запустило сеанс миссии");
    assert!(app.mission_prompt.is_none(), "`2` показало диалог миссии");
}

/// Original может дойти до запроса `Y/N` сам: компонент отличает вопрос
/// о беженцах от ожидания клавиши после сообщения сдачи.
#[test]
fn original_prompt_is_recognized_without_native_session() {
    let opts = test_options();
    let mut app = App::new(docked_machine(), &opts);
    prepare_nova_trigger(&mut app);
    app.machine.cpu.pc = 0xE1FD;
    app.machine.mem[0xFC0D] = 0xFF;
    app.machine.cpu.sp = 0xFFF0;
    app.machine.mem[0xFFF0..0xFFF2].copy_from_slice(&0xE6D9u16.to_le_bytes());
    assert_eq!(
        app.poll_z80_mission_message(),
        Some(crate::mission::MissionMessage::RefugeeOffer { marines: false })
    );
}

/// Сообщение сдачи original не принимается за новый вопрос о миссии.
#[test]
fn completion_message_is_not_mistaken_for_mission_offer() {
    let opts = test_options();
    let mut app = App::new(docked_machine(), &opts);
    prepare_nova_trigger(&mut app);
    app.machine.mem[0x5820] = 0x0F;
    app.machine.mem[0xD081] = 0;
    // `Cmd_3_SellProducrs` уже сняла бит 5 перед печатью благодарности.
    app.machine.mem[0xD0B0] = 0x01;
    app.machine.last_message_token = 0x0F;
    app.machine.cpu.pc = 0xE1FD;
    app.machine.mem[0xFC0D] = 0xFF;
    app.machine.cpu.sp = 0xFFF0;
    app.machine.mem[0xFFF0..0xFFF2].copy_from_slice(&0xD11Au16.to_le_bytes());
    assert_eq!(
        app.poll_z80_mission_message(),
        Some(crate::mission::MissionMessage::RefugeeThanks)
    );
}

/// Захват корабля при посадке: нативный `Game Over` держит Z80 в цикле
/// ожидания, а по Enter original получает клавишу и уходит в интро.
#[test]
fn capture_waits_for_enter_and_returns_to_intro() {
    let opts = test_options();
    let mut app = App::new(docked_machine(), &opts);
    // Original уже напечатал сообщение и стоит в `loc_E1FD`; на стеке —
    // возврат в `loc_D114`, за ним возврат в `sub_728D`.
    app.machine.mem[0xFC0D] = 0xFF; // PressKeyPrnSymbol: клавиша не нажата
    app.machine.mem[0x5820] = 0x17; // красная заливка framed-сообщения
    app.machine.mem[0xD065] = 6; // PilotNumGalaxy: в тексте будет 7
    app.machine.mem[0xD0AF] = 0; // PilotMission3: пиратский вариант
    app.machine.mem[0x4110..0x4112].copy_from_slice(&0xD11Au16.to_le_bytes());
    app.machine.mem[0x4112..0x4114].copy_from_slice(&0x7298u16.to_le_bytes());
    app.machine.cpu.sp = 0x4110;
    app.machine.cpu.pc = 0xE1FD;
    app.machine.cpu.iff1 = true;
    app.machine.cpu.iff2 = true;
    app.machine.last_message_token = 0x0B;
    // Как при настоящей стыковке: нативный вид уже открыт, но `Game Over`
    // рисуется поверх него и не даёт синхронизации закрыть полёт.
    app.flight.open(0);
    app.follow_flight_screen();
    assert!(app.flight.active);

    let message = app.poll_z80_capture().expect("захват не распознан");
    assert!(app.start_z80_capture_session(message));
    let prompt = app.capture_prompt.expect("экран Game Over не открылся");
    assert!(!prompt.thargoid, "для PilotMission3 = 0 нужны пираты");
    assert_eq!(prompt.galaxy, 7, "номер галактики как в original");
    assert!(app.capture_session.is_some());

    // Пока экран на месте, Z80 стоит в цикле ожидания.
    let pc = app.machine.cpu.pc;
    assert!(!app.step_capture_session(1));
    assert_eq!(app.machine.cpu.pc, pc, "Z80 сдвинулся под Game Over");
    // Посторонняя клавиша экран не закрывает.
    app.key_event(KeyCode::KeyQ, true, false);
    assert!(!app.step_capture_session(1));
    assert_eq!(app.machine.cpu.pc, pc, "Z80 сдвинулся от посторонней клавиши");

    // Enter отдаёт в цикл `0x0D`; дальше original сам доходит до интро.
    app.key_event(KeyCode::Enter, true, false);
    let mut frames = 0;
    while app.capture_session.is_some() && frames < 1000 {
        app.step_capture_session(1);
        frames += 1;
    }
    assert_eq!(app.machine.mission_answer, 0xFF, "ответ не сброшен");
    assert!(app.capture_session.is_none(), "сеанс захвата не завершился");
    assert!(app.capture_prompt.is_none(), "экран Game Over не закрылся");
    assert!(
        app.machine.intro_seen,
        "original не ушёл в интро после подтверждения"
    );
    assert!(
        !app.flight.active,
        "нативный полёт пережил возвращение в интро"
    );
}
