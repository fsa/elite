// Чтение сохранения игры и его декодирование
// Модуль находится в разработке
mod storage;
mod state;
mod commodity;
mod equipment;
mod laser;
mod rating;
mod rank;
mod tenths;

pub use storage::MemoryStorage;
#[allow(unused_imports)]
pub use storage::Storage;
pub use state::State;
pub use commodity::Commodity;
pub use equipment::Equipment;
pub use laser::{Laser, LaserPosition};
pub use rating::Rating;
pub use rank::Rank;
