use super::*;

/// F8 включает нативный экран цен; на станции стрелки выбирают товар,
/// `→` покупает, `←` продаёт, а сами стрелки в игру не уходят.
#[test]
fn f8_market_trades_with_arrows() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    assert_eq!(app.game_state().system, "Lave");
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_MARKET;

    let market_layout = market::KLADOV_MARKET;
    let p = market_layout.pilot as usize;
    let price_addr = market_layout.prices;
    app.machine.mem[price_addr] = 40;
    app.machine.mem[price_addr + 1] = 0;
    app.machine.mem[market_layout.quantities] = 2;
    app.machine.mem[p + 40] = 10; // PilotFreeCargo
    app.machine.mem[p + 20..p + 22].copy_from_slice(&1000u16.to_le_bytes()); // cash1
    app.machine.mem[p + 18..p + 20].copy_from_slice(&0u16.to_le_bytes()); // cash2

    app.key_event(KeyCode::F8, true, false);
    assert!(app.market.native, "F8 не открыл рынок");
    app.key_event(KeyCode::ArrowRight, true, false);
    assert_eq!(app.machine.mem[market_layout.quantities], 1);
    assert_eq!(app.machine.mem[p + 23], 1); // Food в трюме
    assert_eq!(app.machine.mem[p + 40], 9);
    assert_eq!(
        u16::from_le_bytes([app.machine.mem[p + 20], app.machine.mem[p + 21]]),
        960
    );
    app.key_event(KeyCode::ArrowLeft, true, false);
    assert_eq!(app.machine.mem[market_layout.quantities], 2);
    assert_eq!(app.machine.mem[p + 23], 0);
    assert_eq!(app.machine.mem[p + 40], 10);
    assert_eq!(
        u16::from_le_bytes([app.machine.mem[p + 20], app.machine.mem[p + 21]]),
        1000
    );

    // Стрелки остаются на экране рынка и не попадают в Kempston.
    app.key_event(KeyCode::ArrowDown, true, false);
    app.apply_input();
    assert_eq!(app.machine.kempston, 0);
}

