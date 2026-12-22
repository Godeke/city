use std::collections::HashMap;

use crate::sim::stage2_region::RegionHistory;
use crate::sim::stage3_city::{BuildingKind, City};
use crate::sim::stage4_society::{Citizen, KnownFact, Profession, Society};
use crate::util::json::{Json, f32_round};
use crate::util::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Sleeping,
    AtHome,
    Commuting,
    Working,
    MarketShopping,
    TavernSocializing,
    Patrolling,
    Strolling,
}

impl Activity {
    pub fn as_str(self) -> &'static str {
        match self {
            Activity::Sleeping => "Sleeping at home",
            Activity::AtHome => "Eating at home",
            Activity::Commuting => "Walking across town",
            Activity::Working => "Working",
            Activity::MarketShopping => "Buying goods at market",
            Activity::TavernSocializing => "Socializing at the tavern",
            Activity::Patrolling => "Patrolling the streets",
            Activity::Strolling => "Strolling the plaza",
        }
    }
}

#[derive(Clone, Debug)]
pub struct NpcAgent {
    pub citizen_id: usize,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub target_x: f32,
    pub target_z: f32,
    pub target_building: Option<usize>,
    pub activity: Activity,
    pub hunger: f32,   // 0 (full) .. 100 (starving)
    pub energy: f32,   // 0 (exhausted) .. 100 (rested)
    pub mood: f32,     // 0 .. 100
    pub schedule_offset_min: f32, // Staggers morning/evening rush naturally
    pub last_rumor_day: u32,
}

#[derive(Clone, Debug)]
pub struct MarketGood {
    pub id: String,
    pub name: String,
    pub stock: i32,
    pub price: i32,
    pub nutrition: f32, // >0 means edible
}

#[derive(Clone, Debug)]
pub struct PlayerAgent {
    pub id: u64,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub coin: i32,
    pub hunger: f32,
    pub stamina: f32,
    pub inventory: Vec<(String, i32)>,
    pub reputation: HashMap<usize, i32>, // citizen_id -> -100..100
    pub discovered_facts: Vec<u32>,
    pub color: [u8; 3],
}

#[derive(Clone, Debug)]
pub struct DialoguePayload {
    pub citizen_id: usize,
    pub speaker_name: String,
    pub profession: String,
    pub traits: Vec<String>,
    pub activity: String,
    pub topic: String,
    pub text: String,
    pub facts_learned: Vec<KnownFact>,
    pub can_trade: bool,
    pub shop_goods: Vec<(String, String, i32)>, // (id, name, price)
}

/// Pluggable dialogue phrasing interface: defaults to 100% deterministic offline phrasing
/// grounded strictly in the simulation's knowledge graph, ready for an optional LLM adapter later.
pub trait DialoguePhraser: Send + Sync {
    fn phrase(
        &self,
        citizen: &Citizen,
        activity: Activity,
        topic: &str,
        facts: &[KnownFact],
        reputation: i32,
        city_name: &str,
    ) -> String;
}

pub struct DeterministicPhraser;

