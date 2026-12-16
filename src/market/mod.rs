//! Нативный экран цен — `F8` (альтернатива оригинальной `K`).
//!
//! Показывает текущие цены на товары станции, прочитанные из памяти Z80,
//! остатки на складе и количество каждого товара в трюме корабля. Экран можно
//! открыть и в полёте — цены там те же, что у оригинальной команды `K`, но
//! торговать выбранной строкой можно только на станции: `←` продаёт одну
//! единицу, `→` покупает.
//! Оформление в стиле экранов информации о планете и командира.
//!
//! Цены пересчитываются самим Z80 в `InitGame`/`GenerateAnotherPrice` при
//! пристыковке: параметры из `TableBasePrice` (17 x 5 байт) комбинируются с
//! `PlanetEconomy` и `PilotRnd`, результат пишется в `ProductPrice`. Остатки
//! лежат отдельно, сразу за `PilotPlanetGov`. Нативный экран не считает цены
//! сам, а читает готовые таблицы — поэтому он всегда совпадает с эмулятором.
//!
//! Покупка/продажа повторяет оригинальные `sub_E77B` (`Cmd_2_BuyProducts`) и
//! `sub_E935` (`Cmd_3_SellProducts`): деньги, остатки, трюм и «криминальные»
//! товары меняются прямо в живом блоке командира, так что Z80 сразу видит
//! результат сделки.

use crate::display::Frame;

mod draw;
#[cfg(test)]
mod tests;

/// Адрес таблицы параметров генерации цен `TableBasePrice` (версия Кладова).
/// 17 записей по 5 байт: базовая цена, экономика, разброс и количество.
/// Используется Z80 в `GenerateAnotherPrice`; нативный экран читает уже
/// готовые [`ADDR_PRODUCT_PRICE`] и [`ADDR_QUANTITY`].
const ADDR_TABLE_BASE_PRICE: usize = 0x701B;
/// Адрес таблицы цен `ProductPrice` (версия Кладова).
/// 17 записей по 2 байта (LE), цена в десятых кредита. Оттуда же читает
/// оригинальный экран рынка (`Cmd_2_BuyProducts`).
const ADDR_PRODUCT_PRICE: usize = 0xE1BD;
/// Адрес таблицы остатков товаров — `PilotPlanetGov + 1` (версия Кладова).
/// 17 байт, по одному на товар; именно оттуда оригинал берёт «QUANTITY FOR SALE».
const ADDR_QUANTITY: usize = 0xD09E;
/// Число товаров на рынке.
const GOODS_COUNT: usize = 17;

/// Живой блок командира: `PilotName` (совпадает с `equip::KLADOV_SHOP.pilot`).
const PILOT: u16 = 0xD054;
/// `PilotLegalStatus` — растёт при покупке рабов и наркотиков.
const OFF_LEGAL: usize = 11;
/// `PilotCash2low` (u16 LE, «десятки тысяч» десятых кредита).
const OFF_CASH2: usize = 18;
/// `PilotCash1` (u16 LE, «десятые» 0..9999).
const OFF_CASH1: usize = 20;
/// Массив груза — 17 товаров сразу за `PilotRnd` (`PilotRnd + 1`).
const OFF_CARGO: usize = 23;
/// `PilotFreeCargo` — свободный тоннаж.
const OFF_FREE_CARGO: usize = 40;
/// `PilotExtWeapon`: бит 5 запрещает торговлю (в трюме десант/беженцы).
const OFF_EXT_WEAPON: usize = 92;
/// `PilotMineralLife`: `0` — колонии нет, `0xFF` — погибла.
const OFF_MINERAL_LIFE: usize = 51;
/// Индекс `Minerals` в таблице товаров.
const MINERALS_INDEX: usize = 12;
/// Цена одной тонны Mineral Life в десятых кредита (1000 Cr).
const MINERAL_LIFE_PRICE_TENTHS: u32 = 10_000;
/// Максимум, который можно записать в две ячейки денег (`cash2*10000+cash1`).
const MAX_CASH_TENTHS: u32 = 65535 * 10000 + 9999;

