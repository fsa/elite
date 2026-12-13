//! Чтение и запись состояния командира: список товаров, цены и деньги.

use super::Shop;
use super::items::{
    CARGO_BAY_ITEM, ENERGY_BOMB_ITEM, LIST_MAX, SUPER_LASER_ITEM, SUPER_LASER_TECH, TOAST_FRAMES,
};
use super::layout::{
    FLAG_BASE, OFF_CASH1, OFF_CASH2, OFF_COBRA, OFF_FREE_CARGO, OFF_FUEL, OFF_LASERS,
    OFF_MISSILES, OFF_TECH,
};
use crate::equipment;

impl Shop {
    /// Прочитать состояние командира и построить список товаров.
    pub(super) fn refresh(&mut self, mem: &[u8]) {
        let p = self.pilot();
        let cash2 = u16::from_le_bytes([mem[p + OFF_CASH2], mem[p + OFF_CASH2 + 1]]) as u32;
        let cash1 = u16::from_le_bytes([mem[p + OFF_CASH1], mem[p + OFF_CASH1 + 1]]) as u32;
        self.cash = cash2 * 10000 + cash1;
        self.fuel = mem[p + OFF_FUEL];
        self.missiles = mem[p + OFF_MISSILES];
        self.energy_bombs = self.units(mem, ENERGY_BOMB_ITEM);
        self.free_cargo = mem[p + OFF_FREE_CARGO];
        self.tech = mem[p + OFF_TECH];
        for (i, l) in self.lasers.iter_mut().enumerate() {
            *l = mem[p + OFF_LASERS + i];
        }
        self.in_flight = mem[self.layout.in_danger as usize] != 0;
        // Число товаров: `tech+3`, а при `tech+3 >= 12` сразу 14
        // (`add a,3; cp 0Ch; jr c; ld a,0Eh`). Поэтому уже с tech=9
        // печатается весь обычный список 1..14, а не `min(tech+3, 14)`.
        // Скрытый 15-й товар `sub_D8CE` разрешает при `tech+1 >= 15`; здесь он
        // показывается последней строкой, чтобы его можно было купить мышью.
        let mut n = self.tech as usize + 3;
        if n >= 0x0C {
            n = LIST_MAX;
        }
        if self.tech >= SUPER_LASER_TECH {
            n = SUPER_LASER_ITEM as usize;
        }
        self.rows = (1..=n as u8).collect();
        for n in 1..=LIST_MAX as u8 {
            self.fitted[n as usize] = self.flag_fitted(mem, n);
        }
        // У `Super Laser` нет флага оборудования: это лазер, а не счётчик.
        self.fitted[SUPER_LASER_ITEM as usize] = false;
        // Вместимость трюма — прямо по `SetMaxTonnage`, то есть по счётчику
        // `PilotLargeCargo`, а не по признаку «достигнут предел»: у Cobra
        // Mk IV отсеков может быть до четырёх (20/35/50/65/80 тонн).
        self.cargo_cap = equipment::max_tonnage(mem[self.flag_addr(CARGO_BAY_ITEM)]);
        self.cursor = self.cursor.min(self.rows.len().saturating_sub(1));
        // Наведение переживает перерисовку (после клика список обновляется,
        // но указатель остаётся на той же строке).
        self.hover = self.hover.filter(|&i| i < self.rows.len());
    }

    /// Ссылка на байт флага товара `number` (1..12) в блоке командира.
    pub(super) fn flag_addr(&self, number: u8) -> usize {
        self.pilot() + FLAG_BASE + number as usize
    }

    /// `byte_D08E != 0`: у командира Cobra Mk IV.
    pub(super) fn cobra_mk4(&self, mem: &[u8]) -> bool {
        equipment::is_cobra_mk4(mem[self.pilot() + OFF_COBRA])
    }

    /// Предел одинаковых устройств: 1 у Mk III, 4 у Mk IV.
    pub(super) fn max_units(&self, mem: &[u8]) -> u8 {
        equipment::max_units(self.cobra_mk4(mem))
    }

    /// Строка Energy Bomb для панели корабля: у Mk III — `Yes`/`No`,
    /// у Mk IV — количество из `PilotEnergyBomb` и предел (`2/4`).
    pub(super) fn energy_bomb_text(&self, mem: &[u8]) -> String {
        if self.cobra_mk4(mem) {
            format!("{}/{}", self.energy_bombs, self.max_units(mem))
        } else if self.energy_bombs == 0 {
            "No".to_string()
        } else {
            "Yes".to_string()
        }
    }

    /// Сколько устройств товара `number` уже установлено.
    ///
    /// Ячейки хранят счётчик со сдвинутой базой (`0xFF` — одно устройство и
    /// т. д.); расшифровка общая со страницей капитана. Миссионная метка
    /// `0x59` в `PilotLargeCargo` (`sub_6FFB`) считается одним отсеком.
    pub(super) fn units(&self, mem: &[u8], number: u8) -> u8 {
        let flag = mem[self.flag_addr(number)];
        if number == CARGO_BAY_ITEM && flag == 0x59 {
            1
        } else {
            equipment::count(flag)
        }
    }

