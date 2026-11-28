//! `stru_63AF` (адрес 0x63af).
//!
//! Модель из таблицы `AdrDataShips` версии Кладова. Отдельная модель без
//! канонического названия; подпись `Scout` для витрины задана локально,
//! в ROM имени нет.

use super::{Edge, Face, FaceStyle, Ship, Stats, Vertex};

pub(super) static SHIP_STRU_63AF: Ship = Ship {
    name: "stru_63AF",
    full_name: "Scout",
    addr: 0x63af,
    category: 4,
    tintable: true,
    stats: Stats {
        cargo: 2, collision: 30, fire_chance: 152,
        max_speed: 34, energy: 140, cash: 100,
        launch: 2, size: 23, flags: 140,
        factor: 1, laser: 22, rating: 335,
    },
    vertices: &[
        Vertex { x: 19, y: 10, z: 45, lod: 0x1f, faces: [1, 154] },
        Vertex { x: -19, y: 10, z: 45, lod: 0x1e, faces: [2, 154] },
        Vertex { x: 19, y: -10, z: 45, lod: 0x1e, faces: [1, 154] },
        Vertex { x: -19, y: -10, z: 45, lod: 0x1e, faces: [2, 255] },
        Vertex { x: 21, y: 8, z: 30, lod: 0x1f, faces: [19, 154] },
        Vertex { x: -21, y: 8, z: 30, lod: 0x1e, faces: [36, 154] },
        Vertex { x: 21, y: -8, z: 30, lod: 0x1e, faces: [19, 154] },
        Vertex { x: -21, y: -8, z: 30, lod: 0x1e, faces: [36, 154] },
        Vertex { x: 25, y: 5, z: 5, lod: 0x1f, faces: [53, 154] },
        Vertex { x: -25, y: 5, z: 5, lod: 0x1e, faces: [70, 154] },
        Vertex { x: 25, y: -5, z: 5, lod: 0x1e, faces: [53, 154] },
        Vertex { x: -25, y: -5, z: 5, lod: 0x1e, faces: [70, 154] },
        Vertex { x: 35, y: 2, z: -20, lod: 0x1f, faces: [55, 154] },
        Vertex { x: -35, y: 2, z: -20, lod: 0x1e, faces: [104, 154] },
        Vertex { x: 35, y: -2, z: -20, lod: 0x1e, faces: [55, 154] },
        Vertex { x: -35, y: -2, z: -20, lod: 0x1e, faces: [104, 154] },
        Vertex { x: 45, y: 0, z: -35, lod: 0x1f, faces: [119, 154] },
        Vertex { x: -45, y: 0, z: -35, lod: 0x1e, faces: [136, 154] },
        Vertex { x: 25, y: 0, z: -30, lod: 0x1f, faces: [154, 171] },
        Vertex { x: -25, y: 0, z: -30, lod: 0x1e, faces: [154, 171] },
        Vertex { x: 0, y: 6, z: -28, lod: 0x1f, faces: [154, 171] },
        Vertex { x: 0, y: -6, z: -28, lod: 0x1e, faces: [154, 171] },
        Vertex { x: 0, y: 0, z: 45, lod: 0x1f, faces: [0, 255] },
        Vertex { x: 0, y: 8, z: 30, lod: 0x1d, faces: [153, 153] },
    ],
    edges: &[
        Edge { lod: 0x1f, v: [1, 0], faces: 0x90 },
        Edge { lod: 0x1f, v: [3, 1], faces: 0x20 },
        Edge { lod: 0x1f, v: [2, 3], faces: 0xa0 },
        Edge { lod: 0x1f, v: [0, 2], faces: 0x10 },
        Edge { lod: 0x1f, v: [4, 0], faces: 0x91 },
        Edge { lod: 0x1f, v: [6, 2], faces: 0xa1 },
        Edge { lod: 0x1f, v: [5, 1], faces: 0x92 },
        Edge { lod: 0x1f, v: [7, 3], faces: 0xa2 },
        Edge { lod: 0x1f, v: [8, 4], faces: 0x93 },
        Edge { lod: 0x1f, v: [9, 5], faces: 0x94 },
        Edge { lod: 0x1f, v: [10, 6], faces: 0xa3 },
        Edge { lod: 0x1f, v: [11, 7], faces: 0xa4 },
        Edge { lod: 0x1f, v: [12, 8], faces: 0x95 },
        Edge { lod: 0x1f, v: [13, 9], faces: 0x96 },
        Edge { lod: 0x1f, v: [14, 10], faces: 0xa5 },
        Edge { lod: 0x1f, v: [15, 11], faces: 0xa6 },
        Edge { lod: 0x1f, v: [12, 16], faces: 0x97 },
        Edge { lod: 0x1f, v: [14, 16], faces: 0xa7 },
        Edge { lod: 0x1f, v: [13, 17], faces: 0x98 },
        Edge { lod: 0x1f, v: [15, 17], faces: 0xa8 },
        Edge { lod: 0x1f, v: [18, 16], faces: 0xa9 },
        Edge { lod: 0x1f, v: [19, 17], faces: 0xa9 },
        Edge { lod: 0x1f, v: [20, 18], faces: 0xb9 },
        Edge { lod: 0x1f, v: [20, 19], faces: 0xb9 },
        Edge { lod: 0x1f, v: [21, 18], faces: 0xba },
        Edge { lod: 0x1f, v: [21, 19], faces: 0xba },
        // Треугольники в носу: остаются в гранях 0/9 и заливаются гранями 12/13.
        Edge { lod: 0x1d, v: [1, 22], faces: 0xc0 },
        Edge { lod: 0x1d, v: [0, 22], faces: 0xc0 },
        Edge { lod: 0x1d, v: [1, 23], faces: 0x9d },
        Edge { lod: 0x1d, v: [0, 23], faces: 0x9d },
        // Конструктивное замыкание контуров новых граней.
        Edge { lod: 0x0, v: [1, 0], faces: 0xdc },
        // Модификация модели: невидимые закрывающие рёбра для боковых граней 1-8.
        // Они нужны только для контура заливки; lod=0 скрывает линию.
        Edge { lod: 0x0, v: [4, 6], faces: 0x31 },   // грани 1, 3
        Edge { lod: 0x0, v: [5, 7], faces: 0x42 },   // грани 2, 4
        Edge { lod: 0x0, v: [8, 10], faces: 0x53 },  // грани 3, 5
        Edge { lod: 0x0, v: [9, 11], faces: 0x64 },  // грани 4, 6
        Edge { lod: 0x0, v: [12, 14], faces: 0x75 }, // грани 5, 7
        Edge { lod: 0x0, v: [13, 15], faces: 0x86 }, // грани 6, 8
    ],
    faces: &[
        Face { nx: 0, ny: 0, nz: 90, flags: 0x1f },
        Face { nx: 46, ny: 0, nz: 18, flags: 0x1f },
        Face { nx: -46, ny: 0, nz: 18, flags: 0x9e },
        Face { nx: 46, ny: 0, nz: 18, flags: 0x1e },
        Face { nx: -46, ny: 0, nz: 18, flags: 0x9e },
        Face { nx: 46, ny: 0, nz: 18, flags: 0x1e },
        Face { nx: -46, ny: 0, nz: 18, flags: 0x9e },
        Face { nx: 46, ny: 0, nz: 18, flags: 0x1e },
        Face { nx: -46, ny: 0, nz: 18, flags: 0x9e },
        Face { nx: 0, ny: 80, nz: -5, flags: 0x3f },
        Face { nx: 0, ny: -80, nz: -5, flags: 0x7e },
        Face { nx: 0, ny: 0, nz: -60, flags: 0x3f },
        // Локальные дополнения: нормали повторяют грани 0 и 9, чтобы
        // треугольники в носу заливались при тех же ракурсах.
        Face { nx: 0, ny: 0, nz: 90, flags: 0x1f },
        Face { nx: 0, ny: 80, nz: -5, flags: 0x3f },
    ],
    face_styles: &[
        // Ромб в корме — уже существующая грань 11; новая геометрия не нужна.
        // Scout быстрый, поэтому сопло красное, как у ракеты.
        (11, FaceStyle::EngineGlowRed),
        (12, FaceStyle::Color(0xFF34_281C)),
        (13, FaceStyle::Color(0xFF34_281C)),
    ],
    edge_styles: &[],
};
