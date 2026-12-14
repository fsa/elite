//! Открытие и закрытие нативных экранов (полёт, карта, закупка).

use winit::keyboard::KeyCode;

use super::{
    App, CapturePrompt, CaptureSession, CaptureStep, CobraOfferPrompt, CobraOfferSession,
    CobraOfferStep, HandoffScreen, MarketMission, MarketMissionStep, Mission3Prompt,
    Mission3Session, Mission3Step, MissionCompletePrompt, MissionPrompt, StationNativePending,
    WarPrompt, WarSession, WarStep,
};
use crate::equip;
use crate::flight;
use crate::galaxy;
use crate::hdmap;
use crate::keys::matrix_pos;
use crate::market;
use crate::mission;
use crate::native;
use crate::status;
use crate::world;

/// PC команды `ld a,(PressKeyPrnSymbol)` в цикле `sub_E1F7`.
const MISSION_PROMPT_READ_PC: u16 = 0xE1FD;
/// Сколько кадров ждать следующий диалог после согласия на 3-ю миссию.
const MISSION3_BRIEF_WAIT_FRAMES: u16 = 300;
/// Сколько кадров ждать подтверждение `0xAD` после `Y` в вопросе войны.
/// Original печатает его сразу, поэтому хватает нескольких кадров.
const WAR_NEXT_WAIT_FRAMES: u16 = 8;
/// Сколько кадров ждать, пока original покажет вопрос миссии, выйдет в
/// инвентарь или откроет обычное меню.
const MISSION_WAIT_FRAMES: u16 = 240;
/// Сколько кадров ждать, пока original после подтверждения захвата дойдёт до
/// интро. Между циклом ожидания и `loc_739E` original держит `Pause_24Int`
/// (около 36 кадров) и очищает экран.
const CAPTURE_HANDOFF_WAIT_FRAMES: u16 = 300;
/// Сколько кадров ждать вторую строку благодарности после того, как original
/// уже принял сдачу. Окно показывается сразу по сбросу бита 5, а строка
/// добавляется позже, когда `sub_D148` дойдёт до цикла `sub_E1F7`.
const MISSION_THANKS_WAIT_FRAMES: u16 = MISSION_WAIT_FRAMES * 4;
/// Сколько раз нативный рынок повторяет `3`, пока original не готов принять
/// сдачу. После загрузки станция ещё инициализируется, и первый импульс
/// клавиши может потеряться. Импульс повторяется раз в
/// `MISSION_PRESS_RETRY_FRAMES`, поэтому готовность original замечается почти
/// сразу; произведение констант сохраняет прежний общий запас ожидания
/// (`MISSION_WAIT_FRAMES * 4`).
const MISSION_PRESS_ATTEMPTS: u8 = 120;
/// Через сколько кадров после неудачного импульса повторить `3`.
const MISSION_PRESS_RETRY_FRAMES: u16 = 8;
/// Перехват чтения `PressKeyPrnSymbol` в цикле `sub_E1F7`.
///
/// Обычный опрос матрицы успевает перезаписать символ до того, как Z80
/// прочитает его, поэтому во время миссионного сеанса original читает ответ
/// из нативного состояния. `hook_yield` нужен, потому что это не `CALL`:
/// возврат из `sub_E1F7` к своей команде делаем сами.
fn mission_prompt_key(cpu: &mut crate::z80::Z80, m: &mut crate::machine::Spectrum) -> u64 {
    cpu.a = m.mission_answer;
    cpu.pc = MISSION_PROMPT_READ_PC + 3;
    m.hook_yield = true;
    4
}

