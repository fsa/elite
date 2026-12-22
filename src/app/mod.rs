//! Оконное приложение на winit: окно, кадр, ввод и нативные экраны.
//!
//! В игре показывается полный ZX-кадр 256x192 (вид из кабины и родная
//! растровая панель оригинала) целым множителем по центру окна (см.
//! [`crate::display::layout`]), поверх — HD-слой
//! [`Spectrum::hd`](crate::machine::Spectrum).
//! Нативный кокпит (`src/cockpit.rs`) рисуется на заставке и на экране
//! полёта. Отдельные нативные экраны занимают окно целиком.
//!
//! Клавиши читаются как `physical_key` (позиция клавиши), поэтому активная
//! раскладка (в частности русская) на управление не влияет.

use std::process::exit;
use std::rc::Rc;
use std::time::{Duration, Instant};

use softbuffer::{Context, Surface};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::window::Window;

use crate::audio::{self, Audio};
use crate::cli::Options;
use crate::cockpit;
use crate::display;
use crate::docked;
use crate::equip;
use crate::flight;
use crate::galaxy;
use crate::hdmap;
use crate::inventory;
use crate::machine::Spectrum;
use crate::market;
use crate::mission;
use crate::sfx;
use crate::splash;
use crate::state::{Animation, GameState, Location, OriginalScreen, Screen};
use crate::storage;
use crate::status;
use crate::sysinfo;
use crate::ui::present::{DebugView, SRC_H, SRC_W};
use crate::world;

mod frame;
mod input;
mod pause;
pub(crate) mod pause_controls;
mod screens;
#[cfg(test)]
mod tests;
mod window;


/// Нативный экран, выбранный перед передачей управления эмулятору.
///
/// Кнопка `` ` `` возвращает именно его, а не всегда страницу капитана. В
/// карте и полёте запоминаются также масштаб и направление, чтобы возврат не
/// сбрасывал выбранный вид.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HandoffScreen {
    /// Нативный титр заставки.
    Intro,
    /// Экран капитана: на станции он ещё и замораживает Z80.
    Status,
    /// Вид из кабины с запомненным направлением.
    Flight(flight::ViewDir),
    /// Карта с запомненным масштабом.
    Map(hdmap::MapMode),
    /// Закупка оборудования.
    Shop,
    /// Инвентарь.
    Inventory,
    /// Информация о планете.
    SysInfo,
    /// Экран цен.
    Market,
}

/// Причина отложенного входа в нативный режим станции. Перед заморозкой Z80
/// должен получить `L`, чтобы оригинал вышел из режима покупки.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StationNativePending {
    /// Обычный вход после старта/стыковки: закрыть экраны и открыть капитана.
    Docked,
    /// Игрок открыл нативный экран из эмулятора: открытый экран сохраняем.
    Screen,
}

/// Фаза короткого сеанса, в котором нативный рынок даёт оригиналу выполнить
/// миссионные проверки клавишами `2`/`3`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarketMissionStep {
    /// Отправить `2`/`3` в матрицу Z80.
    Press,
    /// Ждать, пока original дойдёт до запроса `Y/N` (`sub_E1F7`).
    WaitPrompt,
    /// Запрос начался: Z80 стоит в цикле ожидания, показан нативный диалог.
    Prompt,
    /// Ответ принят в диалоге: отдать original `Y`/`N` на следующем кадре.
    Answer,
    /// Original уже принял сдачу, окно показано без последней строки: Z80
    /// ещё печатает благодарность и должен продолжить работу.
    WaitThanks,
    /// Original показал синее сообщение сдачи и ждёт клавишу.
    Thanks,
    /// Окно благодарности закрыто: отдать original `Enter`.
    AnswerThanks,
    /// Ждать выхода original в инвентарь (`WhatOnScreen = 0x0C`).
    WaitInventory,
}

/// Сеанс выдачи/сдачи первой миссии из нативного рынка.
#[derive(Clone, Copy)]
struct MarketMission {
    buy: bool,
    step: MarketMissionStep,
    /// Ответ нативного диалога: `true` — `Y`.
    accept: bool,
    frames: u16,
    /// Сколько раз продажа уже отправляла `3`. После загрузки станция ещё
    /// инициализируется, и первый импульс может не дойти до цикла рынка.
    attempts: u8,
    /// На момент начала сеанса в трюме были беженцы. Когда original снимет
    /// бит 5, сдача принята: окно благодарности показывается сразу, ещё до
    /// печати последней строки.
    refugees: bool,
}

