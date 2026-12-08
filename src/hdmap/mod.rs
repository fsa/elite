//! Отдельная (нативная) карта галактики — клавиша F6.
//!
//! Оформление — как у карты оригинала: белая рамка вокруг экрана и красная
//! ячейка с белым заголовком сверху.
//!
//! Это независимый от эмуляции просмотрщик: при включении окно целиком
//! занимает нативный рендер (ZX-кадр не показывается), при выключении
//! возвращается обычный экран игры. Отдельных карт эмулятора (клавиши I/O)
//! больше не требуется: та же нативная карта открывается в двух масштабах —
//! `I` показывает всю галактику, `O` — детальный фрагмент вокруг системы.
//!
//! Модель галактики берётся из [`crate::galaxy`] — те же координаты и имена,
//! что строит Z80-код игры. Важная особенность: поле карты по горизонтали
//! `0..255`, а по вертикали — вдвое меньше (`(y_raw >> 1)`, 128 строк),
//! поэтому галактика вытянута по горизонтали. Поле `256x128` вписывается в
//! окно с сохранением пропорций (круги планет остаются круглыми), то есть по
//! осям получаются разные масштабы.
//!
//!
//! Есть два пресета: `I` — вся галактика (зум `1.0`) и `O` — максимум, при
//! котором в кадр помещается полный радиус прыжка на бак топлива (7.0 св. года).
//! Колесо мыши и `+`/`-` меняют масштаб внутри выбранного режима.
//!
//! При полном обзоре карта центрирована на текущей системе. Как только карта
//! увеличена и галактика перестаёт помещаться в кадр целиком, обзор следует за
//! курсором, чтобы он оставался в видимой области, и его можно перетаскивать
//! мышью; при перетаскивании маркер может уйти за пределы кадра, а первое
//! движение стрелками возвращает обзор к нему. При переходе к планете через
//! поиск или возврату к текущей системе выбранная планета помещается в центр
//! (если позволяют границы карты).
//! Планеты, чей центр выходит за видимую область, не рисуются; оставшиеся
//! вписаны внутрь кадра, чтобы не налезать на рамку. Вокруг текущей системы
//! рисуется круг дальности прыжка (радиус `fuel >> 2` единиц поля).

use crate::display::Frame;
use crate::galaxy::{self, FIELD_HEIGHT, FIELD_TOP, GalaxyLayout, Planet};
use std::time::{Duration, Instant};

const MINIMAP_W: i32 = 256;
const MINIMAP_H: i32 = 128;
const MINIMAP_GAP: i32 = 5;
const MINIMAP_BORDER: i32 = 1;
const MINIMAP_SHOW: Duration = Duration::from_millis(1500);

mod draw;
mod layout;

pub use layout::MapLayout;

use layout::*;

/// Масштаб, с которым открыта нативная карта.
///
/// Соответствует двум родным картам Кладова: `I` показывает всю галактику,
/// `O` — детальный фрагмент вокруг текущей системы.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapMode {
    /// Вся галактика: зум `1.0`, как по клавише `I`.
    Galaxy,
    /// Фрагмент вокруг текущей системы: предельный зум, как по `O`.
    Local,
}

/// Состояние и отрисовка карты.
pub struct Map {
    /// Показывается ли карта сейчас.
    pub active: bool,
    layout: GalaxyLayout,
    planets: Vec<Planet>,
    digraphs: Vec<u8>,
    cursor_x: i32,
    cursor_y_raw: i32,
    sys_x: i32,
    sys_y_raw: i32,
    /// Номер галактики (`PilotNumGalaxy`, 0..7).
    galaxy_num: u8,
    /// Топливо (`Pilot_Fuel`) — задаёт круг дальности прыжка.
    fuel: u8,
    /// Множитель зума (1.0 — вся галактика).
    zoom: f32,
    /// Режим, в котором карта была открыта (`I` или `O`).
    mode: MapMode,
    /// Центр камеры в координатах поля (`x`, строка `y_raw >> 1`).
    /// В режиме галактики камера привязана к текущей системе; в режиме зума
    /// следует за курсором, чтобы он всегда оставался в видимой области.
    cam_x: f32,
    cam_row: f32,
    /// Размер области рисования прошлого кадра (для попадания мышью).
    win_w: u32,
    win_h: u32,
    /// Последняя позиция указателя мыши в координатах окна. Обновляется и
    /// когда карта закрыта, чтобы первый же клик после открытия попал в цель.
    /// Само движение мыши курсор карты не двигает — позиция нужна только ЛКМ.
    pointer: Option<(f64, f64)>,
    /// Активен ли режим поиска планеты по имени (клавиша `R`).
    searching: bool,
    /// Текст запроса поиска планеты.
    search_query: String,
    /// До какого момента показывать миникарту после движения мыши.
    minimap_until: Option<Instant>,
}

