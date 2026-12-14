//! Нативный экран миссии поверх экрана original.
//!
//! Пока диалог открыт, Z80 стоит в цикле ожидания `sub_E1F7`: свой экран он
//! уже нарисовал, а символ ответа ещё не получил. Натив рисует только рамку,
//! фон и текст, не подменяя игровую логику. Общий для всех миссий экран
//! заливает фоном только пространство внутри белой рамки: цвет меняется по
//! атрибуту original (красный вопрос, синяя благодарность).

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
/// Атрибут `0x1F`: белые чернила по фиолетовому фону ZX (`paper 3`) — заставка
/// 3-й миссии. Брифинг после согласия идёт по красному (`0x17`), финал — по
/// синему (`0x0F`), как и благодарность первой миссии.
const MISSION3_OFFER_BG: u32 = 0xFFD7_00D7;
const MISSION3_BRIEF_BG: u32 = QUESTION_BG;
const COMPLETE_BG: u32 = 0xFF00_00D7;

/// Текст вопроса 3-й миссии из `docs/z80/mission3.md`: регистр и формулировка
/// сохранены. Переносы строк делает нативный слой по ширине экрана.
const MISSION3_OFFER: &str = "A BRAVE COMMANDER\n\nFOR A SPECIAL MISSION\n\n\nAre you interested (Y/N)?";
/// Имя планеты original генерирует из `PilotGalaxyData0`: это фиксированная
/// система галактики, не текущая (`PlanetPresent`) и не выбранная на карте
/// цель (`PlanetName`). В брифинге имя идёт один раз в обычном регистре, а в
/// приказе — капсом.
const MISSION3_BRIEF: &str = "The Thargons are using the space station at {planet} as a base for their invasion.\n\nYOUR MISSION:\n\nTO DESTROY THE SPACE STATION AT {PLANET}\n\nTake this E.C.M.System Jammer.\n\nGOOD LUCK!";
const MISSION3_COMPLETE: &str = "Inhabitants of {planet} awards you their highest honour - the {honour}.\n\nLIVE LONG AND PROSPER!";

/// Нарисовать вопрос миссии с подсветкой выбранного ответа.
pub(crate) fn draw_prompt(frame: &mut Frame, accept: bool, marines: bool) {
    let question = if marines {
        "Take The Marines On Board?"
    } else {
        "Will You Save Refugees?"
    };
    draw_screen(frame, QUESTION_BG, "Mission", |frame, area| {
        // Original сначала печатает `The Sun Is Going Nova!`, затем сам вопрос.
        // Весь фон внутри рамки уже красный — отдельной подложки не нужно.
        frame.draw_text(ZX_FONT, area.x, area.top + area.step * 2, NOVA, WHITE, area.scale);
        frame.draw_text(
            ZX_FONT,
            area.x,
            area.top + area.step * 5,
            question,
            WHITE,
            area.scale,
        );
        let y = area.top + area.step * 8;
        draw_answer(frame, area.x, y, "Y - Accept", accept, area.step);
        draw_answer(frame, area.x, y + area.step * 2, "N - Refuse", !accept, area.step);
        frame.draw_text(
            ZX_FONT,
            area.x,
            area.hint,
            "Y/N Or Arrows, Enter",
            GREY,
            area.scale,
        );
    });
}

/// Вопрос Cobra Mk IV из `sub_5FA1`: original печатает его обычным белым
/// текстом на чёрном экране, без цветной заливки framed-сообщений.
const COBRA_OFFER: &str = "DO YOU WANT TO BUY COBRA MK4 ?";

