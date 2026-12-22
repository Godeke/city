import * as THREE from '/vendor/three.module.min.js';

function rgb(arr) {
  return new THREE.Color(arr[0] / 255, arr[1] / 255, arr[2] / 255);
}

function makeLabelSprite(text, bg = 'rgba(12,16,23,0.82)', color = '#f0ca78') {
  const canvas = document.createElement('canvas');
  canvas.width = 256;
  canvas.height = 56;
  const ctx = canvas.getContext('2d');
  ctx.fillStyle = bg;
  ctx.beginPath();
  ctx.roundRect(6, 8, 244, 40, 10);
  ctx.fill();
  ctx.strokeStyle = 'rgba(212,168,83,0.6)';
  ctx.lineWidth = 2;
  ctx.stroke();
  ctx.fillStyle = color;
  ctx.font = 'bold 21px Segoe UI, sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(text.slice(0, 22), 128, 28);
  const tex = new THREE.CanvasTexture(canvas);
  const mat = new THREE.SpriteMaterial({ map: tex, transparent: true, depthTest: true });
  const sp = new THREE.Sprite(mat);
  sp.scale.set(2.8, 0.62, 1);
  return sp;
}

export class CityView {
  constructor(renderer, cityData, societySummary, hooks) {
    this.renderer = renderer;
    this.city = cityData;
    this.society = societySummary;
    this.hooks = hooks;

    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color(0x88b4d8);
    this.scene.fog = new THREE.FogExp2(0x88b4d8, 0.0042);

    this.camera = new THREE.PerspectiveCamera(58, window.innerWidth / window.innerHeight, 0.15, 420);

    // Player physical state (spawn at North Gate as an arriving traveler!)
    this.playerPos = new THREE.Vector3(cityData.spawn[0], cityData.spawn[1], cityData.spawn[2]);
    this.playerYaw = 0; // Facing South (+Z) straight into the North Gate & Plaza
    this.camPitch = 0.24;
    this.firstPerson = false;
    this.keys = new Set();
    this.dragging = false;
    this.lastMouse = { x: 0, y: 0 };
    this.lastMoveSent = 0;

    // Live entities & physics colliders
    this.npcMap = new Map();       // citizen_id -> { group, targetPos, curPos, yaw, meta }
    this.remotePlayers = new Map();// player_id -> { group, targetPos, curPos }
    this.buildingInteriors = new Map(); // building_id -> THREE.Group (proximity-streamed!)
    this.obbColliders = [];        // { cx, cz, hx, hz, cos, sin, br }
    this.circleColliders = [];     // { cx, cz, r }
    this.currentBuilding = null;
    this.nearestInteract = null;
    this.minuteOfDay = 540;

    this.setupLighting();
    this.buildTerrainAndRiver();
    this.buildRoadsAndWalls();
    this.buildBuildings();
    this.buildMonumentsAndTrees();
    this.buildLocalPlayerAvatar();
    this.bindInputs();

    // Ensure initial spawn is collision-free and seated on walkable ground
    const resolved = this.resolveCollisions(this.playerPos.x, this.playerPos.z, 0.42);
    this.playerPos.set(resolved.x, this.walkableHeight(resolved.x, resolved.z), resolved.z);
    this.playerMesh.position.copy(this.playerPos);
  }

  addObbCollider(cx, cz, width, depth, rotY) {
    const hx = width * 0.5;
    const hz = depth * 0.5;
    this.obbColliders.push({
      cx,
      cz,
      hx,
      hz,
      cos: Math.cos(rotY),
      sin: Math.sin(rotY),
      br: Math.hypot(hx, hz) + 0.8,
    });
  }

  addCircleCollider(cx, cz, r) {
    this.circleColliders.push({ cx, cz, r });
  }

  walkableHeight(x, z) {
    // Stone bridge deck across river on South Avenue
    if (this.city.has_river && Math.abs(x) <= 4.7) {
      const dist = Math.abs(z - this.city.river_z_offset);
      if (dist <= 13.0) {
        const ramp = dist > 10.5 ? (13.0 - dist) / 2.5 : 1.0;
        const base = this.terrainHeight(x, z);
        return Math.max(base, base + (0.76 - base) * ramp);
      }
    }
    const base = this.terrainHeight(x, z);
    if (this.currentBuilding) {
      return Math.max(base, this.currentBuilding.y + 0.14);
    }
    return base;
  }

