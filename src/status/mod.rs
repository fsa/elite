//! Нативный экран статуса пилота — клавиша F9, альтернатива экрану `L`.
//!
//! Оформление — просто белая рамка вокруг всего экрана. Данные читаются из
//! живого блока командира (`PilotName`); экран ничего не меняет и служит
//! только для просмотра. Сообщения о миссиях он получает через
//! [`MissionNotice`] из централизованного состояния, а не из памяти эмулятора.
//!
//! Показываются поля оригинала (`Cmd_L_PilotInfo` в версии Кладова):
//! имя командира, текущая и целевая системы гиперпрыжка, деньги, топливо,
//! правовой статус (`PilotLegalStatus`: `0` — чист, `< 0x32` — нарушитель,
//! дальше — беглец), боевой рейтинг (индекс названия из `PilotRating1` или
//! `PilotRating2`, как в `Cmd_L_PilotInfo`; см. [`crate::rating`]), ранг войны
//! по правилу `sub_D755` и установленное оборудование — в том же порядке,
//! что печатает оригинал.
//! Для Cobra Mk IV (`byte_D08E`) сверху добавляется строка типа корабля, а
//! перед каждым установленным флагом оборудования печатается его количество,
//! как в `Cmd_L_PilotInfo`: original нормализует ячейку через `set 7`, поэтому
//! `0x7F` (ECM после стыковки) и `0xFF` дают одну единицу, а `0xFE/0xFD/0xFC` —
//! две/три/четыре. Для Mk III вывод не меняется.
//! Сообщения миссий публикуются под оборудованием: так основная информация не
//! сдвигается, а все сообщения собираются в одном месте. Подробные флаги
//! перенесены в редактор отгрузок.

use crate::display::Frame;
use crate::galaxy::{self, GalaxyLayout};
use crate::rating;

mod draw;
#[cfg(test)]
mod tests;

/// Длина поля имени в блоке командира (`PilotName` — 10 символов и `NUL`).
const NAME_LEN: usize = 11;

/// Смещения полей внутри блока командира (`PilotName` = `0xD054`).
const OFF_LEGAL: usize = 11;
const OFF_CASH2: usize = 18;
const OFF_CASH1: usize = 20;
/// `PilotFrontLaser` и далее: FRONT, REAR, LEFT, RIGHT.
const OFF_LASERS: usize = 41;
const OFF_FUEL: usize = 46;
/// `PilotECMSystem`: `0x7F` — одна неактивная ECM (бит 7 снят при стыковке),
/// `0xFF` — одна активная (`ECM_On` ставит бит 7). Оба кода означают одно
/// устройство, потому что `Cmd_L_PilotInfo` перед печатью делает `set 7`.
const OFF_ECM: usize = 49;
/// `PilotAlienComputer` (бит 0 — компьютер установлен).
const OFF_ALIEN: usize = 50;
/// `PilotFuelScoops`.
const OFF_FUEL_SCOOPS: usize = 52;
/// `PilotEnergyBomb`.
const OFF_ENERGY_BOMB: usize = 54;
/// `PilotEnergyUnit`.
const OFF_ENERGY_UNIT: usize = 55;
/// `PilotDockingComputer`.
const OFF_DOCKING_COMPUTER: usize = 56;
/// `PilotGalacticHyper`.
const OFF_GALACTIC: usize = 57;
/// `PilotRating2` (смещение `0x0E`): бит 7 — война была/идёт, бит 6 — война
/// закончена, биты 3..1 — ранг в `sub_D755`.
const OFF_RATING2: usize = 14;
/// `byte_D08E` (смещение 58 в блоке командира): `<>0` — Cobra Mk IV.
/// Original ставит туда `0xFD` при покупке (`sub_5FA1`) и проверяет только
/// ненулевое значение, когда печатает счётчики оборудования.
const OFF_COBRA: usize = 58;
/// `PilotTargonWar` (смещение `0x3B`): `<>0` — война идёт или уже закончилась.
const OFF_WAR: usize = 59;
/// `PilotExtWeapon`: бит 6 — устройство невидимости, бит 7 — Jammer 3-й миссии.
const OFF_EXT_WEAPON: usize = 0x5C;
const EXT_CLOAKING_DEVICE: u8 = 0x40;
const EXT_ECM_JAMMER: u8 = 0x80;

