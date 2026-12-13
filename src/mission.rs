//! Компонент миссий Кладова.
//!
//! Единое место, где по состоянию original определяется:
//! - активна ли первая миссия Nova (красный кокпит);
//! - какое действие доступно на рынке: взять миссию покупкой или сдать её
//!   продажей;
//! - какое сообщение original уже показывает в своём цикле ожидания клавиши.
//!
//! Нативный слой не разбирает адреса и биты сам: он спрашивает компонент и
//! показывает полученное [`MissionMessage`]. Сами проверки и записи флагов
//! остаются в original: рынок лишь передаёт ему клавишу `2`/`3`.

use crate::state::MissionInfo;

/// `PilotExtWeapon`: бит 5 — пассажиры в трюме, бит 0 — миссия уже выдавалась.
const EXT_REFUGEES: u8 = 0x20;
const EXT_ISSUED: u8 = 0x01;
/// `PilotExtWeapon`: бит 7 — выдан ECM Jammer 3-й миссии, бит 3 — миссия сдана.
const EXT_MISSION3_JAMMER: u8 = 0x80;
const EXT_MISSION3_DONE: u8 = 0x08;
/// Атрибут заливки `sub_D162`: `0x0F` — белый по синему, `0x17` — белый по
/// красному, `0x1F` — белый по фиолетовому (вопрос 3-й миссии).
const Z80_MESSAGE_ATTR: usize = 0x5820;
const ATTR_OFFER3: u8 = 0x1F;
const ATTR_BRIEF3: u8 = 0x17;
const ATTR_THANKS: u8 = 0x0F;
/// Захват корабля при посадке (`loc_D0F6`): framed-сообщение `0x0B` и
/// красная заливка `0x17`.
const ATTR_CAPTURE: u8 = 0x17;
/// `GoMissionWar`: возврат из `sub_E1F7` в самом вопросе об участии в войне.
const WAR_OFFER_CALLER: u16 = 0xD743;
/// Атрибут заливки вопроса войны (`DE=0xAC1F`): белые чернила по фиолетовому.
const ATTR_WAR_OFFER: u8 = 0x1F;
/// Атрибут заливки остальных сообщений войны (`E=0x17`): белые по красному.
const ATTR_WAR_MESSAGE: u8 = 0x17;
/// Номера сообщений `GoMissionWar`. Вопрос печатается самим `sub_D162`,
/// остальные идут через `loc_D145 -> sub_D148 -> sub_D162`.
const MSG_WAR_OFFER: u8 = 0xAC;
/// Подтверждение участия (`D=0xAD`) сразу после `Y`.
const MSG_WAR_ACCEPT: u8 = 0xAD;
/// Повышения по рангу: `D = 0xB4 + ранг`, ранги 1..3 дают `0xB5..0xB7`.
const MSG_WAR_RANK_FIRST: u8 = 0xB5;
const MSG_WAR_RANK_LAST: u8 = 0xB7;
/// Ранг 4 (`0xB8`) печатает текст демобилизации: так устроен original. Тот же
/// токен используется, когда война действительно закончилась.
const MSG_WAR_DEMOB: u8 = 0xB8;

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
/// Возврат из `sub_E1F7`, вызванного из `sub_5FA1` (предложение Cobra Mk IV).
/// Сообщение печатается через `PrintMessage2`/`PrintSymbol_SP`, поэтому
/// `last_message_token` здесь не выставляется и различать вызов по нему нельзя.
const COBRA_OFFER_CALLER: u16 = 0x5FC6;
/// Условия `sub_5FA1`: старший байт денег ненулевой, локальная характеристика
/// планеты равна `0x0C`, Cobra Mk IV ещё не куплена.
const Z80_PILOT_CASH_HI: usize = 0xD067;
const Z80_COBRA_OFFER_ZONE: usize = 0x6095;
const COBRA_OFFER_ZONE: u8 = 0x0C;
const Z80_COBRA_MK4: usize = 0xD08E;
/// Номера сообщений `sub_D162`: вопрос, брифинг и финал 3-й миссии. Последний
/// делит атрибут и адрес возврата с благодарностью первой (`0x0F`).
const MSG_MISSION3_OFFER: u8 = 0x58;
const MSG_MISSION3_BRIEF: u8 = 0x59;
const MSG_MISSION3_DONE: u8 = 0x0A;
/// `sub_D148` с `de = 0x0F0F`: синяя благодарность за первую миссию.
/// `Cmd_3_SellProducrs` к этому моменту уже сняла бит 5, поэтому сообщение
/// нельзя распознавать по флагу трюма.
const MSG_MISSION1_THANKS: u8 = 0x0F;
/// `loc_D0F6`: номер framed-сообщения о захвате корабля при посадке.
/// Пишется через `sub_D162` c `D = 0x0B`, поэтому `last_message_token`
/// отличает захват от остальных сообщений `sub_D148` с тем же адресом
/// возврата `0xD11A`.
const MSG_CAPTURE: u8 = 0x0B;
/// `PilotNumGalaxy` (`0xD065`): номер текущей галактики с нуля. Сообщение
/// захвата печатает его через управляющий код `0x01`, а `sub_D84B` выводит
/// `PilotNumGalaxy + 1`. Нативный текст повторяет это число.
const Z80_PILOT_NUM_GALAXY: usize = 0xD065;

