//! Отрисовка экрана цен. На станции это полноценный рынок с выбором строки и
//! подсказками торговли; в полёте — только таблица цен без подсветки и кнопок.
//!
//! Оформление в стиле экранов информации о планете и командира: чёрный фон,
//! белая рамка, голубые подписи/заголовки колонок и белые значения. Заголовок
//! стилизован как в оригинале: верхняя часть букв белая, нижняя — голубая.

use super::*;

/// Фон экрана — чёрный.
const BG: u32 = 0xFF00_0000;
/// Белая рамка вокруг всего экрана.
const FRAME: u32 = crate::cockpit::FRAME_COLOR;
/// Голубой цвет подписей.
const LABEL: u32 = 0xFF00_D7D7;
/// Значения — белые.
const VALUE: u32 = crate::cockpit::FRAME_COLOR;
/// Подсветка выбранной строки списка.
const SELECT_BG: u32 = 0xFF00_5458;

/// Геометрия экрана.
pub(super) struct Layout {
    pub(super) margin: i32,
    pub(super) frame: i32,
    pub(super) text: usize,
    pub(super) line: i32,
    pub(super) title_y: i32,
    pub(super) header_top_y: i32,
    pub(super) header_bottom_y: i32,
    /// Первая строка таблицы: отступ от заголовка равен шагу строк.
    pub(super) first_row_y: i32,
    /// Шаг строк таблицы, как на F7/F9.
    pub(super) row_h: i32,
}

/// Сосчитать геометрию окна `w` x `h`.
pub(super) fn layout(w: usize, h: usize) -> Layout {
    let margin = crate::cockpit::panel_geometry(w as u32, h as u32).margin;
    let frame = crate::cockpit::LINE.max(1);
    let text = (h as f32 / 300.0).floor().max(1.0) as usize;
    let line = 8 * text as i32;
    let title_y = margin + frame + line;
    // Две строки заголовка колонок остаются плотными: между ними ровно одна
    // строка текста. Первая строка таблицы отстоит от заголовка на тот же
    // шаг, что и остальные строки, — разреженный, как на экранах F7/F9.
    let header_top_y = title_y + 2 * line;
    let header_bottom_y = header_top_y + line;
    let row_h = line + line / 2;
    Layout {
        margin,
        frame,
        text,
        line,
        title_y,
        header_top_y,
        header_bottom_y,
        first_row_y: header_bottom_y + row_h,
        row_h,
    }
}

