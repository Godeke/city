# City — Shared Multi-Scale Historical 3D World

## 1. Vision & Core Pillars
**City** is a multiplayer client–server 3D sandbox inspired by the deep historical characterization of *Dwarf Fortress*, experienced from ground level as an embodied agent inside a living, procedurally evolved city.

- **Setting**: Low-fantasy, pre-industrial / historical fantasy (antiquity progressing into late medieval / Renaissance). Distinct cultures, naming roots, guilds, and subtle mythic remnants rooted in deep history rather than everyday flashy magic.
- **Core Gameplay Pillars**:
  1. **Social & Investigative Sandbox (Primary)**: Explore the city, converse with citizens, trace multi-generational family trees, read civic archives/chronicles, chase rumors, and uncover historical mysteries — including the stories of distant regions that cannot be visited directly.
  2. **Economic & Civic Participation (Architected)**: Jobs, workshops, trading, guilds, property, and civic influence built cleanly atop the live economic simulation.
  3. **Adventure & Survival (Supporting)**: Grounded agent needs (hunger/rest), guards/laws, conflict hooks, and explorable historic ruins in the city outskirts.
- **Multiplayer & Player Entry**:
  - 2–16 player persistent co-op shard (self-hosted or dedicated server).
  - Every player joins as an **outsider / traveler** arriving via regional caravan or harbor with a clean slate, naturally motivating exploration, reputation-building, and historical discovery.

---

## 2. Architecture & Supply-Chain Policy

### Ultra-Lean Dependency Philosophy
To eliminate package-ecosystem supply-chain risk and guarantee long-term maintainability:
- **Server (`server/`)**: Pure Rust (`std`-only, **zero third-party crates**). Deterministic PRNG, 3D noise, HTTP/1.1 static + API server, RFC 6455 WebSocket server, binary snapshot persistence, and append-only chronicle logs are implemented directly in audited in-repo modules.
- **Client (`client/`)**: Pure Vanilla JS ES modules served directly by the Rust server — **zero `npm`, zero bundler, zero runtime CDN calls**.
- **3D Engine (`client/vendor/`)**: A single pinned, locally vendored/forkable `three.module.min.js` checked into the repo with its version, provenance, and SHA-256 checksum recorded in `client/vendor/VENDOR.md`.

### Server–Client Architecture
- **Authoritative Simulation Server**: Runs world genesis (Stages 1–4) and the live city simulation (Stage 5) entirely in RAM for speed.
- **Observable Genesis Protocol**: World generation streams stage snapshots and progress over HTTP/WebSocket so connected clients can watch the planet form, inspect climate/habitability, optionally select a candidate region, watch centuries of regional history unfold, and witness city eras materialize before stepping onto the streets.
- **Persistence**: Self-contained world directories (`worlds/<seed>/`) containing:
  - `snapshot.bin`: Versioned binary snapshot of the entire deterministic world + live simulation state.
  - `chronicle.jsonl`: Append-only human-inspectable event log of regional history, genealogies, and live events.
- **3D Client Visuals & Controls**:
  - Stylized low-poly / procedural 3D meshes assembled from era-aware building grammars.
  - Every building has a deterministically generated, enterable interior streamed by proximity.
  - Toggleable **Third-Person (default)** / **First-Person** camera (`V` to toggle), WASD movement, mouse-look, interact (`E`), dialogue/chronicle/family-tree/world-atlas overlays.

---

## 3. Five-Stage Multi-Scale Simulation Pipeline

All stages are strictly deterministic from a 64-bit world seed (`SplitMix64` / `Xoshiro256++`).

### Stage 1 — Planetary Genesis (Geodesic 3D Globe)
- **Topology**: Subdivided icosphere dual / geodesic mesh (~2,562 cells at subdivision 4, configurable up to ~10,242 cells) — zero polar distortion and uniform 5–6 neighbor adjacency.
- **Tectonics**: 12–18 lithospheric plates (continental & oceanic) with drift velocity vectors. Convergent boundaries uplift mountain ranges and volcanic arcs; divergent boundaries create rifts and mid-ocean ridges; transform faults fracture coastlines.
- **Atmosphere & Ocean Currents**: Latitude-driven Hadley/Ferrel/Polar wind belts deflected by Coriolis force; gyre ocean currents carrying warm equatorial or cold polar thermal anomalies along coastlines.
- **Hydrology, Climate & Habitability**: Elevation lapse rate, ocean thermal modulation, prevailing moisture transport with orographic rain shadows, biome classification, and a composite **Habitability Score** (temperature comfort, freshwater/rainfall, soil/slope, coastal/river access, mineral diversity) to rank candidate cradles of civilization.

