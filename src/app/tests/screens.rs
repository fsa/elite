use super::*;

/// Меню паузы (Esc) рисуется в HD-слой поверх кадра: рамка и текст
/// шрифтом ПЗУ в полном разрешении (масштаб x5 для слоя 1280x960).
/// `ELITE_DUMP_MENU=<file>` сохраняет слой в PPM для визуальной проверки.
#[test]
fn pause_menu_overlay_renders() {
    let m = boot();
    let mut hd = display::Frame::new(256 * 5, 192 * 5);
    let font = ZX_FONT;
    draw_pause_menu(&mut hd, font, 0, false);

    const WHITE: u32 = 0xFFD7_D7D7;
    const BG: u32 = 0xFF00_0000;
    let r = menu_rect(1280, 960);
    let at = |x: usize, y: usize| hd.pixels()[y * 1280 + x];
    // Панель по центру кадра, её рамка — белая, а фон непрозрачный.
    assert_eq!(
        at(r.x as usize, r.y as usize),
        WHITE,
        "panel border not drawn"
    );
    // Рамка — толщиной с внешнюю рамку экрана, а не с масштаб шрифта.
    let border = cockpit::LINE.max(1);
    let text = (960f32 / 300.0).floor().max(1.0) as usize;
    let cell = 8 * text as i32;
    let y = r.y + border + cell / 2;
    assert_eq!(at((r.x + border - 1) as usize, y as usize), WHITE);
    assert_eq!(
        at((r.x + border) as usize, y as usize),
        BG,
        "рамка слишком толстая"
    );
    assert_eq!(
        at(r.x as usize + 15, r.y as usize + 15),
        BG,
        "panel bg not opaque"
    );
    // Заголовок двухцветный: верх белый, низ голубой.
    const LABEL: u32 = 0xFF00_D7D7;
    let tx = r.x + border + cell;
    let ty = r.y + border + cell;
    let tw = "     Paused     ".len() as i32 * cell;
    let has_color = |color: u32| {
        (ty..ty + cell).any(|yy| {
            (tx..tx + tw).any(|xx| at(xx as usize, yy as usize) == color)
        })
    };
    assert!(has_color(WHITE), "нет белой половины заголовка");
    assert!(has_color(LABEL), "нет голубой половины заголовка");
    // Полоса выделения — как в маркете: высота строки текста плюс по две
    // строки пикселей с каждой стороны, без захода на соседние пункты.
    const SELECT_BG: u32 = 0xFF00_5458;
    let first_row_y = r.y + border + cell + cell + cell / 2;
    let sel_pad = 2 * text as i32;
    let band_x = r.x + border + 1;
    let band: Vec<i32> = (0..r.h as i32)
        .filter(|&yy| at(band_x as usize, (r.y + yy) as usize) == SELECT_BG)
        .collect();
    assert_eq!(
        band.len(),
        (cell + 2 * sel_pad) as usize,
        "полоса выделения слишком высокая"
    );
    assert_eq!(band.first(), Some(&(first_row_y - r.y - sel_pad)));
    // Внутри панели нарисован текст: заметное число белых пикселей.
    let white = hd.pixels().iter().filter(|&&p| p == WHITE).count();
    assert!(white > 5000, "menu text too sparse: white={white}");
    assert_eq!(
        hd.pixels()[0],
        display::TRANSPARENT,
        "outside panel must stay transparent"
    );
    // Композитинг поверх масштабированного ZX-кадра действительно меняет картинку.
    let mut zx = vec![0u32; 256 * 192];
    m.render_rgba(&mut zx);
    let mut out = vec![0u32; 1280 * 960];
    for y in 0..960 {
        for x in 0..1280 {
            out[y * 1280 + x] = zx[(y / 5) * 256 + x / 5];
        }
    }
    let before = out.clone();
    hd.composite_onto(&mut out, 1280, 960, 0, 0);
    assert!(out != before, "overlay did not change the frame");
    assert_eq!(
        out[r.y as usize * 1280 + r.x as usize],
        WHITE,
        "overlay not composited"
    );

    if let Ok(path) = env::var("ELITE_DUMP_MENU") {
        write_ppm(&path, &out, 1280, 960);
    }
}

