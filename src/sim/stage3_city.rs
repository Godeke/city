use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::sim::stage2_region::{ArchMotif, RegionHistory};
use crate::util::json::{Json, f32_round};
use crate::util::noise::Noise3D;
use crate::util::rng::Rng;

pub const CITY_HALF_EXTENT: f32 = 260.0; // 520m x 520m walkable city + outskirts
pub const NAV_CELL_SIZE: f32 = 2.0;      // 2m navigation cells
pub const NAV_GRID_DIM: usize = 256;     // 512m x 512m covering [-256, +256]
pub const NAV_ORIGIN: f32 = -256.0;

#[derive(Clone, Debug)]
pub struct CityNavGrid {
    pub dim: usize,
    pub cell_size: f32,
    pub origin: f32,
    /// 0 = blocked (wall/building/river), 1 = road (preferred), 2 = open ground
    pub cells: Vec<u8>,
}

#[derive(Copy, Clone, Eq, PartialEq)]
struct AStarNode {
    f_cost: u32,
    g_cost: u32,
    idx: usize,
}

impl Ord for AStarNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other.f_cost.cmp(&self.f_cost).then_with(|| other.g_cost.cmp(&self.g_cost))
    }
}
impl PartialOrd for AStarNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl CityNavGrid {
    pub fn build(city: &City) -> Self {
        let dim = NAV_GRID_DIM;
        let cs = NAV_CELL_SIZE;
        let origin = NAV_ORIGIN;
        let mut cells = vec![2u8; dim * dim];

        let idx_of = |gx: usize, gz: usize| gz * dim + gx;

        // 1. Mark river channel blocked (except South Avenue stone bridge x in [-4.4, 4.4])
        if city.has_river {
            for gz in 0..dim {
                let wz = origin + (gz as f32 + 0.5) * cs;
                for gx in 0..dim {
                    let wx = origin + (gx as f32 + 0.5) * cs;
                    let rz = city.river_center_z(wx);
                    if (wz - rz).abs() < 10.0 && wx.abs() > 5.0 {
                        cells[idx_of(gx, gz)] = 0;
                    }
                }
            }
        }

        // 2. Mark active roads and ward squares as preferred cost (1)
        for r in &city.roads {
            if r.retired {
                continue;
            }
            let dx = r.x2 - r.x1;
            let dz = r.z2 - r.z1;
            let len = (dx * dx + dz * dz).sqrt();
            let steps = (len / 1.0).ceil() as usize;
            let half_w = (r.width * 0.5).max(2.0);
            for s in 0..=steps {
                let t = if steps > 0 { s as f32 / steps as f32 } else { 0.0 };
                let rx = r.x1 + dx * t;
                let rz = r.z1 + dz * t;
                let min_gx = (((rx - half_w - origin) / cs).floor() as isize).clamp(0, (dim - 1) as isize) as usize;
                let max_gx = (((rx + half_w - origin) / cs).ceil() as isize).clamp(0, (dim - 1) as isize) as usize;
                let min_gz = (((rz - half_w - origin) / cs).floor() as isize).clamp(0, (dim - 1) as isize) as usize;
                let max_gz = (((rz + half_w - origin) / cs).ceil() as isize).clamp(0, (dim - 1) as isize) as usize;
                for gz in min_gz..=max_gz {
                    for gx in min_gx..=max_gx {
                        if cells[idx_of(gx, gz)] != 0 {
                            cells[idx_of(gx, gz)] = 1;
                        }
                    }
                }
            }
        }

        // 3. Mark solid city rampart wall segments blocked (keeping all 4 cardinal gate arches wide open!)
        for w in &city.walls {
            let dx = w.x2 - w.x1;
            let dz = w.z2 - w.z1;
            let len = (dx * dx + dz * dz).sqrt();
            if len < 0.5 {
                continue;
            }
            let ux = dx / len;
            let uz = dz / len;
            let steps = (len / 0.8).ceil() as usize;
            for s in 0..=steps {
                let d_along = (s as f32 / steps.max(1) as f32) * len;
                if w.is_gate {
                    // Leave a 9.2m central gate opening clear!
                    let from_mid = (d_along - len * 0.5).abs();
                    if from_mid < 4.6 {
                        continue;
                    }
                }
                let wx = w.x1 + ux * d_along;
                let wz = w.z1 + uz * d_along;
                let gx = ((wx - origin) / cs).floor() as isize;
                let gz = ((wz - origin) / cs).floor() as isize;
                for oz in -1..=1 {
                    for ox in -1..=1 {
                        let nx = gx + ox;
                        let nz = gz + oz;
                        if nx >= 0 && nx < dim as isize && nz >= 0 && nz < dim as isize {
                            cells[idx_of(nx as usize, nz as usize)] = 0;
                        }
                    }
                }
            }
        }

        // 4. Mark all building footprints blocked (with 0.6m wall clearance) while ensuring doorway pads stay walkable!
        for b in &city.buildings {
            let rad = (b.width.max(b.depth) * 0.5) + 2.0;
            let min_gx = (((b.x - rad - origin) / cs).floor() as isize).clamp(0, (dim - 1) as isize) as usize;
            let max_gx = (((b.x + rad - origin) / cs).ceil() as isize).clamp(0, (dim - 1) as isize) as usize;
            let min_gz = (((b.z - rad - origin) / cs).floor() as isize).clamp(0, (dim - 1) as isize) as usize;
            let max_gz = (((b.z + rad - origin) / cs).ceil() as isize).clamp(0, (dim - 1) as isize) as usize;
            let c = b.facing.cos();
            let s = b.facing.sin();
            for gz in min_gz..=max_gz {
                let wz = origin + (gz as f32 + 0.5) * cs;
                for gx in min_gx..=max_gx {
                    let wx = origin + (gx as f32 + 0.5) * cs;
                    let dx = wx - b.x;
                    let dz = wz - b.z;
                    let lx = dx * c - dz * s;
                    let lz = dx * s + dz * c;
                    if lx.abs() < b.width * 0.5 + 0.55 && lz.abs() < b.depth * 0.5 + 0.55 {
                        cells[idx_of(gx, gz)] = 0;
                    }
                }
            }
        }

        // Ensure every building's exterior doorstep AND street-approach pad stay explicitly walkable
        for b in &city.buildings {
            for ext in [0.0f32, 1.35f32, 2.2f32] {
                let wx = b.door_x + b.facing.sin() * ext;
                let wz = b.door_z + b.facing.cos() * ext;
                let gx = (((wx - origin) / cs).floor() as isize).clamp(0, (dim - 1) as isize) as usize;
                let gz = (((wz - origin) / cs).floor() as isize).clamp(0, (dim - 1) as isize) as usize;
                if cells[idx_of(gx, gz)] == 0 {
                    cells[idx_of(gx, gz)] = 1;
                }
            }
        }

        Self { dim, cell_size: cs, origin, cells }
    }

    #[inline]
    pub fn world_to_grid(&self, wx: f32, wz: f32) -> (usize, usize) {
        let gx = (((wx - self.origin) / self.cell_size).floor() as isize)
            .clamp(0, (self.dim - 1) as isize) as usize;
        let gz = (((wz - self.origin) / self.cell_size).floor() as isize)
            .clamp(0, (self.dim - 1) as isize) as usize;
        (gx, gz)
    }

    #[inline]
    pub fn grid_to_world(&self, gx: usize, gz: usize) -> (f32, f32) {
        (
            self.origin + (gx as f32 + 0.5) * self.cell_size,
            self.origin + (gz as f32 + 0.5) * self.cell_size,
        )
    }

    #[inline]
    pub fn is_walkable(&self, gx: usize, gz: usize) -> bool {
        self.cells[gz * self.dim + gx] != 0
    }

    pub fn is_world_walkable(&self, wx: f32, wz: f32) -> bool {
        let (gx, gz) = self.world_to_grid(wx, wz);
        self.is_walkable(gx, gz)
    }

