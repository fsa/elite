//! Тесты нативной карты галактики.

use super::*;

/// Семя и координаты из памяти запущенной версии Кладова (tmp/wf/mem.bin).
fn fake_mem() -> Vec<u8> {
    let mut m = vec![0u8; 0x10000];
    m[0xD090..0xD096].copy_from_slice(&[0x4A, 0x5A, 0x48, 0x02, 0x53, 0xB7]);
    m[0xD097] = 173; // Y системы (LAVE)
    m[0xD099] = 20; // X системы (LAVE)
    m[0xD0BB] = 20; // X цели гиперпрыжка: по умолчанию та же система
    m[0xD0BC] = 173; // Y цели гиперпрыжка
    m[0xD065] = 2; // номер галактики (PilotNumGalaxy, 0-based)
    m[0xD082] = 70; // топливо (Pilot_Fuel)
    m[0xFDB3..0xFDB3 + 64]
        .copy_from_slice(b"ALLEXEGEZACEBISOUSESARMAINDIREA?ERATENBERALAVETIEDORQUANTEISRION");
    m
}

fn opened() -> Map {
    let mem = fake_mem();
    let mut map = Map::new();
    map.open(&mem, galaxy::KLADOV_GALAXY);
    map.win_w = 1024;
    map.win_h = 768;
    map
}

#[test]
fn open_builds_galaxy_and_centers_cursor_on_system() {
    let map = opened();
    assert!(map.active);
    assert_eq!(map.planets.len(), galaxy::COUNT);
    assert_eq!((map.cursor_x, map.cursor_y_raw), (20, 173));
    assert_eq!(map.name_of(7), "Lave");
    assert_eq!(map.name_of(204), "Oresqu");
    assert_eq!(map.nearest_index(), Some(7));
    // Номер галактики показывается как 1..8.
    assert_eq!(map.galaxy_number(), 3);
    // Зум сбрасывается на «вся галактика».
    assert_eq!(map.zoom(), 1.0);
    // Круг дальности прыжка: топливо 70 -> радиус 17 единиц поля.
    assert_eq!(galaxy::jump_radius(map.fuel), 17);
}

/// Повторный вход в карту продолжает с той точки, куда нацелен гиперпрыжок:
/// курсор читается из игровых полей цели, а не из координат текущей системы.
#[test]
fn reopens_at_saved_hyperjump_target() {
    let mut mem = fake_mem();
    mem[galaxy::KLADOV_GALAXY.target_x] = 22; // ORESQU
    mem[galaxy::KLADOV_GALAXY.target_y] = 217;
    let mut map = Map::new();
    map.open(&mem, galaxy::KLADOV_GALAXY);
    assert_eq!(map.cursor(), (22, 217));
    assert_eq!(map.nearest_index(), Some(204));
    // Система по-прежнему LAVE — камера и круг дальности считаются от неё.
    assert_eq!(map.system_index(), Some(7));

    // Пока карта закрыта, игра может сама изменить цель — следующий вход
    // должен увидеть новые координаты.
    mem[galaxy::KLADOV_GALAXY.target_x] = 11; // DISO
    mem[galaxy::KLADOV_GALAXY.target_y] = 174;
    map.close();
    map.open(&mem, galaxy::KLADOV_GALAXY);
    assert_eq!(map.cursor(), (11, 174));
}

#[test]
fn cursor_moves_within_view_and_snaps_to_planet() {
    let mut map = opened();
    assert_eq!(map.nearest_index(), Some(7));
    map.move_by(1000, 1000);
    assert!(map.cursor().0 <= 255 && map.cursor().1 <= 255);
    // Щелчок по ORESQU: курсор встаёт точно на звезду.
    map.cursor_x = 22;
    map.cursor_y_raw = 217;
    assert_eq!(map.nearest_index(), Some(204));
    map.cursor_x = 21;
    map.cursor_y_raw = 216;
    map.snap_to_nearest();
    assert_eq!((map.cursor_x, map.cursor_y_raw), (22, 217));
}

/// Координаты выбранной планеты для чита телепортации (F1): те же числа,
/// что игра хранит в `Pilot_CrdXSystem`/`Pilot_CrdYSystem`.
#[test]
fn selected_coords_follow_cursor() {
    let mut map = opened();
    // Сразу после открытия курсор стоит на текущей системе — LAVE.
    assert_eq!(map.selected_coords(), Some((20, 173)));
    // Наводимся на ORESQU (№204) — координаты меняются вместе с курсором.
    map.cursor_x = 22;
    map.cursor_y_raw = 217;
    map.snap_to_nearest();
    assert_eq!(map.selected_coords(), Some((22, 217)));
}