/// На заставке пункт сохранения виден серым, но не выделяется, даже если
/// внутренний выбор на него указывает. В игре тот же пункт выделяется как обычно.
#[test]
fn pause_menu_dimmed_save_is_visible_but_not_selected() {
    let mut hd = display::Frame::new(1280, 960);
    const DIM: u32 = 0xFF80_8080;
    const SELECT_BG: u32 = 0xFF00_5458;

    draw_pause_menu(&mut hd, ZX_FONT, 1, true);
    let px = hd.pixels();
    assert!(px.contains(&DIM), "недоступный пункт должен быть виден");
    assert!(!px.contains(&SELECT_BG), "недоступный пункт не выделяется");

    draw_pause_menu(&mut hd, ZX_FONT, 1, false);
    let px = hd.pixels();
    assert!(px.contains(&SELECT_BG), "в игре пункт выделяется");
}

/// Нативный радар — зеркало режима, включённого в эмуляторе. Клик сам по
/// себе его не меняет: переключает только `L` в паузе Кладова.
#[test]
fn radar_view_follows_emulator_mode() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);

    assert_eq!(app.radar_view, cockpit::RadarView::Classic);
    app.machine.mem[flight::Z80_SCANNER_MODE] = 0;
    app.sync_state();
    assert_eq!(app.radar_view, cockpit::RadarView::Kladov);
    app.machine.mem[flight::Z80_SCANNER_MODE] = 7;
    app.sync_state();
    assert_eq!(app.radar_view, cockpit::RadarView::Classic);
}

/// Клик по кружку компаса переключает только нативный режим компаса.
#[test]
fn compass_click_toggles_view_only_in_flight() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    let (w, h) = (1280u32, 960u32);
    let cell = cockpit::panel_geometry(w, h).compass_cell();
    let x = cell.x + cell.w / 2;
    let y = cell.y + cell.h / 2;

    assert_eq!(app.compass_view, cockpit::CompassView::Pointer);
    app.state.screen = Screen::Flight;
    assert!(
        app.toggle_compass_at(x, y, w, h),
        "клик по компасу не сработал"
    );
    assert_eq!(app.compass_view, cockpit::CompassView::Bodies);
    assert!(
        app.toggle_compass_at(x, y, w, h),
        "повторный клик по компасу не сработал"
    );
    assert_eq!(app.compass_view, cockpit::CompassView::Pointer);
    assert!(!app.toggle_compass_at(0, 0, w, h), "клик вне компаса сработал");

    // Переключатель компаса не трогает вид радара.
    assert_eq!(app.radar_view, cockpit::RadarView::Classic);

    app.state.screen = Screen::Intro;
    assert!(
        !app.toggle_compass_at(x, y, w, h),
        "клик по компасу на заставке сработал"
    );
}

/// Наложение солнца и планеты меняется раз в полсекунды.
#[test]
fn compass_overlap_blink_half_second_cycle() {
    use super::frame::COMPASS_BLINK_MS;

    assert_eq!(COMPASS_BLINK_MS, 250);
}

/// В игре показывается полный ZX-кадр: нижние 64 строки (родная растровая
/// панель оригинала) не обрезаются — нативная панель `src/cockpit.rs` в
/// игре не рисуется, она осталась только на заставке.
#[test]
fn game_screen_shows_full_zx_frame() {
    let (w, h) = (1024usize, 768usize);
    let l = display::layout(w as u32, h as u32);
    assert_eq!(l.scale, 4);
    // Кадр: номер строки ZX записан в младший байт цвета.
    let mut src = vec![0u32; SRC_W * SRC_H];
    for y in 0..SRC_H {
        for x in 0..SRC_W {
            src[y * SRC_W + x] = 0xFF00_0000 | y as u32;
        }
    }
    let mut out = vec![0u32; w * h];
    blit_zx_frame(&src, &mut out, w, h, &l);
    // Верхняя строка кадра — на месте.
    assert_eq!(out[l.y as usize * w + l.x as usize] & 0xFF, 0);
    // Нижняя строка ZX-кадра (191) тоже попала в окно: родная панель
    // оригинала на месте, кадр не обрезан.
    let last = l.y as usize + (SRC_H - 1) * l.scale;
    assert!(last + l.scale <= h, "нижние строки кадра обрезаны");
    assert_eq!(out[last * w + l.x as usize] & 0xFF, (SRC_H - 1) as u32);
}

