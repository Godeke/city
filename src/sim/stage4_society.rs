use std::collections::HashMap;

use crate::sim::stage1_planet::Planet;
use crate::sim::stage2_region::RegionHistory;
use crate::sim::stage3_city::{BuildingKind, City};
use crate::util::json::Json;
use crate::util::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Education {
    None,
    Apprenticed,
    Scriptorium,
    Scholar,
}

impl Education {
    pub fn as_str(self) -> &'static str {
        match self {
            Education::None => "Unschooled",
            Education::Apprenticed => "Guild-Apprenticed",
            Education::Scriptorium => "Scriptorium-Educated",
            Education::Scholar => "Archive Scholar",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profession {
    Child,
    Blacksmith,
    Baker,
    Weaver,
    Carpenter,
    Apothecary,
    Merchant,
    Tavernkeeper,
    Guard,
    Archivist,
    Scribe,
    Farmer,
    Laborer,
    Guildmaster,
    Steward,
    Elder,
}

impl Profession {
    pub fn as_str(self) -> &'static str {
        match self {
            Profession::Child => "Youth",
            Profession::Blacksmith => "Blacksmith",
            Profession::Baker => "Baker",
            Profession::Weaver => "Weaver",
            Profession::Carpenter => "Carpenter",
            Profession::Apothecary => "Apothecary",
            Profession::Merchant => "Merchant",
            Profession::Tavernkeeper => "Tavernkeeper",
            Profession::Guard => "City Guard",
            Profession::Archivist => "Archivist",
            Profession::Scribe => "Scribe",
            Profession::Farmer => "Farmer",
            Profession::Laborer => "Laborer",
            Profession::Guildmaster => "Guildmaster",
            Profession::Steward => "Steward",
            Profession::Elder => "Retired Elder",
        }
    }

    pub fn preferred_building(self) -> BuildingKind {
        match self {
            Profession::Blacksmith => BuildingKind::Smithy,
            Profession::Baker => BuildingKind::Bakery,
            Profession::Weaver => BuildingKind::Weaver,
            Profession::Carpenter => BuildingKind::Carpenter,
            Profession::Apothecary => BuildingKind::Apothecary,
            Profession::Merchant => BuildingKind::MarketHall,
            Profession::Tavernkeeper => BuildingKind::Tavern,
            Profession::Guard => BuildingKind::Guardhouse,
            Profession::Archivist => BuildingKind::Archive,
            Profession::Scribe => BuildingKind::School,
            Profession::Farmer => BuildingKind::Farmhouse,
            Profession::Guildmaster => BuildingKind::GuildHall,
            Profession::Steward => BuildingKind::Keep,
            Profession::Laborer => BuildingKind::Warehouse,
            Profession::Child | Profession::Elder => BuildingKind::House,
        }
    }

    pub fn daily_wage(self) -> i32 {
        match self {
            Profession::Guildmaster | Profession::Steward => 18,
            Profession::Merchant | Profession::Apothecary | Profession::Archivist => 13,
            Profession::Blacksmith | Profession::Tavernkeeper | Profession::Scribe => 11,
            Profession::Guard | Profession::Carpenter | Profession::Baker | Profession::Weaver => 9,
            Profession::Farmer | Profession::Laborer => 7,
            Profession::Elder => 4,
            Profession::Child => 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Personality {
    pub curiosity: u8, // 0..100
    pub honesty: u8,
    pub ambition: u8,
    pub empathy: u8,
    pub courage: u8,
    pub greed: u8,
}

impl Personality {
    pub fn random(rng: &mut Rng) -> Self {
        Self {
            curiosity: rng.range_i32(10, 95) as u8,
            honesty: rng.range_i32(10, 95) as u8,
            ambition: rng.range_i32(10, 95) as u8,
            empathy: rng.range_i32(10, 95) as u8,
            courage: rng.range_i32(10, 95) as u8,
            greed: rng.range_i32(10, 95) as u8,
        }
    }

    pub fn inherit(a: &Personality, b: &Personality, rng: &mut Rng) -> Self {
        let mix = |x: u8, y: u8, rng: &mut Rng| -> u8 {
            let avg = (x as i32 + y as i32) / 2;
            (avg + rng.range_i32(-22, 22)).clamp(5, 98) as u8
        };
        Self {
            curiosity: mix(a.curiosity, b.curiosity, rng),
            honesty: mix(a.honesty, b.honesty, rng),
            ambition: mix(a.ambition, b.ambition, rng),
            empathy: mix(a.empathy, b.empathy, rng),
            courage: mix(a.courage, b.courage, rng),
            greed: mix(a.greed, b.greed, rng),
        }
    }

    pub fn trait_tags(&self) -> Vec<&'static str> {
        let mut tags = Vec::new();
        if self.curiosity >= 72 { tags.push("Inquisitive"); } else if self.curiosity <= 28 { tags.push("Set in Ways"); }
        if self.honesty >= 72 { tags.push("Plainspoken"); } else if self.honesty <= 28 { tags.push("Secretive"); }
        if self.ambition >= 72 { tags.push("Ambitious"); } else if self.ambition <= 28 { tags.push("Content"); }
        if self.empathy >= 72 { tags.push("Warm-Hearted"); } else if self.empathy <= 28 { tags.push("Aloof"); }
        if self.courage >= 72 { tags.push("Stalwart"); } else if self.courage <= 28 { tags.push("Cautious"); }
        if self.greed >= 72 { tags.push("Calculating"); }
        if tags.is_empty() {
            tags.push("Measured");
        }
        tags
    }
}

#[derive(Clone, Debug)]
pub struct LifeEvent {
    pub year: u32,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct KnownFact {
    pub id: u32,
    pub category: String, // "self", "family", "rumor", "history", "distant", "work"
    pub subject: String,
    pub text: String,
    pub source: String,   // "memory", "family_lore", "rumor", "archive"
    pub confidence: u8,   // 30..100
}

#[derive(Clone, Debug)]
pub struct Citizen {
    pub id: usize,
    pub given_name: String,
    pub surname: String,
    pub generation: u8,
    pub birth_year: u32,
    pub death_year: Option<u32>,
    pub cause_of_death: Option<String>,
    pub education: Education,
    pub profession: Profession,
    pub home_id: usize,
    pub workplace_id: Option<usize>,
    pub parents: Option<(usize, usize)>,
    pub spouse_id: Option<usize>,
    pub children: Vec<usize>,
    pub friends: Vec<usize>,
    pub rivals: Vec<usize>,
    pub personality: Personality,
    pub craft_skill: u8,
    pub lore_skill: u8,
    pub coin: i32,
    pub cloak_color: [u8; 3],
    pub biography: Vec<LifeEvent>,
    pub facts: Vec<KnownFact>,
}

impl Citizen {
    pub fn full_name(&self) -> String {
        format!("{} {}", self.given_name, self.surname)
    }

    pub fn is_alive(&self) -> bool {
        self.death_year.is_none()
    }

    pub fn age(&self, current_year: u32) -> u32 {
        current_year.saturating_sub(self.birth_year)
    }
}

#[derive(Clone, Debug)]
pub struct ArchiveBook {
    pub id: usize,
    pub title: String,
    pub author: String,
    pub year_written: u32,
    pub category: String, // "World Atlas", "Regional Chronicle", "City Eras", "Lineage Roll", "Distant Tales"
    pub chapters: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct OwnershipRecord {
    pub owner_id: usize,
    pub owner_name: String,
    pub from_year: u32,
    pub to_year: Option<u32>,
    pub how_acquired: String, // "Chartered Founder" | "Inherited (Kin)" | "Trusted Apprentice" | "Trusted Apprentice (Overrode Kin)" | "Guild Charter"
}

#[derive(Clone, Debug)]
pub struct Society {
    pub current_year: u32,
    pub generations_simulated: u8,
    pub citizens: Vec<Citizen>,
    pub living_ids: Vec<usize>,
    pub books: Vec<ArchiveBook>,
    pub next_fact_id: u32,
    pub building_history: HashMap<usize, Vec<OwnershipRecord>>,
}

impl Society {
    pub fn generate(planet: &Planet, region: &RegionHistory, city: &City) -> Self {
        let seed = city.seed ^ 0x4000_0000;
        let mut rng = Rng::from_seed(seed);
        let culture = &region.cultures[region.settlements[city.settlement_id].culture_id];

        let sim_years = 128u32;
        let start_year = city.current_year.saturating_sub(sim_years);
        let end_year = city.current_year;

        let residences: Vec<usize> = city
            .buildings
            .iter()
            .filter(|b| b.kind.is_residence())
            .map(|b| b.id)
            .collect();
        let workplaces: Vec<(usize, BuildingKind, usize)> = city
            .buildings
            .iter()
            .filter(|b| b.kind.is_workplace())
            .map(|b| (b.id, b.kind, b.workstations.len().max(2)))
            .collect();

        // Pick the least-crowded matching workplace (capped to station capacity so shops stay 2–4 workers!)
        let pick_workplace = |prof: Profession, citizens_so_far: &[Citizen], rng: &mut Rng| -> Option<usize> {
            if matches!(prof, Profession::Child | Profession::Elder) {
                return None;
            }
            let pref = prof.preferred_building();
            let mut candidates: Vec<(usize, usize, usize)> = workplaces
                .iter()
                .filter(|&&(_, k, _)| k == pref)
                .map(|&(id, _, cap)| {
                    let count = citizens_so_far
                        .iter()
                        .filter(|c| c.is_alive() && c.workplace_id == Some(id))
                        .count();
                    (id, count, cap)
                })
                .collect();
            if candidates.is_empty() {
                return None;
            }
            candidates.sort_by_key(|&(_, count, _)| count);
            let min_count = candidates[0].1;
            let best_cap = candidates[0].2;
            // Allow at most `cap` (workstations.len(), i.e. 3–4) active workers per building
            if min_count >= best_cap {
                // Overflow cleanly into outdoor/civic duties (Warehouse / Market / Farm) if room exists
                let mut fallback: Vec<(usize, usize)> = workplaces
                    .iter()
                    .filter(|&&(_, k, _)| matches!(k, BuildingKind::Farmhouse | BuildingKind::Warehouse | BuildingKind::MarketHall | BuildingKind::Guardhouse))
                    .map(|&(id, _, _)| {
                        let count = citizens_so_far
                            .iter()
                            .filter(|c| c.is_alive() && c.workplace_id == Some(id))
                            .count();
                        (id, count)
                    })
                    .collect();
                fallback.sort_by_key(|&(_, c)| c);
                return fallback.first().map(|&(id, _)| id);
            }
            let tied: Vec<usize> = candidates
                .iter()
                .filter(|&&(_, c, _)| c == min_count)
                .map(|&(id, _, _)| id)
                .collect();
            rng.choose(&tied).copied()
        };

        // Weighted medieval workforce distribution: abundant farmers, laborers, artisans, guards; scarce stewards/guildmasters/archivists
        let adult_profs = [
            Profession::Farmer, Profession::Farmer, Profession::Farmer, Profession::Farmer,
            Profession::Laborer, Profession::Laborer, Profession::Laborer, Profession::Laborer,
            Profession::Guard, Profession::Guard, Profession::Guard,
            Profession::Merchant, Profession::Merchant, Profession::Merchant,
            Profession::Blacksmith, Profession::Blacksmith,
            Profession::Baker, Profession::Baker,
            Profession::Weaver, Profession::Weaver,
            Profession::Carpenter, Profession::Carpenter,
            Profession::Tavernkeeper, Profession::Tavernkeeper,
            Profession::Apothecary,
            Profession::Scribe,
            Profession::Archivist,
            Profession::Guildmaster,
            Profession::Steward,
        ];

        let mut citizens: Vec<Citizen> = Vec::with_capacity(1400);
        let mut next_fact_id = 1u32;

        // 1. Seed Generation 0: 44 founding couples (88 adults) + 18 single pioneers at start_year
        for i in 0..44 {
            let surname = culture.gen_surname(&mut rng);
            let home_id = residences[i % residences.len()];
            let age_a = rng.range_i32(20, 32) as u32;
            let age_b = rng.range_i32(19, 31) as u32;
            let prof_a = *rng.choose(&adult_profs).unwrap();
            let prof_b = *rng.choose(&adult_profs).unwrap();
            let id_a = citizens.len();
            let id_b = id_a + 1;

            let name_a = culture.gen_given_name(&mut rng);
            let name_b = culture.gen_given_name(&mut rng);
            let marry_yr = start_year.saturating_sub(rng.range_i32(1, 5) as u32);

            let mut cit_a = Citizen {
                id: id_a,
                given_name: name_a.clone(),
                surname: surname.clone(),
                generation: 1,
                birth_year: start_year.saturating_sub(age_a),
                death_year: None,
                cause_of_death: None,
                education: if rng.chance(0.4) { Education::Apprenticed } else if rng.chance(0.25) { Education::Scriptorium } else { Education::None },
                profession: prof_a,
                home_id,
                workplace_id: pick_workplace(prof_a, &citizens, &mut rng),
                parents: None,
                spouse_id: Some(id_b),
                children: Vec::new(),
                friends: Vec::new(),
                rivals: Vec::new(),
                personality: Personality::random(&mut rng),
                craft_skill: rng.range_i32(30, 82) as u8,
                lore_skill: rng.range_i32(15, 75) as u8,
                coin: rng.range_i32(25, 160),
                cloak_color: cloak_color_for_prof(prof_a, &mut rng),
                biography: vec![
                    LifeEvent { year: start_year.saturating_sub(age_a), text: format!("Born into an early {} household.", city.name) },
                    LifeEvent { year: marry_yr, text: format!("Married {name_b} {surname} and settled at {}.", city.buildings[home_id].name) },
                ],
                facts: Vec::new(),
            };
            let cit_b = Citizen {
                id: id_b,
                given_name: name_b,
                surname: surname.clone(),
                generation: 1,
                birth_year: start_year.saturating_sub(age_b),
                death_year: None,
                cause_of_death: None,
                education: if rng.chance(0.45) { Education::Apprenticed } else if rng.chance(0.3) { Education::Scriptorium } else { Education::None },
                profession: prof_b,
                home_id,
                workplace_id: pick_workplace(prof_b, &citizens, &mut rng),
                parents: None,
                spouse_id: Some(id_a),
                children: Vec::new(),
                friends: Vec::new(),
                rivals: Vec::new(),
                personality: Personality::random(&mut rng),
                craft_skill: rng.range_i32(28, 80) as u8,
                lore_skill: rng.range_i32(15, 75) as u8,
                coin: rng.range_i32(25, 150),
                cloak_color: cloak_color_for_prof(prof_b, &mut rng),
                biography: vec![
                    LifeEvent { year: start_year.saturating_sub(age_b), text: format!("Born in the {} district.", city.buildings[home_id].district) },
                    LifeEvent { year: marry_yr, text: format!("Married {name_a} {surname}.") },
                ],
                facts: Vec::new(),
            };
            cit_a.coin += 10;
            citizens.push(cit_a);
            citizens.push(cit_b);
        }

        // Track multi-generation proprietorship history for every workplace building!
        let mut building_history: HashMap<usize, Vec<OwnershipRecord>> = HashMap::new();
        let mut current_owner: HashMap<usize, usize> = HashMap::new();
        for &(wid, _, _) in &workplaces {
            if let Some(founder) = citizens
                .iter()
                .filter(|c| c.is_alive() && c.workplace_id == Some(wid))
                .max_by_key(|c| c.craft_skill as i32 + c.lore_skill as i32 / 2)
                .map(|c| c.id)
            {
                current_owner.insert(wid, founder);
                building_history.entry(wid).or_default().push(OwnershipRecord {
                    owner_id: founder,
                    owner_name: citizens[founder].full_name(),
                    from_year: start_year,
                    to_year: None,
                    how_acquired: "Chartered Founder".into(),
                });
            }
        }

        // 2. Simulate 128 years of births, education, careers, marriages, rivalries, succession, and mortality!
        for year in start_year..=end_year {
            let living_count = citizens.iter().filter(|c| c.is_alive()).count();
            let mut succession_queue: Vec<(usize, usize)> = Vec::new(); // (building_id, outgoing_owner_id)

            // A) Mortality (natural aging + rare illness/accident)
            for i in 0..citizens.len() {
                if !citizens[i].is_alive() {
                    continue;
                }
                let age = year.saturating_sub(citizens[i].birth_year);
                let death_prob = if age < 45 {
                    0.004
                } else if age < 60 {
                    0.018
                } else if age < 72 {
                    0.065
                } else if age < 82 {
                    0.18
                } else {
                    0.42
                };
                if rng.chance(death_prob) {
                    let cause = if age >= 62 {
                        *rng.choose(&["peaceful old age", "winter chill in old age", "failing heart"]).unwrap()
                    } else {
                        *rng.choose(&["autumn fever", "workshop mishap", "river fog ague", "sudden malady"]).unwrap()
                    };
                    citizens[i].death_year = Some(year);
                    citizens[i].cause_of_death = Some(cause.to_string());
                    if let Some(wid) = citizens[i].workplace_id {
                        if current_owner.get(&wid) == Some(&i) {
                            succession_queue.push((wid, i));
                        }
                    }
                    citizens[i].biography.push(LifeEvent {
                        year,
                        text: format!("Passed away at age {age} from {cause}."),
                    });
                    if let Some(sp) = citizens[i].spouse_id {
                        if citizens[sp].is_alive() {
                            let dead_name = citizens[i].full_name();
                            citizens[sp].spouse_id = None;
                            citizens[sp].biography.push(LifeEvent {
                                year,
                                text: format!("Widowed after the passing of {dead_name}."),
                            });
                        }
                    }
                }
            }

            // B) Education (age 10), Coming-of-Age Career (age 17), Retirement (age 64)
            for i in 0..citizens.len() {
                if !citizens[i].is_alive() {
                    continue;
                }
                let age = year.saturating_sub(citizens[i].birth_year);
                if age == 10 {
                    let parent_wealth = citizens[i]
                        .parents
                        .map(|(p1, p2)| citizens[p1].coin + citizens[p2].coin)
                        .unwrap_or(60);
                    let cur = citizens[i].personality.curiosity;
                    let edu = if cur > 70 && parent_wealth > 110 {
                        Education::Scholar
                    } else if parent_wealth > 95 || cur > 58 {
                        Education::Scriptorium
                    } else if rng.chance(0.62) {
                        Education::Apprenticed
                    } else {
                        Education::None
                    };
                    citizens[i].education = edu;
                    if matches!(edu, Education::Scholar | Education::Scriptorium) {
                        citizens[i].lore_skill = (citizens[i].lore_skill + 25).min(95);
                    } else if matches!(edu, Education::Apprenticed) {
                        citizens[i].craft_skill = (citizens[i].craft_skill + 22).min(95);
                    }
                    citizens[i].biography.push(LifeEvent {
                        year,
                        text: match edu {
                            Education::Scholar => "Admitted to study chronicles at the Grand Archive.".into(),
                            Education::Scriptorium => "Learned letters and reckoning at the St. Alden Scriptorium.".into(),
                            Education::Apprenticed => "Taken on as a guild apprentice to learn a craft.".into(),
                            Education::None => "Grew up helping around the ward without formal schooling.".into(),
                        },
                    });
                } else if age == 17 && citizens[i].profession == Profession::Child {
                    // Inherit parent trade often, or pick based on education & personality
                    let parent_prof = citizens[i]
                        .parents
                        .map(|(p1, _)| citizens[p1].profession)
                        .filter(|p| !matches!(p, Profession::Child | Profession::Elder));
                    let prof = if matches!(citizens[i].education, Education::Scholar) && rng.chance(0.45) {
                        *rng.choose(&[Profession::Archivist, Profession::Scribe, Profession::Apothecary]).unwrap()
                    } else if matches!(citizens[i].education, Education::Scriptorium) && rng.chance(0.35) {
                        *rng.choose(&[Profession::Scribe, Profession::Merchant, Profession::Steward, Profession::Apothecary, Profession::Guildmaster]).unwrap()
                    } else if let Some(pp) = parent_prof {
                        if rng.chance(0.32) { pp } else { *rng.choose(&adult_profs).unwrap() }
                    } else {
                        *rng.choose(&adult_profs).unwrap()
                    };
                    citizens[i].profession = prof;
                    // Children following a parent's trade often apprentice right inside their family's workshop!
                    let family_shop = citizens[i]
                        .parents
                        .and_then(|(p1, p2)| citizens[p1].workplace_id.or(citizens[p2].workplace_id))
                        .filter(|&wid| city.buildings[wid].kind == prof.preferred_building());
                    citizens[i].workplace_id = if let Some(fw) = family_shop.filter(|_| rng.chance(0.58)) {
                        Some(fw)
                    } else {
                        pick_workplace(prof, &citizens, &mut rng)
                    };
                    citizens[i].cloak_color = cloak_color_for_prof(prof, &mut rng);
                    let wname = citizens[i]
                        .workplace_id
                        .map(|wid| city.buildings[wid].name.as_str())
                        .unwrap_or("the city wards");
                    citizens[i].biography.push(LifeEvent {
                        year,
                        text: format!("Took up work as {} {} at {wname}.", indef_article(prof.as_str()), prof.as_str()),
                    });
                } else if age == 64 && citizens[i].profession != Profession::Elder {
                    let old_prof = citizens[i].profession.as_str();
                    if let Some(wid) = citizens[i].workplace_id {
                        if current_owner.get(&wid) == Some(&i) {
                            succession_queue.push((wid, i));
                        }
                    }
                    citizens[i].profession = Profession::Elder;
                    citizens[i].workplace_id = None; // Retirees no longer crowd their former workplace!
                    citizens[i].biography.push(LifeEvent {
                        year,
                        text: format!("Retired after decades as {} {old_prof}.", indef_article(old_prof)),
                    });
                }
            }

            // B2) Resolve Business Successions (Weighted Kin vs. Trusted Apprentice override!)
            // Also fill any workplace whose owner seat is still vacant
            for &(wid, _, _) in &workplaces {
                if !current_owner.contains_key(&wid) {
                    if let Some(first_w) = citizens
                        .iter()
                        .filter(|c| c.is_alive() && c.workplace_id == Some(wid))
                        .max_by_key(|c| c.craft_skill as i32 + c.lore_skill as i32 / 2)
                        .map(|c| c.id)
                    {
                        current_owner.insert(wid, first_w);
                        building_history.entry(wid).or_default().push(OwnershipRecord {
                            owner_id: first_w,
                            owner_name: citizens[first_w].full_name(),
                            from_year: year,
                            to_year: None,
                            how_acquired: "Guild Charter".into(),
                        });
                    }
                }
            }
            for (wid, old_oid) in succession_queue {
                if let Some(hist) = building_history.get_mut(&wid) {
                    if let Some(last) = hist.last_mut() {
                        if last.to_year.is_none() {
                            last.to_year = Some(year);
                        }
                    }
                }
                current_owner.remove(&wid);
                let bkind = city.buildings[wid].kind;
                let bname = city.buildings[wid].name.clone();

                // Score adult kin (children / spouse) vs. trusted coworkers/apprentices!
                let mut best_kin: Option<(usize, f32)> = None;
                let mut kin_ids: Vec<usize> = citizens[old_oid].children.clone();
                if let Some(sp) = citizens[old_oid].spouse_id {
                    kin_ids.push(sp);
                }
                for kid in kin_ids {
                    let kc = &citizens[kid];
                    if !kc.is_alive() || matches!(kc.profession, Profession::Child | Profession::Elder) {
                        continue;
                    }
                    let same_trade = kc.profession.preferred_building() == bkind;
                    let works_here = kc.workplace_id == Some(wid);
                    let mut sc = 50.0
                        + if same_trade { 24.0 } else { 0.0 }
                        + if works_here { 18.0 } else { 0.0 }
                        + kc.craft_skill as f32 * 0.55
                        + kc.personality.honesty as f32 * 0.40;
                    if kc.craft_skill < 42 {
                        sc -= 22.0; // Unskilled heir penalty
                    }
                    if kc.personality.honesty < 36 {
                        sc -= 26.0; // Untrustworthy heir penalty
                    }
                    if citizens[old_oid].rivals.contains(&kid) {
                        sc -= 45.0;
                    }
                    if best_kin.map(|(_, bs)| sc > bs).unwrap_or(true) {
                        best_kin = Some((kid, sc));
                    }
                }

                let mut best_app: Option<(usize, f32)> = None;
                for c in &citizens {
                    if !c.is_alive() || c.id == old_oid || c.workplace_id != Some(wid) {
                        continue;
                    }
                    if best_kin.map(|(k, _)| k == c.id).unwrap_or(false) {
                        continue;
                    }
                    let mut sc = 34.0
                        + c.craft_skill as f32 * 0.85
                        + c.personality.honesty as f32 * 0.45
                        + c.personality.empathy as f32 * 0.25;
                    if citizens[old_oid].friends.contains(&c.id) {
                        sc += 14.0;
                    }
                    if citizens[old_oid].rivals.contains(&c.id) {
                        sc -= 28.0;
                    }
                    if best_app.map(|(_, bs)| sc > bs).unwrap_or(true) {
                        best_app = Some((c.id, sc));
                    }
                }

                let (winner_opt, how_str, passed_over_kin) = match (best_kin, best_app) {
                    (Some((kid, ks)), Some((aid, ascore))) => {
                        if ascore > ks {
                            (Some(aid), "Trusted Apprentice (Overrode Kin)", Some(kid))
                        } else {
                            (Some(kid), "Inherited (Kin)", None)
                        }
                    }
                    (Some((kid, _)), None) => (Some(kid), "Inherited (Kin)", None),
                    (None, Some((aid, _))) => (Some(aid), "Trusted Apprentice", None),
                    (None, None) => {
                        let guild_pick = citizens
                            .iter()
                            .filter(|c| {
                                c.is_alive()
                                    && c.id != old_oid
                                    && c.profession.preferred_building() == bkind
                                    && !current_owner.values().any(|&o| o == c.id)
                            })
                            .max_by_key(|c| c.craft_skill as i32 + c.personality.honesty as i32 / 2)
                            .map(|c| c.id);
                        (guild_pick, "Guild Charter", None)
                    }
                };

                if let Some(win_id) = winner_opt {
                    citizens[win_id].workplace_id = Some(wid);
                    current_owner.insert(wid, win_id);
                    let wname = citizens[win_id].full_name();
                    let old_name = citizens[old_oid].full_name();
                    building_history.entry(wid).or_default().push(OwnershipRecord {
                        owner_id: win_id,
                        owner_name: wname.clone(),
                        from_year: year,
                        to_year: None,
                        how_acquired: how_str.into(),
                    });
                    citizens[win_id].biography.push(LifeEvent {
                        year,
                        text: format!("Succeeded {old_name} as Master Proprietor of {bname} ({how_str})."),
                    });
                    if let Some(kid) = passed_over_kin {
                        citizens[kid].biography.push(LifeEvent {
                            year,
                            text: format!("Passed over for {bname} in favor of trusted apprentice {wname}."),
                        });
                        if !citizens[kid].rivals.contains(&win_id) && citizens[kid].rivals.len() < 4 {
                            citizens[kid].rivals.push(win_id);
                        }
                        if !citizens[win_id].rivals.contains(&kid) && citizens[win_id].rivals.len() < 4 {
                            citizens[win_id].rivals.push(kid);
                        }
                    }
                }
            }

            // C) Marriages among eligible unmarried adults (ages 19..36)
            let mut singles: Vec<usize> = citizens
                .iter()
                .filter(|c| {
                    c.is_alive()
                        && c.spouse_id.is_none()
                        && (19..=36).contains(&year.saturating_sub(c.birth_year))
                })
                .map(|c| c.id)
                .collect();
            rng.shuffle(&mut singles);
            let mut paired = vec![false; singles.len()];
            for idx_a in 0..singles.len() {
                if paired[idx_a] || !rng.chance(0.24) {
                    continue;
                }
                let a = singles[idx_a];
                for idx_b in (idx_a + 1)..singles.len() {
                    if paired[idx_b] {
                        continue;
                    }
                    let b = singles[idx_b];
                    // Avoid marrying sibling or same surname
                    if citizens[a].surname == citizens[b].surname {
                        continue;
                    }
                    let age_diff = (citizens[a].birth_year as i32 - citizens[b].birth_year as i32).abs();
                    if age_diff > 9 {
                        continue;
                    }
                    paired[idx_a] = true;
                    paired[idx_b] = true;
                    let shared_home = *rng.choose(&residences).unwrap();
                    let new_surname = citizens[a].surname.clone();
                    let name_a = citizens[a].full_name();
                    let name_b = citizens[b].full_name();
                    citizens[a].spouse_id = Some(b);
                    citizens[b].spouse_id = Some(a);
                    citizens[a].home_id = shared_home;
                    citizens[b].home_id = shared_home;
                    citizens[b].surname = new_surname;
                    let hname = city.buildings[shared_home].name.clone();
                    citizens[a].biography.push(LifeEvent {
                        year,
                        text: format!("Married {name_b} and moved to {hname}."),
                    });
                    citizens[b].biography.push(LifeEvent {
                        year,
                        text: format!("Married {name_a} and moved to {hname}."),
                    });
                    break;
                }
            }

            // D) Births (target balanced city of ~380-460 living citizens at end_year!)
            let birth_scale = if living_count < 320 {
                0.28
            } else if living_count < 430 {
                0.19
            } else if living_count < 520 {
                0.10
            } else {
                0.04
            };
            let current_len = citizens.len();
            for i in 0..current_len {
                if !citizens[i].is_alive() {
                    continue;
                }
                let Some(sp) = citizens[i].spouse_id else { continue };
                if i > sp || !citizens[sp].is_alive() {
                    continue; // process each couple once
                }
                let age_a = year.saturating_sub(citizens[i].birth_year);
                let age_b = year.saturating_sub(citizens[sp].birth_year);
                if !(20..=41).contains(&age_a) || !(20..=43).contains(&age_b) {
                    continue;
                }
                if citizens[i].children.len() >= 4 {
                    continue;
                }
                if rng.chance(birth_scale) {
                    let child_id = citizens.len();
                    let given = culture.gen_given_name(&mut rng);
                    let surname = citizens[i].surname.clone();
                    let home_id = citizens[i].home_id;
                    let gen_num = citizens[i].generation.max(citizens[sp].generation).saturating_add(1);
                    let pers = Personality::inherit(&citizens[i].personality, &citizens[sp].personality, &mut rng);
                    let p1_name = citizens[i].full_name();
                    let p2_name = citizens[sp].full_name();
                    let dist = city.buildings[home_id].district.clone();
                    citizens[i].children.push(child_id);
                    citizens[sp].children.push(child_id);
                    citizens.push(Citizen {
                        id: child_id,
                        given_name: given.clone(),
                        surname: surname.clone(),
                        generation: gen_num,
                        birth_year: year,
                        death_year: None,
                        cause_of_death: None,
                        education: Education::None,
                        profession: Profession::Child,
                        home_id,
                        workplace_id: None,
                        parents: Some((i, sp)),
                        spouse_id: None,
                        children: Vec::new(),
                        friends: Vec::new(),
                        rivals: Vec::new(),
                        personality: pers,
                        craft_skill: rng.range_i32(10, 40) as u8,
                        lore_skill: rng.range_i32(10, 40) as u8,
                        coin: rng.range_i32(5, 25),
                        cloak_color: [164, 152, 134],
                        biography: vec![LifeEvent {
                            year,
                            text: format!("Born to {p1_name} and {p2_name} in the {dist}."),
                        }],
                        facts: Vec::new(),
                    });
                }
            }

            // E) Occasional Migrants from neighboring regional cities (keeps genetic & surname diversity rich!)
            if living_count < 420 && year % 4 == 0 {
                let other_cities: Vec<&str> = region
                    .settlements
                    .iter()
                    .filter(|s| s.id != city.settlement_id && s.ruined_year.is_none())
                    .map(|s| s.name.as_str())
                    .collect();
                let origin = rng.choose(&other_cities).copied().unwrap_or("the outlying valleys");
                let mid = citizens.len();
                let prof = *rng.choose(&adult_profs).unwrap();
                let home_id = *rng.choose(&residences).unwrap();
                let age = rng.range_i32(19, 28) as u32;
                citizens.push(Citizen {
                    id: mid,
                    given_name: culture.gen_given_name(&mut rng),
                    surname: culture.gen_surname(&mut rng),
                    generation: 2,
                    birth_year: year.saturating_sub(age),
                    death_year: None,
                    cause_of_death: None,
                    education: if rng.chance(0.5) { Education::Apprenticed } else { Education::None },
                    profession: prof,
                    home_id,
                    workplace_id: pick_workplace(prof, &citizens, &mut rng),
                    parents: None,
                    spouse_id: None,
                    children: Vec::new(),
                    friends: Vec::new(),
                    rivals: Vec::new(),
                    personality: Personality::random(&mut rng),
                    craft_skill: rng.range_i32(25, 72) as u8,
                    lore_skill: rng.range_i32(20, 68) as u8,
                    coin: rng.range_i32(20, 95),
                    cloak_color: cloak_color_for_prof(prof, &mut rng),
                    biography: vec![LifeEvent {
                        year,
                        text: format!("Migrated from {origin} seeking work as {} {}.", indef_article(prof.as_str()), prof.as_str()),
                    }],
                    facts: Vec::new(),
                });
            }
        }

        // 3. Collect living citizens & wire up social bonds (friends, rivals, workplace peers)
        let living_ids: Vec<usize> = citizens
            .iter()
            .filter(|c| c.is_alive())
            .map(|c| c.id)
            .collect();

        // Build friendships & rivalries among living citizens
        for &cid in &living_ids {
            // Friends (2-3 coworkers or neighbors)
            for _ in 0..3 {
                let Some(&other) = rng.choose(&living_ids) else { break };
                if other == cid || citizens[cid].friends.contains(&other) || citizens[cid].spouse_id == Some(other) {
                    continue;
                }
                let same_work = citizens[cid].workplace_id.is_some()
                    && citizens[cid].workplace_id == citizens[other].workplace_id;
                if same_work || rng.chance(0.45) {
                    citizens[cid].friends.push(other);
                    if !citizens[other].friends.contains(&cid) {
                        citizens[other].friends.push(cid);
                    }
                }
            }
            // Occasional rival (adults 18+ only: guild dispute, debt, or old family feud)
            if citizens[cid].age(end_year) >= 18 && rng.chance(0.28) {
                if let Some(&other) = rng.choose(&living_ids) {
                    if other != cid
                        && citizens[other].age(end_year) >= 18
                        && citizens[cid].surname != citizens[other].surname
                        && !citizens[cid].friends.contains(&other)
                        && !citizens[cid].rivals.contains(&other)
                    {
                        citizens[cid].rivals.push(other);
                        citizens[other].rivals.push(cid);
                        let other_name = citizens[other].full_name();
                        let self_name = citizens[cid].full_name();
                        let min_feud_yr = citizens[cid].birth_year.max(citizens[other].birth_year) + 16;
                        let max_ago = end_year.saturating_sub(min_feud_yr).min(12).max(1) as i32;
                        let feud_yr = end_year.saturating_sub(rng.range_i32(1, max_ago) as u32).max(min_feud_yr).min(end_year);
                        let reason = *rng.choose(&[
                            "a bitter guild toll dispute",
                            "an unpaid silver debt",
                            "a quarrel over market stall frontage",
                            "a contested inheritance boundary",
                        ]).unwrap();
                        citizens[cid].biography.push(LifeEvent {
                            year: feud_yr,
                            text: format!("Fell out with {other_name} over {reason}."),
                        });
                        citizens[other].biography.push(LifeEvent {
                            year: feud_yr,
                            text: format!("Fell out with {self_name} over {reason}."),
                        });
                    }
                }
            }
        }
        // Keep all citizen biographies strictly chronological
        for c in &mut citizens {
            c.biography.sort_by_key(|e| e.year);
        }

        // 4. Generate Civic Archive Books from Stages 1–4
        let books = generate_archive_books(planet, region, city, &citizens, &living_ids, &mut rng);

        // 5. Seed each living citizen's Knowledge Graph (KnownFacts) from family, work, history, rumors & distant lands!
        let city_events: Vec<&crate::sim::stage2_region::HistoricalEvent> = region
            .events
            .iter()
            .filter(|e| e.settlement_id == Some(city.settlement_id))
            .collect();
        let regional_events: Vec<&crate::sim::stage2_region::HistoricalEvent> = region.events.iter().collect();

        for &cid in &living_ids {
            let mut my_facts = Vec::new();
            let mut add_fact = |cat: &str, subj: String, text: String, src: &str, conf: u8| {
                let fid = next_fact_id;
                next_fact_id += 1;
                my_facts.push(KnownFact {
                    id: fid,
                    category: cat.to_string(),
                    subject: subj,
                    text,
                    source: src.to_string(),
                    confidence: conf,
                });
            };

            let c = &citizens[cid];
            let home = &city.buildings[c.home_id];
            add_fact(
                "self",
                c.full_name(),
                format!(
                    "I am {}, age {}, {} {} living at {} in the {}. I am {}.",
                    c.full_name(),
                    c.age(end_year),
                    indef_article(c.profession.as_str()),
                    c.profession.as_str(),
                    home.name,
                    home.district,
                    c.education.as_str().to_lowercase()
                ),
                "memory",
                100,
            );

            // Family memory (parents, grandparents, spouse, children)
            if let Some((p1, p2)) = c.parents {
                let mut fam_txt = format!(
                    "My parents were {} ({}) and {} ({}).",
                    citizens[p1].full_name(),
                    citizens[p1].profession.as_str(),
                    citizens[p2].full_name(),
                    citizens[p2].profession.as_str()
                );
                if let Some((gp1, gp2)) = citizens[p1].parents {
                    fam_txt.push_str(&format!(
                        " My grandparents {} and {} lived through the earlier years of {}.",
                        citizens[gp1].full_name(),
                        citizens[gp2].full_name(),
                        city.name
                    ));
                }
                add_fact("family", c.surname.clone(), fam_txt, "family_lore", 95);
            }
            if let Some(sp) = c.spouse_id {
                let kids = c.children.len();
                let sp_txt = if kids > 0 {
                    format!(
                        "I am married to {}, a {}, and we have {} {}.",
                        citizens[sp].full_name(),
                        citizens[sp].profession.as_str(),
                        kids,
                        if kids == 1 { "child" } else { "children" }
                    )
                } else {
                    format!("I am married to {}, who works as a {}.", citizens[sp].full_name(), citizens[sp].profession.as_str())
                };
                add_fact("family", citizens[sp].full_name(), sp_txt, "memory", 100);
            }

            // Work & local trade fact
            if let Some(wid) = c.workplace_id {
                let wb = &city.buildings[wid];
                add_fact(
                    "work",
                    wb.name.clone(),
                    format!(
                        "I work as {} {} at {} ({}). {}",
                        indef_article(c.profession.as_str()),
                        c.profession.as_str(),
                        wb.name,
                        wb.district,
                        wb.history_note
                    ),
                    "memory",
                    98,
                );
            }

            // Local city history (1-2 facts; more if educated/elder)
            let hist_count = if matches!(c.education, Education::Scholar | Education::Scriptorium) || c.age(end_year) > 52 {
                3
            } else {
                1
            };
            for _ in 0..hist_count {
                if let Some(ev) = rng.choose(&city_events).or_else(|| rng.choose(&regional_events)) {
                    add_fact(
                        "history",
                        ev.title.clone(),
                        format!("In Year {} ({}): {}", ev.year, ev.era, ev.description),
                        if matches!(c.education, Education::Scholar) { "archive" } else { "family_lore" },
                        if matches!(c.education, Education::Scholar) { 95 } else { 78 },
                    );
                }
            }

            // Distant unvisited lands lore (merchants, tavernkeepers, archivists, and curious citizens know more!)
            if !region.distant_polities.is_empty()
                && (matches!(c.profession, Profession::Merchant | Profession::Tavernkeeper | Profession::Archivist | Profession::Scribe)
                    || c.personality.curiosity > 55)
            {
                let dp = rng.choose(&region.distant_polities).unwrap();
                add_fact(
                    "distant",
                    dp.name.clone(),
                    format!(
                        "Beyond our region lies {} in {}: {} Latest caravan word: {}",
                        dp.name, dp.region_name, dp.legend, dp.recent_news
                    ),
                    "rumor",
                    72,
                );
            }

            // Personal rumor about a rival or friend
            if let Some(&riv) = c.rivals.first() {
                add_fact(
                    "rumor",
                    citizens[riv].full_name(),
                    format!(
                        "Don't trust {} ({}) — they've been bitter since our quarrel and still owe amends.",
                        citizens[riv].full_name(),
                        citizens[riv].profession.as_str()
                    ),
                    "memory",
                    65,
                );
            } else if let Some(&fr) = c.friends.first() {
                let fhome = &city.buildings[citizens[fr].home_id];
                add_fact(
                    "rumor",
                    citizens[fr].full_name(),
                    format!(
                        "If you want honest word in the {}, speak with my friend {}, a {} living at {}.",
                        fhome.district,
                        citizens[fr].full_name(),
                        citizens[fr].profession.as_str(),
                        fhome.name
                    ),
                    "memory",
                    88,
                );
            }

            citizens[cid].facts = my_facts;
        }

        let max_gen = citizens.iter().map(|c| c.generation).max().unwrap_or(1);

        Society {
            current_year: end_year,
            generations_simulated: max_gen,
            citizens,
            living_ids,
            books,
            next_fact_id,
            building_history,
        }
    }

    pub fn summary_json(&self) -> Json {
        let mut o = Json::obj();
        o.push_kv("current_year", Json::Int(self.current_year as i64));
        o.push_kv("living_count", Json::Int(self.living_ids.len() as i64));
        o.push_kv("total_recorded", Json::Int(self.citizens.len() as i64));
        o.push_kv("ancestors_count", Json::Int((self.citizens.len() - self.living_ids.len()) as i64));
        o.push_kv("generations", Json::Int(self.generations_simulated as i64));
        o.push_kv("books_count", Json::Int(self.books.len() as i64));

        // Profession breakdown
        let mut prof_counts: Vec<(&str, usize)> = Vec::new();
        for &cid in &self.living_ids {
            let p = self.citizens[cid].profession.as_str();
            if let Some(entry) = prof_counts.iter_mut().find(|(k, _)| *k == p) {
                entry.1 += 1;
            } else {
                prof_counts.push((p, 1));
            }
        }
        prof_counts.sort_by(|a, b| b.1.cmp(&a.1));
        o.push_kv(
            "professions",
            Json::arr(
                prof_counts
                    .into_iter()
                    .map(|(p, n)| {
                        let mut po = Json::obj();
                        po.push_kv("name", Json::str(p));
                        po.push_kv("count", Json::Int(n as i64));
                        po
                    })
                    .collect(),
            ),
        );
        o
    }

    pub fn citizen_detail_json(&self, cid: usize, city: &City) -> Option<Json> {
        let c = self.citizens.get(cid)?;
        let mut o = Json::obj();
        o.push_kv("id", Json::Int(c.id as i64));
        o.push_kv("name", Json::str(c.full_name()));
        o.push_kv("surname", Json::str(&c.surname));
        o.push_kv("generation", Json::Int(c.generation as i64));
        o.push_kv("birth_year", Json::Int(c.birth_year as i64));
        o.push_kv("death_year", match c.death_year {
            Some(y) => Json::Int(y as i64),
            None => Json::Null,
        });
        o.push_kv("age", Json::Int(c.age(self.current_year) as i64));
        o.push_kv("alive", Json::Bool(c.is_alive()));
        o.push_kv("education", Json::str(c.education.as_str()));
        o.push_kv("profession", Json::str(c.profession.as_str()));
        o.push_kv("home_id", Json::Int(c.home_id as i64));
        o.push_kv("home_name", Json::str(&city.buildings[c.home_id].name));
        o.push_kv("workplace_name", match c.workplace_id {
            Some(w) => Json::str(&city.buildings[w].name),
            None => Json::str("None"),
        });
        o.push_kv("coin", Json::Int(c.coin as i64));
        o.push_kv("traits", Json::arr(c.personality.trait_tags().into_iter().map(Json::str).collect()));

        let person_ref = |id: usize| {
            let p = &self.citizens[id];
            let mut r = Json::obj();
            r.push_kv("id", Json::Int(p.id as i64));
            r.push_kv("name", Json::str(p.full_name()));
            r.push_kv("profession", Json::str(p.profession.as_str()));
            r.push_kv("alive", Json::Bool(p.is_alive()));
            r.push_kv("birth_year", Json::Int(p.birth_year as i64));
            r.push_kv("death_year", match p.death_year {
                Some(y) => Json::Int(y as i64),
                None => Json::Null,
            });
            r
        };

        o.push_kv("parents", match c.parents {
            Some((a, b)) => Json::arr(vec![person_ref(a), person_ref(b)]),
            None => Json::arr(vec![]),
        });
        o.push_kv("spouse", match c.spouse_id {
            Some(s) => person_ref(s),
            None => Json::Null,
        });
        o.push_kv("children", Json::arr(c.children.iter().map(|&id| person_ref(id)).collect()));
        o.push_kv("friends", Json::arr(c.friends.iter().map(|&id| person_ref(id)).collect()));
        o.push_kv("rivals", Json::arr(c.rivals.iter().map(|&id| person_ref(id)).collect()));
        o.push_kv(
            "biography",
            Json::arr(
                c.biography
                    .iter()
                    .map(|e| {
                        let mut eo = Json::obj();
                        eo.push_kv("year", Json::Int(e.year as i64));
                        eo.push_kv("text", Json::str(&e.text));
                        eo
                    })
                    .collect(),
            ),
        );
        Some(o)
    }

    pub fn books_json(&self) -> Json {
        Json::arr(
            self.books
                .iter()
                .map(|b| {
                    let mut o = Json::obj();
                    o.push_kv("id", Json::Int(b.id as i64));
                    o.push_kv("title", Json::str(&b.title));
                    o.push_kv("author", Json::str(&b.author));
                    o.push_kv("year_written", Json::Int(b.year_written as i64));
                    o.push_kv("category", Json::str(&b.category));
                    o.push_kv("chapters", Json::arr(b.chapters.iter().map(|c| Json::str(c)).collect()));
                    o
                })
                .collect(),
        )
    }
}

fn indef_article(word: &str) -> &'static str {
    match word.chars().next().map(|c| c.to_ascii_lowercase()) {
        Some('a' | 'e' | 'i' | 'o' | 'u') => "an",
        _ => "a",
    }
}

fn cloak_color_for_prof(prof: Profession, rng: &mut Rng) -> [u8; 3] {
    let base = match prof {
        Profession::Guard => [58, 86, 138],
        Profession::Blacksmith => [82, 62, 56],
        Profession::Baker => [216, 198, 166],
        Profession::Merchant | Profession::Guildmaster => [156, 54, 62],
        Profession::Archivist | Profession::Scribe => [76, 66, 118],
        Profession::Apothecary => [62, 114, 86],
        Profession::Tavernkeeper => [164, 102, 52],
        Profession::Farmer => [118, 128, 72],
        Profession::Steward => [174, 136, 56],
        _ => [112, 104, 96],
    };
    let j = rng.range_i32(-18, 18);
    [
        (base[0] as i32 + j).clamp(24, 240) as u8,
        (base[1] as i32 + j).clamp(24, 240) as u8,
        (base[2] as i32 + j).clamp(24, 240) as u8,
    ]
}

fn generate_archive_books(
    planet: &Planet,
    region: &RegionHistory,
    city: &City,
    citizens: &[Citizen],
    living_ids: &[usize],
    rng: &mut Rng,
) -> Vec<ArchiveBook> {
    let mut books = Vec::new();

    // 1. Cosmography & Distant Lands Atlas (connects Stage 1 & Stage 2!)
    let mut atlas_chapters = vec![format!(
        "The world of {} spans {} charted tectonic realms shaped by warm and cold sea currents. Our own region of {} sits within a temperate basin prized for centuries.",
        planet.name, planet.plates.len(), region.name
    )];
    for dp in &region.distant_polities {
        atlas_chapters.push(format!(
            "{} ({}): Known as {} trading in {}. {} Recent report: {}",
            dp.name, dp.region_name, dp.ethos, dp.export_good, dp.legend, dp.recent_news
        ));
    }
    books.push(ArchiveBook {
        id: 0,
        title: format!("Cosmography of {} & Distant Realms", planet.name),
        author: "Senior Archivist Council".into(),
        year_written: region.current_year - 4,
        category: "World Atlas".into(),
        chapters: atlas_chapters,
    });

    // 2. Regional Chronicle of Wars, Trade & Ruins
    let reg_chapters: Vec<String> = region
        .events
        .iter()
        .take(18)
        .map(|e| format!("Year {} [{}] — {}: {}", e.year, e.era, e.title, e.description))
        .collect();
    books.push(ArchiveBook {
        id: 1,
        title: format!("Annals of {} (Years 1–{})", region.name, region.current_year),
        author: format!("Chroniclers of {}", city.culture_name),
        year_written: region.current_year - 1,
        category: "Regional Chronicle".into(),
        chapters: reg_chapters,
    });

    // 3. Architectural Eras of the City
    let mut era_chapters = city.era_summary.clone();
    for m in &city.monuments {
        era_chapters.push(format!("Monument — {}: {}", m.name, m.inscription));
    }
    books.push(ArchiveBook {
        id: 2,
        title: format!("Stones & Wards of {}", city.name),
        author: "Guild of Masons".into(),
        year_written: region.current_year - 2,
        category: "City Eras".into(),
        chapters: era_chapters,
    });

    // 4. Great Family Lineages Roll (top 6 living lineages with multi-generation ancestors!)
    let mut lineage_chapters = Vec::new();
    let mut fam_counts: Vec<(String, usize, Vec<usize>)> = Vec::new();
    for &cid in living_ids {
        let sn = &citizens[cid].surname;
        if let Some(entry) = fam_counts.iter_mut().find(|(k, _, _)| k == sn) {
            entry.1 += 1;
            entry.2.push(cid);
        } else {
            fam_counts.push((sn.clone(), 1, vec![cid]));
        }
    }
    fam_counts.sort_by(|a, b| b.1.cmp(&a.1));
    for (sn, count, members) in fam_counts.into_iter().take(6) {
        let elders: Vec<String> = citizens
            .iter()
            .filter(|c| c.surname == sn && c.generation == 1)
            .take(2)
            .map(|c| format!("{} (Y{}–{})", c.full_name(), c.birth_year, c.death_year.map(|d| d.to_string()).unwrap_or_else(|| "living".into())))
            .collect();
        let notables: Vec<String> = members
            .iter()
            .take(3)
            .map(|&id| format!("{} ({})", citizens[id].full_name(), citizens[id].profession.as_str()))
            .collect();
        lineage_chapters.push(format!(
            "House {sn}: {count} living citizens in {}. Founding ancestors: {}. Present figures: {}.",
            city.name,
            if elders.is_empty() { "migrant lineage".into() } else { elders.join(", ") },
            notables.join(", ")
        ));
    }
    let scribe = living_ids
        .iter()
        .find(|&&id| matches!(citizens[id].profession, Profession::Archivist | Profession::Scribe))
        .map(|&id| citizens[id].full_name())
        .unwrap_or_else(|| "Master Scribe".into());
    books.push(ArchiveBook {
        id: 3,
        title: format!("Census & Great Lineages of {}", city.name),
        author: scribe,
        year_written: region.current_year,
        category: "Lineage Roll".into(),
        chapters: lineage_chapters,
    });

    let _ = rng;
    books
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn society_simulates_three_plus_generations_with_full_population() {
        let planet = Planet::generate(909, 4);
        let region = RegionHistory::generate(&planet, 0);
        let city = City::generate(&region, region.flagship_settlement_id);
        let soc = Society::generate(&planet, &region, &city);

        assert!(soc.generations_simulated >= 3, "generations={}", soc.generations_simulated);
        assert!(soc.living_ids.len() >= 180, "living={}", soc.living_ids.len());
        assert!(soc.citizens.len() > soc.living_ids.len() + 100, "ancestors too few");
        assert!(soc.books.len() >= 4);
        // Every living citizen has personal facts and strictly chronological post-birth biographies
        assert!(soc.living_ids.iter().all(|&id| !soc.citizens[id].facts.is_empty()));
        for c in &soc.citizens {
            for ev in &c.biography {
                assert!(
                    ev.year >= c.birth_year,
                    "citizen {} born Y{} had event in Y{}: {}",
                    c.full_name(),
                    c.birth_year,
                    ev.year,
                    ev.text
                );
            }
        }
    }
}
