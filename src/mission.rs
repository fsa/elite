//! Компонент миссий Кладова.
//!
//! Единое место, где по состоянию original определяется:
//! - активна ли первая миссия Nova (красный кокпит);
//! - какое действие доступно на странице commander по `Y`;
//! - какое сообщение original уже показывает в своём цикле ожидания клавиши.
//!
//! Нативный слой не разбирает адреса и биты сам: он спрашивает компонент и
//! показывает полученное [`MissionMessage`]. Маркет в миссиях не участвует:
//! переход в задание идёт только через страницу commander.

use crate::state::MissionInfo;

/// `PilotExtWeapon`: бит 5 — пассажиры в трюме, бит 0 — миссия уже выдавалась.
const EXT_REFUGEES: u8 = 0x20;
const EXT_ISSUED: u8 = 0x01;
/// `PilotExtWeapon`: бит 7 — выдан ECM Jammer 3-й миссии, бит 3 — миссия сдана.
const EXT_MISSION3_JAMMER: u8 = 0x80;
const EXT_MISSION3_DONE: u8 = 0x08;
/// `JumpCountdown`: original обнуляет `PilotMission1` в начале гиперпрыжка.
/// Нативный слой запоминает прыжок после посадки, чтобы сдача предлагалась
/// даже если живые флаги original уже изменились по другой ветке.
const JUMP_COUNTDOWN: usize = 0xDBA1;

/// Атрибут заливки `sub_D162`: `0x0F` — белый по синему, `0x17` — белый по
/// красному, `0x1F` — белый по фиолетовому (вопрос 3-й миссии).
const Z80_MESSAGE_ATTR: usize = 0x5820;
const ATTR_OFFER3: u8 = 0x1F;
const ATTR_BRIEF3: u8 = 0x17;
const ATTR_THANKS: u8 = 0x0F;

/// Живой блок командира (`PilotName = 0xD054`) и смещения внутри него.
const PILOT: usize = 0xD054;
const CARGO_OFF: usize = 0x17;
const GEM_STONES_OFF: usize = 0x26;
const MINERAL_LIFE_OFF: usize = 0x32;
/// `PilotMission1` и его рантайм-признак в полёте.
const PILOT_MISSION1: usize = 0xD081;
const PILOT_MISSION1_IN_FLIGHT: usize = 0xD0BA;
const EXT_WEAPON_ADDR: usize = 0xD0B0;

/// PC цикла `ld a,(PressKeyPrnSymbol)` в `sub_E1F7`.
const WAIT_PC_START: u16 = 0xE1FD;
const WAIT_PC_END: u16 = 0xE205;
/// `PressKeyPrnSymbol`: original держит тут `0xFF`, пока клавиша не нажата.
const PRESS_KEY_SYMBOL: usize = 0xFC0D;
const NO_KEY: u8 = 0xFF;
/// Возврат из `sub_E1F7`, вызванного из `sub_E6D6` (вопрос `Y/N`).
const OFFER_CALLER: u16 = 0xE6D9;
/// Реальный возврат из цикла ввода при запросе миссии: `sub_E776` продолжает
/// работу после `call sub_E1F7` по адресу `E780`.
const OFFER_CALLER_ALT: u16 = 0xE780;
/// Возврат из `sub_E1F7`, вызванного из `sub_D148` (сообщение сдачи).
const THANKS_CALLER: u16 = 0xD11A;
/// Возврат из `sub_E1F7`, вызванного из `loc_D123` (вопрос 3-й миссии).
const MISSION3_OFFER_CALLER: u16 = 0xD12F;
/// Номера сообщений `sub_D162`: вопрос, брифинг и финал 3-й миссии. Последний
/// делит атрибут и адрес возврата с благодарностью первой (`0x0F`).
const MSG_MISSION3_OFFER: u8 = 0x58;
const MSG_MISSION3_BRIEF: u8 = 0x59;
const MSG_MISSION3_DONE: u8 = 0x0A;