/// Режим `--debug`: окно делится на игровую часть слева и полосу
/// отладки справа. Полоса шириной ровно 256 пикселей, кадр эмулятора
/// выводится в ней 1:1, ниже — чёрный фон.
#[test]
fn debug_mode_reserves_256px_panel_on_right() {
    let (w, h) = (1280u32, 768u32);
    let l = display::layout_for(w, h, true);
    assert_eq!(l.scale, 4);
    assert_eq!((l.x, l.y, l.w, l.h), (0, 0, 1024, 768));
    assert_eq!(display::debug_panel_x(w), 1024);
    assert_eq!(display::game_area(w, h, true), (1024, 768));
    // Без отладки игра по-прежнему занимает всё окно.
    assert_eq!(display::game_area(w, h, false), (w, h));

    // Миниатюра — сырой кадр эмулятора 1:1 (номер строки в младшем
    // байте), ниже 192 строк полоса чёрная.
    let mut src = vec![0u32; SRC_W * SRC_H];
    for y in 0..SRC_H {
        for x in 0..SRC_W {
            src[y * SRC_W + x] = 0xFF00_0000 | y as u32;
        }
    }
    let mut out = vec![0xFFFF_FFFFu32; w as usize * h as usize];
    draw_debug_panel(&src, &mut out, w as usize, h as usize, &[], DebugView::Summary, false);
    let x0 = display::debug_panel_x(w) as usize;
    assert_eq!(out[x0] & 0xFF, 0);
    assert_eq!(out[(SRC_H - 1) * w as usize + x0] & 0xFF, (SRC_H - 1) as u32);
    assert_eq!(out[SRC_H * w as usize + x0], 0, "ниже миниатюры не чёрно");
    // Отступ в одно знакоместо от основного экрана (верх дампа) пустой.
    assert_eq!(out[(SRC_H + 4) * w as usize + x0 + 8], 0);
    assert_eq!(out[0], 0xFFFF_FFFF, "игровая часть затёрта");
    assert_eq!(out[x0 - 1], 0xFFFF_FFFF, "полоса задела игру");
}

/// Под миниатюрой две кнопки режимов: по умолчанию сводка, вторая кнопка
/// включает полный дамп. Клик определяется по координатам окна.
#[test]
fn debug_panel_buttons_switch_view() {
    let w = 1280usize;
    let rects = debug_button_rects(w);
    let center = |r: (i32, i32, usize, usize)| {
        (
            r.0 as f64 + r.2 as f64 / 2.0,
            r.1 as f64 + r.3 as f64 / 2.0,
        )
    };
    let (x0, y0) = center(rects[0]);
    let (x1, y1) = center(rects[1]);
    assert_eq!(debug_button_at(w, x0, y0), Some(DebugView::Summary));
    assert_eq!(debug_button_at(w, x1, y1), Some(DebugView::Dump));
    // Вне кнопок клик режим не меняет.
    assert_eq!(debug_button_at(w, 10.0, 10.0), None);
    assert_eq!(
        debug_button_at(w, x1, (rects[1].1 + rects[1].3 as i32 + 4) as f64),
        None
    );

    // Сводка и дамп дают разное содержимое под кнопками.
    let save: Vec<u8> = (0..0x66u8).collect();
    let src = vec![0u32; SRC_W * SRC_H];
    let mut summary = vec![0u32; w * 768];
    let mut dump = vec![0u32; w * 768];
    draw_debug_panel(
        &src,
        &mut summary,
        w,
        768,
        &save,
        DebugView::Summary,
        false,
    );
    draw_debug_panel(&src, &mut dump, w, 768, &save, DebugView::Dump, false);
    let content = rects[0].1 as usize + rects[0].3 + 8;
    let has_content = |buf: &[u32]| {
        (content..(content + 200).min(768))
            .any(|y| buf[y * w..y * w + w].iter().any(|&p| p != 0))
    };
    assert!(has_content(&summary));
    assert!(has_content(&dump));
    assert_ne!(summary, dump);
}