/// Продажа Minerals при живой минеральной жизни идёт через отдельный диалог:
/// `←` открывает его, `↑`/`↓` выбирают пункт, `←`/`→` меняют количество только
/// на пункте количества, `Enter` подтверждает, `Esc` отменяет.
#[test]
fn f8_mineral_life_sale_uses_quantity_dialog() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_MARKET;

    let layout = market::KLADOV_MARKET;
    let p = layout.pilot as usize;
    let minerals = p + 23 + 12; // PilotCargo + индекс Minerals
    let minerals_stock = layout.quantities + 12;
    app.machine.mem[minerals] = 7;
    app.machine.mem[minerals_stock] = 2;
    app.machine.mem[p + 51] = 7; // PilotMineralLife
    app.machine.mem[p + 40] = 0; // PilotFreeCargo
    app.machine.mem[p + 20..p + 22].copy_from_slice(&1000u16.to_le_bytes());
    app.machine.mem[p + 18..p + 20].copy_from_slice(&0u16.to_le_bytes());

    app.key_event(KeyCode::F8, true, false);
    assert!(app.market.native, "F8 не открыл рынок");
    app.market.move_selection(12);

    app.key_event(KeyCode::ArrowLeft, true, false);
    assert!(app.market.mineral_sale_open(), "← не открыл диалог");
    assert_eq!(app.market.mineral_sale().unwrap().amount, 0);
    assert_eq!(
        app.market.mineral_sale().unwrap().selection,
        market::MineralSaleSelection::Amount
    );
    assert_eq!(app.machine.mem[minerals], 7, "минералы продались сразу");

    // 0 → 3 → 4, затем вправо 4 → 3 → 0: ничего не продаём.
    app.key_event(KeyCode::ArrowLeft, true, false);
    app.key_event(KeyCode::ArrowLeft, true, false);
    assert_eq!(app.market.mineral_sale().unwrap().amount, 4);
    app.key_event(KeyCode::ArrowRight, true, false);
    assert_eq!(app.market.mineral_sale().unwrap().amount, 3);
    app.key_event(KeyCode::ArrowRight, true, false);
    assert_eq!(app.market.mineral_sale().unwrap().amount, 0);

    // Удержание влево останавливается, когда остаётся три тонны.
    app.key_event(KeyCode::ArrowLeft, true, false);
    app.key_event(KeyCode::ArrowLeft, true, true);
    assert_eq!(app.market.mineral_sale().unwrap().amount, 4);
    app.key_event(KeyCode::ArrowLeft, true, true);
    assert_eq!(app.market.mineral_sale().unwrap().amount, 4);

    // На пункте Sell стрелки влево/вправо количество не меняют.
    app.key_event(KeyCode::ArrowDown, true, false);
    assert_eq!(
        app.market.mineral_sale().unwrap().selection,
        market::MineralSaleSelection::Sell
    );
    app.key_event(KeyCode::ArrowLeft, true, false);
    assert_eq!(app.market.mineral_sale().unwrap().amount, 4);
    app.key_event(KeyCode::ArrowUp, true, false);

    // Отпустили и нажали снова — продаётся вся колония.
    app.key_event(KeyCode::ArrowLeft, true, false);
    assert_eq!(app.market.mineral_sale().unwrap().amount, 7);
    // На пункте количества Enter ничего не делает.
    app.key_event(KeyCode::Enter, true, false);
    assert!(app.market.mineral_sale_open());

    // Отмена нижним пунктом не меняет трюм и деньги.
    app.key_event(KeyCode::ArrowDown, true, false);
    app.key_event(KeyCode::ArrowDown, true, false);
    assert_eq!(
        app.market.mineral_sale().unwrap().selection,
        market::MineralSaleSelection::Cancel
    );
    app.key_event(KeyCode::Enter, true, false);
    assert!(
        !app.market.mineral_sale_open(),
        "Cancel sale не закрыл диалог"
    );
    assert_eq!(app.machine.mem[minerals], 7);
    assert_eq!(
        u16::from_le_bytes([app.machine.mem[p + 20], app.machine.mem[p + 21]]),
        1000
    );

    // Повторно: ← открывает, удержание останавливается на 4, новое нажатие
    // даёт 7, Enter на пункте Sell продаёт всю колонию.
    app.key_event(KeyCode::ArrowLeft, true, false);
    app.key_event(KeyCode::ArrowLeft, true, false);
    app.key_event(KeyCode::ArrowLeft, true, true);
    app.key_event(KeyCode::ArrowLeft, true, true);
    assert_eq!(app.market.mineral_sale().unwrap().amount, 4);
    app.key_event(KeyCode::ArrowLeft, true, false);
    assert_eq!(app.market.mineral_sale().unwrap().amount, 7);
    app.key_event(KeyCode::ArrowDown, true, false);
    app.key_event(KeyCode::Enter, true, false);
    assert!(!app.market.mineral_sale_open());
    assert_eq!(app.machine.mem[minerals], 0);
    assert_eq!(app.machine.mem[p + 40], 7);
    assert_eq!(app.machine.mem[p + 51], 0xFF);
    // Проданная Mineral Life исчезает, не пополняя склад станции.
    assert_eq!(app.machine.mem[minerals_stock], 2);
    let cash = 1000u32 + 7 * 10_000;
    assert_eq!(
        u16::from_le_bytes([app.machine.mem[p + 20], app.machine.mem[p + 21]]),
        (cash % 10_000) as u16
    );
    assert_eq!(
        u16::from_le_bytes([app.machine.mem[p + 18], app.machine.mem[p + 19]]),
        (cash / 10_000) as u16
    );
}

/// В полёте F8 показывает цены нативно поверх симуляции, но стрелки не
/// торгуют: экран остаётся только для просмотра, а ввод уходит эмулятору.
#[test]
fn f8_market_in_flight_is_read_only() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0; // вид из кабины

    let market_layout = market::KLADOV_MARKET;
    let p = market_layout.pilot as usize;
    app.machine.mem[market_layout.prices] = 40;
    app.machine.mem[market_layout.quantities] = 2;
    app.machine.mem[p + 40] = 10;
    app.machine.mem[p + 20..p + 22].copy_from_slice(&1000u16.to_le_bytes());

    app.key_event(KeyCode::F8, true, false);
    assert!(app.market.native, "F8 не открыл рынок в полёте");
    assert!(
        !app.pending_market,
        "F8 в полёте не должен переключать экран Z80"
    );
    assert_eq!(app.pending_key, None, "F8 в полёте не должен отдавать K эмулятору");

    app.key_event(KeyCode::ArrowRight, true, false);
    assert_eq!(app.machine.mem[market_layout.quantities], 2);
    assert_eq!(app.machine.mem[p + 23], 0);
    assert_eq!(app.machine.mem[p + 40], 10);
    assert_eq!(
        u16::from_le_bytes([app.machine.mem[p + 20], app.machine.mem[p + 21]]),
        1000
    );

    // Под нативным экраном цен стрелка — это управление кораблём, и в
    // эмулятор она не уходит.
    app.apply_input();
    assert_eq!(app.machine.kempston, 0, "стрелка дошла до эмулятора");
}

