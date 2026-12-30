use super::storage::Storage;
use super::tenths::Tenths;
use super::{Commodity,Equipment,Laser,LaserPosition,Rating,Rank};

pub const SAVE_SIZE: usize = 102;

pub struct State<S: Storage> {
    storage: S,
}

#[allow(dead_code)]
impl<S: Storage> State<S> {
    pub fn new(storage: S) -> Self {
        Self { storage }
    }

    fn data(&self) -> &[u8; SAVE_SIZE] {
        self.storage.as_bytes()
    }

    // Имя пилота (#00–#0A)
    pub fn pilot_name(&self) -> String {
        let bytes = &self.data()[0x00..0x0B];

        let end = bytes
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(bytes.len());

        String::from_utf8_lossy(&bytes[..end])
            .trim()
            .to_string()
    }

    // Правовой статус (#0B)
    pub fn legal_status(&self) -> u8 {
        self.data()[0x0B]
    }

    // Очки боевого опыта (#0C–#0E)
    pub fn rating_points(&self) -> u32 {
        let value = u32::from_le_bytes([
            self.data()[0x0C],
            self.data()[0x0D],
            self.data()[0x0E],
            0,
        ]);

        value & 0x3F_FFFF
    }

    pub fn rating_data(&self) -> [u8; 3] {
        self.data()[0x0C..0x0F].try_into().unwrap()
    }

    pub fn rating(&self) -> Rating {
        Rating::from_points(self.rating_points())
    }

    // Воинское звание (#0E, #3B)
    pub fn rank(&self) -> Option<String> {
        let rating2 = self.data()[0x0E];

        if self.data()[0x3B] == 0 || rating2 & 0x80 == 0 {
            return None;
        }

        let value = (rating2 >> 1) & 0x07;
        let rank = Rank::from_value(value)?;

        let mut name = rank.name().to_string();

        if rating2 & 0x40 != 0 {
            name.push_str(" (In Reserve)");
        }

        Some(name)
    }

    // Число гиперпереходов (#0F–#10)
    // Старший бит второго байта является отдельным флагом.
    pub fn hyperjumps(&self) -> u16 {
        let value = self.read_u16(0x0F);
        value & 0x7FFF
    }

    // Флаг выдачи миссии при следующем гиперпереходе
    pub fn mission_pending(&self) -> bool {
        self.data()[0x10] & 0x80 != 0
    }

    // Номер галактики (#11), нумерация с нуля
    pub fn galaxy_number(&self) -> u8 {
        self.data()[0x11]+1
    }

    // Деньги (#12–#15)
    pub fn credits(&self) -> Tenths {
        let high = self.read_u16(0x12) as u32;
        let low = self.read_u16(0x14) as u32;

        Tenths(high * 10_000 + low)
    }

    // Торговый seed (#16)
    pub fn market_seed(&self) -> u8 {
        self.data()[0x16]
    }

