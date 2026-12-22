//! ╨Ц╨╕╨╖╨╜╨╡╨╜╨╜╤Л╨╣ ╤Ж╨╕╨║╨╗ ╨╛╨║╨╜╨░ winit ╨╕ ╤Б╨╛╨▒╤Л╤В╨╕╤П ╨▓╨▓╨╛╨┤╨░.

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

/// ╨з╨╡╤А╨╡╨╖ ╤Б╨║╨╛╨╗╤М╨║╨╛ ╨▓╤А╨╡╨╝╨╡╨╜╨╕ ╨▒╨╡╨╖ ╨┤╨▓╨╕╨╢╨╡╨╜╨╕╤П ╨╝╤Л╤И╨╕ ╨┐╤А╤П╤З╨╡╨╝ ╨║╤Г╤А╤Б╨╛╤А ╨▓ ╨┐╨╛╨╗╨╜╨╛╨╝ ╤Н╨║╤А╨░╨╜╨╡.
const CURSOR_IDLE: Duration = Duration::from_secs(3);

impl App<'_> {
    /// ╨Ы╤О╨▒╨╛╨╡ ╤Б╨╛╨▒╤Л╤В╨╕╨╡ ╨╝╤Л╤И╨╕ ╨▓╨╛╨╖╨▓╤А╨░╤Й╨░╨╡╤В ╨║╤Г╤А╤Б╨╛╤А ╨╕ ╨╛╤В╤Б╤З╨╕╤В╤Л╨▓╨░╨╡╤В ╤В╨░╨╣╨╝-╨░╤Г╤В ╨╖╨░╨╜╨╛╨▓╨╛.
    pub(super) fn note_mouse_activity(&mut self) {
        self.last_mouse_activity = Instant::now();
        if !self.cursor_visible {
            if let Some(w) = &self.window {
                w.set_cursor_visible(true);
            }
            self.cursor_visible = true;
        }
    }

    /// ╨Ш╨┤╤С╤В ╨╗╨╕ ╨░╨╜╨╕╨╝╨░╤Ж╨╕╤П ╨┐╨╡╤А╨╡╤Е╨╛╨┤╨░, ╨░ ╨╜╨╡ ╤В╨╛╨╗╤М╨║╨╛ ╨╛╤В╤Б╤З╤С╤В ╨│╨╕╨┐╨╡╤А╨┐╤А╤Л╨╢╨║╨░. ╨Т ╤Н╤В╨╛ ╨▓╤А╨╡╨╝╤П
    /// ╨╕╨│╤А╨╛╨▓╨╛╨╣ ╨▓╨▓╨╛╨┤, ╨▓ ╤В╨╛╨╝ ╤З╨╕╤Б╨╗╨╡ ╨╝╤Л╤И╤М, ╨╜╨╡ ╨┤╨╛╨╗╨╢╨╡╨╜ ╨▓╨╗╨╕╤П╤В╤М ╨╜╨░ ╨╕╨│╤А╤Г.
    fn in_transition_animation(&self) -> bool {
        !self.machine.intro_seen
            && (flight::z80_in_transition_animation(&self.machine.mem)
                || self.flight.in_animation_mode())
    }

    /// ╨б╨┐╤А╤П╤В╨░╤В╤М ╨║╤Г╤А╤Б╨╛╤А ╨▓ ╨┐╨╛╨╗╨╜╨╛╨╝ ╤Н╨║╤А╨░╨╜╨╡ ╨┐╨╛╤Б╨╗╨╡ ╨┐╨░╤Г╨╖╤Л; ╨▓ ╨╛╨▒╤Л╤З╨╜╨╛╨╝ ╨╛╨║╨╜╨╡ ╨╛╨╜ ╨▓╤Б╨╡╨│╨┤╨░
    /// ╨╛╤Б╤В╨░╤С╤В╤Б╤П ╨▓╨╕╨┤╨╕╨╝╤Л╨╝.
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

    /// ╨Ъ╨╗╨╕╨║ ╨┐╨╛ ╨║╤А╤Г╨╢╨║╤Г ╨║╨╛╨╝╨┐╨░╤Б╨░ ╨┐╨╡╤А╨╡╨║╨╗╤О╤З╨░╨╡╤В ╨╜╨░╤В╨╕╨▓╨╜╤Л╨╣ ╤А╨╡╨╢╨╕╨╝ ╤Ж╨╡╨╗╤М/┬л╨┐╨╗╨░╨╜╨╡╤В╨░ + ╤Б╨╛╨╗╨╜╤Ж╨╡┬╗.
    ///
    /// ╨н╤В╨╛ ╤В╨╛╨╗╤М╨║╨╛ ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╡ ╨┐╤А╨╕╨╗╨╛╨╢╨╡╨╜╨╕╤П: ╨▓ Z80 ╨╜╨╡ ╤Г╤Е╨╛╨┤╨╕╤В ╨╜╨╕╨║╨░╨║╨╛╨╣ ╨║╨╗╤О╤З, ╨┐╨╛╤Н╤В╨╛╨╝╤Г
    /// ╤А╨╡╨╢╨╕╨╝ ╨║╨╛╨╝╨┐╨░╤Б╨░ ╨▓ ╤Н╨╝╤Г╨╗╤П╤В╨╛╤А╨╡ ╨╜╨╡ ╨╝╨╡╨╜╤П╨╡╤В╤Б╤П. ╨Ъ╨╗╨╕╨║ ╨┐╨╛╨│╨╗╨╛╤Й╨░╨╡╤В╤Б╤П, ╤З╤В╨╛╨▒╤Л ╨╛╨╜ ╨╜╨╡
    /// ╤Б╤В╨░╨╗ ╨▓╤Л╤Б╤В╤А╨╡╨╗╨╛╨╝. ╨Т╨╕╨┤ ╤А╨░╨┤╨░╤А╨░, ╨╜╨░╨╛╨▒╨╛╤А╨╛╤В, ╨▒╨╡╤А╤С╤В╤Б╤П ╨╕╨╖ ╤Н╨╝╤Г╨╗╤П╤В╨╛╤А╨░ ╨╕ ╨║╨╗╨╕╨║╨╛╨╝ ╨╜╨╡
    /// ╨┐╨╡╤А╨╡╨║╨╗╤О╤З╨░╨╡╤В╤Б╤П.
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

