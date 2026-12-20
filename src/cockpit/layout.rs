//! Р Р°СЃРєР»Р°РґРєР° РїРµСЂРµРјРµРЅРЅС‹С… РїР°РЅРµР»Рё РІ РїР°РјСЏС‚Рё Z80 Рё С‡С‚РµРЅРёРµ РїРѕРєР°Р·Р°РЅРёР№.
//!
//! Р—РґРµСЃСЊ СЃРѕР±СЂР°РЅС‹ Р°РґСЂРµСЃР° РїРµСЂРµРјРµРЅРЅС‹С… РёРіСЂС‹ ([`KLADOV_COCKPIT`]) Рё
//! РїСЂРµРѕР±СЂР°Р·РѕРІР°РЅРёРµ Р±Р°Р№С‚РѕРІ Р¶РёРІРѕР№ РїР°РјСЏС‚Рё РІ СЃРЅРёРјРѕРє [`CockpitValues`]. РћС‚СЂРёСЃРѕРІРєР°
//! Рѕ РїР°РјСЏС‚Рё РЅРёС‡РµРіРѕ РЅРµ Р·РЅР°РµС‚.

use super::values::{
    COMPASS_CIRCLE_MAX_OFFSET, CockpitValues, Compass, CompassCircle, CompassGlyph, DEFLECTION_MAX,
    Danger, GAUGE_MAX, Indicator, MISSILE_SLOTS, MissileMode, RadarContact, RadarContactKind,
    RadarContacts,
};

/// Р Р°Р·РјРµСЂ СЃР»РѕС‚Р° `SlotObj` РІ РїР°РјСЏС‚Рё Z80.
const SLOT_SIZE: u16 = 0x27;
/// РЎРјРµС‰РµРЅРёРµ `oEnerg` РІ СЃР»РѕС‚Рµ: 0 вЂ” СЃР»РѕС‚ РїСѓСЃС‚.
const SLOT_OENERG: u16 = 0x22;
/// Р§РёСЃР»Рѕ РѕСЃРЅРѕРІРЅС‹С… СЃР»РѕС‚РѕРІ РѕР±СЉРµРєС‚РѕРІ (Р±РµР· СЃС‚Р°РЅС†РёРё Рё СЂР°РєРµС‚С‹).
const SHIP_SLOTS: u16 = 6;
/// РЎР°РјРѕРјРѕРґРёС„РёС†РёСЂСѓРµРјС‹Р№ Р±Р°Р№С‚ `sub_FD02+1` (`0` вЂ” СЃРѕР»РЅС†Рµ, `9` вЂ” РїР»Р°РЅРµС‚Р°).
/// `sub_6F29` С‡РёС‚Р°РµС‚ РµРіРѕ, С‡С‚РѕР±С‹ РІС‹Р±СЂР°С‚СЊ СЂР°СЃС‚СЂ В«СЃС‚РѕСЂРѕРЅС‹ СЃРІРµС‚Р°В» РІ РєРѕСЃРјРѕСЃРµ.
const COMPASS_TARGET: u16 = 0xFD03;