/// Сообщение миссии, которое должен показать нативный слой.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionMessage {
    /// Original предлагает взять беженцев или десант.
    RefugeeOffer { marines: bool },
    /// Пассажиры доставлены: синее окно благодарности.
    RefugeeThanks,
    /// Original предлагает 3-ю миссию сразу после посадки/прыжка.
    Mission3Offer,
    /// После согласия original выдал Jammer и ждёт закрытия брифинга.
    Mission3Briefing,
    /// Станция таргонов уничтожена: синее окно завершения 3-й миссии.
    Mission3Complete,
}

/// Наблюдатель состояния миссий. Хранит снимок полей и события, уже показанные
/// нативным экранам, чтобы одно и то же сообщение не появлялось дважды.
#[derive(Clone, Debug, Default)]
pub struct Missions {
    info: MissionInfo,
    pending: Option<MissionMessage>,
    /// Последнее состояние доступности предложений: сброс флагов original
    /// после согласия должен снять блокировку повторного показа.
    offer_available: bool,
    offer_announced: bool,
    thanks_announced: bool,
    /// original гасит `PilotMission1` перед тоннелем, но красный кокпит должен
    /// дожить до конца перехода.
    nova_latch: bool,
    /// Пассажиры посажены с commander, но ещё не перевезены.
    boarding_done: bool,
    /// После посадки был гиперпрыжок: сдача доступна на следующей станции.
    delivery_ready: bool,
    /// Три диалога 3-й миссии original повторяет в цикле ожидания, пока не
    /// получит клавишу: показываем каждый только один раз.
    mission3_offer_announced: bool,
    mission3_brief_announced: bool,
    mission3_complete_announced: bool,
}

impl Missions {
    /// Обновить снимок. Вызывается вместе с обновлением [`GameState`](crate::state::GameState).
    pub fn update(&mut self, mem: &[u8]) {
        self.info = MissionInfo::from_memory(mem);
        if self.boarding_done && mem.get(JUMP_COUNTDOWN).copied().unwrap_or(0) > 0 {
            self.delivery_ready = true;
        }
        self.offer_available = self.offer_available();
        if !self.offer_available {
            self.offer_announced = false;
        }
        if !self.thanks_available() {
            self.thanks_announced = false;
        }
        if !matches!(self.info.mission3, 1 | 2) {
            self.mission3_offer_announced = false;
        }
        if self.info.mission3 != 3 || self.info.ext_weapon & EXT_MISSION3_JAMMER == 0 {
            self.mission3_brief_announced = false;
        }
        if self.info.ext_weapon & EXT_MISSION3_DONE == 0 {
            self.mission3_complete_announced = false;
        }
    }

    /// Первая миссия активна: красный кокпит и фильтр вида.
    ///
    /// Учитывает защёлку на время гиперперехода, когда живые флаги original
    /// уже сброшены, а анимация ещё идёт.
    pub fn nova_active(&self) -> bool {
        self.nova_latch || self.info.mission1_active()
    }

    /// Запомнить гиперпрыжок после посадки пассажиров.
    ///
    /// `PilotMission1` сбрасывается original в начале прыжка, но его живые
    /// флаги к моменту стыковки могут измениться по другой ветке. Признак
    /// прыжка хранится в компоненте, чтобы сдача предлагалась на следующей
    /// станции независимо от этих изменений.
    pub fn note_jump(&mut self) {
        if self.boarding_done {
            self.delivery_ready = true;
        }
    }

    /// Задержать красный цвет до конца перехода.
    ///
    /// Проверку флагов делают вызывающие: к моменту тоннеля original уже мог
    /// сбросить `PilotMission1`, но анимация должна остаться красной.
    pub fn hold_nova(&mut self) {
        self.nova_latch = true;
    }

    /// Снять защёлку после конца нативной анимации.
    pub fn release_nova(&mut self) {
        self.nova_latch = false;
    }

    /// Живое состояние 3-й миссии после последнего `update()`.
    pub fn mission3(&self) -> u8 {
        self.info.mission3
    }

    /// Ветка original: беженцы (`PilotRating2 < 0x84`) или десант.
    pub fn marines(&self) -> bool {
        self.info.rating2 >= 0x84
    }