impl DialoguePhraser for DeterministicPhraser {
    fn phrase(
        &self,
        citizen: &Citizen,
        activity: Activity,
        topic: &str,
        facts: &[KnownFact],
        reputation: i32,
        city_name: &str,
    ) -> String {
        let opener = if reputation >= 15 {
            "Ah, welcome back, friend."
        } else if citizen.personality.empathy >= 70 {
            "Well met, traveler! Always glad to share a word."
        } else if citizen.personality.honesty <= 30 {
            "Keep your voice down, outsider. Words travel fast here."
        } else if citizen.personality.greed >= 72 {
            "Time is coin in these streets, traveler, so make it quick."
        } else {
            "Greetings, traveler. New to the gates?"
        };

        if topic == "greeting" {
            let act = activity.as_str().to_lowercase();
            let prof = citizen.profession.as_str();
            let art = match prof.chars().next().map(|c| c.to_ascii_lowercase()) {
                Some('a' | 'e' | 'i' | 'o' | 'u') => "an",
                _ => "a",
            };
            return format!(
                "{opener} I'm {}, {art} {prof} here in {city_name}. Right now I'm busy {act}. What brings you asking around?",
                citizen.full_name()
            );
        }

        if facts.is_empty() {
            return match topic {
                "distant" => format!(
                    "I've never left {city_name} myself. Ask the merchants at the Exchange Hall or check the Grand Archive for word of distant realms."
                ),
                "rumors" => "Quiet week in my ward, traveler. Try the tavern after dusk if you want fresh gossip.".into(),
                "history" => format!(
                    "I only know bits of old {city_name} lore — the archivists and retired elders remember the deeper chronicles."
                ),
                _ => "I haven't much to tell on that score, traveler.".into(),
            };
        }

        let joined: Vec<String> = facts
            .iter()
            .take(2)
            .map(|f| {
                let caveat = if f.confidence < 75 {
                    "Mind you, that's just word I heard — "
                } else {
                    ""
                };
                format!("{caveat}{}", f.text)
            })
            .collect();
        joined.join(" ")
    }
}

pub struct LiveWorld {
    pub year: u32,
    pub day_of_year: u32,    // 1..=120 (4 seasons x 30 days)
    pub minute_of_day: f32,  // 0.0..1440.0
    pub time_scale: f32,     // 1.0 = ~36 real min per day (40 in-game min per real min)
    pub always_run: bool,
    pub agents: Vec<NpcAgent>,
    pub market: Vec<MarketGood>,
    pub players: HashMap<u64, PlayerAgent>,
    pub recent_feed: Vec<String>,
    pub rng: Rng,
    pub phraser: Box<dyn DialoguePhraser>,
    pub caravan_day_last: u32,
}

impl LiveWorld {
    pub fn new(city: &City, society: &Society) -> Self {
        let mut rng = Rng::from_seed(city.seed ^ 0x5000_0000);
        let mut agents = Vec::with_capacity(society.living_ids.len());

        for &cid in &society.living_ids {
            let c = &society.citizens[cid];
            let home = &city.buildings[c.home_id];
            // Spawn around morning/midday locations (start at 09:00 so the streets are immediately alive!)
            let (sx, sz, act, tb) = if let Some(wid) = c.workplace_id {
                let wb = &city.buildings[wid];
                let jitter_x = rng.range_f32(-3.5, 3.5);
                let jitter_z = rng.range_f32(-3.5, 3.5);
                if rng.chance(0.55) {
                    (wb.door_x + jitter_x, wb.door_z + jitter_z, Activity::Working, Some(wid))
                } else {
                    // Midway between home and work for instant bustling streets
                    let t = rng.range_f32(0.25, 0.8);
                    (
                        home.door_x + (wb.door_x - home.door_x) * t,
                        home.door_z + (wb.door_z - home.door_z) * t,
                        Activity::Commuting,
                        Some(wid),
                    )
                }
            } else {
                (
                    home.door_x + rng.range_f32(-4.0, 4.0),
                    home.door_z + rng.range_f32(-4.0, 4.0),
                    Activity::Strolling,
                    Some(c.home_id),
                )
            };
            let sy = city.terrain_height(sx, sz);
            agents.push(NpcAgent {
                citizen_id: cid,
                x: sx,
                y: sy,
                z: sz,
                yaw: rng.range_f32(0.0, std::f32::consts::TAU),
                target_x: sx,
                target_z: sz,
                target_building: tb,
                activity: act,
                hunger: rng.range_f32(10.0, 40.0),
                energy: rng.range_f32(65.0, 95.0),
                mood: rng.range_f32(60.0, 90.0),
                schedule_offset_min: rng.range_f32(-35.0, 35.0),
                last_rumor_day: 0,
            });
        }

        let market = vec![
            MarketGood { id: "bread".into(), name: "Warm Hearth Bread".into(), stock: 95, price: 3, nutrition: 35.0 },
            MarketGood { id: "stew".into(), name: "Tavern Meat Stew".into(), stock: 45, price: 6, nutrition: 65.0 },
            MarketGood { id: "ale".into(), name: "Spiced Amber Ale".into(), stock: 70, price: 4, nutrition: 15.0 },
            MarketGood { id: "tonic".into(), name: "Apothecary Mint Tonic".into(), stock: 28, price: 9, nutrition: 10.0 },
            MarketGood { id: "tools".into(), name: "Forged Iron Knife".into(), stock: 18, price: 15, nutrition: 0.0 },
            MarketGood { id: "scroll".into(), name: "Regional Trade Map".into(), stock: 14, price: 12, nutrition: 0.0 },
        ];

        Self {
            year: society.current_year,
            day_of_year: 14, // Mid-Spring
            minute_of_day: 9.0 * 60.0, // 09:00 AM
            time_scale: 1.0,
            always_run: false,
            agents,
            market,
            players: HashMap::new(),
            recent_feed: vec![format!(
                "Welcome to {}, Year {} (Spring). Citizens are heading to workshops and market stalls.",
                city.name, society.current_year
            )],
            rng,
            phraser: Box::new(DeterministicPhraser),
            caravan_day_last: 0,
        }
    }

