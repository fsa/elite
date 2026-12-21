//! Облака частиц после уничтожения объекта.
//!
//! Оригинал печатает взрыв одним кадром (`PrnExplodeObj` по биту 4 `oFlags`),
//! поэтому нативно его не поймать. Зато `FireLaser` перед `DestroyObj` пишет в
//! `oEnerg` слота `0xFF`, и это состояние живёт до следующего игрового такта.
//! По переходу `не 0xFF -> 0xFF` модуль создаёт облако частиц в координатах
//! вида; оно стартует примерно с размера объекта и расширяется.
//!
//! Для энергетической бомбы оригинал помечает объекты битом 4 `oFlags`, а затем
//! объект исчезает отдельным шагом (часто обнулением слота без `0xFF`). Поэтому
//! на фронте подрыва бомбы запоминаем живые слоты и создаём взрыв только когда
//! такой слот действительно исчезает.

use crate::render3d::Rotation;

use super::memory::{slot_base, Z80_OENERG_DESTROYED, Z80_SLOT_COUNT, Z80_SLOT_OENERG};
use super::rng::Rng;
use super::scene;

/// Сколько секунд живёт облако.
pub(super) const EXPLOSION_TIME: f32 = 2.0;
/// Минимальный радиус облака.
const MIN_RADIUS: f32 = 12.0;
/// Число частиц в облаке.
const MIN_PARTICLES: usize = 12;
const MAX_PARTICLES: usize = 40;
/// Затухание скорости частиц, 1/с.
const DRAG: f32 = 1.6;

pub(super) struct Particle {
    pub(super) offset: [f32; 3],
    velocity: [f32; 3],
}

pub(super) struct Cloud {
    pub(super) center: [f32; 3],
    pub(super) age: f32,
    pub(super) particles: Vec<Particle>,
}

#[derive(Clone, Copy)]
struct BombPending {
    pos: [f32; 3],
    radius: f32,
}

pub(super) struct Explosions {
    pub(super) clouds: Vec<Cloud>,
    prev_energ: Option<[u8; Z80_SLOT_COUNT]>,
    last_pose: [Option<([f32; 3], f32)>; Z80_SLOT_COUNT],
    bomb_pending: [Option<BombPending>; Z80_SLOT_COUNT],
    bomb_window: u16,
    rng: Rng,
}

impl Explosions {
    pub(super) fn new() -> Self {
        Explosions {
            clouds: Vec::new(),
            prev_energ: None,
            last_pose: [None; Z80_SLOT_COUNT],
            bomb_pending: [None; Z80_SLOT_COUNT],
            bomb_window: 0,
            rng: Rng::new(0x0E4F_1051),
        }
    }

    pub(super) fn reset(&mut self) {
        self.clouds.clear();
        self.prev_energ = None;
        self.last_pose = [None; Z80_SLOT_COUNT];
        self.bomb_pending = [None; Z80_SLOT_COUNT];
        self.bomb_window = 0;
    }

    /// Запомнить живые объекты в момент подрыва энергетической бомбы.
    ///
    /// Взрыв не создаём сразу: объект может ещё отображаться. Ждём фактического
    /// исчезновения слота, чтобы взрыв появился после исчезновения и только для
    /// уничтоженных объектов.
    pub(super) fn mark_energy_bomb(&mut self, mem: &[u8]) {
        // Окно наблюдения после подрыва: исчезновение происходит не в тот же кадр.
        self.bomb_window = 240;
        for i in 0..Z80_SLOT_COUNT {
            let base = slot_base(i);
            let energ = mem.get(base + Z80_SLOT_OENERG).copied().unwrap_or(0);
            let was_alive = self
                .prev_energ
                .is_some_and(|prev| prev[i] != 0 && prev[i] != Z80_OENERG_DESTROYED)
                || (energ != 0 && energ != Z80_OENERG_DESTROYED);
            if !was_alive {
                continue;
            }
            let pose = scene::slot_pose(mem, base).or(self.last_pose[i]);
            if let Some((pos, radius)) = pose {
                self.bomb_pending[i] = Some(BombPending { pos, radius });
            }
        }
    }

