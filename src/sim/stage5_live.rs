use std::collections::{HashMap, VecDeque};

use crate::sim::economy::{CityEconomy, HaulOrder, good_def};
use crate::sim::mysteries::{CaseStatus, MysteryEngine, build_landmark_directions};
use crate::sim::narrative::GrandNarrative;
use crate::sim::politics::{ActiveFavor, CityPolitics, EdictKind, GoalKind, abs_day};
use crate::sim::stage2_region::RegionHistory;
use crate::sim::stage3_city::{BuildingKind, City, FixtureKind};
use crate::sim::stage4_society::{Citizen, Education, KnownFact, Profession, Society};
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
    FamilyDinner,
    Working,
    Hauling,
    LunchBreak,
    Schooling,
    MarketShopping,
    WellVisit,
    TavernSocializing,
    VisitingFriend,
    Chatting,
    CouncilSession,
    Lobbying,
    Courting,
    Patrolling,
    Strolling,
}

impl Activity {
    pub fn as_str(self) -> &'static str {
        match self {
            Activity::Sleeping => "Sleeping at home",
            Activity::AtHome => "Having breakfast at home",
            Activity::FamilyDinner => "Eating family dinner",
            Activity::Working => "Working",
            Activity::Hauling => "Hauling supplies",
            Activity::LunchBreak => "Taking lunch",
            Activity::Schooling => "Studying at the scriptorium",
            Activity::MarketShopping => "Buying household provisions",
            Activity::WellVisit => "Drawing water at the well",
            Activity::TavernSocializing => "Socializing at the tavern",
            Activity::VisitingFriend => "Visiting a friend",
            Activity::Chatting => "Chatting on the street",
            Activity::CouncilSession => "Attending City Council session",
            Activity::Lobbying => "Lobbying at the Council hall",
            Activity::Courting => "Courting at the tavern",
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
    pub inside_building: Option<usize>,
    pub floor: u8,
    pub target_floor: u8,
    pub activity: Activity,
    pub task_label: String,
    pub station_idx: Option<usize>,
    pub station_timer: f32,
    pub path: VecDeque<(f32, f32)>,
    pub stuck_timer: f32,
    pub last_progress_pos: (f32, f32),
    pub blocked_hits: u32,
    // Needs, personal inventory & physical hauling state
    pub hunger: f32,                       // 0 (full) .. 100 (starving)
    pub energy: f32,                       // 0 (exhausted) .. 100 (rested)
    pub mood: f32,                         // 0 .. 100
    pub satchel: Vec<(String, i32)>,       // Personal items (e.g., packed lunch bread)
    pub carried_item: Option<String>,      // Visible 3D prop held in hand: bread, crate, grain_sack, firewood, basket, water_bucket, tools
    pub haul: Option<HaulOrder>,           // Active physical 2-leg delivery
    pub cart_vendor_fixture: Option<usize>,// Dedicated Street Food Cart vendor
    // Anti-rush-hour staggered daily schedule anchors
    pub shift_start: f32,                  // Hour of day work starts (profession-specific + staggered!)
    pub shift_end: f32,                    // Hour of day work ends
    pub lunch_hour: f32,                   // Individual lunch preference (11.2 .. 13.6)
    pub dinner_hour: f32,                  // Shared by whole household (18.0 .. 19.4)
    pub bedtime_hour: f32,                 // Staggered bedtime (21.5 .. 23.2)
    pub schedule_offset_min: f32,
    pub last_rumor_day: u32,
    pub packed_lunch_day: u32,
    pub ate_lunch_day: u32,
    pub ate_dinner_day: u32,
    pub well_visit_day: u32,
    pub chat_partner: Option<usize>,       // Citizen ID currently chatting with on the street
    pub chat_cooldown: f32,                // Seconds before starting another spontaneous street chat
}

impl NpcAgent {
    pub fn satchel_qty(&self, good: &str) -> i32 {
        self.satchel.iter().find(|(k, _)| k == good).map(|(_, q)| *q).unwrap_or(0)
    }

    pub fn add_satchel(&mut self, good: &str, qty: i32) {
        if qty <= 0 {
            return;
        }
        if let Some(slot) = self.satchel.iter_mut().find(|(k, _)| k == good) {
            slot.1 += qty;
        } else {
            self.satchel.push((good.to_string(), qty));
        }
    }