/// РђРґСЂРµСЃР° РїРµСЂРµРјРµРЅРЅС‹С… РїР°РЅРµР»Рё РІ РїР°РјСЏС‚Рё РёРіСЂС‹ (С‚РµРєСѓС‰РµРµ Р·РЅР°С‡РµРЅРёРµ РїРѕРєР°Р·Р°РЅРёСЏ).
///
/// РљР°Р¶РґС‹Р№ РёРЅРґРёРєР°С‚РѕСЂ-РїРѕР»РѕСЃР° вЂ” Р±Р°Р№С‚ `0..0xA0` (160 С‚.Рµ. 100%), РїРѕР»РѕСЃР° Р·Р°РЅРёРјР°РµС‚
/// 5x5 В«РїРёРєСЃРµР»РµР№В» ZX РѕС‚ `AdrScrIndicators` (Р·РЅР°С‡РµРЅРёРµ СЃРґРІРёРіР°РµС‚СЃСЏ РІРїСЂР°РІРѕ РЅР° 2).
/// РђРґСЂРµСЃР° СЂР°Р·Р»РёС‡Р°СЋС‚СЃСЏ Сѓ РІРµСЂСЃРёР№ РЅР° РїРѕСЃС‚РѕСЏРЅРЅС‹Р№ СЃРґРІРёРі (РљР»Р°РґРѕРІ +0xA2).
#[allow(dead_code)] // РїРѕРЅР°РґРѕР±РёС‚СЃСЏ РЅР° СЃР»РµРґСѓСЋС‰РёС… С€Р°РіР°С… Р·Р°РїРѕР»РЅРµРЅРёСЏ РїР°РЅРµР»Рё
#[derive(Clone, Copy)]
pub struct CockpitLayout {
    /// РџРµСЂРµРґРЅРёР№ С‰РёС‚ (`ShieldFront`).
    pub shield_front: u16,
    /// Р—Р°РґРЅРёР№ С‰РёС‚ (`ShieldRear`).
    pub shield_rear: u16,
    /// РўРѕРїР»РёРІРѕ (`Fuel`).
    pub fuel: u16,
    /// РўРµРјРїРµСЂР°С‚СѓСЂР° РєР°Р±РёРЅС‹ (`Temperature`).
    pub temperature: u16,
    /// РўРµРјРїРµСЂР°С‚СѓСЂР° Р»Р°Р·РµСЂР° (`TempLaser`).
    pub laser_temp: u16,
    /// Р’С‹СЃРѕС‚Р°/РґР°Р»СЊРЅРѕСЃС‚СЊ РґРѕ РїРѕРІРµСЂС…РЅРѕСЃС‚Рё (`Altitude`).
    pub altitude: u16,
    /// РЎРєРѕСЂРѕСЃС‚СЊ (`Speed`).
    pub speed: u16,
    /// Р§РµС‚С‹СЂРµ СЌРЅРµСЂРіРѕР±Р»РѕРєР° (`ShieldUnit1..4`), РёРґСѓС‚ РїРѕРґСЂСЏРґ СЃ С€Р°РіРѕРј 2.
    pub shield_unit1: u16,
    /// РћС‚РєР»РѕРЅРµРЅРёРµ РІР»РµРІРѕ/РІРїСЂР°РІРѕ (`RotateLR`), РЅРµР№С‚СЂР°Р»СЊ `0x15`.
    pub rotate_lr: u16,
    /// РћС‚РєР»РѕРЅРµРЅРёРµ РІРІРµСЂС…/РІРЅРёР· (`RotateDU`), РЅРµР№С‚СЂР°Р»СЊ `0x15`.
    pub rotate_du: u16,
    /// Р—Р°РїР°СЃ СЂР°РєРµС‚ (`PilotMissiles`), 0..4.
    pub missiles: u16,
    /// РЎРѕСЃС‚РѕСЏРЅРёРµ РЅР°РІРµРґРµРЅРёСЏ (`Missile1`): 0 вЂ” РІС‹РєР»СЋС‡РµРЅРѕ, 1 вЂ” РїРѕРёСЃРє РїРѕСЃР»Рµ `T`,
    /// 2 вЂ” С†РµР»СЊ РІ РїРµСЂРµРєСЂРµСЃС‚РёРё.
    pub missile_state: u16,
    /// РЈРєР°Р·Р°С‚РµР»СЊ РєРѕРјРїР°СЃР° (`CompasPointerCrdX`), Р·РЅР°Рє-РІРµР»РёС‡РёРЅР°.
    pub compass_x: u16,
    /// РЈРєР°Р·Р°С‚РµР»СЊ РєРѕРјРїР°СЃР° (`CompasPointerCrdY`), Р·РЅР°Рє-РІРµР»РёС‡РёРЅР°.
    pub compass_y: u16,
    /// РўРёРї СѓРєР°Р·Р°С‚РµР»СЏ (`CompasPointerType`): `0` вЂ” С†РµР»СЊ РІРїРµСЂРµРґРё.
    pub compass_type: u16,
    /// РџСЂРёР·РЅР°Рє РјРµР¶РїР»Р°РЅРµС‚РЅРѕРіРѕ РїСЂРѕСЃС‚СЂР°РЅСЃС‚РІР° (`InFreeSpace`): РѕР±С‹С‡РЅС‹Р№ СѓРєР°Р·Р°С‚РµР»СЊ
    /// РєРѕРјР±РёРЅРёСЂСѓРµС‚ В«СЃС‚РѕСЂРѕРЅС‹ СЃРІРµС‚Р°В» РґР»СЏ СЃРѕР»РЅС†Р° Рё РїР»Р°РЅРµС‚С‹.
    pub in_free_space: u16,
    /// РљРѕРѕСЂРґРёРЅР°С‚С‹ СЃРѕР»РЅС†Р° (`SunCrd`), С‚СЂРё Р±Р°Р№С‚Р° РЅР° РѕСЃСЊ.
    pub sun_crd: u16,
    /// РљРѕРѕСЂРґРёРЅР°С‚С‹ РїР»Р°РЅРµС‚С‹ (`PlanetCrd`), С‚СЂРё Р±Р°Р№С‚Р° РЅР° РѕСЃСЊ.
    pub planet_crd: u16,
    /// РЎР»РѕС‚ СЃС‚Р°РЅС†РёРё (`objCoriolis`).
    pub coriolis_slot: u16,
    /// Free-space phantom sun coords (sSunCrdXl), used as N/S source.
    pub fs_sun_crd: u16,
    /// Free-space phantom planet coords (sPlCrdXl), used as W/E source.
    pub fs_planet_crd: u16,
    /// РџРµСЂРІС‹Р№ РёР· С€РµСЃС‚Рё РѕСЃРЅРѕРІРЅС‹С… СЃР»РѕС‚РѕРІ РѕР±СЉРµРєС‚РѕРІ (`DataOfAround`).
    pub ship_slot0: u16,
    /// РЎР»РѕС‚ СЂР°РєРµС‚С‹ (`objMissile`).
    pub missile_slot: u16,
    /// РџСЂРёР·РЅР°Рє Р±Р»РёР·РѕСЃС‚Рё СЃС‚Р°РЅС†РёРё (`CoriolisNear`), РІРєР»СЋС‡Р°РµС‚ СЃРёРјРІРѕР» `S`.
    pub coriolis_near: u16,
    /// РћСЃС‚Р°РІС€РµРµСЃСЏ РІСЂРµРјСЏ СЂР°Р±РѕС‚С‹ ECM (`TimeWorkECM`), `0` вЂ” РІС‹РєР»СЋС‡РµРЅР°.
    pub ecm_time: u16,
}

