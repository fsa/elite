use super::*;
use winit::event::MouseButton;

/// Экран Alt+E показывает живые значения блока командира из памяти
/// эмулятора и позволяет перемещать указатель по строкам, не изменяя память.
#[test]
fn alt_e_shows_live_memory_and_moves_selection() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    let p = save_layout_kladov().pilot_name as usize;
    app.machine.mem[p..p + 10].copy_from_slice(b"JAMESON   ");
    app.machine.mem[p + 0x12..p + 0x14].copy_from_slice(&0u16.to_le_bytes());
    app.machine.mem[p + 0x14..p + 0x16].copy_from_slice(&500u16.to_le_bytes());
    app.machine.intro_seen = false;
    app.alt = true;

    app.key_event(KeyCode::KeyE, true, false);
    app.alt = false;
    assert!(app.save_editor_open, "Alt+E открыл экран памяти");
    assert_eq!(app.save_editor_sel, 0);

    let layout = save_layout_kladov();
    let rows = crate::ui::saves::details_rows(native::commander_block(&app.machine, layout));
    assert_eq!(rows[0], ("Pilot Name".to_string(), "JAMESON".to_string()));
    assert!(rows.contains(&("Credits".to_string(), "50.0".to_string())));

    app.key_event(KeyCode::ArrowDown, true, false);
    assert_eq!(app.save_editor_sel, 1);
    let page = crate::ui::saves::memory_details_capacity(&app.machine.hd);
    app.key_event(KeyCode::PageDown, true, false);
    assert_eq!(app.save_editor_sel, 1 + page);
    app.key_event(KeyCode::End, true, false);
    assert_eq!(app.save_editor_sel, rows.len() - 1);
    assert!(app.save_editor_scroll > 0, "End прокрутил список");
    app.key_event(KeyCode::Home, true, false);
    assert_eq!(app.save_editor_sel, 0);
    assert_eq!(app.save_editor_scroll, 0);
    app.key_event(KeyCode::ArrowUp, true, false);
    assert_eq!(
        app.save_editor_sel,
        0,
        "вверх от первой строки не выходит за границу"
    );

    // Enter на редактируемой строке «Pilot Name» открывает форму, память не меняется.
    let before = native::commander_block(&app.machine, layout).to_vec();
    app.key_event(KeyCode::Enter, true, false);
    assert!(app.save_editor_form.is_some(), "Enter не открыл форму имени");
    assert_eq!(
        native::commander_block(&app.machine, layout),
        before.as_slice()
    );
    assert!(app.save_editor_open, "форма оставила экран открытым");

    // Первый Esc закрывает форму, второй — сам экран памяти.
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.save_editor_form.is_none(), "Esc не закрыл форму");
    assert!(app.save_editor_open, "Esc из формы не должен закрывать список");
    assert_eq!(
        native::commander_block(&app.machine, layout),
        before.as_slice(),
        "отмена формы не должна менять память"
    );
    app.key_event(KeyCode::Escape, true, false);
    assert!(!app.save_editor_open, "Esc закрыл экран памяти");
}

/// Клик по строке экрана Alt+E перемещает указатель на эту строку.
#[test]
fn alt_e_click_selects_row() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.hd.resize(1024, 768);
    app.save_editor_open = true;

    assert!(
        crate::ui::saves::memory_details_capacity(&app.machine.hd) >= 3,
        "на экране помещается несколько строк"
    );
    let c = 8 * (768 / 300) as i32;
    let first_y = (c / 8).max(1) + c + c * 5;
    let x = c * 3;

    app.cursor_x = x as f64;
    app.cursor_y = (first_y + c) as f64;
    assert!(app.click_memory_details(MouseButton::Left, true));
    assert_eq!(app.save_editor_sel, 1);

    app.cursor_y = (first_y + 2 * c) as f64;
    assert!(app.click_memory_details(MouseButton::Left, true));
    assert_eq!(app.save_editor_sel, 2);

    // Клик выше списка и отпускание кнопки указатель не меняют.
    app.cursor_y = 0.0;
    app.click_memory_details(MouseButton::Left, true);
    assert_eq!(app.save_editor_sel, 2);
    app.cursor_y = (first_y + c) as f64;
    app.click_memory_details(MouseButton::Left, false);
    assert_eq!(app.save_editor_sel, 2);
}