/// F4 — нативный экран закупки оборудования на станции. Экран открывается
/// сразу и не отправляет эмулятору ни `4`, ни `L`: все данные и покупки
/// уже нативные. Выход по F4 и Esc запрещён; F5 теперь открывает инвентарь.
#[test]
fn f4_opens_equip_shop_without_f4_or_esc_exit() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    assert!(!app.shop.active);
    app.key_event(KeyCode::F4, true, false);
    assert!(app.shop.active, "F4 не открыл закупку сразу");
    assert!(app.station_native, "закупка не забрала управление");
    assert!(!app.pending_shop, "F4 оставил отложенную закупку");
    assert_eq!(app.pending_key, None, "F4 отправил клавишу в эмулятор");
    assert!(!app.hdmap.active, "карта галактики не должна открыться");
    // Экран снял данные живого командира.
    let p = equip::KLADOV_SHOP.pilot as usize;
    let cash = u16::from_le_bytes([app.machine.mem[p + 18], app.machine.mem[p + 19]]) as u32
        * 10000
        + u16::from_le_bytes([app.machine.mem[p + 20], app.machine.mem[p + 21]]) as u32;
    assert_eq!(app.shop.cash_tenths(), cash, "деньги не из памяти игры");
    // Пока экран открыт, ввод не попадает в эмулятор.
    app.apply_input();
    assert_eq!(app.machine.kempston, 0, "ввод не должен уходить в игру");
    // Стрелка двигает выбор списка, а не корабль.
    app.key_event(KeyCode::ArrowDown, true, false);

    // Esc открывает меню паузы, но не закрывает закупку.
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.menu, "Esc не открыл меню паузы");
    assert!(app.shop.active, "Esc не должен закрывать экран закупки");
    app.key_event(KeyCode::Escape, true, false);
    assert!(!app.menu, "повторный Esc не закрыл меню");
    app.key_event(KeyCode::F4, true, false);
    assert!(app.shop.active, "F4 не должен закрывать экран закупки");

    // Закрыть можно Fn-клавишей (F1 — вылет/вид).
    app.key_event(KeyCode::F1, true, false);
    assert!(!app.shop.active, "F1 не закрыл экран закупки");
}

/// F10 открывает инвентарь. На станции он работает даже поверх
/// открытой закупки; повторное нажатие не закрывает экран, а цифра `4`
/// возвращает к закупке.
#[test]
fn f10_opens_inventory_on_station_and_digit4_returns_to_shop() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;

    app.key_event(KeyCode::F4, true, false);
    assert!(app.shop.active);
    app.key_event(KeyCode::F10, true, false);
    assert!(app.inventory.is_active(), "F10 не открыл инвентарь");
    assert!(!app.shop.active, "F10 не закрыл закупку");
    assert_eq!(app.pending_key, None, "F10 отправил клавишу в эмулятор");
    app.key_event(KeyCode::F10, true, false);
    assert!(app.inventory.is_active(), "повторный F10 закрыл инвентарь");
    app.key_event(KeyCode::Digit4, true, false);
    assert!(app.shop.active, "цифра 4 не открыла закупку из инвентаря");
    assert!(!app.inventory.is_active());
}

/// В полёте F4 остаётся видом вправо, а F10 открывает инвентарь поверх
/// нативного кокпита, не отправляя клавишу в Z80.
#[test]
fn f10_opens_inventory_over_native_flight() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;

    app.key_event(KeyCode::F4, true, false);
    assert!(app.flight.active, "F4 не открыл вид");
    assert_eq!(app.flight.view_dir, flight::ViewDir::Right);
    assert!(!app.shop.active, "F4 открыл закупку в полёте");

    app.key_event(KeyCode::F10, true, false);
    assert!(app.inventory.is_active(), "F10 не открыл инвентарь в полёте");
    assert!(!app.flight.active, "инвентарь оставил вид поверх себя");
    assert_eq!(app.pending_key, None, "F10 отправил клавишу в эмулятор");
}