/// Нарисовать предложение покупки Cobra Mk IV.
pub(crate) fn draw_cobra_offer(frame: &mut Frame, accept: bool) {
    draw_screen(frame, BG, "Cobra Mk IV", |frame, area| {
        frame.draw_text(
            ZX_FONT,
            area.x,
            area.top + area.step * 2,
            COBRA_OFFER,
            WHITE,
            area.scale,
        );
        let y = area.top + area.step * 5;
        draw_answer(frame, area.x, y, "Y - Buy", accept, area.step);
        draw_answer(
            frame,
            area.x,
            y + area.step * 2,
            "N - Refuse",
            !accept,
            area.step,
        );
        frame.draw_text(
            ZX_FONT,
            area.x,
            area.hint,
            "Y/N Or Arrows, Enter",
            GREY,
            area.scale,
        );
    });
}

/// Нарисовать нативный экран `Game Over` с текстом захвата.
///
/// Original печатает framed-сообщение `0x0B` («Ship Boarded By …»), вариант
/// пиратов (`0x0D`) или таргонов (`0xD4`) и затем `0x5A` («They Show No
/// Mercy»). Номер галактики original выводит через код `0x01`; имя планеты в
/// этот момент уже очищено прыжком, поэтому в тексте его нет.
pub(crate) fn draw_capture(frame: &mut Frame, thargoid: bool, galaxy: u8) {
    let text = capture_text(thargoid, galaxy);
    draw_screen(frame, BG, "Game Over", |frame, area| {
        draw_wrapped(frame, area, &text, 2);
        frame.draw_text(ZX_FONT, area.x, area.hint, "Press Enter", GREY, area.scale);
    });
}

/// Текст захвата как в original: номер галактики и вариант «Pirates»/«Thargons».
fn capture_text(thargoid: bool, galaxy: u8) -> String {
    let ship = if thargoid { "Thargons" } else { "Pirates" };
    format!("Ship Boarded By {galaxy} {ship}!\n\nThey Show No Mercy")
}

/// Нарисовать синее сообщение original после доставки пассажиров.
///
/// `thanks` включает вторую строку: original печатает её позже, с паузой и
/// звуковым эффектом, поэтому окно появляется сразу после сдачи, а строка
/// добавляется по событию благодарности.
pub(crate) fn draw_completion(frame: &mut Frame, thanks: bool) {
    draw_screen(frame, COMPLETE_BG, "Mission Complete", |frame, area| {
        let y = area.top + area.step * 4;
        frame.draw_text(ZX_FONT, area.x, y, "You Have Saved Our Lives!", WHITE, area.scale);
        if thanks {
            frame.draw_text(
                ZX_FONT,
                area.x,
                y + area.step * 2,
                "Thank You, Commander!",
                WHITE,
                area.scale,
            );
        }
        frame.draw_text(ZX_FONT, area.x, area.hint, "Press Enter", GREY, area.scale);
    });
}

/// Нативный экран диалога 3-й миссии. Все тексты и цвета повторяют original;
/// нативный слой только закрывает его цикл ожидания клавиши. Имя планеты
/// берётся из состояния игры, почётное имя — из генератора original, а переносы
/// считаются по ширине экрана: в original длинная строка может обрываться
/// посреди слова.
pub(crate) fn draw_mission3(
    frame: &mut Frame,
    prompt: crate::app::Mission3Prompt,
    planet: &str,
    honour: &str,
) {
    use crate::app::Mission3Prompt;
    match prompt {
        Mission3Prompt::Offer { accept } => {
            // Original центрирует всё объявление; слева остаётся только выбор
            // Y/N и подсказка, которая рисуется ниже текста.
            draw_screen(frame, MISSION3_OFFER_BG, "", |frame, area| {
                draw_centered(frame, area.x, area.top, "WANTED", area.step);
                draw_wrapped_centered(frame, area, MISSION3_OFFER, 3);
                let y = area.top + area.step * 11;
                draw_answer(frame, area.x, y, "Y - Accept", accept, area.step);
                draw_answer(
                    frame,
                    area.x,
                    y + area.step * 2,
                    "N - Refuse",
                    !accept,
                    area.step,
                );
                frame.draw_text(
                    ZX_FONT,
                    area.x,
                    area.hint,
                    "Y/N Or Arrows, Enter",
                    GREY,
                    area.scale,
                );
            });
        }
        Mission3Prompt::Briefing => {
            let text = MISSION3_BRIEF
                .replace("{planet}", planet)
                .replace("{PLANET}", &planet.to_uppercase());
            draw_screen(frame, MISSION3_BRIEF_BG, "MISSION", |frame, area| {
                draw_wrapped(frame, area, &text, 2);
                frame.draw_text(ZX_FONT, area.x, area.hint, "Press Enter", GREY, area.scale);
            });
        }
        Mission3Prompt::Complete => {
            let text = MISSION3_COMPLETE
                .replace("{planet}", planet)
                .replace("{honour}", honour);
            draw_screen(frame, COMPLETE_BG, "MISSION COMPLETE", |frame, area| {
                draw_wrapped(frame, area, &text, 3);
                frame.draw_text(ZX_FONT, area.x, area.hint, "Press Enter", GREY, area.scale);
            });
        }
    }
}