/// Нативный диалог `Y/N`, показанный поверх оригинального экрана миссии.
#[derive(Clone, Copy)]
struct MissionPrompt {
    /// Что сейчас выбрано: `true` — `Y`.
    accept: bool,
    /// Ранг определяет текст original: беженцы или десант.
    marines: bool,
}

/// Синее окно original после доставки пассажиров: «You Have Saved Our Lives!».
/// Нативный слой показывает его по `Y` на странице commander.
#[derive(Clone, Copy)]
struct MissionCompletePrompt {
    /// Original уже напечатал вторую строку «Thank You, Commander!».
    thanks: bool,
    /// Игрок подтвердил окно до появления второй строки: закрыть сеанс, как
    /// только original дойдёт до своего цикла ожидания.
    dismiss_requested: bool,
}

/// Фаза короткого сеанса 3-й миссии. Логика и запись флагов остаются в Z80;
/// нативный слой только показывает свои экраны и подставляет клавишу.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mission3Step {
    /// Нативный вопрос `Y/N`, Z80 стоит в `sub_E1F7`.
    Prompt,
    /// Ответ передан original: ждём его следующий диалог или отказ.
    AwaitBriefing,
    /// Брифинг/поздравление на экране, Z80 стоит.
    Message,
    /// Enter принят: вернуть клавишу original и снять перехват.
    Dismiss,
}

#[derive(Clone, Copy)]
struct Mission3Session {
    step: Mission3Step,
    accept: bool,
    /// `Y/N` уже отдан original: повтор закрыл бы следующий цикл ожидания.
    answer_sent: bool,
    /// Защита от застревания, если original не дошёл до следующего ожидания.
    wait_frames: u16,
}

/// Нативный экран поверх диалога 3-й миссии original.
#[derive(Clone, Copy)]
pub(crate) enum Mission3Prompt {
    Offer { accept: bool },
    Briefing,
    Complete,
}

/// Фаза сеанса предложения Cobra Mk IV. Original сам печатает экран и ждёт
/// `Y/N`; нативный слой только показывает вопрос и подставляет ответ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CobraOfferStep {
    /// Вопрос на экране, Z80 стоит в `sub_E1F7`.
    Prompt,
    /// Ответ принят: отдать original `Y`/`N` и снять перехват.
    Answer,
}

#[derive(Clone, Copy)]
struct CobraOfferSession {
    step: CobraOfferStep,
    /// `true` — `Y`, `false` — `N`.
    accept: bool,
}

/// Нативный вопрос о покупке Cobra Mk IV поверх экрана original.
#[derive(Clone, Copy)]
pub(crate) struct CobraOfferPrompt {
    pub(crate) accept: bool,
}

/// Фаза сеанса захвата корабля. Original уже напечатал сообщение и ждёт
/// клавишу в `loc_D114`; нативный слой показывает экран `Game Over`, а после
/// подтверждения отдаёт клавишу original, чтобы тот ушёл в интро/демо.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CaptureStep {
    /// Экран `Game Over` на месте, Z80 стоит в цикле ожидания.
    Message,
    /// Игрок подтвердил: отдать Enter и дождаться выхода original в интро.
    Dismiss,
}

#[derive(Clone, Copy)]
struct CaptureSession {
    step: CaptureStep,
    /// Enter уже отдан в цикл ожидания `sub_E1F7`.
    answer_sent: bool,
    /// Защита от застревания, если original не дошёл до интро.
    wait_frames: u16,
}

/// Нативный экран `Game Over` с текстом захвата.
#[derive(Clone, Copy)]
pub(crate) struct CapturePrompt {
    pub(crate) thargoid: bool,
    /// Номер галактики так, как его печатает original (с единицы).
    pub(crate) galaxy: u8,
}

/// Фаза сеанса военных сообщений `GoMissionWar`. Original уже напечатал экран и
/// ждёт клавишу в `sub_E1F7`; нативный слой показывает свой экран и подставляет
/// ответ. Записи флагов делает original.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WarStep {
    /// Вопрос об участии `Y/N`: Z80 стоит в цикле ожидания.
    Prompt,
    /// Информационное сообщение: Z80 стоит, Enter закрывает экран.
    Message,
    /// Ответ `Y/N` отдан original: ждём следующее сообщение (`0xAD` после `Y`).
    AwaitNext,
    /// Enter передан original: снять сеанс.
    Dismiss,
}

#[derive(Clone, Copy)]
struct WarSession {
    step: WarStep,
    /// `true` — `Y`, `false` — `N`.
    accept: bool,
    /// Ответ уже отдан в цикл ожидания `sub_E1F7`.
    answer_sent: bool,
    /// Защита от застревания, если следующего сообщения не будет.
    wait_frames: u16,
}

