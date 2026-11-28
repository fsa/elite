//! Удаление невидимых линий по плоскостям граней.

use super::faces::FaceShape;
use super::*;

/// Ближняя плоскость отсечения в координатах камеры.
pub(super) const NEAR: f32 = 0.1;

/// Относительный допуск по глубине при удалении невидимых линий.
///
/// Плоскости граней восстановлены по нормалям из ROM; у части граней
/// вершины отклоняются от своей плоскости на несколько единиц модели,
/// поэтому линия, лежащая **на**
/// передней поверхности, не должна пропадать из-за одной лишь погрешности.
/// Допуск 2 % глубины — это ≈ 10 единиц модели на дистанции интро, то есть
/// заметно меньше перепада между ближней и дальней сторонами корпуса.
const DEPTH_EPS: f32 = 0.02;

/// Предельная относительная ошибка плоскости грани по её вершинам.
///
/// Нормали в данных грубее геометрии, а глубину грани мы берём из её
/// плоскости. У граней, почти параллельных лучу зрения, малейший наклон
/// нормали даёт проценты глубины; такие грани не учитываются при удалении
/// невидимых линий — лучше оставить лишнюю линию, чем закрыть видимую.
const MAX_PLANE_ERROR: f32 = 0.01;

/// Грани-окклюдеры: обращённые к камере грани с экранным контуром и
/// уравнением своей плоскости.
///
/// В данных модели у грани есть только нормаль, а её контур собирается
/// из рёбер, у которых эта грань указана в полубайте. Сама нормаль грубее
/// геометрии, поэтому плоскость для глубины строится по вершинам грани
/// (см. [`fit_plane`]). Удаление невидимых линий идёт точной проверкой
/// «точка ребра против плоскости грани в этой же точке экрана»: у граней,
/// почти параллельных лучу зрения, глубина меняется на проценты за
/// пиксель, и буфер с грубой сеткой закрывал бы видимые линии.
pub(super) fn occluders(shapes: &[FaceShape]) -> Vec<Occluder> {
    let mut out = Vec::new();
    for shape in shapes {
        let Some((aa, bb, cc)) = shape.plane else {
            continue;
        };
        // Точность важнее полноты: лучше оставить лишнюю линию, чем
        // закрыть видимую.
        if shape.plane_error > MAX_PLANE_ERROR {
            continue;
        }
        out.push(Occluder {
            edges: shape.edges.clone(),
            x0: shape.x0,
            x1: shape.x1,
            y0: shape.y0,
            y1: shape.y1,
            aa,
            bb,
            cc,
        });
    }
    out
}

/// Плоскость `1/z = aa*x + bb*y + cc`, наименее уклоняющаяся от точек.
///
/// Строится по самим вершинам грани (наименьшие квадраты в экранных
/// координатах): записанные в модели нормали грубее геометрии, а для
/// удаления невидимых линий важна именно глубина. Координаты
/// центрируются, чтобы нормальные уравнения были обусловлены.
pub(super) fn fit_plane(pts: &[(f32, f32, f32)]) -> Option<(f32, f32, f32)> {
    if pts.len() < 3 {
        return None;
    }
    let n = pts.len() as f32;
    let (mut mx, mut my, mut mi) = (0.0f32, 0.0f32, 0.0f32);
    for &(x, y, i) in pts {
        mx += x;
        my += y;
        mi += i;
    }
    mx /= n;
    my /= n;
    mi /= n;
    // Нормальные уравнения для `a*dx + b*dy + c = di`.
    let (mut sxx, mut sxy, mut sx) = (0.0f32, 0.0f32, 0.0f32);
    let (mut syy, mut sy) = (0.0f32, 0.0f32);
    let (mut bx, mut by, mut bi) = (0.0f32, 0.0f32, 0.0f32);
    for &(x, y, i) in pts {
        let (dx, dy, di) = (x - mx, y - my, i - mi);
        sxx += dx * dx;
        sxy += dx * dy;
        sx += dx;
        syy += dy * dy;
        sy += dy;
        bx += dx * di;
        by += dy * di;
        bi += di;
    }
    // Определитель системы 3×3 и правило Крамера.
    let det = sxx * (syy * n - sy * sy) - sxy * (sxy * n - sy * sx) + sx * (sxy * sy - syy * sx);
    if det.abs() < 1e-9 {
        return None;
    }
    let det_a = bx * (syy * n - sy * sy) - sxy * (by * n - sy * bi) + sx * (by * sy - syy * bi);
    let det_b = sxx * (by * n - sy * bi) - bx * (sxy * n - sy * sx) + sx * (sxy * bi - by * sx);
    let det_c =
        sxx * (syy * bi - by * sy) - sxy * (sxy * bi - by * sx) + bx * (sxy * sy - syy * sx);
    let (a, b, c) = (det_a / det, det_b / det, det_c / det);
    Some((a, b, mi + c - a * mx - b * my))
}