/// Р Р°СЃРєР»Р°РґРєР° РїРµСЂРµРјРµРЅРЅС‹С… РїР°РЅРµР»Рё РґР»СЏ РІРµСЂСЃРёРё РљР»Р°РґРѕРІР° (`kladov128.bin`), +0xA2.
#[allow(dead_code)] // РїРѕРЅР°РґРѕР±РёС‚СЃСЏ РЅР° СЃР»РµРґСѓСЋС‰РёС… С€Р°РіР°С… Р·Р°РїРѕР»РЅРµРЅРёСЏ РїР°РЅРµР»Рё
pub const KLADOV_COCKPIT: CockpitLayout = CockpitLayout {
    shield_front: 0x70E8,
    shield_rear: 0x70EA,
    fuel: 0x70EC,
    temperature: 0x70EE,
    laser_temp: 0x70F0,
    altitude: 0x70F2,
    speed: 0x70F4,
    shield_unit1: 0x70F6,
    rotate_lr: 0x70FE,
    rotate_du: 0x7100,
    missiles: 0xD083,
    missile_state: 0xD047,
    compass_x: 0x81A6,
    compass_y: 0x81A7,
    compass_type: 0x81A8,
    in_free_space: 0x7103,
    sun_crd: 0x7107,
    planet_crd: 0x7110,
    coriolis_slot: 0x6048,
    fs_sun_crd: 0x8ABA,
    fs_planet_crd: 0x8AC3,
    ship_slot0: 0x606F,
    missile_slot: 0x6159,
    coriolis_near: 0x711C,
    ecm_time: 0x9C9B,
};