/// Расстояние до курсора считается так же, как в игре: LAVE -> DISO
/// = 3.2 св. года в версии Кладова (в оригинале Elite — 3.6), а
/// LAVE -> RIEDQUAD = 6.4 (в оригинале — 6.8). Разница — особенность
/// модуля разности у Кладова.
#[test]
fn distance_to_cursor_matches_game() {
    let mut map = opened();
    // Курсор на текущей системе — расстояние ноль.
    assert_eq!(map.distance_to_cursor(), 0.0);
    // Курсор на DISO (№147).
    map.cursor_x = 11;
    map.cursor_y_raw = 174;
    assert_eq!(map.distance_to_cursor(), 3.2);
    // Курсор на RIEDQUAD (№46).
    map.cursor_x = 3;
    map.cursor_y_raw = 181;
    assert_eq!(map.distance_to_cursor(), 6.4);
    assert_eq!(map.nearest_index(), Some(46));
}

/// Поле 256x128 вписывается в окно с сохранением пропорций. Сверху и
/// снизу зарезервированы ячейка заголовка и панель, по краям — белая рамка.
#[test]
fn layout_keeps_field_proportions() {
    let map = Map::new();
    let l = map.layout(1024, 768);
    // Внутри рамки 1002 пикселя: 1002/256 = 3.9140625 — узкое место —
    // горизонталь, по высоте места больше.
    assert!((l.scale - 1002.0 / 256.0).abs() < 1e-6);
    assert_eq!((l.fx0, l.fw), (11, 1002));
    assert_eq!(l.fh, 501);
    assert_eq!(l.text, 2);
    assert_eq!(l.frame, crate::cockpit::LINE);
    assert_eq!(l.margin, 8);
    assert_eq!((l.header_y, l.header_h), (11, 48));
    assert_eq!(l.top, 62);
    assert!(l.fy0 >= l.top, "поле заходит под заголовок");
    assert!(l.fy0 + l.fh <= l.panel_y, "поле заходит под панель");
    assert!(l.panel_y + l.frame + l.margin <= 768);
}

/// Заголовок карты стоит на той же строке, что и заголовки других нативных
/// экранов и отсчёт гиперпрыжка в левом верхнем углу.
#[test]
fn title_line_matches_info_screens_and_countdown() {
    let map = Map::new();
    for &(w, h) in &[(640u32, 480u32), (1024, 768), (1280, 720), (1920, 1080)] {
        let l = map.layout(w, h);
        let line = 8 * l.text as i32;
        assert_eq!(l.header_h, 3 * line, "{w}x{h}: высота ячейки заголовка");
        assert_eq!(
            l.title_y,
            l.margin + l.frame + line,
            "{w}x{h}: строка заголовка"
        );
    }
}

/// Толщина линий и отступ рамки карты совпадают с кокпитом: при переключении
/// между полётом и картой внешняя рамка не прыгает.
#[test]
fn frame_matches_cockpit_geometry() {
    let map = Map::new();
    for &(w, h) in &[
        (640u32, 480u32),
        (1024, 768),
        (1280, 720),
        (1920, 1080),
        (3840, 2160),
    ] {
        let l = map.layout(w, h);
        let g = crate::cockpit::panel_geometry(w, h);
        let main = g.main_frame();
        assert_eq!(l.frame, crate::cockpit::LINE, "{w}x{h}: толщина линии");
        assert_eq!(l.margin, g.margin, "{w}x{h}: отступ от края");
        assert_eq!(l.margin, main.x, "{w}x{h}: левая рамка кокпита");
        assert_eq!(l.margin, main.y, "{w}x{h}: верхняя рамка кокпита");
        assert_eq!(main.w, w as i32 - 2 * l.margin, "{w}x{h}: ширина рамки");
    }
}