/// Грань, которая может закрывать линии: экранный контур и уравнение
/// плоскости `1/z = aa*x + bb*y + cc`.
pub(crate) struct Occluder {
    /// Рёбра контура в индексах вершин модели (петель может быть несколько,
    /// например вырезы двигателей).
    edges: Vec<(usize, usize)>,
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    aa: f32,
    bb: f32,
    cc: f32,
}

impl Occluder {
    /// Лежит ли точка экрана внутри контура грани (правило «чёт-нечёт»).
    fn covers(&self, scr: &[(f32, f32, f32)], x: f32, y: f32) -> bool {
        if x < self.x0 || x > self.x1 || y < self.y0 || y > self.y1 {
            return false;
        }
        let mut inside = false;
        for &(i, j) in &self.edges {
            let (xi, yi, _) = scr[i];
            let (xj, yj, _) = scr[j];
            if (yi <= y) != (yj <= y) {
                let xc = xi + (y - yi) / (yj - yi) * (xj - xi);
                if x < xc {
                    inside = !inside;
                }
            }
        }
        inside
    }

    /// Обратная глубина плоскости грани в точке экрана `(x, y)`.
    fn plane_invz(&self, x: f32, y: f32) -> f32 {
        self.aa * x + self.bb * y + self.cc
    }
}

/// Отрезок с удалением невидимых участков.
///
/// Для каждой точки отрезка проверяется, не закрывает ли её какая-нибудь
/// обращённая к камере грань: точка должна лежать внутри её экранного
/// контура и быть глубже её плоскости. Глубина ребра и глубина грани
/// берутся в одной и той же непрерывной точке, поэтому линия на границе
/// своей же грани никогда не пропадает.
#[cfg(test)]
pub(crate) fn line_hidden(
    frame: &mut Frame,
    occl: &[Occluder],
    scr: &[(f32, f32, f32)],
    a: (f32, f32, f32),
    b: (f32, f32, f32),
    color: u32,
) {
    line_hidden_width(frame, occl, scr, a, b, color, 1);
}

/// Отрезок заданной толщины: вокруг каждого видимого образца ставится
/// квадрат `(2*radius + 1)²`. Проверка скрытости идёт по центру образца, как
/// и у обычной линии, поэтому толщина не меняет видимость ребра.
pub(crate) fn line_hidden_width(
    frame: &mut Frame,
    occl: &[Occluder],
    scr: &[(f32, f32, f32)],
    a: (f32, f32, f32),
    b: (f32, f32, f32),
    color: u32,
    width: i32,
) {
    let radius = (width - 1).max(0) / 2;
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let n = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let x = a.0 + dx * t;
        let y = a.1 + dy * t;
        let invz = a.2 + (b.2 - a.2) * t;
        let hidden = occl
            .iter()
            .any(|o| o.covers(scr, x, y) && o.plane_invz(x, y) > invz * (1.0 + DEPTH_EPS));
        if hidden {
            continue;
        }
        let px = x.round() as i32;
        let py = y.round() as i32;
        for oy in -radius..=radius {
            for ox in -radius..=radius {
                frame.plot(px + ox, py + oy, color);
            }
        }
    }
}