/// Текст вопроса войны из `GoMissionWar`: original печатает его фиолетовым
/// (атрибут `0x1F`) и ждёт `Y/N`. Крупные строки повторяют вёрстку вопроса
/// 3-й миссии, сам вопрос сохранён по смыслу оригинала в Title Case.
const WAR_OFFER: &str =
    "A Brave Commander\n\nFor A Fighting Service\n\n\nAre You Interested (Y/N)?";

/// Нативный экран `GoMissionWar`. Вопрос повторяет объявление 3-й миссии по
/// вёрстке; сообщения о звании выглядят как обычный брифинг.
pub(crate) fn draw_war(frame: &mut Frame, prompt: crate::app::WarPrompt, planet: &str) {
    use crate::app::WarPrompt;
    match prompt {
        WarPrompt::Offer { accept } => {
            draw_screen(frame, MISSION3_OFFER_BG, "", |frame, area| {
                draw_centered(frame, area.x, area.top, "Wanted", area.step);
                draw_wrapped_centered(frame, area, WAR_OFFER, 3);
                let y = area.top + area.step * 11;
                draw_answer(frame, area.x, y, "Y - Accept", accept, area.step);
                draw_answer(
                    frame,
                    area.x,
                    y + area.step * 2,
                    "N - Refuse",
                    !accept,
                    area.step,
                );
                frame.draw_text(
                    ZX_FONT,
                    area.x,
                    area.hint,
                    "Y/N Or Arrows, Enter",
                    GREY,
                    area.scale,
                );
            });
        }
        WarPrompt::Message { token } => {
            let (title, text) = war_message_text(token, planet);
            draw_screen(frame, QUESTION_BG, title, |frame, area| {
                draw_wrapped(frame, area, &text, 2);
                frame.draw_text(ZX_FONT, area.x, area.hint, "Press Enter", GREY, area.scale);
            });
        }
    }
}

/// Текст сообщения войны по номеру original (`PrintMessage2`). Тексты взяты из
/// таблицы сообщений снапшота; обозначение звания и приказ сохранены в Title
/// Case, как в остальных нативных сообщениях.
fn war_message_text(token: u8, planet: &str) -> (&'static str, String) {
    match token {
        0xAD => (
            "Mission",
            "You Are Promoted To The Rank Of Lieutenant.\n\nYour Mission:\n\n\
             To Save Refugees From The Resisting Planets.\n\nGood Luck!"
                .to_string(),
        ),
        0xB5 => (
            "Mission",
            "You Are Promoted To The Rank Of Captain.\n\nYour Mission:\n\n\
             To Provide Resisting Planets With Firearms And Food.\n\nGood Luck!"
                .to_string(),
        ),
        0xB6 => (
            "Mission",
            "You Are Promoted To The Rank Of Major.\n\nYour Mission:\n\n\
             To Transport Descent To The Occupied Planets.\n\nGood Luck!"
                .to_string(),
        ),
        0xB7 => (
            "Mission",
            format!(
                "You Are Promoted To The Rank Of Lieutenant-Colonel.\n\nYour Mission:\n\n\
                 To Search And Destroy Hidden Thargon's Base Nearby {}.\n\nGood Luck!",
                planet
            ),
        ),
        0xB8 => (
            "Demobilized",
            // В таблице сообщений original слово напечатано с опечаткой
            // (`demobilizied`); сохраняем её, как и остальной текст.
            "You Are Demobilizied.\n\nThargon Invasion Had Stopped,\n\n\
             But If Is It For Ever?.."
                .to_string(),
        ),
        _ => ("Mission", String::new()),
    }
}

