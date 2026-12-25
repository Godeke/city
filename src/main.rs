mod net;
mod sim;
mod util;

use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use net::http::{HttpRequest, read_http_request, serve_static_file, write_json, write_response};
use net::ws::{WsMessage, WsSender, compute_accept_key, read_ws_message};
use sim::World;
use util::json::{Json, f32_round};
use util::metrics::{ServerMetrics, read_process_memory};
use util::rng::Rng;

struct AppState {
    world: RwLock<World>,
    clients: Mutex<Vec<(u64, WsSender)>>,
    next_client_id: Mutex<u64>,
    metrics: Mutex<ServerMetrics>,
    client_dir: PathBuf,
}

impl AppState {
    fn broadcast(&self, msg: &str) {
        let mut clients = self.clients.lock().unwrap();
        clients.retain(|(_, sender)| sender.send_text(msg).is_ok());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut port: u16 = 8080;
    let mut seed_str = String::from("aldoria-42");
    let mut auto_full = false;
    let mut load_path: Option<PathBuf> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--port" if i + 1 < args.len() => {
                port = args[i + 1].parse().unwrap_or(8080);
                i += 2;
            }
            "--seed" if i + 1 < args.len() => {
                seed_str = args[i + 1].clone();
                i += 2;
            }
            "--full" => {
                auto_full = true;
                i += 1;
            }
            "--load" if i + 1 < args.len() => {
                load_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            _ => i += 1,
        }
    }

    let world = if let Some(ref lp) = load_path {
        println!("[city] Loading snapshot from {}...", lp.display());
        World::load_from_snapshot(lp).expect("failed to load snapshot")
    } else {
        let seed = Rng::from_seed_str(&seed_str);
        println!("[city] Generating Stage 1 planet for seed '{seed_str}' ({seed})...");
        let mut w = World::new_planet(seed, seed_str);
        println!(
            "[city] Planet '{}' ready ({} geodesic cells, {} candidate cradles).",
            w.planet.name,
            w.planet.cells.len(),
            w.planet.candidates.len()
        );
        if auto_full {
            println!("[city] Auto-advancing through Stages 2 -> 5...");
            w.advance_to_region(0);
            w.advance_to_city_and_live(None);
            let city = w.city.as_ref().unwrap();
            let soc = w.society.as_ref().unwrap();
            println!(
                "[city] Flagship city '{}' ready ({} buildings, {} living citizens across {} generations).",
                city.name,
                city.buildings.len(),
                soc.living_ids.len(),
                soc.generations_simulated
            );
        }
        w
    };

    let client_dir = PathBuf::from("client");
    let mut init_metrics = ServerMetrics::new();
    init_metrics.record_sample(read_process_memory(), 0, 0, 0);
    let state = Arc::new(AppState {
        world: RwLock::new(world),
        clients: Mutex::new(Vec::new()),
        next_client_id: Mutex::new(1),
        metrics: Mutex::new(init_metrics),
        client_dir,
    });

    // Background live simulation tick loop (10 Hz sim, 5 Hz broadcast)
    {
        let st = Arc::clone(&state);
        thread::spawn(move || {
            let mut last = Instant::now();
            let mut tick_count: u64 = 0;
            loop {
                thread::sleep(Duration::from_millis(100));
                let now = Instant::now();
                let dt = now.duration_since(last).as_secs_f32().min(0.25);
                last = now;
                tick_count += 1;

                let (payload, sample_counts) = {
                    let mut w = st.world.write().unwrap();
                    let World {
                        region,
                        city,
                        society,
                        live,
                        ..
                    } = &mut *w;
                    if let (Some(reg), Some(cty), Some(soc), Some(lv)) = (
                        region.as_ref(),
                        city.as_ref(),
                        society.as_mut(),
                        live.as_mut(),
                    ) {
                        lv.tick(dt, cty, reg, soc);
                        let sc = if tick_count % 150 == 0 {
                            let rel = lv.politics.relations.len();
                            let facts: usize = soc.citizens.iter().map(|c| c.facts.len()).sum();
                            Some((rel, facts))
                        } else {
                            None
                        };
                        let pl = if tick_count % 2 == 0 && !lv.players.is_empty() {
                            Some(lv.snapshot_json(soc).encode())
                        } else {
                            None
                        };
                        (pl, sc)
                    } else {
                        (None, None)
                    }
                };
                {
                    let mut m = st.metrics.lock().unwrap();
                    m.total_ticks = tick_count;
                    if let Some((rel, facts)) = sample_counts {
                        let ws_cnt = st.clients.lock().unwrap().len();
                        m.record_sample(read_process_memory(), rel, facts, ws_cnt);
                    }
                }
                if let Some(msg) = payload {
                    st.broadcast(&msg);
                }
            }
        });
    }

    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr).expect("failed to bind TCP listener");
    println!("[city] Server listening at http://{addr}");

    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                let st = Arc::clone(&state);
                thread::spawn(move || {
                    let _ = handle_connection(stream, st);
                });
            }
            Err(e) => eprintln!("[city] accept error: {e}"),
        }
    }
}

