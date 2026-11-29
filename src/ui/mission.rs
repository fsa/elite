//! Нативный диалог `Y/N` поверх экрана миссии original.
//!
//! Пока диалог открыт, Z80 стоит в цикле ожидания `sub_E1F7`: свой экран он
//! уже нарисовал, а символ ответа ещё не получил. Натив рисует только рамку и
//! вопрос, не подменяя игровую логику.

use crate::display::Frame;
use crate::font::ZX_FONT;

const BG: u32 = 0xFF00_0000;
const FRAME: u32 = crate::cockpit::FRAME_COLOR;
const LABEL: u32 = 0xFF00_D7D7;
const WHITE: u32 = 0xFFD7_D7D7;
const GREY: u32 = 0xFF80_8080;
const SELECT_BG: u32 = 0xFF00_5458;
/// Original заливает экран миссии атрибутом `0x17`: белые чернила по красному
/// фону (ZX paper 2). Именно так вопрос выделяется среди обычных сообщений.
const QUESTION_BG: u32 = 0xFFD7_0000;
/// Original печатает перед вопросом сообщение `0x5B` (`sub_D162`): вспышка
/// сверхновой. `0x5C` в том же вызове — служебный байт, включающий декодер.
const NOVA: &str = "The Sun Is Going Nova!";
/// Атрибут `0x1F`: белые чернила по синему фону ZX. Так original показывает
/// сообщение об успешной сдаче первой миссии.
const COMPLETE_BG: u32 = 0xFF00_00D7;

/// Нарисовать вопрос миссии с подсветкой выбранного ответа.
pub(crate) fn draw_prompt(frame: &mut Frame, accept: bool, marines: bool) {
    let question = if marines {
        "Take The Marines On Board?"
    } else {
        "Will You Save Refugees?"
    };
    draw_dialog(frame, "Mission", question, accept);
}

/// Нарисовать синее сообщение original после доставки пассажиров.
pub(crate) fn draw_completion(frame: &mut Frame) {
    let c = text_step(frame);
    let scale = (c / 8).max(1) as usize;
    let (x, y_top, y_hint) = text_origin(frame, c);

    draw_mission_frame(frame, COMPLETE_BG);

    let mut y = y_top;
    draw_two_tone(frame, x, y, "Mission Complete", WHITE, LABEL, c);
    y += c * 4;
    frame.draw_text(
        ZX_FONT,
        x,
        y,
        "You Have Saved Our Lives!",
        WHITE,
        scale,
    );
    y += c * 2;
    frame.draw_text(ZX_FONT, x, y, "Thank You, Commander!", WHITE, scale);
    frame.draw_text(ZX_FONT, x, y_hint, "Press Enter", GREY, scale);
}

fn draw_dialog(frame: &mut Frame, title: &str, question: &str, accept: bool) {
    let c = text_step(frame);
    let scale = (c / 8).max(1) as usize;
    let (x, y_top, y_hint) = text_origin(frame, c);

    draw_mission_frame(frame, BG);

    let mut y = y_top;
    draw_two_tone(frame, x, y, title, WHITE, LABEL, c);
    // Original сначала печатает `The Sun Is Going Nova!`, затем сам вопрос.
    draw_red_line(frame, x, y + c * 2, NOVA, c);
    y += c * 5;

    // Подложка под вопросом повторяет красный фон original. Текст остаётся
    // белым (ink 7), как и в атрибуте `0x17` из `sub_D162`.
    draw_red_line(frame, x, y, question, c);
    y += c * 2;

    draw_answer(frame, x, y, "Y - Accept", accept, c);
    draw_answer(frame, x, y + c * 2, "N - Refuse", !accept, c);

    frame.draw_text(
        ZX_FONT,
        x,
        y_hint,
        "Y/N Or Arrows, Enter",
        GREY,
        scale,
    );
}

/// Шаг текста в пикселях: тот же, что у обычных экранов (8 на строку).
fn text_step(frame: &Frame) -> i32 {
    ((frame.height as f32 / 300.0).floor().max(1.0) as usize * 8).max(8) as i32
}

/// Отступы диалога совпадают с обычными экранами: рамка на расстоянии
/// `panel_geometry().margin`, текст — на одну клетку правее и ниже рамки.
/// Подпись внизу отстоит от рамки на ту же клетку.
fn text_origin(frame: &Frame, c: i32) -> (i32, i32, i32) {
    let g = crate::cockpit::panel_geometry(frame.width as u32, frame.height as u32);
    let inner = g.margin + crate::cockpit::LINE;
    (
        inner + c,
        inner + c,
        frame.height as i32 - inner - c - c,
    )
}