/// Печать текста с переносом по словам и тем же межстрочным интервалом.
/// Пустые строки original сохраняются как пропущенная строка экрана.
fn draw_wrapped(frame: &mut Frame, area: TextArea, text: &str, first: i32) {
    let width = ((frame.width as i32 - 2 * area.x) / area.step.max(1)).max(1) as usize;
    let last = ((area.hint - area.top) / area.step.max(1)).max(0);
    for (i, line) in wrap_text(text, width).into_iter().enumerate() {
        let row = first + i as i32;
        if row >= last {
            break;
        }
        if line.is_empty() {
            continue;
        }
        frame.draw_text(
            ZX_FONT,
            area.x,
            area.top + area.step * row,
            &line,
            WHITE,
            area.scale,
        );
    }
}

/// Печать центрированной строки тем же шрифтом, что и остальной текст.
fn draw_centered(frame: &mut Frame, x: i32, y: i32, text: &str, c: i32) {
    let width = text.chars().count() * c.max(1) as usize;
    let left = centered_x(frame.width, x, width);
    frame.draw_text(ZX_FONT, left, y, text, WHITE, (c / 8).max(1) as usize);
}

/// Печать объявления по центру: переносы по словам, каждая строка центрируется
/// отдельно. Y/N-выбор вызывающий рисует сам слева.
fn draw_wrapped_centered(frame: &mut Frame, area: TextArea, text: &str, first: i32) {
    let width = ((frame.width as i32 - 2 * area.x) / area.step.max(1)).max(1) as usize;
    let last = ((area.hint - area.top) / area.step.max(1)).max(0);
    for (i, line) in wrap_text(text, width).into_iter().enumerate() {
        let row = first + i as i32;
        if row >= last || line.is_empty() {
            continue;
        }
        let text_width = line.chars().count() * area.step.max(1) as usize;
        let x = centered_x(frame.width, area.x, text_width);
        frame.draw_text(
            ZX_FONT,
            x,
            area.top + area.step * row,
            &line,
            WHITE,
            area.scale,
        );
    }
}

/// Горизонтальная координата строки, CENTRED внутри доступной области.
fn centered_x(frame_width: usize, margin: i32, text_width: usize) -> i32 {
    let free = frame_width.saturating_sub((2 * margin).max(0) as usize);
    margin + free.saturating_sub(text_width) as i32 / 2
}

