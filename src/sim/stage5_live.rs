use std::collections::{HashMap, VecDeque};

use crate::sim::stage2_region::RegionHistory;
use crate::sim::stage3_city::{BuildingKind, City};
use crate::sim::stage4_society::{Citizen, KnownFact, Profession, Society};
use crate::util::json::{Json, f32_round};
use crate::util::rng::Rng;

#[derive(Clone, Debug)]
pub struct NavBlockEvent {
    pub clock: String,
    pub citizen_id: usize,
    pub citizen_name: String,
    pub x: f32,
    pub z: f32,
    pub obstacle: String,
    pub action: String,
}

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
    pub target_yaw: Option<f32>,
    pub target_building: Option<usize>,
    pub inside_building: Option<usize>, // Some(bid) when physically inside a building
    pub activity: Activity,
    pub task_label: String,             // Rich workstation action e.g. "Hammering hot iron at the anvil"
    pub station_idx: Option<usize>,     // Exclusive reserved workstation index inside target_building
    pub station_timer: f32,             // Real seconds left before cycling to next workstation
    pub path: VecDeque<(f32, f32)>,     // A* + doorway waypoints
    pub stuck_timer: f32,               // Seconds spent without progress while walking
    pub last_progress_pos: (f32, f32),  // Reference position for stuck detection
    pub blocked_hits: u32,              // Cumulative obstacle hits for this agent
    pub hunger: f32,                    // 0 (full) .. 100 (starving)
    pub energy: f32,                    // 0 (exhausted) .. 100 (rested)
    pub mood: f32,                      // 0 .. 100
    pub schedule_offset_min: f32,       // Staggers morning/evening rush naturally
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
        task_label: &str,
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
        task_label: &str,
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
            let act = task_label.to_lowercase();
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
    pub nav_log: VecDeque<NavBlockEvent>,
    pub total_blocked_events: u64,
    pub total_reroutes: u64,
}