/// Рамка как на остальных экранах: со всех четырёх сторон с обычным отступом.
fn draw_mission_frame(frame: &mut Frame, bg: u32) {
    frame.clear(bg);
    let g = crate::cockpit::panel_geometry(frame.width as u32, frame.height as u32);
    let m = g.margin.max(0);
    let t = crate::cockpit::LINE.max(1);
    let w = frame.width as i32 - 2 * m;
    let h = frame.height as i32 - 2 * m;
    if w <= 0 || h <= 0 {
        return;
    }
    frame.fill_rect(m, m, w as usize, t as usize, FRAME);
    frame.fill_rect(m, m + h - t, w as usize, t as usize, FRAME);
    let side_h = (h - 2 * t).max(0) as usize;
    frame.fill_rect(m, m + t, t as usize, side_h, FRAME);
    frame.fill_rect(m + w - t, m + t, t as usize, side_h, FRAME);
}

fn draw_red_line(frame: &mut Frame, x: i32, y: i32, text: &str, c: i32) {
    frame.fill_rect(
        x - c / 2,
        y - 1,
        frame.width.saturating_sub((2 * x) as usize) + c as usize,
        c as usize * 2,
        QUESTION_BG,
    );
    frame.draw_text(ZX_FONT, x, y, text, WHITE, (c / 8).max(1) as usize);
}

fn draw_answer(frame: &mut Frame, x: i32, y: i32, text: &str, selected: bool, c: i32) {
    if selected {
        frame.fill_rect(
            x - c / 2,
            y - 1,
            frame.width.saturating_sub((2 * x) as usize) + c as usize,
            c as usize,
            SELECT_BG,
        );
    }
    frame.draw_text(ZX_FONT, x, y, text, WHITE, (c / 8).max(1) as usize);
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mission_question_has_red_background() {
        let mut frame = Frame::new(256, 192);
        draw_prompt(&mut frame, true, false);
        let red = frame
            .pixels()
            .iter()
            .filter(|&&px| px == QUESTION_BG)
            .count();
        assert!(red > 0, "вопрос миссии не выделен красным фоном");
        assert!(
            frame.pixels().iter().any(|&px| px == WHITE),
            "текст вопроса должен оставаться белым"
        );
    }

    #[test]
    fn completion_dialog_is_blue_with_white_text() {
        let mut frame = Frame::new(256, 192);
        draw_completion(&mut frame);
        let blue = frame
            .pixels()
            .iter()
            .filter(|&&px| px == COMPLETE_BG)
            .count();
        assert!(blue > 0, "окно сдачи миссии не синее");
        assert!(
            frame.pixels().iter().any(|&px| px == WHITE),
            "текст благодарности должен быть белым"
        );
    }

    #[test]
    fn dialogs_keep_the_regular_screen_frame_and_bottom_padding() {
        let g = crate::cockpit::panel_geometry(256, 192);
        let frame_line = crate::cockpit::LINE as usize;
        let scenarios: [(&str, fn(&mut Frame), u32); 2] = [
            ("mission", |f| draw_prompt(f, true, false), BG),
            ("completion", draw_completion, COMPLETE_BG),
        ];
        for (name, draw, bg) in scenarios {
            let mut frame = Frame::new(256, 192);
            draw(&mut frame);
            let px = frame.pixels();
            let w = frame.width as usize;
            let mid_y = frame.height as usize / 2;
            assert_eq!(
                px[mid_y * w + g.margin as usize],
                FRAME,
                "{name}: боковая рамка пропала"
            );
            assert_eq!(
                px[mid_y * w + g.margin as usize - 1],
                bg,
                "{name}: рамка прилипла к краю экрана"
            );

            let inner_bottom = frame.height as usize - g.margin as usize - frame_line;
            let hint_bottom = (0..frame.height as usize)
                .rev()
                .find(|&y| (0..w).any(|x| px[y * w + x] == GREY))
                .expect("подпись внизу не нарисована");
            assert!(
                hint_bottom < inner_bottom,
                "{name}: подпись касается нижней рамки: {hint_bottom} >= {inner_bottom}"
            );
        }
    }

    #[test]
    fn mission_dialog_mentions_nova_before_question() {
        let mut frame = Frame::new(256, 192);
        draw_prompt(&mut frame, true, false);
        // При высоте 192 шаг шрифта `c = 8`: заголовок на y=17, нова на y=33.
        let pixels = frame.pixels();
        let width = frame.width as usize;
        let white_in_nova_row = (33..41)
            .flat_map(move |y| (17..140).map(move |x| pixels[y * width + x]))
            .filter(|&px| px == WHITE)
            .count();
        assert!(
            white_in_nova_row > 0,
            "фраза The Sun Is Going Nova! не нарисована"
        );
    }
}
