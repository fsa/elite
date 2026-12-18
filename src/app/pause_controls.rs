use winit::keyboard::KeyCode;

use crate::cockpit;
use crate::flight;
use crate::machine::Spectrum;

/// Bit in `ControlKey2` that marks pause mode in original memory.
const PAUSE_BIT: u8 = 0x80;

const FLAG_RECENTERING: u8 = 0x04;
const FLAG_DUMPING: u8 = 0x08;
const FLAG_CONTROLS_INVERT: u8 = 0x10;
const FLAG_INVERT_Y: u8 = 0x20;
const FLAG_TARGON_SEARCH: u8 = 0x40;
const FLAG_SOUND: u8 = 0x80;

/// Pause-toggle state exposed to native UI.
///
/// The UI uses this snapshot for hints and status display. It must not read
/// emulator memory directly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PauseToggleSnapshot {
    pub invert_y: bool,
    pub controls_invert: bool,
    pub recentering: bool,
    pub dumping: bool,
    pub compass_bodies: bool,
    pub locator_kladov: bool,
    pub laser_swap_available: bool,
    pub targon_search: bool,
}

/// Result of applying a pause key through the emulator-backed component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PauseKeyResult {
    pub handled: bool,
    pub exit_pause: bool,
    pub radar_view: cockpit::RadarView,
    pub compass_view: cockpit::CompassView,
}

/// Emulator-backed pause toggle controls.
///
/// This component owns reads/writes of pause-related Z80 memory so pause UI and
/// input code can work through a native interface.
pub struct PauseControls;

impl PauseControls {
    pub fn enter(machine: &mut Spectrum) {
        if let Some(flag) = machine.mem.get_mut(flight::Z80_CONTROL_KEY2) {
            *flag |= PAUSE_BIT;
        }
        if let Some(symbol) = machine.mem.get_mut(flight::Z80_PRESS_KEY_SYMBOL) {
            *symbol = 0xFF;
        }
    }

    pub fn exit(machine: &mut Spectrum) {
        Self::write_control_keys(machine, 0);
    }

    pub fn snapshot(
        machine: &Spectrum,
        compass_view: cockpit::CompassView,
    ) -> PauseToggleSnapshot {
        let flags = machine
            .mem
            .get(flight::Z80_FLAGS_SETUP)
            .copied()
            .unwrap_or(0);
        PauseToggleSnapshot {
            invert_y: flags & FLAG_INVERT_Y != 0,
            controls_invert: flags & FLAG_CONTROLS_INVERT != 0,
            recentering: flags & FLAG_RECENTERING != 0,
            dumping: flags & FLAG_DUMPING != 0,
            compass_bodies: compass_view == cockpit::CompassView::Bodies,
            locator_kladov: flight::z80_radar_view(&machine.mem) == cockpit::RadarView::Kladov,
            laser_swap_available: machine.mem.get(flight::Z80_COBRA_MK4).copied() != Some(0),
            targon_search: flags & FLAG_TARGON_SEARCH != 0,
        }
    }

    pub fn apply_key(
        machine: &mut Spectrum,
        compass_view: cockpit::CompassView,
        code: KeyCode,
    ) -> PauseKeyResult {
        let mut compass_view = compass_view;
        let mut exit_pause = false;
        let handled = matches!(
            code,
            KeyCode::Space
                | KeyCode::KeyB
                | KeyCode::KeyD
                | KeyCode::KeyF
                | KeyCode::KeyR
                | KeyCode::KeyY
                | KeyCode::KeyS
                | KeyCode::KeyL
                | KeyCode::KeyA
                | KeyCode::KeyK
                | KeyCode::KeyC
                | KeyCode::KeyQ
        );

        match code {
            KeyCode::Space => exit_pause = true,
            // Original `unk_72FB` table: XOR a bit in `FlagsSetUp`.
            KeyCode::KeyB => Self::xor_flags(machine, FLAG_CONTROLS_INVERT),
            KeyCode::KeyD => Self::xor_flags(machine, FLAG_DUMPING),
            KeyCode::KeyF => Self::xor_flags(machine, FLAG_TARGON_SEARCH),
            KeyCode::KeyR => Self::xor_flags(machine, FLAG_RECENTERING),
            KeyCode::KeyY => Self::xor_flags(machine, FLAG_INVERT_Y),
            KeyCode::KeyS => Self::xor_flags(machine, FLAG_SOUND),
            // Second table: separate actions by target addresses.
            KeyCode::KeyL => Self::toggle_locator(machine),
            KeyCode::KeyA => Self::swap_lasers(machine),
            KeyCode::KeyK => Self::rotate_map(machine),
            KeyCode::KeyC => compass_view = Self::toggle_compass(machine, compass_view),
            KeyCode::KeyQ => Self::set_control_keys_from_flags(machine),
            _ => {}
        }

        PauseKeyResult {
            handled,
            exit_pause,
            radar_view: flight::z80_radar_view(&machine.mem),
            compass_view,
        }
    }