impl LiveWorld {
    pub fn new(city: &City, society: &Society) -> Self {
        let mut rng = Rng::from_seed(city.seed ^ 0x5000_0000);
        let mut agents = Vec::with_capacity(society.living_ids.len());

        // Track exclusive workstation reservations: (building_id, station_idx) -> true
        let mut reserved: Vec<(usize, usize)> = Vec::new();

        for &cid in &society.living_ids {
            let c = &society.citizens[cid];
            let _home = &city.buildings[c.home_id];
            // Spawn around morning/midday: at most 1 worker per workstation inside each shop; others commute or run outdoor errands!
            let (sx, sz, syaw, act, tb, inside_b, task_label, st_idx) = if let Some(wid) = c.workplace_id {
                let wb = &city.buildings[wid];
                let free_station = (0..wb.workstations.len())
                    .find(|&si| !reserved.contains(&(wid, si)));

                if let Some(sidx) = free_station.filter(|_| rng.chance(0.72)) {
                    reserved.push((wid, sidx));
                    let st = &wb.workstations[sidx];
                    let (wx, wz) = wb.local_to_world(st.lx, st.lz);
                    (
                        wx,
                        wz,
                        wb.facing + st.face_yaw,
                        Activity::Working,
                        Some(wid),
                        Some(wid),
                        st.label.clone(),
                        Some(sidx),
                    )
                } else {
                    // Spawn on a guaranteed walkable outdoor street/plaza cell!
                    let (rx, rz) = pick_walkable_outdoor_spot(city, &mut rng, 14.0, 95.0);
                    (
                        rx,
                        rz,
                        rng.range_f32(0.0, std::f32::consts::TAU),
                        Activity::Strolling,
                        Some(wid),
                        None,
                        format!("Running errands for {}", wb.name),
                        None,
                    )
                }
            } else {
                let (rx, rz) = pick_walkable_outdoor_spot(city, &mut rng, 10.0, 72.0);
                (
                    rx,
                    rz,
                    rng.range_f32(0.0, std::f32::consts::TAU),
                    Activity::Strolling,
                    Some(c.home_id),
                    None,
                    Activity::Strolling.as_str().to_string(),
                    None,
                )
            };
            let sy = if let Some(bid) = inside_b {
                city.buildings[bid].ground_y + 0.14
            } else {
                city.terrain_height(sx, sz)
            };
            agents.push(NpcAgent {
                citizen_id: cid,
                x: sx,
                y: sy,
                z: sz,
                yaw: syaw,
                target_x: sx,
                target_z: sz,
                target_yaw: Some(syaw),
                target_building: tb,
                inside_building: inside_b,
                activity: act,
                task_label,
                station_idx: st_idx,
                station_timer: rng.range_f32(5.0, 14.0),
                path: VecDeque::new(),
                stuck_timer: 0.0,
                last_progress_pos: (sx, sz),
                blocked_hits: 0,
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
            nav_log: VecDeque::with_capacity(120),
            total_blocked_events: 0,
            total_reroutes: 0,
        }
    }

    fn record_nav_block(
        &mut self,
        citizen_id: usize,
        citizen_name: String,
        x: f32,
        z: f32,
        obstacle: String,
        action: &str,
    ) {
        self.total_blocked_events += 1;
        if action.starts_with("rerouted") || action.starts_with("reassigned") {
            self.total_reroutes += 1;
        }
        let clock = self.formatted_clock();
        if self.total_blocked_events <= 25 || self.total_blocked_events % 20 == 0 {
            println!(
                "[nav] {clock} | #{citizen_id} {citizen_name} blocked by {obstacle} at ({x:.1}, {z:.1}) -> {action}"
            );
        }
        if self.nav_log.len() >= 120 {
            self.nav_log.pop_front();
        }
        self.nav_log.push_back(NavBlockEvent {
            clock,
            citizen_id,
            citizen_name,
            x,
            z,
            obstacle,
            action: action.to_string(),
        });
    }

    /// Build a wall-free, doorway-aware A* route from the agent's current position to `(goal_x, goal_z)`.
    fn assign_route(
        &mut self,
        idx: usize,
        goal_x: f32,
        goal_z: f32,
        dest_building: Option<usize>,
        city: &City,
        citizen_name: &str,
    ) {
        let mut route = VecDeque::new();
        let cur_x = self.agents[idx].x;
        let cur_z = self.agents[idx].z;
        let cur_in = self.agents[idx].inside_building;

        // Case 1: Moving between stations INSIDE the same building (route via interior center aisle)
        if let (Some(in_bid), Some(dst_bid)) = (cur_in, dest_building) {
            if in_bid == dst_bid {
                let b = &city.buildings[in_bid];
                let aisle = b.local_to_world(0.0, 0.25);
                route.push_back(aisle);
                route.push_back((goal_x, goal_z));
                self.agents[idx].target_x = goal_x;
                self.agents[idx].target_z = goal_z;
                self.agents[idx].path = route;
                self.agents[idx].stuck_timer = 0.0;
                return;
            }
        }

        // Case 2: Exiting a current building cleanly through its front door
        let mut outdoor_start = (cur_x, cur_z);
        if let Some(in_bid) = cur_in {
            let b = &city.buildings[in_bid];
            let thresh = b.local_to_world(0.0, b.depth * 0.5 - 0.6);
            route.push_back(thresh);
            route.push_back((b.door_x, b.door_z));
            outdoor_start = (b.door_x, b.door_z);
        }

        // Case 3: Outdoor A* path to destination building's doorstep OR outdoor goal
        let outdoor_goal = if let Some(dst_bid) = dest_building {
            let b = &city.buildings[dst_bid];
            (b.door_x, b.door_z)
        } else {
            (goal_x, goal_z)
        };

        if let Some(pts) = city.nav.find_path(outdoor_start.0, outdoor_start.1, outdoor_goal.0, outdoor_goal.1) {
            for pt in pts {
                route.push_back(pt);
            }
        } else {
            // Unreachable goal: log and fall back to nearest plaza waypoint
            let cid = self.agents[idx].citizen_id;
            self.record_nav_block(
                cid,
                citizen_name.to_string(),
                cur_x,
                cur_z,
                "unreachable_target".into(),
                "reassigned_plaza",
            );
            let (fx, fz) = pick_walkable_outdoor_spot(city, &mut self.rng, 10.0, 32.0);
            if let Some(pts) = city.nav.find_path(outdoor_start.0, outdoor_start.1, fx, fz) {
                for pt in pts {
                    route.push_back(pt);
                }
            } else {
                route.push_back((fx, fz));
            }
            self.agents[idx].target_x = fx;
            self.agents[idx].target_z = fz;
            self.agents[idx].station_idx = None;
            self.agents[idx].path = route;
            self.agents[idx].stuck_timer = 0.0;
            return;
        }

        // Case 4: Entering destination building cleanly through its doorway to its reserved workstation
        if let Some(dst_bid) = dest_building {
            let b = &city.buildings[dst_bid];
            let thresh = b.local_to_world(0.0, b.depth * 0.5 - 0.8);
            route.push_back((b.door_x, b.door_z));
            route.push_back(thresh);
            route.push_back((goal_x, goal_z));
        }

        self.agents[idx].target_x = goal_x;
        self.agents[idx].target_z = goal_z;
        self.agents[idx].path = route;
        self.agents[idx].stuck_timer = 0.0;
    }

    pub fn nav_log_json(&self) -> Json {
        let mut o = Json::obj();
        o.push_kv("total_blocked_events", Json::Int(self.total_blocked_events as i64));
        o.push_kv("total_reroutes", Json::Int(self.total_reroutes as i64));
        let active_paths = self.agents.iter().filter(|a| !a.path.is_empty()).count();
        o.push_kv("active_paths", Json::Int(active_paths as i64));
        o.push_kv(
            "recent_events",
            Json::arr(
                self.nav_log
                    .iter()
                    .rev()
                    .take(50)
                    .map(|e| {
                        let mut eo = Json::obj();
                        eo.push_kv("clock", Json::str(&e.clock));
                        eo.push_kv("citizen_id", Json::Int(e.citizen_id as i64));
                        eo.push_kv("citizen_name", Json::str(&e.citizen_name));
                        eo.push_kv("x", f32_round(e.x, 10.0));
                        eo.push_kv("z", f32_round(e.z, 10.0));
                        eo.push_kv("obstacle", Json::str(&e.obstacle));
                        eo.push_kv("action", Json::str(&e.action));
                        eo
                    })
                    .collect(),
            ),
        );
        o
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

            // Pick target coordinates when activity or building changes (respecting exclusive workstation reservations & A* routes!)
            let citizen_name = society.citizens[cid].full_name();
            if self.agents[idx].activity != desired_act || self.agents[idx].target_building != desired_bldg {
                self.agents[idx].activity = desired_act;
                self.agents[idx].target_building = desired_bldg;
                self.agents[idx].station_idx = None;
                self.agents[idx].target_yaw = None;
                self.agents[idx].task_label = desired_act.as_str().to_string();

                if desired_act == Activity::Patrolling {
                    let gates = [(0.0, -76.0), (76.0, 0.0), (0.0, 76.0), (-76.0, 0.0), (0.0, 12.0)];
                    let g = gates[(cid + (hour as usize)) % gates.len()];
                    self.assign_route(idx, g.0, g.1, None, city, &citizen_name);
                } else if desired_act == Activity::Strolling {
                    let (gx, gz) = pick_walkable_outdoor_spot(city, &mut self.rng, 12.0, 66.0);
                    self.assign_route(idx, gx, gz, None, city, &citizen_name);
                } else if let Some(bid) = desired_bldg {
                    let b = &city.buildings[bid];
                    if !b.workstations.is_empty()
                        && matches!(
                            desired_act,
                            Activity::Working | Activity::Sleeping | Activity::AtHome | Activity::TavernSocializing | Activity::MarketShopping
                        )
                    {
                        // Find an UNOCCUPIED workstation in this building!
                        let free_s = (0..b.workstations.len()).find(|&si| {
                            !self.agents.iter().enumerate().any(|(j, other)| {
                                j != idx && other.target_building == Some(bid) && other.station_idx == Some(si)
                            })
                        });
                        if let Some(sidx) = free_s {
                            let st = &b.workstations[sidx];
                            let (wx, wz) = b.local_to_world(st.lx, st.lz);
                            self.agents[idx].station_idx = Some(sidx);
                            self.agents[idx].target_yaw = Some(b.facing + st.face_yaw);
                            self.agents[idx].task_label = if desired_act == Activity::Sleeping {
                                "Sleeping at home".into()
                            } else {
                                st.label.clone()
                            };
                            self.agents[idx].station_timer = self.rng.range_f32(7.0, 15.0);
                            self.assign_route(idx, wx, wz, Some(bid), city, &citizen_name);
                        } else {
                            // All indoor stations are busy: run a walkable outdoor errand instead of crowding the room!
                            let (gx, gz) = pick_walkable_outdoor_spot(city, &mut self.rng, 16.0, 74.0);
                            self.agents[idx].task_label = format!("Running errands for {}", b.name);
                            self.agents[idx].station_timer = self.rng.range_f32(8.0, 16.0);
                            self.assign_route(idx, gx, gz, None, city, &citizen_name);
                        }
                    } else {
                        self.assign_route(idx, b.door_x, b.door_z, None, city, &citizen_name);
                    }
                }
            }

            // Advance along A* / doorway waypoint path (zero wall-clipping!)
            let mut active_goal = None;
            while let Some(&(wx, wz)) = self.agents[idx].path.front() {
                let d = ((wx - self.agents[idx].x).powi(2) + (wz - self.agents[idx].z).powi(2)).sqrt();
                if d < 0.65 {
                    self.agents[idx].path.pop_front();
                } else {
                    active_goal = Some((wx, wz));
                    break;
                }
            }

            if let Some((gx, gz)) = active_goal {
                let dx = gx - self.agents[idx].x;
                let dz = gz - self.agents[idx].z;
                let dist = (dx * dx + dz * dz).sqrt();
                let step = (move_speed * dt_real_sec).min(dist);
                let nx = self.agents[idx].x + (dx / dist) * step;
                let nz = self.agents[idx].z + (dz / dist) * step;

                // Allow entering/exiting the agent's own reserved or current building doorway; check nav grid outdoors!
                let allow_building_step = self.agents[idx].inside_building.is_some()
                    || (self.agents[idx].station_idx.is_some() && self.agents[idx].path.len() <= 2);

                if !allow_building_step && !city.nav.is_world_walkable(nx, nz) {
                    // Blocked movement detected! Log the exact obstacle and immediately reroute via A*!
                    let obstacle = describe_obstacle_at(city, nx, nz);
                    self.agents[idx].blocked_hits += 1;
                    let cur_x = self.agents[idx].x;
                    let cur_z = self.agents[idx].z;
                    if let Some((sx, sz)) = city.nav.nearest_walkable(cur_x, cur_z) {
                        let (wx, wz) = city.nav.grid_to_world(sx, sz);
                        self.agents[idx].x = wx;
                        self.agents[idx].z = wz;
                    }
                    self.record_nav_block(cid, citizen_name.clone(), cur_x, cur_z, obstacle, "rerouted_astar");
                    let tx = self.agents[idx].target_x;
                    let tz = self.agents[idx].target_z;
                    let dest_b = if self.agents[idx].station_idx.is_some() {
                        self.agents[idx].target_building
                    } else {
                        None
                    };
                    self.assign_route(idx, tx, tz, dest_b, city, &citizen_name);
                } else {
                    self.agents[idx].x = nx;
                    self.agents[idx].z = nz;
                    self.agents[idx].yaw = dx.atan2(dz);

                    // Stuck watchdog: if < 0.25m progress over 1.6s while walking, log & reroute!
                    let (lx, lz) = self.agents[idx].last_progress_pos;
                    let moved_since = ((nx - lx).powi(2) + (nz - lz).powi(2)).sqrt();
                    if moved_since > 0.35 {
                        self.agents[idx].last_progress_pos = (nx, nz);
                        self.agents[idx].stuck_timer = 0.0;
                    } else {
                        self.agents[idx].stuck_timer += dt_real_sec;
                        if self.agents[idx].stuck_timer > 1.6 {
                            self.agents[idx].stuck_timer = 0.0;
                            self.agents[idx].blocked_hits += 1;
                            self.record_nav_block(
                                cid,
                                citizen_name.clone(),
                                nx,
                                nz,
                                "stalled_progress".into(),
                                "rerouted_astar",
                            );
                            let tx = self.agents[idx].target_x;
                            let tz = self.agents[idx].target_z;
                            let dest_b = if self.agents[idx].station_idx.is_some() {
                                self.agents[idx].target_building
                            } else {
                                None
                            };
                            self.assign_route(idx, tx, tz, dest_b, city, &citizen_name);
                        }
                    }
                }
            } else {
                // Arrived at final destination! Face the exact machine/counter and cycle to FREE stations or next patrol/errand!
                self.agents[idx].stuck_timer = 0.0;
                if let Some(ty) = self.agents[idx].target_yaw {
                    self.agents[idx].yaw = ty;
                }
                self.agents[idx].station_timer -= dt_real_sec;
                if self.agents[idx].station_timer <= 0.0 {
                    self.agents[idx].station_timer = self.rng.range_f32(8.0, 16.0);
                    if self.agents[idx].activity == Activity::Strolling {
                        let (gx, gz) = pick_walkable_outdoor_spot(city, &mut self.rng, 12.0, 68.0);
                        self.assign_route(idx, gx, gz, None, city, &citizen_name);
                    } else if let Some(bid) = self.agents[idx].target_building {
                        let b = &city.buildings[bid];
                        if !b.workstations.is_empty()
                            && matches!(
                                self.agents[idx].activity,
                                Activity::Working | Activity::TavernSocializing | Activity::AtHome
                            )
                        {
                            let cur_s = self.agents[idx].station_idx;
                            let n_st = b.workstations.len();
                            let start_offset = cur_s.map(|s| (s + 1) % n_st).unwrap_or(0);
                            let free_next = (0..n_st)
                                .map(|k| (start_offset + k) % n_st)
                                .find(|&si| {
                                    Some(si) != cur_s
                                        && !self.agents.iter().enumerate().any(|(j, other)| {
                                            j != idx && other.target_building == Some(bid) && other.station_idx == Some(si)
                                        })
                                });
                            if let Some(next_s) = free_next {
                                let st = &b.workstations[next_s];
                                let (wx, wz) = b.local_to_world(st.lx, st.lz);
                                self.agents[idx].station_idx = Some(next_s);
                                self.agents[idx].target_yaw = Some(b.facing + st.face_yaw);
                                self.agents[idx].task_label = st.label.clone();
                                self.assign_route(idx, wx, wz, Some(bid), city, &citizen_name);
                            } else if cur_s.is_none() {
                                // Still on outdoor errand while shop is full: pick a fresh street spot
                                let (gx, gz) = pick_walkable_outdoor_spot(city, &mut self.rng, 16.0, 74.0);
                                self.assign_route(idx, gx, gz, None, city, &citizen_name);
                            }
                        }
                    }
                }

                // Perform activity effect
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
                        let gates = [(0.0, -76.0), (76.0, 0.0), (0.0, 76.0), (-76.0, 0.0), (0.0, 12.0)];
                        let g = *self.rng.choose(&gates).unwrap();
                        self.assign_route(idx, g.0, g.1, None, city, &citizen_name);
                    }
                    _ => {}
                }
            }

            // Track whether NPC is physically inside their reserved building
            let mut in_b = None;
            if self.agents[idx].station_idx.is_some() {
                if let Some(tb) = self.agents[idx].target_building {
                    if city.buildings[tb].contains_world(self.agents[idx].x, self.agents[idx].z) {
                        in_b = Some(tb);
                    }
                }
            }
            self.agents[idx].inside_building = in_b;
            self.agents[idx].y = if let Some(bid) = in_b {
                city.buildings[bid].ground_y + 0.14
            } else {
                city.terrain_height(self.agents[idx].x, self.agents[idx].z)
            };
        }