  resolveCollisions(x, z, radius = 0.42) {
    let px = Math.max(-210, Math.min(210, x));
    let pz = Math.max(-210, Math.min(210, z));

    for (let iter = 0; iter < 3; iter++) {
      // Circle vs Oriented Bounding Box (building walls, ramparts, gate pillars)
      for (const b of this.obbColliders) {
        const dx = px - b.cx;
        const dz = pz - b.cz;
        if (Math.abs(dx) > b.br || Math.abs(dz) > b.br) continue;

        // World -> Box local (inverse of Three.js Y rotation)
        const lx = dx * b.cos - dz * b.sin;
        const lz = dx * b.sin + dz * b.cos;

        const clx = Math.max(-b.hx, Math.min(b.hx, lx));
        const clz = Math.max(-b.hz, Math.min(b.hz, lz));
        const dlx = lx - clx;
        const dlz = lz - clz;
        const d2 = dlx * dlx + dlz * dlz;

        if (d2 >= radius * radius) continue;

        let pushLx = 0, pushLz = 0;
        if (d2 > 1e-8) {
          const dist = Math.sqrt(d2);
          const pen = radius - dist;
          pushLx = (dlx / dist) * pen;
          pushLz = (dlz / dist) * pen;
        } else {
          // Inside box: push out along shallowest axis
          const penX = b.hx - Math.abs(lx) + radius;
          const penZ = b.hz - Math.abs(lz) + radius;
          if (penX < penZ) {
            pushLx = lx >= 0 ? penX : -penX;
          } else {
            pushLz = lz >= 0 ? penZ : -penZ;
          }
        }
        // Local push -> World push
        px += pushLx * b.cos + pushLz * b.sin;
        pz += -pushLx * b.sin + pushLz * b.cos;
      }

      // Circle vs Circle (watchtowers, monuments, tree trunks)
      for (const c of this.circleColliders) {
        const dx = px - c.cx;
        const dz = pz - c.cz;
        const minR = c.r + radius;
        const d2 = dx * dx + dz * dz;
        if (d2 < minR * minR) {
          const dist = Math.sqrt(d2) || 0.001;
          const pen = minR - dist;
          px += (dx / dist) * pen;
          pz += (dz / dist) * pen;
        }
      }

      // Riverbank barrier (allow crossing cleanly across the South Avenue stone bridge)
      if (this.city.has_river && Math.abs(px) > 4.2) {
        const rz = this.city.river_z_offset + Math.sin(px * 0.022) * 14.0;
        const dz = pz - rz;
        if (Math.abs(dz) < 9.2) {
          pz = rz + (dz >= 0 ? 9.2 : -9.2);
        }
      }
    }
    return { x: Math.max(-210, Math.min(210, px)), z: Math.max(-210, Math.min(210, pz)) };
  }

  terrainHeight(x, z) {
    if (this.city.has_river) {
      const rz = this.city.river_z_offset + Math.sin(x * 0.022) * 14.0;
      const dist = Math.abs(z - rz);
      if (dist < 11.0) {
        const t = Math.min(1, dist / 11.0);
        return -1.6 * (1 - t * t);
      }
    }
    const r = Math.hypot(x, z);
    const core = r < 45 ? 1.4 * Math.pow(1 - r / 45, 2) : 0;
    const outer = r > 140 ? Math.min(1, (r - 140) / 80) * 3.5 * (Math.sin(x * 0.025) * Math.cos(z * 0.025) + 0.5) : 0;
    return core + outer;
  }

  setupLighting() {
    this.hemiLight = new THREE.HemisphereLight(0xdcebff, 0x5c5342, 0.78);
    this.scene.add(this.hemiLight);
    this.sunLight = new THREE.DirectionalLight(0xfff1d6, 1.35);
    this.sunLight.position.set(80, 120, 60);
    this.scene.add(this.sunLight);
  }

  buildTerrainAndRiver() {
    const segs = 88;
    const size = 460;
    const geo = new THREE.PlaneGeometry(size, size, segs, segs);
    geo.rotateX(-Math.PI / 2);
    const pos = geo.attributes.position;
    const cols = new Float32Array(pos.count * 3);

    for (let i = 0; i < pos.count; i++) {
      const x = pos.getX(i);
      const z = pos.getZ(i);
      const y = this.terrainHeight(x, z);
      pos.setY(i, y);
      const r = Math.hypot(x, z);
      let c = [0.34, 0.48, 0.25]; // meadow grass
      if (y < -0.15) {
        c = [0.32, 0.30, 0.24]; // riverbed
      } else if (r < 84) {
        c = [0.46, 0.44, 0.37]; // compacted cobble/earth inside walls
      } else if (r < 146) {
        c = [0.39, 0.46, 0.29]; // outer ward greens
      }
      cols[i * 3] = c[0];
      cols[i * 3 + 1] = c[1];
      cols[i * 3 + 2] = c[2];
    }
    geo.setAttribute('color', new THREE.BufferAttribute(cols, 3));
    geo.computeVertexNormals();
    const ground = new THREE.Mesh(
      geo,
      new THREE.MeshStandardMaterial({ vertexColors: true, flatShading: true, roughness: 0.94 })
    );
    this.scene.add(ground);

    // River water ribbon & South Avenue Stone Bridge
    if (this.city.has_river) {
      const waterGeo = new THREE.PlaneGeometry(460, 26, 48, 2);
      waterGeo.rotateX(-Math.PI / 2);
      const wp = waterGeo.attributes.position;
      for (let i = 0; i < wp.count; i++) {
        const x = wp.getX(i);
        const zOff = wp.getZ(i);
        const rz = this.city.river_z_offset + Math.sin(x * 0.022) * 14.0;
        wp.setZ(i, rz + zOff);
      }
      waterGeo.computeVertexNormals();
      const water = new THREE.Mesh(
        waterGeo,
        new THREE.MeshPhongMaterial({ color: 0x1d5880, transparent: true, opacity: 0.82, shininess: 55 })
      );
      water.position.y = -0.35;
      this.scene.add(water);

      // Stone bridge on main South Avenue (x=0)
      const bz = this.city.river_z_offset;
      const bridge = new THREE.Mesh(
        new THREE.BoxGeometry(9.2, 0.7, 25),
        new THREE.MeshStandardMaterial({ color: 0x8f8a7f, flatShading: true })
      );
      bridge.position.set(0, 0.4, bz);
      this.scene.add(bridge);
    }

    // Central cobblestone plaza (terrain-conforming disc so its rim hugs the core hill!)
    const plazaGeo = new THREE.PlaneGeometry(32, 32, 16, 16);
    plazaGeo.rotateX(-Math.PI / 2);
    const pp = plazaGeo.attributes.position;
    for (let i = 0; i < pp.count; i++) {
      const vx = pp.getX(i);
      const vz = pp.getZ(i);
      const r = Math.hypot(vx, vz);
      if (r > 16) {
        pp.setX(i, (vx / r) * 16);
        pp.setZ(i, (vz / r) * 16);
      }
      pp.setY(i, this.terrainHeight(pp.getX(i), pp.getZ(i)) + 0.06);
    }
    plazaGeo.computeVertexNormals();
    const plaza = new THREE.Mesh(
      plazaGeo,
      new THREE.MeshStandardMaterial({ color: 0x7b7569, roughness: 0.92 })
    );
    this.scene.add(plaza);
  }