/// Выполнены ли проверки `sub_5FA1` перед печатью предложения Cobra Mk IV.
fn cobra_offer_ready(mem: &[u8]) -> bool {
    mem.get(Z80_PILOT_CASH_HI).copied().unwrap_or(0) != 0
        && mem.get(Z80_COBRA_OFFER_ZONE).copied() == Some(COBRA_OFFER_ZONE)
        && mem.get(Z80_COBRA_MK4).copied() == Some(0)
}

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
    /// Original предлагает купить Cobra Mk IV после посадки на станцию.
    CobraMk4Offer,
    /// Original сообщил о захвате корабля при посадке: игра окончена.
    /// `galaxy` — номер галактики так, как его печатает код `0x01` (с единицы).
    ShipCaptured { thargoid: bool, galaxy: u8 },
    /// Original предлагает участвовать в войне с таргонами (`Y/N`).
    WarOffer,
    /// Сообщение войны: подтверждение участия, повышение в звании или
    /// демобилизация. `token` — номер сообщения `PrintMessage2`, по нему
    /// нативный экран выбирает точный текст original.
    WarMessage { token: u8 },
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
    /// Три диалога 3-й миссии original повторяет в цикле ожидания, пока не
    /// получит клавишу: показываем каждый только один раз.
    mission3_offer_announced: bool,
    mission3_brief_announced: bool,
    mission3_complete_announced: bool,
    /// Предложение Cobra Mk IV original повторяет в цикле ожидания. Защёлка
    /// снимается, когда Z80 уходит из цикла: отказ не меняет флаги, поэтому
    /// при следующей посадке предложение должно появиться снова.
    cobra_offer_announced: bool,
    /// Захват корабля показывается один раз. После выхода из цикла ожидания
    /// защёлка снимается: следующая игра должна снова окончиться захватом.
    capture_announced: bool,
    /// Военные сообщения original повторяет в цикле ожидания. Защёлка не даёт
    /// показать текущее сообщение повторно; нативный сеанс снимает её сам перед
    /// поиском следующего (`reset_war`), потому что `0xAD` печатается в том же
    /// цикле ожидания.
    war_announced: bool,
}

impl Missions {
    /// Обновить снимок. Вызывается вместе с обновлением [`GameState`](crate::state::GameState).
    pub fn update(&mut self, mem: &[u8]) {
        self.info = MissionInfo::from_memory(mem);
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
        if !cobra_offer_ready(mem) {
            self.cobra_offer_announced = false;
        }
    }