### Stage 2 — Global Context & Regional History (~500–1,000 Years)
- **Coarse Global Polities**: Places lightweight distant civilizations across other habitable regions of the globe, generating distant names, cultural traits, exotic goods, mythic legends, and occasional travelers/news that inform the local world.
- **Regional Zoom**: Projects the selected candidate region (plus surrounding drainage basin) onto a higher-resolution regional grid (`96×96` cells) with downscaled terrain, river networks (flow accumulation), fertile floodplains, timber, stone, clay, iron, salt, and copper deposits.
- **Civilization Simulation**: Simulates 600–900 years in annual/decadal ticks:
  - Founding tribes/cultures around high-resource river/coastal sites.
  - Settlement growth, trade routes, cultural divergence (naming syllables, architectural motifs, deities/myths, civic values).
  - Alliances, border wars, schisms, famines/plagues, conquests, golden ages, and collapses that leave historic ruins and artifacts on the map.
  - Selects (or lets the host select) the longest-lived, historically rich city as the **Flagship City**.

### Stage 3 — City Era Materialization (Playable 3D City)
- **Playable Footprint**: ~1–2 km² walkable area (~640m × 640m core + outskirts/docks/farms/nearby ruins) built from the flagship city's regional terrain, river/coast, and resource profile.
- **Era-Layered Urban Growth**:
  1. *Founding Era (Antiquity)*: Organic crooked dirt trade tracks converging on the central hilltop plaza & river ford, defensive Keep, and earliest core structures set back with generous yards (`2.5–5m`).
  2. *Expansion Era (Early Medieval)*: Stone ramparts & 4 cardinal gates, paved grand avenues, polygonal Inner Ring road and ward side-streets, retiring/rerouting superseded Era 1 dirt tracks; Era 2 guild halls, shops & townhouses front the street with modest yards.
  3. *Upheaval, Urban Renewal & Dense Infill*: Straighter paved trade connectors and small cobblestone ward squares cut across recovering districts, retiring obsolete lanes into narrow dead-end alleys or faint mossy old-road scars (logged in City Era Summary & Grand Archive); Era 3 infill packs street-fronting rowhouses and shops tightly along inner-wall curbs (`0.8–1.4m` setback).
  4. *Modern Era (Late Medieval / Renaissance)*: Outer Suburb Boulevard and radial farmstead tracks outside the gates, with Era 4 workshops and homes aligned strictly to road frontages and open yards on outer farmsteads.
- **Zero-Overlap Street-Fronting Invariant & Four Road Surfaces**: Every parcel is sampled along active road edges so doors and hanging trade signs face straight onto streets, guarded by exact OBB-vs-road-segment clearance. Roads render in four visually distinct 3D surfaces: Grand Paved Boulevards (dark dressed cobblestone with stone curbs), Medieval Ward Lanes (lighter weathered flagstone), Dirt Suburb/Farm Tracks, and Retired Old-Road Scars (faint broken mossy cobble).
- **Deterministic Enterable Interiors**: Every building generates interior floor plans (ground floor shop/hall/kitchen, upper living rooms, stairs, doors, workstations, beds, hearths, bookshelves) deterministically from its lot geometry, historical era, and current occupation, streamed by proximity to clients.
- **Regional Links**: Neighboring cities from Stage 2 remain active off-map as origins for caravans, ships, migrants, trade goods, and news.

### Stage 4 — Generational Society & DF-Style Characterization
- **Scale**: 300–600 living citizens + ~1,000–2,000 recorded ancestors simulated across 4–5 generations (~120–150 years leading up to the present day). Zero fake filler crowds — every citizen in the city is a complete individual.
- **Life Simulation**: Birth, parentage, childhood/apprenticeship or formal education (or none), personality facets (curiosity, honesty, ambition, empathy, courage, patience, superstition, greed), skills, career/guild assignment, courtship/marriage (or staying unmarried), children, inheritance of homes/heirlooms, scandals, friendships, rivalries, illnesses, and deaths.
- **Social Memory & Archives**: Significant regional and family events are recorded in:
  - **Civic Archive / Library books** (chronicles of wars, eras, distant polities, genealogies).
  - **Personal Memories** held by citizens (biased by personality, lineage, and hearsay).
  - **Physical Monuments & Heirlooms** linked to historical figures.

