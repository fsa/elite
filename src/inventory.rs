//! Нативный экран инвентаря (`Enter`/`F5`).
//!
//! Повторяет содержимое оригинального `Cmd_Ent_Inventory` (`0xF0B8`):
//! `FUEL`, `CASH`, пустую строку, синюю `LARGE CARGO BAY` при взведённом
//! флаге, затем список из 17 товаров с количеством и единицей измерения
//! (`t`, `kg`, `g` — `sub_E31E`). Имена товаров печатаются белым. Если в трюме
//! беженцы или десант, original вместо списка печатает `REFUGEES`/`DESCENT`
//! (`sub_7A27`); нативный экран делает то же. Экран ничего не меняет: все
//! поля — снимок живой памяти Z80, вводом управляет слой приложения.

use crate::display::Frame;
use crate::world;

/// `PilotFuel` относительно начала блока командира (`PilotName`).
const OFF_FUEL: usize = 46;
/// 17 количеств товаров: `PilotRnd + 1` (`PilotCargo`), то есть `0xD06B..=0xD07B`.
const OFF_CARGO: usize = 23;
/// `PilotLargeCargo` (`0xD084`): показывать `LARGE CARGO BAY`.
const OFF_LARGE_CARGO: usize = 48;
/// `PilotMineralLife` (`0xD087`): различает `Minerals` и `Mineral Life`.
const OFF_MINERAL_LIFE: usize = 51;
/// `PilotExtWeapon` (`0xD0B0`); бит 5 — беженцы/десант в трюме.
const OFF_EXT_WEAPON: usize = 92;
const PASSENGERS_BIT: u8 = 0x20;
/// `PilotRating2` (`0xD062`): `>= 0x84` вместе с войной означает десант.
const OFF_RATING2: usize = 14;
/// `PilotTargonWar` (`0xD08F`): `>= 2` вместе с рангом означает десант.
const OFF_TARGON_WAR: usize = 59;
const DESCENT_RATING: u8 = 0x84;

const GOODS_COUNT: usize = 17;
/// Названия товаров в порядке таблицы рынка (версия Кладова).
const GOODS: [&str; GOODS_COUNT] = [
    "Food",
    "Textiles",
    "Radioactives",
    "Slaves",
    "Liquor/Wines",
    "Luxuries",
    "Narcotics",
    "Computers",
    "Machinery",
    "Alloys",
    "Firearms",
    "Furs",
    "Minerals",
    "Gold",
    "Platinum",
    "Gem-Stones",
    "Alien Items",
];
/// Индекс `Minerals` в таблице груза.
const MINERALS: usize = 12;

/// Фон экрана — чёрный, как на других нативных информационных экранах.
const BG: u32 = 0xFF00_0000;
/// Белая рамка, верх заголовка и значения.
const FRAME: u32 = crate::cockpit::FRAME_COLOR;
/// Голубые имена параметров и низ заголовка.
const LABEL: u32 = 0xFF00_D7D7;
/// Колонка количества: original ставит печать числа на 13-ю позицию.
const VALUE_COL: i32 = 15;

/// Одна строка экрана: пустота, текст, синяя строка, параметр или товар.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Row {
    Blank,
    Plain(String),
    Blue(String),
    /// Подпись параметра голубая, как на странице капитана.
    Pair(String, String),
    /// Имя товара original печатает белым, вместе с количеством.
    Good(String, String),
}

/// Экран инвентаря.
#[derive(Default)]
pub struct Inventory {
    active: bool,
    large_cargo: bool,
    cargo: [u8; GOODS_COUNT],
    mineral_life: u8,
    passengers: bool,
    descent: bool,
    fuel: u8,
    cash: u32,
}