  buildTerrainRibbonRoad(r, mat) {
    const dx = r.x2 - r.x1;
    const dz = r.z2 - r.z1;
    const len = Math.hypot(dx, dz);
    if (len < 0.5) return;
    const steps = Math.max(4, Math.ceil(len / 3.5));
    // Perpendicular unit vector on XZ plane
    const px = -dz / len;
    const pz = dx / len;
    const hw = r.w * 0.5;

    const verts = [];
    const indices = [];
    for (let i = 0; i <= steps; i++) {
      const t = i / steps;
      const cx = r.x1 + dx * t;
      const cz = r.z1 + dz * t;
      const lx = cx - px * hw, lz = cz - pz * hw;
      const rx = cx + px * hw, rz = cz + pz * hw;
      // Lift smoothly across river bridge deck if road crosses the South Avenue bridge
      const sampleY = (sx, sz) => {
        if (this.city.has_river && Math.abs(sx) <= 4.7 && Math.abs(sz - this.city.river_z_offset) <= 13.0) {
          return Math.max(this.terrainHeight(sx, sz), 0.78);
        }
        return this.terrainHeight(sx, sz) + 0.07;
      };
      verts.push(lx, sampleY(lx, lz), lz);
      verts.push(rx, sampleY(rx, rz), rz);
      if (i < steps) {
        const a = i * 2;
        const b = a + 1;
        const c = a + 2;
        const d = a + 3;
        indices.push(a, b, c, b, d, c);
      }
    }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.Float32BufferAttribute(verts, 3));
    geo.setIndex(indices);
    geo.computeVertexNormals();
    const mesh = new THREE.Mesh(geo, mat);
    this.scene.add(mesh);
  }

  buildRoadsAndWalls() {
    const pavedMat = new THREE.MeshStandardMaterial({ color: 0x6f6a60, roughness: 0.92, side: THREE.DoubleSide });
    const dirtMat = new THREE.MeshStandardMaterial({ color: 0x7a6950, roughness: 0.95, side: THREE.DoubleSide });

    for (const r of this.city.roads) {
      this.buildTerrainRibbonRoad(r, r.paved ? pavedMat : dirtMat);
    }

    const wallMat = new THREE.MeshStandardMaterial({ color: 0x848078, flatShading: true, roughness: 0.9 });
    const towerMat = new THREE.MeshStandardMaterial({ color: 0x757169, flatShading: true, roughness: 0.9 });
    for (const w of this.city.walls) {
      const dx = w.x2 - w.x1;
      const dz = w.z2 - w.z1;
      const len = Math.hypot(dx, dz);
      const mx = (w.x1 + w.x2) * 0.5;
      const mz = (w.z1 + w.z2) * 0.5;
      const my = this.terrainHeight(mx, mz);
      const ang = Math.atan2(dx, dz);

      if (w.gate) {
        // Grand stone gatehouse pillars + overhead arch so players/caravans walk straight through!
        const leftLen = Math.max(1, (len - 10) * 0.5);
        for (const side of [-1, 1]) {
          const offset = side * (5 + leftLen * 0.5);
          const sx = mx + Math.sin(ang) * offset;
          const sz = mz + Math.cos(ang) * offset;
          const seg = new THREE.Mesh(new THREE.BoxGeometry(2.4, w.h, leftLen), wallMat);
          seg.position.set(sx, my + w.h * 0.5, sz);
          seg.rotation.y = ang;
          this.scene.add(seg);
          this.addObbCollider(sx, sz, 2.4, leftLen, ang);

          const pOff = side * 5.6;
          const px = mx + Math.sin(ang) * pOff;
          const pz = mz + Math.cos(ang) * pOff;
          const pillar = new THREE.Mesh(new THREE.BoxGeometry(3.4, w.h + 2.4, 3.4), towerMat);
          pillar.position.set(px, my + (w.h + 2.4) * 0.5, pz);
          pillar.rotation.y = ang;
          this.scene.add(pillar);
          this.addObbCollider(px, pz, 3.4, 3.4, ang);
        }
        const lintel = new THREE.Mesh(new THREE.BoxGeometry(2.6, 1.8, 12.2), towerMat);
        lintel.position.set(mx, my + w.h + 0.6, mz);
        lintel.rotation.y = ang;
        this.scene.add(lintel);
      } else {
        const seg = new THREE.Mesh(new THREE.BoxGeometry(2.4, w.h, len + 0.6), wallMat);
        seg.position.set(mx, my + w.h * 0.5, mz);
        seg.rotation.y = ang;
        this.scene.add(seg);
        this.addObbCollider(mx, mz, 2.4, len + 0.6, ang);

        // Corner watchtower
        const tower = new THREE.Mesh(new THREE.CylinderGeometry(2.2, 2.5, w.h + 2.2, 6), towerMat);
        tower.position.set(w.x1, this.terrainHeight(w.x1, w.z1) + (w.h + 2.2) * 0.5, w.z1);
        this.scene.add(tower);
        this.addCircleCollider(w.x1, w.z1, 2.45);
      }
    }
  }

  buildBuildings() {
    const timberMat = new THREE.MeshStandardMaterial({ color: 0x4b382a, roughness: 0.9 });
    const floorMat = new THREE.MeshStandardMaterial({ color: 0x6b5640, roughness: 0.92 });
    const windowMat = new THREE.MeshStandardMaterial({ color: 0xf0c97a, emissive: 0x5c3c0e, roughness: 0.4 });

    for (const b of this.city.buildings) {
      const grp = new THREE.Group();
      grp.position.set(b.x, b.y, b.z);
      grp.rotation.y = b.facing;

      const w = b.w;
      const d = b.d;
      const fh = b.fh;
      const wallThick = 0.34;
      const doorW = 1.9;
      const doorH = 2.45;

      const baseMat = new THREE.MeshStandardMaterial({ color: rgb(b.wc), flatShading: true, roughness: 0.88 });
      const upperMat = new THREE.MeshStandardMaterial({ color: rgb(b.uc), flatShading: true, roughness: 0.86 });
      const roofMat = new THREE.MeshStandardMaterial({ color: rgb(b.rc), flatShading: true, roughness: 0.82 });

      // Interior stone/timber ground floor slab
      const floorSlab = new THREE.Mesh(new THREE.BoxGeometry(w - 0.1, 0.14, d - 0.1), floorMat);
      floorSlab.position.y = 0.07;
      grp.add(floorSlab);

      const isRuin = b.kind === 'Historic Ruin';
      const gHeight = isRuin ? fh * 0.65 : fh;

      // Ground floor hollow enterable walls (Back, Left, Right, and Front with open doorway!)
      const backW = new THREE.Mesh(new THREE.BoxGeometry(w, gHeight, wallThick), baseMat);
      backW.position.set(0, gHeight * 0.5, -d * 0.5 + wallThick * 0.5);
      grp.add(backW);

      const leftW = new THREE.Mesh(new THREE.BoxGeometry(wallThick, gHeight, d), baseMat);
      leftW.position.set(-w * 0.5 + wallThick * 0.5, gHeight * 0.5, 0);
      grp.add(leftW);

      const rightW = new THREE.Mesh(new THREE.BoxGeometry(wallThick, gHeight, d), baseMat);
      rightW.position.set(w * 0.5 - wallThick * 0.5, gHeight * 0.5, 0);
      grp.add(rightW);

      // Front wall split around doorway (+Z face)
      const sideW = Math.max(0.4, (w - doorW) * 0.5);
      const frontL = new THREE.Mesh(new THREE.BoxGeometry(sideW, gHeight, wallThick), baseMat);
      frontL.position.set(-w * 0.5 + sideW * 0.5, gHeight * 0.5, d * 0.5 - wallThick * 0.5);
      grp.add(frontL);

      const frontR = new THREE.Mesh(new THREE.BoxGeometry(sideW, gHeight, wallThick), baseMat);
      frontR.position.set(w * 0.5 - sideW * 0.5, gHeight * 0.5, d * 0.5 - wallThick * 0.5);
      grp.add(frontR);

      if (!isRuin && gHeight > doorH) {
        const transH = gHeight - doorH;
        const transom = new THREE.Mesh(new THREE.BoxGeometry(doorW, transH, wallThick), baseMat);
        transom.position.set(0, doorH + transH * 0.5, d * 0.5 - wallThick * 0.5);
        grp.add(transom);

        // Timber doorframe
        const lintel = new THREE.Mesh(new THREE.BoxGeometry(doorW + 0.35, 0.22, wallThick + 0.12), timberMat);
        lintel.position.set(0, doorH, d * 0.5 - wallThick * 0.4);
        grp.add(lintel);
      }

      // Ground ceiling slab (keeps interior cozy & sheltered!)
      if (!isRuin) {
        const ceil = new THREE.Mesh(new THREE.BoxGeometry(w - 0.1, 0.18, d - 0.1), timberMat);
        ceil.position.y = fh;
        grp.add(ceil);
      }

      // Upper floors (Era-layered overhang!)
      let topY = gHeight;
      if (!isRuin && b.floors > 1) {
        const upperH = (b.floors - 1) * fh;
        const overhang = b.rebuilt_era ? 0.45 : 0.2;
        const upperBox = new THREE.Mesh(
          new THREE.BoxGeometry(w + overhang, upperH, d + overhang),
          upperMat
        );
        upperBox.position.y = fh + upperH * 0.5;
        grp.add(upperBox);

        // Warm glowing upper windows on front & sides
        const winGeo = new THREE.BoxGeometry(0.95, 1.15, 0.14);
        for (let fl = 1; fl < b.floors; fl++) {
          const wy = fl * fh + fh * 0.5;
          for (const wx of [-w * 0.28, w * 0.28]) {
            const win = new THREE.Mesh(winGeo, windowMat);
            win.position.set(wx, wy, (d + overhang) * 0.5 + 0.04);
            grp.add(win);
          }
        }
        topY = fh * b.floors;
      }

      // Pitched Roof (or Crenellations for Keep/Guardhouse; open broken top for Ruins)
      if (!isRuin) {
        if (b.kind === 'Keep' || b.kind === 'Guardhouse') {
          const parapet = new THREE.Mesh(new THREE.BoxGeometry(w + 0.5, 0.85, d + 0.5), baseMat);
          parapet.position.y = topY + 0.4;
          grp.add(parapet);
        } else {
          const roofH = Math.min(3.8, Math.max(1.9, Math.min(w, d) * 0.34));
          const roofGeo = new THREE.ConeGeometry(Math.hypot(w, d) * 0.56, roofH, 4);
          roofGeo.rotateY(Math.PI / 4);
          const roof = new THREE.Mesh(roofGeo, roofMat);
          roof.position.y = topY + roofH * 0.5;
          grp.add(roof);
        }
      }

      // Civic signboard / lantern outside notable public buildings
      if (b.kind !== 'Residence' && b.kind !== 'Farmstead') {
        const sign = makeLabelSprite(b.name, 'rgba(15,20,29,0.78)', b.kind === 'Civic Archive' ? '#8cc8f5' : '#f0ca78');
        sign.position.set(0, topY + 2.4, 0);
        grp.add(sign);
      }

      // Register solid OBB colliders for all 5 wall pieces (leaving the 1.9m front doorway open!)
      const bCos = Math.cos(b.facing);
      const bSin = Math.sin(b.facing);
      const addWallPart = (lx, lz, pw, pd) => {
        const wx = b.x + lx * bCos + lz * bSin;
        const wz = b.z - lx * bSin + lz * bCos;
        this.addObbCollider(wx, wz, pw, pd, b.facing);
      };
      addWallPart(0, -d * 0.5 + wallThick * 0.5, w, wallThick);
      addWallPart(-w * 0.5 + wallThick * 0.5, 0, wallThick, d);
      addWallPart(w * 0.5 - wallThick * 0.5, 0, wallThick, d);
      addWallPart(-w * 0.5 + sideW * 0.5, d * 0.5 - wallThick * 0.5, sideW, wallThick);
      addWallPart(w * 0.5 - sideW * 0.5, d * 0.5 - wallThick * 0.5, sideW, wallThick);

      this.scene.add(grp);
      b._group = grp;
    }
  }

  ensureInteriorLoaded(b) {
    if (this.buildingInteriors.has(b.id)) return;
    const ig = new THREE.Group();
    const wood = new THREE.MeshStandardMaterial({ color: 0x6e4c30, flatShading: true });
    const darkWood = new THREE.MeshStandardMaterial({ color: 0x4a3322, flatShading: true });
    const stone = new THREE.MeshStandardMaterial({ color: 0x6c6a66, flatShading: true });
    const cloth = new THREE.MeshStandardMaterial({ color: 0x9c463c, flatShading: true });
    const fire = new THREE.MeshStandardMaterial({ color: 0xffa038, emissive: 0xd95b12 });
    const iron = new THREE.MeshStandardMaterial({ color: 0x3b3f47, metalness: 0.5, roughness: 0.5 });

    for (const p of b.props) {
      let mesh;
      if (p.k === 'table' || p.k === 'counter') {
        mesh = new THREE.Mesh(new THREE.BoxGeometry(p.k === 'counter' ? 2.6 : 1.7, 0.88, 0.95), wood);
        mesh.position.y = 0.44;
      } else if (p.k === 'bed') {
        mesh = new THREE.Group();
        const frame = new THREE.Mesh(new THREE.BoxGeometry(1.15, 0.45, 2.0), darkWood);
        frame.position.y = 0.23;
        const quilt = new THREE.Mesh(new THREE.BoxGeometry(1.05, 0.16, 1.5), cloth);
        quilt.position.set(0, 0.5, 0.15);
        mesh.add(frame, quilt);
      } else if (p.k === 'bookshelf') {
        mesh = new THREE.Mesh(new THREE.BoxGeometry(1.6, 2.1, 0.45), darkWood);
        mesh.position.y = 1.05;
      } else if (p.k === 'hearth') {
        mesh = new THREE.Group();
        const hood = new THREE.Mesh(new THREE.BoxGeometry(1.4, 1.6, 0.75), stone);
        hood.position.y = 0.8;
        const flame = new THREE.Mesh(new THREE.ConeGeometry(0.28, 0.5, 5), fire);
        flame.position.set(0, 0.42, 0.15);
        mesh.add(hood, flame);
      } else if (p.k === 'anvil') {
        mesh = new THREE.Mesh(new THREE.BoxGeometry(0.95, 0.78, 0.48), iron);
        mesh.position.y = 0.39;
      } else if (p.k === 'barrel') {
        mesh = new THREE.Mesh(new THREE.CylinderGeometry(0.34, 0.34, 0.88, 8), wood);
        mesh.position.y = 0.44;
      } else if (p.k === 'lectern') {
        mesh = new THREE.Mesh(new THREE.BoxGeometry(0.75, 1.15, 0.6), darkWood);
        mesh.position.y = 0.58;
      } else {
        mesh = new THREE.Mesh(new THREE.BoxGeometry(0.85, 0.75, 0.85), wood);
        mesh.position.y = 0.38;
      }
      mesh.position.x = p.x;
      mesh.position.z = p.z;
      mesh.rotation.y = p.r;
      ig.add(mesh);
    }
    b._group.add(ig);
    this.buildingInteriors.set(b.id, ig);
  }

  streamNearbyInteriors() {
    const px = this.playerPos.x;
    const pz = this.playerPos.z;
    let inside = null;
    for (const b of this.city.buildings) {
      const dist = Math.hypot(px - b.x, pz - b.z);
      if (dist < 28) {
        this.ensureInteriorLoaded(b);
      } else if (dist > 44 && this.buildingInteriors.has(b.id)) {
        const ig = this.buildingInteriors.get(b.id);
        b._group.remove(ig);
        this.buildingInteriors.delete(b.id);
      }
      // Check if player is physically inside this building's footprint (exact inverse Y rotation)
      const dx = px - b.x;
      const dz = pz - b.z;
      const cos = Math.cos(b.facing);
      const sin = Math.sin(b.facing);
      const lx = dx * cos - dz * sin;
      const lz = dx * sin + dz * cos;
      if (Math.abs(lx) < b.w * 0.48 && Math.abs(lz) < b.d * 0.48) {
        inside = b;
      }
    }
    this.currentBuilding = inside;
  }

  buildMonumentsAndTrees() {
    const stoneMat = new THREE.MeshStandardMaterial({ color: 0xb8b1a3, flatShading: true });
    const goldMat = new THREE.MeshStandardMaterial({ color: 0xd4a853, metalness: 0.4, roughness: 0.4 });
    for (const m of this.city.monuments) {
      const g = new THREE.Group();
      const base = new THREE.Mesh(new THREE.CylinderGeometry(1.6, 2.0, 0.8, 8), stoneMat);
      base.position.y = 0.4;
      const obelisk = new THREE.Mesh(new THREE.CylinderGeometry(0.35, 0.68, 4.4, 6), stoneMat);
      obelisk.position.y = 2.8;
      const cap = new THREE.Mesh(new THREE.OctahedronGeometry(0.42), goldMat);
      cap.position.y = 5.3;
      const label = makeLabelSprite(m.name, 'rgba(18,22,30,0.85)', '#f0ca78');
      label.position.y = 6.3;
      g.add(base, obelisk, cap, label);
      g.position.set(m.x, m.y, m.z);
      this.scene.add(g);
      this.addCircleCollider(m.x, m.z, 2.05);
    }

    const trunkMat = new THREE.MeshStandardMaterial({ color: 0x5c422c, flatShading: true });
    const leafMat = new THREE.MeshStandardMaterial({ color: 0x2e5e32, flatShading: true });
    for (const [x, y, z, s] of this.city.trees) {
      const g = new THREE.Group();
      const trunk = new THREE.Mesh(new THREE.CylinderGeometry(0.2 * s, 0.3 * s, 2.2 * s, 5), trunkMat);
      trunk.position.y = 1.1 * s;
      const crown = new THREE.Mesh(new THREE.ConeGeometry(1.55 * s, 4.2 * s, 6), leafMat);
      crown.position.y = 3.6 * s;
      g.add(trunk, crown);
      g.position.set(x, y, z);
      this.scene.add(g);
      this.addCircleCollider(x, z, 0.35 * s);
    }
  }

  createCharacterMesh(cloakColor, labelText = null) {
    const g = new THREE.Group();
    const cloak = new THREE.Mesh(
      new THREE.CylinderGeometry(0.24, 0.36, 1.18, 7),
      new THREE.MeshStandardMaterial({ color: cloakColor, flatShading: true })
    );
    cloak.position.y = 0.64;
    const head = new THREE.Mesh(
      new THREE.SphereGeometry(0.22, 8, 7),
      new THREE.MeshStandardMaterial({ color: 0xe6c4a4, flatShading: true })
    );
    head.position.y = 1.44;
    g.add(cloak, head);
    if (labelText) {
      const sp = makeLabelSprite(labelText, 'rgba(14,19,28,0.85)', '#9cd3ff');
      sp.position.y = 2.2;
      g.add(sp);
    }
    return g;
  }

  buildLocalPlayerAvatar() {
    this.playerMesh = this.createCharacterMesh(0xe0b352);
    this.playerMesh.position.copy(this.playerPos);
    this.scene.add(this.playerMesh);
  }

  applyLiveTick(msg, localClientId) {
    this.minuteOfDay = msg.minute_of_day ?? this.minuteOfDay;
    this.updateSkyForTime(this.minuteOfDay);

    // Sync all living NPCs
    for (const row of msg.npcs || []) {
      const [id, x, y, z, yaw, r, g, b, name, profession, activity] = row;
      let entry = this.npcMap.get(id);
      if (!entry) {
        const mesh = this.createCharacterMesh(new THREE.Color(r / 255, g / 255, b / 255));
        mesh.position.set(x, y, z);
        this.scene.add(mesh);
        entry = {
          group: mesh,
          curPos: new THREE.Vector3(x, y, z),
          targetPos: new THREE.Vector3(x, y, z),
          yaw,
          meta: { id, name, profession, activity },
        };
        this.npcMap.set(id, entry);
      } else {
        entry.targetPos.set(x, y, z);
        entry.yaw = yaw;
        entry.meta.activity = activity;
      }
    }

    // Sync other connected multiplayer players
    const seenPlayers = new Set();
    for (const p of msg.players || []) {
      if (p.id === localClientId) continue;
      seenPlayers.add(p.id);
      let entry = this.remotePlayers.get(p.id);
      if (!entry) {
        const mesh = this.createCharacterMesh(rgb(p.color), p.name);
        mesh.position.set(p.x, p.y, p.z);
        this.scene.add(mesh);
        entry = {
          group: mesh,
          curPos: new THREE.Vector3(p.x, p.y, p.z),
          targetPos: new THREE.Vector3(p.x, p.y, p.z),
          yaw: p.yaw,
        };
        this.remotePlayers.set(p.id, entry);
      } else {
        entry.targetPos.set(p.x, p.y, p.z);
        entry.yaw = p.yaw;
      }
    }
    for (const [pid, entry] of this.remotePlayers.entries()) {
      if (!seenPlayers.has(pid)) {
        this.scene.remove(entry.group);
        this.remotePlayers.delete(pid);
      }
    }
  }

  updateSkyForTime(min) {
    const h = (min % 1440) / 60;
    const sunAngle = ((h - 6) / 12) * Math.PI; // 0 at 6am, PI/2 at noon, PI at 6pm
    const dayFactor = Math.max(0, Math.sin(sunAngle));
    this.sunLight.position.set(Math.cos(sunAngle) * 120, Math.max(12, Math.sin(sunAngle) * 130), 65);
    this.sunLight.intensity = 0.25 + dayFactor * 1.25;
    this.hemiLight.intensity = 0.34 + dayFactor * 0.5;

    const nightSky = new THREE.Color(0x0d1526);
    const duskSky = new THREE.Color(0xc97b54);
    const daySky = new THREE.Color(0x88b4d8);
    let sky;
    if (dayFactor < 0.05) {
      sky = nightSky;
    } else if (dayFactor < 0.32) {
      sky = nightSky.clone().lerp(duskSky, (dayFactor - 0.05) / 0.27);
    } else {
      sky = duskSky.clone().lerp(daySky, Math.min(1, (dayFactor - 0.32) / 0.4));
    }
    this.scene.background = sky;
    this.scene.fog.color.copy(sky);
  }

  bindInputs() {
    const dom = this.renderer.domElement;
    this._onKeyDown = (e) => {
      if (document.activeElement && ['INPUT', 'TEXTAREA'].includes(document.activeElement.tagName)) return;
      const k = e.code;
      this.keys.add(k);
      if (k === 'KeyV') {
        this.firstPerson = !this.firstPerson;
        this.playerMesh.visible = !this.firstPerson;
        if (this.hooks.onToast) this.hooks.onToast(this.firstPerson ? 'Camera: First-Person' : 'Camera: Third-Person');
      } else if (k === 'KeyE') {
        this.triggerNearestInteract();
      } else if (k === 'KeyJ' && this.hooks.onToggleArchive) {
        this.hooks.onToggleArchive();
      }
    };
    this._onKeyUp = (e) => this.keys.delete(e.code);
    this._onMouseDown = (e) => {
      this.dragging = true;
      this.lastMouse = { x: e.clientX, y: e.clientY };
    };
    this._onMouseMove = (e) => {
      if (!this.dragging) return;
      const dx = e.clientX - this.lastMouse.x;
      const dy = e.clientY - this.lastMouse.y;
      this.lastMouse = { x: e.clientX, y: e.clientY };
      this.playerYaw -= dx * 0.0055;
      this.camPitch = Math.max(-0.55, Math.min(1.05, this.camPitch + dy * 0.005));
    };
    this._onMouseUp = () => { this.dragging = false; };

    window.addEventListener('keydown', this._onKeyDown);
    window.addEventListener('keyup', this._onKeyUp);
    dom.addEventListener('mousedown', this._onMouseDown);
    window.addEventListener('mousemove', this._onMouseMove);
    window.addEventListener('mouseup', this._onMouseUp);
  }

  findNearestInteract() {
    let best = null;
    let bestD = 5.5;
    for (const entry of this.npcMap.values()) {
      const d = entry.curPos.distanceTo(this.playerPos);
      if (d < bestD) {
        bestD = d;
        best = { kind: 'npc', data: entry.meta, dist: d };
      }
    }
    for (const m of this.city.monuments) {
      const d = Math.hypot(m.x - this.playerPos.x, m.z - this.playerPos.z);
      if (d < 5.2 && d < bestD) {
        bestD = d;
        best = { kind: 'monument', data: m, dist: d };
      }
    }
    if (!best && this.currentBuilding && this.currentBuilding.kind === 'Civic Archive') {
      best = { kind: 'archive', data: this.currentBuilding, dist: 0 };
    }
    this.nearestInteract = best;
    return best;
  }

  triggerNearestInteract() {
    const target = this.findNearestInteract();
    if (!target) {
      if (this.hooks.onToast) this.hooks.onToast('Move closer to a citizen, monument, or the Grand Archive.');
      return;
    }
    if (target.kind === 'npc' && this.hooks.onTalkNpc) {
      this.hooks.onTalkNpc(target.data.id);
    } else if (target.kind === 'monument' && this.hooks.onInspectMonument) {
      this.hooks.onInspectMonument(target.data);
    } else if (target.kind === 'archive' && this.hooks.onToggleArchive) {
      this.hooks.onToggleArchive('books');
    }
  }

  teleportTo(x, z) {
    const res = this.resolveCollisions(x, z, 0.42);
    this.playerPos.set(res.x, this.walkableHeight(res.x, res.z), res.z);
    this.playerMesh.position.copy(this.playerPos);
    if (this.hooks.onPlayerMove) {
      this.hooks.onPlayerMove(this.playerPos.x, this.playerPos.y, this.playerPos.z, this.playerYaw);
    }
  }

  resize(w, h) {
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
  }

  update(dt) {
    // WASD movement relative to yaw
    let fwd = 0, strafe = 0;
    if (this.keys.has('KeyW') || this.keys.has('ArrowUp')) fwd += 1;
    if (this.keys.has('KeyS') || this.keys.has('ArrowDown')) fwd -= 1;
    if (this.keys.has('KeyA') || this.keys.has('ArrowLeft')) strafe += 1;
    if (this.keys.has('KeyD') || this.keys.has('ArrowRight')) strafe -= 1;

    if (this.keys.has('KeyQ')) this.playerYaw += dt * 1.9;
    if (this.keys.has('KeyR')) this.playerYaw -= dt * 1.9;

    if (fwd !== 0 || strafe !== 0) {
      const speed = (this.keys.has('ShiftLeft') || this.keys.has('ShiftRight')) ? 13.5 : 7.5;
      const len = Math.hypot(fwd, strafe);
      const nf = fwd / len;
      const ns = strafe / len;
      const sin = Math.sin(this.playerYaw);
      const cos = Math.cos(this.playerYaw);
      const dx = (sin * nf + cos * ns) * speed * dt;
      const dz = (cos * nf - sin * ns) * speed * dt;
      const res = this.resolveCollisions(this.playerPos.x + dx, this.playerPos.z + dz, 0.42);
      this.playerPos.x = res.x;
      this.playerPos.z = res.z;
    }
    this.playerPos.y = this.walkableHeight(this.playerPos.x, this.playerPos.z);

    this.playerMesh.position.copy(this.playerPos);
    this.playerMesh.rotation.y = this.playerYaw;

    // Send position updates to server ~10Hz
    const now = performance.now();
    if (now - this.lastMoveSent > 100 && this.hooks.onPlayerMove) {
      this.lastMoveSent = now;
      this.hooks.onPlayerMove(this.playerPos.x, this.playerPos.y, this.playerPos.z, this.playerYaw);
    }

    // Smoothly interpolate all NPCs & remote players
    const lerpK = Math.min(1, dt * 6.5);
    const tSec = now * 0.008;
    for (const entry of this.npcMap.values()) {
      const moved = entry.curPos.distanceToSquared(entry.targetPos) > 0.01;
      entry.curPos.lerp(entry.targetPos, lerpK);
      const bob = moved ? Math.abs(Math.sin(tSec + entry.meta.id)) * 0.08 : 0;
      entry.group.position.set(entry.curPos.x, entry.curPos.y + bob, entry.curPos.z);
      entry.group.rotation.y = entry.yaw;
    }
    for (const entry of this.remotePlayers.values()) {
      entry.curPos.lerp(entry.targetPos, lerpK);
      entry.group.position.copy(entry.curPos);
      entry.group.rotation.y = entry.yaw;
    }

    // Proximity-stream interiors & update contextual HUD prompt
    this.streamNearbyInteriors();
    const near = this.findNearestInteract();
    if (this.hooks.onContextUpdate) {
      this.hooks.onContextUpdate({
        building: this.currentBuilding,
        nearest: near,
        firstPerson: this.firstPerson,
      });
    }

    // Update camera (Toggleable Third-Person / First-Person)
    const sin = Math.sin(this.playerYaw);
    const cos = Math.cos(this.playerYaw);
    if (this.firstPerson) {
      this.camera.position.set(this.playerPos.x, this.playerPos.y + 1.62, this.playerPos.z);
      this.camera.lookAt(
        this.playerPos.x + sin * 8,
        this.playerPos.y + 1.62 - Math.sin(this.camPitch) * 6,
        this.playerPos.z + cos * 8
      );
    } else {
      const camDist = this.currentBuilding ? 3.1 : 7.4;
      const camH = this.currentBuilding ? 2.1 : (2.4 + Math.sin(this.camPitch) * 4.5);
      const horiz = Math.cos(this.camPitch) * camDist;
      let cx = this.playerPos.x - sin * horiz;
      let cz = this.playerPos.z - cos * horiz;
      // Pull third-person camera clear of walls if needed
      const camRes = this.resolveCollisions(cx, cz, 0.35);
      cx = camRes.x;
      cz = camRes.z;
      const groundAtCam = this.terrainHeight(cx, cz);
      this.camera.position.set(
        cx,
        Math.max(groundAtCam + 0.6, this.playerPos.y + Math.max(1.2, camH)),
        cz
      );
      this.camera.lookAt(this.playerPos.x, this.playerPos.y + 1.45, this.playerPos.z);
    }
  }

  render() {
    this.renderer.render(this.scene, this.camera);
  }

  dispose() {
    const dom = this.renderer.domElement;
    window.removeEventListener('keydown', this._onKeyDown);
    window.removeEventListener('keyup', this._onKeyUp);
    dom.removeEventListener('mousedown', this._onMouseDown);
    window.removeEventListener('mousemove', this._onMouseMove);
    window.removeEventListener('mouseup', this._onMouseUp);
  }
}