/// Флаги оборудования в порядке `Cmd_L_PilotInfo` (таблица `loc_F098+2`).
const EQUIPMENT_FLAGS: [(usize, &str); 6] = [
    (OFF_ECM, "E.C.M.System"),
    (OFF_FUEL_SCOOPS, "Fuel Scoops"),
    (OFF_ENERGY_BOMB, "Energy Bomb"),
    (OFF_ENERGY_UNIT, "Energy Unit"),
    (OFF_DOCKING_COMPUTER, "Docking Computer"),
    (OFF_GALACTIC, "Galactic Hyperspace"),
];

/// Крепления лазеров — токены `0x60..0x63`.
const MOUNTS: [&str; 4] = ["Front", "Rear", "Left", "Right"];
/// Названия типов лазеров — токены `0x67/0x68/0x75/0x76`, неизвестный тип
/// оригинал печатает как `SUPER LASER` (`0xF6`).
const LASERS: [&str; 5] = [
    "",
    "Pulse Laser",
    "Beam Laser",
    "Military Laser",
    "Mining Laser",
];

/// Действие миссии, которое доступно на странице commander по `Y`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionAction {
    /// Миссию ещё можно взять: `Y` посылает original клавишу `2`.
    Offer,
    /// Пассажиры доставлены: `Y` посылает original клавишу `3`.
    Unload,
}

/// Цвет приглашения: атрибут original `0x17` (белый по красному).
const NOTICE_RED: u32 = 0xFFD7_0000;
/// Цвет благодарности: атрибут original `0x0F` (белый по синему).
const NOTICE_BLUE: u32 = 0xFF00_00D7;

/// Сообщение миссии в нижней части страницы commander.
///
/// Список этих сообщений общий для всех миссий: движок публикует их внизу
/// экрана, не сдвигая основную информацию и блок оборудования.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissionNotice {
    /// Заголовок в регистре, в котором его печатает игра.
    pub title: &'static str,
    /// Подсказка о доступном действии.
    pub hint: Option<&'static str>,
    /// Цвет текста: красный для приглашения, синий для завершения.
    pub color: u32,
}

impl MissionNotice {
    /// Original предлагает спасти беженцев: красный, как атрибут `0x17`.
    pub fn offer() -> Self {
        Self {
            title: "The Sun Is Going Nova!",
            hint: Some("Press Y To Open Mission"),
            color: NOTICE_RED,
        }
    }

    /// Пассажиры доставлены: то же название, но синим, как сообщение `0x0F`.
    pub fn unload() -> Self {
        Self {
            title: "The Sun Is Going Nova!",
            hint: Some("Press Y To Unload Refugees"),
            color: NOTICE_BLUE,
        }
    }
}

/// Раскладка экрана статуса (адреса версии Кладова).
#[derive(Clone, Copy)]
pub struct StatusLayout {
    /// Адрес живого блока командира (`PilotName`).
    pub pilot: u16,
    /// Раскладка галактики — имя текущей системы и её номер.
    pub galaxy: GalaxyLayout,
}

/// Раскладка версии Кладова (`zx_bin/kladov128.bin`).
pub const KLADOV_STATUS: StatusLayout = StatusLayout {
    pilot: 0xD054,
    galaxy: galaxy::KLADOV_GALAXY,
};

/// Снимок данных командира для отрисовки.
#[derive(Clone, Debug, Default, PartialEq)]
struct Info {
    name: String,
    system: String,
    /// Система, выбранная для гиперпрыжка.
    target: String,
    /// Деньги десятыми кредита (`cash2*10000 + cash1`).
    cash: u32,
    /// Топливо десятыми светового года (`70` = `7.0 LY`).
    fuel: u8,
    /// `PilotLegalStatus`.
    legal: u8,
    /// Индекс названия боевого рейтинга, выбранный по правилам
    /// `Cmd_L_PilotInfo` (см. [`crate::rating`]).
    rating: u8,
    /// Ранг войны, который `sub_D755` печатает после рейтинга (`None` — ранг
    /// не показывается). Уже включает `(IN RESERVE)`, если original его добавил.
    rank: Option<String>,
    /// `<>0` в `byte_D08E`: у игрока Cobra Mk IV.
    cobra_mk4: bool,
    /// Установленное оборудование в порядке оригинала.
    equipment: Vec<String>,
}

