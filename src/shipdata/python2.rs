//! `d_Python2` (адрес 0x62c9).
//!
//! Модель из таблицы `AdrDataShips` версии Кладова.

use super::{Edge, Face, FaceStyle, Ship, Stats, Vertex};

pub(super) static SHIP_D_PYTHON2: Ship = Ship {
    name: "d_Python2",
    full_name: "Python (Pirate)",
    addr: 0x62c9,
    category: 3,
    tintable: true,
    stats: Stats {
        cargo: 2, collision: 80, fire_chance: 150,
        max_speed: 20, energy: 250, cash: 200,
        launch: 83, size: 40, flags: 140,
        factor: 0, laser: 8, rating: 896,
    },
    vertices: &[
        Vertex { x: 0, y: -48, z: 48, lod: 0x1f, faces: [50, 118] },
        Vertex { x: 0, y: 48, z: 48, lod: 0x1e, faces: [16, 84] },
        Vertex { x: 96, y: 0, z: -16, lod: 0x1f, faces: [255, 255] },
        Vertex { x: -96, y: 0, z: -16, lod: 0x1e, faces: [255, 255] },
        Vertex { x: 0, y: 48, z: -32, lod: 0x1f, faces: [84, 152] },
        Vertex { x: 0, y: -48, z: -32, lod: 0x1e, faces: [118, 186] },
        Vertex { x: -48, y: 0, z: -112, lod: 0x1f, faces: [184, 204] },
        Vertex { x: 48, y: 0, z: -112, lod: 0x1e, faces: [169, 204] },
        Vertex { x: 0, y: 0, z: 224, lod: 0x1f, faces: [16, 255] },
        Vertex { x: 0, y: 24, z: -112, lod: 0x1f, faces: [137, 204] },
        Vertex { x: 0, y: -24, z: -112, lod: 0x1e, faces: [186, 204] },
        // Модификация модели: центральный ромб двигателя на корме.
        Vertex { x: 0, y: 12, z: -112, lod: 0xb, faces: [221, 255] },
        Vertex { x: -24, y: 0, z: -112, lod: 0x9, faces: [221, 255] },
        Vertex { x: 0, y: -12, z: -112, lod: 0xb, faces: [221, 255] },
        Vertex { x: 24, y: 0, z: -112, lod: 0x8, faces: [221, 255] },
    ],
    edges: &[
        Edge { lod: 0x1f, v: [8, 0], faces: 0x32 },
        Edge { lod: 0x1f, v: [8, 3], faces: 0x20 },
        Edge { lod: 0x1f, v: [8, 2], faces: 0x31 },
        Edge { lod: 0x1f, v: [8, 1], faces: 0x10 },
        Edge { lod: 0x1f, v: [4, 2], faces: 0x95 },
        Edge { lod: 0x1f, v: [2, 1], faces: 0x51 },
        Edge { lod: 0x1f, v: [2, 0], faces: 0x73 },
        Edge { lod: 0x1f, v: [3, 1], faces: 0x40 },
        Edge { lod: 0x1f, v: [3, 0], faces: 0x62 },
        Edge { lod: 0x1f, v: [5, 2], faces: 0xa7 },
        Edge { lod: 0x1f, v: [4, 3], faces: 0x84 },
        Edge { lod: 0x1f, v: [5, 3], faces: 0xb6 },
        Edge { lod: 0x1f, v: [7, 2], faces: 0xa9 },
        Edge { lod: 0x1f, v: [6, 3], faces: 0xb8 },
        Edge { lod: 0x1f, v: [9, 6], faces: 0xc8 },
        Edge { lod: 0x1f, v: [9, 7], faces: 0xc9 },
        Edge { lod: 0x1f, v: [10, 7], faces: 0xca },
        Edge { lod: 0x1f, v: [10, 6], faces: 0xcb },
        Edge { lod: 0x1f, v: [9, 4], faces: 0x98 },
        Edge { lod: 0x1f, v: [10, 5], faces: 0xba },
        Edge { lod: 0x1f, v: [4, 1], faces: 0x54 },
        Edge { lod: 0x1f, v: [5, 0], faces: 0x76 },
        Edge { lod: 0x9, v: [9, 3], faces: 0x88 },
        Edge { lod: 0x9, v: [10, 3], faces: 0xbb },
        Edge { lod: 0x9, v: [9, 2], faces: 0x99 },
        Edge { lod: 0x9, v: [10, 2], faces: 0xaa },
        // Модификация модели: ромб двигателя — вырез в задней грани 12 и
        // видимая обводка грани 13, как у Asp MK II. Рёбра остаются в обеих
        // гранях, поэтому линия не пропадает при изменении ракурса.
        Edge { lod: 0xb, v: [11, 12], faces: 0xcd },
        Edge { lod: 0x9, v: [12, 13], faces: 0xcd },
        Edge { lod: 0x9, v: [13, 14], faces: 0xcd },
        Edge { lod: 0x8, v: [14, 11], faces: 0xcd },
    ],
    faces: &[
        Face { nx: -27, ny: 40, nz: 11, flags: 0x9f },
        Face { nx: 27, ny: 40, nz: 11, flags: 0x1e },
        Face { nx: -27, ny: -40, nz: 11, flags: 0xde },
        Face { nx: 27, ny: -40, nz: 11, flags: 0x5e },
        Face { nx: -19, ny: 38, nz: 0, flags: 0x9f },
        Face { nx: 19, ny: 38, nz: 0, flags: 0x1e },
        Face { nx: -19, ny: -38, nz: 0, flags: 0xde },
        Face { nx: 19, ny: -38, nz: 0, flags: 0x5e },
        Face { nx: -25, ny: 37, nz: -11, flags: 0xbf },
        Face { nx: 25, ny: 37, nz: -11, flags: 0x3e },
        Face { nx: 25, ny: -37, nz: -11, flags: 0x7e },
        Face { nx: -25, ny: -37, nz: -11, flags: 0xfe },
        Face { nx: 0, ny: 0, nz: -112, flags: 0x3f },
        // Модификация модели: центральный ромб двигателя в корме.
        Face { nx: 0, ny: 0, nz: -112, flags: 0x3f },
    ],
    // Python медленный, но грузовой и мощный: янтарное сопло с медленной
    // пульсацией отличает его от быстрых кораблей.
    face_styles: &[(13, FaceStyle::EngineGlowAmber)],
    edge_styles: &[],
};