impl Map {
    pub fn new() -> Self {
        Map {
            active: false,
            layout: galaxy::KLADOV_GALAXY,
            planets: Vec::new(),
            digraphs: Vec::new(),
            cursor_x: 0,
            cursor_y_raw: 0,
            sys_x: 0,
            sys_y_raw: 0,
            galaxy_num: 0,
            fuel: 0,
            zoom: ZOOM_MIN,
            mode: MapMode::Galaxy,
            cam_x: 0.0,
            cam_row: 0.0,
            win_w: 0,
            win_h: 0,
            pointer: None,
            searching: false,
            search_query: String::new(),
            minimap_until: None,
        }
    }

    /// Открыть карту: собрать галактику из памяти запущенной игры.
    ///
    /// Курсор берётся из `Pilot_CrdXTarget`/`Pilot_CrdYTarget` — это актуальная
    /// цель гиперперехода, которую игра обновляет при движении по своей карте.
    /// Ставить курсор заново на текущую систему нельзя: при повторном входе
    /// карта забывала бы, куда игрок нацелился в прошлый раз.
    #[allow(dead_code)] // используется тестами
    pub fn open(&mut self, mem: &[u8], layout: GalaxyLayout) {
        self.open_mode(mem, layout, MapMode::Galaxy);
    }

    /// Открыть карту в заданном масштабе: `I` — вся галактика, `O` — фрагмент
    /// вокруг текущей системы.
    ///
    /// Размер окна должен быть известен заранее (см. [`Self::resize`]): пресет
    /// `Local` вычисляется из текущей геометрии, чтобы в кадр гарантированно
    /// помещался круг дальности прыжка.
    pub fn open_mode(&mut self, mem: &[u8], layout: GalaxyLayout, mode: MapMode) {
        self.layout = layout;
        let seed: [u8; 6] = mem[layout.seed..layout.seed + 6].try_into().unwrap();
        self.digraphs = mem[layout.digraphs..layout.digraphs + 64].to_vec();
        self.planets = galaxy::planets(seed);
        self.sys_x = mem[layout.sys_x] as i32;
        self.sys_y_raw = mem[layout.sys_y] as i32;
        self.galaxy_num = mem[layout.galaxy] & 7;
        self.fuel = mem[layout.fuel];
        self.cursor_x = mem[layout.target_x] as i32;
        self.cursor_y_raw = mem[layout.target_y] as i32;
        self.searching = false;
        self.search_query.clear();
        self.active = true;
        self.set_mode(mode);
    }

    /// Переключить масштаб карты, не перечитывая галактику и не сбрасывая
    /// курсор.
    ///
    /// В режиме зума камера центрируется на курсоре (обычно это текущая
    /// выбранная планета), чтобы он гарантированно был виден.
    pub fn set_mode(&mut self, mode: MapMode) {
        self.mode = mode;
        self.zoom = match mode {
            MapMode::Galaxy => ZOOM_MIN,
            MapMode::Local => self.max_zoom(),
        };
        if self.zoomed() {
            self.center_camera_on_cursor();
        } else {
            self.center_camera_on_system();
        }
        self.clamp_cursor_to_view();
    }

    /// Текущий масштаб карты (`I` или `O`).
    #[allow(dead_code)] // используется тестами и внешними наблюдателями
    pub fn mode(&self) -> MapMode {
        self.mode
    }

    /// Заголовок ячейки: `GALACTIC CHART` при полном обзоре и
    /// `SHORT RANGE CHART` при любом увеличении.
    ///
    /// Заголовок следует за фактическим зумом, а не за пресетом `I`/`O`:
    /// колесо и `+`/`-` тоже меняют масштаб и должны менять название.
    pub fn title(&self) -> String {
        let name = if self.zoomed() {
            "SHORT RANGE CHART"
        } else {
            "GALACTIC CHART"
        };
        format!("{} {}", name, self.galaxy_number())
    }