        // Pairwise NPC personal-space separation via 2m spatial grid so citizens never overlap (stationary or moving!)
        let min_sep = 1.05f32;
        let min_sep2 = min_sep * min_sep;
        let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, a) in self.agents.iter().enumerate() {
            let cell = ((a.x * 0.5).floor() as i32, (a.z * 0.5).floor() as i32);
            grid.entry(cell).or_default().push(i);
        }
        let n_agents = self.agents.len();
        let mut push = vec![(0.0f32, 0.0f32); n_agents];
        for i in 0..n_agents {
            let ax = self.agents[i].x;
            let az = self.agents[i].z;
            let cx = (ax * 0.5).floor() as i32;
            let cz = (az * 0.5).floor() as i32;
            for dz_c in -1..=1 {
                for dx_c in -1..=1 {
                    if let Some(bucket) = grid.get(&(cx + dx_c, cz + dz_c)) {
                        for &j in bucket {
                            if j <= i {
                                continue;
                            }
                            let dx = self.agents[j].x - ax;
                            let dz = self.agents[j].z - az;
                            let d2 = dx * dx + dz * dz;
                            if d2 < min_sep2 {
                                let (nx, nz, dist) = if d2 > 1e-5 {
                                    let d = d2.sqrt();
                                    (dx / d, dz / d, d)
                                } else {
                                    // Deterministic tie-breaker if two agents share exact spot
                                    let ang = ((i * 37 + j * 17) as f32) * 0.618;
                                    (ang.cos(), ang.sin(), 0.01)
                                };
                                let pen = (min_sep - dist) * 0.45;
                                push[i].0 -= nx * pen;
                                push[i].1 -= nz * pen;
                                push[j].0 += nx * pen;
                                push[j].1 += nz * pen;
                            }
                        }
                    }
                }
            }
        }
        for i in 0..n_agents {
            if push[i].0 != 0.0 || push[i].1 != 0.0 {
                let cand_x = (self.agents[i].x + push[i].0).clamp(-210.0, 210.0);
                let cand_z = (self.agents[i].z + push[i].1).clamp(-210.0, 210.0);
                // Keep indoor citizens inside their floor bounds, and don't push outdoor citizens into walls!
                if let Some(bid) = self.agents[i].inside_building {
                    let b = &city.buildings[bid];
                    let dx = cand_x - b.x;
                    let dz = cand_z - b.z;
                    let c = b.facing.cos();
                    let s = b.facing.sin();
                    let lx = (dx * c - dz * s).clamp(-(b.width * 0.5 - 0.85), b.width * 0.5 - 0.85);
                    let lz = (dx * s + dz * c).clamp(-(b.depth * 0.5 - 0.85), b.depth * 0.5 - 0.85);
                    let (wx, wz) = b.local_to_world(lx, lz);
                    self.agents[i].x = wx;
                    self.agents[i].z = wz;
                } else if city.nav.is_world_walkable(cand_x, cand_z) {
                    self.agents[i].x = cand_x;
                    self.agents[i].z = cand_z;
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
            .phrase(citizen, &agent.task_label, topic, &matching, rep, &city.name);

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
            activity: agent.task_label.clone(),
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

        // Compact flat NPC array: [id, x, y, z, yaw, r, g, b, name, profession, activity_label, inside_building_id, is_working]
        let mut npcs = Vec::with_capacity(self.agents.len());
        for a in &self.agents {
            let c = &society.citizens[a.citizen_id];
            let inside_id = match a.inside_building {
                Some(bid) => bid as i64,
                None => -1,
            };
            let is_working = matches!(a.activity, Activity::Working | Activity::TavernSocializing | Activity::MarketShopping);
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
                Json::str(&a.task_label),
                Json::Int(inside_id),
                Json::Bool(is_working),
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

fn pick_walkable_outdoor_spot(city: &City, rng: &mut Rng, min_r: f32, max_r: f32) -> (f32, f32) {
    for _ in 0..24 {
        let ang = rng.range_f32(0.0, std::f32::consts::TAU);
        let rad = rng.range_f32(min_r, max_r);
        let x = ang.cos() * rad;
        let z = ang.sin() * rad;
        if city.nav.is_world_walkable(x, z) {
            return (x, z);
        }
    }
    (0.0, 12.0)
}

fn describe_obstacle_at(city: &City, x: f32, z: f32) -> String {
    for b in &city.buildings {
        let dx = x - b.x;
        let dz = z - b.z;
        let c = b.facing.cos();
        let s = b.facing.sin();
        let lx = dx * c - dz * s;
        let lz = dx * s + dz * c;
        if lx.abs() < b.width * 0.5 + 1.1 && lz.abs() < b.depth * 0.5 + 1.1 {
            return format!("building:{}", b.name);
        }
    }
    let r = (x * x + z * z).sqrt();
    if (r - 82.0).abs() < 4.5 {
        return "city_rampart_wall".to_string();
    }
    if city.has_river && (z - city.river_center_z(x)).abs() < 11.5 {
        return "river_channel".to_string();
    }
    "blocked_terrain".to_string()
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

        // Verify exclusive workstation reservations & personal space separation
        let mut seen_stations = std::collections::HashSet::new();
        for a in &live.agents {
            if let (Some(bid), Some(si)) = (a.target_building, a.station_idx) {
                assert!(
                    seen_stations.insert((bid, si)),
                    "duplicate workstation reservation at building {bid} station {si}"
                );
            }
        }
        // Verify no workplace has more active indoor workers than workstations
        for b in &city.buildings {
            if b.kind.is_workplace() {
                let indoor = live.agents.iter().filter(|a| a.inside_building == Some(b.id)).count();
                assert!(
                    indoor <= b.workstations.len().max(1),
                    "workplace {} overcrowded: {} workers for {} stations",
                    b.name,
                    indoor,
                    b.workstations.len()
                );
            }
        }

        // Tick 60 more steps (30s) and verify A* routing & nav telemetry prevent repeated wall-trapping
        for _ in 0..60 {
            live.tick(0.5, &city, &region, &mut society);
        }
        let nav_j = live.nav_log_json();
        assert!(nav_j.get("total_blocked_events").is_some());
        assert!(nav_j.get("total_reroutes").is_some());
        let max_hits = live.agents.iter().map(|a| a.blocked_hits).max().unwrap_or(0);
        assert!(max_hits <= 3, "an NPC repeatedly hit obstacles ({max_hits} times)");
    }
}
