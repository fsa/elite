//! Один кадр игры: ввод, эмуляция, звук, отрисовка и показ в окне.

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::Instant;

use winit::window::Window;

use super::{App, Z80_FRAME_TIME};
use crate::cockpit;
use crate::display;
use crate::flight;
use crate::font::ZX_FONT;
use crate::galaxy;
use crate::state::Screen;
use crate::storage;
use crate::ui::menu::{draw_pause_controls_overlay, draw_pause_menu};
use crate::ui::saves::{
    draw_load_list, draw_memory_details, draw_pilot_list, draw_save_choice, draw_save_details,
    draw_save_editor_form, draw_save_prompt,
};
use crate::ui::present::{blit_zx_frame, draw_debug_panel};
use crate::{native, world};

/// Длительность одной фазы наложения солнца и планеты на компасе.
///
/// Отсчёт идёт по настенным часам, а не по кадрам Z80: в паузе эмулятор стоит,
/// а наложение должно продолжать мигать. 250 мс на фазу — полный цикл за
/// полсекунды, как удобно различать глазами; частота не зависит от FPS.
pub(super) const COMPASS_BLINK_MS: u128 = 250;

impl App<'_> {
    /// Сколько фиксированных 50 Гц кадров Z80 накопилось за реальное время.
    ///
    /// Эмулятор привязан к настенным часам, а не к частоте отрисовки. Это
    /// позволяет рендерить чаще 50 Гц и не дёргать игру при пропусках кадров
    /// рендера: Z80 просто догонит накопленное время несколькими шагами.
    pub(super) fn take_emulation_frames(&mut self, now: std::time::Instant) -> u64 {
        let mut dt = now.saturating_duration_since(self.last_tick);
        self.last_tick = now;
        // При паузе/подвисании не копим огромный долг.
        let cap = std::time::Duration::from_millis(100);
        if dt > cap {
            dt = cap;
        }
        self.z80_accum += dt;
        let mut frames = 0u64;
        while self.z80_accum >= Z80_FRAME_TIME {
            self.z80_accum -= Z80_FRAME_TIME;
            frames += 1;
        }
        if self.speed_multiplier > 1 {
            frames = frames.saturating_mul(self.speed_multiplier.into());
        }
        // Не даём одному кадру рендера превращаться в минутный догон.
        frames.min(10)
    }

    /// Синтезировать и отдать звук последнего кадра (эмулятор + эффекты).
    ///
    /// Аудио выдаётся на каждый кадр рендера фиксированным буфером 20 мс,
    /// чтобы вывод не зависал при пропусках/избытке шагов Z80. Если Z80 не
    /// выполнялся, держим текущий уровень бипера.
    fn play_frame_audio(&mut self, run_emulator: bool) {
        // GS-команды, накопленные за шаги Z80, превращаются в нативные звуки.
        // Делаем это до раннего выхода, чтобы очередь не росла без звука.
        for id in self.machine.gs_sound_requests.drain(..) {
            self.sfx.play(crate::sfx::Sfx::Gs(id));
        }
        if self.audio.is_none() && self.wav_samples.is_none() && !self.sfx.is_playing() {
            return;
        }
        self.audio_buf.clear();
        if run_emulator {
            self.machine.render_audio(&mut self.audio_buf);
        } else {
            self.machine.render_audio_hold(&mut self.audio_buf);
        }
        self.sfx.mix(&mut self.audio_buf);
        if let Some(audio) = &self.audio {
            audio.push(&self.audio_buf);
        }
        if let Some(wav) = &mut self.wav_samples {
            wav.extend_from_slice(&self.audio_buf);
        }
    }

    /// Синхронизировать нативный полёт с состоянием Z80 после кадров
    /// эмулятора. Под нативными информационными экранами полёт не рисуется,
    /// но симуляция продолжает жить; кнопки управления при этом в игру не
    /// уходят (см. `App::forward_input`).
    pub(super) fn sync_flight_after_frames(&mut self, frames: u64) {
        let in_space_flight = !self.machine.intro_seen
            && !flight::z80_is_docked(&self.machine.mem)
            && (flight::z80_in_cockpit(&self.machine.mem)
                || flight::z80_in_transition(&self.machine.mem));
        if !self.flight.active && self.flight.transition_kind().is_none() && !in_space_flight {
            return;
        }
        // Под нативными информационными экранами в полёте эмулятор остаётся
        // в режиме кабины и продолжает симуляцию. В этом случае не закрываем
        // нативный полёт по экрану Z80.
        let info_overlay = self.hdmap.active
            || self.inventory.is_active()
            || self.status.active
            || self.sysinfo.active
            || self.market.native
            || self.shop.active;
        if !(info_overlay && in_space_flight) {
            self.follow_flight_screen();
        }
        if self.flight.transition_kind() == Some(flight::TransitionKind::Launch) {
            // Снимок мог быть снят ещё до нажатия `F1`: пока игра стоит на
            // станции, `PrintCompass` успевает обновить его кадром посадки.
            // Сам вылет не возвращается в `PrintCompass` до конца ролика,
            // поэтому такой снимок доживал бы до первого обычного кадра после
            // анимации и подменял бы готовящуюся сцену старой картинкой.
            self.machine.invalidate_game_snapshot();
        }
        if flight::z80_player_dead(&self.machine.mem) {
            // Оригинал блокирует управление, но оставляет последнюю угловую
            // скорость: без этого обломки продолжают ехать в сторону последнего
            // поворота корабля вместо того, чтобы лететь от игрока.
            flight::z80_stop_rotation(&mut self.machine.mem);
        }
        // Флаг J-драйва и подрыв энергобомбы живут меньше одного прохода игры,
        // поэтому ловим их в живой памяти. Всё остальное берём из снимка в конце
        // прохода игры: граница кадра эмулятора может пройти в середине обновления
        // объектов, и прямой опрос памяти перемешал бы старые и новые координаты.
        self.flight.observe_live_fast_scroll(&self.machine.mem);
        self.flight.observe_live_energy_bomb(&self.machine.mem);
        self.flight.sync_from_z80(self.machine.game_state());
        // Отсчёт гиперпрыжка в начале перехода может отсутствовать в снимке
        // сцены (см. `sync_transition_from_live`), поэтому берём его из живой
        // памяти после синхронизации остального состояния.
        self.flight
            .sync_transition_from_live(&self.machine.mem);
        // Повтор текста в этом кадре продлевает показ сообщения.
        self.flight.advance_messages(frames);
        self.flight.sync_game_msg(&mut self.machine.game_msg);
        self.flight.tick(frames as f32 / 50.0);
    }

    /// Индикатор ускорения эмуляции в левом верхнем углу рамки.
    ///
    /// При обычной скорости (`x1`) ничего не рисуется, чтобы не засорять кадр.
    /// Ускорение (`x2` и выше) показывается зелёным шрифтом ПЗУ на всех
    /// экранах: в кокпите, на карте, информационных экранах, заставке и на
    /// экране эмулятора. Позиция считается от внутренней границы главной рамки,
    /// как у отсчёта гиперпрыжка. На экране эмулятора рамка рисует сам Z80 и
    /// проходит ближе к краю кадра, поэтому добавляется ещё одна клетка отступа.
    /// Когда отсчёт активен, индикатор сдвигается на две клетки вправо, чтобы не
    /// перекрывать число.
    pub(super) fn draw_speed_indicator(&mut self) {
        if self.speed_multiplier == 1 {
            return;
        }
        let (w, h) = (self.machine.hd.width as u32, self.machine.hd.height as u32);
        let g = cockpit::panel_geometry(w, h);
        let view = g.view();
        if view.is_empty() {
            return;
        }
        let scale = (h as f32 / 300.0).floor().max(1.0) as usize;
        let extra = if matches!(self.state.screen, Screen::Emulator(_)) {
            8 * scale as i32
        } else {
            0
        };
        let mut x = view.x + 8 * scale as i32 + extra;
        let y = view.y + 8 * scale as i32 + extra;
        if self.jump_countdown_active() {
            x += 16 * scale as i32;
        }
        let text = format!("x{}", self.speed_multiplier);
        self.machine
            .hd
            .draw_text(ZX_FONT, x, y, &text, cockpit::DANGER_GREEN, scale);
    }

    /// Показывается ли сейчас отсчёт гиперпрыжка в левом верхнем углу.
    ///
    /// Условия те же, что в `draw_jump_countdown`; индикатору множителя нужно
    /// знать их, чтобы не наложиться на число в той же строке.
    fn jump_countdown_active(&self) -> bool {
        let raw = self
            .machine
            .mem
            .get(flight::Z80_JUMP_COUNTDOWN)
            .copied()
            .unwrap_or(0);
        raw != 0
            && !self.machine.intro_seen
            && !flight::z80_is_docked(&self.machine.mem)
            && flight::z80_in_transition(&self.machine.mem)
    }

    /// Полукруг индикатора опасности в правом верхнем углу вспомогательного
    /// экрана (не вид из кабины). В оригинале он есть только в полёте: на
    /// станции индикатор погашен.
    fn draw_danger_half(&mut self) {
        if self.state.is_docked() {
            return;
        }
        let mem = &self.machine.mem;
        let (w, h) = (self.machine.hd.width as u32, self.machine.hd.height as u32);
        let margin = cockpit::panel_geometry(w, h).margin;
        cockpit::draw_danger_half(&mut self.machine.hd, mem, margin, cockpit::LINE);
    }

    /// Отсчёт гиперпрыжка в левом верхнем углу нативного информационного экрана.
    ///
    /// В виде из кабины число рисует сам `flight::render`. Под нативными
    /// экранами ZX-кадр с родным отсчётом не показан, поэтому здесь выводится
    /// только то же число в той же клетке у левой и верхней рамок. Пункт
    /// назначения и подпись вида остаются только в кабине.
    pub(super) fn draw_jump_countdown(&mut self) {
        if !self.jump_countdown_active() {
            return;
        }
        let raw = self
            .machine
            .mem
            .get(flight::Z80_JUMP_COUNTDOWN)
            .copied()
            .unwrap_or(0);
        let (w, h) = (self.machine.hd.width as u32, self.machine.hd.height as u32);
        let g = cockpit::panel_geometry(w, h);
        let scale = (h as f32 / 300.0).floor().max(1.0) as usize;
        let frame = cockpit::LINE.max(1);
        let text = flight::countdown_number(raw).to_string();
        self.machine.hd.draw_text(
            ZX_FONT,
            g.margin + frame + 8 * scale as i32,
            g.margin + frame + 8 * scale as i32,
            &text,
            flight::countdown_color(),
            scale,
        );
    }

    /// Шаг плавного перемещения курсора карты по удерживаемым клавишам
    /// направления с постепенным наращиванием скорости.
    pub(super) fn advance_hdmap_cursor(&mut self) {
        if self.hdmap.active
            && !self.menu
            && !self.docked.is_active()
            && !self.hdmap.is_searching()
        {
            let left = self.kempston[1] || self.matrix[7][3];
            let right = self.kempston[0] || self.matrix[7][2];
            let up = self.kempston[3] || self.matrix[1][1];
            let down = self.kempston[2] || self.matrix[0][2];
            let dx_dir = (if right { 1.0 } else { 0.0 }) - (if left { 1.0 } else { 0.0 });
            let dy_dir = (if down { 1.0 } else { 0.0 }) - (if up { 1.0 } else { 0.0 });
            if dx_dir != 0.0 || dy_dir != 0.0 {
                if self.hdmap_move_speed <= 0.0 {
                    self.hdmap_move_speed = 0.25;
                } else {
                    self.hdmap_move_speed = (self.hdmap_move_speed + 0.06).min(2.0);
                }
                self.hdmap_move_rem_x += dx_dir * self.hdmap_move_speed;
                self.hdmap_move_rem_y += dy_dir * self.hdmap_move_speed;
                let dx = self.hdmap_move_rem_x.trunc() as i32;
                let dy = self.hdmap_move_rem_y.trunc() as i32;
                if dx != 0 || dy != 0 {
                    self.hdmap_move_rem_x -= dx as f32;
                    self.hdmap_move_rem_y -= dy as f32;
                    self.hdmap.move_by(dx, dy);
                    self.sync_hdmap_target();
                }
            } else {
                self.hdmap_move_speed = 0.0;
                self.hdmap_move_rem_x = 0.0;
                self.hdmap_move_rem_y = 0.0;
            }
        } else {
            self.hdmap_move_speed = 0.0;
            self.hdmap_move_rem_x = 0.0;
            self.hdmap_move_rem_y = 0.0;
        }
    }

    /// На заставке нативные альтернативы и захват сообщений не нужны.
    /// Редактор сохранений закрывается только здесь: в игре его открывает
    /// `Alt+E` или кнопка, и сбрасывать флаг каждый кадр нельзя.
    pub(super) fn sync_intro_state(&mut self) {
        if !self.machine.intro_seen {
            return;
        }
        if self.market.native {
            self.market.disable();
        }
        self.close_intro_screens();
        self.save_editor_open = false;
        self.save_editor_form = None;
    }

    /// Один кадр: ввод, эмуляция, звук, отрисовка и показ.
    ///
    /// Выбор того, что отображается, определяется централизованным
    /// состоянием игры ([`GameState`]).
    pub(super) fn frame(&mut self) {
        let Some(window) = self.window.clone() else {
            return;
        };

        self.sync_intro_state();

        // original может дойти до диалога 3-й миссии ещё до шага эмуляции в
        // этом кадре (после предыдущего `run_frames`). Сеанс нужно открыть до
        // `maybe_enter_native_station()`, иначе вход в нативную станцию вызовет
        // `close_all_native()` и снимет только что показанный экран.
        if self.market_mission.is_none()
            && self.mission3_session.is_none()
            && self.war_session.is_none()
        {
            if let Some(message) = self.poll_z80_mission3_message() {
                self.start_z80_mission3_session(message);
            }
        }
        // Предложение Cobra Mk IV original печатает после миссионных проверок и
        // тоже ждёт клавишу в `sub_E1F7`. Сеанс открываем до заморозки станции.
        if self.market_mission.is_none()
            && self.mission3_session.is_none()
            && self.mission_prompt.is_none()
            && self.mission_complete_prompt.is_none()
            && self.cobra_offer_session.is_none()
            && self.war_session.is_none()
        {
            if let Some(message) = self.poll_z80_cobra_offer() {
                self.start_z80_cobra_offer_session(message);
            }
        }
        // Захват корабля пиратами/таргонами original печатает в том же цикле
        // ожидания и ждёт клавишу. Нативный `Game Over` должен появиться до
        // заморозки станции, иначе `close_all_native()` снимет его.
        if self.market_mission.is_none()
            && self.mission3_session.is_none()
            && self.mission_prompt.is_none()
            && self.mission_complete_prompt.is_none()
            && self.cobra_offer_session.is_none()
            && self.capture_session.is_none()
            && self.war_session.is_none()
        {
            if let Some(message) = self.poll_z80_capture() {
                self.start_z80_capture_session(message);
            }
        }
        // Военные сообщения `GoMissionWar` original показывает первыми в
        // `sub_5FA1` и тоже ждёт клавишу в `sub_E1F7`.
        if self.market_mission.is_none()
            && self.mission3_session.is_none()
            && self.mission_prompt.is_none()
            && self.mission_complete_prompt.is_none()
            && self.cobra_offer_session.is_none()
            && self.capture_session.is_none()
            && self.war_session.is_none()
        {
            if let Some(message) = self.poll_z80_war() {
                self.start_z80_war_session(message);
            }
        }

        // Станция по умолчанию принадлежит нативным экранам: как только игра
        // пристыковалась и управление не отдано эмулятору явно, замораживаем
        // Z80 и открываем нативную страницу капитана.
        self.maybe_enter_native_station();
        self.ensure_native_flight_in_space();
        // Текущее состояние до шага кадра — от него зависит ввод, эмуляция
        // и перехват сообщений.
        self.sync_state();
        // Заглушка `DOCKED` живёт примерно секунду, затем экран возвращается
        // к тому, что был открыт до неё. Во время паузы время игры стоит.
        if !self.pause_active {
            self.docked.expire(Instant::now());
        }
        let capture = matches!(self.state.screen, Screen::Flight | Screen::Animation(_))
            && !self.state.menu
            && !self.save_editor_open;
        self.machine.game_msg.set_capture(capture);

        let size = window.inner_size();
        let layout = self.zx_layout(size.width, size.height);
        let (game_w, game_h) = self.game_size(size.width, size.height);
        let is_alt_screen = self.station_native
            || self.pending_station_native.is_some()
            || self.docked.is_active()
            || self.loading
            || self.save_editor_open
            || !matches!(self.state.screen, Screen::Emulator(_));

        // HD-слой нативного рендера очищается каждый кадр.
        if is_alt_screen {
            self.machine.hd.resize(game_w as usize, game_h as usize);
            self.machine.hd.clear(display::TRANSPARENT);
        } else {
            self.machine.hd.resize(layout.w as usize, layout.h as usize);
            self.machine.hd.clear(display::TRANSPARENT);
        }

        let z80_frames = self.take_emulation_frames(std::time::Instant::now());

        // Шаг эмуляции и перенос ввода.
        let emulator_ran = self.run_frame_simulation(z80_frames);
        // Служебная обработка после шага.
        self.after_frame_step(emulator_ran);
        // Отрисовка нативного слоя и диалогов.
        self.draw_frame(game_w, game_h);

        self.present(&window, &layout);
    }

    /// Шаг эмуляции и перенос ввода: зависит от текущего экрана. В нативном
    /// режиме станции эмулятор стоит на экране капитана и не исполняется, все
    /// данные уже доступны нативным экранам. Возвращает `true`, если Z80 сделал
    /// шаг в этом кадре.
    fn run_frame_simulation(&mut self, z80_frames: u64) -> bool {
        let mut emulator_ran = false;
        if self.pause_active {
            // Z80 не исполняется и не получает ввод: экран заморожен, а
            // сервисные клавиши уже разобраны в `key_event`.
            self.machine.release_all_keys();
            self.machine.release_joystick();
            self.pending_key = None;
            self.play_frame_audio(false);
        } else if self.save_editor_open {
            self.machine.release_all_keys();
            self.machine.release_joystick();
            self.pending_key = None;
            self.play_frame_audio(false);
        } else if self.war_session.is_some() {
            // Военное сообщение `GoMissionWar`: пока экран на месте, Z80 стоит
            // в цикле ожидания; ответ подставляется в его чтение клавиши.
            let ran = self.step_war_session(z80_frames);
            emulator_ran = ran;
            self.play_frame_audio(ran);
        } else if self.capture_session.is_some() {
            // Захват корабля: пока `Game Over` на экране, Z80 стоит; после
            // подтверждения original получает Enter и уходит в интро.
            let ran = self.step_capture_session(z80_frames);
            emulator_ran = ran;
            self.play_frame_audio(ran);
        } else if self.mission3_session.is_some() {
            // Диалог 3-й миссии original начал сам (обычно после стыковки).
            let ran = self.step_mission3_session(z80_frames);
            emulator_ran = ran;
            self.play_frame_audio(ran);
        } else if self.cobra_offer_session.is_some() {
            // Предложение Cobra Mk IV: пока вопрос на экране, Z80 стоит;
            // ответ подставляется в его цикл чтения клавиши.
            let ran = self.step_cobra_offer_session(z80_frames);
            emulator_ran = ran;
            self.play_frame_audio(ran);
        } else if self.market_mission.is_some() {
            // Нативный рынок на несколько кадров отдаёт Z80 клавишу `2`/`3`.
            // Пока original показывает запрос миссии, эмулятор снова стоит:
            // ответ `Y/N` приходит из нативного диалога. После сдачи окно уже
            // показано, но Z80 продолжает печатать благодарность, поэтому
            // сеанс идёт первым.
            let ran = self.step_market_mission(z80_frames);
            emulator_ran = ran;
            self.play_frame_audio(ran);
        } else if self.mission_complete_prompt.is_some() {
            // Окно сдачи без активного сеанса: Z80 стоит на экране капитана,
            // ввод в игру не уходит.
            self.machine.release_all_keys();
            self.machine.release_joystick();
            self.pending_key = None;
            self.play_frame_audio(false);
        } else if self.station_native {
            if !self.state.menu && z80_frames > 0 {
                self.machine.release_all_keys();
                self.machine.release_joystick();
                let had_pending = self.pending_key.is_some();
                if had_pending {
                    self.forward_pending_key();
                }
                self.machine.run_frames(z80_frames);
                emulator_ran = true;
                if had_pending {
                    self.switch_to_flight_on_transition();
                    self.open_pending_flight();
                }
                self.play_frame_audio(true);
            } else {
                self.machine.release_all_keys();
                self.machine.release_joystick();
                self.pending_key = None;
                self.play_frame_audio(false);
            }
        // Под заглушками `DOCKED`/`LOADING` эмулятор продолжает работать, но
        // не получает нажатий клавиш, а нативные экраны под ними не меняются.
        // Во время загрузки этот прогон нужен, чтобы Z80 дошёл до хука.
        } else if self.docked.is_active() || self.loading {
            self.machine.release_all_keys();
            self.machine.release_joystick();
            self.pending_key = None;
            if !self.state.menu && z80_frames > 0 {
                self.machine.run_frames(z80_frames);
                emulator_ran = true;
                self.play_frame_audio(true);
            }
        } else {
            // Ввод переносим в Z80 только вместе с шагом эмуляции: кадр
            // рендера без накопленного кадра не должен забирать одноразовую
            // клавишу (`pending_key`) до того, как её увидит игра.
            match self.state.screen {
                Screen::GalacticMap => {
                    if !self.state.menu {
                        if z80_frames > 0 {
                            let in_flight = !self.state.intro
                                && self.state.location == crate::state::Location::Space;
                            if self.pending_station_native.is_some() {
                                self.forward_input();
                            } else if self.pending_key.is_some() {
                                self.forward_pending_key();
                            } else if in_flight {
                                self.apply_input();
                            } else {
                                self.machine.release_all_keys();
                                self.machine.release_joystick();
                            }
                            self.machine.run_frames(z80_frames);
                            emulator_ran = true;
                            self.switch_to_flight_on_transition();
                            self.open_pending_flight();
                            self.open_pending_status();
                            self.open_pending_sysinfo();
                            self.open_pending_market();
                            self.sync_flight_after_frames(z80_frames);
                            self.play_frame_audio(true);
                        }
                    } else {
                        self.machine.release_all_keys();
                        self.machine.release_joystick();
                    }
                }
                Screen::EquipShop => {
                    if !self.state.menu {
                        if z80_frames > 0 {
                            if self.pending_station_native.is_some() {
                                self.forward_input();
                            } else if self.pending_key.is_some() {
                                // Отложенная клавиша уходит в Z80 только в кадре
                                // с шагом эмуляции, иначе игра её не заметит.
                                self.forward_pending_key();
                            } else {
                                self.machine.release_all_keys();
                                self.machine.release_joystick();
                            }
                            self.machine.run_frames(z80_frames);
                            emulator_ran = true;
                            self.switch_to_flight_on_transition();
                            self.open_pending_flight();
                            self.follow_native_screens();
                            self.sync_flight_after_frames(z80_frames);
                            self.play_frame_audio(true);
                        }
                    } else {
                        self.machine.release_all_keys();
                        self.machine.release_joystick();
                    }
                }
                Screen::Inventory => {
                    if !self.state.menu {
                        if z80_frames > 0 {
                            // Из эмулятора экран открывается, только когда
                            // оригинал уже на своём инвентаре; перед заморозкой
                            // станции он должен получить `Enter`.
                            if self.pending_station_native.is_some() {
                                self.forward_input();
                            } else {
                                self.apply_input();
                            }
                            self.machine.run_frames(z80_frames);
                            emulator_ran = true;
                            self.switch_to_flight_on_transition();
                            self.open_pending_flight();
                            self.follow_native_screens();
                            if self.machine.save_requested {
                                self.machine.save_requested = false;
                                self.open_save_prompt();
                            }
                            self.sync_flight_after_frames(z80_frames);
                            self.play_frame_audio(true);
                        }
                    } else {
                        self.machine.release_all_keys();
                        self.machine.release_joystick();
                    }
                }
                Screen::PilotStatus | Screen::PlanetInfo | Screen::Market => {
                    if !self.state.menu && z80_frames > 0 {
                        self.apply_input();
                        self.machine.run_frames(z80_frames);
                        emulator_ran = true;
                        self.switch_to_flight_on_transition();
                        self.open_pending_status();
                        self.open_pending_sysinfo();
                        self.open_pending_market();
                        self.open_pending_shop();
                        self.open_pending_flight();
                        self.follow_native_screens();
                        if self.machine.save_requested {
                            self.machine.save_requested = false;
                            self.open_save_prompt();
                        }
                        self.sync_flight_after_frames(z80_frames);
                        self.play_frame_audio(true);
                    } else {
                        self.machine.release_all_keys();
                        self.machine.release_joystick();
                    }
                }
                Screen::Flight | Screen::Animation(_) => {
                    if !self.state.menu && z80_frames > 0 {
                        self.forward_input();
                        self.machine.run_frames(z80_frames);
                        emulator_ran = true;
                        self.switch_to_flight_on_transition();
                        self.open_pending_flight();
                        self.sync_flight_after_frames(z80_frames);
                        self.play_frame_audio(true);
                    } else {
                        self.machine.release_all_keys();
                        self.machine.release_joystick();
                    }
                }
                Screen::Intro => {
                    self.splash.tick();
                    self.machine.release_all_keys();
                    self.machine.release_joystick();
                    if !self.state.menu && z80_frames > 0 {
                        self.machine.run_frames(z80_frames);
                        emulator_ran = true;
                        self.open_pending_status();
                    }
                }
                Screen::Emulator(_) => {
                    if !self.state.menu && z80_frames > 0 {
                        self.apply_input();
                        self.machine.run_frames(z80_frames);
                        emulator_ran = true;
                        self.switch_to_flight_on_transition();
                        self.open_pending_status();
                        self.open_pending_sysinfo();
                        self.open_pending_market();
                        self.open_pending_shop();
                        self.open_pending_flight();
                        self.follow_native_screens();
                        if self.machine.save_requested {
                            self.machine.save_requested = false;
                            self.open_save_prompt();
                        }
                        self.play_frame_audio(true);
                    } else {
                        self.machine.release_all_keys();
                        self.machine.release_joystick();
                    }
                }
            }
        }
        emulator_ran
    }

    /// Служебная обработка после шага эмуляции: перехват диалогов миссий,
    /// заморозка станции, снимки стыковки, одноразовые хуки старта, блокировка
    /// ролика, обновление состояния перед отрисовкой.
    fn after_frame_step(&mut self, emulator_ran: bool) {
        // Original может сам дойти до диалога 3-й миссии во время стыковки или
        // прыжка. Сеанс должен появиться до возможной заморозки на станции.
        if self.market_mission.is_none()
            && self.mission3_session.is_none()
            && self.war_session.is_none()
        {
            if let Some(message) = self.poll_z80_mission3_message() {
                self.start_z80_mission3_session(message);
            }
        }
        if self.market_mission.is_none()
            && self.mission3_session.is_none()
            && self.mission_prompt.is_none()
            && self.mission_complete_prompt.is_none()
            && self.cobra_offer_session.is_none()
            && self.war_session.is_none()
        {
            if let Some(message) = self.poll_z80_cobra_offer() {
                self.start_z80_cobra_offer_session(message);
            }
        }
        // Захват корабля пиратами/таргонами original печатает в том же цикле
        // ожидания и ждёт клавишу. Нативный `Game Over` должен появиться до
        // заморозки станции, иначе `close_all_native()` снимет его.
        if self.market_mission.is_none()
            && self.mission3_session.is_none()
            && self.mission_prompt.is_none()
            && self.mission_complete_prompt.is_none()
            && self.cobra_offer_session.is_none()
            && self.capture_session.is_none()
            && self.war_session.is_none()
        {
            if let Some(message) = self.poll_z80_capture() {
                self.start_z80_capture_session(message);
            }
        }
        // Военные сообщения `GoMissionWar` original показывает первыми в
        // `sub_5FA1` и тоже ждёт клавишу в `sub_E1F7`. Сеанс открываем до
        // заморозки станции, иначе `close_all_native()` снимет экран.
        if self.market_mission.is_none()
            && self.mission3_session.is_none()
            && self.mission_prompt.is_none()
            && self.mission_complete_prompt.is_none()
            && self.cobra_offer_session.is_none()
            && self.capture_session.is_none()
            && self.war_session.is_none()
        {
            if let Some(message) = self.poll_z80_war() {
                self.start_z80_war_session(message);
            }
        }

        // `L` был выставлен в матрицу на этом кадре: пора заморозить Z80 и
        // передать управление нативному экрану станции.
        if emulator_ran {
            self.finish_pending_station_native();
            self.track_jump_countdown();
        }
        self.sync_docking_snapshot();

        // Хуки старта одноразовые: как только Z80 вошёл в игру, повторное
        // нажатие `Space` на вернувшейся заставке должно ставить их заново.
        // Выход в эмулятор с титра тоже одноразовый: новая заставка начинается
        // с нативного рендера.
        if !self.machine.intro_seen {
            self.start_requested = false;
            self.splash_emulator = false;
        }
        // Переход закончился — блокировка родного ролика больше не нужна.
        self.sync_emulator_transition_lock();
        self.sync_loading_overlay();

        self.mouse_wheel_up = false;
        self.mouse_wheel_down = false;
        self.machine.render_rgba(&mut self.buf);

        // Состояние могло измениться за шаг кадра (открытие/закрытие экранов,
        // новая стыковка). После него снова проверяем станционный режим.
        self.maybe_enter_native_station();
        self.ensure_native_flight_in_space();
        self.sync_state();

        self.advance_hdmap_cursor();
    }

    /// Отрисовка кадра: заглушки `LOADING`/`DOCKED`, нативные экраны,
    /// индикаторы, пауза, экран сохранения и диалоги миссий.
    fn draw_frame(&mut self, game_w: u32, game_h: u32) {
        // Отрисовка зависит от текущего экрана. Заглушки `LOADING` и `DOCKED`
        // временно перекрывают экран, который был открыт до них.
        if self.loading {
            crate::ui::message::draw(&mut self.machine.hd, ZX_FONT, "LOADING");
            if self.state.menu && self.save_screen.is_none() {
                draw_pause_menu(&mut self.machine.hd, ZX_FONT, self.menu_sel, self.machine.intro_seen);
            }
        } else if self.docked.is_active() {
            self.docked.draw(&mut self.machine.hd, ZX_FONT);
            if self.state.menu && self.save_screen.is_none() {
                draw_pause_menu(&mut self.machine.hd, ZX_FONT, self.menu_sel, self.machine.intro_seen);
            }
        } else {
            match self.state.screen {
                Screen::GalacticMap => {
                    self.hdmap.draw(&mut self.machine.hd, ZX_FONT);
                    self.draw_danger_half();
                    self.draw_jump_countdown();
                    if self.state.menu && self.save_screen.is_none() {
                        draw_pause_menu(&mut self.machine.hd, ZX_FONT, self.menu_sel, self.machine.intro_seen);
                    }
                }
                Screen::Flight | Screen::Animation(_) => {
                    let g = cockpit::panel_geometry(game_w, game_h);
                    // Фильтр вида включается только в миссии Nova. Попадание
                    // лазера красит рамки, но не окрашивает содержимое окна.
                    let nova_active = self.missions.nova_active();
                    let cockpit_color = self.flight.cockpit_color(nova_active);
                    self.flight
                        .set_view_tint(nova_active.then_some(cockpit::DANGER_COLOR));
                    self.flight.draw(&mut self.machine.hd, &g, ZX_FONT);
                    let values = {
                        // Панель читает тот же снимок прохода, что и flight:
                        // иначе индикаторы и 3D-сцена показывают разные моменты.
                        let mut values = cockpit::KLADOV_COCKPIT.read(self.machine.game_state());
                        values.blink = (self.machine.frames / 16) % 2 == 0;
                        if values.in_free_space {
                            // Межсистемный компас: используем старый источник —
                            // указатель компаса (`compass.x/y`), рассчитанный игрой.
                            // Он двигается по кольцу при вращении, как до изменений.
                            // Для осей карты сохраняем только знак (на случай отладки/тестов).
                            values.compass_map_x = values.compass.x.signum();
                            values.compass_map_y = if values.compass.y > 0 {
                                -1 // север (вверх по карте)
                            } else if values.compass.y < 0 {
                                1 // юг (вниз по карте)
                            } else {
                                0
                            };
                        }
                        // Мигание только при реальном наложении двух маркеров
                        // (как солнце/планета). В межпланетном пространстве это
                        // те же два направления, но нарисованные буквами.
                        // Phase ticks always; drawing applies it only when markers overlap.
                        values.compass_blink_phase =
                            (self.visual_phase_start.elapsed().as_millis() / COMPASS_BLINK_MS) % 2 == 0;
                        if matches!(
                            self.flight.transition_kind(),
                            Some(crate::flight::TransitionKind::Launch)
                        ) {
                            values.radar = cockpit::RadarContacts::empty();
                            values.compass = cockpit::Compass::centered();
                            values.compass_planet = cockpit::CompassCircle::hidden();
                            values.compass_station = cockpit::CompassCircle::hidden();
                            values.compass_sun = cockpit::CompassCircle::hidden();
                        }
                        values
                    };
                    let style = cockpit::CockpitStyle {
                        line: cockpit_color,
                        panel_line: self.flight.cockpit_panel_color(),
                        bar: self.flight.cockpit_bar_color(),
                    };
                    self.cockpit.draw_with_geom_views(
                        &mut self.machine.hd,
                        &g,
                        ZX_FONT,
                        style,
                        &values,
                        self.radar_view,
                        self.compass_view,
                    );
                    if self.state.menu && self.save_screen.is_none() {
                        draw_pause_menu(
                            &mut self.machine.hd,
                            ZX_FONT,
                            self.menu_sel,
                            self.machine.intro_seen,
                        );
                    }
                }
                Screen::EquipShop => {
                    self.shop
                        .draw(&mut self.machine.hd, ZX_FONT, &self.machine.mem);
                    self.draw_danger_half();
                    self.draw_jump_countdown();
                    if self.state.menu && self.save_screen.is_none() {
                        draw_pause_menu(&mut self.machine.hd, ZX_FONT, self.menu_sel, self.machine.intro_seen);
                    }
                }
                Screen::Inventory => {
                    self.inventory
                        .open(&self.machine.mem, crate::status::KLADOV_STATUS.pilot);
                    self.inventory.draw(&mut self.machine.hd, ZX_FONT);
                    self.draw_danger_half();
                    self.draw_jump_countdown();
                    if self.state.menu && self.save_screen.is_none() {
                        draw_pause_menu(
                            &mut self.machine.hd,
                            ZX_FONT,
                            self.menu_sel,
                            self.machine.intro_seen,
                        );
                    }
                }
                Screen::PilotStatus => {
                    self.status.open(&self.machine.mem, crate::status::KLADOV_STATUS);
                    self.status.draw(&mut self.machine.hd, ZX_FONT);
                    self.draw_danger_half();
                    self.draw_jump_countdown();
                    if self.state.menu && self.save_screen.is_none() {
                        draw_pause_menu(
                            &mut self.machine.hd,
                            ZX_FONT,
                            self.menu_sel,
                            self.machine.intro_seen,
                        );
                    }
                }
                Screen::PlanetInfo => {
                    self.sysinfo.refresh(&self.machine.mem, galaxy::KLADOV_GALAXY);
                    self.sysinfo.draw(&mut self.machine.hd, ZX_FONT);
                    self.draw_danger_half();
                    self.draw_jump_countdown();
                    if self.state.menu && self.save_screen.is_none() {
                        draw_pause_menu(
                            &mut self.machine.hd,
                            ZX_FONT,
                            self.menu_sel,
                            self.machine.intro_seen,
                        );
                    }
                }
                Screen::Market => {
                    self.market.refresh(
                        &self.machine.mem,
                        crate::market::KLADOV_MARKET,
                        self.state.is_docked(),
                        &self.state.system,
                    );
                    self.market.draw(&mut self.machine.hd, ZX_FONT);
                    self.draw_danger_half();
                    self.draw_jump_countdown();
                    if self.state.menu && self.save_screen.is_none() {
                        draw_pause_menu(&mut self.machine.hd, ZX_FONT, self.menu_sel, self.machine.intro_seen);
                    }
                }
                Screen::Intro => {
                    let g = cockpit::panel_geometry(game_w, game_h);
                    self.splash.draw_in(&mut self.machine.hd, ZX_FONT, &g);
                    self.cockpit.draw_with_geom(
                        &mut self.machine.hd,
                        &g,
                        ZX_FONT,
                        cockpit::CockpitStyle::NORMAL,
                        &self.splash_values,
                    );
                    if self.state.menu && self.save_screen.is_none() {
                        draw_pause_menu(
                            &mut self.machine.hd,
                            ZX_FONT,
                            self.menu_sel,
                            self.machine.intro_seen,
                        );
                    }
                }
                Screen::Emulator(_) => {
                    if self.state.menu && self.save_screen.is_none() {
                        draw_pause_menu(
                            &mut self.machine.hd,
                            ZX_FONT,
                            self.menu_sel,
                            self.machine.intro_seen,
                        );
                    }
                }
            }
        }
        self.draw_speed_indicator();
        // В паузе поверх замороженного кадра показывается только короткая
        // надпись по центру; сам кадр и нативный слой остаются на месте.
        if self.pause_active {
            let toggles = self.pause_toggle_snapshot();
            draw_pause_controls_overlay(&mut self.machine.hd, ZX_FONT, toggles);
        }

        // Экран сохранения/загрузки — самый верхний слой: кадр под ним уже
        // нарисован, но Z80 заморожен, поэтому его содержимое не мешает
        // работе с каталогом.
        if let Some(screen) = self.save_screen.clone() {
            match screen {
                storage::SaveScreen::Save(prompt) => {
                    draw_save_prompt(&mut self.machine.hd, &prompt)
                }
                storage::SaveScreen::Load(list) => draw_load_list(&mut self.machine.hd, &list),
                storage::SaveScreen::SaveChoice(list) => {
                    draw_save_choice(&mut self.machine.hd, &list)
                }
                storage::SaveScreen::LoadPilots(pilots) => {
                    draw_pilot_list(&mut self.machine.hd, &pilots)
                }
                storage::SaveScreen::Details(details) => {
                    draw_save_details(&mut self.machine.hd, &details)
                }
            }
        }

        // Экран Alt+E: живые данные блока командира из памяти эмулятора,
        // оформленные как детали сохранения с подвижным указателем.
        if self.save_editor_open {
            let layout = world::save_layout_kladov();
            let save = native::commander_block(&self.machine, layout);
            let rows = crate::ui::saves::details_rows(save);
            let header = [
                format!("Name: {}", storage::name_from_block(save)),
                format!("Source: Emulator Memory 0x{:04X}", layout.pilot_name),
                format!("Block: {} bytes", layout.commander_len),
            ];
            draw_memory_details(
                &mut self.machine.hd,
                &header,
                &rows,
                self.save_editor_scroll,
                self.save_editor_sel,
            );
            if let Some(form) = &self.save_editor_form {
                draw_save_editor_form(
                    &mut self.machine.hd,
                    &form.label,
                    &form.input,
                    form.hint(),
                );
            }
        }

        // Диалоги 3-й миссии original: вопрос и Jammer — фиолетовый/красный,
        // завершение — синий. Логика и флаги остаются в Z80.
        if let Some(prompt) = self.mission3_prompt {
            // Original генерирует имя из `PilotGalaxyData0`: это фиксированная
            // система галактики, не текущая и не выбранная на карте цель.
            crate::ui::mission::draw_mission3(
                &mut self.machine.hd,
                prompt,
                &self.state.mission_planet,
                &self.mission3_honour,
            );
        }
        // Вопрос о покупке Cobra Mk IV original печатает без цветной заливки:
        // белый текст на чёрном экране внутри обычной рамки.
        if let Some(prompt) = self.cobra_offer_prompt {
            crate::ui::mission::draw_cobra_offer(&mut self.machine.hd, prompt.accept);
        }
        // Захват корабля: нативный `Game Over` с текстом original.
        if let Some(prompt) = self.capture_prompt {
            crate::ui::mission::draw_capture(
                &mut self.machine.hd,
                prompt.thargoid,
                prompt.galaxy,
            );
        }
        // Военное сообщение `GoMissionWar`: вопрос или повышение в звании.
        if let Some(prompt) = self.war_prompt {
            crate::ui::mission::draw_war(
                &mut self.machine.hd,
                prompt,
                &self.state.mission_planet,
            );
        }
        // Синее сообщение сдачи original показывается поверх страницы captain.
        if let Some(prompt) = self.mission_complete_prompt {
            crate::ui::mission::draw_completion(&mut self.machine.hd, prompt.thanks);
        }
        // Диалог миссии — самый верхний слой: под ним остаётся экран original.
        if let Some(prompt) = self.mission_prompt {
            crate::ui::mission::draw_prompt(&mut self.machine.hd, prompt.accept, prompt.marines);
        }
    }

    /// Показать кадр: ZX-кадр 256x192 целым множителем `l.scale` по центру
    /// окна (letterbox), поверх — непрозрачные пиксели HD-слоя.
    fn present(&mut self, window: &Rc<Window>, l: &display::Layout) {
        let size = window.inner_size();
        let (w, h) = (size.width, size.height);
        if w == 0 || h == 0 {
            return;
        }
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        if surface
            .resize(NonZeroU32::new(w).unwrap(), NonZeroU32::new(h).unwrap())
            .is_err()
        {
            return;
        }
        let src = &self.buf;
        let Ok(mut out) = surface.buffer_mut() else {
            return;
        };
        let (ow, oh) = (w as usize, h as usize);
        // Фон окна — чёрные поля вокруг области 4:3.
        out.fill(0);
        // Альтернативный/нативный экран (включая заставку и нативный полёт)
        // показывается вместо ZX-кадра; сырой эмуляторный экран — с наложением
        // HD-слоя поверх масштабированного ZX-кадра.
        match self.state.screen {
            Screen::Emulator(_)
                if !self.station_native && !self.docked.is_active() && !self.loading =>
            {
                blit_zx_frame(src, &mut out, ow, oh, l);
                self.machine.hd.composite_onto(
                    &mut out,
                    ow,
                    oh,
                    l.x as usize,
                    l.y as usize,
                );
            }
            _ => {
                self.machine.hd.composite_onto(&mut out, ow, oh, 0, 0);
            }
        }
        // Режим отладки: справа — кадр эмулятора 1:1, кнопки режима и
        // сводка/дамп блока сохранения.
        if self.debug_panel {
            let layout = world::save_layout_kladov();
            let save = native::commander_block(&self.machine, layout);
            // Кнопка редактора — только в игре: `intro_seen` взведён на заставке.
            draw_debug_panel(src, &mut out, ow, oh, save, self.debug_view, !self.machine.intro_seen);
        }
        window.pre_present_notify();
        let _ = out.present();
    }
}
