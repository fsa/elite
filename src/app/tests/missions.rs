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