impl CockpitLayout {
    /// РџСЂРѕС‡РёС‚Р°С‚СЊ РїРѕРєР°Р·Р°РЅРёСЏ РїР°РЅРµР»Рё РёР· Р¶РёРІРѕР№ РїР°РјСЏС‚Рё Z80.
    ///
    /// Р—РЅР°С‡РµРЅРёСЏ С€РєР°Р» РѕРіСЂР°РЅРёС‡РёРІР°СЋС‚СЃСЏ [`GAUGE_MAX`], РѕС‚РєР»РѕРЅРµРЅРёСЏ РїСЂРёРІРѕРґСЏС‚СЃСЏ
    /// Рє РЅРµР№С‚СЂР°Р»Рё `0x15`, Р·Р°РїР°СЃ СЂР°РєРµС‚ вЂ” Рє [`MISSILE_SLOTS`]. РЎРѕСЃС‚РѕСЏРЅРёРµ РЅР°РІРµРґРµРЅРёСЏ
    /// (`Missile1`) РїСЂРµРІСЂР°С‰Р°РµС‚СЃСЏ РІ [`MissileMode`] РґР»СЏ РєР»РµС‚РєРё СЃРїСЂР°РІР° РѕС‚ СЂР°РєРµС‚.
    pub fn read(&self, mem: &[u8]) -> CockpitValues {
        let byte = |addr: u16| mem.get(addr as usize).copied().unwrap_or(0);
        let gauge = |addr: u16| Indicator::Gauge(byte(addr).min(GAUGE_MAX));
        let deflection = |addr: u16| {
            let offset = byte(addr) as i16 - 0x15;
            Indicator::Deflection(
                offset.clamp(-(DEFLECTION_MAX as i16), DEFLECTION_MAX as i16) as i8,
            )
        };
        let in_free_space = byte(self.in_free_space) != 0;
        let flight_view = mem
            .get(crate::flight::Z80_WHAT_ON_SCREEN)
            .copied()
            .unwrap_or(0)
            < 4;
        // РўРµР»Р° РІРёРґРЅС‹ С‚РѕР»СЊРєРѕ РІРЅСѓС‚СЂРё РїР»Р°РЅРµС‚РЅРѕР№ СЃРёСЃС‚РµРјС‹: РІ РѕС‚РєСЂС‹С‚РѕРј РєРѕСЃРјРѕСЃРµ
        // РѕР±С‹С‡РЅС‹Р№ РєРѕРјРїР°СЃ СЂР°Р±РѕС‚Р°РµС‚ СЃ РѕС‚РґРµР»СЊРЅС‹РјРё Р·РЅР°РєР°РјРё В«СЃС‚РѕСЂРѕРЅС‹ СЃРІРµС‚Р°В».
                // Planet/sun circles are used only in normal in-system flight.
        // In interstellar free space the original compass alternates between two
        // phantom coordinate objects (fsPlCrdXl / fsSunCrdXl) and projects them
        // the same way as planet/sun. We read both and show them simultaneously as
        // N/S and W/E markers.
        let circle = |base: u16| {
            if flight_view && !in_free_space {
                self.read_compass_circle(mem, base)
            } else {
                CompassCircle::hidden()
            }
        };
        let station = (self.coriolis_slot as usize) + SLOT_OENERG as usize;
        let station = if flight_view && mem.get(station).copied().unwrap_or(0) != 0 {
            circle(self.coriolis_slot)
        } else {
            CompassCircle::hidden()
        };
        let (compass_free_ns, compass_free_we) = if flight_view && in_free_space {
            (
                // Two phantom free-space compass objects (fsSunCrdXl/fsPlCrdXl),
                // projected like planet/sun circles.
                self.read_compass_circle(mem, self.fs_sun_crd),
                self.read_compass_circle(mem, self.fs_planet_crd),
            )
        } else {
            (CompassCircle::hidden(), CompassCircle::hidden())
        };
        let missile_mode = match byte(self.missile_state) {
            1 => MissileMode::Targeting,
            2 => MissileMode::Locked,
            _ => MissileMode::Idle,
        };
        CockpitValues {
            left: [
                gauge(self.shield_front),
                gauge(self.shield_rear),
                gauge(self.fuel),
                gauge(self.temperature),
                gauge(self.laser_temp),
                gauge(self.altitude),
                Indicator::Missiles(byte(self.missiles).min(MISSILE_SLOTS as u8)),
            ],
            right: [
                gauge(self.speed),
                deflection(self.rotate_lr),
                deflection(self.rotate_du),
                gauge(self.shield_unit1),
                gauge(self.shield_unit1 + 2),
                gauge(self.shield_unit1 + 4),
                gauge(self.shield_unit1 + 6),
            ],
            danger: read_danger(mem),
            compass: self.read_compass(mem),
            compass_planet: circle(self.planet_crd),
            compass_station: station,
            compass_sun: circle(self.sun_crd),
            in_free_space,
            compass_free_ns,
            compass_free_we,
            compass_blink_phase: true,
            radar: self.read_radar(mem),
            missile_mode,
            station_near: byte(self.coriolis_near) != 0,
            ecm_on: byte(self.ecm_time) != 0,
            compass_map_x: 0,
            compass_map_y: 0,
            blink: true,
        }
    }

