//! `d_Viper` (адрес 0x6284).
//!
//! Модель из таблицы `AdrDataShips` версии Кладова.

use super::{Edge, Face, FaceStyle, Ship, Stats, Vertex};

pub(super) static SHIP_D_VIPER: Ship = Ship {
    name: "d_Viper",
    full_name: "Viper",
    addr: 0x6284,
    category: 2,
    tintable: true,
    stats: Stats {
        cargo: 0, collision: 75, fire_chance: 120,
        max_speed: 32, energy: 140, cash: 0,
        launch: 2, size: 23, flags: 194,
        factor: 1, laser: 0, rating: 80,
    },
    vertices: &[
        Vertex { x: 0, y: 0, z: 72, lod: 0x1f, faces: [33, 255] },
        Vertex { x: 0, y: 16, z: 24, lod: 0x1f, faces: [22, 34] },
        Vertex { x: 0, y: -16, z: 24, lod: 0x1e, faces: [67, 85] },
        Vertex { x: 48, y: 0, z: -24, lod: 0x1f, faces: [66, 255] },
        Vertex { x: -48, y: 0, z: -24, lod: 0x1e, faces: [49, 0] },
        Vertex { x: 24, y: -16, z: -24, lod: 0x1f, faces: [84, 0] },
        Vertex { x: -24, y: -16, z: -24, lod: 0x1e, faces: [53, 0] },
        Vertex { x: 24, y: 16, z: -24, lod: 0x1e, faces: [38, 0] },
        Vertex { x: -24, y: 16, z: -24, lod: 0x1e, faces: [22, 0] },
        Vertex { x: -32, y: 0, z: -24, lod: 0x13, faces: [0, 0] },
        Vertex { x: 32, y: 0, z: -24, lod: 0x12, faces: [0, 0] },
        Vertex { x: 8, y: 8, z: -24, lod: 0x13, faces: [0, 0] },
        Vertex { x: -8, y: 8, z: -24, lod: 0x12, faces: [0, 0] },
        Vertex { x: -8, y: -8, z: -24, lod: 0x12, faces: [0, 0] },
        Vertex { x: 8, y: -8, z: -24, lod: 0x12, faces: [0, 0] },
    ],
    edges: &[
        Edge { lod: 0x1f, v: [3, 0], faces: 0x42 },
        Edge { lod: 0x1f, v: [4, 0], faces: 0x31 },
        Edge { lod: 0x1f, v: [8, 7], faces: 0x60 },
        Edge { lod: 0x1f, v: [8, 4], faces: 0x10 },
        Edge { lod: 0x1f, v: [7, 3], faces: 0x20 },
        Edge { lod: 0x1e, v: [1, 0], faces: 0x21 },
        Edge { lod: 0x1e, v: [2, 0], faces: 0x43 },
        Edge { lod: 0x1e, v: [7, 1], faces: 0x62 },
        Edge { lod: 0x1e, v: [8, 1], faces: 0x61 },
        Edge { lod: 0x1e, v: [5, 2], faces: 0x54 },
        Edge { lod: 0x1e, v: [6, 2], faces: 0x53 },
        Edge { lod: 0x1e, v: [6, 5], faces: 0x50 },
        Edge { lod: 0x1e, v: [6, 4], faces: 0x30 },
        Edge { lod: 0x1e, v: [5, 3], faces: 0x40 },
        // Модификация модели: треугольники двигателей в основании входят
        // и в заднюю грань 0, и в отдельные грани 7/8 со свечением.
        Edge { lod: 0x13, v: [12, 9], faces: 0x70 },
        Edge { lod: 0x13, v: [13, 9], faces: 0x70 },
        Edge { lod: 0x13, v: [11, 10], faces: 0x80 },
        Edge { lod: 0x13, v: [14, 10], faces: 0x80 },
        Edge { lod: 0x10, v: [14, 11], faces: 0x80 },
        Edge { lod: 0x10, v: [13, 12], faces: 0x70 },
    ],
    faces: &[
        Face { nx: 0, ny: 0, nz: -48, flags: 0x3f },
        Face { nx: -22, ny: 33, nz: 11, flags: 0x9f },
        Face { nx: 22, ny: 33, nz: 11, flags: 0x1e },
        Face { nx: -22, ny: -33, nz: 11, flags: 0xde },
        Face { nx: 22, ny: -33, nz: 11, flags: 0x5e },
        Face { nx: 0, ny: -32, nz: 0, flags: 0x5f },
        Face { nx: 0, ny: 32, nz: 0, flags: 0x1e },
        // Модификация модели: треугольники двигателей в основании.
        Face { nx: 0, ny: 0, nz: -48, flags: 0x3f },
        Face { nx: 0, ny: 0, nz: -48, flags: 0x3f },
    ],
    // Viper — быстрый перехватчик: оба сопла красные.
    face_styles: &[(7, FaceStyle::EngineGlowRed), (8, FaceStyle::EngineGlowRed)],
    edge_styles: &[],
};