/// На разных соотношениях сторон (16:9, 16:10, 4:3) поле не налезает
/// на заголовок: его верх всегда ниже конца строки заголовка.
/// Поиск по имени: точное совпадение/префикс/вхождение ставит курсор на
/// найденную планету. В режиме зума найденная планета должна оказаться в
/// центре видимой области (если позволяют границы карты).
#[test]
fn search_moves_cursor_to_named_planet() {
    let mut map = opened();
    map.set_mode(MapMode::Local);
    map.start_search();
    for ch in "ORESQU".chars() {
        map.search_push(ch);
    }
    assert_eq!(map.nearest_index(), Some(204));
    assert_eq!(map.cursor(), (22, 217));
    assert_eq!(map.mode(), MapMode::Local);
    let l = map.layout(1024, 768);
    let (sx, sy) = l.star_px(22, 217 >> 1);
    let (vx0, vy0, vx1, vy1) = l.visible_rect();
    assert!(sx >= vx0 && sx < vx1 && sy >= vy0 && sy < vy1);
    // Планета в центре (с точностью до округления/зажима у краёв карты).
    let cx = (vx0 + vx1) / 2;
    let cy = (vy0 + vy1) / 2;
    // ORESQU близко к левому краю поля, поэтому по X идеальный центр может быть
    // недостижим; по Y центр должен совпадать.
    assert!((sy - cy).abs() <= 2);
    assert!(sx <= cx + 2, "планета должна быть не правее центра при зажиме у края");
    map.confirm_search();
    assert!(!map.is_searching());
}

/// Пустой/неподходящий запрос не ломает курсор, backspace обновляет результат.
#[test]
fn search_backspace_and_no_match_keep_cursor() {
    let mut map = opened();
    let before = map.cursor();
    // Подбираем строку, которой нет ни в одном имени галактики.
    let mut q = String::from("J");
    while map.find_planet(&q).is_some() {
        q.push('J');
        assert!(q.len() < 20);
    }
    map.start_search();
    for ch in q.chars() {
        map.search_push(ch);
    }
    // Нет такой планеты — курсор остаётся на месте.
    assert_eq!(map.cursor(), before);
    for _ in 0..q.len() {
        map.search_backspace();
    }
    // Запрос пустой, курсор не менялся.
    assert_eq!(map.cursor(), before);
    map.cancel_search();
    assert!(!map.is_searching());
}

#[test]
fn field_never_overlaps_title() {
    let map = Map::new();
    for &(w, h) in &[
        (1280u32, 720u32), // 16:9
        (1920, 1080),      // 16:9 FullHD
        (1440, 900),       // 16:10
        (1680, 1050),      // 16:10
        (1024, 768),       // 4:3
        (3840, 2160),      // 16:9 4K
    ] {
        let l = map.layout(w, h);
        let title_bottom = l.title_y + 8 * l.text as i32;
        assert!(
            l.fy0 >= title_bottom,
            "{w}x{h}: поле ({}) налезает на заголовок (низ {})",
            l.fy0,
            title_bottom
        );
        assert!(l.fy0 >= l.top);
        assert!(
            l.fy0 + l.fh <= l.panel_y,
            "{w}x{h}: поле заходит под панель"
        );
    }
}

/// Движение мыши само по себе курсор не двигает, а ЛКМ перепрыгивает на
/// звезду под указателем. Клик вне поля игнорируется.
#[test]
fn map_is_fixed_and_click_picks_star() {
    let mut map = opened();
    let before = map.cursor();
    let l = map.layout(1024, 768);
    map.pointer_moved(
        l.fx0 as f64 + 128.0 * l.scale as f64,
        l.fy0 as f64 + 64.0 * l.scale as f64,
    );
    assert_eq!(map.cursor(), before, "движение мыши сдвинуло курсор");
    // Клик по ORESQU (№204, поле 22x217): курсор встаёт точно на звезду.
    let (sx, sy) = l.star_px(22, 217 >> 1);
    map.pointer_moved(sx as f64, sy as f64);
    map.click();
    assert_eq!(map.cursor(), (22, 217));
    assert_eq!(map.nearest_index(), Some(204));
    // Клик по заголовку (вне видимой области поля) ничего не меняет.
    map.pointer_moved(1.0, 1.0);
    map.click();
    assert_eq!(map.cursor(), (22, 217));
    // Карта не сдвинулась от движения курсора.
    let l2 = map.layout(1024, 768);
    assert_eq!((l.fx0, l.fy0), (l2.fx0, l2.fy0));
}