    /// Закрыть карту (возврат к экрану игры).
    pub fn close(&mut self) {
        self.active = false;
        self.searching = false;
        self.search_query.clear();
    }

    /// Запомнить размер окна (до первого кадра), чтобы попадание мышью и
    /// зум работали сразу после открытия.
    pub fn resize(&mut self, w: u32, h: u32) {
        self.win_w = w;
        self.win_h = h;
    }

    /// Раскладка поля `256x128` в окне `w` x `h` с сохранением пропорций.
    ///
    /// При полном обзоре камера центрирована на текущей системе. При
    /// увеличении камера следует за курсором, чтобы он оставался в видимой
    /// области; при явном переходе к планете камера центрируется на ней.
    pub fn layout(&self, w: u32, h: u32) -> MapLayout {
        let v = view(w, h);
        let scale = v.base * self.zoom;
        let (cam_x, cam_row) = if self.zoomed() {
            clamp_center(&v, scale, self.cam_x, self.cam_row)
        } else {
            let sys_row = (self.sys_y_raw >> 1) as f32;
            clamp_center(&v, scale, self.sys_x as f32, sys_row)
        };
        MapLayout {
            scale,
            fx0: (v.vcx - cam_x * scale).round() as i32,
            fy0: (v.vcy - cam_row * scale).round() as i32,
            fw: (256.0 * scale).round() as i32,
            fh: (FIELD_HEIGHT as f32 * scale).round() as i32,
            vx0: v.vx0,
            vy0: v.vy0,
            vw: v.vw,
            vh: v.vh,
            text: v.text,
            panel_y: v.panel_y,
            frame: v.frame,
            margin: v.margin,
            header_y: v.header_y,
            header_h: v.header_h,
            top: v.top,
            title_y: v.header_y + (v.header_h - v.line) / 2,
        }
    }

    /// Сдвинуть курсор (координаты поля: `x` 0..255, `y_raw` 0..255).
    ///
    /// При увеличении обзор сдвигается так, чтобы курсор оставался видимым.
    /// Движение маркера временно показывает миникарту; если курсор попадает в
    /// область миникарты, она скрывается сразу.
    pub fn move_by(&mut self, dx: i32, dy_raw: i32) {
        self.cursor_x = (self.cursor_x + dx).clamp(0, 255);
        self.cursor_y_raw = (self.cursor_y_raw + dy_raw).clamp(0, 255);
        if self.zoomed() {
            self.ensure_cursor_visible();
            self.show_minimap();
        } else {
            self.clamp_cursor_to_view();
        }
    }

    /// Число звёзд в построенной галактике (всегда [`galaxy::COUNT`]).
    #[allow(dead_code)] // используется тестами и внешними просмотрщиками
    pub fn planet_count(&self) -> usize {
        self.planets.len()
    }

    /// Номер текущей галактики для показа (`1..8`).
    pub fn galaxy_number(&self) -> u8 {
        (self.galaxy_num & 7) + 1
    }

    /// Текущий множитель зума (1.0 — вся галактика).
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Карта увеличена настолько, что галактика не помещается в кадр целиком.
    fn zoomed(&self) -> bool {
        self.zoom > ZOOM_MIN
    }

    /// Показывать ли имена планет при текущем зуме.
    ///
    /// Решение зависит только от зума, поэтому не меняется при перемещении
    /// курсора и камеры.
    fn names_visible(&self) -> bool {
        self.zoom >= NAMES_MIN_ZOOM
    }

    /// Радиус круга дальности прыжка (в пикселях) для текущего топлива.
    pub fn range_px(&self, scale: f32) -> i32 {
        (galaxy::jump_radius(self.fuel) as f32 * scale).round() as i32
    }

    /// Поле вокруг планеты (в пикселях) — кружок плюс кольца. Планеты
    /// прижимаются внутрь кадра с этим запасом, чтобы не налезать на рамку.
    fn planet_margin(&self, scale: f32) -> i32 {
        self.planets
            .iter()
            .map(|p| planet_px(p, scale))
            .max()
            .unwrap_or(0)
            + 3
    }

