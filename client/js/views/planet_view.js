import * as THREE from '/vendor/three.module.min.js';

const BIOME_COLORS = [
  [0.05, 0.14, 0.30], // 0 DeepOcean
  [0.10, 0.28, 0.48], // 1 ShallowOcean
  [0.72, 0.85, 0.92], // 2 SeaIce
  [0.88, 0.92, 0.95], // 3 PolarIce
  [0.54, 0.58, 0.50], // 4 Tundra
  [0.21, 0.36, 0.25], // 5 BorealForest
  [0.48, 0.62, 0.32], // 6 TemperateGrassland
  [0.24, 0.46, 0.24], // 7 TemperateForest
  [0.14, 0.38, 0.24], // 8 TemperateRainforest
  [0.68, 0.61, 0.38], // 9 Steppe
  [0.80, 0.70, 0.46], // 10 Desert
  [0.64, 0.63, 0.31], // 11 Savanna
  [0.20, 0.48, 0.19], // 12 TropicalForest
  [0.10, 0.35, 0.15], // 13 TropicalRainforest
  [0.47, 0.45, 0.43], // 14 Alpine
  [0.92, 0.93, 0.96], // 15 SnowPeak
];

const BIOME_NAMES = [
  'Deep Ocean', 'Coastal Sea', 'Sea Ice', 'Polar Ice Cap',
  'Tundra', 'Boreal Taiga', 'Temperate Plains', 'Temperate Forest',
  'Lush Coastal Forest', 'Arid Steppe', 'Desert', 'Savanna',
  'Tropical Woodland', 'Tropical Rainforest', 'Alpine Highlands', 'Snowy Peaks',
];

