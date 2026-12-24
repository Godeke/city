use std::collections::HashMap;

use crate::sim::economy::CityEconomy;
use crate::sim::politics::{CityPolitics, GuildRank, abs_day};
use crate::sim::stage3_city::{BuildingKind, City};
use crate::sim::stage4_society::{LifeEvent, Profession, Society};
use crate::util::binary::{BinReader, BinWriter};
use crate::util::json::{Json, f32_round};
use crate::util::rng::Rng;

// ============================================================================
// Stage 6: Procedural Mysteries, Lodging Stakes, Writ Ladder & Co-op Evidence
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseArchetype {
    WorkshopTheft = 0,
    SuccessionSabotage = 1,
    ContrabandSmuggling = 2,
    CouncilBribery = 3,
    CurfewRendezvous = 4,
}

impl CaseArchetype {
    pub fn as_str(self) -> &'static str {
        match self {
            CaseArchetype::WorkshopTheft => "Workshop Theft",
            CaseArchetype::SuccessionSabotage => "Succession Sabotage",
            CaseArchetype::ContrabandSmuggling => "Contraband & Adulteration",
            CaseArchetype::CouncilBribery => "Council Bribery",
            CaseArchetype::CurfewRendezvous => "Curfew Rendezvous",
        }
    }

    pub fn motive_key(self) -> &'static str {
        match self {
            CaseArchetype::WorkshopTheft => "greed",
            CaseArchetype::SuccessionSabotage => "succession",
            CaseArchetype::ContrabandSmuggling => "rivalry",
            CaseArchetype::CouncilBribery => "politics",
            CaseArchetype::CurfewRendezvous => "secret",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => CaseArchetype::WorkshopTheft,
            1 => CaseArchetype::SuccessionSabotage,
            2 => CaseArchetype::ContrabandSmuggling,
            3 => CaseArchetype::CouncilBribery,
            _ => CaseArchetype::CurfewRendezvous,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseStatus {
    Open = 0,
    Solved = 1,
    Compromised = 2, // Player accepted hush money and buried the case
    Botched = 3,
}

impl CaseStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            CaseStatus::Open => "Open",
            CaseStatus::Solved => "Solved",
            CaseStatus::Compromised => "Buried (Hush Money)",
            CaseStatus::Botched => "Closed (Botched)",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => CaseStatus::Solved,
            2 => CaseStatus::Compromised,
            3 => CaseStatus::Botched,
            _ => CaseStatus::Open,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ClueProp {
    pub id: u32,
    pub case_id: u32,
    pub building_id: usize,
    pub floor: u8,
    pub lx: f32,
    pub lz: f32,
    pub world_x: f32,
    pub world_y: f32,
    pub world_z: f32,
    pub kind: String, // "ledger" | "guild_token" | "bootprints" | "sealed_note" | "contraband_crate" | "vial"
    pub title: String,
    pub deduction_text: String,
    pub is_hidden_stash: bool,
    pub discovered_by: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct MysteryCase {
    pub id: u32,
    pub archetype: CaseArchetype,
    pub title: String,
    pub summary: String,
    pub posted_day: u32,
    pub patron_id: usize,
    pub victim_id: usize,
    pub culprit_id: usize,
    pub crime_scene_id: usize,
    pub motive_category: String, // "greed" | "succession" | "rivalry" | "politics" | "secret"
    pub motive_detail: String,
    pub reward_coin: i32,
    pub reward_writ: i32,
    pub hush_bribe_coin: i32,
    pub status: CaseStatus,
    pub clues: Vec<ClueProp>,
    pub witness_ids: Vec<usize>,
    pub witness_notes: Vec<String>, // Co-op shared interview log
    pub contributors: Vec<String>,
    pub confessed: bool,
    pub resolution_summary: Option<String>,
}

#[derive(Clone, Debug)]
pub struct WayfarerStatus {
    pub writ_standing: i32,          // 0..=100
    pub inn_paid_until_abs_day: u32, // absolute day through which Tavern lodging is paid
    pub sleeping_rough: bool,
    pub home_inn_id: Option<usize>,  // Assigned physical Tavern where you rent a bed (defaults to Wayfarer's Rest Inn)
    pub owned_cottage_id: Option<usize>,
    pub discovered_buildings: Vec<usize>, // Physically explored buildings (Fog-of-War Parchment Map + Fast Travel!)
    pub heard_buildings: Vec<usize>,      // Buildings heard about via NPC directions (dashed ? pin on Parchment Map!)
    pub cases_solved: u32,
    pub cases_compromised: u32,
    pub watch_fines_paid: i32,
}

impl WayfarerStatus {
    pub fn new(cur_abs_day: u32) -> Self {
        Self {
            writ_standing: 10,
            // Starts with 1 day of lodging credit so the first 5-day tab falls due on Day 15!
            inn_paid_until_abs_day: cur_abs_day + 1,
            sleeping_rough: false,
            home_inn_id: None,
            owned_cottage_id: None,
            discovered_buildings: Vec::new(),
            heard_buildings: Vec::new(),
            cases_solved: 0,
            cases_compromised: 0,
            watch_fines_paid: 0,
        }
    }

    pub fn new_for_city(cur_abs_day: u32, city: &City) -> Self {
        let mut s = Self::new(cur_abs_day);
        let default_inn = city
            .buildings
            .iter()
            .find(|b| b.kind == BuildingKind::Tavern && b.name.contains("Wayfarer"))
            .or_else(|| city.buildings.iter().find(|b| b.kind == BuildingKind::Tavern))
            .map(|b| b.id);
        s.home_inn_id = default_inn;
        if let Some(id) = default_inn {
            s.discovered_buildings.push(id);
        }
        s
    }

    pub fn active_lodging_id(&self) -> Option<usize> {
        self.owned_cottage_id.or(self.home_inn_id)
    }

    pub fn writ_tier(&self) -> &'static str {
        if self.writ_standing >= 80 {
            "Citizen's Writ Holder"
        } else if self.writ_standing >= 40 {
            "Licensed Investigator"
        } else {
            "Unregistered Outsider"
        }
    }

    pub fn weekly_inn_tab(&self) -> i32 {
        if self.writ_standing >= 80 || self.owned_cottage_id.is_some() {
            0
        } else if self.writ_standing >= 40 {
            10
        } else {
            18
        }
    }
}

/// Generate authentic pre-industrial landmark directions from `(from_x, from_z)` to `target_bid`.
pub fn build_landmark_directions(from_x: f32, from_z: f32, target_bid: usize, city: &City) -> String {
    let Some(b) = city.buildings.get(target_bid) else {
        return "I can't say I know where that place stands, traveler.".into();
    };
    let dx = b.x - from_x;
    let dz = b.z - from_z;
    let dist = (dx * dx + dz * dz).sqrt();

    if dist < 20.0 {
        return format!(
            "Why, {} is practically right beside us on {}! Just look for the entrance nearby.",
            b.name, b.street_name
        );
    }

    // Compass bearing (Note: -Z is North, +Z is South, +X is East, -X is West)
    let bearing = if dz.abs() > dx.abs() * 2.2 {
        if dz < 0.0 { "due north" } else { "due south" }
    } else if dx.abs() > dz.abs() * 2.2 {
        if dx > 0.0 { "due east" } else { "due west" }
    } else {
        match (dz < 0.0, dx > 0.0) {
            (true, true) => "northeast",
            (true, false) => "northwest",
            (false, true) => "southeast",
            (false, false) => "southwest",
        }
    };

    let from_in_walls = (from_x * from_x + from_z * from_z).sqrt() < 108.0;
    let to_in_walls = (b.x * b.x + b.z * b.z).sqrt() < 108.0;
    let gate_hint = if !from_in_walls && to_in_walls {
        " Pass inside through the city gates toward Central Plaza first."
    } else if from_in_walls && !to_in_walls {
        if b.z < -104.0 {
            " Head out through the North Gate along Northgate Avenue."
        } else if b.z > 104.0 {
            " Head out through the South Gate down Southbridge Avenue."
        } else if b.x > 104.0 {
            " Leave through the East Gate down Eastmarket Road."
        } else {
            " Leave through the West Gate down Westforge Road."
        }
    } else {
        ""
    };

    let river_hint = if city.has_river && ((from_z < 136.0 && b.z > 144.0) || (from_z > 144.0 && b.z < 136.0)) {
        " You'll need to cross the stone South Bridge over the river."
    } else {
        ""
    };

    let emblem = match b.kind {
        BuildingKind::Tavern => "Look for the hanging tankard sign by the door.",
        BuildingKind::Bakery => "Watch for the hanging bread-loaf emblem.",
        BuildingKind::Smithy => "Listen for the forge hammer and watch for the hanging anvil sign.",
        BuildingKind::Apothecary => "Look for the mortar-and-herbs sign hanging beside the lintel.",
        BuildingKind::MarketHall => "You'll spot the brass merchant scales over the entrance.",
        BuildingKind::Weaver => "Watch for the dyed shuttle sign hanging outside.",
        BuildingKind::Carpenter => "Look for the carpenter's saw emblem.",
        BuildingKind::Guardhouse => "Look for the iron Watch shield hanging by the door.",
        BuildingKind::Archive | BuildingKind::School => "Watch for the parchment scroll & quill sign.",
        BuildingKind::GuildHall => "Look for the golden guild compass crest.",
        BuildingKind::Keep => "You can't miss the crowned stone ramparts of the Keep.",
        BuildingKind::Warehouse => "Look for the hooped cargo-barrel sign.",
        _ => "Check the carved wooden address plaque above the lintel.",
    };

    let walk_feel = if dist < 55.0 { "a short walk" } else if dist < 115.0 { "a brisk walk" } else { "a fair trek" };
    format!(
        "{} stands {walk_feel} {bearing} in the {}, right along {}.{}{river_hint} {emblem}",
        b.name, b.district, b.street_name, gate_hint
    )
}

#[derive(Clone, Debug)]
pub struct MysteryEngine {
    pub cases: Vec<MysteryCase>,
    pub next_case_id: u32,
    pub next_clue_id: u32,
    pub wayfarers: HashMap<String, WayfarerStatus>,
}

pub fn cloak_color_word(rgb: [u8; 3]) -> &'static str {
    let [r, g, b] = rgb;
    if r > 155 && g < 110 && b < 110 {
        "crimson or rust-red"
    } else if b > 135 && r < 110 {
        "slate-blue or indigo"
    } else if g > 130 && r < 120 {
        "forest-green"
    } else if r > 165 && g > 130 && b < 100 {
        "ochre or gold-trimmed"
    } else if r > 155 && g > 145 && b > 135 {
        "pale linen or grey"
    } else {
        "dark charcoal or brown"
    }
}

