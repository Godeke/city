use std::collections::HashMap;

use crate::sim::stage3_city::{BuildingKind, City, FixtureKind};
use crate::util::json::Json;
use crate::util::rng::Rng;

#[derive(Clone, Copy, Debug)]
pub struct GoodDef {
    pub id: &'static str,
    pub name: &'static str,
    pub base_price: i32,
    pub nutrition: f32, // >0 edible
    pub carry_prop: &'static str,
}

pub const GOODS: &[GoodDef] = &[
    // Raw materials
    GoodDef { id: "grain", name: "Sack of Grain", base_price: 2, nutrition: 0.0, carry_prop: "grain_sack" },
    GoodDef { id: "timber", name: "Seasoned Timber", base_price: 3, nutrition: 0.0, carry_prop: "firewood" },
    GoodDef { id: "iron_ore", name: "Iron Ore", base_price: 4, nutrition: 0.0, carry_prop: "crate" },
    GoodDef { id: "wool", name: "Raw Wool", base_price: 3, nutrition: 0.0, carry_prop: "basket" },
    GoodDef { id: "herbs", name: "Dried Herbs", base_price: 3, nutrition: 0.0, carry_prop: "basket" },
    GoodDef { id: "firewood", name: "Firewood Bundle", base_price: 2, nutrition: 0.0, carry_prop: "firewood" },
    // Crafted & consumable goods
    GoodDef { id: "bread", name: "Warm Hearth Bread", base_price: 3, nutrition: 38.0, carry_prop: "bread" },
    GoodDef { id: "stew", name: "Hot Spiced Stew", base_price: 5, nutrition: 62.0, carry_prop: "basket" },
    GoodDef { id: "ale", name: "Spiced Amber Ale", base_price: 4, nutrition: 15.0, carry_prop: "basket" },
    GoodDef { id: "tools", name: "Forged Iron Tools", base_price: 14, nutrition: 0.0, carry_prop: "tools" },
    GoodDef { id: "cloth", name: "Woven Dyed Cloth", base_price: 10, nutrition: 0.0, carry_prop: "basket" },
    GoodDef { id: "tonic", name: "Apothecary Mint Tonic", base_price: 9, nutrition: 12.0, carry_prop: "basket" },
];

pub fn good_def(id: &str) -> Option<&'static GoodDef> {
    GOODS.iter().find(|g| g.id == id)
}

#[derive(Clone, Debug, Default)]
pub struct StockRoom {
    pub items: HashMap<String, i32>,
    pub coin: i32,
}

impl StockRoom {
    pub fn qty(&self, good: &str) -> i32 {
        self.items.get(good).copied().unwrap_or(0)
    }

    pub fn add(&mut self, good: &str, amount: i32) {
        if amount <= 0 {
            return;
        }
        *self.items.entry(good.to_string()).or_insert(0) += amount;
    }

    pub fn take(&mut self, good: &str, amount: i32) -> i32 {
        if amount <= 0 {
            return 0;
        }
        let cur = self.qty(good);
        let taken = cur.min(amount);
        if taken > 0 {
            let left = cur - taken;
            if left == 0 {
                self.items.remove(good);
            } else {
                self.items.insert(good.to_string(), left);
            }
        }
        taken
    }

    pub fn items_json(&self) -> Json {
        let mut pairs: Vec<(&String, &i32)> = self.items.iter().filter(|&(_, &q)| q > 0).collect();
        pairs.sort_by(|a, b| a.0.cmp(b.0));
        Json::arr(
            pairs
                .into_iter()
                .map(|(k, &q)| {
                    let mut o = Json::obj();
                    o.push_kv("id", Json::str(k));
                    o.push_kv("name", Json::str(good_def(k).map(|d| d.name).unwrap_or(k.as_str())));
                    o.push_kv("qty", Json::Int(q as i64));
                    o
                })
                .collect(),
        )
    }
}