/// Нарисовать экран цен: на станции — с выбором строки и подсказками торговли,
/// в полёте — только таблицу цен.
pub(super) fn draw(hd: &mut Frame, font: &[u8; crate::font::ZX_FONT_LEN], market: &Market) {
    let w = hd.width;
    let h = hd.height;
    if w == 0 || h == 0 {
        return;
    }
    hd.clear(BG);
    let l = layout(w, h);
    let ts = l.text;
    let info = &market.info;

    let inner_x = l.margin + l.frame;
    let inner_w = (w as i32 - 2 * inner_x).max(0);
    let ch = 8 * ts as i32;

    // Заголовок — по центру, двухцветный: верх белый, низ голубой. Как на
    // экране F7, имя системы стоит слева и печатается заглавными буквами.
    let title = title(&market.system);
    let tw = title.chars().count() as i32 * ch;
    let tx = inner_x + ((inner_w - tw) / 2).max(0);
    draw_two_tone_text(hd, font, tx, l.title_y, &title, VALUE, LABEL, ts);

    // Колонки на всю ширину экрана. UNIT PRICE и QUANTITY FOR SALE — в две
    // строки; PRODUCT и UNIT опущены на вторую строку заголовка. IN HOLD —
    // новое поле с количеством товара в трюме корабля.
    let left = inner_x;
    // Отступ содержимого от рамки — одно знакоместо, как на F7/F9.
    let pad = ch;
    let x_name = left + pad;
    let x_unit = left + inner_w * 45 / 100;
    let x_price = left + inner_w * 55 / 100;
    let x_price_header = x_price + 3 * ch;
    let x_qty = left + inner_w * 72 / 100;
    let x_hold = left + inner_w * 90 / 100;

    hd.draw_text(font, x_name, l.header_bottom_y, "PRODUCT", LABEL, ts);
    hd.draw_text(font, x_unit, l.header_bottom_y, "UNIT", LABEL, ts);
    hd.draw_text(font, x_price_header, l.header_top_y, "UNIT", LABEL, ts);
    hd.draw_text(font, x_price_header, l.header_bottom_y, "PRICE", LABEL, ts);
    hd.draw_text(font, x_qty, l.header_top_y, "QUANTITY", LABEL, ts);
    hd.draw_text(font, x_qty, l.header_bottom_y, "FOR SALE", LABEL, ts);
    hd.draw_text(font, x_hold, l.header_top_y, "IN", LABEL, ts);
    hd.draw_text(font, x_hold, l.header_bottom_y, "HOLD", LABEL, ts);

    let table_bottom = h as i32 - l.margin - l.frame;
    for (i, item) in info.items.iter().enumerate() {
        let y = l.first_row_y + i as i32 * l.row_h;
        if y + l.line > table_bottom {
            break;
        }
        // В полёте нет выбора строки — экран только для чтения цен.
        if market.docked && i == market.cursor {
            // Подсветка выходит за пределы глифа на две строки пикселей с каждой
            // стороны: по высоте она почти заполняет шаг между строками.
            let pad = 2 * ts as i32;
            hd.fill_rect(
                left,
                y - pad,
                inner_w.max(0) as usize,
                (l.line + 2 * pad).max(1) as usize,
                SELECT_BG,
            );
        }
        hd.draw_text(font, x_name, y, item.name, VALUE, ts);
        hd.draw_text(font, x_unit, y, item.unit, VALUE, ts);

        let price = format!("{:>7.1}", item.price_tenths as f32 / 10.0);
        hd.draw_text(font, x_price, y, &price, VALUE, ts);

        // Число выравнивается по правому краю, единица идёт сразу после него.
        // Прочерк занимает позицию младшего разряда и единицы не получает.
        let qty = if item.quantity == 0 {
            format!("{:>3}", "-")
        } else {
            format!("{:>3}{}", item.quantity, item.unit)
        };
        hd.draw_text(font, x_qty, y, &qty, VALUE, ts);

        let hold = if item.in_hold == 0 {
            "-".to_string()
        } else {
            format!("{}{}", item.in_hold, item.unit)
        };
        hd.draw_text(font, x_hold, y, &hold, VALUE, ts);
    }

    // Одна нижняя строка: деньги и, на станции, подсказки управления.
    // Ниже её больше ничего не выводится. Между параметрами — два пробела,
    // независимо от длины суммы. Масштаб шрифта считается от высоты окна,
    // поэтому длинная подсказка может не поместиться в рамку: в этом случае
    // уменьшаем только нижнюю строку, сохраняя её нижнюю границу.
    // Пока открыт диалог Mineral Life, его кнопки заменяют подсказки рынка.
    let fields = status_fields(
        info.cash_tenths,
        market.docked && market.mineral_sale.is_none(),
    );
    let chars: i32 = fields
        .iter()
        .map(|f| (f.name.chars().count() + f.value.chars().count() + 2) as i32)
        .sum::<i32>()
        + 2 * fields.len().saturating_sub(1) as i32;
    let status_ts = ts
        .min((inner_w / (chars * 8).max(1)).max(1) as usize)
        .max(1);
    let status_cell = 8 * status_ts as i32;
    let status_h = 8 * status_ts as i32;
    let status_y = table_bottom - 2 * l.line - status_h;
    hd.set_clip(inner_x, status_y, inner_w.max(0) as usize, status_h as usize);
    let mut x = inner_x + status_cell;
    for (i, field) in fields.iter().enumerate() {
        if i > 0 {
            x += 2 * status_cell;
        }
        x = draw_field(hd, font, x, status_y, field, status_ts);
    }
    hd.clear_clip();

    if let Some(sale) = market.mineral_sale {
        draw_mineral_sale(hd, font, &l, sale);
    }

    draw_screen_frame(hd, &l);
}