/// Названия товаров в порядке таблицы рынка (версия Кладова).
const GOODS: [&str; GOODS_COUNT] = [
    "Food",
    "Textiles",
    "Radioactives",
    "Slaves",
    "Liquor/Wines",
    "Luxuries",
    "Narcotics",
    "Computers",
    "Machinery",
    "Alloys",
    "Firearms",
    "Furs",
    "Minerals",
    "Gold",
    "Platinum",
    "Gem-Stones",
    "Alien Items",
];

/// Единица измерения товара по индексу в таблице рынка.
fn unit(index: usize) -> &'static str {
    match index {
        13 | 14 => "kg",
        15 => "g",
        _ => "t",
    }
}

/// Раскладка экрана рынка (версия Кладова).
#[derive(Clone, Copy)]
pub struct MarketLayout {
    /// Адрес таблицы параметров генерации цен (17 x 5 байт).
    #[allow(dead_code)]
    pub params: usize,
    /// Адрес таблицы цен (17 x u16 LE).
    pub prices: usize,
    /// Адрес таблицы остатков (17 x u8).
    pub quantities: usize,
    /// Адрес живого блока командира — деньги, груз и свободный тоннаж.
    pub pilot: u16,
}

/// Раскладка версии Кладова.
pub const KLADOV_MARKET: MarketLayout = MarketLayout {
    params: ADDR_TABLE_BASE_PRICE,
    prices: ADDR_PRODUCT_PRICE,
    quantities: ADDR_QUANTITY,
    pilot: PILOT,
};

/// Строка товара для отрисовки.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    /// Название товара.
    pub name: &'static str,
    /// Единица измерения (`t`, `kg`, `g`).
    pub unit: &'static str,
    /// Цена за единицу в десятых кредита.
    pub price_tenths: u16,
    /// Количество, доступное для покупки на станции.
    pub quantity: u8,
    /// Количество этого товара в грузовом отсеке корабля.
    pub in_hold: u8,
}

/// Снимок рынка для отрисовки.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Info {
    pub items: Vec<Item>,
    /// Деньги командира в десятых кредита (для подсказки на экране).
    pub cash_tenths: u32,
}

/// Пункты вертикального диалога продажи Mineral Life: количество, продажа и
/// отмена. Выбор перемещается стрелками вверх/вниз.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MineralSaleSelection {
    Amount,
    Sell,
    Cancel,
}

/// Состояние диалога выбора количества Mineral Life к продаже.
///
/// Original продаёт минеральную жизнь партиями не меньше трёх тонн
/// (`sub_D5B4`): если в трюме остаётся меньше трёх тонн, колония гибнет.
/// Поэтому допустимы либо партии, после которых остаётся не меньше трёх
/// тонн, либо продажа всей колонии целиком.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MineralSale {
    /// Всего Mineral Life в трюме при открытии диалога.
    pub total: u8,
    /// Сколько выбрано к продаже; `0` — ничего не продаём.
    pub amount: u8,
    /// Выбранный пункт диалога.
    pub selection: MineralSaleSelection,
}

/// Состояние и отрисовка нативного экрана рынка.
pub struct Market {
    /// Включён ли нативный показ рынка (альтернатива оригинальному экрану `K`).
    pub native: bool,
    layout: MarketLayout,
    info: Info,
    /// Выбранная строка списка товаров (только на станции).
    cursor: usize,
    /// Результат последней сделки (или причина отказа).
    notice: Option<String>,
    /// Корабль на станции: в полёте экран только для просмотра цен, поэтому
    /// подсветка строки и подсказки торговли не рисуются.
    docked: bool,
    /// Имя текущей системы из централизованного состояния игры — слева в
    /// заголовке (`LAVE MARKET PRICES`).
    system: String,
    /// Открытый диалог продажи Mineral Life.
    mineral_sale: Option<MineralSale>,
}