/// Нативный экран военного сообщения поверх ожидания original.
#[derive(Clone, Copy)]
pub(crate) enum WarPrompt {
    /// Вопрос об участии в войне.
    Offer { accept: bool },
    /// Подтверждение участия, повышение в звании или демобилизация. `token` —
    /// номер сообщения `PrintMessage2` (`0xAD`, `0xB5..0xB8`).
    Message { token: u8 },
}

/// Частота кадров ZX Spectrum: 50 кадров в секунду (кадр каждые 20 мс).
const Z80_FRAME_TIME: Duration = Duration::from_micros(1_000_000 / 50);
/// Целевая частота отображения. Держим 50 Гц, чтобы 1 кадр рендера = 1 кадр
/// Z80/звука и форма бипера сохранялась по тактам CPU.
const DISPLAY_FRAME_TIME: Duration = Duration::from_micros(1_000_000 / 50);
/// Минимальный и максимальный множитель скорости эмуляции Z80.
///
/// `x1` — обычная скорость. Значения больше `1` ускоряют только эмуляцию;
/// отрисовка и звук идут обычным темпом кадра, но за кадр выполняется больше
/// шагов Z80.
const SPEED_MULTIPLIER_MIN: u32 = 1;
const SPEED_MULTIPLIER_MAX: u32 = 10;
/// Запустить оконный режим и крутить цикл событий до выхода.
pub(crate) fn run(machine: Spectrum, opts: &Options) {
    let event_loop = match EventLoop::new() {
        Ok(el) => el,
        Err(e) => {
            eprintln!("cannot create event loop: {e}");
            exit(1);
        }
    };
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App::new(machine, opts);
    let result = event_loop.run_app(&mut app);
    app.finish();
    if let Err(e) = result {
        eprintln!("event loop error: {e}");
        exit(1);
    }
}

