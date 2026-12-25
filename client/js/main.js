import * as THREE from '/vendor/three.module.min.js';
import { PlanetView } from '/js/views/planet_view.js';
import { RegionView } from '/js/views/region_view.js';
import { CityView } from '/js/views/city_view.js';
import { DialogueUI } from '/js/ui/dialogue_ui.js';
import { ArchiveUI } from '/js/ui/archive_ui.js';

const viewport = document.getElementById('viewport');
const leftPanel = document.getElementById('left-panel');
const rightPanel = document.getElementById('right-panel');
const bottomBar = document.getElementById('bottom-bar');
const interactPrompt = document.getElementById('interact-prompt');
const subtitleEl = document.getElementById('world-subtitle');
const seedInput = document.getElementById('seed-input');
const playerNameInput = document.getElementById('player-name');
const btnGenerate = document.getElementById('btn-generate');
const btnSave = document.getElementById('btn-save');
const connDot = document.getElementById('conn-dot');
const toastContainer = document.getElementById('toast-container');
const stageButtons = [...document.querySelectorAll('.stage-btn')];

export function showToast(msg) {
  const el = document.createElement('div');
  el.className = 'toast';
  el.textContent = msg;
  toastContainer.appendChild(el);
  setTimeout(() => el.remove(), 3400);
}

const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
renderer.setSize(window.innerWidth, window.innerHeight);
renderer.setClearColor(0x090d14, 1);
viewport.appendChild(renderer.domElement);

const app = {
  renderer,
  clientId: null,
  summary: null,
  currentMode: 1, // 1=planet, 2=region, 5=live city
  activeView: null,
  cityData: null,
  societySummary: null,
  liveState: null,
  insideBuildingId: null,
  insideBuildingStock: null,
  ws: null,
  wsReady: false,
  pendingJoin: false,
};

function wsSend(obj) {
  if (app.ws && app.ws.readyState === WebSocket.OPEN) {
    app.ws.send(JSON.stringify(obj));
  }
}

const archiveUI = new ArchiveUI(document.getElementById('archive-modal'), {
  onToast: showToast,
  getPlayerName: () => playerNameInput.value.trim() || 'Wayfarer',
  getPlayerPos: () => (app.activeView && app.activeView.playerPos
    ? { x: app.activeView.playerPos.x, z: app.activeView.playerPos.z, yaw: app.activeView.playerYaw || 0 }
    : null),
  getClientMetrics: () => (app.activeView && app.activeView.getClientMetrics ? app.activeView.getClientMetrics() : null),
  onTeleportToBuilding: (b) => {
    if (app.activeView && app.activeView.teleportTo && b.door) {
      const dx = b.x - b.door[0];
      const dz = b.z - b.door[1];
      app.activeView.teleportTo(b.door[0], b.door[1], Math.atan2(dx, dz));
      showToast(`Traveled to ${b.name} (${b.street || b.district})`);
    }
  },
  onSaveNote: async (citizenId, note) => {
    const r = await fetch('/api/notebook/note', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        player: playerNameInput.value.trim() || 'Wayfarer',
        citizen_id: citizenId,
        note,
      }),
    });
    if (r.ok) showToast('Saved note to Wayfarer\'s Notebook.');
  },
  onSaveBuildingNote: async (buildingId, note) => {
    const r = await fetch('/api/notebook/building_note', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        player: playerNameInput.value.trim() || 'Wayfarer',
        building_id: buildingId,
        note,
      }),
    });
    if (r.ok) showToast('Saved building note to Wayfarer\'s Notebook.');
  },
  onLobbyCouncil: (edict, support) => {
    wsSend({ type: 'lobby_council', edict, support });
  },
  onPayInnTab: () => wsSend({ type: 'pay_inn_tab' }),
  onFileAccusation: (caseId, suspectId, motive) => {
    wsSend({ type: 'file_accusation', case_id: caseId, suspect_id: suspectId, motive });
  },
  onResolveConspiracy: (mastermindId, accompliceId, archetype, ending) => {
    wsSend({
      type: 'resolve_conspiracy',
      mastermind_id: mastermindId,
      accomplice_id: accompliceId,
      archetype,
      ending,
    });
  },
  onShowEpilogue: (nar) => showVictoryEpilogue(nar),
});