    /// Посадить пассажиров после согласия на странице commander.
    ///
    /// Это в точности работа `sub_E6D6`: cleared-трюм и бит 5
    /// `PilotExtWeapon`. Original сам делает её при согласии в маркете, но
    /// теперь предложение приходит после посадки, когда `PilotMission1` уже
    /// выставлен и `GoMission1` не сработает.
    pub fn board_refugees(&mut self, mem: &mut [u8]) {
        let from = PILOT + CARGO_OFF;
        if let Some(cargo) = mem.get_mut(from..from + 18) {
            for cell in cargo.iter_mut() {
                *cell = 0;
            }
        }
        if let Some(ext) = mem.get_mut(EXT_WEAPON_ADDR) {
            *ext |= EXT_REFUGEES;
        }
        self.boarding_done = true;
        self.delivery_ready = false;
        self.update(mem);
    }

    /// Отказ от миссии: снять активный флаг, но сохранить маркер выдачи.
    pub fn decline_offer(&mut self, mem: &mut [u8]) {
        for addr in [PILOT_MISSION1, PILOT_MISSION1_IN_FLIGHT] {
            if let Some(cell) = mem.get_mut(addr) {
                *cell = 0;
            }
        }
        self.boarding_done = false;
        self.delivery_ready = false;
        self.update(mem);
    }

    /// Сдача пассажиров: записи `Cmd_3_SellProducrs` после `sub_7FA1`.
    ///
    /// Применяется нативно даже если original не дошёл до своей ветки: он
    /// требует `PilotMission1 == 0` и нахождения вне зоны боёв, а предложение
    /// теперь приходит со страницы commander.
    pub fn complete_delivery(&mut self, mem: &mut [u8]) {
        for addr in [
            PILOT_MISSION1,
            PILOT_MISSION1_IN_FLIGHT,
            PILOT + MINERAL_LIFE_OFF,
        ] {
            if let Some(cell) = mem.get_mut(addr) {
                *cell = 0;
            }
        }
        if let Some(ext) = mem.get_mut(EXT_WEAPON_ADDR) {
            *ext = (*ext | EXT_ISSUED) & !EXT_REFUGEES;
        }
        if let Some(gems) = mem.get_mut(PILOT + GEM_STONES_OFF) {
            *gems = 100;
        }
        self.boarding_done = false;
        self.delivery_ready = false;
        self.update(mem);
    }

    /// Наблюдать за original, когда он сам ждёт клавишу в цикле `sub_E1F7`.
    ///
    /// `sub_D162` и вопрос `Y/N` используют один цикл `sub_E1F7`, поэтому PC
    /// одного недостаточно: различаем вызов по адресу возврата на стеке Z80 и
    /// по атрибуту заливки сообщения.
    pub fn observe_z80(&mut self, pc: u16, sp: u16, mem: &[u8], message_token: u8) {
        if !(WAIT_PC_START..=WAIT_PC_END).contains(&pc)
            || mem.get(PRESS_KEY_SYMBOL).copied() != Some(NO_KEY)
        {
            return;
        }
        let Some(bytes) = mem.get(sp as usize..sp as usize + 2) else {
            return;
        };
        let caller = u16::from_le_bytes([bytes[0], bytes[1]]);
        self.update(mem);
        let attr = mem.get(Z80_MESSAGE_ATTR).copied().unwrap_or(0);
        match caller {
            OFFER_CALLER | OFFER_CALLER_ALT
                if self.offer_available && !self.offer_announced =>
            {
                self.offer_announced = true;
                self.pending = Some(MissionMessage::RefugeeOffer {
                    marines: self.marines(),
                });
            }
            MISSION3_OFFER_CALLER
                if message_token == MSG_MISSION3_OFFER
                    && attr == ATTR_OFFER3
                    && matches!(self.info.mission3, 1 | 2)
                    && !self.mission3_offer_announced =>
            {
                self.mission3_offer_announced = true;
                self.pending = Some(MissionMessage::Mission3Offer);
            }
            THANKS_CALLER
                if message_token == MSG_MISSION3_BRIEF
                    && attr == ATTR_BRIEF3
                    && self.info.mission3 == 3
                    && self.info.ext_weapon & EXT_MISSION3_JAMMER != 0
                    && !self.mission3_brief_announced =>
            {
                self.mission3_brief_announced = true;
                self.pending = Some(MissionMessage::Mission3Briefing);
            }
            // Финал 3-й миссии и благодарность первой имеют одинаковый
            // адрес возврата и атрибут. Проверяем токен раньше, иначе при
            // обоих выставленных битах сообщение ушло бы не туда.
            THANKS_CALLER
                if message_token == MSG_MISSION3_DONE
                    && attr == ATTR_THANKS
                    && self.info.ext_weapon & EXT_MISSION3_DONE != 0
                    && !self.mission3_complete_announced =>
            {
                self.mission3_complete_announced = true;
                self.pending = Some(MissionMessage::Mission3Complete);
            }
            THANKS_CALLER
                if attr == ATTR_THANKS
                    && self.info.ext_weapon & (EXT_REFUGEES | EXT_ISSUED)
                        == EXT_REFUGEES | EXT_ISSUED
                    && !self.thanks_announced =>
            {
                self.thanks_announced = true;
                self.pending = Some(MissionMessage::RefugeeThanks);
            }
            _ => {}
        }
    }