/// Кнопка редактора рисуется в отладочной панели только в игре.
/// На заставке `intro_seen` взведён, и кнопка скрыта.
#[test]
fn editor_button_shown_only_in_game() {
    let (w, h) = (1280usize, 768usize);
    let src = vec![0u32; SRC_W * SRC_H];
    let (bx, by, bw, bh) = save_editor_button_rect(w, h);
    let mut intro = vec![0u32; w * h];
    let mut game = vec![0u32; w * h];
    draw_debug_panel(&src, &mut intro, w, h, &[], DebugView::Summary, false);
    draw_debug_panel(&src, &mut game, w, h, &[], DebugView::Summary, true);
    let px = (bx + 1) as usize + (by + 1) as usize * w;
    assert_eq!(intro[px], 0, "кнопка нарисована на заставке");
    assert_ne!(game[px], 0, "кнопка не нарисована в игре");
    assert!(save_editor_button_at(
        w,
        h,
        bx as f64 + bw as f64 / 2.0,
        by as f64 + bh as f64 / 2.0
    ));
}

/// ALT+E не открывает редактор на заставке и работает после входа в игру.
#[test]
fn alt_e_editor_only_in_game() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.alt = true;
    app.machine.intro_seen = true;
    app.key_event(KeyCode::KeyE, true, false);
    assert!(!app.save_editor_open, "ALT+E сработал на заставке");

    app.machine.intro_seen = false;
    app.key_event(KeyCode::KeyE, true, false);
    assert!(app.save_editor_open, "ALT+E не открыл редактор в игре");
    app.key_event(KeyCode::KeyE, true, false);
    assert!(!app.save_editor_open, "ALT+E не закрыл редактор");
}

/// Кадр не должен сам закрывать редактор в игре; закрытие — только на заставке.
#[test]
fn frame_keeps_editor_open_in_game() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.save_editor_open = true;
    app.sync_intro_state();
    assert!(app.save_editor_open, "кадр закрыл редактор в игре");

    app.machine.intro_seen = true;
    app.sync_intro_state();
    assert!(!app.save_editor_open, "кадр не закрыл редактор на заставке");
}

/// F6 открывает нативную карту галактики на станции. Пока карта открыта,
/// ввод уходит карте, а эмулятор заморожен. Повторный F6 и Esc карту не
/// закрывают. F4 переключает на другой нативный экран, F1 возвращает
/// управление эмулятору для вылета.
#[test]
fn f6_opens_and_closes_galaxy_map() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_PILOT_INFO;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    let prev_screen = app.machine.mem[flight::Z80_WHAT_ON_SCREEN];
    assert!(!app.hdmap.active);
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active, "F6 не открыл карту");
    assert!(app.station_native, "карта не забрала управление");
    assert_eq!(app.hdmap.planet_count(), galaxy::COUNT);
    // Курсор карты стартует на текущей системе (из памяти игры), и эта
    // точка сразу передана в эмулятор как цель карты.
    let sys_x = app.machine.mem[galaxy::KLADOV_GALAXY.sys_x] as i32;
    let sys_y = app.machine.mem[galaxy::KLADOV_GALAXY.sys_y] as i32;
    assert_eq!(app.hdmap.cursor(), (sys_x, sys_y));
    let live = save_layout_kladov().pilot_name as usize;
    assert_eq!(app.machine.mem[live + native::CRD_X_TARGET_OFF], sys_x as u8);
    assert_eq!(app.machine.mem[live + native::CRD_Y_TARGET_OFF], sys_y as u8);
    // Стрелка двигает курсор карты, а не корабль, и обновляет цель.
    // Движение ускоренное: за один кадр смещения может ещё не быть.
    app.key_event(KeyCode::ArrowRight, true, false);
    for _ in 0..9 {
        app.advance_hdmap_cursor();
    }
    let moved_x = (sys_x + 4).min(255);
    assert_eq!(app.hdmap.cursor().0, moved_x);
    assert_eq!(app.machine.mem[live + native::CRD_X_TARGET_OFF], moved_x as u8);
    // `D` ставит курсор точно на ближайшую звезду.
    app.key_event(KeyCode::KeyD, true, false);
    let map_x = app.hdmap.cursor().0;
    let map_y = app.hdmap.cursor().1;
    assert_eq!(app.machine.mem[live + native::CRD_X_TARGET_OFF], map_x as u8);
    assert_eq!(app.machine.mem[live + native::CRD_Y_TARGET_OFF], map_y as u8);
    // Пока карта открыта, ввод не попадает в эмулятор.
    app.apply_input();
    assert_eq!(app.machine.kempston, 0, "ввод не должен уходить в игру");
    assert_eq!(app.pending_key, None, "карта не должна отдавать клавиши");
    // Повторное F6 не закрывает карту и не сбрасывает её состояние.
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active, "F6 не должен закрывать карту");
    assert_eq!(app.hdmap.cursor(), (map_x, map_y));
    // Esc открывает меню паузы, но не закрывает карту.
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.menu, "Esc не открыл меню");
    assert!(app.hdmap.active, "Esc не должен закрывать карту");
    app.key_event(KeyCode::Escape, true, false);
    assert!(!app.menu, "повторный Esc не закрыл меню");

    // Переход на другой нативный экран (F4) закрывает карту.
    app.key_event(KeyCode::F4, true, false);
    assert!(!app.hdmap.active, "F4 не переключил экран");
    assert!(app.shop.active, "F4 не открыл закупку");
    assert!(app.station_native, "закупка не оставила нативный режим");
    // Вылет сразу закрывает закупку и открывает нативный вид F1.
    app.key_event(KeyCode::F1, true, false);
    assert!(!app.shop.active, "F1 не закрыл закупку");
    assert!(app.flight.active, "F1 не открыл нативный вид вылета");
    assert!(!app.station_native, "F1 не передал управление эмулятору");
    assert!(app.station_emulator, "F1 не включил режим эмулятора");
    assert_eq!(app.machine.mem[flight::Z80_WHAT_ON_SCREEN], prev_screen);

    // После возврата в нативный режим карта открывается снова и курсор
    // остаётся на сохранённой цели гиперпрыжка.
    app.flight.close();
    app.station_emulator = false;
    app.enter_native_station();
    assert!(!app.shop.active, "возврат на станцию не закрыл закупку");
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active);
    assert_eq!(app.hdmap.cursor(), (map_x, map_y));
}