### Stage 5 — Live Society, Economy & Knowledge-Graph Dialogue
- **Living Calendar**: Default ~1 in-game day = 36 real minutes (configurable; auto-pauses when 0 players are online by default, optional 24/7 mode). Full daily cycle, weekly market days, seasonal weather, arriving regional caravans, and ongoing life events (marriages, births, aging).
- **Autonomous NPC Routines**: Every living citizen follows utility-driven daily schedules using A*/waypoint street & interior navigation: sleeping at home, eating meals, walking to workshops/stalls/fields/archives, producing & trading goods in a closed-loop economy (coin, wages, food, crafts), socializing in taverns/plazas, and exchanging rumors.
- **Knowledge-Graph Dialogue & Rumor Spread**:
  - NPCs hold a personal set of **Known Facts** (direct memories, family stories, rumors heard from neighbors, books read) tagged with confidence/source/bias.
  - Players converse via structured topic queries (*Self & Family*, *Work & Guild*, *Local Rumors*, *City History*, *Distant Lands*, *Ask about Person/Place/Event*).
  - 100% deterministic and offline out of the box, with a clean pluggable **Dialogue Phrasing Hook** (`DialoguePhraser` trait) so an optional local/API LLM can later phrase replies strictly grounded in the server's fact payload.
- **Player Agency Foundations**:
  - Multiplayer presence (live avatars, chat, shared world state).
  - Investigative journal (collected facts, discovered family links, map pins, archive excerpts).
  - Foundational economic/civic & survival hooks: player coin purse, inventory, buying food/goods from merchants, hunger/stamina/rest, reputation per citizen & faction, and guards responding to disturbances.

### Stage 5B — Living Society, Power Structures, Ambitions & Fog-of-War Notebook
Building atop the physical supply chain and generational society, citizens become social and political actors with long-term agency:
- **Civic Charter, Guilds & Great Houses**:
  - **City Council**: Convenes physically in the Keep / Guild Hall once per 5-day game week (Days 5, 10, 15, 20, 25, 30) with seats for the Chief Steward, Guildmasters (Craft Guild, Provisions & Bakers Guild, Merchant Consortium), Captain of the Watch, and Chief Archivist.
  - **Real Civic & Economic Levers**: Active Council edicts directly affect the simulation — *Market Tax / Caravan Tariff* (Civic Treasury & dynamic prices), *Bread Subsidy / Grain Reserve* (famine mitigation), *Night Watch Expansion* (patrol cadence & security), and *Guild Apprenticeship Charter* (skill growth & Mastership pace) — alongside shop Master Proprietor ownership and succession.
  - **3–4 Great Dynastic Houses**: Anchored to the city's oldest multi-generation lineages from Stage 4, each with a House Head, prestige/influence, allied/rival houses, and competing civic agendas.
- **Multi-Axis, Live-Evolving Relationship Graph**:
  - Directed edges `(from → to)` storing `affinity (-100..+100)`, `trust (0..100)`, `respect (0..100)`, and typed ties (`Kin`, `Friend`, `Rival`, `Mentor/Apprentice`, `Patron/Client`, `Suitor/Spouse`).
  - Relationships shift live during chats, trades, shortages, favors, and Council votes — driving observable life transitions (friendships, courtships & marriages, apprentice promotions to Journeyman/Master, feuds, and reconciliations).
- **Personality-Driven Long-Term Goals & Embodied 3D Actions**:
  - Citizens choose a primary long-term goal from their 6 heritable traits, rank, coin, and relationships (*Earn Mastership*, *Acquire a Shop Charter*, *Win a Council Seat*, *Pass a Guild Edict*, *Court a Partner*, *Sponsor a Youth*, *Settle or Escalate a Feud*, *Secure Household Pantry*) and weave embodied steps into their daily schedules (Council sessions, Guild Hall lobbying, courtship strolls/tavern evenings, mentoring, whispering campaigns).