impl App<'_> {
    /// Закрыть все нативные экраны и отложенные переходы. Используется при
    /// передаче управления эмулятору и при входе в нативный режим станции.
    pub(super) fn close_all_native(&mut self) {
        self.close_hdmap();
        self.shop.close();
        self.close_inventory();
        self.close_status();
        self.close_sysinfo();
        self.close_market();
        self.flight.close();
        self.docked.close();
        self.pending_status = false;
        self.pending_sysinfo = false;
        self.pending_market = false;
        self.pending_shop = false;
        self.pending_flight = None;
        self.pending_launch = false;
        self.pending_key = None;
        self.market_mission = None;
        self.mission_prompt = None;
        self.mission_complete_prompt = None;
        self.mission3_session = None;
        self.mission3_prompt = None;
        self.cobra_offer_session = None;
        self.cobra_offer_prompt = None;
        self.capture_session = None;
        self.capture_prompt = None;
        self.war_session = None;
        self.war_prompt = None;
        self.machine.mission_answer = 0xFF;
        self.machine.remove_hook(MISSION_PROMPT_READ_PC);
    }

    /// Запросить нативный режим станции, сначала отдав эмулятору `L`.
    ///
    /// До заморозки Z80 должен обработать клавишу: оригинал выходит из режима
    /// покупки/продажи и уходит на экран капитана. Состояние покупки заранее не
    /// проверяем — `L` посылается при любом переходе в нативную станцию.
    fn request_native_station(&mut self, reason: StationNativePending) {
        self.pending_station_native = Some(reason);
        self.pending_key = matrix_pos(KeyCode::KeyL);
    }

    /// Сбросить отложенный переход, если он больше не актуален.
    pub(super) fn cancel_pending_station(&mut self) {
        if self.pending_station_native.take().is_some() {
            self.pending_key = None;
        }
    }

    /// Запомнить, что открытый нативный экран на станции забирает управление у
    /// эмулятора. В полёте этот вызов ничего не меняет.
    fn native_screen_opened(&mut self) {
        if self.machine.intro_seen
            || self.flight.active
            || !flight::z80_is_docked(&self.machine.mem)
            || self.station_native
        {
            return;
        }
        // Несколько экранов подряд могут открыться до того, как эмулятор
        // обработает `L`. Открытый экран должен пережить вход в нативный режим,
        // поэтому обычный вход повышаем до входа через экран. Клавишу тоже
        // восстанавливаем: открытие экрана могло сбросить `pending_key`.
        if let Some(reason) = self.pending_station_native {
            if reason == StationNativePending::Docked {
                self.pending_station_native = Some(StationNativePending::Screen);
            }
            if self.pending_key.is_none() {
                self.pending_key = matrix_pos(KeyCode::KeyL);
            }
            return;
        }
        self.request_native_station(StationNativePending::Screen);
    }

    /// Войти в нативный режим станции: нативные экраны показываются поверх,
    /// но Z80 продолжает работать до естественного перехода на станционный
    /// экран. Клавиши игры в Z80 не передаются, кроме отложенных (например F1).
    pub(super) fn enter_native_station(&mut self) {
        if self.machine.intro_seen
            || !flight::z80_is_docked(&self.machine.mem)
            || flight::z80_in_transition(&self.machine.mem)
        {
            return;
        }
        self.close_all_native();
        self.station_native = true;
        self.station_emulator = false;
        self.flight_emulator = false;
        self.menu = false;
        if !self.status.active {
            self.status.open(&self.machine.mem, status::KLADOV_STATUS);
        }
    }

    /// Завершить отложенный вход после кадра, в котором `L` ушёл в Z80.
    /// Открытый нативный экран при этом сохраняется.
    pub(super) fn finish_pending_station_native(&mut self) {
        let Some(reason) = self.pending_station_native.take() else {
            return;
        };
        self.pending_key = None;
        if self.machine.intro_seen
            || !flight::z80_is_docked(&self.machine.mem)
            || flight::z80_in_transition(&self.machine.mem)
        {
            return;
        }
        match reason {
            StationNativePending::Docked => self.enter_native_station(),
            StationNativePending::Screen => {
                self.station_native = true;
                self.station_emulator = false;
            }
        }
    }

    /// Включить нативный режим станции, если игра оказалась пристыкованной и
    /// управление ещё не передано эмулятору явно. Заморозка откладывается на
    /// один кадр: эмулятор должен получить `L`.
    pub(super) fn maybe_enter_native_station(&mut self) {
        // Пока идёт загрузка, Z80 должен беспрепятственно дойти до хука.
        // Заморозка станции вернётся после снятия заглушки.
        if self.loading {
            self.cancel_pending_station();
            return;
        }
        // Пока идёт нативный экран захвата, original после подтверждения ещё
        // проходит очистку экрана и паузу до `loc_739E`. Заморозка станции
        // здесь перехватила бы этот переход и не дала бы уйти в интро.
        if self.capture_session.is_some() {
            self.cancel_pending_station();
            return;
        }
        if !flight::z80_is_docked(&self.machine.mem) {
            self.station_native = false;
            self.station_emulator = false;
            self.cancel_pending_station();
            return;
        }
        // Пока original ждёт ответа в диалоге миссии или в предложении Cobra
        // Mk IV, заморозка станции вызвала бы `close_all_native()` и сняла бы
        // нативный экран до ответа. После диалога станция снова станет
        // нативной обычным порядком.
        if self.mission3_session.is_some()
            || self.cobra_offer_session.is_some()
            || self.war_session.is_some()
        {
            self.cancel_pending_station();
            return;
        }
        // `IndDanger` сбрасывается раньше, чем original уходит с вида из
        // кабины на экран станции (особенно после загрузки из полёта). Если
        // заморозить Z80 в этот момент, страница капитана не откроется.
        if flight::z80_in_cockpit(&self.machine.mem) {
            self.cancel_pending_station();
            return;
        }
        if self.machine.intro_seen || self.flight.active {
            self.cancel_pending_station();
            return;
        }
        if flight::z80_in_transition(&self.machine.mem) {
            self.cancel_pending_station();
            return;
        }
        if self.station_native {
            self.cancel_pending_station();
            return;
        }
        // Отложенный вход из эмулятора живёт ровно до конца кадра, в котором
        // Z80 получит `L`: `station_emulator` ещё включён, но отменять запрос
        // нельзя.
        if self.station_emulator || self.pending_station_native.is_some() {
            return;
        }
        self.request_native_station(StationNativePending::Docked);
    }

    /// Убрать заглушку загрузки, когда хук вывел игру из заставки.
    ///
    /// `load_requested` снимается самим хуком, но до входа в `GameMain`
    /// эмулятор ещё может показывать интро либо готовиться к станции из
    /// полёта. Поэтому ждём сброса `intro_seen` и `load_wait_game`; нативный
    /// режим станции включится после этого, уже без заглушки.
    pub(super) fn sync_loading_overlay(&mut self) {
        if !self.loading || self.machine.load_requested || self.machine.load_wait_game {
            return;
        }
        if !self.machine.intro_seen {
            self.loading = false;
        }
    }

    /// Снять наложения, которые удерживают Z80 или перехватывают ввод.
    fn clear_handoff_overlays(&mut self) {
        self.exit_pause();
        self.menu = false;
        self.save_screen = None;
        self.input_char = None;
        self.loading = false;
        self.save_editor_open = false;
        self.save_editor_editing = false;
        self.save_editor_input.clear();
        self.save_editor_name_editing = false;
        self.save_editor_name_input.clear();
        self.save_editor_hex_editing = false;
        self.save_editor_hex_input.clear();
    }

    /// Кнопка `` ` `` переключает нативный экран и экран эмулятора. Из
    /// эмулятора она возвращает в ранее выбранный нативный экран, а не
    /// всегда в страницу капитана. На заставке это переключатель нативного
    /// титра и родного интро; Z80 не перезапускается.
    pub(super) fn toggle_emulator_handoff(&mut self) {
        if self.emulator_screen_active() {
            self.restore_handoff_screen();
        } else {
            self.handoff_to_emulator();
        }
    }

    /// Показывается ли сейчас именно экран эмулятора, а не нативная
    /// надстройка. Нативные экраны (включая карту) управляют вводом сами,
    /// поэтому `` ` `` над ними уходит в эмулятор, а не возвращает экран назад.
    pub(super) fn emulator_screen_active(&self) -> bool {
        if self.machine.intro_seen {
            return self.splash_emulator;
        }
        if self.inventory.is_active()
            || self.shop.active
            || self.hdmap.active
            || self.status.active
            || self.sysinfo.active
            || self.market.native
            || self.flight.active
            || self.docked.is_active()
        {
            return false;
        }
        self.station_emulator || self.flight_emulator
    }

    /// Экран, который был выбран последним. Используется при передаче
    /// управления эмулятору, чтобы `` ` `` смог вернуть его без догадок.
    fn selected_native_screen(&self) -> HandoffScreen {
        if self.machine.intro_seen {
            return HandoffScreen::Intro;
        }
        if self.hdmap.active {
            return HandoffScreen::Map(self.hdmap.mode());
        }
        if self.shop.active {
            return HandoffScreen::Shop;
        }
        if self.inventory.is_active() {
            return HandoffScreen::Inventory;
        }
        // Сначала реально открытые страницы: `station_native` остаётся взведённым
        // под любой надстройкой на станции и не должен перебивать их выбор.
        if self.status.active {
            return HandoffScreen::Status;
        }
        if self.sysinfo.active {
            return HandoffScreen::SysInfo;
        }
        if self.market.native {
            return HandoffScreen::Market;
        }
        if self.flight.active {
            return HandoffScreen::Flight(self.flight.view_dir);
        }
        if self.station_native {
            return HandoffScreen::Status;
        }
        if flight::z80_is_docked(&self.machine.mem) {
            HandoffScreen::Status
        } else {
            HandoffScreen::Flight(flight::ViewDir::Forward)
        }
    }

    /// Вернуть нативный экран, выбранный до выхода в эмулятор. Масштаб карты,
    /// направление вида и открытая страница сохраняются. На станции экран
    /// сразу забирает управление у Z80, как при обычном открытии.
    pub(super) fn restore_handoff_screen(&mut self) {
        let screen = self.handoff_screen.take().unwrap_or_else(|| {
            if self.machine.intro_seen {
                HandoffScreen::Intro
            } else if flight::z80_is_docked(&self.machine.mem) {
                HandoffScreen::Status
            } else {
                HandoffScreen::Flight(flight::ViewDir::Forward)
            }
        });
        self.clear_handoff_overlays();
        self.close_all_native();
        self.cancel_pending_station();
        self.splash_emulator = false;
        self.station_emulator = false;
        self.flight_emulator = false;
        self.emulator_transition_lock = false;
        match screen {
            HandoffScreen::Intro => {}
            HandoffScreen::Status => {
                if !self.machine.intro_seen && flight::z80_is_docked(&self.machine.mem) {
                    self.enter_native_station();
                }
                self.open_status();
            }
            HandoffScreen::Flight(dir) => self.show_flight(dir),
            other => {
                if !self.machine.intro_seen && flight::z80_is_docked(&self.machine.mem) {
                    self.enter_native_station();
                }
                match other {
                    HandoffScreen::Map(mode) => self.open_hdmap_mode(mode),
                    HandoffScreen::Shop => self.open_shop(),
                    HandoffScreen::Inventory => self.open_inventory(),
                    HandoffScreen::SysInfo => self.open_sysinfo(),
                    HandoffScreen::Market => self.open_market(),
                    _ => unreachable!(),
                }
            }
        }
    }

    /// Нативный экран передаёт управление эмулятору: скрываем все нативные
    /// экраны и показываем кадр Z80 без дополнительных клавиш.
    pub(super) fn handoff_to_emulator(&mut self) {
        // Запоминаем экран до закрытия надстроек: по `` ` `` нужно вернуться
        // именно к нему, а не к стандартной странице капитана.
        self.handoff_screen = Some(self.selected_native_screen());
        // Пауза, меню и редактор тоже удерживают Z80: снимаем их до того, как
        // отдать управление, иначе эмулятор останется замороженным.
        self.clear_handoff_overlays();
        self.close_all_native();
        self.cancel_pending_station();
        self.station_native = false;
        // Если ` нажата посреди вылета/прыжка/стыковки, родной ролик не должен
        // открыться снова на следующем кадре. Флаги Z80 читаем до ветвления:
        // переход мог начаться ещё до смены `IndDanger` на станции.
        let in_transition = flight::z80_in_transition(&self.machine.mem);
        if self.machine.intro_seen {
            // Титр и родное интро — два вида одного состояния заставки.
            self.splash_emulator = true;
            self.station_emulator = false;
            self.flight_emulator = false;
        } else if flight::z80_is_docked(&self.machine.mem) {
            // На станции флаг показывает, что экран принадлежит эмулятору:
            // оригинальные клавиши в этом режиме идут в Z80.
            self.station_emulator = true;
            self.flight_emulator = false;
        } else {
            // В космосе достаточно `flight_emulator`: он подавляет автооткрытие
            // нативного кокпита и передаёт игре клавиши управления.
            self.station_emulator = false;
            self.flight_emulator = true;
        }
        if !self.machine.intro_seen {
            self.emulator_transition_lock = in_transition;
        }
        // `Backquote` отсутствует в матрице ZX, поэтому в игру не уходит ни
        // одна клавиша: эмулятор просто продолжает с того места, где был
        // остановлен.
    }

    /// Открыть нативную карту в галактическом масштабе (клавиша `F6` или `I`).
    #[cfg(test)]
    pub(super) fn open_hdmap(&mut self) {
        self.open_hdmap_mode(hdmap::MapMode::Galaxy);
    }

    /// Открыть нативную карту в заданном масштабе или переключить масштаб,
    /// если карта уже открыта. На станции игра переводится в режим
    /// `SHORT RANGE CHART`, чтобы родные сцены карты оставались в ожидаемом
    /// состоянии. В полёте эмулятор остаётся в режиме кабины и продолжает
    /// симуляцию, но кнопки управления кораблём под картой не передаются.
    pub(super) fn open_hdmap_mode(&mut self, mode: hdmap::MapMode) {
        if self.hdmap.active {
            self.hdmap.set_mode(mode);
            self.sync_hdmap_target();
            return;
        }
        // Пресет `Local` зависит от размера окна, поэтому сначала сообщаем
        // карте геометрию, и только потом читаем из неё масштаб.
        if let Some(w) = &self.window {
            let size = w.inner_size();
            let (gw, gh) = self.game_size(size.width, size.height);
            self.hdmap.resize(gw, gh);
        }
        self.hdmap
            .open_mode(&self.machine.mem, galaxy::KLADOV_GALAXY, mode);
        if flight::z80_is_docked(&self.machine.mem) || self.station_native || self.station_emulator {
            let prev = self.machine.mem[flight::Z80_WHAT_ON_SCREEN];
            self.hdmap_screen = Some(prev);
            self.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_LOCAL_MAP;
        } else {
            self.hdmap_screen = None;
        }
        self.sync_hdmap_target();
        self.shop.close();
        self.close_inventory();
        self.close_status();
        self.close_sysinfo();
        self.close_market();
        self.pending_status = false;
        self.pending_sysinfo = false;
        self.pending_market = false;
        self.menu = false;
        self.pending_key = None;
        self.pending_flight = None;
        self.pending_launch = false;
        self.native_screen_opened();
    }

    /// Закрыть нативную карту. Прежний экран восстанавливается только если
    /// игра всё ещё на `SHORT RANGE CHART`: если она сама успела сменить
    /// экран, его не затираем.
    pub(super) fn close_hdmap(&mut self) {
        if !self.hdmap.active {
            return;
        }
        self.hdmap.close();
        self.map_right_press = None;
        self.map_dragging = false;
        self.map_drag_last = None;
        if let Some(prev) = self.hdmap_screen.take() {
            if self.machine.mem[flight::Z80_WHAT_ON_SCREEN] == flight::Z80_SCREEN_LOCAL_MAP {
                self.machine.mem[flight::Z80_WHAT_ON_SCREEN] = prev;
            }
        }
    }

    /// Передать в эмулятор точку, на которой стоит курсор карты: родная карта
    /// читает её из `Pilot_CrdXTarget`/`Pilot_CrdYTarget`.
    pub(super) fn sync_hdmap_target(&mut self) {
        if !self.hdmap.active {
            return;
        }
        let (x, y) = self.hdmap.cursor();
        native::set_map_target(
            &mut self.machine,
            world::save_layout_kladov(),
            x as u8,
            y as u8,
        );
    }

    /// Открыть нативный экран закупки поверх текущего состояния игры.
    pub(super) fn open_shop(&mut self) {
        self.shop.open(&self.machine.mem, equip::KLADOV_SHOP);
        if let Some(w) = &self.window {
            let size = w.inner_size();
            let (gw, gh) = self.game_size(size.width, size.height);
            self.shop.resize(gw, gh);
        }
        self.close_hdmap();
        self.close_inventory();
        self.close_status();
        self.close_sysinfo();
        self.close_market();
        self.pending_status = false;
        self.pending_sysinfo = false;
        self.menu = false;
        self.pending_key = None;
        self.pending_flight = None;
        self.pending_launch = false;
        self.native_screen_opened();
    }

    /// Открыть закупку, отложенную до конца кадра (см. `pending_shop`).
    pub(super) fn open_pending_shop(&mut self) {
        if !self.pending_shop {
            return;
        }
        self.pending_shop = false;
        if !self.machine.intro_seen
            && !self.flight.active
            && !self.hdmap.active
            && flight::z80_is_docked(&self.machine.mem)
        {
            self.open_shop();
        }
    }

    /// Включить нативную отрисовку экрана капитана (F9/L). На станции и в
    /// нативном полёте экран показывается сразу по живым данным, без перевода
    /// эмулятора на экран `L`.
    pub(super) fn open_status(&mut self) {
        self.close_hdmap();
        self.shop.close();
        self.close_inventory();
        self.flight.close();
        self.close_sysinfo();
        self.close_market();
        self.pending_status = false;
        self.pending_sysinfo = false;
        self.pending_market = false;
        self.status.open(&self.machine.mem, status::KLADOV_STATUS);
        self.menu = false;
        self.pending_key = None;
        self.pending_shop = false;
        self.pending_flight = None;
        self.pending_launch = false;
        self.native_screen_opened();
    }

    /// Закрыть нативные экраны, которые не показываются на заставке.
    ///
    /// Отложенный запрос страницы капитана сохраняем: `SPACE` на заставке
    /// выставляет его в текущем кадре, а открыть экран можно только после
    /// выхода эмулятора из заставки. Обычный `close_status()` сбросил бы
    /// запрос вместе с экраном.
    pub(super) fn close_intro_screens(&mut self) {
        self.inventory.close();
        self.status.close();
        self.sysinfo.close();
    }

    /// Выключить нативную отрисовку экрана капитана. Экранная переменная
    /// Z80 не трогается: оригинал сам решает, когда уйти с этого экрана.
    pub(super) fn close_status(&mut self) {
        self.status.close();
        self.pending_status = false;
        self.pending_key = None;
    }

    /// Открыть нативный экран инвентаря (`Enter`/`F10`). На станции и в
    /// нативном полёте экран показывается сразу по живым данным: Z80 не
    /// переводится на экран `0x0C`, поэтому симуляция и заморозка станции не
    /// нарушаются. `F10` открывает его сразу и из режима эмулятора; `Enter`
    /// там принадлежит игре и F-клавиши не заменяет: вернуться в нативный
    /// режим можно только `F1`–`F10` или кнопкой `` ` ``.
    pub(super) fn open_inventory(&mut self) {
        self.close_hdmap();
        self.shop.close();
        self.flight.close();
        self.close_status();
        self.close_sysinfo();
        self.close_market();
        if !self.machine.intro_seen {
            self.inventory
                .open(&self.machine.mem, status::KLADOV_STATUS.pilot);
        }
        self.menu = false;
        self.pending_key = None;
        self.pending_shop = false;
        self.pending_flight = None;
        self.pending_launch = false;
        self.native_screen_opened();
    }

    /// Закрыть нативный экран инвентаря при переходе на другую страницу.
    /// Экранную переменную Z80 не трогаем: нативный экран — только надстройка
    /// над текущим состоянием оригинала.
    pub(super) fn close_inventory(&mut self) {
        self.inventory.close();
        self.pending_key = None;
    }

    /// Открыть нативный экран капитана, отложенный до выхода оригинала в
    /// режим `Z80_SCREEN_PILOT_INFO`: по `F9` (клавиша `L`) или по `SPACE` на
    /// заставке, когда эмулятор сам приходит на экран капитана веткой старта.
    ///
    /// Пока заставка ещё идёт, запрос сохраняем — он должен дождаться выхода
    /// эмулятора в игру. Здесь намеренно читаем состояние Z80 напрямую,
    /// минуя [`crate::state::GameState`]: `sync_state()` работает в начале
    /// кадра, до прогона эмулятора, и ещё видит заставку, хотя `SPACE` уже
    /// увёл Z80 на ветку старта. Главное — дождаться, пока родная ветка
    /// старта выполнит инициализацию сохранения игры: до неё данные
    /// командира в памяти могут быть неверными, и показывать страницу
    /// капитана рано. В дальнейшем инициализация данных игры будет идти
    /// нативно здесь, а сейчас мы ждём эмулятор.
    pub(super) fn open_pending_status(&mut self) {
        if !self.pending_status {
            return;
        }
        if self.menu {
            self.pending_status = false;
            return;
        }
        if self.machine.intro_seen {
            return;
        }
        if self.machine.mem[flight::Z80_WHAT_ON_SCREEN] != flight::Z80_SCREEN_PILOT_INFO {
            return;
        }
        self.pending_status = false;
        if !self.status.active {
            self.close_hdmap();
            self.shop.close();
            self.close_inventory();
            self.flight.close();
            self.close_sysinfo();
            self.close_market();
            self.pending_sysinfo = false;
            self.pending_market = false;
            self.pending_shop = false;
            self.pending_flight = None;
            self.pending_launch = false;
            self.status.open(&self.machine.mem, status::KLADOV_STATUS);
        }
    }

    /// Открыть нативный экран информации о планете (F7), отложенный до
    /// обработки клавиши `P` оригиналом. Открываем только если оригинал
    /// действительно перешёл на экран `Z80_SCREEN_INFO_PLANET`.
    pub(super) fn open_pending_sysinfo(&mut self) {
        if !self.pending_sysinfo {
            return;
        }
        if self.machine.intro_seen || self.menu {
            self.pending_sysinfo = false;
            return;
        }
        if self.machine.mem[flight::Z80_WHAT_ON_SCREEN] != flight::Z80_SCREEN_INFO_PLANET {
            return;
        }
        self.pending_sysinfo = false;
        if self.sysinfo.active {
            self.sysinfo
                .refresh(&self.machine.mem, galaxy::KLADOV_GALAXY);
            self.state.planet = self.sysinfo.selected.name.clone();
            // `loc_EE8C` обновляет `DescrPlanetData` при каждом показе данных
            // планеты: генератор почётных имён начинает с её `w1`/`w2`.
            self.honour.seed_from_planet(self.sysinfo.selected_state);
        } else {
            self.close_hdmap();
            self.shop.close();
            self.close_inventory();
            self.flight.close();
            self.close_status();
            self.close_market();
            self.pending_status = false;
            self.pending_market = false;
            self.pending_flight = None;
            self.pending_launch = false;
            self.open_sysinfo();
        }
    }



    /// Открыть нативный экран информации о планете (F7/P). В полёте экран
    /// показывается нативно, а эмулятор остаётся в режиме кабины и продолжает
    /// симуляцию без передачи кнопок управления кораблём.
    pub(super) fn open_planet_info(&mut self) {
        self.sysinfo_from_map = false;
        let docked = flight::z80_is_docked(&self.machine.mem);
        let in_flight = !docked && !self.machine.intro_seen;
        let on_planet =
            self.machine.mem[flight::Z80_WHAT_ON_SCREEN] == flight::Z80_SCREEN_INFO_PLANET;
        self.close_hdmap();
        self.shop.close();
        self.close_inventory();
        self.close_status();
        self.flight.close();
        self.close_market();
        self.pending_shop = false;
        self.pending_flight = None;
        self.pending_launch = false;
        self.pending_status = false;
        self.pending_sysinfo = false;
        self.pending_key = None;
        self.open_sysinfo();
        // На станции данные планеты уже в памяти. В эмуляторном режиме вне
        // станции оригинал должен сам перейти на экран `P`; в нативном полёте
        // экран показывается поверх симуляции без переключения экрана Z80.
        if !in_flight && !docked && !on_planet {
            self.pending_sysinfo = true;
            self.pending_key = matrix_pos(KeyCode::KeyP);
        }
    }

    /// Включить нативный экран информации о планете.
    pub(super) fn open_sysinfo(&mut self) {
        self.sysinfo_from_map = false;
        self.close_hdmap();
        self.shop.close();
        self.close_inventory();
        self.flight.close();
        self.close_status();
        self.close_market();
        self.pending_status = false;
        self.pending_market = false;
        self.pending_flight = None;
        self.pending_launch = false;
        self.pending_key = None;
        self.sysinfo.open(&self.machine.mem, galaxy::KLADOV_GALAXY);
        self.state.planet = self.sysinfo.selected.name.clone();
        // Показ данных планеты в original (`loc_EE8C`) заново заполняет
        // `DescrPlanetData` словами `w1`/`w2` выбранной планеты. Нативный
        // экран F7 заменяет этот путь, поэтому семя генератора обновляем здесь.
        self.honour.seed_from_planet(self.sysinfo.selected_state);
        self.native_screen_opened();
    }

    /// Вернуться с экрана информации о планете на карту в прежнем состоянии.
    /// Используется, если экран был открыт по ПКМ на карте.
    pub(super) fn return_from_sysinfo_to_map(&mut self) {
        if !self.sysinfo.active || !self.sysinfo_from_map || self.hdmap.planet_count() == 0 {
            return;
        }
        self.sysinfo_from_map = false;
        self.close_sysinfo();
        self.shop.close();
        self.close_status();
        self.close_market();
        self.pending_status = false;
        self.pending_market = false;
        self.menu = false;
        self.pending_key = None;
        self.pending_flight = None;
        self.pending_launch = false;
        if let Some(w) = &self.window {
            let size = w.inner_size();
            let (gw, gh) = self.game_size(size.width, size.height);
            self.hdmap.resize(gw, gh);
        }
        let prev = self.machine.mem[flight::Z80_WHAT_ON_SCREEN];
        self.hdmap_screen = Some(prev);
        self.machine.mem[flight::Z80_WHAT_ON_SCREEN] = flight::Z80_SCREEN_LOCAL_MAP;
        self.hdmap.active = true;
        self.sync_hdmap_target();
        self.native_screen_opened();
    }

    /// Выключить нативную отрисовку экрана информации о планете. Экранная
    /// переменная Z80 не трогается.
    pub(super) fn close_sysinfo(&mut self) {
        self.sysinfo.close();
        self.pending_sysinfo = false;
        self.pending_key = None;
        self.sysinfo_from_map = false;
    }

    /// Запомнить, что в текущем переходе Z80 вёл отсчёт гиперпрыжка.
    ///
    /// После обнуления `JumpCountdown` память уже не позволяет отличить прыжок
    /// от стыковки, поэтому признак снимается только по окончании перехода.
    pub(super) fn track_jump_countdown(&mut self) {
        let mem = &self.machine.mem;
        if mem.get(flight::Z80_JUMP_COUNTDOWN).copied().unwrap_or(0) > 0 {
            self.saw_jump_countdown = true;
            // Защёлка нужна уже во время отсчёта: original обнулит флаги миссии
            // перед тоннелем, но ролик останется красным до своего конца.
            if self.missions.nova_active() {
                self.missions.hold_nova();
            }
        } else if !flight::z80_in_transition(mem) {
            self.saw_jump_countdown = false;
        }
    }

    /// Снять блокировку родного ролика, когда Z80 закончил переход.
    pub(super) fn sync_emulator_transition_lock(&mut self) {
        if !flight::z80_in_transition(&self.machine.mem) {
            self.emulator_transition_lock = false;
            // Красный должен дожить и до конца нативного тоннеля: живые флаги Z80
            // сбрасываются раньше, чем `Flight` закрывает свою анимацию.
            if self.flight.transition_kind().is_none() {
                self.missions.release_nova();
            }
        }
    }

    /// Открыть нативный вид F1 с началом любой анимации перехода.
    ///
    /// Отсчёт гиперпрыжка может идти под любым экраном: до нуля экран остаётся
    /// на месте (на нём показывается только число), а в момент тоннеля вид
    /// принудительно переключается на передний и проигрывает нативную анимацию.
    /// Стыковка и вылет не имеют отсчёта, поэтому их анимация включается сразу
    /// по флагу `JumpDocking`, в том числе поверх экрана эмулятора.
    pub(super) fn switch_to_flight_on_transition(&mut self) {
        if self.menu || self.emulator_transition_lock {
            return;
        }
        let mem = &self.machine.mem;
        if !flight::z80_in_transition(mem) {
            return;
        }
        // При нативном принятии миссии снимок сцены ещё может не знать о новом
        // `PilotMission1`; читаем те же поля через прослойку состояния и из
        // живой памяти, чтобы не терять красный на старте перехода.
        if self.missions.nova_active()
            || crate::state::MissionInfo::from_memory(mem).mission1_active()
        {
            self.missions.hold_nova();
        }
        let countdown = mem.get(flight::Z80_JUMP_COUNTDOWN).copied().unwrap_or(0);
        let intergalactic = mem.get(flight::Z80_JUMP_DOCKING).copied() == Some(2);
        let hyperspace = self.saw_jump_countdown || countdown > 0 || intergalactic;
        // Ролик станции и гиперпрыжок — разные анимации. Ещё не сбросившийся
        // ролик вылета/стыковки не должен мешать началу прыжка: иначе выбранный
        // во время отсчёта боковой вид останется и после тоннеля.
        if self.flight.in_animation_mode()
            && (!hyperspace
                || self.flight.transition_kind() == Some(flight::TransitionKind::Hyperspace))
        {
            return;
        }
        // Пока идёт отсчёт, informational-экран не трогаем: он показывает число.
        if hyperspace && countdown > 0 {
            return;
        }
        // `IndDanger` в момент перехода уже переписан обеими сторонами:
        // при вылете оригинал ставит `4`, при стыковке обнуляет его в конце
        // ролика, не обязательно вместе со сбросом флагов. Вылет отличаем по
        // запросу `F1` и по состоянию кадра до эмуляции, а не по текущему
        // значению ячейки.
        let launch = self.pending_launch || self.state.is_docked();
        let kind = if hyperspace {
            flight::TransitionKind::Hyperspace
        } else if launch {
            flight::TransitionKind::Launch
        } else {
            flight::TransitionKind::Docking
        };
        self.show_flight(flight::ViewDir::Forward);
        self.flight
            .start_transition_kind(kind, countdown, &self.machine.mem);
        self.saw_jump_countdown = false;
        self.pending_launch = false;
    }

    /// Следить за экранными режимами Z80 под нативными экранами без
    /// собственного интерактива (Enter, F7/F8/F9). Когда оригинал уходит с
    /// экрана, нативная надстройка закрывается; пока режим тот же — остаётся.
    pub(super) fn follow_native_screens(&mut self) {
        // Пока эмулятор обрабатывает `L`, его экранная переменная ещё может
        // смениться; закрывать только что открытый нативный экран нельзя.
        if self.pending_station_native.is_some() {
            return;
        }
        // Во время отсчёта гиперпрыжка нативный экран остаётся на месте:
        // переход к тоннелю сам откроет вид F1 (см.
        // `switch_to_flight_on_transition`).
        if flight::z80_in_transition(&self.machine.mem)
            && self
                .machine
                .mem
                .get(flight::Z80_JUMP_COUNTDOWN)
                .copied()
                .unwrap_or(0)
                > 0
        {
            return;
        }
        // В нативном режиме станции эмулятор стоит на месте, поэтому его
        // экранная переменная не является признаком закрытия нативного вида.
        if self.station_native {
            return;
        }
        // В нативном полёте информационные экраны показываются поверх симуляции,
        // а эмулятор остаётся в режиме кабины для сохранения управления кораблём.
        if !self.machine.intro_seen
            && !flight::z80_is_docked(&self.machine.mem)
            && (flight::z80_in_cockpit(&self.machine.mem) || flight::z80_in_transition(&self.machine.mem))
        {
            return;
        }
        let screen = self.machine.mem[flight::Z80_WHAT_ON_SCREEN];
        if self.inventory.is_active() && screen != flight::Z80_SCREEN_INVENTORY {
            self.close_inventory();
        }
        if self.status.active
            && !self.pending_status
            && screen != flight::Z80_SCREEN_PILOT_INFO
        {
            self.close_status();
        }
        if self.sysinfo.active
            && !self.pending_sysinfo
            && screen != flight::Z80_SCREEN_INFO_PLANET
        {
            self.close_sysinfo();
        }
        if self.market.native
            && !self.pending_market
            && screen != flight::Z80_SCREEN_MARKET
        {
            self.close_market();
        }
    }

    /// Включить нативный показ экрана цен (альтернатива `K`).
    /// Эмулятор должен находиться в режиме рынка (`Z80_SCREEN_MARKET`).
    pub(super) fn open_market(&mut self) {
        self.close_hdmap();
        self.shop.close();
        self.close_inventory();
        self.flight.close();
        self.close_status();
        self.close_sysinfo();
        self.pending_status = false;
        self.pending_sysinfo = false;
        self.pending_market = false;
        let docked = flight::z80_is_docked(&self.machine.mem);
        self.market.enable(
            &self.machine.mem,
            market::KLADOV_MARKET,
            docked,
            &self.state.system,
        );
        self.menu = false;
        self.pending_shop = false;
        self.pending_flight = None;
        self.pending_launch = false;
        self.native_screen_opened();
        // Если в трюме беженцы и сдача возможна, открытие рынка сразу отдаёт
        // original клавишу `3`: он сам снимает пассажиров, начисляет награду и
        // печатает благодарность, которую перехватывает нативный диалог.
        self.start_market_mission(false);
    }

    /// Спросить компонент, ждёт ли original сообщение миссии. Возвращает событие
    /// уже acknowledgement-ным: повторно его показывать не нужно.
    pub(super) fn poll_z80_mission_message(&mut self) -> Option<mission::MissionMessage> {
        let pc = self.machine.cpu.pc;
        let sp = self.machine.cpu.sp;
        let token = self.machine.last_message_token;
        self.missions.observe_z80(pc, sp, &self.machine.mem, token);
        let message = self.missions.take_message()?;
        self.missions.acknowledge(message);
        Some(message)
    }

    /// Опрос только диалогов 3-й миссии. Сообщения первой миссии остаются в
    /// очереди и позже забираются сеансом с commander.
    pub(super) fn poll_z80_mission3_message(&mut self) -> Option<mission::MissionMessage> {
        let pc = self.machine.cpu.pc;
        let sp = self.machine.cpu.sp;
        let token = self.machine.last_message_token;
        self.missions.observe_z80(pc, sp, &self.machine.mem, token);
        let message = self.missions.mission3_message()?;
        self.missions.acknowledge(message);
        Some(message)
    }

    /// Original начал диалог 3-й миссии сам. Открываем нативный экран и
    /// перехватываем чтение клавиши; все игровые записи делает сам original.
    pub(super) fn start_z80_mission3_session(&mut self, message: mission::MissionMessage) -> bool {
        let prompt = match message {
            mission::MissionMessage::Mission3Offer => Mission3Prompt::Offer { accept: true },
            mission::MissionMessage::Mission3Briefing => Mission3Prompt::Briefing,
            mission::MissionMessage::Mission3Complete => Mission3Prompt::Complete,
            _ => return false,
        };
        self.machine.mission_answer = 0xFF;
        self.machine.install_hook(MISSION_PROMPT_READ_PC, mission_prompt_key, 4);
        // Завершение 3-й миссии печатает почётное имя один раз, прокручивая
        // `DescrPlanetData` двумя вызовами `0xD885`. Нативный экран должен
        // получить то же имя и то же продолжение состояния.
        if message == mission::MissionMessage::Mission3Complete {
            self.mission3_honour = self.honour.next_name();
        }
        // Заморозка нативной станции вызвала бы `close_all_native()` и сняла
        // только что открытый диалог. Original сам дойдёт до своего цикла, а
        // станция снова перейдёт под нативный интерфейс после диалога.
        self.cancel_pending_station();
        self.mission3_prompt = Some(prompt);
        let step = if message == mission::MissionMessage::Mission3Offer {
            Mission3Step::Prompt
        } else {
            Mission3Step::Message
        };
        self.mission3_session = Some(Mission3Session {
            step,
            accept: true,
            answer_sent: false,
            wait_frames: 0,
        });
        true
    }

    /// Один кадр сеанса 3-й миссии. Как и в первой миссии, пока диалог открыт,
    /// Z80 стоит, а ответ подставляется через хук `PressKeyPrnSymbol`.
    pub(super) fn step_mission3_session(&mut self, z80_frames: u64) -> bool {
        let Some(mut session) = self.mission3_session else {
            return false;
        };
        if z80_frames == 0 && !matches!(session.step, Mission3Step::Prompt | Mission3Step::Message)
        {
            return false;
        }
        match session.step {
            Mission3Step::Prompt | Mission3Step::Message => false,
            Mission3Step::AwaitBriefing => {
                self.machine.release_all_keys();
                // Original читает `PressKeyPrnSymbol` в цикле и возвращается с
                // ответом. Отдаём его один раз: иначе та же клавиша закроет
                // следующий диалог, если брифинг не поместился в этот кадр.
                if session.answer_sent {
                    self.machine.mission_answer = 0xFF;
                } else {
                    self.machine.mission_answer = if session.accept { 0x59 } else { 0x4E };
                    session.answer_sent = true;
                }
                self.machine.run_frames(1);
                self.machine.mission_answer = 0xFF;
                let message = self.poll_z80_mission3_message();
                if message == Some(mission::MissionMessage::Mission3Briefing) {
                    session.step = Mission3Step::Message;
                    self.mission3_prompt = Some(Mission3Prompt::Briefing);
                    self.mission3_session = Some(session);
                    return true;
                }
                // Отказ original просто обнуляет `PilotMission3`. Брифинг может
                // прийти позже, поэтому ждём его несколько кадров.
                session.wait_frames = session.wait_frames.saturating_add(1);
                let mut missions = self.missions.clone();
                missions.update(&self.machine.mem);
                if missions.mission3() == 0 || session.wait_frames >= MISSION3_BRIEF_WAIT_FRAMES {
                    self.end_mission3_session();
                } else {
                    self.mission3_session = Some(session);
                }
                return true;
            }
            Mission3Step::Dismiss => {
                self.machine.release_all_keys();
                self.machine.mission_answer = 0x0D;
                self.machine.run_frames(1);
                self.end_mission3_session();
                return true;
            }
        }
    }

    /// Ответ на вопрос 3-й миссии: следующий кадр передаст `Y/N` original.
    pub(super) fn answer_mission3_prompt(&mut self, accept: bool) {
        if let Some(Mission3Prompt::Offer { accept: current }) = self.mission3_prompt.as_mut() {
            *current = accept;
        }
        if let Some(session) = self.mission3_session.as_mut() {
            session.accept = accept;
            session.step = Mission3Step::AwaitBriefing;
        }
    }

    pub(super) fn toggle_mission3_prompt(&mut self) {
        if let Some(Mission3Prompt::Offer { accept }) = self.mission3_prompt.as_mut() {
            *accept = !*accept;
            if let Some(session) = self.mission3_session.as_mut() {
                session.accept = *accept;
            }
        }
    }

    /// Брифинг/поздравление закрыто: original получит Enter на следующем кадре.
    pub(super) fn acknowledge_mission3_message(&mut self) {
        if let Some(session) = self.mission3_session.as_mut() {
            session.step = Mission3Step::Dismiss;
        }
    }

    fn end_mission3_session(&mut self) {
        self.machine.remove_hook(MISSION_PROMPT_READ_PC);
        self.machine.mission_answer = 0xFF;
        self.mission3_session = None;
        self.mission3_prompt = None;
    }

    /// Опрос только предложения Cobra Mk IV. Диалоги миссий остаются в очереди
    /// для своих сеансов.
    pub(super) fn poll_z80_cobra_offer(&mut self) -> Option<mission::MissionMessage> {
        let pc = self.machine.cpu.pc;
        let sp = self.machine.cpu.sp;
        let token = self.machine.last_message_token;
        self.missions.observe_z80(pc, sp, &self.machine.mem, token);
        let message = self.missions.cobra_offer_message()?;
        self.missions.acknowledge(message);
        Some(message)
    }

    /// Original показал предложение Cobra Mk IV и ждёт `Y/N`. Открываем
    /// нативный вопрос и перехватываем чтение клавиши; покупку и запись
    /// `byte_D08E` по-прежнему выполняет original.
    pub(super) fn start_z80_cobra_offer_session(
        &mut self,
        message: mission::MissionMessage,
    ) -> bool {
        if message != mission::MissionMessage::CobraMk4Offer {
            return false;
        }
        self.machine.mission_answer = 0xFF;
        self.machine.install_hook(MISSION_PROMPT_READ_PC, mission_prompt_key, 4);
        // Иначе вход в нативную станцию вызовет `close_all_native()` и снимет
        // только что открытый вопрос. Заодно убираем отложенную клавишу: пока
        // идёт диалог, она не должна уйти в Z80.
        self.cancel_pending_station();
        self.pending_key = None;
        self.cobra_offer_prompt = Some(CobraOfferPrompt { accept: true });
        self.cobra_offer_session = Some(CobraOfferSession {
            step: CobraOfferStep::Prompt,
            accept: true,
        });
        true
    }

    /// Один кадр сеанса Cobra Mk IV. Ответ передаётся тем же хуком `0xE1FD`,
    /// после чего перехват снимается: следующего диалога у предложения нет.
    pub(super) fn step_cobra_offer_session(&mut self, z80_frames: u64) -> bool {
        let Some(session) = self.cobra_offer_session else {
            return false;
        };
        match session.step {
            CobraOfferStep::Prompt => false,
            CobraOfferStep::Answer => {
                if z80_frames == 0 {
                    return false;
                }
                self.machine.release_all_keys();
                self.machine.mission_answer = if session.accept { 0x59 } else { 0x4E };
                self.machine.run_frames(1);
                self.machine.mission_answer = 0xFF;
                if session.accept {
                    // Original уже записал `byte_D08E = 0xFD` и списал деньги.
                    self.machine.invalidate_game_snapshot();
                }
                self.end_cobra_offer_session();
                true
            }
        }
    }

    /// Ответ на вопрос Cobra Mk IV: следующий кадр передаст `Y/N` original.
    pub(super) fn answer_cobra_offer_prompt(&mut self, accept: bool) {
        if let Some(prompt) = self.cobra_offer_prompt.as_mut() {
            prompt.accept = accept;
        }
        if let Some(session) = self.cobra_offer_session.as_mut() {
            session.accept = accept;
            session.step = CobraOfferStep::Answer;
        }
    }

    pub(super) fn toggle_cobra_offer_prompt(&mut self) {
        if let Some(prompt) = self.cobra_offer_prompt.as_mut() {
            prompt.accept = !prompt.accept;
            if let Some(session) = self.cobra_offer_session.as_mut() {
                session.accept = prompt.accept;
            }
        }
    }

    fn end_cobra_offer_session(&mut self) {
        self.machine.remove_hook(MISSION_PROMPT_READ_PC);
        self.machine.mission_answer = 0xFF;
        self.cobra_offer_session = None;
        self.cobra_offer_prompt = None;
    }

    /// Опрос сообщения о захвате корабля. Остальные диалоги остаются в очереди
    /// для своих сеансов: original использует один и тот же цикл ожидания.
    pub(super) fn poll_z80_capture(&mut self) -> Option<mission::MissionMessage> {
        let pc = self.machine.cpu.pc;
        let sp = self.machine.cpu.sp;
        let token = self.machine.last_message_token;
        self.missions.observe_z80(pc, sp, &self.machine.mem, token);
        let message = self.missions.capture_message()?;
        self.missions.acknowledge(message);
        Some(message)
    }

    /// Original сообщил о захвате и ждёт клавишу в `loc_D114`. Закрываем его
    /// цикл нативным `Game Over`; флаги и переход в интро по-прежнему делает
    /// original.
    pub(super) fn start_z80_capture_session(
        &mut self,
        message: mission::MissionMessage,
    ) -> bool {
        let mission::MissionMessage::ShipCaptured { thargoid, galaxy } = message else {
            return false;
        };
        self.machine.mission_answer = 0xFF;
        self.machine.install_hook(MISSION_PROMPT_READ_PC, mission_prompt_key, 4);
        // Вход в нативную станцию вызвал бы `close_all_native()` и снял бы
        // экран `Game Over` до того, как игрок подтвердит захват.
        self.cancel_pending_station();
        self.pending_key = None;
        self.capture_prompt = Some(CapturePrompt { thargoid, galaxy });
        self.capture_session = Some(CaptureSession {
            step: CaptureStep::Message,
            answer_sent: false,
            wait_frames: 0,
        });
        true
    }

    /// Один кадр сеанса захвата. Пока экран `Game Over` на месте, Z80 стоит в
    /// цикле ожидания. После Enter оригиналу отдаётся клавиша, и мы ждём, пока
    /// он дойдёт до интро; экран остаётся на месте до этого момента.
    pub(super) fn step_capture_session(&mut self, z80_frames: u64) -> bool {
        let Some(mut session) = self.capture_session else {
            return false;
        };
        match session.step {
            CaptureStep::Message => {
                self.machine.release_all_keys();
                self.machine.release_joystick();
                self.pending_key = None;
                false
            }
            CaptureStep::Dismiss => {
                if z80_frames == 0 {
                    return false;
                }
                if !session.answer_sent {
                    self.machine.release_all_keys();
                    self.machine.release_joystick();
                    self.machine.mission_answer = 0x0D;
                    self.machine.run_frames(1);
                    self.machine.mission_answer = 0xFF;
                    // Дальше original идёт своим ходом; хук чтения клавиши
                    // больше не нужен и не должен перехватывать интро.
                    self.machine.remove_hook(MISSION_PROMPT_READ_PC);
                    session.answer_sent = true;
                    session.wait_frames = 1;
                } else {
                    self.machine.release_all_keys();
                    self.machine.release_joystick();
                    self.machine.run_frames(z80_frames);
                    session.wait_frames = session.wait_frames.saturating_add(1);
                }
                if self.machine.intro_seen
                    || session.wait_frames >= CAPTURE_HANDOFF_WAIT_FRAMES
                {
                    self.end_capture_session();
                } else {
                    self.capture_session = Some(session);
                }
                true
            }
        }
    }

    /// Игрок подтвердил `Game Over`: следующий кадр отдаст Enter original.
    pub(super) fn dismiss_capture(&mut self) {
        if let Some(session) = self.capture_session.as_mut() {
            if session.step == CaptureStep::Message {
                session.step = CaptureStep::Dismiss;
            }
        }
    }

    fn end_capture_session(&mut self) {
        self.machine.remove_hook(MISSION_PROMPT_READ_PC);
        self.machine.mission_answer = 0xFF;
        self.capture_session = None;
        self.capture_prompt = None;
        // `Game Over` держался поверх ролика стыковки, поэтому обычная
        // синхронизация полёта не вызывалась. Когда original ушёл в интро,
        // нативный вид нужно закрыть: иначе он пережил бы возвращение на
        // заставку и следующий запуск игры.
        if self.machine.intro_seen {
            self.flight.close();
            self.pending_flight = None;
            self.pending_launch = false;
            self.flight_emulator = false;
        }
    }

    /// Опрос военного сообщения `GoMissionWar`. Остальные диалоги остаются в
    /// очереди: original использует один и тот же цикл ожидания клавиши.
    pub(super) fn poll_z80_war(&mut self) -> Option<mission::MissionMessage> {
        let pc = self.machine.cpu.pc;
        let sp = self.machine.cpu.sp;
        let token = self.machine.last_message_token;
        self.missions.observe_z80(pc, sp, &self.machine.mem, token);
        let message = self.missions.war_message()?;
        self.missions.acknowledge(message);
        Some(message)
    }

    /// Original начал военный диалог сам. Открываем нативный экран и
    /// перехватываем чтение клавиши; все записи флагов делает original.
    pub(super) fn start_z80_war_session(&mut self, message: mission::MissionMessage) -> bool {
        let (prompt, step) = match message {
            mission::MissionMessage::WarOffer => (WarPrompt::Offer { accept: true }, WarStep::Prompt),
            mission::MissionMessage::WarMessage { token } => {
                (WarPrompt::Message { token }, WarStep::Message)
            }
            _ => return false,
        };
        self.machine.mission_answer = 0xFF;
        self.machine.install_hook(MISSION_PROMPT_READ_PC, mission_prompt_key, 4);
        // Заморозка нативной станции вызвала бы `close_all_native()` и сняла
        // диалог до ответа. После него станция снова станет нативной обычным
        // порядком.
        self.cancel_pending_station();
        self.pending_key = None;
        self.war_prompt = Some(prompt);
        self.war_session = Some(WarSession {
            step,
            accept: true,
            answer_sent: false,
            wait_frames: 0,
        });
        true
    }

    /// Один кадр военного сеанса. Пока экран на месте, Z80 стоит в цикле
    /// ожидания; ответ подставляется через хук `PressKeyPrnSymbol`.
    pub(super) fn step_war_session(&mut self, z80_frames: u64) -> bool {
        let Some(mut session) = self.war_session else {
            return false;
        };
        match session.step {
            WarStep::Prompt | WarStep::Message => {
                self.machine.release_all_keys();
                self.machine.release_joystick();
                self.pending_key = None;
                false
            }
            WarStep::AwaitNext => {
                if z80_frames == 0 {
                    return false;
                }
                self.machine.release_all_keys();
                self.machine.release_joystick();
                // Ответ отдаём один раз: иначе та же клавиша закроет следующее
                // сообщение, если оно ещё не напечатано.
                if session.answer_sent {
                    self.machine.mission_answer = 0xFF;
                } else {
                    self.machine.mission_answer = if session.accept { 0x59 } else { 0x4E };
                    session.answer_sent = true;
                }
                self.machine.run_frames(1);
                self.machine.mission_answer = 0xFF;
                // После `Y` original печатает `0xAD` в том же общем цикле и не
                // выходит из него. Снимаем защёлку и сразу смотрим следующее
                // сообщение, иначе подтверждение осталось бы скрытым.
                self.missions.reset_war();
                if let Some(message) = self.poll_z80_war() {
                    let (prompt, step) = match message {
                        mission::MissionMessage::WarOffer => {
                            (WarPrompt::Offer { accept: true }, WarStep::Prompt)
                        }
                        mission::MissionMessage::WarMessage { token } => {
                            (WarPrompt::Message { token }, WarStep::Message)
                        }
                        _ => return false,
                    };
                    self.war_prompt = Some(prompt);
                    session.step = step;
                    session.wait_frames = 0;
                    self.war_session = Some(session);
                    return true;
                }
                // Отказ или конец цепочки: ждём следующее сообщение лишь
                // несколько кадров, затем возвращаем управление original.
                session.wait_frames = session.wait_frames.saturating_add(1);
                if session.wait_frames >= WAR_NEXT_WAIT_FRAMES {
                    self.end_war_session();
                } else {
                    self.war_session = Some(session);
                }
                true
            }
            WarStep::Dismiss => {
                if z80_frames == 0 {
                    return false;
                }
                self.machine.release_all_keys();
                self.machine.release_joystick();
                self.machine.mission_answer = 0x0D;
                self.machine.run_frames(1);
                self.machine.mission_answer = 0xFF;
                self.end_war_session();
                true
            }
        }
    }

    /// Ответ на вопрос войны: следующий кадр передаст `Y/N` original.
    pub(super) fn answer_war_prompt(&mut self, accept: bool) {
        if let Some(WarPrompt::Offer { accept: current }) = self.war_prompt.as_mut() {
            *current = accept;
        }
        if let Some(session) = self.war_session.as_mut() {
            if session.step == WarStep::Prompt {
                session.accept = accept;
                session.answer_sent = false;
                session.wait_frames = 0;
                session.step = WarStep::AwaitNext;
            }
        }
    }

    pub(super) fn toggle_war_prompt(&mut self) {
        if let Some(WarPrompt::Offer { accept }) = self.war_prompt.as_mut() {
            *accept = !*accept;
            if let Some(session) = self.war_session.as_mut() {
                session.accept = *accept;
            }
        }
    }

    /// Информационное сообщение войны закрыто: original получит Enter.
    pub(super) fn acknowledge_war_message(&mut self) {
        if let Some(session) = self.war_session.as_mut() {
            if session.step == WarStep::Message {
                session.step = WarStep::Dismiss;
            }
        }
    }

    fn end_war_session(&mut self) {
        self.machine.remove_hook(MISSION_PROMPT_READ_PC);
        self.machine.mission_answer = 0xFF;
        self.war_session = None;
        self.war_prompt = None;
        // Следующее посадочное сообщение original должно снова стать видимым.
        self.missions.reset_war();
    }

    /// Выключить нативный показ экрана цен.
    pub(super) fn close_market(&mut self) {
        self.market.disable();
        self.pending_market = false;
        self.pending_key = None;
    }

    /// Что сейчас доступно на рынке: миссию можно взять покупкой или сдать
    /// продажей.
    ///
    /// Читаем живые байты: снимок `GameState` собирается в конце прохода
    /// `GameMain`, а флаги миссии меняются и загрузкой, и нативными экранами.
    /// Копия компонента нужна, чтобы проверка не сдвинула его очередь
    /// сообщений и защёлки нативным диалогам.
    pub(super) fn mission_action(&self) -> Option<status::MissionAction> {
        if self.market_mission.is_some()
            || self.mission_prompt.is_some()
            || self.mission_complete_prompt.is_some()
            || self.mission3_session.is_some()
            || self.mission3_prompt.is_some()
            || self.cobra_offer_session.is_some()
            || self.cobra_offer_prompt.is_some()
            || self.capture_session.is_some()
            || self.capture_prompt.is_some()
            || self.war_session.is_some()
            || self.war_prompt.is_some()
            || self.menu
            || self.machine.intro_seen
            || !flight::z80_is_docked(&self.machine.mem)
        {
            return None;
        }
        let mut missions = self.missions.clone();
        missions.update(&self.machine.mem);
        if missions.thanks_available() {
            Some(status::MissionAction::Unload)
        } else if missions.offer_available() {
            Some(status::MissionAction::Offer)
        } else {
            None
        }
    }

    /// Проверить по живым байтам, что original ещё может сдать беженцев.
    /// Копия компонента не двигает его очередь сообщений.
    fn unload_still_available(&self) -> bool {
        let mut missions = self.missions.clone();
        missions.update(&self.machine.mem);
        missions.thanks_available()
    }

    /// Проверить по живым байтам, что пассажиры ещё в трюме. Сброс бита 5
    /// означает, что original принял сдачу и снял беженцев.
    fn refugees_aboard(&self) -> bool {
        let mut missions = self.missions.clone();
        missions.update(&self.machine.mem);
        missions.refugees_aboard()
    }

    /// Начать короткий сеанс миссионных проверок из нативного рынка.
    ///
    /// Нативный слой не решает, выдаст ли миссию original: он только видит,
    /// что на странице commander доступно действие, и отдаёт Z80 клавишу `2`
    /// (покупка) или `3` (продажа). Саму проверку зоны боёв, ранга, посадку и
    /// сдачу выполняет original, поэтому `SetMaxTonnage` и остальные записи
    /// остаются в его коде.
    pub(super) fn start_market_mission(&mut self, buy: bool) -> bool {
        if self.market_mission.is_some()
            || self.mission_prompt.is_some()
            || self.mission_complete_prompt.is_some()
            || self.menu
            || self.machine.intro_seen
            || !self.station_native
            || !flight::z80_is_docked(&self.machine.mem)
        {
            return false;
        }
        let expected = if buy {
            status::MissionAction::Offer
        } else {
            status::MissionAction::Unload
        };
        if self.mission_action() != Some(expected) {
            return false;
        }
        self.machine.mission_answer = 0xFF;
        self.machine.install_hook(MISSION_PROMPT_READ_PC, mission_prompt_key, 4);
        self.market_mission = Some(MarketMission {
            buy,
            step: MarketMissionStep::Press,
            accept: true,
            frames: 0,
            attempts: 0,
            refugees: !buy && self.refugees_aboard(),
        });
        self.pending_key = matrix_pos(if buy {
            KeyCode::Digit2
        } else {
            KeyCode::Digit3
        });
        true
    }

    /// Один кадр сеанса. Возвращает `true`, если Z80 исполнялся.
    pub(super) fn step_market_mission(&mut self, z80_frames: u64) -> bool {
        let Some(mut session) = self.market_mission else {
            return false;
        };
        if z80_frames == 0
            && !matches!(
                session.step,
                MarketMissionStep::Prompt | MarketMissionStep::Thanks
            )
        {
            return false;
        }
        match session.step {
            MarketMissionStep::Press => {
                // Один короткий импульс: original не должен обработать клавишу
                // несколько раз и сам уйти в обычную торговлю.
                session.attempts = session.attempts.saturating_add(1);
                self.forward_pending_key();
                self.machine.run_frames(1);
                self.machine.release_all_keys();
                session.step = MarketMissionStep::WaitPrompt;
                session.frames = 0;
            }
            MarketMissionStep::WaitPrompt => {
                self.machine.release_all_keys();
                self.machine.run_frames(1);
                session.frames += 1;
                match self.poll_z80_mission_message() {
                    Some(mission::MissionMessage::RefugeeOffer { .. }) => {
                        let marines = self.missions.marines();
                        self.mission_prompt = Some(MissionPrompt {
                            accept: true,
                            marines,
                        });
                        session.step = MarketMissionStep::Prompt;
                    }
                    Some(mission::MissionMessage::RefugeeThanks) => {
                        self.mission_complete_prompt = Some(MissionCompletePrompt {
                            thanks: true,
                            dismiss_requested: false,
                        });
                        session.step = MarketMissionStep::Thanks;
                    }
                    // Original снял пассажиров, но благодарность ещё печатает
                    // и может продолжать показывать рынок. Окно появляется
                    // сразу, последняя строка добавится по `RefugeeThanks`.
                    _ if session.refugees && !self.refugees_aboard() => {
                        self.mission_complete_prompt = Some(MissionCompletePrompt {
                            thanks: false,
                            dismiss_requested: false,
                        });
                        session.step = MarketMissionStep::WaitThanks;
                        session.frames = 0;
                    }
                    // После загрузки станция ещё инициализируется, и первый `3`
                    // original может не увидеть. Пока сдача остаётся доступной,
                    // повторяем импульс часто: как только original освободится,
                    // он получит клавишу через несколько кадров, а не после
                    // полного окна `MISSION_WAIT_FRAMES`. Общий запас попыток
                    // сохраняет прежнее время ожидания.
                    _ if !session.buy
                        && session.attempts < MISSION_PRESS_ATTEMPTS
                        && session.frames >= MISSION_PRESS_RETRY_FRAMES
                        && self.unload_still_available() =>
                    {
                        self.pending_key = matrix_pos(KeyCode::Digit3);
                        session.step = MarketMissionStep::Press;
                        session.frames = 0;
                    }
                    _ if session.frames >= MISSION_WAIT_FRAMES => {
                        // Миссии нет: original успел открыть обычное меню. `L`
                        // закрывает его, а сделку применяет нативный экран.
                        self.pending_key = matrix_pos(KeyCode::KeyL);
                        self.forward_pending_key();
                        self.machine.run_frames(2);
                        self.machine.release_all_keys();
                        self.apply_market_trade(session.buy);
                        self.end_market_mission();
                        return true;
                    }
                    _ => {}
                }
            }
            MarketMissionStep::Prompt => {
                // Диалог ждёт ответа: Z80 стоит в цикле `sub_E1F7`.
                return false;
            }
            MarketMissionStep::Answer => {
                self.machine.release_all_keys();
                // Ответ уже лежит в `Spectrum::mission_answer`: хук подставит его
                // вместо чтения `PressKeyPrnSymbol` в цикле `sub_E1F7`.
                self.machine.mission_answer = if session.accept { 0x59 } else { 0x4E };
                self.machine.run_frames(1);
                session.step = MarketMissionStep::WaitInventory;
                session.frames = 0;
            }
            MarketMissionStep::Thanks => {
                // Синее окно original уже нарисовано; нативный слой показывает
                // его поверх и ждёт Enter, не отдавая клавишу в Z80.
                return false;
            }
            MarketMissionStep::WaitThanks => {
                // Окно уже показано без последней строки, но original ещё
                // печатает благодарность. Даём ему кадры, пока не появится
                // событие `RefugeeThanks`.
                self.machine.release_all_keys();
                self.machine.run_frames(1);
                session.frames += 1;
                match self.poll_z80_mission_message() {
                    Some(mission::MissionMessage::RefugeeThanks) => {
                        let dismissed = self
                            .mission_complete_prompt
                            .is_some_and(|prompt| prompt.dismiss_requested);
                        if dismissed {
                            // Enter нажали до появления строки: закрываем окно,
                            // как только original вошёл в цикл ожидания.
                            self.mission_complete_prompt = None;
                            session.step = MarketMissionStep::AnswerThanks;
                        } else if let Some(prompt) = self.mission_complete_prompt.as_mut() {
                            prompt.thanks = true;
                            session.step = MarketMissionStep::Thanks;
                        }
                    }
                    Some(_) => {}
                    None if session.frames >= MISSION_THANKS_WAIT_FRAMES => {
                        // Original так и не дошёл до благодарности. Сдача уже
                        // применена, поэтому не держим игрока в окне.
                        self.machine.invalidate_game_snapshot();
                        self.end_market_mission();
                        self.open_inventory();
                        return true;
                    }
                    None => {}
                }
            }
            MarketMissionStep::AnswerThanks => {
                self.machine.release_all_keys();
                self.machine.mission_answer = 0x0D;
                self.machine.run_frames(1);
                session.step = MarketMissionStep::WaitInventory;
                session.frames = 0;
            }
            MarketMissionStep::WaitInventory => {
                self.machine.release_all_keys();
                self.machine.run_frames(1);
                session.frames += 1;
                if self.machine.mem[flight::Z80_WHAT_ON_SCREEN]
                    == flight::Z80_SCREEN_INVENTORY
                    || session.frames >= MISSION_WAIT_FRAMES
                {
                    self.machine.invalidate_game_snapshot();
                    self.end_market_mission();
                    self.open_inventory();
                    return true;
                }
            }
        }
        self.market_mission = Some(session);
        true
    }

    /// Ответ нативного диалога: передать `Y`/`N` original на следующем кадре.
    pub(super) fn answer_mission_prompt(&mut self, accept: bool) {
        if let Some(prompt) = self.mission_prompt.as_mut() {
            prompt.accept = accept;
        }
        if let Some(session) = self.market_mission.as_mut() {
            session.accept = accept;
            session.step = MarketMissionStep::Answer;
        }
    }

    /// Подтвердить синее окно благодарности: следующий кадр сеанса передаст
    /// original клавишу и завершит сдачу миссии.
    ///
    /// Пока вторая строка ещё не появилась, original не стоит в цикле
    /// ожидания. Такой Enter запоминаем и отдаём, как только `WaitThanks`
    /// увидит благодарность.
    pub(super) fn acknowledge_mission_completion(&mut self) {
        let ready = self
            .mission_complete_prompt
            .is_some_and(|prompt| prompt.thanks);
        if ready {
            self.mission_complete_prompt = None;
            if let Some(session) = self.market_mission.as_mut() {
                session.step = MarketMissionStep::AnswerThanks;
            }
        } else if let Some(prompt) = self.mission_complete_prompt.as_mut() {
            prompt.dismiss_requested = true;
        }
    }

    /// Завершить сеанс и снять перехват чтения символа ответа.
    fn end_market_mission(&mut self) {
        self.machine.remove_hook(MISSION_PROMPT_READ_PC);
        self.machine.mission_answer = 0xFF;
        self.mission_prompt = None;
        self.mission_complete_prompt = None;
        self.market_mission = None;
    }

    /// Применить сделку нативным экраном, когда миссионный сеанс её не выполнил.
    fn apply_market_trade(&mut self, buy: bool) {
        let docked = flight::z80_is_docked(&self.machine.mem);
        let system = self.state.system.clone();
        self.market
            .refresh(&self.machine.mem, market::KLADOV_MARKET, docked, &system);
        if buy {
            self.market.buy(&mut self.machine.mem, docked);
        } else {
            self.market.sell(&mut self.machine.mem, docked);
        }
    }

    /// Переключить подсветку в диалоге стрелками.
    pub(super) fn toggle_mission_prompt(&mut self) {
        if let Some(prompt) = self.mission_prompt.as_mut() {
            prompt.accept = !prompt.accept;
        }
    }

    /// Открыть нативный экран цен, отложенный до выхода оригинала в
    /// режим `Z80_SCREEN_MARKET`: по `F8` (клавиша `K`), когда эмулятор
    /// сам переходит на экран рынка.
    pub(super) fn open_pending_market(&mut self) {
        if !self.pending_market {
            return;
        }
        if self.machine.intro_seen || self.menu {
            self.pending_market = false;
            return;
        }
        if self.machine.mem[flight::Z80_WHAT_ON_SCREEN] != flight::Z80_SCREEN_MARKET {
            return;
        }
        self.pending_market = false;
        self.open_market();
    }

    /// Снять нативные экраны, которые могут лежать поверх вида из кабины.
    ///
    /// Карта, закупка и информационные экраны имеют приоритет в
    /// [`crate::state::GameState`], поэтому одного открытого `flight` мало:
    /// пока надстройка активна, кадр по-прежнему рисует её, а не полёт.
    fn close_flight_overlays(&mut self) {
        self.close_hdmap();
        self.shop.close();
        self.close_inventory();
        self.close_status();
        self.close_sysinfo();
        self.close_market();
        self.pending_status = false;
        self.pending_sysinfo = false;
        self.pending_shop = false;
    }

    /// Открыть нативный экран полёта поверх текущего состояния игры.
    fn open_flight(&mut self, dir: flight::ViewDir) {
        self.flight_emulator = false;
        let planet_color = world::current_planet_color(&self.machine.mem);
        self.flight.open(planet_color);
        self.flight.set_view_dir(dir);
        self.close_flight_overlays();
        self.menu = false;
        self.pending_key = None;
        self.pending_flight = None;
        self.pending_launch = false;
    }

    /// Показать нативный вид: уже открытый экран только меняет направление,
    /// чтобы не сбрасывать звёздное поле и начатый переход.
    pub(super) fn show_flight(&mut self, dir: flight::ViewDir) {
        self.flight_emulator = false;
        if self.flight.active {
            self.close_flight_overlays();
            self.flight.set_view_dir(dir);
            self.pending_flight = None;
            self.pending_launch = false;
        } else {
            self.open_flight(dir);
        }
    }

    /// Следить за экраном Z80 под нативным видом и закрывать его, когда игра
    /// уходит с вида из кабины.
    ///
    /// Переходы (вылет/прыжок/стыковка) больше не отдают экран Z80: нативный
    /// вид остаётся открытым и рисует собственную анимацию. Закрывается он
    /// только когда оригинал уходит на другой экран (станция, карта,
    /// инвентарь).
    pub(super) fn follow_flight_screen(&mut self) {
        if !self.flight.active && self.flight.transition_kind().is_none() {
            return;
        }
        // Заставка — это уже не полёт. После гибели корабля оригинал уходит
        // на `loc_739E`, где `WhatOnScreen` снова равен нулю, и без этой
        // проверки нативный вид остался бы поверх заставки.
        if self.machine.intro_seen {
            self.flight.close();
            self.pending_flight = None;
            self.pending_launch = false;
            self.flight_emulator = false;
            return;
        }
        let launch = self.pending_launch;
        self.flight.follow_z80_screen(
            &self.machine.mem,
            self.machine.game_state(),
            launch,
        );
        // Запрос вылета поглощается любым переходом: если Z80 начал прыжок или
        // стыковку, отложенный вылет больше не нужен и не должен влиять на
        // следующий переход.
        if launch && self.flight.in_transition() {
            self.pending_launch = false;
        }
    }

    /// Открыть нативный вид, отложенный до полёта или перехода (см.
    /// `pending_flight`). Если оригинал уже начал вылет/прыжок/стыковку,
    /// рендер включается сразу и проигрывает нативную анимацию.
    pub(super) fn open_pending_flight(&mut self) {
        let Some(dir) = self.pending_flight else {
            return;
        };
        let in_transition = flight::z80_in_transition(&self.machine.mem);
        let in_cockpit = flight::z80_in_cockpit(&self.machine.mem);
        let docked = flight::z80_is_docked(&self.machine.mem);

        // После стыковки Z80 ещё несколько кадров показывает кокпит при
        // IndDanger==0, прежде чем перейти на экран станции. В этом окне
        // клавиша '1' означает вид вперёд, а не вылет; ждём, пока Z80 дойдёт
        // до станционного экрана.
        if self.pending_launch && docked && in_cockpit && !in_transition {
            return;
        }

        if in_cockpit || in_transition {
            if !self.flight.active {
                let launch = self.pending_launch;
                self.open_flight(dir);
                if in_transition {
                    self.flight.start_transition(launch, &self.machine.mem);
                }
            } else {
                self.flight.set_view_dir(dir);
                self.pending_flight = None;
                self.pending_launch = false;
            }
            return;
        }

        // На станции запуск откладывается до готовности Z80: отправляем '1'
        // только когда он уже на станционном экране, но переход ещё не начался.
        if self.pending_launch && docked && !in_transition {
            self.pending_key = matrix_pos(KeyCode::Digit1);
            return;
        }

        // Переход закончился, но полёт так и не начался (например, стыковка
        // привела на станцию): запрос больше не нужен.
        if docked && !self.pending_launch {
            self.pending_flight = None;
        }
    }

    /// В полёте нативный вид — основной интерфейс. Если не открыт ни один
    /// информационный экран, показываем нативный вид кабины и синхронизируем
    /// направление с экраном Z80.
    pub(super) fn ensure_native_flight_in_space(&mut self) {
        // Под `LOADING` Z80 ещё может стоять в кабине, хотя сохранение уже
        // уводит его на станцию. Открытый здесь нативный вид остался бы и
        // после хука: он мешает входу в нативную станцию (не уходит `L`) и
        // заставляет `F1` переключать вид вместо вылета.
        if self.loading
            || self.machine.intro_seen
            || self.station_native
            || self.pending_station_native.is_some()
        {
            return;
        }
        // Запрос вылета должен дождаться `switch_to_flight_on_transition()`:
        // иначе `show_flight()` съест `pending_launch` до старта анимации и
        // переход будет принят за стыковку.
        if self.pending_launch || self.pending_flight.is_some() {
            return;
        }
        if flight::z80_is_docked(&self.machine.mem) {
            return;
        }
        // Во время анимации можно временно скрыть нативный вид клавишей `1`,
        // чтобы увидеть ролик эмулятора.
        if flight::z80_in_transition(&self.machine.mem)
            && !self.flight.active
            && self.flight.transition_kind().is_some()
        {
            return;
        }
        let in_cockpit = flight::z80_in_cockpit(&self.machine.mem);
        let in_transition = flight::z80_in_transition(&self.machine.mem);
        let info_screen = self.hdmap.active
            || self.inventory.is_active()
            || self.status.active
            || self.sysinfo.active
            || self.market.native
            || self.shop.active;
        if !in_cockpit && !in_transition {
            return;
        }
        if !info_screen && !self.flight.active && !self.flight_emulator {
            let dir = match self.machine.mem[flight::Z80_WHAT_ON_SCREEN] {
                1 => flight::ViewDir::Back,
                2 => flight::ViewDir::Left,
                3 => flight::ViewDir::Right,
                _ => flight::ViewDir::Forward,
            };
            self.show_flight(dir);
        }
        // Во время отсчёта Z80 ещё держит вид из кабины, а направление выбирает
        // игрок: синхронизация с `WhatOnScreen` сбросила бы F2-F4 вперёд.
        if self.flight.active
            && !self.flight.in_animation_mode()
            && !self.flight.post_warp_view_held()
            && !flight::z80_in_transition(&self.machine.mem)
        {
            let dir = match self.machine.mem[flight::Z80_WHAT_ON_SCREEN] {
                1 => flight::ViewDir::Back,
                2 => flight::ViewDir::Left,
                3 => flight::ViewDir::Right,
                _ => flight::ViewDir::Forward,
            };
            self.flight.set_view_dir(dir);
        }
    }
}