    /// РџСЂРѕС‡РёС‚Р°С‚СЊ СѓРєР°Р·Р°С‚РµР»СЊ РѕР±С‹С‡РЅРѕРіРѕ СЂРµР¶РёРјР° РєРѕРјРїР°СЃР°.
    ///
    /// РћСЂРёРіРёРЅР°Р» РІС‹Р±РёСЂР°РµС‚ С†РµР»СЊ РІ `PrintCompass` Рё Р·Р°РїРёСЃС‹РІР°РµС‚ РіРѕС‚РѕРІРѕРµ СЃРјРµС‰РµРЅРёРµ РІ
    /// `CompasPointerCrdX/Y` Рё `CompasPointerType`, РѕС‚РєСѓРґР° РµРіРѕ Р±РµСЂС‘С‚ `RenewCompass`.
    /// РќР°С‚РёРІРЅС‹Р№ РєРѕРјРїР°СЃ С‡РёС‚Р°РµС‚ С‚Рµ Р¶Рµ РїРµСЂРµРјРµРЅРЅС‹Рµ: РїРµСЂРµСЃС‡С‘С‚ РїРѕ РєРѕРѕСЂРґРёРЅР°С‚Р°Рј РїР»Р°РЅРµС‚С‹,
    /// СЃС‚Р°РЅС†РёРё Рё РјРµР¶РїР»Р°РЅРµС‚РЅРѕРіРѕ В«С„Р°РЅС‚РѕРјР°В» Р»РµРіРєРѕ СЂР°СЃС…РѕРґРёС‚СЃСЏ СЃ РѕСЂРёРіРёРЅР°Р»РѕРј Рё РїРѕРєР°Р·С‹РІР°РµС‚
    /// СЃС‚Р°СЂСѓСЋ С†РµР»СЊ РґР°Р¶Рµ РїРѕСЃР»Рµ РїРµСЂРµРєР»СЋС‡РµРЅРёСЏ РЅР° СЃС‚Р°РЅС†РёСЋ.
    fn read_compass(&self, mem: &[u8]) -> Compass {
        let byte = |addr: u16| mem.get(addr as usize).copied().unwrap_or(0);
        if mem
            .get(crate::flight::Z80_WHAT_ON_SCREEN)
            .copied()
            .unwrap_or(0)
            >= 4
        {
            return Compass::hidden();
        }
        // `CompasPointerCrdX/Y` С…СЂР°РЅСЏС‚СЃСЏ РІ Р·РЅР°Рє-РІРµР»РёС‡РёРЅРµ, РєР°Рє Рё РєРѕРѕСЂРґРёРЅР°С‚С‹ РёРіСЂРѕРєР°.
        let signed = |v: u8| {
            if v & 0x80 != 0 {
                -((v & 0x7F) as i8)
            } else {
                v as i8
            }
        };
        let behind = byte(self.compass_type) != 0;
        let glyph = if byte(self.in_free_space) != 0 {
            // Р’ РєРѕСЃРјРѕСЃРµ `sub_6F29` Р±РµСЂС‘С‚ В«СЃС‚РѕСЂРѕРЅС‹ СЃРІРµС‚Р°В», Р° РЅРµ СЂРѕРјР±/РєРІР°РґСЂР°С‚.
            // РќРµС‡С‘С‚РЅРѕРµ `sub_FD02+1` РѕР·РЅР°С‡Р°РµС‚ С†РµР»СЊ-РїР»Р°РЅРµС‚Сѓ: РІ СЌС‚РѕРј РєР°РґСЂРµ
            // `sub_FD02` СЃРјРµС‰Р°РµС‚ IX РЅР° 9 Р±Р°Р№С‚РѕРІ РѕС‚ С„РёРєС‚РёРІРЅРѕРіРѕ СЃРѕР»РЅС†Р°.
            if byte(COMPASS_TARGET) & 1 != 0 {
                if behind {
                    CompassGlyph::PlanetBack
                } else {
                    CompassGlyph::PlanetFront
                }
            } else if behind {
                CompassGlyph::SunBack
            } else {
                CompassGlyph::SunFront
            }
        } else if behind {
            CompassGlyph::Empty
        } else {
            CompassGlyph::Filled
        };
        Compass {
            x: signed(byte(self.compass_x)),
            y: signed(byte(self.compass_y)),
            glyph,
            visible: true,
        }
    }