    /// Первая миссия активна: красный кокпит и фильтр вида.
    ///
    /// Учитывает защёлку на время гиперперехода, когда живые флаги original
    /// уже сброшены, а анимация ещё идёт.
    pub fn nova_active(&self) -> bool {
        self.nova_latch || self.info.mission1_active()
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

    /// Бит 5 `PilotExtWeapon`: пассажиры или десант ещё в трюме.
    ///
    /// `sub_7FA1` снимает этот бит сразу при успешной сдаче, поэтому его
    /// сброс служит признаком, что original принял `3`, даже если сообщение
    /// благодарности ещё не напечатано.
    pub fn refugees_aboard(&self) -> bool {
        self.info.ext_weapon & EXT_REFUGEES != 0
    }

    /// Наблюдать за original, когда он сам ждёт клавишу в цикле `sub_E1F7`.
    ///
    /// `sub_D162` и вопрос `Y/N` используют один цикл `sub_E1F7`, поэтому PC
    /// одного недостаточно: различаем вызов по адресу возврата на стеке Z80 и
    /// по атрибуту заливки сообщения.
    pub fn observe_z80(&mut self, pc: u16, sp: u16, mem: &[u8], message_token: u8) {
        if !(WAIT_PC_START..=WAIT_PC_END).contains(&pc) {
            // Отказ от Cobra Mk IV не меняет ни одного флага original, поэтому
            // защёлку снимаем по выходу Z80 из цикла ожидания. Захват корабля
            // тоже должен сработать в следующей игре. Военную защёлку снимаем
            // здесь же на случай, если сеанс её не успел освободить.
            self.cobra_offer_announced = false;
            self.capture_announced = false;
            self.war_announced = false;
            return;
        }
        if mem.get(PRESS_KEY_SYMBOL).copied() != Some(NO_KEY) {
            return;
        }
        let Some(bytes) = mem.get(sp as usize..sp as usize + 2) else {
            return;
        };
        let caller = u16::from_le_bytes([bytes[0], bytes[1]]);
        self.update(mem);
        let attr = mem.get(Z80_MESSAGE_ATTR).copied().unwrap_or(0);
        match caller {
            COBRA_OFFER_CALLER
                if cobra_offer_ready(mem) && !self.cobra_offer_announced =>
            {
                self.cobra_offer_announced = true;
                self.pending = Some(MissionMessage::CobraMk4Offer);
            }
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
            // Вопрос об участии в войне печатается до цикла ожидания и ждёт
            // `Y/N` прямо в `GoMissionWar`.
            WAR_OFFER_CALLER
                if message_token == MSG_WAR_OFFER
                    && attr == ATTR_WAR_OFFER
                    && !self.war_announced =>
            {
                self.war_announced = true;
                self.pending = Some(MissionMessage::WarOffer);
            }
            // Остальные военные сообщения идут через `loc_D145` с тем же
            // адресом возврата и атрибутом, что и захват; различаем по токену.
            THANKS_CALLER
                if (message_token == MSG_WAR_ACCEPT
                    || (MSG_WAR_RANK_FIRST..=MSG_WAR_RANK_LAST).contains(&message_token)
                    || message_token == MSG_WAR_DEMOB)
                    && attr == ATTR_WAR_MESSAGE
                    && !self.war_announced =>
            {
                self.war_announced = true;
                self.pending = Some(MissionMessage::WarMessage {
                    token: message_token,
                });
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
            // Захват корабля при посадке: `loc_D0F6` печатает framed-сообщение
            // `0x0B` и ждёт клавишу в том же `loc_D114`, что и благодарности.
            THANKS_CALLER
                if message_token == MSG_CAPTURE
                    && attr == ATTR_CAPTURE
                    && !self.capture_announced =>
            {
                self.capture_announced = true;
                let galaxy = mem
                    .get(Z80_PILOT_NUM_GALAXY)
                    .copied()
                    .unwrap_or(0)
                    .wrapping_add(1);
                self.pending = Some(MissionMessage::ShipCaptured {
                    // `sub_841A` отдаёт `0xD4` при `PilotMission3 == 4`, а
                    // `GoMission3` с нереальным значением `6` уходит на тот же
                    // `loc_7295` с готовым `A = 0xD4`.
                    thargoid: matches!(self.info.mission3, 4 | 6),
                    galaxy,
                });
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
                if message_token == MSG_MISSION1_THANKS
                    && attr == ATTR_THANKS
                    && self.info.ext_weapon & EXT_ISSUED != 0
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

    /// Предложение Cobra Mk IV, если original ждёт ответа именно в нём.
    pub fn cobra_offer_message(&self) -> Option<MissionMessage> {
        match self.pending {
            Some(m @ MissionMessage::CobraMk4Offer) => Some(m),
            _ => None,
        }
    }

    /// Сообщение о захвате корабля, если original ждёт клавишу именно в нём.
    pub fn capture_message(&self) -> Option<MissionMessage> {
        match self.pending {
            Some(m @ MissionMessage::ShipCaptured { .. }) => Some(m),
            _ => None,
        }
    }

    /// Военное сообщение, если original ждёт клавишу именно в нём.
    pub fn war_message(&self) -> Option<MissionMessage> {
        match self.pending {
            Some(m @ (MissionMessage::WarOffer | MissionMessage::WarMessage { .. })) => Some(m),
            _ => None,
        }
    }

    /// Снять военную защёлку, не дожидаясь выхода Z80 из цикла ожидания.
    ///
    /// Нативный сеанс сам отдаёт ответ и сразу смотрит следующее сообщение;
    /// между вопросом `0xAC` и подтверждением `0xAD` original печатает новое
    /// сообщение в том же кадре, поэтому наблюдение может не увидеть PC вне
    /// цикла ожидания.
    pub fn reset_war(&mut self) {
        self.war_announced = false;
    }

    /// Сообщение уже показано и обработано нативным экраном.
    pub fn acknowledge(&mut self, message: MissionMessage) {
        match message {
            MissionMessage::RefugeeOffer { .. } => self.offer_announced = true,
            MissionMessage::RefugeeThanks => self.thanks_announced = true,
            MissionMessage::Mission3Offer => self.mission3_offer_announced = true,
            MissionMessage::Mission3Briefing => self.mission3_brief_announced = true,
            MissionMessage::Mission3Complete => self.mission3_complete_announced = true,
            MissionMessage::CobraMk4Offer => self.cobra_offer_announced = true,
            MissionMessage::ShipCaptured { .. } => self.capture_announced = true,
            MissionMessage::WarOffer | MissionMessage::WarMessage { .. } => {
                self.war_announced = true
            }
        }
        if self.pending == Some(message) {
            self.pending = None;
        }
    }

    /// Пассажиры доставлены: в трюме ещё сидят беженцы, а `PilotMission1`
    /// original уже снял в начале прыжка.
    ///
    /// `sub_7FA1` проверяет ещё `PilotTargonWar >= 2`, но при меньшем значении
    /// выходит по `ret c` с `Z = 0`, а `Cmd_3_SellProducrs` смотрит именно `Z`.
    /// Поэтому original разрешает сдачу и без войны; нативный слой повторяет
    /// фактическое поведение вызывающего кода, а не строгую проверку `sub_7FA1`.
    pub fn thanks_available(&self) -> bool {
        if self.info.ext_weapon & (EXT_REFUGEES | EXT_ISSUED) != EXT_REFUGEES | EXT_ISSUED
            || self.marines()
        {
            return false;
        }
        self.info.mission1 == 0
    }

    /// Триггер Nova уже сработал при гиперпрыжке, но пассажиры ещё не взяты.
    ///
    /// Original ставит `PilotMission1` и маркер выдачи молча: сообщение
    /// показывается на рынке после приземления. Трюм остаётся свободным,
    /// поэтому игрок спокойно продаёт товар перед посадкой беженцев — как в
    /// оригинале.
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
        memory[0xD06B] = 7;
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
            memory[0xD06B],
            7,
            "до согласия трюм должен оставаться свободным для торговли"
        );
    }

    #[test]
    fn marines_are_not_refugees() {
        let mut m = Missions::default();
        let mut memory = triggered();
        memory[0xD062] = 0x84;
        m.update(&memory);
        assert!(m.marines());
        assert!(m.offer_available(), "десант тоже предлагается на рынке");
        memory[0xD081] = 0;
        memory[0xD0B0] = EXT_REFUGEES | EXT_ISSUED;
        m.update(&memory);
        assert!(
            !m.thanks_available(),
            "десант сдаётся не через диалог беженцев"
        );
    }

    /// `Cmd_3_SellProducrs` смотрит `Z`, а `sub_7FA1` при войне меньше 2
    /// выходит по `ret c` с `Z = 0`: original считает сдачу успешной.
    #[test]
    fn refugees_unload_without_targon_war() {
        for war in [0u8, 1] {
            let mut m = Missions::default();
            let mut memory = mem();
            memory[0xD08F] = war;
            memory[0xD0B0] = EXT_REFUGEES | EXT_ISSUED;
            m.update(&memory);
            assert!(
                m.thanks_available(),
                "сдача заблокирована при PilotTargonWar = {war}"
            );
        }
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

    fn cobra_offer_mem() -> Vec<u8> {
        let mut memory = mem();
        memory[Z80_PILOT_CASH_HI] = 1;
        memory[Z80_COBRA_OFFER_ZONE] = COBRA_OFFER_ZONE;
        memory[Z80_COBRA_MK4] = 0;
        memory[0x4116] = 0xC6;
        memory[0x4117] = 0x5F;
        memory
    }

    #[test]
    fn z80_recognizes_cobra_offer_by_caller() {
        let mut m = Missions::default();
        let memory = cobra_offer_mem();
        // У предложения нет сообщения `sub_D162`: токен остаётся нулевым.
        m.observe_z80(0xE1FD, 0x4116, &memory, 0);
        assert_eq!(m.take_message(), Some(MissionMessage::CobraMk4Offer));
    }

    #[test]
    fn cobra_offer_requires_original_conditions() {
        for (cash, zone, marker) in [(0, COBRA_OFFER_ZONE, 0), (1, 0, 0), (1, COBRA_OFFER_ZONE, 1)] {
            let mut m = Missions::default();
            let mut memory = cobra_offer_mem();
            memory[Z80_PILOT_CASH_HI] = cash;
            memory[Z80_COBRA_OFFER_ZONE] = zone;
            memory[Z80_COBRA_MK4] = marker;
            m.observe_z80(0xE1FD, 0x4116, &memory, 0);
            assert_eq!(m.take_message(), None, "лишнее предложение Cobra Mk IV");
        }
    }

    #[test]
    fn cobra_offer_repeats_after_leaving_the_wait_loop() {
        let mut m = Missions::default();
        let memory = cobra_offer_mem();
        m.observe_z80(0xE1FD, 0x4116, &memory, 0);
        let message = m.take_message().expect("нет предложения Cobra Mk IV");
        m.acknowledge(message);
        m.observe_z80(0xE1FD, 0x4116, &memory, 0);
        assert_eq!(
            m.take_message(),
            None,
            "пока Z80 ждёт клавишу, предложение не должно повторяться"
        );
        m.observe_z80(0x0000, 0x4116, &memory, 0);
        m.observe_z80(0xE1FD, 0x4116, &memory, 0);
        assert_eq!(
            m.take_message(),
            Some(MissionMessage::CobraMk4Offer),
            "после отказа при следующей посадке предложение должно повториться"
        );
    }

    fn capture_mem(thargoid: bool) -> Vec<u8> {
        let mut memory = mem();
        memory[Z80_MESSAGE_ATTR] = ATTR_CAPTURE;
        memory[0xD0AF] = if thargoid { 4 } else { 0 };
        memory[0x4116] = 0x1A;
        memory[0x4117] = 0xD1;
        memory
    }

    #[test]
    fn z80_recognizes_pirate_capture() {
        let mut m = Missions::default();
        let memory = capture_mem(false);
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_CAPTURE);
        assert_eq!(
            m.take_message(),
            Some(MissionMessage::ShipCaptured {
                thargoid: false,
                galaxy: 1,
            })
        );
    }

    #[test]
    fn z80_recognizes_thargoid_capture() {
        let mut m = Missions::default();
        let memory = capture_mem(true);
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_CAPTURE);
        assert_eq!(
            m.take_message(),
            Some(MissionMessage::ShipCaptured {
                thargoid: true,
                galaxy: 1,
            })
        );
    }

    #[test]
    fn z80_recognizes_unrealistic_thargoid_capture() {
        let mut m = Missions::default();
        let mut memory = capture_mem(false);
        memory[0xD0AF] = 6;
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_CAPTURE);
        assert_eq!(
            m.take_message(),
            Some(MissionMessage::ShipCaptured {
                thargoid: true,
                galaxy: 1,
            })
        );
    }

    #[test]
    fn capture_reports_the_same_galaxy_number_as_the_original() {
        let mut m = Missions::default();
        let mut memory = capture_mem(false);
        memory[Z80_PILOT_NUM_GALAXY] = 7;
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_CAPTURE);
        assert_eq!(
            m.take_message(),
            Some(MissionMessage::ShipCaptured {
                thargoid: false,
                galaxy: 8,
            })
        );
    }