function showVictoryEpilogue(nar) {
  const modal = document.getElementById('epilogue-modal');
  if (!modal || !nar || !nar.resolution) return;
  const r = nar.resolution;
  const cityName = app.cityData?.name || 'the City';
  modal.innerHTML = `
    <div class="archive-window" style="max-width:740px;border-color:rgba(212,168,83,0.75);box-shadow:0 24px 64px rgba(0,0,0,0.85);">
      <div class="modal-header" style="border-bottom:1px solid rgba(212,168,83,0.3);padding-bottom:10px;">
        <div>
          <div class="badge fresh" style="margin-bottom:6px;">GRAND CONSPIRACY RESOLVED • YEAR ${r.year}, DAY ${r.day}</div>
          <div class="modal-title" style="font-size:20px;color:#ffd28a;">${r.headline}</div>
        </div>
        <button id="epi-close" class="btn-secondary">✕</button>
      </div>
      <div class="archive-body" style="padding-top:12px;">
        <div class="card" style="border-color:rgba(212,168,83,0.45);">
          <div style="display:grid;grid-template-columns:1fr 1fr;gap:6px 14px;">
            <div class="stat-row"><span>Conspiracy Uncovered</span><strong>${r.conspiracy_title}</strong></div>
            <div class="stat-row"><span>Ending Chosen</span><strong>${r.ending_title}</strong></div>
            <div class="stat-row"><span>Mastermind</span><strong>${r.mastermind_name}</strong></div>
            <div class="stat-row"><span>Accomplice</span><strong>${r.accomplice_name}${r.flawless ? ' (Flawless!)' : ' (Fled)'}</strong></div>
            <div class="stat-row"><span>Resolved By</span><strong>${r.resolved_by}</strong></div>
            <div class="stat-row"><span>Co-op Investigators</span><strong>${(r.contributors || []).join(', ') || r.resolved_by}</strong></div>
          </div>
        </div>

        <div class="card" style="margin-top:10px;background:rgba(28,22,14,0.65);border-color:rgba(212,168,83,0.35);">
          <h3 style="margin-top:0;color:var(--gold-bright);">Historical Epilogue &amp; Century Forecast</h3>
          ${(r.paragraphs || []).map((p) => `<p style="color:#f5e6c4;line-height:1.6;margin:8px 0;font-size:13.5px;">${p}</p>`).join('')}
        </div>

        <div class="delta-banner" style="margin-top:10px;">
          <strong>Permanent World Changes:</strong> ${r.aftermath}
        </div>

        <div style="display:flex;gap:10px;justify-content:flex-end;margin-top:14px;">
          <button id="epi-continue" class="btn-primary">Continue Exploring ${cityName} (Endless Sandbox)</button>
          <button id="epi-new-world" class="btn-secondary">Forge a New Planet</button>
        </div>
      </div>
    </div>
  `;
  modal.classList.add('open');
  const closeFn = () => {
    modal.classList.remove('open');
    modal.innerHTML = '';
  };
  modal.querySelector('#epi-close')?.addEventListener('click', closeFn);
  modal.querySelector('#epi-continue')?.addEventListener('click', closeFn);
  modal.querySelector('#epi-new-world')?.addEventListener('click', () => {
    closeFn();
    archiveUI.close();
    seedInput.value = `realm-${Math.floor(100 + Math.random() * 899)}`;
    btnGenerate.click();
  });
}
const dialogueUI = new DialogueUI(document.getElementById('dialogue-modal'), {
  onAskTopic: (citizenId, topic) => wsSend({ type: 'talk', citizen_id: citizenId, topic }),
  onAcceptFavor: (citizenId) => {
    wsSend({ type: 'accept_favor', citizen_id: citizenId });
    setTimeout(() => wsSend({ type: 'talk', citizen_id: citizenId, topic: 'ambitions' }), 180);
  },
  onCompleteFavor: (favorId, citizenId) => {
    wsSend({ type: 'complete_favor', favor_id: favorId });
    setTimeout(() => wsSend({ type: 'talk', citizen_id: citizenId, topic: 'greeting' }), 180);
  },
  onConfrontSuspect: (caseId, suspectId, action) => {
    wsSend({ type: 'confront_suspect', case_id: caseId, suspect_id: suspectId, action });
    setTimeout(() => wsSend({ type: 'talk', citizen_id: suspectId, topic: 'case' }), 220);
  },
  onPayInnTab: () => wsSend({ type: 'pay_inn_tab' }),
  onRestAtInn: () => wsSend({ type: 'rest_at_inn' }),
  onTransferLodging: (buildingId, citizenId) => {
    wsSend({ type: 'transfer_lodging', building_id: buildingId });
    setTimeout(() => wsSend({ type: 'talk', citizen_id: citizenId, topic: 'greeting' }), 200);
  },
  onAskDirections: (citizenId, targetBuildingId) => {
    wsSend({ type: 'ask_directions', citizen_id: citizenId, target_building_id: targetBuildingId });
  },
  onBuy: (goodId, buildingId, cartId, citizenId) => {
    wsSend({ type: 'buy', good_id: goodId, building_id: buildingId, cart_id: cartId });
    // Refresh speaker's trade counter right after purchase so real stock decrements visibly
    if (citizenId !== undefined) {
      setTimeout(() => wsSend({ type: 'talk', citizen_id: citizenId, topic: 'work' }), 180);
    }
  },
  onInspectCitizen: (citizenId) => {
    dialogueUI.close();
    archiveUI.openCitizen(citizenId);
  },
});

function updateStepper() {
  const unlocked = app.summary ? app.summary.stage : 1;
  stageButtons.forEach((btn) => {
    const st = Number(btn.dataset.stage);
    btn.disabled = st > unlocked;
    btn.classList.toggle('active', st === app.currentMode);
  });
}