/// Состояние окна и нативных экранов.
struct App<'a> {
    machine: Spectrum,
    opts: &'a Options,
    audio: Option<Audio>,
    audio_buf: Vec<i16>,
    wav_samples: Option<Vec<i16>>,
    sfx: sfx::SfxPlayer,
    /// Полноэкранный экран сохранения/загрузки. Пока он открыт, `menu` тоже
    /// взведён: Z80 заморожен, а кадр рисует именно этот экран.
    save_screen: Option<storage::SaveScreen>,
    /// Символ из текстового события клавиатуры (ввод имени/комментария).
    /// Физические клавиши A-Z обрабатываются и без него, но пунктуация и
    /// регистр приходят именно отсюда.
    input_char: Option<char>,
    /// Централизованное состояние игры (место игрока, текущий экран, меню).
    /// Нативные компоненты читают его вместо прямых обращений к эмулятору.
    state: GameState,
    /// Компонент миссий: признак Nova и сообщения маркета. Нативные экраны
    /// читают только его, не разбирая биты original сами.
    missions: mission::Missions,
    /// Открыто ли меню паузы (Esc) — игра не выполняется.
    menu: bool,
    /// Отдельная нативная карта галактики (F6) — заменяет экран игры.
    hdmap: hdmap::Map,
    /// Значение `WhatOnScreen` до открытия карты, чтобы вернуть его при
    /// закрытии. Пока карта открыта, игра работает как `SHORT RANGE CHART`.
    hdmap_screen: Option<u8>,
    /// Текущая скорость перемещения курсора карты (единиц поля за кадр).
    hdmap_move_speed: f32,
    /// Дробный остаток смещения курсора карты по горизонтали.
    hdmap_move_rem_x: f32,
    /// Дробный остаток смещения курсора карты по вертикали.
    hdmap_move_rem_y: f32,
    /// Нативный экран закупки оборудования (F5) — заменяет экран игры.
    shop: equip::Shop,
    /// Вид радара в нативном кокпите: зеркало режима, включённого в эмуляторе.
    /// Клик по радару его не меняет — переключает только `L` в паузе Кладова.
    radar_view: cockpit::RadarView,
    /// Режим круглого компаса: обычный указатель или дополнительный режим.
    /// Переключается кликом по правому верхнему кружку панели и `C` в паузе.
    compass_view: cockpit::CompassView,
    /// Начало отсчёта фазы наложения солнца и планеты на компасе. Идёт по
    /// настенным часам, а не по кадрам Z80: в паузе эмулятор стоит, а фаза
    /// должна продолжать мигать, и её частота не должна зависеть от FPS.
    visual_phase_start: Instant,
    /// Нативный экран инвентаря (Enter) — альтернатива экрану `0x0C`.
    inventory: inventory::Inventory,
    /// Нативный экран статуса пилота (F9) — альтернатива экрану `L`.
    status: status::Status,
    /// После кадра эмулятора открыть нативный экран статуса: сначала игра
    /// должна обработать `L` и перейти в режим показа капитана.
    pending_status: bool,
    /// `Space` на заставке уже поставил одноразовые хуки старта. Повторные
    /// нажатия до выхода эмулятора в игру не должны ставить их заново.
    start_requested: bool,
    /// Нативный экран информации о планете (F7) — альтернатива экрану `P`.
    sysinfo: sysinfo::SysInfo,
    /// После кадра эмулятора открыть нативный экран информации о планете:
    /// сначала игра должна обработать `P` и заполнить поля планеты.
    pending_sysinfo: bool,
    /// Экран информации о планете открыт по ПКМ с карты: повторный ПКМ
    /// возвращает на карту в прежнем состоянии.
    sysinfo_from_map: bool,
    /// Нативный режим станции: эмулятор заморожен, ввод и данные полностью
    /// принадлежат нативным экранам. Этот режим включается сразу после
    /// старта игры и после возврата на станцию, пока игрок не нажмёт
    /// `Backquote` — единственную клавишу передачи управления эмулятору.
    station_native: bool,
    /// Признак того, что на станции управление передано эмулятору. Держится до
    /// вылета/новой стыковки или до открытия нативного экрана по `F`-клавише.
    station_emulator: bool,
    /// Вход в нативный режим станции отложен до обработки `L` эмулятором.
    pending_station_native: Option<StationNativePending>,
    /// Пауза Кладова: Z80 заморожен, сервисные клавиши меняют его настройки,
    /// пока `Space` не вернёт игру в обычный режим.
    pause_active: bool,
    /// Экран-заглушка `DOCKED`, который на станции заменяет ответ эмулятора
    /// на `G`/`H` и показывается примерно секунду.
    docked: docked::Docked,
    /// Полноэкранная заглушка `LOADING` на время перехода загрузки в игру.
    /// Без неё на старте с файлом загрузки виден вращающийся корабль интро.
    loading: bool,
    /// Нативный (альтернативный) показ экрана цен на станции (`K`).
    market: market::Market,
    /// После кадра эмулятора открыть нативный экран цен: сначала игра
    /// должна обработать `K` и перейти в режим рынка.
    pending_market: bool,
    /// Идёт короткий сеанс миссионных проверок original из нативного рынка.
    market_mission: Option<MarketMission>,
    /// Нативный диалог `Y/N` поверх экрана миссии Z80.
    mission_prompt: Option<MissionPrompt>,
    /// Сообщение об успешной сдаче первой миссии (синее окно original).
    mission_complete_prompt: Option<MissionCompletePrompt>,
    /// Сеанс диалога 3-й миссии, который original начал сам после стыковки.
    mission3_session: Option<Mission3Session>,
    /// Экран 3-й миссии поверх ожидания клавиши original.
    mission3_prompt: Option<Mission3Prompt>,
    /// Генератор почётного имени (`DescrPlanetData` и `0xD885`). Семя —
    /// данные последней показанной планеты, как в original.
    honour: galaxy::Honour,
    /// Имя, сгенерированное для открытого окна завершения 3-й миссии.
    mission3_honour: String,
    /// Сеанс предложения Cobra Mk IV после посадки.
    cobra_offer_session: Option<CobraOfferSession>,
    /// Нативный вопрос о покупке Cobra Mk IV.
    cobra_offer_prompt: Option<CobraOfferPrompt>,
    /// Сеанс захвата корабля после посадки: нативный `Game Over`.
    capture_session: Option<CaptureSession>,
    /// Нативный экран `Game Over` с текстом захвата.
    capture_prompt: Option<CapturePrompt>,
    /// Сеанс военного сообщения (`GoMissionWar`) после посадки.
    war_session: Option<WarSession>,
    /// Нативный экран войны: вопрос об участии или сообщение о звании.
    war_prompt: Option<WarPrompt>,
    /// Экран полёта (F1) — нативный рендер по данным Z80. Пока он активен,
    /// окно занимает вид из кабины и нативная приборная панель; эмулятор
    /// продолжает работать и задаёт мир, поэтому ввод идёт в игру.
    flight: flight::Flight,
    /// Экран станции был активен в предыдущем кадре. Переход на него сбрасывает
    /// снимок сцены: иначе он хранил бы состояние до посадки и подсовывал его
    /// рендеру после следующего вылета.
    was_at_station: bool,
    /// Нативная заставка (титульный экран): пока игра на интро, окно занимает
    /// нативный рендер (`splash`). Кнопка ` может временно показать родное
    /// интро эмулятора.
    splash: splash::Splash,
    /// После выхода с заставки по ` показан экран эмулятора. Повторный `
    /// возвращает нативный титр, не прерывая интро Z80.
    splash_emulator: bool,
    /// ` нажата во время нативной анимации перехода: родной ролик должен
    /// остаться на экране до конца вместо повторного открытия F1.
    emulator_transition_lock: bool,
    /// Нативный экран, который показывался до передачи управления эмулятору.
    /// По повторному `` ` `` он открывается снова.
    handoff_screen: Option<HandoffScreen>,
    /// Нативный кокпит (приборная панель) — рисуется в нижней части окна
    /// поверх ZX-кадра, растянут на всю ширину (16:10).
    cockpit: cockpit::Cockpit,
    /// Показания панели на заставке: пока случайные, но стабильные между
    /// кадрами, чтобы шкалы не мерцали.
    splash_values: cockpit::CockpitValues,
    /// Выбранный пункт меню паузы (0 — продолжить, 1 — сохранить, 2 — загрузить,
    /// 3 — выйти). Стрелки двигают выбор, Enter подтверждает.
    menu_sel: usize,
    /// Признак выхода из игры.
    quit: bool,
    buf: Vec<u32>,
    window: Option<Rc<Window>>,
    context: Option<Context<Rc<Window>>>,
    surface: Option<Surface<Rc<Window>, Rc<Window>>>,
    /// Состояние ZX-матрицы (полуряд, бит) — обновляется событиями клавиш.
    matrix: [[bool; 5]; 8],
    /// Нажатие игровой клавиши, которым был закрыт нативный экран: один кадр
    /// принудительно подаётся в эмулятор, даже если клавишу уже отпустили.
    pending_key: Option<(usize, u8)>,
    /// После кадра эмулятора открыть нативный экран закупки. Нужно для `F5`:
    /// сначала оригинал должен перейти в режим `4` (equip), и только потом
    /// нативный экран встаёт на паузу.
    pending_shop: bool,
    /// Отсчёт гиперпрыжка был замечен в памяти Z80 в текущем переходе.
    /// Позволяет отличить прыжок от стыковки после того, как счётчик обнулился:
    /// в этот момент `JumpDocking` у обоих переходов одинаков.
    saw_jump_countdown: bool,
    /// Нативный вид, который нужно включить, как только Z80 окажется в
    /// полёте или начнёт переход. Нужен для `F1` на станции и во время
    /// прыжка/стыковки.
    pending_flight: Option<flight::ViewDir>,
    /// Запрос пришёл с `F1` на станции: открыть нативный вид сразу с
    /// анимацией вылета, а не ждать, пока Z80 закончит переход.
    pending_launch: bool,
    /// В полёте пользователь явно выбрал показ экрана эмулятора вместо
    /// нативного вида кабины. Автооткрытие нативного вида при этом
    /// подавляется до явного возврата по `F1`-`F4`.
    flight_emulator: bool,
    /// Состояние джойстика Kempston (4 направления, без кнопки огня).
    kempston: [bool; 4],
    ctrl: bool,
    /// Зажата ли Alt (для переключения полного экрана по Alt+Enter).
    alt: bool,
    /// Физически удерживается левая/правая клавиша Alt.
    /// Нужен отдельно от модификаторов: на Windows правый Alt (AltGr) может
    /// не выставлять ALT-модификатор, но события клавиши всё равно приходят.
    alt_physical: bool,
    /// Последнее состояние ALT-модификатора от оконной системы.
    alt_mod: bool,
    /// Множитель эмуляции Z80: во сколько раз больше кадров Z80 выполняется за
    /// один кадр показа. На отрисовку это не влияет.
    speed_multiplier: u32,
    /// Последнее значение множителя больше x1 для переключения по `Alt+X`.
    /// Пока пользователь не задавал ускорение, остаётся `x1` и `Alt+X` ничего
    /// не делает.
    speed_toggle_value: u32,
    /// Показывать ли отладочную полосу справа. При старте повторяет
    /// `--debug`, дальше переключается по `Alt+D`.
    debug_panel: bool,
    /// Что показывать под миниатюрой в отладочной полосе. По умолчанию —
    /// сокращённая сводка; дамп всех байтов включается второй кнопкой.
    debug_view: DebugView,
    /// Открыт ли полноэкранный редактор сейва.
    save_editor_open: bool,
    /// Выбранное поле в редакторе сейва (0..6): 0=NAME,1=CASH,2=FUEL,3=MISSILES,4=LEGAL,5=BAY,6=FRONT.
    save_editor_sel: usize,
    /// Режим ввода числа в редакторе.
    save_editor_editing: bool,
    /// Буфер ввода числа.
    save_editor_input: String,
    /// Режим ввода имени.
    save_editor_name_editing: bool,
    /// Буфер ввода имени.
    save_editor_name_input: String,
    /// Курсор в HEX-редакторе (индекс байта).
    save_editor_hex_cursor: usize,
    /// Режим ввода HEX-байта (2 символа).
    save_editor_hex_editing: bool,
    /// Буфер ввода HEX.
    save_editor_hex_input: String,
    /// Позиция указателя в координатах окна — для кнопок отладочной полосы.
    cursor_x: f64,
    cursor_y: f64,
    /// Видимость системного курсора. В полноэкранном режиме он прячется через
    /// несколько секунд без движения мыши и возвращается при первом движении.
    cursor_visible: bool,
    /// Момент последнего события мыши — для тайм-аута курсора.
    last_mouse_activity: Instant,
    /// Зажатие ПКМ на карте: точка нажатия. Короткий клик открывает информацию
    /// о системе, длительное удержание с движением — перетаскивает карту.
    map_right_press: Option<(f64, f64)>,
    /// Идёт ли перетаскивание карты правой кнопкой.
    map_dragging: bool,
    /// Последняя позиция мыши при перетаскивании карты.
    map_drag_last: Option<(f64, f64)>,
    /// Позиция мыши в координатах экрана игры (0..255, 0..191)
    mouse_x: i32,
    mouse_y: i32,
    mouse_left: bool,
    mouse_right: bool,
    mouse_wheel_up: bool,
    mouse_wheel_down: bool,
    next_frame: Instant,
    /// Накопитель реального времени для фиксированных шагов Z80 (50 Гц).
    z80_accum: Duration,
    last_tick: Instant,
}