    pub fn season_name(&self) -> &'static str {
        match (self.day_of_year.saturating_sub(1)) / 30 {
            0 => "Spring",
            1 => "Summer",
            2 => "Autumn",
            _ => "Winter",
        }
    }

    pub fn formatted_clock(&self) -> String {
        let total = (self.minute_of_day as u32) % 1440;
        let h = total / 60;
        let m = total % 60;
        format!("Y{} • {} Day {} • {:02}:{:02}", self.year, self.season_name(), ((self.day_of_year - 1) % 30) + 1, h, m)
    }

    pub fn add_player(&mut self, id: u64, name: String, city: &City) -> PlayerAgent {
        let colors = [
            [236, 184, 78], [88, 178, 232], [116, 212, 134],
            [224, 114, 108], [188, 136, 234], [234, 148, 86],
        ];
        let y = city.terrain_height(city.spawn_x, city.spawn_z);
        let p = PlayerAgent {
            id,
            name: if name.trim().is_empty() { format!("Traveler-{id}") } else { name },
            x: city.spawn_x + ((id % 5) as f32 - 2.0) * 1.4,
            y,
            z: city.spawn_z,
            yaw: 0.0,
            coin: 35,
            hunger: 18.0,
            stamina: 100.0,
            inventory: vec![("bread".into(), 2)],
            reputation: HashMap::new(),
            discovered_facts: Vec::new(),
            color: colors[(id as usize) % colors.len()],
        };
        self.players.insert(id, p.clone());
        self.push_feed(format!("{} arrived through the North Gate as a traveler.", p.name));
        p
    }

    pub fn remove_player(&mut self, id: u64) {
        if let Some(p) = self.players.remove(&id) {
            self.push_feed(format!("{} departed down the regional road.", p.name));
        }
    }

    pub fn push_feed(&mut self, msg: String) {
        self.recent_feed.push(msg);
        if self.recent_feed.len() > 24 {
            self.recent_feed.remove(0);
        }
    }

    /// Advance live simulation by `dt_real_sec` real seconds.
    pub fn tick(&mut self, dt_real_sec: f32, city: &City, region: &RegionHistory, society: &mut Society) {
        if !self.always_run && self.players.is_empty() {
            return;
        }
        if self.time_scale <= 0.001 {
            return;
        }

        // Default 1.0 scale => 40 in-game minutes per real minute => 1 day = 36 real minutes
        let dt_game_min = dt_real_sec * (40.0 / 60.0) * self.time_scale;
        self.minute_of_day += dt_game_min;
        if self.minute_of_day >= 1440.0 {
            self.minute_of_day -= 1440.0;
            self.day_of_year += 1;
            if self.day_of_year > 120 {
                self.day_of_year = 1;
                self.year += 1;
                society.current_year = self.year;
                self.push_feed(format!("Bells ring across {} — Year {} begins!", city.name, self.year));
            }
            self.on_new_day(city, region, society);
        }

        // Update player subtle hunger over time
        for p in self.players.values_mut() {
            p.hunger = (p.hunger + dt_game_min * 0.035).min(100.0);
        }

        // Cache key civic buildings for fast target selection
        let taverns: Vec<usize> = city.buildings.iter().filter(|b| b.kind == BuildingKind::Tavern).map(|b| b.id).collect();
        let markets: Vec<usize> = city.buildings.iter().filter(|b| matches!(b.kind, BuildingKind::MarketHall | BuildingKind::Bakery)).map(|b| b.id).collect();

        // Update every living NPC individually!
        let cur_min = self.minute_of_day;
        let cur_day = self.day_of_year;
        let move_speed = (2.6 * (1.0 + (self.time_scale - 1.0).max(0.0) * 0.35)).min(9.0);

        for idx in 0..self.agents.len() {
            let cid = self.agents[idx].citizen_id;
            let prof = society.citizens[cid].profession;
            let home_id = society.citizens[cid].home_id;
            let work_id = society.citizens[cid].workplace_id;

            let eff_min = (cur_min + self.agents[idx].schedule_offset_min).rem_euclid(1440.0);
            let hour = eff_min / 60.0;

            self.agents[idx].hunger = (self.agents[idx].hunger + dt_game_min * 0.045).min(100.0);

            // Utility-driven daily schedule
            let (desired_act, desired_bldg) = if prof == Profession::Guard {
                if hour < 6.0 || hour >= 22.0 {
                    (Activity::Sleeping, Some(home_id))
                } else {
                    (Activity::Patrolling, work_id.or(Some(home_id)))
                }
            } else if hour < 6.5 || hour >= 22.0 {
                (Activity::Sleeping, Some(home_id))
            } else if hour < 7.5 {
                (Activity::AtHome, Some(home_id))
            } else if hour < 16.5 && work_id.is_some() {
                if self.agents[idx].hunger > 72.0 && !markets.is_empty() {
                    (Activity::MarketShopping, Some(markets[cid % markets.len()]))
                } else {
                    (Activity::Working, work_id)
                }
            } else if hour < 18.5 && !markets.is_empty() && (self.agents[idx].hunger > 45.0 || cid % 3 == 0) {
                (Activity::MarketShopping, Some(markets[cid % markets.len()]))
            } else if hour < 21.0 && !taverns.is_empty() && prof != Profession::Child && cid % 2 == 0 {
                (Activity::TavernSocializing, Some(taverns[cid % taverns.len()]))
            } else if hour < 20.5 {
                (Activity::Strolling, Some(home_id))
            } else {
                (Activity::AtHome, Some(home_id))
            };

            // Pick target coordinates when activity or building changes
            if self.agents[idx].activity != desired_act || self.agents[idx].target_building != desired_bldg {
                self.agents[idx].activity = desired_act;
                self.agents[idx].target_building = desired_bldg;
                if desired_act == Activity::Patrolling {
                    // Patrol cardinal gate points
                    let gates = [(0.0, -78.0), (78.0, 0.0), (0.0, 78.0), (-78.0, 0.0), (0.0, 0.0)];
                    let g = gates[(cid + (hour as usize)) % gates.len()];
                    self.agents[idx].target_x = g.0 + self.rng.range_f32(-6.0, 6.0);
                    self.agents[idx].target_z = g.1 + self.rng.range_f32(-6.0, 6.0);
                } else if desired_act == Activity::Strolling {
                    let ang = self.rng.range_f32(0.0, std::f32::consts::TAU);
                    let rad = self.rng.range_f32(8.0, 48.0);
                    self.agents[idx].target_x = ang.cos() * rad;
                    self.agents[idx].target_z = ang.sin() * rad;
                } else if let Some(bid) = desired_bldg {
                    let b = &city.buildings[bid];
                    if matches!(desired_act, Activity::Sleeping | Activity::Working | Activity::TavernSocializing) {
                        // Step right inside the building interior!
                        self.agents[idx].target_x = b.x + self.rng.range_f32(-b.width * 0.25, b.width * 0.25);
                        self.agents[idx].target_z = b.z + self.rng.range_f32(-b.depth * 0.25, b.depth * 0.25);
                    } else {
                        self.agents[idx].target_x = b.door_x + self.rng.range_f32(-2.2, 2.2);
                        self.agents[idx].target_z = b.door_z + self.rng.range_f32(-2.2, 2.2);
                    }
                }
            }

            // Smooth kinematic steering toward target
            let dx = self.agents[idx].target_x - self.agents[idx].x;
            let dz = self.agents[idx].target_z - self.agents[idx].z;
            let dist = (dx * dx + dz * dz).sqrt();
            if dist > 0.65 {
                let step = (move_speed * dt_real_sec).min(dist);
                self.agents[idx].x += (dx / dist) * step;
                self.agents[idx].z += (dz / dist) * step;
                self.agents[idx].yaw = dx.atan2(dz);
                self.agents[idx].y = city.terrain_height(self.agents[idx].x, self.agents[idx].z);
            } else {
                // At destination: perform activity effect!
                match self.agents[idx].activity {
                    Activity::Sleeping => {
                        self.agents[idx].energy = (self.agents[idx].energy + dt_game_min * 0.25).min(100.0);
                    }
                    Activity::AtHome => {
                        self.agents[idx].hunger = (self.agents[idx].hunger - dt_game_min * 0.8).max(0.0);
                    }
                    Activity::MarketShopping => {
                        if self.agents[idx].hunger > 35.0 && society.citizens[cid].coin >= 3 {
                            if let Some(bread) = self.market.iter_mut().find(|g| g.id == "bread" && g.stock > 0) {
                                bread.stock -= 1;
                                society.citizens[cid].coin -= bread.price;
                                self.agents[idx].hunger = (self.agents[idx].hunger - bread.nutrition).max(0.0);
                            }
                        }
                    }
                    Activity::TavernSocializing => {
                        self.agents[idx].mood = (self.agents[idx].mood + dt_game_min * 0.2).min(100.0);
                        // Spread a rumor to a friend once per day at the tavern!
                        if self.agents[idx].last_rumor_day != cur_day {
                            self.agents[idx].last_rumor_day = cur_day;
                            if let Some(&friend_id) = society.citizens[cid].friends.first() {
                                if let Some(fact) = society.citizens[cid]
                                    .facts
                                    .iter()
                                    .find(|f| f.category == "rumor" || f.category == "distant")
                                    .cloned()
                                {
                                    let already = society.citizens[friend_id]
                                        .facts
                                        .iter()
                                        .any(|f| f.subject == fact.subject && f.category == fact.category);
                                    if !already && society.citizens[friend_id].facts.len() < 12 {
                                        let fid = society.next_fact_id;
                                        society.next_fact_id += 1;
                                        let teller = society.citizens[cid].given_name.clone();
                                        society.citizens[friend_id].facts.push(KnownFact {
                                            id: fid,
                                            category: fact.category,
                                            subject: fact.subject,
                                            text: format!("{teller} told me at the tavern: {}", fact.text),
                                            source: "rumor".into(),
                                            confidence: fact.confidence.saturating_sub(10).max(35),
                                        });
                                    }
                                }
                            }
                        }
                    }
                    Activity::Patrolling => {
                        // Pick next patrol point smoothly
                        let gates = [(0.0, -78.0), (78.0, 0.0), (0.0, 78.0), (-78.0, 0.0), (0.0, 0.0)];
                        let g = *self.rng.choose(&gates).unwrap();
                        self.agents[idx].target_x = g.0 + self.rng.range_f32(-6.0, 6.0);
                        self.agents[idx].target_z = g.1 + self.rng.range_f32(-6.0, 6.0);
                    }
                    _ => {}
                }
            }
        }
    }

    fn on_new_day(&mut self, city: &City, region: &RegionHistory, society: &mut Society) {
        // Pay daily wages & restock market goods from working professions (closed-loop economy!)
        let mut bakers = 0;
        let mut farmers = 0;
        let mut smiths = 0;
        let mut apoths = 0;
        for &cid in &society.living_ids {
            let p = society.citizens[cid].profession;
            society.citizens[cid].coin += p.daily_wage();
            match p {
                Profession::Baker => bakers += 1,
                Profession::Farmer => farmers += 1,
                Profession::Blacksmith => smiths += 1,
                Profession::Apothecary => apoths += 1,
                _ => {}
            }
        }
        for g in &mut self.market {
            match g.id.as_str() {
                "bread" => g.stock = (g.stock + (bakers * 8 + farmers * 3).max(20)).min(220),
                "stew" => g.stock = (g.stock + 15).min(90),
                "ale" => g.stock = (g.stock + 20).min(120),
                "tonic" => g.stock = (g.stock + apoths.max(2) * 3).min(60),
                "tools" => g.stock = (g.stock + smiths.max(2) * 2).min(40),
                "scroll" => g.stock = (g.stock + 2).min(30),
                _ => {}
            }
        }

        // Every 3 days, a regional caravan arrives from another city in Stage 2!
        if self.day_of_year >= self.caravan_day_last + 3 || self.day_of_year == 1 {
            self.caravan_day_last = self.day_of_year;
            let neighbors: Vec<&crate::sim::stage2_region::RegionalSettlement> = region
                .settlements
                .iter()
                .filter(|s| s.id != city.settlement_id && s.ruined_year.is_none())
                .collect();
            if let Some(nb) = self.rng.choose(&neighbors) {
                self.push_feed(format!(
                    "A merchant caravan from {} entered the North Gate carrying {}.",
                    nb.name, nb.primary_export
                ));
            }
        }
    }

    pub fn talk_to_npc(
        &mut self,
        player_id: u64,
        citizen_id: usize,
        topic: &str,
        city: &City,
        society: &Society,
    ) -> Option<DialoguePayload> {
        let citizen = society.citizens.get(citizen_id)?;
        let agent = self.agents.iter().find(|a| a.citizen_id == citizen_id)?;

        // Bump slight familiarity on conversation
        let rep = if let Some(p) = self.players.get_mut(&player_id) {
            let entry = p.reputation.entry(citizen_id).or_insert(0);
            *entry = (*entry + 2).min(100);
            *entry
        } else {
            0
        };

        let matching: Vec<KnownFact> = if topic == "greeting" {
            citizen.facts.iter().filter(|f| f.category == "self").cloned().collect()
        } else {
            citizen
                .facts
                .iter()
                .filter(|f| f.category == topic)
                .cloned()
                .collect()
        };

        // Record newly learned facts in the player's investigative journal
        if let Some(p) = self.players.get_mut(&player_id) {
            for f in &matching {
                if !p.discovered_facts.contains(&f.id) {
                    p.discovered_facts.push(f.id);
                }
            }
        }

        let text = self
            .phraser
            .phrase(citizen, agent.activity, topic, &matching, rep, &city.name);

        let can_trade = matches!(
            citizen.profession,
            Profession::Merchant | Profession::Baker | Profession::Tavernkeeper | Profession::Apothecary | Profession::Blacksmith | Profession::Archivist
        );
        let shop_goods: Vec<(String, String, i32)> = if can_trade {
            self.market
                .iter()
                .filter(|g| g.stock > 0)
                .map(|g| (g.id.clone(), g.name.clone(), g.price))
                .collect()
        } else {
            Vec::new()
        };

        Some(DialoguePayload {
            citizen_id,
            speaker_name: citizen.full_name(),
            profession: citizen.profession.as_str().to_string(),
            traits: citizen.personality.trait_tags().into_iter().map(String::from).collect(),
            activity: agent.activity.as_str().to_string(),
            topic: topic.to_string(),
            text,
            facts_learned: matching,
            can_trade,
            shop_goods,
        })
    }

    pub fn buy_good(&mut self, player_id: u64, good_id: &str) -> Result<String, String> {
        let Some(p) = self.players.get_mut(&player_id) else {
            return Err("Unknown player".into());
        };
        let Some(good) = self.market.iter_mut().find(|g| g.id == good_id) else {
            return Err("Item not sold here".into());
        };
        if good.stock <= 0 {
            return Err(format!("{} is currently out of stock.", good.name));
        }
        if p.coin < good.price {
            return Err(format!("Need {} silver (you have {}).", good.price, p.coin));
        }
        p.coin -= good.price;
        good.stock -= 1;
        if let Some(slot) = p.inventory.iter_mut().find(|(k, _)| k == good_id) {
            slot.1 += 1;
        } else {
            p.inventory.push((good_id.to_string(), 1));
        }
        Ok(format!("Bought {} for {} silver.", good.name, good.price))
    }

    pub fn eat_good(&mut self, player_id: u64, good_id: &str) -> Result<String, String> {
        let nutrition = self
            .market
            .iter()
            .find(|g| g.id == good_id)
            .map(|g| (g.name.clone(), g.nutrition))
            .ok_or_else(|| "Unknown item".to_string())?;
        if nutrition.1 <= 0.0 {
            return Err(format!("{} is not edible.", nutrition.0));
        }
        let p = self.players.get_mut(&player_id).ok_or_else(|| "Unknown player".to_string())?;
        let slot = p
            .inventory
            .iter_mut()
            .find(|(k, qty)| k == good_id && *qty > 0)
            .ok_or_else(|| format!("You have no {} left.", nutrition.0))?;
        slot.1 -= 1;
        p.inventory.retain(|(_, qty)| *qty > 0);
        p.hunger = (p.hunger - nutrition.1).max(0.0);
        p.stamina = (p.stamina + 25.0).min(100.0);
        Ok(format!("Ate {} (hunger now {:.0}%).", nutrition.0, p.hunger))
    }

    pub fn snapshot_json(&self, society: &Society) -> Json {
        let mut root = Json::obj();
        root.push_kv("type", Json::str("live_tick"));
        root.push_kv("clock", Json::str(self.formatted_clock()));
        root.push_kv("minute_of_day", f32_round(self.minute_of_day, 10.0));
        root.push_kv("time_scale", f32_round(self.time_scale, 10.0));

        // Compact flat NPC array: [id, x, y, z, yaw, r, g, b, activity_code]
        let mut npcs = Vec::with_capacity(self.agents.len());
        for a in &self.agents {
            let c = &society.citizens[a.citizen_id];
            npcs.push(Json::arr(vec![
                Json::Int(a.citizen_id as i64),
                f32_round(a.x, 10.0),
                f32_round(a.y, 10.0),
                f32_round(a.z, 10.0),
                f32_round(a.yaw, 100.0),
                Json::Int(c.cloak_color[0] as i64),
                Json::Int(c.cloak_color[1] as i64),
                Json::Int(c.cloak_color[2] as i64),
                Json::str(c.full_name()),
                Json::str(c.profession.as_str()),
                Json::str(a.activity.as_str()),
            ]));
        }
        root.push_kv("npcs", Json::arr(npcs));

        let players_j: Vec<Json> = self.players.values().map(|p| {
            let mut o = Json::obj();
            o.push_kv("id", Json::Int(p.id as i64));
            o.push_kv("name", Json::str(&p.name));
            o.push_kv("x", f32_round(p.x, 100.0));
            o.push_kv("y", f32_round(p.y, 100.0));
            o.push_kv("z", f32_round(p.z, 100.0));
            o.push_kv("yaw", f32_round(p.yaw, 100.0));
            o.push_kv("coin", Json::Int(p.coin as i64));
            o.push_kv("hunger", f32_round(p.hunger, 10.0));
            o.push_kv("stamina", f32_round(p.stamina, 10.0));
            o.push_kv("color", Json::arr(vec![
                Json::Int(p.color[0] as i64),
                Json::Int(p.color[1] as i64),
                Json::Int(p.color[2] as i64),
            ]));
            o.push_kv("inventory", Json::arr(p.inventory.iter().map(|(k, q)| {
                let mut io = Json::obj();
                io.push_kv("id", Json::str(k));
                io.push_kv("qty", Json::Int(*q as i64));
                io
            }).collect()));
            o.push_kv("facts_count", Json::Int(p.discovered_facts.len() as i64));
            o
        }).collect();
        root.push_kv("players", Json::arr(players_j));

        let market_j: Vec<Json> = self.market.iter().map(|g| {
            let mut o = Json::obj();
            o.push_kv("id", Json::str(&g.id));
            o.push_kv("name", Json::str(&g.name));
            o.push_kv("stock", Json::Int(g.stock as i64));
            o.push_kv("price", Json::Int(g.price as i64));
            o.push_kv("edible", Json::Bool(g.nutrition > 0.0));
            o
        }).collect();
        root.push_kv("market", Json::arr(market_j));
        root.push_kv("feed", Json::arr(self.recent_feed.iter().map(|s| Json::str(s)).collect()));
        root
    }
}