    /// Р’С‹С‡РёСЃР»РёС‚СЊ РїРѕР»РѕР¶РµРЅРёРµ РєСЂСѓРіР° С‚РµР»Р° РЅР° Р°Р»СЊС‚РµСЂРЅР°С‚РёРІРЅРѕРј РєРѕРјРїР°СЃРµ.
    ///
    /// Р­С‚Рѕ РЅР°С‚РёРІРЅС‹Р№ СЂР°СЃС‡С‘С‚: РЅРµ С‡РёС‚Р°РµС‚СЃСЏ РіРѕС‚РѕРІС‹Р№ СѓРєР°Р·Р°С‚РµР»СЊ `PrintCompass`, Р°
    /// РЅР°РїСЂР°РІР»РµРЅРёРµ СЃС‡РёС‚Р°РµС‚СЃСЏ РїРѕ РєРѕРѕСЂРґРёРЅР°С‚Р°Рј СЃР°РјРѕРіРѕ С‚РµР»Р°. РљРѕРѕСЂРґРёРЅР°С‚С‹ СѓР¶Рµ РІРµРґСѓС‚СЃСЏ
    /// РѕС‚РЅРѕСЃРёС‚РµР»СЊРЅРѕ РёРіСЂРѕРєР°, РїРѕСЌС‚РѕРјСѓ СЃРјРµС‰РµРЅРёРµ вЂ” РЅРѕСЂРјРёСЂРѕРІР°РЅРЅР°СЏ РЅР° РґР»РёРЅСѓ РІРµРєС‚РѕСЂР°
    /// РїСЂРѕРµРєС†РёСЏ, СѓРјРЅРѕР¶РµРЅРЅР°СЏ РЅР° СЂР°РґРёСѓСЃ 8 В«РїРёРєСЃРµР»РµР№В» РѕСЂРёРіРёРЅР°Р»Р°. Р‘РµСЂС‘Рј РІСЃРµ 24 Р±РёС‚Р°:
    /// Р·РЅР°Рє Р»РµР¶РёС‚ РІ СЃС‚Р°СЂС€РµРј Р±РёС‚Рµ С‚СЂРµС‚СЊРµРіРѕ Р±Р°Р№С‚Р°, РѕСЃС‚Р°Р»СЊРЅС‹Рµ РµРіРѕ Р±РёС‚С‹ вЂ” С‡Р°СЃС‚СЊ
    /// РІРµР»РёС‡РёРЅС‹. РџРѕ Р·РЅР°РєСѓ `Z` СЂРµС€Р°РµС‚СЃСЏ, С‚РµР»Рѕ РІРїРµСЂРµРґРё РёР»Рё РїРѕР·Р°РґРё.
    fn read_compass_circle(&self, mem: &[u8], base: u16) -> CompassCircle {
        let at = base as usize;
        let read = |offset: usize| {
            let from = at + offset;
            if from + 3 > mem.len() {
                0
            } else {
                read_compass_coordinate(&mem[from..from + 3])
            }
        };
        let x = read(0);
        let y = read(3);
        let z = read(6);
        let len = ((x as f32).powi(2) + (y as f32).powi(2) + (z as f32).powi(2)).sqrt();
        let scale = if len > 0.0 { 8.0 / len } else { 0.0 };
        let offset = |v: i32| {
            (v as f32 * scale)
                .trunc()
                .clamp(
                    -(COMPASS_CIRCLE_MAX_OFFSET as f32),
                    COMPASS_CIRCLE_MAX_OFFSET as f32,
                ) as i8
        };
        CompassCircle {
            x: offset(x),
            y: offset(y),
            behind: z < 0,
            visible: true,
        }
    }

    /// РџСЂРѕС‡РёС‚Р°С‚СЊ РєРѕРЅС‚Р°РєС‚С‹ РґР»СЏ СЂР°РґР°СЂР°.
    ///
    /// РћР±С…РѕРґРёС‚СЃСЏ С‚РѕС‚ Р¶Рµ РЅР°Р±РѕСЂ СЃР»РѕС‚РѕРІ, С‡С‚Рѕ Рё РІ `PrintObjScaner`: СЃС‚Р°РЅС†РёСЏ,
    /// С€РµСЃС‚СЊ РѕСЃРЅРѕРІРЅС‹С… СЃР»РѕС‚РѕРІ Рё СЂР°РєРµС‚Р°. РџСѓСЃС‚С‹Рµ СЃР»РѕС‚С‹ (`oEnerg == 0`)
    /// РїСЂРѕРїСѓСЃРєР°СЋС‚СЃСЏ. РљРѕРѕСЂРґРёРЅР°С‚С‹ СѓР¶Рµ РІРµРґСѓС‚СЃСЏ РІ СЃРёСЃС‚РµРјРµ РёРіСЂРѕРєР°, РїРѕСЌС‚РѕРјСѓ
    /// СЂР°РґР°СЂР°Рј РЅРµ РЅСѓР¶РЅРѕ РЅРёС‡РµРіРѕ РїРµСЂРµСЃС‡РёС‚С‹РІР°С‚СЊ.
    fn read_radar(&self, mem: &[u8]) -> RadarContacts {
        let mut contacts = RadarContacts::empty();
        self.push_slot(mem, self.coriolis_slot, RadarContactKind::Station, 0, &mut contacts);
        for i in 0..SHIP_SLOTS {
            self.push_slot(
                mem,
                self.ship_slot0.wrapping_add(i.wrapping_mul(SLOT_SIZE)),
                RadarContactKind::Ship,
                (i + 1) as u8,
                &mut contacts,
            );
        }
        self.push_slot(mem, self.missile_slot, RadarContactKind::Missile, 7, &mut contacts);
        contacts
    }

