use std::collections::HashMap;

use crate::sim::economy::CityEconomy;
use crate::sim::stage3_city::{BuildingKind, City};
use crate::sim::stage4_society::{Education, KnownFact, LifeEvent, OwnershipRecord, Profession, Society};
use crate::util::binary::{BinReader, BinWriter};
use crate::util::json::Json;
use crate::util::rng::Rng;

// ============================================================================
// Power Structures: Guilds, Great Houses, City Council, Edicts & Ownership
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuildRank {
    Apprentice = 0,
    Journeyman = 1,
    Master = 2,
}

impl GuildRank {
    pub fn as_str(self) -> &'static str {
        match self {
            GuildRank::Apprentice => "Apprentice",
            GuildRank::Journeyman => "Journeyman",
            GuildRank::Master => "Master",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => GuildRank::Apprentice,
            1 => GuildRank::Journeyman,
            _ => GuildRank::Master,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactionKind {
    Guild = 0,
    CivicOrder = 1,
    GreatHouse = 2,
}

impl FactionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            FactionKind::Guild => "Trade Guild",
            FactionKind::CivicOrder => "Civic Order",
            FactionKind::GreatHouse => "Great House",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => FactionKind::Guild,
            1 => FactionKind::CivicOrder,
            _ => FactionKind::GreatHouse,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Faction {
    pub id: usize,
    pub name: String,
    pub kind: FactionKind,
    pub leader_id: Option<usize>,
    pub headquarters_id: Option<usize>,
    pub treasury: i32,
    pub influence: i32, // 0..100
    pub agenda: String,
    pub surname_anchor: Option<String>,
    pub members: Vec<usize>,
    pub allied_factions: Vec<usize>,
    pub rival_factions: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EdictKind {
    MarketTax = 0,
    BreadSubsidy = 1,
    NightWatchExpansion = 2,
    ApprenticeshipCharter = 3,
}

impl EdictKind {
    pub fn id_str(self) -> &'static str {
        match self {
            EdictKind::MarketTax => "market_tax",
            EdictKind::BreadSubsidy => "bread_subsidy",
            EdictKind::NightWatchExpansion => "night_watch",
            EdictKind::ApprenticeshipCharter => "apprenticeship_charter",
        }
    }

    pub fn from_id_str(s: &str) -> Option<Self> {
        match s {
            "market_tax" => Some(EdictKind::MarketTax),
            "bread_subsidy" => Some(EdictKind::BreadSubsidy),
            "night_watch" => Some(EdictKind::NightWatchExpansion),
            "apprenticeship_charter" => Some(EdictKind::ApprenticeshipCharter),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            EdictKind::MarketTax => "Market Levy & Caravan Tariff",
            EdictKind::BreadSubsidy => "Hearth Bread Subsidy & Grain Release",
            EdictKind::NightWatchExpansion => "Expanded Night Watch Patrols",
            EdictKind::ApprenticeshipCharter => "Guild Apprenticeship Charter",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            EdictKind::MarketTax => "Raises civic tariffs (+1s market levy) to fill the Civic Treasury.",
            EdictKind::BreadSubsidy => "Uses Civic Treasury funds to lower bread & stew prices (-1s) and restock hungry hearths.",
            EdictKind::NightWatchExpansion => "Assigns 75% of the City Watch to night patrols to calm unrest.",
            EdictKind::ApprenticeshipCharter => "Doubles craft skill growth and accelerates Apprentice → Master promotions.",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => EdictKind::MarketTax,
            1 => EdictKind::BreadSubsidy,
            2 => EdictKind::NightWatchExpansion,
            _ => EdictKind::ApprenticeshipCharter,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CouncilSeat {
    pub title: String,
    pub holder_id: usize,
    pub faction_id: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct CouncilRecord {
    pub year: u32,
    pub day: u32,
    pub edict: EdictKind,
    pub passed: bool,
    pub summary: String,
    pub votes_for: Vec<String>,
    pub votes_against: Vec<String>,
}

// ============================================================================
// Multi-Axis, Live-Evolving Relationship Graph
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelationKind {
    Acquaintance = 0,
    Kin = 1,
    Spouse = 2,
    Suitor = 3,
    Friend = 4,
    Mentor = 5,
    Apprentice = 6,
    Patron = 7,
    Client = 8,
    Rival = 9,
    Coworker = 10,
}

impl RelationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RelationKind::Acquaintance => "Acquaintance",
            RelationKind::Kin => "Kin",
            RelationKind::Spouse => "Spouse",
            RelationKind::Suitor => "Suitor",
            RelationKind::Friend => "Friend",
            RelationKind::Mentor => "Mentor",
            RelationKind::Apprentice => "Apprentice",
            RelationKind::Patron => "Patron",
            RelationKind::Client => "Client",
            RelationKind::Rival => "Rival",
            RelationKind::Coworker => "Coworker",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => RelationKind::Kin,
            2 => RelationKind::Spouse,
            3 => RelationKind::Suitor,
            4 => RelationKind::Friend,
            5 => RelationKind::Mentor,
            6 => RelationKind::Apprentice,
            7 => RelationKind::Patron,
            8 => RelationKind::Client,
            9 => RelationKind::Rival,
            10 => RelationKind::Coworker,
            _ => RelationKind::Acquaintance,
        }
    }
}

#[derive(Clone, Debug)]
pub struct RelationEdge {
    pub from: usize,
    pub to: usize,
    pub affinity: i16, // -100..=100
    pub trust: u8,     // 0..=100
    pub respect: u8,   // 0..=100
    pub kind: RelationKind,
    pub last_changed_day: u32,
    pub note: String,
}

// ============================================================================
// Personality-Driven Long-Term Goals
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalKind {
    EarnMastership = 0,
    AcquireShopCharter = 1,
    WinCouncilSeat = 2,
    PassGuildEdict = 3,
    CourtPartner = 4,
    SponsorYouth = 5,
    SettleFeud = 6,
    UndermineRival = 7,
    SecureHousehold = 8,
}

impl GoalKind {
    pub fn as_str(self) -> &'static str {
        match self {
            GoalKind::EarnMastership => "Earn Guild Mastership",
            GoalKind::AcquireShopCharter => "Acquire Shop Charter",
            GoalKind::WinCouncilSeat => "Win a Council Seat",
            GoalKind::PassGuildEdict => "Pass Civic Edict",
            GoalKind::CourtPartner => "Court a Partner",
            GoalKind::SponsorYouth => "Sponsor a Youth",
            GoalKind::SettleFeud => "Settle a Feud",
            GoalKind::UndermineRival => "Undermine a Rival",
            GoalKind::SecureHousehold => "Secure Household Pantry",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => GoalKind::EarnMastership,
            1 => GoalKind::AcquireShopCharter,
            2 => GoalKind::WinCouncilSeat,
            3 => GoalKind::PassGuildEdict,
            4 => GoalKind::CourtPartner,
            5 => GoalKind::SponsorYouth,
            6 => GoalKind::SettleFeud,
            7 => GoalKind::UndermineRival,
            _ => GoalKind::SecureHousehold,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CitizenGoal {
    pub citizen_id: usize,
    pub kind: GoalKind,
    pub title: String,
    pub progress: f32, // 0.0..=100.0
    pub target_citizen: Option<usize>,
    pub target_building: Option<usize>,
    pub target_edict: Option<EdictKind>,
    pub started_day: u32,
    pub completed_count: u32,
}

// ============================================================================
// Outsider Player Favors & Fog-of-War Social Notebook
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FavorKind {
    DeliverPetition = 0,
    SupplyScarceGood = 1,
    VouchForTarget = 2,
    SpreadWord = 3,
    QuietRumor = 4,
}

impl FavorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            FavorKind::DeliverPetition => "Deliver Petition",
            FavorKind::SupplyScarceGood => "Supply Goods",
            FavorKind::VouchForTarget => "Vouch in Person",
            FavorKind::SpreadWord => "Spread Word",
            FavorKind::QuietRumor => "Quiet Rumor",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => FavorKind::DeliverPetition,
            1 => FavorKind::SupplyScarceGood,
            2 => FavorKind::VouchForTarget,
            3 => FavorKind::SpreadWord,
            _ => FavorKind::QuietRumor,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ActiveFavor {
    pub id: u32,
    pub patron_id: usize,
    pub kind: FavorKind,
    pub title: String,
    pub description: String,
    pub target_citizen: Option<usize>,
    pub target_building: Option<usize>,
    pub good_id: Option<String>,
    pub good_qty: i32,
    pub reward_coin: i32,
    pub faction_id: Option<usize>,
    pub created_day: u32,
    pub completed: bool,
}

#[derive(Clone, Debug)]
pub struct KnownCitizenIntel {
    pub citizen_id: usize,
    pub first_met_day: u32,
    pub last_observed_day: u32,
    pub observed_rank: String,
    pub observed_guild: Option<String>,
    pub observed_house: Option<String>,
    pub observed_cloak: Option<String>, // Field-observed only when met in person (NOT in Archive tax rolls!)
    pub observed_goal_title: Option<String>,
    pub observed_goal_progress: Option<u8>,
    pub last_delta_note: Option<String>,
    pub player_note: String,
}

#[derive(Clone, Debug)]
pub struct KnownEdgeIntel {
    pub from: usize,
    pub to: usize,
    pub observed_day: u32,
    pub observed_kind: String,
    pub observed_affinity: i16,
    pub observed_trust: u8,
    pub observed_respect: u8,
    pub source: String,
    pub last_delta_note: Option<String>,
}

#[derive(Clone, Debug)]
pub struct HeirEvaluation {
    pub heir_id: usize,
    pub heir_name: String,
    pub heir_reason: String,
    pub heir_score: i32,
    pub runner_up_id: Option<usize>,
    pub runner_up_name: Option<String>,
    pub runner_up_reason: Option<String>,
    pub runner_up_score: Option<i32>,
    pub contested: bool,
    pub apprentice_overrides_kin: bool,
}

#[derive(Clone, Debug)]
pub struct KnownBuildingIntel {
    pub building_id: usize,
    pub first_visited_day: u32,
    pub last_observed_day: u32,
    pub deep_unlocked: bool,
    pub observed_proprietor: Option<String>,
    pub observed_heir: Option<String>,
    pub last_delta_note: Option<String>,
    pub player_note: String,
}

#[derive(Clone, Debug, Default)]
pub struct PlayerNotebook {
    pub civic_charter_unlocked: bool,
    pub civic_observed_day: u32,
    pub faction_standing: HashMap<usize, i32>, // faction_id -> -50..=100
    pub citizens: HashMap<usize, KnownCitizenIntel>,
    pub edges: HashMap<(usize, usize), KnownEdgeIntel>,
    pub buildings: HashMap<usize, KnownBuildingIntel>,
    pub favors: Vec<ActiveFavor>,
    pub next_favor_id: u32,
}

impl PlayerNotebook {
    pub fn new() -> Self {
        Self {
            civic_charter_unlocked: false,
            civic_observed_day: 0,
            faction_standing: HashMap::new(),
            citizens: HashMap::new(),
            edges: HashMap::new(),
            buildings: HashMap::new(),
            favors: Vec::new(),
            next_favor_id: 1,
        }
    }

    pub fn adjust_standing(&mut self, faction_id: usize, delta: i32) {
        let e = self.faction_standing.entry(faction_id).or_insert(0);
        *e = (*e + delta).clamp(-50, 100);
    }
}

// ============================================================================
// Top-Level CityPolitics Orchestrator
// ============================================================================

#[derive(Clone, Debug)]
pub struct CityPolitics {
    pub civic_treasury: i32,
    pub factions: Vec<Faction>,
    pub council: Vec<CouncilSeat>,
    pub council_hall_id: usize,
    pub active_edicts: HashMap<EdictKind, bool>,
    pub council_history: Vec<CouncilRecord>,
    pub pending_edict: EdictKind,
    pub player_lobby_bias: HashMap<EdictKind, i32>, // +/- influence from player petitions
    pub last_council_abs_day: u32,
    pub shop_owners: HashMap<usize, usize>,         // building_id -> citizen_id
    pub ownership_history: HashMap<usize, Vec<OwnershipRecord>>, // Multi-generation building proprietorship history!
    pub citizen_ranks: HashMap<usize, GuildRank>,   // citizen_id -> GuildRank
    pub citizen_guild: HashMap<usize, usize>,       // citizen_id -> faction_id (Guild/CivicOrder)
    pub citizen_house: HashMap<usize, usize>,       // citizen_id -> faction_id (GreatHouse)
    pub relations: HashMap<(usize, usize), RelationEdge>,
    pub goals: HashMap<usize, CitizenGoal>,
    pub notebooks: HashMap<String, PlayerNotebook>, // keyed by player_name so progress persists across reconnects!
}

pub fn abs_day(year: u32, day_of_year: u32) -> u32 {
    year.saturating_mul(120).saturating_add(day_of_year)
}

pub fn staleness_label(age_days: u32) -> &'static str {
    if age_days <= 3 {
        "fresh"
    } else if age_days <= 6 {
        "aging"
    } else {
        "stale"
    }
}

impl CityPolitics {
    pub fn init(city: &City, society: &Society, year: u32, day_of_year: u32, rng: &mut Rng) -> Self {
        let cur_abs = abs_day(year, day_of_year);
        let find_b = |kind: BuildingKind| -> Option<usize> {
            city.buildings.iter().find(|b| b.kind == kind).map(|b| b.id)
        };
        let keep_id = find_b(BuildingKind::Keep)
            .or_else(|| find_b(BuildingKind::GuildHall))
            .unwrap_or(0);
        let guild_hall_id = find_b(BuildingKind::GuildHall).unwrap_or(keep_id);
        let market_id = find_b(BuildingKind::MarketHall).unwrap_or(guild_hall_id);
        let bakery_id = find_b(BuildingKind::Bakery).unwrap_or(market_id);
        let guardhouse_id = find_b(BuildingKind::Guardhouse).unwrap_or(keep_id);
        let archive_id = find_b(BuildingKind::Archive).unwrap_or(keep_id);

        // 1. Create the 5 Civic Orders & Trade Guilds
        let mut factions = vec![
            Faction {
                id: 0,
                name: "Craftsman's Guild".into(),
                kind: FactionKind::Guild,
                leader_id: None,
                headquarters_id: Some(guild_hall_id),
                treasury: 320,
                influence: 64,
                agenda: "Protect workshop standards and expand apprenticeships".into(),
                surname_anchor: None,
                members: Vec::new(),
                allied_factions: vec![1],
                rival_factions: vec![2],
            },
            Faction {
                id: 1,
                name: "Provisions & Hearth Guild".into(),
                kind: FactionKind::Guild,
                leader_id: None,
                headquarters_id: Some(bakery_id),
                treasury: 260,
                influence: 58,
                agenda: "Keep grain flowing and hearth bread affordable".into(),
                surname_anchor: None,
                members: Vec::new(),
                allied_factions: vec![0],
                rival_factions: Vec::new(),
            },
            Faction {
                id: 2,
                name: "Merchant Consortium".into(),
                kind: FactionKind::Guild,
                leader_id: None,
                headquarters_id: Some(market_id),
                treasury: 480,
                influence: 72,
                agenda: "Grow caravan trade, keep tariffs low, and control warehouse charters".into(),
                surname_anchor: None,
                members: Vec::new(),
                allied_factions: Vec::new(),
                rival_factions: vec![0],
            },
            Faction {
                id: 3,
                name: "City Watch".into(),
                kind: FactionKind::CivicOrder,
                leader_id: None,
                headquarters_id: Some(guardhouse_id),
                treasury: 210,
                influence: 55,
                agenda: "Maintain ward order, gate patrols, and safe streets after dusk".into(),
                surname_anchor: None,
                members: Vec::new(),
                allied_factions: vec![4],
                rival_factions: Vec::new(),
            },
            Faction {
                id: 4,
                name: "Order of the Grand Archive".into(),
                kind: FactionKind::CivicOrder,
                leader_id: None,
                headquarters_id: Some(archive_id),
                treasury: 190,
                influence: 50,
                agenda: "Preserve charters, educate youths, and chronicle lineage rolls".into(),
                surname_anchor: None,
                members: Vec::new(),
                allied_factions: vec![3],
                rival_factions: Vec::new(),
            },
        ];

        // 2. Identify the 3–4 oldest / largest multi-generation surnames as Great Dynastic Houses!
        let mut surname_stats: HashMap<String, (usize, u32, usize)> = HashMap::new(); // (living_cnt, min_birth, total_cnt)
        for c in &society.citizens {
            let entry = surname_stats
                .entry(c.surname.clone())
                .or_insert((0, u32::MAX, 0));
            if c.is_alive() {
                entry.0 += 1;
            }
            entry.1 = entry.1.min(c.birth_year);
            entry.2 += 1;
        }
        let mut ranked_surnames: Vec<(String, usize, u32, usize)> = surname_stats
            .into_iter()
            .filter(|(_, (liv, _, _))| *liv >= 4)
            .map(|(s, (liv, min_b, tot))| (s, liv, min_b, tot))
            .collect();
        ranked_surnames.sort_by(|a, b| (b.1 * 3 + b.3).cmp(&(a.1 * 3 + a.3)).then_with(|| a.2.cmp(&b.2)));

        let house_agendas = [
            "Guard ancestral trade privileges and old-ward charters",
            "Champion civic stability, granary reserves, and the Watch",
            "Expand merchant patronage and build ties on the Council",
            "Sponsor scriptorium scholars and guild masterships",
        ];
        let house_start_idx = factions.len();
        for (hi, (surname, liv, _, _)) in ranked_surnames.into_iter().take(4).enumerate() {
            let fid = factions.len();
            factions.push(Faction {
                id: fid,
                name: format!("House {surname}"),
                kind: FactionKind::GreatHouse,
                leader_id: None,
                headquarters_id: None,
                treasury: 300 + (liv as i32) * 18,
                influence: (52 + (liv as i32) * 2).min(88),
                agenda: house_agendas[hi % house_agendas.len()].to_string(),
                surname_anchor: Some(surname),
                members: Vec::new(),
                allied_factions: Vec::new(),
                rival_factions: Vec::new(),
            });
        }
        // Pair top two houses as traditional political rivals, and 2nd/3rd as cautious allies
        if factions.len() >= house_start_idx + 2 {
            let h0 = house_start_idx;
            let h1 = house_start_idx + 1;
            factions[h0].rival_factions.push(h1);
            factions[h1].rival_factions.push(h0);
        }
        if factions.len() >= house_start_idx + 4 {
            let h2 = house_start_idx + 2;
            let h3 = house_start_idx + 3;
            factions[h2].allied_factions.push(h3);
            factions[h3].allied_factions.push(h2);
        }

        // 3. Assign Guilds, Great Houses, and Guild Ranks to every living citizen
        let mut citizen_guild: HashMap<usize, usize> = HashMap::new();
        let mut citizen_house: HashMap<usize, usize> = HashMap::new();
        let mut citizen_ranks: HashMap<usize, GuildRank> = HashMap::new();

        for &cid in &society.living_ids {
            let c = &society.citizens[cid];
            let age = c.age(year);
            let gid = match c.profession {
                Profession::Blacksmith | Profession::Carpenter | Profession::Weaver | Profession::Apothecary => Some(0),
                Profession::Baker | Profession::Farmer | Profession::Tavernkeeper => Some(1),
                Profession::Merchant | Profession::Guildmaster | Profession::Laborer => Some(2),
                Profession::Guard => Some(3),
                Profession::Archivist | Profession::Scribe | Profession::Steward => Some(4),
                Profession::Child | Profession::Elder => None,
            };
            if let Some(g) = gid {
                citizen_guild.insert(cid, g);
                factions[g].members.push(cid);
            }
            if let Some(hf) = factions.iter_mut().find(|f| f.surname_anchor.as_deref() == Some(c.surname.as_str())) {
                citizen_house.insert(cid, hf.id);
                hf.members.push(cid);
            }

            let rank = if c.profession == Profession::Child || age < 22 || c.craft_skill < 42 {
                GuildRank::Apprentice
            } else if matches!(c.profession, Profession::Guildmaster | Profession::Steward)
                || (age >= 36 && c.craft_skill >= 66)
                || (age >= 44 && c.lore_skill >= 65)
            {
                GuildRank::Master
            } else {
                GuildRank::Journeyman
            };
            citizen_ranks.insert(cid, rank);
        }

        // 4. Sync Shop Proprietors from Stage 4's multi-generation building_history (falling back to top worker if vacant)
        let mut ownership_history = society.building_history.clone();
        let mut shop_owners: HashMap<usize, usize> = HashMap::new();
        for b in &city.buildings {
            if !b.kind.is_workplace() {
                continue;
            }
            let hist_owner = ownership_history
                .get(&b.id)
                .and_then(|h| h.last())
                .filter(|r| r.to_year.is_none() && society.citizens[r.owner_id].is_alive())
                .map(|r| r.owner_id);
            let owner_opt = hist_owner.or_else(|| {
                society
                    .living_ids
                    .iter()
                    .copied()
                    .filter(|&cid| society.citizens[cid].workplace_id == Some(b.id))
                    .max_by_key(|&cid| {
                        let c = &society.citizens[cid];
                        let rscore = (*citizen_ranks.get(&cid).unwrap_or(&GuildRank::Apprentice) as i32) * 50;
                        rscore + c.craft_skill as i32 + c.lore_skill as i32 / 2 + (c.age(year) as i32) / 2
                    })
            });
            if let Some(owner_cid) = owner_opt {
                shop_owners.insert(b.id, owner_cid);
                citizen_ranks.insert(owner_cid, GuildRank::Master);
                if hist_owner.is_none() {
                    ownership_history.entry(b.id).or_default().push(OwnershipRecord {
                        owner_id: owner_cid,
                        owner_name: society.citizens[owner_cid].full_name(),
                        from_year: year,
                        to_year: None,
                        how_acquired: "Guild Charter".into(),
                    });
                }
            }
        }

        // 5. Elect initial Faction Leaders & Seat the 6-Member City Council
        for f in &mut factions {
            let best_leader = f
                .members
                .iter()
                .copied()
                .filter(|&cid| society.citizens[cid].age(year) >= 24)
                .max_by_key(|&cid| {
                    let c = &society.citizens[cid];
                    let rscore = (*citizen_ranks.get(&cid).unwrap_or(&GuildRank::Apprentice) as i32) * 35;
                    let prof_bonus = match c.profession {
                        Profession::Steward | Profession::Guildmaster => 60,
                        Profession::Archivist | Profession::Merchant => 25,
                        _ => 0,
                    };
                    rscore + prof_bonus + c.personality.ambition as i32 + c.craft_skill as i32 / 2 + c.coin / 10
                });
            f.leader_id = best_leader;
            if f.kind == FactionKind::GreatHouse {
                if let Some(lid) = best_leader {
                    f.headquarters_id = Some(society.citizens[lid].home_id);
                }
            }
        }

        let pick_council_holder = |pref_prof: Profession, fallback_faction: usize, used: &[usize]| -> usize {
            society
                .living_ids
                .iter()
                .copied()
                .filter(|&cid| !used.contains(&cid) && society.citizens[cid].profession == pref_prof)
                .max_by_key(|&cid| {
                    let c = &society.citizens[cid];
                    c.personality.ambition as i32 + c.lore_skill as i32 + c.craft_skill as i32 + c.age(year) as i32
                })
                .or_else(|| {
                    factions
                        .get(fallback_faction)
                        .and_then(|f| f.leader_id)
                        .filter(|cid| !used.contains(cid))
                })
                .or_else(|| {
                    society
                        .living_ids
                        .iter()
                        .copied()
                        .find(|cid| !used.contains(cid) && society.citizens[*cid].age(year) >= 25)
                })
                .unwrap_or(0)
        };

        let mut council = Vec::new();
        let mut used_holders = Vec::new();
        let seats_spec = [
            ("Chief Steward", Profession::Steward, 4usize),
            ("Master of Crafts", Profession::Guildmaster, 0usize),
            ("Master of Provisions", Profession::Baker, 1usize),
            ("Merchant Syndic", Profession::Merchant, 2usize),
            ("Captain of the Watch", Profession::Guard, 3usize),
            ("Chief Archivist", Profession::Archivist, 4usize),
        ];
        for (title, prof, fid) in seats_spec {
            let holder = pick_council_holder(prof, fid, &used_holders);
            used_holders.push(holder);
            council.push(CouncilSeat {
                title: title.to_string(),
                holder_id: holder,
                faction_id: Some(fid),
            });
        }
        for seat in &council {
            if let Some(fid) = seat.faction_id {
                if fid < 5 && factions[fid].leader_id.is_none() {
                    factions[fid].leader_id = Some(seat.holder_id);
                }
            }
        }

        // 6. Seed Multi-Axis Relationship Graph from Stage 4 family/friends/rivals/workplace hierarchy
        let mut relations: HashMap<(usize, usize), RelationEdge> = HashMap::new();
        let mut insert_edge = |from: usize, to: usize, aff: i16, tr: u8, resp: u8, kind: RelationKind, note: &str| {
            if from == to {
                return;
            }
            relations.entry((from, to)).or_insert(RelationEdge {
                from,
                to,
                affinity: aff,
                trust: tr,
                respect: resp,
                kind,
                last_changed_day: cur_abs,
                note: note.to_string(),
            });
        };

        for &cid in &society.living_ids {
            let c = &society.citizens[cid];
            if let Some(sp) = c.spouse_id {
                if society.citizens[sp].is_alive() {
                    insert_edge(cid, sp, 78, 82, 74, RelationKind::Spouse, "Married partner");
                }
            }
            if let Some((pa, pb)) = c.parents {
                if society.citizens[pa].is_alive() {
                    insert_edge(cid, pa, 66, 75, 78, RelationKind::Kin, "Parent");
                    insert_edge(pa, cid, 72, 70, 62, RelationKind::Kin, "Child");
                }
                if society.citizens[pb].is_alive() {
                    insert_edge(cid, pb, 66, 75, 78, RelationKind::Kin, "Parent");
                    insert_edge(pb, cid, 72, 70, 62, RelationKind::Kin, "Child");
                }
            }
            for &fid in &c.friends {
                if society.citizens[fid].is_alive() {
                    let aff = rng.range_i32(45, 74) as i16;
                    let tr = rng.range_i32(52, 78) as u8;
                    let resp = rng.range_i32(48, 75) as u8;
                    insert_edge(cid, fid, aff, tr, resp, RelationKind::Friend, "Trusted friend");
                }
            }
            for &rid in &c.rivals {
                if society.citizens[rid].is_alive() {
                    let aff = rng.range_i32(-72, -38) as i16;
                    let tr = rng.range_i32(8, 26) as u8;
                    let resp = rng.range_i32(18, 52) as u8;
                    insert_edge(cid, rid, aff, tr, resp, RelationKind::Rival, "Bitter rivalry");
                }
            }
            // Mentor / Apprentice links inside shared workshops
            if let Some(wid) = c.workplace_id {
                if let Some(&owner_id) = shop_owners.get(&wid) {
                    if owner_id != cid && society.citizens[owner_id].is_alive() {
                        let my_rank = *citizen_ranks.get(&cid).unwrap_or(&GuildRank::Apprentice);
                        if my_rank == GuildRank::Apprentice {
                            insert_edge(cid, owner_id, 34, 62, 76, RelationKind::Mentor, "Workshop master");
                            insert_edge(owner_id, cid, 28, 54, 48, RelationKind::Apprentice, "Workshop apprentice");
                        } else {
                            insert_edge(cid, owner_id, 22, 55, 64, RelationKind::Patron, "Shop proprietor");
                            insert_edge(owner_id, cid, 20, 56, 58, RelationKind::Client, "Senior hand");
                        }
                    }
                }
            }
        }
        // Automatic Coworker edges between all peer staff sharing a workplace!
        let mut by_workplace: HashMap<usize, Vec<usize>> = HashMap::new();
        for &cid in &society.living_ids {
            if let Some(wid) = society.citizens[cid].workplace_id {
                by_workplace.entry(wid).or_default().push(cid);
            }
        }
        for (wid, workers) in by_workplace {
            let wname = city.buildings[wid].name.clone();
            for i in 0..workers.len() {
                for j in (i + 1)..workers.len() {
                    let a = workers[i];
                    let b = workers[j];
                    let pa = &society.citizens[a].personality;
                    let pb = &society.citizens[b].personality;
                    let compat = 24
                        - ((pa.honesty as i32 - pb.honesty as i32).abs() / 5)
                        - ((pa.greed as i32 - pb.greed as i32).abs() / 6)
                        + ((pa.empathy as i32 + pb.empathy as i32) / 14);
                    let aff = compat.clamp(-18, 52) as i16;
                    let tr = (42 + compat / 2).clamp(18, 78) as u8;
                    let resp = (44 + (society.citizens[b].craft_skill as i32) / 4).clamp(25, 82) as u8;
                    let note = format!("Coworker at {wname}");
                    insert_edge(a, b, aff, tr, resp, RelationKind::Coworker, &note);
                    let resp_ba = (44 + (society.citizens[a].craft_skill as i32) / 4).clamp(25, 82) as u8;
                    insert_edge(b, a, aff, tr, resp_ba, RelationKind::Coworker, &note);
                }
            }
        }
        // Connect Councilors to one another (respect/cautious politics)
        for i in 0..council.len() {
            for j in 0..council.len() {
                if i == j {
                    continue;
                }
                let a = council[i].holder_id;
                let b = council[j].holder_id;
                let fa = council[i].faction_id;
                let fb = council[j].faction_id;
                let rivals = fa.zip(fb).map(|(x, y)| factions[x].rival_factions.contains(&y)).unwrap_or(false);
                let (aff, tr, resp, kind, note) = if rivals {
                    (-22, 28, 54, RelationKind::Acquaintance, "Political counterweight on Council")
                } else {
                    (18, 52, 66, RelationKind::Acquaintance, "Fellow City Councilor")
                };
                insert_edge(a, b, aff, tr, resp, kind, note);
            }
        }

        let mut active_edicts = HashMap::new();
        active_edicts.insert(EdictKind::MarketTax, false);
        active_edicts.insert(EdictKind::BreadSubsidy, false);
        active_edicts.insert(EdictKind::NightWatchExpansion, false);
        active_edicts.insert(EdictKind::ApprenticeshipCharter, true); // Starts with Guild Apprenticeship active!

        let mut pol = Self {
            civic_treasury: 640,
            factions,
            council,
            council_hall_id: keep_id,
            active_edicts,
            council_history: Vec::new(),
            pending_edict: EdictKind::BreadSubsidy,
            player_lobby_bias: HashMap::new(),
            last_council_abs_day: cur_abs.saturating_sub(day_of_year % 5),
            shop_owners,
            ownership_history,
            citizen_ranks,
            citizen_guild,
            citizen_house,
            relations,
            goals: HashMap::new(),
            notebooks: HashMap::new(),
        };

        // 7. Assign personality-driven long-term goals to every living citizen!
        for &cid in &society.living_ids {
            let goal = pol.choose_goal_for(cid, city, society, year, cur_abs, rng);
            pol.goals.insert(cid, goal);
        }

        // 8. Seed live Succession Tensions where a trusted apprentice edges out an owner's child (or vice versa in a close race)!
        let owned_shops: Vec<(usize, usize)> = pol.shop_owners.iter().map(|(&b, &o)| (b, o)).collect();
        for (bid, _oid) in owned_shops {
            if let Some(eval) = pol.evaluate_succession(bid, city, society) {
                if eval.contested {
                    if let Some(rid) = eval.runner_up_id {
                        let bname = city.buildings[bid].name.clone();
                        let hname = eval.heir_name.clone();
                        // Create a subtle succession rivalry edge between runner-up and heir apparent
                        if let Some(edge) = pol.relations.get_mut(&(rid, eval.heir_id)) {
                            if !matches!(edge.kind, RelationKind::Spouse) {
                                edge.affinity = (edge.affinity - 26).max(-80);
                                edge.note = format!("Contested heir tension over {bname}");
                            }
                        } else {
                            pol.relations.insert((rid, eval.heir_id), RelationEdge {
                                from: rid,
                                to: eval.heir_id,
                                affinity: -28,
                                trust: 22,
                                respect: 42,
                                kind: RelationKind::Rival,
                                last_changed_day: cur_abs,
                                note: format!("Succession rival over {bname}"),
                            });
                        }
                        // Runner-up actively pursues the shop charter!
                        if let Some(g) = pol.goals.get_mut(&rid) {
                            g.kind = GoalKind::AcquireShopCharter;
                            g.title = format!("Contest {hname} for {bname}'s charter");
                            g.target_citizen = Some(eval.heir_id);
                            g.target_building = Some(bid);
                        }
                    }
                }
            }
        }

        pol
    }

    /// Weighted Kin-vs-Trusted-Apprentice succession scoring for any owned workplace!
    /// A skilled, highly trusted apprentice/journeyman can override an unskilled or untrustworthy family heir.
    pub fn evaluate_succession(&self, bid: usize, city: &City, society: &Society) -> Option<HeirEvaluation> {
        let &owner_id = self.shop_owners.get(&bid)?;
        let owner = society.citizens.get(owner_id)?;
        let bkind = city.buildings.get(bid)?.kind;

        let mut candidates: Vec<(usize, i32, String, bool)> = Vec::new(); // (cid, score, reason, is_kin)

        // 1. Adult Kin (children & spouse)
        let mut kin_ids: Vec<usize> = owner.children.clone();
        if let Some(sp) = owner.spouse_id {
            if !kin_ids.contains(&sp) {
                kin_ids.push(sp);
            }
        }
        for kid in kin_ids {
            let kc = &society.citizens[kid];
            if !kc.is_alive() || matches!(kc.profession, Profession::Child | Profession::Elder) {
                continue;
            }
            let same_trade = kc.profession.preferred_building() == bkind;
            let works_here = kc.workplace_id == Some(bid);
            let edge = self.relations.get(&(owner_id, kid));
            let tr = edge.map(|e| e.trust as f32).unwrap_or(55.0);
            let aff = edge.map(|e| e.affinity as f32).unwrap_or(40.0);

            let mut sc = 50.0
                + if same_trade { 24.0 } else { 0.0 }
                + if works_here { 18.0 } else { 0.0 }
                + kc.craft_skill as f32 * 0.55
                + kc.personality.honesty as f32 * 0.38
                + tr * 0.25
                + aff * 0.18;
            let mut tags = Vec::new();
            if owner.spouse_id == Some(kid) {
                tags.push("Spouse");
            } else {
                tags.push("Family Heir");
            }
            if works_here {
                tags.push("works in shop");
            } else if same_trade {
                tags.push("same trade");
            }
            if kc.craft_skill < 42 {
                sc -= 24.0;
                tags.push("unskilled");
            }
            if kc.personality.honesty < 38 || tr < 35.0 {
                sc -= 26.0;
                tags.push("low trust");
            }
            candidates.push((kid, sc.round() as i32, tags.join(", "), true));
        }

        // 2. Coworkers / Apprentices / Journeymen in the shop
        for &wid_cid in &society.living_ids {
            if wid_cid == owner_id || candidates.iter().any(|(id, _, _, _)| *id == wid_cid) {
                continue;
            }
            let wc = &society.citizens[wid_cid];
            if wc.workplace_id != Some(bid) {
                continue;
            }
            let edge = self.relations.get(&(owner_id, wid_cid));
            let tr = edge.map(|e| e.trust as f32).unwrap_or(52.0);
            let resp = edge.map(|e| e.respect as f32).unwrap_or(50.0);
            let aff = edge.map(|e| e.affinity as f32).unwrap_or(22.0);
            let rank = self.citizen_rank(wid_cid);

            let sc = 34.0
                + wc.craft_skill as f32 * 0.85
                + wc.personality.honesty as f32 * 0.42
                + tr * 0.38
                + resp * 0.28
                + aff * 0.18
                + if rank == GuildRank::Journeyman { 8.0 } else if rank == GuildRank::Master { 12.0 } else { 0.0 };
            let reason = format!(
                "Trusted {} (skill {}, trust {})",
                rank.as_str(),
                wc.craft_skill,
                tr.round() as i32
            );
            candidates.push((wid_cid, sc.round() as i32, reason, false));
        }

        candidates.sort_by(|a, b| b.1.cmp(&a.1));
        let (hid, hscore, hreason, his_kin) = candidates.first()?.clone();
        let runner = candidates.get(1).cloned();
        let apprentice_overrides_kin = !his_kin && candidates.iter().skip(1).any(|(_, _, _, is_k)| *is_k);
        let contested = runner
            .as_ref()
            .map(|(_, rscore, _, _)| (hscore - *rscore) <= 18 || apprentice_overrides_kin)
            .unwrap_or(false);

        let final_reason = if apprentice_overrides_kin {
            format!("{hreason} — overrides family heir")
        } else {
            hreason
        };

        Some(HeirEvaluation {
            heir_id: hid,
            heir_name: society.citizens[hid].full_name(),
            heir_reason: final_reason,
            heir_score: hscore,
            runner_up_id: runner.as_ref().map(|r| r.0),
            runner_up_name: runner.as_ref().map(|r| society.citizens[r.0].full_name()),
            runner_up_reason: runner.as_ref().map(|r| r.2.clone()),
            runner_up_score: runner.as_ref().map(|r| r.1),
            contested,
            apprentice_overrides_kin,
        })
    }

    pub fn is_council_day(&self, day_of_year: u32) -> bool {
        day_of_year % 5 == 0
    }

    pub fn days_until_council(&self, day_of_year: u32) -> u32 {
        let rem = day_of_year % 5;
        if rem == 0 { 0 } else { 5 - rem }
    }

    pub fn is_councilor(&self, cid: usize) -> Option<&CouncilSeat> {
        self.council.iter().find(|s| s.holder_id == cid)
    }

    pub fn edict_active(&self, kind: EdictKind) -> bool {
        self.active_edicts.get(&kind).copied().unwrap_or(false)
    }

    pub fn sync_economy_modifiers(&self, econ: &mut CityEconomy) {
        econ.tax_modifier = if self.edict_active(EdictKind::MarketTax) { 1 } else { 0 };
        econ.bread_subsidy_active = self.edict_active(EdictKind::BreadSubsidy);
    }

    pub fn citizen_guild_name(&self, cid: usize) -> Option<String> {
        self.citizen_guild.get(&cid).map(|&fid| self.factions[fid].name.clone())
    }

    pub fn citizen_house_name(&self, cid: usize) -> Option<String> {
        self.citizen_house.get(&cid).map(|&fid| self.factions[fid].name.clone())
    }

    pub fn citizen_rank(&self, cid: usize) -> GuildRank {
        self.citizen_ranks.get(&cid).copied().unwrap_or(GuildRank::Apprentice)
    }

    /// Pick a coherent, personality-driven long-term ambition for a citizen.
    pub fn choose_goal_for(
        &self,
        cid: usize,
        city: &City,
        society: &Society,
        year: u32,
        cur_abs: u32,
        rng: &mut Rng,
    ) -> CitizenGoal {
        let c = &society.citizens[cid];
        let age = c.age(year);
        let p = &c.personality;
        let rank = self.citizen_rank(cid);
        let is_owner = self.shop_owners.values().any(|&oid| oid == cid);
        let is_councilor = self.is_councilor(cid).is_some();

        // 1. Councilors champion a civic edict for the upcoming weekly session
        if is_councilor {
            let edict = match c.profession {
                Profession::Guard => EdictKind::NightWatchExpansion,
                Profession::Baker | Profession::Farmer => EdictKind::BreadSubsidy,
                Profession::Merchant => EdictKind::MarketTax,
                _ => EdictKind::ApprenticeshipCharter,
            };
            return CitizenGoal {
                citizen_id: cid,
                kind: GoalKind::PassGuildEdict,
                title: format!("Rally votes for {}", edict.title()),
                progress: rng.range_f32(18.0, 42.0),
                target_citizen: self.council.first().map(|s| s.holder_id).filter(|&h| h != cid),
                target_building: Some(self.council_hall_id),
                target_edict: Some(edict),
                started_day: cur_abs,
                completed_count: 0,
            };
        }

        // 2. Rival-driven ambitions (Settle Feud vs. Undermine Rival)
        if let Some(&rid) = c.rivals.iter().find(|&&r| society.citizens[r].is_alive()) {
            let rname = society.citizens[rid].full_name();
            if p.empathy >= 62 || p.honesty >= 70 {
                return CitizenGoal {
                    citizen_id: cid,
                    kind: GoalKind::SettleFeud,
                    title: format!("Mend old feud with {rname}"),
                    progress: rng.range_f32(10.0, 28.0),
                    target_citizen: Some(rid),
                    target_building: None,
                    target_edict: None,
                    started_day: cur_abs,
                    completed_count: 0,
                };
            } else if p.ambition >= 64 || p.greed >= 66 {
                return CitizenGoal {
                    citizen_id: cid,
                    kind: GoalKind::UndermineRival,
                    title: format!("Undermine {rname}'s standing"),
                    progress: rng.range_f32(12.0, 32.0),
                    target_citizen: Some(rid),
                    target_building: None,
                    target_edict: None,
                    started_day: cur_abs,
                    completed_count: 0,
                };
            }
        }

        // 3. Unmarried young/middle adults may court a compatible partner!
        if c.spouse_id.is_none() && (19..=44).contains(&age) && (p.empathy >= 48 || rng.chance(0.32)) {
            let candidate = society
                .living_ids
                .iter()
                .copied()
                .filter(|&oid| {
                    if oid == cid {
                        return false;
                    }
                    let o = &society.citizens[oid];
                    let oage = o.age(year);
                    o.spouse_id.is_none()
                        && (19..=46).contains(&oage)
                        && oage.abs_diff(age) <= 10
                        && o.surname != c.surname
                        && !c.rivals.contains(&oid)
                })
                .nth(cid % 7);
            if let Some(target_id) = candidate {
                let tname = society.citizens[target_id].full_name();
                return CitizenGoal {
                    citizen_id: cid,
                    kind: GoalKind::CourtPartner,
                    title: format!("Court {tname}"),
                    progress: rng.range_f32(15.0, 38.0),
                    target_citizen: Some(target_id),
                    target_building: None,
                    target_edict: None,
                    started_day: cur_abs,
                    completed_count: 0,
                };
            }
        }

        // 4. Ambitious Masters angle for a Council Seat or Shop Charter
        if rank == GuildRank::Master && p.ambition >= 62 {
            if is_owner {
                return CitizenGoal {
                    citizen_id: cid,
                    kind: GoalKind::WinCouncilSeat,
                    title: "Earn appointment to the City Council".into(),
                    progress: rng.range_f32(14.0, 35.0),
                    target_citizen: self.council.first().map(|s| s.holder_id),
                    target_building: Some(self.council_hall_id),
                    target_edict: None,
                    started_day: cur_abs,
                    completed_count: 0,
                };
            } else if let Some(wid) = c.workplace_id {
                let wname = city.buildings[wid].name.clone();
                return CitizenGoal {
                    citizen_id: cid,
                    kind: GoalKind::AcquireShopCharter,
                    title: format!("Acquire Master Charter for {wname}"),
                    progress: rng.range_f32(12.0, 32.0),
                    target_citizen: self.shop_owners.get(&wid).copied().filter(|&o| o != cid),
                    target_building: Some(wid),
                    target_edict: None,
                    started_day: cur_abs,
                    completed_count: 0,
                };
            }
        }

        // 5. Apprentices & Journeymen aim to earn Guild Mastership
        if c.workplace_id.is_some() && rank != GuildRank::Master && age >= 16 {
            let wid = c.workplace_id.unwrap();
            let wname = city.buildings[wid].name.clone();
            return CitizenGoal {
                citizen_id: cid,
                kind: GoalKind::EarnMastership,
                title: format!("Earn {} rank at {wname}", if rank == GuildRank::Apprentice { "Journeyman" } else { "Master" }),
                progress: (c.craft_skill as f32 * 0.45).clamp(8.0, 48.0),
                target_citizen: self.shop_owners.get(&wid).copied().filter(|&o| o != cid),
                target_building: Some(wid),
                target_edict: None,
                started_day: cur_abs,
                completed_count: 0,
            };
        }

        // 6. Elders & empathetic scholars sponsor a youth's education
        if matches!(c.profession, Profession::Elder | Profession::Archivist | Profession::Scribe) || p.empathy >= 72 {
            let youth = society
                .living_ids
                .iter()
                .copied()
                .find(|&yid| yid != cid && society.citizens[yid].profession == Profession::Child);
            if let Some(yid) = youth {
                let yname = society.citizens[yid].full_name();
                return CitizenGoal {
                    citizen_id: cid,
                    kind: GoalKind::SponsorYouth,
                    title: format!("Mentor & sponsor {yname}'s schooling"),
                    progress: rng.range_f32(15.0, 35.0),
                    target_citizen: Some(yid),
                    target_building: city.buildings.iter().find(|b| b.kind == BuildingKind::School).map(|b| b.id),
                    target_edict: None,
                    started_day: cur_abs,
                    completed_count: 0,
                };
            }
        }

        // 7. Default grounded ambition: build household security & pantry reserve
        let hname = city.buildings[c.home_id].name.clone();
        CitizenGoal {
            citizen_id: cid,
            kind: GoalKind::SecureHousehold,
            title: format!("Build savings & pantry security for {hname}"),
            progress: rng.range_f32(15.0, 40.0),
            target_citizen: c.spouse_id,
            target_building: Some(c.home_id),
            target_edict: None,
            started_day: cur_abs,
            completed_count: 0,
        }
    }

    /// Mutate a directed relationship edge and apply natural live transitions (Friend, Rival, Spouse, Reconciliation).
    pub fn adjust_relation(
        &mut self,
        from: usize,
        to: usize,
        d_aff: i16,
        d_trust: i16,
        d_resp: i16,
        cur_abs: u32,
        reason: &str,
        society: &mut Society,
        year: u32,
    ) -> Option<String> {
        if from == to {
            return None;
        }
        let edge = self.relations.entry((from, to)).or_insert(RelationEdge {
            from,
            to,
            affinity: 6,
            trust: 35,
            respect: 40,
            kind: RelationKind::Acquaintance,
            last_changed_day: cur_abs,
            note: "Met in town".into(),
        });
        edge.affinity = (edge.affinity + d_aff).clamp(-100, 100);
        edge.trust = (edge.trust as i16 + d_trust).clamp(0, 100) as u8;
        edge.respect = (edge.respect as i16 + d_resp).clamp(0, 100) as u8;
        edge.last_changed_day = cur_abs;
        if !reason.is_empty() {
            edge.note = reason.to_string();
        }

        let new_aff = edge.affinity;
        let new_tr = edge.trust;
        let cur_kind = edge.kind;

        let mut chronicle_event = None;
        if cur_kind == RelationKind::Acquaintance && new_aff >= 45 && new_tr >= 48 {
            edge.kind = RelationKind::Friend;
            if !society.citizens[from].friends.contains(&to) && society.citizens[from].friends.len() < 8 {
                society.citizens[from].friends.push(to);
            }
            let n1 = society.citizens[from].full_name();
            let n2 = society.citizens[to].full_name();
            chronicle_event = Some(format!("{n1} and {n2} became close friends."));
        } else if !matches!(cur_kind, RelationKind::Kin | RelationKind::Spouse | RelationKind::Rival) && new_aff <= -35 {
            edge.kind = RelationKind::Rival;
            if !society.citizens[from].rivals.contains(&to) && society.citizens[from].rivals.len() < 5 {
                society.citizens[from].rivals.push(to);
            }
            let n1 = society.citizens[from].full_name();
            let n2 = society.citizens[to].full_name();
            society.citizens[from].biography.push(LifeEvent {
                year,
                text: format!("Fell into a bitter rivalry with {n2}."),
            });
            chronicle_event = Some(format!("A feud erupted between {n1} and {n2}!"));
        } else if cur_kind == RelationKind::Rival && new_aff >= -5 {
            edge.kind = RelationKind::Acquaintance;
            society.citizens[from].rivals.retain(|&r| r != to);
            let n1 = society.citizens[from].full_name();
            let n2 = society.citizens[to].full_name();
            society.citizens[from].biography.push(LifeEvent {
                year,
                text: format!("Made peace and settled an old feud with {n2}."),
            });
            chronicle_event = Some(format!("{n1} and {n2} settled their old feud!"));
        }
        chronicle_event
    }

    /// Triggered when two NPCs finish a chat (street or indoor) — evolves relationships & relevant goals!
    pub fn on_npc_chat(
        &mut self,
        cid_a: usize,
        cid_b: usize,
        cur_abs: u32,
        year: u32,
        society: &mut Society,
    ) -> Option<String> {
        let mut news = None;
        let ev1 = self.adjust_relation(cid_a, cid_b, 4, 3, 2, cur_abs, "Shared conversation", society, year);
        let ev2 = self.adjust_relation(cid_b, cid_a, 4, 3, 2, cur_abs, "Shared conversation", society, year);
        if ev1.is_some() {
            news = ev1;
        } else if ev2.is_some() {
            news = ev2;
        }

        // Advance active goals if chatting with goal target!
        for (actor, partner) in [(cid_a, cid_b), (cid_b, cid_a)] {
            if let Some(g) = self.goals.get_mut(&actor) {
                if g.target_citizen == Some(partner) {
                    match g.kind {
                        GoalKind::CourtPartner => {
                            g.progress = (g.progress + 12.0).min(100.0);
                            if let Some(e) = self.relations.get_mut(&(actor, partner)) {
                                if !matches!(e.kind, RelationKind::Spouse | RelationKind::Kin) {
                                    e.kind = RelationKind::Suitor;
                                }
                                e.affinity = (e.affinity + 6).min(100);
                                e.trust = (e.trust + 5).min(100);
                            }
                        }
                        GoalKind::SettleFeud => {
                            g.progress = (g.progress + 16.0).min(100.0);
                            if let Some(e) = self.relations.get_mut(&(actor, partner)) {
                                e.affinity = (e.affinity + 10).min(100);
                            }
                        }
                        GoalKind::SponsorYouth | GoalKind::EarnMastership | GoalKind::WinCouncilSeat | GoalKind::AcquireShopCharter => {
                            g.progress = (g.progress + 9.0).min(100.0);
                        }
                        _ => {}
                    }
                } else if g.kind == GoalKind::UndermineRival {
                    // Whispering about a rival to a third party!
                    if let Some(rid) = g.target_citizen {
                        g.progress = (g.progress + 8.0).min(100.0);
                        if let Some(e) = self.relations.get_mut(&(partner, rid)) {
                            e.respect = e.respect.saturating_sub(4);
                            e.affinity = (e.affinity - 4).max(-100);
                        }
                    }
                }
            }
        }
        news
    }

    /// Run a full live City Council debate & vote (every 5-day game week: Days 5, 10, 15, 20, 25, 30).
    pub fn run_council_session(
        &mut self,
        city: &City,
        society: &mut Society,
        economy: &mut CityEconomy,
        year: u32,
        day_of_year: u32,
        rng: &mut Rng,
    ) -> CouncilRecord {
        let cur_abs = abs_day(year, day_of_year);
        self.last_council_abs_day = cur_abs;

        // Pick the most urgent edict on the agenda based on real city conditions!
        let low_food_homes = city
            .buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::House && economy.building_stocks[b.id].qty("bread") < 3)
            .count();
        let proposal = if low_food_homes >= 8 && !self.edict_active(EdictKind::BreadSubsidy) {
            EdictKind::BreadSubsidy
        } else if self.civic_treasury < 320 && !self.edict_active(EdictKind::MarketTax) {
            EdictKind::MarketTax
        } else if !self.edict_active(EdictKind::NightWatchExpansion) && rng.chance(0.45) {
            EdictKind::NightWatchExpansion
        } else if !self.edict_active(EdictKind::ApprenticeshipCharter) {
            EdictKind::ApprenticeshipCharter
        } else {
            self.pending_edict
        };

        let target_state = !self.edict_active(proposal);
        let player_bias = self.player_lobby_bias.remove(&proposal).unwrap_or(0);

        let mut votes_for = Vec::new();
        let mut votes_against = Vec::new();
        let mut score_for: i32 = player_bias;
        let mut score_against: i32 = 0;

        for seat in &self.council {
            let c = &society.citizens[seat.holder_id];
            let p = &c.personality;
            let faction_weight = seat
                .faction_id
                .map(|fid| (self.factions[fid].influence / 20).max(1))
                .unwrap_or(2);

            let wants_active = match proposal {
                EdictKind::BreadSubsidy => p.empathy >= 45 || seat.faction_id == Some(1) || low_food_homes >= 10,
                EdictKind::MarketTax => self.civic_treasury < 380 || (p.greed >= 55 && seat.faction_id != Some(2)),
                EdictKind::NightWatchExpansion => seat.faction_id == Some(3) || p.courage >= 55 || p.honesty >= 58,
                EdictKind::ApprenticeshipCharter => seat.faction_id == Some(0) || seat.faction_id == Some(4) || p.curiosity >= 50,
            };
            let votes_yes = wants_active == target_state;
            let label = format!("{} ({})", c.full_name(), seat.title);
            if votes_yes {
                votes_for.push(label);
                score_for += faction_weight;
            } else {
                votes_against.push(label);
                score_against += faction_weight;
            }
        }

        let passed = score_for >= score_against;
        if passed {
            self.active_edicts.insert(proposal, target_state);
            self.sync_economy_modifiers(economy);
            // Boost influence of factions aligned with the winning motion
            for seat in &self.council {
                if let Some(fid) = seat.faction_id {
                    let holder_name = society.citizens[seat.holder_id].full_name();
                    if votes_for.iter().any(|v| v.starts_with(&holder_name)) {
                        self.factions[fid].influence = (self.factions[fid].influence + 4).min(100);
                    }
                }
            }
        }

        let verb = if target_state { "enacted" } else { "repealed" };
        let summary = if passed {
            format!(
                "City Council {} '{}' ({}–{}).",
                verb,
                proposal.title(),
                votes_for.len(),
                votes_against.len()
            )
        } else {
            format!(
                "City Council rejected motion to {} '{}' ({}–{}).",
                if target_state { "enact" } else { "repeal" },
                proposal.title(),
                votes_for.len(),
                votes_against.len()
            )
        };

        // Pick next week's agenda
        let all_edicts = [
            EdictKind::BreadSubsidy,
            EdictKind::MarketTax,
            EdictKind::NightWatchExpansion,
            EdictKind::ApprenticeshipCharter,
        ];
        self.pending_edict = all_edicts[((day_of_year / 5) as usize + 1) % all_edicts.len()];

        let rec = CouncilRecord {
            year,
            day: day_of_year,
            edict: proposal,
            passed,
            summary: summary.clone(),
            votes_for,
            votes_against,
        };
        self.council_history.push(rec.clone());
        if self.council_history.len() > 16 {
            self.council_history.remove(0);
        }

        // Councilors with matching PassGuildEdict goal complete it!
        for seat in &self.council {
            if let Some(g) = self.goals.get_mut(&seat.holder_id) {
                if g.kind == GoalKind::PassGuildEdict && g.target_edict == Some(proposal) {
                    g.progress = if passed { 100.0 } else { (g.progress + 30.0).min(95.0) };
                }
            }
        }

        // Seed a rumor fact onto Councilors so news spreads naturally across town
        for seat in &self.council {
            let fid = society.next_fact_id;
            society.next_fact_id += 1;
            let c = &mut society.citizens[seat.holder_id];
            if c.facts.len() >= 12 {
                c.facts.remove(0);
            }
            c.facts.push(KnownFact {
                id: fid,
                category: "rumor".into(),
                subject: format!("Council Session (Day {day_of_year})"),
                text: summary.clone(),
                source: "council".into(),
                confidence: 95,
            });
        }

        rec
    }

    /// Daily societal tick: collect taxes / disburse bread subsidies, grow craft skill, advance & resolve long-term goals!
    pub fn on_new_day(
        &mut self,
        city: &City,
        society: &mut Society,
        economy: &mut CityEconomy,
        year: u32,
        day_of_year: u32,
        rng: &mut Rng,
    ) -> Vec<String> {
        let cur_abs = abs_day(year, day_of_year);
        let mut feed_events = Vec::new();
        self.sync_economy_modifiers(economy);

        // 1. Civic Treasury & Edict economic effects
        if self.edict_active(EdictKind::MarketTax) {
            let mut collected = 0;
            for b in &city.buildings {
                if b.kind.is_workplace() && economy.building_stocks[b.id].coin >= 40 {
                    economy.building_stocks[b.id].coin -= 4;
                    collected += 4;
                }
            }
            self.civic_treasury += collected;
            if collected > 0 {
                feed_events.push(format!(
                    "Tax collectors gathered {collected}s in Market Levies for the Civic Treasury ({}s).",
                    self.civic_treasury
                ));
            }
        }

        if self.edict_active(EdictKind::BreadSubsidy) && self.civic_treasury >= 25 {
            self.civic_treasury -= 25;
            let mut helped = 0;
            for b in &city.buildings {
                if b.kind == BuildingKind::Bakery {
                    economy.building_stocks[b.id].add("grain", 6);
                    economy.building_stocks[b.id].add("bread", 4);
                    helped += 1;
                }
            }
            if helped > 0 {
                feed_events.push(format!(
                    "Hearth Bread Subsidy released civic grain reserves to {helped} bakeries."
                ));
            }
        }

        // 2. Daily skill growth & goal progression (smooth 5–12 day arcs!)
        let charter_active = self.edict_active(EdictKind::ApprenticeshipCharter);
        let skill_gain: u8 = if charter_active { 4 } else { 2 };
        let living: Vec<usize> = society.living_ids.clone();
        let mut completed_goals: Vec<usize> = Vec::new();

        for &cid in &living {
            if society.citizens[cid].workplace_id.is_some() {
                society.citizens[cid].craft_skill = society.citizens[cid].craft_skill.saturating_add(skill_gain).min(99);
            }
            if let Some(g) = self.goals.get_mut(&cid) {
                let step = match g.kind {
                    GoalKind::EarnMastership => if charter_active { 18.0 } else { 11.0 },
                    GoalKind::AcquireShopCharter => if society.citizens[cid].coin >= 90 { 16.0 } else { 9.0 },
                    GoalKind::WinCouncilSeat => 9.0,
                    GoalKind::PassGuildEdict => 12.0,
                    GoalKind::CourtPartner => 13.0,
                    GoalKind::SponsorYouth => 14.0,
                    GoalKind::SettleFeud => 13.0,
                    GoalKind::UndermineRival => 12.0,
                    GoalKind::SecureHousehold => {
                        let hid = society.citizens[cid].home_id;
                        if economy.building_stocks[hid].qty("bread") >= 4 { 18.0 } else { 9.0 }
                    }
                };
                g.progress = (g.progress + step).min(100.0);
                if g.progress >= 100.0 {
                    completed_goals.push(cid);
                }
            }
        }

        // 3. Resolve completed goals into real social/political/life transitions!
        for cid in completed_goals {
            let Some(goal) = self.goals.get(&cid).cloned() else { continue };
            let name = society.citizens[cid].full_name();
            match goal.kind {
                GoalKind::EarnMastership => {
                    let cur_r = self.citizen_rank(cid);
                    let next_r = if cur_r == GuildRank::Apprentice { GuildRank::Journeyman } else { GuildRank::Master };
                    self.citizen_ranks.insert(cid, next_r);
                    society.citizens[cid].biography.push(LifeEvent {
                        year,
                        text: format!("Promoted to {} in the guild.", next_r.as_str()),
                    });
                    if let Some(&fid) = self.citizen_guild.get(&cid) {
                        self.factions[fid].influence = (self.factions[fid].influence + 1).min(100);
                    }
                    feed_events.push(format!("{name} earned promotion to {}!", next_r.as_str()));
                }
                GoalKind::AcquireShopCharter => {
                    if let Some(bid) = goal.target_building {
                        let bname = city.buildings[bid].name.clone();
                        if let Some(hist) = self.ownership_history.get_mut(&bid) {
                            if let Some(last) = hist.last_mut() {
                                if last.to_year.is_none() {
                                    last.to_year = Some(year);
                                }
                            }
                        }
                        self.ownership_history.entry(bid).or_default().push(OwnershipRecord {
                            owner_id: cid,
                            owner_name: name.clone(),
                            from_year: year,
                            to_year: None,
                            how_acquired: "Acquired Charter".into(),
                        });
                        self.shop_owners.insert(bid, cid);
                        self.citizen_ranks.insert(cid, GuildRank::Master);
                        society.citizens[cid].coin = (society.citizens[cid].coin - 65).max(15);
                        society.citizens[cid].biography.push(LifeEvent {
                            year,
                            text: format!("Acquired the Master Proprietor charter for {bname}."),
                        });
                        feed_events.push(format!("{name} became Master Proprietor of {bname}!"));
                    }
                }
                GoalKind::CourtPartner => {
                    if let Some(tid) = goal.target_citizen {
                        if society.citizens[cid].spouse_id.is_none()
                            && society.citizens[tid].spouse_id.is_none()
                            && society.citizens[tid].is_alive()
                        {
                            let tname = society.citizens[tid].full_name();
                            society.citizens[cid].spouse_id = Some(tid);
                            society.citizens[tid].spouse_id = Some(cid);
                            let shared_home = society.citizens[cid].home_id;
                            society.citizens[tid].home_id = shared_home;
                            society.citizens[cid].biography.push(LifeEvent {
                                year,
                                text: format!("Married {tname} after a warm courtship."),
                            });
                            society.citizens[tid].biography.push(LifeEvent {
                                year,
                                text: format!("Married {name} and moved in together."),
                            });
                            let _ = self.adjust_relation(cid, tid, 35, 30, 20, cur_abs, "Newly wedded", society, year);
                            let _ = self.adjust_relation(tid, cid, 35, 30, 20, cur_abs, "Newly wedded", society, year);
                            if let Some(e) = self.relations.get_mut(&(cid, tid)) { e.kind = RelationKind::Spouse; }
                            if let Some(e) = self.relations.get_mut(&(tid, cid)) { e.kind = RelationKind::Spouse; }
                            feed_events.push(format!("Wedding bells! {name} and {tname} were married in {}.", city.name));
                        }
                    }
                }
                GoalKind::SettleFeud => {
                    if let Some(rid) = goal.target_citizen {
                        if let Some(ev) = self.adjust_relation(cid, rid, 48, 25, 20, cur_abs, "Made peace", society, year) {
                            feed_events.push(ev);
                        }
                        let _ = self.adjust_relation(rid, cid, 42, 20, 18, cur_abs, "Made peace", society, year);
                    }
                }
                GoalKind::UndermineRival => {
                    if let Some(rid) = goal.target_citizen {
                        let rname = society.citizens[rid].full_name();
                        if let Some(&rfid) = self.citizen_house.get(&rid).or_else(|| self.citizen_guild.get(&rid)) {
                            self.factions[rfid].influence = (self.factions[rfid].influence - 3).max(15);
                        }
                        if let Some(&mfid) = self.citizen_house.get(&cid).or_else(|| self.citizen_guild.get(&cid)) {
                            self.factions[mfid].influence = (self.factions[mfid].influence + 2).min(100);
                        }
                        feed_events.push(format!("Whispers spread by {name} dented {rname}'s standing in the ward."));
                    }
                }
                GoalKind::SponsorYouth => {
                    if let Some(yid) = goal.target_citizen {
                        let yname = society.citizens[yid].full_name();
                        society.citizens[yid].education = Education::Scriptorium;
                        society.citizens[yid].lore_skill = society.citizens[yid].lore_skill.saturating_add(15).min(95);
                        feed_events.push(format!("{name} sponsored {yname}'s admission to the Scriptorium."));
                    }
                }
                GoalKind::WinCouncilSeat => {
                    if let Some(&my_guild) = self.citizen_guild.get(&cid) {
                        if let Some(seat) = self.council.iter_mut().find(|s| s.faction_id == Some(my_guild) && s.holder_id != cid) {
                            let old_holder = seat.holder_id;
                            let old_name = society.citizens[old_holder].full_name();
                            seat.holder_id = cid;
                            self.factions[my_guild].leader_id = Some(cid);
                            society.citizens[cid].biography.push(LifeEvent {
                                year,
                                text: format!("Elected {} on the City Council.", seat.title),
                            });
                            feed_events.push(format!(
                                "Council shakeup! {name} succeeded {old_name} as {}!",
                                seat.title
                            ));
                        }
                    }
                }
                GoalKind::PassGuildEdict | GoalKind::SecureHousehold => {}
            }

            // Pick a fresh next long-term ambition!
            let mut next_goal = self.choose_goal_for(cid, city, society, year, cur_abs, rng);
            next_goal.completed_count = goal.completed_count + 1;
            self.goals.insert(cid, next_goal);
        }

        feed_events
    }

    // ========================================================================
    // Fog-of-War Social Notebook Discovery & Stale-Intel Refresh
    // ========================================================================

    pub fn notebook_mut(&mut self, player_name: &str) -> &mut PlayerNotebook {
        self.notebooks
            .entry(player_name.to_string())
            .or_insert_with(PlayerNotebook::new)
    }

    pub fn unlock_civic_charter(&mut self, player_name: &str, cur_abs: u32) -> bool {
        let nb = self.notebook_mut(player_name);
        let first_time = !nb.civic_charter_unlocked;
        nb.civic_charter_unlocked = true;
        nb.civic_observed_day = cur_abs;
        first_time
    }

    /// Record what the player just learned by speaking directly with `cid` on `topic`.
    /// Returns a short UI summary of newly discovered or updated stale notes (if any).
    pub fn record_player_encounter(
        &mut self,
        player_name: &str,
        cid: usize,
        topic: &str,
        cur_abs: u32,
        society: &Society,
    ) -> Vec<String> {
        let mut updates = Vec::new();
        let rank_str = self.citizen_rank(cid).as_str().to_string();
        let guild_name = self.citizen_guild_name(cid);
        let house_name = self.citizen_house_name(cid);
        let goal_opt = self.goals.get(&cid).cloned();
        let is_official = self.is_councilor(cid).is_some()
            || matches!(
                society.citizens[cid].profession,
                Profession::Steward | Profession::Guildmaster | Profession::Guard | Profession::Archivist
            );

        // Collect relevant edges to reveal based on topic
        let reveal_goal = matches!(topic, "ambitions" | "work" | "factions");
        let reveal_own_edges = matches!(topic, "greeting" | "family" | "work" | "ambitions" | "factions" | "gossip");
        let reveal_third_party_gossip = matches!(topic, "gossip" | "rumors" | "factions");

        let mut edges_to_record: Vec<(RelationEdge, String)> = Vec::new();
        if reveal_own_edges {
            let mut my_edges: Vec<&RelationEdge> = self
                .relations
                .values()
                .filter(|e| e.from == cid)
                .collect();
            my_edges.sort_by(|a, b| b.affinity.abs().cmp(&a.affinity.abs()));
            let limit = if matches!(topic, "gossip" | "ambitions" | "family") { 4 } else { 2 };
            for e in my_edges.into_iter().take(limit) {
                edges_to_record.push((e.clone(), "direct".into()));
            }
        }
        if reveal_third_party_gossip {
            // Also learn 1–2 third-party edges from this citizen's circle (friends/rivals/councilors)!
            let mut gossip_edges: Vec<&RelationEdge> = self
                .relations
                .values()
                .filter(|e| {
                    e.from != cid
                        && e.to != cid
                        && (society.citizens[cid].friends.contains(&e.from)
                            || society.citizens[cid].rivals.contains(&e.from)
                            || self.is_councilor(e.from).is_some())
                        && matches!(e.kind, RelationKind::Rival | RelationKind::Suitor | RelationKind::Spouse | RelationKind::Patron | RelationKind::Friend)
                })
                .collect();
            gossip_edges.sort_by(|a, b| b.last_changed_day.cmp(&a.last_changed_day));
            for e in gossip_edges.into_iter().take(2) {
                edges_to_record.push((e.clone(), format!("gossip from {}", society.citizens[cid].given_name)));
            }
        }

        let endpoint_meta: Vec<(usize, String, Option<String>, Option<String>)> = edges_to_record
            .iter()
            .flat_map(|(e, _)| [e.from, e.to])
            .map(|end_id| {
                (
                    end_id,
                    self.citizen_ranks.get(&end_id).copied().unwrap_or(GuildRank::Apprentice).as_str().into(),
                    self.citizen_guild.get(&end_id).map(|&fid| self.factions[fid].name.clone()),
                    self.citizen_house.get(&end_id).map(|&fid| self.factions[fid].name.clone()),
                )
            })
            .collect();

        let nb = self.notebook_mut(player_name);
        if is_official || topic == "factions" {
            if !nb.civic_charter_unlocked {
                nb.civic_charter_unlocked = true;
                updates.push("Unlocked City Council & Civic Charter in Notebook".into());
            }
            nb.civic_observed_day = cur_abs;
        }

        // Update or insert citizen entry with stale-delta comparison & field-observed Cloak Color!
        let cloak_word = crate::sim::mysteries::cloak_color_word(society.citizens[cid].cloak_color).to_string();
        let mut newly_added_cit = false;
        let entry = nb.citizens.entry(cid).or_insert_with(|| {
            newly_added_cit = true;
            KnownCitizenIntel {
                citizen_id: cid,
                first_met_day: cur_abs,
                last_observed_day: cur_abs,
                observed_rank: rank_str.clone(),
                observed_guild: guild_name.clone(),
                observed_house: house_name.clone(),
                observed_cloak: Some(cloak_word.clone()),
                observed_goal_title: None,
                observed_goal_progress: None,
                last_delta_note: None,
                player_note: String::new(),
            }
        });
        // Meeting in person always observes their cloak color!
        if entry.observed_cloak.is_none() {
            entry.observed_cloak = Some(cloak_word);
        }

        let mut delta_parts = Vec::new();
        if !newly_added_cit {
            if entry.observed_rank != rank_str {
                delta_parts.push(format!("Rank: {} → {}", entry.observed_rank, rank_str));
                entry.observed_rank = rank_str;
            }
            if reveal_goal {
                if let Some(ref g) = goal_opt {
                    let gp = g.progress.round() as u8;
                    if let Some(ref prev_g) = entry.observed_goal_title {
                        if prev_g != &g.title {
                            delta_parts.push(format!("New goal: {}", g.title));
                        } else if let Some(prev_p) = entry.observed_goal_progress {
                            if gp >= prev_p + 15 {
                                delta_parts.push(format!("Goal progress: {}% → {}%", prev_p, gp));
                            }
                        }
                    }
                    entry.observed_goal_title = Some(g.title.clone());
                    entry.observed_goal_progress = Some(gp);
                }
            }
            entry.last_observed_day = cur_abs;
            if !delta_parts.is_empty() {
                let msg = delta_parts.join("; ");
                entry.last_delta_note = Some(msg.clone());
                updates.push(format!("Refreshed {}: {}", society.citizens[cid].full_name(), msg));
            }
        } else {
            if reveal_goal {
                if let Some(ref g) = goal_opt {
                    entry.observed_goal_title = Some(g.title.clone());
                    entry.observed_goal_progress = Some(g.progress.round() as u8);
                }
            }
            updates.push(format!("Added {} to Social Notebook", society.citizens[cid].full_name()));
        }

        // Update or insert discovered edges (and ensure edge endpoints appear as heard-of nodes in notebook!)
        for (end_id, erank, eguild, ehouse) in endpoint_meta {
            nb.citizens.entry(end_id).or_insert_with(|| KnownCitizenIntel {
                citizen_id: end_id,
                first_met_day: cur_abs,
                last_observed_day: cur_abs,
                observed_rank: erank,
                observed_guild: eguild,
                observed_house: ehouse,
                observed_cloak: None,
                observed_goal_title: None,
                observed_goal_progress: None,
                last_delta_note: None,
                player_note: String::new(),
            });
        }
        for (edge, src) in edges_to_record {

            let kind_s = edge.kind.as_str().to_string();
            if let Some(prev) = nb.edges.get_mut(&(edge.from, edge.to)) {
                let mut edelta = Vec::new();
                if prev.observed_kind != kind_s {
                    edelta.push(format!("Was {} → now {}", prev.observed_kind, kind_s));
                }
                if (edge.affinity - prev.observed_affinity).abs() >= 10 {
                    edelta.push(format!("Affinity {:+} → {:+}", prev.observed_affinity, edge.affinity));
                }
                prev.observed_day = cur_abs;
                prev.observed_kind = kind_s;
                prev.observed_affinity = edge.affinity;
                prev.observed_trust = edge.trust;
                prev.observed_respect = edge.respect;
                prev.source = src;
                if !edelta.is_empty() {
                    let dm = edelta.join(", ");
                    prev.last_delta_note = Some(dm.clone());
                    updates.push(format!(
                        "Updated tie ({} → {}): {}",
                        society.citizens[edge.from].given_name,
                        society.citizens[edge.to].given_name,
                        dm
                    ));
                }
            } else {
                nb.edges.insert(
                    (edge.from, edge.to),
                    KnownEdgeIntel {
                        from: edge.from,
                        to: edge.to,
                        observed_day: cur_abs,
                        observed_kind: kind_s.clone(),
                        observed_affinity: edge.affinity,
                        observed_trust: edge.trust,
                        observed_respect: edge.respect,
                        source: src,
                        last_delta_note: None,
                    },
                );
                updates.push(format!(
                    "Noted tie: {} → {} ({})",
                    society.citizens[edge.from].given_name,
                    society.citizens[edge.to].given_name,
                    kind_s
                ));
            }
        }

        updates
    }

    /// Generate a concrete Favor offer tied directly to `cid`'s real long-term goal!
    pub fn build_favor_offer(&self, cid: usize, city: &City, society: &Society, cur_abs: u32) -> Option<ActiveFavor> {
        let g = self.goals.get(&cid)?;
        let c = &society.citizens[cid];
        let faction_id = self.citizen_guild.get(&cid).copied().or_else(|| self.citizen_house.get(&cid).copied());
        match g.kind {
            GoalKind::PassGuildEdict | GoalKind::WinCouncilSeat => {
                let target = g.target_citizen.or_else(|| self.council.first().map(|s| s.holder_id).filter(|&h| h != cid))?;
                let tname = society.citizens[target].full_name();
                Some(ActiveFavor {
                    id: 0,
                    patron_id: cid,
                    kind: FavorKind::DeliverPetition,
                    title: format!("Deliver sealed petition to {tname}"),
                    description: format!("{} asks you to deliver a charter petition to {tname} to build Council support.", c.full_name()),
                    target_citizen: Some(target),
                    target_building: Some(self.council_hall_id),
                    good_id: None,
                    good_qty: 0,
                    reward_coin: 14,
                    faction_id,
                    created_day: cur_abs,
                    completed: false,
                })
            }
            GoalKind::CourtPartner | GoalKind::EarnMastership | GoalKind::SponsorYouth => {
                let target = g.target_citizen?;
                let tname = society.citizens[target].full_name();
                Some(ActiveFavor {
                    id: 0,
                    patron_id: cid,
                    kind: FavorKind::VouchForTarget,
                    title: format!("Put in a good word with {tname}"),
                    description: format!("{} wants an impartial traveler to speak warmly of them to {tname}.", c.full_name()),
                    target_citizen: Some(target),
                    target_building: g.target_building,
                    good_id: None,
                    good_qty: 0,
                    reward_coin: 10,
                    faction_id,
                    created_day: cur_abs,
                    completed: false,
                })
            }
            GoalKind::SettleFeud => {
                let target = g.target_citizen?;
                let tname = society.citizens[target].full_name();
                Some(ActiveFavor {
                    id: 0,
                    patron_id: cid,
                    kind: FavorKind::QuietRumor,
                    title: format!("Carry a peace gesture to {tname}"),
                    description: format!("{} hopes to end an old feud and asks you to speak peaceably with {tname}.", c.full_name()),
                    target_citizen: Some(target),
                    target_building: None,
                    good_id: None,
                    good_qty: 0,
                    reward_coin: 12,
                    faction_id,
                    created_day: cur_abs,
                    completed: false,
                })
            }
            GoalKind::UndermineRival => {
                let target = g.target_citizen?;
                let tname = society.citizens[target].full_name();
                let councilor = self.council.first().map(|s| s.holder_id).filter(|&h| h != cid && h != target)?;
                let cname = society.citizens[councilor].full_name();
                Some(ActiveFavor {
                    id: 0,
                    patron_id: cid,
                    kind: FavorKind::SpreadWord,
                    title: format!("Whisper doubts about {tname} to {cname}"),
                    description: format!("{} wants you to share sharp rumors about {tname} with {cname}.", c.full_name()),
                    target_citizen: Some(councilor),
                    target_building: None,
                    good_id: None,
                    good_qty: 0,
                    reward_coin: 15,
                    faction_id,
                    created_day: cur_abs,
                    completed: false,
                })
            }
            GoalKind::AcquireShopCharter | GoalKind::SecureHousehold => {
                let bname = g.target_building.map(|b| city.buildings[b].name.clone()).unwrap_or_else(|| "their household".into());
                Some(ActiveFavor {
                    id: 0,
                    patron_id: cid,
                    kind: FavorKind::SupplyScarceGood,
                    title: format!("Bring 2 Warm Hearth Bread to {}", c.given_name),
                    description: format!("{} needs 2 loaves of bread to keep {bname} provisioned while saving coin.", c.full_name()),
                    target_citizen: Some(cid),
                    target_building: g.target_building,
                    good_id: Some("bread".into()),
                    good_qty: 2,
                    reward_coin: 12,
                    faction_id,
                    created_day: cur_abs,
                    completed: false,
                })
            }
        }
    }

    pub fn accept_favor(&mut self, player_name: &str, cid: usize, city: &City, society: &Society, cur_abs: u32) -> Result<ActiveFavor, String> {
        let already = self
            .notebooks
            .get(player_name)
            .map(|nb| nb.favors.iter().any(|f| !f.completed && f.patron_id == cid))
            .unwrap_or(false);
        if already {
            return Err("You already hold an active favor for this citizen.".into());
        }
        let mut offer = self
            .build_favor_offer(cid, city, society, cur_abs)
            .ok_or_else(|| "This citizen has no pressing favor right now.".to_string())?;
        let nb = self.notebook_mut(player_name);
        let fid = nb.next_favor_id;
        nb.next_favor_id += 1;
        offer.id = fid;
        nb.favors.push(offer.clone());
        Ok(offer)
    }

    /// Complete a player's active favor, advancing the patron's real goal, shifting relationships, and rewarding coin/standing!
    pub fn complete_favor(
        &mut self,
        player_name: &str,
        favor_id: u32,
        cur_abs: u32,
        year: u32,
        society: &mut Society,
    ) -> Result<(ActiveFavor, Option<String>), String> {
        let favor = {
            let nb = self.notebook_mut(player_name);
            let f_cloned = {
                let f = nb
                    .favors
                    .iter_mut()
                    .find(|f| f.id == favor_id && !f.completed)
                    .ok_or_else(|| "Active favor not found.".to_string())?;
                f.completed = true;
                f.clone()
            };
            if let Some(fac_id) = f_cloned.faction_id {
                nb.adjust_standing(fac_id, 12);
            }
            f_cloned
        };

        let mut chronicle = None;
        if let Some(g) = self.goals.get_mut(&favor.patron_id) {
            g.progress = (g.progress + 38.0).min(98.0);
        }

        match favor.kind {
            FavorKind::DeliverPetition => {
                if let Some(tid) = favor.target_citizen {
                    chronicle = self.adjust_relation(tid, favor.patron_id, 12, 14, 16, cur_abs, "Received Wayfarer petition", society, year);
                }
                if let Some(fac_id) = favor.faction_id {
                    self.factions[fac_id].influence = (self.factions[fac_id].influence + 3).min(100);
                }
            }
            FavorKind::VouchForTarget => {
                if let Some(tid) = favor.target_citizen {
                    chronicle = self.adjust_relation(tid, favor.patron_id, 18, 15, 14, cur_abs, "Traveler vouched warmly", society, year);
                }
            }
            FavorKind::QuietRumor => {
                if let Some(tid) = favor.target_citizen {
                    chronicle = self.adjust_relation(tid, favor.patron_id, 28, 16, 12, cur_abs, "Peace gesture delivered", society, year);
                    let _ = self.adjust_relation(favor.patron_id, tid, 24, 14, 12, cur_abs, "Peace gesture accepted", society, year);
                }
            }
            FavorKind::SpreadWord => {
                if let Some(g) = self.goals.get(&favor.patron_id).cloned() {
                    if let Some(rid) = g.target_citizen {
                        if let Some(councilor_id) = favor.target_citizen {
                            chronicle = self.adjust_relation(councilor_id, rid, -18, -16, -15, cur_abs, "Damaging whispers heard", society, year);
                        }
                    }
                }
            }
            FavorKind::SupplyScarceGood => {
                if let Some(fac_id) = favor.faction_id {
                    self.factions[fac_id].treasury += 12;
                }
            }
        }

        Ok((favor, chronicle))
    }

    pub fn set_player_note(&mut self, player_name: &str, cid: usize, note: String, cur_abs: u32) {
        let obs_rank: String = self.citizen_ranks.get(&cid).copied().unwrap_or(GuildRank::Apprentice).as_str().into();
        let obs_guild = self.citizen_guild.get(&cid).map(|&fid| self.factions[fid].name.clone());
        let obs_house = self.citizen_house.get(&cid).map(|&fid| self.factions[fid].name.clone());
        let nb = self.notebook_mut(player_name);
        let trimmed = note.chars().take(280).collect::<String>();
        let entry = nb.citizens.entry(cid).or_insert_with(|| KnownCitizenIntel {
            citizen_id: cid,
            first_met_day: cur_abs,
            last_observed_day: cur_abs,
            observed_rank: obs_rank,
            observed_guild: obs_guild,
            observed_house: obs_house,
            observed_cloak: None,
            observed_goal_title: None,
            observed_goal_progress: None,
            last_delta_note: None,
            player_note: String::new(),
        });
        entry.player_note = trimmed;
    }

    /// Pin a citizen's public civic record into the Wayfarer's Social Notebook (from Grand Archive Census Roll,
    /// Shop Charter, or Evidence Stash) — keeps observed_cloak None until met visually in the field!
    pub fn pin_citizen_record(
        &mut self,
        player_name: &str,
        cid: usize,
        cur_abs: u32,
        source_note: &str,
        society: &Society,
    ) -> bool {
        if cid >= society.citizens.len() {
            return false;
        }
        let obs_rank: String = self.citizen_ranks.get(&cid).copied().unwrap_or(GuildRank::Apprentice).as_str().into();
        let obs_guild = self.citizen_guild.get(&cid).map(|&fid| self.factions[fid].name.clone());
        let obs_house = self.citizen_house.get(&cid).map(|&fid| self.factions[fid].name.clone());
        let nb = self.notebook_mut(player_name);
        if let Some(existing) = nb.citizens.get_mut(&cid) {
            if existing.player_note.is_empty() && !source_note.is_empty() {
                existing.player_note = source_note.to_string();
            }
            return false;
        }
        nb.citizens.insert(
            cid,
            KnownCitizenIntel {
                citizen_id: cid,
                first_met_day: cur_abs,
                last_observed_day: cur_abs,
                observed_rank: obs_rank,
                observed_guild: obs_guild,
                observed_house: obs_house,
                observed_cloak: None, // Tax rolls do NOT record cloak color!
                observed_goal_title: None,
                observed_goal_progress: None,
                last_delta_note: None,
                player_note: source_note.to_string(),
            },
        );
        true
    }

    /// Full searchable Civic Census Roll (consulted physically inside the Grand Archive of Riken!).
    /// Intentionally omits visual cloak color so players cross-check public civic records with field observation.
    pub fn archive_census_json(&self, player_name: &str, city: &City, society: &Society, year: u32) -> Json {
        let nb_opt = self.notebooks.get(player_name);
        let rows: Vec<Json> = society
            .living_ids
            .iter()
            .copied()
            .map(|cid| {
                let c = &society.citizens[cid];
                let hb = &city.buildings[c.home_id];
                let mut o = Json::obj();
                o.push_kv("id", Json::Int(cid as i64));
                o.push_kv("name", Json::str(c.full_name()));
                o.push_kv("surname", Json::str(&c.surname));
                o.push_kv("age", Json::Int(c.age(year) as i64));
                o.push_kv("profession", Json::str(c.profession.as_str()));
                o.push_kv("education", Json::str(c.education.as_str()));
                o.push_kv("rank", Json::str(self.citizen_rank(cid).as_str()));
                o.push_kv("guild", self.citizen_guild_name(cid).map(|s| Json::str(s)).unwrap_or(Json::Null));
                o.push_kv("house", self.citizen_house_name(cid).map(|s| Json::str(s)).unwrap_or(Json::Null));
                o.push_kv(
                    "workplace",
                    c.workplace_id.map(|w| Json::str(&city.buildings[w].name)).unwrap_or(Json::Null),
                );
                o.push_kv("home_id", Json::Int(c.home_id as i64));
                o.push_kv("home_name", Json::str(&hb.name));
                o.push_kv("home_district", Json::str(&hb.district));
                o.push_kv("pinned", Json::Bool(nb_opt.map(|n| n.citizens.contains_key(&cid)).unwrap_or(false)));
                o
            })
            .collect();
        let mut root = Json::obj();
        root.push_kv("total_living", Json::Int(rows.len() as i64));
        root.push_kv("citizens", Json::arr(rows));
        root
    }

    pub fn lobby_edict(&mut self, player_name: &str, edict: EdictKind, support: bool) -> String {
        let delta = if support { 3 } else { -3 };
        *self.player_lobby_bias.entry(edict).or_insert(0) += delta;
        let nb = self.notebook_mut(player_name);
        nb.adjust_standing(0, 2);
        format!(
            "Submitted a Wayfarer petition {} '{}' for the upcoming City Council vote.",
            if support { "supporting" } else { "opposing" },
            edict.title()
        )
    }

    // ========================================================================
    // JSON Serialization for Fog-of-War Social & Civic Notebook
    // ========================================================================

    pub fn notebook_json(&self, player_name: &str, city: &City, society: &Society, year: u32, day_of_year: u32) -> Json {
        let cur_abs = abs_day(year, day_of_year);
        let empty = PlayerNotebook::new();
        let nb = self.notebooks.get(player_name).unwrap_or(&empty);

        let mut root = Json::obj();
        root.push_kv("player_name", Json::str(player_name));
        root.push_kv("current_year", Json::Int(year as i64));
        root.push_kv("current_day", Json::Int(day_of_year as i64));
        root.push_kv("current_abs_day", Json::Int(cur_abs as i64));
        root.push_kv("days_until_council", Json::Int(self.days_until_council(day_of_year) as i64));
        root.push_kv("civic_charter_unlocked", Json::Bool(nb.civic_charter_unlocked));
        root.push_kv("council_hall_name", Json::str(&city.buildings[self.council_hall_id].name));

        // 1. Public Civic Charter (only populated once unlocked by visiting Keep/GuildHall or talking to an official!)
        if nb.civic_charter_unlocked {
            root.push_kv("civic_treasury", Json::Int(self.civic_treasury as i64));
            root.push_kv("pending_edict_id", Json::str(self.pending_edict.id_str()));
            root.push_kv("pending_edict_title", Json::str(self.pending_edict.title()));
            root.push_kv("pending_edict_desc", Json::str(self.pending_edict.description()));

            let council_arr: Vec<Json> = self
                .council
                .iter()
                .map(|s| {
                    let mut o = Json::obj();
                    o.push_kv("title", Json::str(&s.title));
                    o.push_kv("holder_id", Json::Int(s.holder_id as i64));
                    o.push_kv("holder_name", Json::str(society.citizens[s.holder_id].full_name()));
                    o.push_kv("faction", Json::str(s.faction_id.map(|f| self.factions[f].name.as_str()).unwrap_or("Independent")));
                    o
                })
                .collect();
            root.push_kv("council", Json::arr(council_arr));

            let edicts_list = [
                EdictKind::MarketTax,
                EdictKind::BreadSubsidy,
                EdictKind::NightWatchExpansion,
                EdictKind::ApprenticeshipCharter,
            ];
            let edicts_arr: Vec<Json> = edicts_list
                .iter()
                .map(|&ek| {
                    let mut o = Json::obj();
                    o.push_kv("id", Json::str(ek.id_str()));
                    o.push_kv("title", Json::str(ek.title()));
                    o.push_kv("description", Json::str(ek.description()));
                    o.push_kv("active", Json::Bool(self.edict_active(ek)));
                    o.push_kv("player_lobby", Json::Int(self.player_lobby_bias.get(&ek).copied().unwrap_or(0) as i64));
                    o
                })
                .collect();
            root.push_kv("edicts", Json::arr(edicts_arr));

            let factions_arr: Vec<Json> = self
                .factions
                .iter()
                .map(|f| {
                    let mut o = Json::obj();
                    o.push_kv("id", Json::Int(f.id as i64));
                    o.push_kv("name", Json::str(&f.name));
                    o.push_kv("kind", Json::str(f.kind.as_str()));
                    o.push_kv("influence", Json::Int(f.influence as i64));
                    o.push_kv("treasury", Json::Int(f.treasury as i64));
                    o.push_kv("members_count", Json::Int(f.members.len() as i64));
                    o.push_kv("agenda", Json::str(&f.agenda));
                    o.push_kv("leader_name", Json::str(f.leader_id.map(|id| society.citizens[id].full_name()).unwrap_or_else(|| "Vacant".into())));
                    o.push_kv("leader_id", f.leader_id.map(|id| Json::Int(id as i64)).unwrap_or(Json::Null));
                    o.push_kv("hq_name", Json::str(f.headquarters_id.map(|b| city.buildings[b].name.as_str()).unwrap_or("—")));
                    o.push_kv("player_standing", Json::Int(nb.faction_standing.get(&f.id).copied().unwrap_or(0) as i64));
                    o.push_kv(
                        "rivals",
                        Json::arr(f.rival_factions.iter().map(|&r| Json::str(&self.factions[r].name)).collect()),
                    );
                    o
                })
                .collect();
            root.push_kv("factions", Json::arr(factions_arr));

            let history_arr: Vec<Json> = self
                .council_history
                .iter()
                .rev()
                .take(8)
                .map(|rec| {
                    let mut o = Json::obj();
                    o.push_kv("year", Json::Int(rec.year as i64));
                    o.push_kv("day", Json::Int(rec.day as i64));
                    o.push_kv("edict", Json::str(rec.edict.title()));
                    o.push_kv("passed", Json::Bool(rec.passed));
                    o.push_kv("summary", Json::str(&rec.summary));
                    o
                })
                .collect();
            root.push_kv("council_history", Json::arr(history_arr));
        }

        // 2. Fog-of-War Discovered Citizens (with staleness & custom Wayfarer notes!)
        let mut known_cits: Vec<&KnownCitizenIntel> = nb.citizens.values().collect();
        known_cits.sort_by(|a, b| b.last_observed_day.cmp(&a.last_observed_day));
        let nodes_arr: Vec<Json> = known_cits
            .into_iter()
            .filter_map(|ki| {
                let c = society.citizens.get(ki.citizen_id)?;
                let age_days = cur_abs.saturating_sub(ki.last_observed_day);
                let mut o = Json::obj();
                o.push_kv("id", Json::Int(ki.citizen_id as i64));
                o.push_kv("name", Json::str(c.full_name()));
                o.push_kv("age", Json::Int(c.age(year) as i64));
                o.push_kv("profession", Json::str(c.profession.as_str()));
                o.push_kv("education", Json::str(c.education.as_str()));
                o.push_kv("rank", Json::str(&ki.observed_rank));
                o.push_kv("guild", ki.observed_guild.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
                o.push_kv("house", ki.observed_house.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
                o.push_kv("observed_cloak", ki.observed_cloak.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
                o.push_kv(
                    "workplace",
                    c.workplace_id.map(|w| Json::str(&city.buildings[w].name)).unwrap_or(Json::Null),
                );
                let hb = &city.buildings[c.home_id];
                o.push_kv("home_id", Json::Int(c.home_id as i64));
                o.push_kv("home_name", Json::str(&hb.name));
                o.push_kv("home_district", Json::str(&hb.district));
                o.push_kv("observed_goal", ki.observed_goal_title.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
                o.push_kv("observed_goal_progress", ki.observed_goal_progress.map(|p| Json::Int(p as i64)).unwrap_or(Json::Null));
                o.push_kv("last_observed_day", Json::Int((ki.last_observed_day % 120) as i64));
                o.push_kv("age_days", Json::Int(age_days as i64));
                o.push_kv("freshness", Json::str(staleness_label(age_days)));
                o.push_kv("delta_note", ki.last_delta_note.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
                o.push_kv("player_note", Json::str(&ki.player_note));
                o.push_kv("is_councilor", Json::Bool(self.is_councilor(ki.citizen_id).is_some()));
                Some(o)
            })
            .collect();
        root.push_kv("known_citizens", Json::arr(nodes_arr));

        // 3. Fog-of-War Discovered Relationship Edges (with staleness!)
        let mut known_edges: Vec<&KnownEdgeIntel> = nb.edges.values().collect();
        known_edges.sort_by(|a, b| b.observed_day.cmp(&a.observed_day));
        let edges_arr: Vec<Json> = known_edges
            .into_iter()
            .map(|ke| {
                let age_days = cur_abs.saturating_sub(ke.observed_day);
                let mut o = Json::obj();
                o.push_kv("from", Json::Int(ke.from as i64));
                o.push_kv("to", Json::Int(ke.to as i64));
                o.push_kv("from_name", Json::str(society.citizens[ke.from].full_name()));
                o.push_kv("to_name", Json::str(society.citizens[ke.to].full_name()));
                o.push_kv("kind", Json::str(&ke.observed_kind));
                o.push_kv("affinity", Json::Int(ke.observed_affinity as i64));
                o.push_kv("trust", Json::Int(ke.observed_trust as i64));
                o.push_kv("respect", Json::Int(ke.observed_respect as i64));
                o.push_kv("source", Json::str(&ke.source));
                o.push_kv("age_days", Json::Int(age_days as i64));
                o.push_kv("freshness", Json::str(staleness_label(age_days)));
                o.push_kv("delta_note", ke.last_delta_note.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
                o
            })
            .collect();
        root.push_kv("known_edges", Json::arr(edges_arr));

        // 4. Active & Completed Wayfarer Favors
        let favors_arr: Vec<Json> = nb
            .favors
            .iter()
            .rev()
            .map(|f| {
                let mut o = Json::obj();
                o.push_kv("id", Json::Int(f.id as i64));
                o.push_kv("patron_id", Json::Int(f.patron_id as i64));
                o.push_kv("patron_name", Json::str(society.citizens[f.patron_id].full_name()));
                o.push_kv("kind", Json::str(f.kind.as_str()));
                o.push_kv("title", Json::str(&f.title));
                o.push_kv("description", Json::str(&f.description));
                o.push_kv("target_citizen", f.target_citizen.map(|t| Json::Int(t as i64)).unwrap_or(Json::Null));
                o.push_kv("target_name", f.target_citizen.map(|t| Json::str(society.citizens[t].full_name())).unwrap_or(Json::Null));
                o.push_kv("reward_coin", Json::Int(f.reward_coin as i64));
                o.push_kv("completed", Json::Bool(f.completed));
                o
            })
            .collect();
        root.push_kv("favors", Json::arr(favors_arr));

        // 5. Fog-of-War Discovered Buildings & Shops (with layered history & succession!)
        let mut known_bldgs: Vec<&KnownBuildingIntel> = nb.buildings.values().collect();
        known_bldgs.sort_by(|a, b| b.last_observed_day.cmp(&a.last_observed_day));
        let bldgs_arr: Vec<Json> = known_bldgs
            .into_iter()
            .filter_map(|kb| {
                let b = city.buildings.get(kb.building_id)?;
                let age_days = cur_abs.saturating_sub(kb.last_observed_day);
                let mut o = Json::obj();
                o.push_kv("id", Json::Int(b.id as i64));
                o.push_kv("name", Json::str(&b.name));
                o.push_kv("kind", Json::str(b.kind.as_str()));
                o.push_kv("district", Json::str(&b.district));
                o.push_kv("era_built", Json::Int(b.era_built as i64));
                o.push_kv("deep_unlocked", Json::Bool(kb.deep_unlocked));
                o.push_kv("age_days", Json::Int(age_days as i64));
                o.push_kv("freshness", Json::str(staleness_label(age_days)));
                o.push_kv("observed_proprietor", kb.observed_proprietor.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
                o.push_kv("proprietor_id", self.shop_owners.get(&b.id).map(|&id| Json::Int(id as i64)).unwrap_or(Json::Null));
                o.push_kv("observed_heir", kb.observed_heir.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
                o.push_kv("delta_note", kb.last_delta_note.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
                o.push_kv("player_note", Json::str(&kb.player_note));

                // Current visible staff or residents
                let staff: Vec<Json> = society
                    .living_ids
                    .iter()
                    .copied()
                    .filter(|&cid| {
                        if b.kind.is_workplace() {
                            society.citizens[cid].workplace_id == Some(b.id)
                        } else {
                            society.citizens[cid].home_id == b.id
                        }
                    })
                    .map(|cid| {
                        let c = &society.citizens[cid];
                        let mut so = Json::obj();
                        so.push_kv("id", Json::Int(cid as i64));
                        so.push_kv("name", Json::str(c.full_name()));
                        so.push_kv("profession", Json::str(c.profession.as_str()));
                        so.push_kv("rank", Json::str(self.citizen_rank(cid).as_str()));
                        so.push_kv("is_proprietor", Json::Bool(self.shop_owners.get(&b.id) == Some(&cid)));
                        so
                    })
                    .collect();
                o.push_kv("staff", Json::arr(staff));

                if kb.deep_unlocked {
                    let hist: Vec<Json> = self
                        .ownership_history
                        .get(&b.id)
                        .map(|h| {
                            h.iter()
                                .map(|rec| {
                                    let mut ho = Json::obj();
                                    ho.push_kv("owner_id", Json::Int(rec.owner_id as i64));
                                    ho.push_kv("owner_name", Json::str(&rec.owner_name));
                                    ho.push_kv("from_year", Json::Int(rec.from_year as i64));
                                    ho.push_kv("to_year", rec.to_year.map(|y| Json::Int(y as i64)).unwrap_or(Json::Null));
                                    ho.push_kv("how_acquired", Json::str(&rec.how_acquired));
                                    ho
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    o.push_kv("ownership_history", Json::arr(hist));

                    if let Some(ev) = self.evaluate_succession(b.id, city, society) {
                        let mut se = Json::obj();
                        se.push_kv("heir_id", Json::Int(ev.heir_id as i64));
                        se.push_kv("heir_name", Json::str(&ev.heir_name));
                        se.push_kv("heir_reason", Json::str(&ev.heir_reason));
                        se.push_kv("heir_score", Json::Int(ev.heir_score as i64));
                        se.push_kv("runner_up_id", ev.runner_up_id.map(|v| Json::Int(v as i64)).unwrap_or(Json::Null));
                        se.push_kv("runner_up_name", ev.runner_up_name.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
                        se.push_kv("runner_up_reason", ev.runner_up_reason.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
                        se.push_kv("runner_up_score", ev.runner_up_score.map(|v| Json::Int(v as i64)).unwrap_or(Json::Null));
                        se.push_kv("contested", Json::Bool(ev.contested));
                        se.push_kv("apprentice_overrides_kin", Json::Bool(ev.apprentice_overrides_kin));
                        o.push_kv("succession", se);
                    } else {
                        o.push_kv("succession", Json::Null);
                    }
                }
                Some(o)
            })
            .collect();
        root.push_kv("known_buildings", Json::arr(bldgs_arr));

        root
    }

    /// Record a player reading a storefront sign, stepping inside a building, or inspecting its charter/staff.
    pub fn record_building_visit(
        &mut self,
        player_name: &str,
        bid: usize,
        unlock_deep: bool,
        city: &City,
        society: &Society,
        cur_abs: u32,
    ) -> Vec<String> {
        let mut updates = Vec::new();
        let Some(b) = city.buildings.get(bid) else {
            return updates;
        };
        let bname = b.name.clone();
        let cur_prop = self
            .shop_owners
            .get(&bid)
            .map(|&cid| society.citizens[cid].full_name());
        let cur_heir = self
            .evaluate_succession(bid, city, society)
            .map(|ev| format!("{} ({})", ev.heir_name, ev.heir_reason));

        let nb = self.notebook_mut(player_name);
        let mut newly_added = false;
        let entry = nb.buildings.entry(bid).or_insert_with(|| {
            newly_added = true;
            KnownBuildingIntel {
                building_id: bid,
                first_visited_day: cur_abs,
                last_observed_day: cur_abs,
                deep_unlocked: unlock_deep,
                observed_proprietor: cur_prop.clone(),
                observed_heir: if unlock_deep { cur_heir.clone() } else { None },
                last_delta_note: None,
                player_note: String::new(),
            }
        });

        let mut deltas = Vec::new();
        if !newly_added {
            if entry.observed_proprietor != cur_prop && cur_prop.is_some() {
                deltas.push(format!(
                    "Proprietor changed: {} → {}",
                    entry.observed_proprietor.as_deref().unwrap_or("None"),
                    cur_prop.as_deref().unwrap_or("None")
                ));
                entry.observed_proprietor = cur_prop;
            }
            if unlock_deep && !entry.deep_unlocked {
                entry.deep_unlocked = true;
                entry.observed_heir = cur_heir;
                updates.push(format!("Unlocked lineage & succession rolls for {bname}"));
            } else if entry.deep_unlocked && unlock_deep && entry.observed_heir != cur_heir && cur_heir.is_some() {
                deltas.push(format!(
                    "Heir Apparent shifted to {}",
                    cur_heir.as_deref().unwrap_or("Unknown")
                ));
                entry.observed_heir = cur_heir;
            }
            entry.last_observed_day = cur_abs;
            if !deltas.is_empty() {
                let dmsg = deltas.join("; ");
                entry.last_delta_note = Some(dmsg.clone());
                updates.push(format!("Updated {bname}: {dmsg}"));
            }
        } else {
            updates.push(format!("Logged {bname} in Buildings & Shops notebook"));
        }

        // When deep charter & succession rolls are unlocked, auto-pin Proprietor, Heir Apparent & Runner-Up into Notebook!
        if unlock_deep {
            let mut to_pin: Vec<(usize, String)> = Vec::new();
            if let Some(&pid) = self.shop_owners.get(&bid) {
                to_pin.push((pid, format!("Proprietor of {bname}")));
            }
            if let Some(ev) = self.evaluate_succession(bid, city, society) {
                to_pin.push((ev.heir_id, format!("Heir Apparent of {bname}")));
                if let Some(rid) = ev.runner_up_id {
                    to_pin.push((rid, format!("Succession Runner-Up at {bname}")));
                }
            }
            for (cid, note) in to_pin {
                self.pin_citizen_record(player_name, cid, cur_abs, &note, society);
            }
        }

        // Stepping inside the Grand Archive unlocks deep lineage rolls for all previously visited buildings!
        if b.kind == BuildingKind::Archive {
            let visited_ids: Vec<usize> = self
                .notebooks
                .get(player_name)
                .map(|n| n.buildings.keys().copied().collect())
                .unwrap_or_default();
            let mut heir_map: HashMap<usize, Option<String>> = HashMap::new();
            for vid in &visited_ids {
                heir_map.insert(
                    *vid,
                    self.evaluate_succession(*vid, city, society)
                        .map(|ev| format!("{} ({})", ev.heir_name, ev.heir_reason)),
                );
            }
            let nb2 = self.notebook_mut(player_name);
            let mut unlocked_cnt = 0;
            for vid in visited_ids {
                if let Some(kb) = nb2.buildings.get_mut(&vid) {
                    if !kb.deep_unlocked {
                        kb.deep_unlocked = true;
                        kb.observed_heir = heir_map.remove(&vid).flatten();
                        unlocked_cnt += 1;
                    }
                }
            }
            if unlocked_cnt > 0 {
                updates.push(format!("Grand Archive rolls unlocked deep lineages for {unlocked_cnt} visited buildings"));
            }
        }

        updates
    }

    pub fn set_building_note(&mut self, player_name: &str, bid: usize, note: String, cur_abs: u32) {
        let cur_prop = self.shop_owners.get(&bid).map(|&id| format!("Citizen #{id}"));
        let nb = self.notebook_mut(player_name);
        let trimmed = note.chars().take(280).collect::<String>();
        let entry = nb.buildings.entry(bid).or_insert_with(|| KnownBuildingIntel {
            building_id: bid,
            first_visited_day: cur_abs,
            last_observed_day: cur_abs,
            deep_unlocked: false,
            observed_proprietor: cur_prop,
            observed_heir: None,
            last_delta_note: None,
            player_note: String::new(),
        });
        entry.player_note = trimmed;
    }

    /// Rich layered Building Dossier JSON (public facade + stockroom immediately; lineage & succession when unlocked).
    pub fn building_dossier_json(
        &self,
        player_name: &str,
        bid: usize,
        city: &City,
        society: &Society,
        economy: &CityEconomy,
    ) -> Option<Json> {
        let b = city.buildings.get(bid)?;
        let mut o = economy.building_stock_json(city, bid)?;
        o.push_kv("district", Json::str(&b.district));
        o.push_kv("era_built", Json::Int(b.era_built as i64));
        o.push_kv("rebuilt_era", b.rebuilt_era.map(|e| Json::Int(e as i64)).unwrap_or(Json::Null));

        if let Some(&owner_cid) = self.shop_owners.get(&bid) {
            o.push_kv("proprietor_id", Json::Int(owner_cid as i64));
            o.push_kv("proprietor", Json::str(society.citizens[owner_cid].full_name()));
            o.push_kv("proprietor_rank", Json::str(self.citizen_rank(owner_cid).as_str()));
        } else {
            o.push_kv("proprietor_id", Json::Null);
            o.push_kv("proprietor", Json::Null);
        }

        // Public staff or household residents
        let staff: Vec<Json> = society
            .living_ids
            .iter()
            .copied()
            .filter(|&cid| {
                if b.kind.is_workplace() {
                    society.citizens[cid].workplace_id == Some(bid)
                } else {
                    society.citizens[cid].home_id == bid
                }
            })
            .map(|cid| {
                let c = &society.citizens[cid];
                let mut so = Json::obj();
                so.push_kv("id", Json::Int(cid as i64));
                so.push_kv("name", Json::str(c.full_name()));
                so.push_kv("profession", Json::str(c.profession.as_str()));
                so.push_kv("rank", Json::str(self.citizen_rank(cid).as_str()));
                so.push_kv("is_proprietor", Json::Bool(self.shop_owners.get(&bid) == Some(&cid)));
                so
            })
            .collect();
        o.push_kv("staff", Json::arr(staff));

        let kb = self.notebooks.get(player_name).and_then(|nb| nb.buildings.get(&bid));
        let deep_unlocked = kb.map(|k| k.deep_unlocked).unwrap_or(false);
        o.push_kv("deep_unlocked", Json::Bool(deep_unlocked));
        o.push_kv("player_note", Json::str(kb.map(|k| k.player_note.as_str()).unwrap_or("")));

        if deep_unlocked {
            let hist: Vec<Json> = self
                .ownership_history
                .get(&bid)
                .map(|h| {
                    h.iter()
                        .map(|rec| {
                            let mut ho = Json::obj();
                            ho.push_kv("owner_id", Json::Int(rec.owner_id as i64));
                            ho.push_kv("owner_name", Json::str(&rec.owner_name));
                            ho.push_kv("from_year", Json::Int(rec.from_year as i64));
                            ho.push_kv("to_year", rec.to_year.map(|y| Json::Int(y as i64)).unwrap_or(Json::Null));
                            ho.push_kv("how_acquired", Json::str(&rec.how_acquired));
                            ho
                        })
                        .collect()
                })
                .unwrap_or_default();
            o.push_kv("ownership_history", Json::arr(hist));

            if let Some(ev) = self.evaluate_succession(bid, city, society) {
                let mut se = Json::obj();
                se.push_kv("heir_id", Json::Int(ev.heir_id as i64));
                se.push_kv("heir_name", Json::str(&ev.heir_name));
                se.push_kv("heir_reason", Json::str(&ev.heir_reason));
                se.push_kv("heir_score", Json::Int(ev.heir_score as i64));
                se.push_kv("runner_up_id", ev.runner_up_id.map(|v| Json::Int(v as i64)).unwrap_or(Json::Null));
                se.push_kv("runner_up_name", ev.runner_up_name.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
                se.push_kv("runner_up_reason", ev.runner_up_reason.as_ref().map(|s| Json::str(s)).unwrap_or(Json::Null));
                se.push_kv("runner_up_score", ev.runner_up_score.map(|v| Json::Int(v as i64)).unwrap_or(Json::Null));
                se.push_kv("contested", Json::Bool(ev.contested));
                se.push_kv("apprentice_overrides_kin", Json::Bool(ev.apprentice_overrides_kin));
                o.push_kv("succession", se);
            } else {
                o.push_kv("succession", Json::Null);
            }
        }
        Some(o)
    }

    // ========================================================================
    // Binary Snapshot Persistence (zero third-party deps)
    // ========================================================================

    pub fn write_binary(&self, w: &mut BinWriter) {
        w.write_u32(0x504F_4C33); // Magic "POL3"
        w.write_i32(self.civic_treasury);
        w.write_u8(self.pending_edict as u8);
        w.write_u32(self.last_council_abs_day);

        // Active edicts
        let edicts = [
            EdictKind::MarketTax,
            EdictKind::BreadSubsidy,
            EdictKind::NightWatchExpansion,
            EdictKind::ApprenticeshipCharter,
        ];
        w.write_u32(edicts.len() as u32);
        for ek in edicts {
            w.write_u8(ek as u8);
            w.write_bool(self.edict_active(ek));
        }

        // Faction dynamic state (treasury, influence, leader)
        w.write_u32(self.factions.len() as u32);
        for f in &self.factions {
            w.write_i32(f.treasury);
            w.write_i32(f.influence);
            w.write_i32(f.leader_id.map(|id| id as i32).unwrap_or(-1));
        }

        // Council holders
        w.write_u32(self.council.len() as u32);
        for s in &self.council {
            w.write_u32(s.holder_id as u32);
        }

        // Council history
        w.write_u32(self.council_history.len() as u32);
        for rec in &self.council_history {
            w.write_u32(rec.year);
            w.write_u32(rec.day);
            w.write_u8(rec.edict as u8);
            w.write_bool(rec.passed);
            w.write_str(&rec.summary);
        }

        // Shop ownership & citizen ranks
        w.write_u32(self.shop_owners.len() as u32);
        for (&bid, &cid) in &self.shop_owners {
            w.write_u32(bid as u32);
            w.write_u32(cid as u32);
        }
        w.write_u32(self.citizen_ranks.len() as u32);
        for (&cid, &r) in &self.citizen_ranks {
            w.write_u32(cid as u32);
            w.write_u8(r as u8);
        }

        // Relationship edges
        w.write_u32(self.relations.len() as u32);
        for e in self.relations.values() {
            w.write_u32(e.from as u32);
            w.write_u32(e.to as u32);
            w.write_i32(e.affinity as i32);
            w.write_u8(e.trust);
            w.write_u8(e.respect);
            w.write_u8(e.kind as u8);
            w.write_u32(e.last_changed_day);
            w.write_str(&e.note);
        }

        // Goals
        w.write_u32(self.goals.len() as u32);
        for g in self.goals.values() {
            w.write_u32(g.citizen_id as u32);
            w.write_u8(g.kind as u8);
            w.write_str(&g.title);
            w.write_f32(g.progress);
            w.write_i32(g.target_citizen.map(|v| v as i32).unwrap_or(-1));
            w.write_i32(g.target_building.map(|v| v as i32).unwrap_or(-1));
            w.write_i32(g.target_edict.map(|e| e as i32).unwrap_or(-1));
            w.write_u32(g.started_day);
            w.write_u32(g.completed_count);
        }

        // Player Fog-of-War Notebooks (including custom notes & favors!)
        w.write_u32(self.notebooks.len() as u32);
        for (pname, nb) in &self.notebooks {
            w.write_str(pname);
            w.write_bool(nb.civic_charter_unlocked);
            w.write_u32(nb.civic_observed_day);
            w.write_u32(nb.next_favor_id);

            w.write_u32(nb.faction_standing.len() as u32);
            for (&fid, &st) in &nb.faction_standing {
                w.write_u32(fid as u32);
                w.write_i32(st);
            }

            w.write_u32(nb.citizens.len() as u32);
            for ki in nb.citizens.values() {
                w.write_u32(ki.citizen_id as u32);
                w.write_u32(ki.first_met_day);
                w.write_u32(ki.last_observed_day);
                w.write_str(&ki.observed_rank);
                w.write_str(ki.observed_guild.as_deref().unwrap_or(""));
                w.write_str(ki.observed_house.as_deref().unwrap_or(""));
                w.write_str(ki.observed_cloak.as_deref().unwrap_or(""));
                w.write_str(ki.observed_goal_title.as_deref().unwrap_or(""));
                w.write_i32(ki.observed_goal_progress.map(|v| v as i32).unwrap_or(-1));
                w.write_str(ki.last_delta_note.as_deref().unwrap_or(""));
                w.write_str(&ki.player_note);
            }

            w.write_u32(nb.edges.len() as u32);
            for ke in nb.edges.values() {
                w.write_u32(ke.from as u32);
                w.write_u32(ke.to as u32);
                w.write_u32(ke.observed_day);
                w.write_str(&ke.observed_kind);
                w.write_i32(ke.observed_affinity as i32);
                w.write_u8(ke.observed_trust);
                w.write_u8(ke.observed_respect);
                w.write_str(&ke.source);
                w.write_str(ke.last_delta_note.as_deref().unwrap_or(""));
            }

            w.write_u32(nb.favors.len() as u32);
            for f in &nb.favors {
                w.write_u32(f.id);
                w.write_u32(f.patron_id as u32);
                w.write_u8(f.kind as u8);
                w.write_str(&f.title);
                w.write_str(&f.description);
                w.write_i32(f.target_citizen.map(|v| v as i32).unwrap_or(-1));
                w.write_i32(f.target_building.map(|v| v as i32).unwrap_or(-1));
                w.write_str(f.good_id.as_deref().unwrap_or(""));
                w.write_i32(f.good_qty);
                w.write_i32(f.reward_coin);
                w.write_i32(f.faction_id.map(|v| v as i32).unwrap_or(-1));
                w.write_u32(f.created_day);
                w.write_bool(f.completed);
            }

            // POL2: Fog-of-War discovered buildings & custom building notes
            w.write_u32(nb.buildings.len() as u32);
            for kb in nb.buildings.values() {
                w.write_u32(kb.building_id as u32);
                w.write_u32(kb.first_visited_day);
                w.write_u32(kb.last_observed_day);
                w.write_bool(kb.deep_unlocked);
                w.write_str(kb.observed_proprietor.as_deref().unwrap_or(""));
                w.write_str(kb.observed_heir.as_deref().unwrap_or(""));
                w.write_str(kb.last_delta_note.as_deref().unwrap_or(""));
                w.write_str(&kb.player_note);
            }
        }

        // POL2: Multi-generation building ownership history
        w.write_u32(self.ownership_history.len() as u32);
        for (&bid, hist) in &self.ownership_history {
            w.write_u32(bid as u32);
            w.write_u32(hist.len() as u32);
            for rec in hist {
                w.write_u32(rec.owner_id as u32);
                w.write_str(&rec.owner_name);
                w.write_u32(rec.from_year);
                w.write_i32(rec.to_year.map(|y| y as i32).unwrap_or(-1));
                w.write_str(&rec.how_acquired);
            }
        }
    }

    pub fn read_binary_into(&mut self, r: &mut BinReader) -> Result<(), String> {
        let magic = match r.read_u32() {
            Ok(m) => m,
            Err(_) => return Ok(()), // Backward-compatible with pre-POL1 snapshots!
        };
        if magic != 0x504F_4C31 && magic != 0x504F_4C32 && magic != 0x504F_4C33 {
            return Ok(());
        }
        let is_v2 = magic == 0x504F_4C32 || magic == 0x504F_4C33;
        let is_v3 = magic == 0x504F_4C33;
        self.civic_treasury = r.read_i32()?;
        self.pending_edict = EdictKind::from_u8(r.read_u8()?);
        self.last_council_abs_day = r.read_u32()?;

        let n_edicts = r.read_u32()? as usize;
        for _ in 0..n_edicts {
            let ek = EdictKind::from_u8(r.read_u8()?);
            let act = r.read_bool()?;
            self.active_edicts.insert(ek, act);
        }

        let n_fac = r.read_u32()? as usize;
        for i in 0..n_fac {
            let tr = r.read_i32()?;
            let inf = r.read_i32()?;
            let lid = r.read_i32()?;
            if let Some(f) = self.factions.get_mut(i) {
                f.treasury = tr;
                f.influence = inf;
                f.leader_id = if lid >= 0 { Some(lid as usize) } else { None };
            }
        }

        let n_council = r.read_u32()? as usize;
        for i in 0..n_council {
            let hid = r.read_u32()? as usize;
            if let Some(s) = self.council.get_mut(i) {
                s.holder_id = hid;
            }
        }

        let n_hist = r.read_u32()? as usize;
        self.council_history.clear();
        for _ in 0..n_hist {
            self.council_history.push(CouncilRecord {
                year: r.read_u32()?,
                day: r.read_u32()?,
                edict: EdictKind::from_u8(r.read_u8()?),
                passed: r.read_bool()?,
                summary: r.read_str()?,
                votes_for: Vec::new(),
                votes_against: Vec::new(),
            });
        }

        let n_owners = r.read_u32()? as usize;
        self.shop_owners.clear();
        for _ in 0..n_owners {
            let bid = r.read_u32()? as usize;
            let cid = r.read_u32()? as usize;
            self.shop_owners.insert(bid, cid);
        }

        let n_ranks = r.read_u32()? as usize;
        self.citizen_ranks.clear();
        for _ in 0..n_ranks {
            let cid = r.read_u32()? as usize;
            let rk = GuildRank::from_u8(r.read_u8()?);
            self.citizen_ranks.insert(cid, rk);
        }

        let n_edges = r.read_u32()? as usize;
        self.relations.clear();
        for _ in 0..n_edges {
            let from = r.read_u32()? as usize;
            let to = r.read_u32()? as usize;
            let aff = r.read_i32()? as i16;
            let tr = r.read_u8()?;
            let resp = r.read_u8()?;
            let kind = RelationKind::from_u8(r.read_u8()?);
            let day = r.read_u32()?;
            let note = r.read_str()?;
            self.relations.insert((from, to), RelationEdge {
                from,
                to,
                affinity: aff,
                trust: tr,
                respect: resp,
                kind,
                last_changed_day: day,
                note,
            });
        }

        let n_goals = r.read_u32()? as usize;
        self.goals.clear();
        for _ in 0..n_goals {
            let cid = r.read_u32()? as usize;
            let kind = GoalKind::from_u8(r.read_u8()?);
            let title = r.read_str()?;
            let progress = r.read_f32()?;
            let tc = r.read_i32()?;
            let tb = r.read_i32()?;
            let te = r.read_i32()?;
            let started = r.read_u32()?;
            let comp = r.read_u32()?;
            self.goals.insert(cid, CitizenGoal {
                citizen_id: cid,
                kind,
                title,
                progress,
                target_citizen: if tc >= 0 { Some(tc as usize) } else { None },
                target_building: if tb >= 0 { Some(tb as usize) } else { None },
                target_edict: if te >= 0 { Some(EdictKind::from_u8(te as u8)) } else { None },
                started_day: started,
                completed_count: comp,
            });
        }

        let n_nb = r.read_u32()? as usize;
        self.notebooks.clear();
        for _ in 0..n_nb {
            let pname = r.read_str()?;
            let mut nb = PlayerNotebook::new();
            nb.civic_charter_unlocked = r.read_bool()?;
            nb.civic_observed_day = r.read_u32()?;
            nb.next_favor_id = r.read_u32()?;

            let n_fs = r.read_u32()? as usize;
            for _ in 0..n_fs {
                let fid = r.read_u32()? as usize;
                let st = r.read_i32()?;
                nb.faction_standing.insert(fid, st);
            }

            let n_kc = r.read_u32()? as usize;
            for _ in 0..n_kc {
                let cid = r.read_u32()? as usize;
                let fm = r.read_u32()?;
                let lo = r.read_u32()?;
                let rk = r.read_str()?;
                let g = r.read_str()?;
                let h = r.read_str()?;
                let cl = if is_v3 { r.read_str()? } else { String::new() };
                let gt = r.read_str()?;
                let gp = r.read_i32()?;
                let dn = r.read_str()?;
                let pn = r.read_str()?;
                nb.citizens.insert(cid, KnownCitizenIntel {
                    citizen_id: cid,
                    first_met_day: fm,
                    last_observed_day: lo,
                    observed_rank: rk,
                    observed_guild: if g.is_empty() { None } else { Some(g) },
                    observed_house: if h.is_empty() { None } else { Some(h) },
                    observed_cloak: if cl.is_empty() { None } else { Some(cl) },
                    observed_goal_title: if gt.is_empty() { None } else { Some(gt) },
                    observed_goal_progress: if gp >= 0 { Some(gp as u8) } else { None },
                    last_delta_note: if dn.is_empty() { None } else { Some(dn) },
                    player_note: pn,
                });
            }

            let n_ke = r.read_u32()? as usize;
            for _ in 0..n_ke {
                let from = r.read_u32()? as usize;
                let to = r.read_u32()? as usize;
                let od = r.read_u32()?;
                let ok = r.read_str()?;
                let oa = r.read_i32()? as i16;
                let ot = r.read_u8()?;
                let or = r.read_u8()?;
                let src = r.read_str()?;
                let dn = r.read_str()?;
                nb.edges.insert((from, to), KnownEdgeIntel {
                    from,
                    to,
                    observed_day: od,
                    observed_kind: ok,
                    observed_affinity: oa,
                    observed_trust: ot,
                    observed_respect: or,
                    source: src,
                    last_delta_note: if dn.is_empty() { None } else { Some(dn) },
                });
            }

            let n_fav = r.read_u32()? as usize;
            for _ in 0..n_fav {
                let id = r.read_u32()?;
                let patron_id = r.read_u32()? as usize;
                let kind = FavorKind::from_u8(r.read_u8()?);
                let title = r.read_str()?;
                let description = r.read_str()?;
                let tc = r.read_i32()?;
                let tb = r.read_i32()?;
                let gid = r.read_str()?;
                let gq = r.read_i32()?;
                let rc = r.read_i32()?;
                let fac = r.read_i32()?;
                let cd = r.read_u32()?;
                let comp = r.read_bool()?;
                nb.favors.push(ActiveFavor {
                    id,
                    patron_id,
                    kind,
                    title,
                    description,
                    target_citizen: if tc >= 0 { Some(tc as usize) } else { None },
                    target_building: if tb >= 0 { Some(tb as usize) } else { None },
                    good_id: if gid.is_empty() { None } else { Some(gid) },
                    good_qty: gq,
                    reward_coin: rc,
                    faction_id: if fac >= 0 { Some(fac as usize) } else { None },
                    created_day: cd,
                    completed: comp,
                });
            }

            if is_v2 {
                let n_kb = r.read_u32()? as usize;
                for _ in 0..n_kb {
                    let bid = r.read_u32()? as usize;
                    let fv = r.read_u32()?;
                    let lo = r.read_u32()?;
                    let du = r.read_bool()?;
                    let op = r.read_str()?;
                    let oh = r.read_str()?;
                    let dn = r.read_str()?;
                    let pn = r.read_str()?;
                    nb.buildings.insert(bid, KnownBuildingIntel {
                        building_id: bid,
                        first_visited_day: fv,
                        last_observed_day: lo,
                        deep_unlocked: du,
                        observed_proprietor: if op.is_empty() { None } else { Some(op) },
                        observed_heir: if oh.is_empty() { None } else { Some(oh) },
                        last_delta_note: if dn.is_empty() { None } else { Some(dn) },
                        player_note: pn,
                    });
                }
            }

            self.notebooks.insert(pname, nb);
        }

        if is_v2 {
            let n_oh = r.read_u32()? as usize;
            self.ownership_history.clear();
            for _ in 0..n_oh {
                let bid = r.read_u32()? as usize;
                let n_rec = r.read_u32()? as usize;
                let mut hist = Vec::with_capacity(n_rec);
                for _ in 0..n_rec {
                    let oid = r.read_u32()? as usize;
                    let oname = r.read_str()?;
                    let fy = r.read_u32()?;
                    let ty = r.read_i32()?;
                    let how = r.read_str()?;
                    hist.push(OwnershipRecord {
                        owner_id: oid,
                        owner_name: oname,
                        from_year: fy,
                        to_year: if ty >= 0 { Some(ty as u32) } else { None },
                        how_acquired: how,
                    });
                }
                self.ownership_history.insert(bid, hist);
            }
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
    fn politics_initializes_council_houses_relations_and_goals() {
        let p = Planet::generate(7777, 3);
        let r = RegionHistory::generate(&p, 0);
        let c = City::generate(&r, r.flagship_settlement_id);
        let s = Society::generate(&p, &r, &c);
        let live = LiveWorld::new(&c, &s);

        assert_eq!(live.politics.council.len(), 6, "Expected 6 City Council seats");
        let houses = live
            .politics
            .factions
            .iter()
            .filter(|f| f.kind == FactionKind::GreatHouse)
            .count();
        assert!(houses >= 2, "Expected Great Dynastic Houses, got {houses}");
        assert!(!live.politics.shop_owners.is_empty(), "Expected named Master Proprietors");
        assert!(!live.politics.relations.is_empty(), "Expected seeded directed relationship edges");
        assert_eq!(live.politics.goals.len(), s.living_ids.len(), "Every living citizen should have a long-term goal");
    }

    #[test]
    fn weekly_council_session_and_fog_of_war_staleness_work() {
        let p = Planet::generate(8888, 3);
        let r = RegionHistory::generate(&p, 0);
        let c = City::generate(&r, r.flagship_settlement_id);
        let mut s = Society::generate(&p, &r, &c);
        let mut live = LiveWorld::new(&c, &s);

        // Fresh player starts with a blank Fog-of-War notebook!
        let nb0 = live.politics.notebook_json("Tester", &c, &s, live.year, live.day_of_year);
        assert_eq!(nb0.get("civic_charter_unlocked").and_then(|v| v.as_bool()), Some(false));
        assert_eq!(live.politics.notebooks.get("Tester").map(|n| n.citizens.len()).unwrap_or(0), 0);

        // Meet a citizen and ask about ambitions & gossip
        let cid = s.living_ids[0];
        let cur_abs = abs_day(live.year, 14);
        let updates = live.politics.record_player_encounter("Tester", cid, "ambitions", cur_abs, &s);
        assert!(!updates.is_empty());
        live.politics.set_player_note("Tester", cid, "Watch this merchant closely.".into(), cur_abs);

        // 8 days later, that note should register as stale!
        assert_eq!(staleness_label(8), "stale");
        assert_eq!(staleness_label(5), "aging");
        assert_eq!(staleness_label(2), "fresh");

        // Weekly Council session on Day 15 debates & logs a record
        assert!(live.politics.is_council_day(15));
        assert!(!live.politics.is_council_day(14));
        let rec = live.politics.run_council_session(&c, &mut s, &mut live.economy, live.year, 15, &mut live.rng);
        assert!(!rec.summary.is_empty());
        assert_eq!(live.politics.council_history.len(), 1);

        // Binary roundtrip preserves custom notes & council history
        let mut w = BinWriter::new();
        live.politics.write_binary(&mut w);
        let bytes = w.into_bytes();
        let mut br = BinReader::new(&bytes).unwrap();
        let mut fresh_pol = CityPolitics::init(&c, &s, live.year, 14, &mut Rng::from_seed(99));
        fresh_pol.read_binary_into(&mut br).unwrap();
        assert_eq!(fresh_pol.council_history.len(), 1);
        assert_eq!(
            fresh_pol.notebooks.get("Tester").and_then(|nb| nb.citizens.get(&cid)).map(|k| k.player_note.as_str()),
            Some("Watch this merchant closely.")
        );
    }

    #[test]
    fn building_lineages_coworker_ties_and_weighted_succession_work() {
        let p = Planet::generate(9999, 3);
        let r = RegionHistory::generate(&p, 0);
        let c = City::generate(&r, r.flagship_settlement_id);
        let s = Society::generate(&p, &r, &c);
        let mut live = LiveWorld::new(&c, &s);

        // Multi-generation ownership history populated from Stage 4
        let multi_gen_shops = live
            .politics
            .ownership_history
            .values()
            .filter(|h| h.len() >= 2)
            .count();
        assert!(multi_gen_shops >= 3, "Expected multi-generation shop histories, got {multi_gen_shops}");

        // Automatic Coworker edges exist between staff sharing a workplace
        let coworker_edges = live
            .politics
            .relations
            .values()
            .filter(|e| e.kind == RelationKind::Coworker)
            .count();
        assert!(coworker_edges >= 10, "Expected automatic Coworker edges, got {coworker_edges}");

        // Layered Fog-of-War Building Inspection: public visit vs. deep charter unlock (pick non-Archive shop!)
        let shop_id = *live
            .politics
            .shop_owners
            .keys()
            .find(|&&bid| c.buildings[bid].kind != BuildingKind::Archive)
            .unwrap();
        let cur_abs = abs_day(live.year, 14);
        live.politics.record_building_visit("Wayfarer", shop_id, false, &c, &s, cur_abs);
        let pub_json = live
            .politics
            .building_dossier_json("Wayfarer", shop_id, &c, &s, &live.economy)
            .unwrap();
        assert_eq!(pub_json.get("deep_unlocked").and_then(|v| v.as_bool()), Some(false));
        assert!(pub_json.get("ownership_history").is_none());

        // Inspecting interior charter unlocks multi-generation past proprietors & succession
        live.politics.record_building_visit("Wayfarer", shop_id, true, &c, &s, cur_abs);
        let deep_json = live
            .politics
            .building_dossier_json("Wayfarer", shop_id, &c, &s, &live.economy)
            .unwrap();
        assert_eq!(deep_json.get("deep_unlocked").and_then(|v| v.as_bool()), Some(true));
        assert!(deep_json.get("ownership_history").is_some());
    }
}