fn handle_connection(mut stream: TcpStream, state: Arc<AppState>) -> std::io::Result<()> {
    let _ = stream.set_nodelay(true);
    let Some(req) = read_http_request(&mut stream)? else {
        return Ok(());
    };

    if req.path == "/ws"
        && req
            .headers
            .get("upgrade")
            .map(|v| v.eq_ignore_ascii_case("websocket"))
            .unwrap_or(false)
    {
        if let Some(key) = req.headers.get("sec-websocket-key") {
            let accept = compute_accept_key(key);
            let handshake = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
            );
            stream.write_all(handshake.as_bytes())?;
            stream.flush()?;
            return handle_ws(stream, state);
        }
    }

    if req.path.starts_with("/api/") {
        return handle_api(&mut stream, &req, &state);
    }

    serve_static_file(&mut stream, &state.client_dir, &req.path)
}

fn handle_api(stream: &mut TcpStream, req: &HttpRequest, state: &AppState) -> std::io::Result<()> {
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/status") => {
            let w = state.world.read().unwrap();
            write_json(stream, "200 OK", &w.summary_json().encode())
        }
        ("GET", "/api/planet") => {
            let w = state.world.read().unwrap();
            write_json(stream, "200 OK", &w.planet.to_json().encode())
        }
        ("GET", "/api/region") => {
            let w = state.world.read().unwrap();
            if let Some(ref reg) = w.region {
                write_json(stream, "200 OK", &reg.to_json().encode())
            } else {
                write_json(stream, "404 Not Found", "{\"error\":\"Stage 2 not generated yet\"}")
            }
        }
        ("GET", "/api/city") => {
            let w = state.world.read().unwrap();
            if let Some(ref city) = w.city {
                write_json(stream, "200 OK", &city.to_json().encode())
            } else {
                write_json(stream, "404 Not Found", "{\"error\":\"Stage 3 not generated yet\"}")
            }
        }
        ("GET", "/api/society") => {
            let w = state.world.read().unwrap();
            if let Some(ref soc) = w.society {
                write_json(stream, "200 OK", &soc.summary_json().encode())
            } else {
                write_json(stream, "404 Not Found", "{\"error\":\"Stage 4 not generated yet\"}")
            }
        }
        ("GET", "/api/books") => {
            let w = state.world.read().unwrap();
            if let Some(ref soc) = w.society {
                write_json(stream, "200 OK", &soc.books_json().encode())
            } else {
                write_json(stream, "404 Not Found", "[]")
            }
        }
        ("GET", "/api/navlog") => {
            let w = state.world.read().unwrap();
            if let Some(ref live) = w.live {
                write_json(stream, "200 OK", &live.nav_log_json().encode())
            } else {
                write_json(stream, "404 Not Found", "{\"error\":\"Live world not active\"}")
            }
        }
        ("GET", "/api/economy") => {
            let w = state.world.read().unwrap();
            if let (Some(city), Some(live)) = (w.city.as_ref(), w.live.as_ref()) {
                write_json(stream, "200 OK", &live.economy_json(city).encode())
            } else {
                write_json(stream, "404 Not Found", "{\"error\":\"Live world not active\"}")
            }
        }
        ("GET", "/api/building") => {
            let bid = req
                .query
                .get("id")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            let player_name = req
                .query
                .get("player")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("Wayfarer")
                .to_string();
            let unlock_deep = req
                .query
                .get("inspect")
                .map(|s| s == "1" || s == "true")
                .unwrap_or(false);
            let mut w = state.world.write().unwrap();
            let World { city, society, live, .. } = &mut *w;
            if let (Some(c), Some(soc), Some(lv)) = (city.as_ref(), society.as_ref(), live.as_mut()) {
                let cur_abs = sim::politics::abs_day(lv.year, lv.day_of_year);
                let updates = lv
                    .politics
                    .record_building_visit(&player_name, bid, unlock_deep, c, soc, cur_abs);
                if let Some(mut j) = lv
                    .politics
                    .building_dossier_json(&player_name, bid, c, soc, &lv.economy)
                {
                    j.push_kv(
                        "notebook_updates",
                        Json::arr(updates.into_iter().map(Json::str).collect()),
                    );
                    return write_json(stream, "200 OK", &j.encode());
                }
            }
            write_json(stream, "404 Not Found", "{\"error\":\"Building not found\"}")
        }
        ("POST", "/api/notebook/building_note") => {
            let body_str = String::from_utf8_lossy(&req.body);
            let parsed = Json::parse(&body_str).unwrap_or_else(|_| Json::obj());
            let player_name = parsed
                .get("player")
                .and_then(|v| v.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("Wayfarer")
                .to_string();
            let bid = parsed.get("building_id").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let note = parsed.get("note").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let mut w = state.world.write().unwrap();
            if let Some(ref mut live) = w.live {
                let cur_abs = sim::politics::abs_day(live.year, live.day_of_year);
                live.politics.set_building_note(&player_name, bid, note, cur_abs);
                return write_json(stream, "200 OK", "{\"ok\":true}");
            }
            write_json(stream, "404 Not Found", "{\"error\":\"Live world not active\"}")
        }
        ("GET", "/api/notebook") => {
            let player_name = req
                .query
                .get("player")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("Wayfarer");
            let w = state.world.read().unwrap();
            if let (Some(city), Some(soc), Some(live)) = (w.city.as_ref(), w.society.as_ref(), w.live.as_ref()) {
                let nb = live
                    .politics
                    .notebook_json(player_name, city, soc, live.year, live.day_of_year);
                return write_json(stream, "200 OK", &nb.encode());
            }
            write_json(stream, "404 Not Found", "{\"error\":\"Live world not active\"}")
        }
        ("GET", "/api/archive/census") => {
            let player_name = req
                .query
                .get("player")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("Wayfarer");
            let w = state.world.read().unwrap();
            if let (Some(city), Some(soc), Some(live)) = (w.city.as_ref(), w.society.as_ref(), w.live.as_ref()) {
                let archive_b = city
                    .buildings
                    .iter()
                    .find(|b| b.kind == sim::stage3_city::BuildingKind::Archive);
                // Physical Grand Archive desk check: player must be inside or right at the Archive doorway!
                let at_archive = live.players.values().any(|p| {
                    p.name.eq_ignore_ascii_case(player_name)
                        && city.buildings.iter().any(|b| {
                            b.kind == sim::stage3_city::BuildingKind::Archive
                                && (b.contains_world(p.x, p.z)
                                    || ((b.door_x - p.x).powi(2) + (b.door_z - p.z).powi(2)).sqrt() <= 6.5)
                        })
                });
                if at_archive {
                    let mut out = live.politics.archive_census_json(player_name, city, soc, live.year);
                    out.push_kv("at_archive", Json::Bool(true));
                    if let Some(ab) = archive_b {
                        out.push_kv("archive_name", Json::str(&ab.name));
                        out.push_kv("archive_street", Json::str(&ab.street_name));
                    }
                    return write_json(stream, "200 OK", &out.encode());
                } else {
                    let mut out = Json::obj();
                    out.push_kv("at_archive", Json::Bool(false));
                    out.push_kv(
                        "archive_name",
                        Json::str(archive_b.map(|b| b.name.as_str()).unwrap_or("Grand Archive")),
                    );
                    out.push_kv(
                        "archive_street",
                        Json::str(archive_b.map(|b| b.street_name.as_str()).unwrap_or("Northgate Avenue")),
                    );
                    out.push_kv("citizens", Json::arr(Vec::new()));
                    return write_json(stream, "200 OK", &out.encode());
                }
            }
            write_json(stream, "404 Not Found", "{\"error\":\"Live world not active\"}")
        }
        ("POST", "/api/notebook/pin") => {
            let body_str = String::from_utf8_lossy(&req.body);
            let parsed = Json::parse(&body_str).unwrap_or_else(|_| Json::obj());
            let player_name = parsed
                .get("player")
                .and_then(|v| v.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("Wayfarer")
                .to_string();
            let cid = parsed.get("citizen_id").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let source = parsed
                .get("source")
                .and_then(|v| v.as_str())
                .unwrap_or("Pinned from Grand Archive Census Roll");
            let mut w = state.world.write().unwrap();
            let World { society, live, .. } = &mut *w;
            if let (Some(soc), Some(lv)) = (society.as_ref(), live.as_mut()) {
                let cur_abs = sim::politics::abs_day(lv.year, lv.day_of_year);
                let newly = lv.politics.pin_citizen_record(&player_name, cid, cur_abs, source, soc);
                let cname = soc.citizens.get(cid).map(|c| c.full_name()).unwrap_or_default();
                let mut o = Json::obj();
                o.push_kv("ok", Json::Bool(true));
                o.push_kv("newly_pinned", Json::Bool(newly));
                o.push_kv("citizen_name", Json::str(cname));
                return write_json(stream, "200 OK", &o.encode());
            }
            write_json(stream, "404 Not Found", "{\"error\":\"Live world not active\"}")
        }
        ("GET", "/api/metrics") => {
            let mem = read_process_memory();
            let ws_cnt = state.clients.lock().unwrap().len();
            let w = state.world.read().unwrap();
            let mut root = Json::obj();
            root.push_kv("rss_bytes", Json::Int(mem.rss_bytes as i64));
            root.push_kv("peak_rss_bytes", Json::Int(mem.peak_rss_bytes as i64));
            root.push_kv("private_bytes", Json::Int(mem.private_bytes as i64));
            root.push_kv("rss_mb", f32_round((mem.rss_bytes as f64 / (1024.0 * 1024.0)) as f32, 100.0));
            root.push_kv("peak_rss_mb", f32_round((mem.peak_rss_bytes as f64 / (1024.0 * 1024.0)) as f32, 100.0));
            root.push_kv("private_mb", f32_round((mem.private_bytes as f64 / (1024.0 * 1024.0)) as f32, 100.0));
            root.push_kv("ws_clients", Json::Int(ws_cnt as i64));

            let mut cols = Json::obj();
            let mut rel_cnt = 0usize;
            let mut facts_cnt = 0usize;
            if let (Some(city), Some(soc), Some(live)) = (w.city.as_ref(), w.society.as_ref(), w.live.as_ref()) {
                rel_cnt = live.politics.relations.len();
                facts_cnt = soc.citizens.iter().map(|c| c.facts.len()).sum();
                let bio_cnt: usize = soc.citizens.iter().map(|c| c.biography.len()).sum();
                let nb_cits: usize = live.politics.notebooks.values().map(|n| n.citizens.len()).sum();
                let nb_edges: usize = live.politics.notebooks.values().map(|n| n.edges.len()).sum();
                let active_clues: usize = live
                    .mysteries
                    .cases
                    .iter()
                    .filter(|c| c.status == sim::mysteries::CaseStatus::Open)
                    .map(|c| c.clues.len())
                    .sum();
                root.push_kv("clock", Json::str(live.formatted_clock()));
                root.push_kv("time_scale", f32_round(live.time_scale, 10.0));
                cols.push_kv("buildings", Json::Int(city.buildings.len() as i64));
                cols.push_kv("living_citizens", Json::Int(soc.living_ids.len() as i64));
                cols.push_kv("total_citizens", Json::Int(soc.citizens.len() as i64));
                cols.push_kv("agents", Json::Int(live.agents.len() as i64));
                cols.push_kv("players_online", Json::Int(live.players.len() as i64));
                cols.push_kv("relations", Json::Int(rel_cnt as i64));
                cols.push_kv("goals", Json::Int(live.politics.goals.len() as i64));
                cols.push_kv("notebooks", Json::Int(live.politics.notebooks.len() as i64));
                cols.push_kv("notebook_citizens", Json::Int(nb_cits as i64));
                cols.push_kv("notebook_edges", Json::Int(nb_edges as i64));
                cols.push_kv("cases_total", Json::Int(live.mysteries.cases.len() as i64));
                cols.push_kv("clues_active", Json::Int(active_clues as i64));
                cols.push_kv("council_history", Json::Int(live.politics.council_history.len() as i64));
                cols.push_kv("shortages", Json::Int(live.economy.shortages.len() as i64));
                cols.push_kv("nav_log", Json::Int(live.nav_log.len() as i64));
                cols.push_kv("recent_feed", Json::Int(live.recent_feed.len() as i64));
                cols.push_kv("citizen_facts", Json::Int(facts_cnt as i64));
                cols.push_kv("citizen_biographies", Json::Int(bio_cnt as i64));
            }
            root.push_kv("collections", cols);

            let (uptime_sec, total_ticks, history) = {
                let mut m = state.metrics.lock().unwrap();
                if req.query.get("sample").map(|v| v == "1").unwrap_or(false) || m.samples.is_empty() {
                    m.record_sample(mem, rel_cnt, facts_cnt, ws_cnt);
                }
                (m.uptime_sec(), m.total_ticks, m.history_json())
            };
            root.push_kv("uptime_sec", Json::Int(uptime_sec as i64));
            root.push_kv("total_ticks", Json::Int(total_ticks as i64));
            root.push_kv("history", history);
            write_json(stream, "200 OK", &root.encode())
        }
        ("GET", "/api/cases") => {
            let player_name = req
                .query
                .get("player")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("Wayfarer");
            let w = state.world.read().unwrap();
            if let (Some(city), Some(soc), Some(live)) = (w.city.as_ref(), w.society.as_ref(), w.live.as_ref()) {
                let cur_abs = sim::politics::abs_day(live.year, live.day_of_year);
                let cs = live.mysteries.cases_json(player_name, city, soc, cur_abs);
                return write_json(stream, "200 OK", &cs.encode());
            }
            write_json(stream, "404 Not Found", "{\"error\":\"Live world not active\"}")
        }
        ("GET", "/api/narrative") => {
            let player_name = req
                .query
                .get("player")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("Wayfarer");
            let w = state.world.read().unwrap();
            if let (Some(city), Some(soc), Some(live)) = (w.city.as_ref(), w.society.as_ref(), w.live.as_ref()) {
                let (solved, writ) = live
                    .mysteries
                    .wayfarers
                    .get(player_name)
                    .map(|wf| (wf.cases_solved, wf.writ_standing))
                    .unwrap_or((0, 10));
                let nar = live.narrative.to_json(city, soc, solved, writ);
                return write_json(stream, "200 OK", &nar.encode());
            }
            write_json(stream, "404 Not Found", "{\"error\":\"Live world not active\"}")
        }
        ("POST", "/api/notebook/note") => {
            let body_str = String::from_utf8_lossy(&req.body);
            let parsed = Json::parse(&body_str).unwrap_or_else(|_| Json::obj());
            let player_name = parsed
                .get("player")
                .and_then(|v| v.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("Wayfarer")
                .to_string();
            let cid = parsed.get("citizen_id").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let note = parsed.get("note").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let mut w = state.world.write().unwrap();
            if let Some(ref mut live) = w.live {
                let cur_abs = sim::politics::abs_day(live.year, live.day_of_year);
                live.politics.set_player_note(&player_name, cid, note, cur_abs);
                return write_json(stream, "200 OK", "{\"ok\":true}");
            }
            write_json(stream, "404 Not Found", "{\"error\":\"Live world not active\"}")
        }
        ("POST", "/api/notebook/unlock_civic") => {
            let body_str = String::from_utf8_lossy(&req.body);
            let parsed = Json::parse(&body_str).unwrap_or_else(|_| Json::obj());
            let player_name = parsed
                .get("player")
                .and_then(|v| v.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("Wayfarer")
                .to_string();
            let mut w = state.world.write().unwrap();
            if let Some(ref mut live) = w.live {
                let cur_abs = sim::politics::abs_day(live.year, live.day_of_year);
                let first = live.politics.unlock_civic_charter(&player_name, cur_abs);
                let mut o = Json::obj();
                o.push_kv("ok", Json::Bool(true));
                o.push_kv("newly_unlocked", Json::Bool(first));
                return write_json(stream, "200 OK", &o.encode());
            }
            write_json(stream, "404 Not Found", "{\"error\":\"Live world not active\"}")
        }
        ("GET", "/api/citizen") => {
            let cid = req
                .query
                .get("id")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            let w = state.world.read().unwrap();
            if let (Some(soc), Some(city)) = (w.society.as_ref(), w.city.as_ref()) {
                if let Some(detail) = soc.citizen_detail_json(cid, city) {
                    return write_json(stream, "200 OK", &detail.encode());
                }
            }
            write_json(stream, "404 Not Found", "{\"error\":\"Citizen not found\"}")
        }
        ("POST", "/api/genesis/planet") => {
            let body_str = String::from_utf8_lossy(&req.body);
            let parsed = Json::parse(&body_str).unwrap_or_else(|_| Json::obj());
            let seed_label = parsed
                .get("seed")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "aldoria-42".to_string());
            let seed = Rng::from_seed_str(&seed_label);
            let new_world = World::new_planet(seed, seed_label);
            let planet_json = new_world.planet.to_json().encode();
            let summary = new_world.summary_json();
            {
                let mut w = state.world.write().unwrap();
                *w = new_world;
            }
            broadcast_world_updated(state, summary);
            write_json(stream, "200 OK", &planet_json)
        }
        ("POST", "/api/genesis/region") => {
            let body_str = String::from_utf8_lossy(&req.body);
            let parsed = Json::parse(&body_str).unwrap_or_else(|_| Json::obj());
            let cand_idx = parsed
                .get("candidate_index")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as usize;
            let (region_json, summary) = {
                let mut w = state.world.write().unwrap();
                w.advance_to_region(cand_idx);
                (
                    w.region.as_ref().unwrap().to_json().encode(),
                    w.summary_json(),
                )
            };
            broadcast_world_updated(state, summary);
            write_json(stream, "200 OK", &region_json)
        }
        ("POST", "/api/genesis/city") => {
            let body_str = String::from_utf8_lossy(&req.body);
            let parsed = Json::parse(&body_str).unwrap_or_else(|_| Json::obj());
            let sid = parsed
                .get("settlement_id")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize);
            let (resp_json, summary) = {
                let mut w = state.world.write().unwrap();
                w.advance_to_city_and_live(sid);
                let _ = w.save_to_disk();
                let mut out = Json::obj();
                out.push_kv("summary", w.summary_json());
                out.push_kv("city", w.city.as_ref().unwrap().to_json());
                out.push_kv("society", w.society.as_ref().unwrap().summary_json());
                (out.encode(), w.summary_json())
            };
            broadcast_world_updated(state, summary);
            write_json(stream, "200 OK", &resp_json)
        }
        ("POST", "/api/save") => {
            let res = {
                let w = state.world.read().unwrap();
                w.save_to_disk()
            };
            match res {
                Ok(p) => {
                    let mut o = Json::obj();
                    o.push_kv("ok", Json::Bool(true));
                    o.push_kv("path", Json::str(p.display().to_string()));
                    write_json(stream, "200 OK", &o.encode())
                }
                Err(e) => {
                    let mut o = Json::obj();
                    o.push_kv("ok", Json::Bool(false));
                    o.push_kv("error", Json::str(e));
                    write_json(stream, "500 Internal Server Error", &o.encode())
                }
            }
        }
        ("POST", "/api/timescale") => {
            let body_str = String::from_utf8_lossy(&req.body);
            let parsed = Json::parse(&body_str).unwrap_or_else(|_| Json::obj());
            let scale = parsed
                .get("scale")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0)
                .clamp(0.0, 40.0) as f32;
            let mut w = state.world.write().unwrap();
            if let Some(ref mut lv) = w.live {
                lv.time_scale = scale;
            }
            write_json(stream, "200 OK", "{\"ok\":true}")
        }
        _ => write_response(stream, "404 Not Found", "text/plain", b"Unknown API endpoint"),
    }
}