/// Зум всегда идёт вокруг текущей системы, а на максимуме в кадр
/// помещается полный радиус прыжка (7 св. лет) — детализация карты `O`.
#[test]
fn zoom_centers_on_system_and_shows_jump_range() {
    let mut map = opened();
    // Приближаем до предела.
    for _ in 0..80 {
        map.zoom_by(1);
    }
    assert!(map.zoom() > 1.0);
    assert!((map.zoom() - map.max_zoom()).abs() < 1e-3);
    let l = map.layout(1024, 768);
    let (x0, y0, x1, y1) = l.visible_rect();
    // Текущая система видна в кадре.
    let sys = map.system_index().unwrap();
    let p = &map.planets[sys];
    let (sx, sy) = l.star_px(p.x, p.y() - FIELD_TOP);
    assert!(
        sx >= x0 && sx < x1 && sy >= y0 && sy < y1,
        "система вне кадра"
    );
    // Полный радиус прыжка помещается в меньшую сторону кадра.
    let range = map.range_px(l.scale);
    let half = l.vw.min(l.vh) / 2;
    assert!(range <= half, "круг дальности {range}px > {half}px");
    // Отдаляем до минимума — вся галактика.
    for _ in 0..200 {
        map.zoom_by(-1);
    }
    assert_eq!(map.zoom(), ZOOM_MIN);
}

/// Режимы `I`/`O` — это два пресета зума одной карты. `O` открывает детальный
/// фрагмент вокруг текущей системы, не пересоздавая галактику и не теряя курсор.
#[test]
fn modes_switch_zoom_preset_and_title() {
    let mem = fake_mem();
    let mut map = Map::new();
    map.resize(1024, 768);
    map.open(&mem, galaxy::KLADOV_GALAXY);
    assert_eq!(map.mode(), MapMode::Galaxy);
    assert_eq!(map.zoom(), ZOOM_MIN);
    assert!(map.title().starts_with("GALACTIC CHART"));

    map.cursor_x = 21;
    map.cursor_y_raw = 175;
    map.set_mode(MapMode::Local);
    assert_eq!(map.mode(), MapMode::Local);
    assert!((map.zoom() - map.max_zoom()).abs() < 1e-3);
    assert!(map.zoom() > 1.0, "детальный режим должен приближать карту");
    assert!(map.title().starts_with("SHORT RANGE CHART"));
    assert_eq!(map.cursor(), (21, 175), "смена режима сбросила курсор");

    map.set_mode(MapMode::Galaxy);
    assert_eq!(map.mode(), MapMode::Galaxy);
    assert_eq!(map.zoom(), ZOOM_MIN);
    assert_eq!(map.cursor(), (21, 175));
}

/// Видимость имён планет зависит только от зума: при движении маркера они
/// не должны появляться и исчезать на одном и том же масштабе.
#[test]
fn planet_names_visibility_depends_only_on_zoom() {
    let mut map = opened();
    assert!(!map.names_visible(), "на полном обзоре имена скрыты");

    map.zoom_by(5);
    assert!(map.zoom() >= NAMES_MIN_ZOOM);
    assert!(map.names_visible());

    for _ in 0..50 {
        map.move_by(3, 3);
    }
    assert!(
        map.names_visible(),
        "имена исчезли при движении маркера на том же зуме"
    );

    map.zoom_by(-2);
    assert!(map.zoom() < NAMES_MIN_ZOOM);
    assert!(!map.names_visible(), "ниже порога имена должны быть скрыты");
}

/// Заголовок следует за фактическим зумом, а не за пресетом `I`/`O`:
/// колесо и `+`/`-` тоже меняют `GALACTIC CHART` на `SHORT RANGE CHART`.
#[test]
fn title_follows_zoom_not_preset() {
    let mut map = opened();
    assert_eq!(map.mode(), MapMode::Galaxy);
    assert!(map.title().starts_with("GALACTIC CHART"));

    map.zoom_by(1);
    assert!(map.zoom() > ZOOM_MIN);
    assert_eq!(map.mode(), MapMode::Galaxy);
    assert!(
        map.title().starts_with("SHORT RANGE CHART"),
        "увеличение колесом не сменило заголовок"
    );

    for _ in 0..40 {
        map.zoom_by(-1);
    }
    assert_eq!(map.zoom(), ZOOM_MIN);
    assert!(map.title().starts_with("GALACTIC CHART"));
}

