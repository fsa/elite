//! `stru_6398` (адрес 0x6398).
//!
//! Модель из таблицы `AdrDataShips` версии Кладова. Отдельная модель без
//! канонического названия; подпись `Interceptor` для витрины задана локально,
//! в ROM имени нет.

use super::{Edge, Face, FaceStyle, Ship, Stats, Vertex};

pub(super) static SHIP_STRU_6398: Ship = Ship {
    name: "stru_6398",
    full_name: "Interceptor",
    addr: 0x6398,
    category: 2,
    tintable: true,
    stats: Stats {
        cargo: 0, collision: 40, fire_chance: 254,
        max_speed: 39, energy: 144, cash: 250,
        launch: 2, size: 23, flags: 140,
        factor: 1, laser: 0, rating: 1152,
    },
    vertices: &[
        Vertex { x: 0, y: 0, z: 80, lod: 0x1f, faces: [1, 255] },
        Vertex { x: 20, y: 7, z: 20, lod: 0x1f, faces: [2, 119] },
        Vertex { x: -20, y: 7, z: 20, lod: 0x1e, faces: [19, 119] },
        Vertex { x: 20, y: -7, z: 20, lod: 0x1e, faces: [2, 255] },
        Vertex { x: -20, y: -7, z: 20, lod: 0x1e, faces: [19, 136] },
        Vertex { x: 40, y: 12, z: -20, lod: 0x1f, faces: [36, 119] },
        Vertex { x: -40, y: 12, z: -20, lod: 0x1e, faces: [53, 119] },
        Vertex { x: 40, y: -12, z: -20, lod: 0x1e, faces: [36, 136] },
        Vertex { x: -40, y: -12, z: -20, lod: 0x1e, faces: [53, 136] },
        Vertex { x: 60, y: 15, z: -40, lod: 0x1f, faces: [70, 119] },
        Vertex { x: -60, y: 15, z: -40, lod: 0x1e, faces: [86, 119] },
        Vertex { x: 60, y: -15, z: -40, lod: 0x1e, faces: [70, 136] },
        Vertex { x: -60, y: -15, z: -40, lod: 0x1e, faces: [86, 136] },
        Vertex { x: 30, y: 10, z: -35, lod: 0x1f, faces: [102, 119] },
        Vertex { x: -30, y: 10, z: -35, lod: 0x1e, faces: [102, 119] },
        Vertex { x: 30, y: -10, z: -35, lod: 0x1e, faces: [102, 136] },
        Vertex { x: -30, y: -10, z: -35, lod: 0x1e, faces: [102, 136] },
        Vertex { x: 0, y: 8, z: -32, lod: 0x1f, faces: [102, 119] },
        Vertex { x: 0, y: -8, z: -32, lod: 0x1e, faces: [102, 136] },
        Vertex { x: -30, y: 0, z: -35, lod: 0x1d, faces: [102, 102] },
        Vertex { x: 30, y: 0, z: -35, lod: 0x1c, faces: [102, 102] },
        Vertex { x: -50, y: 8, z: -37, lod: 0x1d, faces: [102, 102] },
        Vertex { x: 50, y: 8, z: -37, lod: 0x1c, faces: [102, 102] },
        Vertex { x: -50, y: -8, z: -37, lod: 0x1c, faces: [102, 102] },
        Vertex { x: 50, y: -8, z: -37, lod: 0x1c, faces: [102, 102] },
        Vertex { x: 0, y: -8, z: 20, lod: 0x1d, faces: [40, 56] },
        Vertex { x: 5, y: -10, z: 0, lod: 0x1d, faces: [40, 56] },
        Vertex { x: -5, y: -9, z: 10, lod: 0x1d, faces: [40, 56] },
        Vertex { x: 0, y: -11, z: -15, lod: 0x1d, faces: [40, 56] },
    ],
    edges: &[
        Edge { lod: 0x1f, v: [1, 0], faces: 0x70 },
        Edge { lod: 0x1f, v: [2, 0], faces: 0x71 },
        Edge { lod: 0x1f, v: [3, 0], faces: 0x80 },
        Edge { lod: 0x1f, v: [4, 0], faces: 0x81 },
        Edge { lod: 0x1f, v: [5, 1], faces: 0x72 },
        Edge { lod: 0x1f, v: [6, 2], faces: 0x73 },
        Edge { lod: 0x1f, v: [7, 3], faces: 0x82 },
        Edge { lod: 0x1f, v: [8, 4], faces: 0x83 },
        Edge { lod: 0x1f, v: [9, 5], faces: 0x74 },
        Edge { lod: 0x1f, v: [10, 6], faces: 0x75 },
        Edge { lod: 0x1f, v: [11, 7], faces: 0x84 },
        Edge { lod: 0x1f, v: [12, 8], faces: 0x85 },
        Edge { lod: 0x1f, v: [11, 9], faces: 0x64 },
        Edge { lod: 0x1f, v: [13, 9], faces: 0x76 },
        Edge { lod: 0x1f, v: [12, 10], faces: 0x65 },
        Edge { lod: 0x1f, v: [14, 10], faces: 0x76 },
        Edge { lod: 0x1f, v: [15, 11], faces: 0x86 },
        Edge { lod: 0x1f, v: [13, 17], faces: 0x76 },
        Edge { lod: 0x1f, v: [14, 17], faces: 0x76 },
        Edge { lod: 0x1f, v: [12, 16], faces: 0x86 },
        Edge { lod: 0x1f, v: [15, 18], faces: 0x86 },
        Edge { lod: 0x1f, v: [18, 16], faces: 0x86 },
        Edge { lod: 0xd, v: [27, 26], faces: 0x88 },
        Edge { lod: 0xe, v: [26, 25], faces: 0x88 },
        Edge { lod: 0xe, v: [28, 27], faces: 0x88 },
        // Модификация модели: задние треугольники двигателей — отдельные грани
        // 9/10 со стилем EngineGlowRed. Рёбра также входят в грань 6, чтобы задняя
        // грань имела корректный контур/окклюзию; свечение рисуется поверх неё.
        Edge { lod: 0xe, v: [21, 19], faces: 0x96 },
        Edge { lod: 0xe, v: [23, 19], faces: 0x96 },
        Edge { lod: 0xe, v: [22, 20], faces: 0xa6 },
        Edge { lod: 0xe, v: [24, 20], faces: 0xa6 },
        Edge { lod: 0xd, v: [24, 22], faces: 0xa6 },
        Edge { lod: 0xd, v: [23, 21], faces: 0x96 },
        // Модификация модели: невидимые закрывающие рёбра для узких боковых
        // граней 0-5. Они нужны только для контура заливки; lod=0 скрывает линию.
        Edge { lod: 0x00, v: [1, 3], faces: 0x20 }, // грани 0, 2
        Edge { lod: 0x00, v: [2, 4], faces: 0x31 }, // грани 1, 3
        Edge { lod: 0x00, v: [5, 7], faces: 0x42 }, // грани 2, 4
        Edge { lod: 0x00, v: [6, 8], faces: 0x53 }, // грани 3, 5
    ],
    faces: &[
        Face { nx: 24, ny: 0, nz: 18, flags: 0x1f },
        Face { nx: -24, ny: 0, nz: 18, flags: 0x9e },
        Face { nx: 24, ny: 0, nz: 12, flags: 0x1f },
        Face { nx: -24, ny: 0, nz: 12, flags: 0x9e },
        Face { nx: 10, ny: 0, nz: 10, flags: 0x1f },
        Face { nx: -10, ny: 0, nz: 10, flags: 0x9e },
        Face { nx: 0, ny: 0, nz: -40, flags: 0x3f },
        Face { nx: 0, ny: 10, nz: 1, flags: 0x1f },
        Face { nx: 0, ny: -10, nz: 1, flags: 0x5e },
        // Модификация модели: задние треугольники двигателей.
        Face { nx: 0, ny: 0, nz: -40, flags: 0x3f },
        Face { nx: 0, ny: 0, nz: -40, flags: 0x3f },
    ],
    // Interceptor — быстрая модель: красные сопла.
    face_styles: &[
        (9, FaceStyle::EngineGlowRed),
        (10, FaceStyle::EngineGlowRed),
    ],
    edge_styles: &[],
};