impl DialoguePayload {
    pub fn to_json(&self) -> Json {
        let mut o = Json::obj();
        o.push_kv("citizen_id", Json::Int(self.citizen_id as i64));
        o.push_kv("speaker_name", Json::str(&self.speaker_name));
        o.push_kv("profession", Json::str(&self.profession));
        o.push_kv("traits", Json::arr(self.traits.iter().map(|t| Json::str(t)).collect()));
        o.push_kv("activity", Json::str(&self.activity));
        o.push_kv("topic", Json::str(&self.topic));
        o.push_kv("text", Json::str(&self.text));
        o.push_kv("can_trade", Json::Bool(self.can_trade));
        o.push_kv("shop_goods", Json::arr(self.shop_goods.iter().map(|(id, name, price)| {
            let mut g = Json::obj();
            g.push_kv("id", Json::str(id));
            g.push_kv("name", Json::str(name));
            g.push_kv("price", Json::Int(*price as i64));
            g
        }).collect()));
        o.push_kv("facts_learned", Json::arr(self.facts_learned.iter().map(|f| {
            let mut fo = Json::obj();
            fo.push_kv("id", Json::Int(f.id as i64));
            fo.push_kv("category", Json::str(&f.category));
            fo.push_kv("subject", Json::str(&f.subject));
            fo.push_kv("text", Json::str(&f.text));
            fo.push_kv("source", Json::str(&f.source));
            fo.push_kv("confidence", Json::Int(f.confidence as i64));
            fo
        }).collect()));
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::stage1_planet::Planet;

    #[test]
    fn live_simulation_ticks_economy_and_dialogue() {
        let planet = Planet::generate(1010, 4);
        let region = RegionHistory::generate(&planet, 0);
        let city = City::generate(&region, region.flagship_settlement_id);
        let mut society = Society::generate(&planet, &region, &city);
        let mut live = LiveWorld::new(&city, &society);

        live.add_player(1, "Tester".into(), &city);
        let start_min = live.minute_of_day;
        for _ in 0..20 {
            live.tick(0.5, &city, &region, &mut society);
        }
        assert!(live.minute_of_day > start_min);

        let cid = society.living_ids[0];
        let dlg = live.talk_to_npc(1, cid, "family", &city, &society).unwrap();
        assert!(!dlg.text.is_empty());

        let buy_res = live.buy_good(1, "bread");
        assert!(buy_res.is_ok());
        let eat_res = live.eat_good(1, "bread");
        assert!(eat_res.is_ok());
    }
}