/// Открытие карты сразу в детском масштабе (`O`) не требует последующего
/// нажатия `+`: пресет применяется в [`Map::open_mode`].
#[test]
fn open_mode_local_starts_at_detail_scale() {
    let mem = fake_mem();
    let mut map = Map::new();
    map.resize(1024, 768);
    map.open_mode(&mem, galaxy::KLADOV_GALAXY, MapMode::Local);
    assert!(map.active);
    assert_eq!(map.mode(), MapMode::Local);
    assert!((map.zoom() - map.max_zoom()).abs() < 1e-3);
    assert!(map.zoom() > 1.0);
}

/// Планеты, чей центр вне области показа, не рисуются; на зуме 1 видна вся
/// галактика (крайние планеты прижаты внутрь кадра и не пропадают). При
/// сильном зуме в кадре остаются далеко не все 256 звёзд.
#[test]
fn planets_outside_view_are_culled() {
    let mem = fake_mem();
    let mut map = Map::new();
    map.open(&mem, galaxy::KLADOV_GALAXY);
    let font = vec![0xFFu8; 0x300];
    let mut f = Frame::new(1280, 720);
    map.draw(&mut f, &font);
    let l = map.layout(1280, 720);
    // При зуме 1 все звёзды центром внутри поля — видны все 256.
    assert_eq!(visible_count(&map, &l), galaxy::COUNT);

    // Приближаем к окрестности LAVE — часть звёзд уходит за кадр.
    map.win_w = 1280;
    map.win_h = 720;
    for _ in 0..8 {
        map.zoom_by(1);
    }
    let l = map.layout(1280, 720);
    assert!(l.scale > 4.0);
    let visible = visible_count(&map, &l);
    assert!(
        0 < visible && visible < galaxy::COUNT / 4,
        "видно слишком много: {visible}"
    );
}

/// Число планет, чей центр попадает в видимую область карты.
fn visible_count(map: &Map, l: &MapLayout) -> usize {
    let (vx0, vy0, vx1, vy1) = l.visible_rect();
    map.planets
        .iter()
        .filter(|p| {
            let (sx, sy) = l.star_px(p.x, p.y() - FIELD_TOP);
            sx >= vx0 && sx < vx1 && sy >= vy0 && sy < vy1
        })
        .count()
}

/// Миникарта показывается только при увеличении; при виде на всю галактику
/// она скрыта, даже если таймер показа активен.
#[test]
fn minimap_hidden_when_whole_galaxy_is_visible() {
    let mut map = opened();
    let now = std::time::Instant::now();
    map.minimap_until = Some(now + std::time::Duration::from_secs(1));
    // Курсор и указатель вне территории миникарты.
    map.cursor_x = 0;
    map.cursor_y_raw = 0;
    map.pointer = None;

    assert_eq!(map.zoom(), ZOOM_MIN);
    assert!(
        !map.minimap_visible(now),
        "при полном обзоре миникарта не должна показываться"
    );

    map.zoom_by(1);
    assert!(map.zoom() > ZOOM_MIN);
    assert!(
        map.minimap_visible(now),
        "при увеличении миникарта должна показываться"
    );

    // Возврат к полному обзору снова скрывает миникарту.
    for _ in 0..40 {
        map.zoom_by(-1);
    }
    assert_eq!(map.zoom(), ZOOM_MIN);
    assert!(
        !map.minimap_visible(now),
        "после возврата к полному обзору миникарта должна скрыться"
    );
}

/// Зазор между миникартой и рамкой окна тоже входит в её территорию:
/// указатель или маркер там скрывает миникарту.
#[test]
fn minimap_hides_in_gap_between_it_and_frame() {
    let mut map = opened();
    map.zoom_by(4);
    let Some((x0, y0, x1, y1, bx0, by0, bx1, by1)) = map.minimap_rects(1024, 768) else {
        panic!("нет области миникарты");
    };
    assert!(x0 < bx0 && y0 < by0 && x1 > bx1 && y1 > by1);

    let now = std::time::Instant::now();
    map.cursor_x = 0;
    map.cursor_y_raw = 0;
    let gap_points = [
        (bx1 + 1, by0 + 1),                  // справа, между миникартой и рамкой
        ((bx0 + bx1) / 2, by1 + 1),          // снизу
        (bx0 - 1, (by0 + by1) / 2),          // слева
        ((bx0 + bx1) / 2, by0 - 1),          // сверху
    ];
    for (px, py) in gap_points {
        map.pointer_moved(px as f64, py as f64);
        map.minimap_until = Some(now + std::time::Duration::from_secs(1));
        assert!(
            !map.minimap_visible(now),
            "указатель в зазоре ({px}, {py}) не скрыл миникарту"
        );
    }

    // Маркер в нижнем зазоре тоже скрывает миникарту.
    map.pointer = None;
    let l = map.layout(1024, 768);
    let (fx, frow) = l.field_at(((bx0 + bx1) / 2) as f64, (by1 + 1) as f64);
    map.cursor_x = fx.round() as i32;
    map.cursor_y_raw = (frow * 2.0).round() as i32;
    map.minimap_until = Some(now + std::time::Duration::from_secs(1));
    assert!(
        !map.minimap_visible(now),
        "маркер в зазоре не скрыл миникарту"
    );
}