    /// Snap a blocked coordinate to the nearest walkable cell within radius 8 cells.
    pub fn nearest_walkable(&self, wx: f32, wz: f32) -> Option<(usize, usize)> {
        let (sx, sz) = self.world_to_grid(wx, wz);
        if self.is_walkable(sx, sz) {
            return Some((sx, sz));
        }
        for r in 1..=8isize {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    let nx = sx as isize + dx;
                    let nz = sz as isize + dz;
                    if nx >= 0 && nx < self.dim as isize && nz >= 0 && nz < self.dim as isize {
                        if self.is_walkable(nx as usize, nz as usize) {
                            return Some((nx as usize, nz as usize));
                        }
                    }
                }
            }
        }
        None
    }

    /// Fast 8-directional A* across the outdoor city street grid (avoids walls, buildings, and river).
    pub fn find_path(&self, from_x: f32, from_z: f32, to_x: f32, to_z: f32) -> Option<Vec<(f32, f32)>> {
        let (sx, sz) = self.nearest_walkable(from_x, from_z)?;
        let (tx, tz) = self.nearest_walkable(to_x, to_z)?;
        let start = sz * self.dim + sx;
        let goal = tz * self.dim + tx;
        if start == goal {
            return Some(vec![(to_x, to_z)]);
        }

        let n = self.dim * self.dim;
        let mut g_score = vec![u32::MAX; n];
        let mut came_from = vec![u32::MAX; n];
        let mut heap = BinaryHeap::new();

        let heur = |x: usize, z: usize| -> u32 {
            let dx = x.abs_diff(tx) as u32;
            let dz = z.abs_diff(tz) as u32;
            let diag = dx.min(dz);
            let straight = dx.max(dz) - diag;
            diag * 14 + straight * 10
        };

        g_score[start] = 0;
        heap.push(AStarNode { f_cost: heur(sx, sz), g_cost: 0, idx: start });

        let dirs: [(isize, isize, u32); 8] = [
            (1, 0, 10), (-1, 0, 10), (0, 1, 10), (0, -1, 10),
            (1, 1, 14), (-1, 1, 14), (1, -1, 14), (-1, -1, 14),
        ];

        let mut expanded = 0usize;
        let mut found = false;
        while let Some(AStarNode { g_cost, idx, .. }) = heap.pop() {
            if idx == goal {
                found = true;
                break;
            }
            if g_cost > g_score[idx] {
                continue;
            }
            expanded += 1;
            if expanded > 26000 {
                break;
            }
            let cx = (idx % self.dim) as isize;
            let cz = (idx / self.dim) as isize;

            for &(dx, dz, base_step) in &dirs {
                let nx = cx + dx;
                let nz = cz + dz;
                if nx < 0 || nx >= self.dim as isize || nz < 0 || nz >= self.dim as isize {
                    continue;
                }
                let ux = nx as usize;
                let uz = nz as usize;
                let nidx = uz * self.dim + ux;
                let cell = self.cells[nidx];
                if cell == 0 {
                    continue;
                }
                // Prevent diagonal corner-cutting through solid wall corners!
                if dx != 0 && dz != 0 {
                    if self.cells[(cz as usize) * self.dim + ux] == 0
                        || self.cells[uz * self.dim + (cx as usize)] == 0
                    {
                        continue;
                    }
                }
                // Road cells cost 1.0x, off-road grass costs 1.5x so NPCs prefer streets & avenues
                let step_cost = if cell == 1 { base_step } else { (base_step * 3) / 2 };
                let ng = g_cost.saturating_add(step_cost);
                if ng < g_score[nidx] {
                    g_score[nidx] = ng;
                    came_from[nidx] = idx as u32;
                    heap.push(AStarNode {
                        f_cost: ng.saturating_add(heur(ux, uz)),
                        g_cost: ng,
                        idx: nidx,
                    });
                }
            }
        }

        if !found {
            return None;
        }

        // Reconstruct and simplify collinear waypoints
        let mut raw = Vec::new();
        let mut cur = goal;
        while cur != start && cur != u32::MAX as usize {
            raw.push((cur % self.dim, cur / self.dim));
            let prev = came_from[cur];
            if prev == u32::MAX {
                break;
            }
            cur = prev as usize;
        }
        raw.reverse();

        // Start cleanly at the start cell center if we began off-center, preventing diagonal wall-corner clipping!
        let (scx, scz) = self.grid_to_world(sx, sz);
        let mut out = Vec::with_capacity(raw.len() / 2 + 3);
        if ((scx - from_x).powi(2) + (scz - from_z).powi(2)).sqrt() > 0.35 {
            out.push((scx, scz));
        }
        let mut last_dir: Option<(isize, isize)> = None;
        for i in 0..raw.len() {
            let is_last = i + 1 == raw.len();
            if i == 0 || is_last {
                out.push(self.grid_to_world(raw[i].0, raw[i].1));
                continue;
            }
            let dir = (
                raw[i].0 as isize - raw[i - 1].0 as isize,
                raw[i].1 as isize - raw[i - 1].1 as isize,
            );
            let next_dir = (
                raw[i + 1].0 as isize - raw[i].0 as isize,
                raw[i + 1].1 as isize - raw[i].1 as isize,
            );
            if Some(dir) != last_dir || dir != next_dir {
                out.push(self.grid_to_world(raw[i].0, raw[i].1));
                last_dir = Some(dir);
            }
        }
        // Append exact requested destination if it's walkable
        if self.is_world_walkable(to_x, to_z) {
            out.push((to_x, to_z));
        }
        Some(out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildingKind {
    Keep,
    Archive,
    Tavern,
    MarketHall,
    Smithy,
    Bakery,
    Weaver,
    Carpenter,
    Apothecary,
    Guardhouse,
    School,
    GuildHall,
    Warehouse,
    Farmhouse,
    House,
    Ruin,
}

impl BuildingKind {
    pub fn as_str(self) -> &'static str {
        match self {
            BuildingKind::Keep => "Keep",
            BuildingKind::Archive => "Civic Archive",
            BuildingKind::Tavern => "Tavern",
            BuildingKind::MarketHall => "Market Hall",
            BuildingKind::Smithy => "Smithy",
            BuildingKind::Bakery => "Bakery",
            BuildingKind::Weaver => "Weaver's Hall",
            BuildingKind::Carpenter => "Carpenter's Yard",
            BuildingKind::Apothecary => "Apothecary",
            BuildingKind::Guardhouse => "Guardhouse",
            BuildingKind::School => "Scriptorium",
            BuildingKind::GuildHall => "Guild Hall",
            BuildingKind::Warehouse => "Warehouse",
            BuildingKind::Farmhouse => "Farmstead",
            BuildingKind::House => "Residence",
            BuildingKind::Ruin => "Historic Ruin",
        }
    }

    pub fn is_workplace(self) -> bool {
        !matches!(self, BuildingKind::House | BuildingKind::Ruin)
    }

    pub fn is_residence(self) -> bool {
        matches!(self, BuildingKind::House | BuildingKind::Farmhouse)
    }
}

#[derive(Clone, Debug)]
pub struct FurnitureProp {
    pub kind: String,
    pub floor: u8,    // 0 = ground, 1 = 2nd story, 2 = 3rd story
    pub lx: f32,      // local X inside building
    pub lz: f32,      // local Z inside building
    pub rot_y: f32,
    pub w: f32,       // collider width (local X)
    pub d: f32,       // collider depth (local Z)
    pub solid: bool,  // false for rugs/flat decals
}

#[derive(Clone, Debug)]
pub struct Workstation {
    pub label: String, // e.g. "Hammering hot iron at the anvil"
    pub floor: u8,     // 0 = ground, 1 = upper, 2 = 3rd floor
    pub lx: f32,       // local standing X
    pub lz: f32,       // local standing Z
    pub face_yaw: f32, // local facing radians toward the station
}

#[derive(Clone, Debug)]
pub struct Staircase {
    pub from_floor: u8, // 0 -> 1 or 1 -> 2
    pub lx: f32,        // local X center of staircase
    pub z_bottom: f32,  // local Z where climb begins (from_floor)
    pub z_top: f32,     // local Z where climb arrives (from_floor + 1), z_top < z_bottom
    pub width: f32,
}

#[derive(Clone, Debug)]
pub struct InteriorWall {
    pub floor: u8,
    pub lx: f32,
    pub lz: f32,
    pub w: f32,
    pub d: f32,
}

#[derive(Clone, Debug)]
pub struct InteriorDoor {
    pub id: u8,
    pub floor: u8,
    pub lx: f32,
    pub lz: f32,
    pub rot_y: f32, // 0 = spans local X, FRAC_PI_2 = spans local Z
    pub width: f32,
    pub label: String,
    pub restricted: bool,
}

#[derive(Clone, Debug)]
pub struct Building {
    pub id: usize,
    pub name: String,
    pub kind: BuildingKind,
    pub district: String,
    pub street_name: String,
    pub era_built: u8,          // 1..4
    pub rebuilt_era: Option<u8>,
    pub history_note: String,
    pub x: f32,
    pub z: f32,
    pub ground_y: f32,
    pub width: f32,             // local X width (meters)
    pub depth: f32,             // local Z depth (meters)
    pub floors: u8,
    pub floor_height: f32,
    pub upper_layout: String,   // "none" | "mezzanine" | "rooms" | "loft"
    pub facing: f32,            // radians rotation around Y; local +Z is front door
    pub door_x: f32,            // world X just outside front door
    pub door_z: f32,            // world Z just outside front door
    pub wall_color: [u8; 3],
    pub upper_color: [u8; 3],
    pub roof_color: [u8; 3],
    pub props: Vec<FurnitureProp>,
    pub workstations: Vec<Workstation>,
    pub stairs: Vec<Staircase>,
    pub interior_walls: Vec<InteriorWall>,
    pub interior_doors: Vec<InteriorDoor>,
    pub rented_bed_local: Option<(f32, f32, u8)>, // (lx, lz, floor) of Room 1 / master bed
}

impl Building {
    pub fn local_to_world(&self, lx: f32, lz: f32) -> (f32, f32) {
        let c = self.facing.cos();
        let s = self.facing.sin();
        (
            self.x + lx * c + lz * s,
            self.z - lx * s + lz * c,
        )
    }

    pub fn world_to_local(&self, wx: f32, wz: f32) -> (f32, f32) {
        let dx = wx - self.x;
        let dz = wz - self.z;
        let c = self.facing.cos();
        let s = self.facing.sin();
        (dx * c - dz * s, dx * s + dz * c)
    }

    pub fn contains_world(&self, wx: f32, wz: f32) -> bool {
        let (lx, lz) = self.world_to_local(wx, wz);
        lx.abs() < self.width * 0.48 && lz.abs() < self.depth * 0.48
    }

    /// True if `(wx, wz)` is inside the building OR seamlessly passing through its front doorway corridor!
    pub fn contains_or_in_doorway(&self, wx: f32, wz: f32) -> bool {
        let (lx, lz) = self.world_to_local(wx, wz);
        (lx.abs() < self.width * 0.49 && lz.abs() < self.depth * 0.49)
            || (lx.abs() < 1.45 && lz >= self.depth * 0.42 && lz <= self.depth * 0.5 + 2.1)
    }

    pub fn floor_y_base(&self, floor: u8) -> f32 {
        self.ground_y + 0.14 + (floor as f32) * self.floor_height
    }

    pub fn floor_at_y(&self, wy: f32) -> u8 {
        if self.floors <= 1 {
            return 0;
        }
        let rel = ((wy - (self.ground_y + 0.14)) / self.floor_height).round();
        (rel.clamp(0.0, (self.floors - 1) as f32)) as u8
    }

    pub fn stair_for_transition(&self, from_fl: u8, to_fl: u8) -> Option<&Staircase> {
        let lo = from_fl.min(to_fl);
        self.stairs.iter().find(|st| st.from_floor == lo)
    }

    /// Smoothly compute vertical Y for an NPC or player inside this building given their current floor.
    pub fn elevation_inside(&self, wx: f32, wz: f32, cur_floor: u8) -> f32 {
        let (lx, lz) = self.world_to_local(wx, wz);
        for st in &self.stairs {
            let near_fl = cur_floor == st.from_floor || cur_floor == st.from_floor + 1;
            if near_fl
                && (lx - st.lx).abs() <= st.width * 0.56
                && lz >= st.z_top - 0.15
                && lz <= st.z_bottom + 0.15
            {
                let span = (st.z_bottom - st.z_top).max(0.5);
                let t = ((st.z_bottom - lz) / span).clamp(0.0, 1.0);
                return self.ground_y + 0.14 + (st.from_floor as f32 + t) * self.floor_height;
            }
        }
        self.floor_y_base(cur_floor.min(self.floors.saturating_sub(1)))
    }

    /// Single source of truth for floor-aware Trespassing inside rooms, guest chambers, lofts & upper offices!
    pub fn is_restricted_for_player(
        &self,
        wx: f32,
        wz: f32,
        wy: f32,
        is_home_inn: bool,
        owns_cottage: bool,
        after_hours: bool,
    ) -> bool {
        let fl = self.floor_at_y(wy);
        match self.kind {
            BuildingKind::House | BuildingKind::Farmhouse => !owns_cottage,
            BuildingKind::Ruin => false,
            BuildingKind::Tavern => {
                if fl == 0 {
                    false
                } else if !is_home_inn {
                    true
                } else {
                    // Inside your own Home Inn: upstairs landing/hallway (lx <= 0.4) & Room 1 (front-right: lz > d*0.12) are yours!
                    // Entering Room 2 or Room 3 (private neighbor guest rooms) triggers Trespassing!
                    let (lx, lz) = self.world_to_local(wx, wz);
                    lx > 0.45 && lz < self.depth * 0.12
                }
            }
            BuildingKind::Keep => {
                // Keep ground & mezzanine gallery open daytime; 3rd-floor Lord's Chamber always restricted!
                if fl >= 2 {
                    true
                } else {
                    after_hours
                }
            }
            BuildingKind::MarketHall | BuildingKind::Archive | BuildingKind::GuildHall => after_hours,
            _ => {
                // Workshops, Guardhouses & Schools: ground floor open daytime; upstairs Master's Loft / Captain's Office always private!
                fl >= 1 || after_hours
            }
        }
    }

    /// Clean interior counter/table drop-off & pickup standing point (world x, z, yaw facing inward).
    pub fn dropoff_point(&self, salt: usize) -> (f32, f32, f32) {
        let max_lx = (self.width * 0.5 - 1.8).max(0.6);
        let offset_x = (((salt % 5) as f32) - 2.0) * 0.45;
        let lx = offset_x.clamp(-max_lx, max_lx);
        // Stand comfortably inside the room near the front counter / dining table clear of doorway leaf
        let lz = (self.depth * 0.5 - 2.4).clamp(-self.depth * 0.25, self.depth * 0.35);
        let (wx, wz) = self.local_to_world(lx, lz);
        (wx, wz, self.facing + std::f32::consts::PI)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoadSurface {
    Boulevard, // Dark dressed cobblestone with stone curbs (grand avenues)
    WardLane,  // Lighter weathered flagstone/cobble (inner rings & ward connectors)
    DirtTrack, // Packed warm earth (suburb & farm tracks)
    OldScar,   // Faint broken mossy cobble remnants of retired Era 1-2 tracks
}

impl RoadSurface {
    pub fn as_str(self) -> &'static str {
        match self {
            RoadSurface::Boulevard => "boulevard",
            RoadSurface::WardLane => "ward_lane",
            RoadSurface::DirtTrack => "dirt_track",
            RoadSurface::OldScar => "old_scar",
        }
    }
}

#[derive(Clone, Debug)]
pub struct RoadSegment {
    pub x1: f32,
    pub z1: f32,
    pub x2: f32,
    pub z2: f32,
    pub width: f32,
    pub paved: bool,
    pub era_built: u8,
    pub surface: RoadSurface,
    pub retired: bool,
    pub street_name: String,
}

#[derive(Clone, Debug)]
pub struct Signpost {
    pub id: usize,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub kind: String, // "fingerpost" | "street_post"
    pub arms: Vec<(String, f32)>, // (text_label, world_yaw_radians)
}

#[derive(Clone, Debug)]
pub struct WardSquare {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct WallSegment {
    pub x1: f32,
    pub z1: f32,
    pub x2: f32,
    pub z2: f32,
    pub height: f32,
    pub is_gate: bool,
}

#[derive(Clone, Debug)]
pub struct CityMonument {
    pub id: usize,
    pub name: String,
    pub inscription: String,
    pub x: f32,
    pub z: f32,
    pub y: f32,
    pub era: u8,
}

#[derive(Clone, Debug)]
pub struct TreeProp {
    pub x: f32,
    pub z: f32,
    pub y: f32,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixtureKind {
    FoodCart,
    TownWell,
    Bench,
}

impl FixtureKind {
    pub fn as_str(self) -> &'static str {
        match self {
            FixtureKind::FoodCart => "food_cart",
            FixtureKind::TownWell => "town_well",
            FixtureKind::Bench => "bench",
        }
    }
}

#[derive(Clone, Debug)]
pub struct StreetFixture {
    pub id: usize,
    pub kind: FixtureKind,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rot_y: f32,
}

#[derive(Clone, Debug)]
pub struct City {
    pub seed: u64,
    pub settlement_id: usize,
    pub name: String,
    pub culture_name: String,
    pub motif: ArchMotif,
    pub primary_export: String,
    pub founded_year: u32,
    pub current_year: u32,
    pub has_river: bool,
    pub has_harbor: bool,
    pub river_z_offset: f32,
    pub spawn_x: f32,
    pub spawn_z: f32,
    pub buildings: Vec<Building>,
    pub roads: Vec<RoadSegment>,
    pub squares: Vec<WardSquare>,
    pub walls: Vec<WallSegment>,
    pub monuments: Vec<CityMonument>,
    pub trees: Vec<TreeProp>,
    pub fixtures: Vec<StreetFixture>,
    pub signposts: Vec<Signpost>,
    pub era_summary: Vec<String>,
    pub nav: CityNavGrid,
}

impl City {
    pub fn terrain_height(&self, x: f32, z: f32) -> f32 {
        // River channel along southern-east edge if on_river
        if self.has_river {
            let rz = self.river_center_z(x);
            let dist = (z - rz).abs();
            if dist < 11.0 {
                let t = (dist / 11.0).clamp(0.0, 1.0);
                return -1.6 * (1.0 - t * t);
            }
        }
        // Gentle citadel rise in old core, flat through main city, soft rolling hills in outskirts
        let r = (x * x + z * z).sqrt();
        let core_hill = if r < 58.0 {
            1.4 * ((1.0 - r / 58.0).powi(2))
        } else {
            0.0
        };
        let outer = if r > 175.0 {
            ((r - 175.0) / 80.0).min(1.0) * 3.5 * ((x * 0.022).sin() * (z * 0.022).cos() + 0.5)
        } else {
            0.0
        };
        core_hill + outer
    }

    pub fn river_center_z(&self, x: f32) -> f32 {
        self.river_z_offset + (x * 0.018).sin() * 14.0
    }

    pub fn generate(region: &RegionHistory, settlement_id: usize) -> Self {
        let sid = settlement_id.min(region.settlements.len().saturating_sub(1));
        let settle = &region.settlements[sid];
        let culture = &region.cultures[settle.culture_id];
        let seed = region.seed ^ 0x3000_0000 ^ ((sid as u64) << 12);
        let mut rng = Rng::from_seed(seed);
        let _noise = Noise3D::new(seed ^ 0x4488_1234);

        let has_river = settle.on_river || true; // Ensure riverfront/stream for atmospheric bridges & watermill feel
        let has_harbor = settle.is_coastal;
        let river_z_offset = 140.0f32;

        let mut city = City {
            seed,
            settlement_id: sid,
            name: settle.name.clone(),
            culture_name: culture.name.clone(),
            motif: culture.motif,
            primary_export: settle.primary_export.clone(),
            founded_year: settle.founded_year,
            current_year: region.current_year,
            has_river,
            has_harbor,
            river_z_offset,
            spawn_x: 0.0,
            spawn_z: -124.0, // Arriving as a traveler just outside the North Gate!
            buildings: Vec::new(),
            roads: Vec::new(),
            squares: Vec::new(),
            walls: Vec::new(),
            monuments: Vec::new(),
            trees: Vec::new(),
            fixtures: Vec::new(),
            signposts: Vec::new(),
            era_summary: Vec::new(),
            nav: CityNavGrid {
                dim: 1,
                cell_size: NAV_CELL_SIZE,
                origin: 0.0,
                cells: vec![1],
            },
        };

        // Helper: exact 2D segment-vs-expanded-OBB overlap test (guarantees ZERO building-road overlaps!)
        fn obb_overlaps_segment(
            cx: f32,
            cz: f32,
            w: f32,
            d: f32,
            facing: f32,
            x1: f32,
            z1: f32,
            x2: f32,
            z2: f32,
            half_road_w: f32,
            margin: f32,
        ) -> bool {
            let c = facing.cos();
            let s = facing.sin();
            let to_local = |wx: f32, wz: f32| -> (f32, f32) {
                let dx = wx - cx;
                let dz = wz - cz;
                (dx * c - dz * s, dx * s + dz * c)
            };
            let (ax, az) = to_local(x1, z1);
            let (bx, bz) = to_local(x2, z2);
            let hw = w * 0.5 + half_road_w + margin;
            let hd = d * 0.5 + half_road_w + margin;

            // Liang-Barsky slab intersection of segment [0, 1] with [-hw, hw] x [-hd, hd]
            let dx = bx - ax;
            let dz = bz - az;
            let mut t0 = 0.0f32;
            let mut t1 = 1.0f32;
            let clip = |p: f32, q: f32, t0: &mut f32, t1: &mut f32| -> bool {
                if p.abs() < 1e-6 {
                    return q >= 0.0;
                }
                let r = q / p;
                if p < 0.0 {
                    if r > *t1 { return false; }
                    if r > *t0 { *t0 = r; }
                } else {
                    if r < *t0 { return false; }
                    if r < *t1 { *t1 = r; }
                }
                true
            };
            clip(-dx, ax + hw, &mut t0, &mut t1)
                && clip(dx, hw - ax, &mut t0, &mut t1)
                && clip(-dz, az + hd, &mut t0, &mut t1)
                && clip(dz, hd - az, &mut t0, &mut t1)
                && t0 <= t1
        }

        // Helper: 2D Separating Axis Theorem (SAT) test between two oriented building footprints + gap
        fn obb_overlaps_obb(
            x1: f32, z1: f32, w1: f32, d1: f32, f1: f32,
            x2: f32, z2: f32, w2: f32, d2: f32, f2: f32,
            gap: f32,
        ) -> bool {
            let hw1 = w1 * 0.5 + gap * 0.5;
            let hd1 = d1 * 0.5 + gap * 0.5;
            let hw2 = w2 * 0.5 + gap * 0.5;
            let hd2 = d2 * 0.5 + gap * 0.5;
            let (c1, s1) = (f1.cos(), f1.sin());
            let (c2, s2) = (f2.cos(), f2.sin());
            let dx = x2 - x1;
            let dz = z2 - z1;
            let axes = [(c1, -s1), (s1, c1), (c2, -s2), (s2, c2)];
            for (ax, az) in axes {
                let dist = (dx * ax + dz * az).abs();
                let r1 = hw1 * (c1 * ax - s1 * az).abs() + hd1 * (s1 * ax + c1 * az).abs();
                let r2 = hw2 * (c2 * ax - s2 * az).abs() + hd2 * (s2 * ax + c2 * az).abs();
                if dist > r1 + r2 {
                    return false;
                }
            }
            true
        }

        // =====================================================================
        // ERA 1 (Founding Settlement): Crooked Dirt Tracks, Hilltop Core & Ruins
        // =====================================================================
        // Organic Era 1 dirt trade shortcuts converging on the hilltop cairn & river ford
        let era1_tracks = vec![
            // Crooked northwest & northeast hilltop tracks (later partially superseded by Era 2 walls & halls!)
            (-86.0, -58.0, -24.0, -24.0),
            (84.0, -60.0, 26.0, -22.0),
            (-78.0, 56.0, -24.0, 24.0),
            (80.0, 58.0, 24.0, 24.0),
            // Early winding north-south & east-west footpaths before Era 2 straightening
            (-4.0, -118.0, 0.0, 0.0),
            (0.0, 0.0, 4.0, 124.0),
        ];
        for (x1, z1, x2, z2) in era1_tracks {
            city.roads.push(RoadSegment {
                x1, z1, x2, z2,
                width: 4.4,
                paved: false,
                era_built: 1,
                surface: RoadSurface::DirtTrack,
                retired: false,
                street_name: "Old Hilltop Track".into(),
            });
        }

        // Era 2 Defensive Stone Walls geometry (r = 108m — offset by -half segment so all 4 Gatehouses center EXACTLY on x=0 / z=0!)
        let wall_r = 108.0f32;
        let wall_h = 6.2 + settle.fortifications as f32 * 1.1;
        let wall_segs = 16usize;
        for i in 0..wall_segs {
            let a0 = ((i as f32 - 0.5) / wall_segs as f32) * std::f32::consts::TAU;
            let a1 = ((i as f32 + 0.5) / wall_segs as f32) * std::f32::consts::TAU;
            let is_gate = i % 4 == 0;
            city.walls.push(WallSegment {
                x1: a0.cos() * wall_r,
                z1: a0.sin() * wall_r,
                x2: a1.cos() * wall_r,
                z2: a1.sin() * wall_r,
                height: wall_h,
                is_gate,
            });
        }

        // Central & Ward Monuments materialized from Stage 2 history
        for (idx, m_title) in settle.monuments.iter().take(4).enumerate() {
            let (mx, mz) = match idx {
                0 => (0.0, 0.0),
                1 => (42.0, -32.0),
                2 => (-42.0, 32.0),
                _ => (-42.0, -32.0),
            };
            let my = city.terrain_height(mx, mz);
            city.monuments.push(CityMonument {
                id: idx,
                name: m_title.clone(),
                inscription: format!(
                    "Erected in {} during the rule of {}. Commemorates: {}.",
                    settle.name, culture.name, m_title
                ),
                x: mx,
                z: mz,
                y: my,
                era: (idx as u8 + 1).min(4),
            });
        }
        if city.monuments.is_empty() {
            let my = city.terrain_height(0.0, 0.0);
            city.monuments.push(CityMonument {
                id: 0,
                name: format!("Foundation Obelisk of {}", settle.name),
                inscription: format!("Here {} laid the first hearthstone in Year {}.", culture.name, settle.founded_year),
                x: 0.0,
                z: 0.0,
                y: my,
                era: 1,
            });
        }

        // Strict collision-free parcel placement against EVERY active road, square, wall, river & building!
        let try_place = |city: &mut City,
                         rng: &mut Rng,
                         kind: BuildingKind,
                         name: String,
                         district: &str,
                         era: u8,
                         x: f32,
                         z: f32,
                         w: f32,
                         d: f32,
                         floors: u8,
                         facing: f32,
                         min_side_gap: f32,
                         history_note: String| -> bool {
            // 1. River channel clearance
            if city.has_river && (z - city.river_center_z(x)).abs() < 16.0 + d * 0.55 {
                return false;
            }
            // 2. Central plaza clearance (r = 19.5m disc)
            let rad = (w.max(d) * 0.5) + 1.2;
            let dist_c = (x * x + z * z).sqrt();
            if dist_c < 19.5 + rad * 0.68 {
                return false;
            }
            // 3. Ward cobblestone squares clearance
            for sq in &city.squares {
                let dsq = ((x - sq.x).powi(2) + (z - sq.z).powi(2)).sqrt();
                if dsq < sq.radius + rad * 0.70 {
                    return false;
                }
            }
            // 4. City rampart wall ring clearance
            if (dist_c - wall_r).abs() < 5.5 + rad * 0.72 {
                return false;
            }
            // 5. EXACT OBB-vs-Road-Segment clearance against EVERY active road!
            for r in &city.roads {
                if r.retired {
                    continue;
                }
                if obb_overlaps_segment(x, z, w, d, facing, r.x1, r.z1, r.x2, r.z2, r.width * 0.5, 0.55) {
                    return false;
                }
            }
            // 6. Keep clear of existing buildings (exact 2D SAT OBB separation with era-appropriate side gap!)
            for b in &city.buildings {
                let gap = min_side_gap.max(if b.era_built <= 2 && era <= 2 { 2.8 } else { 1.45 });
                if obb_overlaps_obb(x, z, w, d, facing, b.x, b.z, b.width, b.depth, b.facing, gap) {
                    return false;
                }
            }
            // 7. Keep doorway pad clear of other buildings & walls
            let door_off = d * 0.5 + 1.7;
            let door_x = x + facing.sin() * door_off;
            let door_z = z + facing.cos() * door_off;
            if ((door_x * door_x + door_z * door_z).sqrt() - wall_r).abs() < 3.8 {
                return false;
            }
            for b in &city.buildings {
                if b.contains_world(door_x, door_z) {
                    return false;
                }
            }

            let ground_y = city.terrain_height(x, z);
            let rebuilt_era = if era <= 2 && settle.rebuild_count > 0 && rng.chance(0.35) {
                Some((era + 1).min(4))
            } else {
                None
            };
            let (wall_color, upper_color, roof_color) =
                palette_for_building(kind, era, city.motif, rng);
            let floor_height = if matches!(kind, BuildingKind::Smithy | BuildingKind::Carpenter) && floors == 1 {
                4.6 // Tall open timber-raftered forge & joinery hall!
            } else if matches!(kind, BuildingKind::Keep | BuildingKind::Archive | BuildingKind::MarketHall | BuildingKind::GuildHall) {
                3.8
            } else if matches!(kind, BuildingKind::Tavern | BuildingKind::Guardhouse | BuildingKind::School) {
                3.5
            } else {
                3.4
            };
            let (upper_layout, props, workstations, stairs, interior_walls, interior_doors, rented_bed_local) =
                generate_interior_layout(kind, w, d, floors, rng);

            // Derive the real street name from the nearest active road segment!
            let mut best_st = "Outskirts Track".to_string();
            let mut best_d = f32::MAX;
            for r in &city.roads {
                if r.retired {
                    continue;
                }
                let vx = r.x2 - r.x1;
                let vz = r.z2 - r.z1;
                let l2 = (vx * vx + vz * vz).max(0.01);
                let t = (((door_x - r.x1) * vx + (door_z - r.z1) * vz) / l2).clamp(0.0, 1.0);
                let cx = r.x1 + vx * t;
                let cz = r.z1 + vz * t;
                let dist = ((door_x - cx).powi(2) + (door_z - cz).powi(2)).sqrt();
                if dist < best_d {
                    best_d = dist;
                    best_st = r.street_name.clone();
                }
            }

            let id = city.buildings.len();
            city.buildings.push(Building {
                id,
                name,
                kind,
                district: district.to_string(),
                street_name: best_st,
                era_built: era,
                rebuilt_era,
                history_note,
                x,
                z,
                ground_y,
                width: w,
                depth: d,
                floors,
                floor_height,
                upper_layout,
                facing,
                door_x,
                door_z,
                wall_color,
                upper_color,
                roof_color,
                props,
                workstations,
                stairs,
                interior_walls,
                interior_doors,
                rented_bed_local,
            });
            true
        };

        // Helper: retire any Era 1-2 track superseded by newer avenues or civic halls (converting clean outer stub into an OldScar!)
        let mut retired_tracks_count = 0usize;
        let retire_superseded_tracks = |city: &mut City, retired_count: &mut usize| {
            // Convert Era 1 winding dirt shortcuts into retired mossy scars trimmed cleanly outside the inner 28m plaza/halls
            let mut next_roads = Vec::with_capacity(city.roads.len());
            for r in city.roads.drain(..) {
                if r.era_built == 1 && !r.retired {
                    *retired_count += 1;
                    // Keep short mossy outer-stub scars on two diagonal tracks so players can trace old Era 1 paths!
                    let len = ((r.x2 - r.x1).powi(2) + (r.z2 - r.z1).powi(2)).sqrt();
                    let is_diag = (r.x1.abs() > 25.0) && (r.z1.abs() > 25.0);
                    if is_diag && len > 20.0 {
                        // Trim back to an outer stub (t = 0.0 .. 0.36) well outside core halls & inner ring
                        let sx2 = r.x1 + (r.x2 - r.x1) * 0.34;
                        let sz2 = r.z1 + (r.z2 - r.z1) * 0.34;
                        next_roads.push(RoadSegment {
                            x1: r.x1,
                            z1: r.z1,
                            x2: sx2,
                            z2: sz2,
                            width: 3.4,
                            paved: false,
                            era_built: 1,
                            surface: RoadSurface::OldScar,
                            retired: true,
                            street_name: "Old Hilltop Track".into(),
                        });
                    }
                    // Otherwise fully demolished & replaced by the Era 2 paved street network!
                } else {
                    next_roads.push(r);
                }
            }
            city.roads = next_roads;
        };

        // =====================================================================
        // ERA 2 (Walled Medieval Town): Grand Cross Boulevards, Inner Ring & Core Halls
        // =====================================================================
        retire_superseded_tracks(&mut city, &mut retired_tracks_count);

        // Grand Paved Cross Boulevards split cleanly at Central Plaza with distinct historic avenue names!
        city.roads.push(RoadSegment {
            x1: 0.0, z1: -225.0, x2: 0.0, z2: 0.0,
            width: 8.4, paved: true, era_built: 2, surface: RoadSurface::Boulevard, retired: false,
            street_name: "Northgate Avenue".into(),
        });
        city.roads.push(RoadSegment {
            x1: 0.0, z1: 0.0, x2: 0.0, z2: 225.0,
            width: 8.4, paved: true, era_built: 2, surface: RoadSurface::Boulevard, retired: false,
            street_name: "Southbridge Avenue".into(),
        });
        city.roads.push(RoadSegment {
            x1: -225.0, z1: 0.0, x2: 0.0, z2: 0.0,
            width: 8.4, paved: true, era_built: 2, surface: RoadSurface::Boulevard, retired: false,
            street_name: "Westforge Road".into(),
        });
        city.roads.push(RoadSegment {
            x1: 0.0, z1: 0.0, x2: 225.0, z2: 0.0,
            width: 8.4, paved: true, era_built: 2, surface: RoadSurface::Boulevard, retired: false,
            street_name: "Eastmarket Road".into(),
        });

        // Era 2 Polygonal Inner Ring Road inside the medieval walls (r = 74m)
        let ring_pts = 8usize;
        let ring_r = 74.0f32;
        let ring_names = [
            "Market Ring", "Market Ring",
            "Rivergate Walk", "Rivergate Walk",
            "Foundry Ring", "Foundry Ring",
            "Highgate Walk", "Highgate Walk",
        ];
        for i in 0..ring_pts {
            let a0 = (i as f32 / ring_pts as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / ring_pts as f32) * std::f32::consts::TAU;
            city.roads.push(RoadSegment {
                x1: a0.cos() * ring_r,
                z1: a0.sin() * ring_r,
                x2: a1.cos() * ring_r,
                z2: a1.sin() * ring_r,
                width: 5.8,
                paved: true,
                era_built: 2,
                surface: RoadSurface::WardLane,
                retired: false,
                street_name: ring_names[i % ring_names.len()].into(),
            });
        }

        // =====================================================================
        // ERA 3 (Urban Renewal): Ward Cobblestone Squares & Straight Trade Connectors
        // =====================================================================
        city.squares.push(WardSquare { x: -42.0, z: -32.0, radius: 8.5, name: "Artisan Quarter Square".into() });
        city.squares.push(WardSquare { x: 42.0, z: 32.0, radius: 8.5, name: "Market Ward Well Square".into() });
        city.squares.push(WardSquare { x: -42.0, z: 32.0, radius: 8.5, name: "Tavern Courtyard".into() });

        // Straight Era 3 ward connector lanes linking the grand avenues cleanly to the Inner Ring
        let ward_lanes = [
            (-42.0, 0.0, -42.0, -60.0, "Alder Lane"),
            (42.0, 0.0, 42.0, -60.0, "Copper Row"),
            (-42.0, 0.0, -42.0, 60.0, "Lantern Street"),
            (42.0, 0.0, 42.0, 60.0, "Hearthside Road"),
        ];
        for (x1, z1, x2, z2, sname) in ward_lanes {
            city.roads.push(RoadSegment {
                x1, z1, x2, z2,
                width: 4.6,
                paved: true,
                era_built: 3,
                surface: RoadSurface::WardLane,
                retired: false,
                street_name: sname.into(),
            });
        }

        // =====================================================================
        // ERA 4 (Modern Suburbs): Outer Boulevard Ring & Radial Farmstead Tracks
        // =====================================================================
        let outer_r = 156.0f32;
        for i in 0..12 {
            let a0 = (i as f32 / 12.0) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / 12.0) * std::f32::consts::TAU;
            let z0 = a0.sin() * outer_r;
            let z1 = a1.sin() * outer_r;
            if z0 < 118.0 && z1 < 118.0 {
                let mid_x = (a0.cos() + a1.cos()) * 0.5 * outer_r;
                let mid_z = (z0 + z1) * 0.5;
                let sname = if mid_z < -85.0 {
                    "Northwall Boulevard"
                } else if mid_x > 0.0 {
                    "Eastmeadow Boulevard"
                } else {
                    "Westwood Boulevard"
                };
                city.roads.push(RoadSegment {
                    x1: a0.cos() * outer_r,
                    z1: z0,
                    x2: a1.cos() * outer_r,
                    z2: z1,
                    width: 5.0,
                    paved: true,
                    era_built: 4,
                    surface: RoadSurface::WardLane,
                    retired: false,
                    street_name: sname.into(),
                });
            }
        }
        // Era 4 radial farmstead dirt tracks extending beyond the Outer Boulevard
        let rad_tracks = [
            (38.0f32, "Stonebridge Way"),
            (142.0f32, "Tanner's Track"),
            (218.0f32, "Mill Walk"),
            (322.0f32, "Vesper Lane"),
        ];
        for (ang_deg, sname) in rad_tracks {
            let a = ang_deg.to_radians();
            let x1 = a.cos() * outer_r;
            let z1 = a.sin() * outer_r;
            let x2 = a.cos() * 215.0;
            let z2 = a.sin() * 215.0;
            if z1 < 112.0 && z2 < 112.0 {
                city.roads.push(RoadSegment {
                    x1, z1, x2, z2,
                    width: 4.2,
                    paved: false,
                    era_built: 4,
                    surface: RoadSurface::DirtTrack,
                    retired: false,
                    street_name: sname.into(),
                });
            }
        }

        // =====================================================================
        // Place Era 1–3 Civic & Guild Anchor Landmarks (Stage 7 Hybrid Scale!)
        // =====================================================================
        let tavern_names = [
            "The Gilded Lantern",
            "The Copper Anchor",
            "The Hearth & Hound",
            "The Old Milestone",
            "The Silver Stag",
        ];
        let anchors: Vec<(BuildingKind, String, &str, u8, f32, f32, f32, f32, u8, f32, String)> = vec![
            (
                BuildingKind::Keep,
                format!("Citadel of {}", settle.name),
                "Old Core",
                1,
                -19.5, -31.0, 20.0, 18.0, 3, std::f32::consts::FRAC_PI_2,
                format!("Original stone keep raised in Year {} by {} with a double-height great hall and upper council chamber.", settle.founded_year, culture.name),
            ),
            (
                BuildingKind::Archive,
                format!("Grand Archive of {}", settle.name),
                "Old Core",
                2,
                17.5, -31.0, 18.0, 15.0, 2, -std::f32::consts::FRAC_PI_2,
                "Houses the city's census rolls, genealogies, and upper mezzanine chronicles of distant lands.".into(),
            ),
            (
                BuildingKind::MarketHall,
                format!("{} Exchange Hall", settle.primary_export),
                "Market Ward",
                2,
                18.0, 31.0, 19.0, 15.0, 2, -std::f32::consts::FRAC_PI_2,
                format!("Covered guild hall with an overhead counting gallery where {} and regional imports are weighed and taxed.", settle.primary_export.to_lowercase()),
            ),
            (
                BuildingKind::Tavern,
                format!("{} Tavern", rng.choose(&tavern_names).unwrap()),
                "Market Ward",
                2,
                -17.0, 31.0, 16.0, 13.0, 2, std::f32::consts::FRAC_PI_2,
                "Built atop an ancient stone cellar with upstairs guest chambers; the hub of evening rumors.".into(),
            ),
            (
                BuildingKind::GuildHall,
                format!("Hall of the {} Guild", settle.primary_export),
                "Old Core",
                3,
                -17.5, -54.0, 17.5, 14.5, 2, std::f32::consts::FRAC_PI_2,
                "Meeting hall of master artisans and trade charter holders, crowned by an upper mezzanine gallery.".into(),
            ),
            (
                BuildingKind::Guardhouse,
                "Northgate Watchhouse".into(),
                "Old Core",
                2,
                16.5, -88.0, 13.5, 12.0, 2, -std::f32::consts::FRAC_PI_2,
                "Garrison post overlooking incoming caravans at the North Gate, with the Watch Captain's office upstairs.".into(),
            ),
            (
                BuildingKind::School,
                "St. Alden Scriptorium".into(),
                "Old Core",
                3,
                56.0, -15.5, 14.5, 11.5, 2, 0.0,
                "Where clerks, apprentices, and guild children learn letters and reckoning across two floors.".into(),
            ),
            (
                BuildingKind::Smithy,
                "Emberforge Smithy".into(),
                "Artisan Quarter",
                2,
                -56.0, -15.5, 14.0, 11.5, 1, 0.0,
                "High-raftered forge hall whose fire has burned for four generations.".into(),
            ),
            (
                BuildingKind::Bakery,
                "Golden Crust Bakehouse".into(),
                "Market Ward",
                2,
                16.5, 54.0, 13.5, 11.5, 2, -std::f32::consts::FRAC_PI_2,
                "Brick ovens feeding the Market Ward every dawn, with flour storage and master's loft upstairs.".into(),
            ),
            (
                BuildingKind::Apothecary,
                "Nightshade & Mint Apothecary".into(),
                "Market Ward",
                3,
                56.0, 15.5, 12.5, 10.5, 2, std::f32::consts::PI,
                "Stocks dried herbs, tonics, and rare spices with an upstairs herb-drying loft.".into(),
            ),
            (
                BuildingKind::Weaver,
                "Loomwright's Hall".into(),
                "Artisan Quarter",
                2,
                -56.0, 15.5, 14.0, 11.5, 2, std::f32::consts::PI,
                "Dyes wool and linen below and stores prized bolts in its upstairs loft.".into(),
            ),
            (
                BuildingKind::Carpenter,
                "Oakbeam Joinery".into(),
                "Artisan Quarter",
                3,
                -16.5, 54.0, 14.0, 11.5, 1, std::f32::consts::FRAC_PI_2,
                "Spacious raftered hall where timber beams and furniture are crafted from highland woods.".into(),
            ),
            (
                BuildingKind::Tavern,
                "The Wayfarer's Rest Inn".into(),
                "Northgate Suburb",
                4,
                -17.0, -128.0, 16.0, 13.0, 2, std::f32::consts::FRAC_PI_2,
                "First stop for travelers arriving from the regional road, offering a warm taproom below and rented bedrooms upstairs.".into(),
            ),
            (
                BuildingKind::Warehouse,
                "Rivergate Bonded Stores".into(),
                "River Ward",
                3,
                16.5, 88.0, 15.0, 11.5, 2, -std::f32::consts::FRAC_PI_2,
                "Stores grain sacks, salt barrels, and regional caravan cargo across two timber decks.".into(),
            ),
        ];

        for (kind, name, dist, era, x, z, w, d, fl, fac, note) in anchors {
            try_place(&mut city, &mut rng, kind, name, dist, era, x, z, w, d, fl, fac, 2.2, note);
        }

        // Helper: generate ordered street-fronting candidate parcels along active roads!
        // Every parcel's front doorway (+Z local) faces perpendicularly STRAIGHT onto its road, carrying its REAL street name!
        let collect_frontage_lots = |roads: &[RoadSegment], r_min: f32, r_max: f32, step_len: f32, setback_min: f32, setback_max: f32, rng: &mut Rng|
            -> Vec<(f32, f32, f32, f32, String)> // (x, z, facing, setback_used, street_name)
        {
            let mut lots = Vec::new();
            for r in roads {
                if r.retired {
                    continue;
                }
                let dx = r.x2 - r.x1;
                let dz = r.z2 - r.z1;
                let len = (dx * dx + dz * dz).sqrt();
                if len < 10.0 {
                    continue;
                }
                let ux = dx / len;
                let uz = dz / len;
                let count = ((len - 6.0) / step_len).floor().max(1.0) as usize;
                for s in 0..=count {
                    let dist_along = 4.0 + (s as f32) * step_len;
                    if dist_along > len - 4.0 {
                        break;
                    }
                    let px = r.x1 + ux * dist_along;
                    let pz = r.z1 + uz * dist_along;
                    let rc = (px * px + pz * pz).sqrt();
                    if rc < r_min || rc > r_max {
                        continue;
                    }
                    for side in [-1.0f32, 1.0f32] {
                        let nx = -uz * side;
                        let nz = ux * side;
                        let setback = rng.range_f32(setback_min, setback_max);
                        let facing = (-nx).atan2(-nz);
                        let curb_off = r.width * 0.5 + setback;
                        lots.push((px + nx * curb_off, pz + nz * curb_off, facing, setback, r.street_name.clone()));
                    }
                }
            }
            rng.shuffle(&mut lots);
            lots
        };

        // Helper: place a building cleanly on a frontage lot (pushing back by depth * 0.5 along outward normal)
        let place_on_frontage = |city: &mut City,
                                 rng: &mut Rng,
                                 lots: &[(f32, f32, f32, f32, String)],
                                 kind: BuildingKind,
                                 name: String,
                                 dist: &str,
                                 era: u8,
                                 w: f32,
                                 d: f32,
                                 fl: u8,
                                 min_gap: f32,
                                 note: String| -> bool {
            for (cx_curb, cz_curb, facing, _sb, _st) in lots {
                let bx = cx_curb - facing.sin() * (d * 0.5);
                let bz = cz_curb - facing.cos() * (d * 0.5);
                if try_place(city, rng, kind, name.clone(), dist, era, bx, bz, w, d, fl, *facing, min_gap, note.clone()) {
                    return true;
                }
            }
            false
        };

        // 5. Additional Ward Workshops (Era 2–4) placed strictly fronting streets (Stage 7 enlarged footprints!)
        let inner_shop_lots = collect_frontage_lots(&city.roads, 32.0, 98.0, 14.0, 1.6, 3.0, &mut rng);
        let outer_shop_lots = collect_frontage_lots(&city.roads, 118.0, 185.0, 15.0, 2.0, 4.0, &mut rng);

        let extra_workplaces = [
            (BuildingKind::Smithy, "Ironcrest Forge", "Artisan Quarter", 3),
            (BuildingKind::Smithy, "Southgate Horseshoe Works", "Outer Suburb", 4),
            (BuildingKind::Bakery, "Millstone Bakery", "Outer Suburb", 4),
            (BuildingKind::Bakery, "Hearthstone Bakehouse", "River Ward", 4),
            (BuildingKind::Weaver, "Shuttle & Spindle", "Artisan Quarter", 3),
            (BuildingKind::Weaver, "Linen & Indigo Looms", "Outer Suburb", 4),
            (BuildingKind::Carpenter, "Riverbend Timberworks", "River Ward", 4),
            (BuildingKind::Carpenter, "Wheelwright's Yard", "Outer Suburb", 4),
            (BuildingKind::Apothecary, "Belladonna & Sage", "Outer Suburb", 4),
            (BuildingKind::School, "Market Ward Scriptorium", "Market Ward", 4),
            (BuildingKind::GuildHall, "Mercers' Counting House", "Market Ward", 3),
            (BuildingKind::Warehouse, "South Wharf Depot", "River Ward", 4),
            (BuildingKind::Warehouse, "Eastgate Grain Stores", "Outer Suburb", 4),
            (BuildingKind::Tavern, "The Bridgekeeper's Cup", "River Ward", 4),
            (BuildingKind::MarketHall, "Westgate Produce Stalls", "Outer Suburb", 4),
            (BuildingKind::Guardhouse, "Southbridge Watch", "River Ward", 3),
        ];
        for (kind, title, dist, era) in extra_workplaces {
            let (w, d) = if matches!(kind, BuildingKind::Tavern | BuildingKind::MarketHall | BuildingKind::GuildHall) {
                (rng.range_f32(14.5, 16.5), rng.range_f32(12.0, 13.5))
            } else {
                (rng.range_f32(11.8, 14.0), rng.range_f32(10.0, 11.6))
            };
            let fl = if matches!(kind, BuildingKind::Smithy | BuildingKind::Carpenter) { 1 } else { 2 };
            let lots = if era <= 3 { &inner_shop_lots } else { &outer_shop_lots };
            let placed = place_on_frontage(
                &mut city,
                &mut rng,
                lots,
                kind,
                title.to_string(),
                dist,
                era,
                w,
                d,
                fl,
                2.0,
                format!("Established in Era {era} fronting the streets of {dist}."),
            );
            if !placed {
                // Fallback to the other ring's frontage lots if inner ward was packed
                let alt = if era <= 3 { &outer_shop_lots } else { &inner_shop_lots };
                place_on_frontage(
                    &mut city,
                    &mut rng,
                    alt,
                    kind,
                    title.to_string(),
                    dist,
                    era,
                    w,
                    d,
                    fl,
                    1.8,
                    format!("Established in Era {era} fronting the streets of {dist}."),
                );
            }
        }

        // 6. Hybrid Era Residential Growth (houses inherit the REAL street they front, keeping organic medieval build numbers!):
        let mut house_num = 1usize;

        // 6a. Era 2 Founding Townhouses (generous early yards)
        let era2_yard_lots = collect_frontage_lots(&city.roads, 30.0, 72.0, 14.0, 3.0, 4.8, &mut rng);
        for (cx_curb, cz_curb, facing, _, st_name) in &era2_yard_lots {
            if house_num > 18 {
                break;
            }
            let w = rng.range_f32(9.2, 11.0);
            let d = rng.range_f32(8.5, 10.0);
            let bx = cx_curb - facing.sin() * (d * 0.5);
            let bz = cz_curb - facing.cos() * (d * 0.5);
            let dist = if bx > 0.0 && bz > 0.0 { "Market Ward" } else if bx < 0.0 { "Artisan Quarter" } else { "Old Core" };
            if try_place(
                &mut city, &mut rng, BuildingKind::House, format!("{house_num} {st_name}"), dist, 2,
                bx, bz, w, d, 2, *facing, 3.0, format!("Early Era 2 stone townhouse set back with a front yard on {st_name}."),
            ) {
                house_num += 1;
            }
        }

        // 6b. Era 3 Dense Inner-Wall Street-Fronting Rowhouses (hugging the curb!)
        let era3_row_lots = collect_frontage_lots(&city.roads, 28.0, 99.0, 10.0, 0.9, 1.5, &mut rng);
        for (cx_curb, cz_curb, facing, _, st_name) in &era3_row_lots {
            if city.buildings.len() >= 84 {
                break;
            }
            let w = rng.range_f32(8.4, 9.8);
            let d = rng.range_f32(7.8, 9.2);
            let fl = 2;
            let bx = cx_curb - facing.sin() * (d * 0.5);
            let bz = cz_curb - facing.cos() * (d * 0.5);
            let dist = if bx > 0.0 && bz > 0.0 { "Market Ward" } else if bx < 0.0 { "Artisan Quarter" } else { "Old Core" };
            if try_place(
                &mut city, &mut rng, BuildingKind::House, format!("{house_num} {st_name}"), dist, 3,
                bx, bz, w, d, fl, *facing, 1.5, format!("Era 3 street-fronting rowhouse on {st_name} in {dist}."),
            ) {
                house_num += 1;
            }
        }

        // 6c. Era 4 Suburban Homes fronting the Outer Boulevard, Cross Avenues & Radial Tracks!
        let era4_suburb_lots = collect_frontage_lots(&city.roads, 118.0, 194.0, 12.0, 1.5, 3.2, &mut rng);
        for (cx_curb, cz_curb, facing, _, st_name) in &era4_suburb_lots {
            if city.buildings.len() >= 145 {
                break;
            }
            let w = rng.range_f32(8.4, 10.4);
            let d = rng.range_f32(7.6, 9.2);
            let fl = if rng.chance(0.65) { 2 } else { 1 };
            let bx = cx_curb - facing.sin() * (d * 0.5);
            let bz = cz_curb - facing.cos() * (d * 0.5);
            let dist = if bz > 98.0 { "River Ward" } else { "Outer Suburb" };
            if try_place(
                &mut city, &mut rng, BuildingKind::House, format!("{house_num} {st_name}"), dist, 4,
                bx, bz, w, d, fl, *facing, 2.2, format!("Era 4 suburban home fronting {st_name}."),
            ) {
                house_num += 1;
            }
        }

        // 7. Outskirts: 10 Farmsteads (open yards along outer tracks) + 2 Explorable Ancient Ruins
        for i in 0..10 {
            for _ in 0..35 {
                let ang = (i as f32 / 10.0) * std::f32::consts::TAU + rng.range_f32(-0.2, 0.2);
                let rad = rng.range_f32(194.0, 232.0);
                let x = ang.cos() * rad;
                let z = ang.sin() * rad;
                let facing = (-x).atan2(-z);
                let farm_name = format!("{} Stead", culture.gen_surname(&mut rng));
                if try_place(
                    &mut city,
                    &mut rng,
                    BuildingKind::Farmhouse,
                    farm_name,
                    "Outskirts",
                    4,
                    x,
                    z,
                    11.5,
                    9.5,
                    1,
                    facing,
                    4.5,
                    "Supplies grain, vegetables, and milk to the city markets.".into(),
                ) {
                    break;
                }
            }
        }

        let ruin_spots = [(-196.0, -182.0, "Old Watchtower Ruin"), (198.0, -172.0, "Sunken Shrine of the First Era")];
        for (rx, rz, rname) in ruin_spots {
            try_place(
                &mut city,
                &mut rng,
                BuildingKind::Ruin,
                rname.to_string(),
                "Outskirts",
                1,
                rx,
                rz,
                13.5,
                13.5,
                1,
                0.4,
                3.5,
                format!("Weathered Era 1 stonework predating the inner walls of {}.", settle.name),
            );
        }

        // Trim/drop any retired OldScar that ended up beneath an Era 2-4 building so scars stop cleanly outside walls!
        city.roads.retain(|r| {
            if !r.retired {
                return true;
            }
            !city.buildings.iter().any(|b| {
                obb_overlaps_segment(b.x, b.z, b.width, b.depth, b.facing, r.x1, r.z1, r.x2, r.z2, r.width * 0.45, 0.4)
            })
        });

        // 8. Scatter stylized trees in parks and outskirts (strictly clear of ALL roads, buildings, river & squares!)
        for _ in 0..240 {
            let x = rng.range_f32(-242.0, 242.0);
            let z = rng.range_f32(-242.0, 242.0);
            let r = (x * x + z * z).sqrt();
            if r < 22.0 || (r > 28.0 && r < 114.0 && rng.chance(0.85)) {
                continue;
            }
            if city.has_river && (z - city.river_center_z(x)).abs() < 15.0 {
                continue;
            }
            let hits_road = city.roads.iter().any(|rd| {
                !rd.retired && obb_overlaps_segment(x, z, 2.2, 2.2, 0.0, rd.x1, rd.z1, rd.x2, rd.z2, rd.width * 0.5, 1.4)
            });
            if hits_road {
                continue;
            }
            let clear = city.buildings.iter().all(|b| {
                let dx = b.x - x;
                let dz = b.z - z;
                dx * dx + dz * dz > (b.width.max(b.depth) * 0.65 + 4.8).powi(2)
            });
            if clear {
                let y = city.terrain_height(x, z);
                city.trees.push(TreeProp {
                    x,
                    z,
                    y,
                    scale: rng.range_f32(0.8, 1.55),
                });
            }
        }

        // 8b. Street Food Carts, Town Wells (centered in Ward Squares!), and Plaza/Avenue Benches
        let fixture_specs: Vec<(FixtureKind, &str, f32, f32, f32)> = vec![
            (FixtureKind::FoodCart, "Plaza Stew & Pie Cart", 12.0, 12.0, -2.35),
            (FixtureKind::FoodCart, "Market Ward Loaf & Skewer Cart", 38.5, 28.0, std::f32::consts::PI),
            (FixtureKind::FoodCart, "Northgate Wayfarer Soup Cart", -6.8, -88.0, std::f32::consts::FRAC_PI_2),
            (FixtureKind::TownWell, "Old Core Stone Well", -12.5, -12.5, 0.0),
            (FixtureKind::TownWell, "Artisan Quarter Well", -42.0, -32.0, 0.0),
            (FixtureKind::TownWell, "Market Ward Well", 42.0, 32.0, 0.0),
            (FixtureKind::Bench, "South Plaza Bench", 0.0, 14.8, std::f32::consts::PI),
            (FixtureKind::Bench, "East Plaza Bench", 14.8, 0.0, -std::f32::consts::FRAC_PI_2),
            (FixtureKind::Bench, "West Plaza Bench", -14.8, 0.0, std::f32::consts::FRAC_PI_2),
            (FixtureKind::Bench, "North Plaza Bench", 0.0, -14.8, 0.0),
            (FixtureKind::Bench, "North Avenue Bench", 5.6, -42.0, -std::f32::consts::FRAC_PI_2),
            (FixtureKind::Bench, "South Avenue Bench", -5.6, 42.0, std::f32::consts::FRAC_PI_2),
            (FixtureKind::Bench, "East Avenue Bench", 44.0, -5.6, 0.0),
            (FixtureKind::Bench, "West Avenue Bench", -44.0, 5.6, std::f32::consts::PI),
        ];
        for (kind, name, fx, fz, rot_y) in fixture_specs {
            let fy = city.terrain_height(fx, fz);
            let id = city.fixtures.len();
            city.fixtures.push(StreetFixture {
                id,
                kind,
                name: name.to_string(),
                x: fx,
                y: fy,
                z: fz,
                rot_y,
            });
        }

        // 8c. Carved Wooden Directional Fingerposts (Central Plaza & 4 Gates) + Corner Street-Name Posts!
        let aim = |px: f32, pz: f32, tx: f32, tz: f32| -> f32 { (-(tz - pz)).atan2(tx - px) };
        let signpost_specs: Vec<(f32, f32, &str, Vec<(&str, f32)>)> = vec![
            // North Gate Fingerpost (right beside player spawn so Wayfarer sees their Inn & city wards immediately!)
            (
                6.2, -118.0, "fingerpost",
                vec![
                    ("Wayfarer's Rest Inn", aim(6.2, -118.0, -17.0, -128.0)),
                    ("Central Plaza & Keep", aim(6.2, -118.0, 0.0, 0.0)),
                    ("Northgate Watch", aim(6.2, -118.0, 16.5, -88.0)),
                ],
            ),
            // Central Plaza North-East Fingerpost
            (
                13.5, -13.5, "fingerpost",
                vec![
                    ("North Gate & Inn", aim(13.5, -13.5, 0.0, -124.0)),
                    ("Grand Archive", aim(13.5, -13.5, 17.5, -31.0)),
                    ("Citadel & Guild Hall", aim(13.5, -13.5, -19.5, -31.0)),
                    ("Eastmarket Road", aim(13.5, -13.5, 114.0, 0.0)),
                ],
            ),
            // Central Plaza South-West Fingerpost
            (
                -13.5, 13.5, "fingerpost",
                vec![
                    ("South Bridge & River", aim(-13.5, 13.5, 0.0, 140.0)),
                    ("Market Hall & Bakery", aim(-13.5, 13.5, 18.0, 31.0)),
                    ("Artisan Quarter & Smithy", aim(-13.5, 13.5, -56.0, -15.5)),
                    ("Tavern Courtyard", aim(-13.5, 13.5, -17.0, 31.0)),
                ],
            ),
            // South Gate / Bridge Approach Fingerpost
            (
                6.2, 116.0, "fingerpost",
                vec![
                    ("Central Plaza", aim(6.2, 116.0, 0.0, 0.0)),
                    ("South Bridge & Farms", aim(6.2, 116.0, 0.0, 165.0)),
                    ("Rivergate Stores", aim(6.2, 116.0, 16.5, 88.0)),
                ],
            ),
            // East Gate & West Gate Fingerposts
            (
                116.0, -6.2, "fingerpost",
                vec![
                    ("Central Plaza", aim(116.0, -6.2, 0.0, 0.0)),
                    ("Eastmeadow Suburb", aim(116.0, -6.2, 165.0, 0.0)),
                ],
            ),
            (
                -116.0, 6.2, "fingerpost",
                vec![
                    ("Central Plaza", aim(-116.0, 6.2, 0.0, 0.0)),
                    ("Westwood Suburb", aim(-116.0, 6.2, -165.0, 0.0)),
                ],
            ),
            // Carved Street-Name Corner Posts at the 4 inner ward crossroads & inner ring junctions
            (-37.8, -5.6, "street_post", vec![("Westforge Road", 0.0), ("Alder Lane", std::f32::consts::FRAC_PI_2)]),
            (37.8, -5.6, "street_post", vec![("Eastmarket Road", 0.0), ("Copper Row", std::f32::consts::FRAC_PI_2)]),
            (-37.8, 5.6, "street_post", vec![("Westforge Road", 0.0), ("Lantern Street", -std::f32::consts::FRAC_PI_2)]),
            (37.8, 5.6, "street_post", vec![("Eastmarket Road", 0.0), ("Hearthside Road", -std::f32::consts::FRAC_PI_2)]),
            (5.6, -70.0, "street_post", vec![("Northgate Ave", std::f32::consts::FRAC_PI_2), ("Highgate Walk", 0.0)]),
            (-5.6, 70.0, "street_post", vec![("Southbridge Ave", -std::f32::consts::FRAC_PI_2), ("Rivergate Walk", 0.0)]),
        ];
        for (sx, sz, skind, arms) in signpost_specs {
            let sy = city.terrain_height(sx, sz);
            let id = city.signposts.len();
            city.signposts.push(Signpost {
                id,
                x: sx,
                y: sy,
                z: sz,
                kind: skind.to_string(),
                arms: arms.into_iter().map(|(lbl, yw)| (lbl.to_string(), yw)).collect(),
            });
        }

        // 9. Compile Era Summary (documenting real road retirements & urban renewal!) & build 2D A* street nav grid
        city.era_summary = vec![
            format!("Era 1 (Founding, Y{}): Stone keep, central shrine, and crooked hilltop dirt tracks laid by {} with wide early yards.", settle.founded_year, culture.name),
            format!("Era 2 (Guild Walls): Retired {retired_tracks_count} superseded Era 1 tracks to pave the Grand Cross Boulevards, Inner Ring Road, stone ramparts, and market halls."),
            format!("Era 3 (Urban Renewal & Infill): Carved 3 cobblestone ward squares and straight trade connectors; packed street-fronting rowhouses inside the walls ({} historical rebuilds).", settle.rebuild_count),
            format!("Era 4 (Modern City, Y{}): Extended the Outer Boulevard & farm tracks for {} enterable street-fronting buildings trading in {}.", region.current_year, city.buildings.len(), settle.primary_export),
        ];
        city.nav = CityNavGrid::build(&city);

        city
    }

    pub fn to_json(&self) -> Json {
        let mut root = Json::obj();
        root.push_kv("name", Json::str(&self.name));
        root.push_kv("culture_name", Json::str(&self.culture_name));
        root.push_kv("motif", Json::str(self.motif.as_str()));
        root.push_kv("primary_export", Json::str(&self.primary_export));
        root.push_kv("founded_year", Json::Int(self.founded_year as i64));
        root.push_kv("current_year", Json::Int(self.current_year as i64));
        root.push_kv("has_river", Json::Bool(self.has_river));
        root.push_kv("has_harbor", Json::Bool(self.has_harbor));
        root.push_kv("river_z_offset", f32_round(self.river_z_offset, 10.0));
        root.push_kv("spawn", Json::arr(vec![
            f32_round(self.spawn_x, 10.0),
            f32_round(self.terrain_height(self.spawn_x, self.spawn_z), 100.0),
            f32_round(self.spawn_z, 10.0),
        ]));
        root.push_kv("era_summary", Json::arr(self.era_summary.iter().map(|s| Json::str(s)).collect()));

        let b_json = self.buildings.iter().map(|b| {
            let mut o = Json::obj();
            o.push_kv("id", Json::Int(b.id as i64));
            o.push_kv("name", Json::str(&b.name));
            o.push_kv("kind", Json::str(b.kind.as_str()));
            o.push_kv("district", Json::str(&b.district));
            o.push_kv("street", Json::str(&b.street_name));
            o.push_kv("era_built", Json::Int(b.era_built as i64));
            o.push_kv("rebuilt_era", match b.rebuilt_era {
                Some(e) => Json::Int(e as i64),
                None => Json::Null,
            });
            o.push_kv("history_note", Json::str(&b.history_note));
            o.push_kv("x", f32_round(b.x, 100.0));
            o.push_kv("z", f32_round(b.z, 100.0));
            o.push_kv("y", f32_round(b.ground_y, 100.0));
            o.push_kv("w", f32_round(b.width, 100.0));
            o.push_kv("d", f32_round(b.depth, 100.0));
            o.push_kv("floors", Json::Int(b.floors as i64));
            o.push_kv("fh", f32_round(b.floor_height, 100.0));
            o.push_kv("upper_layout", Json::str(&b.upper_layout));
            o.push_kv("facing", f32_round(b.facing, 1000.0));
            o.push_kv("door", Json::arr(vec![f32_round(b.door_x, 100.0), f32_round(b.door_z, 100.0)]));
            o.push_kv("bed", match b.rented_bed_local {
                Some((bx, bz, bf)) => Json::arr(vec![f32_round(bx, 100.0), f32_round(bz, 100.0), Json::Int(bf as i64)]),
                None => Json::Null,
            });
            o.push_kv("wc", Json::arr(vec![Json::Int(b.wall_color[0] as i64), Json::Int(b.wall_color[1] as i64), Json::Int(b.wall_color[2] as i64)]));
            o.push_kv("uc", Json::arr(vec![Json::Int(b.upper_color[0] as i64), Json::Int(b.upper_color[1] as i64), Json::Int(b.upper_color[2] as i64)]));
            o.push_kv("rc", Json::arr(vec![Json::Int(b.roof_color[0] as i64), Json::Int(b.roof_color[1] as i64), Json::Int(b.roof_color[2] as i64)]));
            o.push_kv("props", Json::arr(b.props.iter().map(|p| {
                let mut po = Json::obj();
                po.push_kv("k", Json::str(&p.kind));
                po.push_kv("fl", Json::Int(p.floor as i64));
                po.push_kv("x", f32_round(p.lx, 100.0));
                po.push_kv("z", f32_round(p.lz, 100.0));
                po.push_kv("r", f32_round(p.rot_y, 100.0));
                po.push_kv("w", f32_round(p.w, 100.0));
                po.push_kv("d", f32_round(p.d, 100.0));
                po.push_kv("s", Json::Bool(p.solid));
                po
            }).collect()));
            o.push_kv("stairs", Json::arr(b.stairs.iter().map(|st| {
                let mut so = Json::obj();
                so.push_kv("from", Json::Int(st.from_floor as i64));
                so.push_kv("x", f32_round(st.lx, 100.0));
                so.push_kv("zb", f32_round(st.z_bottom, 100.0));
                so.push_kv("zt", f32_round(st.z_top, 100.0));
                so.push_kv("w", f32_round(st.width, 100.0));
                so
            }).collect()));
            o.push_kv("iwalls", Json::arr(b.interior_walls.iter().map(|iw| {
                let mut io = Json::obj();
                io.push_kv("fl", Json::Int(iw.floor as i64));
                io.push_kv("x", f32_round(iw.lx, 100.0));
                io.push_kv("z", f32_round(iw.lz, 100.0));
                io.push_kv("w", f32_round(iw.w, 100.0));
                io.push_kv("d", f32_round(iw.d, 100.0));
                io
            }).collect()));
            o.push_kv("idoors", Json::arr(b.interior_doors.iter().map(|id| {
                let mut io = Json::obj();
                io.push_kv("id", Json::Int(id.id as i64));
                io.push_kv("fl", Json::Int(id.floor as i64));
                io.push_kv("x", f32_round(id.lx, 100.0));
                io.push_kv("z", f32_round(id.lz, 100.0));
                io.push_kv("r", f32_round(id.rot_y, 1000.0));
                io.push_kv("w", f32_round(id.width, 100.0));
                io.push_kv("label", Json::str(&id.label));
                io.push_kv("res", Json::Bool(id.restricted));
                io
            }).collect()));
            o
        }).collect();
        root.push_kv("buildings", Json::arr(b_json));

        let roads_j = self.roads.iter().map(|r| {
            let mut o = Json::obj();
            o.push_kv("x1", f32_round(r.x1, 10.0));
            o.push_kv("z1", f32_round(r.z1, 10.0));
            o.push_kv("x2", f32_round(r.x2, 10.0));
            o.push_kv("z2", f32_round(r.z2, 10.0));
            o.push_kv("w", f32_round(r.width, 10.0));
            o.push_kv("paved", Json::Bool(r.paved));
            o.push_kv("era", Json::Int(r.era_built as i64));
            o.push_kv("surface", Json::str(r.surface.as_str()));
            o.push_kv("retired", Json::Bool(r.retired));
            o.push_kv("street", Json::str(&r.street_name));
            o
        }).collect();
        root.push_kv("roads", Json::arr(roads_j));

        let sp_j = self.signposts.iter().map(|sp| {
            let mut o = Json::obj();
            o.push_kv("id", Json::Int(sp.id as i64));
            o.push_kv("x", f32_round(sp.x, 10.0));
            o.push_kv("y", f32_round(sp.y, 100.0));
            o.push_kv("z", f32_round(sp.z, 10.0));
            o.push_kv("kind", Json::str(&sp.kind));
            o.push_kv("arms", Json::arr(sp.arms.iter().map(|(lbl, yw)| {
                let mut ao = Json::obj();
                ao.push_kv("label", Json::str(lbl));
                ao.push_kv("yaw", f32_round(*yw, 1000.0));
                ao
            }).collect()));
            o
        }).collect();
        root.push_kv("signposts", Json::arr(sp_j));

        let sq_j = self.squares.iter().map(|sq| {
            let mut o = Json::obj();
            o.push_kv("x", f32_round(sq.x, 10.0));
            o.push_kv("z", f32_round(sq.z, 10.0));
            o.push_kv("r", f32_round(sq.radius, 10.0));
            o.push_kv("name", Json::str(&sq.name));
            o
        }).collect();
        root.push_kv("squares", Json::arr(sq_j));

        let walls_j = self.walls.iter().map(|w| {
            let mut o = Json::obj();
            o.push_kv("x1", f32_round(w.x1, 10.0));
            o.push_kv("z1", f32_round(w.z1, 10.0));
            o.push_kv("x2", f32_round(w.x2, 10.0));
            o.push_kv("z2", f32_round(w.z2, 10.0));
            o.push_kv("h", f32_round(w.height, 10.0));
            o.push_kv("gate", Json::Bool(w.is_gate));
            o
        }).collect();
        root.push_kv("walls", Json::arr(walls_j));

        let mon_j = self.monuments.iter().map(|m| {
            let mut o = Json::obj();
            o.push_kv("id", Json::Int(m.id as i64));
            o.push_kv("name", Json::str(&m.name));
            o.push_kv("inscription", Json::str(&m.inscription));
            o.push_kv("x", f32_round(m.x, 10.0));
            o.push_kv("y", f32_round(m.y, 100.0));
            o.push_kv("z", f32_round(m.z, 10.0));
            o
        }).collect();
        root.push_kv("monuments", Json::arr(mon_j));

        let trees_j = self.trees.iter().map(|t| {
            Json::arr(vec![
                f32_round(t.x, 10.0),
                f32_round(t.y, 100.0),
                f32_round(t.z, 10.0),
                f32_round(t.scale, 100.0),
            ])
        }).collect();
        root.push_kv("trees", Json::arr(trees_j));
        let fixtures_j = self.fixtures.iter().map(|f| {
            let mut o = Json::obj();
            o.push_kv("id", Json::Int(f.id as i64));
            o.push_kv("kind", Json::str(f.kind.as_str()));
            o.push_kv("name", Json::str(&f.name));
            o.push_kv("x", f32_round(f.x, 100.0));
            o.push_kv("y", f32_round(f.y, 100.0));
            o.push_kv("z", f32_round(f.z, 100.0));
            o.push_kv("r", f32_round(f.rot_y, 100.0));
            o
        }).collect();
        root.push_kv("fixtures", Json::arr(fixtures_j));

        root
    }
}

fn palette_for_building(kind: BuildingKind, era: u8, motif: ArchMotif, rng: &mut Rng) -> ([u8; 3], [u8; 3], [u8; 3]) {
    let jitter = |c: [u8; 3], rng: &mut Rng| -> [u8; 3] {
        let d = rng.range_i32(-14, 14);
        [
            (c[0] as i32 + d).clamp(30, 240) as u8,
            (c[1] as i32 + d).clamp(30, 240) as u8,
            (c[2] as i32 + d).clamp(30, 240) as u8,
        ]
    };

    if matches!(kind, BuildingKind::Ruin) {
        return ([116, 114, 106], [104, 102, 95], [85, 84, 78]);
    }
    if matches!(kind, BuildingKind::Keep | BuildingKind::Guardhouse) {
        return (jitter([136, 134, 128], rng), jitter([122, 120, 114], rng), [78, 86, 98]);
    }
    if matches!(kind, BuildingKind::Archive | BuildingKind::GuildHall | BuildingKind::MarketHall) {
        return (jitter([188, 178, 156], rng), jitter([204, 194, 170], rng), [142, 74, 58]);
    }

    let base_wall = match (era, motif) {
        (1, _) => [146, 142, 132],
        (_, ArchMotif::StoneKeep) => [164, 158, 146],
        (_, ArchMotif::TimberHall) => [172, 158, 136],
        (_, ArchMotif::TerracedClay) => [198, 166, 132],
        (_, ArchMotif::CoastalArcade) => [212, 204, 188],
    };
    let upper = match era {
        1 | 2 => [186, 174, 150],
        3 => [206, 196, 176],
        _ => [218, 208, 186],
    };
    let roof = match motif {
        ArchMotif::StoneKeep => [82, 94, 110],
        ArchMotif::TimberHall => [118, 72, 52],
        ArchMotif::TerracedClay => [164, 84, 54],
        ArchMotif::CoastalArcade => [156, 78, 56],
    };
    (jitter(base_wall, rng), jitter(upper, rng), jitter(roof, rng))
}

fn prop_f(kind: &str, floor: u8, lx: f32, lz: f32, rot_y: f32, w: f32, d: f32, solid: bool) -> FurnitureProp {
    FurnitureProp {
        kind: kind.to_string(),
        floor,
        lx,
        lz,
        rot_y,
        w,
        d,
        solid,
    }
}

fn prop(kind: &str, lx: f32, lz: f32, rot_y: f32, w: f32, d: f32, solid: bool) -> FurnitureProp {
    prop_f(kind, 0, lx, lz, rot_y, w, d, solid)
}

fn station_f(label: &str, floor: u8, lx: f32, lz: f32, face_yaw: f32) -> Workstation {
    Workstation {
        label: label.to_string(),
        floor,
        lx,
        lz,
        face_yaw,
    }
}

fn station(label: &str, lx: f32, lz: f32, face_yaw: f32) -> Workstation {
    station_f(label, 0, lx, lz, face_yaw)
}

/// Generates ground-floor AND real walkable upper-story architecture (staircases, stairwell cutouts,
/// double-height mezzanine galleries, walled guest bedrooms, interior swinging doors & upstairs workstations).
fn generate_interior_layout(
    kind: BuildingKind,
    w: f32,
    d: f32,
    floors: u8,
    _rng: &mut Rng,
) -> (
    String,
    Vec<FurnitureProp>,
    Vec<Workstation>,
    Vec<Staircase>,
    Vec<InteriorWall>,
    Vec<InteriorDoor>,
    Option<(f32, f32, u8)>,
) {
    let hw = (w * 0.5 - 1.25).max(1.8);
    let hd = (d * 0.5 - 1.25).max(1.8);
    let has_up = floors >= 2 && kind != BuildingKind::Ruin;
    // Keep left-side staircase lane clear of ground-floor props whenever the building has stairs!
    let stair_w = if w >= 13.0 { 1.65 } else { 1.4 };
    let stair_lx = -w * 0.5 + 0.36 + stair_w * 0.5;
    let stair_zb = (d * 0.22).min(d * 0.5 - 2.1);
    let stair_zt = (-d * 0.26).max(-d * 0.5 + 1.9);
    let min_x = if has_up { -w * 0.5 + stair_w + 1.35 } else { -hw };
    let mid_x = (min_x + hw) * 0.5;
    let pi = std::f32::consts::PI;
    let hpi = std::f32::consts::FRAC_PI_2;

    let mut p = Vec::new();
    let mut ws = Vec::new();
    let mut stairs = Vec::new();
    let mut iwalls = Vec::new();
    let mut idoors = Vec::new();
    let mut rented_bed = None;

    let upper_layout = if !has_up {
        "none".to_string()
    } else if matches!(kind, BuildingKind::Keep | BuildingKind::MarketHall | BuildingKind::Archive | BuildingKind::GuildHall) {
        "mezzanine".to_string()
    } else if matches!(kind, BuildingKind::Tavern | BuildingKind::Guardhouse | BuildingKind::House | BuildingKind::School) {
        "rooms".to_string()
    } else {
        "loft".to_string()
    };

    if has_up {
        stairs.push(Staircase {
            from_floor: 0,
            lx: stair_lx,
            z_bottom: stair_zb,
            z_top: stair_zt,
            width: stair_w,
        });
        if floors >= 3 {
            // 3rd-story Keep flight rises up the right side from Floor 1 -> Floor 2
            stairs.push(Staircase {
                from_floor: 1,
                lx: w * 0.5 - 0.36 - stair_w * 0.5,
                z_bottom: stair_zb,
                z_top: stair_zt,
                width: stair_w,
            });
        }
    }

    // 1. Ground Floor (Floor 0) furnishings & spacious multi-bay workspaces
    match kind {
        BuildingKind::Smithy => {
            p.push(prop("forge", 0.0, -hd + 0.2, 0.0, 2.4, 1.4, true));
            p.push(prop("anvil", -1.7, -0.5, 0.25, 1.05, 0.68, true));
            p.push(prop("anvil", 1.7, -1.3, -0.2, 1.05, 0.68, true));
            p.push(prop("quench_trough", 1.9, 0.4, 0.0, 1.25, 0.68, true));
            p.push(prop("workbench", hw - 0.15, -0.3, -hpi, 2.2, 0.9, true));
            p.push(prop("weapon_rack", -hw + 0.1, 0.2, hpi, 2.0, 0.55, true));
            p.push(prop("coal_bin", -hw + 0.35, -hd + 0.35, 0.0, 1.15, 0.95, true));
            p.push(prop("barrel", hw - 0.3, hd * 0.5, 0.0, 0.78, 0.78, true));
            p.push(prop("stool", hw - 1.35, -0.3, 0.0, 0.48, 0.48, true));

            ws.push(station("Stoking the stone forge", 0.0, -hd + 1.5, pi));
            ws.push(station("Hammering hot iron at the main anvil", -1.7, 0.55, pi));
            ws.push(station("Shaping horseshoes at the east anvil", 1.7, -0.25, pi));
            ws.push(station("Quenching steel in the trough", 1.9, 1.35, pi));
            ws.push(station("Fitting blades at the workbench", hw - 1.25, 0.45, hpi));
        }
        BuildingKind::Bakery => {
            p.push(prop("bakery_oven", mid_x, -hd + 0.3, 0.0, 2.5, 1.55, true));
            p.push(prop("kneading_table", min_x + 1.2, -0.3, 0.0, 2.1, 1.05, true));
            p.push(prop("counter", hw - 1.5, hd * 0.34, 0.0, 2.6, 0.9, true));
            p.push(prop("shelf", hw - 0.15, -hd * 0.35, -hpi, 2.0, 0.55, true));
            p.push(prop("flour_sacks", min_x + 0.5, -hd + 0.4, 0.2, 1.15, 0.95, true));
            p.push(prop("flour_sacks", hw - 0.6, -hd + 0.45, -0.15, 1.05, 0.9, true));
            p.push(prop("stool", hw - 1.5, hd * 0.34 - 0.9, 0.0, 0.48, 0.48, true));

            ws.push(station("Baking loaves at the brick oven", mid_x, -hd + 1.7, pi));
            ws.push(station("Kneading dough at the flour table", min_x + 1.2, 0.75, pi));
            ws.push(station("Serving warm bread at the counter", hw - 1.5, hd * 0.34 - 1.0, 0.0));
            ws.push(station("Stacking fresh loaves on the shelf", hw - 1.15, -hd * 0.35, hpi));
        }
        BuildingKind::Weaver => {
            p.push(prop("loom", min_x + 1.1, -hd * 0.52, 0.0, 2.0, 1.0, true));
            p.push(prop("bench", min_x + 1.1, -hd * 0.52 + 1.0, 0.0, 1.35, 0.45, true));
            p.push(prop("loom", hw - 1.3, -hd * 0.52, 0.0, 2.0, 1.0, true));
            p.push(prop("bench", hw - 1.3, -hd * 0.52 + 1.0, 0.0, 1.35, 0.45, true));
            p.push(prop("spinning_wheel", min_x + 0.9, hd * 0.34, hpi, 0.95, 0.65, true));
            p.push(prop("stool", min_x + 1.75, hd * 0.34, 0.0, 0.48, 0.48, true));
            p.push(prop("cloth_rack", hw - 0.35, hd * 0.30, -hpi, 1.9, 0.65, true));
            p.push(prop("dye_vat", mid_x, -hd + 0.45, 0.0, 1.15, 1.15, true));
            p.push(prop("rug", mid_x, 0.35, 0.0, 2.6, 3.2, false));

            ws.push(station("Weaving tapestry at the west loom", min_x + 1.1, -hd * 0.52 + 1.55, pi));
            ws.push(station("Working the eastern shuttle loom", hw - 1.3, -hd * 0.52 + 1.55, pi));
            ws.push(station("Spinning wool at the wheel", min_x + 1.85, hd * 0.34, -hpi));
            ws.push(station("Sorting dyed cloth bolts", hw - 1.3, hd * 0.30, hpi));
        }
        BuildingKind::Carpenter => {
            p.push(prop("workbench", -hw * 0.52, -hd * 0.52, 0.0, 2.5, 0.95, true));
            p.push(prop("sawhorse", 0.5, -0.35, 0.15, 2.1, 0.8, true));
            p.push(prop("timber_stack", hw * 0.58, -hd * 0.52, 0.0, 2.2, 1.2, true));
            p.push(prop("tool_rack", -hw + 0.1, 0.35, hpi, 1.9, 0.5, true));
            p.push(prop("crate", hw - 0.3, hd * 0.45, 0.2, 1.0, 1.0, true));
            p.push(prop("stool", -hw * 0.52, -hd * 0.52 + 1.05, 0.0, 0.48, 0.48, true));

            ws.push(station("Planing oak beams at the workbench", -hw * 0.52, -hd * 0.52 + 1.2, pi));
            ws.push(station("Sawing lumber on the sawhorse", 0.5, 0.65, pi));
            ws.push(station("Selecting seasoned timber", hw * 0.58, -hd * 0.52 + 1.2, pi));
            ws.push(station("Sharpening chisels at the tool rack", -hw + 1.1, 0.35, -hpi));
        }
        BuildingKind::Apothecary => {
            p.push(prop("alembic_bench", mid_x, -hd * 0.58, 0.0, 2.3, 0.92, true));
            p.push(prop("apothecary_cabinet", min_x + 0.5, -hd * 0.1, hpi, 2.0, 0.62, true));
            p.push(prop("herb_rack", hw - 0.12, -hd * 0.1, -hpi, 1.9, 0.58, true));
            p.push(prop("counter", hw - 1.5, hd * 0.36, 0.0, 2.2, 0.85, true));
            p.push(prop("writing_desk", min_x + 1.1, hd * 0.4, 0.0, 1.4, 0.78, true));
            p.push(prop("chair", min_x + 1.1, hd * 0.4 - 0.8, 0.0, 0.52, 0.52, true));

            ws.push(station("Distilling herbal tonics at the alembic", mid_x, -hd * 0.58 + 1.05, pi));
            ws.push(station("Measuring roots from the apothecary cabinet", min_x + 1.45, -hd * 0.1, -hpi));
            ws.push(station("Weighing remedies at the counter", hw - 1.5, hd * 0.36 - 0.95, 0.0));
            ws.push(station("Checking dried mint bundles", hw - 1.1, -hd * 0.1, hpi));
        }
        BuildingKind::Tavern => {
            p.push(prop("bar_counter", mid_x + 0.3, -hd * 0.60, 0.0, 3.8, 0.9, true));
            p.push(prop("keg_rack", hw - 0.9, -hd + 0.3, 0.0, 2.0, 0.78, true));
            p.push(prop("hearth", hw - 0.15, 0.0, -hpi, 1.8, 0.85, true));
            p.push(prop("dining_table", min_x + 1.5, hd * 0.22, 0.0, 1.85, 1.05, true));
            p.push(prop("chair", min_x + 0.45, hd * 0.22, hpi, 0.52, 0.52, true));
            p.push(prop("chair", min_x + 2.55, hd * 0.22, -hpi, 0.52, 0.52, true));
            p.push(prop("dining_table", hw - 2.1, hd * 0.28, 0.0, 1.85, 1.05, true));
            p.push(prop("chair", hw - 3.15, hd * 0.28, hpi, 0.52, 0.52, true));
            p.push(prop("chair", hw - 1.05, hd * 0.28, -hpi, 0.52, 0.52, true));
            p.push(prop("stool", mid_x - 0.7, -hd * 0.60 + 0.95, 0.0, 0.48, 0.48, true));
            p.push(prop("stool", mid_x + 0.6, -hd * 0.60 + 0.95, 0.0, 0.48, 0.48, true));
            p.push(prop("rug", mid_x, 0.2, 0.0, 3.2, 3.6, false));

            ws.push(station("Pouring spiced ale at the taproom bar", mid_x + 0.3, -hd * 0.60 - 0.95, 0.0));
            ws.push(station("Tending the roaring tavern hearth", hw - 1.25, 0.0, hpi));
            ws.push(station("Clearing mugs at the western table", min_x + 1.5, hd * 0.22 - 1.0, 0.0));
            ws.push(station("Tapping a fresh ale keg", hw - 0.9, -hd + 1.2, pi));
        }
        BuildingKind::Archive | BuildingKind::School => {
            p.push(prop("bookshelf", min_x + 1.3, -hd + 0.15, 0.0, 2.4, 0.58, true));
            p.push(prop("bookshelf", hw - 1.4, -hd + 0.15, 0.0, 2.4, 0.58, true));
            p.push(prop("bookshelf", hw - 0.15, -0.3, -hpi, 2.6, 0.58, true));
            p.push(prop("lectern", mid_x, -0.7, 0.0, 1.0, 0.8, true));
            p.push(prop("writing_desk", min_x + 1.4, hd * 0.35, 0.0, 1.7, 0.85, true));
            p.push(prop("chair", min_x + 1.4, hd * 0.35 - 0.85, 0.0, 0.52, 0.52, true));
            p.push(prop("writing_desk", hw - 1.8, hd * 0.35, 0.0, 1.7, 0.85, true));
            p.push(prop("chair", hw - 1.8, hd * 0.35 - 0.85, 0.0, 0.52, 0.52, true));
            p.push(prop("rug", mid_x, 0.1, 0.0, 3.2, 4.4, false));

            ws.push(station("Reading illuminated chronicles at the lectern", mid_x, 0.3, pi));
            ws.push(station("Transcribing civic rolls at the desk", min_x + 1.4, hd * 0.35 - 1.15, 0.0));
            ws.push(station("Indexing family lineages in the east stacks", hw - 1.15, -0.3, hpi));
        }
        BuildingKind::MarketHall => {
            p.push(prop("market_stall", min_x + 1.4, -hd * 0.48, 0.0, 2.6, 1.2, true));
            p.push(prop("market_stall", hw - 1.6, -hd * 0.48, 0.0, 2.6, 1.2, true));
            p.push(prop("market_stall", min_x + 1.4, hd * 0.25, 0.0, 2.5, 1.15, true));
            p.push(prop("counter", hw - 1.8, hd * 0.25, 0.0, 2.4, 0.9, true));
            p.push(prop("chair", hw - 1.8, hd * 0.25 - 0.9, 0.0, 0.52, 0.52, true));
            p.push(prop("flour_sacks", mid_x, -hd + 0.4, 0.0, 1.25, 1.0, true));
            p.push(prop("barrel", hw - 0.35, -0.1, 0.0, 0.78, 0.78, true));

            ws.push(station("Tending the grain & spice stall", min_x + 1.4, -hd * 0.48 - 1.05, 0.0));
            ws.push(station("Displaying regional exports", hw - 1.6, -hd * 0.48 - 1.05, 0.0));
            ws.push(station("Weighing silver tolls at the exchange", hw - 1.8, hd * 0.25 - 1.05, 0.0));
            ws.push(station("Inspecting caravan produce", min_x + 1.4, hd * 0.25 + 1.1, pi));
        }
        BuildingKind::Keep | BuildingKind::GuildHall => {
            p.push(prop("council_table", mid_x, -0.15, 0.0, 2.4, 3.8, true));
            p.push(prop("chair", mid_x - 1.65, -1.1, hpi, 0.55, 0.55, true));
            p.push(prop("chair", mid_x - 1.65, 0.8, hpi, 0.55, 0.55, true));
            p.push(prop("chair", mid_x + 1.65, -1.1, -hpi, 0.55, 0.55, true));
            p.push(prop("chair", mid_x + 1.65, 0.8, -hpi, 0.55, 0.55, true));
            p.push(prop("hearth", mid_x, -hd + 0.2, 0.0, 2.2, 0.9, true));
            p.push(prop("bookshelf", hw - 0.2, -hd * 0.45, -hpi, 2.4, 0.58, true));
            p.push(prop("writing_desk", hw - 1.2, hd * 0.35, -hpi, 1.7, 0.85, true));
            p.push(prop("rug", mid_x, -0.15, 0.0, 4.4, 5.4, false));

            ws.push(station("Reviewing charters at the council table", mid_x - 2.1, -1.1, hpi));
            ws.push(station("Auditing guild ledgers at the desk", hw - 2.1, hd * 0.35, hpi));
            ws.push(station("Conferring by the great hearth", mid_x, -hd + 1.5, pi));
        }
        BuildingKind::Guardhouse => {
            p.push(prop("weapon_rack", hw - 0.15, -hd * 0.35, -hpi, 2.0, 0.6, true));
            p.push(prop("writing_desk", mid_x, -hd * 0.55, 0.0, 2.0, 0.88, true));
            p.push(prop("chair", mid_x, -hd * 0.55 - 0.9, 0.0, 0.52, 0.52, true));
            p.push(prop("dining_table", hw - 1.8, hd * 0.25, 0.0, 1.7, 1.0, true));
            p.push(prop("stool", hw - 2.8, hd * 0.25, 0.0, 0.48, 0.48, true));
            p.push(prop("hearth", min_x + 0.5, -hd + 0.2, 0.0, 1.5, 0.8, true));

            ws.push(station("Logging gate watches at the duty desk", mid_x, -hd * 0.55 - 1.05, 0.0));
            ws.push(station("Inspecting halberds at the weapon rack", hw - 1.15, -hd * 0.35, hpi));
            ws.push(station("Reviewing ward patrol maps", hw - 1.8, hd * 0.25 - 0.95, 0.0));
        }
        BuildingKind::Warehouse => {
            p.push(prop("crate", min_x + 0.9, -hd * 0.55, 0.1, 1.3, 1.3, true));
            p.push(prop("crate", min_x + 0.9, -hd * 0.05, -0.05, 1.2, 1.2, true));
            p.push(prop("timber_stack", hw - 1.2, -hd * 0.52, 0.0, 2.1, 1.15, true));
            p.push(prop("barrel", min_x + 0.8, hd * 0.42, 0.0, 0.8, 0.8, true));
            p.push(prop("flour_sacks", mid_x, -hd * 0.58, 0.15, 1.25, 1.0, true));
            p.push(prop("writing_desk", hw - 1.5, hd * 0.35, 0.0, 1.5, 0.8, true));
            p.push(prop("stool", hw - 1.5, hd * 0.35 - 0.85, 0.0, 0.48, 0.48, true));

            ws.push(station("Tallying caravan manifests at the desk", hw - 1.5, hd * 0.35 - 1.0, 0.0));
            ws.push(station("Checking bonded trade crates", min_x + 2.0, -hd * 0.3, -hpi));
            ws.push(station("Stacking salt barrels and grain sacks", mid_x, -hd * 0.58 + 1.1, pi));
        }
        BuildingKind::Ruin => {
            p.push(prop("rubble_pile", -hw * 0.5, -hd * 0.45, 0.4, 1.6, 1.4, true));
            p.push(prop("ancient_altar", 0.0, -0.3, 0.0, 1.6, 1.0, true));
            p.push(prop("rubble_pile", hw * 0.52, hd * 0.3, -0.3, 1.4, 1.2, true));
            ws.push(station("Inspecting ancient carvings", 0.0, 0.85, pi));
        }
        BuildingKind::House | BuildingKind::Farmhouse => {
            p.push(prop("hearth", mid_x, -hd + 0.18, 0.0, 1.5, 0.8, true));
            if !has_up {
                p.push(prop("bed", hw - 0.9, -hd * 0.35, 0.0, 1.3, 2.05, true));
                rented_bed = Some((hw - 0.9, -hd * 0.35, 0));
            } else {
                p.push(prop("shelf", hw - 0.15, -hd * 0.35, -hpi, 1.6, 0.55, true));
            }
            p.push(prop("dining_table", mid_x, 0.2, 0.0, 1.65, 1.0, true));
            p.push(prop("chair", mid_x, -0.75, 0.0, 0.5, 0.5, true));
            p.push(prop("chair", mid_x, 1.15, pi, 0.5, 0.5, true));
            p.push(prop("wardrobe", hw - 0.2, hd * 0.38, -hpi, 1.2, 0.55, true));
            p.push(prop("rug", mid_x, 0.2, 0.0, 2.2, 2.5, false));

            ws.push(station("Warming by the home hearth", mid_x, -hd + 1.25, pi));
            ws.push(station("Eating at the household table", mid_x + 1.2, 0.2, -hpi));
            if !has_up {
                ws.push(station("Resting at home", hw - 2.0, -hd * 0.35, hpi));
            }
        }
    }

    // 2. Real Walkable Upper Stories (Floor 1 & Keep Floor 2!)
    if has_up {
        let wt = 0.22; // thin timber/plaster interior partition wall thickness
        let idoor_w = 1.4;
        match upper_layout.as_str() {
            "mezzanine" => {
                // Grand Double-Height Hall with Perimeter Mezzanine Gallery (Floor 1)!
                let gal_z_back = -d * 0.5 + 1.65;
                let gal_z_front = d * 0.5 - 1.65;
                let gal_x_right = w * 0.5 - 1.65;

                match kind {
                    BuildingKind::Archive => {
                        p.push(prop_f("bookshelf", 1, -1.6, gal_z_back - 0.4, 0.0, 2.4, 0.58, true));
                        p.push(prop_f("bookshelf", 1, 1.8, gal_z_back - 0.4, 0.0, 2.4, 0.58, true));
                        p.push(prop_f("lectern", 1, gal_x_right - 0.3, 0.0, -hpi, 0.95, 0.75, true));
                        p.push(prop_f("writing_desk", 1, 0.0, gal_z_front + 0.2, pi, 1.8, 0.85, true));
                        p.push(prop_f("chair", 1, 0.0, gal_z_front - 0.65, 0.0, 0.52, 0.52, true));
                        ws.push(station_f("Studying ancient folios on the gallery", 1, gal_x_right - 1.2, 0.0, hpi));
                        ws.push(station_f("Cataloging upper archive stacks", 1, 0.0, gal_z_back + 0.6, pi));
                    }
                    BuildingKind::MarketHall => {
                        p.push(prop_f("writing_desk", 1, -1.5, gal_z_back - 0.2, 0.0, 1.8, 0.85, true));
                        p.push(prop_f("writing_desk", 1, 2.0, gal_z_back - 0.2, 0.0, 1.8, 0.85, true));
                        p.push(prop_f("crate", 1, gal_x_right - 0.2, -1.8, 0.0, 1.1, 1.1, true));
                        p.push(prop_f("crate", 1, gal_x_right - 0.2, 1.8, 0.1, 1.1, 1.1, true));
                        ws.push(station_f("Auditing exchange manifests on the gallery", 1, -1.5, gal_z_back + 0.85, pi));
                        ws.push(station_f("Overseeing trade stalls from the balcony", 1, 2.0, gal_z_back + 0.85, pi));
                    }
                    _ => {
                        // Keep & Guild Hall Mezzanine
                        p.push(prop_f("bookshelf", 1, 0.0, gal_z_back - 0.4, 0.0, 2.6, 0.58, true));
                        p.push(prop_f("writing_desk", 1, -2.5, gal_z_back - 0.2, 0.0, 1.6, 0.85, true));
                        p.push(prop_f("chair", 1, -2.5, gal_z_back + 0.65, pi, 0.52, 0.52, true));
                        p.push(prop_f("writing_desk", 1, 2.5, gal_z_back - 0.2, 0.0, 1.6, 0.85, true));
                        p.push(prop_f("chair", 1, 2.5, gal_z_back + 0.65, pi, 0.52, 0.52, true));
                        ws.push(station_f("Drafting civic edicts on the gallery", 1, -2.5, gal_z_back + 0.9, pi));
                        ws.push(station_f("Reviewing guild rolls from the mezzanine", 1, 2.5, gal_z_back + 0.9, pi));
                    }
                }

                // 3rd Story Keep: The Lord's Upper Council Chamber (Floor 2)
                if floors >= 3 {
                    p.push(prop_f("council_table", 2, -1.0, 0.0, 0.0, 2.4, 3.6, true));
                    p.push(prop_f("chair", 2, -2.6, -0.9, hpi, 0.55, 0.55, true));
                    p.push(prop_f("chair", 2, -2.6, 0.9, hpi, 0.55, 0.55, true));
                    p.push(prop_f("chair", 2, 0.6, -0.9, -hpi, 0.55, 0.55, true));
                    p.push(prop_f("chair", 2, 0.6, 0.9, -hpi, 0.55, 0.55, true));
                    p.push(prop_f("hearth", 2, -1.0, -hd + 0.25, 0.0, 2.2, 0.9, true));
                    p.push(prop_f("bed", 2, -hw + 1.2, -hd + 1.6, 0.0, 1.4, 2.1, true));
                    p.push(prop_f("bookshelf", 2, -hw + 0.2, 1.2, hpi, 2.4, 0.58, true));
                    p.push(prop_f("rug", 2, -1.0, 0.0, 0.0, 4.4, 5.2, false));
                    ws.push(station_f("Presiding in the Upper Keep Chamber", 2, -2.9, 0.0, hpi));
                }
            }
            "rooms" if kind == BuildingKind::Tavern => {
                // TAVERN / INN UPSTAIRS: Hallway on left + 3 Walled Guest Bedrooms on right!
                // Corridor partition wall runs along lx = 0.45 with 3 interior doors:
                // Room 1 (Your Rented Room): front-right (lz in [+1.55 .. +d/2])
                // Room 2 (Guest Room 2):     mid-right   (lz in [-1.55 .. +1.55])
                // Room 3 (Guest Room 3):     back-right  (lz in [-d/2  .. -1.55])
                let wall_x = 0.45;
                let z_div1 = d * 0.12;  // ~ +1.56 for d=13
                let z_div2 = -d * 0.14; // ~ -1.82 for d=13
                let r1_z = (z_div1 + d * 0.5 - 0.34) * 0.5;
                let r2_z = (z_div1 + z_div2) * 0.5;
                let r3_z = (z_div2 - d * 0.5 + 0.34) * 0.5;

                // Helper to emit vertical corridor wall segments leaving doorway openings around each door Z
                let door_zs = [r3_z, r2_z, r1_z];
                let mut z_cursor = -d * 0.5 + 0.34;
                for &dz in &door_zs {
                    let seg_end = dz - idoor_w * 0.5;
                    if seg_end > z_cursor + 0.15 {
                        iwalls.push(InteriorWall {
                            floor: 1,
                            lx: wall_x,
                            lz: (z_cursor + seg_end) * 0.5,
                            w: wt,
                            d: seg_end - z_cursor,
                        });
                    }
                    z_cursor = dz + idoor_w * 0.5;
                }
                let z_max = d * 0.5 - 0.34;
                if z_max > z_cursor + 0.15 {
                    iwalls.push(InteriorWall {
                        floor: 1,
                        lx: wall_x,
                        lz: (z_cursor + z_max) * 0.5,
                        w: wt,
                        d: z_max - z_cursor,
                    });
                }

                // Cross walls dividing Room 1 / Room 2 / Room 3
                let room_span = (w * 0.5 - 0.34) - wall_x;
                let room_cx = wall_x + room_span * 0.5;
                iwalls.push(InteriorWall { floor: 1, lx: room_cx, lz: z_div1, w: room_span, d: wt });
                iwalls.push(InteriorWall { floor: 1, lx: room_cx, lz: z_div2, w: room_span, d: wt });

                // 3 Openable Hinged Interior Doors with brass room plates!
                idoors.push(InteriorDoor {
                    id: 1, floor: 1, lx: wall_x, lz: r1_z, rot_y: hpi, width: idoor_w,
                    label: "Room 1 (Rented Room)".into(), restricted: false,
                });
                idoors.push(InteriorDoor {
                    id: 2, floor: 1, lx: wall_x, lz: r2_z, rot_y: hpi, width: idoor_w,
                    label: "Room 2 (Private Guest)".into(), restricted: true,
                });
                idoors.push(InteriorDoor {
                    id: 3, floor: 1, lx: wall_x, lz: r3_z, rot_y: hpi, width: idoor_w,
                    label: "Room 3 (Private Guest)".into(), restricted: true,
                });

                // Furnish Room 1 (Wayfarer's Rented Room!)
                let bed1_x = w * 0.5 - 1.5;
                let bed1_z = r1_z + 0.4;
                p.push(prop_f("bed", 1, bed1_x, bed1_z, 0.0, 1.35, 2.05, true));
                p.push(prop_f("writing_desk", 1, room_cx - 0.9, z_div1 + 0.75, 0.0, 1.35, 0.75, true));
                p.push(prop_f("chair", 1, room_cx - 0.9, z_div1 + 1.55, pi, 0.5, 0.5, true));
                p.push(prop_f("wardrobe", 1, w * 0.5 - 0.75, z_div1 + 0.9, -hpi, 1.15, 0.55, true));
                p.push(prop_f("rug", 1, room_cx, r1_z, 0.0, 2.2, 2.0, false));
                rented_bed = Some((bed1_x, bed1_z, 1));

                // Furnish Room 2 (Neighbor Guest Room)
                p.push(prop_f("bed", 1, w * 0.5 - 1.5, r2_z, 0.0, 1.35, 2.05, true));
                p.push(prop_f("wardrobe", 1, room_cx - 0.8, z_div1 - 0.65, 0.0, 1.15, 0.55, true));
                p.push(prop_f("chair", 1, room_cx - 0.8, r2_z - 0.4, hpi, 0.5, 0.5, true));
                p.push(prop_f("rug", 1, room_cx, r2_z, 0.0, 2.0, 1.8, false));

                // Furnish Room 3 (Back Guest Room)
                p.push(prop_f("bed", 1, w * 0.5 - 1.5, r3_z - 0.2, 0.0, 1.35, 2.05, true));
                p.push(prop_f("writing_desk", 1, room_cx - 0.9, r3_z - 0.6, 0.0, 1.35, 0.75, true));
                p.push(prop_f("crate", 1, w * 0.5 - 1.1, z_div2 - 0.8, 0.15, 0.9, 0.9, true));
                p.push(prop_f("rug", 1, room_cx, r3_z, 0.0, 2.2, 2.0, false));

                // Hallway runner & upstairs Inn workstations for resting travelers / housekeepers
                p.push(prop_f("rug", 1, (min_x + wall_x) * 0.5, 0.0, 0.0, 1.6, d * 0.65, false));
                ws.push(station_f("Tidying the upstairs guest rooms", 1, (min_x + wall_x) * 0.5, r2_z, hpi));
                ws.push(station_f("Resting in an upstairs guest chamber", 1, room_cx - 0.2, r2_z, hpi));
            }
            "rooms" => {
                // 2-Story Houses, Guardhouses & Schools: Stair Landing + Walled Upstairs Chamber(s) with Interior Door!
                let wall_x = (min_x + 0.35).min(0.4);
                let door_z = 0.0;
                let z_min = -d * 0.5 + 0.34;
                let z_max = d * 0.5 - 0.34;
                if door_z - idoor_w * 0.5 > z_min + 0.15 {
                    iwalls.push(InteriorWall {
                        floor: 1,
                        lx: wall_x,
                        lz: (z_min + (door_z - idoor_w * 0.5)) * 0.5,
                        w: wt,
                        d: (door_z - idoor_w * 0.5) - z_min,
                    });
                }
                if z_max > door_z + idoor_w * 0.5 + 0.15 {
                    iwalls.push(InteriorWall {
                        floor: 1,
                        lx: wall_x,
                        lz: ((door_z + idoor_w * 0.5) + z_max) * 0.5,
                        w: wt,
                        d: z_max - (door_z + idoor_w * 0.5),
                    });
                }

                let room_cx = (wall_x + w * 0.5 - 0.34) * 0.5;
                let (door_lbl, is_res) = match kind {
                    BuildingKind::Guardhouse => ("Captain's Office", true),
                    BuildingKind::School => ("Upper Study", true),
                    _ => ("Upstairs Bedroom", true),
                };
                idoors.push(InteriorDoor {
                    id: 1, floor: 1, lx: wall_x, lz: door_z, rot_y: hpi, width: idoor_w,
                    label: door_lbl.into(), restricted: is_res,
                });

                if kind == BuildingKind::Guardhouse {
                    p.push(prop_f("writing_desk", 1, room_cx + 0.4, -hd * 0.45, 0.0, 1.8, 0.85, true));
                    p.push(prop_f("chair", 1, room_cx + 0.4, -hd * 0.45 - 0.85, 0.0, 0.52, 0.52, true));
                    p.push(prop_f("bookshelf", 1, w * 0.5 - 0.65, 0.6, -hpi, 2.0, 0.55, true));
                    p.push(prop_f("bed", 1, room_cx + 0.6, hd * 0.45, 0.0, 1.3, 2.0, true));
                    ws.push(station_f("Reviewing Watch reports in Captain's Office", 1, room_cx + 0.4, -hd * 0.45 - 1.0, 0.0));
                } else if kind == BuildingKind::School {
                    p.push(prop_f("bookshelf", 1, room_cx, -hd + 0.4, 0.0, 2.4, 0.55, true));
                    p.push(prop_f("writing_desk", 1, room_cx + 0.3, 0.3, 0.0, 1.8, 0.85, true));
                    p.push(prop_f("chair", 1, room_cx + 0.3, -0.55, 0.0, 0.52, 0.52, true));
                    ws.push(station_f("Studying rare manuscripts upstairs", 1, room_cx + 0.3, -0.75, 0.0));
                } else {
                    // Cozy upstairs family bedroom(s)
                    let bx = w * 0.5 - 1.4;
                    let bz = -hd * 0.35;
                    p.push(prop_f("bed", 1, bx, bz, 0.0, 1.3, 2.0, true));
                    p.push(prop_f("bed", 1, bx, hd * 0.42, 0.0, 1.2, 1.9, true));
                    p.push(prop_f("wardrobe", 1, room_cx - 0.4, -hd + 0.5, 0.0, 1.2, 0.55, true));
                    p.push(prop_f("rug", 1, room_cx, 0.0, 0.0, 2.0, 2.4, false));
                    rented_bed = Some((bx, bz, 1));
                    ws.push(station_f("Resting upstairs at home", 1, room_cx - 0.2, bz, hpi));
                }
            }
            _ => {
                // "loft" (2-Story Workshops: Bakery, Weaver, Apothecary, Warehouse)
                // Stair Landing + Partitioned Master's Loft & Stockroom with Interior Door!
                let wall_x = (min_x + 0.35).min(0.4);
                let door_z = 0.0;
                let z_min = -d * 0.5 + 0.34;
                let z_max = d * 0.5 - 0.34;
                if door_z - idoor_w * 0.5 > z_min + 0.15 {
                    iwalls.push(InteriorWall {
                        floor: 1,
                        lx: wall_x,
                        lz: (z_min + (door_z - idoor_w * 0.5)) * 0.5,
                        w: wt,
                        d: (door_z - idoor_w * 0.5) - z_min,
                    });
                }
                if z_max > door_z + idoor_w * 0.5 + 0.15 {
                    iwalls.push(InteriorWall {
                        floor: 1,
                        lx: wall_x,
                        lz: ((door_z + idoor_w * 0.5) + z_max) * 0.5,
                        w: wt,
                        d: z_max - (door_z + idoor_w * 0.5),
                    });
                }

                let room_cx = (wall_x + w * 0.5 - 0.34) * 0.5;
                idoors.push(InteriorDoor {
                    id: 1, floor: 1, lx: wall_x, lz: door_z, rot_y: hpi, width: idoor_w,
                    label: "Master's Loft".into(), restricted: true,
                });

                p.push(prop_f("writing_desk", 1, room_cx, -hd * 0.45, 0.0, 1.6, 0.8, true));
                p.push(prop_f("chair", 1, room_cx, -hd * 0.45 - 0.8, 0.0, 0.5, 0.5, true));
                p.push(prop_f("crate", 1, w * 0.5 - 1.2, hd * 0.4, 0.12, 1.1, 1.1, true));
                p.push(prop_f("barrel", 1, w * 0.5 - 1.2, -0.3, 0.0, 0.78, 0.78, true));
                p.push(prop_f("bed", 1, room_cx + 0.3, hd * 0.42, 0.0, 1.25, 1.95, true));
                p.push(prop_f("rug", 1, room_cx, 0.0, 0.0, 2.2, 2.6, false));

                ws.push(station_f("Checking upstairs stock & ledgers in the loft", 1, room_cx, -hd * 0.45 - 1.0, 0.0));
            }
        }
    }

    (upper_layout, p, ws, stairs, iwalls, idoors, rented_bed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::stage1_planet::Planet;

    #[test]
    fn city_materializes_with_enterable_buildings_and_monuments() {
        let planet = Planet::generate(777, 4);
        let region = RegionHistory::generate(&planet, 0);
        let city = City::generate(&region, region.flagship_settlement_id);
        assert!(city.buildings.len() >= 80, "buildings={}", city.buildings.len());
        assert!(!city.monuments.is_empty());
        assert!(city.buildings.iter().any(|b| b.kind == BuildingKind::Archive));
        assert!(city.buildings.iter().any(|b| b.kind == BuildingKind::Tavern));
        assert!(city.buildings.iter().all(|b| !b.props.is_empty()));

        // Verify A* street pathing routes cleanly from outside North Gate into Central Plaza without hitting walls!
        let path = city.nav.find_path(city.spawn_x, city.spawn_z, 0.0, 10.0);
        assert!(path.is_some(), "expected walkable A* path from North Gate to Plaza");
        for &(px, pz) in path.as_ref().unwrap() {
            assert!(city.nav.is_world_walkable(px, pz), "A* waypoint ({px},{pz}) landed in blocked cell");
        }

        // Strict Zero-Overlap Invariant: NO building footprint may overlap ANY active road segment!
        for b in &city.buildings {
            let c = b.facing.cos();
            let s = b.facing.sin();
            for r in &city.roads {
                if r.retired {
                    continue;
                }
                let to_local = |wx: f32, wz: f32| -> (f32, f32) {
                    let dx = wx - b.x;
                    let dz = wz - b.z;
                    (dx * c - dz * s, dx * s + dz * c)
                };
                let (ax, az) = to_local(r.x1, r.z1);
                let (bx, bz) = to_local(r.x2, r.z2);
                let hw = b.width * 0.5 + r.width * 0.5;
                let hd = b.depth * 0.5 + r.width * 0.5;
                let dx = bx - ax;
                let dz = bz - az;
                let mut t0 = 0.0f32;
                let mut t1 = 1.0f32;
                let clip = |p: f32, q: f32, t0: &mut f32, t1: &mut f32| -> bool {
                    if p.abs() < 1e-6 { return q >= 0.0; }
                    let ratio = q / p;
                    if p < 0.0 {
                        if ratio > *t1 { return false; }
                        if ratio > *t0 { *t0 = ratio; }
                    } else {
                        if ratio < *t0 { return false; }
                        if ratio < *t1 { *t1 = ratio; }
                    }
                    true
                };
                let overlaps = clip(-dx, ax + hw, &mut t0, &mut t1)
                    && clip(dx, hw - ax, &mut t0, &mut t1)
                    && clip(-dz, az + hd, &mut t0, &mut t1)
                    && clip(dz, hd - az, &mut t0, &mut t1)
                    && t0 <= t1;
                assert!(
                    !overlaps,
                    "Building '{}' (Era {}) at ({:.1},{:.1}) overlaps active {} road ({:.1},{:.1})->({:.1},{:.1})!",
                    b.name, b.era_built, b.x, b.z, r.surface.as_str(), r.x1, r.z1, r.x2, r.z2
                );
            }
        }
        assert!(city.roads.iter().any(|r| r.surface == RoadSurface::Boulevard), "Expected Grand Boulevards");
        assert!(city.roads.iter().any(|r| r.surface == RoadSurface::WardLane), "Expected Medieval Ward Lanes");
        assert!(city.roads.iter().any(|r| r.surface == RoadSurface::DirtTrack), "Expected Dirt Suburb/Farm Tracks");
        assert!(city.squares.len() >= 3, "Expected cobblestone ward squares");
    }

    #[test]
    fn stage7_multistory_scale_stairs_inn_rooms_and_mezzanines_work() {
        let planet = Planet::generate(4242, 3);
        let region = RegionHistory::generate(&planet, 0);
        let city = City::generate(&region, region.flagship_settlement_id);

        // 1. Enlarged footprints & tall industrial ceilings
        let keep = city.buildings.iter().find(|b| b.kind == BuildingKind::Keep).expect("Keep expected");
        assert!(keep.width >= 19.0 && keep.depth >= 17.0, "Keep should be enlarged, got {}x{}", keep.width, keep.depth);
        assert_eq!(keep.floors, 3);
        assert_eq!(keep.upper_layout, "mezzanine");
        assert_eq!(keep.stairs.len(), 2, "3-story Keep must have 2 stair flights");

        let smithy = city.buildings.iter().find(|b| b.kind == BuildingKind::Smithy).expect("Smithy expected");
        assert!(smithy.floor_height >= 4.5, "1-story Smithy should have tall rafters");

        // 2. Wayfarer's Rest Inn has real upstairs Room 1-3, staircase, rented bed upstairs, and floor-aware trespassing!
        let inn = city
            .buildings
            .iter()
            .find(|b| b.name.contains("Wayfarer's Rest"))
            .expect("Wayfarer's Rest Inn expected");
        assert!(inn.width >= 15.0 && inn.depth >= 12.0);
        assert_eq!(inn.floors, 2);
        assert_eq!(inn.upper_layout, "rooms");
        assert_eq!(inn.stairs.len(), 1);
        assert_eq!(inn.interior_doors.len(), 3, "Inn should have 3 upstairs guest room doors");
        let (blx, blz, bfl) = inn.rented_bed_local.expect("Inn should have upstairs Room 1 bed");
        assert_eq!(bfl, 1, "Rented bed must be upstairs on Floor 1");

        // Floor-aware trespassing: Room 1 (front-right) is allowed for lodger; Room 3 (back-right) is restricted!
        let (r1x, r1z) = inn.local_to_world(blx, blz);
        let y_up = inn.floor_y_base(1);
        assert!(!inn.is_restricted_for_player(r1x, r1z, y_up, true, false, false), "Home Inn Room 1 must be allowed");
        let (r3x, r3z) = inn.local_to_world(inn.width * 0.25, -inn.depth * 0.28);
        assert!(inn.is_restricted_for_player(r3x, r3z, y_up, true, false, false), "Neighbor Inn Room 3 must trigger trespassing");
        assert!(!inn.is_restricted_for_player(r3x, r3z, inn.floor_y_base(0), true, false, false), "Tavern ground floor stays public");

        // 3. Stair elevation ramps smoothly from Floor 0 -> Floor 1
        let st = &inn.stairs[0];
        let (sbx, sbz) = inn.local_to_world(st.lx, st.z_bottom);
        let (smx, smz) = inn.local_to_world(st.lx, (st.z_bottom + st.z_top) * 0.5);
        let (stx, stz) = inn.local_to_world(st.lx, st.z_top);
        let y0 = inn.elevation_inside(sbx, sbz, 0);
        let ym = inn.elevation_inside(smx, smz, 0);
        let y1 = inn.elevation_inside(stx, stz, 1);
        assert!((y0 - inn.floor_y_base(0)).abs() < 0.05);
        assert!((ym - (inn.floor_y_base(0) + inn.floor_height * 0.5)).abs() < 0.15);
        assert!((y1 - inn.floor_y_base(1)).abs() < 0.05);

        // 4. All 4 cardinal Gatehouse arches center cleanly on x=0 / z=0 and are straight-through walkable!
        for &(gx, gz) in &[(0.0f32, -108.0f32), (0.0, 108.0), (108.0, 0.0), (-108.0, 0.0)] {
            assert!(
                city.nav.is_world_walkable(gx, gz),
                "Cardinal gate center ({gx}, {gz}) must be unobstructed and walkable!"
            );
        }
    }
}