function lerpColor(a, b, t) {
  const k = Math.max(0, Math.min(1, t));
  return [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
}

export class PlanetView {
  constructor(renderer, data, hooks) {
    this.renderer = renderer;
    this.data = data;
    this.hooks = hooks;
    this.overlay = 'biomes';
    this.selectedIdx = 0;
    this.showCurrents = true;
    this.autoRotate = true;

    this.scene = new THREE.Scene();
    this.camera = new THREE.PerspectiveCamera(45, window.innerWidth / window.innerHeight, 0.1, 100);
    this.camDist = 3.2;
    this.camYaw = 0.5;
    this.camPitch = 0.35;

    // Starfield background
    const starPos = [];
    for (let i = 0; i < 650; i++) {
      const th = Math.random() * Math.PI * 2;
      const ph = Math.acos(2 * Math.random() - 1);
      const r = 24 + Math.random() * 14;
      starPos.push(r * Math.sin(ph) * Math.cos(th), r * Math.cos(ph), r * Math.sin(ph) * Math.sin(th));
    }
    const starGeo = new THREE.BufferGeometry();
    starGeo.setAttribute('position', new THREE.Float32BufferAttribute(starPos, 3));
    this.scene.add(new THREE.Points(starGeo, new THREE.PointsMaterial({ color: 0xd9e3f0, size: 0.08 })));

    // Lighting
    const sun = new THREE.DirectionalLight(0xfff4df, 1.55);
    sun.position.set(5, 3, 4);
    this.scene.add(sun);
    this.scene.add(new THREE.AmbientLight(0x5d7294, 0.72));

    this.globeGroup = new THREE.Group();
    this.scene.add(this.globeGroup);

    this.buildGlobeMesh();
    this.buildCurrentsArrows();
    this.buildCandidateMarkers();

    // Orbit controls (zero external dependency)
    this.dragging = false;
    this.lastMouse = { x: 0, y: 0 };
    const dom = renderer.domElement;
    this._onDown = (e) => {
      this.dragging = true;
      this.autoRotate = false;
      this.lastMouse = { x: e.clientX, y: e.clientY };
    };
    this._onMove = (e) => {
      if (!this.dragging) return;
      const dx = e.clientX - this.lastMouse.x;
      const dy = e.clientY - this.lastMouse.y;
      this.lastMouse = { x: e.clientX, y: e.clientY };
      this.camYaw -= dx * 0.006;
      this.camPitch = Math.max(-1.42, Math.min(1.42, this.camPitch + dy * 0.006));
    };
    this._onUp = () => { this.dragging = false; };
    this._onWheel = (e) => {
      this.camDist = Math.max(1.65, Math.min(5.5, this.camDist + e.deltaY * 0.002));
    };
    dom.addEventListener('mousedown', this._onDown);
    window.addEventListener('mousemove', this._onMove);
    window.addEventListener('mouseup', this._onUp);
    dom.addEventListener('wheel', this._onWheel, { passive: true });

    this.renderPanels();
    if (this.data.candidates.length > 0) {
      this.focusCandidate(0);
    }
  }

  buildGlobeMesh() {
    const { positions, indices, elevations } = this.data;
    const n = elevations.length;
    const displaced = new Float32Array(n * 3);
    for (let i = 0; i < n; i++) {
      const e = elevations[i];
      const r = e > 0 ? 1.0 + e * 0.085 : 1.0 + e * 0.015;
      displaced[i * 3] = positions[i * 3] * r;
      displaced[i * 3 + 1] = positions[i * 3 + 1] * r;
      displaced[i * 3 + 2] = positions[i * 3 + 2] * r;
    }

    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(displaced, 3));
    geo.setIndex(indices);
    geo.setAttribute('color', new THREE.BufferAttribute(new Float32Array(n * 3), 3));
    geo.computeVertexNormals();

    const mat = new THREE.MeshStandardMaterial({
      vertexColors: true,
      flatShading: true,
      roughness: 0.85,
      metalness: 0.05,
    });
    this.planetMesh = new THREE.Mesh(geo, mat);
    this.globeGroup.add(this.planetMesh);

    // Subtle ocean shell for clean sea sheen
    const seaGeo = new THREE.SphereGeometry(1.001, 48, 32);
    const seaMat = new THREE.MeshPhongMaterial({
      color: 0x13385c,
      transparent: true,
      opacity: 0.28,
      shininess: 40,
    });
    this.seaMesh = new THREE.Mesh(seaGeo, seaMat);
    this.globeGroup.add(this.seaMesh);

    this.recolorGlobe();
  }

  recolorGlobe() {
    const { elevations, temperatures, moistures, habitability, biomes, plate_ids, plates, current_temp } = this.data;
    const colAttr = this.planetMesh.geometry.getAttribute('color');
    const n = elevations.length;
    for (let i = 0; i < n; i++) {
      let c = [0.5, 0.5, 0.5];
      if (this.overlay === 'biomes') {
        c = BIOME_COLORS[biomes[i]] || c;
      } else if (this.overlay === 'habitability') {
        if (elevations[i] <= 0) {
          c = [0.06, 0.12, 0.22];
        } else {
          const h = habitability[i];
          c = h < 0.45
            ? lerpColor([0.36, 0.16, 0.16], [0.85, 0.68, 0.22], h / 0.45)
            : lerpColor([0.85, 0.68, 0.22], [0.22, 0.88, 0.42], (h - 0.45) / 0.55);
        }
      } else if (this.overlay === 'plates') {
        const pl = plates[plate_ids[i]];
        const scale = pl.continental ? 1.0 : 0.55;
        c = [(pl.color[0] / 255) * scale, (pl.color[1] / 255) * scale, (pl.color[2] / 255) * scale];
      } else if (this.overlay === 'temperature') {
        const t = (temperatures[i] + 25) / 55;
        c = t < 0.5
          ? lerpColor([0.15, 0.35, 0.85], [0.92, 0.90, 0.65], t * 2)
          : lerpColor([0.92, 0.90, 0.65], [0.88, 0.22, 0.14], (t - 0.5) * 2);
      } else if (this.overlay === 'moisture') {
        if (elevations[i] <= 0) {
          const a = current_temp[i];
          c = a >= 0
            ? lerpColor([0.10, 0.24, 0.44], [0.82, 0.32, 0.18], a)
            : lerpColor([0.10, 0.24, 0.44], [0.28, 0.72, 0.95], -a);
        } else {
          c = lerpColor([0.78, 0.66, 0.42], [0.10, 0.58, 0.44], moistures[i]);
        }
      }
      colAttr.setXYZ(i, c[0], c[1], c[2]);
    }
    colAttr.needsUpdate = true;
    this.seaMesh.visible = this.overlay === 'biomes';
  }

  buildCurrentsArrows() {
    const { positions, elevations, currents, current_temp } = this.data;
    const verts = [];
    const cols = [];
    for (let i = 0; i < elevations.length; i += 3) {
      if (elevations[i] > 0) continue;
      const cx = currents[i * 3], cy = currents[i * 3 + 1], cz = currents[i * 3 + 2];
      const mag = Math.hypot(cx, cy, cz);
      if (mag < 0.1) continue;
      const px = positions[i * 3] * 1.02;
      const py = positions[i * 3 + 1] * 1.02;
      const pz = positions[i * 3 + 2] * 1.02;
      const len = 0.048;
      verts.push(px, py, pz, px + cx * len, py + cy * len, pz + cz * len);
      const a = current_temp[i];
      const col = a >= 0 ? lerpColor([0.5, 0.8, 0.95], [1.0, 0.55, 0.3], a) : lerpColor([0.5, 0.8, 0.95], [0.35, 0.75, 1.0], -a);
      cols.push(col[0], col[1], col[2], col[0], col[1], col[2]);
    }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.Float32BufferAttribute(verts, 3));
    geo.setAttribute('color', new THREE.Float32BufferAttribute(cols, 3));
    this.currentsLines = new THREE.LineSegments(
      geo,
      new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: 0.55 })
    );
    this.globeGroup.add(this.currentsLines);
  }

  buildCandidateMarkers() {
    this.markerMeshes = [];
    this.data.candidates.forEach((cand, idx) => {
      const [x, y, z] = cand.pos;
      const dir = new THREE.Vector3(x, y, z).normalize();
      const group = new THREE.Group();
      const pinGeo = new THREE.ConeGeometry(0.028, 0.11, 8);
      const pinMat = new THREE.MeshStandardMaterial({
        color: idx === 0 ? 0xf5cb6c : 0x5aa9e6,
        emissive: idx === 0 ? 0x6b4b0c : 0x103052,
      });
      const pin = new THREE.Mesh(pinGeo, pinMat);
      pin.position.y = 0.055;
      group.add(pin);

      const ringGeo = new THREE.RingGeometry(0.038, 0.052, 20);
      const ringMat = new THREE.MeshBasicMaterial({
        color: idx === 0 ? 0xf5cb6c : 0x8cc8f5,
        side: THREE.DoubleSide,
      });
      const ring = new THREE.Mesh(ringGeo, ringMat);
      ring.rotation.x = -Math.PI / 2;
      ring.position.y = 0.005;
      group.add(ring);

      group.position.copy(dir.clone().multiplyScalar(1.045));
      group.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), dir);
      this.globeGroup.add(group);
      this.markerMeshes.push({ group, pinMat, ringMat });
    });
  }

  focusCandidate(idx) {
    this.selectedIdx = idx;
    const cand = this.data.candidates[idx];
    if (!cand) return;
    const [x, y, z] = cand.pos;
    this.camYaw = Math.atan2(x, z);
    this.camPitch = Math.asin(Math.max(-0.95, Math.min(0.95, y)));
    this.autoRotate = false;
    this.markerMeshes.forEach((m, i) => {
      const active = i === idx;
      m.pinMat.color.setHex(active ? 0xf5cb6c : 0x5aa9e6);
      m.pinMat.emissive.setHex(active ? 0x805a10 : 0x103052);
      m.ringMat.color.setHex(active ? 0xf5cb6c : 0x8cc8f5);
      m.group.scale.setScalar(active ? 1.35 : 0.9);
    });
    this.renderPanels();
  }

  renderPanels() {
    const { leftPanel, rightPanel, bottomBar } = this.hooks;
    const landCells = this.data.elevations.filter((e) => e > 0).length;
    const landPct = ((landCells / this.data.elevations.length) * 100).toFixed(1);

    leftPanel.innerHTML = `
      <h2>Stage 1: Planet ${this.data.name}</h2>
      <div class="stat-row"><span>Geodesic Cells</span><strong>${this.data.cell_count}</strong></div>
      <div class="stat-row"><span>Tectonic Plates</span><strong>${this.data.plates.length}</strong></div>
      <div class="stat-row"><span>Land Surface</span><strong>${landPct}%</strong></div>
      <div class="stat-row"><span>Cradles Found</span><strong>${this.data.candidates.length}</strong></div>

      <h3>Map Overlays</h3>
      <div class="overlay-grid">
        ${[
          ['biomes', 'Biomes'],
          ['habitability', 'Habitability'],
          ['plates', 'Tectonic Plates'],
          ['temperature', 'Temperature'],
          ['moisture', 'Rain & Currents'],
        ]
          .map(
            ([id, label]) =>
              `<button class="btn-secondary ${this.overlay === id ? 'active' : ''}" data-ov="${id}">${label}</button>`
          )
          .join('')}
      </div>

      <h3>Atmosphere & Ocean</h3>
      <label style="display:flex;align-items:center;gap:8px;cursor:pointer;margin-top:4px;">
        <input type="checkbox" id="chk-currents" ${this.showCurrents ? 'checked' : ''} />
        <span>Show Ocean Currents (warm/cold)</span>
      </label>
      <label style="display:flex;align-items:center;gap:8px;cursor:pointer;margin-top:6px;">
        <input type="checkbox" id="chk-rotate" ${this.autoRotate ? 'checked' : ''} />
        <span>Auto-rotate Globe</span>
      </label>
    `;

    leftPanel.querySelectorAll('[data-ov]').forEach((btn) => {
      btn.addEventListener('click', () => {
        this.overlay = btn.dataset.ov;
        this.recolorGlobe();
        this.renderPanels();
      });
    });
    leftPanel.querySelector('#chk-currents').addEventListener('change', (e) => {
      this.showCurrents = e.target.checked;
      this.currentsLines.visible = this.showCurrents;
    });
    leftPanel.querySelector('#chk-rotate').addEventListener('change', (e) => {
      this.autoRotate = e.target.checked;
    });

    const chosen = this.data.candidates[this.selectedIdx];
    rightPanel.innerHTML = `
      <h2>Civilization Cradles</h2>
      ${chosen ? `
        <button id="btn-zoom-region" class="btn-primary" style="width:100%;margin-bottom:10px;padding:9px;">
          Zoom Into ${chosen.name} (Stage 2) →
        </button>
      ` : ''}
      <p class="meta" style="margin-top:0;margin-bottom:10px;">
        Ranked by temperate climate, watershed access, coastal trade potential, and tectonic ore richness.
      </p>
      ${this.data.candidates
        .map(
          (c, i) => `
          <div class="card clickable ${i === this.selectedIdx ? 'selected' : ''}" data-cand="${i}">
            <div class="card-header">
              <span class="card-title">#${c.rank} ${c.name}</span>
              <span class="badge">${Math.round(c.score * 100)}%</span>
            </div>
            <div class="meta">${c.biome} • ${c.mean_temp_c.toFixed(1)}°C • Rain ${Math.round(c.mean_moisture * 100)}% • Ore ${Math.round(c.mineral_richness * 100)}%</div>
            <div class="meta">${c.summary}</div>
          </div>
        `
        )
        .join('')}
    `;

    rightPanel.querySelectorAll('[data-cand]').forEach((card) => {
      card.addEventListener('click', () => {
        const idx = Number(card.dataset.cand);
        this.focusCandidate(idx);
        if (this.hooks.onSelectCandidate) {
          this.hooks.onSelectCandidate(this.data.candidates[idx]);
        }
      });
    });

    const zoomBtn = rightPanel.querySelector('#btn-zoom-region');
    if (zoomBtn && this.hooks.onZoomRegion) {
      zoomBtn.addEventListener('click', () => this.hooks.onZoomRegion(this.selectedIdx));
    }

    bottomBar.innerHTML = `
      <span>Drag to orbit globe</span>
      <span>•</span>
      <span>Scroll to zoom</span>
      <span>•</span>
      <span>Click a Cradle on the right to inspect</span>
    `;
  }

  resize(w, h) {
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
  }

  update(dt) {
    if (this.autoRotate) {
      this.camYaw += dt * 0.14;
    }
    const r = this.camDist;
    this.camera.position.set(
      r * Math.cos(this.camPitch) * Math.sin(this.camYaw),
      r * Math.sin(this.camPitch),
      r * Math.cos(this.camPitch) * Math.cos(this.camYaw)
    );
    this.camera.lookAt(0, 0, 0);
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