impl Default for Market {
    fn default() -> Self {
        Self::new()
    }
}

impl Market {
    /// Новый выключенный экран.
    pub fn new() -> Self {
        Self {
            native: false,
            layout: KLADOV_MARKET,
            info: Info::default(),
            cursor: 0,
            notice: None,
            docked: false,
            system: String::new(),
            mineral_sale: None,
        }
    }

    /// Обновить данные рынка из памяти запущенной игры.
    ///
    /// `docked` и `system` приходят из централизованного состояния игры,
    /// чтобы не обращаться к эмулятору напрямую.
    pub fn refresh(
        &mut self,
        mem: &[u8],
        layout: MarketLayout,
        docked: bool,
        system: &str,
    ) {
        self.layout = layout;
        self.info = read_info(mem, layout);
        self.cursor = self.cursor.min(self.info.items.len().saturating_sub(1));
        self.docked = docked;
        self.system = system.to_string();
    }

    /// Включить нативный показ и прочитать текущие данные.
    pub fn enable(&mut self, mem: &[u8], layout: MarketLayout, docked: bool, system: &str) {
        self.cursor = 0;
        self.notice = None;
        self.mineral_sale = None;
        self.refresh(mem, layout, docked, system);
        self.native = true;
    }

    /// Выключить нативный показ.
    pub fn disable(&mut self) {
        self.native = false;
        self.mineral_sale = None;
    }

    /// Сдвинуть выбор по списку товаров стрелками вверх/вниз.
    pub fn move_selection(&mut self, delta: i32) {
        if self.info.items.is_empty() {
            return;
        }
        let last = self.info.items.len() - 1;
        self.cursor = (self.cursor as i32 + delta).clamp(0, last as i32) as usize;
    }

    /// Купить одну единицу выбранного товара (`→`).
    pub fn buy(&mut self, mem: &mut [u8], docked: bool) {
        self.trade(mem, true, docked);
    }

    /// Продать одну единицу выбранного товара (`←`).
    ///
    /// Если выбраны `Minerals`, а в трюме живая минеральная жизнь, вместо
    /// обычной продажи открывается диалог выбора количества.
    pub fn sell(&mut self, mem: &mut [u8], docked: bool) {
        if self.mineral_sale.is_some() {
            return;
        }
        if self.try_open_mineral_sale(mem, docked) {
            return;
        }
        self.trade(mem, false, docked);
    }

    /// Открыт ли диалог выбора количества Mineral Life.
    pub fn mineral_sale_open(&self) -> bool {
        self.mineral_sale.is_some()
    }

    /// Текущее состояние диалога продажи Mineral Life.
    #[cfg(test)]
    pub fn mineral_sale(&self) -> Option<MineralSale> {
        self.mineral_sale
    }

    /// Можно ли сейчас продавать минеральную жизнь, а не обычные `Minerals`.
    pub fn mineral_life_sale_available(&self, mem: &[u8], docked: bool) -> bool {
        docked
            && self.cursor == MINERALS_INDEX
            && !passengers_block_trade(mem, self.layout.pilot as usize)
            && mineral_life_alive(mem, self.layout.pilot as usize)
    }

    /// Открыть диалог продажи Mineral Life. Возвращает `false`, если выбран
    /// другой товар или колонии в трюме нет.
    pub fn try_open_mineral_sale(&mut self, mem: &[u8], docked: bool) -> bool {
        if self.mineral_sale.is_some() || !self.mineral_life_sale_available(mem, docked) {
            return false;
        }
        let cargo = self.layout.pilot as usize + OFF_CARGO + MINERALS_INDEX;
        let total = mem.get(cargo).copied().unwrap_or(0);
        self.mineral_sale = Some(MineralSale {
            total,
            amount: 0,
            selection: MineralSaleSelection::Amount,
        });
        true
    }