impl Inventory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Открыть экран и снять все поля из живой памяти игры.
    pub fn open(&mut self, mem: &[u8], pilot: u16) {
        let pilot = pilot as usize;
        let byte = |offset: usize| mem.get(pilot + offset).copied().unwrap_or(0);

        self.large_cargo = byte(OFF_LARGE_CARGO) != 0;
        self.mineral_life = byte(OFF_MINERAL_LIFE);
        self.passengers = byte(OFF_EXT_WEAPON) & PASSENGERS_BIT != 0;
        // Original `sub_7A27`: при войне и ранге `>= 0x84` в трюме десант,
        // иначе беженцы.
        self.descent = byte(OFF_TARGON_WAR) >= 2 && byte(OFF_RATING2) >= DESCENT_RATING;
        for (i, quantity) in self.cargo.iter_mut().enumerate() {
            *quantity = byte(OFF_CARGO + i);
        }
        self.fuel = byte(OFF_FUEL);
        self.cash = world::commander_cash_tenths(mem, pilot);
        self.active = true;
    }

    /// Закрыть экран (только при переходе на другую страницу).
    pub fn close(&mut self) {
        self.active = false;
    }

    /// Показывается ли экран сейчас.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Прочитанное топливо в десятых светового года.
    #[cfg(test)]
    pub fn fuel(&self) -> u8 {
        self.fuel
    }

    /// Прочитанные деньги в десятых кредита.
    #[cfg(test)]
    pub fn cash_tenths(&self) -> u32 {
        self.cash
    }

    /// Признак большой грузовой ёмкости из `PilotLargeCargo`.
    #[cfg(test)]
    pub fn large_cargo(&self) -> bool {
        self.large_cargo
    }

    /// Беженцы или десант в трюме (бит 5 `PilotExtWeapon`).
    pub fn passengers(&self) -> bool {
        self.passengers
    }

    /// Снимок груза в порядке товаров рынка.
    #[cfg(test)]
    pub fn cargo(&self) -> [u8; GOODS_COUNT] {
        self.cargo
    }

    /// Строки в порядке, в каком original печатает инвентарь.
    fn rows(&self) -> Vec<Row> {
        let fuel = format!("{}.{} Light Years", self.fuel / 10, self.fuel % 10);
        let cash = format!("{}.{} Cr", self.cash / 10, self.cash % 10);
        let mut rows = vec![
            Row::Pair("Fuel".to_string(), fuel),
            Row::Pair("Cash".to_string(), cash),
            // `CALL E2A9` без печати оставляет пустую строку после `CASH`.
            Row::Blank,
        ];
        if self.large_cargo {
            rows.push(Row::Blue("Large Cargo Bay".to_string()));
        }
        if self.passengers() {
            // `sub_7A27` выбирает одно из двух сообщений второй таблицы:
            // ` REFUGEES ` или ` DESCENT` — в зависимости от войны и ранга.
            rows.push(Row::Plain(
                if self.descent { "Descent" } else { "Refugees" }.to_string(),
            ));
        } else {
            for (i, &quantity) in self.cargo.iter().enumerate() {
                if quantity == 0 {
                    continue;
                }
                rows.push(Row::Good(
                    cargo_name(i, quantity, self.mineral_life).to_string(),
                    format!("{}{}", quantity, cargo_unit(i)),
                ));
            }
        }
        rows
    }

    /// Нарисовать экран во весь HD-слой.
    pub fn draw(&self, f: &mut Frame, font: &[u8]) {
        if !self.active {
            return;
        }
        let w = f.width;
        let h = f.height;
        if w == 0 || h == 0 {
            return;
        }
        f.clear(BG);

        let text = (h as f32 / 300.0).floor().max(1.0) as usize;
        let cell = 8 * text as i32;
        let line = cell;
        let row_h = line + line / 2;
        let frame = crate::cockpit::LINE.max(1);
        let margin = crate::cockpit::panel_geometry(w as u32, h as u32).margin;

        let inner_x = margin + frame;
        let inner_w = (w as i32 - 2 * inner_x).max(0);
        let title_y = margin + frame + line;

        // Как на других нативных страницах: заголовок по центру и капсом,
        // верхняя половина белая, нижняя голубая.
        let title = "INVENTORY";
        let tw = title.len() as i32 * cell;
        let tx = inner_x + ((inner_w - tw) / 2).max(0);
        draw_two_tone_text(f, font, tx, title_y, title, FRAME, LABEL, text);

        let x = inner_x + cell;
        let bottom = h as i32 - margin - frame - line;
        let mut y = title_y + 2 * line;
        for row in self.rows() {
            if y + line > bottom {
                break;
            }
            match row {
                Row::Blank => {}
                Row::Plain(s) => f.draw_text(font, x, y, &s, FRAME, text),
                Row::Blue(s) => f.draw_text(font, x, y, &s, LABEL, text),
                Row::Pair(name, value) => {
                    f.draw_text(font, x, y, &name, LABEL, text);
                    f.draw_text(font, x + VALUE_COL * cell, y, &value, FRAME, text);
                }
                Row::Good(name, value) => {
                    f.draw_text(font, x, y, &name, FRAME, text);
                    f.draw_text(font, x + VALUE_COL * cell, y, &value, FRAME, text);
                }
            }
            y += row_h;
        }

        // Рамка рисуется последней, чтобы не перекрывалась содержимым.
        draw_screen_frame(f, margin, frame);
    }
}