    /// Экранная позиция планеты для отрисовки. `None`, если её центр вне
    /// области показа; иначе позиция, зажатая внутрь кадра с полем `margin`.
    fn place_planet(&self, l: &MapLayout, x: i32, row: i32, margin: i32) -> Option<(i32, i32)> {
        let (vx0, vy0, vx1, vy1) = l.visible_rect();
        let (sx, sy) = l.star_px(x, row);
        if sx < vx0 || sx >= vx1 || sy < vy0 || sy >= vy1 {
            return None;
        }
        Some((
            clamp_inside(sx, vx0 + margin, vx1 - 1 - margin),
            clamp_inside(sy, vy0 + margin, vy1 - 1 - margin),
        ))
    }

    /// Максимальный зум для текущего размера окна: масштаб, при котором в кадр
    /// помещается полный радиус прыжка (детализация карты `O`).
    pub fn max_zoom(&self) -> f32 {
        max_zoom(&view(self.win_w.max(1), self.win_h.max(1)))
    }

    /// Изменить зум на `steps` шагов колеса.
    ///
    /// Пока карта увеличена, камера сохраняет позицию, но при необходимости
    /// сдвигается, чтобы курсор оставался видимым. При полном обзоре карта
    /// центрирована на текущей системе.
    pub fn zoom_by(&mut self, steps: i32) {
        let zmax = self.max_zoom();
        self.zoom = (self.zoom * ZOOM_STEP.powi(steps)).clamp(ZOOM_MIN, zmax);
        if self.zoomed() {
            self.ensure_cursor_visible();
        } else {
            self.clamp_cursor_to_view();
        }
    }

    /// Текущее положение курсора карты `(x, y_raw)`.
    pub fn cursor(&self) -> (i32, i32) {
        (self.cursor_x, self.cursor_y_raw)
    }

    /// Звезда, ближайшая к курсору (метрика игры).
    pub fn nearest_index(&self) -> Option<usize> {
        galaxy::nearest(
            &self.planets,
            self.layout.metric,
            self.cursor_x,
            self.cursor_y_raw,
        )
        .map(|p| p.index)
    }

    /// Текущая звезда (система, в которой находится корабль).
    pub fn system_index(&self) -> Option<usize> {
        galaxy::nearest(
            &self.planets,
            self.layout.metric,
            self.sys_x,
            self.sys_y_raw,
        )
        .map(|p| p.index)
    }

    /// Имя планеты по её номеру — в том виде, как его печатает оригинал
    /// (`LAVE` -> `Lave`). Для поиска по-прежнему используется исходное имя
    /// капсом (см. [`Self::find_planet`]).
    pub fn name_of(&self, index: usize) -> String {
        galaxy::display_name(self.planets[index].state, &self.digraphs)
    }

    /// Данные планеты по её номеру — те же, что показывает экран информации
    /// о планете.
    pub fn info_of(&self, index: usize) -> crate::sysinfo::Info {
        crate::sysinfo::info_from_state(self.planets[index].state, "", 0)
    }

    /// Координаты системы `(x, y_raw)` выбранной курсором планеты.
    ///
    /// Это те же числа, что игра хранит в `Pilot_CrdXSystem`/`Pilot_CrdYSystem`
    /// (поле карты `x` `0..255`, `y_raw` `0..255`), — их и нужно записать для
    /// телепорта (см. `native::request_teleport`).
    pub fn selected_coords(&self) -> Option<(u8, u8)> {
        self.nearest_index()
            .map(|i| (self.planets[i].x as u8, self.planets[i].y_raw as u8))
    }

    /// Расстояние (св. годы) от текущей системы до курсора — ровно то число,
    /// которое игра показывает на карте галактики (`CalcFuelForJump`:
    /// `FuelToPlanet`, печатается как «6.4»).
    ///
    /// Расстояние считается от координат системы (`Pilot_CrdXSystem`/
    /// `Pilot_CrdYSystem`), а не от координат ближайшей звезды, и по
    /// модулю разности той версии игры, что запущена (см.
    /// [`galaxy::Metric`]). У Кладова модуль разности на единицу меньше,
    /// когда курсор левее системы, — из-за этого расстояние до звёзд
    /// слева от курсора на 0.4 св. года меньше, чем в оригинале.
    pub fn distance_to_cursor(&self) -> f32 {
        galaxy::distance_to_cursor_ly(
            self.layout.metric,
            self.sys_x,
            self.sys_y_raw,
            self.cursor_x,
            self.cursor_y_raw,
        )
    }