/// Движение маркера стрелками показывает миникарту на время, а попадание
/// курсора в её область скрывает её сразу.
#[test]
fn minimap_shows_on_cursor_move_and_hides_when_cursor_enters_it() {
    let mut map = opened();
    map.zoom_by(4);
    assert!(map.zoom() > ZOOM_MIN);

    let now = std::time::Instant::now();
    map.move_by(1, 0);
    assert!(
        map.minimap_visible(now),
        "после движения стрелками миникарта должна появиться"
    );

    // Подбираем позицию курсора, которая попадает в область миникарты.
    let mut hidden = false;
    for x in 0..=255 {
        for row in 0..=127 {
            map.cursor_x = x;
            map.cursor_y_raw = row * 2;
            map.move_by(0, 0);
            if !map.minimap_visible(now) {
                hidden = true;
                break;
            }
        }
        if hidden {
            break;
        }
    }
    assert!(hidden, "курсор в области миникарты должен скрывать её");
}

/// На миникарте рисуется круг дальности прыжка вокруг текущей системы.
#[test]
fn minimap_draws_jump_range_circle() {
    let mut map = opened();
    map.zoom_by(4);
    let now = std::time::Instant::now();
    map.minimap_until = Some(now + std::time::Duration::from_secs(1));

    let font = vec![0u8; 0x300];
    let mut f = Frame::new(1024, 768);
    map.draw(&mut f, &font);

    let Some((_, _, _, _, bx0, by0, _, _)) = map.minimap_rects(1024, 768) else {
        panic!("нет области миникарты");
    };
    let mx0 = bx0 + MINIMAP_BORDER;
    let my0 = by0 + MINIMAP_BORDER;
    let mut range_px = 0;
    for y in my0..my0 + MINIMAP_H {
        for x in mx0..mx0 + MINIMAP_W {
            if f.pixels()[y as usize * f.width + x as usize] == RANGE {
                range_px += 1;
            }
        }
    }
    assert!(range_px > 20, "на миникарте нет круга дальности");
}

/// Перетаскивание работает при любом увеличении, в том числе в режиме `I`
/// после зума колесом. При полном обзоре карта неподвижна.
#[test]
fn panning_works_when_zoomed_and_is_disabled_at_full_view() {
    let mut map = opened();
    map.zoom_by(4);
    assert!(map.zoom() > ZOOM_MIN);
    let before = map.layout(1024, 768);
    map.pan_by_pixels(-200.0, 0.0);
    let after = map.layout(1024, 768);
    assert_ne!(
        (before.fx0, before.fy0),
        (after.fx0, after.fy0),
        "увеличенная карта не перетаскивается"
    );

    for _ in 0..100 {
        map.zoom_by(-1);
    }
    assert_eq!(map.zoom(), ZOOM_MIN);
    let before = map.layout(1024, 768);
    map.pan_by_pixels(-200.0, 0.0);
    let after = map.layout(1024, 768);
    assert_eq!(
        (before.fx0, before.fy0),
        (after.fx0, after.fy0),
        "при полном обзоре карта не должна смещаться"
    );
}

/// При увеличении обзор следует за курсором, чтобы маркер не уходил за край
/// кадра, даже если карта открыта в режиме `I`.
#[test]
fn zoomed_view_follows_cursor_in_galaxy_mode() {
    let mut map = opened();
    map.zoom_by(4);
    for _ in 0..100 {
        map.move_by(3, 3);
    }
    let l = map.layout(1024, 768);
    let (sx, sy) = l.star_px(map.cursor_x, map.cursor_y_raw >> 1);
    let (vx0, vy0, vx1, vy1) = l.visible_rect();
    assert!(
        sx >= vx0 && sx < vx1 && sy >= vy0 && sy < vy1,
        "курсор вышел за видимую область"
    );
}

