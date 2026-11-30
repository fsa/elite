# 3 миссия оригинальной Elite

Заставка на фиолетовом фоне. Отображается сразу после стыковки со станцией. Диалог печатается рутиной `sub_D162` с токеном `0x58` в `D` и атрибутом `0x1F`; ответ читается в цикле `sub_E1F7` (`caller = 0xD12F`). Все строки объявления, кроме выбора `Y/N`, original центрирует по ширине экрана.

```text
WANTED

A BRAVE COMMANDER
FOR A SPECIAL MISSION

Are you interested (Y/N)?
```

После согласия большой текст. Фон красный; токен `sub_D162` — `0x59`, атрибут `0x17`, ожидание клавиши из `sub_D11A`.

```text
The Thargons are using the space station at **Anleis** as a base for their invasion.

YOUR MISSION:

TO DESTROY THE SPACE STATION AT **ANLEIS**

Take this E.C.M.System Jammer.

GOOD LUCK!
```

## Байт миссии 3 (M3)

`#01` — предложить миссию 3 (до прыжка)
`#02` — предложить миссию 3 (после прыжка)
`#03` — миссия выдана
`#04` — в системе о станцией таргонов
`#05` — миссия выполнена, поздравление после стыковки
`#06` — при стыковке будет захват таргонами

## Завершение

После стыковки сообщение на синем фоне (токен `0x0A` рутины `sub_D14D`, атрибут `0x0F`, ожидание из `sub_D11A`):

```text
Inhabitants of **Anleis** awards you their highest honour — the Atloetxe-Ouesmale.

LIVE LONG AND PROSPER!
```

Имя системы в обоих сообщениях original печатается кодом `0x10` (`sub_D857`): оно генерируется из 6 байт `PilotGalaxyData0`. Это фиксированная система галактики, не текущая (`PlanetPresent`) и не выбранная игроком на карте (`PlanetName`).