    /// Запомнить позицию указателя мыши (в координатах окна). Сама по себе
    /// мышь курсор карты не двигает — это делает только ЛКМ (см. [`Self::click`]).
    ///
    /// Движение мыши над картой временно показывает миникарту; над областью
    /// миникарты (включая отступ от рамки) — скрывает её.
    pub fn pointer_moved(&mut self, win_x: f64, win_y: f64) {
        self.pointer = Some((win_x, win_y));
        if self.pointer_in_minimap_territory() {
            self.minimap_until = None;
        } else {
            self.minimap_until = Some(Instant::now() + MINIMAP_SHOW);
        }
    }

    /// Сместить увеличенную карту на `dx`,`dy` пикселей окна.
    ///
    /// Перетаскивание двигает обзор, а не курсор. Курсор при этом не
    /// удерживается в кадре: при перетаскивании маркер может уйти за пределы
    /// видимой области. Первое движение стрелками вернёт обзор к нему.
    /// При полном обзоре вся галактика уже видна, и перетаскивание ничего не
    /// меняет.
    pub fn pan_by_pixels(&mut self, dx: f64, dy: f64) {
        if !self.zoomed() || self.win_w == 0 || self.win_h == 0 {
            return;
        }
        let v = view(self.win_w, self.win_h);
        let scale = (v.base * self.zoom).max(0.0001);
        let (cam_x, cam_row) = clamp_center(
            &v,
            scale,
            self.cam_x - dx as f32 / scale,
            self.cam_row - dy as f32 / scale,
        );
        self.cam_x = cam_x;
        self.cam_row = cam_row;
    }

    /// ЛКМ: перепрыгнуть курсором на звезду под указателем мыши. Клик вне
    /// видимой области поля (заголовок, панель, рамка) игнорируется.
    pub fn click(&mut self) {
        let Some((win_x, win_y)) = self.pointer else {
            return;
        };
        let l = self.layout(self.win_w.max(1), self.win_h.max(1));
        let (x0, y0, x1, y1) = l.visible_rect();
        let (px, py) = (win_x.round() as i32, win_y.round() as i32);
        if px < x0 || px >= x1 || py < y0 || py >= y1 {
            return;
        }
        let (fx, frow) = l.field_at(win_x, win_y);
        self.cursor_x = fx.round().clamp(0.0, 255.0) as i32;
        // Поле вертикали: строка = (y_raw >> 1), значит y_raw = 2 * строка.
        self.cursor_y_raw = (frow * 2.0).round().clamp(0.0, 255.0) as i32;
        if self.zoomed() {
            self.ensure_cursor_visible();
        } else {
            self.clamp_cursor_to_view();
        }
        self.snap_to_nearest();
    }

    /// Поставить курсор точно на ближайшую звезду (ЛКМ, `Enter`/`Space`, `D`).
    pub fn snap_to_nearest(&mut self) {
        if let Some(p) = galaxy::nearest(
            &self.planets,
            self.layout.metric,
            self.cursor_x,
            self.cursor_y_raw,
        ) {
            self.cursor_x = p.x;
            self.cursor_y_raw = p.y_raw;
        }
        if self.zoomed() {
            self.ensure_cursor_visible();
        } else {
            self.clamp_cursor_to_view();
        }
    }

    /// Вернуть курсор на текущую планету (клавиша `B`).
    ///
    /// При увеличении выбранная планета (текущая система) должна оказаться в
    /// центре, если это допускают границы карты.
    pub fn cursor_to_current_system(&mut self) {
        self.cursor_x = self.sys_x;
        self.cursor_y_raw = self.sys_y_raw;
        self.snap_to_nearest();
        if self.zoomed() {
            self.center_camera_on_cursor();
            self.clamp_cursor_to_view();
        }
    }

    /// Активен ли режим поиска планеты.
    pub fn is_searching(&self) -> bool {
        self.searching
    }

    /// Текущий текст запроса поиска.
    pub fn search_query(&self) -> &str {
        &self.search_query
    }

    /// Включить поиск планеты (клавиша `R`).
    pub fn start_search(&mut self) {
        self.searching = true;
        self.search_query.clear();
    }

    /// Отменить поиск без изменения курсора.
    pub fn cancel_search(&mut self) {
        self.searching = false;
        self.search_query.clear();
    }

    /// Подтвердить поиск: выйти из режима, оставив курсор на найденной планете.
    pub fn confirm_search(&mut self) {
        self.searching = false;
        self.search_query.clear();
    }