fn age_bracket(age: u32) -> &'static str {
    if age < 26 {
        "young adult (early 20s)"
    } else if age < 42 {
        "prime of life (late 20s–30s)"
    } else if age < 58 {
        "middle-aged (40s–50s)"
    } else {
        "older, silver-haired"
    }
}

impl MysteryEngine {
    pub fn init(city: &City, society: &Society, politics: &CityPolitics, year: u32, day_of_year: u32, rng: &mut Rng) -> Self {
        let mut eng = Self {
            cases: Vec::new(),
            next_case_id: 1,
            next_clue_id: 1,
            wayfarers: HashMap::new(),
        };
        let cur_abs = abs_day(year, day_of_year);
        // Seed 2 distinct, grounded open mysteries on the city Notice Boards at game start!
        let _ = eng.spawn_case(Some(CaseArchetype::SuccessionSabotage), city, society, politics, year, cur_abs, rng);
        let _ = eng.spawn_case(Some(CaseArchetype::WorkshopTheft), city, society, politics, year, cur_abs, rng);
        eng
    }

    pub fn wayfarer_mut(&mut self, name: &str, cur_abs: u32) -> &mut WayfarerStatus {
        self.wayfarers
            .entry(name.to_string())
            .or_insert_with(|| WayfarerStatus::new(cur_abs))
    }

    pub fn wayfarer_mut_city(&mut self, name: &str, cur_abs: u32, city: &City) -> &mut WayfarerStatus {
        let wf = self
            .wayfarers
            .entry(name.to_string())
            .or_insert_with(|| WayfarerStatus::new_for_city(cur_abs, city));
        if wf.home_inn_id.is_none() {
            let def_inn = city
                .buildings
                .iter()
                .find(|b| b.kind == BuildingKind::Tavern && b.name.contains("Wayfarer"))
                .or_else(|| city.buildings.iter().find(|b| b.kind == BuildingKind::Tavern))
                .map(|b| b.id);
            wf.home_inn_id = def_inn;
            if let Some(id) = def_inn {
                if !wf.discovered_buildings.contains(&id) {
                    wf.discovered_buildings.push(id);
                }
            }
        }
        wf
    }

    pub fn discover_building(&mut self, player_name: &str, bid: usize, cur_abs: u32, city: &City) -> bool {
        let wf = self.wayfarer_mut_city(player_name, cur_abs, city);
        wf.heard_buildings.retain(|&id| id != bid);
        if !wf.discovered_buildings.contains(&bid) {
            wf.discovered_buildings.push(bid);
            true
        } else {
            false
        }
    }

    pub fn hear_of_building(&mut self, player_name: &str, bid: usize, cur_abs: u32, city: &City) {
        let wf = self.wayfarer_mut_city(player_name, cur_abs, city);
        if !wf.discovered_buildings.contains(&bid) && !wf.heard_buildings.contains(&bid) {
            wf.heard_buildings.push(bid);
        }
    }

    pub fn transfer_lodging(&mut self, player_name: &str, tavern_bid: usize, cur_abs: u32, city: &City) -> Result<String, String> {
        let b = city.buildings.get(tavern_bid).ok_or_else(|| "Inn not found.".to_string())?;
        if b.kind != BuildingKind::Tavern {
            return Err("You can only rent a bed at a Tavern or Inn.".into());
        }
        let wf = self.wayfarer_mut_city(player_name, cur_abs, city);
        if wf.home_inn_id == Some(tavern_bid) {
            return Ok(format!("You already keep your rented room at {}.", b.name));
        }
        wf.home_inn_id = Some(tavern_bid);
        if !wf.discovered_buildings.contains(&tavern_bid) {
            wf.discovered_buildings.push(tavern_bid);
        }
        Ok(format!(
            "Moved your lodging to {} on {}! Your warm doorway lantern now marks its entrance.",
            b.name, b.street_name
        ))
    }

    pub fn open_cases_count(&self) -> usize {
        self.cases.iter().filter(|c| c.status == CaseStatus::Open).count()
    }