/// ╨з╨╕╤Б╤В╨░╤П ╤З╨░╤Б╤В╤М ╤А╨╡╤И╨╡╨╜╨╕╤П ╨╛ ╤Б╨║╤А╤Л╤В╨╕╨╕ ╨║╤Г╤А╤Б╨╛╤А╨░ тАФ ╨▓╤Л╨╜╨╡╤Б╨╡╨╜╨░ ╨╕╨╖ ╨╝╨╡╤В╨╛╨┤╨░ ╨╛╨║╨╜╨░, ╤З╤В╨╛╨▒╤Л
/// ╤В╨░╨╣╨╝-╨░╤Г╤В ╨╝╨╛╨╢╨╜╨╛ ╨▒╤Л╨╗╨╛ ╨┐╤А╨╛╨▓╨╡╤А╨╕╤В╤М ╨▒╨╡╨╖ ╨╜╨░╤Б╤В╨╛╤П╤Й╨╡╨│╨╛ `Window`.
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
                // ╨Я╨╛╨╖╨╕╤Ж╨╕╤П ╨╝╤Л╤И╨╕ ╨╜╤Г╨╢╨╜╨░ ╨║╨░╤А╤В╨╡ ╨┤╨╗╤П ╨Ы╨Ъ╨Ь; ╤Е╤А╨░╨╜╨╕╨╝ ╨╡╤С ╨╕ ╨║╨╛╨│╨┤╨░ ╨║╨░╤А╤В╨░
                // ╨╖╨░╨║╤А╤Л╤В╨░, ╤З╤В╨╛╨▒╤Л ╨┐╨╡╤А╨▓╤Л╨╣ ╨║╨╗╨╕╨║ ╨┐╨╛╤Б╨╗╨╡ ╨╛╤В╨║╤А╤Л╤В╨╕╤П ╤Г╨╢╨╡ ╤А╨░╨▒╨╛╤В╨░╨╗.
                self.hdmap.pointer_moved(position.x, position.y);
                // ╨Я╤А╨╕ ╨╛╤В╨║╤А╤Л╤В╨╛╨╣ ╨║╨░╤А╤В╨╡ ╨Я╨Ъ╨Ь: ╨║╨╛╤А╨╛╤В╨║╨╕╨╣ ╨║╨╗╨╕╨║ ╨╛╤В╨║╤А╤Л╨▓╨░╨╡╤В ╨╕╨╜╤Д╨╛ ╨╛ ╤Б╨╕╤Б╤В╨╡╨╝╨╡,
                // ╨┤╨╗╨╕╤В╨╡╨╗╤М╨╜╨╛╨╡ ╤Г╨┤╨╡╤А╨╢╨░╨╜╨╕╨╡ ╤Б ╨┤╨▓╨╕╨╢╨╡╨╜╨╕╨╡╨╝ ╨┐╨╡╤А╨╡╤В╨░╤Б╨║╨╕╨▓╨░╨╡╤В ╨║╨░╤А╤В╤Г.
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
                // ╨Я╤А╨╕ ╨╛╤В╨║╤А╤Л╤В╨╛╨╝ ╤Н╨║╤А╨░╨╜╨╡ ╨╖╨░╨║╤Г╨┐╨║╨╕ ╨╝╤Л╤И╤М ╨╜╨░╨▓╨╛╨┤╨╕╤В ╤Б╤В╤А╨╛╨║╤Г ╤Б╨┐╨╕╤Б╨║╨░.
                if self.shop.active {
                    self.shop.point_at(position.x, position.y);
                    return;
                }
                // ╨Ъ╨╛╨╛╤А╨┤╨╕╨╜╨░╤В╤Л ╨╛╨║╨╜╨░ -> ╨║╨╛╨╛╤А╨┤╨╕╨╜╨░╤В╤Л ╤Н╨║╤А╨░╨╜╨░ ╨╕╨│╤А╤Л (╤Ж╨╡╨╗╤Л╨╣ ╨╝╨░╤Б╤И╤В╨░╨▒,
                // ╤В╨░ ╨╢╨╡ ╨╝╨░╤В╨╡╨╝╨░╤В╨╕╨║╨░, ╤З╤В╨╛ ╨▓ `present`).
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
                // ╨Т ╨┐╨░╤Г╨╖╨╡ ╨╝╤Л╤И╤М ╨╜╨╡ ╨┤╨╛╨╗╨╢╨╜╨░ ╨│╨╛╤В╨╛╨▓╨╕╤В╤М ╨▓╤Л╤Б╤В╤А╨╡╨╗ ╨╕╨╗╨╕ ╨┤╨╡╨╣╤Б╤В╨▓╨╕╨╡ ╤Н╨║╤А╨░╨╜╨░,
                // ╨║╨╛╤В╨╛╤А╨╛╨╡ ╤Б╤А╨░╨▒╨╛╤В╨░╨╡╤В ╨┐╨╛╤Б╨╗╨╡ ╨▓╤Л╤Е╨╛╨┤╨░ ╨╕╨╖ ╨╜╨╡╤С.
                if self.pause_active {
                    self.mouse_left = false;
                    self.mouse_right = false;
                    self.mouse_wheel_up = false;
                    self.mouse_wheel_down = false;
                    return;
                }
                let pressed = state == ElementState::Pressed;
                // ╨Ъ╨╜╨╛╨┐╨║╨╕ ╨╛╤В╨╗╨░╨┤╨╛╤З╨╜╨╛╨╣ ╨┐╨╛╨╗╨╛╤Б╤Л ╨┐╨╡╤А╨╡╨║╨╗╤О╤З╨░╤О╤В ╨▓╨╕╨┤ ╨┐╨╛╨┤ ╨╝╨╕╨╜╨╕╨░╤В╤О╤А╨╛╨╣ ╨╕
                // ╨╜╨╡ ╨┐╨╛╨┐╨░╨┤╨░╤О╤В ╨▓ ╨╕╨│╤А╤Г.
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
                        self.save_editor_editing = false;
                        self.save_editor_input.clear();
                        self.save_editor_name_editing = false;
                        self.save_editor_name_input.clear();
                        self.save_editor_hex_cursor = 0;
                        self.save_editor_hex_editing = false;
                        self.save_editor_hex_input.clear();
                        return;
                    }
                }
                // ╨Т╨╛ ╨▓╤А╨╡╨╝╤П ╨░╨╜╨╕╨╝╨░╤Ж╨╕╨╕ ╨║╨░╤А╤В╨░, ╨╖╨░╨║╤Г╨┐╨║╨░ ╨╕ ╤А╨░╨┤╨░╤А ╨╜╨╡╨┤╨╛╤Б╤В╤Г╨┐╨╜╤Л: ╨▓╨╕╨┤
                // ╨┐╤А╨╕╨╜╤Г╨┤╨╕╤В╨╡╨╗╤М╨╜╨╛ ╨┐╨╡╤А╨╡╨┤╨╜╨╕╨╣, ╨╗╤О╨▒╤Л╨╡ ╨╕╨│╤А╨╛╨▓╤Л╨╡ ╨║╨╗╨╕╨║╨╕ ╨┐╨╛╨│╨╗╨╛╤Й╨░╤О╤В╤Б╤П.
                if self.in_transition_animation() {
                    self.mouse_left = false;
                    self.mouse_right = false;
                    self.mouse_wheel_up = false;
                    self.mouse_wheel_down = false;
                    return;
                }
                // ╨Я╤А╨╕ ╨╛╤В╨║╤А╤Л╤В╨╛╨╣ ╨║╨░╤А╤В╨╡ ╨Ы╨Ъ╨Ь ╨┐╨╡╤А╨╡╨┐╤А╤Л╨│╨╕╨▓╨░╨╡╤В ╨║╤Г╤А╤Б╨╛╤А╨╛╨╝ ╨╜╨░ ╨╖╨▓╨╡╨╖╨┤╤Г ╨┐╨╛╨┤
                // ╤Г╨║╨░╨╖╨░╤В╨╡╨╗╨╡╨╝. ╨Я╨Ъ╨Ь: ╨║╨╛╤А╨╛╤В╨║╨╕╨╣ ╨║╨╗╨╕╨║ ╨╛╤В╨║╤А╤Л╨▓╨░╨╡╤В ╨╕╨╜╤Д╨╛╤А╨╝╨░╤Ж╨╕╤О ╨╛ ╤Б╨╕╤Б╤В╨╡╨╝╨╡,
                // ╨┤╨╗╨╕╤В╨╡╨╗╤М╨╜╨╛╨╡ ╤Г╨┤╨╡╤А╨╢╨░╨╜╨╕╨╡ ╤Б ╨┤╨▓╨╕╨╢╨╡╨╜╨╕╨╡╨╝ ╨┐╨╡╤А╨╡╤В╨░╤Б╨║╨╕╨▓╨░╨╡╤В ╨║╨░╤А╤В╤Г.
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
                // ╨Я╤А╨╕ ╨╛╤В╨║╤А╤Л╤В╨╛╨╝ ╤Н╨║╤А╨░╨╜╨╡ ╨╖╨░╨║╤Г╨┐╨║╨╕ ╨Ы╨Ъ╨Ь ╨┐╨╛╨║╤Г╨┐╨░╨╡╤В ╤Б╤В╤А╨╛╨║╤Г/╨▓╨░╤А╨╕╨░╨╜╤В.
                if self.shop.active {
                    if button == MouseButton::Left && pressed {
                        self.shop.click(&mut self.machine.mem);
                    }
                    return;
                }
                // ╨н╨║╤А╨░╨╜ ╨╕╨╜╤Д╨╛╤А╨╝╨░╤Ж╨╕╨╕ ╨╛ ╤Б╨╕╤Б╤В╨╡╨╝╨╡, ╨╛╤В╨║╤А╤Л╤В╤Л╨╣ ╨┐╨╛ ╨Я╨Ъ╨Ь ╤Б ╨║╨░╤А╤В╤Л, ╨┐╨╛ ╨Я╨Ъ╨Ь
                // ╨▓╨╛╨╖╨▓╤А╨░╤Й╨░╨╡╤В ╨╜╨░ ╨║╨░╤А╤В╤Г ╨▓ ╨┐╤А╨╡╨╢╨╜╨╡╨╝ ╤Б╨╛╤Б╤В╨╛╤П╨╜╨╕╨╕.
                if self.sysinfo.active
                    && self.sysinfo_from_map
                    && button == MouseButton::Right
                    && pressed
                {
                    self.return_from_sysinfo_to_map();
                    return;
                }
                // ╨Т ╨┐╨╛╨╗╤С╤В╨╡ ╨Ы╨Ъ╨Ь ╨┐╨╛ ╨║╤А╤Г╨╢╨║╤Г ╨║╨╛╨╝╨┐╨░╤Б╨░ ╨┐╨╡╤А╨╡╨║╨╗╤О╤З╨░╨╡╤В ╤А╨╡╨╢╨╕╨╝
                // ┬л╨┐╨╗╨░╨╜╨╡╤В╨░ + ╤Б╨╛╨╗╨╜╤Ж╨╡┬╗. ╨а╨░╨┤╨░╤А ╨║╨╗╨╕╨║╨╛╨╝ ╨╜╨╡ ╨┐╨╡╤А╨╡╨║╨╗╤О╤З╨░╨╡╤В╤Б╤П: ╨╡╨│╨╛ ╨▓╨╕╨┤
                // ╨╖╨░╨┤╨░╤С╤В ╤А╨╡╨╢╨╕╨╝, ╨▓╨║╨╗╤О╤З╤С╨╜╨╜╤Л╨╣ ╨▓ ╤Н╨╝╤Г╨╗╤П╤В╨╛╤А╨╡ (`L` ╨▓ ╨┐╨░╤Г╨╖╨╡ ╨Ъ╨╗╨░╨┤╨╛╨▓╨░).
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
                // ╨Я╤А╨╕ ╨╛╤В╨║╤А╤Л╤В╨╛╨╣ ╨║╨░╤А╤В╨╡ ╨║╨╛╨╗╨╡╤Б╨╛ ╨╝╨╡╨╜╤П╨╡╤В ╨╝╨░╤Б╤И╤В╨░╨▒ (╨╖╤Г╨╝ ╨║ ╤В╨╡╨║╤Г╤Й╨╡╨╣
                // ╤Б╨╕╤Б╤В╨╡╨╝╨╡ тАФ ╨║╨░╤А╤В╨░ ╨▓╤Б╨╡╨│╨┤╨░ ╤Ж╨╡╨╜╤В╤А╨╕╤А╨╛╨▓╨░╨╜╨░ ╨╜╨░ ╨╜╨╡╨╣).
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
