export class ArchiveUI {
  constructor(container, hooks) {
    this.el = container;
    this.hooks = hooks || {};
    this.isOpen = false;
    this.tab = 'cases'; // 'map' | 'cases' | 'notebook' | 'journal' | 'books' | 'genealogy' | 'census' | 'economy'
    this.notebookSub = 'web'; // 'web' | 'buildings' | 'civic' | 'favors'
    this.archiveSub = 'census_roll'; // 'census_roll' | 'books'
    this.books = [];
    this.society = null;
    this.cityData = null;
    this.journalFacts = [];
    this.selectedCitizen = null;
    this.selectedBookIdx = 0;
    this.economy = null;
    this.notebook = null;
    this.casesData = null;
    this.narrative = null;
    this.archiveCensus = null;
    this.serverMetrics = null;
    this.clientMetricHistory = [];
    this.metricsAutoPoll = false;
    this._metricsTimer = null;
    this.censusFilter = { q: '', prof: '', guild: '', district: '', age: '' };
    this.selectedWebNodeId = null;
    this.selectedBuildingId = null;
    this.selectedMapBldgId = null;
    this._nodePositions = [];
    this._mapHits = [];
  }

  getPlayerName() {
    return this.hooks.getPlayerName ? this.hooks.getPlayerName() : 'Wayfarer';
  }

  async refreshArchiveCensus() {
    const pname = encodeURIComponent(this.getPlayerName());
    const r = await fetch(`/api/archive/census?player=${pname}`);
    if (r.ok) {
      this.archiveCensus = await r.json();
      if (this.isOpen && this.tab === 'books') this.render();
    }
  }