    /// Увеличить продаваемое количество (`←`), когда выбран пункт количества.
    ///
    /// `held` — клавишу удерживают (автоповтор). Удержание останавливается,
    /// когда в трюме остаётся ровно три тонны: чтобы продать их, кнопку нужно
    /// отпустить и нажать снова.
    pub fn mineral_sale_increase(&mut self, held: bool) {
        let Some(sale) = self.mineral_sale.as_mut() else {
            return;
        };
        if sale.selection != MineralSaleSelection::Amount {
            return;
        }
        sale.amount = next_amount(sale.total, sale.amount, held);
    }

    /// Уменьшить продаваемое количество (`→`) вплоть до нуля, когда выбран
    /// пункт количества.
    pub fn mineral_sale_decrease(&mut self) {
        let Some(sale) = self.mineral_sale.as_mut() else {
            return;
        };
        if sale.selection != MineralSaleSelection::Amount {
            return;
        }
        sale.amount = prev_amount(sale.total, sale.amount);
    }

    /// Переместить выбор по вертикальному списку диалога (`↑`/`↓`).
    pub fn move_mineral_sale_selection(&mut self, delta: i32) {
        let Some(sale) = self.mineral_sale.as_mut() else {
            return;
        };
        let index = match sale.selection {
            MineralSaleSelection::Amount => 0,
            MineralSaleSelection::Sell => 1,
            MineralSaleSelection::Cancel => 2,
        };
        sale.selection = match (index + delta).clamp(0, 2) {
            0 => MineralSaleSelection::Amount,
            1 => MineralSaleSelection::Sell,
            _ => MineralSaleSelection::Cancel,
        };
    }

    /// Подтвердить диалог выбранным пунктом (`Enter`).
    pub fn confirm_mineral_sale(&mut self, mem: &mut [u8], docked: bool) {
        let Some(sale) = self.mineral_sale else {
            return;
        };
        match sale.selection {
            MineralSaleSelection::Amount => {}
            MineralSaleSelection::Cancel => self.mineral_sale = None,
            MineralSaleSelection::Sell => self.sell_mineral_life(mem, sale, docked),
        }
    }

    /// Закрыть диалог без продажи (`Esc`).
    pub fn cancel_mineral_sale(&mut self) {
        self.mineral_sale = None;
    }

    /// Продать выбранное количество Mineral Life по 1000 Cr за тонну.
    fn sell_mineral_life(&mut self, mem: &mut [u8], sale: MineralSale, docked: bool) {
        self.docked = docked;
        if !docked {
            self.notice = Some("DOCK AT A STATION TO TRADE".into());
            return;
        }
        let pilot = self.layout.pilot as usize;
        if passengers_block_trade(mem, pilot) {
            self.notice = Some("PASSENGERS ON BOARD - NO TRADE".into());
            return;
        }
        let cargo = pilot + OFF_CARGO + MINERALS_INDEX;
        let available = mem.get(cargo).copied().unwrap_or(0);
        let left = available.saturating_sub(sale.amount);
        // Продать меньше трёх тонн нельзя, а после продажи в трюме должно
        // остаться либо не меньше трёх тонн, либо ничего (`sub_D5B4`).
        if sale.amount < 3 || sale.amount > available || (left != 0 && left < 3) {
            self.notice = Some("CHOOSE A QUANTITY".into());
            return;
        }
        mem[cargo] -= sale.amount;
        mem[pilot + OFF_FREE_CARGO] = mem[pilot + OFF_FREE_CARGO].saturating_add(sale.amount);
        let cash =
            read_cash(mem, pilot).saturating_add(sale.amount as u32 * MINERAL_LIFE_PRICE_TENTHS);
        write_cash(mem, pilot, cash);
        // Проданная Mineral Life исчезает: на склад станции она не попадает.
        // `sub_D5B4`: меньше трёх тонн — колония погибает. Продажа всей
        // колонии тоже оставляет пустой трюм, поэтому жизнь больше не
        // восстановится до выполнения первой миссии.
        if mem[cargo] < 3 {
            mem[pilot + OFF_MINERAL_LIFE] = 0xFF;
        }
        self.notice = Some(format!("SOLD {} MINERAL LIFE", sale.amount));
        self.mineral_sale = None;
        let system = self.system.clone();
        self.refresh(mem, self.layout, docked, &system);
    }