/// Выбирает строку списка Alt+E по её подписи.
fn select_alt_e_row(app: &mut App<'_>, label: &str) {
    let layout = save_layout_kladov();
    let rows = crate::ui::saves::details_rows(native::commander_block(&app.machine, layout));
    let idx = rows
        .iter()
        .position(|(l, _)| l == label)
        .unwrap_or_else(|| panic!("строка «{label}» не найдена в details_rows"));
    app.save_editor_sel = idx;
    app.save_editor_ensure_visible(rows.len());
}

fn press_keys(app: &mut App<'_>, keys: &[KeyCode]) {
    for &k in keys {
        app.key_event(k, true, false);
    }
}

fn clear_form_input(app: &mut App<'_>) {
    for _ in 0..20 {
        app.key_event(KeyCode::Backspace, true, false);
    }
    assert_eq!(app.save_editor_form.as_ref().map(|f| f.input.as_str()), Some(""));
}

/// Enter открывает форму только у редактируемых строк из старого редактора;
/// для разделов и производных строк Enter ничего не делает.
#[test]
fn alt_e_enter_opens_form_only_for_editable_rows() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.save_editor_open = true;

    for label in [
        "Hyperjumps",
        "Rating",
        "Rating Bytes",
        "Rank",
        "Cargo",
        "Lasers",
        "Equipment",
        "Pilot Name",
    ] {
        select_alt_e_row(&mut app, label);
        app.key_event(KeyCode::Enter, true, false);
        let expected = label == "Pilot Name";
        assert_eq!(
            app.save_editor_form.is_some(),
            expected,
            "неожиданный результат Enter на строке «{label}»"
        );
        app.save_editor_form = None;
    }

    for label in [
        "Pilot Name",
        "Credits",
        "Fuel",
        "Missiles",
        "Legal Status",
        "Rating Points",
        "War Flag",
        "War End",
        "Rank Stage",
        "Rating2 Raw",
        "Free Cargo",
        "  Front Slot",
        "  Rear Slot",
        "  Left Slot",
        "  Right Slot",
    ] {
        select_alt_e_row(&mut app, label);
        app.key_event(KeyCode::Enter, true, false);
        let form = app
            .save_editor_form
            .as_ref()
            .unwrap_or_else(|| panic!("строка «{label}» должна открывать форму"));
        assert_eq!(form.label, label.trim(), "заголовок формы для «{label}»");
        assert!(app.save_editor_open, "форма не закрывает экран памяти");
        app.key_event(KeyCode::Escape, true, false);
        assert!(app.save_editor_form.is_none());
    }
}