  async pinCitizenFromArchive(cid, source = 'Pinned from Grand Archive Census Roll') {
    const res = await fetch('/api/notebook/pin', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ player: this.getPlayerName(), citizen_id: cid, source }),
    });
    if (res.ok) {
      const data = await res.json();
      if (this.archiveCensus && this.archiveCensus.citizens) {
        const row = this.archiveCensus.citizens.find((c) => c.id === cid);
        if (row) row.pinned = true;
      }
      await this.refreshNotebook();
      return data;
    }
    return null;
  }

  async refreshMetrics(recordSample = false) {
    const url = recordSample ? '/api/metrics?sample=1' : '/api/metrics';
    const r = await fetch(url);
    if (r.ok) {
      this.serverMetrics = await r.json();
    }
    if (this.hooks.getClientMetrics) {
      const cm = this.hooks.getClientMetrics();
      if (cm) {
        this.clientMetricHistory.push({
          t: Math.round(performance.now() / 1000),
          heap: cm.js_heap_used_mb ?? 0,
          geos: cm.geometries ?? 0,
          texs: cm.textures ?? 0,
        });
        if (this.clientMetricHistory.length > 60) this.clientMetricHistory.shift();
      }
    }
    if (this.isOpen && this.tab === 'metrics') this.render();
  }

  stopMetricsPoll() {
    if (this._metricsTimer) {
      clearInterval(this._metricsTimer);
      this._metricsTimer = null;
    }
  }

  async refreshEconomy() {
    const r = await fetch('/api/economy');
    if (r.ok) {
      this.economy = await r.json();
      if (this.isOpen && this.tab === 'economy') this.render();
    }
  }

  async refreshCases() {
    const pname = encodeURIComponent(this.getPlayerName());
    const [cr, nr, gr] = await Promise.all([
      fetch(`/api/cases?player=${pname}`),
      fetch(`/api/notebook?player=${pname}`),
      fetch(`/api/narrative?player=${pname}`),
    ]);
    if (cr.ok) this.casesData = await cr.json();
    if (nr.ok) this.notebook = await nr.json();
    if (gr.ok) this.narrative = await gr.json();
    if (this.isOpen && (this.tab === 'cases' || this.tab === 'map' || this.tab === 'grand')) this.render();
  }

  async refreshNarrative() {
    const pname = encodeURIComponent(this.getPlayerName());
    const [gr, nr, cr] = await Promise.all([
      fetch(`/api/narrative?player=${pname}`),
      fetch(`/api/notebook?player=${pname}`),
      fetch(`/api/cases?player=${pname}`),
    ]);
    if (gr.ok) this.narrative = await gr.json();
    if (nr.ok) this.notebook = await nr.json();
    if (cr.ok) this.casesData = await cr.json();
    if (this.isOpen && this.tab === 'grand') this.render();
  }

  async refreshNotebook() {
    const pname = encodeURIComponent(this.getPlayerName());
    const r = await fetch(`/api/notebook?player=${pname}`);
    if (r.ok) {
      this.notebook = await r.json();
      if (
        this.selectedWebNodeId === null &&
        this.notebook.known_citizens &&
        this.notebook.known_citizens.length > 0
      ) {
        this.selectedWebNodeId = this.notebook.known_citizens[0].id;
      }
      if (
        this.selectedBuildingId === null &&
        this.notebook.known_buildings &&
        this.notebook.known_buildings.length > 0
      ) {
        this.selectedBuildingId = this.notebook.known_buildings[0].id;
      }
      if (this.isOpen && this.tab === 'notebook') this.render();
    }
  }

  openBuilding(buildingId) {
    this.selectedBuildingId = buildingId;
    this.tab = 'notebook';
    this.notebookSub = 'buildings';
    this.isOpen = true;
    this.el.classList.add('open');
    this.refreshNotebook();
    this.render();
  }

  setData({ books, society, city }) {
    if (books) this.books = books;
    if (society) this.society = society;
    if (city) this.cityData = city;
  }

  recordFacts(facts) {
    for (const f of facts || []) {
      if (!this.journalFacts.some((x) => x.id === f.id)) {
        this.journalFacts.unshift(f);
      }
    }
    if (this.isOpen && this.tab === 'journal') this.render();
  }

  async openCitizen(citizenId) {
    const res = await fetch(`/api/citizen?id=${citizenId}`);
    if (res.ok) {
      this.selectedCitizen = await res.json();
      this.tab = 'genealogy';
      this.isOpen = true;
      this.el.classList.add('open');
      this.render();
    }
  }

  toggle(forceTab = null) {
    if (forceTab) {
      this.tab = forceTab;
      this.isOpen = true;
    } else {
      this.isOpen = !this.isOpen;
    }
    this.el.classList.toggle('open', this.isOpen);
    if (this.isOpen) {
      if (this.tab === 'economy') this.refreshEconomy();
      if (this.tab === 'notebook') this.refreshNotebook();
      if (this.tab === 'cases' || this.tab === 'map') this.refreshCases();
      if (this.tab === 'grand') this.refreshNarrative();
      if (this.tab === 'books') this.refreshArchiveCensus();
      if (this.tab === 'metrics') this.refreshMetrics(true);
      this.render();
    } else {
      this.stopMetricsPoll();
    }
  }

  close() {
    this.isOpen = false;
    this.stopMetricsPoll();
    this.el.classList.remove('open');
  }

  render() {
    if (!this.isOpen) return;
    const knownCnt = this.notebook?.known_citizens?.length ?? 0;
    const openCasesCnt = (this.casesData?.cases || []).filter((c) => c.status === 'Open').length;
    this.el.innerHTML = `
      <div class="archive-window">
        <div class="modal-header">
          <div class="modal-title">Wayfarer's Case Board, Notebook &amp; Archives</div>
          <button id="arc-close" class="btn-secondary">Close [J]</button>
        </div>

        <div class="topic-row" style="margin-bottom:12px;">
          <button class="btn-secondary ${this.tab === 'grand' ? 'active' : ''}" data-tab="grand" style="border-color:rgba(217,72,72,0.55);">Grand Mystery${this.narrative?.resolved ? ' ✓' : ''}</button>
          <button class="btn-secondary ${this.tab === 'map' ? 'active' : ''}" data-tab="map">City Map</button>
          <button class="btn-secondary ${this.tab === 'cases' ? 'active' : ''}" data-tab="cases">Cases (${openCasesCnt})</button>
          <button class="btn-secondary ${this.tab === 'notebook' ? 'active' : ''}" data-tab="notebook">Society (${knownCnt})</button>
          <button class="btn-secondary ${this.tab === 'journal' ? 'active' : ''}" data-tab="journal">Journal (${this.journalFacts.length})</button>
          <button class="btn-secondary ${this.tab === 'books' ? 'active' : ''}" data-tab="books">Grand Archive</button>
          <button class="btn-secondary ${this.tab === 'genealogy' ? 'active' : ''}" data-tab="genealogy">Family Tree</button>
          <button class="btn-secondary ${this.tab === 'census' ? 'active' : ''}" data-tab="census">Census</button>
          <button class="btn-secondary ${this.tab === 'economy' ? 'active' : ''}" data-tab="economy">Economy</button>
          <button class="btn-secondary ${this.tab === 'metrics' ? 'active' : ''}" data-tab="metrics">Metrics</button>
        </div>

        <div class="archive-body" id="arc-body"></div>
      </div>
    `;

    this.el.querySelector('#arc-close').addEventListener('click', () => this.close());
    this.el.querySelectorAll('[data-tab]').forEach((b) => {
      b.addEventListener('click', () => {
        this.tab = b.dataset.tab;
        if (this.tab === 'economy') this.refreshEconomy();
        if (this.tab === 'notebook') this.refreshNotebook();
        if (this.tab === 'cases' || this.tab === 'map') this.refreshCases();
        if (this.tab === 'grand') this.refreshNarrative();
        if (this.tab === 'books') this.refreshArchiveCensus();
        if (this.tab === 'metrics') {
          this.refreshMetrics(true);
        } else {
          this.stopMetricsPoll();
        }
        this.render();
      });
    });

    const body = this.el.querySelector('#arc-body');
    if (this.tab === 'grand') {
      this.renderGrandMystery(body);
    } else if (this.tab === 'map') {
      this.renderParchmentMap(body);
    } else if (this.tab === 'cases') {
      this.renderCasesBoard(body);
    } else if (this.tab === 'notebook') {
      this.renderNotebook(body);
    } else if (this.tab === 'journal') {
      if (this.journalFacts.length === 0) {
        body.innerHTML = `<p class="meta">Your traveler's journal is empty. Walk up to citizens and press <strong>[E]</strong> to learn about family lineages, city eras, rumors, and distant lands.</p>`;
      } else {
        body.innerHTML = this.journalFacts
          .map(
            (f) => `
            <div class="card">
              <div class="card-header">
                <span class="card-title">${f.subject}</span>
                <span class="badge">${f.category} • ${f.source}</span>
              </div>
              <div class="meta" style="color:var(--text);">${f.text}</div>
            </div>
          `
          )
          .join('');
      }
    } else if (this.tab === 'books') {
      this.renderGrandArchive(body);
    } else if (this.tab === 'genealogy') {
      const c = this.selectedCitizen;
      if (!c) {
        body.innerHTML = `
          <p class="meta">Click "Family Tree" while speaking to any citizen — or load Citizen #0 below to explore the city's multi-generational lineages.</p>
          <button id="load-sample-cit" class="btn-primary">Inspect Founding Ancestor #0</button>
        `;
        body.querySelector('#load-sample-cit').addEventListener('click', () => this.openCitizen(0));
      } else {
        const refChips = (arr) =>
          arr.length === 0
            ? '<span class="meta">None recorded</span>'
            : arr
                .map(
                  (p) =>
                    `<button class="btn-secondary chip" data-cid="${p.id}">${p.name} (${p.alive ? p.profession : `Y${p.birth_year}–${p.death_year}`})</button>`
                )
                .join(' ');
        body.innerHTML = `
          <div class="card">
            <div class="card-header">
              <span class="card-title" style="font-size:16px;">${c.name}</span>
              <span class="badge">${c.alive ? `Age ${c.age} • Gen ${c.generation}` : `Deceased Y${c.death_year} • Gen ${c.generation}`}</span>
            </div>
            <div class="meta">${c.profession} • ${c.education} • Home: ${c.home_name} • Work: ${c.workplace_name}</div>
            <div class="meta">Traits: <strong>${c.traits.join(', ')}</strong> • Coin: ${c.coin}s</div>
          </div>

          <h3>Parents</h3>
          <div class="chip-row">${refChips(c.parents)}</div>
          <h3>Spouse</h3>
          <div class="chip-row">${c.spouse ? refChips([c.spouse]) : '<span class="meta">Unmarried</span>'}</div>
          <h3>Children</h3>
          <div class="chip-row">${refChips(c.children)}</div>
          <h3>Friends & Rivals</h3>
          <div class="chip-row">${refChips(c.friends)}</div>
          ${c.rivals.length ? `<div class="chip-row" style="margin-top:6px;">Rivals: ${refChips(c.rivals)}</div>` : ''}

          <h3>Life Chronicle</h3>
          ${c.biography.map((e) => `<div class="stat-row"><span>Year ${e.year}</span><span style="text-align:right;max-width:78%;">${e.text}</span></div>`).join('')}
        `;
        body.querySelectorAll('[data-cid]').forEach((btn) => {
          btn.addEventListener('click', () => this.openCitizen(Number(btn.dataset.cid)));
        });
      }
    } else if (this.tab === 'census' && this.society) {
      const s = this.society;
      body.innerHTML = `
        <div class="stat-row"><span>Current Year</span><strong>Year ${s.current_year}</strong></div>
        <div class="stat-row"><span>Generations Simulated</span><strong>${s.generations} generations</strong></div>
        <div class="stat-row"><span>Living Citizens (100% Real Agents)</span><strong>${s.living_count}</strong></div>
        <div class="stat-row"><span>Recorded Deceased Ancestors</span><strong>${s.ancestors_count}</strong></div>
        <div class="stat-row"><span>Total Citizens in Family Graph</span><strong>${s.total_recorded}</strong></div>
        <h3>Workforce Breakdown</h3>
        ${(s.professions || [])
          .map((p) => `<div class="stat-row"><span>${p.name}</span><strong>${p.count}</strong></div>`)
          .join('')}
      `;
    } else if (this.tab === 'metrics') {
      this.renderMetrics(body);
    } else if (this.tab === 'economy') {
      const e = this.economy;
      if (!e) {
        body.innerHTML = '<p class="meta">Loading live supply chain & shop inventories...</p>';
      } else {
        body.innerHTML = `
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;">
            <span class="meta">Live flow of raw materials, crafted goods, food carts & household pantries</span>
            <button id="econ-refresh" class="btn-secondary">Refresh</button>
          </div>
          <div class="stat-row"><span>Physical Deliveries Completed</span><strong>${e.total_deliveries}</strong></div>
          <div class="stat-row"><span>Active Haulers in Transit</span><strong>${e.active_hauls}</strong></div>
          <div class="stat-row"><span>Total Meals Eaten</span><strong>${e.total_meals_eaten} (${e.total_family_dinners} family dinners)</strong></div>
          <div class="stat-row"><span>Household Pantries</span><strong>${e.households.total_homes - e.households.low_food_homes}/${e.households.total_homes} stocked (${e.households.low_food_homes} low food, ${e.households.low_firewood_homes} low wood)</strong></div>

          ${e.shortages && e.shortages.length > 0 ? `
            <h3>Recent Shortage Notices</h3>
            ${e.shortages.slice(-5).reverse().map((s) => `<div class="meta" style="color:var(--danger);">• ${s}</div>`).join('')}
          ` : ''}

          <h3>City-Wide Goods & Dynamic Prices</h3>
          ${(e.goods || []).map((g) => `<div class="stat-row"><span>${g.name}</span><strong>${g.total_qty} units • ${g.price}s</strong></div>`).join('')}

          <h3>Street Food Carts</h3>
          ${(e.food_carts || []).map((c) => `
            <div class="card">
              <div class="card-header"><span class="card-title">${c.name}</span><span class="badge">${c.coin ?? 0}s</span></div>
              <div class="meta">${(c.items || []).map((i) => `${i.name} ×${i.qty}`).join(' · ') || 'Sold out — awaiting restock'}</div>
            </div>
          `).join('')}

          <h3>Workshops, Warehouses & Farms</h3>
          ${(e.shops || []).map((sh) => `
            <div class="card">
              <div class="card-header"><span class="card-title">${sh.name} (${sh.kind})</span><span class="meta">${sh.coin}s</span></div>
              <div class="meta">${(sh.items || []).map((i) => `${i.name} ×${i.qty}`).join(' · ') || 'Empty stockroom'}</div>
            </div>
          `).join('')}
        `;
        body.querySelector('#econ-refresh').addEventListener('click', () => this.refreshEconomy());
      }
    }
  }

  renderParchmentMap(body) {
    const city = this.cityData;
    const wf = this.casesData?.wayfarer || {};
    if (!city) {
      body.innerHTML = '<p class="meta">City chart not loaded yet.</p>';
      return;
    }
    const discSet = new Set(wf.discovered_buildings || []);
    const heardSet = new Set(wf.heard_buildings || []);
    const openCases = (this.casesData?.cases || []).filter((c) => c.status === 'Open');
    const caseSceneIds = new Set(openCases.map((c) => c.crime_scene_id));
    const homeId = wf.home_inn_id ?? null;

    const selB = this.selectedMapBldgId !== null
      ? city.buildings.find((b) => b.id === this.selectedMapBldgId)
      : (homeId !== null ? city.buildings.find((b) => b.id === homeId) : null);

    body.innerHTML = `
      <div class="notebook-grid" style="height:100%;">
        <div class="web-canvas-wrap" style="background:#d9c8a3;border-color:#9e8253;position:relative;">
          <canvas id="parchment-map-canvas" class="web-canvas"></canvas>
          <div id="parchment-hover-tip" style="display:none;position:absolute;pointer-events:none;background:rgba(36,24,12,0.95);color:#f5e6c4;border:1px solid #c99d53;border-radius:6px;padding:4px 8px;font-size:11.5px;z-index:10;white-space:nowrap;box-shadow:0 3px 10px rgba(0,0,0,0.4);"></div>
          <div class="web-legend" style="background:rgba(48,34,18,0.92);color:#e8d8b5;">
            <span><strong style="color:#ffd266;">★</strong> Home Inn</span>
            <span><strong style="color:#422c16;">■</strong> Discovered</span>
            <span><strong style="color:#8c6940;">◌ ?</strong> Heard Of</span>
            <span><strong style="color:#b83333;">●</strong> Case Scene</span>
            <span><strong style="color:#2b6cb0;">▲</strong> You</span>
            <span><em>Walk within 22m to ink buildings onto chart</em></span>
          </div>
        </div>
        <div class="dossier-pane">
          <div class="card">
            <div class="card-header">
              <span class="card-title">Wayfarer's Parchment Chart — ${city.name}</span>
              <span class="badge fresh">${discSet.size} / ${city.buildings.length} Mapped</span>
            </div>
            <div class="meta">
              Home Lodging: <strong>${wf.home_inn_name || 'The Wayfarer\'s Rest Inn'}</strong>
              ${wf.home_inn_street ? ` (${wf.home_inn_street})` : ''}
            </div>
          </div>

          ${selB ? `
            <div class="card">
              <div class="card-header">
                <span class="card-title">${selB.name}</span>
                <span class="badge ${discSet.has(selB.id) ? 'fresh' : 'aging'}">${discSet.has(selB.id) ? 'Discovered' : 'Heard Of'}</span>
              </div>
              <div class="meta">${selB.kind} • ${selB.district} • Street: <strong>${selB.street || 'City Lane'}</strong> • Era ${selB.era_built}</div>
              ${discSet.has(selB.id) ? `
                <div style="margin-top:6px;display:flex;gap:6px;">
                  <button id="map-walk-here" class="btn-primary" style="font-size:11px;">Travel to Doorstep</button>
                  <button id="map-open-bldg" class="btn-secondary" style="font-size:11px;">Open in Notebook</button>
                </div>
              ` : '<div class="meta" style="margin-top:5px;"><em>Follow street signs &amp; landmarks to discover this place in person!</em></div>'}
            </div>
          ` : '<div class="meta">Click any inked building or rumor pin on the parchment chart to inspect it.</div>'}

          <h3>Discovered Landmarks (${[...discSet].filter((id) => { const b = city.buildings[id]; return b && b.kind !== 'Residence'; }).length})</h3>
          <div class="chip-row">
            ${city.buildings
              .filter((b) => discSet.has(b.id) && b.kind !== 'Residence')
              .map((b) => `<button class="btn-secondary chip" data-map-pick="${b.id}">${b.id === homeId ? '★ ' : ''}${b.name}</button>`)
              .join('') || '<span class="meta">Explore past North Gate to ink landmarks!</span>'}
          </div>
        </div>
      </div>
    `;

    body.querySelectorAll('[data-map-pick]').forEach((btn) => {
      btn.addEventListener('click', () => {
        this.selectedMapBldgId = Number(btn.dataset.mapPick);
        this.render();
      });
    });
    body.querySelector('#map-walk-here')?.addEventListener('click', () => {
      if (selB && this.hooks.onTeleportToBuilding) {
        this.hooks.onTeleportToBuilding(selB);
        this.close();
      }
    });
    body.querySelector('#map-open-bldg')?.addEventListener('click', () => {
      if (selB) this.openBuilding(selB.id);
    });

    const canvas = body.querySelector('#parchment-map-canvas');
    if (canvas) {
      this.drawParchmentCanvas(canvas, city, discSet, heardSet, caseSceneIds, homeId);
    }
  }

  drawParchmentCanvas(canvas, city, discSet, heardSet, caseSceneIds, homeId) {
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(320, Math.floor(rect.width || 450));
    const h = Math.max(320, Math.floor(rect.height || 380));
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = w * dpr;
    canvas.height = h * dpr;
    const ctx = canvas.getContext('2d');
    ctx.scale(dpr, dpr);

    // Aged parchment paper wash
    const grad = ctx.createRadialGradient(w * 0.5, h * 0.5, 20, w * 0.5, h * 0.5, Math.max(w, h) * 0.65);
    grad.addColorStop(0, '#e8dab8');
    grad.addColorStop(1, '#cbb382');
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, w, h);

    // World [-220..220] -> Canvas coords (North = -Z = UP, East = +X = RIGHT)
    const scale = Math.min(w, h) / 445;
    const ox = w * 0.5;
    const oy = h * 0.5;
    const toX = (wx) => ox + wx * scale;
    const toY = (wz) => oy + wz * scale;

    // 1. River sketch (always known geographically)
    if (city.has_river) {
      ctx.save();
      ctx.beginPath();
      for (let wx = -225; wx <= 225; wx += 8) {
        const rz = city.river_z_offset + Math.sin(wx * 0.018) * 14.0;
        if (wx === -225) ctx.moveTo(toX(wx), toY(rz));
        else ctx.lineTo(toX(wx), toY(rz));
      }
      ctx.strokeStyle = 'rgba(72, 118, 146, 0.55)';
      ctx.lineWidth = 14 * scale;
      ctx.stroke();
      ctx.restore();
    }

    // 2. Rough outline roads: Grand Boulevards always drawn; side lanes drawn once nearby building is discovered!
    const discCoords = [...discSet]
      .map((id) => city.buildings[id])
      .filter(Boolean);
    for (const r of city.roads || []) {
      if (r.retired) continue;
      const isMain = r.surface === 'boulevard';
      const nearDisc = isMain || discCoords.some((b) => Math.hypot(b.x - (r.x1 + r.x2) * 0.5, b.z - (r.z1 + r.z2) * 0.5) < 44);
      if (!nearDisc) continue;
      ctx.beginPath();
      ctx.moveTo(toX(r.x1), toY(r.z1));
      ctx.lineTo(toX(r.x2), toY(r.z2));
      ctx.strokeStyle = isMain ? 'rgba(84, 62, 38, 0.72)' : 'rgba(116, 90, 56, 0.52)';
      ctx.lineWidth = Math.max(1.5, r.w * scale * 0.65);
      ctx.stroke();
    }

    // 3. Central Plaza disc
    ctx.beginPath();
    ctx.arc(toX(0), toY(0), 19 * scale, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(148, 122, 86, 0.45)';
    ctx.fill();
    ctx.strokeStyle = '#5c4226';
    ctx.lineWidth = 1;
    ctx.stroke();

    // 4. City Walls outline (always visible as city boundary!)
    for (const wl of city.walls || []) {
      ctx.beginPath();
      ctx.moveTo(toX(wl.x1), toY(wl.z1));
      ctx.lineTo(toX(wl.x2), toY(wl.z2));
      ctx.strokeStyle = wl.gate ? '#8c4b24' : '#3d2c1c';
      ctx.lineWidth = wl.gate ? 1.5 : 3;
      if (wl.gate) ctx.setLineDash([3, 3]);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // 5. Fog-of-War Buildings: Discovered inked solid; Heard-of drawn as faint dashed ? circles!
    this._mapHits = [];
    for (const b of city.buildings) {
      const isDisc = discSet.has(b.id);
      const isHeard = heardSet.has(b.id) || (caseSceneIds.has(b.id) && heardSet.has(b.id));
      const isHome = b.id === homeId;
      if (!isDisc && !isHeard && !isHome) continue;

      const bx = toX(b.x);
      const by = toY(b.z);
      const isLandmark = b.kind !== 'Residence';
      const sz = isHome ? 6.5 : isLandmark ? 5 : 3.2;
      this._mapHits.push({ id: b.id, x: bx, y: by, r: Math.max(8, sz + 4), name: b.name, kind: b.kind, district: b.district, disc: isDisc });

      ctx.save();
      if (isHome) {
        ctx.fillStyle = '#e09a1d';
        ctx.strokeStyle = '#4a2b09';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(bx, by, 6.5, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      } else if (isDisc) {
        ctx.fillStyle = b.id === this.selectedMapBldgId ? '#c97b1e' : isLandmark ? '#3b2514' : '#7a5c3c';
        ctx.fillRect(bx - sz * 0.5, by - sz * 0.5, sz, sz);
      } else {
        ctx.strokeStyle = '#7c5a34';
        ctx.setLineDash([2, 2]);
        ctx.beginPath();
        ctx.arc(bx, by, 5.5, 0, Math.PI * 2);
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.fillStyle = '#5a3d1e';
        ctx.font = 'bold 9px Georgia, serif';
        ctx.textAlign = 'center';
        ctx.fillText('?', bx, by + 3);
      }

      if (caseSceneIds.has(b.id) && (isDisc || isHeard)) {
        ctx.strokeStyle = '#b82525';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(bx, by, 8.5, 0, Math.PI * 2);
        ctx.stroke();
      }

      if (isHome || b.id === this.selectedMapBldgId) {
        ctx.font = 'bold 10px Georgia, serif';
        ctx.fillStyle = '#2b1b0c';
        ctx.textAlign = 'center';
        ctx.fillText(b.name, bx, by - 9);
      }
      ctx.restore();
    }

    // 6. Live Player Position Marker
    const pos = this.hooks.getPlayerPos ? this.hooks.getPlayerPos() : null;
    if (pos) {
      const px = toX(pos.x);
      const py = toY(pos.z);
      ctx.save();
      ctx.translate(px, py);
      ctx.rotate(-pos.yaw);
      ctx.fillStyle = '#1d5fa8';
      ctx.strokeStyle = '#ffffff';
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(0, 7);
      ctx.lineTo(-5, -5);
      ctx.lineTo(5, -5);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
      ctx.restore();
    }

    // Compass Rose (Top-Right) & Geographic Outline Labels
    ctx.save();
    ctx.fillStyle = '#4a3319';
    ctx.font = 'bold 12px Georgia, serif';
    ctx.textAlign = 'center';
    ctx.fillText('N', w - 26, 22);
    ctx.fillText('▲', w - 26, 35);
    ctx.font = 'italic 10px Georgia, serif';
    ctx.fillStyle = 'rgba(74, 51, 25, 0.88)';
    ctx.textAlign = 'left';
    ctx.fillText('North Gate', toX(10), toY(-108));
    ctx.textAlign = 'center';
    ctx.fillText('Central Plaza', toX(0), toY(28));
    ctx.fillText('South Bridge', toX(0), toY(city.river_z_offset + 10) + 12);
    ctx.textAlign = 'right';
    ctx.fillText('West Gate', toX(-110), toY(-10));
    ctx.textAlign = 'left';
    ctx.fillText('East Gate', toX(110), toY(-10));
    ctx.restore();

    const tip = canvas.parentElement?.querySelector('#parchment-hover-tip');
    canvas.onmousemove = (ev) => {
      if (!tip) return;
      const r = canvas.getBoundingClientRect();
      const mx = ev.clientX - r.left;
      const my = ev.clientY - r.top;
      let hit = null;
      for (const h of this._mapHits) {
        if (Math.hypot(mx - h.x, my - h.y) <= h.r) {
          hit = h;
          break;
        }
      }
      if (hit) {
        tip.style.display = 'block';
        tip.style.left = `${Math.min(r.width - 170, Math.max(8, mx + 12))}px`;
        tip.style.top = `${Math.max(8, my - 28)}px`;
        tip.innerHTML = `<strong>${hit.name}</strong> <span style="opacity:0.8;">(${hit.kind} • ${hit.district})</span>`;
        canvas.style.cursor = 'pointer';
      } else {
        tip.style.display = 'none';
        canvas.style.cursor = 'default';
      }
    };
    canvas.onmouseleave = () => {
      if (tip) tip.style.display = 'none';
    };
    canvas.onclick = (ev) => {
      const r = canvas.getBoundingClientRect();
      const mx = ev.clientX - r.left;
      const my = ev.clientY - r.top;
      for (const hit of this._mapHits) {
        if (Math.hypot(mx - hit.x, my - hit.y) <= hit.r) {
          this.selectedMapBldgId = hit.id;
          this.render();
          break;
        }
      }
    };
  }

  renderCasesBoard(body) {
    const data = this.casesData;
    if (!data) {
      body.innerHTML = '<p class="meta">Loading Notice Board &amp; active mysteries...</p>';
      return;
    }
    const wf = data.wayfarer || {};
    const openCases = (data.cases || []).filter((c) => c.status === 'Open');
    const closedCases = (data.cases || []).filter((c) => c.status !== 'Open');
    const knownSuspects = (this.notebook?.known_citizens || []);

    body.innerHTML = `
      <div class="card">
        <div class="card-header">
          <span class="card-title">${wf.writ_tier || 'Unregistered Outsider'} — Civic Writ Standing ${wf.writ_standing ?? 10}/100</span>
          <span class="badge ${wf.sleeping_rough ? 'stale' : 'fresh'}">
            ${wf.weekly_tab === 0 ? `Cottage: ${wf.cottage_name || 'Owned'}` : wf.sleeping_rough ? 'SLEEPING ROUGH (Tab Overdue!)' : `Inn Tab: ${wf.weekly_tab}s (due in ${wf.days_until_tab}d)`}
          </span>
        </div>
        <div class="bar-track"><div class="bar-fill" style="width:${Math.min(100, wf.writ_standing ?? 10)}%"></div></div>
        <div style="display:flex;justify-content:space-between;align-items:center;margin-top:6px;flex-wrap:wrap;gap:6px;">
          <span class="meta" style="margin:0;">Solved: <strong>${wf.cases_solved ?? 0}</strong> • Buried: <strong>${wf.cases_compromised ?? 0}</strong> • Reach 40 for Licensed Investigator (10s tab), 80 for Citizen's Writ Cottage (0s tab)!</span>
          <div style="display:flex;gap:6px;">
            ${wf.weekly_tab > 0 ? `<button id="cb-pay-tab" class="btn-primary" style="font-size:11px;">Pay Inn Tab (${wf.weekly_tab}s)</button>` : ''}
            <button id="cb-refresh" class="btn-secondary" style="font-size:11px;">Refresh</button>
          </div>
        </div>
      </div>

      <h3>Open Shared City Cases (${openCases.length})</h3>
      ${openCases.length === 0 ? '<p class="meta">No open mysteries right now — check back tomorrow.</p>' : openCases.map((c) => `
        <div class="card">
          <div class="card-header">
            <span class="card-title" style="font-size:15px;">#${c.id}: ${c.title}</span>
            <span class="badge">${c.archetype} • ${c.reward_coin}s + ${c.reward_writ} Writ</span>
          </div>
          <div class="meta" style="color:var(--text);margin-top:4px;">${c.summary}</div>
          <div class="meta" style="margin-top:4px;">
            Crime Scene: <strong>${c.crime_scene_name} (${c.crime_scene_kind})</strong> •
            Patron: <strong>${c.patron_name}</strong> •
            Evidence: <strong>${c.found_clues.length}/${c.total_clues}</strong>
            ${c.confessed ? ' • <span class="badge fresh">CONFESSION OBTAINED</span>' : ''}
            ${c.contributors.length ? ` • Co-op Investigators: <em>${c.contributors.join(', ')}</em>` : ''}
          </div>

          ${c.found_clues.length > 0 ? `
            <div class="facts-box">
              <div class="facts-title">Collected Physical Evidence</div>
              ${c.found_clues.map((cl) => `
                <div class="fact-item">
                  <span class="badge fresh">${cl.building_name}</span>
                  <strong>${cl.title}</strong> — ${cl.deduction}
                  <span class="meta">(Found by ${cl.discovered_by.join(', ')})</span>
                </div>
              `).join('')}
            </div>
          ` : '<div class="meta" style="margin-top:6px;"><em>Visit <strong>' + c.crime_scene_name + '</strong> and press <strong>[E]</strong> on glowing clues inside, or ask locals to Investigate Case!</em></div>'}

          ${c.witness_notes.length > 0 ? `
            <div class="facts-box">
              <div class="facts-title">Witness Sightings &amp; Alibi Notes</div>
              ${c.witness_notes.map((n) => `<div class="fact-item">• ${n}</div>`).join('')}
            </div>
          ` : ''}

          <div class="facts-box">
            <div class="facts-title">File Formal Accusation (Watch Captain / Patron)</div>
            ${knownSuspects.length === 0
              ? '<div class="meta">Meet suspects in town first so they appear in your Wayfarer\'s Notebook shortlist!</div>'
              : `
                <div style="display:flex;gap:6px;flex-wrap:wrap;align-items:center;">
                  <select class="case-select" data-acc-suspect="${c.id}" style="background:#182130;color:var(--text);border:1px solid rgba(255,255,255,0.16);border-radius:6px;padding:5px 8px;font-size:12px;">
                    ${knownSuspects.map((s) => `<option value="${s.id}">${s.name} (${s.profession}${s.guild ? ', ' + s.guild : ''})</option>`).join('')}
                  </select>
                  <select class="case-select" data-acc-motive="${c.id}" style="background:#182130;color:var(--text);border:1px solid rgba(255,255,255,0.16);border-radius:6px;padding:5px 8px;font-size:12px;">
                    <option value="greed">Motive: Greed / Workshop Theft</option>
                    <option value="succession">Motive: Shop Succession Sabotage</option>
                    <option value="rivalry">Motive: Guild Rivalry / Smuggling</option>
                    <option value="politics">Motive: Council Bribery / Politics</option>
                    <option value="secret">Motive: Secret After-Curfew Dealings</option>
                  </select>
                  <button class="btn-primary" data-file-acc="${c.id}">File Accusation</button>
                </div>
              `}
          </div>
        </div>
      `).join('')}

      ${closedCases.length > 0 ? `
        <h3>Resolved &amp; Closed Cases (${closedCases.length})</h3>
        ${closedCases.map((c) => `
          <div class="card" style="opacity:0.75;">
            <div class="card-header">
              <span class="card-title">#${c.id}: ${c.title}</span>
              <span class="badge ${c.status === 'Solved' ? 'fresh' : 'stale'}">${c.status}</span>
            </div>
            <div class="meta">${c.resolution_summary || c.summary}</div>
          </div>
        `).join('')}
      ` : ''}
    `;

    body.querySelector('#cb-refresh')?.addEventListener('click', () => this.refreshCases());
    body.querySelector('#cb-pay-tab')?.addEventListener('click', () => {
      if (this.hooks.onPayInnTab) {
        this.hooks.onPayInnTab();
        setTimeout(() => this.refreshCases(), 250);
      }
    });
    body.querySelectorAll('[data-file-acc]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const cid = Number(btn.dataset.fileAcc);
        const susSel = body.querySelector(`[data-acc-suspect="${cid}"]`);
        const motSel = body.querySelector(`[data-acc-motive="${cid}"]`);
        if (susSel && motSel && this.hooks.onFileAccusation) {
          this.hooks.onFileAccusation(cid, Number(susSel.value), motSel.value);
          setTimeout(() => this.refreshCases(), 300);
        }
      });
    });
  }

  renderNotebook(body) {
    const nb = this.notebook;
    if (!nb) {
      body.innerHTML = '<p class="meta">Opening Wayfarer\'s Notebook...</p>';
      return;
    }

    const activeFavors = (nb.favors || []).filter((f) => !f.completed).length;
    const knownBldgsCnt = (nb.known_buildings || []).length;
    const councilDays = nb.days_until_council;
    const councilTag = councilDays === 0 ? 'TODAY at 10:30!' : `in ${councilDays}d`;

    body.innerHTML = `
      <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px;gap:8px;flex-wrap:wrap;">
        <div class="topic-row" style="margin:0;">
          <button class="btn-secondary ${this.notebookSub === 'web' ? 'active' : ''}" data-nbsub="web">Social Web (${nb.known_citizens.length})</button>
          <button class="btn-secondary ${this.notebookSub === 'buildings' ? 'active' : ''}" data-nbsub="buildings">Buildings &amp; Shops (${knownBldgsCnt})</button>
          <button class="btn-secondary ${this.notebookSub === 'civic' ? 'active' : ''}" data-nbsub="civic">Civic Charter ${nb.civic_charter_unlocked ? '' : '🔒'}</button>
          <button class="btn-secondary ${this.notebookSub === 'favors' ? 'active' : ''}" data-nbsub="favors">Favors (${activeFavors})</button>
        </div>
        <div style="display:flex;align-items:center;gap:8px;">
          <span class="meta" style="margin:0;">Next Council (${nb.council_hall_name}): <strong>${councilTag}</strong></span>
          <button id="nb-refresh" class="btn-secondary" style="padding:4px 8px;">Refresh</button>
        </div>
      </div>
      <div id="nb-content" style="height:calc(100% - 42px);"></div>
    `;

    body.querySelector('#nb-refresh').addEventListener('click', () => this.refreshNotebook());
    body.querySelectorAll('[data-nbsub]').forEach((b) => {
      b.addEventListener('click', () => {
        this.notebookSub = b.dataset.nbsub;
        this.render();
      });
    });

    const content = body.querySelector('#nb-content');
    if (this.notebookSub === 'web') {
      this.renderSocialWeb(content, nb);
    } else if (this.notebookSub === 'buildings') {
      this.renderKnownBuildings(content, nb);
    } else if (this.notebookSub === 'civic') {
      this.renderCivicCharter(content, nb);
    } else {
      this.renderFavors(content, nb);
    }
  }

  renderSocialWeb(container, nb) {
    const nodes = nb.known_citizens || [];
    const edges = nb.known_edges || [];

    if (nodes.length === 0) {
      container.innerHTML = `
        <div class="card">
          <div class="card-title">Your Social Notebook is Blank</div>
          <p class="meta" style="color:var(--text);line-height:1.5;">
            As an outsider newly arrived in town, you don't know anyone's alliances, feuds, or ambitions yet.
            Speak with citizens (<strong>[E]</strong>), ask about their <strong>Ambitions</strong> and <strong>Gossip &amp; Ties</strong>,
            and your social web will fill in automatically. Entries age into <em>Stale</em> as game weeks pass unless you check back in!
          </p>
        </div>
      `;
      return;
    }

    const sel = nodes.find((n) => n.id === this.selectedWebNodeId) || nodes[0];
    this.selectedWebNodeId = sel.id;
    const selEdges = edges.filter((e) => e.from === sel.id || e.to === sel.id);

    const freshnessBadge = (item) => {
      const f = item.freshness || 'fresh';
      const label = f === 'fresh' ? `Fresh (${item.age_days}d)` : f === 'aging' ? `Aging (${item.age_days}d)` : `Stale (${item.age_days}d — verify!)`;
      return `<span class="badge ${f}">${label}</span>`;
    };

    container.innerHTML = `
      <div class="notebook-grid">
        <div class="web-canvas-wrap">
          <canvas id="social-web-canvas" class="web-canvas"></canvas>
          <div class="web-legend">
            <span><strong style="color:#f0c975;">●</strong> Kin/Spouse</span>
            <span><strong style="color:#7ee09a;">●</strong> Friend</span>
            <span><strong style="color:#64b5b0;">●</strong> Coworker</span>
            <span><strong style="color:#f088b8;">●</strong> Suitor</span>
            <span><strong style="color:#74c7ec;">●</strong> Mentor/Patron</span>
            <span><strong style="color:#ef767a;">●</strong> Rival</span>
            <span><em>Dashed = Stale</em></span>
          </div>
        </div>
        <div class="dossier-pane">
          <div class="card ${sel.freshness === 'stale' ? 'stale-card' : ''}">
            <div class="card-header">
              <span class="card-title" style="font-size:15px;">${sel.name}</span>
              ${freshnessBadge(sel)}
            </div>
            <div class="meta">
              ${sel.age ? `Age ${sel.age} • ` : ''}${sel.profession} (${sel.education || '—'}) • ${sel.rank}
              ${sel.guild ? ` • ${sel.guild}` : ''}
              ${sel.house ? ` • ${sel.house}` : ''}
              ${sel.is_councilor ? ' • <span class="badge council">Councilor</span>' : ''}
            </div>
            <div class="meta" style="margin-top:4px;">
              Work: <strong>${sel.workplace || 'Independent'}</strong> • Home: <strong>${sel.home_name || '—'}</strong>${sel.home_district ? ` (${sel.home_district})` : ''}
            </div>
            <div class="meta" style="margin-top:4px;">
              Observed Cloak: <strong>${sel.observed_cloak || '<em>Not yet seen in person</em>'}</strong>
            </div>
            <div class="meta" style="color:var(--text);margin-top:6px;">
              <strong>Observed Goal:</strong>
              ${sel.observed_goal
                ? `${sel.observed_goal} (${sel.observed_goal_progress ?? 0}%)`
                : '<em>Unknown — ask them about Ambitions</em>'}
            </div>
            ${sel.delta_note ? `<div class="delta-banner">Changed since last note: ${sel.delta_note}</div>` : ''}
          </div>

          <h3>Wayfarer's Personal Notes</h3>
          <textarea id="nb-note-input" class="note-textarea" placeholder="Jot down suspicions, promises, or plans regarding ${sel.name}...">${(sel.player_note || '').replace(/</g, '&lt;')}</textarea>
          <div style="display:flex;justify-content:space-between;align-items:center;margin-top:5px;">
            <button id="nb-save-note" class="btn-primary">Save Note</button>
            <button id="nb-open-tree" class="btn-secondary">Lineage Bio</button>
          </div>

          <h3>Observed Ties (${selEdges.length})</h3>
          ${selEdges.length === 0
            ? '<div class="meta">No relationships observed yet — ask them about Gossip & Ties.</div>'
            : selEdges
                .map(
                  (e) => `
                  <div class="card clickable ${e.freshness === 'stale' ? 'stale-card' : ''}" data-pick-node="${e.from === sel.id ? e.to : e.from}">
                    <div class="card-header">
                      <span class="card-title" style="font-size:12px;">${e.from_name} → ${e.to_name}</span>
                      ${freshnessBadge(e)}
                    </div>
                    <div class="meta">
                      <strong>${e.kind}</strong> • Affinity ${e.affinity >= 0 ? '+' : ''}${e.affinity} • Trust ${e.trust} • Respect ${e.respect}
                      <br/>Source: ${e.source}
                    </div>
                    ${e.delta_note ? `<div class="delta-banner">${e.delta_note}</div>` : ''}
                  </div>
                `
                )
                .join('')}

          <h3>All Noted Citizens (${nodes.length})</h3>
          <div class="chip-row">
            ${nodes
              .map(
                (n) => `<button class="btn-secondary chip ${n.id === sel.id ? 'active' : ''}" data-pick-node="${n.id}">${n.name}${n.freshness === 'stale' ? ' ⏳' : ''}</button>`
              )
              .join('')}
          </div>
        </div>
      </div>
    `;

    container.querySelectorAll('[data-pick-node]').forEach((btn) => {
      btn.addEventListener('click', () => {
        this.selectedWebNodeId = Number(btn.dataset.pickNode);
        this.render();
      });
    });

    container.querySelector('#nb-open-tree').addEventListener('click', () => this.openCitizen(sel.id));
    container.querySelector('#nb-save-note').addEventListener('click', async () => {
      const txt = container.querySelector('#nb-note-input').value;
      if (this.hooks.onSaveNote) {
        await this.hooks.onSaveNote(sel.id, txt);
        await this.refreshNotebook();
      }
    });

    // Draw interactive Fog-of-War relationship canvas!
    const canvas = container.querySelector('#social-web-canvas');
    if (canvas) {
      this.drawRelationshipCanvas(canvas, nodes, edges, sel.id);
    }
  }

  drawRelationshipCanvas(canvas, nodes, edges, selectedId) {
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(320, Math.floor(rect.width || 440));
    const h = Math.max(300, Math.floor(rect.height || 360));
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = w * dpr;
    canvas.height = h * dpr;
    const ctx = canvas.getContext('2d');
    ctx.scale(dpr, dpr);

    // Ego-centric radial layout: selected citizen at center, direct connections in inner ring, rest in outer ring
    const directIds = new Set();
    for (const e of edges) {
      if (e.from === selectedId) directIds.add(e.to);
      if (e.to === selectedId) directIds.add(e.from);
    }
    const inner = nodes.filter((n) => n.id !== selectedId && directIds.has(n.id));
    const outer = nodes.filter((n) => n.id !== selectedId && !directIds.has(n.id));

    const cx = w * 0.5;
    const cy = h * 0.5;
    const r1 = Math.min(w, h) * 0.28;
    const r2 = Math.min(w, h) * 0.43;

    const pos = new Map();
    pos.set(selectedId, { x: cx, y: cy });
    inner.forEach((n, i) => {
      const a = (i / Math.max(1, inner.length)) * Math.PI * 2 - Math.PI / 2;
      pos.set(n.id, { x: cx + Math.cos(a) * r1, y: cy + Math.sin(a) * r1 });
    });
    outer.forEach((n, i) => {
      const a = (i / Math.max(1, outer.length)) * Math.PI * 2 + 0.35;
      pos.set(n.id, { x: cx + Math.cos(a) * r2, y: cy + Math.sin(a) * r2 });
    });

    const edgeColor = (kind) => {
      switch (kind) {
        case 'Spouse':
        case 'Kin':
          return '#f0c975';
        case 'Friend':
          return '#7ee09a';
        case 'Coworker':
          return '#64b5b0';
        case 'Suitor':
          return '#f088b8';
        case 'Mentor':
        case 'Apprentice':
        case 'Patron':
        case 'Client':
          return '#74c7ec';
        case 'Rival':
          return '#ef767a';
        default:
          return '#94a3b8';
      }
    };

    // Draw edges
    for (const e of edges) {
      const p1 = pos.get(e.from);
      const p2 = pos.get(e.to);
      if (!p1 || !p2) continue;
      const isFocus = e.from === selectedId || e.to === selectedId;
      ctx.save();
      ctx.beginPath();
      ctx.moveTo(p1.x, p1.y);
      ctx.lineTo(p2.x, p2.y);
      ctx.strokeStyle = edgeColor(e.kind);
      ctx.globalAlpha = e.freshness === 'stale' ? 0.32 : isFocus ? 0.88 : 0.38;
      ctx.lineWidth = isFocus ? 2.2 : 1.2;
      if (e.freshness === 'stale') ctx.setLineDash([4, 4]);
      ctx.stroke();
      ctx.restore();
    }

    // Draw nodes
    this._nodePositions = [];
    for (const n of nodes) {
      const pt = pos.get(n.id);
      if (!pt) continue;
      const isSel = n.id === selectedId;
      const radius = isSel ? 15 : n.is_councilor ? 11 : 9;
      this._nodePositions.push({ id: n.id, x: pt.x, y: pt.y, r: radius + 6 });

      ctx.save();
      ctx.globalAlpha = n.freshness === 'stale' ? 0.58 : 1.0;
      ctx.beginPath();
      ctx.arc(pt.x, pt.y, radius, 0, Math.PI * 2);
      ctx.fillStyle = isSel ? '#d4a853' : n.is_councilor ? '#a77ce8' : '#2c3d55';
      ctx.fill();
      ctx.lineWidth = isSel ? 2.5 : 1.5;
      ctx.strokeStyle = n.freshness === 'stale' ? '#c9a684' : '#f4e4bd';
      if (n.freshness === 'stale') ctx.setLineDash([3, 3]);
      ctx.stroke();
      ctx.setLineDash([]);

      ctx.font = `${isSel ? 'bold ' : ''}11px system-ui, sans-serif`;
      ctx.textAlign = 'center';
      ctx.fillStyle = '#f2ede2';
      const shortName = n.name.split(' ')[0];
      ctx.fillText(shortName, pt.x, pt.y + radius + 13);
      ctx.restore();
    }

    const tip = canvas.parentElement?.querySelector('#parchment-hover-tip');
    canvas.onmousemove = (ev) => {
      if (!tip) return;
      const r = canvas.getBoundingClientRect();
      const mx = ev.clientX - r.left;
      const my = ev.clientY - r.top;
      let hit = null;
      for (const h of this._mapHits) {
        if (Math.hypot(mx - h.x, my - h.y) <= h.r) {
          hit = h;
          break;
        }
      }
      if (hit) {
        tip.style.display = 'block';
        tip.style.left = `${Math.min(r.width - 170, Math.max(8, mx + 12))}px`;
        tip.style.top = `${Math.max(8, my - 28)}px`;
        tip.innerHTML = `<strong>${hit.name}</strong> <span style="opacity:0.8;">(${hit.kind} • ${hit.district})</span>`;
        canvas.style.cursor = 'pointer';
      } else {
        tip.style.display = 'none';
        canvas.style.cursor = 'default';
      }
    };
    canvas.onmouseleave = () => {
      if (tip) tip.style.display = 'none';
    };
    canvas.onclick = (ev) => {
      const r = canvas.getBoundingClientRect();
      const mx = ev.clientX - r.left;
      const my = ev.clientY - r.top;
      for (const hit of this._nodePositions) {
        if (Math.hypot(mx - hit.x, my - hit.y) <= hit.r) {
          this.selectedWebNodeId = hit.id;
          this.render();
          break;
        }
      }
    };
  }

  renderKnownBuildings(container, nb) {
    const bldgs = nb.known_buildings || [];
    if (bldgs.length === 0) {
      container.innerHTML = `
        <div class="card">
          <div class="card-title">No Buildings Logged Yet</div>
          <p class="meta" style="color:var(--text);line-height:1.5;">
            Step inside any shop, tavern, guild hall, or home — or ask a worker about their <strong>Work</strong> —
            to record its Master Proprietor, staff, past-owner lineage, and Heir Apparent here.
          </p>
        </div>
      `;
      return;
    }

    const sel = bldgs.find((b) => b.id === this.selectedBuildingId) || bldgs[0];
    this.selectedBuildingId = sel.id;

    const freshnessBadge = (item) => {
      const f = item.freshness || 'fresh';
      const label = f === 'fresh' ? `Fresh (${item.age_days}d)` : f === 'aging' ? `Aging (${item.age_days}d)` : `Stale (${item.age_days}d)`;
      return `<span class="badge ${f}">${label}</span>`;
    };

    container.innerHTML = `
      <div class="book-layout">
        <div class="book-list" style="overflow-y:auto;">
          ${bldgs
            .map(
              (b) => `
              <div class="card clickable ${b.id === sel.id ? 'selected' : ''} ${b.freshness === 'stale' ? 'stale-card' : ''}" data-pick-bldg="${b.id}">
                <div class="card-header">
                  <span class="card-title">${b.name}</span>
                  ${b.deep_unlocked ? '<span class="badge fresh">Charter</span>' : '<span class="badge edict-off">Public</span>'}
                </div>
                <div class="meta">
                  ${b.kind} • Era ${b.era_built}
                  ${b.observed_proprietor ? `<br/>Master: <strong>${b.observed_proprietor}</strong>` : ''}
                  ${b.succession && b.succession.contested ? '<br/><span style="color:var(--gold-bright);">⚠ Contested Succession</span>' : ''}
                </div>
              </div>
            `
            )
            .join('')}
        </div>

        <div class="dossier-pane">
          <div class="card ${sel.freshness === 'stale' ? 'stale-card' : ''}">
            <div class="card-header">
              <span class="card-title" style="font-size:16px;">${sel.name}</span>
              ${freshnessBadge(sel)}
            </div>
            <div class="meta">${sel.kind} • ${sel.district} • Built Era ${sel.era_built}</div>
            ${sel.observed_proprietor
              ? `<div class="meta" style="color:var(--text);margin-top:4px;">Current Master Proprietor: <strong>${sel.observed_proprietor}</strong></div>`
              : ''}
            ${sel.delta_note ? `<div class="delta-banner">Changed since last note: ${sel.delta_note}</div>` : ''}
          </div>

          <h3>${sel.kind === 'Residence' ? 'Household Residents' : 'Current Staff & Coworkers'} (${(sel.staff || []).length})</h3>
          <div class="chip-row" style="margin-bottom:8px;">
            ${(sel.staff || []).length === 0
              ? '<span class="meta">None currently assigned</span>'
              : sel.staff
                  .map(
                    (s) =>
                      `<button class="btn-secondary chip" data-open-cit="${s.id}">${s.name} • ${s.rank}${s.is_proprietor ? ' ★' : ''}</button>`
                  )
                  .join('')}
          </div>

          ${sel.deep_unlocked ? `
            <h3>Business Succession &amp; Heir Apparent</h3>
            ${sel.succession ? `
              <div class="card">
                <div class="card-header">
                  <span class="card-title">Heir Apparent: ${sel.succession.heir_name}</span>
                  <span class="badge ${sel.succession.contested ? 'aging' : 'fresh'}">${sel.succession.contested ? 'Contested' : 'Clear Heir'} (Score ${sel.succession.heir_score})</span>
                </div>
                <div class="meta" style="color:var(--text);">${sel.succession.heir_reason}</div>
                ${sel.succession.runner_up_name ? `
                  <div class="meta" style="margin-top:4px;">
                    Runner-Up: <strong>${sel.succession.runner_up_name}</strong> (${sel.succession.runner_up_reason}, Score ${sel.succession.runner_up_score})
                  </div>
                ` : ''}
                <div style="margin-top:6px;display:flex;gap:6px;">
                  <button class="btn-secondary chip" data-open-cit="${sel.succession.heir_id}">Inspect Heir Bio</button>
                  ${sel.succession.runner_up_id !== null ? `<button class="btn-secondary chip" data-open-cit="${sel.succession.runner_up_id}">Inspect Runner-Up</button>` : ''}
                </div>
              </div>
            ` : '<div class="meta">No active heir designation for this building.</div>'}

            <h3>Multi-Generation Proprietorship History</h3>
            ${(sel.ownership_history || []).length === 0
              ? '<div class="meta">No historical proprietors recorded.</div>'
              : sel.ownership_history
                  .slice()
                  .reverse()
                  .map(
                    (h) => `
                    <div class="stat-row">
                      <span>
                        <button class="btn-secondary chip" data-open-cit="${h.owner_id}">${h.owner_name}</button>
                        <small style="color:var(--muted);"> (${h.how_acquired})</small>
                      </span>
                      <strong>Y${h.from_year}–${h.to_year ?? 'Present'}</strong>
                    </div>
                  `
                  )
                  .join('')}
          ` : `
            <div class="card">
              <div class="card-title">Deep Charter &amp; Succession Locked 🔒</div>
              <div class="meta" style="color:var(--text);">
                You know the public storefront details. To uncover past proprietors and who stands next in line to inherit,
                step inside and click <strong>Inspect Charter &amp; Lineage</strong>, ask a worker here about <strong>Work</strong>, or consult the <strong>Grand Archive</strong>.
              </div>
            </div>
          `}

          <h3>Wayfarer's Building Notes</h3>
          <textarea id="nb-bldg-note" class="note-textarea" placeholder="Record rumors, succession schemes, or trade prices for ${sel.name}...">${(sel.player_note || '').replace(/</g, '&lt;')}</textarea>
          <div style="margin-top:5px;">
            <button id="nb-save-bldg-note" class="btn-primary">Save Building Note</button>
          </div>
        </div>
      </div>
    `;

    container.querySelectorAll('[data-pick-bldg]').forEach((c) => {
      c.addEventListener('click', () => {
        this.selectedBuildingId = Number(c.dataset.pickBldg);
        this.render();
      });
    });
    container.querySelectorAll('[data-open-cit]').forEach((b) => {
      b.addEventListener('click', () => this.openCitizen(Number(b.dataset.openCit)));
    });
    container.querySelector('#nb-save-bldg-note').addEventListener('click', async () => {
      const txt = container.querySelector('#nb-bldg-note').value;
      if (this.hooks.onSaveBuildingNote) {
        await this.hooks.onSaveBuildingNote(sel.id, txt);
        await this.refreshNotebook();
      }
    });
  }

  renderCivicCharter(container, nb) {
    if (!nb.civic_charter_unlocked) {
      container.innerHTML = `
        <div class="card">
          <div class="card-title">Civic Charter Not Yet Inspected</div>
          <p class="meta" style="color:var(--text);line-height:1.5;">
            You haven't reviewed the city's official Charter yet. Walk inside the <strong>${nb.council_hall_name}</strong>
            or Guild Hall, or speak with a Councilor, Guildmaster, Guard, or Archivist about <strong>Guilds &amp; Council</strong> to record the city's power structure here.
          </p>
        </div>
      `;
      return;
    }

    container.innerHTML = `
      <div class="stat-row"><span>Civic Treasury</span><strong>${nb.civic_treasury}s</strong></div>
      <div class="stat-row"><span>Weekly Council Session (Every 5 Days)</span><strong>${nb.days_until_council === 0 ? 'Convenes TODAY at 10:30' : `In ${nb.days_until_council} days`} inside ${nb.council_hall_name}</strong></div>
      <div class="stat-row"><span>Upcoming Agenda Motion</span><strong>${nb.pending_edict_title}</strong></div>

      <h3>Active Civic Edicts (Lobby for 8s)</h3>
      ${(nb.edicts || [])
        .map(
          (ed) => `
          <div class="card">
            <div class="card-header">
              <span class="card-title">${ed.title}</span>
              <span class="badge ${ed.active ? 'edict-on' : 'edict-off'}">${ed.active ? 'ACTIVE' : 'INACTIVE'}</span>
            </div>
            <div class="meta">${ed.description}</div>
            <div style="margin-top:6px;display:flex;gap:6px;align-items:center;">
              <button class="btn-secondary" data-lobby="${ed.id}" data-support="1">Petition For (8s)</button>
              <button class="btn-secondary" data-lobby="${ed.id}" data-support="0">Petition Against (8s)</button>
              ${ed.player_lobby !== 0 ? `<span class="meta" style="margin:0;">Your sway: <strong>${ed.player_lobby > 0 ? '+' : ''}${ed.player_lobby}</strong></span>` : ''}
            </div>
          </div>
        `
        )
        .join('')}

      <h3>City Council Seats</h3>
      ${(nb.council || [])
        .map(
          (s) => `
          <div class="stat-row">
            <span><strong>${s.title}</strong> (${s.faction})</span>
            <span>${s.holder_name}</span>
          </div>
        `
        )
        .join('')}

      <h3>Guilds, Orders &amp; Great Dynastic Houses</h3>
      ${(nb.factions || [])
        .map(
          (f) => `
          <div class="card">
            <div class="card-header">
              <span class="card-title">${f.name} <small style="color:var(--muted);">(${f.kind})</small></span>
              <span class="badge">Influence ${f.influence}% • Your Standing ${f.player_standing >= 0 ? '+' : ''}${f.player_standing}</span>
            </div>
            <div class="bar-track"><div class="bar-fill" style="width:${f.influence}%"></div></div>
            <div class="meta">
              Leader: <strong>${f.leader_name}</strong> • HQ: ${f.hq_name} • ${f.members_count} members • Treasury ${f.treasury}s
              <br/>Agenda: ${f.agenda}
              ${f.rivals && f.rivals.length ? `<br/>Rivals: <span style="color:var(--danger);">${f.rivals.join(', ')}</span>` : ''}
            </div>
          </div>
        `
        )
        .join('')}

      ${nb.council_history && nb.council_history.length > 0 ? `
        <h3>Recent Weekly Council Decisions</h3>
        ${nb.council_history
          .map((h) => `<div class="stat-row"><span>Y${h.year} Day ${h.day}</span><span style="text-align:right;max-width:78%;">${h.summary}</span></div>`)
          .join('')}
      ` : ''}
    `;

    container.querySelectorAll('[data-lobby]').forEach((btn) => {
      btn.addEventListener('click', () => {
        if (this.hooks.onLobbyCouncil) {
          this.hooks.onLobbyCouncil(btn.dataset.lobby, btn.dataset.support === '1');
          setTimeout(() => this.refreshNotebook(), 250);
        }
      });
    });
  }

  renderGrandArchive(body) {
    body.innerHTML = `
      <div class="topic-row" style="margin-bottom:10px;">
        <button class="btn-secondary ${this.archiveSub === 'census_roll' ? 'active' : ''}" data-arcsub="census_roll">Civic Census Roll (Search Citizens)</button>
        <button class="btn-secondary ${this.archiveSub === 'books' ? 'active' : ''}" data-arcsub="books">Chronicles &amp; Histories (${this.books.length})</button>
      </div>
      <div id="arc-sub-content"></div>
    `;
    body.querySelectorAll('[data-arcsub]').forEach((b) => {
      b.addEventListener('click', () => {
        this.archiveSub = b.dataset.arcsub;
        if (this.archiveSub === 'census_roll') this.refreshArchiveCensus();
        this.render();
      });
    });

    const content = body.querySelector('#arc-sub-content');
    if (this.archiveSub === 'books') {
      const book = this.books[this.selectedBookIdx] || this.books[0];
      content.innerHTML = `
        <div class="book-layout">
          <div class="book-list">
            ${this.books
              .map(
                (b, i) => `
                <div class="card clickable ${i === this.selectedBookIdx ? 'selected' : ''}" data-bidx="${i}">
                  <div class="card-title">${b.title}</div>
                  <div class="meta">${b.category} • Y${b.year_written}</div>
                </div>
              `
              )
              .join('')}
          </div>
          <div class="book-reader">
            ${book ? `
              <h3 style="margin-top:0;color:var(--gold-bright);">${book.title}</h3>
              <div class="meta" style="margin-bottom:10px;">By ${book.author} • Year ${book.year_written}</div>
              ${book.chapters.map((ch) => `<p class="book-para">${ch}</p>`).join('')}
            ` : '<p class="meta">No books loaded.</p>'}
          </div>
        </div>
      `;
      content.querySelectorAll('[data-bidx]').forEach((c) => {
        c.addEventListener('click', () => {
          this.selectedBookIdx = Number(c.dataset.bidx);
          this.render();
        });
      });
      return;
    }

    // Physical Grand Archive Civic Census Roll!
    const data = this.archiveCensus;
    if (!data) {
      content.innerHTML = '<p class="meta">Checking Grand Archive registry desk...</p>';
      return;
    }
    if (!data.at_archive) {
      content.innerHTML = `
        <div class="card">
          <div class="card-header">
            <span class="card-title">Physical Civic Census Roll — ${data.archive_name || 'Grand Archive'}</span>
            <span class="badge aging">Visit Required</span>
          </div>
          <p class="meta" style="color:var(--text);line-height:1.55;">
            The city's complete Civic Census Roll — listing every citizen's name, age, profession, guild, workplace, and street address — is kept on parchment ledgers inside <strong>${data.archive_name || 'Grand Archive'}</strong> on <strong>${data.archive_street || 'Northgate Avenue'}</strong>.
            <br/><br/>Walk inside the Archive and press <strong>[E]</strong> (or open this tab while inside) to search the rolls and <strong>Pin Suspects to your Notebook</strong>!
          </p>
        </div>
      `;
      return;
    }

    const allCits = data.citizens || [];
    const uniq = (arr) => [...new Set(arr.filter(Boolean))].sort();
    const profs = uniq(allCits.map((c) => c.profession));
    const guilds = uniq(allCits.map((c) => c.guild));
    const districts = uniq(allCits.map((c) => c.home_district));
    const f = this.censusFilter;

    content.innerHTML = `
      <div class="card" style="margin-bottom:10px;">
        <div class="card-header">
          <span class="card-title">${data.archive_name} — Civic Census Roll (${allCits.length} Living Citizens)</span>
          <span class="badge fresh">At Archive Desk</span>
        </div>
        <div class="meta" style="margin-bottom:8px;">
          Cross-reference clue traits below (tax rolls do not record cloak color — verify clothing visually in the field!). Pin promising suspects to add them to your Notebook, Accusation Board &amp; Ask Directions.
        </div>
        <div style="display:grid;grid-template-columns:1.4fr 1fr 1fr 1fr 0.9fr auto;gap:6px;align-items:center;">
          <input id="arc-q" type="text" placeholder="Name, initial, shop, street..." value="${(f.q || '').replace(/"/g, '&quot;')}" style="background:#0d131c;color:var(--text);border:1px solid var(--border);border-radius:6px;padding:6px 8px;font-size:12px;" />
          <select id="arc-prof" style="background:#0d131c;color:var(--text);border:1px solid var(--border);border-radius:6px;padding:6px;font-size:12px;">
            <option value="">All Professions</option>
            ${profs.map((p) => `<option value="${p}" ${f.prof === p ? 'selected' : ''}>${p}</option>`).join('')}
          </select>
          <select id="arc-guild" style="background:#0d131c;color:var(--text);border:1px solid var(--border);border-radius:6px;padding:6px;font-size:12px;">
            <option value="">All Guilds</option>
            ${guilds.map((g) => `<option value="${g}" ${f.guild === g ? 'selected' : ''}>${g}</option>`).join('')}
          </select>
          <select id="arc-dist" style="background:#0d131c;color:var(--text);border:1px solid var(--border);border-radius:6px;padding:6px;font-size:12px;">
            <option value="">All Districts</option>
            ${districts.map((d) => `<option value="${d}" ${f.district === d ? 'selected' : ''}>${d}</option>`).join('')}
          </select>
          <select id="arc-age" style="background:#0d131c;color:var(--text);border:1px solid var(--border);border-radius:6px;padding:6px;font-size:12px;">
            <option value="">All Ages</option>
            <option value="young" ${f.age === 'young' ? 'selected' : ''}>Young (&lt;26)</option>
            <option value="prime" ${f.age === 'prime' ? 'selected' : ''}>Prime (26–41)</option>
            <option value="mid" ${f.age === 'mid' ? 'selected' : ''}>Mid (42–57)</option>
            <option value="older" ${f.age === 'older' ? 'selected' : ''}>Older (58+)</option>
          </select>
          <button id="arc-clear" class="btn-secondary" style="font-size:11px;padding:6px 8px;">Clear</button>
        </div>
      </div>
      <div id="arc-census-results"></div>
    `;

    const renderRows = () => {
      const q = (this.censusFilter.q || '').trim().toLowerCase();
      const pf = this.censusFilter.prof;
      const gf = this.censusFilter.guild;
      const df = this.censusFilter.district;
      const af = this.censusFilter.age;

      const matches = allCits.filter((c) => {
        if (pf && c.profession !== pf) return false;
        if (gf && c.guild !== gf) return false;
        if (df && c.home_district !== df) return false;
        if (af === 'young' && c.age >= 26) return false;
        if (af === 'prime' && (c.age < 26 || c.age >= 42)) return false;
        if (af === 'mid' && (c.age < 42 || c.age >= 58)) return false;
        if (af === 'older' && c.age < 58) return false;
        if (q) {
          if (q.length === 1) {
            // Single-letter query checks surname initial OR given-name initial cleanly!
            if (!c.surname.toLowerCase().startsWith(q) && !c.name.toLowerCase().startsWith(q)) return false;
          } else {
            const hay = `${c.name} ${c.profession} ${c.education} ${c.rank} ${c.guild || ''} ${c.house || ''} ${c.workplace || ''} ${c.home_name} ${c.home_district}`.toLowerCase();
            if (!hay.includes(q)) return false;
          }
        }
        return true;
      });

      const resEl = content.querySelector('#arc-census-results');
      const shown = matches.slice(0, 45);
      resEl.innerHTML = `
        <div class="meta" style="margin-bottom:6px;">Showing <strong>${shown.length}</strong> of <strong>${matches.length}</strong> matching citizens</div>
        ${shown
          .map(
            (c) => `
            <div class="card" style="padding:8px 10px;margin-bottom:6px;">
              <div class="card-header">
                <span class="card-title" style="font-size:13px;">${c.name} <small style="color:var(--muted);">• Age ${c.age}</small></span>
                <div style="display:flex;gap:6px;align-items:center;">
                  <button class="btn-secondary" data-arc-bio="${c.id}" style="font-size:11px;padding:3px 7px;">Bio</button>
                  <button class="${c.pinned ? 'btn-secondary' : 'btn-primary'}" data-arc-pin="${c.id}" style="font-size:11px;padding:3px 8px;">
                    ${c.pinned ? '✓ In Notebook' : 'Pin to Notebook'}
                  </button>
                </div>
              </div>
              <div class="meta">
                <strong>${c.profession}</strong> (${c.education}) • ${c.rank}${c.guild ? ` • ${c.guild}` : ''}${c.house ? ` • ${c.house}` : ''}
                <br/>Work: <strong>${c.workplace || 'Independent'}</strong> • Home: <strong>${c.home_name}</strong> (${c.home_district})
              </div>
            </div>
          `
          )
          .join('') || '<div class="meta">No citizens match those filters.</div>'}
      `;

      resEl.querySelectorAll('[data-arc-bio]').forEach((btn) => {
        btn.addEventListener('click', () => this.openCitizen(Number(btn.dataset.arcBio)));
      });
      resEl.querySelectorAll('[data-arc-pin]').forEach((btn) => {
        btn.addEventListener('click', async () => {
          const cid = Number(btn.dataset.arcPin);
          btn.disabled = true;
          const res = await this.pinCitizenFromArchive(cid);
          if (res && this.hooks.onToast) {
            this.hooks.onToast(`Pinned ${res.citizen_name} to your Notebook (home address now available in Ask Directions!).`);
          }
          renderRows();
        });
      });
    };

    content.querySelector('#arc-q').addEventListener('input', (e) => {
      this.censusFilter.q = e.target.value;
      renderRows();
    });
    content.querySelector('#arc-prof').addEventListener('change', (e) => {
      this.censusFilter.prof = e.target.value;
      renderRows();
    });
    content.querySelector('#arc-guild').addEventListener('change', (e) => {
      this.censusFilter.guild = e.target.value;
      renderRows();
    });
    content.querySelector('#arc-dist').addEventListener('change', (e) => {
      this.censusFilter.district = e.target.value;
      renderRows();
    });
    content.querySelector('#arc-age').addEventListener('change', (e) => {
      this.censusFilter.age = e.target.value;
      renderRows();
    });
    content.querySelector('#arc-clear').addEventListener('click', () => {
      this.censusFilter = { q: '', prof: '', guild: '', district: '', age: '' };
      this.render();
    });
    renderRows();
  }

  renderSparkline(values, color = '#d4a853', unit = 'MB') {
    if (!values || values.length < 2) {
      return '<div class="meta">Collect 2+ samples (click Sample Now or enable Auto-Poll) to see trend line.</div>';
    }
    const w = 320, h = 68, pad = 6;
    const min = Math.min(...values);
    const max = Math.max(...values);
    const span = Math.max(0.01, max - min);
    const pts = values
      .map((v, i) => {
        const x = pad + (i / (values.length - 1)) * (w - pad * 2);
        const y = h - pad - ((v - min) / span) * (h - pad * 2);
        return `${x.toFixed(1)},${y.toFixed(1)}`;
      })
      .join(' ');
    const delta = values[values.length - 1] - values[0];
    return `
      <svg width="100%" viewBox="0 0 ${w} ${h}" style="background:#0c111a;border:1px solid var(--border);border-radius:6px;display:block;margin-top:6px;">
        <polyline fill="none" stroke="${color}" stroke-width="2" points="${pts}" />
      </svg>
      <div class="meta" style="display:flex;justify-content:space-between;margin-top:3px;">
        <span>Min ${min.toFixed(2)}${unit} • Max ${max.toFixed(2)}${unit}</span>
        <span>Delta: <strong>${delta >= 0 ? '+' : ''}${delta.toFixed(2)}${unit}</strong> (${values.length} samples)</span>
      </div>
    `;
  }

  renderMetrics(body) {
    const sm = this.serverMetrics;
    const cm = this.hooks.getClientMetrics ? this.hooks.getClientMetrics() : null;
    const fmtUp = (sec) => {
      const h = Math.floor(sec / 3600);
      const m = Math.floor((sec % 3600) / 60);
      const s = sec % 60;
      return h > 0 ? `${h}h ${m}m ${s}s` : m > 0 ? `${m}m ${s}s` : `${s}s`;
    };
    const srvHist = (sm?.history || []).map((x) => x.rss_mb);
    const cliGeoHist = this.clientMetricHistory.map((x) => x.geos);
    const cols = sm?.collections || {};

    body.innerHTML = `
      <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px;gap:8px;flex-wrap:wrap;">
        <span class="meta">Real-time OS process memory, Rust collection bounds &amp; Three.js WebGL GPU resource telemetry</span>
        <div style="display:flex;gap:6px;">
          <button id="met-sample" class="btn-primary" style="font-size:12px;">Sample Now</button>
          <button id="met-autopoll" class="btn-secondary ${this.metricsAutoPoll ? 'active' : ''}" style="font-size:12px;">
            ${this.metricsAutoPoll ? 'Auto-Poll (2s): ON' : 'Auto-Poll (2s): OFF'}
          </button>
        </div>
      </div>

      <div style="display:grid;grid-template-columns:1fr 1fr;gap:12px;">
        <div class="card">
          <div class="card-header">
            <span class="card-title">Server Process Memory (Rust)</span>
            <span class="badge fresh">${sm ? fmtUp(sm.uptime_sec || 0) : '—'}</span>
          </div>
          ${sm ? `
            <div class="stat-row"><span>Working Set (RSS)</span><strong>${Number(sm.rss_mb).toFixed(2)} MB</strong></div>
            <div class="stat-row"><span>Peak Working Set</span><strong>${Number(sm.peak_rss_mb).toFixed(2)} MB</strong></div>
            <div class="stat-row"><span>Private Committed</span><strong>${Number(sm.private_mb).toFixed(2)} MB</strong></div>
            <div class="stat-row"><span>Sim Clock &amp; Speed</span><strong>${sm.clock || '—'} (${sm.time_scale ?? 1}x)</strong></div>
            <div class="stat-row"><span>Total Sim Ticks / WS Clients</span><strong>${sm.total_ticks} / ${sm.ws_clients}</strong></div>
            ${this.renderSparkline(srvHist, '#7ee09a', ' MB')}
          ` : '<p class="meta">Loading server metrics...</p>'}
        </div>

        <div class="card">
          <div class="card-header">
            <span class="card-title">Client Browser &amp; WebGL GPU</span>
            <span class="badge">${cm ? `${cm.loaded_interiors} Interiors Live` : '—'}</span>
          </div>
          ${cm ? `
            <div class="stat-row"><span>JS Heap Used / Total</span><strong>${cm.js_heap_used_mb !== null ? `${cm.js_heap_used_mb} / ${cm.js_heap_total_mb} MB` : 'N/A (non-Chromium)'}</strong></div>
            <div class="stat-row"><span>Three.js GPU Geometries</span><strong>${cm.geometries}</strong></div>
            <div class="stat-row"><span>Three.js GPU Textures</span><strong>${cm.textures}</strong></div>
            <div class="stat-row"><span>WebGL Draw Calls / Triangles</span><strong>${cm.draw_calls} / ${cm.triangles.toLocaleString()}</strong></div>
            <div class="stat-row"><span>Interior Loads / Unloads</span><strong>${cm.interior_loads} / ${cm.interior_unloads}</strong></div>
            <div class="stat-row"><span>NPC / Clue / Player Meshes</span><strong>${cm.npc_meshes} / ${cm.clue_meshes} / ${cm.remote_players}</strong></div>
            ${this.renderSparkline(cliGeoHist, '#74c7ec', ' geos')}
          ` : '<p class="meta">Open the 3D City view to inspect WebGL GPU metrics.</p>'}
        </div>
      </div>

      ${sm && sm.collections ? `
        <div class="card" style="margin-top:10px;">
          <div class="card-header">
            <span class="card-title">Server Simulation Collections (Bounded Leak Audit)</span>
            <span class="badge fresh">Live Counts</span>
          </div>
          <div style="display:grid;grid-template-columns:repeat(3, 1fr);gap:6px 14px;">
            <div class="stat-row"><span>Buildings / Agents</span><strong>${cols.buildings} / ${cols.agents}</strong></div>
            <div class="stat-row"><span>Living / Total Citizens</span><strong>${cols.living_citizens} / ${cols.total_citizens}</strong></div>
            <div class="stat-row"><span>Social Relations</span><strong>${cols.relations}</strong></div>
            <div class="stat-row"><span>Active Goals</span><strong>${cols.goals}</strong></div>
            <div class="stat-row"><span>Citizen Facts (≤12/cit)</span><strong>${cols.citizen_facts}</strong></div>
            <div class="stat-row"><span>Citizen Biographies</span><strong>${cols.citizen_biographies}</strong></div>
            <div class="stat-row"><span>Notebooks (Cit / Edge)</span><strong>${cols.notebooks} (${cols.notebook_citizens}/${cols.notebook_edges})</strong></div>
            <div class="stat-row"><span>Cases / Active Clues</span><strong>${cols.cases_total} / ${cols.clues_active}</strong></div>
            <div class="stat-row"><span>Council History (≤16)</span><strong>${cols.council_history}</strong></div>
            <div class="stat-row"><span>Nav Log (≤120)</span><strong>${cols.nav_log}</strong></div>
            <div class="stat-row"><span>Chronicle Feed (≤24)</span><strong>${cols.recent_feed}</strong></div>
            <div class="stat-row"><span>Shortages (≤10)</span><strong>${cols.shortages}</strong></div>
          </div>
        </div>
      ` : ''}
    `;

    body.querySelector('#met-sample')?.addEventListener('click', () => this.refreshMetrics(true));
    body.querySelector('#met-autopoll')?.addEventListener('click', () => {
      this.metricsAutoPoll = !this.metricsAutoPoll;
      this.stopMetricsPoll();
      if (this.metricsAutoPoll) {
        this._metricsTimer = setInterval(() => {
          if (this.isOpen && this.tab === 'metrics') this.refreshMetrics(true);
          else this.stopMetricsPoll();
        }, 2000);
      }
      this.render();
    });
  }

  renderFavors(container, nb) {
    const favors = nb.favors || [];
    if (favors.length === 0) {
      container.innerHTML = `<p class="meta">No active favors. Speak with citizens and check their <strong>Personal Favor Offered</strong> card to help advance their ambitions, earn silver, and build Guild/House standing.</p>`;
      return;
    }
    container.innerHTML = favors
      .map(
        (f) => `
        <div class="card" style="${f.completed ? 'opacity:0.6;' : ''}">
          <div class="card-header">
            <span class="card-title">${f.title}</span>
            <span class="badge ${f.completed ? 'edict-off' : 'fresh'}">${f.completed ? 'COMPLETED' : `${f.reward_coin}s`}</span>
          </div>
          <div class="meta">
            Patron: <strong>${f.patron_name}</strong> (${f.kind})
            ${f.target_name ? ` • Target: <strong>${f.target_name}</strong>` : ''}
            <br/>${f.description}
          </div>
        </div>
      `
      )
      .join('');
  }

  renderGrandMystery(body) {
    const nar = this.narrative;
    if (!nar) {
      body.innerHTML = '<p class="meta">Loading Grand Conspiracy dossier...</p>';
      return;
    }
    const knownCits = (this.notebook?.known_citizens || []).slice().sort((a, b) => a.name.localeCompare(b.name));
    const acts = [
      [1, 'Act I: Summons'],
      [2, 'Act II: Cipher'],
      [3, 'Act III: Inner Circle'],
      [4, 'Act IV: Reckoning'],
    ];

    body.innerHTML = `
      <div class="card" style="border-color:rgba(217,72,72,0.55);background:rgba(48,18,22,0.38);">
        <div class="card-header">
          <span class="card-title" style="font-size:15px;color:#ffd28a;">The Vanished Patron — ${nar.patron_name} (${nar.patron_title})</span>
          <span class="badge ${nar.resolved ? 'fresh' : 'council'}">${nar.act_label}</span>
        </div>
        <div class="meta" style="color:var(--text);margin-top:4px;">${nar.patron_note}</div>
        <div class="delta-banner" style="margin-top:8px;">
          <strong>Current Lead:</strong> ${nar.objective}
        </div>
        <div style="display:flex;gap:6px;flex-wrap:wrap;margin-top:8px;">
          ${acts.map(([num, lbl]) => {
            const done = nar.act > num || nar.resolved;
            const cur = nar.act === num && !nar.resolved;
            return `<span class="badge ${done ? 'fresh' : cur ? 'council' : ''}" style="${!done && !cur ? 'opacity:0.45;' : ''}">${done ? '✓ ' : ''}${lbl}</span>`;
          }).join('')}
        </div>
      </div>

      ${nar.resolved && nar.resolution ? `
        <div class="card" style="border-color:rgba(110,194,132,0.65);background:rgba(22,52,32,0.4);">
          <div class="card-header">
            <span class="card-title" style="color:#9cf0b3;">★ ${nar.resolution.headline}</span>
            <span class="badge fresh">${nar.resolution.ending_title}${nar.resolution.flawless ? ' • Flawless!' : ''}</span>
          </div>
          <div class="meta" style="color:var(--text);margin-top:4px;">
            Plot: <strong>${nar.resolution.conspiracy_title}</strong> • Mastermind: <strong>${nar.resolution.mastermind_name}</strong> • Accomplice: <strong>${nar.resolution.accomplice_name}</strong>
          </div>
          <div class="meta" style="margin-top:4px;">${nar.resolution.aftermath}</div>
          <div style="margin-top:8px;">
            <button id="grand-view-epilogue" class="btn-primary">Read Full Historical Victory Epilogue</button>
          </div>
        </div>
      ` : ''}

      <div style="display:grid;grid-template-columns:1fr 1fr;gap:12px;margin-top:10px;">
        <div>
          <h3>Physical Conspiracy Evidence (${(nar.clues || []).filter((c) => c.found).length}/${(nar.clues || []).length})</h3>
          ${(nar.clues || []).map((cl) => `
            <div class="card" style="${cl.found ? 'border-color:rgba(110,194,132,0.5);' : cl.locked ? 'opacity:0.72;' : 'border-color:rgba(217,72,72,0.45);'}">
              <div class="card-header">
                <span class="card-title">${cl.title}</span>
                <span class="badge ${cl.found ? 'fresh' : cl.locked ? 'aging' : 'council'}">${cl.found ? 'Uncovered' : cl.locked ? `Locked (Solve ${cl.req_cases} Case or ${cl.req_writ} Writ)` : `Act ${cl.act} • Ready`}</span>
              </div>
              <div class="meta">Location: <strong>${cl.building_name}</strong> (${cl.floor > 0 ? `Floor ${cl.floor + 1} Upstairs` : 'Ground Floor'})</div>
              ${cl.found ? `
                <div class="meta" style="color:#f5e6c4;margin-top:5px;line-height:1.45;white-space:pre-line;">${cl.body}</div>
                <div class="delta-banner" style="margin-top:6px;"><strong>Deduction:</strong> ${cl.deduction}</div>
              ` : `<div class="meta" style="margin-top:4px;"><em>${cl.locked ? 'Raise your Civic Writ Standing by solving Watch cases to unseal this lead.' : 'Visit this location and press [E] on the crimson wax-sealed clue.'}</em></div>`}
            </div>
          `).join('')}
        </div>

        <div>
          <h3>Hidden Threads in Routine Watch Cases (${(nar.threads || []).filter((t) => t.unlocked).length}/${(nar.threads || []).length})</h3>
          ${(nar.threads || []).map((th) => `
            <div class="card" style="${th.unlocked ? 'border-color:rgba(212,168,83,0.55);' : 'opacity:0.65;'}">
              <div class="card-header">
                <span class="card-title">Thread #${th.index}: ${th.title}</span>
                <span class="badge ${th.unlocked ? 'fresh' : ''}">${th.unlocked ? 'Decoded' : 'Hidden'}</span>
              </div>
              ${th.unlocked ? `
                <div class="meta" style="color:var(--gold-bright);">Found via: ${th.source_case}</div>
                <div class="meta" style="color:var(--text);margin-top:4px;line-height:1.45;">${th.text}</div>
              ` : `<div class="meta">Solve routine procedural Watch cases on the <strong>Cases</strong> tab — culprits carry hidden ciphers linking upward to the conspiracy!</div>`}
            </div>
          `).join('')}

          ${nar.suspect_notes && nar.suspect_notes.length > 0 ? `
            <h3>Witness &amp; Suspect Reactions (${nar.suspect_notes.length})</h3>
            <div class="card">
              ${nar.suspect_notes.map((n) => `<div class="meta" style="color:var(--text);margin-bottom:5px;">• ${n}</div>`).join('')}
            </div>
          ` : `
            <h3>Ask About ${nar.patron_name}</h3>
            <div class="card">
              <div class="meta">Speak with the Innkeeper at <strong>${nar.home_inn_name}</strong>, Archivists, Councilors, or suspects and click the <strong>Vanished Patron</strong> topic to record reactions here.</div>
            </div>
          `}
        </div>
      </div>

      ${!nar.resolved ? `
        <div class="card" style="margin-top:12px;border-color:rgba(212,168,83,0.65);background:rgba(42,32,16,0.42);">
          <div class="card-header">
            <span class="card-title" style="font-size:15px;color:var(--gold-bright);">⚔ The Grand Reckoning (Climax &amp; Resolution)</span>
            <span class="badge ${nar.can_reckon ? 'fresh' : 'aging'}">${nar.can_reckon ? 'Ready to File' : 'Gather 2+ Leads First'}</span>
          </div>
          ${!nar.can_reckon ? `
            <p class="meta">Read the Wax-Sealed Letter upstairs in Room 1 at <strong>${nar.home_inn_name}</strong> and uncover at least one additional Grand Mystery clue or Hidden Case Thread to unlock the Grand Reckoning.</p>
          ` : `
            <p class="meta" style="color:var(--text);">
              Cross-check your leads in the <strong>Grand Archive Civic Census Roll</strong> (pin suspects so they appear below), then name the <strong>Mastermind</strong>, their <strong>Accomplice</strong> (for a Flawless Deduction), the <strong>True Plot</strong>, and choose how to seal the city's fate:
            </p>
            <div style="display:grid;grid-template-columns:1fr 1fr 1fr;gap:8px;margin-top:8px;">
              <div>
                <label class="meta"><strong>1. The Mastermind</strong> (Required)</label>
                <select id="grand-mm-select" style="width:100%;margin-top:3px;background:#182130;color:var(--text);border:1px solid rgba(255,255,255,0.18);border-radius:6px;padding:6px;">
                  ${knownCits.length === 0
                    ? '<option value="">Pin suspects via Grand Archive or meet citizens first</option>'
                    : knownCits.map((c) => `<option value="${c.id}">${c.name} (${c.profession}${c.council_title ? ` • ${c.council_title}` : ''})</option>`).join('')}
                </select>
              </div>
              <div>
                <label class="meta"><strong>2. The Accomplice</strong> (Flawless Bonus)</label>
                <select id="grand-ac-select" style="width:100%;margin-top:3px;background:#182130;color:var(--text);border:1px solid rgba(255,255,255,0.18);border-radius:6px;padding:6px;">
                  <option value="">(Unsure / Mastermind Only)</option>
                  ${knownCits.map((c) => `<option value="${c.id}">${c.name} (${c.profession})</option>`).join('')}
                </select>
              </div>
              <div>
                <label class="meta"><strong>3. The True Plot</strong> (Required)</label>
                <select id="grand-plot-select" style="width:100%;margin-top:3px;background:#182130;color:var(--text);border:1px solid rgba(255,255,255,0.18);border-radius:6px;padding:6px;">
                  ${(nar.plot_options || []).map((p) => `<option value="${p.key}">${p.title}</option>`).join('')}
                </select>
              </div>
            </div>
            <div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:10px;">
              <button class="btn-primary" data-grand-end="expose" ${knownCits.length === 0 ? 'disabled' : ''}>⚖ Expose Before the City Council</button>
              <button class="btn-secondary" data-grand-end="exile" ${knownCits.length === 0 ? 'disabled' : ''}>🕊 Negotiate a Quiet Exile</button>
              <button class="btn-secondary" data-grand-end="bargain" style="border-color:rgba(217,72,72,0.5);" ${knownCits.length === 0 ? 'disabled' : ''}>🗝 Broker a Shadow Bargain</button>
            </div>
          `}
        </div>
      ` : ''}
    `;

    body.querySelector('#grand-view-epilogue')?.addEventListener('click', () => {
      if (this.hooks.onShowEpilogue) this.hooks.onShowEpilogue(nar);
    });
    body.querySelectorAll('[data-grand-end]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const mmSel = body.querySelector('#grand-mm-select');
        const acSel = body.querySelector('#grand-ac-select');
        const plSel = body.querySelector('#grand-plot-select');
        if (!mmSel || !mmSel.value) return;
        const mmId = Number(mmSel.value);
        const acId = acSel && acSel.value !== '' ? Number(acSel.value) : null;
        const plotKey = plSel ? plSel.value : '';
        if (this.hooks.onResolveConspiracy) {
          this.hooks.onResolveConspiracy(mmId, acId, plotKey, btn.dataset.grandEnd);
        }
      });
    });
  }
}
