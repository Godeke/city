#[allow(dead_code)]
pub mod economy;
#[allow(dead_code)]
pub mod mysteries;
#[allow(dead_code)]
pub mod narrative;
#[allow(dead_code)]
pub mod politics;
#[allow(dead_code)]
pub mod stage1_planet;
#[allow(dead_code)]
pub mod stage2_region;
#[allow(dead_code)]
pub mod stage3_city;
#[allow(dead_code)]
pub mod stage4_society;
#[allow(dead_code)]
pub mod stage5_live;

use std::fs;
use std::path::PathBuf;

use crate::sim::stage1_planet::Planet;
use crate::sim::stage2_region::RegionHistory;
use crate::sim::stage3_city::City;
use crate::sim::stage4_society::Society;
use crate::sim::stage5_live::LiveWorld;
use crate::util::binary::{BinReader, BinWriter};
use crate::util::json::Json;

pub struct World {
    pub seed: u64,
    pub seed_label: String,
    pub stage: u8,
    pub planet: Planet,
    pub selected_candidate: usize,
    pub region: Option<RegionHistory>,
    pub selected_settlement: usize,
    pub city: Option<City>,
    pub society: Option<Society>,
    pub live: Option<LiveWorld>,
}

impl World {
    pub fn new_planet(seed: u64, seed_label: String) -> Self {
        let planet = Planet::generate(seed, 4);
        Self {
            seed,
            seed_label,
            stage: 1,
            planet,
            selected_candidate: 0,
            region: None,
            selected_settlement: 0,
            city: None,
            society: None,
            live: None,
        }
    }

    pub fn advance_to_region(&mut self, candidate_index: usize) {
        let idx = candidate_index.min(self.planet.candidates.len().saturating_sub(1));
        self.selected_candidate = idx;
        let reg = RegionHistory::generate(&self.planet, idx);
        self.selected_settlement = reg.flagship_settlement_id;
        self.region = Some(reg);
        self.city = None;
        self.society = None;
        self.live = None;
        self.stage = 2;
    }

    pub fn advance_to_city_and_live(&mut self, settlement_id: Option<usize>) {
        if self.region.is_none() {
            self.advance_to_region(self.selected_candidate);
        }
        let region = self.region.as_ref().unwrap();
        let sid = settlement_id
            .unwrap_or(region.flagship_settlement_id)
            .min(region.settlements.len().saturating_sub(1));
        self.selected_settlement = sid;

        let city = City::generate(region, sid);
        let society = Society::generate(&self.planet, region, &city);
        let live = LiveWorld::new_with_region(&city, Some(region), &society);

        self.city = Some(city);
        self.society = Some(society);
        self.live = Some(live);
        self.stage = 5;
    }

    /// Save self-contained binary snapshot + append-only chronicle.jsonl into `worlds/<seed>/`.
    pub fn save_to_disk(&self) -> Result<PathBuf, String> {
        let dir = PathBuf::from("worlds").join(format!("seed_{}", self.seed));
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

        // Binary snapshot storing deterministic genesis parameters + live simulation clock & market/citizen state
        let mut w = BinWriter::new();
        w.write_u64(self.seed);
        w.write_str(&self.seed_label);
        w.write_u8(self.stage);
        w.write_u32(self.selected_candidate as u32);
        w.write_u32(self.selected_settlement as u32);
        if let Some(ref live) = self.live {
            w.write_bool(true);
            w.write_u32(live.year);
            w.write_u32(live.day_of_year);
            w.write_f32(live.minute_of_day);
            w.write_u32(live.market.len() as u32);
            for g in &live.market {
                w.write_str(&g.id);
                w.write_i32(g.stock);
                w.write_i32(g.price);
            }
            live.politics.write_binary(&mut w);
            live.mysteries.write_binary(&mut w);
            live.narrative.write_binary(&mut w);
        } else {
            w.write_bool(false);
        }
        let snap_path = dir.join("snapshot.bin");
        fs::write(&snap_path, w.into_bytes()).map_err(|e| e.to_string())?;

        // Append-only human-inspectable chronicle.jsonl
        if let Some(ref reg) = self.region {
            let mut lines = String::new();
            for ev in &reg.events {
                let mut o = Json::obj();
                o.push_kv("year", Json::Int(ev.year as i64));
                o.push_kv("era", Json::str(&ev.era));
                o.push_kv("kind", Json::str(&ev.kind));
                o.push_kv("title", Json::str(&ev.title));
                o.push_kv("description", Json::str(&ev.description));
                lines.push_str(&o.encode());
                lines.push('\n');
            }
            fs::write(dir.join("chronicle.jsonl"), lines).map_err(|e| e.to_string())?;
        }
        Ok(snap_path)
    }