    /// Generate a grounded mystery directly from real living citizens, shops, contested successions, and politics!
    pub fn spawn_case(
        &mut self,
        preferred: Option<CaseArchetype>,
        city: &City,
        society: &Society,
        politics: &CityPolitics,
        year: u32,
        cur_abs: u32,
        rng: &mut Rng,
    ) -> Option<u32> {
        let arch = preferred.unwrap_or_else(|| {
            let all = [
                CaseArchetype::WorkshopTheft,
                CaseArchetype::SuccessionSabotage,
                CaseArchetype::ContrabandSmuggling,
                CaseArchetype::CouncilBribery,
                CaseArchetype::CurfewRendezvous,
            ];
            *rng.choose(&all).unwrap()
        });

        // Avoid reusing active culprits or active crime scenes across simultaneous open cases
        let busy_culprits: Vec<usize> = self
            .cases
            .iter()
            .filter(|c| c.status == CaseStatus::Open)
            .map(|c| c.culprit_id)
            .collect();
        let busy_scenes: Vec<usize> = self
            .cases
            .iter()
            .filter(|c| c.status == CaseStatus::Open)
            .map(|c| c.crime_scene_id)
            .collect();

        let watch_captain = politics
            .council
            .iter()
            .find(|s| s.title.contains("Watch"))
            .map(|s| s.holder_id)
            .unwrap_or_else(|| society.living_ids[0]);

        // Select real (crime_scene_id, victim_id, culprit_id, patron_id, title, summary, motive_detail, stash_building_id)
        let picked = match arch {
            CaseArchetype::SuccessionSabotage => {
                // Find an actual shop with a contested succession!
                let mut contested_shop = None;
                for (&bid, &owner_id) in &politics.shop_owners {
                    if busy_scenes.contains(&bid) {
                        continue;
                    }
                    if let Some(ev) = politics.evaluate_succession(bid, city, society) {
                        if let Some(ru) = ev.runner_up_id {
                            if !busy_culprits.contains(&ru) && ru != owner_id {
                                contested_shop = Some((bid, owner_id, ru, ev.heir_name));
                                if ev.contested {
                                    break;
                                }
                            }
                        }
                    }
                }
                contested_shop.map(|(bid, owner_id, ru, heir_name)| {
                    let bname = &city.buildings[bid].name;
                    let stash_b = society.citizens[ru].home_id;
                    (
                        bid,
                        owner_id,
                        ru,
                        owner_id,
                        format!("Forged Charter at {bname}"),
                        format!(
                            "Master {} discovered tampered guild seals and altered ledger pages at {bname}, threatening {heir_name}'s succession claim. Inspect the shop and question locals to uncover who forged the charter.",
                            society.citizens[owner_id].full_name()
                        ),
                        format!("Bitter succession rivalry over who will inherit {bname} ahead of {heir_name}."),
                        stash_b,
                        28,
                        18,
                    )
                })
            }
            CaseArchetype::WorkshopTheft => {
                // Find a real shop & a low-coin or rival adult citizen
                let shop_opt = politics
                    .shop_owners
                    .iter()
                    .find(|&(&bid, _)| {
                        !busy_scenes.contains(&bid)
                            && matches!(
                                city.buildings[bid].kind,
                                BuildingKind::Bakery | BuildingKind::Smithy | BuildingKind::Warehouse | BuildingKind::Tavern | BuildingKind::Apothecary
                            )
                    })
                    .map(|(&b, &o)| (b, o));
                shop_opt.and_then(|(bid, owner_id)| {
                    let culprit = society
                        .living_ids
                        .iter()
                        .copied()
                        .filter(|&cid| {
                            cid != owner_id
                                && !busy_culprits.contains(&cid)
                                && !matches!(society.citizens[cid].profession, Profession::Child | Profession::Guard)
                        })
                        .min_by_key(|&cid| {
                            let c = &society.citizens[cid];
                            let rival_bonus = if c.rivals.contains(&owner_id) { -60 } else { 0 };
                            c.coin + c.personality.honesty as i32 - c.personality.greed as i32 + rival_bonus
                        })?;
                    let bname = &city.buildings[bid].name;
                    let stash_b = society.citizens[culprit].home_id;
                    Some((
                        bid,
                        owner_id,
                        culprit,
                        owner_id,
                        format!("Skimmed Stockroom at {bname}"),
                        format!(
                            "Sacks of goods and silver coin vanished overnight from {bname}. Master {} has posted a discreet bounty for an outsider to inspect the stockroom, check alibis, and recover the truth.",
                            society.citizens[owner_id].full_name()
                        ),
                        format!("Short on silver and tempted to skim stock from {bname}."),
                        stash_b,
                        24,
                        15,
                    ))
                })
            }
            CaseArchetype::CouncilBribery => {
                let hall = politics.council_hall_id;
                let councilor = politics.council.first().map(|s| s.holder_id).unwrap_or(watch_captain);
                let culprit = society
                    .living_ids
                    .iter()
                    .copied()
                    .filter(|&cid| {
                        cid != councilor
                            && cid != watch_captain
                            && !busy_culprits.contains(&cid)
                            && matches!(society.citizens[cid].profession, Profession::Merchant | Profession::Guildmaster | Profession::Steward | Profession::Blacksmith)
                    })
                    .max_by_key(|&cid| society.citizens[cid].personality.ambition as i32 + society.citizens[cid].personality.greed as i32 - society.citizens[cid].personality.honesty as i32);
                culprit.map(|cid| {
                    let hname = &city.buildings[hall].name;
                    let stash_b = society.citizens[cid].workplace_id.unwrap_or(society.citizens[cid].home_id);
                    (
                        hall,
                        councilor,
                        cid,
                        watch_captain,
                        format!("Bribe Pouch before the {} Vote", politics.pending_edict.title()),
                        format!(
                            "An unsigned pouch of silver and coded tally slips were left inside {hname} ahead of the weekly Council vote. Captain {} wants quiet proof naming who tried to buy the Council.",
                            society.citizens[watch_captain].full_name()
                        ),
                        format!("Attempted to bribe City Council votes ahead of '{}'.", politics.pending_edict.title()),
                        stash_b,
                        32,
                        22,
                    )
                })
            }
            CaseArchetype::ContrabandSmuggling | CaseArchetype::CurfewRendezvous => {
                let scene_kind = if arch == CaseArchetype::ContrabandSmuggling {
                    BuildingKind::Warehouse
                } else {
                    BuildingKind::Tavern
                };
                let bid = city
                    .buildings
                    .iter()
                    .find(|b| b.kind == scene_kind && !busy_scenes.contains(&b.id))
                    .or_else(|| city.buildings.iter().find(|b| b.kind.is_workplace() && !busy_scenes.contains(&b.id)))
                    .map(|b| b.id)?;
                let victim_id = politics.shop_owners.get(&bid).copied().unwrap_or(watch_captain);
                let culprit = society
                    .living_ids
                    .iter()
                    .copied()
                    .find(|&cid| {
                        cid != victim_id
                            && cid != watch_captain
                            && !busy_culprits.contains(&cid)
                            && !matches!(society.citizens[cid].profession, Profession::Child | Profession::Guard)
                            && society.citizens[cid].personality.honesty < 65
                    })?;
                let bname = &city.buildings[bid].name;
                let stash_b = society.citizens[culprit].home_id;
                let (title, summary, motive) = if arch == CaseArchetype::ContrabandSmuggling {
                    (
                        format!("Unmarked Contraband at {bname}"),
                        format!("Custom-free crates and adulterated flasks were slipped past the North Gate into {bname}. Inspect the premises and trace the smuggler's guild & cloak marks."),
                        format!("Smuggling untaxed goods through {bname} to undercut rival guild masters."),
                    )
                } else {
                    (
                        format!("Midnight Rendezvous near {bname}"),
                        format!("Watch patrols spotted a cloaked figure slipping out of {bname} well past curfew carrying sealed house letters. Piece together sightings and inspect their trail."),
                        format!("Secret after-curfew dealings conducted behind {bname}'s closed doors."),
                    )
                };
                Some((bid, victim_id, culprit, watch_captain, title, summary, motive, stash_b, 26, 16))
            }
        };

        let (crime_scene_id, victim_id, culprit_id, patron_id, title, summary, motive_detail, stash_bldg, reward_coin, reward_writ) =
            picked?;

        let case_id = self.next_case_id;
        self.next_case_id += 1;

        let culprit = &society.citizens[culprit_id];
        let cul_age = culprit.age(year);
        let cul_cloak = cloak_color_word(culprit.cloak_color);
        let cul_rank = politics.citizen_rank(culprit_id).as_str();
        let cul_guild = politics
            .citizen_guild_name(culprit_id)
            .unwrap_or_else(|| "the unguilded ward".into());
        let cul_house = politics.citizen_house_name(culprit_id);
        let cul_work = culprit
            .workplace_id
            .map(|w| city.buildings[w].name.clone())
            .unwrap_or_else(|| "the outer wards".into());
        let cul_home_name = city.buildings[culprit.home_id].name.clone();
        let cul_district = city.buildings[culprit.home_id].district.clone();
        let scene_b = &city.buildings[crime_scene_id];
        let stash_b = &city.buildings[stash_bldg];

        let mut make_clue = |bid: usize, floor: u8, lx: f32, lz: f32, kind: &str, ctitle: String, deduction: String, hidden: bool| -> ClueProp {
            let b = &city.buildings[bid];
            let clamped_fl = floor.min(b.floors.saturating_sub(1));
            let clamped_lx = lx.clamp(-(b.width * 0.5 - 1.3), b.width * 0.5 - 1.3);
            let clamped_lz = lz.clamp(-(b.depth * 0.5 - 1.3), b.depth * 0.5 - 1.3);
            let (wx, wz) = b.local_to_world(clamped_lx, clamped_lz);
            let id = self.next_clue_id;
            self.next_clue_id += 1;
            ClueProp {
                id,
                case_id,
                building_id: bid,
                floor: clamped_fl,
                lx: clamped_lx,
                lz: clamped_lz,
                world_x: wx,
                world_y: b.floor_y_base(clamped_fl) + 0.28,
                world_z: wz,
                kind: kind.to_string(),
                title: ctitle,
                deduction_text: deduction,
                is_hidden_stash: hidden,
                discovered_by: Vec::new(),
            }
        };

        // 3 deductive physical clues at the crime scene (with the 2nd clue upstairs if the building has 2+ floors!)
        let scene_up_fl = if scene_b.floors >= 2 { 1 } else { 0 };
        let (up_lx, up_lz) = if scene_b.upper_layout == "mezzanine" {
            (scene_b.width * 0.5 - 1.8, -scene_b.depth * 0.5 + 1.8)
        } else if scene_b.kind == BuildingKind::Tavern {
            (scene_b.width * 0.28, -scene_b.depth * 0.28) // Upstairs Guest Room 3!
        } else {
            (scene_b.width * 0.24, -scene_b.depth * 0.16) // Upstairs Loft / Office!
        };
        let mut clues = vec![
            make_clue(
                crime_scene_id,
                0,
                scene_b.width * 0.12,
                scene_b.depth * 0.18,
                "guild_token",
                "Snagged Cloak Thread & Guild Pin".into(),
                format!(
                    "A torn thread of {cul_cloak} wool caught on a splinter, beside a {cul_rank}'s brass pin from {cul_guild}."
                ),
                false,
            ),
            make_clue(
                crime_scene_id,
                scene_up_fl,
                up_lx,
                up_lz,
                "ledger",
                if scene_up_fl > 0 { "Tampered Upstairs Ledger & Ink Smudge".into() } else { "Tampered Ledger & Ink Smudge".into() },
                format!(
                    "The handwriting carries the brisk marks of {} ({}), with wax dust typical of {cul_work}.{}",
                    culprit.education.as_str(),
                    culprit.profession.as_str(),
                    cul_house
                        .as_ref()
                        .map(|h| format!(" A faint signet crease suggests ties to {h}."))
                        .unwrap_or_default()
                ),
                false,
            ),
            make_clue(
                crime_scene_id,
                0,
                0.2,
                scene_b.depth * 0.30,
                "bootprints",
                "Muddy Bootprints & Stride".into(),
                format!(
                    "Clay mud from the {cul_district} tracks away from the door. Stride length matches someone {}, bearing the surname initial '{}' scratched on a dropped copper button.",
                    age_bracket(cul_age),
                    culprit.surname.chars().next().unwrap_or('?')
                ),
                false,
            ),
        ];

        // 4th clue: decisive hidden evidence inside the suspect's home/premises (placed UPSTAIRS when 2+ stories!)
        if stash_bldg != crime_scene_id {
            let stash_fl = if stash_b.floors >= 2 { 1 } else { 0 };
            let stash_lx = if stash_fl > 0 { stash_b.width * 0.26 } else { stash_b.width * 0.18 };
            let stash_lz = if stash_fl > 0 { -stash_b.depth * 0.18 } else { -stash_b.depth * 0.22 };
            clues.push(make_clue(
                stash_bldg,
                stash_fl,
                stash_lx,
                stash_lz,
                match arch {
                    CaseArchetype::WorkshopTheft | CaseArchetype::ContrabandSmuggling => "contraband_crate",
                    CaseArchetype::CouncilBribery | CaseArchetype::SuccessionSabotage => "sealed_note",
                    CaseArchetype::CurfewRendezvous => "vial",
                },
                if stash_fl > 0 { format!("Upstairs Hidden Stash at {cul_home_name}") } else { format!("Hidden Stash at {cul_home_name}") },
                format!(
                    "Tucked beneath a floorboard {} {}: incriminating proof linking {} directly to the incident at {}!",
                    if stash_fl > 0 { "upstairs inside" } else { "inside" },
                    stash_b.name,
                    culprit.full_name(),
                    scene_b.name
                ),
                true,
            ));
        }

        // Pick 4 real witnesses (staff at crime scene + neighbors living near the scene!)
        let mut witness_ids: Vec<usize> = society
            .living_ids
            .iter()
            .copied()
            .filter(|&cid| {
                cid != culprit_id
                    && (society.citizens[cid].workplace_id == Some(crime_scene_id)
                        || society.citizens[cid].home_id == crime_scene_id
                        || {
                            let hb = &city.buildings[society.citizens[cid].home_id];
                            ((hb.x - scene_b.x).powi(2) + (hb.z - scene_b.z).powi(2)).sqrt() < 42.0
                        })
            })
            .take(5)
            .collect();
        if witness_ids.is_empty() {
            witness_ids.push(victim_id);
        }

        self.cases.push(MysteryCase {
            id: case_id,
            archetype: arch,
            title,
            summary,
            posted_day: cur_abs,
            patron_id,
            victim_id,
            culprit_id,
            crime_scene_id,
            motive_category: arch.motive_key().to_string(),
            motive_detail,
            reward_coin,
            reward_writ,
            hush_bribe_coin: (reward_coin + 14).max(30),
            status: CaseStatus::Open,
            clues,
            witness_ids,
            witness_notes: Vec::new(),
            contributors: Vec::new(),
            confessed: false,
            resolution_summary: None,
        });
        Some(case_id)
    }

fn wayfarer_label(player_name: &str) -> String {
    if player_name.eq_ignore_ascii_case("wayfarer") {
        "The Wayfarer".to_string()
    } else {
        format!("Wayfarer {player_name}")
    }
}