/// F7 — нативная альтернатива экрану информации о планете (`P`). На
/// станции экран открывается сразу по живым данным, эмулятор заморожен и
/// `P` ему не передаётся. Esc открывает меню паузы. В полёте сохраняется
/// прежняя схема: оригинал сам переходит на экран `P`.
#[test]
fn f7_opens_planet_info() {
    let opts = test_options();
    let mut m = boot();
    let (intro, game) = scene_markers();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..30 {
        m.run_frame();
    }
    let mut app = App::new(m, &opts);
    native::start_game(&mut app.machine, save_layout_kladov());
    for _ in 0..5000 {
        app.machine.run_frame();
        if !app.machine.intro_seen {
            break;
        }
    }
    assert!(!app.machine.intro_seen, "подготовка: игра не запустилась");

    app.key_event(KeyCode::F7, true, false);
    assert!(app.sysinfo.active, "F7 не открыл нативный экран");
    assert!(!app.pending_sysinfo, "F7 оставил отложенный переход");
    // Первый вход на станцию из эмулятора отложен до клавиши `L`.
    assert!(app.pending_station_native.is_some());
    assert_eq!(app.pending_key, matrix_pos(KeyCode::KeyL));
    app.forward_input();
    let (lrow, lbit) = matrix_pos(KeyCode::KeyL).expect("L в матрице");
    assert_eq!(app.machine.keyboard[lrow] & (1 << lbit), 0);
    app.machine.run_frame();
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_PILOT_INFO;
    app.finish_pending_station_native();
    assert!(app.station_native, "F7 не забрал управление у эмулятора");
    assert_eq!(app.pending_key, None, "F7 оставил отложенную клавишу");
    assert!(
        !app.sysinfo.selected.name.is_empty(),
        "данные планеты не прочитаны"
    );
    assert_eq!(
        app.game_state().planet,
        app.sysinfo.selected.name,
        "имя планеты должно приходить из состояния игры"
    );

    // Esc открывает меню паузы, нативный экран под ним остаётся.
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.menu, "Esc не открыл меню паузы");
    assert!(app.sysinfo.active, "Esc закрыл нативный экран");
    app.key_event(KeyCode::Escape, true, false);
    assert!(!app.menu, "повторный Esc не закрыл меню");

    // В нативном режиме экран станции не зависит от экранной переменной
    // замороженного Z80 и не закрывается сам.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.follow_native_screens();
    assert!(app.sysinfo.active, "нативный экран закрылся вместе с Z80");

    // Повторный F7 не отправляет `P` в эмулятор.
    app.key_event(KeyCode::F7, true, false);
    assert!(app.sysinfo.active, "повторный F7 не открыл экран");
    assert_eq!(app.pending_key, None, "F7 зря отправил P в эмулятор");

    // В полёте F7 показывает нативный экран информации о планете поверх
    // симуляции, без переключения экрана Z80.
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
    app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
    app.key_event(KeyCode::F7, true, false);
    assert!(app.sysinfo.active, "F7 не открыл экран в полёте");
    assert!(
        !app.pending_sysinfo,
        "F7 в полёте не должен переключать экран Z80"
    );
    assert_eq!(app.pending_key, None, "F7 в полёте не должен отдавать P эмулятору");
}

