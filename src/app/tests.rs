//! Тесты оконного слоя: нативные экраны, ввод, заставка и отрисовка.
//!
//! Живут внутри модуля `app`, поэтому видят приватные поля [`App`] и его
//! методы; общие подсистемы импортируются явно.

use std::env;
use std::fs;
use std::time::{Duration, Instant};

use winit::keyboard::KeyCode;

use super::*;
use crate::boot::{load_kladov_image, set_kladov_cpu};
use crate::cli::Options;
use crate::cockpit;
use crate::display;
use crate::equip;
use crate::flight;
use crate::font::ZX_FONT;
use crate::galaxy;
use crate::headless::write_ppm;
use crate::keys::{MATRIX_MAP, kempston_bit, matrix_pos};
use crate::machine::Spectrum;
use crate::native;
use crate::splash;
use crate::storage;
use crate::ui::menu::{draw_pause_menu, menu_rect};
use crate::ui::present::{
    DebugView, SRC_H, SRC_W, blit_zx_frame, debug_button_at, debug_button_rects, draw_debug_panel,
    save_editor_button_at, save_editor_button_rect,
};
use crate::world::{
    MAX_CASH_TENTHS, commander_cash_tenths, current_planet_color, save_layout_kladov,
    scene_markers,
};

    /// Boot the real game image with the real ROM, as `main` does.
    fn boot() -> Spectrum {
        let base = env!("CARGO_MANIFEST_DIR");
        let rom = fs::read(format!("{base}/zx_bin/48.rom")).expect("zx_bin/48.rom");
        let mut m = Spectrum::new(Some(&rom));
        load_kladov_image(&mut m);
        set_kladov_cpu(&mut m);
        native::install_save(&mut m, native::KLADOV_SAVE);
        // Как и `boot::machine`, наблюдаем номер сообщения `sub_D162`: по нему
        // различаются диалоги миссий.
        native::install_mission_message(&mut m);
        m
    }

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
        let tw = "ELITE - PAUSED".len() as i32 * cell;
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

    fn test_options() -> Options {
        Options {
            headless: true,
            frames: 0,
            dump: None,
            mute: true,
            audio: false,
            wav: None,
            native: false,
            save: None,
            fullscreen: false,
            debug: false,
        }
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

    /// Короткое нажатие `F12` перебирает множители x1 → x2 → x5 → x10 → x1,
    /// автоповтор не меняет множитель, а долгое удержание сбрасывает на x1.
    #[test]
    fn f12_cycles_speeds_and_long_hold_resets() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        assert_eq!(app.speed_multiplier, 1);

        for expected in [2, 5, 10, 1] {
            let before = app.speed_multiplier;
            app.key_event(KeyCode::F12, true, false);
            app.key_event(KeyCode::F12, true, true);
            assert_eq!(
                app.speed_multiplier, before,
                "автоповтор F12 изменил множитель"
            );
            app.key_event(KeyCode::F12, false, false);
            assert_eq!(app.speed_multiplier, expected, "F12 не выбрал x{expected}");
        }

        app.key_event(KeyCode::F12, true, false);
        // Подводим момент нажатия к далёкому прошлому без риска вычесть из
        // `Instant` больше, чем прошло с начала отсчёта.
        let future = Instant::now() + Duration::from_secs(2);
        if let Some(hold) = app.speed_key_hold.as_mut() {
            hold.started = future - Duration::from_secs(2) - super::SPEED_HOLD_RESET;
        }
        app.update_speed_hold();
        assert_eq!(app.speed_multiplier, 1, "удержание F12 не сбросило x1");
        app.key_event(KeyCode::F12, false, false);
        assert_eq!(
            app.speed_multiplier, 1,
            "отпускание после долгого удержания снова сдвинуло множитель"
        );
        assert!(app.speed_key_hold.is_none());

        // Потеря фокуса не оставляет `F12` зажатой.
        app.key_event(KeyCode::F12, true, false);
        app.cancel_speed_hold();
        app.key_event(KeyCode::F12, false, false);
        assert_eq!(app.speed_multiplier, 1);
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

    /// F5 — вторая клавиша инвентаря. На станции она работает даже поверх
    /// открытой закупки; повторное нажатие не закрывает экран, а цифра `4`
    /// возвращает к закупке.
    #[test]
    fn f5_opens_inventory_on_station_and_digit4_returns_to_shop() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        app.machine.intro_seen = false;
        app.machine.mem[flight::Z80_IND_DANGER] = 0;
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;

        app.key_event(KeyCode::F4, true, false);
        assert!(app.shop.active);
        app.key_event(KeyCode::F5, true, false);
        assert!(app.inventory.is_active(), "F5 не открыл инвентарь");
        assert!(!app.shop.active, "F5 не закрыл закупку");
        assert_eq!(app.pending_key, None, "F5 отправил клавишу в эмулятор");
        app.key_event(KeyCode::F5, true, false);
        assert!(app.inventory.is_active(), "повторный F5 закрыл инвентарь");
        app.key_event(KeyCode::Digit4, true, false);
        assert!(app.shop.active, "цифра 4 не открыла закупку из инвентаря");
        assert!(!app.inventory.is_active());
    }

    /// В полёте F4 остаётся видом вправо, а F5 открывает инвентарь поверх
    /// нативного кокпита, не отправляя клавишу в Z80.
    #[test]
    fn f5_opens_inventory_over_native_flight() {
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

        app.key_event(KeyCode::F5, true, false);
        assert!(app.inventory.is_active(), "F5 не открыл инвентарь в полёте");
        assert!(!app.flight.active, "инвентарь оставил вид поверх себя");
        assert_eq!(app.pending_key, None, "F5 отправил клавишу в эмулятор");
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
        app.key_event(KeyCode::F5, true, false);
        assert!(app.inventory.is_active(), "F5 не открыл инвентарь в полёте");

        app.ensure_native_flight_in_space();
        app.sync_state();
        assert!(
            app.inventory.is_active(),
            "автооткрытие полёта закрыло инвентарь"
        );
        assert!(!app.flight.active, "полёт открылся поверх инвентаря");
        assert_eq!(app.game_state().screen, Screen::Inventory);
    }

    /// На экране эмулятора Enter остаётся игровой клавишей: повторное
    /// нажатие не поднимает нативный инвентарь. Его открывает `F5`, а кнопка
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

        app.key_event(KeyCode::F5, true, false);
        assert!(app.inventory.is_active(), "F5 не открыл инвентарь из эмулятора");

        app.key_event(KeyCode::Backquote, true, false);
        assert!(!app.inventory.is_active(), "` не скрыл инвентарь");
        assert!(app.station_emulator, "` не передал управление эмулятору");
        app.key_event(KeyCode::Backquote, true, false);
        assert!(app.inventory.is_active(), "` не вернул инвентарь");
        assert!(!app.station_emulator, "` не вернул нативный режим");
    }

    /// F1 включает нативный экран полёта и одновременно отдаёт игре клавишу 1.
    /// F1-4 под полётом — это клавиши 1-4 оригинала (виды), а `1` возвращает
    /// ZX-кадр; Esc открывает меню паузы.
    #[test]
    fn f1_opens_and_closes_flight() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        assert!(!app.flight.active);
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
        app.machine.mem[flight::Z80_IND_DANGER] = 0;
        app.sync_state();
        app.key_event(KeyCode::F1, true, false);
        assert!(app.flight.active, "F1 не открыл экран полёта");
        assert!(!app.hdmap.active && !app.shop.active);
        app.apply_input();
        let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
        assert_eq!(
            app.machine.keyboard[row] & (1 << bit),
            0,
            "F1 не передал игре клавишу 1 (бит нажатия должен быть сброшен)"
        );

        // Под экраном продолжает работать Z80, поэтому ввод должен доходить
        // до эмулятора.
        app.key_event(KeyCode::KeyS, true, false);
        app.apply_input();
        assert_eq!(
            app.machine.keyboard[1] & 0x02,
            0,
            "ввод не дошёл до эмулятора под экраном полёта"
        );
        app.key_event(KeyCode::KeyS, false, false);

        // F2-F4 — виды назад/влево/вправо и клавиши 2-4 оригинала. Это
        // работает только в полёте: на станции цифры 2/3 подавлены.
        app.machine.mem[flight::Z80_IND_DANGER] = 1;
        app.key_event(KeyCode::F2, true, false);
        assert_eq!(app.flight.view_dir, flight::ViewDir::Back);
        app.apply_input();
        let (row, bit) = matrix_pos(KeyCode::Digit2).expect("2 в матрице");
        assert_eq!(
            app.machine.keyboard[row] & (1 << bit),
            0,
            "F2 не передал игре клавишу 2"
        );
        // Поверх полёта карта тоже открывается: полёт остаётся под ней и
        // продолжается после закрытия карты.
        app.key_event(KeyCode::F6, true, false);
        assert!(app.hdmap.active, "F6 не открыл карту поверх полёта");
        app.key_event(KeyCode::F6, true, false);
        assert!(app.hdmap.active, "F6 не должен закрывать карту");
        assert!(app.flight.active, "F6 выключил полёт под картой");
        app.key_event(KeyCode::Escape, true, false);
        assert!(app.hdmap.active, "Esc не должен закрывать карту");
        // Esc открыл меню: закрываем его, чтобы F4 дошёл до переключения
        // экрана, а не до пунктов меню.
        app.key_event(KeyCode::Escape, true, false);
        assert!(!app.menu, "повторный Esc не закрыл меню");
        // F4 — переход к другому экрану (виду вправо), он закрывает карту.
        app.key_event(KeyCode::F4, true, false);
        assert!(!app.hdmap.active, "F4 не переключил экран");
        assert!(app.flight.active, "закрытие карты выключило полёт");

        // Esc — пауза, но экран остаётся выбранным; Esc снова — продолжить.
        app.key_event(KeyCode::Escape, true, false);
        assert!(app.menu && app.flight.active, "Esc не открыл меню");
        app.key_event(KeyCode::Escape, true, false);
        assert!(!app.menu && app.flight.active, "Esc не вернул в полёт");

        // `Backquote` — назад к Z80-кадру.
        app.key_event(KeyCode::Backquote, true, false);
        assert!(!app.flight.active, "Backquote не закрыл экран полёта");

        // F1 снова включает экран полёта (и остаётся включённым).
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.key_event(KeyCode::F1, true, false);
        assert!(app.flight.active);
        app.key_event(KeyCode::F1, true, false);
        assert!(
            app.flight.active,
            "F1 должен включать рендер, а не закрывать"
        );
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

    /// F10 не имеет значения в матрице ZX, но входит в Allowed F1–F10 и
    /// возвращает из эмулятора в ранее выбранный нативный экран. В нативном
    /// режиме она остаётся пустой.
    #[test]
    fn f10_returns_from_emulator_to_last_native_screen() {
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
        assert!(app.sysinfo.active, "F10 не вернул данные о планете");
        assert!(!app.station_emulator, "F10 не вернул нативный режим");

        app.key_event(KeyCode::Backquote, true, false);
        assert!(app.station_emulator, "подготовка: эмулятор не включён");
        app.key_event(KeyCode::F10, true, false);
        assert!(app.sysinfo.active, "повторный F10 не вернул экран");
        app.key_event(KeyCode::F10, true, false);
        assert!(app.sysinfo.active, "F10 в нативном режиме закрыл экран");
        assert_eq!(app.pending_key, None, "F10 ушёл в игру");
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
        for code in [KeyCode::KeyD, KeyCode::KeyB, KeyCode::Enter] {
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
    }

    /// Повторный F6 на открытой карте ставит масштаб «вся галактика», как I,
    /// и не передаёт управление эмулятору.
    #[test]
    fn f6_on_open_map_switches_to_galaxy_scale() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        app.machine.intro_seen = false;
        app.machine.mem[flight::Z80_IND_DANGER] = 0;
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
        app.key_event(KeyCode::KeyO, true, false);
        assert!(app.hdmap.active, "подготовка: карта не открылась");
        assert_eq!(app.hdmap.mode(), hdmap::MapMode::Local);

        app.key_event(KeyCode::F6, true, false);
        assert!(app.hdmap.active, "F6 закрыл карту");
        assert_eq!(app.hdmap.mode(), hdmap::MapMode::Galaxy);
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

    /// Когда Z80 уходит с вида из кабины (карта по `O`, инвентарь по `Enter`
    /// и т.п.), нативный вид закрывается и показывается настоящий экран игры.
    #[test]
    fn flight_closes_when_z80_leaves_cockpit_view() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        // Ставим игру «в полёт»: на станции `F1` — это команда вылета, и
        // нативный вид включается только после её анимации.
        app.machine.mem[flight::Z80_IND_DANGER] = 1;
        app.key_event(KeyCode::F1, true, false);
        assert!(app.flight.active);
        // Экран станции до первого полётного вида не закрывает нативный вид:
        // так идёт анимация вылета после запуска.
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
        app.follow_flight_screen();
        assert!(app.flight.active, "станция закрыла вид во время вылета");
        // Любой другой неполётный экран закрывает сразу, даже если полётный
        // вид ещё не успел появиться.
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 4;
        app.follow_flight_screen();
        assert!(
            !app.flight.active,
            "меню покупки осталось под нативным видом"
        );

        // Первый полётный экран взводит «нативный вид уже видел полёт».
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.key_event(KeyCode::F1, true, false);
        assert!(app.flight.active);
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.follow_flight_screen();
        assert!(app.flight.active);
        // Карта/инвентарь оригинала — нативный вид больше не нужен.
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 8;
        app.follow_flight_screen();
        assert!(!app.flight.active, "карта открылась под нативным видом");
    }

    /// После гибели игра уходит на заставку (`loc_739E`), снова выставляя
    /// `WhatOnScreen = 0`. До этого нативный вид должен оставаться на экране
    /// с надписью «Game Over», а на заставке — закрыться.
    #[test]
    fn flight_closes_when_game_returns_to_title() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        app.machine.mem[flight::Z80_IND_DANGER] = 1;
        app.key_event(KeyCode::F1, true, false);
        assert!(app.flight.active);

        // Гибель: оригинал ещё держит вид из кабины (`WhatOnScreen = 0`).
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.machine.mem[flight::Z80_PLAYER_GAME_OVER] = 1;
        app.follow_flight_screen();
        assert!(app.flight.active, "вид закрылся во время Game Over");

        // Оригинал на заставке: `WhatOnScreen = 0`, но это уже не кабина.
        app.machine.intro_seen = true;
        app.follow_flight_screen();
        assert!(
            !app.flight.active,
            "нативный вид остался поверх заставки"
        );
    }

    #[test]
    fn game_over_clears_ship_rotation() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        app.machine.mem[flight::Z80_IND_DANGER] = 1;
        app.key_event(KeyCode::F1, true, false);
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.machine.mem[flight::Z80_PLAYER_GAME_OVER] = 1;
        app.machine.mem[flight::Z80_HIGH_ANGLE_LR] = 0x40;
        app.machine.mem[flight::Z80_HIGH_ANGLE_DU] = 0x84;

        app.sync_flight_after_frames(1);

        assert_eq!(
            app.machine.mem[flight::Z80_HIGH_ANGLE_LR],
            0,
            "крен после гибели не обнулён"
        );
        assert_eq!(
            app.machine.mem[flight::Z80_HIGH_ANGLE_DU],
            0,
            "тангаж после гибели не обнулён"
        );
    }

    /// `F1` на станции — родная команда вылета. Нативный вид включается уже
    /// во время перехода и проигрывает свою анимацию вылета.
    #[test]
    fn f1_at_station_plays_native_launch() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        // Станционный экран оригинала.
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
        app.machine.mem[flight::Z80_IND_DANGER] = 0;
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;

        app.key_event(KeyCode::F1, true, false);
        assert!(app.flight.active, "F1 не открыл нативный вид на станции");
        assert!(app.pending_launch, "F1 на станции не запомнил вылет");
        app.apply_input();
        let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
        assert_eq!(
            app.machine.keyboard[row] & (1 << bit),
            0,
            "F1 на станции не передал игре клавишу 1"
        );

        // Идёт вылет: Z80 уже в полёте, но держит флаги перехода.
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.machine.mem[flight::Z80_IND_DANGER] = 4;
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
        app.switch_to_flight_on_transition();
        assert!(app.flight.active, "F1 не открыл нативный вид на вылете");
        assert_eq!(
            app.flight.transition_kind(),
            Some(flight::TransitionKind::Launch),
            "вылет показан не как вылет"
        );

        // Переход закончился — остаётся обычный вид вперёд.
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
        app.follow_flight_screen();
        assert!(app.flight.active, "вид закрылся после вылета");
        assert!(
            !app.flight.in_transition(),
            "анимация вылета не закончилась"
        );
        assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);
    }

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

    /// Возврат из Z80-экрана (инвентарь по `Enter`): `F1` должен сразу
    /// вернуть игру в кабину и включить нативный вид, а не требовать второго
    /// нажатия.
    #[test]
    fn f1_returns_from_z80_screen_in_one_press() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        // Игра в полёте, но открыт родной экран (например, инвентарь).
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 8;
        app.machine.mem[flight::Z80_IND_DANGER] = 1;
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
        assert!(!app.flight.active);

        app.key_event(KeyCode::F1, true, false);
        assert!(!app.flight.active, "вид открылся поверх Z80-экрана");
        assert_eq!(
            app.pending_flight,
            Some(flight::ViewDir::Forward),
            "F1 не запомнил вид для возврата"
        );
        app.apply_input();
        let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
        assert_eq!(
            app.machine.keyboard[row] & (1 << bit),
            0,
            "F1 не передал игре клавишу 1 (бит нажатия должен быть сброшен)"
        );

        // Z80 обработал клавишу и снова показывает кабину.
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.open_pending_flight();
        assert!(
            app.flight.active,
            "первый F1 не вернул нативный вид без повторного нажатия"
        );
        assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);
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

    /// Запрос вылета, оставшийся после предыдущей станции, не должен
    /// переклассифицировать новый гиперпрыжок в ролик вылета. Иначе боковой
    /// вид, выбранный во время отсчёта, остаётся и после тоннеля, и звёзды
    /// идут поперёк экрана.
    #[test]
    fn lingering_launch_request_does_not_turn_jump_into_launch() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.machine.mem[flight::Z80_IND_DANGER] = 1;
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
        app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;

        app.key_event(KeyCode::F4, true, false);
        assert_eq!(app.flight.view_dir, flight::ViewDir::Right);
        // Нативный запрос вылета ещё не сброшен после предыдущей станции.
        app.pending_launch = true;

        app.machine.mem[flight::Z80_JUMP_DOCKING] = 2;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
        app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0x15;
        app.track_jump_countdown();
        app.follow_flight_screen();
        assert_eq!(
            app.flight.transition_kind(),
            Some(flight::TransitionKind::Hyperspace),
            "прыжок с оставшимся запросом вылета показан как вылет"
        );
        assert_eq!(
            app.flight.view_dir,
            flight::ViewDir::Right,
            "отсчёт не должен сбрасывать выбранный вид"
        );

        app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
        app.switch_to_flight_on_transition();
        app.flight.sync_transition_from_live(&app.machine.mem);
        assert_eq!(
            app.flight.transition_kind(),
            Some(flight::TransitionKind::Hyperspace),
            "тоннель заменён роликом вылета"
        );
        assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);

        app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
        app.follow_flight_screen();
        assert!(!app.flight.in_transition(), "прыжок не закончился");
        assert_eq!(
            app.flight.view_dir,
            flight::ViewDir::Forward,
            "после прыжка остался боковой вид"
        );
    }

    /// Стыковка при открытом нативном виде: рендер показывает тоннель, а
    /// после посадки закрывается и не оставляет запроса на возврат.
    #[test]
    fn flight_request_cleared_after_docking() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.machine.mem[flight::Z80_IND_DANGER] = 1;
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
        app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;

        app.key_event(KeyCode::F1, true, false);
        assert!(app.flight.active);
        // Даём рендеру увидеть настоящий полётный экран.
        app.follow_flight_screen();

        // Стыковка: тоннель, затем станционный экран.
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
        app.follow_flight_screen();
        assert!(app.flight.active, "вид закрылся на время стыковки");
        assert_eq!(
            app.flight.transition_kind(),
            Some(flight::TransitionKind::Docking),
            "стыковка показана не как стыковка"
        );

        app.machine.mem[flight::Z80_IND_DANGER] = 0;
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
        app.follow_flight_screen();
        app.open_pending_flight();
        assert!(!app.flight.active, "вид включился на станции");
        assert!(app.pending_flight.is_none(), "запрос вида пережил стыковку");
    }

    /// После стыковки Z80 сбрасывает флаги перехода раньше, чем уходит с
    /// кабинного экрана. Пока он там, нативный вид обязан оставаться чёрным,
    /// а не рисовать планету и станцию «насквозь».
    #[test]
    fn docking_blackout_lasts_until_z80_leaves_cockpit() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        app.machine.intro_seen = false;
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.machine.mem[flight::Z80_IND_DANGER] = 1;
        app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
        app.flight.open(0);
        app.follow_flight_screen();

        app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
        app.follow_flight_screen();
        assert_eq!(
            app.flight.transition_kind(),
            Some(flight::TransitionKind::Docking),
            "стыковка не распознана"
        );

        // Оригинал сбросил флаги перехода, но ещё держит кабину и даже не
        // успел записать `IndDanger = 0`. Затемнение не должно зависеть от
        // этой ячейки: иначе последующая обычная сцена выглядит как космос.
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
        app.follow_flight_screen();
        assert!(app.flight.active, "вид закрылся до информационного экрана");
        assert!(app.flight.docking_blackout, "после стыковки нет затемнения");

        app.machine.mem[flight::Z80_IND_DANGER] = 0;
        app.follow_flight_screen();
        assert!(app.flight.docking_blackout, "затемнение снято раньше экрана");

        let (w, h) = (256usize * 5, 192usize * 5);
        let g = cockpit::panel_geometry(w as u32, h as u32);
        app.machine.hd.resize(w, h);
        app.machine.hd.clear(display::TRANSPARENT);
        app.flight.draw(&mut app.machine.hd, &g, ZX_FONT);
        let view = g.view();
        for y in view.y..view.y + view.h {
            for x in view.x..view.x + view.w {
                assert_eq!(
                    app.machine.hd.pixels()[y as usize * w + x as usize],
                    0xFF00_0000,
                    "в виде после стыковки рисуется не фон ({x},{y})"
                );
            }
        }

        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
        app.follow_flight_screen();
        assert!(!app.flight.active, "вид не закрылся на станционном экране");
        assert!(!app.flight.docking_blackout, "затемнение не снято");
    }

    /// После посадки снимок сцены сбрасывается: пока станция заморожена, он
    /// хранил бы вид до стыковки и подменил бы сцену после вылета.
    #[test]
    fn docking_drops_stale_scene_snapshot() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        app.was_at_station = false;
        let marker = crate::world::snapshot_marker();
        app.machine.snapshot_marker = Some(marker);
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x11;
        app.machine.note_pc(marker);
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x22;
        assert_eq!(
            app.machine.game_state()[flight::Z80_WHAT_ON_SCREEN],
            0x11,
            "снимок до посадки ещё не сброшен"
        );

        app.machine.mem[flight::Z80_IND_DANGER] = 0;
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_PILOT_INFO;
        app.sync_docking_snapshot();
        assert!(!app.machine.game_snapshot_valid, "посадка не сбросила снимок");
        assert_eq!(
            app.machine.game_state()[flight::Z80_WHAT_ON_SCREEN],
            flight::Z80_SCREEN_PILOT_INFO,
            "после сброса рендер видит живую память"
        );
        app.sync_docking_snapshot();
        assert!(app.was_at_station, "признак станции не сохранился");
    }

    /// Снимок, снятый на станции перед нажатием `F1`, не должен доживать до
    /// конца вылета: ролик не возвращается в `PrintCompass`, и первый обычный
    /// кадр полёта иначе показал бы сцену посадки.
    #[test]
    fn launch_drops_stale_scene_snapshot() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        let marker = crate::world::snapshot_marker();
        app.machine.snapshot_marker = Some(marker);
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x11;
        app.machine.note_pc(marker);
        assert!(app.machine.game_snapshot_valid, "снимок не снят");
        assert_eq!(
            app.machine.game_state()[flight::Z80_WHAT_ON_SCREEN],
            0x11,
            "снимок должен хранить сцену посадки"
        );

        app.machine.intro_seen = false;
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
        app.machine.mem[flight::Z80_IND_DANGER] = 0;
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
        app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
        app.pending_launch = true;
        app.switch_to_flight_on_transition();
        assert_eq!(
            app.flight.transition_kind(),
            Some(flight::TransitionKind::Launch),
            "вылет не начался"
        );
        app.sync_flight_after_frames(1);
        assert!(!app.machine.game_snapshot_valid, "вылет не сбросил старый снимок");
        assert_eq!(
            app.machine.game_state()[flight::Z80_WHAT_ON_SCREEN],
            0x0B,
            "после сброса нужна живая память"
        );
    }

    /// `F1` на станции должен запускать вылет, даже если кадр рендера попал
    /// между фиксированными кадрами Z80. Раньше одноразовая клавиша `1`
    /// переносилась в матрицу на каждом кадре рендера и стиралась следующим
    /// кадром до шага эмуляции: игра оставалась на станции, а приложение
    /// показывало экран эмулятора вместо нативного вылета.
    #[test]
    fn f1_launch_survives_frame_without_z80_step() {
        let opts = kladov_options();
        let mut m = boot_kladov();
        let (intro, game) = scene_markers();
        m.intro_range = intro;
        m.game_marker = game;
        for _ in 0..30 {
            m.run_frame();
        }
        native::start_game(&mut m, save_layout_kladov());
        for _ in 0..1500 {
            m.run_frame();
        }
        let mut app = App::new(m, &opts);
        app.key_event(KeyCode::F1, true, false);
        assert!(!app.station_native, "F1 не снял нативный режим станции");
        assert!(app.pending_launch, "F1 не запомнил вылет");
        // Нативный вид открывается сразу, до шага Z80: кадр между нажатием и
        // эмуляцией не показывает ни эмулятор, ни экран капитана.
        app.sync_state();
        assert_eq!(
            app.state.screen,
            crate::state::Screen::Flight,
            "F1 не открыл нативный вид до начала вылета"
        );

        // Кадр рендера без шага Z80: ввод не переносится в эмулятор, но
        // отложенная клавиша и запрос вылета должны сохраниться.
        app.machine.release_all_keys();
        assert!(
            app.pending_key.is_some(),
            "клавиша 1 потерялась до шага Z80"
        );
        assert!(app.pending_launch, "запрос вылета потерялся до шага Z80");

        // Следующий кадр рендера уже выполняет кадр Z80.
        app.apply_input();
        let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
        assert_eq!(
            app.machine.keyboard[row] & (1 << bit),
            0,
            "F1 не передал игре клавишу 1 (бит нажатия должен быть сброшен)"
        );
        app.machine.run_frame();
        app.switch_to_flight_on_transition();
        app.open_pending_flight();
        assert!(app.flight.active, "вылет не начался после кадра без Z80");
        assert_eq!(app.flight.transition_kind(), Some(flight::TransitionKind::Launch));
    }

    /// `F1` из нативной закупки закрывает окно, открывает нативный вид и
    /// отправляет клавишу `1` в Z80.
    #[test]
    fn f1_launch_from_shop_closes_shop_and_sends_key() {
        let opts = kladov_options();
        let mut m = boot_kladov();
        let (intro, game) = scene_markers();
        m.intro_range = intro;
        m.game_marker = game;
        for _ in 0..30 {
            m.run_frame();
        }
        native::start_game(&mut m, save_layout_kladov());
        for _ in 0..1500 {
            m.run_frame();
        }
        let mut app = App::new(m, &opts);
        app.open_shop();
        assert!(app.shop.active, "закупка не открылась");
        app.sync_state();
        assert_eq!(app.state.screen, crate::state::Screen::EquipShop);

        app.key_event(KeyCode::F1, true, false);
        app.sync_state();
        assert!(!app.shop.active, "F1 не закрыл закупку");
        assert!(app.flight.active, "F1 из закупки не открыл нативный вид");
        assert_eq!(
            app.state.screen,
            crate::state::Screen::Flight,
            "F1 из закупки не переключил экран на полёт"
        );
        assert!(app.pending_launch, "F1 из закупки не запомнил вылет");

        // Ветка закупки в `App::frame` передаёт одноразовую клавишу до шага Z80.
        app.forward_pending_key();
        let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
        assert_eq!(
            app.machine.keyboard[row] & (1 << bit),
            0,
            "F1 из закупки не передал игре клавишу 1"
        );
        app.machine.run_frame();
        app.switch_to_flight_on_transition();
        assert!(app.flight.active, "вылет из закупки не начался");
        assert_eq!(app.flight.transition_kind(), Some(flight::TransitionKind::Launch));
        assert!(!app.shop.active, "закупка не закрылась при вылете");
    }

    /// `F1` закрывает любое нативное окно станции, сразу открывает вид F1 и
    /// передаёт игре клавишу `1`: окно не должно остаться поверх вылета.
    #[test]
    fn f1_launch_closes_every_station_overlay() {
        let opts = kladov_options();
        for overlay in 0..8 {
            let mut app = station_app(&opts);
            match overlay {
                0 => app.open_shop(),
                1 => app.open_inventory(),
                2 => app.open_status(),
                3 => app.open_planet_info(),
                4 => app.open_market(),
                5 => app.open_sysinfo(),
                6 => app.open_hdmap(),
                7 => app.docked.show(),
                _ => unreachable!(),
            }
            app.sync_state();
            assert_ne!(
                app.state.screen,
                crate::state::Screen::Flight,
                "подготовка: окно {overlay} не открылось"
            );

            app.key_event(KeyCode::F1, true, false);
            app.sync_state();
            assert_eq!(
                app.state.screen,
                crate::state::Screen::Flight,
                "F1 не открыл вид F1 из окна {overlay}"
            );
            assert!(
                !app.shop.active
                    && !app.inventory.is_active()
                    && !app.status.active
                    && !app.sysinfo.active
                    && !app.market.native
                    && !app.hdmap.active
                    && !app.docked.is_active(),
                "F1 оставил окно {overlay} открытым"
            );
            assert!(app.pending_launch, "F1 из окна {overlay} не запомнил вылет");
            assert!(
                app.pending_key.is_some(),
                "F1 из окна {overlay} не подготовил клавишу 1"
            );

            app.apply_input();
            let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
            assert_eq!(
                app.machine.keyboard[row] & (1 << bit),
                0,
                "F1 из окна {overlay} не передал игре клавишу 1"
            );
            // Синтетическая станция не исполняет код вылета, поэтому флаги
            // перехода ставим так же, как это сделал бы Z80.
            app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
            app.machine.mem[flight::Z80_IND_DANGER] = 4;
            app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
            app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
            app.switch_to_flight_on_transition();
            assert_eq!(
                app.flight.transition_kind(),
                Some(flight::TransitionKind::Launch),
                "вылет из окна {overlay} показан не как вылет"
            );
        }
    }

    /// После явного выхода в эмулятор на станции `F1` должен открыть нативный
    /// вид и отправить клавишу `1`, а не оставить экран Z80.
    #[test]
    fn f1_after_emulator_handoff_opens_native_flight_and_sends_key() {
        let opts = kladov_options();
        let mut m = boot_kladov();
        let (intro, game) = scene_markers();
        m.intro_range = intro;
        m.game_marker = game;
        for _ in 0..30 {
            m.run_frame();
        }
        native::start_game(&mut m, save_layout_kladov());
        for _ in 0..1500 {
            m.run_frame();
        }
        let mut app = App::new(m, &opts);
        app.handoff_to_emulator();
        app.sync_state();
        assert!(matches!(
            app.state.screen,
            crate::state::Screen::Emulator(_)
        ));

        app.key_event(KeyCode::F1, true, false);
        app.sync_state();
        assert_eq!(
            app.state.screen,
            crate::state::Screen::Flight,
            "F1 после выхода в эмулятор не открыл нативный вид"
        );
        assert!(app.flight.active, "F1 не открыл полёт после выхода в эмулятор");
        assert!(app.station_emulator, "F1 не запустил эмулятор");
        app.apply_input();
        let (row, bit) = matrix_pos(KeyCode::Digit1).expect("1 в матрице");
        assert_eq!(
            app.machine.keyboard[row] & (1 << bit),
            0,
            "F1 после выхода в эмулятор не отправил клавишу 1"
        );
        app.machine.run_frame();
        app.switch_to_flight_on_transition();
        assert!(app.flight.active, "вылет после выхода в эмулятор не начался");
        assert_eq!(app.flight.transition_kind(), Some(flight::TransitionKind::Launch));
    }

    /// Реальная игра: `F1` на станции запускает вылет, нативный рендер
    /// включается уже во время перехода и показывает свою анимацию вылета.
    #[test]
    fn real_launch_shows_native_transition() {
        let opts = kladov_options();
        let mut m = boot_kladov();
        let (intro, game) = scene_markers();
        m.intro_range = intro;
        m.game_marker = game;
        for _ in 0..30 {
            m.run_frame();
        }
        native::start_game(&mut m, save_layout_kladov());
        // Даём игре дойти до станции.
        for _ in 0..1500 {
            m.run_frame();
        }
        assert_eq!(
            m.mem[flight::Z80_IND_DANGER],
            0,
            "игра не оказалась на станции"
        );
        assert_eq!(
            m.mem[flight::Z80_WHAT_ON_SCREEN],
            0x0B,
            "игра не на станционном экране"
        );

        let mut app = App::new(m, &opts);
        app.key_event(KeyCode::F1, true, false);
        assert!(app.flight.active, "F1 не открыл нативный вид сразу");
        assert!(
            app.flight.transition_kind().is_none(),
            "анимация вылета началась до шага Z80"
        );
        app.apply_input();

        // Ждём, пока оригинал начнёт переход вылета: нативный вид уже открыт,
        // остаётся запустить анимацию, не дожидаясь её конца.
        let mut frames = 0;
        while frames < 1500 && app.flight.transition_kind().is_none() {
            app.machine.run_frame();
            // Как в настоящем кадре: приложение распознаёт переход и запускает
            // анимацию сразу с первым шагом Z80.
            app.switch_to_flight_on_transition();
            app.open_pending_flight();
            frames += 1;
        }
        assert!(app.flight.active, "F1 не включил вид во время вылета");
        assert_eq!(
            app.flight.transition_kind(),
            Some(flight::TransitionKind::Launch),
            "вылет показан не как вылет"
        );
        assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);

        // Переход заканчивается — остаётся обычный нативный полёт.
        let mut frames = 0;
        while frames < 1500 && app.flight.in_transition() {
            app.machine.run_frame();
            app.follow_flight_screen();
            frames += 1;
        }
        assert!(
            !app.flight.in_transition(),
            "анимация вылета не закончилась"
        );
        assert!(app.flight.active, "вид закрылся после вылета");
    }

    /// В настоящем полёте `F4` — это оригинальный вид вправо, а не закупка.
    #[test]
    fn f4_in_flight_does_not_open_shop() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.machine.mem[flight::Z80_IND_DANGER] = 1;
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;

        app.key_event(KeyCode::F4, true, false);
        assert!(app.flight.active, "F4 не включил нативный вид");
        assert!(!app.shop.active, "F4 открыл закупку в полёте");
        assert_eq!(app.flight.view_dir, flight::ViewDir::Right);
        app.apply_input();
        let (row, bit) = matrix_pos(KeyCode::Digit4).expect("4 в матрице");
        assert_eq!(
            app.machine.keyboard[row] & (1 << bit),
            0,
            "F4 в полёте не передал игре клавишу 4"
        );
    }

    /// `F2`-`F4` в полёте переключают нативные виды назад/влево/вправо.
    #[test]
    fn f2_f4_in_flight_switch_views() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.machine.mem[flight::Z80_IND_DANGER] = 1;
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 0;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;

        for (fkey, view) in [
            (KeyCode::F1, flight::ViewDir::Forward),
            (KeyCode::F2, flight::ViewDir::Back),
            (KeyCode::F3, flight::ViewDir::Left),
            (KeyCode::F4, flight::ViewDir::Right),
        ] {
            app.key_event(fkey, true, false);
            assert!(app.flight.active, "{fkey:?} не открыл нативный вид");
            assert_eq!(app.flight.view_dir, view, "{fkey:?}: не тот вид");
            assert!(!app.shop.active, "{fkey:?} открыл закупку");
        }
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

    /// Цвет планеты для экрана полёта берётся из памяти игры.
    #[test]
    fn current_planet_color_reads_live_memory() {
        let m = boot();
        let color = current_planet_color(&m.mem);
        assert_eq!(color >> 24, 0xFF, "цвет планеты должен быть непрозрачным");
    }

    /// Загрузка версии Кладова: снапшот сразу после запуска — на заставке.
    fn boot_kladov() -> Spectrum {
        let base = env!("CARGO_MANIFEST_DIR");
        let rom = fs::read(format!("{base}/zx_bin/48.rom")).expect("zx_bin/48.rom");
        let mut m = Spectrum::new(Some(&rom));
        load_kladov_image(&mut m);
        set_kladov_cpu(&mut m);
        native::install_save(&mut m, native::KLADOV_SAVE);
        m
    }

    fn kladov_options() -> Options {
        test_options()
    }

    /// `JumpCounter+1` бит 7 — маркер выдачи миссии после гиперпрыжка
    /// (`loc_DE2F`). В галактике 0 original пропускает выдачу, поэтому
    /// тестовая отгрузка должна стартовать в галактике 1.
    #[test]
    fn jump_issues_mission1_from_save_flag() {
        for (galaxy, expected) in [(0u8, 0u8), (1, 1)] {
            let mut m = boot_kladov();
            m.mem[0xD062] = 0x80; // PilotRating2
            m.mem[0xD063] = 0x00; // JumpCounter
            m.mem[0xD064] = 0x80; // JumpCounter+1: маркер миссии
            m.mem[0xD065] = galaxy; // PilotNumGalaxy
            m.mem[0xD081] = 0x00; // PilotMission1
            m.mem[0xD0B0] = 0x00; // PilotExtWeapon
            m.cpu.pc = 0xDDF7; // loc_DDF7

            let mut cpu = std::mem::take(&mut m.cpu);
            for _ in 0..40 {
                cpu.step(&mut m);
                if m.mem[0xD081] != 0 {
                    break;
                }
            }
            m.cpu = cpu;
            assert_eq!(m.mem[0xD081], expected,
                "галактика {galaxy}: миссия не выдалась как ожидалось");
        }
    }

    /// Игра на станционном экране без открытых наложений.
    fn station_app(opts: &Options) -> App<'_> {
        let mut m = boot();
        m.intro_seen = false;
        m.mem[flight::Z80_WHAT_ON_SCREEN] = 0x0B;
        m.mem[flight::Z80_IND_DANGER] = 0;
        m.mem[flight::Z80_JUMP_DOCKING] = 0;
        m.mem[flight::Z80_FLG_JUMP_DOCKING] = 0;
        m.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
        App::new(m, opts)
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
        // Загрузка по цифре 3 открывает полноэкранную таблицу.
        app.key_event(KeyCode::Digit3, true, false);
        app.key_event(KeyCode::Enter, true, false);
        app.key_event(KeyCode::Enter, false, false);
        assert!(
            matches!(app.save_screen, Some(storage::SaveScreen::Load(_))),
            "загрузка должна открыть таблицу"
        );
        // Запись в таблице: Enter грузит её и закрывает экран.
        let data = native::commander_snapshot(&mut app.machine, save_layout_kladov());
        app.save_screen = Some(storage::SaveScreen::Load(storage::LoadList {
            entries: vec![storage::Entry {
                name: "TEST".to_string(),
                comment: String::new(),
                saved_at: 0,
                data,
            }],
            sel: 0,
            status: String::new(),
            confirm_delete: false,
            confirm_overwrite: false,
        }));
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
            matches!(app.save_screen, Some(storage::SaveScreen::Load(_))),
            "меню должно открыть таблицу загрузки"
        );
        // Берём запись из подготовленного файла и выбираем её в таблице.
        let entry = storage::entry_from_save_file(std::path::Path::new(&path)).unwrap();
        app.save_screen = Some(storage::SaveScreen::Load(storage::LoadList {
            entries: vec![entry],
            sel: 0,
            status: String::new(),
            confirm_delete: false,
            confirm_overwrite: false,
        }));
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

    /// Стыковка и вылет из любого экрана включают передний вид и анимацию.
    #[test]
    fn docking_and_launch_switch_to_front_view_from_other_screens() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        app.machine.intro_seen = false;
        app.machine.mem[flight::Z80_IND_DANGER] = 1;
        app.machine.mem[flight::Z80_WHAT_ON_SCREEN] = 0;
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
        app.machine.mem[flight::Z80_FLG_JUMP_DOCKING] = 1;
        app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 0;
        // В кадре состояние до эмуляции уже показывает космос — по нему и
        // отличаем стыковку от вылета.
        app.sync_state();
        app.switch_to_flight_on_transition();
        assert_eq!(
            app.flight.transition_kind(),
            Some(flight::TransitionKind::Docking),
            "стыковка не показана анимацией"
        );
        assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);

        app.flight.close();
        // При вылете оригинал сразу пишет `IndDanger = 4`, поэтому саму
        // команду вылета запоминает приложение — по ней и выбираем анимацию.
        app.machine.mem[flight::Z80_IND_DANGER] = 4;
        app.pending_launch = true;
        app.flight_emulator = true;
        app.switch_to_flight_on_transition();
        assert!(app.flight.active, "вылет не открыл нативный вид из эмулятора");
        assert!(!app.flight_emulator);
        assert_eq!(
            app.flight.transition_kind(),
            Some(flight::TransitionKind::Launch),
            "вылет показан не как вылет"
        );
        assert!(!app.pending_launch, "запрос вылета не был израсходован");
        assert_eq!(app.flight.view_dir, flight::ViewDir::Forward);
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

    /// Ускорение эмуляции рисуется зелёным в верхней левой клетке рамки,
    /// а обычная скорость `x1` кадр не засоряет.
    #[test]
    fn speed_indicator_green_in_top_left_when_accelerated() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        let (w, h) = (1024usize, 768usize);
        app.state.screen = Screen::Flight;
        app.machine.hd.resize(w, h);

        let g = cockpit::panel_geometry(w as u32, h as u32);
        let view = g.view();
        let scale = (h as f32 / 300.0).floor().max(1.0) as usize;
        app.machine.hd.clear(display::TRANSPARENT);
        app.draw_speed_indicator();
        assert!(
            app.machine.hd.pixels().iter().all(|&p| p == display::TRANSPARENT),
            "индикатор нарисован при x1"
        );
        for multiplier in [2, 5, 10] {
            app.speed_multiplier = multiplier;
            app.machine.hd.clear(display::TRANSPARENT);
            app.draw_speed_indicator();
            let green: Vec<(usize, usize)> = app
                .machine
                .hd
                .pixels()
                .iter()
                .enumerate()
                .filter(|&(_, &p)| p == cockpit::DANGER_GREEN)
                .map(|(i, _)| (i % w, i / w))
                .collect();
            assert!(!green.is_empty(), "индикатор x{multiplier} не нарисован");
            assert!(
                app.machine.hd.pixels().iter().all(|&p| {
                    p == display::TRANSPARENT || p == cockpit::DANGER_GREEN
                }),
                "индикатор x{multiplier} содержит другие цвета"
            );
            let (min_x, max_x) = green
                .iter()
                .fold((usize::MAX, 0), |(lo, hi), &(x, _)| (lo.min(x), hi.max(x)));
            let (min_y, max_y) = green
                .iter()
                .fold((usize::MAX, 0), |(lo, hi), &(_, y)| (lo.min(y), hi.max(y)));
            assert!(
                min_x >= view.x.max(0) as usize
                    && max_x < (view.x + 4 * 8 * scale as i32).max(0) as usize,
                "индикатор x{multiplier} вышел за левую клетку рамки"
            );
            assert!(
                min_y >= view.y.max(0) as usize
                    && max_y < (view.y + 2 * 8 * scale as i32).max(0) as usize,
                "индикатор x{multiplier} вышел за верхнюю строку рамки"
            );
        }
    }

    /// Индикатор множителя рисуется на всех экранах: в кокпите, на карте,
    /// информационных экранах, заставке и на экране эмулятора.
    #[test]
    fn speed_indicator_visible_on_every_screen() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        let (w, h) = (1024usize, 768usize);
        app.machine.hd.resize(w, h);
        app.speed_multiplier = 5;

        let screens = [
            Screen::Flight,
            Screen::Animation(crate::state::Animation::Hyperspace),
            Screen::Intro,
            Screen::GalacticMap,
            Screen::EquipShop,
            Screen::PilotStatus,
            Screen::PlanetInfo,
            Screen::Market,
            Screen::Emulator(crate::state::OriginalScreen::FrontView),
        ];
        for screen in screens {
            app.state.screen = screen;
            app.machine.hd.clear(display::TRANSPARENT);
            app.draw_speed_indicator();
            assert!(
                app.machine.hd.pixels().contains(&cockpit::DANGER_GREEN),
                "индикатор не нарисован на экране {screen:?}"
            );
        }
    }

    /// На экране эмулятора рамку рисует Z80, поэтому множитель отодвинут от
    /// края кадра дополнительной клеткой по обеим осям.
    #[test]
    fn speed_indicator_is_further_inset_in_emulator() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        let (w, h) = (1024usize, 768usize);
        app.machine.hd.resize(w, h);
        app.speed_multiplier = 2;

        let mut position = |screen: Screen| {
            app.state.screen = screen;
            app.machine.hd.clear(display::TRANSPARENT);
            app.draw_speed_indicator();
            app.machine
                .hd
                .pixels()
                .iter()
                .enumerate()
                .filter(|&(_, &p)| p == cockpit::DANGER_GREEN)
                .map(|(i, _)| (i % w, i / w))
                .min()
                .expect("индикатор не нарисован")
        };
        let (flight_x, flight_y) = position(Screen::Flight);
        let (emu_x, emu_y) = position(Screen::Emulator(crate::state::OriginalScreen::FrontView));
        assert!(emu_x > flight_x, "в эмуляторе множитель не сдвинулся вправо");
        assert!(emu_y > flight_y, "в эмуляторе множитель не сдвинулся вниз");
    }

    /// При отсчёте гиперпрычка множитель сдвигается вправо от числа в той же
    /// строке, чтобы они не перекрывали друг друга.
    #[test]
    fn speed_indicator_moves_aside_for_countdown() {
        let opts = test_options();
        let mut app = App::new(boot(), &opts);
        let (w, h) = (1024usize, 768usize);
        app.machine.hd.resize(w, h);
        app.speed_multiplier = 2;

        let min_x = |app: &App<'_>| {
            app.machine
                .hd
                .pixels()
                .iter()
                .enumerate()
                .filter(|&(_, &p)| p == cockpit::DANGER_GREEN)
                .map(|(i, _)| i % w)
                .min()
                .expect("индикатор не нарисован")
        };
        app.draw_speed_indicator();
        let plain = min_x(&app);

        app.machine.mem[flight::Z80_JUMP_COUNTDOWN] = 10;
        app.machine.mem[flight::Z80_JUMP_DOCKING] = 1;
        app.machine.mem[flight::Z80_IND_DANGER] = 4;
        app.machine.hd.clear(display::TRANSPARENT);
        app.draw_speed_indicator();
        assert!(
            min_x(&app) > plain,
            "множитель не сдвинулся от отсчёта гиперпрыжка"
        );
    }

    /// Игра уже запущена, корабль на станции: отсюда открывается страница
    /// commander, с которой и начинается миссия по `Y`.
    fn docked_machine() -> Spectrum {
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
        m
    }

    /// Nova уже сработала при гиперпрыжке: original поставил `PilotMission1`
    /// и маркер выдачи, но не посадил пассажиров. Трюм ещё доступен для торговли.
    fn prepare_nova_trigger(app: &mut App<'_>) {
        let mem = &mut app.machine.mem;
        mem[flight::Z80_IND_DANGER] = 0;
        mem[0xD062] = 0; // ранг ниже морской пехоты: беженцы, не десант
        mem[0xD063] = 1;
        mem[0xD065] = 0;
        mem[0xD081] = 1; // `loc_DE6F`: миссия ждёт предложения в зоне боёв
        mem[0xD08F] = 0x02;
        mem[0xD0B0] = 0x01;
        mem[0xD06B] = 7; // груз ещё можно продать до посадки беженцев
        mem[0xD097] = 0x40;
        mem[0xD099] = 0;
        mem[0xD09A] = 0;
        app.machine.invalidate_game_snapshot();
    }

    /// Открыть нативный рынок и дождаться, пока станция перейдёт под его
    /// управление: только тогда сделка может отдать original клавишу `2`/`3`.
    fn open_native_market(app: &mut App<'_>) {
        app.key_event(KeyCode::F8, true, false);
        app.machine.run_frame();
        app.finish_pending_station_native();
        assert!(app.market.native, "рынок не открылся");
    }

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

    /// Продажа на рынке отправляет original клавишу `3`; original сам снимает
    /// пассажиров, печатает благодарность и вызывает `SetMaxTonnage`.
    #[test]
    fn market_sell_completes_first_mission() {
        let opts = test_options();
        let mut app = App::new(docked_machine(), &opts);
        prepare_nova_trigger(&mut app);
        // Следующий прыжок снял `PilotMission1`, но пассажиры ещё в трюме.
        app.machine.mem[0xD081] = 0;
        app.machine.mem[0xD0B0] = 0x21;
        // Вне зоны активных боёв `sub_7FA1` разрешает сдачу беженцев.
        app.machine.mem[0xD097] = 0;
        app.machine.invalidate_game_snapshot();
        open_native_market(&mut app);
        assert_eq!(
            app.mission_action(),
            Some(crate::status::MissionAction::Unload)
        );

        app.key_event(KeyCode::ArrowLeft, true, false);
        assert!(app.market_mission.is_some(), "сеанс сдачи не начался");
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