    /// Совершить сделку с выбранной строкой. Изменения пишутся прямо в живой
    /// блок командира, чтобы эмулятор сразу увидел новые деньги, остатки и груз.
    fn trade(&mut self, mem: &mut [u8], buy: bool, docked: bool) {
        self.docked = docked;
        if !docked {
            self.notice = Some("DOCK AT A STATION TO TRADE".into());
            return;
        }
        let Some(item) = self.info.items.get(self.cursor) else {
            return;
        };
        let i = self.cursor;
        let name = item.name;
        let pilot = self.layout.pilot as usize;
        // В оригинале (`Cmd_2_BuyProducts`) бит 5 PilotExtWeapon означает,
        // что в трюме десант/беженцы и торговать нельзя.
        if mem.get(pilot + OFF_EXT_WEAPON).copied().unwrap_or(0) & 0x20 != 0 {
            self.notice = Some("PASSENGERS ON BOARD - NO TRADE".into());
            return;
        }
        // (`sub_E34C`) золото, платина и драгоценные камни не занимают тоннаж.
        let tonnage = i < 13 || i == 16;
        let stock = self.layout.quantities + i;
        let cargo = pilot + OFF_CARGO + i;
        let free = pilot + OFF_FREE_CARGO;
        let price = read_u16(mem, self.layout.prices + i * 2) as u32;
        let mut cash = read_cash(mem, pilot);

        if buy {
            if mem.get(stock).copied().unwrap_or(0) == 0 {
                self.notice = Some("NONE FOR SALE".into());
                return;
            }
            if cash < price {
                self.notice = Some("NOT ENOUGH CASH".into());
                return;
            }
            if tonnage && mem.get(free).copied().unwrap_or(0) == 0 {
                self.notice = Some("CARGO HOLD FULL".into());
                return;
            }
            if mem.get(cargo).copied().unwrap_or(0) == u8::MAX {
                self.notice = Some("CARGO HOLD FULL".into());
                return;
            }
            mem[stock] -= 1;
            mem[cargo] += 1;
            cash -= price;
            if tonnage {
                mem[free] -= 1;
            }
            // (`sub_D1B5`) рабы и наркотики повышают юридический статус.
            if i == 3 || i == 6 {
                let legal = &mut mem[pilot + OFF_LEGAL];
                *legal = legal.saturating_add(2);
            }
            self.notice = Some(format!("BOUGHT 1 {}", name));
        } else {
            if mem.get(cargo).copied().unwrap_or(0) == 0 {
                self.notice = Some(format!("NO {} IN HOLD", name));
                return;
            }
            mem[cargo] -= 1;
            cash = cash.saturating_add(price);
            mem[stock] = mem[stock].saturating_add(1);
            if tonnage {
                mem[free] = mem[free].saturating_add(1);
            }
            self.notice = Some(format!("SOLD 1 {}", name));
        }
        write_cash(mem, pilot, cash);
        let system = self.system.clone();
        self.refresh(mem, self.layout, docked, &system);
    }

    /// Нарисовать экран во весь слой.
    pub fn draw(&self, hd: &mut Frame, font: &[u8; crate::font::ZX_FONT_LEN]) {
        draw::draw(hd, font, self);
    }
}

/// Жива ли минеральная жизнь в трюме (`sub_D5B4`). `PilotMineralLife`
/// ненулевой и не `0xFF`, а минералов не меньше трёх тонн.
fn mineral_life_alive(mem: &[u8], pilot: usize) -> bool {
    let life = mem.get(pilot + OFF_MINERAL_LIFE).copied().unwrap_or(0);
    let minerals = mem
        .get(pilot + OFF_CARGO + MINERALS_INDEX)
        .copied()
        .unwrap_or(0);
    life != 0 && life != 0xFF && minerals >= 3
}