- **Outsider Catalyst & Layered Fog-of-War Social Notebook**:
  - Players remain outsider Wayfarers who can accept concrete **Favors** tied to an NPC's active goal (deliver petitions, supply scarce goods, vouch for a suitor/apprentice, spread or quiet rumors) to build Guild/House standing and influence outcomes.
  - **Fog-of-War Social Web & Staleness**: Public civic info (Council roster, Guilds/Houses, active Edicts) unlocks upon visiting the Keep/Guild Hall or asking around; personal goals, relationship edges, and grievances start **unknown** and fill into the player's clickable relationship web only as the player meets people or gathers rumors.
  - Every discovered record is stamped with the **day observed** and snapshot values; entries visibly age into *Unverified / Stale* as game weeks pass without fresh intel, highlight **deltas** when refreshed, and support **custom free-text Wayfarer notes** per citizen persisted in `snapshot.bin`.

### Stage 5C — Integrated Architectural Signage, Building Lineages & Business Succession
- **In-World Architectural Signage**: Replaces floating roof labels with projecting wrought-iron hanging trade signs (double-sided illustrated medieval emblems readable at a glance regardless of literacy) beside entrances, carved wooden door-lintel nameboards displaying the business name, and modest street-number / Great House crest plaques on residences and dynastic seats.
- **Multi-Generation Proprietorship & Weighted Succession**: Tracks historical Master Proprietors across Stage 4 generations and live Stage 5 transfers (`Founded`, `Inherited (Kin)`, `Trusted Apprentice`, `Guild Charter`). Succession scores adult kin against shop coworkers/apprentices so a highly skilled, trustworthy apprentice can override an unskilled or untrustworthy family heir — seeding automatic `Coworker` edges, live **Heir Apparent** designations, contested succession rivalries, and workplace gossip.
- **Layered Building Inspection & Fog-of-War**: Reading a sign or stepping inside immediately reveals public facts (business name, era, current Master Proprietor, staff/residents, stockroom) and logs the building in the Wayfarer's Notebook (`Buildings & Shops` tab); inspecting the interior charter, speaking with staff, or visiting the Grand Archive unlocks the multi-generation past-proprietor chain, Heir Apparent rationale, and succession tensions.

### Stage 6 — Procedural Mysteries, Lodging Stakes, Light Stealth & Co-op Investigation
Gives every Wayfarer a grounded reason to engage with the living society, economy, and power structures:
- **Weekly Inn Tab & Outsider's Writ Ladder**: Unregistered outsiders owe a weekly Tavern lodging tab (`18s` every 5-day game week, synced to Council Day). Falling behind triggers a *Sleeping Rough* penalty (faster fatigue, Watch distrust); solving cases earns silver and **Civic Writ Standing** advancing from *Unregistered Outsider* → *Licensed Investigator* (`10s` lodging) → *Citizen's Writ Holder* (permanent private cottage, `0s` upkeep, heightened Council sway).
- **Simulation-Driven Procedural Cases (5 Archetypes)**: 1–2 shared city-wide cases stay posted at the Tavern & Watchhouse at a time, generated from real citizens, rivalries, contested shop successions, and Council politics (*Workshop Theft*, *Succession Sabotage*, *Contraband Smuggling*, *Council Bribery*, *Curfew Rendezvous*). Multiple players can investigate together and share silver + Writ Standing credit on resolution.
- **Physical 3D Clues, Alibi Interviews & Case Board**: Cases place 3–4 inspectable 3D evidence props inside the crime scene and suspect's premises carrying deductive traits (guild, cloak, rank, motive) without spoiling the culprit's name. Asking NPCs to *Investigate Case* yields real witness sightings and cross-checkable alibis, logged in the `[J]` **Cases & Evidence** board for filing formal accusations.
- **Light Stealth, Trespassing & Moral Choices**: Players can crouch/sneak (`[C]`/`[Ctrl]`) to halve detection radius when slipping into private homes or after-hours shops (*Trespassing* + live *Suspicion Meter* watched by awake occupants and City Guards). Once enough evidence is gathered, players can file an official accusation, confront the suspect directly to press for a confession (with non-lethal *Subdue* as a last resort), or accept hush money to bury the case — each choice rippling permanently through shop ownership, Council seats, faction standing, and the Chronicle.

