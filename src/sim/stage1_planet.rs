use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::cmp::Ordering;

use crate::util::json::{Json, f32_round};
use crate::util::noise::Noise3D;
use crate::util::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biome {
    DeepOcean,
    ShallowOcean,
    SeaIce,
    PolarIce,
    Tundra,
    BorealForest,
    TemperateGrassland,
    TemperateForest,
    TemperateRainforest,
    Steppe,
    Desert,
    Savanna,
    TropicalForest,
    TropicalRainforest,
    Alpine,
    SnowPeak,
}

impl Biome {
    pub fn id(self) -> u8 {
        match self {
            Biome::DeepOcean => 0,
            Biome::ShallowOcean => 1,
            Biome::SeaIce => 2,
            Biome::PolarIce => 3,
            Biome::Tundra => 4,
            Biome::BorealForest => 5,
            Biome::TemperateGrassland => 6,
            Biome::TemperateForest => 7,
            Biome::TemperateRainforest => 8,
            Biome::Steppe => 9,
            Biome::Desert => 10,
            Biome::Savanna => 11,
            Biome::TropicalForest => 12,
            Biome::TropicalRainforest => 13,
            Biome::Alpine => 14,
            Biome::SnowPeak => 15,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Biome::DeepOcean => "Deep Ocean",
            Biome::ShallowOcean => "Coastal Sea",
            Biome::SeaIce => "Sea Ice",
            Biome::PolarIce => "Polar Ice Cap",
            Biome::Tundra => "Tundra",
            Biome::BorealForest => "Boreal Taiga",
            Biome::TemperateGrassland => "Temperate Plains",
            Biome::TemperateForest => "Temperate Forest",
            Biome::TemperateRainforest => "Lush Coastal Forest",
            Biome::Steppe => "Arid Steppe",
            Biome::Desert => "Desert",
            Biome::Savanna => "Savanna",
            Biome::TropicalForest => "Tropical Woodland",
            Biome::TropicalRainforest => "Tropical Rainforest",
            Biome::Alpine => "Alpine Highlands",
            Biome::SnowPeak => "Snowy Peaks",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Plate {
    pub id: usize,
    pub name: String,
    pub is_continental: bool,
    pub center: [f32; 3],
    pub axis: [f32; 3],
    pub angular_speed: f32,
    pub base_elevation: f32,
    pub color: [u8; 3],
}

#[derive(Clone, Debug)]
pub struct PlanetCell {
    pub id: usize,
    pub pos: [f32; 3], // Unit sphere coordinate
    pub lat: f32,      // Radians [-PI/2, PI/2]
    pub lon: f32,      // Radians [-PI, PI]
    pub neighbors: Vec<usize>,
    pub plate_id: usize,
    pub elevation: f32,        // Meters relative to sea level roughly in [-6000, 6000] normalized to [-1, 1]
    pub is_land: bool,
    pub tectonic_stress: f32,  // >0 convergence, <0 divergence
    pub wind: [f32; 3],        // Tangent prevailing wind vector
    pub current: [f32; 3],     // Tangent ocean current vector (zero on land)
    pub current_temp: f32,     // Ocean thermal anomaly (-1 cold .. +1 warm)
    pub temperature_c: f32,    // Mean annual temperature in Celsius
    pub moisture: f32,         // 0.0 (bone dry) .. 1.0 (drenched)
    pub mineral_richness: f32, // 0.0 .. 1.0
    pub habitability: f32,     // 0.0 .. 1.0
    pub biome: Biome,
}

#[derive(Clone, Debug)]
pub struct CandidateRegion {
    pub rank: usize,
    pub cell_id: usize,
    pub name: String,
    pub score: f32,
    pub mean_temp_c: f32,
    pub mean_moisture: f32,
    pub coastal_ratio: f32,
    pub mountain_nearby: bool,
    pub mineral_richness: f32,
    pub summary: String,
    pub biome_name: String,
}

#[derive(Clone, Debug)]
pub struct Planet {
    pub seed: u64,
    pub name: String,
    pub subdivisions: u32,
    pub sea_level: f32,
    pub plates: Vec<Plate>,
    pub cells: Vec<PlanetCell>,
    pub triangles: Vec<[u32; 3]>,
    pub candidates: Vec<CandidateRegion>,
}

#[derive(Copy, Clone)]
struct QueueNode {
    cost: f32,
    cell: usize,
    plate: usize,
}

impl PartialEq for QueueNode {
    fn eq(&self, other: &Self) -> bool {
        self.cost.to_bits() == other.cost.to_bits() && self.cell == other.cell
    }
}
impl Eq for QueueNode {}
impl PartialOrd for QueueNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for QueueNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other.cost.total_cmp(&self.cost)
    }
}

pub fn vec_add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn vec_sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn vec_scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn vec_dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn vec_cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn vec_len(a: [f32; 3]) -> f32 {
    vec_dot(a, a).sqrt()
}
pub fn vec_norm(a: [f32; 3]) -> [f32; 3] {
    let l = vec_len(a);
    if l > 1e-6 {
        [a[0] / l, a[1] / l, a[2] / l]
    } else {
        [0.0, 1.0, 0.0]
    }
}
pub fn project_tangent(v: [f32; 3], normal: [f32; 3]) -> [f32; 3] {
    let d = vec_dot(v, normal);
    vec_sub(v, vec_scale(normal, d))
}

fn generate_icosphere(subdivisions: u32) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let t = (1.0f32 + 5.0f32.sqrt()) * 0.5;
    let raw = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ];
    let mut verts: Vec<[f32; 3]> = raw.iter().map(|&v| vec_norm(v)).collect();
    let mut tris: Vec<[u32; 3]> = vec![
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
        [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
        [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];

    for _ in 0..subdivisions {
        let mut mid_cache: HashMap<(u32, u32), u32> = HashMap::new();
        let mut next_tris = Vec::with_capacity(tris.len() * 4);
        let mut get_mid = |a: u32, b: u32, verts: &mut Vec<[f32; 3]>| -> u32 {
            let key = if a < b { (a, b) } else { (b, a) };
            if let Some(&idx) = mid_cache.get(&key) {
                return idx;
            }
            let va = verts[a as usize];
            let vb = verts[b as usize];
            let mid = vec_norm([(va[0] + vb[0]) * 0.5, (va[1] + vb[1]) * 0.5, (va[2] + vb[2]) * 0.5]);
            let idx = verts.len() as u32;
            verts.push(mid);
            mid_cache.insert(key, idx);
            idx
        };

        for [a, b, c] in tris {
            let ab = get_mid(a, b, &mut verts);
            let bc = get_mid(b, c, &mut verts);
            let ca = get_mid(c, a, &mut verts);
            next_tris.push([a, ab, ca]);
            next_tris.push([b, bc, ab]);
            next_tris.push([c, ca, bc]);
            next_tris.push([ab, bc, ca]);
        }
        tris = next_tris;
    }

    (verts, tris)
}

fn gen_world_name(rng: &mut Rng) -> String {
    const PRE: &[&str] = &[
        "Ael", "Vor", "Kael", "Oryn", "Thal", "Syr", "Mar", "Bel", "Cor", "Val", "Ery", "Nym",
        "Sol", "Drak", "Vael", "Ior",
    ];
    const SUF: &[&str] = &[
        "ia", "os", "ara", "en", "und", "or", "is", "ea", "on", "ath", "yr", "uma",
    ];
    format!("{}{}", rng.choose(PRE).unwrap(), rng.choose(SUF).unwrap())
}

fn gen_region_name(rng: &mut Rng, mountain: bool, coastal: bool, temp: f32) -> String {
    const ROOT: &[&str] = &[
        "Alder", "Bram", "Cinder", "Dusk", "Elden", "Fallow", "Gale", "Hearth", "Iron", "Kestrel",
        "Linden", "Marrow", "Nor", "Oaken", "Pel", "Quarry", "Riven", "Sable", "Thorn", "Umbria",
        "Vesper", "Warden", "Yarrow", "Zeph",
    ];
    let suffix = if coastal && temp > 16.0 {
        rng.choose(&["Coast", "Reach", "Bay", "Sands", "Littoral"]).unwrap()
    } else if coastal {
        rng.choose(&["Firth", "Sound", "Shore", "Haven", "March"]).unwrap()
    } else if mountain {
        rng.choose(&["Vale", "Highlands", "Pass", "Basin", "Crags"]).unwrap()
    } else {
        rng.choose(&["Plains", "Heartland", "Weald", "Meadows", "Lowlands"]).unwrap()
    };
    format!("{} {}", rng.choose(ROOT).unwrap(), suffix)
}

impl Planet {
    pub fn generate(seed: u64, subdivisions: u32) -> Self {
        let mut rng = Rng::from_seed(seed ^ 0x9100_0001);
        let noise_elev = Noise3D::new(seed ^ 0x1111_2222);
        let noise_detail = Noise3D::new(seed ^ 0x3333_4444);
        let noise_plate = Noise3D::new(seed ^ 0x5555_6666);

        let name = gen_world_name(&mut rng);
        let (verts, triangles) = generate_icosphere(subdivisions);
        let n_cells = verts.len();

        // Build adjacency list from triangles
        let mut neighbors: Vec<Vec<usize>> = vec![Vec::with_capacity(6); n_cells];
        for &[a, b, c] in &triangles {
            let pairs = [(a as usize, b as usize), (b as usize, c as usize), (c as usize, a as usize)];
            for (u, v) in pairs {
                if !neighbors[u].contains(&v) {
                    neighbors[u].push(v);
                }
                if !neighbors[v].contains(&u) {
                    neighbors[v].push(u);
                }
            }
        }

        // 1. Tectonic plates via farthest-point seeding + noisy growth
        let num_plates = 16usize;
        let mut plate_seeds = Vec::with_capacity(num_plates);
        plate_seeds.push(rng.range_usize(0, n_cells));
        while plate_seeds.len() < num_plates {
            let mut best_cell = 0usize;
            let mut best_dist = -1.0f32;
            for i in 0..n_cells {
                let p = verts[i];
                let mut min_d = f32::MAX;
                for &s in &plate_seeds {
                    let d = 1.0 - vec_dot(p, verts[s]);
                    if d < min_d {
                        min_d = d;
                    }
                }
                // Slight jitter so plates aren't overly regular
                let score = min_d * rng.range_f32(0.85, 1.15);
                if score > best_dist {
                    best_dist = score;
                    best_cell = i;
                }
            }
            plate_seeds.push(best_cell);
        }

        let palette: [[u8; 3]; 16] = [
            [196, 98, 76], [92, 148, 186], [122, 168, 98], [186, 152, 82],
            [144, 108, 172], [78, 164, 154], [202, 126, 94], [108, 130, 178],
            [168, 162, 86], [176, 96, 126], [88, 158, 122], [156, 124, 98],
            [114, 156, 192], [190, 114, 112], [134, 162, 110], [164, 134, 166],
        ];

        let mut plates = Vec::with_capacity(num_plates);
        for (i, &seed_cell) in plate_seeds.iter().enumerate() {
            // ~7 continental plates, ~9 oceanic plates
            let is_continental = i < 7;
            let axis = vec_norm([
                rng.range_f32(-1.0, 1.0),
                rng.range_f32(-1.0, 1.0),
                rng.range_f32(-1.0, 1.0),
            ]);
            let angular_speed = rng.range_f32(0.45, 1.15);
            let base_elevation = if is_continental {
                rng.range_f32(0.10, 0.28)
            } else {
                rng.range_f32(-0.58, -0.26)
            };
            plates.push(Plate {
                id: i,
                name: format!("{} Plate", gen_world_name(&mut rng)),
                is_continental,
                center: verts[seed_cell],
                axis,
                angular_speed,
                base_elevation,
                color: palette[i % palette.len()],
            });
        }

        // Grow plates organically via Dijkstra with noise-warped edge weights
        let mut plate_of = vec![usize::MAX; n_cells];
        let mut best_cost = vec![f32::MAX; n_cells];
        let mut heap = BinaryHeap::new();
        for (pid, &seed_cell) in plate_seeds.iter().enumerate() {
            best_cost[seed_cell] = 0.0;
            heap.push(QueueNode { cost: 0.0, cell: seed_cell, plate: pid });
        }
        while let Some(QueueNode { cost, cell, plate }) = heap.pop() {
            if plate_of[cell] != usize::MAX {
                continue;
            }
            plate_of[cell] = plate;
            let p = verts[cell];
            for &nb in &neighbors[cell] {
                if plate_of[nb] == usize::MAX {
                    let q = verts[nb];
                    let dist = vec_len(vec_sub(p, q));
                    let warp = 1.0 + 0.55 * noise_plate.fbm(q[0] * 3.2, q[1] * 3.2, q[2] * 3.2, 3, 2.0, 0.5);
                    let nc = cost + dist * warp.max(0.25);
                    if nc < best_cost[nb] {
                        best_cost[nb] = nc;
                        heap.push(QueueNode { cost: nc, cell: nb, plate });
                    }
                }
            }
        }

        // 2. Tectonic boundary stress & elevation
        let mut cell_vel = vec![[0.0f32; 3]; n_cells];
        for i in 0..n_cells {
            let pl = &plates[plate_of[i]];
            let v = vec_cross(pl.axis, verts[i]);
            cell_vel[i] = vec_scale(v, pl.angular_speed);
        }

        let mut boundary_stress = vec![0.0f32; n_cells];
        let mut uplift = vec![0.0f32; n_cells];
        let mut mineral_seed = vec![0.0f32; n_cells];

        for i in 0..n_cells {
            let pi = plate_of[i];
            let mut max_conv = 0.0f32;
            let mut min_div = 0.0f32;
            let mut has_boundary = false;
            for &nb in &neighbors[i] {
                let pj = plate_of[nb];
                if pi != pj {
                    has_boundary = true;
                    let dir = vec_norm(vec_sub(verts[nb], verts[i]));
                    let rel = vec_sub(cell_vel[i], cell_vel[nb]);
                    let conv = vec_dot(rel, dir); // positive when pushing into neighbor
                    if conv > max_conv {
                        max_conv = conv;
                    }
                    if conv < min_div {
                        min_div = conv;
                    }
                }
            }
            if has_boundary {
                let net = if max_conv.abs() >= min_div.abs() { max_conv } else { min_div };
                boundary_stress[i] = net.clamp(-1.5, 1.5);
                let cont_i = plates[pi].is_continental;
                if net > 0.12 {
                    // Convergence: mountain building or subduction trench
                    let other_cont = neighbors[i]
                        .iter()
                        .any(|&nb| plate_of[nb] != pi && plates[plate_of[nb]].is_continental);
                    if cont_i && other_cont {
                        uplift[i] = 0.58 * net.min(1.2);
                        mineral_seed[i] = 0.85;
                    } else if cont_i {
                        // Continental margin over subducting ocean plate: coastal Cordillera
                        uplift[i] = 0.44 * net.min(1.2);
                        mineral_seed[i] = 0.95;
                    } else {
                        // Oceanic trench
                        uplift[i] = -0.35 * net.min(1.2);
                        mineral_seed[i] = 0.25;
                    }
                } else if net < -0.12 {
                    // Divergence: rift valley or mid-ocean ridge
                    uplift[i] = if cont_i { -0.22 * (-net).min(1.0) } else { 0.18 * (-net).min(1.0) };
                    mineral_seed[i] = 0.55;
                } else {
                    // Transform fault
                    uplift[i] = 0.08;
                    mineral_seed[i] = 0.45;
                }
            }
        }

        // Smooth & propagate tectonic uplift + mineral richness inward 4 rings
        let mut smooth_uplift = uplift.clone();
        let mut smooth_stress = boundary_stress.clone();
        let mut mineral_richness = mineral_seed.clone();
        for _ in 0..4 {
            let prev_u = smooth_uplift.clone();
            let prev_s = smooth_stress.clone();
            let prev_m = mineral_richness.clone();
            for i in 0..n_cells {
                let mut sum_u = prev_u[i] * 1.4;
                let mut sum_s = prev_s[i] * 1.4;
                let mut sum_m = prev_m[i] * 1.3;
                let mut w = 1.4f32;
                let mut wm = 1.3f32;
                for &nb in &neighbors[i] {
                    sum_u += prev_u[nb] * 0.72;
                    sum_s += prev_s[nb] * 0.72;
                    sum_m += prev_m[nb] * 0.78;
                    w += 0.72;
                    wm += 0.78;
                }
                smooth_uplift[i] = sum_u / w;
                smooth_stress[i] = sum_s / w;
                mineral_richness[i] = (sum_m / wm).clamp(0.0, 1.0);
            }
        }

        // Combine plate base, tectonic uplift, fBm continents, and ridged mountain spines
        let mut elevations = vec![0.0f32; n_cells];
        for i in 0..n_cells {
            let p = verts[i];
            let pl = &plates[plate_of[i]];
            let macro_n = noise_elev.fbm(p[0] * 2.1, p[1] * 2.1, p[2] * 2.1, 4, 2.05, 0.52);
            let micro_n = noise_detail.fbm(p[0] * 6.5, p[1] * 6.5, p[2] * 6.5, 3, 2.1, 0.48);
            let ridge = noise_detail.ridged(p[0] * 4.2, p[1] * 4.2, p[2] * 4.2, 3);
            let mtn_term = if smooth_uplift[i] > 0.05 {
                smooth_uplift[i] * (0.65 + 0.85 * ridge)
            } else {
                smooth_uplift[i]
            };
            elevations[i] = pl.base_elevation + macro_n * 0.34 + micro_n * 0.08 + mtn_term;
            // Add subtle noise to mineral richness
            let m_noise = (noise_plate.sample(p[0] * 5.0, p[1] * 5.0, p[2] * 5.0) + 1.0) * 0.5;
            mineral_richness[i] = (mineral_richness[i] * 0.72 + m_noise * 0.28).clamp(0.0, 1.0);
        }

        // Smooth elevations slightly once so continental shelves are cohesive
        let prev_e = elevations.clone();
        for i in 0..n_cells {
            let mut s = prev_e[i] * 2.5;
            let mut w = 2.5f32;
            for &nb in &neighbors[i] {
                s += prev_e[nb];
                w += 1.0;
            }
            elevations[i] = s / w;
        }

        // Calibrate sea level so ~35% of surface is land
        let mut sorted_e = elevations.clone();
        sorted_e.sort_by(|a, b| a.total_cmp(b));
        let sea_idx = ((n_cells as f32) * 0.65) as usize;
        let sea_level = sorted_e[sea_idx.min(n_cells - 1)];

        // Normalize elevation relative to sea_level into roughly [-1, 1]
        let mut max_above = 0.01f32;
        let mut max_below = 0.01f32;
        for &e in &elevations {
            let rel = e - sea_level;
            if rel > max_above {
                max_above = rel;
            }
            if -rel > max_below {
                max_below = -rel;
            }
        }
        for e in &mut elevations {
            let rel = *e - sea_level;
            *e = if rel >= 0.0 {
                (rel / max_above).clamp(0.0, 1.0)
            } else {
                (rel / max_below).clamp(-1.0, 0.0)
            };
        }

        // 3. Prevailing Wind Belts (Hadley / Ferrel / Polar with Coriolis)
        let mut winds = vec![[0.0f32; 3]; n_cells];
        for i in 0..n_cells {
            let p = verts[i];
            let lat = p[1].clamp(-1.0, 1.0).asin();
            let lat_deg = lat.to_degrees().abs();
            let sign = if lat >= 0.0 { 1.0f32 } else { -1.0f32 };

            // Local East and North unit tangent vectors
            let mut east = [-p[2], 0.0, p[0]];
            if vec_len(east) < 1e-4 {
                east = [1.0, 0.0, 0.0];
            } else {
                east = vec_norm(east);
            }
            let north = vec_norm(vec_cross(p, east)); // wait: cross(east, p) points north? Let's verify:
            // At p=(0,0,1), east=(1,0,0), cross(p, east)=(0,1,0) = North! Yes!
            let (zonal, merid) = if lat_deg < 30.0 {
                // Trade winds: blow West (-east) and toward Equator (-sign * north)
                (-0.85, -0.35 * sign)
            } else if lat_deg < 60.0 {
                // Prevailing Westerlies: blow East (+east) and poleward (+sign * north)
                (0.90, 0.30 * sign)
            } else {
                // Polar Easterlies: blow West (-east) and equatorward (-sign * north)
                (-0.65, -0.30 * sign)
            };
            let w = vec_add(vec_scale(east, zonal), vec_scale(north, merid));
            winds[i] = vec_norm(project_tangent(w, p));
        }

        // 4. Ocean Currents & Ocean Thermal Anomaly
        // Driven by wind stress on oceans, deflected along coastlines so western boundary currents
        // pull equatorial warmth poleward and eastern boundary currents bring polar cold equatorward.
        let mut currents = vec![[0.0f32; 3]; n_cells];
        let mut current_temp = vec![0.0f32; n_cells];

        for i in 0..n_cells {
            if elevations[i] <= 0.0 {
                // Start with wind-driven drift rotated slightly by Ekman/Coriolis
                let p = verts[i];
                let lat = p[1].clamp(-1.0, 1.0).asin();
                let hemi = if lat >= 0.0 { 1.0f32 } else { -1.0f32 };
                let right = vec_cross(winds[i], p); // 90 deg right in NH
                let drift = vec_add(vec_scale(winds[i], 0.85), vec_scale(right, 0.35 * hemi));
                currents[i] = vec_norm(project_tangent(drift, p));
                // Baseline ocean warmth relative to mid-latitudes
                current_temp[i] = (lat.cos() * 2.0 - 1.0) * 0.4;
            }
        }

        // Deflect currents around coasts & propagate ocean gyres + heat transport (10 iterations)
        for _ in 0..10 {
            let prev_c = currents.clone();
            let prev_t = current_temp.clone();
            for i in 0..n_cells {
                if elevations[i] > 0.0 {
                    continue;
                }
                let p = verts[i];
                // Compute repulsion from adjacent land cells so currents run parallel to coasts
                let mut coast_normal = [0.0f32; 3];
                let mut ocean_sum = prev_c[i];
                let mut oc_count = 1.0f32;
                let mut upwind_t = 0.0f32;
                let mut upwind_w = 0.0f32;

                for &nb in &neighbors[i] {
                    let dir = vec_norm(vec_sub(verts[nb], p));
                    if elevations[nb] > 0.0 {
                        coast_normal = vec_add(coast_normal, dir);
                    } else {
                        ocean_sum = vec_add(ocean_sum, vec_scale(prev_c[nb], 0.45));
                        oc_count += 0.45;
                        // Heat transported from upstream ocean cell
                        let inflow = vec_dot(prev_c[nb], vec_scale(dir, -1.0));
                        if inflow > 0.05 {
                            upwind_t += prev_t[nb] * inflow;
                            upwind_w += inflow;
                        }
                    }
                }
                let mut c = vec_scale(ocean_sum, 1.0 / oc_count);
                if vec_len(coast_normal) > 0.01 {
                    let cn = vec_norm(project_tangent(coast_normal, p));
                    let into_coast = vec_dot(c, cn);
                    if into_coast > 0.0 {
                        // Slide along coastline; Coriolis steers poleward on western boundaries
                        c = vec_sub(c, vec_scale(cn, into_coast * 1.15));
                    }
                }
                c = project_tangent(c, p);
                if vec_len(c) > 0.05 {
                    currents[i] = vec_norm(c);
                }

                // Advect ocean heat + relax gently toward latitude equilibrium
                let lat = p[1].clamp(-1.0, 1.0).asin();
                let eq_t = lat.cos() * 2.0 - 1.0; // +1 at equator, -1 at pole
                let advected = if upwind_w > 0.01 {
                    upwind_t / upwind_w
                } else {
                    prev_t[i]
                };
                // Thermal anomaly = how much warmer/cooler than latitude baseline
                let new_abs_t = advected * 0.78 + eq_t * 0.22;
                current_temp[i] = new_abs_t;
            }
        }
        // Convert absolute ocean warmth to thermal anomaly relative to local latitude
        let mut ocean_anomaly = vec![0.0f32; n_cells];
        for i in 0..n_cells {
            if elevations[i] <= 0.0 {
                let lat = verts[i][1].clamp(-1.0, 1.0).asin();
                let eq_t = lat.cos() * 2.0 - 1.0;
                ocean_anomaly[i] = ((current_temp[i] - eq_t) * 2.2).clamp(-1.0, 1.0);
            }
        }

        // 5. Distance to coast & coastal maritime thermal influence
        let mut coast_dist = vec![999u16; n_cells];
        let mut coastal_anom = vec![0.0f32; n_cells];
        let mut q = VecDeque::new();
        for i in 0..n_cells {
            if elevations[i] <= 0.0 {
                coast_dist[i] = 0;
                coastal_anom[i] = ocean_anomaly[i];
                q.push_back(i);
            }
        }
        while let Some(u) = q.pop_front() {
            let nd = coast_dist[u] + 1;
            if nd > 12 {
                continue;
            }
            for &v in &neighbors[u] {
                if coast_dist[v] > nd {
                    coast_dist[v] = nd;
                    coastal_anom[v] = coastal_anom[u] * 0.72;
                    q.push_back(v);
                }
            }
        }

        // 6. Moisture advection & Orographic Rain Shadow (14 iterations)
        let mut moisture = vec![0.0f32; n_cells];
        let mut vapor = vec![0.0f32; n_cells];
        for i in 0..n_cells {
            if elevations[i] <= 0.0 {
                let lat = verts[i][1].clamp(-1.0, 1.0).asin();
                let evap = (0.45 + 0.55 * lat.cos() + 0.20 * ocean_anomaly[i]).clamp(0.15, 1.0);
                vapor[i] = evap;
                moisture[i] = evap;
            }
        }

        for _ in 0..14 {
            let prev_v = vapor.clone();
            let mut next_m = vec![0.0f32; n_cells];
            for i in 0..n_cells {
                if elevations[i] <= 0.0 {
                    let lat = verts[i][1].clamp(-1.0, 1.0).asin();
                    vapor[i] = (0.45 + 0.55 * lat.cos() + 0.20 * ocean_anomaly[i]).clamp(0.15, 1.0);
                    next_m[i] = vapor[i];
                    continue;
                }
                let p = verts[i];
                let mut inflow_v = 0.0f32;
                let mut inflow_w = 0.0f32;
                let mut upwind_elev = 0.0f32;

                for &nb in &neighbors[i] {
                    let dir_from_nb = vec_norm(vec_sub(p, verts[nb]));
                    let align = vec_dot(winds[nb], dir_from_nb);
                    if align > 0.05 {
                        inflow_v += prev_v[nb] * align;
                        upwind_elev += elevations[nb].max(0.0) * align;
                        inflow_w += align;
                    }
                }

                let incoming = if inflow_w > 0.01 {
                    inflow_v / inflow_w
                } else {
                    prev_v[i] * 0.75
                };
                let prev_e_avg = if inflow_w > 0.01 {
                    upwind_elev / inflow_w
                } else {
                    elevations[i]
                };

                // Orographic lift: climbing uphill forces rain out and depletes downwind vapor
                let climb = (elevations[i] - prev_e_avg).max(0.0);
                let orographic_dump = (climb * 2.8).min(0.65);
                let precip = (incoming * (0.48 + orographic_dump)).clamp(0.0, 1.0);
                let remaining = (incoming * (0.86 - orographic_dump * 0.95)).clamp(0.02, 1.0);

                // ITCZ equatorial rain boost & subtropical horse-latitude drying
                let lat_deg = verts[i][1].clamp(-1.0, 1.0).asin().to_degrees().abs();
                let lat_mod = if lat_deg < 12.0 {
                    1.22
                } else if (20.0..34.0).contains(&lat_deg) {
                    0.76
                } else {
                    1.0
                };

                vapor[i] = remaining;
                next_m[i] = (precip * lat_mod).clamp(0.0, 1.0);
            }
            moisture = next_m;
        }

        // Normalize land moisture slightly for crisp biome contrast
        let mut cells = Vec::with_capacity(n_cells);
        for i in 0..n_cells {
            let p = verts[i];
            let lat = p[1].clamp(-1.0, 1.0).asin();
            let lon = p[2].atan2(p[0]);
            let elev = elevations[i];
            let is_land = elev > 0.0;

            // Mean annual temperature in Celsius: ~29°C equator to ~-22°C pole
            let base_temp = -22.0 + 51.0 * lat.cos().powf(1.15);
            // Lapse rate: ~-32°C at highest peak (elev=1.0 -> ~5000m)
            let elev_cool = if is_land { elev * 32.0 } else { 0.0 };
            // Ocean currents warm/cool coastal lands by up to ±7°C
            let current_mod = coastal_anom[i] * 7.5;
            // Subtle local variation
            let temp_var = noise_detail.sample(p[0] * 3.0, p[1] * 3.0, p[2] * 3.0) * 2.0;
            let temperature_c = base_temp - elev_cool + current_mod + temp_var;

            let m = moisture[i].clamp(0.0, 1.0);
            let biome = classify_biome(elev, temperature_c, m);

            cells.push(PlanetCell {
                id: i,
                pos: p,
                lat,
                lon,
                neighbors: neighbors[i].clone(),
                plate_id: plate_of[i],
                elevation: elev,
                is_land,
                tectonic_stress: smooth_stress[i],
                wind: winds[i],
                current: currents[i],
                current_temp: ocean_anomaly[i],
                temperature_c,
                moisture: m,
                mineral_richness: mineral_richness[i],
                habitability: 0.0,
                biome,
            });
        }

        // 7. Compute Habitability Score (evaluating regional context too!)
        for i in 0..n_cells {
            if !cells[i].is_land {
                continue;
            }
            let c = &cells[i];
            // Ideal temperate/subtropical civilization cradle: 9°C .. 21°C
            let temp_score = (1.0 - ((c.temperature_c - 15.0).abs() / 19.0).powf(1.4)).clamp(0.0, 1.0);
            // Ideal moisture: 0.42 .. 0.80 (fertile without extreme desert/swamp)
            let moist_score = (1.0 - ((c.moisture - 0.58).abs() / 0.52).powf(1.3)).clamp(0.0, 1.0);
            // Elevation comfort: lowlands & gentle foothills best (0.02..0.38)
            let elev_score = if c.elevation < 0.01 {
                0.7
            } else if c.elevation <= 0.35 {
                1.0 - (c.elevation - 0.12).abs() * 0.8
            } else {
                (1.0 - (c.elevation - 0.35) * 2.2).clamp(0.0, 1.0)
            };

            // Local terrain slope & watershed bonus (nearby mountains = rivers; nearby sea = trade)
            let mut max_slope = 0.0f32;
            let mut near_sea = false;
            let mut near_mountain = false;
            for &nb in &c.neighbors {
                let d = (c.elevation - cells[nb].elevation).abs();
                if d > max_slope {
                    max_slope = d;
                }
                if !cells[nb].is_land {
                    near_sea = true;
                }
                if cells[nb].elevation > 0.42 {
                    near_mountain = true;
                }
            }
            // Check 2-ring watershed & coastal access
            let mut near_sea_2 = near_sea;
            let mut near_mtn_2 = near_mountain;
            for &nb in &c.neighbors {
                for &nb2 in &cells[nb].neighbors {
                    if !cells[nb2].is_land {
                        near_sea_2 = true;
                    }
                    if cells[nb2].elevation > 0.46 {
                        near_mtn_2 = true;
                    }
                }
            }

            let slope_score = (1.0 - max_slope * 2.4).clamp(0.15, 1.0);
            let trade_water_bonus = (if near_sea { 0.14 } else if near_sea_2 { 0.08 } else { 0.0 })
                + (if near_mtn_2 { 0.10 } else { 0.0 });
            let mineral_bonus = c.mineral_richness * 0.12;

            let raw = temp_score * 0.34
                + moist_score * 0.30
                + elev_score * 0.16
                + slope_score * 0.10
                + trade_water_bonus
                + mineral_bonus;
            cells[i].habitability = (raw * if temp_score < 0.15 || moist_score < 0.15 { 0.35 } else { 1.0 }).clamp(0.0, 1.0);
        }

        // 8. Pick top 6 spatially separated Candidate Regions for Civilization
        let mut region_scores: Vec<(usize, f32, f32, f32, f32, bool, f32)> = Vec::new();
        for i in 0..n_cells {
            if !cells[i].is_land || cells[i].habitability < 0.35 {
                continue;
            }
            // Average over 2-ring neighborhood so we pick a genuinely fertile *region*, not an isolated pixel
            let mut visited = vec![i];
            for &nb in &cells[i].neighbors {
                if !visited.contains(&nb) {
                    visited.push(nb);
                }
                for &nb2 in &cells[nb].neighbors {
                    if !visited.contains(&nb2) {
                        visited.push(nb2);
                    }
                }
            }
            let mut hab_sum = 0.0f32;
            let mut land_cnt = 0usize;
            let mut temp_sum = 0.0f32;
            let mut moist_sum = 0.0f32;
            let mut min_sum = 0.0f32;
            let mut mtn = false;
            for &id in &visited {
                let cc = &cells[id];
                if cc.is_land {
                    land_cnt += 1;
                    hab_sum += cc.habitability;
                    temp_sum += cc.temperature_c;
                    moist_sum += cc.moisture;
                    min_sum += cc.mineral_richness;
                    if cc.elevation > 0.45 {
                        mtn = true;
                    }
                }
            }
            if land_cnt < 5 {
                continue;
            }
            let coastal_ratio = 1.0 - (land_cnt as f32 / visited.len() as f32);
            let avg_hab = hab_sum / land_cnt as f32;
            // Bonus for mixed coastal+inland basin (0.10..0.45 water)
            let coast_bonus = if (0.08..=0.48).contains(&coastal_ratio) { 0.07 } else { 0.0 };
            let score = (avg_hab * 0.7 + cells[i].habitability * 0.3 + coast_bonus).clamp(0.0, 1.0);
            region_scores.push((
                i,
                score,
                temp_sum / land_cnt as f32,
                moist_sum / land_cnt as f32,
                coastal_ratio,
                mtn,
                min_sum / land_cnt as f32,
            ));
        }

        region_scores.sort_by(|a, b| b.1.total_cmp(&a.1));

        let mut candidates = Vec::new();
        for &(cid, score, mean_temp, mean_moist, coastal_ratio, mtn, mineral) in &region_scores {
            if candidates.len() >= 6 {
                break;
            }
            let p = cells[cid].pos;
            // Keep candidates at least ~32 degrees apart on the sphere
            let too_close = candidates.iter().any(|c: &CandidateRegion| {
                vec_dot(p, cells[c.cell_id].pos) > 0.84
            });
            if too_close {
                continue;
            }
            let rank = candidates.len() + 1;
            let rname = gen_region_name(&mut rng, mtn, coastal_ratio > 0.08, mean_temp);
            let mut notes = Vec::new();
            if coastal_ratio > 0.08 {
                notes.push("sheltered maritime access");
            } else {
                notes.push("deep continental river valley");
            }
            if mtn {
                notes.push("highland watersheds & ore veins");
            } else {
                notes.push("expansive arable lowlands");
            }
            if mean_moist > 0.65 {
                notes.push("abundant rainfall");
            } else if mean_moist > 0.40 {
                notes.push("balanced seasonal rains");
            } else {
                notes.push("dry sunny plains");
            }
            let summary = format!(
                "{:.1}°C mean climate with {}, {}, and {}.",
                mean_temp, notes[0], notes[1], notes[2]
            );
            candidates.push(CandidateRegion {
                rank,
                cell_id: cid,
                name: rname,
                score,
                mean_temp_c: mean_temp,
                mean_moisture: mean_moist,
                coastal_ratio,
                mountain_nearby: mtn,
                mineral_richness: mineral,
                summary,
                biome_name: cells[cid].biome.name().to_string(),
            });
        }

        // Fallback if world somehow had extreme climate
        if candidates.is_empty() {
            if let Some(best) = cells.iter().filter(|c| c.is_land).max_by(|a, b| a.habitability.total_cmp(&b.habitability)) {
                candidates.push(CandidateRegion {
                    rank: 1,
                    cell_id: best.id,
                    name: gen_region_name(&mut rng, false, false, best.temperature_c),
                    score: best.habitability,
                    mean_temp_c: best.temperature_c,
                    mean_moisture: best.moisture,
                    coastal_ratio: 0.0,
                    mountain_nearby: false,
                    mineral_richness: best.mineral_richness,
                    summary: "Best available refuge on a harsh planet.".into(),
                    biome_name: best.biome.name().to_string(),
                });
            }
        }

        Planet {
            seed,
            name,
            subdivisions,
            sea_level,
            plates,
            cells,
            triangles,
            candidates,
        }
    }

    pub fn to_json(&self) -> Json {
        let mut root = Json::obj();
        root.push_kv("seed", Json::Int(self.seed as i64));
        root.push_kv("name", Json::str(&self.name));
        root.push_kv("subdivisions", Json::Int(self.subdivisions as i64));
        root.push_kv("cell_count", Json::Int(self.cells.len() as i64));
        root.push_kv("tri_count", Json::Int(self.triangles.len() as i64));

        // Compact flat arrays for ultra-fast Three.js BufferGeometry construction
        let mut positions = Vec::with_capacity(self.cells.len() * 3);
        let mut elevs = Vec::with_capacity(self.cells.len());
        let mut temps = Vec::with_capacity(self.cells.len());
        let mut moists = Vec::with_capacity(self.cells.len());
        let mut habs = Vec::with_capacity(self.cells.len());
        let mut biomes = Vec::with_capacity(self.cells.len());
        let mut plate_ids = Vec::with_capacity(self.cells.len());
        let mut stress = Vec::with_capacity(self.cells.len());
        let mut cur_temp = Vec::with_capacity(self.cells.len());
        let mut currents = Vec::with_capacity(self.cells.len() * 3);
        let mut winds = Vec::with_capacity(self.cells.len() * 3);

        for c in &self.cells {
            positions.push(f32_round(c.pos[0], 10000.0));
            positions.push(f32_round(c.pos[1], 10000.0));
            positions.push(f32_round(c.pos[2], 10000.0));
            elevs.push(f32_round(c.elevation, 1000.0));
            temps.push(f32_round(c.temperature_c, 10.0));
            moists.push(f32_round(c.moisture, 1000.0));
            habs.push(f32_round(c.habitability, 1000.0));
            biomes.push(Json::Int(c.biome.id() as i64));
            plate_ids.push(Json::Int(c.plate_id as i64));
            stress.push(f32_round(c.tectonic_stress, 100.0));
            cur_temp.push(f32_round(c.current_temp, 100.0));
            currents.push(f32_round(c.current[0], 100.0));
            currents.push(f32_round(c.current[1], 100.0));
            currents.push(f32_round(c.current[2], 100.0));
            winds.push(f32_round(c.wind[0], 100.0));
            winds.push(f32_round(c.wind[1], 100.0));
            winds.push(f32_round(c.wind[2], 100.0));
        }

        let mut indices = Vec::with_capacity(self.triangles.len() * 3);
        for t in &self.triangles {
            indices.push(Json::Int(t[0] as i64));
            indices.push(Json::Int(t[1] as i64));
            indices.push(Json::Int(t[2] as i64));
        }

        let plates_json: Vec<Json> = self.plates.iter().map(|pl| {
            let mut o = Json::obj();
            o.push_kv("id", Json::Int(pl.id as i64));
            o.push_kv("name", Json::str(&pl.name));
            o.push_kv("continental", Json::Bool(pl.is_continental));
            o.push_kv("color", Json::arr(vec![
                Json::Int(pl.color[0] as i64),
                Json::Int(pl.color[1] as i64),
                Json::Int(pl.color[2] as i64),
            ]));
            o
        }).collect();

        let candidates_json: Vec<Json> = self.candidates.iter().map(|c| {
            let mut o = Json::obj();
            o.push_kv("rank", Json::Int(c.rank as i64));
            o.push_kv("cell_id", Json::Int(c.cell_id as i64));
            o.push_kv("name", Json::str(&c.name));
            o.push_kv("score", f32_round(c.score, 1000.0));
            o.push_kv("mean_temp_c", f32_round(c.mean_temp_c, 10.0));
            o.push_kv("mean_moisture", f32_round(c.mean_moisture, 100.0));
            o.push_kv("coastal_ratio", f32_round(c.coastal_ratio, 100.0));
            o.push_kv("mountain_nearby", Json::Bool(c.mountain_nearby));
            o.push_kv("mineral_richness", f32_round(c.mineral_richness, 100.0));
            o.push_kv("biome", Json::str(&c.biome_name));
            o.push_kv("summary", Json::str(&c.summary));
            let pos = self.cells[c.cell_id].pos;
            o.push_kv("pos", Json::arr(vec![
                f32_round(pos[0], 10000.0),
                f32_round(pos[1], 10000.0),
                f32_round(pos[2], 10000.0),
            ]));
            o
        }).collect();

        root.push_kv("positions", Json::arr(positions));
        root.push_kv("indices", Json::arr(indices));
        root.push_kv("elevations", Json::arr(elevs));
        root.push_kv("temperatures", Json::arr(temps));
        root.push_kv("moistures", Json::arr(moists));
        root.push_kv("habitability", Json::arr(habs));
        root.push_kv("biomes", Json::arr(biomes));
        root.push_kv("plate_ids", Json::arr(plate_ids));
        root.push_kv("stress", Json::arr(stress));
        root.push_kv("current_temp", Json::arr(cur_temp));
        root.push_kv("currents", Json::arr(currents));
        root.push_kv("winds", Json::arr(winds));
        root.push_kv("plates", Json::arr(plates_json));
        root.push_kv("candidates", Json::arr(candidates_json));
        root
    }
}

fn classify_biome(elev: f32, temp_c: f32, moisture: f32) -> Biome {
    if elev <= 0.0 {
        if temp_c < -4.0 {
            return Biome::SeaIce;
        }
        return if elev > -0.18 {
            Biome::ShallowOcean
        } else {
            Biome::DeepOcean
        };
    }
    if elev > 0.72 || (elev > 0.55 && temp_c < -2.0) {
        return Biome::SnowPeak;
    }
    if elev > 0.52 {
        return Biome::Alpine;
    }
    if temp_c < -6.0 {
        Biome::PolarIce
    } else if temp_c < 1.0 {
        Biome::Tundra
    } else if temp_c < 8.0 {
        if moisture < 0.25 {
            Biome::Steppe
        } else {
            Biome::BorealForest
        }
    } else if temp_c < 20.0 {
        if moisture < 0.20 {
            Biome::Desert
        } else if moisture < 0.36 {
            Biome::Steppe
        } else if moisture < 0.52 {
            Biome::TemperateGrassland
        } else if moisture < 0.76 {
            Biome::TemperateForest
        } else {
            Biome::TemperateRainforest
        }
    } else if moisture < 0.22 {
        Biome::Desert
    } else if moisture < 0.45 {
        Biome::Savanna
    } else if moisture < 0.72 {
        Biome::TropicalForest
    } else {
        Biome::TropicalRainforest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planet_generation_deterministic_and_balanced() {
        let p1 = Planet::generate(1337, 4);
        let p2 = Planet::generate(1337, 4);
        assert_eq!(p1.cells.len(), 2562);
        assert_eq!(p1.name, p2.name);
        assert_eq!(p1.candidates.len(), 6);
        let land_ratio = p1.cells.iter().filter(|c| c.is_land).count() as f32 / p1.cells.len() as f32;
        assert!(land_ratio > 0.25 && land_ratio < 0.45, "land_ratio={land_ratio}");
        assert!(p1.candidates[0].score > 0.5);
    }
}
