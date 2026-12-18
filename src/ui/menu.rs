//! Pause overlay for the HD layer.
//!
//! Esc pause menu keeps the existing native look.
//! Shift-pause (Kladov emulator pause mode) shows toggle hints and current
//! states. The UI receives a ready-made snapshot and does not read emulator
//! memory.

use crate::app::pause_controls::PauseToggleSnapshot;
use crate::display;

/// Background is black, like other native panels.
const BG: u32 = 0xFF00_0000;
/// White frame and normal text.
const FRAME: u32 = crate::cockpit::FRAME_COLOR;
/// Cyan label color.
const LABEL: u32 = 0xFF00_D7D7;
/// Dimmed unavailable item.
const DIM: u32 = 0xFF80_8080;
/// Selection highlight.
const SELECT_BG: u32 = 0xFF00_5458;
/// Green status for enabled toggles.
const ON: u32 = 0xFF00_FF5A;
/// Amber status for alternate/attention toggles.
const ALT: u32 = 0xFFFF_D700;

const TITLE: &str = "     Paused     ";
/// Index of "Save" in the menu list.
const SAVE_ITEM: usize = 1;
const ITEMS: [&str; 4] = ["1  Resume", "2  Save", "3  Load", "4  Quit Game"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MenuRect {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) w: usize,
    pub(crate) h: usize,
}

struct Layout {
    rect: MenuRect,
    text: usize,
    border: i32,
    cell: i32,
    line: i32,
    row_h: i32,
    title_y: i32,
    first_row_y: i32,
}

fn layout(width: usize, height: usize) -> Layout {
    let text = (height as f32 / 300.0).floor().max(1.0) as usize;
    let cell = 8 * text as i32;
    let line = cell;
    let row_h = line + line / 2;
    let border = crate::cockpit::LINE.max(1);
    let pad = cell.max(border + 1);
    let title_w = TITLE.len() as i32 * cell;
    let w = (title_w + 2 * (pad + border)).max(0) as usize;
    let h = (2 * border + 2 * pad + line + line / 2 + ITEMS.len() as i32 * row_h).max(0) as usize;
    let x = (width as i32 - w as i32) / 2;
    let y = (height as i32 - h as i32) / 2;
    let top = y + border + pad;
    Layout {
        rect: MenuRect { x, y, w, h },
        text,
        border,
        cell,
        line,
        row_h,
        title_y: top,
        first_row_y: top + line + line / 2,
    }
}

#[cfg(test)]
pub(crate) fn menu_rect(width: usize, height: usize) -> MenuRect {
    layout(width, height).rect
}

/// Draw Esc pause menu over the frozen frame.
pub(crate) fn draw_pause_menu(frame: &mut display::Frame, font: &[u8], sel: usize, save_disabled: bool) {
    let l = layout(frame.width, frame.height);
    let r = l.rect;
    let b = l.border.max(1);
    let bw = b as usize;

    frame.fill_rect(r.x, r.y, r.w, r.h, BG);
    frame.fill_rect(r.x, r.y, r.w, bw, FRAME);
    frame.fill_rect(r.x, r.y + r.h as i32 - b, r.w, bw, FRAME);
    frame.fill_rect(r.x, r.y, bw, r.h, FRAME);
    frame.fill_rect(r.x + r.w as i32 - b, r.y, bw, r.h, FRAME);

    let tx = r.x + b + l.cell;
    draw_two_tone_text(frame, font, tx, l.title_y, TITLE, FRAME, LABEL, l.text);

    for (i, text) in ITEMS.iter().enumerate() {
        let ry = l.first_row_y + i as i32 * l.row_h;
        let dimmed = save_disabled && i == SAVE_ITEM;
        let selected = i == sel && !dimmed;
        if selected {
            let pad = 2 * l.text as i32;
            frame.fill_rect(
                r.x + b,
                ry - pad,
                r.w.saturating_sub(2 * bw),
                (l.line + 2 * pad) as usize,
                SELECT_BG,
            );
        }
        let (number, label) = text.split_once("  ").unwrap_or((text, ""));
        let number_color = if dimmed { DIM } else if selected { FRAME } else { LABEL };
        let label_color = if dimmed { DIM } else { FRAME };
        frame.draw_text(font, tx, ry, number, number_color, l.text);
        frame.draw_text(font, tx + 2 * l.cell, ry, label, label_color, l.text);
    }
}

struct HintRow {
    key: &'static str,
    label: &'static str,
    state: &'static str,
    color: u32,
}