/// Enter из нативного режима станции открывает инвентарь: данные берутся
/// из блока командира, эмулятор заморожен, клавиша в него не уходит.
#[test]
fn enter_opens_inventory_on_native_station() {
    let opts = test_options();
    let mut m = boot();
    let (intro, game) = scene_markers();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..30 {
        m.run_frame();
    }
    native::start_game(&mut m, save_layout_kladov());
    for _ in 0..5000 {
        m.run_frame();
        if !m.intro_seen {
            break;
        }
    }
    assert!(!m.intro_seen, "подготовка: игра не запустилась");
    let mut app = App::new(m, &opts);
    assert!(app.station_native, "подготовка: нативная станция не включилась");

    let pilot = crate::status::KLADOV_STATUS.pilot as usize;
    let cash = commander_cash_tenths(&app.machine.mem, pilot);
    let fuel = app.machine.mem[pilot + 46];
    app.machine.mem[pilot + 23] = 3;
    app.machine.mem[pilot + 48] = 1;
    app.machine.mem[pilot + 92] = 0x20;
    app.key_event(KeyCode::Enter, true, false);
    assert!(app.inventory.is_active(), "Enter не открыл инвентарь");
    assert_eq!(app.inventory.cash_tenths(), cash, "деньги не из памяти игры");
    assert_eq!(app.inventory.fuel(), fuel, "топливо не из памяти игры");
    assert!(app.inventory.large_cargo(), "флаг грузового отсека не из памяти");
    assert!(app.inventory.passengers(), "флаг пассажиров не из памяти");
    assert_eq!(app.inventory.cargo()[0], 3, "груз не из памяти игры");
    app.sync_state();
    assert_eq!(app.game_state().screen, Screen::Inventory);
    assert_eq!(app.pending_key, None, "Enter ушёл в замороженный эмулятор");
    let (row, bit) = matrix_pos(KeyCode::Enter).expect("Enter в матрице");
    app.apply_input();
    assert_ne!(app.machine.keyboard[row] & (1 << bit), 0, "Enter дошёл до Z80");

    // Повторное Enter не закрывает экран и не уходит в Z80.
    app.key_event(KeyCode::Enter, true, false);
    assert!(app.inventory.is_active(), "повторный Enter закрыл инвентарь");
    assert_eq!(app.pending_key, None);

    // Экран закрывается только переходом на другую страницу.
    app.key_event(KeyCode::F6, true, false);
    assert!(!app.inventory.is_active(), "переход на карту не закрыл инвентарь");
    assert!(app.hdmap.active, "F6 не открыл карту");
}

/// В полёте Enter показывает инвентарь поверх симуляции: Z80 остаётся в
/// кабине, а нативный вид закрывается, пока открыт информационный экран.
#[test]
fn enter_opens_inventory_in_flight() {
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
    app.key_event(KeyCode::Enter, true, false);
    assert!(app.inventory.is_active(), "Enter не открыл инвентарь в полёте");
    assert!(!app.flight.active, "нативный вид остался под инвентарём");
    assert_eq!(app.machine.mem[flight::Z80_WHAT_ON_SCREEN], 0, "экран Z80 изменён");
    assert_eq!(app.pending_key, None, "Enter дошёл до эмулятора");
    app.sync_state();
    assert_eq!(app.game_state().screen, Screen::Inventory);

    app.key_event(KeyCode::Enter, true, false);
    assert!(app.inventory.is_active(), "повторный Enter закрыл инвентарь");
    assert_eq!(app.pending_key, None);

    // Переход на другую страницу закрывает инвентарь и в полёте.
    app.key_event(KeyCode::F6, true, false);
    assert!(!app.inventory.is_active(), "переход на карту не закрыл инвентарь");
    assert!(app.hdmap.active, "F6 не открыл карту");
}

/// Открытый в полёте инвентарь не должен закрываться автооткрытием
/// нативного вида на следующем кадре: `ensure_native_flight_in_space`
/// обязан считать его информационным экраном, иначе `open_flight`
/// вызывает `close_flight_overlays` и снимает инвентарь.
#[test]
fn inventory_stays_open_in_flight_across_frames() {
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
    app.key_event(KeyCode::F10, true, false);
    assert!(app.inventory.is_active(), "F10 не открыл инвентарь в полёте");

    app.ensure_native_flight_in_space();
    app.sync_state();
    assert!(
        app.inventory.is_active(),
        "автооткрытие полёта закрыло инвентарь"
    );
    assert!(!app.flight.active, "полёт открылся поверх инвентаря");
    assert_eq!(app.game_state().screen, Screen::Inventory);
}
