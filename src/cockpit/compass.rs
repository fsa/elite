//! Компас: кольцо и указатель на выбранную цель.

use crate::display::Frame;

use super::geometry::CockpitGeom;
use super::palette::{
    BACKGROUND, COMPASS_PLANET, COMPASS_STATION, COMPASS_SUN, CockpitStyle,
};
use super::values::{
    COMPASS_CIRCLE_MAX_OFFSET, COMPASS_CIRCLE_RADIUS_X2, CockpitValues, CompassCircle,
};

/// Оригинальные растры направлений из таблицы `CompassInd*`.
/// 4 строки по 8 пикселей, как в ZX-версии.
const COMPASS_N_GLYPH: [u8; 4] = [0x09, 0x1A, 0x2C, 0x48];
const COMPASS_S_GLYPH: [u8; 4] = [0x0E, 0x10, 0x08, 0x70];
const COMPASS_W_GLYPH: [u8; 4] = [0x41, 0x82, 0xB4, 0x58];
const COMPASS_E_GLYPH: [u8; 4] = [0x0E, 0x1C, 0x20, 0x1C];

/// Цвета букв направлений межсистемного компаса.
pub(super) const COMPASS_NORTH: u32 = 0xFF7A_9CFF; // север (вверх по карте)
pub(super) const COMPASS_SOUTH: u32 = 0xFFFF_D75A; // юг (вниз по карте)
pub(super) const COMPASS_WEST: u32 = 0xFF5A_D7FF; // запад (влево по карте)
pub(super) const COMPASS_EAST: u32 = 0xFF7A_FF7A; // восток (вправо по карте)

/// Режим круглого компаса в нативном кокпите.
///
/// Это чисто нативный переключатель: он не посылает клавиши Z80 и не меняет
/// режим сканера в эмуляторе. Клавиша `C` в паузе включает режим цветных
/// кругов: зелёная планета, синеватая станция и белое солнце. В обычном
/// режиме внутри системы показывается один круг цели, окрашенный по тому же
/// правилу: зелёный для планеты, синеватый для станции. При подлёте к станции
/// дополнительный режим берёт тот же круг, что и обычный. В межпланетном
/// пространстве круги тел не показываются: компас становится указателем на
/// целевую систему (как направление на суперпланету). Буквы `N/S/W/E`
/// показывают направление по осям карты галактики. Мигание используется
/// только когда по обеим осям есть ненулевое направление и знаки должны
/// показываться по очереди (аналог наложения солнца и планеты).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(Default)]
pub enum CompassView {
    /// Один указатель на планету или станцию, как в обычном полёте.
    #[default]
    Pointer,
    /// Дополнительный режим: станция при подлёте или если она есть, иначе
    /// планета и солнце.
    Bodies,
}


/// Круг по готовому указателю `PrintCompass` — общий для обоих режимов.
fn target_circle(values: &CockpitValues) -> CompassCircle {
    let pointer = &values.compass;
    CompassCircle {
        x: pointer.x.clamp(-COMPASS_CIRCLE_MAX_OFFSET, COMPASS_CIRCLE_MAX_OFFSET),
        y: pointer.y.clamp(-COMPASS_CIRCLE_MAX_OFFSET, COMPASS_CIRCLE_MAX_OFFSET),
        behind: pointer.glyph.is_behind(),
        visible: pointer.visible,
    }
}