/// Единица количества груза по `sub_E31E`: `t` для всех товаров, кроме
/// золота/платины (`kg`) и драгоценных камней (`g`). Original печатает её
/// сразу после числа, без пробела, в нижнем регистре.
fn cargo_unit(index: usize) -> &'static str {
    match index {
        13 | 14 => "kg",
        15 => "g",
        _ => "t",
    }
}

/// Original подменяет название `MINERALS` (`sub_5E1A` + `sub_D5B4`): живая
/// минеральная жизнь печатается как `MINERAL LIFE`, во всех остальных случаях
/// остаётся обычное `MINERALS`. Жизнь жива, когда `PilotMineralLife` не нулевой
/// и не `0xFF`, а минералов в трюме не меньше трёх; иначе `sub_D5B4` гасит её
/// и original печатает `MINERALS`. Значение `PilotMineralLife` — количество
/// минералов при сборе, поэтому сравнивать его с единицей нельзя.
fn cargo_name(index: usize, quantity: u8, mineral_life: u8) -> &'static str {
    if index == MINERALS {
        if mineral_life != 0 && mineral_life != 0xFF && quantity >= 3 {
            "Mineral Life"
        } else {
            "Minerals"
        }
    } else {
        GOODS[index]
    }
}

/// Строка заголовка: верхняя половина глифов `top`, нижняя — `bottom`.
fn draw_two_tone_text(
    f: &mut Frame,
    font: &[u8],
    x: i32,
    y: i32,
    s: &str,
    top: u32,
    bottom: u32,
    scale: usize,
) {
    let h = 8 * scale as i32;
    let mid = h / 2;
    let w = s.len() as i32 * 8 * scale as i32;

    // Нижняя половина.
    f.set_clip(x, y + mid, w.max(0) as usize, (h - mid).max(0) as usize);
    f.draw_text(font, x, y, s, bottom, scale);
    f.clear_clip();

    // Верхняя половина.
    f.set_clip(x, y, w.max(0) as usize, mid.max(0) as usize);
    f.draw_text(font, x, y, s, top, scale);
    f.clear_clip();
}

/// Обвести экран рамкой, как на экранах статуса и информации.
fn draw_screen_frame(f: &mut Frame, margin: i32, frame: i32) {
    let w = f.width as i32;
    let h = f.height as i32;
    let m = margin.max(0);
    let fw = (w - 2 * m).max(0);
    let fh = (h - 2 * m).max(0);
    let t = frame.clamp(1, fw.min(fh).max(1)) as usize;
    if fw <= 0 || fh <= 0 {
        return;
    }
    f.fill_rect(m, m, fw as usize, t, FRAME);
    f.fill_rect(m, m + fh - t as i32, fw as usize, t, FRAME);
    let side_h = (fh - 2 * t as i32).max(0) as usize;
    if side_h > 0 {
        f.fill_rect(m, m + t as i32, t, side_h, FRAME);
        f.fill_rect(m + fw - t as i32, m + t as i32, t, side_h, FRAME);
    }
}

#[cfg(test)]
mod tests;