    #[test]
    fn mission3_briefing_is_not_mistaken_for_capture() {
        let mut m = Missions::default();
        let memory = capture_mem(false);
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_MISSION3_BRIEF);
        assert_eq!(m.take_message(), None, "брифинг принят за захват");
    }

    #[test]
    fn capture_repeats_after_leaving_the_wait_loop() {
        let mut m = Missions::default();
        let memory = capture_mem(false);
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_CAPTURE);
        let message = m.take_message().expect("нет сообщения о захвате");
        m.acknowledge(message);
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_CAPTURE);
        assert_eq!(
            m.take_message(),
            None,
            "пока Z80 ждёт клавишу, захват не должен повторяться"
        );
        m.observe_z80(0x0000, 0x4116, &memory, 0);
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_CAPTURE);
        assert_eq!(
            m.take_message(),
            Some(MissionMessage::ShipCaptured {
                thargoid: false,
                galaxy: 1,
            }),
            "в следующей игре захват должен снова окончить игру"
        );
    }

    fn war_offer_mem() -> Vec<u8> {
        let mut memory = mem();
        memory[Z80_MESSAGE_ATTR] = ATTR_WAR_OFFER;
        memory[0x4116] = 0x43;
        memory[0x4117] = 0xD7;
        memory
    }

    #[test]
    fn z80_recognizes_war_offer() {
        let mut m = Missions::default();
        let memory = war_offer_mem();
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_WAR_OFFER);
        assert_eq!(m.take_message(), Some(MissionMessage::WarOffer));
    }

    fn war_message_mem() -> Vec<u8> {
        let mut memory = mem();
        memory[Z80_MESSAGE_ATTR] = ATTR_WAR_MESSAGE;
        memory[0x4116] = 0x1A;
        memory[0x4117] = 0xD1;
        memory
    }

    #[test]
    fn z80_recognizes_war_promotions() {
        for token in [MSG_WAR_ACCEPT, MSG_WAR_RANK_FIRST, MSG_WAR_RANK_LAST] {
            let mut m = Missions::default();
            let memory = war_message_mem();
            m.observe_z80(0xE1FD, 0x4116, &memory, token);
            assert_eq!(
                m.take_message(),
                Some(MissionMessage::WarMessage { token }),
                "не распознано сообщение войны {token:#04X}"
            );
        }
    }

    #[test]
    fn z80_recognizes_war_demobilization() {
        let mut m = Missions::default();
        let memory = war_message_mem();
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_WAR_DEMOB);
        assert_eq!(
            m.take_message(),
            Some(MissionMessage::WarMessage {
                token: MSG_WAR_DEMOB
            })
        );
    }

    #[test]
    fn war_message_is_not_mistaken_for_capture() {
        let mut m = Missions::default();
        let memory = war_message_mem();
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_WAR_ACCEPT);
        assert_eq!(
            m.take_message(),
            Some(MissionMessage::WarMessage {
                token: MSG_WAR_ACCEPT
            }),
            "сообщение войны принято за захват"
        );
    }

    #[test]
    fn war_offer_repeats_after_leaving_the_wait_loop() {
        let mut m = Missions::default();
        let memory = war_offer_mem();
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_WAR_OFFER);
        let message = m.take_message().expect("нет предложения войны");
        m.acknowledge(message);
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_WAR_OFFER);
        assert_eq!(
            m.take_message(),
            None,
            "пока Z80 ждёт клавишу, вопрос не должен повторяться"
        );
        m.observe_z80(0x0000, 0x4116, &memory, 0);
        m.observe_z80(0xE1FD, 0x4116, &memory, MSG_WAR_OFFER);
        assert_eq!(
            m.take_message(),
            Some(MissionMessage::WarOffer),
            "после выхода из цикла вопрос должен снова стать видимым"
        );
    }
}