    /// «Установлено» в смысле магазина: достигнут предел корабля.
    ///
    /// У Кладова `sub_EC4B`/`sub_6FFB` сравнивают счётчик с `byte_D08E`.
    /// Сравнение с самим маркером работает только для штатных значений
    /// (`0` и `0xFD`); кастомные сейвы ставят `1` как булев признак Mk IV,
    /// поэтому предел берётся по типу корабля, а счётчик — по формуле страницы
    /// капитана. Для штатных сейвов результат совпадает с original.
    fn flag_fitted(&self, mem: &[u8], number: u8) -> bool {
        self.units(mem, number) >= self.max_units(mem)
    }

    /// Отметить товар купленным (см. [`Self::flag_fitted`]).
    pub(super) fn mark_fitted(&mut self, mem: &mut [u8], number: u8) {
        let addr = self.flag_addr(number);
        let flag = mem[addr];
        let next = equipment::count(flag).saturating_add(1);
        if number == CARGO_BAY_ITEM {
            // Отсек хранится только в штатном виде: `FF/FE/FD/FC` — 1..4.
            // Так `SetMaxTonnage` оригинала понимает его и после кастомного
            // положительного значения (например, `0x02`).
            mem[addr] = 0u8.wrapping_sub(next);
        } else if flag == 0 || flag >= 0x7C {
            // `loc_EA75`: `dec (hl)` — с нуля получается 0xFF. У ECM это
            // сохраняет снятый бит 7 после стыковки (`0x7F` -> `0x7E` -> ...);
            // штатные счётчики лежат в `7C..7F` и `FC..FF`.
            mem[addr] = flag.wrapping_sub(1);
        } else {
            // Положительное значение из кастомного сейва (`0x04` — четыре
            // устройства) увеличиваем как число, а не уменьшаем.
            mem[addr] = next;
        }
    }

    /// Адрес записи цены товара `number`.
    ///
    /// `sub_EB2F` -> `loc_80B4`: для номеров 1..14 это `prices + (number-1)*3`,
    /// а для 15-го (`Super Laser`) оригинал выполняет `ld hl,667h` и читает
    /// три байта из ПЗУ (в 48K ROM — `21 00 00`, то есть 33000.0 CR).
    fn price_base(&self, number: u8) -> usize {
        if number >= SUPER_LASER_ITEM {
            self.layout.prices_high as usize
        } else {
            self.layout.prices as usize + (number as usize - 1) * 3
        }
    }

    /// Цена товара `number` из таблицы, десятые: `b0*10000 + b2*256 + b1`.
    ///
    /// Для FUEL средний байт — динамическая цена недостающего топлива
    /// (`byte_7060`).
    pub(super) fn price(&self, mem: &[u8], number: u8) -> u32 {
        let base = self.price_base(number);
        let b0 = mem[base] as u32;
        let b1 = mem[base + 1] as u32;
        let b2 = mem[base + 2] as u32;
        b0 * 10000 + b2 * 256 + b1
    }

    /// Цена для **отображения** (та же запись, что и при покупке).
    pub(super) fn price_shown(&self, mem: &[u8], number: u8) -> u32 {
        self.price(mem, number)
    }

    /// Списать деньги (`sub_D3EF` + `sub_D3FD` — то же самое вычитание).
    pub(super) fn pay(&mut self, mem: &mut [u8], price: u32) -> bool {
        if self.cash < price {
            // Оригинал: «CASH?» (токен 0xC5) плюс откат снимка `sub_E85D`.
            self.set_toast("Not enough cash");
            return false;
        }
        self.cash -= price;
        self.write_cash(mem);
        true
    }

    /// Вернуть деньги (`loc_D3E7` + `IncCASH` — возврат цены старого лазера).
    pub(super) fn refund(&mut self, mem: &mut [u8], sum: u32) {
        self.cash += sum;
        self.write_cash(mem);
    }

    fn write_cash(&mut self, mem: &mut [u8]) {
        let p = self.pilot();
        let (c2, c1) = ((self.cash / 10000) as u16, (self.cash % 10000) as u16);
        mem[p + OFF_CASH2..p + OFF_CASH2 + 2].copy_from_slice(&c2.to_le_bytes());
        mem[p + OFF_CASH1..p + OFF_CASH1 + 2].copy_from_slice(&c1.to_le_bytes());
    }

    pub(super) fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some(msg.into());
        self.toast_frames = TOAST_FRAMES;
    }

    /// Обновить производную переменную `Fuel` (`SetPilotFuel`:
    /// `Fuel = 2*fuel + fuel/4` — дальность прыжка в шагах `fuel>>2`).
    pub(super) fn write_fuel_derived(&self, mem: &mut [u8]) {
        let f = self.fuel;
        mem[self.layout.fuel_derived as usize] = f.wrapping_mul(2).wrapping_add(f / 4);
    }
}