    // Содержимое трюма (#17–#27)
    pub fn cargo(&self) -> impl Iterator<Item = (Commodity, u8)> + '_ {
        Commodity::all()
            .map(|commodity| {
                (commodity, self.data()[0x17 + commodity.index()])
            })
    }

   // Свободное место в трюме (#28)
    pub fn free_cargo(&self) -> u8 {
        self.data()[0x28]
    }

    // Лазеры (#29–#2C)
    pub fn lasers(&self) -> impl Iterator<Item = String> + '_ {
        [
            LaserPosition::Front,
            LaserPosition::Rear,
            LaserPosition::Left,
            LaserPosition::Right,
        ]
        .into_iter()
        .filter_map(|position| {
            decode_laser(self.laser_value(position)).map(|laser| {
                format!("{} {}", position.name(), laser.name())
            })
        })
    }

    #[allow(dead_code)]
    pub fn has_laser(&self, position: LaserPosition) -> bool {
        self.laser_value(position) != 0
    }

    pub fn laser_value(&self, position: LaserPosition) -> u8 {
        let offset = match position {
            LaserPosition::Front => 0x29,
            LaserPosition::Rear => 0x2A,
            LaserPosition::Left => 0x2B,
            LaserPosition::Right => 0x2C,
        };

        self.data()[offset]
    }

    // Состояние миссии 1 (#2D)
    pub fn mission1_state(&self) -> u8 {
        self.data()[0x2D]
    }

    // Топливо (#2E)
    pub fn fuel(&self) -> Tenths {
        Tenths(self.data()[0x2E] as u32)
    }

    // Количество ракет (#2F)
    pub fn missiles(&self) -> u8 {
        self.data()[0x2F]
    }

    // Оборудование корабля
    pub fn equipment(&self) -> impl Iterator<Item = (Equipment, u8)> + '_ {
        Equipment::all().map(|equipment| {
            let value = match equipment {
                Equipment::LargeCargoBay => self.data()[0x30],
                Equipment::EcmSystem => self.data()[0x31],
                Equipment::FuelScoops => self.data()[0x34],
                Equipment::EscapePod => self.data()[0x35],
                Equipment::EnergyBomb => self.data()[0x36],
                Equipment::EnergyUnit => self.data()[0x37],
                Equipment::DockingComputer => self.data()[0x38],
                Equipment::GalacticHyperspace => self.data()[0x39],
            };

            (equipment, equipment_quantity(value))
        })
    }

    // Это корабль Cobra Mk IV (#3A)
    pub fn is_cobra_mk4(&self) -> bool {
        self.data()[0x3A] != 0
    }

    // Seed для галактики (#3C-41)
    pub fn galaxy_seed(&self) -> [u8; 6] {
        self.data()[0x3C..0x42].try_into().unwrap()
    }

    // Снимок текущей планетной системы .(#42-#47)
    pub fn planet_data(&self) -> [u8; 6] {
        self.data()[0x42..0x48].try_into().unwrap()
    }
    // Координата Y текущей планетной системы
    pub fn planet_y(&self) -> u8 {
        self.data()[0x43]
    }
    // Координата X текущей планетной системы
    pub fn planet_x(&self) -> u8 {
        self.data()[0x45]
    }

    // Технологический уровень планеты (#48)
    pub fn planet_tech_level(&self) -> u8 {
        self.data()[0x48]
    }

    // Тип правительства (#49)
    pub fn planet_government(&self) -> u8 {
        self.data()[0x49]
    }

    // Количество товара на станции (#4A–#5A)
    pub fn market(&self) -> impl Iterator<Item = (Commodity, u8)> + '_ {
        Commodity::all()
            .map(|commodity| {
                (commodity, self.data()[0x4A + commodity.index()])
            })
    }

    // Этап миссии 3 (#5B)
    pub fn mission3_state(&self) -> u8 {
        self.data()[0x5B] & 0x07
    }
    // База в миссии 3 уничтожена
    pub fn mission3_station_destroyed(&self) -> bool {
        self.data()[0x5B] & 0x08 != 0
    }

    // Байт миссий и дополнительного оборудования для них (#5C)
    pub fn has_ecm_system_jammer(&self) -> bool {
        self.data()[0x5C] & 0x80 != 0
    }

    // Координаты солнца (#5D-#65)
    pub fn sun_coordinates(&self) -> [u8; 9] {
        self.data()[0x5D..0x66].try_into().unwrap()
    }

    pub fn has_cloaking_device(&self) -> bool {
        self.data()[0x5C] & 0x40 != 0
    }

    pub fn mission1_flag(&self) -> bool {
        self.data()[0x5C] & 0x01 != 0
    }

    pub fn mission2_flag(&self) -> bool {
        self.data()[0x5C] & 0x02 != 0
    }

    pub fn mission3_flag(&self) -> bool {
        self.data()[0x5C] & 0x04 != 0
    }

    pub fn mission3_completed(&self) -> bool {
        self.data()[0x5C] & 0x08 != 0
    }

    pub fn no_trade(&self) -> bool {
        self.data()[0x5C] & 0x20 != 0
    }

    // Чтение двух байтов в формате little-endian
    fn read_u16(&self, offset: usize) -> u16 {
        u16::from_le_bytes([
            self.data()[offset],
            self.data()[offset + 1],
        ])
    }

    // Доступ к исходным данным
    #[allow(dead_code)]
    pub fn as_bytes(&self) -> &[u8; SAVE_SIZE] {
        self.data()
    }

    /// Изменяемый доступ к блоку через [`Storage`]: запись сразу попадает
    /// в хранилище (в том числе в память эмулятора для [`super::EmulatorStorage`]).
    #[allow(dead_code)]
    pub fn as_bytes_mut(&mut self) -> &mut [u8; SAVE_SIZE] {
        self.storage.as_bytes_mut()
    }
}

// Пересчёт единиц оборудование по данным
fn equipment_quantity(value: u8) -> u8 {
    if value == 0 {
        0
    } else {
        (!value & 0x7F) + 1
    }
}

fn decode_laser(value: u8) -> Option<Laser> {
    match value {
        0x01 => Some(Laser::Pulse),
        0x02 => Some(Laser::Beam),
        0x03 => Some(Laser::Military),
        0x04 => Some(Laser::Mining),
        0x42 => Some(Laser::Super),
        _ => None,
    }
}