    /// Найти уничтоженные слоты и создать облака.
    ///
    /// Обычное уничтожение: переход `oEnerg` в `0xFF`.
    /// Энергобомба: слот, живший в момент подрыва, позже стал пустым (`oEnerg == 0`).
    /// Взрыв по бомбе создаётся только на фактическом исчезновении.
    pub(super) fn observe(&mut self, mem: &[u8]) {
        let mut energy = [0u8; Z80_SLOT_COUNT];
        for (i, e) in energy.iter_mut().enumerate() {
            *e = mem
                .get(slot_base(i) + Z80_SLOT_OENERG)
                .copied()
                .unwrap_or(0);
        }

        let prev = self.prev_energ.unwrap_or(energy);
        for i in 0..Z80_SLOT_COUNT {
            let base = slot_base(i);
            let pose = scene::slot_pose(mem, base);
            if let Some(pose) = pose {
                self.last_pose[i] = Some(pose);
            }

            if prev[i] != Z80_OENERG_DESTROYED && energy[i] == Z80_OENERG_DESTROYED {
                if let Some((pos, radius)) = pose.or(self.last_pose[i]) {
                    self.spawn(pos, radius);
                }
                self.bomb_pending[i] = None;
                self.last_pose[i] = None;
                continue;
            }

            if let Some(mut pending) = self.bomb_pending[i] {
                if let Some((pos, radius)) = pose {
                    pending.pos = pos;
                    pending.radius = radius;
                }

                if energy[i] == 0 {
                    let was_teleport = (0xA0..=0xA7).contains(&prev[i]);
                    if prev[i] != 0 && !was_teleport {
                        self.spawn(pending.pos, pending.radius);
                    }
                    self.bomb_pending[i] = None;
                    self.last_pose[i] = None;
                } else if energy[i] == Z80_OENERG_DESTROYED {
                    // Обычный путь обработает/обработал переход.
                    self.bomb_pending[i] = None;
                } else {
                    // Ещё жив: не взрываем. Ждём исчезновения в окне бомбы.
                    self.bomb_pending[i] = Some(pending);
                }
                continue;
            }

            if energy[i] == 0 {
                self.last_pose[i] = None;
            }
        }

        if self.bomb_window > 0 {
            self.bomb_window -= 1;
            if self.bomb_window == 0 {
                self.bomb_pending = [None; Z80_SLOT_COUNT];
            }
        }

        self.prev_energ = Some(energy);
    }

    pub(super) fn tick(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let drag = (1.0 - DRAG * dt).max(0.0);
        for cloud in &mut self.clouds {
            cloud.age += dt;
            for p in &mut cloud.particles {
                for k in 0..3 {
                    p.offset[k] += p.velocity[k] * dt;
                    p.velocity[k] *= drag;
                }
            }
        }
        self.clouds.retain(|c| c.age < EXPLOSION_TIME);
    }

    pub(super) fn tick_world(&mut self, turn: &Rotation, delta_z: f32) {
        for cloud in &mut self.clouds {
            cloud.center = turn.apply(cloud.center);
            cloud.center[2] = toward_zero(cloud.center[2], delta_z);
            for p in &mut cloud.particles {
                p.offset = turn.apply(p.offset);
            }
        }
    }

    pub(super) fn tick_death(&mut self, delta_z: f32) {
        for cloud in &mut self.clouds {
            cloud.center[2] += delta_z;
        }
    }

    fn spawn(&mut self, center: [f32; 3], model_radius: f32) {
        let radius = model_radius.max(MIN_RADIUS);
        let count = ((radius / 3.0) as usize).clamp(MIN_PARTICLES, MAX_PARTICLES);
        let mut particles = Vec::with_capacity(count);
        for _ in 0..count {
            let dir = random_dir(&mut self.rng);
            let start = radius * (0.05 + 0.95 * self.rng.next_f32());
            let speed = radius * (0.9 + 1.4 * self.rng.next_f32()) / EXPLOSION_TIME;
            particles.push(Particle {
                offset: [dir[0] * start, dir[1] * start, dir[2] * start],
                velocity: [dir[0] * speed, dir[1] * speed, dir[2] * speed],
            });
        }
        if self.clouds.len() >= Z80_SLOT_COUNT {
            self.clouds.remove(0);
        }
        self.clouds.push(Cloud {
            center,
            age: 0.0,
            particles,
        });
    }
}

fn toward_zero(v: f32, step: f32) -> f32 {
    if v.abs() <= step {
        0.0
    } else if v > 0.0 {
        v - step
    } else {
        v + step
    }
}

fn random_dir(rng: &mut Rng) -> [f32; 3] {
    loop {
        let v = [
            rng.next_f32() * 2.0 - 1.0,
            rng.next_f32() * 2.0 - 1.0,
            rng.next_f32() * 2.0 - 1.0,
        ];
        let len2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
        if len2 > 1e-4 && len2 <= 1.0 {
            let inv = 1.0 / len2.sqrt();
            return [v[0] * inv, v[1] * inv, v[2] * inv];
        }
    }
}