/// F9 — нативная альтернатива экрану капитана (`L`). На станции экран
/// открывается сразу, эмулятор заморожен и `L` ему не передаётся. В
/// полёте это по-прежнему нативная отрисовка родного экрана, поэтому
/// оригиналу уходит `L`.
#[test]
fn f9_opens_captain_alternative() {
    let opts = test_options();
    // Запускаем игру до станции: снапшот сам по себе ещё на заставке.
    let mut m = boot();
    let (intro, game) = scene_markers();
    m.intro_range = intro;
    m.game_marker = game;
    for _ in 0..30 {
        m.run_frame();
    }
    let mut app = App::new(m, &opts);
    native::start_game(&mut app.machine, save_layout_kladov());
    for _ in 0..5000 {
        app.machine.run_frame();
        if !app.machine.intro_seen {
            break;
        }
    }
    assert!(!app.machine.intro_seen, "подготовка: игра не запустилась");
    assert!(
        flight::z80_is_docked(&app.machine.mem),
        "подготовка: ожидалась станция"
    );
    // На станции нативный режим уже показывает капитана. Уходим с этого
    // экрана, чтобы проверить повторное открытие по F9.
    app.close_status();
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    assert!(!app.status.active);
    app.key_event(KeyCode::F9, true, false);
    assert!(app.status.active, "F9 не открыл нативный экран");
    assert!(!app.pending_status, "F9 оставил отложенный переход");
    // Возврат в нативный режим начинается с `L` в эмулятор.
    assert!(app.pending_station_native.is_some());
    assert_eq!(app.pending_key, matrix_pos(KeyCode::KeyL));
    app.forward_input();
    let (lrow, lbit) = matrix_pos(KeyCode::KeyL).expect("L в матрице");
    assert_eq!(app.machine.keyboard[lrow] & (1 << lbit), 0);
    app.machine.run_frame();
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_PILOT_INFO;
    app.finish_pending_station_native();
    assert_eq!(app.pending_key, None, "F9 оставил отложенную клавишу");
    assert!(app.station_native, "F9 не забрал управление");

    // Ввод больше не перехватывается эмулятором.
    app.key_event(KeyCode::ArrowUp, true, false);
    app.apply_input();
    assert_eq!(app.machine.kempston, 0, "ввод ушёл в замороженный эмулятор");

    // Esc открывает меню паузы, нативный экран под ним остаётся.
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.menu, "Esc не открыл меню паузы");
    assert!(app.status.active, "Esc закрыл экран капитана");
    app.key_event(KeyCode::Escape, true, false);
    assert!(!app.menu, "повторный Esc не закрыл меню");

    // Повторный F9 не закрывает экран.
    app.key_event(KeyCode::F9, true, false);
    assert!(app.status.active, "повторный F9 закрыл экран");

    // В нативном режиме экран не зависит от экранной переменной Z80.
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.follow_native_screens();
    assert!(app.status.active, "нативный экран закрылся вместе с Z80");

    // В полёте F9 показывает нативный экран капитана поверх симуляции,
    // без переключения экрана Z80.
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.key_event(KeyCode::F1, true, false);
    assert!(app.flight.active);
    app.key_event(KeyCode::F9, true, false);
    assert!(app.status.active, "F9 не открыл нативный экран в полёте");
    assert!(
        !app.pending_status,
        "F9 в полёте не должен переключать экран Z80"
    );
    assert!(!app.flight.active, "нативный вид остался под экраном");
    assert_eq!(app.pending_key, None, "F9 в полёте не должен отдавать L эмулятору");
}