    /// Забрать следующее сообщение. Нативный слой показывает его один раз.
    pub fn take_message(&mut self) -> Option<MissionMessage> {
        self.pending.take()
    }

    /// Сообщение 3-й миссии, если original ждёт клавиши именно в нём.
    ///
    /// Обычный опрос может наткнуться и на диалог первой миссии: он должен
    /// остаться в очереди для сеанса с commander, а не пропасть.
    pub fn mission3_message(&self) -> Option<MissionMessage> {
        match self.pending {
            Some(m @ (MissionMessage::Mission3Offer
            | MissionMessage::Mission3Briefing
            | MissionMessage::Mission3Complete)) => Some(m),
            _ => None,
        }
    }

    /// Сообщение уже показано и обработано нативным экраном.
    pub fn acknowledge(&mut self, message: MissionMessage) {
        match message {
            MissionMessage::RefugeeOffer { .. } => self.offer_announced = true,
            MissionMessage::RefugeeThanks => self.thanks_announced = true,
            MissionMessage::Mission3Offer => self.mission3_offer_announced = true,
            MissionMessage::Mission3Briefing => self.mission3_brief_announced = true,
            MissionMessage::Mission3Complete => self.mission3_complete_announced = true,
        }
        if self.pending == Some(message) {
            self.pending = None;
        }
    }

    /// Пассажиры доставлены: в трюме ещё сидят беженцы, а прыжок после посадки
    /// уже был. Original снимает `PilotMission1` в начале прыжка, но его живые
    /// флаги мог изменить и сам original, поэтому прыжок дополнительно запоминается
    /// в компоненте. Старые сеймы без нашего сеанса распознаются по снятому
    /// `PilotMission1` и активной войне, как в `sub_7FA1`.
    pub fn thanks_available(&self) -> bool {
        if self.info.ext_weapon & (EXT_REFUGEES | EXT_ISSUED) != EXT_REFUGEES | EXT_ISSUED
            || self.marines()
        {
            return false;
        }
        self.delivery_ready
            || (self.info.mission1 == 0 && self.info.targon_war >= 2)
    }