/// Перетаскивание может увести обзор от маркера, но первое движение
/// стрелками возвращает камеру к курсору.
#[test]
fn panning_can_hide_marker_and_arrows_bring_it_back() {
    let mut map = opened();
    map.zoom_by(8);
    // Уводим камеру далеко вправо: маркер остаётся у текущей системы слева.
    map.pan_by_pixels(-10_000.0, 0.0);
    let l = map.layout(1024, 768);
    let (sx, sy) = l.star_px(map.cursor_x, map.cursor_y_raw >> 1);
    let (vx0, vy0, vx1, vy1) = l.visible_rect();
    assert!(
        sx < vx0 || sx >= vx1 || sy < vy0 || sy >= vy1,
        "маркер должен был уйти за пределы кадра"
    );

    map.move_by(1, 0);
    let l = map.layout(1024, 768);
    let (sx, sy) = l.star_px(map.cursor_x, map.cursor_y_raw >> 1);
    let (vx0, vy0, vx1, vy1) = l.visible_rect();
    assert!(
        sx >= vx0 && sx < vx1 && sy >= vy0 && sy < vy1,
        "обзор не вернулся к курсору после движения стрелкой"
    );
}

/// Крайние планеты прижимаются внутрь кадра (их кружок не выходит за
/// рамку), а планеты с центром вне области показа не рисуются.
#[test]
fn edge_planets_are_clamped_inside_the_field() {
    let map = opened();
    let l = map.layout(1024, 768);
    let (x0, y0, x1, y1) = l.visible_rect();
    let margin = map.planet_margin(l.scale);
    // Угол поля: центр звезды на самой кромке — кружок сдвинут внутрь.
    let (sx, sy) = map
        .place_planet(&l, 0, 0, margin)
        .expect("звезда на кромке видна");
    assert_eq!((sx, sy), (x0 + margin, y0 + margin));
    let r = planet_px(&map.planets[0], l.scale);
    assert!(
        sx - r >= x0 && sx + r < x1 && sy - r >= y0 && sy + r < y1,
        "кружок вышел за рамку"
    );
    // Центр далеко вне области показа — планета не рисуется.
    assert!(map.place_planet(&l, 400, 400, margin).is_none());
}

/// Карта рисуется во весь слой, планеты раскрашены, есть кольца и курсор.
#[test]
fn draw_fills_layer_and_marks_planets() {
    let mut map = opened();
    let font = vec![0xFFu8; 0x300];
    let mut f = Frame::new(1024, 768);
    map.draw(&mut f, &font);
    assert!(f.pixels().iter().all(|&p| p != 0), "layer not opaque");
    let distinct: std::collections::HashSet<u32> = f.pixels().iter().copied().collect();
    assert!(
        distinct.len() > 50,
        "слишком мало цветов: {}",
        distinct.len()
    );
    assert!(f.pixels().iter().any(|&p| p == SYS_RING));
    assert!(f.pixels().iter().any(|&p| p == NEAR_RING));
    assert!(f.pixels().iter().any(|&p| p == CURSOR));
    assert!(
        f.pixels().iter().any(|&p| p == RANGE),
        "нет круга дальности"
    );
}