function setActiveView(view, mode) {
  if (app.activeView && app.activeView.dispose) {
    app.activeView.dispose();
  }
  dialogueUI.close();
  archiveUI.close();
  interactPrompt.textContent = '';
  app.activeView = view;
  app.currentMode = mode;
  updateStepper();
}

async function openPlanetView() {
  const res = await fetch('/api/planet');
  const data = await res.json();
  subtitleEl.textContent = `Stage 1 • Planet ${data.name} (${data.cell_count} geodesic cells)`;
  const view = new PlanetView(renderer, data, {
    leftPanel,
    rightPanel,
    bottomBar,
    onSelectCandidate: (cand) => {
      showToast(`Selected cradle #${cand.rank}: ${cand.name} (${Math.round(cand.score * 100)}%)`);
    },
    onZoomRegion: async (candidateIndex) => {
      showToast('Simulating 800 years of regional history...');
      const r = await fetch('/api/genesis/region', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ candidate_index: candidateIndex }),
      });
      if (r.ok) {
        const regData = await r.json();
        await refreshSummary();
        openRegionView(regData);
      }
    },
  });
  setActiveView(view, 1);
}

async function openRegionView(prefetchedData = null) {
  let data = prefetchedData;
  if (!data) {
    const res = await fetch('/api/region');
    if (!res.ok) return;
    data = await res.json();
  }
  subtitleEl.textContent = `Stage 2 • ${data.name} (Years 1–${data.current_year})`;
  const view = new RegionView(renderer, data, {
    leftPanel,
    rightPanel,
    bottomBar,
    onMaterializeCity: async (settlementId) => {
      showToast('Materializing 3D city, 4+ generations of families, and live society...');
      const r = await fetch('/api/genesis/city', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ settlement_id: settlementId }),
      });
      if (r.ok) {
        const payload = await r.json();
        app.summary = payload.summary;
        await openCityView(payload.city, payload.society);
      }
    },
  });
  setActiveView(view, 2);
}

async function openCityView(prefetchedCity = null, prefetchedSociety = null) {
  let cityData = prefetchedCity;
  let socData = prefetchedSociety;
  if (!cityData) {
    const r = await fetch('/api/city');
    if (!r.ok) return;
    cityData = await r.json();
  }
  if (!socData) {
    const r = await fetch('/api/society');
    if (r.ok) socData = await r.json();
  }
  const booksRes = await fetch('/api/books');
  const books = booksRes.ok ? await booksRes.json() : [];

  app.cityData = cityData;
  app.societySummary = socData;
  archiveUI.setData({ books, society: socData, city: cityData });

  subtitleEl.textContent = `Stages 3–5 • ${cityData.name} (${cityData.buildings.length} enterable buildings • ${socData ? socData.living_count : '?'} real citizens)`;

  const view = new CityView(renderer, cityData, socData, {
    onToast: showToast,
    onPlayerMove: (x, y, z, yaw) => wsSend({ type: 'move', x, y, z, yaw }),
    onToggleSneak: (sneaking) => {
      wsSend({ type: 'set_sneak', sneaking });
      showToast(sneaking ? 'Crouching / Sneaking (halved detection radius)' : 'Standing upright');
      app._lastHud = 0;
    },
    onInspectClue: (clue) => {
      wsSend({ type: 'inspect_clue', clue_id: clue.id });
    },
    onRestAtBed: () => {
      wsSend({ type: 'rest_at_inn' });
    },
    onTalkNpc: (citizenId) => wsSend({ type: 'talk', citizen_id: citizenId, topic: 'greeting' }),
    onInspectMonument: (mon) => {
      showToast(`${mon.name}: ${mon.inscription}`);
      archiveUI.recordFacts([{
        id: 900000 + mon.id,
        category: 'history',
        subject: mon.name,
        text: mon.inscription,
        source: 'monument',
        confidence: 100,
      }]);
    },
    onToggleArchive: (tab) => archiveUI.toggle(tab),
    onContextUpdate: (ctx) => {
      const bId = ctx.building ? ctx.building.id : null;
      if (bId !== app.insideBuildingId) {
        app.insideBuildingId = bId;
        app.insideBuildingStock = null;
        if (bId !== null) {
          const pname = encodeURIComponent(playerNameInput.value.trim() || 'Wayfarer');
          fetch(`/api/building?id=${bId}&player=${pname}`)
            .then((r) => (r.ok ? r.json() : null))
            .then((st) => {
              if (app.insideBuildingId === bId) {
                app.insideBuildingStock = st;
                if (st && st.notebook_updates && st.notebook_updates.length > 0) {
                  showToast(st.notebook_updates[0]);
                }
                renderCityHud();
              }
            })
            .catch(() => {});
          // Stepping into the Keep or Guild Hall unlocks the public Civic Charter in the Wayfarer's Notebook!
          if (ctx.building && (ctx.building.kind === 'Keep' || ctx.building.kind === 'Guild Hall')) {
            fetch('/api/notebook/unlock_civic', {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify({ player: playerNameInput.value.trim() || 'Wayfarer' }),
            })
              .then((r) => (r.ok ? r.json() : null))
              .then((res) => {
                if (res && res.newly_unlocked) {
                  showToast('Inspected the Civic Charter — City Council & Factions unlocked in [J]!');
                }
              })
              .catch(() => {});
          }
        } else {
          renderCityHud();
        }
      }
      if (ctx.nearest) {
        if (ctx.nearest.kind === 'door') {
          const b = ctx.nearest.data;
          interactPrompt.textContent = `[E] ${b._doorOpen ? 'Close' : 'Open'} Door — ${b.name} (${b.kind})`;
        } else if (ctx.nearest.kind === 'idoor') {
          const idr = ctx.nearest.data;
          interactPrompt.textContent = `[E] ${idr.open ? 'Close' : 'Open'} ${idr.meta.label}${idr.meta.res ? ' (Private)' : ''}`;
        } else if (ctx.nearest.kind === 'clue') {
          const cd = ctx.nearest.data;
          interactPrompt.textContent = cd.grand
            ? `[E] ${cd.locked ? 'Sealed Grand Evidence' : 'Inspect Grand Mystery'}: ${cd.t}`
            : `[E] Inspect Evidence: ${cd.t}`;
        } else if (ctx.nearest.kind === 'npc') {
          interactPrompt.textContent = `[E] Speak with ${ctx.nearest.data.name} (${ctx.nearest.data.profession})`;
        } else if (ctx.nearest.kind === 'monument') {
          interactPrompt.textContent = `[E] Read Monument: ${ctx.nearest.data.name}`;
        } else if (ctx.nearest.kind === 'archive') {
          interactPrompt.textContent = `[E] Consult Civic Census Roll & Books — ${ctx.nearest.data.name}`;
        } else if (ctx.nearest.kind === 'home_bed') {
          const b = ctx.nearest.data;
          interactPrompt.textContent = b.bed && b.bed[2] > 0
            ? `[E] Rest in Your Rented Bed (Room 1) — ${b.name}`
            : `[E] Rest in Your Rented Bed — ${b.name}`;
        }
      } else if (ctx.building) {
        const flNum = (ctx.floor || 0) + 1;
        const flTag = ctx.building.floors > 1 ? ` • Floor ${flNum}/${ctx.building.floors}` : '';
        interactPrompt.textContent = `Inside ${ctx.building.name} (${ctx.building.kind}${flTag})`;
      } else {
        interactPrompt.textContent = '';
      }
    },
  });

  setActiveView(view, 5);
  renderCityHud();

  const joinMsg = { type: 'join_city', name: playerNameInput.value.trim() || 'Wayfarer' };
  if (app.wsReady) {
    wsSend(joinMsg);
  } else {
    app.pendingJoin = true;
  }
}