/// Нарисовать компас: кольцо и круг цели.
///
/// Размеры повторяют оригинал: кольцо 20x20 «пикселей» ZX, смещение цели
/// `-8..=8`. Радиус круга согласован с порогом наложения в
/// [`CockpitValues::compass_bodies_overlap`].
pub(super) fn draw(
    f: &mut Frame,
    g: &CockpitGeom,
    style: CockpitStyle,
    values: &CockpitValues,
    view: CompassView,
) {
    let cell = g.compass_cell();
    if cell.is_empty() {
        return;
    }
    let d = cell.w.min(cell.h);
    if d <= 0 {
        return;
    }
    let unit = (d / 20).max(1);
    let cx = cell.x + cell.w / 2;
    let cy = cell.y + cell.h / 2;
    let radius = (d / 2 - 1).max(1);
    // Толщина кольца — один пиксель оригинала.
    for k in 0..unit {
        f.circle(cx, cy, (radius - k).max(0), style.line);
    }
    if values.in_free_space {
        // Межпланетное пространство: два направления как планета+солнце.
        // Источник позиции — старый указатель компаса (`compass.x/y`),
        // поэтому буквы двигаются по кольцу при вращении.
        // Направление 1 (вертикаль): N впереди, S позади.
        // Направление 2 (горизонталь): E впереди, W позади.
        draw_free_space_directions(f, cx, cy, unit, values);
        return;
    }
    if view == CompassView::Bodies {
        // При подлёте к станции Z80 уже переводит указатель на неё (`CoriolisNear`).
        // Дополнительный режим должен показывать тот же круг, что и обычный, даже
        // если слот станции ещё пуст: иначе рядом со станцией остаются планета и
        // солнце. Наличие станции в слоте тоже переключает на неё.
        if values.station_near {
            draw_circle(f, cx, cy, unit, COMPASS_STATION, &target_circle(values));
        } else if values.compass_station.visible {
            draw_circle(f, cx, cy, unit, COMPASS_STATION, &values.compass_station);
        } else if values.compass_bodies_overlap() && !values.compass_blink_phase {
            // Наложение: меняем порядок, чтобы в общей области попеременно
            // был виден то зелёный круг, то белый. Это заменяет старый хак с
            // переключением цели `PrintCompass`: тела больше не пропадают.
            draw_circle(f, cx, cy, unit, COMPASS_SUN, &values.compass_sun);
            draw_circle(f, cx, cy, unit, COMPASS_PLANET, &values.compass_planet);
        } else {
            draw_circle(f, cx, cy, unit, COMPASS_PLANET, &values.compass_planet);
            draw_circle(f, cx, cy, unit, COMPASS_SUN, &values.compass_sun);
        }
    } else {
        // Обычный режим: внутри системы — круг цели с той же расцветкой, что
        // и круги тел в дополнительном режиме.
        let color = if values.station_near {
            COMPASS_STATION
        } else {
            COMPASS_PLANET
        };
        draw_circle(f, cx, cy, unit, color, &target_circle(values));
    }
}

/// Directions in interstellar (free) space.
///
/// The original game alternates two phantom coordinate objects (`fsSunCrd*` /
/// `fsPlCrd*`) through the normal compass projection (`PrintCompass` ->
/// `CalcNewCrdObj_Pl`/`RenewCompass`). We read both projected circles and show
/// them simultaneously (user-facing requirement): one N/S marker and one W/E
/// marker. Each moves like a planet/sun compass dot.
fn draw_free_space_directions(f: &mut Frame, cx: i32, cy: i32, unit: i32, values: &CockpitValues) {
    let ns = direction_from_circle(
        &values.compass_free_ns,
        COMPASS_N_GLYPH,
        COMPASS_NORTH,
        COMPASS_S_GLYPH,
        COMPASS_SOUTH,
    );
    let we = direction_from_circle(
        &values.compass_free_we,
        COMPASS_W_GLYPH,
        COMPASS_WEST,
        COMPASS_E_GLYPH,
        COMPASS_EAST,
    );

    // Blink only on real visual overlap (same phase cadence as sun/planet overlap).
    // Show one marker per phase: drawing both interleaves glyph pixels and looks
    // like a wrong mixed color.
    if markers_overlap(&ns, &we) {
        if values.compass_blink_phase {
            draw_marker(f, cx, cy, unit, &ns);
        } else {
            draw_marker(f, cx, cy, unit, &we);
        }
        return;
    }

    draw_marker(f, cx, cy, unit, &ns);
    draw_marker(f, cx, cy, unit, &we);
}