fn broadcast_world_updated(state: &AppState, summary: Json) {
    let mut ev = Json::obj();
    ev.push_kv("type", Json::str("world_updated"));
    ev.push_kv("summary", summary);
    state.broadcast(&ev.encode());
}

fn handle_ws(mut stream: TcpStream, state: Arc<AppState>) -> std::io::Result<()> {
    let client_id = {
        let mut id = state.next_client_id.lock().unwrap();
        let cur = *id;
        *id += 1;
        cur
    };
    let sender = WsSender::new(stream.try_clone()?);
    {
        let mut clients = state.clients.lock().unwrap();
        clients.push((client_id, sender.clone()));
    }

    // Send hello with current world summary
    {
        let w = state.world.read().unwrap();
        let mut hello = Json::obj();
        hello.push_kv("type", Json::str("hello"));
        hello.push_kv("client_id", Json::Int(client_id as i64));
        hello.push_kv("summary", w.summary_json());
        let _ = sender.send_text(&hello.encode());
    }

    while let Ok(Some(msg)) = read_ws_message(&mut stream) {
        match msg {
            WsMessage::Ping(p) => {
                let _ = sender.send_pong(&p);
            }
            WsMessage::Close => {
                let _ = sender.send_close();
                break;
            }
            WsMessage::Text(txt) => {
                if let Ok(json) = Json::parse(&txt) {
                    handle_ws_command(client_id, &json, &sender, &state);
                }
            }
        }
    }

    // Clean up player from live world on disconnect
    {
        let mut w = state.world.write().unwrap();
        if let Some(ref mut lv) = w.live {
            lv.remove_player(client_id);
        }
    }
    let mut clients = state.clients.lock().unwrap();
    clients.retain(|(id, _)| *id != client_id);
    Ok(())
}