/// Формы имени, денег и байтовых полей пишут в живой блок командира в памяти
/// эмулятора, а соседние байты не затрагиваются.
#[test]
fn alt_e_form_edits_fields_in_live_commander_memory() {
    use crate::world::{commander_cash_tenths, set_commander_cash_tenths};

    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    let p = save_layout_kladov().pilot_name as usize;
    app.machine.mem[p..p + 11].copy_from_slice(b"JAMESON   X");
    app.machine.mem[p + 0x0B] = 7; // Legal Status
    set_commander_cash_tenths(&mut app.machine.mem, p, 500);
    app.machine.mem[p + 0x16] = 0x5A; // Market Seed
    app.machine.mem[p + 0x2E] = 70; // 7.0 LY
    app.machine.mem[p + 0x2F] = 4; // Missiles
    app.save_editor_open = true;

    // Имя: только A-Z и пробел, максимум 10 символов, байт 0x0A остаётся 0.
    select_alt_e_row(&mut app, "Pilot Name");
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(
        app.save_editor_form.as_ref().map(|f| f.input.as_str()),
        Some("JAMESON")
    );
    clear_form_input(&mut app);
    press_keys(
        &mut app,
        &[
            KeyCode::KeyS,
            KeyCode::KeyI,
            KeyCode::KeyR,
            KeyCode::Digit9,
            KeyCode::Space,
            KeyCode::KeyA,
            KeyCode::KeyB,
            KeyCode::KeyC,
            KeyCode::KeyD,
            KeyCode::KeyE,
            KeyCode::KeyF,
            KeyCode::KeyG,
            KeyCode::KeyH,
        ],
    );
    app.key_event(KeyCode::Enter, true, false);
    assert!(app.save_editor_form.is_none());
    assert_eq!(&app.machine.mem[p..p + 10], b"SIR ABCDEF");
    assert_eq!(
        app.machine.mem[p + 0x0A], b'X',
        "байт 0x0A (терминатор) не должен меняться формой имени"
    );
    assert_eq!(app.machine.mem[p + 0x0B], 7, "Legal Status не должен меняться");

    // Деньги: ввод в десятых кредита, как в старом поле `CASH 0.1Cr`.
    select_alt_e_row(&mut app, "Credits");
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(
        app.save_editor_form.as_ref().map(|f| f.input.as_str()),
        Some("500")
    );
    clear_form_input(&mut app);
    press_keys(&mut app, &[KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit5, KeyCode::Digit0, KeyCode::Digit5, KeyCode::Digit0]);
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(commander_cash_tenths(&app.machine.mem, p), 125050);
    assert_eq!(app.machine.mem[p + 0x16], 0x5A, "Market Seed не должен меняться");
    let rows = crate::ui::saves::details_rows(native::commander_block(
        &app.machine,
        save_layout_kladov(),
    ));
    assert!(rows.contains(&("Credits".to_string(), "12505.0".to_string())));

    // Байтовые поля (Fuel в 0.1 LY, Missiles с ограничением 0..255, Legal, Free Cargo, Front Slot).
    let byte_cases: [(&str, usize, &[KeyCode], u8); 6] = [
        ("Fuel", 0x2E, &[KeyCode::Digit4, KeyCode::Digit5], 45),
        ("Missiles", 0x2F, &[KeyCode::Digit9, KeyCode::Digit9, KeyCode::Digit9], 255),
        ("Legal Status", 0x0B, &[KeyCode::Digit3], 3),
        ("Free Cargo", 0x28, &[KeyCode::Digit2, KeyCode::Digit0], 20),
        ("  Front Slot", 0x29, &[KeyCode::Digit1, KeyCode::Digit5], 15),
        ("Rating2 Raw", 0x0E, &[KeyCode::Digit6, KeyCode::Digit4], 64),
    ];
    for (label, off, keys, expected) in byte_cases {
        select_alt_e_row(&mut app, label);
        app.key_event(KeyCode::Enter, true, false);
        assert!(app.save_editor_form.is_some(), "форма для «{label}»");
        clear_form_input(&mut app);
        press_keys(&mut app, keys);
        app.key_event(KeyCode::Enter, true, false);
        assert_eq!(app.machine.mem[p + off], expected, "байт по смещению {off:#x}");
        assert!(app.save_editor_form.is_none());
        assert!(app.save_editor_open);
    }
    assert_eq!(
        &app.machine.mem[p..p + 10],
        b"SIR ABCDEF",
        "другие поля формы не перезаписывают имя"
    );
}

