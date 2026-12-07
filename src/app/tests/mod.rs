//! Тесты оконного слоя: нативные экраны, ввод, заставка и отрисовка.
//!
//! Живут внутри модуля `app`, поэтому видят приватные поля [`App`] и его
//! методы; общие подсистемы импортируются явно.

use std::env;
use std::fs;
use std::time::Instant;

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

// Тематические подмодули (см. план разбиения крупных тестовых файлов).
mod intro;
mod input;
mod screens;
mod flight_flow;
mod jump;
mod hud;
mod market_ui;
mod saves;
mod station;
mod missions;

// --- Общие хелперы ---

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

/// Загрузка версии Кладова: снапшот сразу после запуска — на заставке.
fn boot_kladov() -> Spectrum {
    let base = env!("CARGO_MANIFEST_DIR");
    let rom = fs::read(format!("{base}/zx_bin/48.rom")).expect("zx_bin/48.rom");
    let mut m = Spectrum::new(Some(&rom));
    load_kladov_image(&mut m);
    set_kladov_cpu(&mut m);
    native::install_save(&mut m, native::KLADOV_SAVE);
    // Как и `boot::machine`, наблюдаем номер сообщения `sub_D162`: без хука
    // благодарность первой миссии после загрузки не распознаётся.
    native::install_mission_message(&mut m);
    m
}

fn kladov_options() -> Options {
    test_options()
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