    pub fn inspect_clue(&mut self, player_name: &str, clue_id: u32) -> Result<(u32, String, String, Option<usize>), String> {
        for case in &mut self.cases {
            if case.status != CaseStatus::Open {
                continue;
            }
            if let Some(clue) = case.clues.iter_mut().find(|c| c.id == clue_id) {
                let first_for_player = !clue.discovered_by.iter().any(|p| p == player_name);
                if first_for_player {
                    clue.discovered_by.push(player_name.to_string());
                }
                if !case.contributors.iter().any(|p| p == player_name) {
                    case.contributors.push(player_name.to_string());
                }
                let named_culprit = if clue.is_hidden_stash { Some(case.culprit_id) } else { None };
                return Ok((case.id, clue.title.clone(), clue.deduction_text.clone(), named_culprit));
            }
        }
        Err("That piece of evidence is no longer relevant.".into())
    }

    /// Generate a grounded, distinct role-based witness sighting, suspect alibi, or neighborhood lead!
    pub fn interview_about_case(
        &mut self,
        player_name: &str,
        speaker_id: usize,
        city: &City,
        society: &Society,
        politics: &CityPolitics,
        year: u32,
    ) -> Option<(String, Option<String>)> {
        // Pick the most relevant open case for this speaker:
        // 1) Direct involvement (culprit, victim, patron, designated witness, or coworker/resident of crime scene!)
        // 2) Fallback to first open case
        let sp_work = society.citizens[speaker_id].workplace_id;
        let sp_home = society.citizens[speaker_id].home_id;
        let case_idx = self
            .cases
            .iter()
            .position(|c| {
                c.status == CaseStatus::Open
                    && (c.culprit_id == speaker_id
                        || c.victim_id == speaker_id
                        || c.patron_id == speaker_id
                        || c.witness_ids.contains(&speaker_id)
                        || sp_work == Some(c.crime_scene_id)
                        || sp_home == c.crime_scene_id)
            })
            .or_else(|| self.cases.iter().position(|c| c.status == CaseStatus::Open))?;

        let case = &mut self.cases[case_idx];
        let culprit = &society.citizens[case.culprit_id];
        let scene_name = &city.buildings[case.crime_scene_id].name;
        let speaker_name = society.citizens[speaker_id].full_name();
        let cul_cloak = cloak_color_word(culprit.cloak_color);
        let cul_prof = culprit.profession.as_str();
        let cul_edu = culprit.education.as_str();
        let cul_age = age_bracket(culprit.age(year));
        let cul_district = &city.buildings[culprit.home_id].district;
        let cul_rank = politics.citizen_rank(case.culprit_id).as_str();
        let cul_guild = politics
            .citizen_guild_name(case.culprit_id)
            .unwrap_or_else(|| "no guild".into());
        let cul_work = culprit
            .workplace_id
            .map(|w| city.buildings[w].name.as_str())
            .unwrap_or("the outer wards");
        let cul_initial = culprit.surname.chars().next().unwrap_or('?');

        if !case.contributors.iter().any(|p| p == player_name) {
            case.contributors.push(player_name.to_string());
        }

        if speaker_id == case.culprit_id {
            if case.confessed {
                return Some((
                    format!(
                        "I've already confessed, traveler! Everything at {scene_name} was my doing — {}. Spare me what mercy you can.",
                        case.motive_detail
                    ),
                    None,
                ));
            }
            let alibi_place = culprit
                .workplace_id
                .map(|w| city.buildings[w].name.as_str())
                .unwrap_or("my own hearth");
            let speech = format!(
                "Me? Why are you asking me about {scene_name}? I was busy at {alibi_place} the whole time — check with anyone you like! Though... perhaps you shouldn't poke into {} business.",
                cul_guild
            );
            let note = format!("{speaker_name} grew defensive when asked about {scene_name}, claiming an alibi at {alibi_place}.");
            if !case.witness_notes.contains(&note) {
                case.witness_notes.push(note.clone());
            }
            return Some((speech, Some(format!("Logged alibi note for '{}'", case.title))));
        }

        if speaker_id == case.victim_id || speaker_id == case.patron_id {
            let speech = format!(
                "Thank the stars you're looking into '{}'! Inspect both floors of {scene_name} carefully — whoever did this wore {cul_cloak} garb and knew their way around. Cross-check leads at the Grand Archive's Civic Census Roll!",
                case.title
            );
            let note = format!("{speaker_name} (Patron/Victim) briefed you on {scene_name}: culprit wore {cul_cloak} garb.");
            if !case.witness_notes.contains(&note) {
                case.witness_notes.push(note);
            }
            return Some((speech, Some(format!("Updated case brief for '{}'", case.title))));
        }

        // Distinct role-based observational sightings for designated witnesses (AND coworkers at the crime scene!)
        let is_scene_coworker = society.citizens[speaker_id].workplace_id == Some(case.crime_scene_id);
        let witness_slot = case
            .witness_ids
            .iter()
            .position(|&w| w == speaker_id)
            .or_else(|| if is_scene_coworker { Some(speaker_id % 5) } else { None });

        if let Some(slot) = witness_slot {
            let (speech, note) = match slot % 5 {
                0 => (
                    format!(
                        "I got a clear look near {scene_name}! Someone {cul_age} in a {cul_cloak} cloak hurried past the door — definitely looked like a {cul_prof}."
                    ),
                    format!("Sighting ({speaker_name}): Saw a {cul_age} {cul_prof} in a {cul_cloak} cloak leaving {scene_name}."),
                ),
                1 => (
                    format!(
                        "I watched them slip away from {scene_name} and head briskly toward the {cul_district} — they moved like someone who lives right over in that ward!"
                    ),
                    format!("Trail ({speaker_name}): Culprit fled {scene_name} heading straight toward the {cul_district}."),
                ),
                2 => (
                    format!(
                        "Before they ducked out of {scene_name}, I caught sight of their badge — a {cul_rank} of {cul_guild}! Check the Grand Archive Census Roll for {cul_guild} members."
                    ),
                    format!("Badge ({speaker_name}): Spotted a {cul_rank} badge of {cul_guild} at {scene_name}."),
                ),
                3 => {
                    // Vouch for an innocent coworker/witness alibi + point toward culprit's workplace!
                    let cleared = case
                        .witness_ids
                        .iter()
                        .copied()
                        .find(|&w| w != speaker_id && w != case.culprit_id)
                        .map(|w| society.citizens[w].full_name())
                        .unwrap_or_else(|| "the night watch".into());
                    (
                        format!(
                            "I can vouch for {cleared} — they were right beside me the whole shift! If you want the real culprit behind {scene_name}, ask around {cul_work}."
                        ),
                        format!("Alibi ({speaker_name}): Cleared {cleared}; suspects someone tied to {cul_work}."),
                    )
                }
                _ => (
                    format!(
                        "I heard someone call out a surname starting with '{cul_initial}' near {scene_name}, and the scrawl they left looked like {cul_edu} handwriting."
                    ),
                    format!("Lead ({speaker_name}): Overheard surname initial '{cul_initial}' ({cul_edu}) near {scene_name}."),
                ),
            };
            if !case.witness_notes.contains(&note) {
                case.witness_notes.push(note);
            }
            return Some((speech, Some(format!("Recorded sighting from {speaker_name} for '{}'", case.title))));
        }

        // Unrelated passerby: point toward a REAL named witness at the crime scene OR the Grand Archive!
        let witness_hint = case
            .witness_ids
            .get(speaker_id % case.witness_ids.len().max(1))
            .map(|&wid| society.citizens[wid].full_name());
        let speech = match (speaker_id % 3, witness_hint) {
            (0, Some(wname)) => format!(
                "I wasn't near {scene_name} myself, traveler, but {wname} works or lives nearby and saw something about '{}' — try asking them!",
                case.title
            ),
            (1, _) => format!(
                "People are whispering about '{}'. If you've found clues inside {scene_name}, take them to the Grand Archive of {} — the Civic Census Roll lists every resident's trade, guild, and street address!",
                case.title, city.name
            ),
            _ => format!(
                "I only heard rumors of '{}' at {scene_name}. Talk to the patron ({}) or staff inside {scene_name} — they'll know who was skulking about!",
                case.title,
                society.citizens[case.patron_id].full_name()
            ),
        };
        Some((speech, None))
    }

    pub fn discovered_clue_count(&self, case_id: u32) -> usize {
        self.cases
            .iter()
            .find(|c| c.id == case_id)
            .map(|c| c.clues.iter().filter(|cl| !cl.discovered_by.is_empty()).count())
            .unwrap_or(0)
    }