/// Диалог продажи Mineral Life поверх таблицы цен.
///
/// Сверху двухцветный заголовок, под ним через пустую строку цена за единицу;
/// ниже — количество к продаже с остатком в трюме, затем вертикально пункты
/// `Sell` (с итоговой суммой) и `Cancel Sale`.
/// Выбор перемещается стрелками вверх/вниз, количество меняется влево/вправо
/// только на пункте количества, подтверждение — `Enter`.
fn draw_mineral_sale(
    hd: &mut Frame,
    font: &[u8; crate::font::ZX_FONT_LEN],
    l: &Layout,
    sale: MineralSale,
) {
    let ts = l.text;
    let ch = 8 * ts as i32;
    let total_tenths = sale.amount as u32 * 10_000;
    let total = format!("{}.{} Cr", total_tenths / 10, total_tenths % 10);
    // «In Hold» показывает, сколько останется в трюме после продажи.
    let quantity = format!(
        "Quantity: {}t   In Hold: {}t",
        sale.amount,
        sale.total.saturating_sub(sale.amount)
    );
    let sell = format!("Sell: {total}");
    let cancel = "Cancel Sale";
    let unit_price = Field {
        name: "Unit Price",
        value: "1000.0 Cr".into(),
    };
    // Подсказки идут двумя строками, как нижняя строка F7/F9: имя поля
    // голубое, двоеточие и значение белые, между полями два пробела.
    let hints = [
        [
            Field {
                name: "Left/Right",
                value: "Quantity".into(),
            },
            Field {
                name: "Up/Down",
                value: "Select".into(),
            },
        ],
        [
            Field {
                name: "Enter",
                value: "Confirm".into(),
            },
            Field {
                name: "Esc",
                value: "Cancel".into(),
            },
        ],
    ];
    let field_chars = |f: &Field| f.name.chars().count() + f.value.chars().count() + 2;
    let content_chars = [
        field_chars(&unit_price),
        quantity.chars().count(),
        sell.chars().count(),
        cancel.chars().count(),
    ]
    .into_iter()
    .max()
    .unwrap_or(1)
    .max(1);
    let hint_chars = hints
        .iter()
        .map(|row| row.iter().map(field_chars).sum::<usize>() + 2 * (row.len() - 1))
        .max()
        .unwrap_or(0);
    // По два знакоместа отступа с каждой стороны. Ширина учитывает и строку
    // подсказок, чтобы она помещалась без уменьшения шрифта на широких окнах.
    let side_pad = 4 * ch;
    let inner_text_chars = content_chars.max(hint_chars) as i32;
    let box_w = (inner_text_chars * ch + side_pad).min(hd.width as i32 - 2 * (l.margin + l.frame));
    // Заголовок отделён пустой строкой; три пункта меню идут с двойным шагом,
    // чтобы подсветка не задевала соседей, подсказки — простым шагом.
    let box_h = 16 * l.line;
    let x = ((hd.width as i32 - box_w) / 2).max(l.margin + l.frame);
    let y = ((hd.height as i32 - box_h) / 2).max(l.margin + l.frame);
    let w = box_w.max(1) as usize;
    let h = box_h.max(1) as usize;
    let border = l.frame.clamp(1, 4);

    hd.fill_rect(x, y, w, h, BG);
    hd.fill_rect(x, y, w, border as usize, FRAME);
    hd.fill_rect(x, y + box_h - border, w, border as usize, FRAME);
    hd.fill_rect(x, y, border as usize, h, FRAME);
    hd.fill_rect(x + box_w - border, y, border as usize, h, FRAME);

    let left = x + 2 * ch;
    let mut ty = y + 2 * l.line;
    // Заголовок окна — двухцветный, как заголовки других нативных экранов.
    draw_two_tone_text(hd, font, left, ty, "Mineral Life", VALUE, LABEL, ts);
    // Пустая строка между заголовком и содержимым.
    ty += 2 * l.line;
    draw_field(hd, font, left, ty, &unit_price, ts);

    ty += 2 * l.line;
    // Строка количества — первый выбираемый пункт. На ней же видно, сколько
    // тонн останется в трюме.
    draw_sale_entry(
        hd,
        font,
        left,
        ty,
        l,
        &quantity,
        sale.selection == MineralSaleSelection::Amount,
    );
    ty += 2 * l.line;
    draw_sale_entry(
        hd,
        font,
        left,
        ty,
        l,
        &sell,
        sale.selection == MineralSaleSelection::Sell,
    );
    ty += 2 * l.line;
    draw_sale_entry(
        hd,
        font,
        left,
        ty,
        l,
        cancel,
        sale.selection == MineralSaleSelection::Cancel,
    );

    ty += 2 * l.line;
    // Строки подсказок могут не поместиться в окно при крупном шрифте;
    // уменьшаем только их масштаб, как нижнюю строку рынка.
    let hint_room = (box_w - side_pad).max(8);
    let hint_ts = ts
        .min((hint_room / (hint_chars as i32 * 8).max(1)).max(1) as usize)
        .max(1);
    let hint_cell = 8 * hint_ts as i32;
    for (row, fields) in hints.iter().enumerate() {
        let mut hx = left;
        for (i, field) in fields.iter().enumerate() {
            if i > 0 {
                hx += 2 * hint_cell;
            }
            hx = draw_field(hd, font, hx, ty + row as i32 * l.line, field, hint_ts);
        }
    }
}