    /// Добавить символ в запрос поиска и перейти к совпадению.
    pub fn search_push(&mut self, ch: char) {
        self.search_query.push(ch);
        self.apply_search();
    }

    /// Удалить последний символ запроса поиска.
    pub fn search_backspace(&mut self) {
        self.search_query.pop();
        if !self.search_query.is_empty() {
            self.apply_search();
        }
    }

    /// Найти планету по запросу: точное имя, затем префикс, затем вхождение.
    fn find_planet(&self, query: &str) -> Option<usize> {
        if query.is_empty() {
            return None;
        }
        let q = query.to_ascii_uppercase();
        let mut prefix = None;
        let mut contains = None;
        for p in &self.planets {
            let name = galaxy::name(p.state, &self.digraphs);
            if name == q {
                return Some(p.index);
            }
            if prefix.is_none() && name.starts_with(&q) {
                prefix = Some(p.index);
            }
            if contains.is_none() && name.contains(&q) {
                contains = Some(p.index);
            }
        }
        prefix.or(contains)
    }

    /// Переместить курсор на планету, совпадающую с текущим запросом.
    ///
    /// При увеличении найденная планета должна оказаться в центре (если
    /// позволяют границы карты), а не просто попасть в видимую область.
    fn apply_search(&mut self) {
        if let Some(i) = self.find_planet(&self.search_query) {
            let (px, py_raw) = {
                let p = &self.planets[i];
                (p.x, p.y_raw)
            };
            self.cursor_x = px;
            self.cursor_y_raw = py_raw;
            if self.zoomed() {
                self.center_camera_on_cursor();
                self.clamp_cursor_to_view();
            } else {
                self.clamp_cursor_to_view();
            }
        }
    }

    fn center_camera_on_system(&mut self) {
        self.cam_x = self.sys_x as f32;
        self.cam_row = (self.sys_y_raw >> 1) as f32;
        self.clamp_camera();
    }

    fn center_camera_on_cursor(&mut self) {
        self.cam_x = self.cursor_x as f32;
        self.cam_row = (self.cursor_y_raw >> 1) as f32;
        self.clamp_camera();
    }

    fn clamp_camera(&mut self) {
        if self.win_w == 0 || self.win_h == 0 {
            return;
        }
        let v = view(self.win_w, self.win_h);
        let scale = v.base * self.zoom;
        let (cx, cr) = clamp_center(&v, scale, self.cam_x, self.cam_row);
        self.cam_x = cx;
        self.cam_row = cr;
    }

    fn minimap_rects(&self, w: u32, h: u32) -> Option<(i32, i32, i32, i32, i32, i32, i32, i32)> {
        if w == 0 || h == 0 {
            return None;
        }
        let l = self.layout(w, h);
        let inner_x = l.margin + l.frame;
        let inner_y = l.top; // ниже разделителя заголовка
        let inner_right = (w as i32 - l.margin - l.frame).max(inner_x);
        // Территория включает отступ от рамки.
        let border_x1 = inner_right - MINIMAP_GAP;
        let border_x0 = border_x1 - (MINIMAP_W + 2 * MINIMAP_BORDER);
        let border_y0 = inner_y + MINIMAP_GAP;
        let border_y1 = border_y0 + MINIMAP_H + 2 * MINIMAP_BORDER;
        // Территория — миникарта вместе с отступом вокруг неё. Справа и сверху
        // она доходит до самой рамки окна, включая разделитель заголовка:
        // указатель или маркер в зазоре между миникартой и рамкой тоже скрывает
        // её. Слева и снизу отступ такой же, как до рамки.
        let terr_x0 = (border_x0 - MINIMAP_GAP).max(inner_x);
        let terr_y0 = (border_y0 - MINIMAP_GAP).min(l.header_y + l.header_h);
        let terr_x1 = (w as i32 - l.margin).max(inner_right);
        let terr_y1 = (border_y1 + MINIMAP_GAP).min(l.panel_y);
        Some((terr_x0, terr_y0, terr_x1, terr_y1, border_x0, border_y0, border_x1, border_y1))
    }

    fn pointer_in_minimap_territory(&self) -> bool {
        let Some((x0, y0, x1, y1, _, _, _, _)) = self.minimap_rects(self.win_w, self.win_h) else {
            return false;
        };
        let Some((px, py)) = self.pointer else {
            return false;
        };
        let (px, py) = (px.round() as i32, py.round() as i32);
        px >= x0 && px < x1 && py >= y0 && py < y1
    }

