//! Полноэкранные экраны сохранения и загрузки командира.
//!
//! Оформление повторяет нативные страницы игры: чёрный фон, тонкая рамка,
//! двухцветный заголовок, голубые подписи и подсветка выбранной строки.
//! Таблица показывается только из каталога приложения; Z80 в это время заморожен.
//!
//! Масштаб шрифта такой же, как на экране маркета: одна строка текста на
//! 300 пикселей высоты HD-слоя. Это даёт достаточно колонок, чтобы показать
//! `NAME`, `COMMENT` и полные дату с временем в одной строке таблицы.

use crate::display::Frame;
use crate::font::ZX_FONT;
use crate::storage::{DetailsState, Entry, LoadList, PilotList, PromptField, SavePrompt};

const BG: u32 = 0xFF00_0000;
const FRAME: u32 = crate::cockpit::FRAME_COLOR;
const LABEL: u32 = 0xFF00_D7D7;
const WHITE: u32 = 0xFFD7_D7D7;
const GREY: u32 = 0xFF80_8080;
const SELECT_BG: u32 = 0xFF00_5458;

const PROMPT_TITLE: &str = "SAVE";
const LIST_TITLE: &str = "LOAD";

/// Масштаб в пикселях на знакоместо — как в маркете (`h / 300`), но ещё и с
/// оглядкой на ширину: все три колонки таблицы должны помещаться в рамку.
fn cell(frame: &Frame) -> i32 {
    use crate::storage::{COMMENT_LEN, DATE_TIME_LEN, NAME_LEN};

    let by_height = (frame.height as f32 / 300.0).floor().max(1.0) as usize;
    let row_chars = NAME_LEN + 1 + COMMENT_LEN + 1 + DATE_TIME_LEN + 2;
    let by_width = (frame.width / (8 * row_chars)).max(1);
    8 * by_height.min(by_width) as i32
}

/// Сколько символов влезает в строку с отступом от рамки.
fn columns(frame: &Frame, c: i32) -> usize {
    ((frame.width as i32 / c) - 1).max(1) as usize
}

/// Толщина рамки кратна масштабу шрифта, но не меньше пикселя.
fn border(c: i32) -> i32 {
    (c / 8).max(1)
}

fn draw_base(frame: &mut Frame, c: i32, title: &str) -> i32 {
    frame.clear(BG);
    let b = border(c);
    let bu = b as usize;
    frame.fill_rect(0, 0, frame.width, bu, FRAME);
    frame.fill_rect(0, frame.height as i32 - b, frame.width, bu, FRAME);
    frame.fill_rect(0, 0, bu, frame.height, FRAME);
    frame.fill_rect(frame.width as i32 - b, 0, bu, frame.height, FRAME);

    let x = b + c;
    draw_two_tone(frame, x, b + c, title, FRAME, LABEL, c);
    x
}

/// Заголовок: верх глифов белый, низ голубой, как на других экранах.
fn draw_two_tone(frame: &mut Frame, x: i32, y: i32, text: &str, top: u32, bottom: u32, c: i32) {
    let scale = (c / 8).max(1) as usize;
    let w = (text.chars().count() * c as usize).max(1);
    let h = c as usize;
    let mid = h / 2;
    frame.set_clip(x, y + mid as i32, w, h - mid);
    frame.draw_text(ZX_FONT, x, y, text, bottom, scale);
    frame.clear_clip();
    frame.set_clip(x, y, w, mid);
    frame.draw_text(ZX_FONT, x, y, text, top, scale);
    frame.clear_clip();
}

fn row_y(top: i32, c: i32, row: usize) -> i32 {
    top + c * row as i32
}

/// Подсветка строки целиком — от левого поля до правой рамки.
fn highlight(frame: &mut Frame, x: i32, y: i32, c: i32) {
    frame.fill_rect(
        x - c / 2,
        y - 1,
        frame.width.saturating_sub((2 * x) as usize) + c as usize,
        c as usize,
        SELECT_BG,
    );
}

