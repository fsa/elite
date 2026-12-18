use winit::keyboard::KeyCode;

use super::pause_controls::{PauseControls, PauseToggleSnapshot};
use super::App;

/// Pause handling in Kladov mode: service keys change game settings while Z80
/// execution is frozen.
///
/// Original handles this in `ScanKeyInPause` inside the game loop. We keep the
/// same effect by applying changes through `PauseControls`, which owns emulator
/// memory access for pause toggles.
impl App<'_> {
    /// Pause makes sense only during gameplay.
    pub(super) fn can_enter_pause(&self) -> bool {
        !self.machine.intro_seen && !self.save_editor_open && !self.menu
    }

    /// Enter pause: mark pause in emulator state and clear input so keys held
    /// before pause do not fire on resume.
    pub(super) fn enter_pause(&mut self) {
        if self.pause_active {
            return;
        }
        self.pause_active = true;
        PauseControls::enter(&mut self.machine);
        self.clear_pause_input();
        self.sfx.play(crate::sfx::Sfx::PauseKey);
    }

    /// Exit pause. `Space` clears the service-key block in original behavior.
    pub(super) fn exit_pause(&mut self) {
        if !self.pause_active {
            return;
        }
        PauseControls::exit(&mut self.machine);
        self.pause_active = false;
        self.clear_pause_input();
    }

    /// Handle a key press while paused.
    pub(super) fn handle_pause_key(&mut self, code: KeyCode, repeat: bool) {
        if !repeat {
            let result = PauseControls::apply_key(&mut self.machine, self.compass_view, code);
            if result.handled {
                self.sfx.play(crate::sfx::Sfx::PauseKey);
            }
            self.compass_view = result.compass_view;
            self.radar_view = result.radar_view;
            if result.exit_pause {
                self.exit_pause();
                self.release_pressed(code);
                return;
            }
        }
        // `L` changes scanner bytes in emulator memory; refresh cached view.
        self.radar_view = crate::flight::z80_radar_view(&self.machine.mem);
        self.release_pressed(code);
    }

    /// Snapshot of pause toggles for UI. UI must not read emulator memory.
    pub(super) fn pause_toggle_snapshot(&self) -> PauseToggleSnapshot {
        PauseControls::snapshot(&self.machine, self.compass_view)
    }

    /// While paused, no key should leak into the frozen emulator.
    fn clear_pause_input(&mut self) {
        self.matrix = [[false; 5]; 8];
        self.kempston = [false; 4];
        self.pending_key = None;
        self.machine.release_all_keys();
        self.machine.release_joystick();
    }
}