### Stage 6B — Diegetic Wayfinding, Physical Home Inn & Fog-of-War Parchment Map
Grounds exploration and lodging directly inside the physical 3D city without modern GPS clutter:
- **Physical Home Inn & Transferable Lodging**: Arriving Wayfarers start with a rented room at *The Wayfarer's Rest Inn* just outside North Gate (marked by a warm glowing doorway lantern and an interactable bed inside). Paying weekly lodging tabs and resting require physically visiting your Home Inn (or talking to its Innkeeper, or resting inside your earned Citizen's Writ Cottage); players can also transfer lodging to any other Tavern in town.
- **Named Streets, Organic Addresses & 3D Fingerposts**: Every road segment carries a real historical street name (*Northgate Avenue*, *Southbridge Avenue*, *Eastmarket Road*, *Westforge Road*, *Alder Lane*, *Copper Row*, etc.). Residences inherit the street name of the road they front while keeping organic, non-sequential historical build numbers. Physical 3D wooden directional **Fingerposts** stand at the Central Plaza, 4 Gates, and crossroads, accompanied by carved **street-name corner posts**.
- **Landmark Directions & Fog-of-War Parchment Map**: Citizens answer **`Ask Directions`** queries in natural pre-industrial landmark terms (bearing, street name, gates/bridges, hanging trade emblem) and softly mark heard-of locations on your map. A hand-drawn **City Map** tab in `[J]` starts as a rough outline (Walls, 4 Gates, River, Plaza, Grand Avenues, Home Inn) and inks in streets, squares, and buildings only as you physically explore within ~22m — unlocking **Discovered Landmarks** for fast travel as you find them.

### Stage 7 — Architectural Scale, Walkable Multi-Story Interiors & Multi-Floor Simulation
Upgrades the city's architectural proportions and turns multi-story buildings into real, navigable vertical spaces for both players and NPCs:
- **Hybrid Scale & Breathing City Layout**: Enlarges civic halls and workshops by ~30–45% (Keep `~20×18m`, Market Hall `~19×15m`, Archive/Guild Hall `~18×15m`, Taverns/Inns `~16×13m`, Workshops `~12–14.5m × 10–12m`, Houses `~8.2–11m × 7.6–10m`) and expands city walls (`82m → 108m`), inner ring (`56m → 74m`), ward squares, river channel, and outer boulevard proportionally. Single-story industrial workshops (`Smithy`, `Carpenter`) feature tall open timber-raftered ceilings (`4.6m`).
- **Archetype-Tailored Multi-Story Layouts**:
  - **Taverns / Inns**: Ground-floor taproom, hearth & bar plus a wooden staircase up to an **upstairs landing with walled guest bedrooms** — including **Room 1** (your physical rented bedroom with bed, lamp & trunk) and private neighboring guest rooms (`Room 2–3`).
  - **Workshops**: Spacious ground-floor shopfront, craft bays & rear stock area, plus an upstairs **Master's Loft / living & storage quarters** on 2-story workshops.
  - **Civic & Guild Halls** (`Keep`, `Market Hall`, `Grand Archive`, `Guild Hall`): Grand **double-height main naves** with walkable railed **mezzanine galleries** overlooking the floor below, plus upper council/scribe alcoves (and a 3rd-story Keep upper chamber).
  - **Houses & Guardhouses**: Ground hearth/common room + staircase to upstairs family bedrooms or Watch Captain's office.
- **Full Multi-Floor Navigation, Interior Doors & Upstairs Mysteries**:
  - Walkable sloped staircases with stairwell floor cutouts, railed landings, and **floor-aware 3D collision** (so floors never interfere horizontally).
  - Citizens carry floor/elevation state and climb staircases cleanly via stair waypoints to sleep upstairs at night, work in mezzanine galleries & offices, and tend workshop lofts.
  - Upstairs rooms feature openable swinging interior doors (`[E]`) with brass room plates. Your Home Inn `Room 1` is freely accessible (resting `[E]` moves to your upstairs bed), while neighboring Inn rooms, upstairs shop lofts, and upper Watch/Guild offices enforce **Trespassing / Watch Suspicion**, and procedural mystery clues/hidden stashes can spawn upstairs.
- **Indoor Camera & Exterior Culling**: Exterior doors continue culling entire multi-floor interiors beyond 30m; stepping indoors or climbing stairs smoothly tightens the 3rd-person camera behind the player and clamps below the current ceiling, with lit framed windows on every story.