/// Экран обведён белой рамкой, а сверху — красная ячейка с белым заголовком,
/// как шапка карты в оригинале.
#[test]
fn draw_frames_screen_and_red_title_cell() {
    let mut map = opened();
    let font = vec![0xFFu8; 0x300];
    let mut f = Frame::new(1024, 768);
    map.draw(&mut f, &font);
    let l = map.layout(1024, 768);
    let at = |f: &Frame, x: i32, y: i32| f.pixels()[y as usize * f.width + x as usize];
    let (w, h) = (f.width as i32, f.height as i32);
    let m = l.margin;
    // Белая рамка по всем четырём краям — с тем же отступом, что у кокпита.
    assert_eq!(at(&f, w / 2, m), FRAME, "нет верхней рамки");
    assert_eq!(at(&f, w / 2, h - 1 - m), FRAME, "нет нижней рамки");
    assert_eq!(at(&f, m, h / 2), FRAME, "нет левой рамки");
    assert_eq!(at(&f, w - 1 - m, h / 2), FRAME, "нет правой рамки");
    // Разделитель под ячейкой заголовка — тоже белый.
    for x in [m, w / 2, w - 1 - m] {
        assert_eq!(
            at(&f, x, l.header_y + l.header_h),
            FRAME,
            "нет разделителя под заголовком"
        );
    }
    // Фон ячейки — красный, как обычные клетки кокпита.
    assert_eq!(at(&f, l.margin + l.frame + 1, l.header_y + 1), HEADER_BG);
    // В ячейке есть белые пиксели заголовка.
    let mut title_px = 0;
    for y in l.header_y..l.header_y + l.header_h {
        for x in l.margin + l.frame..w - l.margin - l.frame {
            if at(&f, x, y) == HEADER_TEXT {
                title_px += 1;
            }
        }
    }
    assert!(title_px > 0, "заголовок не нарисован белым");
    // Нижняя панель — такая же красная ячейка таблицы, как шапка: сверху
    // белый разделитель, внутри красная заливка.
    assert_eq!(
        at(&f, w / 2, l.panel_y - l.frame),
        FRAME,
        "нет разделителя над нижней панелью"
    );
    assert_eq!(
        at(&f, l.margin + l.frame + 1, l.panel_y + 1),
        HEADER_BG,
        "фон нижней панели не красный"
    );
}

/// Точные позиции звёзд в HD-слое: звезда попадает в пиксель `star_px`,
/// окрашенный в свой постоянный цвет.
#[test]
fn star_positions_are_scaled_field_coordinates() {
    let mut map = opened();
    // Уводим курсор из системы, чтобы перекрестие не перекрывало LAVE.
    map.move_by(-255, -255);
    let font = vec![0u8; 0x300];
    let mut f = Frame::new(1024, 768);
    map.draw(&mut f, &font);
    let l = map.layout(1024, 768);
    let at = |f: &Frame, x: i32, y: i32| f.pixels()[y as usize * f.width + x as usize];
    let p7 = &map.planets[7];
    let (lx, ly) = l.star_px(p7.x, p7.y() - FIELD_TOP);
    assert_eq!(at(&f, lx, ly), galaxy::color(p7.state));
    let p204 = &map.planets[204];
    let (ox, oy) = l.star_px(p204.x, p204.y() - FIELD_TOP);
    let c = at(&f, ox, oy);
    assert!(
        c == galaxy::color(p204.state)
            || c == NEAR_RING
            || c == SYS_RING
            || c == RANGE
            || c == CURSOR,
        "ORESQU pixel = {c:#010X}"
    );
}

/// Отладочный дамп карты в `tmp/hdmap.ppm` по слепку памяти реальной игры:
/// `cargo test --release dump_map -- --ignored`. Затем, например,
/// `convert tmp/hdmap.ppm tmp/hdmap.png`. В `tmp/wf/mem.bin` уже есть
/// ПЗУ (0x0..0x4000), откуда берутся данные игры; шрифт встроен в нативный
/// код. Переменная `ELITE_MAP_ZOOM` задаёт зум для дампа.
#[test]
#[ignore]
fn dump_map_to_tmp() {
    let mem = std::fs::read("tmp/wf/mem.bin").expect("tmp/wf/mem.bin");
    let mut map = Map::new();
    map.open(&mem, galaxy::KLADOV_GALAXY);
    map.win_w = 1280;
    map.win_h = 720;
    if let Ok(z) = std::env::var("ELITE_MAP_ZOOM") {
        if let Ok(z) = z.parse::<f32>() {
            let zmax = map.max_zoom();
            while map.zoom() < z && map.zoom() < zmax {
                map.zoom_by(1);
            }
        }
    }
    let font = crate::font::ZX_FONT;
    let mut f = Frame::new(1280, 720);
    map.draw(&mut f, font);
    let mut out = Vec::with_capacity(f.width * f.height * 3 + 32);
    out.extend_from_slice(format!("P6\n{} {}\n255\n", f.width, f.height).as_bytes());
    for &p in f.pixels() {
        out.push((p >> 16) as u8);
        out.push((p >> 8) as u8);
        out.push(p as u8);
    }
    std::fs::write("tmp/hdmap.ppm", out).expect("write tmp/hdmap.ppm");
}