/// Очки рейтинга пишут только `0x0C..0x0D`; флаги войны, стадия ранга и сырой
/// `0x0E` редактируются раздельно. Esc отменяет ввод.
#[test]
fn alt_e_form_edits_rating_points_and_rating2_fields() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    let p = save_layout_kladov().pilot_name as usize;
    app.machine.mem[p + 0x0C] = 0x11;
    app.machine.mem[p + 0x0D] = 0x02;
    app.machine.mem[p + 0x0E] = 0x01; // бит 0 сохраняем, ранг = 0, флаги выкл.
    app.save_editor_open = true;

    // Rating Points меняет u16 LE в 0x0C..0x0D и не трогает 0x0E.
    select_alt_e_row(&mut app, "Rating Points");
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(
        app.save_editor_form.as_ref().map(|f| f.input.as_str()),
        Some("529")
    );
    clear_form_input(&mut app);
    press_keys(&mut app, &[KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4]);
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(app.machine.mem[p + 0x0C..=p + 0x0D], 1234u16.to_le_bytes());
    assert_eq!(app.machine.mem[p + 0x0E], 0x01);

    // War Flag через переключение ArrowRight, War End через клавишу Y и пробел.
    select_alt_e_row(&mut app, "War Flag");
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(
        app.save_editor_form.as_ref().map(|f| f.input.as_str()),
        Some("No")
    );
    app.key_event(KeyCode::ArrowRight, true, false);
    assert_eq!(
        app.save_editor_form.as_ref().map(|f| f.input.as_str()),
        Some("Yes")
    );
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(app.machine.mem[p + 0x0E], 0x81, "бит 7 выставлен, остальные целы");

    select_alt_e_row(&mut app, "War End");
    app.key_event(KeyCode::Enter, true, false);
    press_keys(&mut app, &[KeyCode::KeyY]);
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(app.machine.mem[p + 0x0E], 0xC1, "бит 6 выставлен");

    select_alt_e_row(&mut app, "War End");
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Space, true, false);
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(app.machine.mem[p + 0x0E], 0x81, "пробел переключил бит 6 обратно");

    // Rank Stage меняет только биты 3..1 байта 0x0E.
    select_alt_e_row(&mut app, "Rank Stage");
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(
        app.save_editor_form.as_ref().map(|f| f.input.as_str()),
        Some("0")
    );
    clear_form_input(&mut app);
    press_keys(&mut app, &[KeyCode::Digit9]); // допустимый ввод 0..9, при записи clamp до 7
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(app.machine.mem[p + 0x0E], 0x8F, "биты 3..1 = 7, бит 7 и бит 0 сохранены");

    // Esc отменяет введённое, не меняя память; повторный Esc не закрывает список.
    let before = app.machine.mem[p..p + 0x66].to_vec();
    select_alt_e_row(&mut app, "Rating2 Raw");
    app.key_event(KeyCode::Enter, true, false);
    clear_form_input(&mut app);
    press_keys(&mut app, &[KeyCode::Digit2, KeyCode::Digit5, KeyCode::Digit5]);
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.save_editor_form.is_none());
    assert!(app.save_editor_open);
    assert_eq!(&app.machine.mem[p..p + 0x66], before.as_slice());

    // Пустой ввод в числовое поле тоже не меняет память.
    app.key_event(KeyCode::Enter, true, false);
    clear_form_input(&mut app);
    app.key_event(KeyCode::Enter, true, false);
    assert_eq!(&app.machine.mem[p..p + 0x66], before.as_slice());
}