fn markers_overlap(a: &DirectionMarker, b: &DirectionMarker) -> bool {
    // Blink when the two 8x4 glyph rectangles intersect. This catches both full
    // overlap and partial crossings. Rectangle overlap (not pixel overlap) avoids
    // mixed/interleaved colors from sparse glyph bitmaps.
    (a.x as i32 - b.x as i32).abs() < 8 && (a.y as i32 - b.y as i32).abs() < 4
}

fn direction_from_circle(
    circle: &CompassCircle,
    front_glyph: [u8; 4],
    front_color: u32,
    back_glyph: [u8; 4],
    back_color: u32,
) -> DirectionMarker {
    DirectionMarker {
        x: circle.x,
        y: circle.y,
        front_glyph,
        front_color,
        back_glyph,
        back_color,
        behind: circle.behind,
    }
}

#[derive(Clone, Copy)]
struct DirectionMarker {
    x: i8,
    y: i8,
    front_glyph: [u8; 4],
    front_color: u32,
    back_glyph: [u8; 4],
    back_color: u32,
    behind: bool,
}

fn draw_marker(f: &mut Frame, cx: i32, cy: i32, unit: i32, marker: &DirectionMarker) {
    let (glyph, color) = if marker.behind {
        (marker.back_glyph, marker.back_color)
    } else {
        (marker.front_glyph, marker.front_color)
    };
    draw_glyph_at(f, cx, cy, unit, marker.x, marker.y, color, &glyph);
}
fn draw_glyph_at(
    f: &mut Frame,
    cx: i32,
    cy: i32,
    unit: i32,
    px: i8,
    py: i8,
    color: u32,
    glyph: &[u8; 4],
) {
    let x0 = cx + px as i32 * unit - 4 * unit;
    let y0 = cy - py as i32 * unit - 2 * unit;
    for (row, bits) in glyph.iter().enumerate() {
        for col in 0..8 {
            if bits & (0x80 >> col) != 0 {
                f.fill_rect(
                    x0 + col * unit,
                    y0 + row as i32 * unit,
                    unit as usize,
                    unit as usize,
                    color,
                );
            }
        }
    }
}

/// Круг тела: заливка для цели впереди, непрозрачный контур для сзади.
fn draw_circle(
    f: &mut Frame,
    cx: i32,
    cy: i32,
    unit: i32,
    color: u32,
    circle: &CompassCircle,
) {
    if !circle.visible {
        return;
    }
    let x = cx + circle.x as i32 * unit;
    let y = cy - circle.y as i32 * unit;
    let r = unit * COMPASS_CIRCLE_RADIUS_X2 / 2;
    if circle.behind {
        // Фон внутри контура не прозрачен: он перекрывает тела, нарисованные
        // раньше, поэтому при наложении верхний круг всегда читается.
        f.disc(x, y, r, BACKGROUND);
        for k in 0..unit {
            f.circle(x, y, (r - k).max(0), color);
        }
    } else {
        f.disc(x, y, r, color);
    }
}

#[cfg(test)]
mod tests {
    use super::super::palette::{COMPASS_PLANET, COMPASS_STATION};
    use super::super::values::{COMPASS_CIRCLE_RADIUS_X2, CompassCircle};
    use super::*;

    /// Контур перекрывает круг, нарисованный под ним, а не просвечивает.
    #[test]
    fn empty_circle_is_opaque() {
        let unit = 4;
        let center = (50, 50);
        let filled = CompassCircle {
            x: 0,
            y: 0,
            behind: false,
            visible: true,
        };
        let outline = CompassCircle {
            behind: true,
            ..filled
        };
        let mut f = Frame::new(100, 100);
        draw_circle(&mut f, center.0, center.1, unit, COMPASS_PLANET, &filled);
        assert_eq!(f.pixels()[50 * 100 + 50], COMPASS_PLANET);

        draw_circle(&mut f, center.0, center.1, unit, COMPASS_STATION, &outline);
        assert_eq!(f.pixels()[50 * 100 + 50], BACKGROUND);
        let rim = 50 + unit * COMPASS_CIRCLE_RADIUS_X2 / 2;
        assert_eq!(f.pixels()[50 * 100 + rim as usize], COMPASS_STATION);
    }
}