    /// Р”РѕР±Р°РІРёС‚СЊ РѕР±СЉРµРєС‚ РёР· СЃР»РѕС‚Р° Z80, РµСЃР»Рё РѕРЅ СЃСѓС‰РµСЃС‚РІСѓРµС‚ Рё С†РµР»РёРєРѕРј РІ РїР°РјСЏС‚Рё.
    fn push_slot(
        &self,
        mem: &[u8],
        base: u16,
        kind: RadarContactKind,
        slot: u8,
        contacts: &mut RadarContacts,
    ) {
        if base == 0 {
            return;
        }
        let base = base as usize;
        let size = SLOT_SIZE as usize;
        if base + size > mem.len() || mem[base + SLOT_OENERG as usize] == 0 {
            return;
        }
        contacts.push(RadarContact {
            x: read_game_coordinate(&mem[base..base + 3]),
            y: read_game_coordinate(&mem[base + 3..base + 6]),
            z: read_game_coordinate(&mem[base + 6..base + 9]),
            kind,
            slot,
        });
    }
}

/// РђС‚СЂРёР±СѓС‚ РєСЂСѓР¶РєР° РѕРїР°СЃРЅРѕСЃС‚Рё РЅР° РїР°РЅРµР»Рё РєРѕРєРїРёС‚Р° (`WhatOnScreen < 4`):
/// `PrintIndDanger` РїРёС€РµС‚ С†РІРµС‚ РІ Р»РµРІС‹Р№ РІРµСЂС…РЅРёР№ СѓРіРѕР» 2x2 Р·РЅР°РєРѕРјРµСЃС‚Р°.
///
/// Р§РёС‚Р°С‚СЊ РЅСѓР¶РЅРѕ РёРјРµРЅРЅРѕ СЌРєСЂР°РЅРЅС‹Р№ Р°С‚СЂРёР±СѓС‚, Р° РЅРµ РїРµСЂРµРјРµРЅРЅСѓСЋ `IndDanger`:
/// `PrintIndDanger` РІ РєРѕРЅС†Рµ РєР°Р¶РґРѕР№ РїРµС‡Р°С‚Рё СЃРЅРѕРІР° Р·Р°РїРёСЃС‹РІР°РµС‚ РІ `IndDanger`
/// Р·РЅР°С‡РµРЅРёРµ `0x04` (В«РІ РїРѕР»С‘С‚РµВ»), Р° С‚Р°РєР¶Рµ РїРѕРґРјРµРЅСЏРµС‚ РµРіРѕ РЅР° РєСЂР°СЃРЅС‹Р№ РїСЂРё РїСѓСЃС‚С‹С…
/// С‰РёС‚Р°С… Рё РјРёРіР°РµС‚ РєСЂР°СЃРЅС‹Рј РїСЂРё РЅРµРїРѕР»РЅРѕРј С‡РµС‚РІС‘СЂС‚РѕРј СЌРЅРµСЂРіРѕР±Р»РѕРєРµ. Р’ РїР°РјСЏС‚Рё РёРіСЂС‹
/// Рє РєРѕРЅС†Сѓ РєР°РґСЂР° РїРѕС‡С‚Рё РІСЃРµРіРґР° РѕСЃС‚Р°С‘С‚СЃСЏ `0x04`, С‚РѕРіРґР° РєР°Рє РЅР° СЌРєСЂР°РЅРµ РІ СЌС‚РѕС‚
/// РјРѕРјРµРЅС‚ РјРѕР¶РµС‚ Р±С‹С‚СЊ Р¶С‘Р»С‚С‹Р№, РєСЂР°СЃРЅС‹Р№ РёР»Рё РїРѕРіР°СЃС€РёР№ РєСЂСѓР¶РѕРє.
pub(super) const DANGER_ATTR: u16 = 0x5A28;