    pub fn load_from_snapshot(path: &PathBuf) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        let mut r = BinReader::new(&bytes)?;
        let seed = r.read_u64()?;
        let seed_label = r.read_str()?;
        let stage = r.read_u8()?;
        let cand = r.read_u32()? as usize;
        let settle = r.read_u32()? as usize;

        let mut world = World::new_planet(seed, seed_label);
        if stage >= 2 {
            world.advance_to_region(cand);
        }
        if stage >= 3 {
            world.advance_to_city_and_live(Some(settle));
        }
        let has_live = r.read_bool()?;
        if has_live {
            if let Some(ref mut live) = world.live {
                live.year = r.read_u32()?;
                live.day_of_year = r.read_u32()?;
                live.minute_of_day = r.read_f32()?;
                let n_goods = r.read_u32()? as usize;
                for _ in 0..n_goods {
                    let gid = r.read_str()?;
                    let stock = r.read_i32()?;
                    let price = r.read_i32()?;
                    if let Some(g) = live.market.iter_mut().find(|m| m.id == gid) {
                        g.stock = stock;
                        g.price = price;
                    }
                }
                let _ = live.politics.read_binary_into(&mut r);
                live.politics.sync_economy_modifiers(&mut live.economy);
                let _ = live.mysteries.read_binary_into(&mut r);
                let _ = live.narrative.read_binary_into(&mut r);
            }
        }
        Ok(world)
    }

    pub fn summary_json(&self) -> Json {
        let mut o = Json::obj();
        o.push_kv("seed", Json::Int(self.seed as i64));
        o.push_kv("seed_label", Json::str(&self.seed_label));
        o.push_kv("stage", Json::Int(self.stage as i64));
        o.push_kv("planet_name", Json::str(&self.planet.name));
        o.push_kv("selected_candidate", Json::Int(self.selected_candidate as i64));
        o.push_kv("selected_settlement", Json::Int(self.selected_settlement as i64));
        if let Some(ref r) = self.region {
            o.push_kv("region_name", Json::str(&r.name));
            o.push_kv("flagship_name", Json::str(&r.settlements[r.flagship_settlement_id].name));
        }
        if let Some(ref c) = self.city {
            o.push_kv("city_name", Json::str(&c.name));
            o.push_kv("buildings_count", Json::Int(c.buildings.len() as i64));
        }
        if let Some(ref s) = self.society {
            o.push_kv("living_count", Json::Int(s.living_ids.len() as i64));
            o.push_kv("generations", Json::Int(s.generations_simulated as i64));
        }
        if let Some(ref l) = self.live {
            o.push_kv("clock", Json::str(l.formatted_clock()));
            o.push_kv("players_online", Json::Int(l.players.len() as i64));
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_world_binary_snapshot_roundtrip() {
        let mut world = World::new_planet(555123, "test-roundtrip".into());
        world.advance_to_region(0);
        world.advance_to_city_and_live(None);
        if let Some(ref mut live) = world.live {
            live.day_of_year = 42;
            live.minute_of_day = 715.5;
        }
        let path = world.save_to_disk().unwrap();
        let loaded = World::load_from_snapshot(&path).unwrap();
        assert_eq!(loaded.seed, 555123);
        assert_eq!(loaded.stage, 5);
        assert_eq!(loaded.live.as_ref().unwrap().day_of_year, 42);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