/// Разбить текст на строки, не разрывая слова. В original перенос может
/// пройтись по середине слова; здесь этого быть не должно.
fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        if paragraph.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if line.is_empty() {
                line.push_str(word);
            } else if line.chars().count() + 1 + word.chars().count() <= width {
                line.push(' ');
                line.push_str(word);
            } else {
                lines.push(std::mem::take(&mut line));
                line.push_str(word);
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

/// Координаты текста на типовом экране миссии.
#[derive(Clone, Copy)]
struct TextArea {
    x: i32,
    top: i32,
    hint: i32,
    step: i32,
    scale: usize,
}

/// Типовой экран миссий: общая рамка, заливка фона и заголовок.
///
/// Фон заливает только внутреннюю область рамки; снаружи остаётся чёрный
/// экран, как у остальных нативных страниц. Цвет фона задаёт вызывающий —
/// красный для вопроса или синий для благодарности (атрибуты original).
fn draw_screen(frame: &mut Frame, background: u32, title: &str, body: impl FnOnce(&mut Frame, TextArea)) {
    let c = text_step(frame);
    let area = text_origin(frame, c);
    let g = crate::cockpit::panel_geometry(frame.width as u32, frame.height as u32);
    let m = g.margin.max(0);
    let t = crate::cockpit::LINE.max(1);
    let inner_x = m + t;
    let inner_y = m + t;
    let inner_w = (frame.width as i32 - 2 * inner_x).max(0) as usize;
    let inner_h = (frame.height as i32 - 2 * inner_y).max(0) as usize;

    frame.clear(BG);
    frame.fill_rect(inner_x, inner_y, inner_w, inner_h, background);
    draw_frame(frame, m, t);
    draw_two_tone(frame, area.x, area.top, title, WHITE, LABEL, c);
    body(frame, area);
}

/// Шаг текста в пикселях: тот же, что у обычных экранов (8 на строку).
fn text_step(frame: &Frame) -> i32 {
    ((frame.height as f32 / 300.0).floor().max(1.0) as usize * 8).max(8) as i32
}

/// Отступы экрана совпадают с обычными: рамка на расстоянии
/// `panel_geometry().margin`, текст — на одну клетку правее и ниже рамки.
/// Подпись внизу отстоит от рамки на ту же клетку.
fn text_origin(frame: &Frame, c: i32) -> TextArea {
    let g = crate::cockpit::panel_geometry(frame.width as u32, frame.height as u32);
    let inner = g.margin + crate::cockpit::LINE;
    TextArea {
        x: inner + c,
        top: inner + c,
        hint: frame.height as i32 - inner - c - c,
        step: c,
        scale: (c / 8).max(1) as usize,
    }
}

/// Белая рамка как на остальных экранах. Рисуется после заливки, чтобы фон
/// не заходил на неё и не выходил за пределы экрана.
fn draw_frame(frame: &mut Frame, m: i32, t: i32) {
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
        draw_completion(&mut frame, true);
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
    fn capture_text_matches_original_variant_and_galaxy() {
        assert_eq!(
            capture_text(false, 1),
            "Ship Boarded By 1 Pirates!\n\nThey Show No Mercy"
        );
        assert_eq!(
            capture_text(true, 8),
            "Ship Boarded By 8 Thargons!\n\nThey Show No Mercy"
        );
    }

    #[test]
    fn capture_screen_is_game_over_with_white_text() {
        let mut frame = Frame::new(256, 192);
        draw_capture(&mut frame, false, 3);
        assert!(
            frame.pixels().iter().any(|&px| px == WHITE),
            "текст экрана Game Over не нарисован"
        );
    }

    #[test]
    fn mission_background_stays_inside_the_frame() {
        let g = crate::cockpit::panel_geometry(256, 192);
        let inner = (g.margin + crate::cockpit::LINE) as usize;
        let scenarios: [(&str, fn(&mut Frame), u32); 2] = [
            (
                "question",
                |f| draw_prompt(f, true, false),
                QUESTION_BG,
            ),
            ("completion", |f| draw_completion(f, true), COMPLETE_BG),
        ];
        for (name, draw, fill) in scenarios {
            let mut frame = Frame::new(256, 192);
            draw(&mut frame);
            let px = frame.pixels();
            let w = frame.width as usize;
            let h = frame.height as usize;

            assert_eq!(
                px[inner * w + inner],
                fill,
                "{name}: фон не заливает внутреннюю область рамки"
            );
            for (x, y) in [(0, 0), (w - 1, h - 1), (w / 2, 0), (0, h / 2)] {
                assert_eq!(
                    px[y * w + x],
                    BG,
                    "{name}: фон вышел за пределы рамки в ({x}, {y})"
                );
            }
            for y in 0..inner {
                assert!(
                    px[y * w..(y + 1) * w].iter().all(|&p| p != fill),
                    "{name}: фон закрасил верхнюю рамку"
                );
            }
            for y in (h - inner)..h {
                assert!(
                    px[y * w..(y + 1) * w].iter().all(|&p| p != fill),
                    "{name}: фон закрасил нижнюю рамку"
                );
            }
        }
    }

    #[test]
    fn dialogs_keep_the_regular_screen_frame_and_bottom_padding() {
        let g = crate::cockpit::panel_geometry(256, 192);
        let frame_line = crate::cockpit::LINE as usize;
        let scenarios: [(&str, fn(&mut Frame)); 2] = [
            ("mission", |f| draw_prompt(f, true, false)),
            ("completion", |f| draw_completion(f, true)),
        ];
        for (name, draw) in scenarios {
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
                BG,
                "{name}: фон вышел за рамку"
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

    #[test]
    fn mission3_text_takes_planet_name_from_state() {
        let brief = MISSION3_BRIEF
            .replace("{planet}", "Anleis")
            .replace("{PLANET}", &"Anleis".to_uppercase());
        let complete = MISSION3_COMPLETE
            .replace("{planet}", "Anleis")
            .replace("{honour}", "Ab-Ab");
        assert!(brief.contains("station at Anleis as a base"));
        assert!(brief.contains("STATION AT ANLEIS"));
        assert!(complete.contains("Inhabitants of Anleis awards"));
        assert!(complete.contains("honour - the Ab-Ab."));
        assert!(!(brief + &complete).contains('{'));
    }

    #[test]
    fn mission3_offer_lines_are_centred() {
        let frame = Frame::new(256, 192);
        let c = text_step(&frame);
        let area = text_origin(&frame, c);
        let text = "FOR A SPECIAL MISSION";
        let width = text.chars().count() * c as usize;
        let x = centered_x(frame.width, area.x, width);
        assert!(x > area.x, "строка объявления не сдвинута от левого края");
        let left = x - area.x;
        let right = frame.width as i32 - area.x - x - width as i32;
        assert!(
            (left - right).abs() <= 1,
            "строка не по центру: слева {left}, справа {right}"
        );
    }

    #[test]
    fn mission3_wrap_keeps_words_whole() {
        let lines = wrap_text(
            "The Thargons are using the space station at Anleis as a base for their invasion.",
            25,
        );
        assert_eq!(
            lines,
            [
                "The Thargons are using",
                "the space station at",
                "Anleis as a base for",
                "their invasion.",
            ]
        );
    }

    #[test]
    fn war_message_text_matches_rank_and_planet() {
        let (_, lieutenant) = war_message_text(0xAD, "Anleis");
        assert!(lieutenant.contains("Rank Of Lieutenant"));
        assert!(lieutenant.contains("Save Refugees"));

        let (_, colonel) = war_message_text(0xB7, "Anleis");
        assert!(colonel.contains("Lieutenant-Colonel"));
        assert!(colonel.contains("Nearby Anleis"));

        let (title, demob) = war_message_text(0xB8, "Anleis");
        assert_eq!(title, "Demobilized");
        assert!(demob.contains("Demobilizied"));
    }

    #[test]
    fn war_offer_screen_is_purple_with_white_text() {
        let mut frame = Frame::new(256, 192);
        draw_war(
            &mut frame,
            crate::app::WarPrompt::Offer { accept: true },
            "Anleis",
        );
        assert!(
            frame.pixels().iter().any(|&px| px == MISSION3_OFFER_BG),
            "вопрос войны не залит фиолетовым фоном"
        );
        assert!(
            frame.pixels().iter().any(|&px| px == WHITE),
            "текст вопроса войны не нарисован"
        );
    }
}