    /// Private confrontation with a suspect (Press for Confession / Subdue / Accept Hush Money).
    pub fn confront_suspect(
        &mut self,
        player_name: &str,
        case_id: u32,
        suspect_id: usize,
        action: &str, // "press" | "subdue" | "hush_money"
        city: &City,
        society: &mut Society,
        politics: &mut CityPolitics,
        year: u32,
        cur_abs: u32,
        rng: &mut Rng,
    ) -> Result<(String, i32, f32, Option<String>), String> {
        // Returns (message, coin_delta, stamina_delta, optional_chronicle_feed)
        let clues_found = self.discovered_clue_count(case_id);
        let case = self
            .cases
            .iter_mut()
            .find(|c| c.id == case_id && c.status == CaseStatus::Open)
            .ok_or_else(|| "No open case with that ID.".to_string())?;

        if clues_found < 1 {
            return Err("Gather at least 1 piece of physical evidence before confronting a suspect!".into());
        }
        if suspect_id != case.culprit_id {
            // Confronting an innocent citizen angers them!
            let iname = society.citizens[suspect_id].full_name();
            let _ = politics.adjust_relation(suspect_id, case.patron_id, -10, -8, -8, cur_abs, "Falsely confronted by traveler", society, year);
            return Err(format!("{iname} is furious at your baseless accusation and orders you away!"));
        }

        let cname = society.citizens[suspect_id].full_name();
        let scene_name = city.buildings[case.crime_scene_id].name.clone();
        if !case.contributors.iter().any(|p| p == player_name) {
            case.contributors.push(player_name.to_string());
        }

        match action {
            "press" => {
                let c = &society.citizens[suspect_id];
                let crack_chance = (0.35 + (clues_found as f32) * 0.22 + (c.personality.honesty as f32 - c.personality.courage as f32) * 0.004).clamp(0.25, 0.95);
                if clues_found >= 3 || rng.chance(crack_chance) {
                    case.confessed = true;
                    let note = format!("CONFESSION: {cname} broke under questioning and admitted responsibility for '{}'.", case.title);
                    if !case.witness_notes.contains(&note) {
                        case.witness_notes.push(note);
                    }
                    Ok((
                        format!("{cname} pales as you lay out the evidence and confesses! File the Formal Accusation in [J] to collect the bounty."),
                        0,
                        0.0,
                        None,
                    ))
                } else {
                    Ok((
                        format!("{cname} refuses to crack and shoves past you! Gather more clues (or use Subdue as a last resort)."),
                        0,
                        -12.0,
                        None,
                    ))
                }
            }
            "subdue" => {
                case.confessed = true;
                let note = format!("SUBDUED: {cname} was cornered and subdued after a brief scuffle, admitting guilt for '{}'.", case.title);
                if !case.witness_notes.contains(&note) {
                    case.witness_notes.push(note);
                }
                Ok((
                    format!("After a brief non-lethal scuffle, you pin {cname} long enough to extract a confession (-24 stamina). Turn them in via [J]!"),
                    0,
                    -24.0,
                    Some(format!("A brief scuffle broke out near {scene_name} as {} cornered {cname}!", Self::wayfarer_label(player_name))),
                ))
            }
            "hush_money" => {
                let bribe = case.hush_bribe_coin;
                let ctitle = case.title.clone();
                case.status = CaseStatus::Compromised;
                let summary = format!(
                    "Case '{ctitle}' went mysteriously cold after {cname} struck a quiet understanding behind closed doors."
                );
                case.resolution_summary = Some(summary.clone());
                // Drop Watch standing and let the culprit's ambition advance!
                politics.notebook_mut(player_name).adjust_standing(3, -15);
                if let Some(g) = politics.goals.get_mut(&suspect_id) {
                    g.progress = (g.progress + 35.0).min(100.0);
                }
                let wf = self.wayfarer_mut(player_name, cur_abs);
                wf.cases_compromised += 1;
                wf.writ_standing = (wf.writ_standing - 6).max(0);
                Ok((
                    format!("Accepted {bribe}s hush money from {cname} to bury '{ctitle}'. (Watch standing -15, Writ -6)"),
                    bribe,
                    0.0,
                    Some(summary),
                ))
            }
            _ => Err("Unknown confrontation action.".into()),
        }
    }

    /// Submit a Formal Accusation (Suspect + Motive) with real world ripples & shared co-op rewards!
    pub fn file_accusation(
        &mut self,
        player_name: &str,
        case_id: u32,
        suspect_id: usize,
        motive: &str,
        city: &City,
        society: &mut Society,
        politics: &mut CityPolitics,
        economy: &mut CityEconomy,
        year: u32,
        cur_abs: u32,
        rng: &mut Rng,
    ) -> Result<(bool, String, i32, Vec<String>, Option<String>), String> {
        // Returns (correct, message, coin_delta_for_filer, co_op_contributors, chronicle_headline)
        let case_idx = self
            .cases
            .iter()
            .position(|c| c.id == case_id && c.status == CaseStatus::Open)
            .ok_or_else(|| "That case is already closed or not found.".to_string())?;

        let clues_found = self.cases[case_idx]
            .clues
            .iter()
            .filter(|cl| !cl.discovered_by.is_empty())
            .count();
        if clues_found == 0 && !self.cases[case_idx].confessed {
            return Err("The Watch Captain won't act without at least 1 piece of evidence or a confession!".into());
        }

        let is_right_culprit = self.cases[case_idx].culprit_id == suspect_id;
        let is_right_motive = self.cases[case_idx].motive_category == motive;

        if is_right_culprit {
            let reward_coin = self.cases[case_idx].reward_coin + if is_right_motive { 6 } else { 0 };
            let reward_writ = self.cases[case_idx].reward_writ + if is_right_motive { 4 } else { 0 };
            let victim_id = self.cases[case_idx].victim_id;
            let scene_id = self.cases[case_idx].crime_scene_id;
            let arch = self.cases[case_idx].archetype;
            let title = self.cases[case_idx].title.clone();
            if !self.cases[case_idx].contributors.iter().any(|p| p == player_name) {
                self.cases[case_idx].contributors.push(player_name.to_string());
            }
            let contributors = self.cases[case_idx].contributors.clone();

            let cname = society.citizens[suspect_id].full_name();
            let sname = city.buildings[scene_id].name.clone();

            // Permanent World Ripples!
            society.citizens[suspect_id].coin = (society.citizens[suspect_id].coin - 35).max(5);
            society.citizens[suspect_id].biography.push(LifeEvent {
                year,
                text: format!("Exposed by Wayfarer {player_name} for '{}' at {sname} and fined by the Watch.", title),
            });
            politics.civic_treasury += 25;
            // Demote culprit one guild rank if Master/Journeyman!
            let cur_rk = politics.citizen_rank(suspect_id);
            if cur_rk == GuildRank::Master {
                politics.citizen_ranks.insert(suspect_id, GuildRank::Journeyman);
            } else if cur_rk == GuildRank::Journeyman {
                politics.citizen_ranks.insert(suspect_id, GuildRank::Apprentice);
            }
            // Restore stolen stock on theft/smuggling cases
            if matches!(arch, CaseArchetype::WorkshopTheft | CaseArchetype::ContrabandSmuggling) {
                economy.building_stocks[scene_id].add("grain", 5);
                economy.building_stocks[scene_id].add("bread", 4);
                economy.building_stocks[scene_id].coin += 20;
            }
            // Culprit holds a grudge against the victim/patron; victim & Watch standing jump!
            let _ = politics.adjust_relation(suspect_id, victim_id, -30, -25, -20, cur_abs, "Exposed in Watch inquiry", society, year);
            let _ = politics.adjust_relation(victim_id, suspect_id, -35, -35, -30, cur_abs, "Caught red-handed", society, year);

            let headline = format!(
                "Case Closed! {} exposed {cname} for '{title}' — fined & demoted by the City Watch!",
                Self::wayfarer_label(player_name)
            );
            self.cases[case_idx].status = CaseStatus::Solved;
            self.cases[case_idx].resolution_summary = Some(headline.clone());

            // Shared Co-op Credit for ALL Wayfarers who contributed clues or interviews!
            for contrib in &contributors {
                politics.notebook_mut(contrib).adjust_standing(3, 12); // City Watch
                if let Some(&vfac) = politics.citizen_guild.get(&victim_id) {
                    politics.notebook_mut(contrib).adjust_standing(vfac, 10);
                }
                let wf = self.wayfarer_mut(contrib, cur_abs);
                wf.cases_solved += 1;
                wf.writ_standing = (wf.writ_standing + reward_writ).min(100);
                if wf.writ_standing >= 80 && wf.owned_cottage_id.is_none() {
                    // Grant a permanent Citizen's Writ Cottage!
                    if let Some(house) = city.buildings.iter().find(|b| b.kind == BuildingKind::House) {
                        wf.owned_cottage_id = Some(house.id);
                        wf.sleeping_rough = false;
                    }
                }
            }

            // Spawn a fresh mystery to keep the Notice Board alive!
            let _ = self.spawn_case(None, city, society, politics, year, cur_abs, rng);

            let msg = format!(
                "Case Solved! {cname} was held to account for '{title}'. Earned +{reward_coin}s & +{reward_writ} Civic Writ Standing!"
            );
            Ok((true, msg, reward_coin, contributors, Some(headline)))
        } else {
            // Wrong accusation penalty!
            let wrong_name = society.citizens[suspect_id].full_name();
            let fine = 10;
            politics.civic_treasury += fine;
            politics.notebook_mut(player_name).adjust_standing(3, -10);
            if let Some(&wfac) = politics.citizen_guild.get(&suspect_id).or_else(|| politics.citizen_house.get(&suspect_id)) {
                politics.notebook_mut(player_name).adjust_standing(wfac, -12);
            }
            let wf = self.wayfarer_mut(player_name, cur_abs);
            wf.writ_standing = (wf.writ_standing - 8).max(0);
            wf.watch_fines_paid += fine;
            let headline = format!(
                "False accusation! {} wrongly accused {wrong_name} and was fined {fine}s by the Watch.",
                Self::wayfarer_label(player_name)
            );
            Ok((
                false,
                format!("Wrong suspect! {wrong_name} had a rock-solid alibi. Fined {fine}s and lost 8 Writ Standing — keep investigating!"),
                -fine,
                Vec::new(),
                Some(headline),
            ))
        }
    }