/// Пока открыта форма, она перехватывает навигацию, клики и игровые клавиши;
/// автоповтор Enter/Esc игнорируется, а Alt+E и Backquote сбрасывают форму.
#[test]
fn alt_e_form_modal_behaviour_and_reset() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.hd.resize(1024, 768);
    app.machine.intro_seen = false;
    app.save_editor_open = true;

    select_alt_e_row(&mut app, "Missiles");
    let sel_before = app.save_editor_sel;
    app.key_event(KeyCode::Enter, true, false);
    assert!(app.save_editor_form.is_some());

    // Автоповтор Enter и Escape не закрывает форму.
    app.key_event(KeyCode::Enter, true, true);
    app.key_event(KeyCode::Escape, true, true);
    assert!(app.save_editor_form.is_some(), "repeat Enter/Esc не закрывают форму");

    // Стрелки, клики мыши и игровые клавиши не двигают указатель списка и не уходят в Z80.
    app.key_event(KeyCode::ArrowDown, true, false);
    app.key_event(KeyCode::ArrowUp, true, false);
    assert_eq!(app.save_editor_sel, sel_before);
    assert!(app.click_memory_details(MouseButton::Left, true));
    assert_eq!(app.save_editor_sel, sel_before);

    let before = native::commander_block(&app.machine, save_layout_kladov()).to_vec();
    app.key_event(KeyCode::KeyE, true, false); // обычная E без Alt печатается/поглощается формой
    app.key_event(KeyCode::Space, true, false);
    assert!(!app.menu, "клавиши формы не открывают игровое меню");
    assert!(
        app.matrix.iter().all(|row| row.iter().all(|&m| !m)),
        "клавиши не остаются в матрице ZX"
    );
    assert_eq!(
        native::commander_block(&app.machine, save_layout_kladov()),
        before.as_slice()
    );

    // Отрисовка формы поверх списка не падает и рисует пиксели.
    let layout = save_layout_kladov();
    let rows = crate::ui::saves::details_rows(native::commander_block(&app.machine, layout));
    let header = [
        "Name: TEST".to_string(),
        format!("Source: Emulator Memory 0x{:04X}", layout.pilot_name),
        "Block: 102 bytes".to_string(),
    ];
    crate::ui::saves::draw_memory_details(
        &mut app.machine.hd,
        &header,
        &rows,
        app.save_editor_scroll,
        app.save_editor_sel,
    );
    let before_pixels: Vec<u32> = app.machine.hd.pixels().to_vec();
    let form = app.save_editor_form.as_ref().unwrap();
    crate::ui::saves::draw_save_editor_form(
        &mut app.machine.hd,
        &form.label,
        &form.input,
        form.hint(),
    );
    assert_ne!(app.machine.hd.pixels(), before_pixels.as_slice());

    // Alt+E закрывает экран памяти вместе с формой; повторное открытие чистое.
    app.alt = true;
    app.key_event(KeyCode::KeyE, true, false);
    app.alt = false;
    assert!(!app.save_editor_open);
    assert!(app.save_editor_form.is_none());
    app.alt = true;
    app.key_event(KeyCode::KeyE, true, false);
    app.alt = false;
    assert!(app.save_editor_open);
    assert!(app.save_editor_form.is_none());

    // Backquote (передача управления эмулятору) тоже сбрасывает форму.
    select_alt_e_row(&mut app, "Pilot Name");
    app.key_event(KeyCode::Enter, true, false);
    assert!(app.save_editor_form.is_some());
    app.key_event(KeyCode::Backquote, true, false);
    assert!(!app.save_editor_open);
    assert!(app.save_editor_form.is_none());
}

/// `EmulatorStorage` читает и пишет прямо в живой блок commander в памяти
/// эмулятора; пока запись не используется приложением, но доступна через `State`.
#[test]
fn emulator_storage_reads_and_writes_live_commander_block() {
    use crate::commander::{EmulatorStorage, State};

    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    let base = save_layout_kladov().pilot_name as usize;
    app.machine.mem[base..base + 10].copy_from_slice(b"JAMESON   ");

    let storage = EmulatorStorage::from_mem(&mut app.machine.mem, base).unwrap();
    let mut commander = State::new(storage);
    assert_eq!(commander.pilot_name(), "JAMESON");

    commander.as_bytes_mut()[0] = b'X';
    assert_eq!(app.machine.mem[base], b'X');

    // Неверный размер блока и выход за границы памяти отвергаются.
    assert!(EmulatorStorage::from_slice(&mut [0u8; 101]).is_err());
    let near_end = app.machine.mem.len() - 10;
    assert!(EmulatorStorage::from_mem(&mut app.machine.mem, near_end).is_err());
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