    /// Триггер Nova уже сработал при гиперпрыжке, но пассажиры ещё не взяты.
    ///
    /// Original ставит `PilotMission1` и маркер выдачи молча: сообщение
    /// переносится на страницу commander после приземления. Трюм остаётся
    /// свободным, поэтому игрок спокойно продаёт товар перед посадкой
    /// беженцев — как в оригинале.
    pub fn offer_available(&self) -> bool {
        self.info.mission1 != 0
            && self.info.ext_weapon & EXT_ISSUED != 0
            && self.info.ext_weapon & EXT_REFUGEES == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Vec<u8> {
        let mut mem = vec![0u8; 0x10000];
        mem[0xD062] = 0;
        mem[0xD063] = 1;
        mem[0xD08F] = 2;
        mem[PRESS_KEY_SYMBOL] = NO_KEY;
        mem
    }

    /// Триггер Nova уже сработал при прыжке: флаг миссии и маркер выдачи
    /// выставлены, но пассажиры ещё не сели — трюм остаётся торговым.
    fn triggered() -> Vec<u8> {
        let mut memory = mem();
        memory[0xD081] = 1;
        memory[0xD0B0] = EXT_ISSUED;
        memory[PILOT + CARGO_OFF] = 7;
        memory
    }

    #[test]
    fn nova_trigger_offers_mission_without_blocking_cargo() {
        let mut m = Missions::default();
        let memory = triggered();
        m.update(&memory);
        assert!(m.offer_available(), "после посадки нужно предложить миссию");
        assert!(!m.thanks_available());
        assert!(m.nova_active(), "кокпит должен остаться красным");
        assert_eq!(
            memory[PILOT + CARGO_OFF],
            7,
            "до согласия трюм должен оставаться свободным для торговли"
        );
    }

    #[test]
    fn boarding_keeps_mission_active_until_next_jump() {
        let mut m = Missions::default();
        let mut memory = triggered();
        m.update(&memory);
        m.board_refugees(&mut memory);
        m.update(&memory);
        assert!(!m.offer_available(), "посадка предложена повторно");
        assert!(
            !m.thanks_available(),
            "сдача не должна предлагаться без следующего прыжка"
        );
        assert!(m.nova_active(), "красный кокпит жив до сдачи");
        assert_eq!(memory[EXT_WEAPON_ADDR] & EXT_REFUGEES, EXT_REFUGEES);
        assert_eq!(memory[PILOT + CARGO_OFF], 0, "трюм не очищен при посадке");
    }

    #[test]
    fn delivered_refugees_are_offered_for_unload() {
        let mut m = Missions::default();
        let mut memory = triggered();
        m.update(&memory);
        m.board_refugees(&mut memory);
        memory[0xD081] = 0;
        m.update(&memory);
        assert!(m.thanks_available(), "доставленных пассажиров нужно сдать");
        assert!(!m.offer_available());
    }

    #[test]
    fn decline_removes_offer_but_keeps_issued_marker() {
        let mut m = Missions::default();
        let mut memory = triggered();
        m.update(&memory);
        m.decline_offer(&mut memory);
        m.update(&memory);
        assert!(!m.nova_active(), "после отказа кокпит не должен быть красным");
        assert!(!m.offer_available(), "миссия предложена после отказа");
        assert_eq!(memory[EXT_WEAPON_ADDR] & EXT_ISSUED, EXT_ISSUED);
        assert_eq!(memory[EXT_WEAPON_ADDR] & EXT_REFUGEES, 0);
    }

    #[test]
    fn delivery_clears_passengers_and_pays_gems() {
        let mut m = Missions::default();
        let mut memory = triggered();
        m.update(&memory);
        m.board_refugees(&mut memory);
        memory[0xD081] = 0;
        m.update(&memory);
        m.complete_delivery(&mut memory);
        m.update(&memory);
        assert_eq!(memory[EXT_WEAPON_ADDR] & EXT_REFUGEES, 0, "пассажиры остались");
        assert_eq!(memory[PILOT + GEM_STONES_OFF], 100, "камни не начислены");
        assert_eq!(memory[PILOT + MINERAL_LIFE_OFF], 0);
        assert!(!m.nova_active());
        assert!(!m.thanks_available());
    }

    #[test]
    fn marines_are_not_refugees() {
        let mut m = Missions::default();
        let mut memory = triggered();
        memory[0xD062] = 0x84;
        m.update(&memory);
        assert!(m.marines());
        assert!(m.offer_available(), "десант тоже предлагается на captain");
        m.board_refugees(&mut memory);
        memory[0xD081] = 0;
        m.update(&memory);
        assert!(
            !m.thanks_available(),
            "десант сдаётся не через диалог беженцев"
        );
    }

    #[test]
    fn completed_mission_is_not_offered_again() {
        let mut m = Missions::default();
        let mut memory = mem();
        memory[0xD0B0] = EXT_ISSUED;
        m.update(&memory);
        assert!(!m.offer_available(), "завершённая миссия предложена повторно");
        assert!(!m.thanks_available());
    }

    #[test]
    fn z80_offer_is_recognized_by_caller() {
        let mut m = Missions::default();
        let mut memory = triggered();
        memory[0x4116] = 0xD9;
        memory[0x4117] = 0xE6;
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_MISSION3_OFFER);
        assert_eq!(
            m.take_message(),
            Some(MissionMessage::RefugeeOffer { marines: false })
        );
    }