function renderCityHud() {
  if (app.currentMode !== 5 || !app.cityData) return;
  const lv = app.liveState;
  const me = lv && lv.players ? lv.players.find((p) => p.id === app.clientId) : null;
  const clock = lv ? lv.clock : `Y${app.cityData.current_year} • Spring • 09:00`;
  const scale = lv ? lv.time_scale : 1;

  // Discover-to-Unlock Fast Travel: starts with ONLY North Gate & Home Inn, unlocking landmarks as you explore!
  const discSet = new Set(me?.discovered_buildings || []);
  const homeInnB = me && me.home_inn_id !== null && me.home_inn_id !== undefined
    ? app.cityData.buildings.find((b) => b.id === me.home_inn_id)
    : app.cityData.buildings.find((b) => b.kind === 'Tavern' && b.name.includes('Wayfarer'));
  const doorStopOf = (label, b) => {
    if (!b || !b.door) return null;
    const dx = b.x - b.door[0];
    const dz = b.z - b.door[1];
    return [label, b.door[0], b.door[1], Math.atan2(dx, dz)];
  };
  const landmarks = [
    ['North Gate', app.cityData.spawn[0], app.cityData.spawn[2], 0],
    homeInnB ? doorStopOf('★ Home Inn', homeInnB) : null,
  ].filter(Boolean);
  for (const b of app.cityData.buildings) {
    if (!discSet.has(b.id) || b.kind === 'Residence' || (homeInnB && b.id === homeInnB.id)) continue;
    if (landmarks.length >= 10) break;
    const shortLabel = b.name.length > 18 ? b.kind : b.name;
    landmarks.push(doorStopOf(shortLabel, b));
  }
  const atHomeInn = homeInnB && app.insideBuildingId === homeInnB.id;

  leftPanel.innerHTML = `
    <h2>${app.cityData.name}</h2>
    <div class="stat-row"><span>Calendar</span><strong>${clock}</strong></div>
    <div class="stat-row"><span>Travelers Online</span><strong>${lv ? lv.players.length : 1}</strong></div>
    <div class="stat-row"><span>Living Citizens</span><strong>${app.societySummary ? app.societySummary.living_count : '-'}</strong></div>

    <h3>Simulation Clock</h3>
    <div class="topic-row">
      ${[0, 1, 5, 20]
        .map(
          (s) =>
            `<button class="btn-secondary ${Math.abs(scale - s) < 0.2 ? 'active' : ''}" data-scale="${s}">${s === 0 ? 'Pause' : `${s}x`}</button>`
        )
        .join('')}
    </div>

    <h3>Wayfarer &amp; Lodging</h3>
    <div class="stat-row"><span>Status</span><strong>${me ? me.writ_tier : 'Unregistered Outsider'}</strong></div>
    <div class="stat-row"><span>Civic Writ Standing</span><strong>${me ? me.writ_standing : 10}/100</strong></div>
    <div class="stat-row"><span>Silver Purse</span><strong>${me ? me.coin : 35}s</strong></div>
    <div class="stat-row"><span>Home Lodging</span><strong>${homeInnB ? homeInnB.name : 'Wayfarer\'s Rest Inn'}</strong></div>
    <div class="stat-row"><span>Weekly Inn Tab</span><strong style="${me && me.sleeping_rough ? 'color:var(--danger);' : ''}">${me ? (me.weekly_tab === 0 ? 'Citizen Cottage (0s)' : me.sleeping_rough ? `OVERDUE (${me.weekly_tab}s)` : `${me.weekly_tab}s (in ${me.days_until_tab}d)`) : '18s (in 1d)'}</strong></div>
    <div class="stat-row"><span>Hunger / Stamina</span><strong>${me ? Math.round(me.hunger) : 18}% / ${me ? Math.round(me.stamina) : 100}%</strong></div>
    <div class="bar-track"><div class="bar-fill" style="width:${me ? Math.max(4, 100 - me.hunger) : 82}%"></div></div>
    ${me && (me.sneaking || me.trespassing || me.suspicion > 1) ? `
      <div class="delta-banner" style="${me.trespassing ? 'border-color:var(--danger);color:#ffb4b4;' : ''}">
        ${me.trespassing ? '⚠ TRESPASSING' : '🕵 SNEAKING'}
        ${me.suspicion > 1 ? ` • Watch Suspicion ${Math.round(me.suspicion)}%` : ''}
      </div>
    ` : ''}
    ${lv && lv.narrative ? `
      <div class="card clickable" id="hud-grand-card" style="margin-top:8px;border-color:${lv.narrative.resolved ? 'rgba(110,194,132,0.6)' : 'rgba(217,72,72,0.55)'};background:${lv.narrative.resolved ? 'rgba(22,52,32,0.35)' : 'rgba(54,20,24,0.35)'};">
        <div class="card-header">
          <span class="card-title" style="font-size:12px;color:#ffd28a;">${lv.narrative.resolved ? '★ Grand Mystery Resolved' : '✉ ' + lv.narrative.act_label}</span>
        </div>
        <div class="meta" style="color:var(--text);font-size:11px;line-height:1.35;margin-top:3px;">${lv.narrative.objective}</div>
      </div>
    ` : ''}

    <div style="margin-top:8px;display:grid;grid-template-columns:1fr 1.15fr auto;gap:5px;">
      <button id="btn-open-map" class="btn-secondary" style="padding:6px 5px;font-size:11.5px;min-width:0;">City Map</button>
      <button id="btn-open-cases" class="btn-primary" style="padding:6px 5px;font-size:11.5px;min-width:0;" title="Open Case Board &amp; Notebook [J]">Cases (${lv ? lv.open_cases_count ?? 2 : 2})</button>
      <button id="btn-cam-toggle" class="btn-secondary" style="padding:6px 7px;font-size:11.5px;" title="Toggle 1st/3rd Person [V]">Cam</button>
    </div>
    ${atHomeInn ? `
      <div style="margin-top:5px;display:flex;gap:5px;">
        ${me && me.weekly_tab > 0 ? `<button id="btn-pay-tab" class="btn-primary" style="flex:1;font-size:11px;">Pay Inn (${me.weekly_tab}s)</button>` : ''}
        <button id="btn-rest-inn" class="btn-secondary" style="flex:1;font-size:11px;">Rest in Bed [E]</button>
      </div>
    ` : `<div class="meta" style="margin-top:4px;">Visit <strong>${homeInnB ? homeInnB.name : 'your Inn'}</strong> (${homeInnB?.street || 'Northgate Avenue'}) to pay tab or rest.</div>`}

    <h3>Satchel</h3>
    ${me && me.inventory.length > 0
      ? me.inventory
          .map(
            (it) => `
            <div class="stat-row">
              <span>${it.id} ×${it.qty}</span>
              <button class="btn-secondary" style="padding:2px 7px;font-size:11px;" data-eat="${it.id}">Eat</button>
            </div>
          `
          )
          .join('')
      : '<div class="meta">Empty satchel — buy bread or stew from bakers & tavernkeepers.</div>'}

    ${app.insideBuildingStock ? `
      <h3>${app.insideBuildingStock.kind === 'Residence' ? 'Home Pantry' : 'Shop Charter & Stock'}: ${app.insideBuildingStock.name}</h3>
      <div class="card">
        <div class="stat-row"><span>Founded</span><strong>Era ${app.insideBuildingStock.era_built || 1} (${app.insideBuildingStock.district || ''})</strong></div>
        ${app.insideBuildingStock.proprietor ? `<div class="stat-row"><span>Master Proprietor</span><strong>${app.insideBuildingStock.proprietor}</strong></div>` : ''}
        ${app.insideBuildingStock.staff && app.insideBuildingStock.staff.length > 0
          ? `<div class="meta" style="margin:3px 0 5px 0;">${app.insideBuildingStock.kind === 'Residence' ? 'Residents' : 'Staff'}: ${app.insideBuildingStock.staff.map((s) => `${s.name} (${s.rank})`).join(', ')}</div>`
          : ''}
        ${app.insideBuildingStock.deep_unlocked && app.insideBuildingStock.succession ? `
          <div class="delta-banner" style="margin:5px 0;">
            <strong>Heir Apparent:</strong> ${app.insideBuildingStock.succession.heir_name}
            <div style="font-size:10px;opacity:0.9;">${app.insideBuildingStock.succession.heir_reason}${app.insideBuildingStock.succession.contested ? ' • ⚠ Contested!' : ''}</div>
          </div>
        ` : ''}
        <div class="stat-row"><span>Treasury</span><strong>${app.insideBuildingStock.coin}s</strong></div>
        ${(app.insideBuildingStock.items || []).length > 0
          ? app.insideBuildingStock.items.map((i) => `<div class="stat-row"><span>${i.name}</span><strong>×${i.qty}</strong></div>`).join('')
          : '<div class="meta">Empty stock / pantry</div>'}
        <div style="margin-top:6px;display:flex;gap:5px;">
          ${!app.insideBuildingStock.deep_unlocked
            ? `<button id="btn-inspect-charter" class="btn-primary" style="flex:1;font-size:11px;">Inspect Charter &amp; Lineage</button>`
            : `<button id="btn-open-bldg-nb" class="btn-secondary" style="flex:1;font-size:11px;">View Lineage in Notebook [J]</button>`}
        </div>
      </div>
    ` : ''}

    <h3>Discovered Landmarks (${landmarks.length})</h3>
    <div class="overlay-grid">
      ${landmarks
        .map(([label, lx, lz, lyaw]) => `<button class="btn-secondary" data-tp="${lx},${lz},${lyaw ?? ''}">${label}</button>`)
        .join('')}
    </div>
    <div class="meta" style="margin-top:4px;">Walk past shops &amp; halls or follow street signs to unlock more landmarks.</div>
  `;

  leftPanel.querySelectorAll('[data-scale]').forEach((b) => {
    b.addEventListener('click', () => wsSend({ type: 'set_timescale', scale: Number(b.dataset.scale) }));
  });
  leftPanel.querySelector('#hud-grand-card')?.addEventListener('click', () => archiveUI.toggle('grand'));
  leftPanel.querySelector('#btn-open-map')?.addEventListener('click', () => archiveUI.toggle('map'));
  leftPanel.querySelector('#btn-open-cases').addEventListener('click', () => archiveUI.toggle('cases'));
  leftPanel.querySelector('#btn-pay-tab')?.addEventListener('click', () => wsSend({ type: 'pay_inn_tab' }));
  leftPanel.querySelector('#btn-rest-inn')?.addEventListener('click', () => wsSend({ type: 'rest_at_inn' }));
  leftPanel.querySelector('#btn-cam-toggle').addEventListener('click', () => {
    if (app.activeView && app.currentMode === 5) {
      app.activeView.firstPerson = !app.activeView.firstPerson;
      app.activeView.playerMesh.visible = !app.activeView.firstPerson;
    }
  });
  leftPanel.querySelectorAll('[data-eat]').forEach((b) => {
    b.addEventListener('click', () => wsSend({ type: 'eat', good_id: b.dataset.eat }));
  });
  const inspBtn = leftPanel.querySelector('#btn-inspect-charter');
  if (inspBtn && app.insideBuildingStock) {
    inspBtn.addEventListener('click', async () => {
      const bId = app.insideBuildingStock.id;
      const pname = encodeURIComponent(playerNameInput.value.trim() || 'Wayfarer');
      const r = await fetch(`/api/building?id=${bId}&player=${pname}&inspect=1`);
      if (r.ok) {
        const st = await r.json();
        app.insideBuildingStock = st;
        showToast(`Inspected ${st.name}'s Charter & past proprietors!`);
        renderCityHud();
      }
    });
  }
  const openBldgNb = leftPanel.querySelector('#btn-open-bldg-nb');
  if (openBldgNb && app.insideBuildingStock) {
    openBldgNb.addEventListener('click', () => {
      archiveUI.openBuilding(app.insideBuildingStock.id);
    });
  }
  leftPanel.querySelectorAll('[data-tp]').forEach((b) => {
    b.addEventListener('click', () => {
      const parts = b.dataset.tp.split(',');
      const tx = Number(parts[0]), tz = Number(parts[1]);
      const tyaw = parts[2] !== '' && parts[2] !== undefined ? Number(parts[2]) : null;
      if (app.activeView && app.activeView.teleportTo) {
        app.activeView.teleportTo(tx, tz, tyaw);
        showToast(`Walked to ${b.textContent}`);
      }
    });
  });

  // Right panel: Nearby citizens (prioritize people on the SAME FLOOR inside your building, then other floors, then outdoors!)
  let nearbyHtml = '<div class="meta">Connecting to live society...</div>';
  if (lv && lv.npcs && app.activeView && app.activeView.playerPos) {
    const px = app.activeView.playerPos.x;
    const py = app.activeView.playerPos.y;
    const pz = app.activeView.playerPos.z;
    const myBldg = app.insideBuildingId;
    const sorted = lv.npcs
      .map((row) => {
        const sameBldg = myBldg !== null && row[11] === myBldg;
        const dy = row[2] - py;
        const sameFloor = Math.abs(dy) <= 1.9;
        return {
          id: row[0],
          dist: Math.hypot(row[1] - px, row[3] - pz),
          dy,
          name: row[8],
          prof: row[9],
          act: row[10],
          sameBldg,
          sameFloor,
        };
      })
      .sort((a, b) => ((b.sameBldg && b.sameFloor) - (a.sameBldg && a.sameFloor)) || (b.sameBldg - a.sameBldg) || (a.dist - b.dist))
      .slice(0, 10);

    nearbyHtml = sorted
      .map(
        (n) => {
          const floorTag = n.sameBldg
            ? (n.sameFloor
              ? '<strong style="color:var(--gold-bright);">Indoors</strong> • '
              : `<span style="color:var(--muted);">${n.dy > 0 ? 'Upstairs' : 'Downstairs'}</span> • `)
            : '';
          const blockedFloor = n.sameBldg && !n.sameFloor ? (n.dy > 0 ? 'upstairs' : 'downstairs') : '';
          return `
        <div class="card clickable" data-talk="${n.id}" data-floor-block="${blockedFloor}" data-npc-name="${n.name.replace(/"/g, '&quot;')}" style="${n.sameBldg && n.sameFloor ? 'border-color:rgba(212,168,83,0.45);' : n.sameBldg ? 'opacity:0.72;' : ''}">
          <div class="card-header">
            <span class="card-title">${n.name}</span>
            <span class="meta">${floorTag}${Math.round(n.dist)}m</span>
          </div>
          <div class="meta">${n.prof} • ${n.act}</div>
        </div>
      `;
        }
      )
      .join('');
  }

  const prevInput = rightPanel.querySelector('#chat-input');
  const prevFocus = prevInput && document.activeElement === prevInput;
  const prevVal = prevInput ? prevInput.value : '';

  rightPanel.innerHTML = `
    <h2>Nearby Citizens</h2>
    <p class="meta" style="margin-top:0;">Click any citizen below (or press <strong>[E]</strong> nearby) to converse and uncover history.</p>
    ${nearbyHtml}

    <h3>City Chronicle & Chat</h3>
    <div class="feed-list">
      ${((lv && lv.feed) || []).slice(-10).reverse().map((f) => `<div class="feed-item">${f}</div>`).join('')}
    </div>
    <div class="chat-row">
      <input id="chat-input" type="text" placeholder="Say something to travelers..." value="${prevVal.replace(/"/g, '&quot;')}" />
      <button id="chat-send" class="btn-secondary">Send</button>
    </div>
  `;

  rightPanel.querySelectorAll('[data-talk]').forEach((c) => {
    c.addEventListener('click', () => {
      const fb = c.dataset.floorBlock;
      if (fb) {
        showToast(`Head ${fb} to speak with ${c.dataset.npcName}.`);
        return;
      }
      wsSend({ type: 'talk', citizen_id: Number(c.dataset.talk), topic: 'greeting' });
    });
  });
  const chatIn = rightPanel.querySelector('#chat-input');
  const sendChat = () => {
    const t = chatIn.value.trim();
    if (!t) return;
    wsSend({ type: 'chat', text: t });
    chatIn.value = '';
  };
  rightPanel.querySelector('#chat-send').addEventListener('click', sendChat);
  chatIn.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') sendChat();
  });
  if (prevFocus) {
    chatIn.focus();
    chatIn.setSelectionRange(prevVal.length, prevVal.length);
  }

  bottomBar.innerHTML = `
    <span><strong>WASD</strong> Move</span>
    <span><strong>Shift</strong> Sprint</span>
    <span><strong>C</strong> Sneak</span>
    <span><strong>Drag</strong> Look</span>
    <span><strong>V</strong> 1st/3rd Cam</span>
    <span><strong>E</strong> Talk/Inspect</span>
    <span><strong>J</strong> Cases &amp; Notebook</span>
  `;
}