#[derive(Clone, Debug)]
pub struct HaulOrder {
    pub good: String,
    pub qty: i32,
    pub source_building: usize,
    pub dest_building: Option<usize>, // Some(bid) for shop/home/warehouse
    pub dest_cart: Option<usize>,     // Some(fixture_id) for street food cart
    pub picked_up: bool,
}

#[derive(Clone, Debug)]
pub struct CityEconomy {
    pub building_stocks: Vec<StockRoom>,          // Indexed by building.id
    pub cart_stocks: HashMap<usize, StockRoom>,   // Keyed by StreetFixture.id
    pub shortages: Vec<String>,
    pub total_deliveries: u64,
    pub total_meals_eaten: u64,
    pub total_family_dinners: u64,
    pub tax_modifier: i32,                        // +1s when Market Tax edict is active
    pub bread_subsidy_active: bool,               // -1s on bread & stew when Bread Subsidy is active
}

impl CityEconomy {
    pub fn init(city: &City, rng: &mut Rng) -> Self {
        let mut building_stocks = Vec::with_capacity(city.buildings.len());
        for b in &city.buildings {
            let mut s = StockRoom { items: HashMap::new(), coin: 60 };
            match b.kind {
                BuildingKind::Farmhouse => {
                    s.add("grain", rng.range_i32(18, 30));
                    s.add("wool", rng.range_i32(6, 14));
                    s.add("herbs", rng.range_i32(5, 11));
                    s.add("firewood", rng.range_i32(8, 14));
                    s.add("bread", rng.range_i32(4, 8));
                }
                BuildingKind::Warehouse => {
                    s.coin = 240;
                    s.add("grain", 42);
                    s.add("timber", 34);
                    s.add("iron_ore", 28);
                    s.add("wool", 24);
                    s.add("herbs", 20);
                    s.add("firewood", 38);
                }
                BuildingKind::Bakery => {
                    s.coin = 120;
                    s.add("grain", 14);
                    s.add("firewood", 10);
                    s.add("bread", 24);
                }
                BuildingKind::Tavern => {
                    s.coin = 160;
                    s.add("grain", 10);
                    s.add("herbs", 8);
                    s.add("firewood", 12);
                    s.add("stew", 18);
                    s.add("ale", 26);
                    s.add("bread", 12);
                }
                BuildingKind::Smithy => {
                    s.coin = 130;
                    s.add("iron_ore", 14);
                    s.add("firewood", 12);
                    s.add("tools", 10);
                }
                BuildingKind::Weaver => {
                    s.coin = 110;
                    s.add("wool", 14);
                    s.add("cloth", 10);
                }
                BuildingKind::Carpenter => {
                    s.coin = 110;
                    s.add("timber", 16);
                    s.add("firewood", 22);
                }
                BuildingKind::Apothecary => {
                    s.coin = 125;
                    s.add("herbs", 14);
                    s.add("tonic", 10);
                }
                BuildingKind::MarketHall => {
                    s.coin = 220;
                    s.add("bread", 20);
                    s.add("stew", 10);
                    s.add("grain", 16);
                    s.add("firewood", 18);
                    s.add("cloth", 8);
                    s.add("tools", 6);
                    s.add("tonic", 6);
                }
                BuildingKind::House => {
                    s.coin = rng.range_i32(15, 55);
                    // Varied home pantries: some well-stocked, some low so morning/afternoon shopping flows naturally!
                    s.add("bread", rng.range_i32(2, 9));
                    s.add("firewood", rng.range_i32(1, 5));
                    if rng.chance(0.35) {
                        s.add("stew", rng.range_i32(1, 3));
                    }
                    if rng.chance(0.3) {
                        s.add("ale", rng.range_i32(1, 2));
                    }
                }
                _ => {
                    s.add("firewood", 6);
                    s.add("bread", 4);
                }
            }
            building_stocks.push(s);
        }

        let mut cart_stocks = HashMap::new();
        for f in &city.fixtures {
            if f.kind == FixtureKind::FoodCart {
                let mut cs = StockRoom { items: HashMap::new(), coin: 45 };
                cs.add("stew", 16);
                cs.add("bread", 18);
                cs.add("ale", 10);
                cart_stocks.insert(f.id, cs);
            }
        }

        Self {
            building_stocks,
            cart_stocks,
            shortages: Vec::new(),
            total_deliveries: 0,
            total_meals_eaten: 0,
            total_family_dinners: 0,
            tax_modifier: 0,
            bread_subsidy_active: false,
        }
    }