fn truncate(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Приглашение перед сохранением: имя можно подтвердить или дописать, затем
/// ввести комментарий и нажать Enter. Оба поля видны целиком на одной строке.
pub(crate) fn draw_save_prompt(frame: &mut Frame, prompt: &SavePrompt) {
    let c = cell(frame);
    let cols = columns(frame, c);
    let x = draw_base(frame, c, PROMPT_TITLE);
    let scale = (c / 8).max(1) as usize;
    let name_y = row_y(x, c, 2);

    let name_selected = prompt.field == PromptField::Name;
    let name = format!(
        "NAME: {}{}",
        prompt.name,
        if name_selected { "_" } else { "" }
    );
    if name_selected {
        highlight(frame, x, name_y, c);
    }
    frame.draw_text(
        ZX_FONT,
        x,
        name_y,
        &name,
        if name_selected { WHITE } else { LABEL },
        scale,
    );

    let comment_y = row_y(name_y, c, 2);
    let comment_selected = prompt.field == PromptField::Comment;
    let comment = format!(
        "Comment: {}{}",
        prompt.comment,
        if comment_selected { "_" } else { "" }
    );
    if comment_selected {
        highlight(frame, x, comment_y, c);
    }
    frame.draw_text(
        ZX_FONT,
        x,
        comment_y,
        &comment,
        if comment_selected { WHITE } else { FRAME },
        scale,
    );

    let help_y = row_y(comment_y, c, 2);
    frame.draw_text(
        ZX_FONT,
        x,
        help_y,
        "Tab: Field  Enter: Next/Save",
        GREY,
        scale,
    );
    frame.draw_text(
        ZX_FONT,
        x,
        row_y(help_y, c, 1),
        "Esc: Cancel  Name: A-Z Space",
        GREY,
        scale,
    );
    frame.draw_text(
        ZX_FONT,
        x,
        row_y(help_y, c, 2),
        "Comment: ASCII 20-7E",
        GREY,
        scale,
    );
    if !prompt.status.is_empty() {
        frame.draw_text(
            ZX_FONT,
            x,
            row_y(help_y, c, 4),
            &truncate(&prompt.status, cols),
            LABEL,
            scale,
        );
    }
}

/// Подтверждение опасного действия поверх таблицы. Пока оно открыто,
/// остальные клавиши не меняют выбор и не запускают действие.
fn draw_confirmation(
    frame: &mut Frame,
    list: &LoadList,
    c: i32,
    scale: usize,
    entry: Option<&Entry>,
) {
    let name = entry
        .map(|e| truncate(&e.name, crate::storage::NAME_LEN))
        .unwrap_or_default();
    let comment = entry
        .map(|e| truncate(&e.comment, crate::storage::COMMENT_LEN))
        .unwrap_or_default();
    let (title, action) = if list.confirm_delete {
        ("Delete Save?", "Y: Delete  N: Keep  Esc: Cancel")
    } else {
        ("Overwrite Save?", "Y: Overwrite  N: Keep  Esc: Cancel")
    };
    let lines = [
        title.to_string(),
        format!("Pilot Name: {name}"),
        format!("Comment: {comment}"),
        action.to_string(),
    ];
    let chars = lines
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(1)
        .max(1) as i32;
    let w = (chars + 2) * c;
    let h = (lines.len() as i32 + 2) * c;
    let x = (frame.width as i32 - w).max(0) / 2;
    let y = (frame.height as i32 - h).max(0) / 2;
    let b = border(c);

    frame.fill_rect(x, y, w as usize, h as usize, BG);
    frame.fill_rect(x, y, w as usize, b as usize, FRAME);
    frame.fill_rect(x, y + h - b, w as usize, b as usize, FRAME);
    frame.fill_rect(x, y, b as usize, h as usize, FRAME);
    frame.fill_rect(x + w - b, y, b as usize, h as usize, FRAME);
    for (i, line) in lines.iter().enumerate() {
        let color = if i == 0 {
            WHITE
        } else if i + 1 == lines.len() {
            LABEL
        } else {
            FRAME
        };
        frame.draw_text(ZX_FONT, x + c, row_y(y + c, c, i), line, color, scale);
    }
}

fn gap(c: i32) -> i32 {
    (c * 3 / 4).max(1)
}

fn list_visible_capacity(frame: &Frame, c: i32, pilot_mode: bool) -> usize {
    let x = border(c) + c;
    let header_y = row_y(x, c, 2);
    // В режиме пилота есть дополнительная строка "Pilot: ...".
    let first_row = row_y(header_y, c, if pilot_mode { 2 } else { 1 });
    let footer1_y = frame.height as i32 - border(c) - 3 * c;
    let info_y = footer1_y - gap(c) - c;
    let available = (info_y - gap(c) - first_row).max(0);
    (available / c).max(1) as usize
}

/// Сколько строк списка помещается на экран (для постраничной навигации).
pub(crate) fn list_page_size(frame: &Frame) -> usize {
    // Используем более консервативную оценку (режим пилота), чтобы страница
    // не перескакивала при смене режима.
    list_visible_capacity(frame, cell(frame), true)
}

/// Сколько строк списка пилотов помещается на экран.
pub(crate) fn pilot_list_page_size(frame: &Frame) -> usize {
    list_visible_capacity(frame, cell(frame), false)
}

fn entry_info(entry: &Entry) -> (String, String, String) {
    let rating = crate::rating::commander_label(&entry.data);
    let cash_tenths = crate::world::commander_cash_tenths(&entry.data, 0);
    let cash = format!("{}.{}", cash_tenths / 10, cash_tenths % 10);
    let galaxy = ((entry.data.get(0x11).copied().unwrap_or(0) & 7) + 1).to_string();
    (rating, cash, galaxy)
}

fn draw_info_line(frame: &mut Frame, x: i32, y: i32, c: i32, scale: usize, entry: &Entry) {
    let (rating, cash, galaxy) = entry_info(entry);
    let mut cx = x;
    for (label, value) in [("Rating", rating), ("Cash", cash), ("Galaxy", galaxy)] {
        frame.draw_text(ZX_FONT, cx, y, &format!("{label}:"), LABEL, scale);
        cx += (label.chars().count() as i32 + 1) * c;
        frame.draw_text(ZX_FONT, cx, y, &value, FRAME, scale);
        cx += (value.chars().count() as i32 + 2) * c;
    }
}

fn draw_entries_table(
    frame: &mut Frame,
    list: &LoadList,
    title: &str,
    footer1: &str,
    footer2: &str,
    new_slot: bool,
) {
    let c = cell(frame);
    let scale = (c / 8).max(1) as usize;
    let cols = columns(frame, c);
    let pilot_mode = list.pilot_name.is_some();
    let x = draw_base(frame, c, title);
    let header_y = row_y(x, c, 2);

    // В режиме выбора сохранений конкретного пилота колонка имени скрыта,
    // так как она одинакова для всех строк; имя пилота показывается в заголовке.
    let (comment_x, date_x) = if pilot_mode {
        let comment_x = x;
        let date_x = comment_x + (crate::storage::COMMENT_LEN + 1) as i32 * c;
        frame.draw_text(ZX_FONT, comment_x, header_y, "Comment", LABEL, scale);
        frame.draw_text(ZX_FONT, date_x, header_y, "Saved At", LABEL, scale);
        (comment_x, date_x)
    } else {
        let name_x = x;
        let comment_x = name_x + (crate::storage::NAME_LEN + 1) as i32 * c;
        let date_x = comment_x + (crate::storage::COMMENT_LEN + 1) as i32 * c;
        frame.draw_text(ZX_FONT, name_x, header_y, "Name", LABEL, scale);
        frame.draw_text(ZX_FONT, comment_x, header_y, "Comment", LABEL, scale);
        frame.draw_text(ZX_FONT, date_x, header_y, "Saved At", LABEL, scale);
        (comment_x, date_x)
    };

    if let Some(name) = &list.pilot_name {
        frame.draw_text(
            ZX_FONT,
            x,
            row_y(header_y, c, 1),
            &format!("Pilot: {}", truncate(name, crate::storage::NAME_LEN)),
            WHITE,
            scale,
        );
    }

    let first_row = row_y(header_y, c, if pilot_mode { 2 } else { 1 });
    // В экране сохранения строка «NEW SAVE» стоит перед записями каталога.
    let extra = usize::from(new_slot);
    let total_items = list.entries.len() + extra;
    let visible = list_visible_capacity(frame, c, pilot_mode).min(total_items.max(1));
    let first = if list.sel >= visible {
        list.sel + 1 - visible
    } else {
        0
    };

    if total_items == 0 {
        frame.draw_text(ZX_FONT, x, first_row, "NO SAVES", GREY, scale);
    }
    for item in first..(first + visible).min(total_items) {
        let y = row_y(first_row, c, item - first);
        let selected = item == list.sel;
        if selected {
            highlight(frame, x, y, c);
        }
        let color = if selected { WHITE } else { FRAME };
        if new_slot && item == 0 {
            if pilot_mode {
                frame.draw_text(ZX_FONT, comment_x, y, "New Save", color, scale);
            } else {
                frame.draw_text(ZX_FONT, x, y, "New Save", color, scale);
                frame.draw_text(ZX_FONT, comment_x, y, "Create New Slot", color, scale);
            }
            continue;
        }
        let entry = &list.entries[item - extra];
        if !pilot_mode {
            frame.draw_text(
                ZX_FONT,
                x,
                y,
                &truncate(&entry.name, crate::storage::NAME_LEN),
                color,
                scale,
            );
        }
        frame.draw_text(
            ZX_FONT,
            comment_x,
            y,
            &truncate(&entry.comment, crate::storage::COMMENT_LEN),
            color,
            scale,
        );
        frame.draw_text(
            ZX_FONT,
            date_x,
            y,
            &crate::storage::format_local_short(entry.saved_at),
            color,
            scale,
        );
    }

    let footer_y = frame.height as i32 - border(c) - 3 * c;
    let info_y = footer_y - gap(c) - c;
    let selected_entry = if new_slot {
        list.sel.checked_sub(1).and_then(|i| list.entries.get(i))
    } else {
        list.entries.get(list.sel)
    };
    if let Some(entry) = selected_entry {
        draw_info_line(frame, x, info_y, c, scale, entry);
    }

    frame.draw_text(ZX_FONT, x, footer_y, footer1, GREY, scale);
    frame.draw_text(ZX_FONT, x, row_y(footer_y, c, 1), footer2, GREY, scale);
    if !list.status.is_empty() {
        frame.draw_text(
            ZX_FONT,
            x,
            row_y(footer_y, c, 2),
            &truncate(&list.status, cols),
            LABEL,
            scale,
        );
    }
    if list.confirm_delete || list.confirm_overwrite {
        let selected = if new_slot {
            list.sel.checked_sub(1).and_then(|i| list.entries.get(i))
        } else {
            list.entries.get(list.sel)
        };
        draw_confirmation(frame, list, c, scale, selected);
    }
}

/// Таблица сохранений. Строки приходят уже отсортированными: свежие сверху.
pub(crate) fn draw_load_list(frame: &mut Frame, list: &LoadList) {
    let footer2 = if list.pilot_name.is_some() {
        "Del: Delete  PgUp/PgDn  Esc: Back"
    } else {
        "Del: Delete  PgUp/PgDn  Esc: Close"
    };
    draw_entries_table(
        frame,
        list,
        LIST_TITLE,
        "Enter: Load  E: Export  I: Import  D: Details",
        footer2,
        false,
    );
}

/// Первый уровень загрузки: список пилотов.
pub(crate) fn draw_pilot_list(frame: &mut Frame, pilots: &PilotList) {
    let c = cell(frame);
    let scale = (c / 8).max(1) as usize;
    let cols = columns(frame, c);
    let x = draw_base(frame, c, LIST_TITLE);
    let header_y = row_y(x, c, 2);

    frame.draw_text(ZX_FONT, x, header_y, "Pilot", LABEL, scale);
    let saves_x = x + (crate::storage::NAME_LEN + 2) as i32 * c;
    frame.draw_text(ZX_FONT, saves_x, header_y, "Saves", LABEL, scale);
    let last_x = saves_x + 7 * c;
    frame.draw_text(ZX_FONT, last_x, header_y, "Last Save", LABEL, scale);

    let first_row = row_y(header_y, c, 1);
    let total_items = pilots.groups.len();
    // Pilot list uses the same layout capacity as normal list (no pilot name row).
    let visible = list_visible_capacity(frame, c, false).min(total_items.max(1));
    let first = if pilots.sel >= visible {
        pilots.sel + 1 - visible
    } else {
        0
    };

    if total_items == 0 {
        frame.draw_text(ZX_FONT, x, first_row, "NO SAVES", GREY, scale);
    }
    for item in first..(first + visible).min(total_items) {
        let y = row_y(first_row, c, item - first);
        let selected = item == pilots.sel;
        if selected {
            highlight(frame, x, y, c);
        }
        let color = if selected { WHITE } else { FRAME };
        let group = &pilots.groups[item];
        frame.draw_text(
            ZX_FONT,
            x,
            y,
            &truncate(&group.name, crate::storage::NAME_LEN),
            color,
            scale,
        );
        frame.draw_text(ZX_FONT, saves_x, y, &group.entries.len().to_string(), color, scale);
        if let Some(latest) = group.entries.first() {
            frame.draw_text(
                ZX_FONT,
                last_x,
                y,
                &crate::storage::format_local_short(latest.saved_at),
                color,
                scale,
            );
        }
    }

    let footer_y = frame.height as i32 - border(c) - 3 * c;
    let info_y = footer_y - gap(c) - c;
    if let Some(group) = pilots.groups.get(pilots.sel)
        && let Some(entry) = group.entries.first()
    {
        draw_info_line(frame, x, info_y, c, scale, entry);
    }
    frame.draw_text(ZX_FONT, x, footer_y, "Enter: Select Pilot  A: All Saves", GREY, scale);
    frame.draw_text(ZX_FONT, x, row_y(footer_y, c, 1), "PgUp/PgDn  Esc: Close", GREY, scale);
    if !pilots.status.is_empty() {
        frame.draw_text(
            ZX_FONT,
            x,
            row_y(footer_y, c, 2),
            &truncate(&pilots.status, cols),
            LABEL,
            scale,
        );
    }
}

/// Сколько строк деталей помещается на экран (для постраничной прокрутки).
pub(crate) fn details_page_size(frame: &Frame) -> usize {
    details_capacity(frame, cell(frame))
}

fn hex_bytes(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn yes_no(value: bool) -> &'static str {
    if value { "Yes" } else { "No" }
}

/// Полный набор параметров блока командира для страницы деталей.
///
/// Строки собирает сама страница: `commander` остаётся только источником
/// декодированных значений, поэтому его можно наполнять данными из файла,
/// каталога или другого хранилища без знания об интерфейсе.
pub(crate) fn details_rows(data: &[u8]) -> Vec<(String, String)> {
    let Ok(storage) = crate::commander::MemoryStorage::from_bytes(data) else {
        return vec![(
            "Error".to_string(),
            format!("Invalid save size: {} byte(s)", data.len()),
        )];
    };
    let commander = crate::commander::State::new(storage);
    let mut rows = Vec::new();

    rows.push(("Pilot Name".to_string(), commander.pilot_name()));
    rows.push((
        "Legal Status".to_string(),
        commander.legal_status().to_string(),
    ));
    rows.push(("Rating".to_string(), crate::rating::commander_label(data)));
    rows.push((
        "Rating Points".to_string(),
        crate::rating::commander_score(data).to_string(),
    ));
    rows.push((
        "Rating Bytes".to_string(),
        hex_bytes(&commander.rating_data()),
    ));
    let rating2 = commander.rating_data()[2];
    rows.push((
        "War Flag".to_string(),
        yes_no(rating2 & 0x80 != 0).to_string(),
    ));
    rows.push((
        "War End".to_string(),
        yes_no(rating2 & 0x40 != 0).to_string(),
    ));
    rows.push(("Rank Stage".to_string(), ((rating2 >> 1) & 0x07).to_string()));
    rows.push(("Rating2 Raw".to_string(), rating2.to_string()));
    rows.push((
        "Rank".to_string(),
        commander.rank().unwrap_or_else(|| "None".to_string()),
    ));
    rows.push((
        "Hyperjumps".to_string(),
        commander.hyperjumps().to_string(),
    ));
    rows.push((
        "Mission Pending".to_string(),
        yes_no(commander.mission_pending()).to_string(),
    ));
    rows.push(("Galaxy".to_string(), commander.galaxy_number().to_string()));
    rows.push(("Credits".to_string(), commander.credits().to_string()));
    rows.push((
        "Market Seed".to_string(),
        commander.market_seed().to_string(),
    ));
    rows.push((
        "Free Cargo".to_string(),
        format!("{} t", commander.free_cargo()),
    ));

    rows.push(("Cargo".to_string(), String::new()));
    for (commodity, quantity) in commander.cargo() {
        rows.push((format!("  {commodity}"), quantity.to_string()));
    }

    rows.push(("Lasers".to_string(), String::new()));
    let lasers: Vec<String> = commander.lasers().collect();
    if lasers.is_empty() {
        rows.push(("  None".to_string(), String::new()));
    } else {
        for laser in lasers {
            rows.push((format!("  {laser}"), String::new()));
        }
    }
    use crate::commander::LaserPosition;
    for (label, position) in [
        ("  Front Slot", LaserPosition::Front),
        ("  Rear Slot", LaserPosition::Rear),
        ("  Left Slot", LaserPosition::Left),
        ("  Right Slot", LaserPosition::Right),
    ] {
        rows.push((
            label.to_string(),
            commander.laser_value(position).to_string(),
        ));
    }

    rows.push((
        "Mission 1 State".to_string(),
        commander.mission1_state().to_string(),
    ));
    rows.push(("Fuel".to_string(), format!("{} LY", commander.fuel())));
    rows.push(("Missiles".to_string(), commander.missiles().to_string()));

    rows.push(("Equipment".to_string(), String::new()));
    for (equipment, quantity) in commander.equipment() {
        rows.push((format!("  {equipment}"), quantity.to_string()));
    }
    rows.push((
        "  E.C.M. Jammer".to_string(),
        yes_no(commander.has_ecm_system_jammer()).to_string(),
    ));
    rows.push((
        "  Cloaking Device".to_string(),
        yes_no(commander.has_cloaking_device()).to_string(),
    ));

    rows.push((
        "Cobra Mk IV".to_string(),
        yes_no(commander.is_cobra_mk4()).to_string(),
    ));
    rows.push((
        "Galaxy Seed".to_string(),
        hex_bytes(&commander.galaxy_seed()),
    ));
    rows.push((
        "Planet Data".to_string(),
        hex_bytes(&commander.planet_data()),
    ));
    rows.push(("Planet X".to_string(), commander.planet_x().to_string()));
    rows.push(("Planet Y".to_string(), commander.planet_y().to_string()));
    rows.push((
        "Planet Tech Level".to_string(),
        commander.planet_tech_level().to_string(),
    ));
    rows.push((
        "Planet Government".to_string(),
        commander.planet_government().to_string(),
    ));

    rows.push(("Market".to_string(), String::new()));
    for (commodity, quantity) in commander.market() {
        rows.push((format!("  {commodity}"), quantity.to_string()));
    }

    rows.push((
        "Mission 3 State".to_string(),
        commander.mission3_state().to_string(),
    ));
    rows.push((
        "Mission 3 Station Destroyed".to_string(),
        yes_no(commander.mission3_station_destroyed()).to_string(),
    ));
    rows.push((
        "Mission 1 Flag".to_string(),
        yes_no(commander.mission1_flag()).to_string(),
    ));
    rows.push((
        "Mission 2 Flag".to_string(),
        yes_no(commander.mission2_flag()).to_string(),
    ));
    rows.push((
        "Mission 3 Flag".to_string(),
        yes_no(commander.mission3_flag()).to_string(),
    ));
    rows.push((
        "Mission 3 Completed".to_string(),
        yes_no(commander.mission3_completed()).to_string(),
    ));
    rows.push((
        "No Trade".to_string(),
        yes_no(commander.no_trade()).to_string(),
    ));
    rows.push((
        "Sun Coordinates".to_string(),
        hex_bytes(&commander.sun_coordinates()),
    ));

    rows
}

fn details_capacity(frame: &Frame, c: i32) -> usize {
    let x = border(c) + c;
    let first_row = row_y(x, c, 5);
    let footer_y = frame.height as i32 - border(c) - 3 * c;
    let available = (footer_y - gap(c) - first_row).max(0);
    (available / c).max(1) as usize
}

/// Сколько строк списка параметров помещается в области деталей.
pub(crate) fn memory_details_capacity(frame: &Frame) -> usize {
    details_capacity(frame, cell(frame))
}

/// Индекс строки (с учётом прокрутки) в точке окна HD-слоя.
/// Возвращает `None`, если точка вне списка.
pub(crate) fn memory_details_row_at(
    frame: &Frame,
    x: i32,
    y: i32,
    scroll: usize,
    total: usize,
) -> Option<usize> {
    let c = cell(frame);
    let x0 = border(c) + c;
    let first_row = row_y(x0, c, 5);
    let capacity = details_capacity(frame, c);
    if total == 0 || capacity == 0 {
        return None;
    }
    let left = x0 - c / 2;
    let right = frame.width as i32 - border(c);
    if x < left || x >= right || y < first_row {
        return None;
    }
    let idx = ((y - first_row) / c) as usize;
    if idx >= capacity {
        return None;
    }
    let row = scroll + idx;
    (row < total).then_some(row)
}

pub(crate) fn draw_save_details(frame: &mut Frame, details: &DetailsState) {
    let header = [
        format!("Name: {}", truncate(&details.entry.name, crate::storage::NAME_LEN)),
        format!(
            "Comment: {}",
            truncate(&details.entry.comment, crate::storage::COMMENT_LEN)
        ),
        format!("Saved: {}", crate::storage::format_local_short(details.entry.saved_at)),
    ];
    draw_details_view(
        frame,
        &header,
        &details.rows,
        details.scroll,
        None,
        "DETAILS",
        "Up/Down/PgUp/PgDn: Scroll",
        "Esc: Back",
    );
}

/// Экран памяти командира: те же строки, что в деталях сохранения, с подвижным
/// указателем. Enter по редактируемой строке открывает форму редактирования.
pub(crate) fn draw_memory_details(
    frame: &mut Frame,
    header: &[String; 3],
    rows: &[(String, String)],
    scroll: usize,
    selected: usize,
) {
    draw_details_view(
        frame,
        header,
        rows,
        scroll,
        Some(selected),
        "COMMANDER MEMORY",
        "Up/Down/PgUp/PgDn: Move  Enter: Edit",
        "Alt+E/Esc: Close",
    );
}

/// Модальная форма редактирования параметра поверх списка на экране Alt+E.
/// Фон со списком и выбранной строкой остаётся виден вокруг окна формы.
pub(crate) fn draw_save_editor_form(
    frame: &mut Frame,
    label: &str,
    input: &str,
    hint: &str,
) {
    let c = cell(frame);
    let scale = (c / 8).max(1) as usize;
    let b = border(c);
    let bu = b as usize;
    let box_w = (44 * c).min((frame.width as i32 - 4 * b).max(c));
    let box_h = 10 * c;
    let bx = ((frame.width as i32 - box_w) / 2).max(0);
    let by = ((frame.height as i32 - box_h) / 2).max(0);

    frame.fill_rect(bx, by, box_w as usize, box_h as usize, BG);
    frame.fill_rect(bx, by, box_w as usize, bu, FRAME);
    frame.fill_rect(bx, by + box_h - b, box_w as usize, bu, FRAME);
    frame.fill_rect(bx, by, bu, box_h as usize, FRAME);
    frame.fill_rect(bx + box_w - b, by, bu, box_h as usize, FRAME);

    let x = bx + b + c / 2;
    let max_chars = ((box_w - 2 * b - c) / c).max(1) as usize;
    let title_y = by + b + c / 2;
    draw_two_tone(frame, x, title_y, "Edit Parameter", FRAME, LABEL, c);

    let label_y = row_y(title_y, c, 2);
    frame.draw_text(ZX_FONT, x, label_y, &truncate(label, max_chars), LABEL, scale);

    let input_y = row_y(title_y, c, 3);
    frame.fill_rect(
        x - c / 4,
        input_y,
        (box_w - 2 * b - c / 2).max(0) as usize,
        c as usize,
        SELECT_BG,
    );
    let shown = format!("{input}_");
    frame.draw_text(
        ZX_FONT,
        x,
        input_y,
        &truncate(&shown, max_chars),
        WHITE,
        scale,
    );

    let hint_y = row_y(title_y, c, 5);
    frame.draw_text(ZX_FONT, x, hint_y, &truncate(hint, max_chars), GREY, scale);

    let footer_y = by + box_h - b - 2 * c;
    frame.draw_text(
        ZX_FONT,
        x,
        footer_y,
        &truncate("Enter: Apply  Esc: Cancel", max_chars),
        GREY,
        scale,
    );
}

fn draw_details_view(
    frame: &mut Frame,
    header: &[String; 3],
    rows: &[(String, String)],
    scroll: usize,
    selected: Option<usize>,
    title: &str,
    footer1: &str,
    footer2: &str,
) {
    let c = cell(frame);
    let scale = (c / 8).max(1) as usize;
    let cols = columns(frame, c);
    let x = draw_base(frame, c, title);

    for (i, line) in header.iter().enumerate() {
        frame.draw_text(
            ZX_FONT,
            x,
            row_y(x, c, 2 + i),
            line,
            if i == 0 { WHITE } else { FRAME },
            scale,
        );
    }

    let capacity = details_capacity(frame, c);
    let total = rows.len();
    let max_scroll = total.saturating_sub(capacity);
    let scroll = scroll.min(max_scroll);
    let label_width = rows
        .iter()
        .map(|(label, _)| label.chars().count())
        .max()
        .unwrap_or(0)
        .min(cols.saturating_sub(4));
    let value_x = x + (label_width as i32 + 2) * c;
    let value_cols = cols.saturating_sub(label_width + 2);
    let first_row = row_y(x, c, 5);

    if total == 0 {
        frame.draw_text(ZX_FONT, x, first_row, "NO DATA", GREY, scale);
    }
    for i in 0..capacity {
        let row = scroll + i;
        let Some((label, value)) = rows.get(row) else {
            break;
        };
        let y = row_y(first_row, c, i);
        let selected_row = selected == Some(row);
        if selected_row {
            let b = border(c);
            frame.fill_rect(
                x - c / 2,
                y,
                (frame.width as i32 - 2 * b - c).max(0) as usize,
                c as usize,
                SELECT_BG,
            );
        }
        frame.draw_text(
            ZX_FONT,
            x,
            y,
            &format!("{label:<label_width$}"),
            if selected_row { WHITE } else { LABEL },
            scale,
        );
        frame.draw_text(ZX_FONT, value_x, y, &truncate(value, value_cols), WHITE, scale);
    }

    let footer_y = frame.height as i32 - border(c) - 3 * c;
    frame.draw_text(ZX_FONT, x, footer_y, footer1, GREY, scale);
    frame.draw_text(ZX_FONT, x, row_y(footer_y, c, 1), footer2, GREY, scale);
    let last = (scroll + capacity).min(total);
    let position = if total == 0 {
        "0 / 0".to_string()
    } else if let Some(sel) = selected {
        format!("Row {} / {}", (sel + 1).min(total), total)
    } else {
        format!("{}-{} of {}", scroll + 1, last, total)
    };
    frame.draw_text(ZX_FONT, x, row_y(footer_y, c, 2), &position, LABEL, scale);
}

/// Выбор слота для сохранения: первая строка создаёт новый, остальные можно
/// перезаписать.
pub(crate) fn draw_save_choice(frame: &mut Frame, list: &LoadList) {
    draw_entries_table(
        frame,
        list,
        PROMPT_TITLE,
        "Enter: New/Overwrite  N: New",
        "Up/Down/PgUp/PgDn  Esc: Cancel",
        true,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Entry;

    #[test]
    fn delete_confirmation_is_drawn_over_table() {
        let mut frame = Frame::new(1280, 960);
        let list = LoadList {
            entries: vec![Entry {
                name: "LAVE".to_string(),
                comment: "Lave".to_string(),
                saved_at: 0,
                data: vec![0; crate::storage::COMMANDER_LEN],
            }],
            sel: 0,
            status: String::new(),
            confirm_delete: false,
            confirm_overwrite: false,
            pilot_name: None,
        };
        draw_load_list(&mut frame, &list);
        let plain = frame.pixels().to_vec();

        let mut list = list;
        list.confirm_delete = true;
        draw_load_list(&mut frame, &list);
        assert_ne!(
            frame.pixels(),
            plain.as_slice(),
            "подтверждение должно менять кадр таблицы"
        );
    }

    #[test]
    fn save_choice_highlights_new_slot_row() {
        let mut frame = Frame::new(1280, 960);
        let list = LoadList {
            entries: vec![Entry {
                name: "LAVE".to_string(),
                comment: "Lave".to_string(),
                saved_at: 0,
                data: vec![0; crate::storage::COMMANDER_LEN],
            }],
            sel: 0,
            status: String::new(),
            confirm_delete: false,
            confirm_overwrite: false,
            pilot_name: None,
        };
        draw_save_choice(&mut frame, &list);
        let new_selected = frame.pixels().to_vec();

        let mut list = list;
        list.sel = 1;
        draw_save_choice(&mut frame, &list);
        assert_ne!(
            frame.pixels(),
            new_selected.as_slice(),
            "выбор первого и второго слота должен выглядеть по-разному"
        );
    }
}