async function refreshSummary() {
  const res = await fetch('/api/status');
  app.summary = await res.json();
  seedInput.value = app.summary.seed_label || seedInput.value;
  updateStepper();
}

function connectWs() {
  const proto = location.protocol === 'https:' ? 'wss:' : 'ws:';
  const ws = new WebSocket(`${proto}//${location.host}/ws`);
  app.ws = ws;
  ws.onopen = () => {
    app.wsReady = true;
    connDot.classList.add('online');
    if (app.pendingJoin) {
      app.pendingJoin = false;
      wsSend({ type: 'join_city', name: playerNameInput.value.trim() || 'Wayfarer' });
    }
  };
  ws.onclose = () => {
    app.wsReady = false;
    connDot.classList.remove('online');
    setTimeout(connectWs, 2000);
  };
  ws.onmessage = (ev) => {
    try {
      const msg = JSON.parse(ev.data);
      if (msg.type === 'hello') {
        app.clientId = msg.client_id;
        app.summary = msg.summary;
        seedInput.value = msg.summary.seed_label || seedInput.value;
        updateStepper();
      } else if (msg.type === 'world_updated') {
        app.summary = msg.summary;
        updateStepper();
      } else if (msg.type === 'live_tick') {
        app.liveState = msg;
        if (app.currentMode === 5 && app.activeView) {
          app.activeView.applyLiveTick(msg, app.clientId);
          // Throttle HUD DOM updates gently so buttons stay snappy
          if (!app._lastHud || performance.now() - app._lastHud > 900) {
            app._lastHud = performance.now();
            renderCityHud();
          }
        }
      } else if (msg.type === 'dialogue') {
        dialogueUI.open(msg.payload);
        archiveUI.recordFacts(msg.payload.facts_learned);
        if (archiveUI.isOpen && archiveUI.tab === 'notebook') {
          archiveUI.refreshNotebook();
        }
      } else if (msg.type === 'action_result') {
        showToast(msg.message);
        app._lastHud = 0;
        if (msg.ok && typeof msg.message === 'string' && msg.message.startsWith('GRAND MYSTERY —')) {
          archiveUI.toggle('grand');
        } else if (archiveUI.isOpen && archiveUI.tab === 'notebook') {
          archiveUI.refreshNotebook();
        } else if (archiveUI.isOpen && archiveUI.tab === 'cases') {
          archiveUI.refreshCases();
        } else if (archiveUI.isOpen && archiveUI.tab === 'grand') {
          archiveUI.refreshNarrative();
        }
      } else if (msg.type === 'grand_resolution') {
        if (msg.narrative) {
          archiveUI.narrative = msg.narrative;
          if (archiveUI.isOpen && archiveUI.tab === 'grand') archiveUI.render();
          archiveUI.close();
          showVictoryEpilogue(msg.narrative);
        }
      } else if (msg.type === 'chat') {
        showToast(`${msg.from}: ${msg.text}`);
        app._lastHud = 0;
      }
    } catch (_) {}
  };
}