/// F5/F6 на открытой карте переключают масштаб как I/O.
#[test]
fn f5_f6_switch_map_mode() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
    app.key_event(KeyCode::KeyO, true, false);
    assert!(app.hdmap.active, "подготовка: карта не открылась");
    assert_eq!(app.hdmap.mode(), hdmap::MapMode::Local);

    app.key_event(KeyCode::F5, true, false);
    assert!(app.hdmap.active, "F5 закрыл карту");
    assert_eq!(app.hdmap.mode(), hdmap::MapMode::Galaxy);
    assert!(app.station_native, "F5 отдал управление эмулятору");
    assert_eq!(app.pending_key, None, "F5 отправил клавишу в игру");

    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active, "F6 закрыл карту");
    assert_eq!(app.hdmap.mode(), hdmap::MapMode::Local);
    assert!(app.station_native, "F6 отдал управление эмулятору");
    assert_eq!(app.pending_key, None, "F6 отправил клавишу в игру");
}

/// Карта, открытая из эмулятора по `F6`, переключается на нативные экраны
/// оригинальными клавишами, не возвращая управление Z80. Оригинальная `I`
/// в эмуляторе остаётся игровой клавишей.
#[test]
fn map_from_emulator_switches_to_native_screens() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.mem[flight::Z80_IND_DANGER] = 0;
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 7;
    app.close_status();
    app.sync_state();
    app.handoff_to_emulator();
    app.key_event(KeyCode::KeyI, true, false);
    assert!(!app.hdmap.active, "I открыла нативную карту из эмулятора");
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active, "подготовка: карта не открылась");
    assert!(app.station_emulator, "подготовка: эмулятор не активен");

    app.key_event(KeyCode::KeyL, true, false);
    assert!(!app.hdmap.active, "L не закрыл карту");
    assert!(app.status.active, "L не открыл нативный экран капитана");
    assert_eq!(
        app.pending_key,
        matrix_pos(KeyCode::KeyL),
        "L не отложен для входа в нативную станцию"
    );
    app.finish_pending_station_native();
    assert!(app.station_native, "L не забрал управление у эмулятора");
    assert!(!app.station_emulator, "L оставил эмулятор активным");
}

/// Цифры 1-4 в полёте под картой — переходы к видам, а не сырой ввод в Z80.
#[test]
fn map_digits_switch_flight_view() {
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
    app.machine.mem[flight::Z80_IND_DANGER] = 1;
    app.key_event(KeyCode::F1, true, false);
    app.key_event(KeyCode::F6, true, false);
    assert!(app.hdmap.active, "подготовка: карта не открылась");

    app.key_event(KeyCode::Digit3, true, false);
    assert!(!app.hdmap.active, "цифра 3 не закрыла карту");
    assert!(app.flight.active, "цифра 3 закрыла нативный полёт");
    assert_eq!(app.flight.view_dir, flight::ViewDir::Left);
    app.apply_input();
    let (row, bit) = matrix_pos(KeyCode::Digit3).expect("3 в матрице");
    assert_eq!(
        app.machine.keyboard[row] & (1 << bit),
        0,
        "переход не передал игре клавишу 3"
    );
}

