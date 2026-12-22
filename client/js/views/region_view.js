import * as THREE from '/vendor/three.module.min.js';

function lerpColor(a, b, t) {
  const k = Math.max(0, Math.min(1, t));
  return [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
}

export class RegionView {
  constructor(renderer, data, hooks) {
    this.renderer = renderer;
    this.data = data;
    this.hooks = hooks;
    this.overlay = 'political';
    this.selectedSettlementId = data.flagship_id;

    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color(0x0b1019);
    this.camera = new THREE.PerspectiveCamera(44, window.innerWidth / window.innerHeight, 0.1, 200);
    this.camDist = 18;
    this.camYaw = 0.45;
    this.camPitch = 0.78;
    this.target = new THREE.Vector3(0, 0, 0);

    const sun = new THREE.DirectionalLight(0xfff1d6, 1.5);
    sun.position.set(12, 18, 10);
    this.scene.add(sun);
    this.scene.add(new THREE.AmbientLight(0x64789a, 0.7));

    this.buildTerrain();
    this.buildRoutesAndMarkers();

    this.dragging = false;
    this.lastMouse = { x: 0, y: 0 };
    const dom = renderer.domElement;
    this._onDown = (e) => { this.dragging = true; this.lastMouse = { x: e.clientX, y: e.clientY }; };
    this._onMove = (e) => {
      if (!this.dragging) return;
      const dx = e.clientX - this.lastMouse.x;
      const dy = e.clientY - this.lastMouse.y;
      this.lastMouse = { x: e.clientX, y: e.clientY };
      this.camYaw -= dx * 0.006;
      this.camPitch = Math.max(0.25, Math.min(1.42, this.camPitch + dy * 0.006));
    };
    this._onUp = () => { this.dragging = false; };
    this._onWheel = (e) => {
      this.camDist = Math.max(7, Math.min(30, this.camDist + e.deltaY * 0.012));
    };
    dom.addEventListener('mousedown', this._onDown);
    window.addEventListener('mousemove', this._onMove);
    window.addEventListener('mouseup', this._onUp);
    dom.addEventListener('wheel', this._onWheel, { passive: true });

    this.renderPanels();
  }

  tileToWorld(gx, gy) {
    const s = this.data.size;
    const scale = 14;
    const wx = ((gx / (s - 1)) - 0.5) * scale;
    const wz = ((gy / (s - 1)) - 0.5) * scale;
    const e = this.data.elevations[gy * s + gx];
    const wy = e > 0 ? e * 2.2 : 0.0;
    return new THREE.Vector3(wx, wy, wz);
  }

  buildTerrain() {
    const s = this.data.size;
    const geo = new THREE.PlaneGeometry(14, 14, s - 1, s - 1);
    geo.rotateX(-Math.PI / 2);
    const pos = geo.attributes.position;
    const colors = new Float32Array(s * s * 3);

    for (let y = 0; y < s; y++) {
      for (let x = 0; x < s; x++) {
        const i = y * s + x;
        const e = this.data.elevations[i];
        pos.setY(i, e > 0 ? e * 2.2 : -0.08 + e * 0.2);
      }
    }
    geo.setAttribute('color', new THREE.BufferAttribute(colors, 3));
    geo.computeVertexNormals();

    this.terrainMesh = new THREE.Mesh(
      geo,
      new THREE.MeshStandardMaterial({ vertexColors: true, flatShading: true, roughness: 0.88 })
    );
    this.scene.add(this.terrainMesh);

    const water = new THREE.Mesh(
      new THREE.PlaneGeometry(14.1, 14.1),
      new THREE.MeshPhongMaterial({ color: 0x164166, transparent: true, opacity: 0.72, shininess: 45 })
    );
    water.rotation.x = -Math.PI / 2;
    water.position.y = 0.0;
    this.scene.add(water);

    this.recolorTerrain();
  }

  recolorTerrain() {
    const { size, elevations, rivers, fertility, ore, owners, cultures } = this.data;
    const colAttr = this.terrainMesh.geometry.getAttribute('color');
    for (let i = 0; i < size * size; i++) {
      const e = elevations[i];
      let c = [0.09, 0.24, 0.42];
      if (e > 0) {
        if (this.overlay === 'political') {
          const base = lerpColor([0.32, 0.46, 0.28], [0.56, 0.53, 0.48], Math.min(1, e * 1.4));
          const ow = owners[i];
          if (ow >= 0 && cultures[ow]) {
            const cc = cultures[ow].color;
            c = lerpColor(base, [cc[0] / 255, cc[1] / 255, cc[2] / 255], 0.45);
          } else {
            c = base;
          }
        } else if (this.overlay === 'fertility') {
          c = lerpColor([0.62, 0.54, 0.36], [0.16, 0.68, 0.30], fertility[i]);
        } else if (this.overlay === 'ore') {
          c = lerpColor([0.28, 0.32, 0.30], [0.92, 0.56, 0.22], ore[i]);
        } else {
          c = e > 0.58
            ? lerpColor([0.52, 0.50, 0.48], [0.92, 0.94, 0.96], (e - 0.58) / 0.42)
            : lerpColor([0.30, 0.50, 0.26], [0.54, 0.50, 0.42], e / 0.58);
        }
        if (rivers[i] > 0.22) {
          c = lerpColor(c, [0.18, 0.52, 0.80], Math.min(1, rivers[i] * 1.1));
        }
      }
      colAttr.setXYZ(i, c[0], c[1], c[2]);
    }
    colAttr.needsUpdate = true;
  }

  buildRoutesAndMarkers() {
    // Trade routes
    const routeVerts = [];
    for (const r of this.data.routes) {
      const a = this.data.settlements[r.from_id];
      const b = this.data.settlements[r.to_id];
      const steps = 14;
      for (let k = 0; k < steps; k++) {
        const t0 = k / steps, t1 = (k + 1) / steps;
        const p0 = this.tileToWorld(Math.round(a.x + (b.x - a.x) * t0), Math.round(a.y + (b.y - a.y) * t0));
        const p1 = this.tileToWorld(Math.round(a.x + (b.x - a.x) * t1), Math.round(a.y + (b.y - a.y) * t1));
        routeVerts.push(p0.x, p0.y + 0.08, p0.z, p1.x, p1.y + 0.08, p1.z);
      }
    }
    if (routeVerts.length > 0) {
      const rGeo = new THREE.BufferGeometry();
      rGeo.setAttribute('position', new THREE.Float32BufferAttribute(routeVerts, 3));
      this.scene.add(new THREE.LineSegments(rGeo, new THREE.LineBasicMaterial({ color: 0xe6c16c })));
    }

    // Settlement citadels & ruins
    this.markers = [];
    for (const s of this.data.settlements) {
      const p = this.tileToWorld(s.x, s.y);
      const isRuined = s.ruined_year !== null;
      const isFlagship = s.id === this.selectedSettlementId;
      const cul = this.data.cultures[s.culture_id];
      const color = isRuined
        ? 0x6e6a64
        : new THREE.Color(cul.color[0] / 255, cul.color[1] / 255, cul.color[2] / 255);

      const h = isRuined ? 0.18 : 0.25 + Math.min(0.65, s.population / 3500);
      const mesh = new THREE.Mesh(
        isRuined ? new THREE.BoxGeometry(0.24, h, 0.24) : new THREE.CylinderGeometry(0.14, 0.22, h, 6),
        new THREE.MeshStandardMaterial({
          color,
          emissive: isFlagship ? 0x6b4c0d : 0x000000,
          flatShading: true,
        })
      );
      mesh.position.set(p.x, p.y + h * 0.5, p.z);
      this.scene.add(mesh);
      this.markers.push({ id: s.id, mesh });
    }
  }

  selectSettlement(sid) {
    this.selectedSettlementId = sid;
    for (const m of this.markers) {
      m.mesh.material.emissive.setHex(m.id === sid ? 0x7d570c : 0x000000);
    }
    this.renderPanels();
  }

  renderPanels() {
    const { leftPanel, rightPanel, bottomBar } = this.hooks;
    const alive = this.data.settlements.filter((s) => s.ruined_year === null);
    const ruins = this.data.settlements.filter((s) => s.ruined_year !== null);
    const selected = this.data.settlements[this.selectedSettlementId] || alive[0];

    leftPanel.innerHTML = `
      <h2>Stage 2: ${this.data.name}</h2>
      <div class="stat-row"><span>Simulated Span</span><strong>Years 1–${this.data.current_year}</strong></div>
      <div class="stat-row"><span>Active Cities</span><strong>${alive.length}</strong></div>
      <div class="stat-row"><span>Historic Ruins</span><strong>${ruins.length}</strong></div>
      <div class="stat-row"><span>Chronicle Entries</span><strong>${this.data.events.length}</strong></div>

      <h3>Regional Overlays</h3>
      <div class="overlay-grid">
        ${[
          ['political', 'Polities'],
          ['terrain', 'Elevation'],
          ['fertility', 'Fertility'],
          ['ore', 'Ore & Stone'],
        ]
          .map(
            ([id, label]) =>
              `<button class="btn-secondary ${this.overlay === id ? 'active' : ''}" data-ov="${id}">${label}</button>`
          )
          .join('')}
      </div>

      <h3>Distant World Polities</h3>
      <p class="meta" style="margin-top:0;">Unvisited cradles on the planet whose traders & legends inform this region:</p>
      ${this.data.distant_polities
        .slice(0, 4)
        .map(
          (d) => `
          <div class="card">
            <div class="card-header">
              <span class="card-title">${d.name}</span>
              <span class="badge">${d.export_good}</span>
            </div>
            <div class="meta">${d.region_name} • ${d.ethos}</div>
            <div class="meta">${d.recent_news}</div>
          </div>
        `
        )
        .join('')}
    `;

    leftPanel.querySelectorAll('[data-ov]').forEach((btn) => {
      btn.addEventListener('click', () => {
        this.overlay = btn.dataset.ov;
        this.recolorTerrain();
        this.renderPanels();
      });
    });

    rightPanel.innerHTML = `
      <h2>Cities & Chronicles</h2>
      ${selected ? `
        <button id="btn-materialize-city" class="btn-primary" style="width:100%;margin-bottom:10px;padding:9px;">
          Zoom In & Materialize ${selected.name} (Stage 3–5) →
        </button>
      ` : ''}
      <h3>Settlements</h3>
      ${this.data.settlements
        .map((s) => {
          const cul = this.data.cultures[s.culture_id];
          const ruined = s.ruined_year !== null;
          return `
            <div class="card ${!ruined ? 'clickable' : ''} ${s.id === this.selectedSettlementId ? 'selected' : ''}" data-sid="${s.id}" data-ruined="${ruined}">
              <div class="card-header">
                <span class="card-title">${s.name}${s.id === this.data.flagship_id ? ' ★' : ''}</span>
                <span class="badge" style="${ruined ? 'background:rgba(223,107,95,0.2);color:#df6b5f;' : ''}">
                  ${ruined ? `Ruined Y${s.ruined_year}` : `Pop ${s.population}`}
                </span>
              </div>
              <div class="meta">${cul.name} (${cul.motif}) • Est. Y${s.founded_year} • ${s.primary_export}</div>
              <div class="meta">${s.eras.slice(-2).join(' · ')}</div>
            </div>
          `;
        })
        .join('')}

      <h3>Regional Timeline</h3>
      ${this.data.events
        .slice(-14)
        .reverse()
        .map(
          (e) => `
          <div class="card">
            <div class="card-header">
              <span class="card-title">${e.title}</span>
              <span class="meta">Y${e.year}</span>
            </div>
            <div class="meta">${e.description}</div>
          </div>
        `
        )
        .join('')}
    `;

    rightPanel.querySelectorAll('[data-sid]').forEach((card) => {
      if (card.dataset.ruined === 'true') return;
      card.addEventListener('click', () => this.selectSettlement(Number(card.dataset.sid)));
    });

    const matBtn = rightPanel.querySelector('#btn-materialize-city');
    if (matBtn && this.hooks.onMaterializeCity) {
      matBtn.addEventListener('click', () => this.hooks.onMaterializeCity(this.selectedSettlementId));
    }

    bottomBar.innerHTML = `
      <span>Drag to orbit regional relief</span>
      <span>•</span>
      <span>Scroll to zoom</span>
      <span>•</span>
      <span>Select a surviving city to materialize in 3D</span>
    `;
  }

  resize(w, h) {
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
  }

  update(_dt) {
    const r = this.camDist;
    this.camera.position.set(
      this.target.x + r * Math.cos(this.camPitch) * Math.sin(this.camYaw),
      this.target.y + r * Math.sin(this.camPitch),
      this.target.z + r * Math.cos(this.camPitch) * Math.cos(this.camYaw)
    );
    this.camera.lookAt(this.target);
  }

  render() {
    this.renderer.render(this.scene, this.camera);
  }

  dispose() {
    const dom = this.renderer.domElement;
    dom.removeEventListener('mousedown', this._onDown);
    window.removeEventListener('mousemove', this._onMove);
    window.removeEventListener('mouseup', this._onUp);
    dom.removeEventListener('wheel', this._onWheel);
  }
}