    fn cursor_in_minimap_territory(&self) -> bool {
        let Some((x0, y0, x1, y1, _, _, _, _)) = self.minimap_rects(self.win_w, self.win_h) else {
            return false;
        };
        let l = self.layout(self.win_w, self.win_h);
        let (cx, cy) = l.star_px(self.cursor_x, self.cursor_y_raw >> 1);
        cx >= x0 && cx < x1 && cy >= y0 && cy < y1
    }

    /// Показать миникарту на время после движения маркера. Попадание курсора
    /// в область миникарты скрывает её сразу.
    fn show_minimap(&mut self) {
        if !self.zoomed() || self.cursor_in_minimap_territory() {
            self.minimap_until = None;
            return;
        }
        self.minimap_until = Some(Instant::now() + MINIMAP_SHOW);
    }

    fn minimap_visible(&self, now: Instant) -> bool {
        // Миникарта полезна только при увеличении: когда видна вся галактика,
        // она дублирует основной вид.
        if !self.zoomed() {
            return false;
        }
        let Some(until) = self.minimap_until else {
            return false;
        };
        if now >= until {
            return false;
        }
        if self.pointer_in_minimap_territory() {
            return false;
        }
        if self.cursor_in_minimap_territory() {
            return false;
        }
        true
    }

    /// Сдвинуть камеру так, чтобы курсор оставался внутри видимой области.
    /// Используется в режиме зума при движении курсора и изменении масштаба.
    fn ensure_cursor_visible(&mut self) {
        if self.win_w == 0 || self.win_h == 0 {
            return;
        }
        let v = view(self.win_w, self.win_h);
        let scale = v.base * self.zoom;
        let (mut cam_x, mut cam_row) = clamp_center(&v, scale, self.cam_x, self.cam_row);

        let half_w_units = (v.vw as f32 / (2.0 * scale)).min(128.0);
        let half_h_units = (v.vh as f32 / (2.0 * scale)).min(64.0);
        let min_cx = half_w_units;
        let max_cx = 256.0 - half_w_units;
        let min_cr = half_h_units;
        let max_cr = 128.0 - half_h_units;

        // Оставляем маркеру один пиксель до края кадра: при округлении
        // координат курсор на самой границе иначе попадает в отсечённый пиксель.
        let edge = 1.0 / scale;
        let cur_x = self.cursor_x as f32;
        let cur_row = (self.cursor_y_raw >> 1) as f32;
        let left = cam_x - half_w_units + edge;
        let right = cam_x + half_w_units - edge;
        let top = cam_row - half_h_units + edge;
        let bottom = cam_row + half_h_units - edge;

        if cur_x < left {
            cam_x -= left - cur_x;
        } else if cur_x > right {
            cam_x += cur_x - right;
        }
        if cur_row < top {
            cam_row -= top - cur_row;
        } else if cur_row > bottom {
            cam_row += cur_row - bottom;
        }

        self.cam_x = cam_x.clamp(min_cx, max_cx);
        self.cam_row = cam_row.clamp(min_cr, max_cr);
    }

    /// Удержать курсор в видимой части поля.
    fn clamp_cursor_to_view(&mut self) {
        // Размер окна ещё неизвестен (например, в тестах без окна) — не трогаем.
        if self.win_w == 0 || self.win_h == 0 {
            return;
        }
        let l = self.layout(self.win_w, self.win_h);
        let (x0, r0, x1, r1) = l.visible_rect();
        let fx0 = ((x0 - l.fx0) as f32 / l.scale).floor() as i32;
        let fx1 = ((x1 - l.fx0) as f32 / l.scale).ceil() as i32;
        let fr0 = ((r0 - l.fy0) as f32 / l.scale).floor() as i32;
        let fr1 = ((r1 - l.fy0) as f32 / l.scale).ceil() as i32;
        // «Сырая» вертикаль вдвое больше строки.
        let y0 = 2 * fr0;
        let y1 = 2 * fr1;
        self.cursor_x = self.cursor_x.clamp(fx0.max(0), fx1.min(255));
        self.cursor_y_raw = self.cursor_y_raw.clamp(y0.max(0), y1.min(255));
    }
}

impl Default for Map {
    fn default() -> Self {
        Map::new()
    }
}

#[cfg(test)]
mod tests;
