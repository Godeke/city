use crate::sim::mysteries::{MysteryEngine, cloak_color_word};
use crate::sim::politics::{CityPolitics, GuildRank};
use crate::sim::stage2_region::RegionHistory;
use crate::sim::stage3_city::{BuildingKind, City};
use crate::sim::stage4_society::{LifeEvent, Profession, Society};
use crate::util::binary::{BinReader, BinWriter};
use crate::util::json::{Json, f32_round};
use crate::util::rng::Rng;

// ============================================================================
// Stage 8: The Vanished Patron & The Grand Conspiracy (Overarching Narrative)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConspiracyArchetype {
    ShadowCabal = 0,
    UsurpedCharter = 1,
    ForeignEnvoyPlot = 2,
    SuppressedRuinSecret = 3,
}

impl ConspiracyArchetype {
    pub fn key(self) -> &'static str {
        match self {
            ConspiracyArchetype::ShadowCabal => "shadow_cabal",
            ConspiracyArchetype::UsurpedCharter => "usurped_charter",
            ConspiracyArchetype::ForeignEnvoyPlot => "foreign_envoy",
            ConspiracyArchetype::SuppressedRuinSecret => "suppressed_ruin",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s {
            "shadow_cabal" => Some(ConspiracyArchetype::ShadowCabal),
            "usurped_charter" => Some(ConspiracyArchetype::UsurpedCharter),
            "foreign_envoy" => Some(ConspiracyArchetype::ForeignEnvoyPlot),
            "suppressed_ruin" => Some(ConspiracyArchetype::SuppressedRuinSecret),
            _ => None,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => ConspiracyArchetype::ShadowCabal,
            1 => ConspiracyArchetype::UsurpedCharter,
            2 => ConspiracyArchetype::ForeignEnvoyPlot,
            _ => ConspiracyArchetype::SuppressedRuinSecret,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            ConspiracyArchetype::ShadowCabal => "The Shadow Charter Cabal",
            ConspiracyArchetype::UsurpedCharter => "The Forged Founding Charter",
            ConspiracyArchetype::ForeignEnvoyPlot => "The Distant Envoy's Pact",
            ConspiracyArchetype::SuppressedRuinSecret => "The Sunken Era 1 Secret",
        }
    }

    pub fn sigil_name(self) -> &'static str {
        match self {
            ConspiracyArchetype::ShadowCabal => "The Hollow Scale Cipher",
            ConspiracyArchetype::UsurpedCharter => "The Cloven Crown Stamp",
            ConspiracyArchetype::ForeignEnvoyPlot => "The Twin-Compass Wax Seal",
            ConspiracyArchetype::SuppressedRuinSecret => "The Sunken Pillar Glyph",
        }
    }

    pub fn short_desc(self) -> &'static str {
        match self {
            ConspiracyArchetype::ShadowCabal => "A civic cabal manufacturing local crises and guild sabotages to force emergency Council powers.",
            ConspiracyArchetype::UsurpedCharter => "A Great House scheme forging Era 1 archive charters to erase a rival bloodline and claim hereditary tribute.",
            ConspiracyArchetype::ForeignEnvoyPlot => "A treacherous pact siphoning city treasury silver and craft secrets to a rival distant polity.",
            ConspiracyArchetype::SuppressedRuinSecret => "A ruthless cover-up silencing anyone who investigates a perilous founding pact buried in the Era 1 ruins.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NarrativeEnding {
    ExposeCouncil = 0,
    ShadowBargain = 1,
    QuietExile = 2,
}

