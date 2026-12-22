use crate::sim::stage2_region::{ArchMotif, RegionHistory};
use crate::util::json::{Json, f32_round};
use crate::util::noise::Noise3D;
use crate::util::rng::Rng;

pub const CITY_HALF_EXTENT: f32 = 220.0; // 440m x 440m walkable city + outskirts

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
    pub kind: String, // "table", "bed", "counter", "bookshelf", "hearth", "anvil", "barrel", "bench", "lectern", "crate"
    pub lx: f32,      // local X inside building
    pub lz: f32,      // local Z inside building
    pub rot_y: f32,
}

#[derive(Clone, Debug)]
pub struct Building {
    pub id: usize,
    pub name: String,
    pub kind: BuildingKind,
    pub district: String,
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
    pub facing: f32,            // radians rotation around Y; local +Z is front door
    pub door_x: f32,            // world X just outside front door
    pub door_z: f32,            // world Z just outside front door
    pub wall_color: [u8; 3],
    pub upper_color: [u8; 3],
    pub roof_color: [u8; 3],
    pub props: Vec<FurnitureProp>,
}

#[derive(Clone, Debug)]
pub struct RoadSegment {
    pub x1: f32,
    pub z1: f32,
    pub x2: f32,
    pub z2: f32,
    pub width: f32,
    pub paved: bool,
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
    pub walls: Vec<WallSegment>,
    pub monuments: Vec<CityMonument>,
    pub trees: Vec<TreeProp>,
    pub era_summary: Vec<String>,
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
        let core_hill = if r < 45.0 {
            1.4 * ((1.0 - r / 45.0).powi(2))
        } else {
            0.0
        };
        let outer = if r > 140.0 {
            ((r - 140.0) / 80.0).min(1.0) * 3.5 * ((x * 0.025).sin() * (z * 0.025).cos() + 0.5)
        } else {
            0.0
        };
        core_hill + outer
    }

    pub fn river_center_z(&self, x: f32) -> f32 {
        self.river_z_offset + (x * 0.022).sin() * 14.0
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
        let river_z_offset = 108.0f32;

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
            spawn_z: -94.0, // Arriving as a traveler just outside the North Gate!
            buildings: Vec::new(),
            roads: Vec::new(),
            walls: Vec::new(),
            monuments: Vec::new(),
            trees: Vec::new(),
            era_summary: Vec::new(),
        };

        // 1. Road Network: Grand Cross Avenues + Inner Ring + Outer Suburb Lanes
        city.roads.push(RoadSegment { x1: 0.0, z1: -185.0, x2: 0.0, z2: 185.0, width: 8.0, paved: true });
        city.roads.push(RoadSegment { x1: -185.0, z1: 0.0, x2: 185.0, z2: 0.0, width: 8.0, paved: true });

        // Inner octagonal ring road inside the medieval walls
        let ring_pts = 8usize;
        let ring_r = 56.0f32;
        for i in 0..ring_pts {
            let a0 = (i as f32 / ring_pts as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / ring_pts as f32) * std::f32::consts::TAU;
            city.roads.push(RoadSegment {
                x1: a0.cos() * ring_r,
                z1: a0.sin() * ring_r,
                x2: a1.cos() * ring_r,
                z2: a1.sin() * ring_r,
                width: 5.5,
                paved: true,
            });
        }
        // Outer Renaissance boulevard ring
        let outer_r = 122.0f32;
        for i in 0..12 {
            let a0 = (i as f32 / 12.0) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / 12.0) * std::f32::consts::TAU;
            let z0 = a0.sin() * outer_r;
            let z1 = a1.sin() * outer_r;
            if z0 < 92.0 && z1 < 92.0 {
                city.roads.push(RoadSegment {
                    x1: a0.cos() * outer_r,
                    z1: z0,
                    x2: a1.cos() * outer_r,
                    z2: z1,
                    width: 4.5,
                    paved: false,
                });
            }
        }

        // 2. Era 2 Defensive Stone Walls with 4 Cardinal Gates at radius ~82m
        let wall_r = 82.0f32;
        let wall_h = 5.5 + settle.fortifications as f32 * 1.1;
        let wall_segs = 16usize;
        for i in 0..wall_segs {
            let a0 = (i as f32 / wall_segs as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / wall_segs as f32) * std::f32::consts::TAU;
            let mid = (a0 + a1) * 0.5;
            // Leave wide open gates on the 4 cardinal avenues (0, PI/2, PI, 3PI/2)
            let is_gate = (mid.sin().abs() < 0.22) || (mid.cos().abs() < 0.22);
            city.walls.push(WallSegment {
                x1: a0.cos() * wall_r,
                z1: a0.sin() * wall_r,
                x2: a1.cos() * wall_r,
                z2: a1.sin() * wall_r,
                height: wall_h,
                is_gate,
            });
        }

        // 3. Monuments materialized directly from Stage 2 history!
        for (idx, m_title) in settle.monuments.iter().take(4).enumerate() {
            let (mx, mz) = match idx {
                0 => (0.0, 0.0),       // Central Plaza Founder's Monument
                1 => (26.0, -24.0),    // Northeast Square
                2 => (-26.0, 24.0),    // Southwest Square
                _ => (-26.0, -24.0),   // Northwest Square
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

        // Helper for collision-free placement against existing buildings, roads, river, and walls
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
                             history_note: String| -> bool {
            // Avoid river channel
            if city.has_river && (z - city.river_center_z(x)).abs() < 15.0 + d * 0.5 {
                return false;
            }
            // Avoid main cross roads (width 8 -> keep clear +-6.5m)
            let rad = (w.max(d) * 0.5) + 1.8;
            if x.abs() < 6.8 + rad * 0.72 && z.abs() < 190.0 {
                // Allow placement cleanly beside avenue if edge clears road
                if x.abs() - w * 0.5 < 5.4 {
                    return false;
                }
            }
            if z.abs() < 6.8 + rad * 0.72 && x.abs() < 190.0 {
                if z.abs() - d * 0.5 < 5.4 {
                    return false;
                }
            }
            // Keep central plaza clear
            if (x * x + z * z).sqrt() < 12.0 + rad * 0.5 {
                return false;
            }
            // Keep clear of city wall ring
            let dist_c = (x * x + z * z).sqrt();
            if (dist_c - wall_r).abs() < 5.5 + rad * 0.6 {
                return false;
            }
            // Keep clear of existing buildings
            for b in &city.buildings {
                let min_sep = (b.width.max(b.depth) * 0.5) + (w.max(d) * 0.5) + 2.4;
                let dx = b.x - x;
                let dz = b.z - z;
                if dx * dx + dz * dz < min_sep * min_sep {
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
            let floor_height = if matches!(kind, BuildingKind::Keep | BuildingKind::Archive | BuildingKind::MarketHall | BuildingKind::GuildHall) {
                3.8
            } else {
                3.2
            };

            // Front door sits on local +Z face rotated by `facing`
            let door_off = d * 0.5 + 1.6;
            let door_x = x + facing.sin() * door_off;
            let door_z = z + facing.cos() * door_off;
            let props = generate_interior_props(kind, w, d, rng);

            let id = city.buildings.len();
            city.buildings.push(Building {
                id,
                name,
                kind,
                district: district.to_string(),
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
                facing,
                door_x,
                door_z,
                wall_color,
                upper_color,
                roof_color,
                props,
            });
            true
        };

        // 4. Era 1 & 2 Anchor Civic & Guild Buildings around the Historic Core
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
                -22.0, -22.0, 15.0, 14.0, 3, std::f32::consts::FRAC_PI_4,
                format!("Original stone keep raised in Year {} by {}.", settle.founded_year, culture.name),
            ),
            (
                BuildingKind::Archive,
                format!("Grand Archive of {}", settle.name),
                "Old Core",
                2,
                22.0, -22.0, 14.0, 12.0, 2, -std::f32::consts::FRAC_PI_4,
                "Houses the city's census rolls, genealogies, and chronicles of distant lands.".into(),
            ),
            (
                BuildingKind::MarketHall,
                format!("{} Exchange Hall", settle.primary_export),
                "Market Ward",
                2,
                23.0, 22.0, 15.0, 11.0, 2, std::f32::consts::PI * 0.75,
                format!("Covered guild hall where {} and regional imports are weighed and taxed.", settle.primary_export.to_lowercase()),
            ),
            (
                BuildingKind::Tavern,
                format!("{} Tavern", rng.choose(&tavern_names).unwrap()),
                "Market Ward",
                2,
                -22.0, 22.0, 12.0, 10.0, 2, std::f32::consts::PI * 0.25,
                "Built atop an ancient stone cellar; the hub of evening rumors and travelers.".into(),
            ),
            (
                BuildingKind::GuildHall,
                format!("Hall of the {} Guild", settle.primary_export),
                "Old Core",
                3,
                -15.0, -40.0, 13.0, 10.0, 2, std::f32::consts::FRAC_PI_2,
                "Meeting hall of master artisans and trade charter holders.".into(),
            ),
            (
                BuildingKind::Guardhouse,
                "Northgate Watchhouse".into(),
                "Old Core",
                2,
                14.0, -64.0, 10.0, 9.0, 2, -std::f32::consts::FRAC_PI_2,
                "Garrison post overlooking incoming caravans at the North Gate.".into(),
            ),
            (
                BuildingKind::School,
                "St. Alden Scriptorium".into(),
                "Old Core",
                3,
                38.0, -15.0, 11.0, 9.0, 2, std::f32::consts::PI,
                "Where clerks, apprentices, and guild children learn letters and reckoning.".into(),
            ),
            (
                BuildingKind::Smithy,
                "Emberforge Smithy".into(),
                "Artisan Quarter",
                2,
                -42.0, -15.0, 11.0, 9.0, 1, 0.0,
                "Continuous forge fire burning for four generations.".into(),
            ),
            (
                BuildingKind::Bakery,
                "Golden Crust Bakehouse".into(),
                "Market Ward",
                2,
                16.0, 42.0, 10.0, 8.0, 2, -std::f32::consts::FRAC_PI_2,
                "Brick ovens feeding the Market Ward every dawn.".into(),
            ),
            (
                BuildingKind::Apothecary,
                "Nightshade & Mint Apothecary".into(),
                "Market Ward",
                3,
                40.0, 15.0, 9.0, 8.0, 2, std::f32::consts::PI,
                "Stocks dried herbs, tonics, and rare spices from distant lands.".into(),
            ),
            (
                BuildingKind::Weaver,
                "Loomwright's Hall".into(),
                "Artisan Quarter",
                2,
                -40.0, 16.0, 11.0, 9.0, 2, 0.0,
                "Dyes wool and linen with imported pigments.".into(),
            ),
            (
                BuildingKind::Carpenter,
                "Oakbeam Joinery".into(),
                "Artisan Quarter",
                3,
                -16.0, 44.0, 11.0, 8.0, 1, std::f32::consts::FRAC_PI_2,
                "Timber beams and furniture crafted from highland woods.".into(),
            ),
            (
                BuildingKind::Tavern,
                "The Wayfarer's Rest Inn".into(),
                "Northgate Suburb",
                4,
                -15.0, -98.0, 12.0, 10.0, 2, std::f32::consts::FRAC_PI_2,
                "First stop for travelers arriving from the regional road.".into(),
            ),
            (
                BuildingKind::Warehouse,
                "Rivergate Bonded Stores".into(),
                "River Ward",
                3,
                16.0, 68.0, 13.0, 9.0, 2, -std::f32::consts::FRAC_PI_2,
                "Stores grain sacks, salt barrels, and regional caravan cargo.".into(),
            ),
        ];

        for (kind, name, dist, era, x, z, w, d, fl, fac, note) in anchors {
            try_place(&mut city, &mut rng, kind, name, dist, era, x, z, w, d, fl, fac, note);
        }

        // 5. Additional Ward Workshops (Era 2–4) so our 400+ citizens have plenty of real jobs
        let extra_workplaces = [
            (BuildingKind::Smithy, "Ironcrest Forge", "Artisan Quarter", 3),
            (BuildingKind::Bakery, "Millstone Bakery", "Outer Suburb", 4),
            (BuildingKind::Weaver, "Shuttle & Spindle", "Artisan Quarter", 3),
            (BuildingKind::Carpenter, "Riverbend Timberworks", "River Ward", 4),
            (BuildingKind::Warehouse, "South Wharf Depot", "River Ward", 4),
            (BuildingKind::Tavern, "The Bridgekeeper's Cup", "River Ward", 4),
            (BuildingKind::MarketHall, "Westgate Produce Stalls", "Outer Suburb", 4),
            (BuildingKind::Guardhouse, "Southbridge Watch", "River Ward", 3),
        ];
        for (kind, title, dist, era) in extra_workplaces {
            let (r_min, r_max) = if era <= 3 { (34.0, 72.0) } else { (88.0, 136.0) };
            for _ in 0..40 {
                let ang = rng.range_f32(0.0, std::f32::consts::TAU);
                let rad = rng.range_f32(r_min, r_max);
                let x = ang.cos() * rad;
                let z = ang.sin() * rad;
                let facing = (-z).atan2(-x); // face inward toward center/street
                let w = rng.range_f32(8.5, 11.5);
                let d = rng.range_f32(7.5, 9.5);
                let fl = if matches!(kind, BuildingKind::Smithy | BuildingKind::Carpenter) { 1 } else { 2 };
                if try_place(
                    &mut city,
                    &mut rng,
                    kind,
                    title.to_string(),
                    dist,
                    era,
                    x,
                    z,
                    w,
                    d,
                    fl,
                    facing,
                    format!("Established in Era {era} to serve the growing {dist}."),
                ) {
                    break;
                }
            }
        }

        // 6. Populate ~125 Residential Townhouses across Inner Walls (Era 2–3) & Outer Wards (Era 4)
        let street_names = [
            "Alder Lane", "Copper Row", "Mill Walk", "Lantern Street", "Stonebridge Way",
            "Weaver's Row", "Tanner's Alley", "Hearthside Road", "Highgate Lane", "Vesper Court",
        ];
        let mut house_num = 1usize;
        // Inner historic houses (dense, 2-3 story townhouses)
        for _ in 0..240 {
            if city.buildings.len() >= 76 {
                break;
            }
            let ang = rng.range_f32(0.0, std::f32::consts::TAU);
            let rad = rng.range_f32(26.0, 73.0);
            let x = ang.cos() * rad;
            let z = ang.sin() * rad;
            let w = rng.range_f32(6.8, 9.2);
            let d = rng.range_f32(6.5, 8.8);
            let fl = if rng.chance(0.7) { 2 } else { 3 };
            let era = if rad < 48.0 { 2 } else { 3 };
            let dist = if x > 0.0 && z > 0.0 {
                "Market Ward"
            } else if x < 0.0 {
                "Artisan Quarter"
            } else {
                "Old Core"
            };
            let st = rng.choose(&street_names).unwrap();
            let facing = (-z).atan2(-x) + std::f32::consts::FRAC_PI_2;
            if try_place(
                &mut city,
                &mut rng,
                BuildingKind::House,
                format!("{house_num} {st}"),
                dist,
                era,
                x,
                z,
                w,
                d,
                fl,
                facing,
                format!("Era {era} townhouse in the {dist}."),
            ) {
                house_num += 1;
            }
        }

        // Outer Era 4 Suburbs (between inner wall and outer ring)
        for _ in 0..320 {
            if city.buildings.len() >= 145 {
                break;
            }
            let ang = rng.range_f32(0.0, std::f32::consts::TAU);
            let rad = rng.range_f32(90.0, 144.0);
            let x = ang.cos() * rad;
            let z = ang.sin() * rad;
            let w = rng.range_f32(6.5, 8.8);
            let d = rng.range_f32(6.2, 8.2);
            let fl = if rng.chance(0.55) { 2 } else { 1 };
            let dist = if z > 75.0 { "River Ward" } else { "Outer Suburb" };
            let st = rng.choose(&street_names).unwrap();
            let facing = (-z).atan2(-x);
            if try_place(
                &mut city,
                &mut rng,
                BuildingKind::House,
                format!("{house_num} {st}"),
                dist,
                4,
                x,
                z,
                w,
                d,
                fl,
                facing,
                "Built during the modern Era 4 expansion beyond the old walls.".into(),
            ) {
                house_num += 1;
            }
        }

        // 7. Outskirts: 10 Farmsteads + 2 Explorable Ancient Ruins
        for i in 0..10 {
            for _ in 0..35 {
                let ang = (i as f32 / 10.0) * std::f32::consts::TAU + rng.range_f32(-0.2, 0.2);
                let rad = rng.range_f32(154.0, 192.0);
                let x = ang.cos() * rad;
                let z = ang.sin() * rad;
                let facing = (-z).atan2(-x);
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
                    9.5,
                    8.0,
                    1,
                    facing,
                    "Supplies grain, vegetables, and milk to the city markets.".into(),
                ) {
                    break;
                }
            }
        }

        // Ancient Ruins in the outskirts (adventure/investigation hook!)
        let ruin_spots = [(-162.0, -148.0, "Old Watchtower Ruin"), (166.0, -138.0, "Sunken Shrine of the First Era")];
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
                11.0,
                11.0,
                1,
                0.4,
                format!("Weathered Era 1 stonework predating the inner walls of {}.", settle.name),
            );
        }

        // 8. Scatter stylized trees in parks and outskirts (avoiding roads, buildings, river)
        for _ in 0..220 {
            let x = rng.range_f32(-205.0, 205.0);
            let z = rng.range_f32(-205.0, 205.0);
            let r = (x * x + z * z).sqrt();
            if r < 18.0 || (r > 24.0 && r < 86.0 && rng.chance(0.85)) {
                continue;
            }
            if x.abs() < 8.5 || z.abs() < 8.5 {
                continue;
            }
            if city.has_river && (z - city.river_center_z(x)).abs() < 14.0 {
                continue;
            }
            let clear = city.buildings.iter().all(|b| {
                let dx = b.x - x;
                let dz = b.z - z;
                dx * dx + dz * dz > (b.width.max(b.depth) * 0.65 + 4.5).powi(2)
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

        // 9. Compile Era Summary for UI & Archives
        city.era_summary = vec![
            format!("Era 1 (Founding, Y{}): Stone keep, central shrine, and cardinal footpaths laid by {}.", settle.founded_year, culture.name),
            format!("Era 2 (Guild Walls): Inner ring road, stone ramparts, market exchange, and artisan workshops."),
            format!("Era 3 (Upheaval & Rebuilding): {} recorded rebuilds layered newer timber stories onto old stone basements.", settle.rebuild_count),
            format!("Era 4 (Modern City, Y{}): {} enterable buildings across 5 wards, outer farms, and regional caravan trade in {}.", region.current_year, city.buildings.len(), settle.primary_export),
        ];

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
            o.push_kv("facing", f32_round(b.facing, 1000.0));
            o.push_kv("door", Json::arr(vec![f32_round(b.door_x, 100.0), f32_round(b.door_z, 100.0)]));
            o.push_kv("wc", Json::arr(vec![Json::Int(b.wall_color[0] as i64), Json::Int(b.wall_color[1] as i64), Json::Int(b.wall_color[2] as i64)]));
            o.push_kv("uc", Json::arr(vec![Json::Int(b.upper_color[0] as i64), Json::Int(b.upper_color[1] as i64), Json::Int(b.upper_color[2] as i64)]));
            o.push_kv("rc", Json::arr(vec![Json::Int(b.roof_color[0] as i64), Json::Int(b.roof_color[1] as i64), Json::Int(b.roof_color[2] as i64)]));
            o.push_kv("props", Json::arr(b.props.iter().map(|p| {
                let mut po = Json::obj();
                po.push_kv("k", Json::str(&p.kind));
                po.push_kv("x", f32_round(p.lx, 100.0));
                po.push_kv("z", f32_round(p.lz, 100.0));
                po.push_kv("r", f32_round(p.rot_y, 100.0));
                po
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
            o
        }).collect();
        root.push_kv("roads", Json::arr(roads_j));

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

fn generate_interior_props(kind: BuildingKind, w: f32, d: f32, _rng: &mut Rng) -> Vec<FurnitureProp> {
    let hw = (w * 0.5 - 1.4).max(1.0);
    let hd = (d * 0.5 - 1.4).max(1.0);
    let mut p = Vec::new();
    match kind {
        BuildingKind::Archive | BuildingKind::School => {
            p.push(FurnitureProp { kind: "bookshelf".into(), lx: -hw, lz: -hd, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "bookshelf".into(), lx: 0.0, lz: -hd, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "bookshelf".into(), lx: hw, lz: -hd, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "lectern".into(), lx: 0.0, lz: 0.0, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "table".into(), lx: -hw * 0.5, lz: hd * 0.35, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "table".into(), lx: hw * 0.5, lz: hd * 0.35, rot_y: 0.0 });
        }
        BuildingKind::Tavern => {
            p.push(FurnitureProp { kind: "counter".into(), lx: 0.0, lz: -hd * 0.8, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "hearth".into(), lx: -hw, lz: -hd * 0.2, rot_y: std::f32::consts::FRAC_PI_2 });
            p.push(FurnitureProp { kind: "table".into(), lx: -hw * 0.45, lz: hd * 0.3, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "table".into(), lx: hw * 0.45, lz: hd * 0.3, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "barrel".into(), lx: hw, lz: -hd * 0.7, rot_y: 0.0 });
        }
        BuildingKind::Smithy => {
            p.push(FurnitureProp { kind: "hearth".into(), lx: 0.0, lz: -hd, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "anvil".into(), lx: 0.0, lz: -0.2, rot_y: 0.3 });
            p.push(FurnitureProp { kind: "barrel".into(), lx: hw, lz: -hd * 0.4, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "crate".into(), lx: -hw, lz: hd * 0.3, rot_y: 0.0 });
        }
        BuildingKind::Bakery | BuildingKind::Apothecary | BuildingKind::MarketHall | BuildingKind::Weaver => {
            p.push(FurnitureProp { kind: "counter".into(), lx: 0.0, lz: -hd * 0.4, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "bookshelf".into(), lx: -hw, lz: -hd, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "crate".into(), lx: hw, lz: -hd * 0.6, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "barrel".into(), lx: hw, lz: hd * 0.2, rot_y: 0.0 });
        }
        BuildingKind::Warehouse | BuildingKind::Carpenter => {
            p.push(FurnitureProp { kind: "crate".into(), lx: -hw * 0.6, lz: -hd * 0.6, rot_y: 0.2 });
            p.push(FurnitureProp { kind: "crate".into(), lx: hw * 0.6, lz: -hd * 0.5, rot_y: -0.1 });
            p.push(FurnitureProp { kind: "barrel".into(), lx: -hw * 0.6, lz: hd * 0.2, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "table".into(), lx: hw * 0.4, lz: hd * 0.3, rot_y: 0.0 });
        }
        BuildingKind::Keep | BuildingKind::GuildHall | BuildingKind::Guardhouse => {
            p.push(FurnitureProp { kind: "table".into(), lx: 0.0, lz: -hd * 0.3, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "hearth".into(), lx: 0.0, lz: -hd, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "bookshelf".into(), lx: -hw, lz: -hd * 0.4, rot_y: std::f32::consts::FRAC_PI_2 });
            p.push(FurnitureProp { kind: "bench".into(), lx: hw * 0.6, lz: hd * 0.3, rot_y: 0.0 });
        }
        BuildingKind::Ruin => {
            p.push(FurnitureProp { kind: "crate".into(), lx: -hw * 0.4, lz: -hd * 0.4, rot_y: 0.6 });
        }
        BuildingKind::House | BuildingKind::Farmhouse => {
            p.push(FurnitureProp { kind: "hearth".into(), lx: 0.0, lz: -hd, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "table".into(), lx: -hw * 0.35, lz: 0.0, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "bed".into(), lx: hw * 0.65, lz: -hd * 0.45, rot_y: 0.0 });
            p.push(FurnitureProp { kind: "crate".into(), lx: -hw * 0.7, lz: hd * 0.4, rot_y: 0.0 });
        }
    }
    p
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
    }
}
