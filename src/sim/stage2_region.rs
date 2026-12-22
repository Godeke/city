use crate::sim::stage1_planet::{
    Planet, vec_add, vec_cross, vec_dot, vec_len, vec_norm, vec_scale,
};
use crate::util::json::{Json, f32_round};
use crate::util::noise::Noise3D;
use crate::util::rng::Rng;

pub const REGION_SIZE: usize = 72; // 72x72 = 5,184 regional tiles (~280km x 280km)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchMotif {
    StoneKeep,
    TimberHall,
    TerracedClay,
    CoastalArcade,
}

impl ArchMotif {
    pub fn as_str(self) -> &'static str {
        match self {
            ArchMotif::StoneKeep => "Stone Keep",
            ArchMotif::TimberHall => "Timber Hall",
            ArchMotif::TerracedClay => "Terraced Brick",
            ArchMotif::CoastalArcade => "Coastal Arcade",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DistantPolity {
    pub id: usize,
    pub name: String,
    pub region_name: String,
    pub cell_id: usize,
    pub ethos: String,
    pub export_good: String,
    pub legend: String,
    pub recent_news: String,
}

#[derive(Clone, Debug)]
pub struct Culture {
    pub id: usize,
    pub name: String,
    pub color: [u8; 3],
    pub motif: ArchMotif,
    pub ethos: String,
    pub patron_myth: String,
    pub syllables_a: Vec<&'static str>,
    pub syllables_b: Vec<&'static str>,
    pub alive: bool,
    pub founded_year: u32,
    pub fallen_year: Option<u32>,
    pub treasury: f32,
    pub military: f32,
}

impl Culture {
    pub fn gen_place_name(&self, rng: &mut Rng) -> String {
        let a = rng.choose(&self.syllables_a).unwrap_or(&"Ald");
        let b = rng.choose(&self.syllables_b).unwrap_or(&"en");
        if rng.chance(0.45) {
            const SUF: &[&str] = &["haven", "ford", "hold", "wick", "stead", "port", "mire", "burg", "gate", "crest"];
            format!("{}{}{}", a, b, rng.choose(SUF).unwrap())
        } else {
            format!("{}{}", a, b)
        }
    }

    pub fn gen_given_name(&self, rng: &mut Rng) -> String {
        let a = rng.choose(&self.syllables_a).unwrap_or(&"Al");
        let b = rng.choose(&self.syllables_b).unwrap_or(&"en");
        format!("{a}{b}")
    }

    pub fn gen_surname(&self, rng: &mut Rng) -> String {
        let a = rng.choose(&self.syllables_a).unwrap_or(&"Cor");
        const END: &[&str] = &["son", "ward", "mere", "thorne", "vale", "wright", "brook", "smith", "crest", "well", "holm", "fell"];
        format!("{}{}", a, rng.choose(END).unwrap())
    }
}

#[derive(Clone, Debug)]
pub struct RegionalSettlement {
    pub id: usize,
    pub name: String,
    pub x: usize,
    pub y: usize,
    pub culture_id: usize,
    pub original_culture_id: usize,
    pub founded_year: u32,
    pub ruined_year: Option<u32>,
    pub population: u32,
    pub prosperity: f32,
    pub fortifications: u8, // 0..3
    pub rebuild_count: u8,
    pub is_coastal: bool,
    pub on_river: bool,
    pub primary_export: String,
    pub eras_survived: Vec<String>,
    pub monuments: Vec<String>,
    pub history_score: f32,
}

#[derive(Clone, Debug)]
pub struct HistoricalEvent {
    pub id: usize,
    pub year: u32,
    pub era: String,
    pub kind: String,
    pub culture_id: Option<usize>,
    pub settlement_id: Option<usize>,
    pub title: String,
    pub description: String,
    pub notable_figure: Option<String>,
}

#[derive(Clone, Debug)]
pub struct TradeRoute {
    pub from_id: usize,
    pub to_id: usize,
    pub goods: String,
}

#[derive(Clone, Debug)]
pub struct RegionTile {
    pub elevation: f32, // <=0 sea, >0 land up to 1.0
    pub moisture: f32,
    pub temperature_c: f32,
    pub river_flow: f32, // >0.18 visible river
    pub fertility: f32,
    pub timber: f32,
    pub ore: f32,
    pub stone: f32,
    pub salt: f32,
    pub owner_culture: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct RegionHistory {
    pub seed: u64,
    pub candidate_index: usize,
    pub name: String,
    pub size: usize,
    pub current_year: u32,
    pub tiles: Vec<RegionTile>,
    pub distant_polities: Vec<DistantPolity>,
    pub cultures: Vec<Culture>,
    pub settlements: Vec<RegionalSettlement>,
    pub routes: Vec<TradeRoute>,
    pub events: Vec<HistoricalEvent>,
    pub flagship_settlement_id: usize,
}

const SYLLABLE_SETS: &[(&[&str], &[&str])] = &[
    (&["Ald", "Bram", "Cor", "Dun", "Ed", "Fen", "Gar", "Hal", "Mar", "Os", "Row", "Wyn"], &["en", "ric", "a", "in", "or", "is", "el", "un", "eth", "ar"]),
    (&["Ael", "Bel", "Cae", "Dor", "Ery", "Fael", "Ior", "Lyr", "Nym", "Syr", "Thal", "Val"], &["ia", "os", "on", "ea", "ir", "an", "ys", "en", "or", "al"]),
    (&["Krag", "Tor", "Bjor", "Skal", "Ulf", "Varn", "Grim", "Hald", "Rik", "Sten", "Drak", "Jor"], &["ar", "un", "ek", "in", "ol", "as", "ur", "en", "ik", "om"]),
    (&["Zan", "Qar", "Mir", "Sah", "Tal", "Kesh", "Nar", "Oma", "Rha", "Sel", "Vesh", "Yas"], &["ir", "a", "em", "ul", "an", "is", "or", "eh", "al", "ud"]),
    (&["Pel", "Cal", "Ver", "Luc", "Mar", "Sil", "Ter", "Ocr", "Sav", "Fior", "Brin", "Cev"], &["io", "ia", "en", "us", "el", "a", "or", "is", "an", "o"]),
    (&["Oka", "Sui", "Ren", "Kai", "Tan", "Mei", "Hao", "Lin", "Yue", "Zen", "Shi", "Bao"], &["an", "ei", "in", "ao", "un", "en", "ai", "ou", "ia", "on"]),
];

const CULTURE_COLORS: &[[u8; 3]] = &[
    [214, 158, 66],
    [94, 162, 212],
    [194, 92, 82],
    [110, 178, 120],
    [168, 118, 194],
    [214, 126, 78],
];

const ETHOS_LIST: &[&str] = &[
    "River-Guild Pragmatists",
    "Stone-Wall Traditionalists",
    "Maritime Wayfarers",
    "Scholarly Chroniclers",
    "Iron-Forge Craftsmen",
    "Agrarian Hearth-Keepers",
];

const MYTHS_LIST: &[&str] = &[
    "The Tide-Mother who parted the ancient sea",
    "The Ash-Crowned Smith beneath the ridge",
    "The Lantern-Bearer of the First Crossing",
    "The Twin Rivers born of a fallen star",
    "The Silent Warden who raised the first stones",
    "The Verdant Loom that weaves the seasons",
];

const EXOTIC_GOODS: &[&str] = &[
    "Indigo Silk", "Saffron Spice", "Ambergris Oil", "Obsidian Mirrors",
    "Cedar Resin", "Star-Glass Beads", "Red Copper Ingots", "Spiced Wine",
];

fn era_for_year(year: u32) -> &'static str {
    if year < 180 {
        "Age of Founding"
    } else if year < 420 {
        "Age of Banners"
    } else if year < 640 {
        "Age of Iron & Guilds"
    } else {
        "Age of Chronicles"
    }
}

impl RegionHistory {
    pub fn generate(planet: &Planet, candidate_index: usize) -> Self {
        let cand_idx = candidate_index.min(planet.candidates.len().saturating_sub(1));
        let cand = &planet.candidates[cand_idx];
        let seed = planet.seed ^ 0x2000_0000 ^ ((cand_idx as u64) << 16);
        let mut rng = Rng::from_seed(seed);
        let noise_hi = Noise3D::new(seed ^ 0x77aa_3311);
        let noise_res = Noise3D::new(seed ^ 0x99cc_5522);

        // 1. Generate Coarse Global Polities on other habitable cradles of the planet
        let mut distant_polities = Vec::new();
        for (i, other) in planet.candidates.iter().enumerate() {
            if i == cand_idx {
                continue;
            }
            let set = SYLLABLE_SETS[(i + 1) % SYLLABLE_SETS.len()];
            let pname = format!(
                "{}{} {}",
                rng.choose(set.0).unwrap(),
                rng.choose(set.1).unwrap(),
                rng.choose(&["Dominion", "League", "Principality", "Commonwealth", "Satrapy", "Confederacy"]).unwrap()
            );
            let ethos = ETHOS_LIST[(i + rng.range_usize(0, 3)) % ETHOS_LIST.len()].to_string();
            let export_good = EXOTIC_GOODS[(i + rng.range_usize(0, 4)) % EXOTIC_GOODS.len()].to_string();
            let legend = format!(
                "Tales speak of {}, where {} guard vaults of {}.",
                other.name, ethos.to_lowercase(), export_good.to_lowercase()
            );
            let news_templates = [
                format!("Caravans report a bumper harvest and a new guild charter in {pname}."),
                format!("A succession dispute in {pname} has driven up the price of {export_good}."),
                format!("Scholars from {pname} recently traded star-charts along the coastal sea-lanes."),
                format!("Winter storms battered the outer ports of {pname}, delaying shipments of {export_good}."),
            ];
            let recent_news = rng.choose(&news_templates).unwrap().clone();
            distant_polities.push(DistantPolity {
                id: distant_polities.len(),
                name: pname,
                region_name: other.name.clone(),
                cell_id: other.cell_id,
                ethos,
                export_good,
                legend,
                recent_news,
            });
        }

        // 2. Project candidate planetary patch onto a high-res 72x72 regional grid
        let center_cell = &planet.cells[cand.cell_id];
        let cpos = center_cell.pos;
        let mut east = [-cpos[2], 0.0, cpos[0]];
        if vec_len(east) < 1e-4 {
            east = [1.0, 0.0, 0.0];
        } else {
            east = vec_norm(east);
        }
        let north = vec_norm(vec_cross(cpos, east));

        // Gather local planet cells within angular radius ~0.42 rad for fast IDW interpolation
        let local_cells: Vec<usize> = planet
            .cells
            .iter()
            .filter(|c| vec_dot(c.pos, cpos) > 0.88)
            .map(|c| c.id)
            .collect();

        let size = REGION_SIZE;
        let span = 0.24f32; // radians across region (~1,500 km? ~300-500km scale feeling)
        let mut tiles = Vec::with_capacity(size * size);

        for y in 0..size {
            for x in 0..size {
                let u = ((x as f32 / (size - 1) as f32) - 0.5) * span;
                let v = ((y as f32 / (size - 1) as f32) - 0.5) * span;
                let sp = vec_norm(vec_add(
                    cpos,
                    vec_add(vec_scale(east, u), vec_scale(north, v)),
                ));

                // Inverse-distance-weighted sample of nearest planetary cells
                let mut w_sum = 0.0f32;
                let mut elev_acc = 0.0f32;
                let mut moist_acc = 0.0f32;
                let mut temp_acc = 0.0f32;
                let mut min_acc = 0.0f32;
                for &cid in &local_cells {
                    let pc = &planet.cells[cid];
                    let d2 = (1.0 - vec_dot(sp, pc.pos)).max(1e-6);
                    let w = 1.0 / (d2 * d2);
                    w_sum += w;
                    elev_acc += pc.elevation * w;
                    moist_acc += pc.moisture * w;
                    temp_acc += pc.temperature_c * w;
                    min_acc += pc.mineral_richness * w;
                }
                let base_e = elev_acc / w_sum;
                let base_m = moist_acc / w_sum;
                let base_t = temp_acc / w_sum;
                let _base_min = min_acc / w_sum;

                // High-res terrain detail
                let nx = x as f32 * 0.075;
                let ny = y as f32 * 0.075;
                let detail = noise_hi.fbm(nx, ny, 1.3, 4, 2.05, 0.5) * 0.14;
                let ridge = noise_hi.ridged(nx * 0.8, ny * 0.8, 3.7, 3) * 0.12;
                let elev = (base_e + detail + if base_e > 0.22 { ridge } else { 0.0 }).clamp(-0.6, 1.0);
                let temp = base_t - (elev.max(0.0) - base_e.max(0.0)) * 22.0;
                let moist = (base_m + noise_res.fbm(nx * 0.6, ny * 0.6, 2.1, 2, 2.0, 0.5) * 0.12).clamp(0.05, 1.0);

                tiles.push(RegionTile {
                    elevation: elev,
                    moisture: moist,
                    temperature_c: temp,
                    river_flow: 0.0,
                    fertility: 0.0,
                    timber: 0.0,
                    ore: 0.0,
                    stone: 0.0,
                    salt: 0.0,
                    owner_culture: None,
                });
            }
        }

        // Ensure at least a rich land basin exists (if planet cell was mostly coastal)
        let land_tiles = tiles.iter().filter(|t| t.elevation > 0.0).count();
        if land_tiles < (size * size) / 3 {
            for t in &mut tiles {
                t.elevation = (t.elevation + 0.18).clamp(-0.5, 1.0);
            }
        }

        // 3. Regional Hydrology: D8 downhill flow accumulation for realistic rivers
        let mut order: Vec<usize> = (0..size * size).collect();
        order.sort_by(|&a, &b| tiles[b].elevation.total_cmp(&tiles[a].elevation));
        let mut flow = vec![0.0f32; size * size];
        for i in 0..size * size {
            if tiles[i].elevation > 0.0 {
                flow[i] = 0.25 + tiles[i].moisture * 0.75;
            }
        }
        let dirs: [(isize, isize); 8] = [
            (-1, 0), (1, 0), (0, -1), (0, 1),
            (-1, -1), (1, -1), (-1, 1), (1, 1),
        ];
        for &idx in &order {
            if tiles[idx].elevation <= 0.0 {
                continue;
            }
            let x = (idx % size) as isize;
            let y = (idx / size) as isize;
            let mut best_nb = None;
            let mut best_e = tiles[idx].elevation;
            for (dx, dy) in dirs {
                let nx = x + dx;
                let ny = y + dy;
                if nx >= 0 && nx < size as isize && ny >= 0 && ny < size as isize {
                    let nidx = (ny as usize) * size + (nx as usize);
                    if tiles[nidx].elevation < best_e {
                        best_e = tiles[nidx].elevation;
                        best_nb = Some(nidx);
                    }
                }
            }
            if let Some(nb) = best_nb {
                flow[nb] += flow[idx];
            }
        }
        let max_flow = flow.iter().copied().fold(1.0f32, f32::max);
        for i in 0..size * size {
            if tiles[i].elevation > 0.0 {
                // Log-scaled river flow so main stems and tributaries both show cleanly
                let norm = (flow[i].ln_1p() / max_flow.ln_1p()).clamp(0.0, 1.0);
                tiles[i].river_flow = if flow[i] > 14.0 { norm } else { 0.0 };
                // Carve subtle river valleys
                if tiles[i].river_flow > 0.25 {
                    tiles[i].elevation = (tiles[i].elevation - tiles[i].river_flow * 0.03).max(0.015);
                }
            }
        }

        // 4. Compute Regional Resource Layers (fertility, timber, ore, stone, salt)
        for y in 0..size {
            for x in 0..size {
                let idx = y * size + x;
                let e = tiles[idx].elevation;
                if e <= 0.0 {
                    continue;
                }
                let nx = x as f32 * 0.11;
                let ny = y as f32 * 0.11;
                let n1 = (noise_res.fbm(nx, ny, 4.2, 3, 2.0, 0.5) + 1.0) * 0.5;
                let n2 = (noise_res.fbm(nx * 1.4, ny * 1.4, 9.1, 3, 2.0, 0.5) + 1.0) * 0.5;

                // Check nearby river or coast
                let mut near_river = tiles[idx].river_flow > 0.2;
                let mut near_coast = false;
                for dy in -2isize..=2 {
                    for dx in -2isize..=2 {
                        let px = x as isize + dx;
                        let py = y as isize + dy;
                        if px >= 0 && px < size as isize && py >= 0 && py < size as isize {
                            let ni = (py as usize) * size + (px as usize);
                            if tiles[ni].river_flow > 0.25 {
                                near_river = true;
                            }
                            if tiles[ni].elevation <= 0.0 {
                                near_coast = true;
                            }
                        }
                    }
                }

                let river_boost = if near_river { 0.35 } else { 0.0 };
                let temp_ok = (1.0 - ((tiles[idx].temperature_c - 15.0).abs() / 22.0)).clamp(0.0, 1.0);
                let low_ok = (1.0 - (e / 0.55)).clamp(0.0, 1.0);
                tiles[idx].fertility = (temp_ok * 0.45 + tiles[idx].moisture * 0.30 + low_ok * 0.25 + river_boost).clamp(0.0, 1.0);
                tiles[idx].timber = (tiles[idx].moisture * 0.6 + n1 * 0.4 - (e - 0.5).max(0.0)).clamp(0.0, 1.0);
                tiles[idx].stone = ((e * 1.4) + n2 * 0.35).clamp(0.0, 1.0);
                tiles[idx].ore = ((e * 1.1) * 0.55 + cand.mineral_richness * 0.35 + n2 * 0.35 - 0.15).clamp(0.0, 1.0);
                tiles[idx].salt = if near_coast || tiles[idx].moisture < 0.32 {
                    (0.35 + n1 * 0.55).clamp(0.0, 1.0)
                } else {
                    (n1 * 0.25).clamp(0.0, 1.0)
                };
            }
        }

        // 5. Seed 5 Founding Cultures & Settlements in prime niches
        let motifs = [
            ArchMotif::StoneKeep,
            ArchMotif::TimberHall,
            ArchMotif::TerracedClay,
            ArchMotif::CoastalArcade,
        ];
        let mut cultures = Vec::new();
        let mut settlements: Vec<RegionalSettlement> = Vec::new();
        let mut events: Vec<HistoricalEvent> = Vec::new();

        // Score every land tile as a settlement site
        let mut site_candidates: Vec<(usize, usize, f32, bool, bool)> = Vec::new();
        for y in 6..size - 6 {
            for x in 6..size - 6 {
                let idx = y * size + x;
                let t = &tiles[idx];
                if t.elevation <= 0.02 || t.elevation > 0.48 {
                    continue;
                }
                let mut coastal = false;
                let mut river = t.river_flow > 0.22;
                for (dx, dy) in dirs {
                    let ni = ((y as isize + dy) as usize) * size + ((x as isize + dx) as usize);
                    if tiles[ni].elevation <= 0.0 {
                        coastal = true;
                    }
                    if tiles[ni].river_flow > 0.22 {
                        river = true;
                    }
                }
                let score = t.fertility * 0.40
                    + t.timber * 0.18
                    + t.ore * 0.16
                    + t.stone * 0.12
                    + if river { 0.22 } else { 0.0 }
                    + if coastal { 0.18 } else { 0.0 };
                site_candidates.push((x, y, score, coastal, river));
            }
        }
        site_candidates.sort_by(|a, b| b.2.total_cmp(&a.2));

        let num_founding = 5usize;
        for c_idx in 0..num_founding {
            let set = SYLLABLE_SETS[c_idx % SYLLABLE_SETS.len()];
            let cname = format!(
                "House {}",
                format!("{}{}", rng.choose(set.0).unwrap(), rng.choose(set.1).unwrap())
            );
            let culture = Culture {
                id: c_idx,
                name: cname.clone(),
                color: CULTURE_COLORS[c_idx % CULTURE_COLORS.len()],
                motif: motifs[c_idx % motifs.len()],
                ethos: ETHOS_LIST[c_idx % ETHOS_LIST.len()].to_string(),
                patron_myth: MYTHS_LIST[c_idx % MYTHS_LIST.len()].to_string(),
                syllables_a: set.0.to_vec(),
                syllables_b: set.1.to_vec(),
                alive: true,
                founded_year: rng.range_i32(1, 35) as u32,
                fallen_year: None,
                treasury: 100.0,
                military: 50.0,
            };

            // Pick best spaced site
            let chosen = site_candidates.iter().find(|&&(sx, sy, _, _, _)| {
                settlements.iter().all(|s| {
                    let dx = sx as isize - s.x as isize;
                    let dy = sy as isize - s.y as isize;
                    dx * dx + dy * dy > 160
                })
            });
            if let Some(&(sx, sy, _, coastal, river)) = chosen {
                let t = &tiles[sy * size + sx];
                let export = primary_export_for_tile(t, coastal);
                let sname = culture.gen_place_name(&mut rng);
                let founder = format!(
                    "{} {}",
                    culture.gen_given_name(&mut rng),
                    culture.gen_surname(&mut rng)
                );
                let sid = settlements.len();
                let fy = culture.founded_year;
                settlements.push(RegionalSettlement {
                    id: sid,
                    name: sname.clone(),
                    x: sx,
                    y: sy,
                    culture_id: c_idx,
                    original_culture_id: c_idx,
                    founded_year: fy,
                    ruined_year: None,
                    population: rng.range_i32(140, 260) as u32,
                    prosperity: 0.45,
                    fortifications: 0,
                    rebuild_count: 0,
                    is_coastal: coastal,
                    on_river: river,
                    primary_export: export.to_string(),
                    eras_survived: vec![format!("Founded by {cname} (Year {fy})")],
                    monuments: vec![format!("Founder's Cairn of {founder}")],
                    history_score: 1.0,
                });
                events.push(HistoricalEvent {
                    id: events.len(),
                    year: fy,
                    era: era_for_year(fy).to_string(),
                    kind: "Founding".into(),
                    culture_id: Some(c_idx),
                    settlement_id: Some(sid),
                    title: format!("Founding of {sname}"),
                    description: format!(
                        "{founder} of {cname} established {sname}, drawn by abundant {} and {}.",
                        export.to_lowercase(),
                        if river { "fresh river waters" } else if coastal { "a sheltered harbor" } else { "defensible uplands" }
                    ),
                    notable_figure: Some(founder),
                });
            }
            cultures.push(culture);
        }

        // 6. Simulate 800 Years of Regional Civilization (rise, trade, wars, calamities, collapses)
        let current_year = 800u32;
        for year in (40..=current_year).step_by(10) {
            let era = era_for_year(year);

            // Economic growth & resource extraction per active settlement
            for s in &mut settlements {
                if s.ruined_year.is_some() {
                    continue;
                }
                let t = &tiles[s.y * size + s.x];
                let yield_rate = 0.65 + t.fertility * 0.7 + if s.on_river { 0.25 } else { 0.0 } + if s.is_coastal { 0.20 } else { 0.0 };
                let growth = ((s.population as f32) * 0.022 * yield_rate * rng.range_f32(0.7, 1.35)) as i32;
                s.population = ((s.population as i32 + growth).clamp(80, 9500)) as u32;
                s.prosperity = (s.prosperity + 0.015 * yield_rate + rng.range_f32(-0.02, 0.03)).clamp(0.15, 1.0);
                let c = &mut cultures[s.culture_id];
                c.treasury += (s.population as f32) * 0.03 * s.prosperity;
                c.military = (c.military + (s.population as f32) * 0.008).min(800.0);
            }

            // Daughter settlement expansion (up to 12 total settlements across the region)
            if settlements.len() < 12 && year < 620 && rng.chance(0.28) {
                let alive_sids: Vec<usize> = settlements
                    .iter()
                    .filter(|s| s.ruined_year.is_none() && s.population > 350)
                    .map(|s| s.id)
                    .collect();
                if let Some(&parent_id) = rng.choose(&alive_sids) {
                    let cid = settlements[parent_id].culture_id;
                    let parent_name = settlements[parent_id].name.clone();
                    if let Some(&(sx, sy, _, coastal, river)) = site_candidates.iter().find(|&&(sx, sy, _, _, _)| {
                        settlements.iter().all(|s| {
                            let dx = sx as isize - s.x as isize;
                            let dy = sy as isize - s.y as isize;
                            dx * dx + dy * dy > 105
                        })
                    }) {
                        let t = &tiles[sy * size + sx];
                        let export = primary_export_for_tile(t, coastal);
                        let sname = cultures[cid].gen_place_name(&mut rng);
                        let leader = format!(
                            "{} {}",
                            cultures[cid].gen_given_name(&mut rng),
                            cultures[cid].gen_surname(&mut rng)
                        );
                        let sid = settlements.len();
                        settlements.push(RegionalSettlement {
                            id: sid,
                            name: sname.clone(),
                            x: sx,
                            y: sy,
                            culture_id: cid,
                            original_culture_id: cid,
                            founded_year: year,
                            ruined_year: None,
                            population: rng.range_i32(120, 220) as u32,
                            prosperity: 0.42,
                            fortifications: 0,
                            rebuild_count: 0,
                            is_coastal: coastal,
                            on_river: river,
                            primary_export: export.to_string(),
                            eras_survived: vec![format!("Chartered from {parent_name} (Year {year})")],
                            monuments: Vec::new(),
                            history_score: 0.6,
                        });
                        events.push(HistoricalEvent {
                            id: events.len(),
                            year,
                            era: era.to_string(),
                            kind: "Expansion".into(),
                            culture_id: Some(cid),
                            settlement_id: Some(sid),
                            title: format!("Charter of {sname}"),
                            description: format!(
                                "Pioneers from {parent_name} led by {leader} founded {sname} to harvest local {}.",
                                export.to_lowercase()
                            ),
                            notable_figure: Some(leader),
                        });
                    }
                }
            }

            // Historical drama: Wars / Conquests, Golden Ages, Calamities, Distant Contact
            let roll = rng.next_f32();
            let active: Vec<usize> = settlements
                .iter()
                .filter(|s| s.ruined_year.is_none())
                .map(|s| s.id)
                .collect();

            if active.len() >= 2 && roll < 0.24 {
                // Border War & Siege between two different cultures
                let a_id = *rng.choose(&active).unwrap();
                let other_c: Vec<usize> = active
                    .iter()
                    .copied()
                    .filter(|&id| settlements[id].culture_id != settlements[a_id].culture_id)
                    .collect();
                if let Some(&b_id) = rng.choose(&other_c) {
                    let ca = settlements[a_id].culture_id;
                    let cb = settlements[b_id].culture_id;
                    let power_a = cultures[ca].military * rng.range_f32(0.75, 1.35);
                    let power_b = (cultures[cb].military + settlements[b_id].fortifications as f32 * 45.0)
                        * rng.range_f32(0.75, 1.35);
                    let hero = format!(
                        "{} {}",
                        cultures[ca].gen_given_name(&mut rng),
                        cultures[ca].gen_surname(&mut rng)
                    );
                    let target_name = settlements[b_id].name.clone();
                    let atk_name = cultures[ca].name.clone();
                    let def_name = cultures[cb].name.clone();

                    if power_a > power_b * 1.12 {
                        // Conquest!
                        settlements[b_id].culture_id = ca;
                        settlements[b_id].population = (settlements[b_id].population * 78) / 100;
                        settlements[b_id].rebuild_count = settlements[b_id].rebuild_count.saturating_add(1);
                        settlements[b_id].fortifications = (settlements[b_id].fortifications + 1).min(3);
                        settlements[b_id]
                            .eras_survived
                            .push(format!("Conquered by {atk_name} in Year {year}"));
                        settlements[b_id]
                            .monuments
                            .push(format!("Arch of {hero} (Year {year})"));
                        settlements[b_id].history_score += 1.4;
                        cultures[ca].military *= 0.82;
                        cultures[cb].military *= 0.65;

                        events.push(HistoricalEvent {
                            id: events.len(),
                            year,
                            era: era.to_string(),
                            kind: "Conquest".into(),
                            culture_id: Some(ca),
                            settlement_id: Some(b_id),
                            title: format!("Siege and Fall of {target_name}"),
                            description: format!(
                                "Forces of {atk_name} under Commander {hero} breached {target_name}, wresting it from {def_name}. Stone ramparts were rebuilt over the old timber wards."
                            ),
                            notable_figure: Some(hero),
                        });
                    } else {
                        // Repelled siege — fortifies city legend!
                        let defender = format!(
                            "{} {}",
                            cultures[cb].gen_given_name(&mut rng),
                            cultures[cb].gen_surname(&mut rng)
                        );
                        settlements[b_id].fortifications = (settlements[b_id].fortifications + 1).min(3);
                        settlements[b_id]
                            .monuments
                            .push(format!("Shield-Wall of {defender} (Year {year})"));
                        settlements[b_id].history_score += 1.1;
                        cultures[ca].military *= 0.72;
                        events.push(HistoricalEvent {
                            id: events.len(),
                            year,
                            era: era.to_string(),
                            kind: "War".into(),
                            culture_id: Some(cb),
                            settlement_id: Some(b_id),
                            title: format!("Defense of {target_name}"),
                            description: format!(
                                "Warden {defender} rallied the militia of {target_name} to repel an incursion by {atk_name}, strengthening the city walls."
                            ),
                            notable_figure: Some(defender),
                        });
                    }
                }
            } else if !active.is_empty() && roll < 0.44 {
                // Golden Age / Guild Charter / Monument
                let sid = *rng.choose(&active).unwrap();
                let cid = settlements[sid].culture_id;
                let patron = format!(
                    "{} {}",
                    cultures[cid].gen_given_name(&mut rng),
                    cultures[cid].gen_surname(&mut rng)
                );
                let sname = settlements[sid].name.clone();
                let works = [
                    format!("Great Hall of {patron}"),
                    format!("Clocktower of the {} Guild", settlements[sid].primary_export),
                    format!("Grand Archive of {sname}"),
                    format!("Bridge of the {} Crossing", cultures[cid].name),
                ];
                let monument = rng.choose(&works).unwrap().clone();
                settlements[sid].prosperity = (settlements[sid].prosperity + 0.14).min(1.0);
                settlements[sid].monuments.push(format!("{monument} (Year {year})"));
                settlements[sid]
                    .eras_survived
                    .push(format!("Prosperous Guild Era — {monument} (Year {year})"));
                settlements[sid].history_score += 1.25;
                events.push(HistoricalEvent {
                    id: events.len(),
                    year,
                    era: era.to_string(),
                    kind: "GoldenAge".into(),
                    culture_id: Some(cid),
                    settlement_id: Some(sid),
                    title: format!("Dedication of the {monument}"),
                    description: format!(
                        "Backed by surging {} trade, Master {patron} commissioned the {monument} in {sname}, drawing artisans across the region.",
                        settlements[sid].primary_export.to_lowercase()
                    ),
                    notable_figure: Some(patron),
                });
            } else if active.len() > 4 && roll < 0.58 {
                // Calamity: Great Fire, Plague, or Flood (smaller town may collapse to Ruins; major city rebuilds!)
                let sid = *rng.choose(&active).unwrap();
                let cid = settlements[sid].culture_id;
                let sname = settlements[sid].name.clone();
                let disaster = *rng.choose(&["Great Fire", "Red Fever", "Spring Flood", "Long Frost"]).unwrap();

                if settlements[sid].population < 950 && year > 160 && rng.chance(0.55) {
                    // Collapse into historic ruins!
                    settlements[sid].ruined_year = Some(year);
                    settlements[sid].population = 0;
                    settlements[sid]
                        .eras_survived
                        .push(format!("Abandoned after the {disaster} (Year {year})"));
                    events.push(HistoricalEvent {
                        id: events.len(),
                        year,
                        era: era.to_string(),
                        kind: "Collapse".into(),
                        culture_id: Some(cid),
                        settlement_id: Some(sid),
                        title: format!("Abandonment of {sname}"),
                        description: format!(
                            "Devastated by the {disaster}, the survivors of {sname} scattered to neighboring towns, leaving moss-covered ruins."
                        ),
                        notable_figure: None,
                    });
                } else {
                    settlements[sid].population = ((settlements[sid].population * 82) / 100).max(120);
                    settlements[sid].rebuild_count = settlements[sid].rebuild_count.saturating_add(1);
                    settlements[sid]
                        .eras_survived
                        .push(format!("Rebuilt after the {disaster} of Year {year}"));
                    settlements[sid].history_score += 0.9;
                    events.push(HistoricalEvent {
                        id: events.len(),
                        year,
                        era: era.to_string(),
                        kind: "Calamity".into(),
                        culture_id: Some(cid),
                        settlement_id: Some(sid),
                        title: format!("The {disaster} of {sname}"),
                        description: format!(
                            "The {disaster} scarred the old quarters of {sname}, prompting new stone foundations and wider thoroughfares."
                        ),
                        notable_figure: None,
                    });
                }
            } else if !active.is_empty() && !distant_polities.is_empty() && roll < 0.70 {
                // Contact with a distant global polity (so players learn about unvisited lands!)
                let sid = *rng.choose(&active).unwrap();
                let dp = rng.choose(&distant_polities).unwrap().clone();
                let cid = settlements[sid].culture_id;
                let envoy = format!(
                    "{} {}",
                    cultures[cid].gen_given_name(&mut rng),
                    cultures[cid].gen_surname(&mut rng)
                );
                let sname = settlements[sid].name.clone();
                settlements[sid].prosperity = (settlements[sid].prosperity + 0.08).min(1.0);
                settlements[sid].history_score += 0.7;
                events.push(HistoricalEvent {
                    id: events.len(),
                    year,
                    era: era.to_string(),
                    kind: "DistantContact".into(),
                    culture_id: Some(cid),
                    settlement_id: Some(sid),
                    title: format!("Envoy from {}", dp.name),
                    description: format!(
                        "Merchants from the distant {} of {} reached {sname} with {} and chronicles of {}. Broker {envoy} sealed a lasting charter.",
                        dp.name, dp.region_name, dp.export_good.to_lowercase(), dp.region_name
                    ),
                    notable_figure: Some(envoy),
                });
            }

            // Update culture alive status
            for c in &mut cultures {
                let owns_any = settlements
                    .iter()
                    .any(|s| s.ruined_year.is_none() && s.culture_id == c.id);
                if c.alive && !owns_any {
                    c.alive = false;
                    c.fallen_year = Some(year);
                }
            }
        }

        // 7. Paint territorial influence & compute trade routes between surviving cities
        for y in 0..size {
            for x in 0..size {
                let idx = y * size + x;
                if tiles[idx].elevation <= 0.0 {
                    continue;
                }
                let mut best_c = None;
                let mut best_d = 18.0f32;
                for s in &settlements {
                    if s.ruined_year.is_some() {
                        continue;
                    }
                    let d = (((x as f32 - s.x as f32).powi(2) + (y as f32 - s.y as f32).powi(2)).sqrt())
                        / (0.75 + (s.population as f32 / 3000.0).min(0.8));
                    if d < best_d {
                        best_d = d;
                        best_c = Some(s.culture_id);
                    }
                }
                tiles[idx].owner_culture = best_c;
            }
        }

        let alive_ids: Vec<usize> = settlements
            .iter()
            .filter(|s| s.ruined_year.is_none())
            .map(|s| s.id)
            .collect();
        let mut routes = Vec::new();
        for (i, &a) in alive_ids.iter().enumerate() {
            // Connect each city to its 2 nearest surviving neighbors
            let mut dists: Vec<(usize, f32)> = alive_ids
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .map(|(_, &b)| {
                    let dx = settlements[a].x as f32 - settlements[b].x as f32;
                    let dy = settlements[a].y as f32 - settlements[b].y as f32;
                    (b, dx * dx + dy * dy)
                })
                .collect();
            dists.sort_by(|u, v| u.1.total_cmp(&v.1));
            for &(b, _) in dists.iter().take(2) {
                let pair = if a < b { (a, b) } else { (b, a) };
                if !routes.iter().any(|r: &TradeRoute| (r.from_id, r.to_id) == pair) {
                    routes.push(TradeRoute {
                        from_id: pair.0,
                        to_id: pair.1,
                        goods: format!(
                            "{} & {}",
                            settlements[pair.0].primary_export,
                            settlements[pair.1].primary_export
                        ),
                    });
                }
            }
        }

        // 8. Finalize history score & select Flagship City (longest-lived + richest history)
        for s in &mut settlements {
            if s.ruined_year.is_none() {
                let age_bonus = (current_year.saturating_sub(s.founded_year)) as f32 / 250.0;
                let pop_bonus = (s.population as f32 / 1500.0).min(2.5);
                s.history_score += age_bonus + pop_bonus + s.rebuild_count as f32 * 0.65;
            }
        }

        let flagship_settlement_id = settlements
            .iter()
            .filter(|s| s.ruined_year.is_none())
            .max_by(|a, b| a.history_score.total_cmp(&b.history_score))
            .map(|s| s.id)
            .unwrap_or(0);

        RegionHistory {
            seed,
            candidate_index: cand_idx,
            name: cand.name.clone(),
            size,
            current_year,
            tiles,
            distant_polities,
            cultures,
            settlements,
            routes,
            events,
            flagship_settlement_id,
        }
    }

    pub fn to_json(&self) -> Json {
        let mut root = Json::obj();
        root.push_kv("name", Json::str(&self.name));
        root.push_kv("candidate_index", Json::Int(self.candidate_index as i64));
        root.push_kv("size", Json::Int(self.size as i64));
        root.push_kv("current_year", Json::Int(self.current_year as i64));
        root.push_kv("flagship_id", Json::Int(self.flagship_settlement_id as i64));

        let mut elev = Vec::with_capacity(self.tiles.len());
        let mut river = Vec::with_capacity(self.tiles.len());
        let mut fert = Vec::with_capacity(self.tiles.len());
        let mut ore = Vec::with_capacity(self.tiles.len());
        let mut owner = Vec::with_capacity(self.tiles.len());
        for t in &self.tiles {
            elev.push(f32_round(t.elevation, 1000.0));
            river.push(f32_round(t.river_flow, 100.0));
            fert.push(f32_round(t.fertility, 100.0));
            ore.push(f32_round(t.ore, 100.0));
            owner.push(match t.owner_culture {
                Some(c) => Json::Int(c as i64),
                None => Json::Int(-1),
            });
        }
        root.push_kv("elevations", Json::arr(elev));
        root.push_kv("rivers", Json::arr(river));
        root.push_kv("fertility", Json::arr(fert));
        root.push_kv("ore", Json::arr(ore));
        root.push_kv("owners", Json::arr(owner));

        let cultures_j = self.cultures.iter().map(|c| {
            let mut o = Json::obj();
            o.push_kv("id", Json::Int(c.id as i64));
            o.push_kv("name", Json::str(&c.name));
            o.push_kv("color", Json::arr(vec![
                Json::Int(c.color[0] as i64),
                Json::Int(c.color[1] as i64),
                Json::Int(c.color[2] as i64),
            ]));
            o.push_kv("motif", Json::str(c.motif.as_str()));
            o.push_kv("ethos", Json::str(&c.ethos));
            o.push_kv("patron_myth", Json::str(&c.patron_myth));
            o.push_kv("alive", Json::Bool(c.alive));
            o.push_kv("founded_year", Json::Int(c.founded_year as i64));
            o
        }).collect();
        root.push_kv("cultures", Json::arr(cultures_j));

        let settlements_j = self.settlements.iter().map(|s| {
            let mut o = Json::obj();
            o.push_kv("id", Json::Int(s.id as i64));
            o.push_kv("name", Json::str(&s.name));
            o.push_kv("x", Json::Int(s.x as i64));
            o.push_kv("y", Json::Int(s.y as i64));
            o.push_kv("culture_id", Json::Int(s.culture_id as i64));
            o.push_kv("founded_year", Json::Int(s.founded_year as i64));
            o.push_kv("ruined_year", match s.ruined_year {
                Some(y) => Json::Int(y as i64),
                None => Json::Null,
            });
            o.push_kv("population", Json::Int(s.population as i64));
            o.push_kv("fortifications", Json::Int(s.fortifications as i64));
            o.push_kv("rebuild_count", Json::Int(s.rebuild_count as i64));
            o.push_kv("is_coastal", Json::Bool(s.is_coastal));
            o.push_kv("on_river", Json::Bool(s.on_river));
            o.push_kv("primary_export", Json::str(&s.primary_export));
            o.push_kv("history_score", f32_round(s.history_score, 100.0));
            o.push_kv("eras", Json::arr(s.eras_survived.iter().map(|e| Json::str(e)).collect()));
            o.push_kv("monuments", Json::arr(s.monuments.iter().map(|m| Json::str(m)).collect()));
            o
        }).collect();
        root.push_kv("settlements", Json::arr(settlements_j));

        let routes_j = self.routes.iter().map(|r| {
            let mut o = Json::obj();
            o.push_kv("from_id", Json::Int(r.from_id as i64));
            o.push_kv("to_id", Json::Int(r.to_id as i64));
            o.push_kv("goods", Json::str(&r.goods));
            o
        }).collect();
        root.push_kv("routes", Json::arr(routes_j));

        let events_j = self.events.iter().map(|e| {
            let mut o = Json::obj();
            o.push_kv("id", Json::Int(e.id as i64));
            o.push_kv("year", Json::Int(e.year as i64));
            o.push_kv("era", Json::str(&e.era));
            o.push_kv("kind", Json::str(&e.kind));
            o.push_kv("title", Json::str(&e.title));
            o.push_kv("description", Json::str(&e.description));
            if let Some(sid) = e.settlement_id {
                o.push_kv("settlement_id", Json::Int(sid as i64));
            }
            if let Some(ref f) = e.notable_figure {
                o.push_kv("notable_figure", Json::str(f));
            }
            o
        }).collect();
        root.push_kv("events", Json::arr(events_j));

        let distant_j = self.distant_polities.iter().map(|d| {
            let mut o = Json::obj();
            o.push_kv("name", Json::str(&d.name));
            o.push_kv("region_name", Json::str(&d.region_name));
            o.push_kv("ethos", Json::str(&d.ethos));
            o.push_kv("export_good", Json::str(&d.export_good));
            o.push_kv("legend", Json::str(&d.legend));
            o.push_kv("recent_news", Json::str(&d.recent_news));
            o
        }).collect();
        root.push_kv("distant_polities", Json::arr(distant_j));
        root
    }
}

fn primary_export_for_tile(t: &RegionTile, coastal: bool) -> &'static str {
    if t.ore > 0.58 {
        "Ironwork"
    } else if coastal && t.salt > 0.45 {
        "Sea Salt & Fish"
    } else if t.fertility > 0.68 {
        "Grain & Ale"
    } else if t.timber > 0.60 {
        "Timber & Pitch"
    } else if t.stone > 0.58 {
        "Quarried Stone"
    } else {
        "Wool & Cloth"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_history_generates_civilizations_and_flagship() {
        let planet = Planet::generate(4242, 4);
        let reg = RegionHistory::generate(&planet, 0);
        assert_eq!(reg.tiles.len(), REGION_SIZE * REGION_SIZE);
        assert!(reg.settlements.len() >= 4);
        assert!(reg.events.len() >= 15);
        assert!(!reg.distant_polities.is_empty());
        let flagship = &reg.settlements[reg.flagship_settlement_id];
        assert!(flagship.ruined_year.is_none());
        assert!(flagship.population > 100);
    }
}