/// Состояние и отрисовка экрана статуса.
pub struct Status {
    /// Показывается ли экран сейчас.
    pub active: bool,
    layout: StatusLayout,
    info: Info,
}

impl Status {
    pub fn new() -> Self {
        Status {
            active: false,
            layout: KLADOV_STATUS,
            info: Info::default(),
        }
    }

    /// Открыть экран: снять состояние командира из памяти запущенной игры.
    pub fn open(&mut self, mem: &[u8], layout: StatusLayout) {
        self.layout = layout;
        let p = layout.pilot as usize;
        let gl = layout.galaxy;
        let seed: [u8; 6] = mem[gl.seed..gl.seed + 6].try_into().unwrap();
        let planets = galaxy::planets(seed);
        let digraphs = &mem[gl.digraphs..gl.digraphs + 64];
        let at = |x: usize, y: usize| {
            galaxy::nearest(&planets, gl.metric, mem[x] as i32, mem[y] as i32)
                .map(|planet| title_case(&galaxy::name(planet.state, digraphs)))
                .unwrap_or_default()
        };
        let cobra = mem[p + OFF_COBRA] != 0;
        self.info = Info {
            name: read_name(&mem[p..p + NAME_LEN]),
            system: at(gl.sys_x, gl.sys_y),
            target: at(gl.target_x, gl.target_y),
            cash: u16::from_le_bytes([mem[p + OFF_CASH2], mem[p + OFF_CASH2 + 1]]) as u32
                * 10000
                + u16::from_le_bytes([mem[p + OFF_CASH1], mem[p + OFF_CASH1 + 1]]) as u32,
            fuel: mem[p + OFF_FUEL],
            legal: mem[p + OFF_LEGAL],
            rating: rating::commander_tier(&mem[p..]),
            rank: read_rank(mem[p + OFF_RATING2], mem[p + OFF_WAR]),
            cobra_mk4: cobra,
            equipment: read_equipment(&mem[p..], cobra),
        };
        self.active = true;
    }

    /// Закрыть экран (возврат к экрану игры).
    pub fn close(&mut self) {
        self.active = false;
    }

    /// Нарисовать экран во весь слой. Сообщения миссий приходят из
    /// централизованного состояния, а не из памяти эмулятора.
    pub fn draw(&self, f: &mut Frame, font: &[u8], notices: &[MissionNotice]) {
        draw::draw(self, &self.info, notices, f, font);
    }

    /// Строка денег для экрана (`100.0 Cr`).
    fn cash_text(&self) -> String {
        format!("{}.{} Cr", self.info.cash / 10, self.info.cash % 10)
    }

    /// Строка топлива для экрана (`7.0 Light Years`).
    fn fuel_text(&self) -> String {
        format!("{}.{} Light Years", self.info.fuel / 10, self.info.fuel % 10)
    }

    /// Правовой статус (`Cmd_L_PilotInfo`: `0` — чист, `< 0x32` — нарушитель).
    fn legal_text(&self) -> &'static str {
        match self.info.legal {
            0 => "Clean",
            1..=0x31 => "Offender",
            _ => "Fugitive",
        }
    }

    /// Название боевого рейтинга, как его печатает `Cmd_L_PilotInfo`.
    fn rating_text(&self) -> &'static str {
        rating::name(self.info.rating)
    }
}

/// Ранг войны из `sub_D755`: original печатает его после рейтинга, только если
/// `PilotTargonWar <> 0`, взведён бит 7 `PilotRating2` и ненулевые биты 3..1.
/// Индекс `(PilotRating2 >> 1) & 7` выбирает сообщения `0xA0..0xA6` второй
/// таблицы (`0xA5` — `In Reserve`, `0xA6` — `By`); бит 6 дополнительно печатает
/// `0xA5`. Нативный экран сохраняет этот порядок и пишет названия в том же
/// регистре, что и остальные значения страницы.
fn read_rank(rating2: u8, war: u8) -> Option<String> {
    if war == 0 || rating2 & 0x80 == 0 || rating2 & 0x0E == 0 {
        return None;
    }
    let name = match (rating2 >> 1) & 7 {
        1 => "Lieutenant",
        2 => "Captain",
        3 => "Major",
        4 => "Colonel",
        5 => "General",
        6 => "In Reserve",
        7 => "By",
        _ => unreachable!(),
    };
    let mut text = name.to_string();
    if rating2 & 0x40 != 0 {
        text.push_str(" (In Reserve)");
    }
    Some(text)
}