impl<'a> App<'a> {
    pub(crate) fn new(machine: Spectrum, opts: &'a Options) -> Self {
        let radar_view = flight::z80_radar_view(&machine.mem);
        // Хук стартовой загрузки уже поставлен: титр не нужен, сразу показываем
        // кадр эмулятора. Значение берём до перемещения `machine` в структуру.
        let splash_emulator = machine.load_requested;
        let loading = machine.load_requested;
        // Снапшот может сразу быть пристыкованным; это не новая посадка.
        let was_at_station = flight::z80_is_docked(&machine.mem)
            && !flight::z80_in_cockpit(&machine.mem);
        let mut app = Self {
            state: GameState::default(),
            missions: mission::Missions::default(),
            machine,
            opts,
            audio: audio::start_output(opts.mute),
            audio_buf: Vec::new(),
            wav_samples: opts.wav.as_ref().map(|_| Vec::new()),
            sfx: sfx::SfxPlayer::new(),
            save_screen: None,
            input_char: None,
            menu: false,
            hdmap: hdmap::Map::new(),
            hdmap_screen: None,
            hdmap_move_speed: 0.0,
            hdmap_move_rem_x: 0.0,
            hdmap_move_rem_y: 0.0,
            shop: equip::Shop::new(),
            radar_view,
            compass_view: cockpit::CompassView::Pointer,
            visual_phase_start: Instant::now(),
            inventory: inventory::Inventory::new(),
            status: status::Status::new(),
            pending_status: false,
            start_requested: false,
            sysinfo: sysinfo::SysInfo::new(),
            pending_sysinfo: false,
            sysinfo_from_map: false,
            station_native: false,
            station_emulator: false,
            pending_station_native: None,
            pause_active: false,
            docked: docked::Docked::new(),
            loading,
            market: market::Market::new(),
            pending_market: false,
            market_mission: None,
            mission_prompt: None,
            mission_complete_prompt: None,
            mission3_session: None,
            mission3_prompt: None,
            honour: galaxy::Honour::default(),
            mission3_honour: String::new(),
            cobra_offer_session: None,
            cobra_offer_prompt: None,
            capture_session: None,
            capture_prompt: None,
            war_session: None,
            war_prompt: None,
            flight: flight::Flight::with_debug(opts.debug),
            was_at_station,
            splash: splash::Splash::with_debug(opts.debug),
            splash_emulator,
            emulator_transition_lock: false,
            handoff_screen: None,
            cockpit: cockpit::Cockpit::new(),
            splash_values: cockpit::CockpitValues::for_splash(),
            menu_sel: 0,
            quit: false,
            buf: vec![0u32; SRC_W * SRC_H],
            window: None,
            context: None,
            surface: None,
            matrix: [[false; 5]; 8],
            pending_key: None,
            pending_shop: false,
            saw_jump_countdown: false,
            pending_flight: None,
            pending_launch: false,
            flight_emulator: false,
            kempston: [false; 4],
            ctrl: false,
            alt: false,
            alt_physical: false,
            alt_mod: false,
            speed_multiplier: SPEED_MULTIPLIER_MIN,
            speed_toggle_value: SPEED_MULTIPLIER_MIN,
            debug_panel: opts.debug,
            debug_view: DebugView::default(),
            save_editor_open: false,
            save_editor_sel: 0,
            save_editor_editing: false,
            save_editor_input: String::new(),
            save_editor_name_editing: false,
            save_editor_name_input: String::new(),
            save_editor_hex_cursor: 0,
            save_editor_hex_editing: false,
            save_editor_hex_input: String::new(),
            cursor_x: 0.0,
            cursor_y: 0.0,
            cursor_visible: true,
            last_mouse_activity: Instant::now(),
            map_right_press: None,
            map_dragging: false,
            map_drag_last: None,
            mouse_x: -1,
            mouse_y: -1,
            mouse_left: false,
            mouse_right: false,
            mouse_wheel_up: false,
            mouse_wheel_down: false,
            next_frame: Instant::now(),
            z80_accum: Duration::ZERO,
            last_tick: Instant::now(),
        };
        // Снапшот может сразу быть пристыкованным. Это не переход из
        // эмулятора, а начальное состояние, поэтому `L` не посылаем.
        app.enter_native_station();
        app.sync_state();
        app
    }