// Top-bar event wiring
stageButtons.forEach((btn) => {
  btn.addEventListener('click', () => {
    const st = Number(btn.dataset.stage);
    if (st === 1) openPlanetView();
    else if (st === 2) openRegionView();
    else if (st === 5) openCityView();
  });
});

btnGenerate.addEventListener('click', async () => {
  const seed = seedInput.value.trim() || 'aldoria-42';
  btnGenerate.disabled = true;
  btnGenerate.textContent = 'Forging...';
  try {
    const res = await fetch('/api/genesis/planet', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ seed }),
    });
    if (res.ok) {
      await refreshSummary();
      await openPlanetView();
      showToast(`Forged new planet from seed "${seed}"`);
    }
  } finally {
    btnGenerate.disabled = false;
    btnGenerate.textContent = 'Forge Planet';
  }
});

btnSave.addEventListener('click', async () => {
  const res = await fetch('/api/save', { method: 'POST' });
  const data = await res.json();
  showToast(data.ok ? `Saved snapshot: ${data.path}` : `Save failed: ${data.error}`);
});

seedInput.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') btnGenerate.click();
});

window.addEventListener('resize', () => {
  renderer.setSize(window.innerWidth, window.innerHeight);
  if (app.activeView && app.activeView.resize) {
    app.activeView.resize(window.innerWidth, window.innerHeight);
  }
});

let lastT = performance.now();
function loop(now) {
  requestAnimationFrame(loop);
  const dt = Math.min(0.05, (now - lastT) / 1000);
  lastT = now;
  if (app.activeView) {
    app.activeView.update(dt);
    app.activeView.render();
  }
}

async function boot() {
  connectWs();
  await refreshSummary();
  if (app.summary && app.summary.stage >= 5) {
    await openCityView();
  } else if (app.summary && app.summary.stage >= 2) {
    await openRegionView();
  } else {
    await openPlanetView();
  }
  requestAnimationFrame(loop);
}

boot();