### Stage 7B — Grand Archive Civic Registry, Distinct Witness Sightings & Address Wayfinding
Completes the detective deduction loop across every mystery archetype without breaking diegetic discovery or auto-solving cases:
- **Physical Grand Archive Civic Census Roll**: Visiting the **Grand Archive of Riken** (and pressing `[E]` inside) unlocks a searchable **Civic Census Roll** filtering all living citizens by name/surname initial, profession, guild/Great House, home district, workplace, and age bracket. Players can **`Pin to Notebook`** any promising suspects (recording their public civic data & home address and adding them to the Formal Accusation dropdown) while **Cloak Color** remains a field observation logged only after visually meeting/speaking with a citizen.
- **Diegetic Address Wayfinding & Parchment Map Tooltips**: Any residence address learned via the Archive Registry, Shop Charters, or evidence stashes unlocks directly inside NPC **`Ask Directions`** (pinning a `?` with natural landmark directions). Hovering any discovered building or house on the **Parchment Map** displays its name/address plaque tooltip.
- **Distinct Role-Based Witness Sightings & Alibis**: Each case's designated witnesses hold unique observational leads (cloak color & build seen, direction fled / district, guild badge / rank, or vouching an innocent coworker's alibi) logged individually under **Witness Sightings** on the Case Board, while unrelated passersby point players toward the crime scene, named witnesses, or the Grand Archive.
- **Detective UX Polish**: Floor-strict 3D clue inspection (`|dy| < 1.9m`), indoor-priority `Nearby Citizens` sorting, automatic suspect unlocking from inspected Shop Charters & Clue #4 stashes, clean Chronicle player phrasing, and ascending Case Board ordering.