    fn make_save_prompt(&self) -> storage::SavePrompt {
        let name = {
            let layout = world::save_layout_kladov();
            storage::name_from_block(crate::native::commander_block(&self.machine, layout))
        };
        storage::SavePrompt {
            name,
            comment: storage::sanitize_comment(&self.state.system),
            field: storage::PromptField::Name,
            status: String::new(),
        }
    }

    /// Открыть экран сохранения: если есть записи, сверху стоит новый слот,
    /// ниже — существующие для перезаписи; иначе сразу форма нового.
    pub(super) fn open_save_prompt(&mut self) {
        let entries = match storage::read_entries() {
            Ok(mut entries) => {
                storage::sorted_for_table(&mut entries);
                entries
            }
            Err(_) => Vec::new(),
        };
        self.save_screen = Some(if entries.is_empty() {
            storage::SaveScreen::Save(self.make_save_prompt())
        } else {
            storage::SaveScreen::SaveChoice(storage::LoadList {
                entries,
                sel: 0,
                status: String::new(),
                confirm_delete: false,
                confirm_overwrite: false,
                pilot_name: None,
            })
        });
        self.menu = true;
        self.menu_sel = 0;
        self.input_char = None;
    }

    /// Открыть выбор пилота (первый уровень загрузки), свежие записи сверху.
    pub(super) fn open_load_list(&mut self) {
        let (groups, status) = match storage::read_entries() {
            Ok(mut entries) => {
                storage::sorted_for_table(&mut entries);
                let groups = storage::group_by_pilot(entries);
                let status = if groups.is_empty() {
                    "NO SAVES YET".to_string()
                } else {
                    String::new()
                };
                (groups, status)
            }
            Err(_) => (Vec::new(), "ERROR: CANNOT READ CATALOG".to_string()),
        };
        self.save_screen = Some(storage::SaveScreen::LoadPilots(storage::PilotList {
            groups,
            sel: 0,
            status,
        }));
        self.menu = true;
        self.menu_sel = 0;
        self.input_char = None;
    }