    pub fn total_city_qty(&self, good: &str) -> i32 {
        let b_sum: i32 = self.building_stocks.iter().map(|s| s.qty(good)).sum();
        let c_sum: i32 = self.cart_stocks.values().map(|s| s.qty(good)).sum();
        b_sum + c_sum
    }

    /// Scarcity & Civic-Edict adjusted dynamic price.
    pub fn dynamic_price(&self, good: &str) -> i32 {
        let base = good_def(good).map(|d| d.base_price).unwrap_or(4);
        let qty = self.total_city_qty(good);
        let scarcity_price = if qty < 15 {
            base + 3
        } else if qty < 35 {
            base + 1
        } else if qty > 180 {
            (base - 1).max(1)
        } else {
            base
        };
        let subsidy = if self.bread_subsidy_active && matches!(good, "bread" | "stew") { -1 } else { 0 };
        (scarcity_price + self.tax_modifier + subsidy).max(1)
    }

    /// Run one workshop craft step when a worker finishes a station cycle; returns `Err(missing_good)` if inputs are short.
    pub fn run_workshop_recipe(&mut self, bid: usize, kind: BuildingKind) -> Result<&'static str, &'static str> {
        let st = &mut self.building_stocks[bid];
        match kind {
            BuildingKind::Farmhouse => {
                st.add("grain", 3);
                st.add("wool", 1);
                st.add("herbs", 1);
                Ok("grain")
            }
            BuildingKind::Bakery => {
                if st.qty("grain") < 1 {
                    return Err("grain");
                }
                if st.qty("firewood") < 1 {
                    return Err("firewood");
                }
                st.take("grain", 1);
                st.take("firewood", 1);
                st.add("bread", 4);
                Ok("bread")
            }
            BuildingKind::Tavern => {
                if st.qty("grain") < 1 {
                    return Err("grain");
                }
                st.take("grain", 1);
                st.take("herbs", 1);
                st.take("firewood", 1);
                st.add("stew", 3);
                st.add("ale", 3);
                Ok("stew")
            }
            BuildingKind::Smithy => {
                if st.qty("iron_ore") < 1 {
                    return Err("iron_ore");
                }
                if st.qty("firewood") < 1 {
                    return Err("firewood");
                }
                st.take("iron_ore", 1);
                st.take("firewood", 1);
                st.add("tools", 2);
                Ok("tools")
            }
            BuildingKind::Weaver => {
                if st.qty("wool") < 1 {
                    return Err("wool");
                }
                st.take("wool", 1);
                st.add("cloth", 2);
                Ok("cloth")
            }
            BuildingKind::Carpenter => {
                if st.qty("timber") < 1 {
                    return Err("timber");
                }
                st.take("timber", 1);
                st.add("firewood", 4);
                Ok("firewood")
            }
            BuildingKind::Apothecary => {
                if st.qty("herbs") < 1 {
                    return Err("herbs");
                }
                st.take("herbs", 1);
                st.add("tonic", 2);
                Ok("tonic")
            }
            _ => Ok("service"),
        }
    }

    /// Find the closest source building (Warehouse/Farm/Carpenter/Bakery/Tavern) holding at least `min_qty` of `good`.
    pub fn find_source_building(&self, city: &City, good: &str, min_qty: i32, exclude: Option<usize>) -> Option<usize> {
        let mut best: Option<(usize, i32)> = None;
        for b in &city.buildings {
            if Some(b.id) == exclude || b.kind == BuildingKind::House {
                continue;
            }
            let q = self.building_stocks[b.id].qty(good);
            if q >= min_qty {
                // Prefer Warehouses/Farms/Producers with highest surplus
                if best.map(|(_, bq)| q > bq).unwrap_or(true) {
                    best = Some((b.id, q));
                }
            }
        }
        best.map(|(id, _)| id)
    }