### Stage 8 — The Vanished Patron & The Grand Conspiracy (Overarching Narrative & Win Condition)
Unifies the entire multi-scale world into a seed-driven overarching detective narrative with a clear arrival hook, escalating breadcrumbs inside routine cases, physical conspiracy evidence, and multiple endings:
- **Opening Hook — The Vanished Patron**: Every Wayfarer arrives summoned by a respected local benefactor (drawn from the city's real society & archives) who pre-paid their first night in **Room 1** of *The Wayfarer's Rest Inn*, then vanished under suspicious circumstances before their arrival. A physical 3D **Wax-Sealed Summons Letter** awaits upstairs in Room 1 (`[E]` to inspect), explaining why the Wayfarer must earn Civic Writ standing and follow the patron's unfinished trail.
- **Four Seed-Driven Procedural Conspiracy Archetypes**: Each world seed deterministically generates one overarching plot anchored to real Stage 2–5 polities, Great Houses, Councilors, and Era 1 landmarks:
  1. *The Shadow Charter Cabal* (a Councilor & faction accomplice orchestrating local crises to seize emergency civic powers).
  2. *The Forged Founding Charter* (a Great House & Archive accomplice altering Era 1 records to erase a rival founding line).
  3. *The Distant Envoy's Pact* (a civic insider funneling treasury silver & secrets to a real rival Stage 2 polity).
  4. *The Sunken Era 1 Secret* (a high insider covering up a perilous historical truth buried in the city's Era 1 Antiquity Ruins).
- **Hidden Threads Inside Routine Cases & Physical Act Sites**: Solving routine procedural cases uncovers recurring **Conspiracy Ciphers & Handler Leads** automatically pinned to the **Grand Mystery** board in `[J]`. In parallel, physical 3D **Conspiracy Evidence** props spawn across Room 1 (Act I), the Grand Archive / Guild Hall mezzanine (Act II), the Keep / Era 1 Ruins (Act III), and the conspirators' private premises — unlocked as Civic Writ Standing rises, complemented by a dedicated **`Vanished Patron`** dialogue topic with innkeepers, archivists, witnesses, and suspects.
- **Grand Reckoning, Multiple Endings & Endless Sandbox**: Once the Wayfarer deduces the **Mastermind**, **Accomplice**, and **True Plot**, they can trigger the **Grand Reckoning** with three distinct endings:
  1. *Expose Before the City Council* (public trial, Mastermind ousted/exiled, Patron vindicated, permanent Citizen's Writ & monument).
  2. *Broker a Shadow Bargain* (private leverage, substantial silver payout & Writ immunity, Cabal ascends in secret).
  3. *Negotiate a Quiet Exile* (bloodless resignation, balanced faction peace, Patron's findings sealed honorably).
  Resolving the Grand Conspiracy presents a full **Historical Victory Epilogue** projecting the next century of the city's history, permanently reshapes Council/faction state, and lets players continue exploring in **Endless Sandbox** mode or forge a fresh planet seed.

---

## 4. Repository Layout

```text
city/
├── DESIGN.md
├── Cargo.toml                  # Rust workspace / binary crate (zero third-party deps)
├── src/
│   ├── main.rs                 # CLI entry, world load/create, server startup
│   ├── util/
│   │   ├── mod.rs
│   │   ├── rng.rs              # Deterministic SplitMix64 / Xoshiro256++
│   │   ├── noise.rs            # 3D simplex / value fBm noise
│   │   ├── json.rs             # Minimal audited JSON encoder & parser
│   │   └── binary.rs           # Versioned binary snapshot reader/writer
│   ├── net/
│   │   ├── mod.rs
│   │   ├── http.rs             # Static file serving + JSON REST API
│   │   ├── ws.rs               # Pure-std RFC 6455 WebSocket + SHA-1/Base64
│   │   └── protocol.rs         # Client/Server message schemas
│   ├── sim/
│   │   ├── mod.rs              # Top-level World orchestrator & persistence
│   │   ├── stage1_planet.rs    # Geodesic icosphere, tectonics, currents, climate
│   │   ├── stage2_region.rs    # Global polities + regional hydrology & 800yr history
│   │   ├── stage3_city.rs      # Era-layered 3D city, road graph, lots, interiors
│   │   ├── stage4_society.rs   # 4-5 generations, genealogy, traits, archives
│   │   └── stage5_live.rs      # Live clock, NPC schedules, economy, rumors, dialogue
│   └── world_state.rs          # Thread-safe shared state, players, journal, actions
└── client/
    ├── index.html
    ├── styles.css
    ├── vendor/
    │   ├── VENDOR.md           # Provenance & SHA-256 for vendored Three.js
    │   └── three.module.min.js # Single pinned/forkable Three.js ES module
    └── js/
        ├── main.js             # App controller, WebSocket client, mode router
        ├── views/
        │   ├── planet_view.js  # Stage 1 interactive 3D geodesic globe & overlays
        │   ├── region_view.js  # Stage 2 regional 3D relief map & history timeline
        │   └── city_view.js    # Stage 3–5 walkable 3D city, interiors, FP/TP cam
        └── ui/
            ├── genesis_hud.js  # Seed entry, stage progress, candidate picker
            ├── dialogue_ui.js  # Knowledge-graph conversation & rumor panel
            ├── archive_ui.js   # Family tree explorer, chronicles, world atlas
            └── player_hud.js   # Needs, coin, inventory, journal, multiplayer chat
```

---

## 5. Development Milestones

1. **Milestone 1 — Core Shell & Stage 1 Planetary Genesis**: Pure-Rust HTTP+WebSocket server, deterministic RNG/noise/JSON/binary utilities, vendored Three.js client, interactive 3D geodesic planet with tectonic plates, elevation, ocean currents, wind/precipitation, temperature, biomes, habitability heatmap, and candidate region selection.
2. **Milestone 2 — Stage 2 Regional History & Global Context**: Coarse global polities across habitable zones + high-res regional zoom (`96×96`), rivers, mineral/fertile resources, 800-year civilization simulation (rise, trade, wars, collapse, ruins, myths), interactive 3D regional relief & history timeline viewer.
3. **Milestone 3 — Stage 3 Procedural 3D City, Interiors & Multiplayer**: Multi-era city growth simulator, organic street network, era-styled buildings with deterministically generated enterable interiors, toggleable third-person/first-person controls, collision/navigation, and real-time multiplayer avatars & chat.
4. **Milestone 4 — Stage 4 Generational Society & Archives**: 4–5 generation life simulation (300–600 living + 1,000+ ancestors), DF-style traits, careers, marriages, inheritance, family tree browser, civic archives/books, and historical monuments linking city landmarks to regional history.
5. **Milestone 5 — Stage 5 Live Society, Economy & Knowledge-Graph Dialogue**: Living calendar, utility-AI daily routines for every citizen, closed-loop goods/coin/food economy, rumor spread, structured topic dialogue with pluggable LLM phraser trait, investigative journal, player trading/needs/reputation, and full binary snapshot persistence.