    pub fn pay_inn_tab(&mut self, player_name: &str, cur_abs: u32, player_coin: &mut i32) -> Result<String, String> {
        let wf = self.wayfarer_mut(player_name, cur_abs);
        let cost = wf.weekly_inn_tab();
        if cost == 0 {
            wf.sleeping_rough = false;
            return Ok("As a Citizen's Writ Holder, your private cottage requires no weekly inn tab!".into());
        }
        if *player_coin < cost {
            return Err(format!("Need {cost}s to settle your weekly Tavern lodging tab (you have {player_coin}s)."));
        }
        *player_coin -= cost;
        wf.inn_paid_until_abs_day = wf.inn_paid_until_abs_day.max(cur_abs) + 5;
        wf.sleeping_rough = false;
        Ok(format!("Paid {cost}s weekly Tavern lodging tab (covered for the next 5-day game week!)."))
    }

    pub fn on_new_day(
        &mut self,
        city: &City,
        society: &Society,
        politics: &CityPolitics,
        year: u32,
        day_of_year: u32,
        rng: &mut Rng,
    ) -> Vec<String> {
        let cur_abs = abs_day(year, day_of_year);
        let mut feed = Vec::new();

        // Update Wayfarer lodging overdue status
        for (pname, wf) in &mut self.wayfarers {
            if wf.weekly_inn_tab() > 0 && cur_abs > wf.inn_paid_until_abs_day {
                if !wf.sleeping_rough {
                    wf.sleeping_rough = true;
                    feed.push(format!(
                        "{pname}'s weekly Tavern lodging tab is overdue — sleeping rough until settled!"
                    ));
                }
            }
        }

        // Keep 2 open mysteries posted on the Tavern & Watchhouse Notice Boards!
        if self.open_cases_count() < 2 {
            if let Some(cid) = self.spawn_case(None, city, society, politics, year, cur_abs, rng) {
                if let Some(c) = self.cases.iter().find(|x| x.id == cid) {
                    feed.push(format!("New Notice Posted: '{}' — inspect the Case Board [J]!", c.title));
                }
            }
        }

        feed
    }

    // ========================================================================
    // JSON Serialization for Case Board & Wayfarer Lodging HUD
    // ========================================================================

    pub fn wayfarer_json(&self, player_name: &str, city: &City, cur_abs: u32) -> Json {
        let def = WayfarerStatus::new_for_city(cur_abs, city);
        let wf = self.wayfarers.get(player_name).unwrap_or(&def);
        let days_left = wf.inn_paid_until_abs_day.saturating_sub(cur_abs);
        let lodg_id = wf.active_lodging_id();
        let mut o = Json::obj();
        o.push_kv("writ_tier", Json::str(wf.writ_tier()));
        o.push_kv("writ_standing", Json::Int(wf.writ_standing as i64));
        o.push_kv("weekly_tab", Json::Int(wf.weekly_inn_tab() as i64));
        o.push_kv("days_until_tab", Json::Int(days_left as i64));
        o.push_kv("sleeping_rough", Json::Bool(wf.sleeping_rough));
        o.push_kv("cases_solved", Json::Int(wf.cases_solved as i64));
        o.push_kv("cases_compromised", Json::Int(wf.cases_compromised as i64));
        o.push_kv("home_inn_id", lodg_id.map(|id| Json::Int(id as i64)).unwrap_or(Json::Null));
        o.push_kv(
            "home_inn_name",
            lodg_id.and_then(|id| city.buildings.get(id)).map(|b| Json::str(&b.name)).unwrap_or(Json::Null),
        );
        o.push_kv(
            "home_inn_street",
            lodg_id.and_then(|id| city.buildings.get(id)).map(|b| Json::str(&b.street_name)).unwrap_or(Json::Null),
        );
        o.push_kv(
            "cottage_name",
            wf.owned_cottage_id
                .and_then(|id| city.buildings.get(id))
                .map(|b| Json::str(&b.name))
                .unwrap_or(Json::Null),
        );
        o.push_kv("discovered_buildings", Json::arr(wf.discovered_buildings.iter().map(|&id| Json::Int(id as i64)).collect()));
        o.push_kv("heard_buildings", Json::arr(wf.heard_buildings.iter().map(|&id| Json::Int(id as i64)).collect()));
        o
    }