impl Default for Status {
    fn default() -> Self {
        Status::new()
    }
}

/// Список установленного оборудования в порядке `Cmd_L_PilotInfo`:
/// шесть флагов, четыре лазера, компьютер и устройство невидимости.
/// Jammer заменяет название ECM, а не добавляет отдельную строку.
/// У Cobra Mk IV перед флагами original печатает количество (`PrintMessage1_A_Space`),
/// поэтому каждая такая строка начинается с числа. Лазеры, компьютер и cloak
/// остаются без счётчика: original печатает их отдельными токенами.
fn read_equipment(block: &[u8], cobra: bool) -> Vec<String> {
    let mut list = Vec::new();
    for &(off, name) in &EQUIPMENT_FLAGS {
        let flag = block[off];
        if flag == 0 {
            continue;
        }
        // `Cmd_L_PilotInfo` печатает вместо `E.C.M.System` токен `0xCF`
        // (`E.C.M.System Jammer`), когда взведён бит 7 `PilotExtWeapon`.
        let name = if off == OFF_ECM && block[OFF_EXT_WEAPON] & EXT_ECM_JAMMER != 0 {
            "E.C.M.System Jammer"
        } else {
            name
        };
        list.push(equipment_line(name, flag, cobra));
    }
    for (i, &mount) in MOUNTS.iter().enumerate() {
        match block[OFF_LASERS + i] {
            0 => {}
            t => {
                let laser = LASERS.get(t as usize).copied().unwrap_or("Super Laser");
                list.push(format!("{mount} {laser}"));
            }
        }
    }
    if block[OFF_ALIEN] & 1 != 0 {
        list.push("Alien Computer".to_string());
    }
    if block[OFF_EXT_WEAPON] & EXT_CLOAKING_DEVICE != 0 {
        list.push("Cloaking Device".to_string());
    }
    list
}

/// Строка оборудования с количеством для Cobra Mk IV.
fn equipment_line(name: &str, flag: u8, cobra: bool) -> String {
    if cobra {
        format!("{} {}", equipment_count(flag), name)
    } else {
        name.to_string()
    }
}

/// Число устройств в ячейке оборудования.
///
/// `Cmd_L_PilotInfo` перед печатью делает `set 7,b`, а затем `ld a,30h / sub b`:
/// для корректных ячеек получается ASCII-цифра. Так `0x7F` (неактивная ECM) и
/// `0xFF` (активная) дают `1`, `0xFE/0xFD/0xFC` — `2/3/4`. Положительные значения
/// из кастомных сейвов читаем как число (`0x04` — четыре). Код со старшим битом
/// вне диапазона цифр (`0xF4`) означает двенадцать по той же формуле.
fn equipment_count(flag: u8) -> u8 {
    let encoded = flag | 0x80;
    let original = 0x30u8.wrapping_sub(encoded);
    if original.is_ascii_digit() {
        original - b'0'
    } else if flag & 0x80 != 0 {
        // Код со старшим битом, но больше девяти устройств: original вывел бы
        // токен вместо цифры, а нативный экран показывает закодированное число.
        0u8.wrapping_sub(encoded)
    } else {
        flag.max(1)
    }
}

/// Имя командира: строка до `NUL`, без хвостовых пробелов; непечатаемые
/// байты заменяются на `?`, чтобы повреждённый сейв не ломал отрисовку.
fn read_name(block: &[u8]) -> String {
    let end = block.iter().position(|&b| b == 0).unwrap_or(block.len());
    let name: String = block[..end]
        .iter()
        .map(|&b| if (0x20..0x7F).contains(&b) { b as char } else { '?' })
        .collect();
    name.trim_end().to_string()
}

/// Имя системы в том виде, как его печатает оригинал: первая буква заглавная,
/// остальные — строчные (`LAVE` -> `Lave`).
fn title_case(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + &chars.as_str().to_ascii_lowercase(),
        None => String::new(),
    }
}