fn hint_rows(snapshot: PauseToggleSnapshot) -> [HintRow; 8] {
    [
        HintRow { key: "Y", label: "Invert up/down", state: if snapshot.invert_y { "On" } else { "Off" }, color: if snapshot.invert_y { ON } else { DIM } },
        HintRow { key: "B", label: "Controls invert", state: if snapshot.controls_invert { "On" } else { "Off" }, color: if snapshot.controls_invert { ON } else { DIM } },
        HintRow { key: "R", label: "Recentering", state: if snapshot.recentering { "On" } else { "Off" }, color: if snapshot.recentering { ON } else { DIM } },
        HintRow { key: "D", label: "Dumping", state: if snapshot.dumping { "On" } else { "Off" }, color: if snapshot.dumping { ON } else { DIM } },
        HintRow { key: "C", label: "Compass mode", state: if snapshot.compass_bodies { "Planet+Sun" } else { "Planet" }, color: if snapshot.compass_bodies { ON } else { LABEL } },
        HintRow { key: "L", label: "Scanner", state: if snapshot.locator_kladov { "Kladov" } else { "Classic" }, color: if snapshot.locator_kladov { ALT } else { LABEL } },
        HintRow { key: "A", label: "Laser mounts (Mk4)", state: if snapshot.laser_swap_available { "Swap" } else { "No Mk4" }, color: if snapshot.laser_swap_available { LABEL } else { DIM } },
        HintRow { key: "F", label: "Targon search", state: if snapshot.targon_search { "On" } else { "Off" }, color: if snapshot.targon_search { ON } else { DIM } },
    ]
}

/// Draw Kladov Shift-pause toggle overlay.
///
/// Shows available pause-mode keys and current states. UI receives a snapshot
/// from the pause-controls component and does not access emulator memory.
pub(crate) fn draw_pause_controls_overlay(
    frame: &mut display::Frame,
    font: &[u8],
    toggles: PauseToggleSnapshot,
) {
    let hints = hint_rows(toggles);
    let text = (frame.height as f32 / 420.0).floor().max(1.0) as usize;
    let cell = 8 * text as i32;
    let line = cell;
    let row_h = line + (line / 4).max(1);
    let border = crate::cockpit::LINE.max(1);
    let pad = cell;
    let title = "Pause";
    let footer = "Space: Resume";
    let w = (cell * 38 + 2 * (pad + border)).max(0) as usize;
    let h = (2 * border + 2 * pad + line + line / 2 + hints.len() as i32 * row_h + line / 2 + line)
        .max(0) as usize;
    let x = (frame.width as i32 - w as i32) / 2;
    let y = (frame.height as i32 - h as i32) / 2;
    let bw = border as usize;
    frame.fill_rect(x, y, w, h, BG);
    frame.fill_rect(x, y, w, bw, FRAME);
    frame.fill_rect(x, y + h as i32 - border, w, bw, FRAME);
    frame.fill_rect(x, y, bw, h, FRAME);
    frame.fill_rect(x + w as i32 - border, y, bw, h, FRAME);

    let tx = x + border + pad;
    draw_two_tone_text(frame, font, tx, y + border + pad, title, FRAME, LABEL, text);
    let key_x = tx;
    let label_x = tx + 4 * cell;
    let state_x = x + w as i32 - border - pad - 10 * cell;
    let mut yy = y + border + pad + line + line / 2;
    for hint in hints {
        frame.draw_text(font, key_x, yy, hint.key, LABEL, text);
        frame.draw_text(font, label_x, yy, hint.label, FRAME, text);
        frame.draw_text(font, state_x, yy, hint.state, hint.color, text);
        yy += row_h;
    }
    frame.draw_text(font, tx, yy + line / 4, footer, DIM, text);
}

fn draw_two_tone_text(
    frame: &mut display::Frame,
    font: &[u8],
    x: i32,
    y: i32,
    text: &str,
    top: u32,
    bottom: u32,
    scale: usize,
) {
    let w = (text.chars().count() as i32 * 8 * scale as i32).max(0) as usize;
    let h = 8 * scale as i32;
    let mid = h / 2;

    frame.set_clip(x, y + mid, w, (h - mid).max(0) as usize);
    frame.draw_text(font, x, y, text, bottom, scale);
    frame.clear_clip();

    frame.set_clip(x, y, w, mid.max(0) as usize);
    frame.draw_text(font, x, y, text, top, scale);
    frame.clear_clip();
}