/// РђС‚СЂРёР±СѓС‚ С‚РѕРіРѕ Р¶Рµ РєСЂСѓР¶РєР° РЅР° РІСЃРїРѕРјРѕРіР°С‚РµР»СЊРЅС‹С… СЌРєСЂР°РЅР°С… (`WhatOnScreen >= 4`).
///
/// РўР°Рј `PrintIndDanger` СЂРёСЃСѓРµС‚ РєСЂСѓР¶РѕРє РІ РїСЂР°РІРѕРј РІРµСЂС…РЅРµРј СѓРіР»Сѓ (СЃС‚СЂРѕРєР° 1,
/// РєРѕР»РѕРЅРєР° 28, СЃРёРјРІРѕР»С‹ `0x21`-`0x24`) Рё РїРёС€РµС‚ РµРіРѕ С†РІРµС‚ РїРѕ Р°РґСЂРµСЃСѓ `0x583C`.
/// РђРґСЂРµСЃ `0x5A28` РїСЂРёРЅР°РґР»РµР¶РёС‚ РїР°РЅРµР»Рё РєРѕРєРїРёС‚Р°: РЅР° РєР°СЂС‚Р°С… Рё СЌРєСЂР°РЅРµ РєР°РїРёС‚Р°РЅР°
/// С‚Р°Рј Р»РµР¶Р°С‚ Р°С‚СЂРёР±СѓС‚С‹ С‚РµРєСЃС‚Р°, РїРѕСЌС‚РѕРјСѓ С‡РёС‚Р°С‚СЊ РµРіРѕ РЅР° СЌС‚РёС… СЌРєСЂР°РЅР°С… РЅРµР»СЊР·СЏ.
pub(super) const DANGER_SCREEN_ATTR: u16 = 0x583C;

/// РџСЂРѕС‡РёС‚Р°С‚СЊ С‚РµРєСѓС‰РёР№ С†РІРµС‚ РёРЅРґРёРєР°С‚РѕСЂР° РѕРїР°СЃРЅРѕСЃС‚Рё СЃ СЌРєСЂР°РЅР°.
pub(super) fn read_danger(mem: &[u8]) -> Danger {
    let screen = mem
        .get(crate::flight::Z80_WHAT_ON_SCREEN)
        .copied()
        .unwrap_or(0);
    let at = if screen >= 4 {
        DANGER_SCREEN_ATTR
    } else {
        DANGER_ATTR
    };
    Danger::from_attribute(mem.get(at as usize).copied().unwrap_or(0))
}

/// РџСЂРѕС‡РёС‚Р°С‚СЊ 24-Р±РёС‚РЅСѓСЋ РєРѕРѕСЂРґРёРЅР°С‚Сѓ РєР°Рє С†РµР»РѕРµ С‡РёСЃР»Рѕ РµРґРёРЅРёС† РёРіСЂС‹.
fn read_game_coordinate(b: &[u8]) -> i32 {
    if b.len() < 3 {
        return 0;
    }
    let mag = (((b[2] & 0x7F) as i32) << 16) | ((b[1] as i32) << 8) | b[0] as i32;
    if b[2] & 0x80 != 0 { -mag } else { mag }
}

/// РљРѕРѕСЂРґРёРЅР°С‚Р° С‚РµР»Р° РґР»СЏ РєРѕРјРїР°СЃР° РІ С„РѕСЂРјР°С‚Рµ Р·РЅР°Рє-РІРµР»РёС‡РёРЅР° Z80.
///
/// РЎС‚Р°СЂС€РёР№ Р±РёС‚ С‚СЂРµС‚СЊРµРіРѕ Р±Р°Р№С‚Р° вЂ” Р·РЅР°Рє, РѕСЃС‚Р°Р»СЊРЅС‹Рµ СЃРµРјСЊ Р±РёС‚РѕРІ вЂ” С‡Р°СЃС‚СЊ РІРµР»РёС‡РёРЅС‹.
/// РќР°С‚РёРІРЅС‹Р№ СЂР°СЃС‡С‘С‚ РёСЃРїРѕР»СЊР·СѓРµС‚ РІСЃРµ 24 Р±РёС‚Р°: РЅР° Р±РѕР»СЊС€РёС… СЂР°СЃСЃС‚РѕСЏРЅРёСЏС… СЃС‚Р°СЂС€РёР№ Р±Р°Р№С‚
/// Р·Р°РјРµС‚РЅРѕ РІР»РёСЏРµС‚ РЅР° РЅР°РїСЂР°РІР»РµРЅРёРµ.
fn read_compass_coordinate(b: &[u8]) -> i32 {
    if b.len() < 3 {
        return 0;
    }
    let mag = (((b[2] & 0x7F) as i32) << 16) | ((b[1] as i32) << 8) | b[0] as i32;
    if b[2] & 0x80 != 0 { -mag } else { mag }
}


