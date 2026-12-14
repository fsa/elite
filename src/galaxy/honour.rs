//! Почётное имя из финального сообщения 3-й миссии.
//!
//! Original печатает имя рутиной `0xD885`. Сообщение вызывает её дважды через
//! дефис, поэтому имя состоит из двух частей. Каждая часть — от одного до
//! четырёх диграфов из таблицы `0xFD9B`; индекс и длина берутся из состояния
//! `DescrPlanetData`, которое прокручивает `sub_D5E1`.
//!
//! `DescrPlanetData` заполняется при показе данных планеты (`loc_EE8C`):
//! младшее слово — `PlanetData1` (`w1` 6-байтного состояния), старшее —
//! `PlanetData2` (`w2`). Генератор продолжает состояние, поэтому каждое
//! следующее имя зависит от предыдущего.

/// Таблица диграфов почётного имени (`0xFD9B`, 32 пары).
///
/// В original это не отдельная таблица, а начало общей области диграфов
/// `0xFD9B..0xFDF3` (44 пары). Имена планет читаются из неё же, но с окна
/// `0xFDB3` — на 12 пар (`0x18` байт) позже. Поэтому последние 20 пар этой
/// таблицы совпадают с первыми 20 парами таблицы планет, а индекс
/// `step & 0x3E` в обеих рутинах означает разные диграфы: `0` здесь — `AB`,
/// у планет — `AL`. Второй символ `?` не печатается (`sub_D8F8`).
const DIGRAPHS: &[u8; 64] = b"ABOUSEITILETSTONLONUTHNOALLEXEGEZACEBISOUSESARMAINDIREA?ERATENBE";

/// Состояние генератора — пара слов `DescrPlanetData`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Honour {
    data: [u16; 2],
}

impl Honour {
    /// Генератор с заданным состоянием (`DescrPlanetData`).
    pub fn from_state(data: [u16; 2]) -> Self {
        Self { data }
    }

    /// Записать состояние из данных показанной планеты — `loc_EE8C`.
    ///
    /// Шесть байт — это `w0`, `w1`, `w2` (младший, старший); в
    /// `DescrPlanetData` идут `w1` и `w2`.
    pub fn seed_from_planet(&mut self, state: [u8; 6]) {
        self.data = [
            u16::from_le_bytes([state[2], state[3]]),
            u16::from_le_bytes([state[4], state[5]]),
        ];
    }

    /// Следующее имя: две части через дефис (два вызова `0xD885`).
    ///
    /// Первая буква каждой части заглавная, остальные строчные — так
    /// `SetFlgPrn_xx1` включает режим печати имени.
    pub fn next_name(&mut self) -> String {
        let mut parts = [String::new(), String::new()];
        for part in &mut parts {
            let count = self.step() & 3;
            let mut first = true;
            for _ in 0..=count {
                let index = (self.step() & 0x3E) as usize;
                for &ch in &DIGRAPHS[index..index + 2] {
                    if ch == b'?' {
                        continue;
                    }
                    let ch = if first {
                        first = false;
                        ch.to_ascii_uppercase()
                    } else {
                        ch.to_ascii_lowercase()
                    };
                    part.push(ch as char);
                }
            }
        }
        format!("{}-{}", parts[0], parts[1])
    }

    /// Шаг `sub_D5E1`; возвращает `A` — старший байт нового младшего слова.
    ///
    /// ```text
    /// c   = бит 7 младшего байта lo
    /// p   = (lo << 1) & 0xFF | lo & 0xFF00
    /// new = hi + p + c
    /// lo  = new, hi = p
    /// A   = new >> 8
    /// ```
    fn step(&mut self) -> u8 {
        let lo = self.data[0];
        let hi = self.data[1];
        let carry = u16::from(lo & 0x80 != 0);
        let p = ((lo << 1) & 0x00FF) | (lo & 0xFF00);
        let new = hi.wrapping_add(p).wrapping_add(carry);
        self.data = [new, p];
        (new >> 8) as u8
    }
}
