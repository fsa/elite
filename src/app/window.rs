//! Жизненный цикл окна winit и события ввода.

use std::process::exit;
use std::rc::Rc;
use std::time::{Duration, Instant};

use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use super::{App, DISPLAY_FRAME_TIME};
use crate::cockpit;
use crate::display;
use crate::flight;
use crate::state::Screen;
use crate::ui::present::{SRC_H, SRC_W, debug_button_at, save_editor_button_at};
use crate::{native, world};

/// Через сколько времени без движения мыши прячем курсор в полном экране.
const CURSOR_IDLE: Duration = Duration::from_secs(3);

impl App<'_> {
    /// Любое событие мыши возвращает курсор и отсчитывает тайм-аут заново.
    pub(super) fn note_mouse_activity(&mut self) {
        self.last_mouse_activity = Instant::now();
        if !self.cursor_visible {
            if let Some(w) = &self.window {
                w.set_cursor_visible(true);
            }
            self.cursor_visible = true;
        }
    }

    /// Идёт ли анимация перехода, а не только отсчёт гиперпрыжка. В это время
    /// игровой ввод, в том числе мышь, не должен влиять на игру.
    fn in_transition_animation(&self) -> bool {
        !self.machine.intro_seen
            && (flight::z80_in_transition_animation(&self.machine.mem)
                || self.flight.in_animation_mode())
    }

    /// Спрятать курсор в полном экране после паузы; в обычном окне он всегда
    /// остаётся видимым.
    fn update_cursor_visibility(&mut self) {
        let Some(w) = &self.window else {
            return;
        };
        let hide = cursor_hidden_by_idle(w.fullscreen().is_some(), self.last_mouse_activity.elapsed());
        if hide == !self.cursor_visible {
            return;
        }
        w.set_cursor_visible(!hide);
        self.cursor_visible = !hide;
    }

    /// Клик по кружку компаса переключает нативный режим цель/«планета + солнце».
    ///
    /// Это только состояние приложения: в Z80 не уходит никакой ключ, поэтому
    /// режим компаса в эмуляторе не меняется. Клик поглощается, чтобы он не
    /// стал выстрелом. Вид радара, наоборот, берётся из эмулятора и кликом не
    /// переключается.
    pub(super) fn toggle_compass_at(&mut self, x: i32, y: i32, win_w: u32, win_h: u32) -> bool {
        if self.menu
            || self.docked.is_active()
            || !matches!(self.state.screen, Screen::Flight | Screen::Animation(_))
        {
            return false;
        }
        let (game_w, game_h) = self.game_size(win_w, win_h);
        if x < 0 || y < 0 || x >= game_w as i32 || y >= game_h as i32 {
            return false;
        }
        let geom = cockpit::panel_geometry(game_w, game_h);
        if !cockpit::compass_hit(&geom, x, y) {
            return false;
        }
        self.compass_view = match self.compass_view {
            cockpit::CompassView::Pointer => cockpit::CompassView::Bodies,
            cockpit::CompassView::Bodies => cockpit::CompassView::Pointer,
        };
        true
    }

    /// Клик по экрану памяти командира (Alt+E): ЛКМ перемещает указатель
    /// на строку под курсором. Пока открыта форма редактирования, клики по списку
    /// поглощаются без смены выбора. Возвращает `true`, если экран поглотил клик.
    pub(super) fn click_memory_details(&mut self, button: MouseButton, pressed: bool) -> bool {
        if !self.save_editor_open {
            return false;
        }
        if self.save_editor_form.is_some() {
            return true;
        }
        if button == MouseButton::Left && pressed {
            let offset = if self.debug_panel {
                display::DEBUG_W as f64
            } else {
                0.0
            };
            let layout = world::save_layout_kladov();
            let save = native::commander_block(&self.machine, layout);
            let rows = crate::ui::saves::details_rows(save);
            if let Some(row) = crate::ui::saves::memory_details_row_at(
                &self.machine.hd,
                (self.cursor_x - offset).round() as i32,
                self.cursor_y.round() as i32,
                self.save_editor_scroll,
                rows.len(),
            ) {
                self.save_editor_sel = row;
                self.save_editor_ensure_visible(rows.len());
            }
        }
        true
    }

    fn create_window(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let debug_w = if self.opts.debug {
            display::DEBUG_W as f64
        } else {
            0.0
        };
        let attrs = Window::default_attributes()
            .with_title("Elite: Kladov Revisited")
            .with_inner_size(LogicalSize::new(
                4.0 * SRC_W as f64 + debug_w,
                4.0 * SRC_H as f64,
            ));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Rc::new(w),
            Err(e) => {
                eprintln!("cannot open window: {e}");
                exit(1);
            }
        };
        if self.opts.fullscreen {
            window.set_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let context = match Context::new(window.clone()) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("cannot init softbuffer: {e}");
                exit(1);
            }
        };
        let surface = match Surface::new(&context, window.clone()) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("cannot create surface: {e}");
                exit(1);
            }
        };
        self.window = Some(window);
        self.context = Some(context);
        self.surface = Some(surface);
        self.next_frame = Instant::now();
        self.last_tick = Instant::now();
        self.z80_accum = std::time::Duration::ZERO;
    }
}

