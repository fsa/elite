# Интеграция с оригинальной игрой

Как нативные экраны сочетаются с эмуляцией Z80. Эмулятор работает всегда, но его вывод перекрывается нативными экранами; нативный код берёт игровые данные только через прослойки состояния, а не напрямую из эмулятора.

Материал разбит по темам в каталоге [`game-integration/`](game-integration/).

## Разделы

| Документ | Тема |
| --- | --- |
| [startup.md](game-integration/startup.md) | Загрузка и старт: встраиваемые образы, банки памяти, подготовка cold-образа, точка входа `0x7394`, холодный старт, чит `Alt+A` |
| [modes.md](game-integration/modes.md) | Режимы и переключение: нативный режим против эмулятора, клавиша `` ` ``, меню `Esc`, пауза Кладова, ускорение `Alt+W/S/X`, отладочная полоса `Alt+D`, системный курсор |
| [station.md](game-integration/station.md) | Нативная станция: заморозка Z80, таблица станционных клавиш, кнопки `G`/`H`, закупка оборудования |
| [screens.md](game-integration/screens.md) | Нативные экраны: общие правила открытия, экраны цен/планеты/рейтинга, важное ограничение |
| [chart.md](game-integration/chart.md) | Нативная карта галактики: масштабы `I`/`O`, управление, курсор, поиск планеты |
| [inventory.md](game-integration/inventory.md) | Нативный инвентарь (`Enter`/`F5`) |
| [missions.md](game-integration/missions.md) | Миссии и состояние игры: первая и третья миссии, `Missions`/`MissionInfo`, рыночный сеанс |
| [saves.md](game-integration/saves.md) | Сохранения и загрузка: экраны `SAVE`/`LOAD`, заглушка `LOADING`, экран памяти commander (`Alt+E`) |
| [flight.md](game-integration/flight.md) | Полёт и переходы: вылет, стыковка, гиперпереход, снимки и интерполяция, гибель, отсчёт и анимации |
| [cockpit.md](game-integration/cockpit.md) | Приборы кокпита: лазеры и прицел, индикатор опасности, радар, компас |
| [audio.md](game-integration/audio.md) | Звук: протокол General Sound, сэмплы, фильтр бипера |
| [splash.md](game-integration/splash.md) | Заставка: определение состояния, перебор кораблей, переключение на интро эмулятора |

## Быстрый поиск

- Старт, образы, точка входа → [startup.md](game-integration/startup.md)
- Режимы, пауза, ускорение `Alt+W/S/X`, отладочная полоса `Alt+D` → [modes.md](game-integration/modes.md)
- Станция, её клавиши, закупка → [station.md](game-integration/station.md)
- Информационные экраны, цены, рейтинг → [screens.md](game-integration/screens.md)
- Карта галактики → [chart.md](game-integration/chart.md)
- Инвентарь → [inventory.md](game-integration/inventory.md)
- Миссии → [missions.md](game-integration/missions.md)
- Сохранения → [saves.md](game-integration/saves.md)
- Полёт, тоннели, интерполяция → [flight.md](game-integration/flight.md)
- Радар, компас, лазеры → [cockpit.md](game-integration/cockpit.md)
- Звук → [audio.md](game-integration/audio.md)
- Заставка → [splash.md](game-integration/splash.md) и [нативная заставка](splash-screen.md)

## Важное ограничение

При изменении переключения экранов необходимо учитывать фактическое состояние и выполнение кода Z80, а не только текущий адрес программного счётчика: длинные игровые процедуры могут выполняться за пределами небольшого участка кода, по которому первоначально распознаётся состояние.

Связанные документы: [обзор архитектуры](overview.md), [нативная заставка](splash-screen.md), [хранение сохранений](save-storage.md), [алгоритм полёта](space-flight.md).