    fn write_control_keys(machine: &mut Spectrum, value: u8) {
        for addr in flight::Z80_CONTROL_KEY1..=flight::Z80_CONTROL_KEY2 + 3 {
            if let Some(cell) = machine.mem.get_mut(addr) {
                *cell = value;
            }
        }
        if let Some(symbol) = machine.mem.get_mut(flight::Z80_PRESS_KEY_SYMBOL) {
            *symbol = 0xFF;
        }
    }

    fn set_control_keys_from_flags(machine: &mut Spectrum) {
        let flags = machine
            .mem
            .get(flight::Z80_FLAGS_SETUP)
            .copied()
            .unwrap_or(0);
        Self::write_control_keys(machine, flags);
    }

    fn xor_flags(machine: &mut Spectrum, mask: u8) {
        if let Some(flags) = machine.mem.get_mut(flight::Z80_FLAGS_SETUP) {
            *flags ^= mask;
        }
    }

    fn toggle_locator(machine: &mut Spectrum) {
        if let Some(cell) = machine.mem.get_mut(flight::Z80_SCANNER_INVERT) {
            *cell ^= 0x90;
        }
        if let Some(cell) = machine.mem.get_mut(flight::Z80_SCANNER_MODE) {
            *cell ^= 0x07;
        }
        let on_cockpit = machine
            .mem
            .get(flight::Z80_WHAT_ON_SCREEN)
            .copied()
            .unwrap_or(0xFF)
            < 4;
        if on_cockpit && let Some(cell) = machine.mem.get_mut(flight::Z80_FLG_SAVE_SCANNER) {
            *cell = 1;
        }
    }

    fn swap_lasers(machine: &mut Spectrum) {
        let base = flight::Z80_LASER_MOUNTS;
        if machine.mem.get(flight::Z80_COBRA_MK4).copied() == Some(0)
            || machine.mem.len() <= base + 3
        {
            return;
        }
        let front = machine.mem[base];
        let rear = machine.mem[base + 1];
        let left = machine.mem[base + 2];
        let right = machine.mem[base + 3];
        machine.mem[base] = left;
        machine.mem[base + 1] = right;
        machine.mem[base + 2] = front;
        machine.mem[base + 3] = rear;
    }

    fn rotate_map(machine: &mut Spectrum) {
        let flags = machine
            .mem
            .get(flight::Z80_FLAGS_SETUP)
            .copied()
            .unwrap_or(0);
        if let Some(cell) = machine.mem.get_mut(flight::Z80_MAP_ROTATION)
            && *cell & 3 != 0
        {
            *cell ^= flags;
        }
    }

    fn toggle_compass(
        machine: &mut Spectrum,
        compass_view: cockpit::CompassView,
    ) -> cockpit::CompassView {
        if let Some(cell) = machine.mem.get_mut(flight::Z80_COMPASS_FLAG) {
            *cell ^= 2;
        }
        match compass_view {
            cockpit::CompassView::Pointer => cockpit::CompassView::Bodies,
            cockpit::CompassView::Bodies => cockpit::CompassView::Pointer,
        }
    }
}