    #[test]
    fn z80_offer_is_recognized_by_real_caller() {
        let mut m = Missions::default();
        let mut memory = triggered();
        // Реальный прогон original: `sub_E776` ждёт ответа с возвратом E780.
        memory[0x4116] = 0x80;
        memory[0x4117] = 0xE7;
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_MISSION3_OFFER);
        assert_eq!(
            m.take_message(),
            Some(MissionMessage::RefugeeOffer { marines: false })
        );
    }

    #[test]
    fn z80_thanks_is_not_mistaken_for_offer() {
        let mut m = Missions::default();
        let mut memory = mem();
        memory[Z80_MESSAGE_ATTR] = ATTR_THANKS;
        memory[0xD0B0] = EXT_REFUGEES | EXT_ISSUED;
        memory[0x4116] = 0x1A;
        memory[0x4117] = 0xD1;
        m.observe_z80(0xE1FD, 0x4116, &memory, 0x0F);
        assert_eq!(m.take_message(), Some(MissionMessage::RefugeeThanks));
    }

    #[test]
    fn z80_recognizes_mission3_offer() {
        let mut m = Missions::default();
        let mut memory = mem();
        memory[0xD0AF] = 1;
        memory[0xD0B0] = 0x04;
        memory[Z80_MESSAGE_ATTR] = ATTR_OFFER3;
        memory[0x4116] = 0x2F;
        memory[0x4117] = 0xD1;
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_MISSION3_OFFER);
        assert_eq!(m.take_message(), Some(MissionMessage::Mission3Offer));
    }

    #[test]
    fn z80_recognizes_mission3_briefing() {
        let mut m = Missions::default();
        let mut memory = mem();
        memory[0xD0AF] = 3;
        memory[0xD0B0] = EXT_MISSION3_JAMMER;
        memory[Z80_MESSAGE_ATTR] = ATTR_BRIEF3;
        memory[0x4116] = 0x1A;
        memory[0x4117] = 0xD1;
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_MISSION3_BRIEF);
        assert_eq!(m.take_message(), Some(MissionMessage::Mission3Briefing));
    }

    #[test]
    fn z80_recognizes_mission3_completion_by_token() {
        let mut m = Missions::default();
        let mut memory = mem();
        memory[0xD0B0] = EXT_MISSION3_DONE;
        memory[Z80_MESSAGE_ATTR] = ATTR_THANKS;
        memory[0x4116] = 0x1A;
        memory[0x4117] = 0xD1;
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_MISSION3_DONE);
        assert_eq!(m.take_message(), Some(MissionMessage::Mission3Complete));
    }

    #[test]
    fn mission3_completion_is_not_mistaken_for_refugee_thanks() {
        let mut m = Missions::default();
        let mut memory = mem();
        memory[0xD0B0] = EXT_REFUGEES | EXT_ISSUED | EXT_MISSION3_DONE;
        memory[Z80_MESSAGE_ATTR] = ATTR_THANKS;
        memory[0x4116] = 0x1A;
        memory[0x4117] = 0xD1;
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_MISSION3_DONE);
        assert_eq!(m.take_message(), Some(MissionMessage::Mission3Complete));
    }

    #[test]
    fn nova_latch_holds_color_until_released() {
        let mut m = Missions::default();
        let mut memory = mem();
        memory[0xD081] = 1;
        m.update(&memory);
        assert!(m.nova_active());
        m.hold_nova();
        memory[0xD081] = 0;
        m.update(&memory);
        assert!(m.nova_active(), "защёлка не удержала красный цвет");
        m.release_nova();
        assert!(!m.nova_active());
    }
}