    pub fn cases_json(&self, player_name: &str, city: &City, society: &Society, cur_abs: u32) -> Json {
        let mut root = Json::obj();
        root.push_kv("wayfarer", self.wayfarer_json(player_name, city, cur_abs));

        // Sort cleanly: Open cases in ascending ID order (#1, #2, #3), then resolved cases newest-first
        let mut ordered: Vec<&MysteryCase> = self.cases.iter().collect();
        ordered.sort_by(|a, b| {
            let a_open = a.status == CaseStatus::Open;
            let b_open = b.status == CaseStatus::Open;
            b_open.cmp(&a_open).then_with(|| if a_open { a.id.cmp(&b.id) } else { b.id.cmp(&a.id) })
        });
        let arr: Vec<Json> = ordered
            .into_iter()
            .map(|c| {
                let mut o = Json::obj();
                o.push_kv("id", Json::Int(c.id as i64));
                o.push_kv("archetype", Json::str(c.archetype.as_str()));
                o.push_kv("title", Json::str(&c.title));
                o.push_kv("summary", Json::str(&c.summary));
                o.push_kv("status", Json::str(c.status.as_str()));
                o.push_kv("patron_id", Json::Int(c.patron_id as i64));
                o.push_kv("patron_name", Json::str(society.citizens[c.patron_id].full_name()));
                o.push_kv("victim_id", Json::Int(c.victim_id as i64));
                o.push_kv("victim_name", Json::str(society.citizens[c.victim_id].full_name()));
                o.push_kv("crime_scene_id", Json::Int(c.crime_scene_id as i64));
                o.push_kv("crime_scene_name", Json::str(&city.buildings[c.crime_scene_id].name));
                o.push_kv("crime_scene_kind", Json::str(city.buildings[c.crime_scene_id].kind.as_str()));
                o.push_kv("reward_coin", Json::Int(c.reward_coin as i64));
                o.push_kv("reward_writ", Json::Int(c.reward_writ as i64));
                o.push_kv("confessed", Json::Bool(c.confessed));
                o.push_kv("contributors", Json::arr(c.contributors.iter().map(|s| Json::str(s)).collect()));
                o.push_kv("witness_notes", Json::arr(c.witness_notes.iter().map(|s| Json::str(s)).collect()));
                o.push_kv(
                    "resolution_summary",
                    c.resolution_summary.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null),
                );
                let total_clues = c.clues.len();
                let found_clues: Vec<Json> = c
                    .clues
                    .iter()
                    .filter(|cl| !cl.discovered_by.is_empty())
                    .map(|cl| {
                        let mut co = Json::obj();
                        co.push_kv("id", Json::Int(cl.id as i64));
                        co.push_kv("title", Json::str(&cl.title));
                        co.push_kv("kind", Json::str(&cl.kind));
                        co.push_kv("building_name", Json::str(&city.buildings[cl.building_id].name));
                        co.push_kv("deduction", Json::str(&cl.deduction_text));
                        co.push_kv("discovered_by", Json::arr(cl.discovered_by.iter().map(|s| Json::str(s)).collect()));
                        co
                    })
                    .collect();
                o.push_kv("total_clues", Json::Int(total_clues as i64));
                o.push_kv("found_clues", Json::arr(found_clues));
                o
            })
            .collect();
        root.push_kv("cases", Json::arr(arr));
        root
    }

    /// Compact list of active 3D clue props for the client renderer!
    pub fn active_clues_3d_json(&self) -> Json {
        let mut out = Vec::new();
        for c in &self.cases {
            if c.status != CaseStatus::Open {
                continue;
            }
            for cl in &c.clues {
                let mut o = Json::obj();
                o.push_kv("id", Json::Int(cl.id as i64));
                o.push_kv("case_id", Json::Int(cl.case_id as i64));
                o.push_kv("b", Json::Int(cl.building_id as i64));
                o.push_kv("fl", Json::Int(cl.floor as i64));
                o.push_kv("x", f32_round(cl.world_x, 100.0));
                o.push_kv("y", f32_round(cl.world_y, 100.0));
                o.push_kv("z", f32_round(cl.world_z, 100.0));
                o.push_kv("k", Json::str(&cl.kind));
                o.push_kv("t", Json::str(&cl.title));
                o.push_kv("found", Json::Bool(!cl.discovered_by.is_empty()));
                o.push_kv("hidden", Json::Bool(cl.is_hidden_stash));
                out.push(o);
            }
        }
        Json::arr(out)
    }

    // ========================================================================
    // Binary Snapshot Persistence ("MYS3", backward compatible with MYS1/MYS2)
    // ========================================================================

    pub fn write_binary(&self, w: &mut BinWriter) {
        w.write_u32(0x4D59_5333); // Magic "MYS3"
        w.write_u32(self.next_case_id);
        w.write_u32(self.next_clue_id);

        w.write_u32(self.wayfarers.len() as u32);
        for (name, wf) in &self.wayfarers {
            w.write_str(name);
            w.write_i32(wf.writ_standing);
            w.write_u32(wf.inn_paid_until_abs_day);
            w.write_bool(wf.sleeping_rough);
            w.write_i32(wf.owned_cottage_id.map(|v| v as i32).unwrap_or(-1));
            w.write_u32(wf.cases_solved);
            w.write_u32(wf.cases_compromised);
            w.write_i32(wf.watch_fines_paid);
            // MYS2 fields
            w.write_i32(wf.home_inn_id.map(|v| v as i32).unwrap_or(-1));
            w.write_u32(wf.discovered_buildings.len() as u32);
            for &bid in &wf.discovered_buildings { w.write_u32(bid as u32); }
            w.write_u32(wf.heard_buildings.len() as u32);
            for &bid in &wf.heard_buildings { w.write_u32(bid as u32); }
        }

        w.write_u32(self.cases.len() as u32);
        for c in &self.cases {
            w.write_u32(c.id);
            w.write_u8(c.archetype as u8);
            w.write_str(&c.title);
            w.write_str(&c.summary);
            w.write_u32(c.posted_day);
            w.write_u32(c.patron_id as u32);
            w.write_u32(c.victim_id as u32);
            w.write_u32(c.culprit_id as u32);
            w.write_u32(c.crime_scene_id as u32);
            w.write_str(&c.motive_category);
            w.write_str(&c.motive_detail);
            w.write_i32(c.reward_coin);
            w.write_i32(c.reward_writ);
            w.write_i32(c.hush_bribe_coin);
            w.write_u8(c.status as u8);
            w.write_bool(c.confessed);
            w.write_str(c.resolution_summary.as_deref().unwrap_or(""));

            w.write_u32(c.witness_ids.len() as u32);
            for &wid in &c.witness_ids { w.write_u32(wid as u32); }
            w.write_u32(c.witness_notes.len() as u32);
            for wn in &c.witness_notes { w.write_str(wn); }
            w.write_u32(c.contributors.len() as u32);
            for co in &c.contributors { w.write_str(co); }

            w.write_u32(c.clues.len() as u32);
            for cl in &c.clues {
                w.write_u32(cl.id);
                w.write_u32(cl.building_id as u32);
                w.write_u8(cl.floor);
                w.write_f32(cl.lx);
                w.write_f32(cl.lz);
                w.write_f32(cl.world_x);
                w.write_f32(cl.world_y);
                w.write_f32(cl.world_z);
                w.write_str(&cl.kind);
                w.write_str(&cl.title);
                w.write_str(&cl.deduction_text);
                w.write_bool(cl.is_hidden_stash);
                w.write_u32(cl.discovered_by.len() as u32);
                for db in &cl.discovered_by { w.write_str(db); }
            }
        }
    }

    pub fn read_binary_into(&mut self, r: &mut BinReader) -> Result<(), String> {
        let magic = match r.read_u32() {
            Ok(m) => m,
            Err(_) => return Ok(()),
        };
        if magic != 0x4D59_5331 && magic != 0x4D59_5332 && magic != 0x4D59_5333 {
            return Ok(());
        }
        let is_v2 = magic == 0x4D59_5332 || magic == 0x4D59_5333;
        let is_v3 = magic == 0x4D59_5333;
        self.next_case_id = r.read_u32()?;
        self.next_clue_id = r.read_u32()?;

        let n_wf = r.read_u32()? as usize;
        self.wayfarers.clear();
        for _ in 0..n_wf {
            let name = r.read_str()?;
            let ws = r.read_i32()?;
            let paid = r.read_u32()?;
            let rough = r.read_bool()?;
            let cot = r.read_i32()?;
            let solved = r.read_u32()?;
            let comp = r.read_u32()?;
            let fines = r.read_i32()?;
            let mut home_inn_id = None;
            let mut discovered_buildings = Vec::new();
            let mut heard_buildings = Vec::new();
            if is_v2 {
                let hi = r.read_i32()?;
                if hi >= 0 { home_inn_id = Some(hi as usize); }
                let nd = r.read_u32()? as usize;
                for _ in 0..nd { discovered_buildings.push(r.read_u32()? as usize); }
                let nh = r.read_u32()? as usize;
                for _ in 0..nh { heard_buildings.push(r.read_u32()? as usize); }
            }
            self.wayfarers.insert(name, WayfarerStatus {
                writ_standing: ws,
                inn_paid_until_abs_day: paid,
                sleeping_rough: rough,
                home_inn_id,
                owned_cottage_id: if cot >= 0 { Some(cot as usize) } else { None },
                discovered_buildings,
                heard_buildings,
                cases_solved: solved,
                cases_compromised: comp,
                watch_fines_paid: fines,
            });
        }

        let n_c = r.read_u32()? as usize;
        self.cases.clear();
        for _ in 0..n_c {
            let id = r.read_u32()?;
            let arch = CaseArchetype::from_u8(r.read_u8()?);
            let title = r.read_str()?;
            let summary = r.read_str()?;
            let posted = r.read_u32()?;
            let patron = r.read_u32()? as usize;
            let victim = r.read_u32()? as usize;
            let culprit = r.read_u32()? as usize;
            let scene = r.read_u32()? as usize;
            let mcat = r.read_str()?;
            let mdet = r.read_str()?;
            let rc = r.read_i32()?;
            let rw = r.read_i32()?;
            let hb = r.read_i32()?;
            let st = CaseStatus::from_u8(r.read_u8()?);
            let conf = r.read_bool()?;
            let res_s = r.read_str()?;

            let n_w = r.read_u32()? as usize;
            let mut witness_ids = Vec::with_capacity(n_w);
            for _ in 0..n_w { witness_ids.push(r.read_u32()? as usize); }

            let n_wn = r.read_u32()? as usize;
            let mut witness_notes = Vec::with_capacity(n_wn);
            for _ in 0..n_wn { witness_notes.push(r.read_str()?); }

            let n_co = r.read_u32()? as usize;
            let mut contributors = Vec::with_capacity(n_co);
            for _ in 0..n_co { contributors.push(r.read_str()?); }

            let n_cl = r.read_u32()? as usize;
            let mut clues = Vec::with_capacity(n_cl);
            for _ in 0..n_cl {
                let cid = r.read_u32()?;
                let bid = r.read_u32()? as usize;
                let cfl = if is_v3 { r.read_u8()? } else { 0 };
                let lx = r.read_f32()?;
                let lz = r.read_f32()?;
                let wx = r.read_f32()?;
                let wy = r.read_f32()?;
                let wz = r.read_f32()?;
                let kind = r.read_str()?;
                let ctitle = r.read_str()?;
                let ded = r.read_str()?;
                let hid = r.read_bool()?;
                let n_db = r.read_u32()? as usize;
                let mut discovered_by = Vec::with_capacity(n_db);
                for _ in 0..n_db { discovered_by.push(r.read_str()?); }
                clues.push(ClueProp {
                    id: cid,
                    case_id: id,
                    building_id: bid,
                    floor: cfl,
                    lx,
                    lz,
                    world_x: wx,
                    world_y: wy,
                    world_z: wz,
                    kind,
                    title: ctitle,
                    deduction_text: ded,
                    is_hidden_stash: hid,
                    discovered_by,
                });
            }

            self.cases.push(MysteryCase {
                id,
                archetype: arch,
                title,
                summary,
                posted_day: posted,
                patron_id: patron,
                victim_id: victim,
                culprit_id: culprit,
                crime_scene_id: scene,
                motive_category: mcat,
                motive_detail: mdet,
                reward_coin: rc,
                reward_writ: rw,
                hush_bribe_coin: hb,
                status: st,
                clues,
                witness_ids,
                witness_notes,
                contributors,
                confessed: conf,
                resolution_summary: if res_s.is_empty() { None } else { Some(res_s) },
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::stage1_planet::Planet;
    use crate::sim::stage2_region::RegionHistory;
    use crate::sim::stage3_city::City;
    use crate::sim::stage4_society::Society;
    use crate::sim::stage5_live::LiveWorld;

    #[test]
    fn procedural_mysteries_clues_accusation_and_lodging_work() {
        let p = Planet::generate(4242, 3);
        let r = RegionHistory::generate(&p, 0);
        let c = City::generate(&r, r.flagship_settlement_id);
        let mut s = Society::generate(&p, &r, &c);
        let mut live = LiveWorld::new(&c, &s);

        // Two open procedural mysteries exist on startup with 3D physical clues!
        assert!(live.mysteries.open_cases_count() >= 2, "Expected >=2 open cases on start");
        let case_id = live.mysteries.cases[0].id;
        let culprit_id = live.mysteries.cases[0].culprit_id;
        let motive = live.mysteries.cases[0].motive_category.clone();
        let first_clue_id = live.mysteries.cases[0].clues[0].id;

        // Inspect clue as Co-op player 1
        let (cid, _, ded, _) = live.mysteries.inspect_clue("WayfarerA", first_clue_id).unwrap();
        assert_eq!(cid, case_id);
        assert!(!ded.is_empty());

        // Solve case as Co-op player 2 -> both contributors earn Writ Standing!
        let cur_abs = abs_day(live.year, live.day_of_year);
        let (correct, _, reward, contribs, headline) = live
            .mysteries
            .file_accusation("WayfarerB", case_id, culprit_id, &motive, &c, &mut s, &mut live.politics, &mut live.economy, live.year, cur_abs, &mut live.rng)
            .unwrap();
        assert!(correct);
        assert!(reward > 0);
        assert!(headline.is_some());
        assert!(contribs.contains(&"WayfarerA".to_string()));
        assert!(contribs.contains(&"WayfarerB".to_string()));

        // Lodging tab payment & Writ ladder
        let mut coin = 35;
        let msg = live.mysteries.pay_inn_tab("WayfarerA", cur_abs, &mut coin).unwrap();
        assert!(msg.contains("Paid"));
        assert!(coin < 35);

        // Binary MYS2 roundtrip preserves solved cases & wayfarer status
        let mut w = BinWriter::new();
        live.mysteries.write_binary(&mut w);
        let bytes = w.into_bytes();
        let mut br = BinReader::new(&bytes).unwrap();
        let mut copy = MysteryEngine::init(&c, &s, &live.politics, live.year, live.day_of_year, &mut Rng::from_seed(1));
        copy.read_binary_into(&mut br).unwrap();
        assert_eq!(copy.wayfarers.get("WayfarerA").map(|w| w.cases_solved), Some(1));
    }

    #[test]
    fn diegetic_wayfinding_named_streets_physical_inn_and_directions_work() {
        let p = Planet::generate(4242, 3);
        let r = RegionHistory::generate(&p, 0);
        let c = City::generate(&r, r.flagship_settlement_id);
        let s = Society::generate(&p, &r, &c);
        let mut live = LiveWorld::new(&c, &s);

        // 1. Named streets on every road and building, plus physical 3D signposts
        assert!(c.roads.iter().all(|rd| !rd.street_name.is_empty()), "Every road must have a street name");
        assert!(c.buildings.iter().all(|b| !b.street_name.is_empty()), "Every building must have a street name");
        assert!(c.signposts.len() >= 10, "Expected at least 10 physical signposts");
        assert!(c.signposts.iter().any(|sp| sp.kind == "fingerpost"));
        assert!(c.signposts.iter().any(|sp| sp.kind == "street_post"));

        // 2. Player spawns with Home Inn = Wayfarer's Rest Inn (already discovered)
        let pid: u64 = 1;
        let _agent = live.add_player(pid, "Seeker".into(), &c);
        let cur_abs = abs_day(live.year, live.day_of_year);
        let home_id = live.mysteries.wayfarer_mut_city("Seeker", cur_abs, &c).active_lodging_id().expect("Home inn expected");
        let home_b = &c.buildings[home_id];
        assert!(home_b.name.contains("Wayfarer's Rest"), "Default home inn should be Wayfarer's Rest, got {}", home_b.name);

        // 3. Paying inn tab or resting while far away (e.g., Central Plaza) is rejected with street guidance
        live.players.get_mut(&pid).unwrap().x = 0.0;
        live.players.get_mut(&pid).unwrap().z = 0.0;
        let far_err = live.pay_inn_tab_for_player(pid, &c).unwrap_err();
        assert!(far_err.contains(&home_b.name), "Far error should guide player to Home Inn: {far_err}");

        // Standing at the Home Inn succeeds
        live.players.get_mut(&pid).unwrap().x = home_b.x;
        live.players.get_mut(&pid).unwrap().z = home_b.z;
        let ok_pay = live.pay_inn_tab_for_player(pid, &c).unwrap();
        assert!(ok_pay.contains("Paid"));
        let ok_rest = live.rest_at_inn_for_player(pid, &c).unwrap();
        assert!(ok_rest.contains(&home_b.name));

        // 4. Ask Directions returns landmark guidance and pins target in heard_buildings
        let target_b = c.buildings.iter().find(|b| b.id != home_id && b.kind == BuildingKind::MarketHall)
            .or_else(|| c.buildings.iter().find(|b| b.id != home_id))
            .unwrap();
        let npc_id = s.citizens.iter().find(|ct| ct.is_alive()).unwrap().id;
        let dir_payload = live.ask_directions_for_player(pid, npc_id, target_b.id, &c, &s).unwrap();
        assert!(dir_payload.text.contains(&target_b.street_name), "Directions should cite street name: {}", dir_payload.text);
        let wf = live.mysteries.wayfarers.get("Seeker").unwrap();
        assert!(wf.heard_buildings.contains(&target_b.id), "Asking directions should pin target on parchment map");

        // 5. MYS2 binary snapshot roundtrip preserves home_inn_id, discovered & heard buildings
        let mut w = BinWriter::new();
        live.mysteries.write_binary(&mut w);
        let bytes = w.into_bytes();
        let mut br = BinReader::new(&bytes).unwrap();
        let mut copy = MysteryEngine::init(&c, &s, &live.politics, live.year, live.day_of_year, &mut Rng::from_seed(2));
        copy.read_binary_into(&mut br).unwrap();
        let wf_copy = copy.wayfarers.get("Seeker").unwrap();
        assert_eq!(wf_copy.home_inn_id, Some(home_id));
        assert!(wf_copy.discovered_buildings.contains(&home_id));
        assert!(wf_copy.heard_buildings.contains(&target_b.id));
    }

    #[test]
    fn stage7b_archive_census_pinning_witness_sightings_and_address_directions_work() {
        let p = Planet::generate(4242, 3);
        let r = RegionHistory::generate(&p, 0);
        let c = City::generate(&r, r.flagship_settlement_id);
        let s = Society::generate(&p, &r, &c);
        let mut live = LiveWorld::new(&c, &s);
        let pid: u64 = 1;
        let _agent = live.add_player(pid, "Wayfarer".into(), &c);
        let cur_abs = abs_day(live.year, live.day_of_year);

        // 1. Archive Civic Census Roll lists all living citizens with public civic data (and no cloak_color!)
        let roll = live.politics.archive_census_json("Wayfarer", &c, &s, live.year);
        let roll_str = roll.encode();
        assert!(roll_str.contains("\"home_district\""), "Census roll should expose home_district");
        assert!(!roll_str.contains("cloak_color"), "Tax rolls must not leak field-observed cloak_color");

        // 2. Pinning a citizen from Archive sets observed_cloak = None; meeting them in person logs observed_cloak!
        let case0 = live.mysteries.cases[0].clone();
        let cul_id = case0.culprit_id;
        assert!(live.politics.pin_citizen_record("Wayfarer", cul_id, cur_abs, "Pinned from Archive", &s));
        assert!(live.politics.notebooks.get("Wayfarer").unwrap().citizens.get(&cul_id).unwrap().observed_cloak.is_none());

        // 3. Pinned citizen's home address appears automatically in Ask Directions targets!
        let npc_id = case0.witness_ids[0];
        let dlg = live.talk_to_npc(pid, npc_id, "greeting", &c, &s).unwrap();
        let cul_home_name = &c.buildings[s.citizens[cul_id].home_id].name;
        assert!(
            dlg.direction_targets.iter().any(|(_, lbl)| lbl.contains(cul_home_name)),
            "Expected pinned suspect's home address '{cul_home_name}' in Ask Directions targets!"
        );
        // Meeting npc_id in person recorded their observed_cloak!
        assert!(live.politics.notebooks.get("Wayfarer").unwrap().citizens.get(&npc_id).unwrap().observed_cloak.is_some());

        // 4. Distinct role-based witness sightings across multiple witnesses log distinct notes on Case Board!
        assert!(case0.witness_ids.len() >= 2);
        let (sp0, _) = live.mysteries.interview_about_case("Wayfarer", case0.witness_ids[0], &c, &s, &live.politics, live.year).unwrap();
        let (sp1, _) = live.mysteries.interview_about_case("Wayfarer", case0.witness_ids[1], &c, &s, &live.politics, live.year).unwrap();
        assert_ne!(sp0, sp1, "Different witnesses should give distinct observational sightings!");
        assert!(live.mysteries.cases[0].witness_notes.len() >= 2, "Witness sightings must log into case.witness_notes");

        // 5. Inspecting Clue #4 (hidden stash) auto-pins culprit into Notebook!
        if let Some(stash) = case0.clues.iter().find(|cl| cl.is_hidden_stash) {
            let pid2: u64 = 2;
            let _a2 = live.add_player(pid2, "Sleuth".into(), &c);
            let _ = live.inspect_clue_for_player(pid2, stash.id, &s).unwrap();
            assert!(
                live.politics.notebooks.get("Sleuth").unwrap().citizens.contains_key(&cul_id),
                "Inspecting hidden stash must auto-pin the named culprit into Notebook!"
            );
        }

        // 6. Clean Wayfarer label (no "Wayfarer Wayfarer" duplication!)
        assert_eq!(MysteryEngine::wayfarer_label("Wayfarer"), "The Wayfarer");
        assert_eq!(MysteryEngine::wayfarer_label("Ada"), "Wayfarer Ada");

        // 7. Archive-pinned suspect stays prioritized in Ask Directions even with 12+ other Notebook contacts,
        //    and a coworker at Case #2's crime scene discusses Case #2 (not Case #1)!
        if live.mysteries.cases.len() >= 2 {
            let c2 = live.mysteries.cases[1].clone();
            if let Some(cw) = s.living_ids.iter().copied().find(|&id| {
                s.citizens[id].workplace_id == Some(c2.crime_scene_id)
                    && id != c2.culprit_id
                    && id != c2.patron_id
                    && !live.mysteries.cases[0].witness_ids.contains(&id)
            }) {
                let (sp_c2, _) = live
                    .mysteries
                    .interview_about_case("Wayfarer", cw, &c, &s, &live.politics, live.year)
                    .unwrap();
                let c2_scene = &c.buildings[c2.crime_scene_id].name;
                assert!(
                    sp_c2.contains(c2_scene),
                    "Case #2 crime-scene coworker should discuss '{c2_scene}', got: {sp_c2}"
                );
            }
        }
    }
}