#[test]
fn pause_menu_selection_and_actions() {
    let catalog =
        std::env::temp_dir().join(format!("elite-menu-catalog-{}.bin", std::process::id()));
    let _ = fs::remove_file(&catalog);
    storage::set_test_catalog(Some(catalog.clone()));
    let opts = test_options();
    let mut app = App::new(boot(), &opts);
    app.machine.intro_seen = false;
    app.machine.save_requested = false;
    app.key_event(KeyCode::Escape, true, false);
    assert!(app.menu);
    assert_eq!(app.menu_sel, 0);
    // Стрелка вниз двигает выбор, вверх — назад (не ниже нуля).
    app.key_event(KeyCode::ArrowDown, true, false);
    assert_eq!(app.menu_sel, 1);
    app.key_event(KeyCode::ArrowUp, true, false);
    app.key_event(KeyCode::ArrowUp, true, false);
    assert_eq!(app.menu_sel, 0, "выбор не должен уходить ниже нуля");
    // Цифра задаёт пункт напрямую, Enter по «сохранить» открывает
    // приглашение с именем и комментарием.
    app.key_event(KeyCode::Digit2, true, false);
    assert_eq!(app.menu_sel, 1);
    app.key_event(KeyCode::Enter, true, false);
    assert!(
        matches!(app.save_screen, Some(storage::SaveScreen::Save(_))),
        "меню должно открыть приглашение сохранения"
    );
    // Enter на NAME переводит фокус в COMMENT, второй Enter записывает.
    app.key_event(KeyCode::Enter, true, false);
    app.key_event(KeyCode::Enter, true, false);
    assert!(app.save_screen.is_none(), "сохранение должно закрыть экран");
    let entries = storage::read_entries_from(&catalog).unwrap();
    assert_eq!(entries.len(), 1, "запись не попала в каталог");
    assert_eq!(entries[0].data.len(), 102);
    storage::set_test_catalog(None);
    let _ = fs::remove_file(&catalog);
}

/// Экран полёта: вид из кабины занимает окно до панели, ниже — нативный
/// кокпит. Вместе они покрывают всё окно без прозрачных щелей.
/// `ELITE_DUMP_FLIGHT_SCREEN=<file>` сохраняет кадр в PPM.
#[test]
fn flight_screen_combines_view_and_cockpit() {
    let base = env!("CARGO_MANIFEST_DIR");
    let m = boot();
    let font = ZX_FONT;
    let mut fl = flight::Flight::new();
    fl.open(current_planet_color(&m.mem));
    fl.sync_from_z80(&m.mem);
    let (w, h) = (1280usize, 960usize);
    let mut hd = display::Frame::new(w, h);
    let g = cockpit::panel_geometry(w as u32, h as u32);
    fl.draw(&mut hd, &g, font);
    // Выше панели вид непрозрачен, ниже — прозрачен (там панель).
    for y in 0..g.panel_y as usize {
        assert!(
            hd.pixels()[y * w..(y + 1) * w]
                .iter()
                .all(|&p| p >> 24 == 0xFF),
            "вид из кабины не покрывает строку {y}"
        );
    }
    for y in g.panel_y as usize..h {
        assert!(
            hd.pixels()[y * w..(y + 1) * w].iter().all(|&p| p == 0),
            "вид залез на панель в строке {y}"
        );
    }
    cockpit::Cockpit::new().draw(
        &mut hd,
        font,
        cockpit::CockpitStyle::NORMAL,
        &cockpit::KLADOV_COCKPIT.read(&m.mem),
    );
    assert!(
        hd.pixels().iter().all(|&p| p >> 24 == 0xFF),
        "на стыке вида и панели осталась прозрачная щель"
    );
    if let Ok(path) = env::var("ELITE_DUMP_FLIGHT_SCREEN") {
        std::fs::create_dir_all(format!("{base}/tmp")).unwrap();
        write_ppm(&path, hd.pixels(), w, h);
    }
}

/// Меню паузы рисует видимый затемнённый пункт SAVE на заставке.
#[test]
fn intro_pause_menu_dims_save() {
    let font = ZX_FONT;
    // Цвета пунктов SAVE: непрозрачный серый на заставке и белый в игре.
    let counts = |intro: bool| {
        let mut hd = display::Frame::new(256 * 5, 192 * 5);
        draw_pause_menu(&mut hd, font, 0, intro);
        let dim = hd.pixels().iter().filter(|&&p| p == 0xFF80_8080).count();
        let white = hd.pixels().iter().filter(|&&p| p == 0xFFD7_D7D7).count();
        (dim, white)
    };
    let (dim_on_intro, white_on_intro) = counts(true);
    let (dim_in_game, white_in_game) = counts(false);
    assert!(
        dim_on_intro > 0,
        "на заставке пункт SAVE должен быть затемнён"
    );
    assert_eq!(dim_in_game, 0, "в игре SAVE не затемняется");
    assert!(
        white_on_intro < white_in_game,
        "затемнение должно уменьшать белый текст"
    );
}