/// Нарисовать выбираемый пункт диалога: белый текст, выбранный — на подсветке.
fn draw_sale_entry(
    hd: &mut Frame,
    font: &[u8; crate::font::ZX_FONT_LEN],
    x: i32,
    y: i32,
    l: &Layout,
    text: &str,
    selected: bool,
) {
    let ts = l.text;
    if selected {
        let ch = 8 * ts as i32;
        let pad = (l.line / 4).max(0);
        hd.fill_rect(
            x - ch / 2,
            y - pad,
            (text.chars().count() as i32 + 1) as usize * ch as usize,
            (l.line + 2 * pad).max(1) as usize,
            SELECT_BG,
        );
    }
    hd.draw_text(font, x, y, text, VALUE, ts);
}

/// Поле нижней строки: имя до двоеточия и двоеточие со значением рисуются
/// разными цветами, как в F7/F9.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Field {
    pub(super) name: &'static str,
    pub(super) value: String,
}

/// Параметры нижней строки. В полёте торговать нельзя, поэтому остаётся только
/// сумма на счёте; на станции добавляются подсказки выбора и торговли.
pub(super) fn status_fields(cash_tenths: u32, docked: bool) -> Vec<Field> {
    let mut fields = vec![Field {
        name: "Cash",
        value: format!("{}.{} Cr", cash_tenths / 10, cash_tenths % 10),
    }];
    if docked {
        fields.extend([
            Field {
                name: "Select",
                value: "Up/Down".into(),
            },
            Field {
                name: "Sell",
                value: "Left".into(),
            },
            Field {
                name: "Buy",
                value: "Right".into(),
            },
        ]);
    }
    fields
}

/// Текст нижней строки — для тестов и отладки.
#[cfg(test)]
pub(super) fn status_line(cash_tenths: u32, docked: bool) -> String {
    status_fields(cash_tenths, docked)
        .iter()
        .map(|f| format!("{}: {}", f.name, f.value))
        .collect::<Vec<_>>()
        .join("  ")
}

/// Нарисовать одно поле: имя голубое, двоеточие и значение белые.
fn draw_field(
    hd: &mut Frame,
    font: &[u8; crate::font::ZX_FONT_LEN],
    x: i32,
    y: i32,
    field: &Field,
    scale: usize,
) -> i32 {
    let cell = 8 * scale as i32;
    hd.draw_text(font, x, y, field.name, LABEL, scale);
    let vx = x + field.name.chars().count() as i32 * cell;
    let tail = format!(": {}", field.value);
    hd.draw_text(font, vx, y, &tail, VALUE, scale);
    vx + tail.chars().count() as i32 * cell
}

/// Заголовок экрана: имя системы слева заглавными буквами, как в F7.
pub(super) fn title(system: &str) -> String {
    if system.is_empty() {
        "MARKET PRICES".to_string()
    } else {
        format!("{} MARKET PRICES", system.to_uppercase())
    }
}

/// Нарисовать строку двухцветным шрифтом: верхняя половина глифов `top`,
/// нижняя — `bottom` (как в оригинальной игре).
fn draw_two_tone_text(
    hd: &mut Frame,
    font: &[u8; crate::font::ZX_FONT_LEN],
    x: i32,
    y: i32,
    s: &str,
    top: u32,
    bottom: u32,
    scale: usize,
) {
    let h = 8 * scale as i32;
    let mid = h / 2;
    let w = s.chars().count() as i32 * 8 * scale as i32;

    // Нижняя половина.
    hd.set_clip(x, y + mid, w.max(0) as usize, (h - mid).max(0) as usize);
    hd.draw_text(font, x, y, s, bottom, scale);
    hd.clear_clip();

    // Верхняя половина.
    hd.set_clip(x, y, w.max(0) as usize, mid.max(0) as usize);
    hd.draw_text(font, x, y, s, top, scale);
    hd.clear_clip();
}

/// Обвести экран белой рамкой.
fn draw_screen_frame(hd: &mut Frame, l: &Layout) {
    let w = hd.width as i32;
    let h = hd.height as i32;
    let m = l.margin.max(0);
    let fw = (w - 2 * m).max(0);
    let fh = (h - 2 * m).max(0);
    let t = l.frame.clamp(1, fw.min(fh).max(1)) as usize;
    if fw <= 0 || fh <= 0 {
        return;
    }
    hd.fill_rect(m, m, fw as usize, t, FRAME);
    hd.fill_rect(m, m + fh - t as i32, fw as usize, t, FRAME);
    let side_h = (fh - 2 * t as i32).max(0) as usize;
    if side_h > 0 {
        hd.fill_rect(m, m + t as i32, t, side_h, FRAME);
        hd.fill_rect(m + fw - t as i32, m + t as i32, t, side_h, FRAME);
    }
}