    pub fn take_satchel(&mut self, good: &str, qty: i32) -> i32 {
        if let Some(slot) = self.satchel.iter_mut().find(|(k, _)| k == good) {
            let taken = slot.1.min(qty);
            slot.1 -= taken;
            self.satchel.retain(|(_, q)| *q > 0);
            taken
        } else {
            0
        }
    }
}

#[derive(Clone, Debug)]
pub struct MarketGood {
    pub id: String,
    pub name: String,
    pub stock: i32,
    pub price: i32,
    pub nutrition: f32,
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
    pub reputation: HashMap<usize, i32>,
    pub discovered_facts: Vec<u32>,
    pub color: [u8; 3],
    pub sneaking: bool,
    pub trespassing: bool,
    pub suspicion: f32, // 0..100
    pub trespass_building: Option<usize>,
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
    pub trade_building_id: Option<usize>,
    pub trade_cart_id: Option<usize>,
    pub shop_goods: Vec<(String, String, i32, i32)>, // (id, name, price, stock_qty)
    pub hunger: f32,
    pub energy: f32,
    pub mood: f32,
    pub coin: i32,
    pub carried_item: Option<String>,
    pub satchel: Vec<(String, i32)>,
    pub rank: String,
    pub guild_name: Option<String>,
    pub house_name: Option<String>,
    pub council_title: Option<String>,
    pub goal_title: Option<String>,
    pub goal_progress: Option<u8>,
    pub favor_offer: Option<ActiveFavor>,
    pub deliverable_favors: Vec<ActiveFavor>,
    pub notebook_updates: Vec<String>,
    pub confront_cases: Vec<(u32, String, i32, bool)>, // (case_id, title, hush_bribe, confessed)
    pub lodging_tavern_id: Option<usize>,              // Some(bid) if speaker is a Tavernkeeper
    pub lodging_tavern_name: Option<String>,
    pub is_home_inn: bool,
    pub direction_targets: Vec<(usize, String)>,       // (building_id, label) for Ask Directions!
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
        mood: f32,
        shortage_hint: Option<&str>,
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
        mood: f32,
        shortage_hint: Option<&str>,
    ) -> String {
        let opener = if mood < 38.0 {
            "Hard day in the wards, traveler — my stomach's grumbling and supplies are tight."
        } else if reputation >= 15 {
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

        if topic == "rumors" {
            if let Some(sh) = shortage_hint {
                if facts.is_empty() {
                    return format!("Everyone on the lane is grumbling: {sh}");
                }
                return format!("Word around the stalls: {sh} Also — {}", facts[0].text);
            }
        }

        if facts.is_empty() {
            return match topic {
                "distant" => format!(
                    "I've never left {city_name} myself. Ask the merchants at the Exchange Hall or check the Grand Archive for word of distant realms."
                ),
                "rumors" => "Quiet week in my ward, traveler. Try the tavern after dusk or the plaza food carts at noon if you want fresh gossip.".into(),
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
    pub day_of_year: u32,    // 1..=120
    pub minute_of_day: f32,  // 0.0..1440.0
    pub time_scale: f32,
    pub always_run: bool,
    pub agents: Vec<NpcAgent>,
    pub market: Vec<MarketGood>, // Legacy compatibility mirror synced from CityEconomy
    pub economy: CityEconomy,
    pub politics: CityPolitics,
    pub mysteries: MysteryEngine,
    pub narrative: GrandNarrative,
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
        Self::new_with_region(city, None, society)
    }

    pub fn new_with_region(city: &City, region: Option<&RegionHistory>, society: &Society) -> Self {
        let mut rng = Rng::from_seed(city.seed ^ 0x5000_0000);
        let mut economy = CityEconomy::init(city, &mut rng);
        let mut agents = Vec::with_capacity(society.living_ids.len());
        let mut reserved: Vec<(usize, usize)> = Vec::new();

        // Assign 1 dedicated vendor citizen to each Street Food Cart!
        let food_carts: Vec<usize> = city
            .fixtures
            .iter()
            .filter(|f| f.kind == FixtureKind::FoodCart)
            .map(|f| f.id)
            .collect();
        let mut assigned_cart_vendors: HashMap<usize, usize> = HashMap::new(); // citizen_id -> fixture_id
        for &fid in &food_carts {
            if let Some(&vid) = society.living_ids.iter().find(|&&cid| {
                !assigned_cart_vendors.contains_key(&cid)
                    && matches!(
                        society.citizens[cid].profession,
                        Profession::Merchant | Profession::Baker | Profession::Tavernkeeper | Profession::Laborer
                    )
            }) {
                assigned_cart_vendors.insert(vid, fid);
            }
        }

        // Per-household coordinated dinner hour (staggered across 18:00..19:25 so no city-wide rush hour!)
        let mut household_dinner: HashMap<usize, f32> = HashMap::new();
        for b in &city.buildings {
            if b.kind.is_residence() {
                household_dinner.insert(b.id, rng.range_f32(18.0, 19.4));
            }
        }

        for &cid in &society.living_ids {
            let c = &society.citizens[cid];
            let cart_fid = assigned_cart_vendors.get(&cid).copied();

            // Profession-specific staggered shift windows (eliminates synchronized city-wide rush hours!)
            let (base_start, base_end) = match c.profession {
                Profession::Baker => (5.0, 13.5),
                Profession::Farmer | Profession::Laborer => (6.0, 15.0),
                Profession::Blacksmith | Profession::Carpenter | Profession::Weaver => (7.25, 16.25),
                Profession::Tavernkeeper => (10.5, 22.3),
                Profession::Guard => (6.5, 19.5),
                _ => (8.4, 17.2),
            };
            let jitter_h = rng.range_f32(-0.55, 0.55);
            let shift_start = (base_start + jitter_h).clamp(4.5, 11.5);
            let shift_end = (base_end + jitter_h).clamp(13.0, 22.8);
            let lunch_hour = rng.range_f32(11.1, 13.7);
            let dinner_hour = household_dinner.get(&c.home_id).copied().unwrap_or(18.5);
            let bedtime_hour = if c.profession == Profession::Child {
                rng.range_f32(20.6, 21.4)
            } else if c.profession == Profession::Tavernkeeper {
                rng.range_f32(22.4, 23.1)
            } else {
                rng.range_f32(21.6, 22.8)
            };

            // Pack a morning lunch into satchel if home pantry has bread!
            let mut satchel = Vec::new();
            let mut packed_day = 0u32;
            if c.workplace_id.is_some() && economy.building_stocks[c.home_id].qty("bread") >= 2 && rng.chance(0.55) {
                economy.building_stocks[c.home_id].take("bread", 1);
                satchel.push(("bread".to_string(), 1));
                packed_day = 14;
            }

            let (sx, sz, syaw, act, tb, inside_b, task_label, st_idx) = if let Some(fid) = cart_fid {
                let fx = &city.fixtures[fid];
                // Stand cleanly beside the street food cart tending hot stew & bread!
                let vx = fx.x - fx.rot_y.sin() * 1.15;
                let vz = fx.z - fx.rot_y.cos() * 1.15;
                (
                    vx,
                    vz,
                    fx.rot_y,
                    Activity::Working,
                    None,
                    None,
                    format!("Serving hot food at {}", fx.name),
                    None,
                )
            } else if let Some(wid) = c.workplace_id {
                let wb = &city.buildings[wid];
                let free_station = (0..wb.workstations.len()).find(|&si| !reserved.contains(&(wid, si)));
                if let Some(sidx) = free_station.filter(|_| rng.chance(0.75)) {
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
                    let (rx, rz) = pick_walkable_outdoor_spot(city, &mut rng, 14.0, 92.0);
                    (
                        rx,
                        rz,
                        rng.range_f32(0.0, std::f32::consts::TAU),
                        Activity::Strolling,
                        None,
                        None,
                        format!("Running errands for {}", wb.name),
                        None,
                    )
                }
            } else {
                let (rx, rz) = pick_walkable_outdoor_spot(city, &mut rng, 10.0, 70.0);
                (
                    rx,
                    rz,
                    rng.range_f32(0.0, std::f32::consts::TAU),
                    Activity::Strolling,
                    None,
                    None,
                    Activity::Strolling.as_str().to_string(),
                    None,
                )
            };

            let init_floor = if let (Some(bid), Some(si)) = (inside_b, st_idx) {
                city.buildings[bid].workstations.get(si).map(|st| st.floor).unwrap_or(0)
            } else {
                0
            };
            let sy = if let Some(bid) = inside_b {
                city.buildings[bid].floor_y_base(init_floor)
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
                floor: init_floor,
                target_floor: init_floor,
                activity: act,
                task_label,
                station_idx: st_idx,
                station_timer: rng.range_f32(5.0, 14.0),
                path: VecDeque::new(),
                stuck_timer: 0.0,
                last_progress_pos: (sx, sz),
                blocked_hits: 0,
                hunger: rng.range_f32(14.0, 36.0),
                energy: rng.range_f32(72.0, 96.0),
                mood: rng.range_f32(66.0, 92.0),
                satchel,
                carried_item: None,
                haul: None,
                cart_vendor_fixture: cart_fid,
                shift_start,
                shift_end,
                lunch_hour,
                dinner_hour,
                bedtime_hour,
                schedule_offset_min: rng.range_f32(-30.0, 30.0),
                last_rumor_day: 0,
                packed_lunch_day: packed_day,
                ate_lunch_day: 0,
                ate_dinner_day: 0,
                well_visit_day: 0,
                chat_partner: None,
                chat_cooldown: rng.range_f32(3.0, 14.0),
            });
        }

        let politics = CityPolitics::init(city, society, society.current_year, 14, &mut rng);
        politics.sync_economy_modifiers(&mut economy);
        let mysteries = MysteryEngine::init(city, society, &politics, society.current_year, 14, &mut rng);
        let narrative = GrandNarrative::init(city, region, society, &politics, society.current_year, &mut rng);
        let market = build_market_mirror(&economy);
        let patron_banner = format!(
            "Summons Awaits: {} prepaid your first night in Room 1 at {} before vanishing — check upstairs!",
            narrative.patron_name, narrative.home_inn_name
        );

        let mut live = Self {
            year: society.current_year,
            day_of_year: 14,
            minute_of_day: 9.0 * 60.0,
            time_scale: 1.0,
            always_run: false,
            agents,
            market,
            economy,
            politics,
            mysteries,
            narrative,
            players: HashMap::new(),
            recent_feed: vec![
                format!(
                    "Welcome to {}, Year {} (Spring). Bakers fired ovens before dawn, food carts are open on the plaza, and the City Council convenes tomorrow (Day 15).",
                    city.name, society.current_year
                ),
                patron_banner,
            ],
            rng,
            phraser: Box::new(DeterministicPhraser),
            caravan_day_last: 0,
            nav_log: VecDeque::with_capacity(120),
            total_blocked_events: 0,
            total_reroutes: 0,
        };

        // Give all spawned outdoor walkers an initial A* route right away so nobody starts standing idle!
        for idx in 0..live.agents.len() {
            if live.agents[idx].inside_building.is_none() && live.agents[idx].cart_vendor_fixture.is_none() {
                let cid = live.agents[idx].citizen_id;
                let cname = society.citizens[cid].full_name();
                let (gx, gz) = pick_walkable_outdoor_spot(city, &mut live.rng, 12.0, 68.0);
                live.assign_route(idx, gx, gz, None, city, &cname);
            }
        }
        live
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

    fn assign_route(
        &mut self,
        idx: usize,
        goal_x: f32,
        goal_z: f32,
        dest_building: Option<usize>,
        city: &City,
        citizen_name: &str,
    ) {
        self.assign_route_floor(idx, goal_x, goal_z, 0, dest_building, city, citizen_name);
    }

    fn assign_route_floor(
        &mut self,
        idx: usize,
        goal_x: f32,
        goal_z: f32,
        goal_floor: u8,
        dest_building: Option<usize>,
        city: &City,
        citizen_name: &str,
    ) {
        let mut route = VecDeque::new();
        let cur_x = self.agents[idx].x;
        let cur_z = self.agents[idx].z;
        let cur_in = self.agents[idx].inside_building;
        let cur_fl = self.agents[idx].floor;
        self.agents[idx].target_floor = goal_floor;

        let push_stairs_path = |route: &mut VecDeque<(f32, f32)>, b: &crate::sim::stage3_city::Building, from_fl: u8, to_fl: u8| {
            if from_fl == to_fl {
                return;
            }
            if from_fl < to_fl {
                for f in from_fl..to_fl {
                    if let Some(st) = b.stair_for_transition(f, f + 1) {
                        route.push_back(b.local_to_world(st.lx, st.z_bottom + 0.65));
                        route.push_back(b.local_to_world(st.lx, st.z_top - 0.65));
                    }
                }
            } else {
                for f in (to_fl..from_fl).rev() {
                    if let Some(st) = b.stair_for_transition(f, f + 1) {
                        route.push_back(b.local_to_world(st.lx, st.z_top - 0.65));
                        route.push_back(b.local_to_world(st.lx, st.z_bottom + 0.65));
                    }
                }
            }
        };

        if let (Some(in_bid), Some(dst_bid)) = (cur_in, dest_building) {
            if in_bid == dst_bid {
                let b = &city.buildings[in_bid];
                if cur_fl != goal_floor {
                    push_stairs_path(&mut route, b, cur_fl, goal_floor);
                } else if cur_fl == 0 {
                    let aisle = b.local_to_world(0.0, 0.25);
                    route.push_back(aisle);
                }
                route.push_back((goal_x, goal_z));
                self.agents[idx].target_x = goal_x;
                self.agents[idx].target_z = goal_z;
                self.agents[idx].path = route;
                self.agents[idx].stuck_timer = 0.0;
                return;
            }
        }

        let mut outdoor_start = (cur_x, cur_z);
        if let Some(in_bid) = cur_in {
            let b = &city.buildings[in_bid];
            if cur_fl > 0 {
                push_stairs_path(&mut route, b, cur_fl, 0);
            }
            let thresh = b.local_to_world(0.0, b.depth * 0.5 - 0.6);
            route.push_back(thresh);
            route.push_back((b.door_x, b.door_z));
            outdoor_start = (b.door_x, b.door_z);
        }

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
            let cid = self.agents[idx].citizen_id;
            self.record_nav_block(
                cid,
                citizen_name.to_string(),
                cur_x,
                cur_z,
                "unreachable_target".into(),
                "reassigned_plaza",
            );
            let (fx, fz) = pick_walkable_outdoor_spot(city, &mut self.rng, 10.0, 42.0);
            if let Some(pts) = city.nav.find_path(outdoor_start.0, outdoor_start.1, fx, fz) {
                for pt in pts {
                    route.push_back(pt);
                }
            } else {
                route.push_back((fx, fz));
            }
            self.agents[idx].target_x = fx;
            self.agents[idx].target_z = fz;
            self.agents[idx].target_floor = 0;
            self.agents[idx].station_idx = None;
            self.agents[idx].path = route;
            self.agents[idx].stuck_timer = 0.0;
            return;
        }

        if let Some(dst_bid) = dest_building {
            let b = &city.buildings[dst_bid];
            let thresh = b.local_to_world(0.0, b.depth * 0.5 - 0.8);
            route.push_back((b.door_x, b.door_z));
            route.push_back(thresh);
            if goal_floor > 0 {
                push_stairs_path(&mut route, b, 0, goal_floor);
            }
            route.push_back((goal_x, goal_z));
        }

        self.agents[idx].target_x = goal_x;
        self.agents[idx].target_z = goal_z;
        self.agents[idx].path = route;
        self.agents[idx].stuck_timer = 0.0;
    }

    /// Route an NPC cleanly through the front door into a building's interior counter/table drop-off point.
    fn route_to_building_counter(&mut self, idx: usize, bid: usize, city: &City, citizen_name: &str) {
        let cid = self.agents[idx].citizen_id;
        let (wx, wz, fyaw) = city.buildings[bid].dropoff_point(cid);
        self.agents[idx].target_building = Some(bid);
        // Visitor slot >= 200 tracks indoor occupancy behind closed doors without occupying craft workstations (<100)
        self.agents[idx].station_idx = Some(200 + (cid % 50));
        self.agents[idx].target_yaw = Some(fyaw);
        self.assign_route(idx, wx, wz, Some(bid), city, citizen_name);
    }

    /// After an indoor pickup, drop-off, purchase, or courier handoff, roll to chat with an indoor worker or resident!
    fn try_start_indoor_chat(&mut self, idx: usize, bid: usize, city: &City, society: &mut Society) -> bool {
        if self.agents[idx].chat_cooldown > 0.0 {
            return false;
        }
        if !city.buildings[bid].contains_world(self.agents[idx].x, self.agents[idx].z) {
            return false;
        }
        let cid_i = self.agents[idx].citizen_id;
        let partner_idx = self.agents.iter().enumerate().find_map(|(j, other)| {
            if j == idx
                || other.inside_building != Some(bid)
                || other.activity == Activity::Sleeping
                || other.activity == Activity::Chatting
            {
                return None;
            }
            let cid_j = other.citizen_id;
            if society.citizens[cid_i].rivals.contains(&cid_j) {
                return None;
            }
            Some(j)
        });

        let Some(j) = partner_idx else {
            return false;
        };
        let cid_j = self.agents[j].citizen_id;
        let rel = social_connection(&society.citizens[cid_i], &society.citizens[cid_j]);
        let prob = if rel.is_some() { 0.65 } else { 0.35 };
        if !self.rng.chance(prob) {
            return false;
        }

        let dur = self.rng.range_f32(5.0, 9.0);
        let bname = city.buildings[bid].name.clone();
        let name_i = society.citizens[cid_i].full_name();
        let name_j = society.citizens[cid_j].full_name();
        let dx = self.agents[j].x - self.agents[idx].x;
        let dz = self.agents[j].z - self.agents[idx].z;
        let yaw_ij = dx.atan2(dz);
        let yaw_ji = (-dx).atan2(-dz);

        self.agents[idx].activity = Activity::Chatting;
        self.agents[idx].target_building = Some(bid);
        self.agents[idx].station_idx = Some(200 + (cid_i % 50));
        self.agents[idx].path.clear();
        self.agents[idx].target_x = self.agents[idx].x;
        self.agents[idx].target_z = self.agents[idx].z;
        self.agents[idx].target_yaw = Some(yaw_ij);
        self.agents[idx].yaw = yaw_ij;
        self.agents[idx].station_timer = dur;
        self.agents[idx].chat_partner = Some(cid_j);
        self.agents[idx].task_label = match rel {
            Some(r) => format!("Chatting with {name_j} ({r}) at {bname}"),
            None => format!("Chatting with {name_j} at {bname}"),
        };
        self.agents[idx].mood = (self.agents[idx].mood + 5.0).min(100.0);

        // Partner turns to face the visitor & shares a quick word while staying in the building
        self.agents[j].yaw = yaw_ji;
        self.agents[j].target_yaw = Some(yaw_ji);
        self.agents[j].mood = (self.agents[j].mood + 4.0).min(100.0);
        self.agents[j].task_label = format!("Chatting with {name_i} at {bname}");

        // Spread a real rumor/distant-land fact across the supply chain!
        if let Some(fact) = society.citizens[cid_i]
            .facts
            .iter()
            .find(|f| f.category == "rumor" || f.category == "distant")
            .cloned()
        {
            let already = society.citizens[cid_j]
                .facts
                .iter()
                .any(|f| f.subject == fact.subject && f.category == fact.category);
            if !already && society.citizens[cid_j].facts.len() < 12 {
                let fid = society.next_fact_id;
                society.next_fact_id += 1;
                let teller = society.citizens[cid_i].given_name.clone();
                society.citizens[cid_j].facts.push(KnownFact {
                    id: fid,
                    category: fact.category,
                    subject: fact.subject,
                    text: format!("{teller} mentioned at {bname}: {}", fact.text),
                    source: "rumor".into(),
                    confidence: fact.confidence.saturating_sub(8).max(40),
                });
            }
        }
        let cur_abs = abs_day(self.year, self.day_of_year);
        if let Some(news) = self.politics.on_npc_chat(cid_i, cid_j, cur_abs, self.year, society) {
            self.push_feed(news);
        }
        true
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

    pub fn economy_json(&self, city: &City) -> Json {
        let active_hauls = self.agents.iter().filter(|a| a.haul.is_some()).count();
        self.economy.economy_json(city, active_hauls)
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
            sneaking: false,
            trespassing: false,
            suspicion: 0.0,
            trespass_building: None,
        };
        let cur_abs = abs_day(self.year, self.day_of_year);
        self.mysteries.wayfarer_mut_city(&p.name, cur_abs, city);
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

        let cur_min = self.minute_of_day;
        let cur_day = self.day_of_year;
        let cur_abs = abs_day(self.year, cur_day);
        let global_hour = (cur_min / 60.0) % 24.0;
        let move_speed = (2.6 * (1.0 + (self.time_scale - 1.0).max(0.0) * 0.35)).min(9.0);

        // Player hunger, stamina, Fog-of-War proximity map discovery, and Light Stealth / Trespassing detection!
        let mut caught_events: Vec<(u64, String, usize)> = Vec::new();
        for p in self.players.values_mut() {
            p.hunger = (p.hunger + dt_game_min * 0.035).min(100.0);
            let wf = self.mysteries.wayfarer_mut_city(&p.name, cur_abs, city);
            let rough = wf.sleeping_rough;
            let owned_cot = wf.owned_cottage_id;
            let licensed = wf.writ_standing >= 40;
            if rough {
                p.stamina = (p.stamina - dt_game_min * 0.08).max(15.0);
            }

            // Fog-of-War Parchment Map: physically walking within ~22m of any building sketches it into your map!
            for b in &city.buildings {
                let d2 = (b.door_x - p.x).powi(2) + (b.door_z - p.z).powi(2);
                if d2 <= 22.0 * 22.0 || b.contains_world(p.x, p.z) {
                    if !wf.discovered_buildings.contains(&b.id) {
                        wf.discovered_buildings.push(b.id);
                    }
                    wf.heard_buildings.retain(|&id| id != b.id);
                }
            }

            // Floor-aware Trespassing: private homes, after-hours shops, upstairs lofts/offices, & neighbor Inn rooms!
            let home_inn_id = wf.active_lodging_id();
            let inside_b = city.buildings.iter().find(|b| b.contains_world(p.x, p.z));
            let after_hours = !(6.0..21.0).contains(&global_hour);
            let is_trespass = match inside_b {
                Some(b) => b.is_restricted_for_player(
                    p.x,
                    p.z,
                    p.y,
                    home_inn_id == Some(b.id),
                    owned_cot == Some(b.id),
                    after_hours,
                ),
                None => false,
            };
            let is_mezz = inside_b.map(|b| b.upper_layout == "mezzanine").unwrap_or(false);
            p.trespassing = is_trespass;
            p.trespass_building = if is_trespass { inside_b.map(|b| b.id) } else { None };

            if is_trespass {
                let detect_r = if p.sneaking { 5.2 } else { 10.5 };
                let spotted = self.agents.iter().any(|a| {
                    if a.activity == Activity::Sleeping {
                        return false;
                    }
                    let same_b = a.inside_building == p.trespass_building;
                    let is_guard = society.citizens[a.citizen_id].profession == Profession::Guard;
                    if !same_b && !is_guard {
                        return false;
                    }
                    // Floor-aware sightline: solid ceilings block detection from another floor (except open mezzanines!)
                    if same_b && !is_mezz && (a.y - p.y).abs() > 2.2 {
                        return false;
                    }
                    ((a.x - p.x).powi(2) + (a.z - p.z).powi(2)).sqrt() <= detect_r
                });
                if spotted {
                    let rate = if p.sneaking { 11.0 } else { 26.0 }
                        * if rough { 1.35 } else if licensed { 0.78 } else { 1.0 };
                    p.suspicion = (p.suspicion + rate * dt_real_sec).min(100.0);
                    if p.suspicion >= 100.0 {
                        if let Some(tbid) = p.trespass_building {
                            caught_events.push((p.id, p.name.clone(), tbid));
                        }
                    }
                } else {
                    p.suspicion = (p.suspicion - 10.0 * dt_real_sec).max(0.0);
                }
            } else {
                p.suspicion = (p.suspicion - 24.0 * dt_real_sec).max(0.0);
            }
        }
        for (pid, pname, tbid) in caught_events {
            let b = &city.buildings[tbid];
            if let Some(p) = self.players.get_mut(&pid) {
                let fine = 12.min(p.coin);
                p.coin -= fine;
                p.suspicion = 0.0;
                p.trespassing = false;
                p.trespass_building = None;
                p.x = b.door_x;
                p.z = b.door_z;
                p.y = city.terrain_height(p.x, p.z);
                self.politics.civic_treasury += fine;
                self.mysteries.wayfarer_mut(&pname, cur_abs).watch_fines_paid += fine;
                self.politics.notebook_mut(&pname).adjust_standing(3, -5);
                self.push_feed(format!(
                    "Caught trespassing! {pname} was escorted out of {} and fined {fine}s by the City Watch.",
                    b.name
                ));
            }
        }

        // Pre-index civic & fixture targets once per tick
        let taverns: Vec<usize> = city.buildings.iter().filter(|b| b.kind == BuildingKind::Tavern).map(|b| b.id).collect();
        let schools: Vec<usize> = city.buildings.iter().filter(|b| b.kind == BuildingKind::School).map(|b| b.id).collect();
        let bakeries_markets: Vec<usize> = city
            .buildings
            .iter()
            .filter(|b| matches!(b.kind, BuildingKind::Bakery | BuildingKind::MarketHall))
            .map(|b| b.id)
            .collect();
        let food_carts: Vec<usize> = city.fixtures.iter().filter(|f| f.kind == FixtureKind::FoodCart).map(|f| f.id).collect();
        let wells: Vec<usize> = city.fixtures.iter().filter(|f| f.kind == FixtureKind::TownWell).map(|f| f.id).collect();
        let benches: Vec<usize> = city.fixtures.iter().filter(|f| f.kind == FixtureKind::Bench).map(|f| f.id).collect();

        // Weekly City Council vote (once every 5 game days at ~11:45 inside the Keep / Council Hall!)
        let is_council_day = self.politics.is_council_day(cur_day);
        if is_council_day && global_hour >= 11.75 && self.politics.last_council_abs_day < cur_abs {
            let rec = self.politics.run_council_session(
                city,
                society,
                &mut self.economy,
                self.year,
                cur_day,
                &mut self.rng,
            );
            self.push_feed(rec.summary);
        }

        for idx in 0..self.agents.len() {
            let cid = self.agents[idx].citizen_id;
            let prof = society.citizens[cid].profession;
            let edu = society.citizens[cid].education;
            let home_id = society.citizens[cid].home_id;
            let work_id = society.citizens[cid].workplace_id;
            let citizen_name = society.citizens[cid].full_name();
            let first_friend = society.citizens[cid].friends.first().copied();

            let shift_start = self.agents[idx].shift_start;
            let shift_end = self.agents[idx].shift_end;
            let lunch_h = self.agents[idx].lunch_hour;
            let dinner_h = self.agents[idx].dinner_hour;
            let bed_h = self.agents[idx].bedtime_hour;
            let cart_vendor_fid = self.agents[idx].cart_vendor_fixture;

            // Update needs & chat cooldown smoothly
            if self.agents[idx].chat_cooldown > 0.0 {
                self.agents[idx].chat_cooldown = (self.agents[idx].chat_cooldown - dt_real_sec).max(0.0);
            }
            self.agents[idx].hunger = (self.agents[idx].hunger + dt_game_min * 0.052).min(100.0);
            if self.agents[idx].activity != Activity::Sleeping {
                self.agents[idx].energy = (self.agents[idx].energy - dt_game_min * 0.045).max(5.0);
            }
            if self.agents[idx].hunger > 78.0 {
                self.agents[idx].mood = (self.agents[idx].mood - dt_game_min * 0.05).max(15.0);
            }

            // Active physical HaulOrder or spontaneous Street Chat continues until finished!
            let active_haul = self.agents[idx].haul.is_some();
            let active_chat = self.agents[idx].activity == Activity::Chatting && self.agents[idx].station_timer > 0.0;

            // Anti-rush-hour, staggered & need-driven intent selection
            let is_night = global_hour < (shift_start - 1.1).max(4.8) || global_hour >= bed_h;
            let is_family_dinner_time = global_hour >= dinner_h && global_hour < dinner_h + 1.05;
            let is_lunch_window = global_hour >= lunch_h
                && global_hour < lunch_h + 1.1
                && self.agents[idx].ate_lunch_day != cur_day
                && self.agents[idx].hunger > 34.0;

            let is_councilor = self.politics.is_councilor(cid).is_some();
            let goal_kind = self.politics.goals.get(&cid).map(|g| g.kind);
            let council_hall_id = self.politics.council_hall_id;

            let (desired_act, desired_bldg): (Activity, Option<usize>) = if active_haul {
                (Activity::Hauling, self.agents[idx].target_building)
            } else if active_chat && !is_night && !is_family_dinner_time {
                (Activity::Chatting, self.agents[idx].target_building)
            } else if is_council_day && is_councilor && (10.2..12.3).contains(&global_hour) {
                // Weekly City Council assembly inside the Keep / Guild Hall!
                (Activity::CouncilSession, Some(council_hall_id))
            } else if prof == Profession::Guard {
                let night_watch = if self.politics.edict_active(EdictKind::NightWatchExpansion) {
                    cid % 4 != 0
                } else {
                    cid % 2 == 0
                };
                if night_watch {
                    if !(6.2..14.4).contains(&global_hour) {
                        (Activity::Patrolling, work_id.or(Some(home_id)))
                    } else {
                        (Activity::Sleeping, Some(home_id))
                    }
                } else if global_hour < 6.2 || global_hour >= 20.5 {
                    (Activity::Sleeping, Some(home_id))
                } else if is_lunch_window {
                    (Activity::LunchBreak, None)
                } else {
                    (Activity::Patrolling, work_id.or(Some(home_id)))
                }
            } else if is_night {
                let night_owl = prof != Profession::Child
                    && (cid % 29 == 0)
                    && (global_hour >= 22.0 || global_hour < 2.5);
                if night_owl {
                    (Activity::Strolling, None)
                } else {
                    (Activity::Sleeping, Some(home_id))
                }
            } else if is_family_dinner_time {
                // Coordinated Family Dinner! Everyone in the same household returns home together!
                if self.economy.building_stocks[home_id].qty("bread")
                    + self.economy.building_stocks[home_id].qty("stew")
                    >= 1
                    || prof == Profession::Child
                {
                    (Activity::FamilyDinner, Some(home_id))
                } else if !taverns.is_empty() && society.citizens[cid].coin >= 5 {
                    (Activity::TavernSocializing, Some(taverns[cid % taverns.len()]))
                } else {
                    (Activity::FamilyDinner, Some(home_id))
                }
            } else if global_hour < shift_start {
                // Morning breakfast at home (+ pack lunch from home pantry before leaving!)
                (Activity::AtHome, Some(home_id))
            } else if prof == Profession::Child {
                // Schooled youths walk to the Scriptorium in the morning; play outdoors in the afternoon
                let schooled = matches!(edu, Education::Scriptorium | Education::Scholar) || cid % 2 == 0;
                if schooled && global_hour >= 8.3 && global_hour < 13.5 && !schools.is_empty() {
                    (Activity::Schooling, Some(schools[cid % schools.len()]))
                } else if is_lunch_window {
                    (Activity::LunchBreak, None)
                } else if global_hour < dinner_h {
                    (Activity::Strolling, None)
                } else {
                    (Activity::AtHome, Some(home_id))
                }
            } else if let Some(_fid) = cart_vendor_fid {
                if global_hour < 19.2 {
                    (Activity::Working, None)
                } else {
                    (Activity::AtHome, Some(home_id))
                }
            } else if is_lunch_window && global_hour < shift_end {
                (Activity::LunchBreak, None)
            } else if (14.2..15.5).contains(&global_hour)
                && matches!(
                    goal_kind,
                    Some(GoalKind::PassGuildEdict | GoalKind::WinCouncilSeat | GoalKind::AcquireShopCharter | GoalKind::UndermineRival)
                )
                && (cid % 3 == (cur_day as usize % 3))
            {
                // Embodied political lobbying inside the Keep / Council Hall!
                (Activity::Lobbying, Some(council_hall_id))
            } else if global_hour >= shift_start && global_hour < shift_end && work_id.is_some() {
                (Activity::Working, work_id)
            } else if global_hour >= 9.0 && global_hour < dinner_h {
                // Off-shift daytime: household grocery restocking, well water run, or plaza bench/stroll!
                let home_bread = self.economy.building_stocks[home_id].qty("bread");
                let home_wood = self.economy.building_stocks[home_id].qty("firewood");
                if (home_bread < 4 || home_wood < 2)
                    && society.citizens[cid].coin >= 4
                    && !bakeries_markets.is_empty()
                {
                    let shop = bakeries_markets[cid % bakeries_markets.len()];
                    (Activity::MarketShopping, Some(shop))
                } else if self.agents[idx].well_visit_day != cur_day && !wells.is_empty() && cid % 3 == 0 {
                    (Activity::WellVisit, None)
                } else {
                    (Activity::Strolling, None)
                }
            } else if global_hour >= dinner_h + 1.05 && global_hour < bed_h {
                // Evening social: Courting at the Tavern, Tavern drinks & rumors, visiting a friend, or quiet home rest
                if goal_kind == Some(GoalKind::CourtPartner) && !taverns.is_empty() {
                    (Activity::Courting, Some(taverns[0]))
                } else if !taverns.is_empty() && cid % 3 == 0 {
                    (Activity::TavernSocializing, Some(taverns[cid % taverns.len()]))
                } else if let Some(fid) = first_friend.filter(|_| cid % 4 == 1) {
                    (Activity::VisitingFriend, Some(society.citizens[fid].home_id))
                } else {
                    (Activity::AtHome, Some(home_id))
                }
            } else {
                (Activity::AtHome, Some(home_id))
            };

            // Transition to new activity / destination cleanly
            // Keep active indoor visitor trips (courier drop-offs, tavern lunches, water bucket return) intact until arrival!
            let is_active_visitor = self.agents[idx].station_idx.map(|s| s >= 200).unwrap_or(false)
                && self.agents[idx].activity == desired_act
                && !is_night
                && !is_family_dinner_time;
            let effective_desired_bldg = if is_active_visitor {
                self.agents[idx].target_building
            } else {
                desired_bldg
            };

            if !active_haul
                && !(active_chat && desired_act == Activity::Chatting)
                && (self.agents[idx].activity != desired_act
                    || self.agents[idx].target_building != effective_desired_bldg)
            {
                self.agents[idx].chat_partner = None;
                // Pack lunch into satchel when heading out from home in the morning!
                if self.agents[idx].activity == Activity::AtHome
                    && desired_act == Activity::Working
                    && self.agents[idx].packed_lunch_day != cur_day
                {
                    self.agents[idx].packed_lunch_day = cur_day;
                    if self.economy.building_stocks[home_id].qty("bread") >= 2 {
                        self.economy.building_stocks[home_id].take("bread", 1);
                        self.agents[idx].add_satchel("bread", 1);
                        self.agents[idx].carried_item = Some("bread".into());
                    }
                } else {
                    self.agents[idx].carried_item = None;
                }

                self.agents[idx].activity = desired_act;
                self.agents[idx].target_building = desired_bldg;
                self.agents[idx].station_idx = None;
                self.agents[idx].target_yaw = None;
                self.agents[idx].task_label = if desired_act == Activity::Patrolling && is_night {
                    "Night watch patrol".into()
                } else if desired_act == Activity::Strolling && is_night {
                    "Taking a quiet night stroll".into()
                } else if desired_act == Activity::Strolling && prof == Profession::Child {
                    "Playing in the ward plaza".into()
                } else {
                    desired_act.as_str().to_string()
                };

                match desired_act {
                    Activity::Patrolling => {
                        let gates = [(0.0, -100.0), (100.0, 0.0), (0.0, 100.0), (-100.0, 0.0), (0.0, 16.0)];
                        let g = gates[(cid + (global_hour as usize)) % gates.len()];
                        self.assign_route(idx, g.0, g.1, None, city, &citizen_name);
                    }
                    Activity::Strolling => {
                        let (gx, gz) = pick_walkable_outdoor_spot(city, &mut self.rng, 12.0, 88.0);
                        self.agents[idx].station_timer = self.rng.range_f32(2.5, 5.5);
                        self.assign_route(idx, gx, gz, None, city, &citizen_name);
                    }
                    Activity::WellVisit => {
                        if let Some(&wid_f) = wells.get(cid % wells.len().max(1)) {
                            let wfix = &city.fixtures[wid_f];
                            self.agents[idx].task_label = format!("Walking to {}", wfix.name);
                            self.agents[idx].carried_item = Some("water_bucket".into());
                            self.agents[idx].station_timer = 4.0;
                            self.assign_route(idx, wfix.x + 1.3, wfix.z + 1.1, None, city, &citizen_name);
                        }
                    }
                    Activity::LunchBreak => {
                        if self.agents[idx].satchel_qty("bread") > 0 {
                            // Has packed lunch from home! Walk to a nearby plaza/street bench to eat!
                            self.agents[idx].carried_item = Some("bread".into());
                            if let Some(&bfid) = benches.get(cid % benches.len().max(1)) {
                                let bf = &city.fixtures[bfid];
                                self.agents[idx].task_label = format!("Eating packed lunch at {}", bf.name);
                                self.agents[idx].station_timer = 6.0;
                                self.assign_route(idx, bf.x + bf.rot_y.sin() * 0.9, bf.z + bf.rot_y.cos() * 0.9, None, city, &citizen_name);
                            } else {
                                let (gx, gz) = pick_walkable_outdoor_spot(city, &mut self.rng, 8.0, 26.0);
                                self.agents[idx].task_label = "Eating packed lunch".into();
                                self.agents[idx].station_timer = 6.0;
                                self.assign_route(idx, gx, gz, None, city, &citizen_name);
                            }
                        } else if !food_carts.is_empty() && (cid % 2 == 0 || taverns.is_empty()) {
                            // Buy hot stew/bread at a Street Food Cart!
                            let cfid = food_carts[cid % food_carts.len()];
                            let cf = &city.fixtures[cfid];
                            self.agents[idx].task_label = format!("Buying lunch at {}", cf.name);
                            self.agents[idx].station_timer = 6.0;
                            let cx = cf.x + cf.rot_y.sin() * 1.45;
                            let cz = cf.z + cf.rot_y.cos() * 1.45;
                            self.assign_route(idx, cx, cz, None, city, &citizen_name);
                        } else if !taverns.is_empty() {
                            let tid = taverns[cid % taverns.len()];
                            let tb_b = &city.buildings[tid];
                            self.agents[idx].task_label = format!("Eating lunch inside {}", tb_b.name);
                            self.agents[idx].station_timer = 6.0;
                            self.route_to_building_counter(idx, tid, city, &citizen_name);
                        }
                    }
                    Activity::Working if cart_vendor_fid.is_some() => {
                        let fid = cart_vendor_fid.unwrap();
                        let fx = &city.fixtures[fid];
                        let vx = fx.x - fx.rot_y.sin() * 1.15;
                        let vz = fx.z - fx.rot_y.cos() * 1.15;
                        self.agents[idx].target_yaw = Some(fx.rot_y);
                        self.agents[idx].task_label = format!("Serving hot food at {}", fx.name);
                        self.agents[idx].station_timer = 10.0;
                        self.assign_route(idx, vx, vz, None, city, &citizen_name);
                    }
                    Activity::Sleeping | Activity::AtHome | Activity::FamilyDinner | Activity::VisitingFriend => {
                        if let Some(bid) = desired_bldg {
                            let b = &city.buildings[bid];
                            let hw = (b.width * 0.5 - 1.35).max(1.0);
                            let hd = (b.depth * 0.5 - 1.35).max(1.0);
                            let k = (cid % 6) as f32;
                            // Families sleep UPSTAIRS in 2-story houses!
                            let goal_fl = if desired_act == Activity::Sleeping && b.floors >= 2 { 1 } else { 0 };
                            let (lx, lz, fyaw) = if goal_fl >= 1 {
                                let ox = (b.width * 0.22 + ((k % 2.0) - 0.5) * 1.1).clamp(0.8, hw);
                                let oz = ((k % 3.0) - 1.0) * (hd * 0.45);
                                (ox, oz, 0.0)
                            } else if desired_act == Activity::FamilyDinner && !b.workstations.is_empty() {
                                let ox = (0.6 + ((k % 3.0) - 1.0) * 0.95).clamp(-hw + 2.0, hw);
                                let oz: f32 = -0.15 + (if k < 3.0 { -0.75 } else { 0.85 });
                                (ox.clamp(-hw, hw), oz.clamp(-hd, hd), 0.0)
                            } else {
                                let ox = (0.5 + ((k % 3.0) - 1.0) * (hw * 0.4)).clamp(-hw + 2.0, hw);
                                let oz = (if k < 3.0 { -0.4 } else { 0.25 }) * hd;
                                (ox, oz, 0.0)
                            };
                            let (wx, wz) = b.local_to_world(lx, lz);
                            self.agents[idx].station_idx = Some(100 + (cid % 50));
                            self.agents[idx].target_yaw = Some(b.facing + fyaw);
                            self.agents[idx].task_label = match desired_act {
                                Activity::Sleeping => if goal_fl >= 1 { "Sleeping upstairs at home".into() } else { "Sleeping at home".into() },
                                Activity::FamilyDinner => format!("Sharing family dinner at {}", b.name),
                                Activity::VisitingFriend => format!("Visiting friend at {}", b.name),
                                _ => format!("Having breakfast at {}", b.name),
                            };
                            self.agents[idx].station_timer = self.rng.range_f32(8.0, 15.0);
                            self.assign_route_floor(idx, wx, wz, goal_fl, Some(bid), city, &citizen_name);
                        }
                    }
                    Activity::MarketShopping => {
                        if let Some(bid) = desired_bldg {
                            let b = &city.buildings[bid];
                            self.agents[idx].task_label = format!("Buying provisions inside {}", b.name);
                            self.agents[idx].station_timer = 2.5;
                            self.route_to_building_counter(idx, bid, city, &citizen_name);
                        }
                    }
                    Activity::Working | Activity::TavernSocializing | Activity::Schooling => {
                        if let Some(bid) = desired_bldg {
                            let b = &city.buildings[bid];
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
                                self.agents[idx].task_label = if desired_act == Activity::Schooling {
                                    format!("Studying lessons at {}", b.name)
                                } else {
                                    st.label.clone()
                                };
                                self.agents[idx].station_timer = self.rng.range_f32(7.0, 14.0);
                                self.assign_route_floor(idx, wx, wz, st.floor, Some(bid), city, &citizen_name);
                            } else if desired_act == Activity::Working {
                                // Overflow worker: dispatch a real indoor-to-indoor haul OR indoor courier delivery!
                                if let Some(order) = self.economy.find_hauling_order(city) {
                                    let src_id = order.source_building;
                                    let src_name = city.buildings[src_id].name.clone();
                                    self.agents[idx].activity = Activity::Hauling;
                                    self.agents[idx].task_label = format!("Picking up {} inside {}", order.good, src_name);
                                    self.agents[idx].station_timer = 1.4;
                                    self.agents[idx].haul = Some(order);
                                    self.route_to_building_counter(idx, src_id, city, &citizen_name);
                                } else {
                                    let dest_id = pick_errand_building(city, bid, &mut self.rng).id;
                                    let dest_name = city.buildings[dest_id].name.clone();
                                    self.agents[idx].carried_item = Some("basket".into());
                                    self.agents[idx].task_label = format!("Delivering order to {}", dest_name);
                                    self.agents[idx].station_timer = self.rng.range_f32(1.6, 2.8);
                                    self.route_to_building_counter(idx, dest_id, city, &citizen_name);
                                }
                            } else {
                                let (gx, gz) = pick_walkable_outdoor_spot(city, &mut self.rng, 16.0, 72.0);
                                self.agents[idx].task_label = Activity::Strolling.as_str().to_string();
                                self.agents[idx].station_timer = self.rng.range_f32(2.0, 4.5);
                                self.assign_route(idx, gx, gz, None, city, &citizen_name);
                            }
                        }
                    }
                    Activity::CouncilSession => {
                        if let Some(bid) = desired_bldg {
                            let bname = city.buildings[bid].name.clone();
                            let seat_t = self.politics.is_councilor(cid).map(|s| s.title.as_str()).unwrap_or("Councilor");
                            self.agents[idx].task_label = format!("Convening City Council ({seat_t}) at {bname}");
                            self.agents[idx].station_timer = 14.0;
                            self.route_to_building_counter(idx, bid, city, &citizen_name);
                        }
                    }
                    Activity::Lobbying => {
                        if let Some(bid) = desired_bldg {
                            let bname = city.buildings[bid].name.clone();
                            let gtitle = self.politics.goals.get(&cid).map(|g| g.title.as_str()).unwrap_or("civic business");
                            self.agents[idx].task_label = format!("Lobbying inside {bname} ({gtitle})");
                            self.agents[idx].station_timer = 8.0;
                            self.route_to_building_counter(idx, bid, city, &citizen_name);
                        }
                    }
                    Activity::Courting => {
                        if let Some(bid) = desired_bldg {
                            let bname = city.buildings[bid].name.clone();
                            let target_n = self.politics.goals.get(&cid)
                                .and_then(|g| g.target_citizen)
                                .map(|tid| society.citizens[tid].given_name.clone())
                                .unwrap_or_else(|| "a suitor".into());
                            self.agents[idx].task_label = format!("Courting {target_n} at {bname}");
                            self.agents[idx].station_timer = 9.0;
                            self.route_to_building_counter(idx, bid, city, &citizen_name);
                        }
                    }
                    Activity::Hauling | Activity::Chatting => {}
                }
            }

            // Advance along A* / doorway waypoint path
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

                let cur_x_now = self.agents[idx].x;
                let cur_z_now = self.agents[idx].z;
                let in_target_doorway = self.agents[idx].station_idx.is_some()
                    && self.agents[idx].path.len() <= 8
                    && self.agents[idx].target_building.map(|tb| {
                        let b = &city.buildings[tb];
                        b.contains_or_in_doorway(nx, nz) || b.contains_or_in_doorway(cur_x_now, cur_z_now)
                    }).unwrap_or(false);
                let exiting_doorway = self.agents[idx].inside_building.map(|ib| {
                    let b = &city.buildings[ib];
                    b.contains_or_in_doorway(nx, nz) || b.contains_or_in_doorway(cur_x_now, cur_z_now)
                }).unwrap_or(false);
                let allow_building_step = self.agents[idx].inside_building.is_some() || in_target_doorway || exiting_doorway;

                if !allow_building_step && !city.nav.is_world_walkable(nx, nz) {
                    let obstacle = describe_obstacle_at(city, nx, nz);
                    self.agents[idx].blocked_hits += 1;
                    let cur_x = self.agents[idx].x;
                    let cur_z = self.agents[idx].z;
                    if let Some((sx, sz)) = city.nav.nearest_walkable(cur_x, cur_z) {
                        let (wx, wz) = city.nav.grid_to_world(sx, sz);
                        self.agents[idx].x = wx;
                        self.agents[idx].z = wz;
                    }
                    let tx = self.agents[idx].target_x;
                    let tz = self.agents[idx].target_z;
                    let tfl = self.agents[idx].target_floor;
                    let dest_b = if self.agents[idx].station_idx.is_some() {
                        self.agents[idx].target_building
                    } else {
                        None
                    };
                    if self.agents[idx].blocked_hits >= 4 && dest_b.is_none() {
                        // Repeated outdoor wall hits on a stroll/errand: break loop by picking a fresh open street spot!
                        self.agents[idx].blocked_hits = 0;
                        let (fx, fz) = pick_walkable_outdoor_spot(city, &mut self.rng, 12.0, 72.0);
                        self.record_nav_block(cid, citizen_name.clone(), cur_x, cur_z, obstacle, "reassigned_clear_street");
                        self.assign_route(idx, fx, fz, None, city, &citizen_name);
                    } else {
                        self.record_nav_block(cid, citizen_name.clone(), cur_x, cur_z, obstacle, "rerouted_astar");
                        self.assign_route_floor(idx, tx, tz, tfl, dest_b, city, &citizen_name);
                    }
                } else {
                    self.agents[idx].x = nx;
                    self.agents[idx].z = nz;
                    self.agents[idx].yaw = dx.atan2(dz);

                    let (lx, lz) = self.agents[idx].last_progress_pos;
                    if ((nx - lx).powi(2) + (nz - lz).powi(2)).sqrt() > 0.35 {
                        self.agents[idx].last_progress_pos = (nx, nz);
                        self.agents[idx].stuck_timer = 0.0;
                        self.agents[idx].blocked_hits = 0;
                    } else {
                        self.agents[idx].stuck_timer += dt_real_sec;
                        if self.agents[idx].stuck_timer > 1.6 {
                            self.agents[idx].stuck_timer = 0.0;
                            self.agents[idx].blocked_hits += 1;
                            let tx = self.agents[idx].target_x;
                            let tz = self.agents[idx].target_z;
                            let tfl = self.agents[idx].target_floor;
                            let dest_b = if self.agents[idx].station_idx.is_some() {
                                self.agents[idx].target_building
                            } else {
                                None
                            };
                            if self.agents[idx].blocked_hits >= 3 && dest_b.is_none() {
                                self.agents[idx].blocked_hits = 0;
                                let (fx, fz) = pick_walkable_outdoor_spot(city, &mut self.rng, 12.0, 72.0);
                                self.record_nav_block(cid, citizen_name.clone(), nx, nz, "stalled_progress".into(), "reassigned_clear_street");
                                self.assign_route(idx, fx, fz, None, city, &citizen_name);
                            } else {
                                self.record_nav_block(cid, citizen_name.clone(), nx, nz, "stalled_progress".into(), "rerouted_astar");
                                self.assign_route_floor(idx, tx, tz, tfl, dest_b, city, &citizen_name);
                            }
                        }
                    }
                }
            } else {
                // Arrived at active destination! Execute physical actions, meals, production & hauling legs!
                self.agents[idx].stuck_timer = 0.0;
                if let Some(ty) = self.agents[idx].target_yaw {
                    self.agents[idx].yaw = ty;
                }
                self.agents[idx].station_timer -= dt_real_sec;

                match self.agents[idx].activity {
                    Activity::Hauling => {
                        if self.agents[idx].station_timer <= 0.0 {
                            if let Some(mut order) = self.agents[idx].haul.take() {
                                if !order.picked_up {
                                    // Leg 1 complete inside source building: load real stock from stockroom counter!
                                    let taken = self.economy.building_stocks[order.source_building].take(&order.good, order.qty);
                                    if taken > 0 {
                                        order.qty = taken;
                                        order.picked_up = true;
                                        let prop = good_def(&order.good).map(|d| d.carry_prop).unwrap_or("crate");
                                        self.agents[idx].carried_item = Some(prop.to_string());
                                        if let Some(dbid) = order.dest_building {
                                            let db_name = city.buildings[dbid].name.clone();
                                            self.agents[idx].task_label = format!("Delivering {} to {}", order.good, db_name);
                                            self.agents[idx].station_timer = 1.6;
                                            self.agents[idx].haul = Some(order);
                                            self.route_to_building_counter(idx, dbid, city, &citizen_name);
                                        } else if let Some(cfid) = order.dest_cart {
                                            let cf = &city.fixtures[cfid];
                                            self.agents[idx].target_building = None;
                                            self.agents[idx].station_idx = None;
                                            self.agents[idx].task_label = format!("Restocking {}", cf.name);
                                            self.agents[idx].station_timer = 1.6;
                                            self.agents[idx].haul = Some(order);
                                            self.assign_route(idx, cf.x + cf.rot_y.sin() * 1.3, cf.z + cf.rot_y.cos() * 1.3, None, city, &citizen_name);
                                        }
                                    } else {
                                        self.agents[idx].carried_item = None;
                                        self.agents[idx].station_idx = None;
                                        self.agents[idx].activity = Activity::Strolling;
                                    }
                                } else {
                                    // Leg 2 complete inside destination counter/table: deposit real stock & roll for indoor chat!
                                    if let Some(dbid) = order.dest_building {
                                        self.economy.building_stocks[dbid].add(&order.good, order.qty);
                                    } else if let Some(cfid) = order.dest_cart {
                                        if let Some(cs) = self.economy.cart_stocks.get_mut(&cfid) {
                                            cs.add(&order.good, order.qty);
                                        }
                                    }
                                    self.economy.total_deliveries += 1;
                                    society.citizens[cid].coin += 2;
                                    self.agents[idx].carried_item = None;

                                    let chatted = if let Some(dbid) = order.dest_building {
                                        self.try_start_indoor_chat(idx, dbid, city, society)
                                    } else {
                                        false
                                    };
                                    if !chatted {
                                        self.agents[idx].station_idx = None;
                                        self.agents[idx].activity = Activity::Strolling;
                                        self.agents[idx].station_timer = 1.5;
                                    }
                                }
                            }
                        }
                    }
                    Activity::LunchBreak => {
                        if self.agents[idx].station_timer <= 0.0 {
                            if self.agents[idx].take_satchel("bread", 1) > 0 {
                                self.agents[idx].hunger = (self.agents[idx].hunger - 38.0).max(0.0);
                                self.agents[idx].mood = (self.agents[idx].mood + 8.0).min(100.0);
                                self.economy.total_meals_eaten += 1;
                            } else {
                                // Buy hot stew/bread from nearest food cart or tavern!
                                let mut bought = false;
                                for &cfid in &food_carts {
                                    let cf = &city.fixtures[cfid];
                                    if ((cf.x - self.agents[idx].x).powi(2) + (cf.z - self.agents[idx].z).powi(2)).sqrt() < 4.5 {
                                        let price = self.economy.dynamic_price("stew");
                                        if let Some(cs) = self.economy.cart_stocks.get_mut(&cfid) {
                                            if cs.take("stew", 1) > 0 || cs.take("bread", 1) > 0 {
                                                cs.coin += price;
                                                society.citizens[cid].coin = (society.citizens[cid].coin - price).max(0);
                                                self.agents[idx].hunger = (self.agents[idx].hunger - 52.0).max(0.0);
                                                self.agents[idx].mood = (self.agents[idx].mood + 10.0).min(100.0);
                                                self.economy.total_meals_eaten += 1;
                                                bought = true;
                                                break;
                                            }
                                        }
                                    }
                                }
                                if !bought {
                                    if let Some(tid) = self.agents[idx].target_building {
                                        let price = self.economy.dynamic_price("bread");
                                        if self.economy.building_stocks[tid].take("stew", 1) > 0
                                            || self.economy.building_stocks[tid].take("bread", 1) > 0
                                        {
                                            self.economy.building_stocks[tid].coin += price;
                                            society.citizens[cid].coin = (society.citizens[cid].coin - price).max(0);
                                            self.agents[idx].hunger = (self.agents[idx].hunger - 45.0).max(0.0);
                                            self.economy.total_meals_eaten += 1;
                                        }
                                    }
                                }
                            }
                            self.agents[idx].ate_lunch_day = cur_day;
                            self.agents[idx].carried_item = None;
                            if let Some(tid) = self.agents[idx].target_building {
                                if !self.try_start_indoor_chat(idx, tid, city, society) {
                                    self.agents[idx].station_idx = None;
                                }
                            }
                        }
                    }
                    Activity::FamilyDinner => {
                        if self.agents[idx].ate_dinner_day != cur_day && self.agents[idx].station_timer <= 4.0 {
                            self.agents[idx].ate_dinner_day = cur_day;
                            if self.economy.building_stocks[home_id].take("stew", 1) > 0
                                || self.economy.building_stocks[home_id].take("bread", 1) > 0
                            {
                                self.agents[idx].hunger = (self.agents[idx].hunger - 50.0).max(0.0);
                                self.agents[idx].mood = (self.agents[idx].mood + 12.0).min(100.0);
                                self.economy.total_meals_eaten += 1;
                                self.economy.total_family_dinners += 1;
                            } else {
                                self.agents[idx].mood = (self.agents[idx].mood - 10.0).max(15.0);
                                let hname = city.buildings[home_id].name.clone();
                                self.economy.record_shortage(format!("The pantry at {hname} ran dry before dinner."));
                            }
                        }
                    }
                    Activity::MarketShopping => {
                        if self.agents[idx].station_timer <= 0.0 {
                            if let Some(shop_id) = self.agents[idx].target_building {
                                // Buy bread or firewood from real shop stock and haul it home to restock the Home Pantry!
                                let need_wood = self.economy.building_stocks[home_id].qty("firewood") < 2;
                                let want = if need_wood && self.economy.building_stocks[shop_id].qty("firewood") > 0 {
                                    "firewood"
                                } else {
                                    "bread"
                                };
                                let price = self.economy.dynamic_price(want);
                                let taken = self.economy.building_stocks[shop_id].take(want, 3);
                                if taken > 0 {
                                    let cost = (price * taken).min(society.citizens[cid].coin);
                                    society.citizens[cid].coin -= cost;
                                    self.economy.building_stocks[shop_id].coin += cost;
                                    let prop = good_def(want).map(|d| d.carry_prop).unwrap_or("basket");
                                    self.agents[idx].carried_item = Some(prop.to_string());
                                    let hname = city.buildings[home_id].name.clone();
                                    self.agents[idx].haul = Some(HaulOrder {
                                        good: want.to_string(),
                                        qty: taken,
                                        source_building: shop_id,
                                        dest_building: Some(home_id),
                                        dest_cart: None,
                                        picked_up: true,
                                    });
                                    self.agents[idx].activity = Activity::Hauling;
                                    self.agents[idx].task_label = format!("Carrying {want} home to {hname}");
                                    self.agents[idx].station_timer = 1.6;
                                    self.route_to_building_counter(idx, home_id, city, &citizen_name);
                                } else {
                                    let sname = city.buildings[shop_id].name.clone();
                                    self.economy.record_shortage(format!("{sname} was out of {want} for shoppers."));
                                    self.agents[idx].station_timer = 6.0;
                                }
                            }
                        }
                    }
                    Activity::WellVisit => {
                        if self.agents[idx].station_timer <= 0.0 {
                            self.agents[idx].well_visit_day = cur_day;
                            self.agents[idx].mood = (self.agents[idx].mood + 4.0).min(100.0);
                            self.agents[idx].carried_item = Some("water_bucket".into());
                            let hname = city.buildings[home_id].name.clone();
                            self.agents[idx].task_label = format!("Carrying fresh water into {hname}");
                            self.agents[idx].activity = Activity::Strolling;
                            self.agents[idx].station_timer = 2.5;
                            self.route_to_building_counter(idx, home_id, city, &citizen_name);
                        }
                    }
                    Activity::Sleeping => {
                        self.agents[idx].energy = (self.agents[idx].energy + dt_game_min * 0.25).min(100.0);
                    }
                    Activity::AtHome => {
                        self.agents[idx].hunger = (self.agents[idx].hunger - dt_game_min * 0.6).max(0.0);
                    }
                    Activity::Working => {
                        if self.agents[idx].station_timer <= 0.0 {
                            if let Some(bid) = self.agents[idx].target_building {
                                let is_visitor_courier = self.agents[idx].station_idx.map(|s| s >= 200).unwrap_or(true);
                                if is_visitor_courier {
                                    // Courier finished dropping off order at partner building's interior counter -> roll for indoor chat, else next task!
                                    self.agents[idx].carried_item = None;
                                    if !self.try_start_indoor_chat(idx, bid, city, society) {
                                        let my_work = work_id.unwrap_or(bid);
                                        let wb = &city.buildings[my_work];
                                        let free_s = (0..wb.workstations.len()).find(|&si| {
                                            !self.agents.iter().enumerate().any(|(j, other)| {
                                                j != idx && other.target_building == Some(my_work) && other.station_idx == Some(si)
                                            })
                                        });
                                        if let Some(sidx) = free_s {
                                            let st = &wb.workstations[sidx];
                                            let (wx, wz) = wb.local_to_world(st.lx, st.lz);
                                            self.agents[idx].target_building = Some(my_work);
                                            self.agents[idx].station_idx = Some(sidx);
                                            self.agents[idx].target_yaw = Some(wb.facing + st.face_yaw);
                                            self.agents[idx].task_label = st.label.clone();
                                            self.agents[idx].station_timer = self.rng.range_f32(8.0, 14.0);
                                            self.assign_route_floor(idx, wx, wz, st.floor, Some(my_work), city, &citizen_name);
                                        } else if let Some(order) = self.economy.find_hauling_order(city) {
                                            let src_id = order.source_building;
                                            let src_name = city.buildings[src_id].name.clone();
                                            self.agents[idx].activity = Activity::Hauling;
                                            self.agents[idx].task_label = format!("Picking up {} inside {}", order.good, src_name);
                                            self.agents[idx].station_timer = 1.4;
                                            self.agents[idx].haul = Some(order);
                                            self.route_to_building_counter(idx, src_id, city, &citizen_name);
                                        } else {
                                            let dest_id = pick_errand_building(city, bid, &mut self.rng).id;
                                            let dest_name = city.buildings[dest_id].name.clone();
                                            self.agents[idx].carried_item = Some("basket".into());
                                            self.agents[idx].task_label = format!("Delivering order to {}", dest_name);
                                            self.agents[idx].station_timer = self.rng.range_f32(1.6, 2.8);
                                            self.route_to_building_counter(idx, dest_id, city, &citizen_name);
                                        }
                                    }
                                } else {
                                    // Indoor worker at a real craft workstation -> execute crafting recipe & rotate stations!
                                    self.agents[idx].station_timer = self.rng.range_f32(8.0, 15.0);
                                    let bkind = city.buildings[bid].kind;
                                    let bname = city.buildings[bid].name.clone();
                                    match self.economy.run_workshop_recipe(bid, bkind) {
                                        Ok(_) => {
                                            let b = &city.buildings[bid];
                                            if !b.workstations.is_empty() {
                                                let cur_s = self.agents[idx].station_idx;
                                                let n_st = b.workstations.len();
                                                let start_off = cur_s.map(|s| (s + 1) % n_st).unwrap_or(0);
                                                if let Some(next_s) = (0..n_st)
                                                    .map(|k| (start_off + k) % n_st)
                                                    .find(|&si| {
                                                        Some(si) != cur_s
                                                            && !self.agents.iter().enumerate().any(|(j, other)| {
                                                                j != idx && other.target_building == Some(bid) && other.station_idx == Some(si)
                                                            })
                                                    })
                                                {
                                                    let st = &b.workstations[next_s];
                                                    let (wx, wz) = b.local_to_world(st.lx, st.lz);
                                                    self.agents[idx].station_idx = Some(next_s);
                                                    self.agents[idx].target_yaw = Some(b.facing + st.face_yaw);
                                                    self.agents[idx].task_label = st.label.clone();
                                                    self.assign_route_floor(idx, wx, wz, st.floor, Some(bid), city, &citizen_name);
                                                }
                                            }
                                        }
                                        Err(missing) => {
                                            self.economy.record_shortage(format!("{bname} ran low on {missing}."));
                                            if let Some(src) = self.economy.find_source_building(city, missing, 4, Some(bid)) {
                                                let src_name = city.buildings[src].name.clone();
                                                self.agents[idx].activity = Activity::Hauling;
                                                self.agents[idx].task_label = format!("Picking up {missing} inside {src_name}");
                                                self.agents[idx].station_timer = 1.4;
                                                self.agents[idx].haul = Some(HaulOrder {
                                                    good: missing.to_string(),
                                                    qty: 5,
                                                    source_building: src,
                                                    dest_building: Some(bid),
                                                    dest_cart: None,
                                                    picked_up: false,
                                                });
                                                self.route_to_building_counter(idx, src, city, &citizen_name);
                                            } else {
                                                self.agents[idx].task_label = format!("Waiting for {missing} at {bname}");
                                                self.agents[idx].mood = (self.agents[idx].mood - 4.0).max(20.0);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Activity::Chatting => {
                        self.agents[idx].mood = (self.agents[idx].mood + dt_game_min * 0.25).min(100.0);
                        if self.agents[idx].station_timer <= 0.0 {
                            if let Some(pid) = self.agents[idx].chat_partner.take() {
                                if let Some(pj) = self.agents.iter().position(|a| a.citizen_id == pid) {
                                    if self.agents[pj].activity != Activity::Chatting
                                        && self.agents[pj].task_label.starts_with("Chatting with ")
                                    {
                                        if let (Some(pb), Some(ps)) = (self.agents[pj].target_building, self.agents[pj].station_idx) {
                                            if let Some(st) = city.buildings.get(pb).and_then(|b| b.workstations.get(ps)) {
                                                self.agents[pj].task_label = st.label.clone();
                                            } else {
                                                self.agents[pj].task_label = self.agents[pj].activity.as_str().to_string();
                                            }
                                        }
                                    }
                                }
                            }
                            self.agents[idx].chat_cooldown = self.rng.range_f32(35.0, 65.0);
                            self.agents[idx].station_idx = None;
                            self.agents[idx].target_building = None;
                            self.agents[idx].activity = Activity::Strolling;
                            self.agents[idx].task_label = Activity::Strolling.as_str().to_string();
                            let (gx, gz) = pick_walkable_outdoor_spot(city, &mut self.rng, 10.0, 66.0);
                            self.agents[idx].station_timer = self.rng.range_f32(2.5, 5.5);
                            self.assign_route(idx, gx, gz, None, city, &citizen_name);
                        }
                    }
                    Activity::TavernSocializing => {
                        self.agents[idx].mood = (self.agents[idx].mood + dt_game_min * 0.25).min(100.0);
                        if self.agents[idx].last_rumor_day != cur_day {
                            self.agents[idx].last_rumor_day = cur_day;
                            if let Some(tid) = self.agents[idx].target_building {
                                let ale_p = self.economy.dynamic_price("ale");
                                if society.citizens[cid].coin >= ale_p && self.economy.building_stocks[tid].take("ale", 1) > 0 {
                                    society.citizens[cid].coin -= ale_p;
                                    self.economy.building_stocks[tid].coin += ale_p;
                                }
                            }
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
                        let gates = [(0.0, -100.0), (100.0, 0.0), (0.0, 100.0), (-100.0, 0.0), (0.0, 16.0)];
                        let g = *self.rng.choose(&gates).unwrap();
                        self.assign_route(idx, g.0, g.1, None, city, &citizen_name);
                    }
                    Activity::Strolling => {
                        if self.agents[idx].station_timer <= 0.0 {
                            self.agents[idx].carried_item = None;
                            let prev_indoor = if self.agents[idx].station_idx.map(|s| s >= 200).unwrap_or(false) {
                                self.agents[idx].target_building
                            } else {
                                None
                            };
                            let chatted = if let Some(bid) = prev_indoor {
                                self.try_start_indoor_chat(idx, bid, city, society)
                            } else {
                                false
                            };
                            if !chatted {
                                self.agents[idx].station_idx = None;
                                self.agents[idx].target_building = None;
                                self.agents[idx].task_label = if is_night {
                                    "Taking a quiet night stroll".into()
                                } else if prof == Profession::Child {
                                    "Playing in the ward plaza".into()
                                } else {
                                    Activity::Strolling.as_str().to_string()
                                };
                                let (gx, gz) = pick_walkable_outdoor_spot(city, &mut self.rng, 10.0, 66.0);
                                self.agents[idx].station_timer = self.rng.range_f32(2.5, 5.5);
                                self.assign_route(idx, gx, gz, None, city, &citizen_name);
                            }
                        }
                    }
                    Activity::CouncilSession | Activity::Lobbying | Activity::Courting => {
                        self.agents[idx].mood = (self.agents[idx].mood + dt_game_min * 0.18).min(100.0);
                        if self.agents[idx].station_timer <= 0.0 {
                            self.agents[idx].station_timer = 7.0;
                            if let Some(bid) = self.agents[idx].target_building {
                                let _ = self.try_start_indoor_chat(idx, bid, city, society);
                            }
                        }
                    }
                    _ => {}
                }
            }

            // Track PHYSICAL indoor building occupancy (including seamless doorway corridor so exiting NPCs never snag!)
            let ax_now = self.agents[idx].x;
            let az_now = self.agents[idx].z;
            let mut in_b = None;
            if let Some(prev_b) = self.agents[idx].inside_building {
                let pb = &city.buildings[prev_b];
                if pb.contains_world(ax_now, az_now)
                    || (!self.agents[idx].path.is_empty() && pb.contains_or_in_doorway(ax_now, az_now)
                        && ((pb.door_x - ax_now).powi(2) + (pb.door_z - az_now).powi(2)).sqrt() > 0.75)
                {
                    in_b = Some(prev_b);
                }
            }
            if in_b.is_none() {
                if let Some(tb) = self.agents[idx].target_building {
                    if city.buildings[tb].contains_world(ax_now, az_now) {
                        in_b = Some(tb);
                    }
                }
            }
            if in_b.is_none() && !city.nav.is_world_walkable(ax_now, az_now) {
                if let Some(b) = city.buildings.iter().find(|b| b.contains_world(ax_now, az_now)) {
                    in_b = Some(b.id);
                }
            }
            self.agents[idx].inside_building = in_b;
            if let Some(bid) = in_b {
                let b = &city.buildings[bid];
                let (lx, lz) = b.world_to_local(self.agents[idx].x, self.agents[idx].z);
                let mut fl = self.agents[idx].floor;
                let tfl = self.agents[idx].target_floor;
                // Update NPC floor cleanly as they climb/descend stairs!
                for st in &b.stairs {
                    if (lx - st.lx).abs() <= st.width * 0.65 && lz >= st.z_top - 0.8 && lz <= st.z_bottom + 0.8 {
                        let mid_z = (st.z_bottom + st.z_top) * 0.5;
                        if fl == st.from_floor && tfl > fl && lz < mid_z {
                            fl = st.from_floor + 1;
                        } else if fl == st.from_floor + 1 && tfl < fl && lz > mid_z {
                            fl = st.from_floor;
                        }
                    }
                }
                if self.agents[idx].path.is_empty() && self.agents[idx].target_building == Some(bid) {
                    fl = tfl.min(b.floors.saturating_sub(1));
                }
                self.agents[idx].floor = fl;
                self.agents[idx].y = b.elevation_inside(self.agents[idx].x, self.agents[idx].z, fl);
            } else {
                self.agents[idx].floor = 0;
                self.agents[idx].y = city.terrain_height(self.agents[idx].x, self.agents[idx].z);
            }
        }

        // Pairwise NPC personal-space separation via 2m spatial grid (floor-aware!)
        let min_sep = 1.05f32;
        let min_sep2 = min_sep * min_sep;
        let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, a) in self.agents.iter().enumerate() {
            let cell = ((a.x * 0.5).floor() as i32, (a.z * 0.5).floor() as i32);
            grid.entry(cell).or_default().push(i);
        }
        let n_agents = self.agents.len();
        // Precompute doorway / staircase transit flags so two NPCs NEVER deadlock or rubber-band in a doorway or stairwell!
        let in_passage: Vec<bool> = self
            .agents
            .iter()
            .map(|a| {
                let near_door = a.inside_building.into_iter().chain(a.target_building).any(|bid| {
                    let b = &city.buildings[bid];
                    ((b.door_x - a.x).powi(2) + (b.door_z - a.z).powi(2)).sqrt() < 2.8
                });
                let on_stairs = a.floor != a.target_floor;
                near_door || on_stairs
            })
            .collect();

        let mut push = vec![(0.0f32, 0.0f32); n_agents];
        for i in 0..n_agents {
            if in_passage[i] {
                continue;
            }
            let ax = self.agents[i].x;
            let ay = self.agents[i].y;
            let az = self.agents[i].z;
            let cx = (ax * 0.5).floor() as i32;
            let cz = (az * 0.5).floor() as i32;
            for dz_c in -1..=1 {
                for dx_c in -1..=1 {
                    if let Some(bucket) = grid.get(&(cx + dx_c, cz + dz_c)) {
                        for &j in bucket {
                            if j <= i || in_passage[j] {
                                continue;
                            }
                            // Never push NPCs standing on different floors!
                            if (self.agents[j].y - ay).abs() > 1.8 {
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
            if in_passage[i] {
                continue;
            }
            if push[i].0 != 0.0 || push[i].1 != 0.0 {
                let cand_x = (self.agents[i].x + push[i].0).clamp(-250.0, 250.0);
                let cand_z = (self.agents[i].z + push[i].1).clamp(-250.0, 250.0);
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

        // Spontaneous Social-Network Street Chatting: friends, family, spouses, and coworkers stop to chat face-to-face!
        let can_chat_outdoor = |a: &NpcAgent| -> bool {
            a.inside_building.is_none()
                && a.station_idx.is_none()
                && a.haul.is_none()
                && a.cart_vendor_fixture.is_none()
                && a.chat_cooldown <= 0.0
                && matches!(a.activity, Activity::Strolling | Activity::Working)
        };
        let mut new_chats: Vec<(usize, usize, &'static str)> = Vec::new();
        let mut claimed_chat = vec![false; n_agents];
        for i in 0..n_agents {
            if claimed_chat[i] || !can_chat_outdoor(&self.agents[i]) {
                continue;
            }
            let ax = self.agents[i].x;
            let az = self.agents[i].z;
            let cx = (ax * 0.5).floor() as i32;
            let cz = (az * 0.5).floor() as i32;
            let ci = &society.citizens[self.agents[i].citizen_id];
            'search_partner: for dz_c in -2..=2 {
                for dx_c in -2..=2 {
                    if let Some(bucket) = grid.get(&(cx + dx_c, cz + dz_c)) {
                        for &j in bucket {
                            if j <= i || claimed_chat[j] {
                                continue;
                            }
                            let aj = &self.agents[j];
                            let eligible_j = can_chat_outdoor(aj)
                                || (aj.activity == Activity::Chatting && aj.inside_building.is_none() && aj.station_timer > 3.0);
                            if !eligible_j {
                                continue;
                            }
                            let d2 = (aj.x - ax).powi(2) + (aj.z - az).powi(2);
                            if d2 > 3.8 * 3.8 || d2 < 0.3 {
                                continue;
                            }
                            let cj = &society.citizens[aj.citizen_id];
                            if let Some(rel) = social_connection(ci, cj) {
                                claimed_chat[i] = true;
                                claimed_chat[j] = true;
                                new_chats.push((i, j, rel));
                                break 'search_partner;
                            }
                        }
                    }
                }
            }
        }

        for (i, j, rel) in new_chats {
            let dur = self.rng.range_f32(6.5, 11.5);
            let name_i = society.citizens[self.agents[i].citizen_id].full_name();
            let name_j = society.citizens[self.agents[j].citizen_id].full_name();
            let dx = self.agents[j].x - self.agents[i].x;
            let dz = self.agents[j].z - self.agents[i].z;
            let yaw_ij = dx.atan2(dz);
            let yaw_ji = (-dx).atan2(-dz);

            self.agents[i].activity = Activity::Chatting;
            self.agents[i].path.clear();
            self.agents[i].target_x = self.agents[i].x;
            self.agents[i].target_z = self.agents[i].z;
            self.agents[i].target_yaw = Some(yaw_ij);
            self.agents[i].yaw = yaw_ij;
            self.agents[i].station_timer = dur;
            self.agents[i].chat_partner = Some(self.agents[j].citizen_id);
            self.agents[i].task_label = format!("Chatting with {name_j} ({rel})");
            self.agents[i].mood = (self.agents[i].mood + 5.0).min(100.0);

            if self.agents[j].activity != Activity::Chatting {
                self.agents[j].activity = Activity::Chatting;
                self.agents[j].path.clear();
                self.agents[j].target_x = self.agents[j].x;
                self.agents[j].target_z = self.agents[j].z;
                self.agents[j].target_yaw = Some(yaw_ji);
                self.agents[j].yaw = yaw_ji;
                self.agents[j].station_timer = dur;
                self.agents[j].chat_partner = Some(self.agents[i].citizen_id);
                self.agents[j].task_label = format!("Chatting with {name_i} ({rel})");
                self.agents[j].mood = (self.agents[j].mood + 5.0).min(100.0);
            }

            // Share a rumor/distant fact between chatting citizens!
            let cid_i = self.agents[i].citizen_id;
            let cid_j = self.agents[j].citizen_id;
            if let Some(fact) = society.citizens[cid_i]
                .facts
                .iter()
                .find(|f| f.category == "rumor" || f.category == "distant")
                .cloned()
            {
                let already = society.citizens[cid_j]
                    .facts
                    .iter()
                    .any(|f| f.subject == fact.subject && f.category == fact.category);
                if !already && society.citizens[cid_j].facts.len() < 12 {
                    let fid = society.next_fact_id;
                    society.next_fact_id += 1;
                    let teller = society.citizens[cid_i].given_name.clone();
                    society.citizens[cid_j].facts.push(KnownFact {
                        id: fid,
                        category: fact.category,
                        subject: fact.subject,
                        text: format!("{teller} told me on the street: {}", fact.text),
                        source: "rumor".into(),
                        confidence: fact.confidence.saturating_sub(8).max(40),
                    });
                }
            }
            if let Some(news) = self.politics.on_npc_chat(cid_i, cid_j, cur_abs, self.year, society) {
                self.push_feed(news);
            }
        }

        // Sync market summary mirror
        self.market = build_market_mirror(&self.economy);
    }

    fn on_new_day(&mut self, city: &City, region: &RegionHistory, society: &mut Society) {
        // Daily wages & household evening firewood consumption
        for &cid in &society.living_ids {
            let p = society.citizens[cid].profession;
            society.citizens[cid].coin += p.daily_wage();
        }
        for b in &city.buildings {
            if b.kind == BuildingKind::House {
                self.economy.building_stocks[b.id].take("firewood", 1);
            }
        }

        // Periodic regional caravan physically restocks Bonded Warehouses every 2 days!
        if self.day_of_year >= self.caravan_day_last + 2 || self.day_of_year == 1 {
            self.caravan_day_last = self.day_of_year;
            self.economy.caravan_restock_warehouses(city);
            let neighbors: Vec<&crate::sim::stage2_region::RegionalSettlement> = region
                .settlements
                .iter()
                .filter(|s| s.id != city.settlement_id && s.ruined_year.is_none())
                .collect();
            if let Some(nb) = self.rng.choose(&neighbors) {
                self.push_feed(format!(
                    "A merchant caravan from {} arrived at North Gate, restocking the warehouses with grain, ore, timber & {}.",
                    nb.name, nb.primary_export
                ));
            }
        }

        // Advance political edicts, taxes, subsidies, skill growth & long-term citizen goals!
        let pol_events = self.politics.on_new_day(
            city,
            society,
            &mut self.economy,
            self.year,
            self.day_of_year,
            &mut self.rng,
        );
        for ev in pol_events.into_iter().take(6) {
            self.push_feed(ev);
        }
        if self.politics.is_council_day(self.day_of_year) {
            let cname = city.buildings[self.politics.council_hall_id].name.clone();
            self.push_feed(format!(
                "Council Day! The City Council convenes today at 10:30 inside {cname} to debate '{}'.",
                self.politics.pending_edict.title()
            ));
        }

        // Check weekly Tavern Inn Tabs & keep procedural mysteries posted on the Notice Board!
        let mys_events = self
            .mysteries
            .on_new_day(city, society, &self.politics, self.year, self.day_of_year, &mut self.rng);
        for ev in mys_events {
            self.push_feed(ev);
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
        let cur_abs = abs_day(self.year, self.day_of_year);

        let (rep, player_name) = if let Some(p) = self.players.get_mut(&player_id) {
            let entry = p.reputation.entry(citizen_id).or_insert(0);
            *entry = (*entry + 2).min(100);
            (*entry, p.name.clone())
        } else {
            (0, "Wayfarer".to_string())
        };

        // Record Fog-of-War Social Notebook encounter & detect any stale-intel deltas!
        let mut notebook_updates = self
            .politics
            .record_player_encounter(&player_name, citizen_id, topic, cur_abs, society);

        // Asking a worker about 'work' or 'gossip' unlocks deep lineage & succession intel for their workplace!
        if matches!(topic, "work" | "gossip") {
            if let Some(wid) = citizen.workplace_id {
                let b_ups = self
                    .politics
                    .record_building_visit(&player_name, wid, true, city, society, cur_abs);
                notebook_updates.extend(b_ups);
            }
        }

        let matching: Vec<KnownFact> = if topic == "greeting" {
            citizen.facts.iter().filter(|f| f.category == "self").cloned().collect()
        } else if matches!(topic, "ambitions" | "factions" | "gossip" | "case" | "patron") {
            Vec::new()
        } else {
            citizen.facts.iter().filter(|f| f.category == topic).cloned().collect()
        };

        if let Some(p) = self.players.get_mut(&player_id) {
            for f in &matching {
                if !p.discovered_facts.contains(&f.id) {
                    p.discovered_facts.push(f.id);
                }
            }
        }

        let rank_str = self.politics.citizen_rank(citizen_id).as_str().to_string();
        let guild_name = self.politics.citizen_guild_name(citizen_id);
        let house_name = self.politics.citizen_house_name(citizen_id);
        let council_title = self.politics.is_councilor(citizen_id).map(|s| s.title.clone());
        let goal_opt = self.politics.goals.get(&citizen_id).cloned();

        let shortage_hint = self.economy.shortages.last().map(|s| s.as_str());
        let text = match topic {
            "patron" => {
                let (speech, note_up) = self.narrative.discuss_patron(
                    &player_name,
                    citizen_id,
                    city,
                    society,
                    &self.politics,
                );
                if let Some(nu) = note_up {
                    notebook_updates.push(nu);
                }
                speech
            }
            "case" => {
                if let Some((speech, note_up)) = self.mysteries.interview_about_case(
                    &player_name,
                    citizen_id,
                    city,
                    society,
                    &self.politics,
                    self.year,
                ) {
                    if let Some(nu) = note_up {
                        notebook_updates.push(nu);
                    }
                    speech
                } else {
                    "No open mysteries on the Notice Board just now, traveler — enjoy the quiet while it lasts.".into()
                }
            }
            "ambitions" => {
                if let Some(ref g) = goal_opt {
                    let pct = g.progress.round() as u8;
                    let tone = if citizen.personality.honesty <= 30 && rep < 6 {
                        "I don't lay my plans bare to every stranger, traveler, though word gets out: "
                    } else if citizen.personality.ambition >= 70 {
                        "I have no intention of standing still in this town. "
                    } else {
                        "If you must know what keeps me going each day — "
                    };
                    format!(
                        "{tone}My foremost aim is to {} (about {pct}% of the way there). If an outsider like you can lend a hand, I won't forget it.",
                        g.title
                    )
                } else {
                    "Just hoping for a quiet season and a warm hearth, traveler.".into()
                }
            }
            "factions" => {
                let g_part = guild_name
                    .as_ref()
                    .map(|g| format!("I hold {rank_str} standing in the {g}."))
                    .unwrap_or_else(|| "I walk outside the formal guilds.".into());
                let h_part = house_name
                    .as_ref()
                    .map(|h| format!(" My blood belongs to {h}."))
                    .unwrap_or_default();
                let c_part = council_title
                    .as_ref()
                    .map(|ct| format!(" I sit on the City Council as {ct}."))
                    .unwrap_or_default();
                let days_left = self.politics.days_until_council(self.day_of_year);
                let when = if days_left == 0 {
                    "today".to_string()
                } else if days_left == 1 {
                    "tomorrow".to_string()
                } else {
                    format!("in {days_left} days")
                };
                format!(
                    "{g_part}{h_part}{c_part} The Council meets {when} at {} to debate '{}'. Civic Treasury holds {}s.",
                    city.buildings[self.politics.council_hall_id].name,
                    self.politics.pending_edict.title(),
                    self.politics.civic_treasury
                )
            }
            "gossip" => {
                let mut edges: Vec<&crate::sim::politics::RelationEdge> = self
                    .politics
                    .relations
                    .values()
                    .filter(|e| e.from == citizen_id)
                    .collect();
                edges.sort_by(|a, b| b.affinity.abs().cmp(&a.affinity.abs()));
                if edges.is_empty() {
                    "I mostly keep to myself these days, traveler. Try the tavern if you want sharper tongues.".into()
                } else {
                    let lines: Vec<String> = edges
                        .into_iter()
                        .take(3)
                        .map(|e| {
                            let other = society.citizens[e.to].full_name();
                            if e.affinity >= 40 {
                                format!("I think well of {other} ({}, affinity {:+}) — {}.", e.kind.as_str(), e.affinity, e.note)
                            } else if e.affinity <= -20 {
                                format!("Between us, there is no love lost with {other} ({}, affinity {:+}) — {}.", e.kind.as_str(), e.affinity, e.note)
                            } else {
                                format!("I deal with {other} ({}, trust {}/100, respect {}/100).", e.kind.as_str(), e.trust, e.respect)
                            }
                        })
                        .collect();
                    lines.join(" ")
                }
            }
            _ => {
                let mut base = self.phraser.phrase(
                    citizen,
                    &agent.task_label,
                    topic,
                    &matching,
                    rep,
                    &city.name,
                    agent.mood,
                    shortage_hint,
                );
                if topic == "work" {
                    if let Some(wid) = citizen.workplace_id {
                        let bname = &city.buildings[wid].name;
                        if let Some(&owner_id) = self.politics.shop_owners.get(&wid) {
                            let oname = society.citizens[owner_id].full_name();
                            if let Some(ev) = self.politics.evaluate_succession(wid, city, society) {
                                if ev.contested {
                                    let rname = ev.runner_up_name.as_deref().unwrap_or("a rival");
                                    base.push_str(&format!(
                                        " Master {oname} runs {bname}, though folks whisper about the succession — {} ({}) leads {} in the master's eyes.",
                                        ev.heir_name, ev.heir_reason, rname
                                    ));
                                } else {
                                    base.push_str(&format!(
                                        " Master {oname} runs {bname}, and {} ({}) is expected to take over one day.",
                                        ev.heir_name, ev.heir_reason
                                    ));
                                }
                            }
                        }
                    }
                }
                base
            }
        };

        // Check for goal-linked Favor Offer or Deliverable Favors for this speaker!
        let (has_active_from_patron, deliverable_favors) = self
            .politics
            .notebooks
            .get(&player_name)
            .map(|nb| {
                let has = nb.favors.iter().any(|f| !f.completed && f.patron_id == citizen_id);
                let deliv: Vec<ActiveFavor> = nb
                    .favors
                    .iter()
                    .filter(|f| !f.completed && f.target_citizen == Some(citizen_id))
                    .cloned()
                    .collect();
                (has, deliv)
            })
            .unwrap_or((false, Vec::new()));

        let favor_offer = if !has_active_from_patron && deliverable_favors.is_empty() {
            self.politics.build_favor_offer(citizen_id, city, society, cur_abs)
        } else {
            None
        };

        // Only reveal goal title in the speaker header once the player has actually learned it (Fog-of-War!)
        let (revealed_goal_title, revealed_goal_progress) = self
            .politics
            .notebooks
            .get(&player_name)
            .and_then(|nb| nb.citizens.get(&citizen_id))
            .map(|ki| (ki.observed_goal_title.clone(), ki.observed_goal_progress))
            .unwrap_or((None, None));

        // Pull live real inventory from the NPC's Street Food Cart OR Workplace Shop!
        let mut shop_goods: Vec<(String, String, i32, i32)> = Vec::new();
        let mut trade_building_id = None;
        let mut trade_cart_id = None;
        let can_trade = agent.cart_vendor_fixture.is_some()
            || matches!(
                citizen.profession,
                Profession::Merchant
                    | Profession::Baker
                    | Profession::Tavernkeeper
                    | Profession::Apothecary
                    | Profession::Blacksmith
                    | Profession::Weaver
                    | Profession::Carpenter
                    | Profession::Farmer
            );

        if let Some(fid) = agent.cart_vendor_fixture {
            trade_cart_id = Some(fid);
            if let Some(cs) = self.economy.cart_stocks.get(&fid) {
                for (gid, &qty) in &cs.items {
                    if qty > 0 {
                        let name = good_def(gid).map(|d| d.name).unwrap_or(gid.as_str());
                        shop_goods.push((gid.clone(), name.to_string(), self.economy.dynamic_price(gid), qty));
                    }
                }
            }
        } else if can_trade {
            if let Some(wid) = citizen.workplace_id {
                trade_building_id = Some(wid);
                for (gid, &qty) in &self.economy.building_stocks[wid].items {
                    if qty > 0 {
                        let name = good_def(gid).map(|d| d.name).unwrap_or(gid.as_str());
                        shop_goods.push((gid.clone(), name.to_string(), self.economy.dynamic_price(gid), qty));
                    }
                }
            }
        }
        shop_goods.sort_by(|a, b| a.0.cmp(&b.0));

        let confront_cases: Vec<(u32, String, i32, bool)> = self
            .mysteries
            .cases
            .iter()
            .filter(|c| c.status == CaseStatus::Open && (c.confessed || c.clues.iter().any(|cl| !cl.discovered_by.is_empty())))
            .map(|c| (c.id, c.title.clone(), c.hush_bribe_coin, c.confessed))
            .collect();

        // Build Ask Directions targets (Home Inn + Open Case Crime Scenes + Known Suspect Residences + Key Civic Halls)
        let wf_lodg = self.mysteries.wayfarer_mut_city(&player_name, cur_abs, city).active_lodging_id();
        let mut direction_targets: Vec<(usize, String)> = Vec::new();
        if let Some(hid) = wf_lodg {
            direction_targets.push((hid, format!("My Lodging ({})", city.buildings[hid].name)));
        }
        if self.narrative.current_act() >= 2 && !direction_targets.iter().any(|(id, _)| *id == self.narrative.act2_building_id) {
            direction_targets.push((
                self.narrative.act2_building_id,
                format!("Grand Lead: {}", self.narrative.act2_building_name),
            ));
        }
        if self.narrative.current_act() >= 3 && !direction_targets.iter().any(|(id, _)| *id == self.narrative.act3_building_id) {
            direction_targets.push((
                self.narrative.act3_building_id,
                format!("Grand Lead: {}", self.narrative.act3_building_name),
            ));
        }
        for c in &self.mysteries.cases {
            if c.status == CaseStatus::Open && !direction_targets.iter().any(|(id, _)| *id == c.crime_scene_id) {
                direction_targets.push((c.crime_scene_id, format!("Case Scene: {}", city.buildings[c.crime_scene_id].name)));
            }
        }
        // Diegetic Address Wayfinding: prioritize Archive-pinned / clue-named suspects FIRST, then recent notebook citizens!
        if let Some(nb) = self.politics.notebooks.get(&player_name) {
            let mut pinned: Vec<&crate::sim::politics::KnownCitizenIntel> = nb.citizens.values().collect();
            let is_priority = |ki: &crate::sim::politics::KnownCitizenIntel| -> bool {
                ki.player_note.contains("Pinned")
                    || ki.player_note.contains("Hidden Stash")
                    || ki.player_note.contains("hidden stash")
                    || ki.player_note.contains("Runner-Up")
                    || !ki.player_note.is_empty()
            };
            pinned.sort_by(|a, b| {
                is_priority(b)
                    .cmp(&is_priority(a))
                    .then_with(|| b.last_observed_day.cmp(&a.last_observed_day))
                    .then_with(|| b.citizen_id.cmp(&a.citizen_id))
            });
            let mut addr_added = 0usize;
            for ki in pinned {
                if addr_added >= 14 {
                    break;
                }
                if let Some(ct) = society.citizens.get(ki.citizen_id) {
                    let hbid = ct.home_id;
                    if !direction_targets.iter().any(|(id, _)| *id == hbid) {
                        direction_targets.push((
                            hbid,
                            format!("Address: {} ({})", city.buildings[hbid].name, ct.full_name()),
                        ));
                        addr_added += 1;
                    }
                }
            }
        }
        for kind in [BuildingKind::Keep, BuildingKind::GuildHall, BuildingKind::Archive, BuildingKind::MarketHall, BuildingKind::Guardhouse, BuildingKind::Bakery, BuildingKind::Smithy] {
            if let Some(b) = city.buildings.iter().find(|b| b.kind == kind) {
                if !direction_targets.iter().any(|(id, _)| *id == b.id) {
                    direction_targets.push((b.id, b.name.clone()));
                }
            }
        }

        let (lodging_tavern_id, lodging_tavern_name, is_home_inn) = if citizen.profession == Profession::Tavernkeeper {
            if let Some(wid) = citizen.workplace_id {
                (Some(wid), Some(city.buildings[wid].name.clone()), wf_lodg == Some(wid))
            } else {
                (None, None, false)
            }
        } else {
            (None, None, false)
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
            can_trade: !shop_goods.is_empty(),
            trade_building_id,
            trade_cart_id,
            shop_goods,
            hunger: agent.hunger,
            energy: agent.energy,
            mood: agent.mood,
            coin: citizen.coin,
            carried_item: agent.carried_item.clone(),
            satchel: agent.satchel.clone(),
            rank: rank_str,
            guild_name,
            house_name,
            council_title,
            goal_title: revealed_goal_title,
            goal_progress: revealed_goal_progress,
            favor_offer,
            deliverable_favors,
            notebook_updates,
            confront_cases,
            lodging_tavern_id,
            lodging_tavern_name,
            is_home_inn,
            direction_targets,
        })
    }

    pub fn ask_directions_for_player(
        &mut self,
        player_id: u64,
        citizen_id: usize,
        target_bid: usize,
        city: &City,
        society: &Society,
    ) -> Option<DialoguePayload> {
        let mut dlg = self.talk_to_npc(player_id, citizen_id, "directions", city, society)?;
        let (sx, sz) = self
            .agents
            .iter()
            .find(|a| a.citizen_id == citizen_id)
            .map(|a| (a.x, a.z))
            .unwrap_or((0.0, 0.0));
        let pname = self
            .players
            .get(&player_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Wayfarer".into());
        let cur_abs = abs_day(self.year, self.day_of_year);
        self.mysteries.hear_of_building(&pname, target_bid, cur_abs, city);
        dlg.text = build_landmark_directions(sx, sz, target_bid, city);
        if let Some(b) = city.buildings.get(target_bid) {
            dlg.notebook_updates.push(format!("Pinned '{}' ({}) on your Parchment Map", b.name, b.street_name));
        }
        Some(dlg)
    }

    pub fn set_player_sneak(&mut self, player_id: u64, sneaking: bool) {
        if let Some(p) = self.players.get_mut(&player_id) {
            p.sneaking = sneaking;
        }
    }

    pub fn inspect_clue_for_player(&mut self, player_id: u64, clue_id: u32, society: &Society) -> Result<String, String> {
        let pname = self
            .players
            .get(&player_id)
            .map(|p| p.name.clone())
            .ok_or_else(|| "Unknown player".to_string())?;
        let cur_abs = abs_day(self.year, self.day_of_year);
        if GrandNarrative::is_grand_clue_id(clue_id) {
            let (solved, writ) = self
                .mysteries
                .wayfarers
                .get(&pname)
                .map(|w| (w.cases_solved, w.writ_standing))
                .unwrap_or((0, 10));
            let (title, body, auto_pins) = self.narrative.inspect_grand_clue(&pname, clue_id, solved, writ)?;
            for cid in auto_pins {
                self.politics.pin_citizen_record(&pname, cid, cur_abs, "Named in Grand Conspiracy Signet Cache", society);
            }
            self.push_feed(format!("Grand Mystery Discovery: {pname} uncovered '{title}'! Check [J] → Grand Mystery."));
            return Ok(format!("GRAND MYSTERY — {title}: {body}"));
        }
        let (_case_id, title, deduction, named_culprit) = self.mysteries.inspect_clue(&pname, clue_id)?;
        if let Some(cid) = named_culprit {
            self.politics.pin_citizen_record(&pname, cid, cur_abs, "Named in hidden stash evidence", society);
        }
        Ok(format!("Evidence Found — {title}: {deduction}"))
    }

    /// Physical Home Inn requirement: player must be inside or right outside their Home Inn (or Cottage) to pay tab!
    pub fn pay_inn_tab_for_player(&mut self, player_id: u64, city: &City) -> Result<String, String> {
        let cur_abs = abs_day(self.year, self.day_of_year);
        let p = self.players.get_mut(&player_id).ok_or_else(|| "Unknown player".to_string())?;
        let pname = p.name.clone();
        let (px, pz) = (p.x, p.z);
        let wf_lodg = self.mysteries.wayfarer_mut_city(&pname, cur_abs, city).active_lodging_id();
        if let Some(lid) = wf_lodg {
            let b = &city.buildings[lid];
            let near = b.contains_world(px, pz) || ((b.door_x - px).powi(2) + (b.door_z - pz).powi(2)).sqrt() <= 11.5;
            if !near {
                return Err(format!(
                    "Walk to your Home Inn — {} on {} ({}) — to settle your lodging tab with the Innkeeper!",
                    b.name, b.street_name, b.district
                ));
            }
        }
        self.mysteries.pay_inn_tab(&pname, cur_abs, &mut p.coin)
    }

    /// Physical Home Inn requirement: player must be inside their Home Inn or Citizen's Writ Cottage to rest!
    pub fn rest_at_inn_for_player(&mut self, player_id: u64, city: &City) -> Result<String, String> {
        let cur_abs = abs_day(self.year, self.day_of_year);
        let p = self.players.get_mut(&player_id).ok_or_else(|| "Unknown player".to_string())?;
        let pname = p.name.clone();
        let (px, pz) = (p.x, p.z);
        let wf = self.mysteries.wayfarer_mut_city(&pname, cur_abs, city);
        let mut place_name = "your rented bed".to_string();
        if let Some(lid) = wf.active_lodging_id() {
            let b = &city.buildings[lid];
            place_name = if b.kind == BuildingKind::Tavern && b.floors >= 2 {
                format!("your upstairs rented bed (Room 1) at {}", b.name)
            } else {
                format!("your rented bed at {}", b.name)
            };
            let near = b.contains_world(px, pz) || ((b.door_x - px).powi(2) + (b.door_z - pz).powi(2)).sqrt() <= 10.0;
            if !near {
                return Err(format!(
                    "You must return to {} on {} to rest in your rented bed!",
                    b.name, b.street_name
                ));
            }
        }
        if wf.sleeping_rough {
            return Err("Your Tavern lodging tab is overdue! Settle your tab with the Innkeeper before resting.".into());
        }
        p.stamina = 100.0;
        Ok(format!("Rested warmly in {place_name} (Stamina restored to 100%)."))
    }

    pub fn transfer_lodging_for_player(&mut self, player_id: u64, tavern_bid: usize, city: &City) -> Result<String, String> {
        let cur_abs = abs_day(self.year, self.day_of_year);
        let pname = self
            .players
            .get(&player_id)
            .map(|p| p.name.clone())
            .ok_or_else(|| "Unknown player".to_string())?;
        self.mysteries.transfer_lodging(&pname, tavern_bid, cur_abs, city)
    }

    pub fn confront_suspect_for_player(
        &mut self,
        player_id: u64,
        case_id: u32,
        suspect_id: usize,
        action: &str,
        city: &City,
        society: &mut Society,
    ) -> Result<String, String> {
        let pname = self
            .players
            .get(&player_id)
            .map(|p| p.name.clone())
            .ok_or_else(|| "Unknown player".to_string())?;
        let cur_abs = abs_day(self.year, self.day_of_year);
        let (msg, coin_d, stam_d, feed_opt) = self.mysteries.confront_suspect(
            &pname,
            case_id,
            suspect_id,
            action,
            city,
            society,
            &mut self.politics,
            self.year,
            cur_abs,
            &mut self.rng,
        )?;
        if let Some(p) = self.players.get_mut(&player_id) {
            p.coin = (p.coin + coin_d).max(0);
            p.stamina = (p.stamina + stam_d).clamp(5.0, 100.0);
        }
        if let Some(ev) = feed_opt {
            self.push_feed(ev);
        }
        if action == "hush_money" {
            let ctitle = self
                .mysteries
                .cases
                .iter()
                .find(|c| c.id == case_id)
                .map(|c| c.title.clone())
                .unwrap_or_else(|| "a buried case".into());
            if let Some(lead) = self.narrative.on_routine_case_completed(&pname, &ctitle) {
                self.push_feed(lead);
            }
        }
        Ok(msg)
    }

    pub fn file_accusation_for_player(
        &mut self,
        player_id: u64,
        case_id: u32,
        suspect_id: usize,
        motive: &str,
        city: &City,
        society: &mut Society,
    ) -> Result<String, String> {
        let pname = self
            .players
            .get(&player_id)
            .map(|p| p.name.clone())
            .ok_or_else(|| "Unknown player".to_string())?;
        let cur_abs = abs_day(self.year, self.day_of_year);
        let case_title = self
            .mysteries
            .cases
            .iter()
            .find(|c| c.id == case_id)
            .map(|c| c.title.clone())
            .unwrap_or_else(|| format!("Case #{case_id}"));
        let (correct, mut msg, coin_d, contributors, feed_opt) = self.mysteries.file_accusation(
            &pname,
            case_id,
            suspect_id,
            motive,
            city,
            society,
            &mut self.politics,
            &mut self.economy,
            self.year,
            cur_abs,
            &mut self.rng,
        )?;
        if correct {
            // Award coin to ALL online co-op contributors!
            for p in self.players.values_mut() {
                if contributors.contains(&p.name) {
                    p.coin += coin_d;
                }
            }
            if let Some(lead) = self.narrative.on_routine_case_completed(&pname, &case_title) {
                self.push_feed(lead.clone());
                msg.push_str(&format!(" — {lead}"));
            }
        } else if let Some(p) = self.players.get_mut(&player_id) {
            p.coin = (p.coin + coin_d).max(0);
        }
        if let Some(ev) = feed_opt {
            self.push_feed(ev);
        }
        Ok(msg)
    }

    pub fn resolve_conspiracy_for_player(
        &mut self,
        player_id: u64,
        mastermind_id: usize,
        accomplice_id: Option<usize>,
        archetype_key: &str,
        ending_key: &str,
        city: &City,
        society: &mut Society,
    ) -> Result<(bool, String), String> {
        let pname = self
            .players
            .get(&player_id)
            .map(|p| p.name.clone())
            .ok_or_else(|| "Unknown player".to_string())?;
        let cur_abs = abs_day(self.year, self.day_of_year);
        let (won, msg, coin_d, feed_opt) = self.narrative.resolve_conspiracy(
            &pname,
            mastermind_id,
            accomplice_id,
            archetype_key,
            ending_key,
            city,
            society,
            &mut self.politics,
            &mut self.mysteries,
            self.year,
            self.day_of_year,
            cur_abs,
        )?;
        if won {
            for p in self.players.values_mut() {
                if self.narrative.contributors.contains(&p.name) || p.id == player_id {
                    p.coin += coin_d;
                }
            }
        } else if let Some(p) = self.players.get_mut(&player_id) {
            p.coin = (p.coin + coin_d).max(0);
        }
        if let Some(ev) = feed_opt {
            self.push_feed(ev);
        }
        Ok((won, msg))
    }

    pub fn accept_favor_for_player(&mut self, player_id: u64, citizen_id: usize, city: &City, society: &Society) -> Result<String, String> {
        let pname = self
            .players
            .get(&player_id)
            .map(|p| p.name.clone())
            .ok_or_else(|| "Unknown player".to_string())?;
        let cur_abs = abs_day(self.year, self.day_of_year);
        let f = self.politics.accept_favor(&pname, citizen_id, city, society, cur_abs)?;
        Ok(format!("Accepted favor: {} (Reward: {}s + faction standing).", f.title, f.reward_coin))
    }

    pub fn complete_favor_for_player(&mut self, player_id: u64, favor_id: u32, society: &mut Society) -> Result<String, String> {
        let pname = self
            .players
            .get(&player_id)
            .map(|p| p.name.clone())
            .ok_or_else(|| "Unknown player".to_string())?;
        let cur_abs = abs_day(self.year, self.day_of_year);

        // If the favor requires supplying goods, check & deduct from player's satchel first!
        let req_good = self
            .politics
            .notebooks
            .get(&pname)
            .and_then(|nb| nb.favors.iter().find(|f| f.id == favor_id && !f.completed))
            .and_then(|f| f.good_id.clone().map(|g| (g, f.good_qty)));
        if let Some((gid, qty)) = req_good {
            let p = self.players.get_mut(&player_id).ok_or_else(|| "Unknown player".to_string())?;
            let have = p.inventory.iter().find(|(k, _)| k == &gid).map(|(_, q)| *q).unwrap_or(0);
            if have < qty {
                return Err(format!("Need {qty}× {gid} in your satchel (you have {have})."));
            }
            if let Some(slot) = p.inventory.iter_mut().find(|(k, _)| k == &gid) {
                slot.1 -= qty;
            }
            p.inventory.retain(|(_, q)| *q > 0);
        }

        let (fav, chronicle) = self.politics.complete_favor(&pname, favor_id, cur_abs, self.year, society)?;
        if let Some(p) = self.players.get_mut(&player_id) {
            p.coin += fav.reward_coin;
            *p.reputation.entry(fav.patron_id).or_insert(0) += 10;
        }
        if let Some(ev) = chronicle {
            self.push_feed(ev);
        }
        Ok(format!("Favor completed: '{}' (+{}s & Guild/House standing)!", fav.title, fav.reward_coin))
    }

    pub fn lobby_council_for_player(&mut self, player_id: u64, edict_str: &str, support: bool) -> Result<String, String> {
        let edict = EdictKind::from_id_str(edict_str).ok_or_else(|| "Unknown civic edict".to_string())?;
        let p = self.players.get_mut(&player_id).ok_or_else(|| "Unknown player".to_string())?;
        if p.coin < 8 {
            return Err("Filing a Council petition costs 8s (civic clerk's fee).".into());
        }
        p.coin -= 8;
        let pname = p.name.clone();
        let msg = self.politics.lobby_edict(&pname, edict, support);
        self.politics.civic_treasury += 8;
        self.push_feed(format!("{pname} filed a petition regarding '{}'.", edict.title()));
        Ok(msg)
    }

    pub fn buy_good(&mut self, player_id: u64, good_id: &str, building_id: Option<usize>, cart_id: Option<usize>) -> Result<String, String> {
        let def = good_def(good_id).ok_or_else(|| "Item not sold here".to_string())?;
        let price = self.economy.dynamic_price(good_id);
        let p_coin = self
            .players
            .get(&player_id)
            .map(|p| p.coin)
            .ok_or_else(|| "Unknown player".to_string())?;
        if p_coin < price {
            return Err(format!("Need {price} silver (you have {p_coin})."));
        }

        // Deduct from the exact real Food Cart or Shop Building stock (or fallback to any stocked shop)
        let taken = if let Some(cid) = cart_id {
            if let Some(cs) = self.economy.cart_stocks.get_mut(&cid) {
                let t = cs.take(good_id, 1);
                if t > 0 {
                    cs.coin += price;
                }
                t
            } else {
                0
            }
        } else if let Some(bid) = building_id {
            if let Some(st) = self.economy.building_stocks.get_mut(bid) {
                let t = st.take(good_id, 1);
                if t > 0 {
                    st.coin += price;
                }
                t
            } else {
                0
            }
        } else {
            let mut t = 0;
            for st in &mut self.economy.building_stocks {
                if st.take(good_id, 1) > 0 {
                    st.coin += price;
                    t = 1;
                    break;
                }
            }
            t
        };

        if taken == 0 {
            return Err(format!("{} is currently out of stock here.", def.name));
        }

        let p = self.players.get_mut(&player_id).unwrap();
        p.coin -= price;
        if let Some(slot) = p.inventory.iter_mut().find(|(k, _)| k == good_id) {
            slot.1 += 1;
        } else {
            p.inventory.push((good_id.to_string(), 1));
        }
        self.market = build_market_mirror(&self.economy);
        Ok(format!("Bought {} for {} silver.", def.name, price))
    }

    pub fn eat_good(&mut self, player_id: u64, good_id: &str) -> Result<String, String> {
        let def = good_def(good_id).ok_or_else(|| "Unknown item".to_string())?;
        if def.nutrition <= 0.0 {
            return Err(format!("{} is not edible.", def.name));
        }
        let p = self.players.get_mut(&player_id).ok_or_else(|| "Unknown player".to_string())?;
        let slot = p
            .inventory
            .iter_mut()
            .find(|(k, qty)| k == good_id && *qty > 0)
            .ok_or_else(|| format!("You have no {} left.", def.name))?;
        slot.1 -= 1;
        p.inventory.retain(|(_, qty)| *qty > 0);
        p.hunger = (p.hunger - def.nutrition).max(0.0);
        p.stamina = (p.stamina + 25.0).min(100.0);
        Ok(format!("Ate {} (hunger now {:.0}%).", def.name, p.hunger))
    }

    pub fn snapshot_json(&self, society: &Society) -> Json {
        let mut root = Json::obj();
        root.push_kv("type", Json::str("live_tick"));
        root.push_kv("clock", Json::str(self.formatted_clock()));
        root.push_kv("minute_of_day", f32_round(self.minute_of_day, 10.0));
        root.push_kv("time_scale", f32_round(self.time_scale, 10.0));

        // Compact flat NPC array: [id, x, y, z, yaw, r, g, b, name, profession, task_label, inside_bldg, is_working, carried_item, age]
        let mut npcs = Vec::with_capacity(self.agents.len());
        for a in &self.agents {
            let c = &society.citizens[a.citizen_id];
            let inside_id = match a.inside_building {
                Some(bid) => bid as i64,
                None => -1,
            };
            let is_working = matches!(
                a.activity,
                Activity::Working
                    | Activity::TavernSocializing
                    | Activity::Schooling
                    | Activity::FamilyDinner
                    | Activity::Chatting
                    | Activity::CouncilSession
                    | Activity::Lobbying
                    | Activity::Courting
            );
            let carried = a.carried_item.as_deref().unwrap_or("");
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
                Json::str(carried),
                Json::Int(c.age(self.year) as i64),
            ]));
        }
        root.push_kv("npcs", Json::arr(npcs));

        let cur_abs = abs_day(self.year, self.day_of_year);
        let players_j: Vec<Json> = self.players.values().map(|p| {
            let wf_def = crate::sim::mysteries::WayfarerStatus::new(cur_abs);
            let wf = self.mysteries.wayfarers.get(&p.name).unwrap_or(&wf_def);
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
            o.push_kv("sneaking", Json::Bool(p.sneaking));
            o.push_kv("trespassing", Json::Bool(p.trespassing));
            o.push_kv("suspicion", f32_round(p.suspicion, 10.0));
            o.push_kv("writ_tier", Json::str(wf.writ_tier()));
            o.push_kv("writ_standing", Json::Int(wf.writ_standing as i64));
            o.push_kv("weekly_tab", Json::Int(wf.weekly_inn_tab() as i64));
            o.push_kv("days_until_tab", Json::Int(wf.inn_paid_until_abs_day.saturating_sub(cur_abs) as i64));
            o.push_kv("sleeping_rough", Json::Bool(wf.sleeping_rough));
            o.push_kv("home_inn_id", wf.active_lodging_id().map(|id| Json::Int(id as i64)).unwrap_or(Json::Null));
            o.push_kv("discovered_buildings", Json::arr(wf.discovered_buildings.iter().map(|&id| Json::Int(id as i64)).collect()));
            o.push_kv("heard_buildings", Json::arr(wf.heard_buildings.iter().map(|&id| Json::Int(id as i64)).collect()));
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
        root.push_kv("open_cases_count", Json::Int(self.mysteries.open_cases_count() as i64));
        let (max_solved, max_writ) = self
            .mysteries
            .wayfarers
            .values()
            .fold((0u32, 10i32), |(ms, mw), wf| (ms.max(wf.cases_solved), mw.max(wf.writ_standing)));
        let mut all_clues = match self.mysteries.active_clues_3d_json() {
            Json::Arr(v) => v,
            _ => Vec::new(),
        };
        all_clues.extend(self.narrative.active_clues_3d_json(max_solved, max_writ));
        root.push_kv("clues", Json::arr(all_clues));

        let mut nar = Json::obj();
        nar.push_kv("act", Json::Int(self.narrative.current_act() as i64));
        nar.push_kv("act_label", Json::str(self.narrative.act_label()));
        nar.push_kv("objective", Json::str(self.narrative.current_objective_text()));
        nar.push_kv("patron_name", Json::str(&self.narrative.patron_name));
        nar.push_kv("sigil_name", Json::str(&self.narrative.sigil_name));
        nar.push_kv("can_reckon", Json::Bool(self.narrative.can_attempt_reckoning()));
        nar.push_kv("resolved", Json::Bool(self.narrative.resolution.is_some()));
        root.push_kv("narrative", nar);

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

fn build_market_mirror(econ: &CityEconomy) -> Vec<MarketGood> {
    crate::sim::economy::GOODS
        .iter()
        .map(|g| MarketGood {
            id: g.id.to_string(),
            name: g.name.to_string(),
            stock: econ.total_city_qty(g.id),
            price: econ.dynamic_price(g.id),
            nutrition: g.nutrition,
        })
        .collect()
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
        o.push_kv("trade_building_id", match self.trade_building_id {
            Some(id) => Json::Int(id as i64),
            None => Json::Null,
        });
        o.push_kv("trade_cart_id", match self.trade_cart_id {
            Some(id) => Json::Int(id as i64),
            None => Json::Null,
        });
        o.push_kv("hunger", f32_round(self.hunger, 10.0));
        o.push_kv("energy", f32_round(self.energy, 10.0));
        o.push_kv("mood", f32_round(self.mood, 10.0));
        o.push_kv("coin", Json::Int(self.coin as i64));
        o.push_kv("carried_item", match self.carried_item {
            Some(ref s) => Json::str(s),
            None => Json::Null,
        });
        o.push_kv("satchel", Json::arr(self.satchel.iter().map(|(k, q)| {
            let mut so = Json::obj();
            so.push_kv("id", Json::str(k));
            so.push_kv("name", Json::str(good_def(k).map(|d| d.name).unwrap_or(k.as_str())));
            so.push_kv("qty", Json::Int(*q as i64));
            so
        }).collect()));
        o.push_kv("shop_goods", Json::arr(self.shop_goods.iter().map(|(id, name, price, qty)| {
            let mut g = Json::obj();
            g.push_kv("id", Json::str(id));
            g.push_kv("name", Json::str(name));
            g.push_kv("price", Json::Int(*price as i64));
            g.push_kv("qty", Json::Int(*qty as i64));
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
        o.push_kv("rank", Json::str(&self.rank));
        o.push_kv("guild_name", self.guild_name.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
        o.push_kv("house_name", self.house_name.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
        o.push_kv("council_title", self.council_title.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
        o.push_kv("goal_title", self.goal_title.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
        o.push_kv("goal_progress", self.goal_progress.map(|p| Json::Int(p as i64)).unwrap_or(Json::Null));
        o.push_kv("notebook_updates", Json::arr(self.notebook_updates.iter().map(|s| Json::str(s)).collect()));

        let encode_favor = |f: &ActiveFavor| -> Json {
            let mut fo = Json::obj();
            fo.push_kv("id", Json::Int(f.id as i64));
            fo.push_kv("patron_id", Json::Int(f.patron_id as i64));
            fo.push_kv("kind", Json::str(f.kind.as_str()));
            fo.push_kv("title", Json::str(&f.title));
            fo.push_kv("description", Json::str(&f.description));
            fo.push_kv("reward_coin", Json::Int(f.reward_coin as i64));
            fo.push_kv("good_id", f.good_id.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
            fo.push_kv("good_qty", Json::Int(f.good_qty as i64));
            fo
        };
        o.push_kv("favor_offer", self.favor_offer.as_ref().map(encode_favor).unwrap_or(Json::Null));
        o.push_kv("deliverable_favors", Json::arr(self.deliverable_favors.iter().map(encode_favor).collect()));
        o.push_kv("confront_cases", Json::arr(self.confront_cases.iter().map(|(cid, title, bribe, conf)| {
            let mut co = Json::obj();
            co.push_kv("case_id", Json::Int(*cid as i64));
            co.push_kv("title", Json::str(title));
            co.push_kv("hush_bribe", Json::Int(*bribe as i64));
            co.push_kv("confessed", Json::Bool(*conf));
            co
        }).collect()));
        o.push_kv("lodging_tavern_id", self.lodging_tavern_id.map(|id| Json::Int(id as i64)).unwrap_or(Json::Null));
        o.push_kv("lodging_tavern_name", self.lodging_tavern_name.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
        o.push_kv("is_home_inn", Json::Bool(self.is_home_inn));
        o.push_kv("direction_targets", Json::arr(self.direction_targets.iter().map(|(bid, lbl)| {
            let mut dt = Json::obj();
            dt.push_kv("building_id", Json::Int(*bid as i64));
            dt.push_kv("label", Json::str(lbl));
            dt
        }).collect()));
        o
    }
}

fn social_connection(a: &Citizen, b: &Citizen) -> Option<&'static str> {
    if a.rivals.contains(&b.id) {
        return None;
    }
    if a.spouse_id == Some(b.id) {
        return Some("spouse");
    }
    if a.children.contains(&b.id) || b.children.contains(&a.id) {
        return Some("family");
    }
    if a.friends.contains(&b.id) {
        return Some("friend");
    }
    if a.surname == b.surname {
        return Some("kin");
    }
    if a.workplace_id.is_some() && a.workplace_id == b.workplace_id {
        return Some("coworker");
    }
    None
}

fn pick_errand_building<'a>(city: &'a City, exclude_bid: usize, rng: &mut Rng) -> &'a crate::sim::stage3_city::Building {
    let hubs: Vec<&crate::sim::stage3_city::Building> = city
        .buildings
        .iter()
        .filter(|b| {
            b.id != exclude_bid
                && matches!(
                    b.kind,
                    BuildingKind::MarketHall
                        | BuildingKind::Warehouse
                        | BuildingKind::GuildHall
                        | BuildingKind::Archive
                        | BuildingKind::Bakery
                        | BuildingKind::Tavern
                        | BuildingKind::Keep
                )
        })
        .collect();
    if let Some(&b) = rng.choose(&hubs) {
        b
    } else {
        &city.buildings[0]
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

        let buy_res = live.buy_good(1, "bread", None, None);
        assert!(buy_res.is_ok());
        let eat_res = live.eat_good(1, "bread");
        assert!(eat_res.is_ok());

        // Verify exclusive workplace station reservations (station_idx < 100)
        let mut seen_stations = std::collections::HashSet::new();
        for a in &live.agents {
            if let (Some(bid), Some(si)) = (a.target_building, a.station_idx) {
                if si < 100 {
                    assert!(
                        seen_stations.insert((bid, si)),
                        "duplicate workstation reservation at building {bid} station {si}"
                    );
                }
            }
        }
        for b in &city.buildings {
            if b.kind.is_workplace() && !b.kind.is_residence() {
                // Count assigned craft workers (station_idx < 100); transient delivery/shopping visitors use slots >= 200
                let craft_workers = live
                    .agents
                    .iter()
                    .filter(|a| a.inside_building == Some(b.id) && a.station_idx.map(|s| s < 100).unwrap_or(false))
                    .count();
                assert!(
                    craft_workers <= b.workstations.len().max(1),
                    "workplace {} overcrowded: {} craft workers for {} stations",
                    b.name,
                    craft_workers,
                    b.workstations.len()
                );
            }
        }

        // Tick across midday lunch & verify economy tracks real meals, carts, and deliveries
        live.minute_of_day = 11.5 * 60.0;
        live.time_scale = 3.0;
        for _ in 0..90 {
            live.tick(0.5, &city, &region, &mut society);
        }
        let econ_j = live.economy_json(&city);
        assert!(econ_j.get("goods").is_some());
        assert!(econ_j.get("food_carts").is_some());
        assert!(live.economy.total_meals_eaten > 0, "expected citizens to eat lunch");
        let max_hits = live.agents.iter().map(|a| a.blocked_hits).max().unwrap_or(0);
        assert!(max_hits <= 4, "an NPC repeatedly hit obstacles ({max_hits} times)");
    }

    #[test]
    fn midnight_streets_are_quiet_with_guards_and_night_strolls() {
        let planet = Planet::generate(1010, 4);
        let region = RegionHistory::generate(&planet, 0);
        let city = City::generate(&region, region.flagship_settlement_id);
        let mut society = Society::generate(&planet, &region, &city);
        let mut live = LiveWorld::new(&city, &society);

        live.add_player(1, "NightOwl".into(), &city);
        live.minute_of_day = 23.0 * 60.0 + 30.0;
        live.time_scale = 2.0;
        for _ in 0..180 {
            live.tick(0.5, &city, &region, &mut society);
        }

        let total = live.agents.len();
        let indoors = live.agents.iter().filter(|a| a.inside_building.is_some()).count();
        let errands_at_night = live
            .agents
            .iter()
            .filter(|a| a.task_label.starts_with("Running errands"))
            .count();
        let night_guards = live
            .agents
            .iter()
            .filter(|a| a.activity == Activity::Patrolling)
            .count();
        let night_strollers = live
            .agents
            .iter()
            .filter(|a| a.activity == Activity::Strolling)
            .count();

        assert_eq!(errands_at_night, 0, "nobody should be running errands at midnight!");
        assert!(indoors * 100 / total >= 82, "expected >=82% indoors at midnight, got {indoors}/{total}");
        assert!(night_guards >= 2, "expected Night Watch guards patrolling at midnight");
        assert!(night_strollers <= 25, "too many night strollers ({night_strollers})");
    }

    #[test]
    fn evening_family_dinners_gather_households_and_consume_pantry() {
        let planet = Planet::generate(1010, 4);
        let region = RegionHistory::generate(&planet, 0);
        let city = City::generate(&region, region.flagship_settlement_id);
        let mut society = Society::generate(&planet, &region, &city);
        let mut live = LiveWorld::new(&city, &society);

        live.add_player(1, "DinnerObserver".into(), &city);
        live.minute_of_day = 18.0 * 60.0;
        live.time_scale = 3.0;
        for _ in 0..140 {
            live.tick(0.5, &city, &region, &mut society);
        }
        assert!(
            live.economy.total_family_dinners > 20,
            "expected families to share dinner from home pantries, got {}",
            live.economy.total_family_dinners
        );
    }

    #[test]
    fn outdoor_errands_stay_moving_and_social_chats_trigger() {
        let planet = Planet::generate(1010, 4);
        let region = RegionHistory::generate(&planet, 0);
        let city = City::generate(&region, region.flagship_settlement_id);
        let mut society = Society::generate(&planet, &region, &city);
        let mut live = LiveWorld::new(&city, &society);

        live.add_player(1, "SocialObserver".into(), &city);
        let mut saw_chat = false;
        let mut saw_indoor_delivery = false;
        for _ in 0..100 {
            live.tick(0.5, &city, &region, &mut society);
            if live.agents.iter().any(|a| a.activity == Activity::Chatting) {
                saw_chat = true;
            }
            if live.agents.iter().any(|a| {
                a.inside_building.is_some()
                    && matches!(a.activity, Activity::Hauling | Activity::MarketShopping | Activity::Chatting)
            }) {
                saw_indoor_delivery = true;
            }
        }
        // Zero outdoor Working/errand citizens should be frozen with an empty path and >3.5s idle timer
        let stuck_errands = live
            .agents
            .iter()
            .filter(|a| {
                a.activity == Activity::Working
                    && a.inside_building.is_none()
                    && a.cart_vendor_fixture.is_none()
                    && a.path.is_empty()
                    && a.station_timer > 3.5
            })
            .count();
        assert_eq!(stuck_errands, 0, "found {stuck_errands} outdoor errand workers standing idle!");
        assert!(saw_chat, "expected citizens to stop and chat face-to-face");
        assert!(saw_indoor_delivery, "expected carriers/shoppers to physically enter buildings for indoor handoffs");
    }

    #[test]
    fn memory_soak_bounded_over_multi_week_simulation() {
        use crate::util::metrics::read_process_memory;

        let planet = Planet::generate(4242, 3);
        let region = RegionHistory::generate(&planet, 0);
        let city = City::generate(&region, region.flagship_settlement_id);
        let mut society = Society::generate(&planet, &region, &city);
        let mut live = LiveWorld::new(&city, &society);

        live.add_player(1, "SoakTester".into(), &city);
        live.time_scale = 40.0; // Accelerated multi-week soak!

        let start_day = live.day_of_year;
        let mem_start = read_process_memory();

        // Simulate ~18+ full in-game days (3+ Council weeks, hundreds of deliveries, dinners, chats & rumors!)
        // At time_scale=40 and dt=0.5s: dt_game_min = 0.5 * (40/60) * 40 = 13.33 game min/step -> 108 steps/day.
        // 2000 steps ~= 18.5 full in-game days!
        for _ in 0..2000 {
            live.tick(0.5, &city, &region, &mut society);
        }

        let mem_end = read_process_memory();
        let days_elapsed = if live.day_of_year >= start_day {
            live.day_of_year - start_day
        } else {
            (120 - start_day) + live.day_of_year
        };
        assert!(days_elapsed >= 15, "Expected >=15 simulated days during soak, got {days_elapsed}");

        // Verify ALL bounded collections stayed strictly within caps!
        assert!(live.nav_log.len() <= 120, "nav_log exceeded cap: {}", live.nav_log.len());
        assert!(live.recent_feed.len() <= 24, "recent_feed exceeded cap: {}", live.recent_feed.len());
        assert!(live.economy.shortages.len() <= 10, "shortages exceeded cap: {}", live.economy.shortages.len());
        assert!(live.politics.council_history.len() <= 16, "council_history exceeded cap: {}", live.politics.council_history.len());
        assert!(
            society.citizens.iter().all(|c| c.facts.len() <= 12),
            "citizen facts exceeded per-citizen cap of 12!"
        );
        // Process RSS must be readable on Windows/Linux and must not leak (> 32 MB growth during soak)
        if mem_start.rss_bytes > 0 && mem_end.rss_bytes > 0 {
            let growth_mb = (mem_end.rss_bytes as f64 - mem_start.rss_bytes as f64) / (1024.0 * 1024.0);
            assert!(
                growth_mb < 32.0,
                "Unexpected RSS memory growth during 18-day soak: +{growth_mb:.2} MB ({} -> {} bytes)",
                mem_start.rss_bytes,
                mem_end.rss_bytes
            );
        }
    }

    #[test]
    fn multistory_doorway_entry_and_stair_climb_never_bounce_on_wall() {
        let planet = Planet::generate(4242, 3);
        let region = RegionHistory::generate(&planet, 0);
        let city = City::generate(&region, region.flagship_settlement_id);
        let mut society = Society::generate(&planet, &region, &city);
        let mut live = LiveWorld::new(&city, &society);

        live.add_player(1, "NavWatcher".into(), &city);

        // Pick a regular adult worker whose workplace is a 2-story building with an upstairs workstation!
        let (agent_idx, target_b_id, up_ws_idx) = live
            .agents
            .iter()
            .enumerate()
            .find_map(|(ai, a)| {
                let c = &society.citizens[a.citizen_id];
                if matches!(c.profession, Profession::Child | Profession::Guard | Profession::Elder) || a.cart_vendor_fixture.is_some() {
                    return None;
                }
                let wid = c.workplace_id?;
                let b = &city.buildings[wid];
                if b.floors < 2 {
                    return None;
                }
                let wsi = b.workstations.iter().position(|w| w.floor >= 1)?;
                Some((ai, wid, wsi))
            })
            .expect("Expected a worker assigned to a 2-story building with an upstairs workstation");
        let target_b = &city.buildings[target_b_id];
        let up_ws = &target_b.workstations[up_ws_idx];
        let (gx, gz) = target_b.local_to_world(up_ws.lx, up_ws.lz);

        // Place this worker just outside their workplace front door during work hours and route them UPSTAIRS!
        live.agents[agent_idx].shift_start = 8.0;
        live.agents[agent_idx].shift_end = 18.0;
        live.agents[agent_idx].lunch_hour = 13.0;
        live.agents[agent_idx].station_timer = 40.0;
        live.agents[agent_idx].haul = None;
        live.agents[agent_idx].inside_building = None;
        live.agents[agent_idx].floor = 0;
        live.agents[agent_idx].x = target_b.door_x + target_b.facing.sin() * 2.0;
        live.agents[agent_idx].z = target_b.door_z + target_b.facing.cos() * 2.0;
        live.agents[agent_idx].y = city.terrain_height(live.agents[agent_idx].x, live.agents[agent_idx].z);
        live.agents[agent_idx].target_building = Some(target_b.id);
        live.agents[agent_idx].station_idx = Some(up_ws_idx);
        live.agents[agent_idx].activity = Activity::Working;
        live.agents[agent_idx].blocked_hits = 0;
        let cname = society.citizens[live.agents[agent_idx].citizen_id].full_name();
        live.assign_route_floor(agent_idx, gx, gz, up_ws.floor, Some(target_b.id), &city, &cname);

        // Tick enough steps for the NPC to walk through the front door, climb all the way up the stairs, and reach Floor 2!
        for _ in 0..90 {
            live.tick(0.2, &city, &region, &mut society);
            if live.agents[agent_idx].inside_building == Some(target_b.id)
                && live.agents[agent_idx].floor >= 1
                && live.agents[agent_idx].path.is_empty()
            {
                break;
            }
        }
        assert_eq!(
            live.agents[agent_idx].inside_building,
            Some(target_b.id),
            "NPC failed to enter 2-story building '{}' (act={:?}, target_b={:?}, pos=({:.1},{:.1}), door=({:.1},{:.1}), path={:?})",
            target_b.name,
            live.agents[agent_idx].activity,
            live.agents[agent_idx].target_building,
            live.agents[agent_idx].x,
            live.agents[agent_idx].z,
            target_b.door_x,
            target_b.door_z,
            live.agents[agent_idx].path
        );
        assert!(
            live.agents[agent_idx].floor >= 1 && live.agents[agent_idx].y > target_b.ground_y + target_b.floor_height * 0.75,
            "NPC failed to climb upstairs to Floor 2 (floor={}, y={:.2})",
            live.agents[agent_idx].floor,
            live.agents[agent_idx].y
        );
        assert_eq!(
            live.agents[agent_idx].blocked_hits, 0,
            "NPC bounced on doorway wall during multi-story entry (blocked_hits={})",
            live.agents[agent_idx].blocked_hits
        );
    }
}