    /// Закрыть экран сохранения/загрузки и снять модальную заморозку Z80.
    pub(super) fn close_save_screen(&mut self) {
        self.save_screen = None;
        self.menu = false;
        self.input_char = None;
    }

    /// Размер игровой области окна. Пока видна отладочная полоса, справа
    /// остаётся [`display::DEBUG_W`] пикселей.
    pub(super) fn game_size(&self, win_w: u32, win_h: u32) -> (u32, u32) {
        display::game_area(win_w, win_h, self.debug_panel)
    }

    /// Раскладка ZX-кадра: пока видна отладочная полоса, кадр сдвинут влево,
    /// чтобы не заходить под неё.
    pub(super) fn zx_layout(&self, win_w: u32, win_h: u32) -> display::Layout {
        display::layout_for(win_w, win_h, self.debug_panel)
    }

    /// Записать накопленный звук в WAV (если запрошено `--wav`).
    pub(crate) fn finish(&mut self) {
        if let (Some(path), Some(samples)) = (&self.opts.wav, &self.wav_samples) {
            audio::write_wav(path, samples, audio::SAMPLE_RATE);
        }
    }

    /// Текущее централизованное состояние игры.
    #[allow(dead_code)]
    pub(super) fn game_state(&self) -> &GameState {
        &self.state
    }