impl NarrativeEnding {
    pub fn key(self) -> &'static str {
        match self {
            NarrativeEnding::ExposeCouncil => "expose",
            NarrativeEnding::ShadowBargain => "bargain",
            NarrativeEnding::QuietExile => "exile",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s {
            "expose" => Some(NarrativeEnding::ExposeCouncil),
            "bargain" => Some(NarrativeEnding::ShadowBargain),
            "exile" => Some(NarrativeEnding::QuietExile),
            _ => None,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => NarrativeEnding::ExposeCouncil,
            1 => NarrativeEnding::ShadowBargain,
            _ => NarrativeEnding::QuietExile,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            NarrativeEnding::ExposeCouncil => "Justice Before the City Council",
            NarrativeEnding::ShadowBargain => "The Shadow Bargain",
            NarrativeEnding::QuietExile => "The Quiet Exile",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ConspiracyClue {
    pub id: u32, // 9001..=9004 (distinct from routine MysteryEngine clue IDs)
    pub act_required: u8,
    pub min_cases_or_writ: (u32, i32), // (cases_solved, writ_standing) threshold; (0,0) = always accessible
    pub building_id: usize,
    pub floor: u8,
    pub world_x: f32,
    pub world_y: f32,
    pub world_z: f32,
    pub kind: String, // "patron_letter" | "grand_ledger" | "vault_cipher" | "signet_cache"
    pub title: String,
    pub body_text: String,
    pub deduction_summary: String,
    pub reveals_names: bool,
    pub discovered_by: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct ConspiracyThread {
    pub index: u8, // 1..=3
    pub title: String,
    pub text: String,
    pub unlocked: bool,
    pub source_case_title: String,
}

#[derive(Clone, Debug)]
pub struct GrandResolution {
    pub ending: NarrativeEnding,
    pub flawless_deduction: bool,
    pub resolved_by: String,
    pub contributors: Vec<String>,
    pub resolved_year: u32,
    pub resolved_day: u32,
    pub headline: String,
    pub epilogue_paragraphs: Vec<String>,
    pub aftermath_note: String,
}

#[derive(Clone, Debug)]
pub struct GrandNarrative {
    pub archetype: ConspiracyArchetype,
    pub conspiracy_title: String,
    pub sigil_name: String,
    pub patron_name: String,
    pub patron_title: String,
    pub patron_disappearance_note: String,
    pub mastermind_id: usize,
    pub accomplice_id: usize,
    pub mastermind_faction_id: Option<usize>,
    pub foreign_polity_name: String,
    pub historic_crisis_ref: String,
    pub home_inn_id: usize,
    pub home_inn_name: String,
    pub act2_building_id: usize,
    pub act2_building_name: String,
    pub act3_building_id: usize,
    pub act3_building_name: String,
    pub clues: Vec<ConspiracyClue>,
    pub threads: Vec<ConspiracyThread>,
    pub suspect_notes: Vec<String>,
    pub contributors: Vec<String>,
    pub resolution: Option<GrandResolution>,
}

impl GrandNarrative {
    pub fn init(
        city: &City,
        region: Option<&RegionHistory>,
        society: &Society,
        politics: &CityPolitics,
        year: u32,
        rng: &mut Rng,
    ) -> Self {
        let arch = ConspiracyArchetype::from_u8((rng.next_u64() % 4) as u8);
        let sigil = arch.sigil_name().to_string();

        // Real Stage 2 external context (distant polity + historic crisis event)
        let foreign_polity_name = region
            .and_then(|r| {
                r.distant_polities
                    .first()
                    .map(|dp| format!("{} of {}", dp.name, dp.region_name))
                    .or_else(|| {
                        r.settlements
                            .iter()
                            .find(|s| s.id != r.flagship_settlement_id && s.ruined_year.is_none())
                            .map(|s| s.name.clone())
                    })
            })
            .unwrap_or_else(|| "the Iron Coast League".to_string());

        let historic_crisis_ref = region
            .and_then(|r| {
                r.events
                    .iter()
                    .find(|e| e.kind == "war" || e.kind == "crisis" || e.kind == "schism")
                    .or_else(|| r.events.first())
                    .map(|e| format!("{} (Year {})", e.title, e.year))
            })
            .unwrap_or_else(|| format!("the Founding Compact of {}", city.name));

        // Pick a real, memorable Vanished Patron from a deceased elder/archivist/scholar in Stage 4 society (or generate one tied to an old surname)
        let (patron_name, patron_title) = society
            .citizens
            .iter()
            .filter(|c| {
                !c.is_alive()
                    && c.death_year.map(|dy| year.saturating_sub(dy) <= 18).unwrap_or(false)
                    && matches!(
                        c.profession,
                        Profession::Archivist | Profession::Steward | Profession::Guildmaster | Profession::Elder
                    )
            })
            .max_by_key(|c| c.death_year.unwrap_or(0))
            .map(|c| (c.full_name(), format!("Former {}", c.profession.as_str())))
            .unwrap_or_else(|| {
                let surname = society
                    .citizens
                    .first()
                    .map(|c| c.surname.clone())
                    .unwrap_or_else(|| "Aldward".into());
                (format!("Alden {surname}"), "Senior Archivist".to_string())
            });

        // Pick a real high-ranking living Mastermind (City Councilor, Great House Head, or Guildmaster)
        let mut mastermind_pool: Vec<usize> = politics
            .council
            .iter()
            .map(|s| s.holder_id)
            .filter(|&cid| society.citizens.get(cid).map(|c| c.is_alive()).unwrap_or(false))
            .collect();
        for fac in &politics.factions {
            if let Some(lid) = fac.leader_id {
                if society.citizens.get(lid).map(|c| c.is_alive()).unwrap_or(false) && !mastermind_pool.contains(&lid) {
                    mastermind_pool.push(lid);
                }
            }
        }
        if mastermind_pool.is_empty() {
            mastermind_pool = society
                .living_ids
                .iter()
                .copied()
                .filter(|&cid| society.citizens[cid].age(year) >= 32)
                .take(12)
                .collect();
        }
        // Prefer ambitious / greedy / low-honesty leaders deterministically
        mastermind_pool.sort_by_key(|&cid| {
            let p = &society.citizens[cid].personality;
            let score = (p.ambition as i32) * 2 + (p.greed as i32) - (p.honesty as i32);
            -(score + ((cid * 31) as i32 % 17))
        });
        let mastermind_id = mastermind_pool
            .get((rng.next_u64() as usize) % mastermind_pool.len().min(4).max(1))
            .copied()
            .unwrap_or_else(|| society.living_ids[0]);

        let mastermind_faction_id = politics
            .citizen_house
            .get(&mastermind_id)
            .copied()
            .or_else(|| politics.citizen_guild.get(&mastermind_id).copied());

        // Pick a distinct living Accomplice (working adult in a different building, ideally Guard/Archivist/Merchant/Steward/Journeyman)
        let mm_home = society.citizens[mastermind_id].home_id;
        let mut acc_pool: Vec<usize> = society
            .living_ids
            .iter()
            .copied()
            .filter(|&cid| {
                if cid == mastermind_id {
                    return false;
                }
                let c = &society.citizens[cid];
                c.age(year) >= 20
                    && c.home_id != mm_home
                    && c.profession != Profession::Child
                    && c.profession != Profession::Tavernkeeper
            })
            .collect();
        acc_pool.sort_by_key(|&cid| {
            let c = &society.citizens[cid];
            let role_bonus = match c.profession {
                Profession::Archivist | Profession::Steward | Profession::Merchant | Profession::Guard => 30,
                _ => 0,
            };
            let score = role_bonus + (c.personality.greed as i32) + (c.personality.ambition as i32) - (c.personality.honesty as i32);
            -(score + ((cid * 19) as i32 % 13))
        });
        let accomplice_id = acc_pool
            .get((rng.next_u64() as usize) % acc_pool.len().min(8).max(1))
            .copied()
            .unwrap_or_else(|| {
                society
                    .living_ids
                    .iter()
                    .copied()
                    .find(|&id| id != mastermind_id)
                    .unwrap_or(mastermind_id)
            });

        // Locate key story landmarks in the 3D city
        let home_inn_id = city
            .buildings
            .iter()
            .find(|b| b.kind == BuildingKind::Tavern && b.name.contains("Wayfarer"))
            .or_else(|| city.buildings.iter().find(|b| b.kind == BuildingKind::Tavern))
            .map(|b| b.id)
            .unwrap_or(0);

        let archive_id = city
            .buildings
            .iter()
            .find(|b| b.kind == BuildingKind::Archive)
            .map(|b| b.id);
        let guild_hall_id = city
            .buildings
            .iter()
            .find(|b| b.kind == BuildingKind::GuildHall)
            .map(|b| b.id);
        let keep_id = city
            .buildings
            .iter()
            .find(|b| b.kind == BuildingKind::Keep)
            .map(|b| b.id);
        let ruin_id = city
            .buildings
            .iter()
            .find(|b| b.kind == BuildingKind::Ruin)
            .map(|b| b.id);

        let act2_building_id = match arch {
            ConspiracyArchetype::UsurpedCharter | ConspiracyArchetype::SuppressedRuinSecret => {
                archive_id.or(guild_hall_id).unwrap_or(home_inn_id)
            }
            ConspiracyArchetype::ShadowCabal | ConspiracyArchetype::ForeignEnvoyPlot => {
                guild_hall_id.or(archive_id).unwrap_or(home_inn_id)
            }
        };

        let act3_building_id = match arch {
            ConspiracyArchetype::SuppressedRuinSecret | ConspiracyArchetype::UsurpedCharter => {
                ruin_id.or(keep_id).unwrap_or(act2_building_id)
            }
            ConspiracyArchetype::ShadowCabal | ConspiracyArchetype::ForeignEnvoyPlot => {
                keep_id.or(ruin_id).unwrap_or(act2_building_id)
            }
        };

        // Gather rich deductive traits for Mastermind & Accomplice (without giving away their names in early clues!)
        let mm = &society.citizens[mastermind_id];
        let ac = &society.citizens[accomplice_id];
        let mm_cloak = cloak_color_word(mm.cloak_color);
        let ac_cloak = cloak_color_word(ac.cloak_color);
        let mm_prof = mm.profession.as_str();
        let ac_prof = ac.profession.as_str();
        let mm_district = city.buildings[mm.home_id].district.clone();
        let ac_district = city.buildings[ac.home_id].district.clone();
        let mm_initial = mm.surname.chars().next().unwrap_or('?');
        let ac_initial = ac.surname.chars().next().unwrap_or('?');
        let mm_council = politics
            .is_councilor(mastermind_id)
            .map(|s| s.title.clone())
            .unwrap_or_else(|| "a senior civic voice".into());
        let mm_faction = politics
            .citizen_house_name(mastermind_id)
            .or_else(|| politics.citizen_guild_name(mastermind_id))
            .unwrap_or_else(|| "the Old Core elite".into());
        let ac_faction = politics
            .citizen_guild_name(accomplice_id)
            .or_else(|| politics.citizen_house_name(accomplice_id))
            .unwrap_or_else(|| "the ward commons".into());
        let ac_rank = politics.citizen_rank(accomplice_id).as_str();
        let ac_work = ac
            .workplace_id
            .map(|w| city.buildings[w].name.clone())
            .unwrap_or_else(|| city.buildings[ac.home_id].name.clone());
        let mm_home_name = city.buildings[mm.home_id].name.clone();

        let inn_b = &city.buildings[home_inn_id];
        let act2_b = &city.buildings[act2_building_id];
        let act3_b = &city.buildings[act3_building_id];
        let stash_bid = mm.home_id;
        let stash_b = &city.buildings[stash_bid];

        let make_grand_clue = |id: u32,
                               act_req: u8,
                               threshold: (u32, i32),
                               bid: usize,
                               floor: u8,
                               lx: f32,
                               lz: f32,
                               kind: &str,
                               title: String,
                               body: String,
                               ded: String,
                               reveals_names: bool|
         -> ConspiracyClue {
            let b = &city.buildings[bid];
            let fl = floor.min(b.floors.saturating_sub(1));
            let clx = lx.clamp(-(b.width * 0.5 - 1.25), b.width * 0.5 - 1.25);
            let clz = lz.clamp(-(b.depth * 0.5 - 1.25), b.depth * 0.5 - 1.25);
            let (wx, wz) = b.local_to_world(clx, clz);
            ConspiracyClue {
                id,
                act_required: act_req,
                min_cases_or_writ: threshold,
                building_id: bid,
                floor: fl,
                world_x: wx,
                world_y: b.floor_y_base(fl) + 0.30,
                world_z: wz,
                kind: kind.to_string(),
                title,
                body_text: body,
                deduction_summary: ded,
                reveals_names,
                discovered_by: Vec::new(),
            }
        };

        // 1. Act I Clue — Upstairs inside Room 1 of The Wayfarer's Rest Inn (right beside the rented bed!)
        let (letter_lx, letter_lz, letter_fl) = if let Some((bx, bz, bf)) = inn_b.rented_bed_local {
            // Place cleanly beside the bed toward the room center so it never overlaps the bed mesh
            let shift_x = if bx < 0.0 { bx + 1.45 } else { bx - 1.45 };
            let shift_z = if bz < 0.0 { bz + 1.15 } else { bz - 1.15 };
            (shift_x, shift_z, bf)
        } else {
            (0.0, 0.8, 0)
        };

        let patron_disappearance_note = format!(
            "{patron_name} ({patron_title}) reserved Room 1 at {} for you and vanished the night before your caravan reached North Gate.",
            inn_b.name
        );

        let letter_body = format!(
            "\"Wayfarer — if you are reading this in Room 1 of {}, then I did not survive to meet you at North Gate. \
            What look like petty workshop thefts and ward disputes in {} are NOT isolated crimes. Someone high in the city is orchestrating them beneath a mark I call '{sigil}'. \
            I paid your first night here so you would have a roof. Take Watch cases to earn Civic Writ standing, watch for '{sigil}' hidden inside routine investigations, and check the upper gallery of {} once you have standing. Trust no one on the Council until you have proof.\" — {patron_name}",
            inn_b.name, city.name, act2_b.name
        );
        let letter_ded = format!(
            "Patron {patron_name} warned that local crimes in {} hide a larger conspiracy marked by '{sigil}'. Next lead: solve Watch cases and inspect {} upstairs.",
            city.name, act2_b.name
        );

        // 2. Act II Clue — Upstairs mezzanine/gallery of Grand Archive or Guild Hall
        let act2_fl = if act2_b.floors >= 2 { 1 } else { 0 };
        let (a2_lx, a2_lz) = if act2_b.upper_layout == "mezzanine" {
            (-(act2_b.width * 0.5 - 1.7), -(act2_b.depth * 0.5 - 1.8))
        } else {
            (-act2_b.width * 0.22, -act2_b.depth * 0.18)
        };
        let act2_body = match arch {
            ConspiracyArchetype::ShadowCabal => format!(
                "A double-booked Guild Charter folio stamped with '{sigil}'. Marginal notes show an insider — a {ac_rank} {ac_prof} of {ac_faction} (surname initial '{ac_initial}', {ac_cloak} cloak, working around {ac_work}) — paying street operatives to stir up shortages before the next Council vote. A loose page references a locked coffer inside {}.",
                act3_b.name
            ),
            ConspiracyArchetype::UsurpedCharter => format!(
                "Scraped vellum pages in the Era 1 Founding Roll bearing '{sigil}'! Fresh ink from {ac_work} overwrote an original founding lineage. The scribe's cipher matches a {ac_rank} {ac_prof} of {ac_faction} living in the {ac_district} (surname initial '{ac_initial}', {ac_cloak} cloak). The missing original seal was spirited away to {}.",
                act3_b.name
            ),
            ConspiracyArchetype::ForeignEnvoyPlot => format!(
                "Coded caravan manifests stamped with '{sigil}' documenting unlisted silver chests bound for {foreign_polity_name}! Signed by a handler — a {ac_rank} {ac_prof} tied to {ac_faction} (surname initial '{ac_initial}', {ac_cloak} cloak, {ac_district} ward). The final authorization seal awaits inside {}.",
                act3_b.name
            ),
            ConspiracyArchetype::SuppressedRuinSecret => format!(
                "Censored chronicle pages sealed with '{sigil}' tearing out all accounts of {historic_crisis_ref}. An annotated margin slip links the suppression order to a {ac_rank} {ac_prof} of {ac_faction} ({ac_cloak} cloak, surname initial '{ac_initial}', {ac_work}), who ordered patrols away from {}.",
                act3_b.name
            ),
        };
        let act2_ded = format!(
            "Accomplice profile: {ac_rank} {ac_prof} of {ac_faction}, surname initial '{ac_initial}', {ac_cloak} cloak, {ac_district} ward ({ac_work}). Trail leads to {}.",
            act3_b.name
        );

        // 3. Act III Clue — Inside the Keep Upper Chamber or Era 1 Historic Ruin!
        let act3_fl = if act3_b.kind == BuildingKind::Ruin {
            0
        } else if act3_b.floors >= 2 {
            1
        } else {
            0
        };
        let (a3_lx, a3_lz) = if act3_b.kind == BuildingKind::Ruin {
            (1.4, -1.6)
        } else if act3_b.upper_layout == "mezzanine" {
            (act3_b.width * 0.5 - 1.8, act3_b.depth * 0.15)
        } else {
            (act3_b.width * 0.22, -act3_b.depth * 0.2)
        };
        let act3_body = match arch {
            ConspiracyArchetype::ShadowCabal => format!(
                "An ironbound Shadow Charter bearing '{sigil}'! It drafts an emergency decree dissolving rival guilds in {}. The signatory's personal crest belongs to {mm_council} tied to {mm_faction} — a {mm_prof} in a {mm_cloak} cloak whose surname begins with '{mm_initial}' and whose residence lies in the {mm_district}. Confirm the final proof inside their private quarters at {mm_home_name}, or convene the Council Reckoning!",
                city.name
            ),
            ConspiracyArchetype::UsurpedCharter => format!(
                "Buried beneath a loose flagstone at {}: the intact Era 1 Founding Charter stamped with '{sigil}' beside the forged replacement! Its wax crest proves {mm_council} of {mm_faction} (a {mm_prof} in a {mm_cloak} cloak, surname initial '{mm_initial}', {mm_district}) commissioned the forgery to usurp dynastic tribute. Their signet die is hidden at {mm_home_name}!",
                act3_b.name
            ),
            ConspiracyArchetype::ForeignEnvoyPlot => format!(
                "A treaty counter-signed in wax from {foreign_polity_name} and sealed with '{sigil}'! It promises foreign mercantile backing in exchange for {city_name}'s tariff keys. The local signatory is {mm_council} of {mm_faction} — a {mm_prof} wearing a {mm_cloak} cloak, surname initial '{mm_initial}', residing in the {mm_district} ({mm_home_name}).",
                city_name = city.name
            ),
            ConspiracyArchetype::SuppressedRuinSecret => format!(
                "An ancient boundary stone and fresh wax-sealed dispatch bearing '{sigil}' hidden inside {}! It proves {patron_name} was silenced for uncovering the truth behind {historic_crisis_ref}. The suppression seal belongs to {mm_council} of {mm_faction} — a {mm_prof} in a {mm_cloak} cloak, surname initial '{mm_initial}', living in the {mm_district} ({mm_home_name}).",
                act3_b.name
            ),
        };
        let act3_ded = format!(
            "TRUE PLOT PROVEN: {}! Mastermind profile: {mm_council} ({mm_faction}), {mm_prof}, {mm_cloak} cloak, surname initial '{mm_initial}', {mm_district} ({mm_home_name}).",
            arch.title()
        );

        // 4. Act III Smoking Gun — Mastermind's Signet Cache inside Mastermind's Residence (upstairs if 2+ floors!)
        let stash_fl = if stash_b.floors >= 2 { 1 } else { 0 };
        let (st_lx, st_lz) = (stash_b.width * 0.24, -stash_b.depth * 0.20);
        let stash_body = format!(
            "A velvet-wrapped brass signet die carved with '{sigil}', tucked beside a burnt note in {patron_name}'s handwriting! Signed correspondence inside names BOTH conspirators unequivocally: Mastermind {} and Accomplice {}, executing {}!",
            mm.full_name(),
            ac.full_name(),
            arch.title()
        );
        let stash_ded = format!(
            "SMOKING GUN: Signet die found at {mm_home_name} proves Mastermind = {} and Accomplice = {} ({})!",
            mm.full_name(),
            ac.full_name(),
            arch.title()
        );

        let clues = vec![
            make_grand_clue(
                9001,
                1,
                (0, 0),
                home_inn_id,
                letter_fl,
                letter_lx,
                letter_lz,
                "patron_letter",
                format!("Sealed Letter from {patron_name}"),
                letter_body,
                letter_ded,
                false,
            ),
            make_grand_clue(
                9002,
                2,
                (1, 25),
                act2_building_id,
                act2_fl,
                a2_lx,
                a2_lz,
                "grand_ledger",
                format!("Coded Folio ({sigil}) at {}", act2_b.name),
                act2_body,
                act2_ded,
                false,
            ),
            make_grand_clue(
                9003,
                3,
                (2, 40),
                act3_building_id,
                act3_fl,
                a3_lx,
                a3_lz,
                "vault_cipher",
                format!("Secret Pact ({sigil}) at {}", act3_b.name),
                act3_body,
                act3_ded,
                false,
            ),
            make_grand_clue(
                9004,
                3,
                (1, 25),
                stash_bid,
                stash_fl,
                st_lx,
                st_lz,
                "signet_cache",
                format!("Mastermind's Signet Cache at {mm_home_name}"),
                stash_body,
                stash_ded,
                true,
            ),
        ];

        // 3 Hidden Threads revealed automatically inside routine Watch cases!
        let threads = vec![
            ConspiracyThread {
                index: 1,
                title: format!("Recurring Mark: {sigil}"),
                text: format!(
                    "Among the culprit's effects you found a hidden token stamped with '{sigil}' — the exact cipher {patron_name} warned about! A scratched tally points to an intermediary inside {ac_faction} and locked folios upstairs at {}.",
                    act2_b.name
                ),
                unlocked: false,
                source_case_title: String::new(),
            },
            ConspiracyThread {
                index: 2,
                title: "The Street Handler's Trail".into(),
                text: format!(
                    "Intercepted payment tallies confirm the local crimes were bankrolled by a handler: a {ac_rank} {ac_prof} in a {ac_cloak} cloak (surname initial '{ac_initial}') connected to {ac_work} in the {ac_district}. Orders originated near {}.",
                    act3_b.name
                ),
                unlocked: false,
                source_case_title: String::new(),
            },
            ConspiracyThread {
                index: 3,
                title: "The Apex Signatory".into(),
                text: format!(
                    "A torn wax ribbon matches {}! The real architect behind the scenes is {mm_council} of {mm_faction} (surname initial '{mm_initial}', {mm_cloak} cloak, residing at {mm_home_name}). Cross-check the Grand Archive Census Roll and prepare for the Grand Reckoning!",
                    arch.title()
                ),
                unlocked: false,
                source_case_title: String::new(),
            },
        ];

        Self {
            archetype: arch,
            conspiracy_title: arch.title().to_string(),
            sigil_name: sigil,
            patron_name,
            patron_title,
            patron_disappearance_note,
            mastermind_id,
            accomplice_id,
            mastermind_faction_id,
            foreign_polity_name,
            historic_crisis_ref,
            home_inn_id,
            home_inn_name: inn_b.name.clone(),
            act2_building_id,
            act2_building_name: act2_b.name.clone(),
            act3_building_id,
            act3_building_name: act3_b.name.clone(),
            clues,
            threads,
            suspect_notes: Vec::new(),
            contributors: Vec::new(),
            resolution: None,
        }
    }

    pub fn is_grand_clue_id(clue_id: u32) -> bool {
        (9001..=9010).contains(&clue_id)
    }

    pub fn current_act(&self) -> u8 {
        if self.resolution.is_some() {
            return 5;
        }
        let found_clues = self.clues.iter().filter(|c| !c.discovered_by.is_empty()).count();
        let unlocked_threads = self.threads.iter().filter(|t| t.unlocked).count();
        let c3 = self.clues.get(2).map(|c| !c.discovered_by.is_empty()).unwrap_or(false);
        let c4 = self.clues.get(3).map(|c| !c.discovered_by.is_empty()).unwrap_or(false);
        if c3 || c4 || unlocked_threads >= 3 || (found_clues >= 2 && unlocked_threads >= 2) {
            4
        } else if self.clues.get(1).map(|c| !c.discovered_by.is_empty()).unwrap_or(false) || unlocked_threads >= 2 {
            3
        } else if self.clues.first().map(|c| !c.discovered_by.is_empty()).unwrap_or(false) || unlocked_threads >= 1 {
            2
        } else {
            1
        }
    }

    pub fn act_label(&self) -> &'static str {
        match self.current_act() {
            1 => "Act I — The Vanished Patron's Summons",
            2 => "Act II — Tracing the Cipher",
            3 => "Act III — The Inner Circle",
            4 => "Act IV — Ready for the Grand Reckoning",
            _ => "Epilogue — Conspiracy Resolved",
        }
    }

    pub fn current_objective_text(&self) -> String {
        if let Some(ref res) = self.resolution {
            return format!("Resolved ({}): {}", res.ending.title(), res.headline);
        }
        match self.current_act() {
            1 => format!(
                "Head upstairs to Room 1 in {} and inspect the Wax-Sealed Letter from {}.",
                self.home_inn_name, self.patron_name
            ),
            2 => format!(
                "Solve Watch cases to uncover '{}' threads, then inspect upstairs at {}.",
                self.sigil_name, self.act2_building_name
            ),
            3 => format!(
                "Investigate {} (and cross-check leads in the Grand Archive Census Roll) to unmask the Mastermind.",
                self.act3_building_name
            ),
            _ => "Open [J] → Grand Mystery to name the Mastermind, Accomplice & True Plot and trigger the Grand Reckoning!".into(),
        }
    }

    pub fn current_objective(&self, _city: &City) -> String {
        self.current_objective_text()
    }

    pub fn can_attempt_reckoning(&self) -> bool {
        if self.resolution.is_some() {
            return false;
        }
        let found_clues = self.clues.iter().filter(|c| !c.discovered_by.is_empty()).count();
        let unlocked_threads = self.threads.iter().filter(|t| t.unlocked).count();
        (found_clues + unlocked_threads) >= 2
    }

    /// Automatically called whenever a routine procedural case is solved or compromised!
    pub fn on_routine_case_completed(&mut self, player_name: &str, case_title: &str) -> Option<String> {
        if self.resolution.is_some() {
            return None;
        }
        if !self.contributors.iter().any(|p| p == player_name) {
            self.contributors.push(player_name.to_string());
        }
        if let Some(th) = self.threads.iter_mut().find(|t| !t.unlocked) {
            th.unlocked = true;
            th.source_case_title = case_title.to_string();
            return Some(format!(
                "GRAND MYSTERY LEAD UNLOCKED: '{}' found inside '{case_title}'! Check [J] → Grand Mystery.",
                th.title
            ));
        }
        None
    }

    /// Inspect a physical 3D Grand Conspiracy clue (`9001..=9004`).
    pub fn inspect_grand_clue(
        &mut self,
        player_name: &str,
        clue_id: u32,
        cases_solved: u32,
        writ_standing: i32,
    ) -> Result<(String, String, Vec<usize>), String> {
        let mastermind_id = self.mastermind_id;
        let accomplice_id = self.accomplice_id;
        let idx = self
            .clues
            .iter()
            .position(|c| c.id == clue_id)
            .ok_or_else(|| "No such conspiracy evidence found.".to_string())?;

        let (min_cases, min_writ) = self.clues[idx].min_cases_or_writ;
        let unlocked_threads = self.threads.iter().filter(|t| t.unlocked).count() as u32;
        let eff_cases = cases_solved.max(unlocked_threads);
        if (min_cases > 0 || min_writ > 0) && eff_cases < min_cases && writ_standing < min_writ {
            return Err(format!(
                "Locked behind civic seals! Solve at least {min_cases} Watch case(s) or reach {min_writ} Civic Writ Standing to access '{}'.",
                self.clues[idx].title
            ));
        }

        if !self.clues[idx].discovered_by.iter().any(|p| p == player_name) {
            self.clues[idx].discovered_by.push(player_name.to_string());
        }
        if !self.contributors.iter().any(|p| p == player_name) {
            self.contributors.push(player_name.to_string());
        }

        let mut auto_pin = Vec::new();
        if self.clues[idx].reveals_names {
            auto_pin.push(mastermind_id);
            auto_pin.push(accomplice_id);
        }
        Ok((
            self.clues[idx].title.clone(),
            self.clues[idx].body_text.clone(),
            auto_pin,
        ))
    }

    /// Dedicated "Vanished Patron" dialogue topic handler!
    pub fn discuss_patron(
        &mut self,
        player_name: &str,
        speaker_id: usize,
        city: &City,
        society: &Society,
        politics: &CityPolitics,
    ) -> (String, Option<String>) {
        let speaker = &society.citizens[speaker_id];
        let sname = speaker.full_name();
        let inn_name = &city.buildings[self.home_inn_id].name;
        let act2_name = &city.buildings[self.act2_building_id].name;
        let act3_name = &city.buildings[self.act3_building_id].name;

        if let Some(ref res) = self.resolution {
            return (
                format!(
                    "Everyone in {} is still talking about how '{}' ended! {} would rest easier knowing the truth came out.",
                    city.name, res.headline, self.patron_name
                ),
                None,
            );
        }

        if !self.contributors.iter().any(|p| p == player_name) {
            self.contributors.push(player_name.to_string());
        }

        // 1. Innkeeper of The Wayfarer's Rest Inn
        if speaker.workplace_id == Some(self.home_inn_id) {
            let note = format!(
                "{sname} ({inn_name}) confirmed {} prepaid Room 1 for you, looked rattled, and left a wax-sealed packet upstairs.",
                self.patron_name
            );
            if !self.suspect_notes.contains(&note) {
                self.suspect_notes.push(note);
            }
            return (
                format!(
                    "Aye, {} came in just before dusk two nights past — paid coin up front for Room 1 upstairs and said a Wayfarer would arrive from North Gate. They looked over their shoulder twice, murmured something about '{}', and never returned after leaving for {act2_name}. Go upstairs to Room 1 and read what they left for you!",
                    self.patron_name, self.sigil_name
                ),
                Some(format!("Logged Innkeeper testimony on {} in Grand Mystery [J]", self.patron_name)),
            );
        }

        // 2. The Mastermind (defensive & guarded!)
        if speaker_id == self.mastermind_id {
            let note = format!(
                "SUSPICIOUS REACTION: {sname} bristled sharply when asked about {} and warned you to stop digging into '{}'.",
                self.patron_name, self.sigil_name
            );
            if !self.suspect_notes.contains(&note) {
                self.suspect_notes.push(note);
            }
            return (
                format!(
                    "{}? A tragic loss of wits — chasing shadows and fairy tales about '{}'. Take my advice, outsider: solve honest Watch notices, pay your inn tab, and stay out of high civic affairs you do not understand.",
                    self.patron_name, self.sigil_name
                ),
                Some(format!("Noted {sname}'s defensive reaction in Grand Mystery [J]")),
            );
        }

        // 3. The Accomplice (nervous slip!)
        if speaker_id == self.accomplice_id {
            let note = format!(
                "SUSPICIOUS REACTION: {sname} grew visibly nervous when {} was mentioned and abruptly cut off the conversation.",
                self.patron_name
            );
            if !self.suspect_notes.contains(&note) {
                self.suspect_notes.push(note);
            }
            return (
                format!(
                    "Hush — why are you bringing up {} to me?! I had nothing to do with {act2_name} or any sealed ledgers! Mind your own business before the Watch takes an interest in wandering outsiders.",
                    self.patron_name
                ),
                Some(format!("Noted {sname}'s nervous reaction in Grand Mystery [J]")),
            );
        }

        // 4. Archivists, Councilors, Guards & Elders
        if matches!(speaker.profession, Profession::Archivist | Profession::Steward | Profession::Guildmaster | Profession::Elder)
            || politics.is_councilor(speaker_id).is_some()
        {
            let mm_fac = self
                .mastermind_faction_id
                .and_then(|fid| politics.factions.get(fid))
                .map(|f| f.name.as_str())
                .unwrap_or("the Council inner circle");
            let note = format!(
                "{sname} recalled {} examining records at {act2_name} shortly before vanishing, whispering of {mm_fac}.",
                self.patron_name
            );
            if !self.suspect_notes.contains(&note) {
                self.suspect_notes.push(note);
            }
            return (
                format!(
                    "{} was poring over locked folios upstairs at {act2_name} the very week they disappeared — muttering about '{sigil}' and asking pointed questions about {mm_fac}. Whatever they found, they feared someone near {act3_name} would bury it.",
                    self.patron_name,
                    sigil = self.sigil_name
                ),
                Some(format!("Logged insight from {sname} on {} in Grand Mystery [J]", self.patron_name)),
            );
        }

        // 5. General citizens
        let speech = match speaker_id % 3 {
            0 => format!(
                "I heard {} left a sealed letter up in Room 1 at {inn_name} before vanishing. Folks say the Watch notices around town are somehow connected!",
                self.patron_name
            ),
            1 => format!(
                "People whisper about '{}' in the taverns, traveler. Earn Writ standing with the Watch and check upstairs at {act2_name} or out by {act3_name}!",
                self.sigil_name
            ),
            _ => format!(
                "{} was well respected in {}. Ask the innkeeper at {inn_name} or the archivists — they'd know who last saw them!",
                self.patron_name, city.name
            ),
        };
        (speech, None)
    }

    /// Trigger the Grand Reckoning climax & win condition!
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_conspiracy(
        &mut self,
        player_name: &str,
        accused_mastermind_id: usize,
        accused_accomplice_id: Option<usize>,
        accused_archetype_key: &str,
        ending_key: &str,
        city: &City,
        society: &mut Society,
        politics: &mut CityPolitics,
        mysteries: &mut MysteryEngine,
        year: u32,
        day_of_year: u32,
        cur_abs: u32,
    ) -> Result<(bool, String, i32, Option<String>), String> {
        if self.resolution.is_some() {
            return Err("The Grand Conspiracy has already been resolved in this world!".into());
        }
        if !self.can_attempt_reckoning() {
            return Err("Uncover at least 2 Grand Mystery leads (clues or hidden case threads) before triggering the Grand Reckoning!".into());
        }
        let chosen_arch = ConspiracyArchetype::from_key(accused_archetype_key)
            .ok_or_else(|| "Select a True Plot theory before filing the Grand Reckoning.".to_string())?;
        let ending = NarrativeEnding::from_key(ending_key)
            .ok_or_else(|| "Choose how to resolve the conspiracy (Expose, Shadow Bargain, or Quiet Exile).".to_string())?;

        let right_mastermind = accused_mastermind_id == self.mastermind_id;
        let right_plot = chosen_arch == self.archetype;
        let right_accomplice = accused_accomplice_id == Some(self.accomplice_id);

        if !right_mastermind || !right_plot {
            // Informative feedback without spoiling the exact answer!
            let fine = 12;
            politics.civic_treasury += fine;
            let wf = mysteries.wayfarer_mut_city(player_name, cur_abs, city);
            wf.writ_standing = (wf.writ_standing - 5).max(0);
            wf.watch_fines_paid += fine;

            let hint = match (right_mastermind, right_plot) {
                (false, true) => "Your theory of the plot rang true, yet the Council found an airtight alibi for the Mastermind you named!",
                (true, false) => "Your suspect panicked under scrutiny, but your claimed conspiracy plot didn't match the sealed ledgers!",
                _ => "Neither the Mastermind nor the conspiracy plot matched the sealed records!",
            };
            return Ok((
                false,
                format!("Grand Reckoning rejected! {hint} Fined {fine}s for contempt — gather more clues and cross-check the Archive Census Roll!"),
                -fine,
                Some(format!("An unsubstantiated Grand Reckoning petition by {player_name} was dismissed by the City Council (-{fine}s).")),
            ));
        }

        // VICTORY! Mastermind + True Plot verified!
        if !self.contributors.iter().any(|p| p == player_name) {
            self.contributors.push(player_name.to_string());
        }
        let mm_name = society.citizens[self.mastermind_id].full_name();
        let ac_name = society.citizens[self.accomplice_id].full_name();
        let city_name = city.name.clone();
        let patron_name = self.patron_name.clone();
        let flawless = right_accomplice;

        let (coin_reward, headline, aftermath_note, paragraphs) = match ending {
            NarrativeEnding::ExposeCouncil => {
                // Oust/demote Mastermind & Accomplice, restore Civic Treasury, reward all contributors with Citizen's Writ!
                society.citizens[self.mastermind_id].coin = (society.citizens[self.mastermind_id].coin - 80).max(5);
                society.citizens[self.mastermind_id].biography.push(LifeEvent {
                    year,
                    text: format!("Unmasked before the City Council by {player_name} as the architect of {} and stripped of civic honor.", self.conspiracy_title),
                });
                politics.citizen_ranks.insert(self.mastermind_id, GuildRank::Apprentice);
                politics.civic_treasury += 90;
                if let Some(fid) = self.mastermind_faction_id {
                    if let Some(f) = politics.factions.get_mut(fid) {
                        f.influence = (f.influence - 20).max(10);
                    }
                }
                if flawless {
                    society.citizens[self.accomplice_id].biography.push(LifeEvent {
                        year,
                        text: format!("Arrested as {mm_name}'s accomplice in {} after {player_name}'s flawless deduction.", self.conspiracy_title),
                    });
                    politics.citizen_ranks.insert(self.accomplice_id, GuildRank::Apprentice);
                }
                let coin = if flawless { 100 } else { 75 };
                let hl = format!(
                    "{mm_name} Unmasked! {} Crushed Before the City Council of {city_name}",
                    self.conspiracy_title
                );
                let after = format!(
                    "{mm_name} was stripped of rank & fined 80s; Civic Treasury swelled (+90s); {} granted permanent Citizen's Writ Holder status.",
                    player_name
                );
                let paras = vec![
                    format!(
                        "In the high nave of the Keep, you laid the '{}' ledger and sealed proofs before the assembled City Council. {}'s defenses collapsed as guildmasters and archivists verified the forged wax dies.",
                        self.sigil_name, mm_name
                    ),
                    if flawless {
                        format!(
                            "Your flawless deduction also implicated {ac_name} before they could flee the gates, dismantling the entire network in a single afternoon."
                        )
                    } else {
                        format!(
                            "Though {ac_name} slipped beyond the outer boulevard before the Watch sealed the gates, the conspiracy's backbone was shattered beyond repair."
                        )
                    },
                    format!(
                        "Century Forecast: {patron_name}'s name was inscribed on the honor roll of the Grand Archive. Over the next hundred years, {city_name}'s reformed charter checked dynastic overreach, turning the city into a beacon of lawful commerce across the region."
                    ),
                ];
                (coin, hl, after, paras)
            }
            NarrativeEnding::ShadowBargain => {
                // Player takes leverage & silver; Mastermind's faction rises in secret!
                society.citizens[self.mastermind_id].biography.push(LifeEvent {
                    year,
                    text: format!("Struck a secret Shadow Bargain with outsider {player_name} to preserve {}.", self.conspiracy_title),
                });
                if let Some(fid) = self.mastermind_faction_id {
                    if let Some(f) = politics.factions.get_mut(fid) {
                        f.influence = (f.influence + 25).min(100);
                        f.treasury += 60;
                    }
                }
                politics.notebook_mut(player_name).adjust_standing(3, -20);
                let coin = if flawless { 150 } else { 120 };
                let hl = format!(
                    "The Shadow Bargain: A Secret Pact Seals the Fate of {city_name}"
                );
                let after = format!(
                    "Mastermind's faction surged (+25 influence); {player_name} received +{coin}s and permanent Writ immunity while Watch trust fell."
                );
                let paras = vec![
                    format!(
                        "Behind closed doors, you presented {mm_name} with the '{}' evidence — not to destroy them, but to name your price. Realizing they had met their match, {mm_name} conceded a silent share of power and a heavy chest of silver.",
                        self.sigil_name
                    ),
                    if flawless {
                        format!(
                            "Because you had already cornered {ac_name}'s ledger trail as well, neither conspirator dared cross you again."
                        )
                    } else {
                        format!(
                            "{ac_name} quietly continued operating in the lower wards, unaware of the new silent partner guiding {mm_name}'s hand."
                        )
                    },
                    format!(
                        "Century Forecast: {patron_name}'s disappearance was ruled a melancholy accident. Over the coming century, {city_name} grew fabulously wealthy under an unseen inner council — prosperous on the surface, yet forever shaped by the Wayfarer's whispered bargain."
                    ),
                ];
                (coin, hl, after, paras)
            }
            NarrativeEnding::QuietExile => {
                // Bloodless forced resignation & civic harmony!
                society.citizens[self.mastermind_id].biography.push(LifeEvent {
                    year,
                    text: format!("Quietly stepped down from civic power after {player_name} uncovered {} and arranged a bloodless settlement.", self.conspiracy_title),
                });
                politics.civic_treasury += 45;
                let fac_ids: Vec<usize> = politics.factions.iter().map(|f| f.id).collect();
                for fid in fac_ids {
                    politics.notebook_mut(player_name).adjust_standing(fid, 12);
                }
                let coin = if flawless { 90 } else { 70 };
                let hl = format!(
                    "The Quiet Exile: {city_name} Spared Civil Strife as {} Dissolves",
                    self.conspiracy_title
                );
                let after = format!(
                    "{mm_name} resigned quietly to spare the wards a guild war; all city factions gained +12 standing with {player_name} (+{coin}s stipend)."
                );
                let paras = vec![
                    format!(
                        "Rather than ignite a bitter feud between the Great Houses and Guilds, you met {mm_name} with the '{}' proofs and offered one mercy: resign every seat, restore the stolen funds, and leave the city's charter untouched.",
                        self.sigil_name
                    ),
                    format!(
                        "By dawn, the crisis had ended without a single drop of blood spilled on the cobbles. {} sealed {patron_name}'s final dossier in the Grand Archive with honor.",
                        if flawless { format!("With {ac_name} also bound to silence, you") } else { "You".into() }
                    ),
                    format!(
                        "Century Forecast: Historians remembered Year {year} as the 'Year of Quiet Wisdom.' {city_name} weathered regional storms united, its guilds and houses bound by mutual restraint long after the Wayfarer's footsteps faded from North Gate."
                    ),
                ];
                (coin, hl, after, paras)
            }
        };

        // Grant ALL co-op contributors permanent Citizen's Writ Holder status (100 Writ + Cottage)!
        for contrib in &self.contributors {
            let wf = mysteries.wayfarer_mut_city(contrib, cur_abs, city);
            wf.writ_standing = 100;
            wf.sleeping_rough = false;
            if wf.owned_cottage_id.is_none() {
                if let Some(house) = city.buildings.iter().find(|b| b.kind == BuildingKind::House) {
                    wf.owned_cottage_id = Some(house.id);
                }
            }
            politics.notebook_mut(contrib).adjust_standing(3, if ending == NarrativeEnding::ShadowBargain { -10 } else { 20 });
        }

        let res = GrandResolution {
            ending,
            flawless_deduction: flawless,
            resolved_by: player_name.to_string(),
            contributors: self.contributors.clone(),
            resolved_year: year,
            resolved_day: day_of_year,
            headline: headline.clone(),
            epilogue_paragraphs: paragraphs,
            aftermath_note,
        };
        self.resolution = Some(res);

        Ok((
            true,
            format!("GRAND CONSPIRACY RESOLVED! {headline} (+{coin_reward}s & Permanent Citizen's Writ!)"),
            coin_reward,
            Some(format!("HISTORIC RECKONING: {headline}")),
        ))
    }

    /// Compact 3D clue prop list for the client renderer (appended to snapshot `clues`).
    pub fn active_clues_3d_json(&self, cases_solved: u32, writ_standing: i32) -> Vec<Json> {
        if self.resolution.is_some() {
            return Vec::new();
        }
        let unlocked_threads = self.threads.iter().filter(|t| t.unlocked).count() as u32;
        let eff_cases = cases_solved.max(unlocked_threads);
        self.clues
            .iter()
            .map(|cl| {
                let (mc, mw) = cl.min_cases_or_writ;
                let locked = (mc > 0 || mw > 0) && eff_cases < mc && writ_standing < mw;
                let mut o = Json::obj();
                o.push_kv("id", Json::Int(cl.id as i64));
                o.push_kv("case_id", Json::Int(0));
                o.push_kv("grand", Json::Bool(true));
                o.push_kv("locked", Json::Bool(locked));
                o.push_kv("b", Json::Int(cl.building_id as i64));
                o.push_kv("fl", Json::Int(cl.floor as i64));
                o.push_kv("x", f32_round(cl.world_x, 100.0));
                o.push_kv("y", f32_round(cl.world_y, 100.0));
                o.push_kv("z", f32_round(cl.world_z, 100.0));
                o.push_kv("k", Json::str(&cl.kind));
                o.push_kv("t", Json::str(&cl.title));
                o.push_kv("found", Json::Bool(!cl.discovered_by.is_empty()));
                o.push_kv("hidden", Json::Bool(cl.reveals_names));
                o
            })
            .collect()
    }

    pub fn to_json(&self, city: &City, society: &Society, cases_solved: u32, writ_standing: i32) -> Json {
        let mut o = Json::obj();
        o.push_kv("act", Json::Int(self.current_act() as i64));
        o.push_kv("act_label", Json::str(self.act_label()));
        o.push_kv("objective", Json::str(self.current_objective(city)));
        o.push_kv("sigil_name", Json::str(&self.sigil_name));
        o.push_kv("patron_name", Json::str(&self.patron_name));
        o.push_kv("patron_title", Json::str(&self.patron_title));
        o.push_kv("patron_note", Json::str(&self.patron_disappearance_note));
        o.push_kv("home_inn_id", Json::Int(self.home_inn_id as i64));
        o.push_kv("home_inn_name", Json::str(&city.buildings[self.home_inn_id].name));
        o.push_kv("act2_building_id", Json::Int(self.act2_building_id as i64));
        o.push_kv("act2_building_name", Json::str(&city.buildings[self.act2_building_id].name));
        o.push_kv("act3_building_id", Json::Int(self.act3_building_id as i64));
        o.push_kv("act3_building_name", Json::str(&city.buildings[self.act3_building_id].name));
        o.push_kv("can_reckon", Json::Bool(self.can_attempt_reckoning()));
        o.push_kv("resolved", Json::Bool(self.resolution.is_some()));

        let unlocked_threads = self.threads.iter().filter(|t| t.unlocked).count() as u32;
        let eff_cases = cases_solved.max(unlocked_threads);
        let cur_act = self.current_act();

        let clues_arr: Vec<Json> = self
            .clues
            .iter()
            .map(|cl| {
                let found = !cl.discovered_by.is_empty();
                let (mc, mw) = cl.min_cases_or_writ;
                let locked = (mc > 0 || mw > 0) && eff_cases < mc && writ_standing < mw;
                // Keep the Mastermind's private residence address spoiler-free until Act IV (or until discovered!)
                let hide_location = cl.reveals_names && !found && cur_act < 4;
                let mut co = Json::obj();
                co.push_kv("id", Json::Int(cl.id as i64));
                co.push_kv("act", Json::Int(cl.act_required as i64));
                co.push_kv("kind", Json::str(&cl.kind));
                co.push_kv(
                    "title",
                    Json::str(if hide_location { "Mastermind's Hidden Signet Cache" } else { cl.title.as_str() }),
                );
                co.push_kv("building_id", if hide_location { Json::Null } else { Json::Int(cl.building_id as i64) });
                co.push_kv(
                    "building_name",
                    Json::str(if hide_location {
                        "Unknown Private Quarters (Uncover Act III leads to locate)"
                    } else {
                        city.buildings[cl.building_id].name.as_str()
                    }),
                );
                co.push_kv("floor", Json::Int(if hide_location { 0 } else { cl.floor as i64 }));
                co.push_kv("found", Json::Bool(found));
                co.push_kv("locked", Json::Bool(locked));
                co.push_kv("req_cases", Json::Int(mc as i64));
                co.push_kv("req_writ", Json::Int(mw as i64));
                if found {
                    co.push_kv("body", Json::str(&cl.body_text));
                    co.push_kv("deduction", Json::str(&cl.deduction_summary));
                } else {
                    co.push_kv("body", Json::Null);
                    co.push_kv("deduction", Json::Null);
                }
                co
            })
            .collect();
        o.push_kv("clues", Json::arr(clues_arr));

        let th_arr: Vec<Json> = self
            .threads
            .iter()
            .map(|t| {
                let mut to = Json::obj();
                to.push_kv("index", Json::Int(t.index as i64));
                to.push_kv("unlocked", Json::Bool(t.unlocked));
                if t.unlocked {
                    to.push_kv("title", Json::str(&t.title));
                    to.push_kv("text", Json::str(&t.text));
                    to.push_kv("source_case", Json::str(&t.source_case_title));
                } else {
                    to.push_kv("title", Json::str("Hidden Thread — Solve Local Watch Cases"));
                    to.push_kv("text", Json::Null);
                    to.push_kv("source_case", Json::Null);
                }
                to
            })
            .collect();
        o.push_kv("threads", Json::arr(th_arr));
        o.push_kv(
            "suspect_notes",
            Json::arr(self.suspect_notes.iter().map(|s| Json::str(s)).collect()),
        );

        // Plot theory options for the Grand Reckoning form
        let plots: Vec<Json> = [
            ConspiracyArchetype::ShadowCabal,
            ConspiracyArchetype::UsurpedCharter,
            ConspiracyArchetype::ForeignEnvoyPlot,
            ConspiracyArchetype::SuppressedRuinSecret,
        ]
        .iter()
        .map(|a| {
            let mut po = Json::obj();
            po.push_kv("key", Json::str(a.key()));
            po.push_kv("title", Json::str(a.title()));
            po.push_kv("desc", Json::str(a.short_desc()));
            po
        })
        .collect();
        o.push_kv("plot_options", Json::arr(plots));

        if let Some(ref res) = self.resolution {
            let mut ro = Json::obj();
            ro.push_kv("ending_key", Json::str(res.ending.key()));
            ro.push_kv("ending_title", Json::str(res.ending.title()));
            ro.push_kv("flawless", Json::Bool(res.flawless_deduction));
            ro.push_kv("resolved_by", Json::str(&res.resolved_by));
            ro.push_kv("contributors", Json::arr(res.contributors.iter().map(|s| Json::str(s)).collect()));
            ro.push_kv("year", Json::Int(res.resolved_year as i64));
            ro.push_kv("day", Json::Int(res.resolved_day as i64));
            ro.push_kv("headline", Json::str(&res.headline));
            ro.push_kv("aftermath", Json::str(&res.aftermath_note));
            ro.push_kv("conspiracy_title", Json::str(&self.conspiracy_title));
            ro.push_kv("mastermind_name", Json::str(society.citizens[self.mastermind_id].full_name()));
            ro.push_kv("accomplice_name", Json::str(society.citizens[self.accomplice_id].full_name()));
            ro.push_kv(
                "paragraphs",
                Json::arr(res.epilogue_paragraphs.iter().map(|s| Json::str(s)).collect()),
            );
            o.push_kv("resolution", ro);
        } else {
            o.push_kv("resolution", Json::Null);
        }
        o
    }

    // ========================================================================
    // Binary Persistence ("NAR1", backward-compatible append after MYS3)
    // ========================================================================

    pub fn write_binary(&self, w: &mut BinWriter) {
        w.write_u32(0x4E41_5231); // Magic "NAR1"
        w.write_u8(self.archetype as u8);
        w.write_u32(self.mastermind_id as u32);
        w.write_u32(self.accomplice_id as u32);
        w.write_u32(self.clues.len() as u32);
        for cl in &self.clues {
            w.write_u32(cl.id);
            w.write_u32(cl.discovered_by.len() as u32);
            for p in &cl.discovered_by {
                w.write_str(p);
            }
        }
        w.write_u32(self.threads.len() as u32);
        for th in &self.threads {
            w.write_bool(th.unlocked);
            w.write_str(&th.source_case_title);
        }
        w.write_u32(self.suspect_notes.len() as u32);
        for sn in &self.suspect_notes {
            w.write_str(sn);
        }
        w.write_u32(self.contributors.len() as u32);
        for c in &self.contributors {
            w.write_str(c);
        }
        if let Some(ref res) = self.resolution {
            w.write_bool(true);
            w.write_u8(res.ending as u8);
            w.write_bool(res.flawless_deduction);
            w.write_str(&res.resolved_by);
            w.write_u32(res.contributors.len() as u32);
            for c in &res.contributors {
                w.write_str(c);
            }
            w.write_u32(res.resolved_year);
            w.write_u32(res.resolved_day);
            w.write_str(&res.headline);
            w.write_str(&res.aftermath_note);
            w.write_u32(res.epilogue_paragraphs.len() as u32);
            for p in &res.epilogue_paragraphs {
                w.write_str(p);
            }
        } else {
            w.write_bool(false);
        }
    }

    pub fn read_binary_into(&mut self, r: &mut BinReader) -> Result<(), String> {
        let magic = match r.read_u32() {
            Ok(m) => m,
            Err(_) => return Ok(()),
        };
        if magic != 0x4E41_5231 {
            return Ok(());
        }
        let _arch = r.read_u8()?;
        let _mm = r.read_u32()?;
        let _ac = r.read_u32()?;
        let n_cl = r.read_u32()? as usize;
        for _ in 0..n_cl {
            let cid = r.read_u32()?;
            let nd = r.read_u32()? as usize;
            let mut db = Vec::with_capacity(nd);
            for _ in 0..nd {
                db.push(r.read_str()?);
            }
            if let Some(cl) = self.clues.iter_mut().find(|c| c.id == cid) {
                cl.discovered_by = db;
            }
        }
        let n_th = r.read_u32()? as usize;
        for i in 0..n_th {
            let unl = r.read_bool()?;
            let src = r.read_str()?;
            if let Some(th) = self.threads.get_mut(i) {
                th.unlocked = unl;
                th.source_case_title = src;
            }
        }
        let n_sn = r.read_u32()? as usize;
        self.suspect_notes.clear();
        for _ in 0..n_sn {
            self.suspect_notes.push(r.read_str()?);
        }
        let n_co = r.read_u32()? as usize;
        self.contributors.clear();
        for _ in 0..n_co {
            self.contributors.push(r.read_str()?);
        }
        let has_res = r.read_bool()?;
        if has_res {
            let ending = NarrativeEnding::from_u8(r.read_u8()?);
            let flawless = r.read_bool()?;
            let resolved_by = r.read_str()?;
            let n_rc = r.read_u32()? as usize;
            let mut contributors = Vec::with_capacity(n_rc);
            for _ in 0..n_rc {
                contributors.push(r.read_str()?);
            }
            let resolved_year = r.read_u32()?;
            let resolved_day = r.read_u32()?;
            let headline = r.read_str()?;
            let aftermath_note = r.read_str()?;
            let n_ep = r.read_u32()? as usize;
            let mut epilogue_paragraphs = Vec::with_capacity(n_ep);
            for _ in 0..n_ep {
                epilogue_paragraphs.push(r.read_str()?);
            }
            self.resolution = Some(GrandResolution {
                ending,
                flawless_deduction: flawless,
                resolved_by,
                contributors,
                resolved_year,
                resolved_day,
                headline,
                epilogue_paragraphs,
                aftermath_note,
            });
        } else {
            self.resolution = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::politics::abs_day;
    use crate::sim::stage1_planet::Planet;
    use crate::sim::stage2_region::RegionHistory;
    use crate::sim::stage3_city::City;
    use crate::sim::stage4_society::Society;
    use crate::sim::stage5_live::LiveWorld;

    #[test]
    fn stage8_grand_conspiracy_arrival_threads_reckoning_and_persistence_work() {
        let p = Planet::generate(4242, 3);
        let r = RegionHistory::generate(&p, 0);
        let c = City::generate(&r, r.flagship_settlement_id);
        let mut s = Society::generate(&p, &r, &c);
        let mut live = LiveWorld::new_with_region(&c, Some(&r), &s);

        let pid: u64 = 1;
        let _a = live.add_player(pid, "Wayfarer".into(), &c);

        // 1. Starts in Act I with Room 1 Wax-Sealed Letter at The Wayfarer's Rest Inn
        assert_eq!(live.narrative.current_act(), 1);
        assert_eq!(live.narrative.clues.len(), 4);
        assert_eq!(live.narrative.clues[0].id, 9001);
        assert_eq!(live.narrative.clues[0].building_id, live.narrative.home_inn_id);
        assert_ne!(live.narrative.mastermind_id, live.narrative.accomplice_id);

        // 2. Inspecting the Room 1 Patron's Letter advances to Act II
        let letter_msg = live.inspect_clue_for_player(pid, 9001, &s).unwrap();
        assert!(letter_msg.contains(&live.narrative.patron_name));
        assert_eq!(live.narrative.current_act(), 2);

        // 3. Act II locked folio requires 1 solved case or 25 Writ
        assert!(live.inspect_clue_for_player(pid, 9002, &s).is_err());

        // 4. Solving a routine case automatically unlocks Conspiracy Thread #1 AND opens Act II folio!
        let case0 = live.mysteries.cases[0].clone();
        let _ = live.inspect_clue_for_player(pid, case0.clues[0].id, &s).unwrap();
        let msg = live
            .file_accusation_for_player(pid, case0.id, case0.culprit_id, &case0.motive_category, &c, &mut s)
            .unwrap();
        assert!(msg.contains("Case Solved"), "Routine accusation should succeed: {msg}");
        assert!(live.narrative.threads[0].unlocked, "Solving Case #1 must unlock Conspiracy Thread #1");
        assert!(live.narrative.can_attempt_reckoning(), "With Letter + Thread #1 (2 leads), reckoning unlocks");

        // Now Act II clue #9002 is accessible!
        let a2_msg = live.inspect_clue_for_player(pid, 9002, &s).unwrap();
        assert!(!a2_msg.is_empty());

        // Inspecting Signet Cache (#9004) auto-pins both Mastermind & Accomplice into Notebook!
        let _ = live.inspect_clue_for_player(pid, 9004, &s).unwrap();
        let mm_id = live.narrative.mastermind_id;
        let ac_id = live.narrative.accomplice_id;
        assert!(live.politics.notebooks.get("Wayfarer").unwrap().citizens.contains_key(&mm_id));
        assert!(live.politics.notebooks.get("Wayfarer").unwrap().citizens.contains_key(&ac_id));

        // 5. Wrong Mastermind rejected with contempt fine; Right Mastermind + Accomplice + Plot resolves with Flawless Victory!
        let wrong_id = s.living_ids.iter().copied().find(|&id| id != mm_id).unwrap();
        let arch_key = live.narrative.archetype.key().to_string();
        let (bad_ok, _) = live
            .resolve_conspiracy_for_player(pid, wrong_id, Some(ac_id), &arch_key, "expose", &c, &mut s)
            .unwrap();
        assert!(!bad_ok);
        assert!(live.narrative.resolution.is_none());

        let (win_ok, win_msg) = live
            .resolve_conspiracy_for_player(pid, mm_id, Some(ac_id), &arch_key, "expose", &c, &mut s)
            .unwrap();
        assert!(win_ok, "Expected Grand Reckoning victory: {win_msg}");
        let res = live.narrative.resolution.as_ref().unwrap();
        assert!(res.flawless_deduction);
        assert_eq!(res.ending, NarrativeEnding::ExposeCouncil);
        assert_eq!(live.mysteries.wayfarers.get("Wayfarer").unwrap().writ_standing, 100);

        // 6. NAR1 binary snapshot roundtrip preserves unlocked clues, threads, and resolution!
        let mut w = BinWriter::new();
        live.narrative.write_binary(&mut w);
        let bytes = w.into_bytes();
        let mut br = BinReader::new(&bytes).unwrap();
        let cur_abs = abs_day(live.year, live.day_of_year);
        let _ = cur_abs;
        let mut copy = GrandNarrative::init(&c, Some(&r), &s, &live.politics, live.year, &mut Rng::from_seed(9));
        copy.read_binary_into(&mut br).unwrap();
        assert!(copy.clues[0].discovered_by.contains(&"Wayfarer".to_string()));
        assert!(copy.threads[0].unlocked);
        assert!(copy.resolution.is_some());
        assert_eq!(copy.resolution.as_ref().unwrap().ending, NarrativeEnding::ExposeCouncil);
    }
}