    /// Find a needy workshop, market, or food cart that needs a physical hauling delivery!
    pub fn find_hauling_order(&self, city: &City) -> Option<HaulOrder> {
        // 1. Check street food carts running low on stew or bread
        for f in &city.fixtures {
            if f.kind != FixtureKind::FoodCart {
                continue;
            }
            if let Some(cs) = self.cart_stocks.get(&f.id) {
                if cs.qty("bread") < 6 {
                    if let Some(src) = self.find_source_building(city, "bread", 5, None) {
                        return Some(HaulOrder {
                            good: "bread".into(),
                            qty: 5,
                            source_building: src,
                            dest_building: None,
                            dest_cart: Some(f.id),
                            picked_up: false,
                        });
                    }
                }
                if cs.qty("stew") < 5 {
                    if let Some(src) = self.find_source_building(city, "stew", 4, None) {
                        return Some(HaulOrder {
                            good: "stew".into(),
                            qty: 4,
                            source_building: src,
                            dest_building: None,
                            dest_cart: Some(f.id),
                            picked_up: false,
                        });
                    }
                }
            }
        }

        // 2. Check workshops needing raw materials
        for b in &city.buildings {
            let st = &self.building_stocks[b.id];
            let need: Option<(&str, i32)> = match b.kind {
                BuildingKind::Bakery => {
                    if st.qty("grain") < 6 { Some(("grain", 6)) }
                    else if st.qty("firewood") < 5 { Some(("firewood", 5)) }
                    else { None }
                }
                BuildingKind::Smithy => {
                    if st.qty("iron_ore") < 5 { Some(("iron_ore", 5)) }
                    else if st.qty("firewood") < 5 { Some(("firewood", 5)) }
                    else { None }
                }
                BuildingKind::Weaver if st.qty("wool") < 5 => Some(("wool", 5)),
                BuildingKind::Apothecary if st.qty("herbs") < 5 => Some(("herbs", 5)),
                BuildingKind::Carpenter if st.qty("timber") < 6 => Some(("timber", 6)),
                BuildingKind::Tavern => {
                    if st.qty("grain") < 5 { Some(("grain", 5)) }
                    else if st.qty("firewood") < 5 { Some(("firewood", 5)) }
                    else { None }
                }
                BuildingKind::MarketHall => {
                    if st.qty("bread") < 8 { Some(("bread", 6)) }
                    else if st.qty("firewood") < 8 { Some(("firewood", 6)) }
                    else { None }
                }
                BuildingKind::Warehouse => {
                    if st.qty("grain") < 20 { Some(("grain", 8)) }
                    else { None }
                }
                _ => None,
            };
            if let Some((good, qty)) = need {
                if let Some(src) = self.find_source_building(city, good, qty, Some(b.id)) {
                    return Some(HaulOrder {
                        good: good.into(),
                        qty,
                        source_building: src,
                        dest_building: Some(b.id),
                        dest_cart: None,
                        picked_up: false,
                    });
                }
            }
        }
        None
    }

    pub fn record_shortage(&mut self, msg: String) {
        if !self.shortages.contains(&msg) {
            self.shortages.push(msg);
            if self.shortages.len() > 10 {
                self.shortages.remove(0);
            }
        }
    }

    pub fn caravan_restock_warehouses(&mut self, city: &City) {
        for b in &city.buildings {
            if b.kind == BuildingKind::Warehouse {
                let s = &mut self.building_stocks[b.id];
                s.add("grain", 18);
                s.add("iron_ore", 12);
                s.add("timber", 14);
                s.add("wool", 10);
                s.add("herbs", 8);
                s.add("firewood", 14);
            }
        }
    }