/// В трюме десант/беженцы: бит 5 `PilotExtWeapon` запрещает торговлю.
fn passengers_block_trade(mem: &[u8], pilot: usize) -> bool {
    mem.get(pilot + OFF_EXT_WEAPON).copied().unwrap_or(0) & 0x20 != 0
}

/// Допустимые количества Mineral Life к продаже из `total` тонн.
///
/// После продажи в трюме должно остаться либо не меньше трёх тонн, либо
/// ничего (`sub_D5B4`). Например, из семи тонн можно продать 3, 4 или 7.
fn allowed_amounts(total: u8) -> Vec<u8> {
    (3..=total)
        .filter(|&amount| {
            let left = total - amount;
            left == 0 || left >= 3
        })
        .collect()
}

/// Следующее допустимое количество при нажатии влево.
///
/// При удержании (`held`) переход к продаже всей колонии блокируется, пока в
/// трюме остаётся ровно три тонны: отпустив и нажав кнопку снова, игрок может
/// продать и их.
fn next_amount(total: u8, amount: u8, held: bool) -> u8 {
    if held && amount != 0 && total > 3 && total - amount == 3 {
        return amount;
    }
    let allowed = allowed_amounts(total);
    allowed
        .iter()
        .copied()
        .find(|&value| value > amount)
        .unwrap_or(amount)
}

/// Предыдущее допустимое количество при нажатии вправо. Ноль остаётся
/// нулём: ничего не продаём.
fn prev_amount(total: u8, amount: u8) -> u8 {
    if amount == 0 {
        return 0;
    }
    let allowed = allowed_amounts(total);
    allowed
        .iter()
        .copied()
        .rev()
        .find(|&value| value < amount)
        .unwrap_or(0)
}

/// Прочитать данные рынка из памяти.
pub(crate) fn read_info(mem: &[u8], layout: MarketLayout) -> Info {
    let pilot = layout.pilot as usize;
    let mut items = Vec::with_capacity(GOODS_COUNT);
    for i in 0..GOODS_COUNT {
        let price_tenths = read_u16(mem, layout.prices + i * 2);
        let quantity = mem.get(layout.quantities + i).copied().unwrap_or(0);
        let in_hold = mem.get(pilot + OFF_CARGO + i).copied().unwrap_or(0);
        items.push(Item {
            name: GOODS[i],
            unit: unit(i),
            price_tenths,
            quantity,
            in_hold,
        });
    }
    Info {
        items,
        cash_tenths: read_cash(mem, pilot),
    }
}

/// Деньги из блока командира: `cash2*10000 + cash1` десятых кредита.
fn read_cash(mem: &[u8], pilot: usize) -> u32 {
    let cash2 = read_u16(mem, pilot + OFF_CASH2) as u32;
    let cash1 = read_u16(mem, pilot + OFF_CASH1) as u32;
    cash2 * 10000 + cash1
}

/// Записать деньги обратно, нормализуя перенос из `cash1` в `cash2`
/// (`IncCASH`/`sub_D3FD` в оригинале).
fn write_cash(mem: &mut [u8], pilot: usize, cash: u32) {
    let cash = cash.min(MAX_CASH_TENTHS);
    let cash2 = (cash / 10000) as u16;
    let cash1 = (cash % 10000) as u16;
    mem[pilot + OFF_CASH2..pilot + OFF_CASH2 + 2].copy_from_slice(&cash2.to_le_bytes());
    mem[pilot + OFF_CASH1..pilot + OFF_CASH1 + 2].copy_from_slice(&cash1.to_le_bytes());
}

fn read_u16(mem: &[u8], addr: usize) -> u16 {
    let lo = mem.get(addr).copied().unwrap_or(0) as u16;
    let hi = mem.get(addr + 1).copied().unwrap_or(0) as u16;
    lo | (hi << 8)
}