/// Чистая часть решения о скрытии курсора — вынесена из метода окна, чтобы
/// тайм-аут можно было проверить без настоящего `Window`.
fn cursor_hidden_by_idle(fullscreen: bool, idle: Duration) -> bool {
    fullscreen && idle >= CURSOR_IDLE
}

impl ApplicationHandler for App<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.create_window(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Focused(false) => {
                // При потере фокуса не "залипаем" на нажатых клавишах.
                self.matrix = [[false; 5]; 8];
                self.kempston = [false; 4];
                self.ctrl = false;
                self.alt = false;
                self.alt_physical = false;
                self.alt_mod = false;
            }
            WindowEvent::ModifiersChanged(m) => {
                self.ctrl = m.state().contains(ModifiersState::CONTROL);
                // Alt выставляем и из модификаторов, и из физического AltLeft/AltRight.
                // На Windows правый Alt (AltGr) может не давать ALT-модификатор, поэтому
                // сброс делаем только когда модификатор отпущен и физический Alt не удерживается.
                self.alt_mod = m.state().contains(ModifiersState::ALT);
                self.alt = self.alt_mod || self.alt_physical;
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let pressed = event.state == ElementState::Pressed;
                    if matches!(code, KeyCode::AltLeft | KeyCode::AltRight) {
                        // Физическое нажатие/отпускание Alt — источник истины.
                        // Это чинит правый Alt на Windows (AltGr), который может не
                        // выставлять ALT в модификаторах.
                        self.alt_physical = pressed;
                        self.alt = self.alt_physical || self.alt_mod;
                    }
                    // Текстовое событие нужно для знаков препинания и точного
                    // регистра в комментарии: physical_key даёт только позицию.
                    self.input_char = event
                        .text
                        .as_ref()
                        .and_then(|text| text.chars().next())
                        .filter(|_| pressed);
                    self.key_event(code, pressed, event.repeat);
                }
                if self.quit {
                    event_loop.exit();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.note_mouse_activity();
                self.cursor_x = position.x;
                self.cursor_y = position.y;
                // Позиция мыши нужна карте для ЛКМ; храним её и когда карта
                // закрыта, чтобы первый клик после открытия уже работал.
                self.hdmap.pointer_moved(position.x, position.y);
                // При открытой карте ПКМ: короткий клик открывает инфо о системе,
                // длительное удержание с движением перетаскивает карту.
                if self.hdmap.active {
                    if let Some((px, py)) = self.map_right_press {
                        let dx = position.x - px;
                        let dy = position.y - py;
                        if !self.map_dragging && (dx * dx + dy * dy).sqrt() >= 6.0 {
                            self.map_dragging = true;
                            self.map_drag_last = Some((position.x, position.y));
                        }
                        if self.map_dragging {
                            if let Some((lx, ly)) = self.map_drag_last {
                                self.hdmap.pan_by_pixels(position.x - lx, position.y - ly);
                                self.sync_hdmap_target();
                            }
                            self.map_drag_last = Some((position.x, position.y));
                        }
                    }
                    return;
                }
                // При открытом экране закупки мышь наводит строку списка.
                if self.shop.active {
                    self.shop.point_at(position.x, position.y);
                    return;
                }
                // Координаты окна -> координаты экрана игры (целый масштаб,
                // та же математика, что в `present`).
                if let Some(w) = &self.window {
                    let size = w.inner_size();
                    let l = self.zx_layout(size.width, size.height);
                    let px = position.x - l.x as f64;
                    let py = position.y - l.y as f64;
                    if px >= 0.0 && px < l.w as f64 && py >= 0.0 && py < l.h as f64 {
                        self.mouse_x = (px / l.scale as f64) as i32;
                        self.mouse_y = (py / l.scale as f64) as i32;
                    } else {
                        self.mouse_x = -1;
                        self.mouse_y = -1;
                    }
                } else {
                    self.mouse_x = position.x as i32;
                    self.mouse_y = position.y as i32;
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                self.note_mouse_activity();
                // В паузе мышь не должна готовить выстрел или действие экрана,
                // которое сработает после выхода из неё.
                if self.pause_active {
                    self.mouse_left = false;
                    self.mouse_right = false;
                    self.mouse_wheel_up = false;
                    self.mouse_wheel_down = false;
                    return;
                }
                let pressed = state == ElementState::Pressed;
                // Кнопки отладочной полосы переключают вид под миниатюрой и
                // не попадают в игру.
                if self.debug_panel && button == MouseButton::Left && pressed {
                    let out_w = self
                        .window
                        .as_ref()
                        .map(|w| w.inner_size().width as usize)
                        .unwrap_or(0);
                    let out_h = self
                        .window
                        .as_ref()
                        .map(|w| w.inner_size().height as usize)
                        .unwrap_or(0);
                    if let Some(view) =
                        debug_button_at(out_w, self.cursor_x, self.cursor_y)
                    {
                        self.debug_view = view;
                        return;
                    }
                    if !self.machine.intro_seen
                        && self.save_screen.is_none()
                        && save_editor_button_at(out_w, out_h, self.cursor_x, self.cursor_y)
                    {
                        self.save_editor_open = true;
                        self.save_editor_sel = 0;
                        self.save_editor_scroll = 0;
                        self.save_editor_form = None;
                        return;
                    }
                }
                // Экран памяти командира: клик по строке перемещает указатель.
                if self.click_memory_details(button, pressed) {
                    return;
                }
                // Во время анимации карта, закупка и радар недоступны: вид
                // принудительно передний, любые игровые клики поглощаются.
                if self.in_transition_animation() {
                    self.mouse_left = false;
                    self.mouse_right = false;
                    self.mouse_wheel_up = false;
                    self.mouse_wheel_down = false;
                    return;
                }
                // При открытой карте ЛКМ перепрыгивает курсором на звезду под
                // указателем. ПКМ: короткий клик открывает информацию о системе,
                // длительное удержание с движением перетаскивает карту.
                if self.hdmap.active {
                    match button {
                        MouseButton::Left if pressed => {
                            self.hdmap.click();
                            self.sync_hdmap_target();
                            if self.hdmap.is_searching() {
                                self.hdmap.cancel_search();
                            }
                        }
                        MouseButton::Right if pressed => {
                            self.map_right_press = Some((self.cursor_x, self.cursor_y));
                            self.map_dragging = false;
                            self.map_drag_last = Some((self.cursor_x, self.cursor_y));
                        }
                        MouseButton::Right => {
                            let was_dragging = self.map_dragging;
                            self.map_right_press = None;
                            self.map_dragging = false;
                            self.map_drag_last = None;
                            if !was_dragging {
                                self.hdmap.click();
                                self.sync_hdmap_target();
                                if self.hdmap.is_searching() {
                                    self.hdmap.cancel_search();
                                }
                                if !self.menu && !self.machine.intro_seen {
                                    self.open_planet_info();
                                    self.sysinfo_from_map = true;
                                }
                            }
                        }
                        _ => {}
                    }
                    return;
                }
                // При открытом экране закупки ЛКМ покупает строку/вариант.
                if self.shop.active {
                    if button == MouseButton::Left && pressed {
                        self.shop.click(&mut self.machine.mem);
                    }
                    return;
                }
                // Экран информации о системе, открытый по ПКМ с карты, по ПКМ
                // возвращает на карту в прежнем состоянии.
                if self.sysinfo.active
                    && self.sysinfo_from_map
                    && button == MouseButton::Right
                    && pressed
                {
                    self.return_from_sysinfo_to_map();
                    return;
                }
                // В полёте ЛКМ по кружку компаса переключает режим
                // «планета + солнце». Радар кликом не переключается: его вид
                // задаёт режим, включённый в эмуляторе (`L` в паузе Кладова).
                if button == MouseButton::Left && pressed
                    && let Some(w) = &self.window {
                        let size = w.inner_size();
                        if self.toggle_compass_at(
                            self.cursor_x as i32,
                            self.cursor_y as i32,
                            size.width,
                            size.height,
                        ) {
                            return;
                        }
                    }
                match button {
                    MouseButton::Left => self.mouse_left = pressed,
                    MouseButton::Right => self.mouse_right = pressed,
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.note_mouse_activity();
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                if dy == 0.0 {
                    return;
                }
                if self.in_transition_animation() {
                    self.mouse_wheel_up = false;
                    self.mouse_wheel_down = false;
                    return;
                }
                // При открытой карте колесо меняет масштаб (зум к текущей
                // системе — карта всегда центрирована на ней).
                if self.hdmap.active {
                    self.hdmap.zoom_by(if dy > 0.0 { 1 } else { -1 });
                    self.sync_hdmap_target();
                    return;
                }
                if dy > 0.0 {
                    self.mouse_wheel_up = true;
                } else {
                    self.mouse_wheel_down = true;
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.quit {
            event_loop.exit();
            return;
        }
        let now = Instant::now();
        self.update_cursor_visibility();
        if now >= self.next_frame {
            self.frame();
            self.next_frame += DISPLAY_FRAME_TIME;
            if self.next_frame <= now {
                self.next_frame = now + DISPLAY_FRAME_TIME;
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_hides_only_after_idle_in_fullscreen() {
        assert!(!cursor_hidden_by_idle(false, CURSOR_IDLE * 2));
        assert!(!cursor_hidden_by_idle(true, CURSOR_IDLE - Duration::from_millis(1)));
        assert!(cursor_hidden_by_idle(true, CURSOR_IDLE));
        assert!(cursor_hidden_by_idle(true, CURSOR_IDLE * 2));
    }
}