    pub fn economy_json(&self, city: &City, active_hauls: usize) -> Json {
        let mut root = Json::obj();
        root.push_kv("total_deliveries", Json::Int(self.total_deliveries as i64));
        root.push_kv("total_meals_eaten", Json::Int(self.total_meals_eaten as i64));
        root.push_kv("total_family_dinners", Json::Int(self.total_family_dinners as i64));
        root.push_kv("active_hauls", Json::Int(active_hauls as i64));

        // City-wide goods summary + dynamic scarcity prices
        let goods_j: Vec<Json> = GOODS
            .iter()
            .map(|g| {
                let mut o = Json::obj();
                o.push_kv("id", Json::str(g.id));
                o.push_kv("name", Json::str(g.name));
                o.push_kv("total_qty", Json::Int(self.total_city_qty(g.id) as i64));
                o.push_kv("price", Json::Int(self.dynamic_price(g.id) as i64));
                o.push_kv("edible", Json::Bool(g.nutrition > 0.0));
                o
            })
            .collect();
        root.push_kv("goods", Json::arr(goods_j));

        // Street Food Carts live stock
        let carts_j: Vec<Json> = city
            .fixtures
            .iter()
            .filter(|f| f.kind == FixtureKind::FoodCart)
            .map(|f| {
                let mut o = Json::obj();
                o.push_kv("fixture_id", Json::Int(f.id as i64));
                o.push_kv("name", Json::str(&f.name));
                if let Some(cs) = self.cart_stocks.get(&f.id) {
                    o.push_kv("items", cs.items_json());
                    o.push_kv("coin", Json::Int(cs.coin as i64));
                }
                o
            })
            .collect();
        root.push_kv("food_carts", Json::arr(carts_j));

        // Key Shops, Warehouses & Farms live stock
        let shops_j: Vec<Json> = city
            .buildings
            .iter()
            .filter(|b| !matches!(b.kind, BuildingKind::House | BuildingKind::Ruin | BuildingKind::Guardhouse | BuildingKind::Keep))
            .take(24)
            .map(|b| {
                let st = &self.building_stocks[b.id];
                let mut o = Json::obj();
                o.push_kv("id", Json::Int(b.id as i64));
                o.push_kv("name", Json::str(&b.name));
                o.push_kv("kind", Json::str(b.kind.as_str()));
                o.push_kv("coin", Json::Int(st.coin as i64));
                o.push_kv("items", st.items_json());
                o
            })
            .collect();
        root.push_kv("shops", Json::arr(shops_j));

        // Household pantry overview (how many homes well-stocked vs low!)
        let mut homes_total = 0;
        let mut homes_low_food = 0;
        let mut homes_low_wood = 0;
        for b in &city.buildings {
            if b.kind == BuildingKind::House {
                homes_total += 1;
                let st = &self.building_stocks[b.id];
                if st.qty("bread") + st.qty("stew") < 3 {
                    homes_low_food += 1;
                }
                if st.qty("firewood") < 1 {
                    homes_low_wood += 1;
                }
            }
        }
        let mut h_sum = Json::obj();
        h_sum.push_kv("total_homes", Json::Int(homes_total));
        h_sum.push_kv("low_food_homes", Json::Int(homes_low_food));
        h_sum.push_kv("low_firewood_homes", Json::Int(homes_low_wood));
        root.push_kv("households", h_sum);
        root.push_kv("shortages", Json::arr(self.shortages.iter().map(|s| Json::str(s)).collect()));
        root
    }

    pub fn building_stock_json(&self, city: &City, bid: usize) -> Option<Json> {
        let b = city.buildings.get(bid)?;
        let st = self.building_stocks.get(bid)?;
        let mut o = Json::obj();
        o.push_kv("id", Json::Int(b.id as i64));
        o.push_kv("name", Json::str(&b.name));
        o.push_kv("kind", Json::str(b.kind.as_str()));
        o.push_kv("district", Json::str(&b.district));
        o.push_kv("coin", Json::Int(st.coin as i64));
        o.push_kv("items", st.items_json());
        Some(o)
    }
}