fn handle_ws_command(client_id: u64, json: &Json, sender: &WsSender, state: &AppState) {
    let Some(cmd) = json.get("type").and_then(|v| v.as_str()) else {
        return;
    };
    match cmd {
        "ping" => {
            let _ = sender.send_text("{\"type\":\"pong\"}");
        }
        "join_city" => {
            let name = json
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let snap_opt = {
                let mut w = state.world.write().unwrap();
                let World { city, society, live, .. } = &mut *w;
                if let (Some(c), Some(s), Some(l)) = (city.as_ref(), society.as_ref(), live.as_mut()) {
                    if !l.players.contains_key(&client_id) {
                        l.add_player(client_id, name, c);
                    }
                    Some(l.snapshot_json(s).encode())
                } else {
                    None
                }
            };
            if let Some(snap) = snap_opt {
                let _ = sender.send_text(&snap);
            }
        }
        "move" => {
            let x = json.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let y_opt = json.get("y").and_then(|v| v.as_f64()).map(|v| v as f32);
            let z = json.get("z").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let yaw = json.get("yaw").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let mut w = state.world.write().unwrap();
            let World { city, live, .. } = &mut *w;
            if let (Some(c), Some(l)) = (city.as_ref(), live.as_mut()) {
                if let Some(p) = l.players.get_mut(&client_id) {
                    p.x = x.clamp(-252.0, 252.0);
                    p.z = z.clamp(-252.0, 252.0);
                    let ground = c.terrain_height(p.x, p.z);
                    p.y = if let Some(cy) = y_opt {
                        if let Some(b) = c.buildings.iter().find(|b| b.contains_world(p.x, p.z)) {
                            let max_y = b.ground_y + 0.14 + (b.floors.saturating_sub(1) as f32) * b.floor_height + 0.4;
                            cy.clamp(b.ground_y, max_y)
                        } else {
                            cy.clamp(ground - 0.2, ground + 1.5)
                        }
                    } else {
                        ground
                    };
                    p.yaw = yaw;
                }
            }
        }
        "chat" => {
            let text = json.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
            if text.is_empty() {
                return;
            }
            let sender_name = {
                let mut w = state.world.write().unwrap();
                if let Some(ref mut lv) = w.live {
                    let n = lv
                        .players
                        .get(&client_id)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| format!("Traveler-{client_id}"));
                    lv.push_feed(format!("[Chat] {n}: {text}"));
                    n
                } else {
                    format!("Traveler-{client_id}")
                }
            };
            let mut msg = Json::obj();
            msg.push_kv("type", Json::str("chat"));
            msg.push_kv("from", Json::str(sender_name));
            msg.push_kv("text", Json::str(text));
            state.broadcast(&msg.encode());
        }
        "talk" => {
            let cid = json.get("citizen_id").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let topic = json.get("topic").and_then(|v| v.as_str()).unwrap_or("greeting");
            let reply = {
                let mut w = state.world.write().unwrap();
                let World { city, society, live, .. } = &mut *w;
                if let (Some(c), Some(s), Some(l)) = (city.as_ref(), society.as_ref(), live.as_mut()) {
                    l.talk_to_npc(client_id, cid, topic, c, s)
                } else {
                    None
                }
            };
            if let Some(dlg) = reply {
                let mut o = Json::obj();
                o.push_kv("type", Json::str("dialogue"));
                o.push_kv("payload", dlg.to_json());
                let _ = sender.send_text(&o.encode());
            }
        }
        "buy" => {
            let good_id = json.get("good_id").and_then(|v| v.as_str()).unwrap_or("");
            let building_id = json.get("building_id").and_then(|v| v.as_u64()).map(|v| v as usize);
            let cart_id = json.get("cart_id").and_then(|v| v.as_u64()).map(|v| v as usize);
            let res = {
                let mut w = state.world.write().unwrap();
                if let Some(ref mut lv) = w.live {
                    lv.buy_good(client_id, good_id, building_id, cart_id)
                } else {
                    Err("City not live".into())
                }
            };
            send_action_result(sender, res);
        }
        "eat" => {
            let good_id = json.get("good_id").and_then(|v| v.as_str()).unwrap_or("");
            let res = {
                let mut w = state.world.write().unwrap();
                if let Some(ref mut lv) = w.live {
                    lv.eat_good(client_id, good_id)
                } else {
                    Err("City not live".into())
                }
            };
            send_action_result(sender, res);
        }
        "set_timescale" => {
            let scale = json.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.0, 40.0) as f32;
            let mut w = state.world.write().unwrap();
            if let Some(ref mut lv) = w.live {
                lv.time_scale = scale;
            }
        }
        "accept_favor" => {
            let cid = json.get("citizen_id").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let res = {
                let mut w = state.world.write().unwrap();
                let World { city, society, live, .. } = &mut *w;
                if let (Some(c), Some(s), Some(l)) = (city.as_ref(), society.as_ref(), live.as_mut()) {
                    l.accept_favor_for_player(client_id, cid, c, s)
                } else {
                    Err("City not live".into())
                }
            };
            send_action_result(sender, res);
        }
        "complete_favor" => {
            let favor_id = json.get("favor_id").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let res = {
                let mut w = state.world.write().unwrap();
                let World { society, live, .. } = &mut *w;
                if let (Some(s), Some(l)) = (society.as_mut(), live.as_mut()) {
                    l.complete_favor_for_player(client_id, favor_id, s)
                } else {
                    Err("City not live".into())
                }
            };
            send_action_result(sender, res);
        }
        "lobby_council" => {
            let edict = json.get("edict").and_then(|v| v.as_str()).unwrap_or("");
            let support = json.get("support").and_then(|v| v.as_bool()).unwrap_or(true);
            let res = {
                let mut w = state.world.write().unwrap();
                if let Some(ref mut lv) = w.live {
                    lv.lobby_council_for_player(client_id, edict, support)
                } else {
                    Err("City not live".into())
                }
            };
            send_action_result(sender, res);
        }
        "set_sneak" => {
            let sneaking = json.get("sneaking").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut w = state.world.write().unwrap();
            if let Some(ref mut lv) = w.live {
                lv.set_player_sneak(client_id, sneaking);
            }
        }
        "inspect_clue" => {
            let clue_id = json.get("clue_id").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let res = {
                let mut w = state.world.write().unwrap();
                let World { society, live, .. } = &mut *w;
                if let (Some(s), Some(lv)) = (society.as_ref(), live.as_mut()) {
                    lv.inspect_clue_for_player(client_id, clue_id, s)
                } else {
                    Err("City not live".into())
                }
            };
            send_action_result(sender, res);
        }
        "pay_inn_tab" => {
            let res = {
                let mut w = state.world.write().unwrap();
                let World { city, live, .. } = &mut *w;
                if let (Some(c), Some(lv)) = (city.as_ref(), live.as_mut()) {
                    lv.pay_inn_tab_for_player(client_id, c)
                } else {
                    Err("City not live".into())
                }
            };
            send_action_result(sender, res);
        }
        "rest_at_inn" => {
            let res = {
                let mut w = state.world.write().unwrap();
                let World { city, live, .. } = &mut *w;
                if let (Some(c), Some(lv)) = (city.as_ref(), live.as_mut()) {
                    lv.rest_at_inn_for_player(client_id, c)
                } else {
                    Err("City not live".into())
                }
            };
            send_action_result(sender, res);
        }
        "transfer_lodging" => {
            let bid = json.get("building_id").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let res = {
                let mut w = state.world.write().unwrap();
                let World { city, live, .. } = &mut *w;
                if let (Some(c), Some(lv)) = (city.as_ref(), live.as_mut()) {
                    lv.transfer_lodging_for_player(client_id, bid, c)
                } else {
                    Err("City not live".into())
                }
            };
            send_action_result(sender, res);
        }
        "ask_directions" => {
            let cid = json.get("citizen_id").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let tbid = json.get("target_building_id").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let reply = {
                let mut w = state.world.write().unwrap();
                let World { city, society, live, .. } = &mut *w;
                if let (Some(c), Some(s), Some(l)) = (city.as_ref(), society.as_ref(), live.as_mut()) {
                    l.ask_directions_for_player(client_id, cid, tbid, c, s)
                } else {
                    None
                }
            };
            if let Some(dlg) = reply {
                let mut o = Json::obj();
                o.push_kv("type", Json::str("dialogue"));
                o.push_kv("payload", dlg.to_json());
                let _ = sender.send_text(&o.encode());
            }
        }
        "confront_suspect" => {
            let case_id = json.get("case_id").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let suspect_id = json.get("suspect_id").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let action = json.get("action").and_then(|v| v.as_str()).unwrap_or("press");
            let res = {
                let mut w = state.world.write().unwrap();
                let World { city, society, live, .. } = &mut *w;
                if let (Some(c), Some(s), Some(l)) = (city.as_ref(), society.as_mut(), live.as_mut()) {
                    l.confront_suspect_for_player(client_id, case_id, suspect_id, action, c, s)
                } else {
                    Err("City not live".into())
                }
            };
            send_action_result(sender, res);
        }
        "file_accusation" => {
            let case_id = json.get("case_id").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let suspect_id = json.get("suspect_id").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let motive = json.get("motive").and_then(|v| v.as_str()).unwrap_or("greed");
            let res = {
                let mut w = state.world.write().unwrap();
                let World { city, society, live, .. } = &mut *w;
                if let (Some(c), Some(s), Some(l)) = (city.as_ref(), society.as_mut(), live.as_mut()) {
                    l.file_accusation_for_player(client_id, case_id, suspect_id, motive, c, s)
                } else {
                    Err("City not live".into())
                }
            };
            send_action_result(sender, res);
        }
        "resolve_conspiracy" => {
            let mastermind_id = json.get("mastermind_id").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let accomplice_id = json.get("accomplice_id").and_then(|v| v.as_u64()).map(|v| v as usize);
            let archetype = json.get("archetype").and_then(|v| v.as_str()).unwrap_or("");
            let ending = json.get("ending").and_then(|v| v.as_str()).unwrap_or("expose");
            let (res, broadcast_epilogue) = {
                let mut w = state.world.write().unwrap();
                let World { city, society, live, .. } = &mut *w;
                if let (Some(c), Some(s), Some(l)) = (city.as_ref(), society.as_mut(), live.as_mut()) {
                    match l.resolve_conspiracy_for_player(client_id, mastermind_id, accomplice_id, archetype, ending, c, s) {
                        Ok((won, msg)) => {
                            let epi = if won {
                                let mut ev = Json::obj();
                                ev.push_kv("type", Json::str("grand_resolution"));
                                ev.push_kv("narrative", l.narrative.to_json(c, s, 99, 100));
                                Some(ev.encode())
                            } else {
                                None
                            };
                            (Ok(msg), epi)
                        }
                        Err(e) => (Err(e), None),
                    }
                } else {
                    (Err("City not live".into()), None)
                }
            };
            send_action_result(sender, res);
            if let Some(epi_msg) = broadcast_epilogue {
                state.broadcast(&epi_msg);
            }
        }
        _ => {}
    }
}

fn send_action_result(sender: &WsSender, res: Result<String, String>) {
    let mut o = Json::obj();
    o.push_kv("type", Json::str("action_result"));
    match res {
        Ok(msg) => {
            o.push_kv("ok", Json::Bool(true));
            o.push_kv("message", Json::str(msg));
        }
        Err(err) => {
            o.push_kv("ok", Json::Bool(false));
            o.push_kv("message", Json::str(err));
        }
    }
    let _ = sender.send_text(&o.encode());
}