    /// Сбросить снимок сцены в момент посадки на станцию.
    ///
    /// Пока игра стоит на странице капитана, старый снимок не обновляется.
    /// Без сброса нативный вылет брал бы из него картинку до посадки вместо
    /// живой памяти, которую игра обновляет в первом же проходе после вылета.
    pub(super) fn sync_docking_snapshot(&mut self) {
        // `IndDanger == 0` держится и в кабине до ухода на страницу капитана,
        // поэтому за посадку считаем только экран станции. На холодном старте
        // экран кабины, так что старый снимок зря не сбрасывается.
        let at_station = flight::z80_is_docked(&self.machine.mem)
            && !flight::z80_in_cockpit(&self.machine.mem);
        if at_station && !self.was_at_station {
            self.machine.invalidate_game_snapshot();
        }
        self.was_at_station = at_station;
    }

    /// Обновить централизованное состояние из эмулятора и активных нативных экранов.
    ///
    /// Вызов должен происходить после всех шагов кадра, меняющих состояние
    /// (эмуляция, открытие/закрытие экранов), чтобы отрисовка опиралась на
    /// актуальный снимок.
    pub(super) fn sync_state(&mut self) {
        let intro = self.machine.intro_seen;
        let emu_screen = self
            .machine
            .mem
            .get(flight::Z80_WHAT_ON_SCREEN)
            .copied()
            .unwrap_or(0);
        let location = if flight::z80_is_docked(&self.machine.mem) {
            Location::Station
        } else {
            Location::Space
        };

        // Показывается ли нативная альтернатива экранов эмулятора (те же
        // режимы Z80, но отрисованные нативно). Это зеркалирует условия,
        // по которым кадр выбирает, что рисовать.
        let show_inventory = self.inventory.is_active() && !intro;
        let show_status = self.status.active && !intro;
        let show_sysinfo = self.sysinfo.active && !intro;
        let show_market = self.market.native && !intro;

        let screen = if intro && !self.splash_emulator {
            Screen::Intro
        } else if self.hdmap.active {
            Screen::GalacticMap
        } else if self.shop.active {
            Screen::EquipShop
        } else if show_inventory {
            Screen::Inventory
        } else if show_status {
            Screen::PilotStatus
        } else if show_sysinfo {
            Screen::PlanetInfo
        } else if show_market {
            Screen::Market
        } else if self.flight.active {
            match self.flight.transition_kind() {
                Some(flight::TransitionKind::Launch) => Screen::Animation(Animation::Launch),
                Some(flight::TransitionKind::Hyperspace) => {
                    Screen::Animation(Animation::Hyperspace)
                }
                Some(flight::TransitionKind::Docking) => Screen::Animation(Animation::Docking),
                None => Screen::Flight,
            }
        } else {
            Screen::Emulator(OriginalScreen::from_what_on_screen(emu_screen))
        };

        // В режиме эмулятора экран данных планеты рисует original и сам
        // заполняет `DescrPlanetData` (`loc_EE8C`). Подхватываем его состояние,
        // чтобы нативное сообщение о завершении 3-й миссии напечатало то же
        // почётное имя. Нативный экран F7 заполняет семя при открытии.
        if !show_sysinfo && emu_screen == flight::Z80_SCREEN_INFO_PLANET {
            self.honour = galaxy::Honour::from_state(world::descr_planet_data(&self.machine.mem));
        }

        self.state = GameState {
            location,
            screen,
            menu: self.menu || self.save_screen.is_some(),
            intro,
            emu_screen,
            system: world::current_system_name(&self.machine.mem),
            planet: world::selected_planet_name(&self.machine.mem),
            mission_planet: world::mission_planet_name(&self.machine.mem),
            // Миссии читаются из снимка в конце прохода `GameMain`, а не из
            // живой памяти в середине кадра: нативный слой не привязан к Z80.
            missions: crate::state::MissionInfo::from_memory(self.machine.game_state()),
        };
        // Компонент миссий читает тот же снимок: сообщения и красный кокпит
        // не зависят от фазы кадра Z80.
        self.missions.update(self.machine.game_state());
        // Нативный радар — только зеркало включённого в эмуляторе режима.
        self.radar_view = flight::z80_radar_view(&self.machine.mem);
    }
}

