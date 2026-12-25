import * as THREE from '/vendor/three.module.min.js';
import { buildPropMesh } from '/js/views/interior_props.js';
import { getCityTextures, scaleBoxUVs, scalePlaneUVs } from '/js/views/textures.js';
import { createCharacterMesh } from '/js/views/character_mesh.js';
import { buildBuildingSignage, buildSignpostMesh, buildHomeInnLantern } from '/js/views/signage.js';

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
    this.tex = getCityTextures();
    for (const pair of Object.values(this.tex)) {
      if (pair?.map) pair.map.userData = { shared: true };
      if (pair?.bumpMap) pair.bumpMap.userData = { shared: true };
    }
    this._interiorMats = {
      plankMat: new THREE.MeshStandardMaterial({
        color: 0xa48058,
        map: this.tex.floorPlanks.map,
        bumpMap: this.tex.floorPlanks.bumpMap,
        bumpScale: 0.035,
        roughness: 0.88,
      }),
      timberMat: new THREE.MeshStandardMaterial({
        color: 0x5c4028,
        map: this.tex.woodWall.map,
        bumpMap: this.tex.woodWall.bumpMap,
        bumpScale: 0.035,
        roughness: 0.88,
      }),
      plasterMat: new THREE.MeshStandardMaterial({
        color: 0xd8cdb8,
        map: this.tex.halfTimber.map,
        bumpMap: this.tex.halfTimber.bumpMap,
        bumpScale: 0.03,
        roughness: 0.9,
      }),
      iDoorMat: new THREE.MeshStandardMaterial({
        color: 0x7a5030,
        map: this.tex.doorPlanks.map,
        bumpMap: this.tex.doorPlanks.bumpMap,
        bumpScale: 0.035,
        roughness: 0.85,
      }),
      brassMat: new THREE.MeshStandardMaterial({ color: 0xd9ad50, metalness: 0.6, roughness: 0.35 }),
    };
    for (const m of Object.values(this._interiorMats)) m.userData = { shared: true };
    this.interiorLoads = 0;
    this.interiorUnloads = 0;

    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color(0x88b4d8);
    this.scene.fog = new THREE.FogExp2(0x88b4d8, 0.0042);

    this.camera = new THREE.PerspectiveCamera(58, window.innerWidth / window.innerHeight, 0.15, 420);

    // Player physical state (spawn at North Gate as an arriving traveler!)
    this.playerPos = new THREE.Vector3(cityData.spawn[0], cityData.spawn[1], cityData.spawn[2]);
    this.playerYaw = 0; // Facing South (+Z) straight into the North Gate & Plaza
    this.camPitch = 0.24;
    this.firstPerson = false;
    this.sneaking = false;
    this.keys = new Set();
    this.dragging = false;
    this.lastMouse = { x: 0, y: 0 };
    this.lastMoveSent = 0;

    // Live entities & physics colliders
    this.npcMap = new Map();            // citizen_id -> { group, leftArm, rightArm, targetPos, curPos, yaw, meta }
    this.remotePlayers = new Map();     // player_id -> { group, targetPos, curPos }
    this.clueMeshes = new Map();        // clue_id -> { group, meta }
    this.buildingInteriors = new Map(); // building_id -> THREE.Group (door-gated!)
    this.interiorColliders = new Map(); // building_id -> Array<OBB> (active while interior loaded!)
    this.doorColliders = new Map();     // building_id -> OBB (active while door closed!)
    this.buildingById = new Map();
    this.obbColliders = [];             // { cx, cz, hx, hz, cos, sin, br }
    this.circleColliders = [];          // { cx, cz, r }
    this.currentBuilding = null;
    this.playerFloor = 0;
    this.onStaircase = false;
    this._smoothCamDist = 7.4;
    this.nearestInteract = null;
    this.minuteOfDay = 540;

    this.setupLighting();
    this.buildTerrainAndRiver();
    this.buildRoadsAndWalls();
    this.buildBuildings();
    this.buildMonumentsAndTrees();
    this.buildStreetFixtures();
    this.buildSignposts();
    this.homeInnId = null;
    this.homeLanternMesh = null;
    this.buildLocalPlayerAvatar();
    this.bindInputs();

    // Ensure initial spawn is collision-free and seated on walkable ground
    const resolved = this.resolveCollisions(this.playerPos.x, this.playerPos.z, 0.42);
    this.playerPos.set(resolved.x, this.walkableHeight(resolved.x, resolved.z), resolved.z);
    this.playerMesh.position.copy(this.playerPos);
  }

  makeObb(cx, cz, width, depth, rotY, floor = -1) {
    const hx = width * 0.5;
    const hz = depth * 0.5;
    return {
      cx,
      cz,
      hx,
      hz,
      cos: Math.cos(rotY),
      sin: Math.sin(rotY),
      br: Math.hypot(hx, hz) + 0.8,
      floor, // -1 = all floors (exterior wall/prop), 0/1/2 = specific interior story
    };
  }

  addObbCollider(cx, cz, width, depth, rotY) {
    this.obbColliders.push(this.makeObb(cx, cz, width, depth, rotY, -1));
  }

  addCircleCollider(cx, cz, r) {
    this.circleColliders.push({ cx, cz, r });
  }

  findBuildingAt(x, z) {
    for (const b of this.city.buildings) {
      const dx = x - b.x;
      const dz = z - b.z;
      if (Math.abs(dx) > b.w && Math.abs(dz) > b.d) continue;
      const cos = Math.cos(b.facing);
      const sin = Math.sin(b.facing);
      const lx = dx * cos - dz * sin;
      const lz = dx * sin + dz * cos;
      if (Math.abs(lx) < b.w * 0.48 && Math.abs(lz) < b.d * 0.48) {
        return { b, lx, lz };
      }
    }
    return null;
  }

  walkableHeight(x, z, curY = this.playerPos.y) {
    const hit = this.findBuildingAt(x, z);
    if (hit) {
      const { b, lx, lz } = hit;
      const base0 = b.y + 0.14;
      const relY = curY - base0;
      const stairs = b.stairs || [];
      for (const st of stairs) {
        if (
          Math.abs(lx - st.x) <= st.w * 0.58
          && lz >= st.zt - 0.28
          && lz <= st.zb + 0.28
          && relY >= st.from * b.fh - 0.9
          && relY <= (st.from + 1) * b.fh + 0.9
        ) {
          const span = Math.max(0.5, st.zb - st.zt);
          const t = Math.max(0, Math.min(1, (st.zb - lz) / span));
          this.onStaircase = true;
          this.playerFloor = Math.round(st.from + t);
          return base0 + (st.from + t) * b.fh;
        }
      }
      this.onStaircase = false;
      let fl = Math.max(0, Math.min((b.floors || 1) - 1, Math.round(relY / b.fh)));
      // Safety: if standing over an open mezzanine atrium hole on Floor 1, settle gently to ground floor
      if (fl === 1 && b.upper_layout === 'mezzanine') {
        const galW = 3.1;
        if (Math.abs(lx) < b.w * 0.5 - galW && Math.abs(lz) < b.d * 0.5 - galW) {
          fl = 0;
        }
      }
      this.playerFloor = fl;
      return base0 + fl * b.fh;
    }

    this.onStaircase = false;
    this.playerFloor = 0;

    // Stone bridge deck across river on South Avenue
    if (this.city.has_river && Math.abs(x) <= 4.7) {
      const dist = Math.abs(z - this.city.river_z_offset);
      if (dist <= 13.0) {
        const ramp = dist > 10.5 ? (13.0 - dist) / 2.5 : 1.0;
        const base = this.terrainHeight(x, z);
        return Math.max(base, base + (0.76 - base) * ramp);
      }
    }
    return this.terrainHeight(x, z);
  }

  resolveSingleObb(px, pz, b, radius) {
    const dx = px - b.cx;
    const dz = pz - b.cz;
    if (Math.abs(dx) > b.br || Math.abs(dz) > b.br) return null;

    // World -> Box local (inverse of Three.js Y rotation)
    const lx = dx * b.cos - dz * b.sin;
    const lz = dx * b.sin + dz * b.cos;

    const clx = Math.max(-b.hx, Math.min(b.hx, lx));
    const clz = Math.max(-b.hz, Math.min(b.hz, lz));
    const dlx = lx - clx;
    const dlz = lz - clz;
    const d2 = dlx * dlx + dlz * dlz;
    if (d2 >= radius * radius) return null;

    let pushLx = 0, pushLz = 0;
    if (d2 > 1e-8) {
      const dist = Math.sqrt(d2);
      const pen = radius - dist;
      pushLx = (dlx / dist) * pen;
      pushLz = (dlz / dist) * pen;
    } else {
      const penX = b.hx - Math.abs(lx) + radius;
      const penZ = b.hz - Math.abs(lz) + radius;
      if (penX < penZ) pushLx = lx >= 0 ? penX : -penX;
      else pushLz = lz >= 0 ? penZ : -penZ;
    }
    return {
      x: px + pushLx * b.cos + pushLz * b.sin,
      z: pz - pushLx * b.sin + pushLz * b.cos,
    };
  }

  resolveCollisions(x, z, radius = 0.42, includeInteriors = true, curY = this.playerPos.y) {
    let px = Math.max(-250, Math.min(250, x));
    let pz = Math.max(-250, Math.min(250, z));

    const inHit = this.findBuildingAt(px, pz);
    const curFloor = inHit
      ? Math.max(0, Math.min((inHit.b.floors || 1) - 1, Math.round((curY - (inHit.b.y + 0.14)) / inHit.b.fh)))
      : 0;
    // Remember if we started this frame walking on an upper story inside a building so we strictly contain within exterior walls!
    const walkingStep = Math.hypot(px - this.playerPos.x, pz - this.playerPos.z) < 4.5;
    const prevHit = walkingStep ? this.findBuildingAt(this.playerPos.x, this.playerPos.z) : null;
    const lockInsideUpper = (prevHit && this.playerFloor >= 1) ? prevHit.b : (inHit && curFloor >= 1 ? inHit.b : null);

    for (let iter = 0; iter < 3; iter++) {
      for (const b of this.obbColliders) {
        const hit = this.resolveSingleObb(px, pz, b, radius);
        if (hit) { px = hit.x; pz = hit.z; }
      }

      // Closed exterior doors block entry on Floor 0 until opened!
      if (curFloor === 0) {
        for (const [bid, obb] of this.doorColliders.entries()) {
          const bldg = this.buildingById.get(bid);
          if (bldg && !bldg._doorOpen) {
            const hit = this.resolveSingleObb(px, pz, obb, radius);
            if (hit) { px = hit.x; pz = hit.z; }
          }
        }
      }

      // Floor-aware active interior colliders (furniture, partition walls, railings, closed interior doors!)
      if (includeInteriors) {
        for (const [bid, list] of this.interiorColliders.entries()) {
          const bldg = this.buildingById.get(bid);
          for (const obb of list) {
            if (obb.floor >= 0 && obb.floor !== curFloor) continue;
            const hit = this.resolveSingleObb(px, pz, obb, radius);
            if (hit) { px = hit.x; pz = hit.z; }
          }
          if (bldg && bldg._interiorDoors) {
            for (const idr of bldg._interiorDoors) {
              if (!idr.open && idr.floor === curFloor) {
                const hit = this.resolveSingleObb(px, pz, idr.obb, radius);
                if (hit) { px = hit.x; pz = hit.z; }
              }
            }
          }
        }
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
        const rz = this.city.river_z_offset + Math.sin(px * 0.018) * 14.0;
        const dz = pz - rz;
        if (Math.abs(dz) < 9.2) {
          pz = rz + (dz >= 0 ? 9.2 : -9.2);
        }
      }

      // Upper-story exterior containment: never allow passing through upper-floor exterior walls (e.g. above ground doorway)!
      if (lockInsideUpper) {
        const b = lockInsideUpper;
        const dx = px - b.x;
        const dz = pz - b.z;
        const bCos = Math.cos(b.facing);
        const bSin = Math.sin(b.facing);
        const maxLx = Math.max(0.5, b.w * 0.5 - 0.36 - radius);
        const maxLz = Math.max(0.5, b.d * 0.5 - 0.36 - radius);
        const lx = Math.max(-maxLx, Math.min(maxLx, dx * bCos - dz * bSin));
        const lz = Math.max(-maxLz, Math.min(maxLz, dx * bSin + dz * bCos));
        px = b.x + lx * bCos + lz * bSin;
        pz = b.z - lx * bSin + lz * bCos;
      }
    }
    return { x: Math.max(-250, Math.min(250, px)), z: Math.max(-250, Math.min(250, pz)) };
  }

  terrainHeight(x, z) {
    if (this.city.has_river) {
      const rz = this.city.river_z_offset + Math.sin(x * 0.018) * 14.0;
      const dist = Math.abs(z - rz);
      if (dist < 11.0) {
        const t = Math.min(1, dist / 11.0);
        return -1.6 * (1 - t * t);
      }
    }
    const r = Math.hypot(x, z);
    const core = r < 58 ? 1.4 * Math.pow(1 - r / 58, 2) : 0;
    const outer = r > 175 ? Math.min(1, (r - 175) / 80) * 3.5 * (Math.sin(x * 0.022) * Math.cos(z * 0.022) + 0.5) : 0;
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
    const segs = 104;
    const size = 560;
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
      } else if (r < 110) {
        c = [0.46, 0.44, 0.37]; // compacted cobble/earth inside walls
      } else if (r < 185) {
        c = [0.39, 0.46, 0.29]; // outer ward greens
      }
      cols[i * 3] = c[0];
      cols[i * 3 + 1] = c[1];
      cols[i * 3 + 2] = c[2];
    }
    geo.setAttribute('color', new THREE.BufferAttribute(cols, 3));
    scalePlaneUVs(geo, 52, 52);
    geo.computeVertexNormals();
    const ground = new THREE.Mesh(
      geo,
      new THREE.MeshStandardMaterial({
        vertexColors: true,
        map: this.tex.meadowGround.map,
        bumpMap: this.tex.meadowGround.bumpMap,
        bumpScale: 0.05,
        roughness: 0.94,
      })
    );
    this.scene.add(ground);

    // River water ribbon & South Avenue Stone Bridge
    if (this.city.has_river) {
      const waterGeo = new THREE.PlaneGeometry(560, 26, 56, 2);
      waterGeo.rotateX(-Math.PI / 2);
      const wp = waterGeo.attributes.position;
      for (let i = 0; i < wp.count; i++) {
        const x = wp.getX(i);
        const zOff = wp.getZ(i);
        const rz = this.city.river_z_offset + Math.sin(x * 0.018) * 14.0;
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
      const bridgeGeo = scaleBoxUVs(new THREE.BoxGeometry(9.4, 0.7, 25), 9.4, 0.7, 25, 3.2);
      const bridge = new THREE.Mesh(
        bridgeGeo,
        new THREE.MeshStandardMaterial({
          color: 0xa8a296,
          map: this.tex.rampartStone.map,
          bumpMap: this.tex.rampartStone.bumpMap,
          bumpScale: 0.06,
          roughness: 0.9,
        })
      );
      bridge.position.set(0, 0.4, bz);
      this.scene.add(bridge);
    }

    // Central cobblestone plaza (terrain-conforming disc so its rim hugs the core hill!)
    const plazaGeo = new THREE.PlaneGeometry(40, 40, 16, 16);
    plazaGeo.rotateX(-Math.PI / 2);
    const pp = plazaGeo.attributes.position;
    for (let i = 0; i < pp.count; i++) {
      const vx = pp.getX(i);
      const vz = pp.getZ(i);
      const r = Math.hypot(vx, vz);
      if (r > 20) {
        pp.setX(i, (vx / r) * 20);
        pp.setZ(i, (vz / r) * 20);
      }
      pp.setY(i, this.terrainHeight(pp.getX(i), pp.getZ(i)) + 0.06);
    }
    scalePlaneUVs(plazaGeo, 11.5, 11.5);
    plazaGeo.computeVertexNormals();
    const plaza = new THREE.Mesh(
      plazaGeo,
      new THREE.MeshStandardMaterial({
        color: 0xb8b0a2,
        map: this.tex.cobblestone.map,
        bumpMap: this.tex.cobblestone.bumpMap,
        bumpScale: 0.06,
        roughness: 0.9,
      })
    );
    this.scene.add(plaza);
  }

  buildTerrainRibbonRoad(r, mat, yLift = 0.07, curbMat = null) {
    const dx = r.x2 - r.x1;
    const dz = r.z2 - r.z1;
    const len = Math.hypot(dx, dz);
    if (len < 0.5) return;
    const steps = Math.max(4, Math.ceil(len / 3.5));
    const px = -dz / len;
    const pz = dx / len;
    const hw = r.w * 0.5;
    const tileLen = 3.2;

    const sampleY = (sx, sz, lift) => {
      if (this.city.has_river && Math.abs(sx) <= 4.7 && Math.abs(sz - this.city.river_z_offset) <= 13.0) {
        return Math.max(this.terrainHeight(sx, sz), 0.78);
      }
      return this.terrainHeight(sx, sz) + lift;
    };

    const verts = [];
    const uvs = [];
    const indices = [];
    for (let i = 0; i <= steps; i++) {
      const t = i / steps;
      const cx = r.x1 + dx * t;
      const cz = r.z1 + dz * t;
      const lx = cx - px * hw, lz = cz - pz * hw;
      const rx = cx + px * hw, rz = cz + pz * hw;
      verts.push(lx, sampleY(lx, lz, yLift), lz);
      verts.push(rx, sampleY(rx, rz, yLift), rz);
      const vCoord = (t * len) / tileLen;
      uvs.push(0, vCoord, r.w / tileLen, vCoord);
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
    geo.setAttribute('uv', new THREE.Float32BufferAttribute(uvs, 2));
    geo.setIndex(indices);
    geo.computeVertexNormals();
    const mesh = new THREE.Mesh(geo, mat);
    this.scene.add(mesh);

    // Dressed raised stone curb ribbons flanking Grand Paved Boulevards
    if (curbMat) {
      const curbW = 0.36;
      for (const side of [-1, 1]) {
        const cVerts = [];
        const cUvs = [];
        const cIdx = [];
        for (let i = 0; i <= steps; i++) {
          const t = i / steps;
          const cx = r.x1 + dx * t;
          const cz = r.z1 + dz * t;
          const innerOff = side * (hw - 0.04);
          const outerOff = side * (hw + curbW);
          const ix = cx + px * innerOff, iz = cz + pz * innerOff;
          const ox = cx + px * outerOff, oz = cz + pz * outerOff;
          // Dip curbs flush across central plaza disc & river bridge
          const inPlaza = Math.hypot(cx, cz) < 16.5;
          const lift = inPlaza ? yLift - 0.03 : yLift + 0.055;
          cVerts.push(ix, sampleY(ix, iz, lift), iz);
          cVerts.push(ox, sampleY(ox, oz, lift), oz);
          cUvs.push(0, (t * len) / 2.2, 0.25, (t * len) / 2.2);
          if (i < steps) {
            const a = i * 2, b = a + 1, c = a + 2, d = a + 3;
            if (side > 0) cIdx.push(a, b, c, b, d, c);
            else cIdx.push(a, c, b, b, c, d);
          }
        }
        const cGeo = new THREE.BufferGeometry();
        cGeo.setAttribute('position', new THREE.Float32BufferAttribute(cVerts, 3));
        cGeo.setAttribute('uv', new THREE.Float32BufferAttribute(cUvs, 2));
        cGeo.setIndex(cIdx);
        cGeo.computeVertexNormals();
        this.scene.add(new THREE.Mesh(cGeo, curbMat));
      }
    }
  }

  buildRoadsAndWalls() {
    // 4 visually distinct road surfaces!
    const boulevardMat = new THREE.MeshStandardMaterial({
      color: 0x9b958b,
      map: this.tex.cobblestone.map,
      bumpMap: this.tex.cobblestone.bumpMap,
      bumpScale: 0.065,
      roughness: 0.88,
      side: THREE.DoubleSide,
    });
    const curbMat = new THREE.MeshStandardMaterial({
      color: 0xc2bbb0,
      map: this.tex.ashlarStone.map,
      bumpMap: this.tex.ashlarStone.bumpMap,
      bumpScale: 0.05,
      roughness: 0.86,
      side: THREE.DoubleSide,
    });
    const wardLaneMat = new THREE.MeshStandardMaterial({
      color: 0xc8bfa8,
      map: this.tex.wardFlagstone.map,
      bumpMap: this.tex.wardFlagstone.bumpMap,
      bumpScale: 0.055,
      roughness: 0.9,
      side: THREE.DoubleSide,
    });
    const dirtMat = new THREE.MeshStandardMaterial({
      color: 0xa69274,
      map: this.tex.dirtRoad.map,
      bumpMap: this.tex.dirtRoad.bumpMap,
      bumpScale: 0.05,
      roughness: 0.95,
      side: THREE.DoubleSide,
    });
    const oldScarMat = new THREE.MeshStandardMaterial({
      color: 0xa2a88a,
      map: this.tex.oldScarCobble.map,
      bumpMap: this.tex.oldScarCobble.bumpMap,
      bumpScale: 0.045,
      roughness: 0.96,
      side: THREE.DoubleSide,
    });

    for (const r of this.city.roads) {
      const surf = r.surface || (r.paved ? 'boulevard' : 'dirt_track');
      if (surf === 'boulevard') {
        this.buildTerrainRibbonRoad(r, boulevardMat, 0.08, curbMat);
      } else if (surf === 'ward_lane') {
        this.buildTerrainRibbonRoad(r, wardLaneMat, 0.068, null);
      } else if (surf === 'old_scar') {
        this.buildTerrainRibbonRoad(r, oldScarMat, 0.045, null);
      } else {
        this.buildTerrainRibbonRoad(r, dirtMat, 0.056, null);
      }
    }

    // Terrain-conforming cobblestone Ward Squares around neighborhood wells & courtyards
    for (const sq of this.city.squares || []) {
      const sqGeo = new THREE.PlaneGeometry(sq.r * 2, sq.r * 2, 10, 10);
      sqGeo.rotateX(-Math.PI / 2);
      const sp = sqGeo.attributes.position;
      for (let i = 0; i < sp.count; i++) {
        const vx = sp.getX(i);
        const vz = sp.getZ(i);
        const rad = Math.hypot(vx, vz);
        if (rad > sq.r) {
          sp.setX(i, (vx / rad) * sq.r);
          sp.setZ(i, (vz / rad) * sq.r);
        }
        const wx = sq.x + sp.getX(i);
        const wz = sq.z + sp.getZ(i);
        sp.setY(i, this.terrainHeight(wx, wz) + 0.064);
      }
      scalePlaneUVs(sqGeo, sq.r * 0.58, sq.r * 0.58);
      sqGeo.computeVertexNormals();
      const sqMesh = new THREE.Mesh(sqGeo, wardLaneMat);
      sqMesh.position.set(sq.x, 0, sq.z);
      this.scene.add(sqMesh);
    }

    const wallMat = new THREE.MeshStandardMaterial({
      color: 0xa6a096,
      map: this.tex.rampartStone.map,
      bumpMap: this.tex.rampartStone.bumpMap,
      bumpScale: 0.07,
      roughness: 0.9,
    });
    const towerMat = new THREE.MeshStandardMaterial({
      color: 0x948f86,
      map: this.tex.rampartStone.map,
      bumpMap: this.tex.rampartStone.bumpMap,
      bumpScale: 0.075,
      roughness: 0.9,
    });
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
          const segGeo = scaleBoxUVs(new THREE.BoxGeometry(2.4, w.h, leftLen), 2.4, w.h, leftLen, 3.4);
          const seg = new THREE.Mesh(segGeo, wallMat);
          seg.position.set(sx, my + w.h * 0.5, sz);
          seg.rotation.y = ang;
          this.scene.add(seg);
          this.addObbCollider(sx, sz, 2.4, leftLen, ang);

          const pOff = side * 5.6;
          const px = mx + Math.sin(ang) * pOff;
          const pz = mz + Math.cos(ang) * pOff;
          const pilGeo = scaleBoxUVs(new THREE.BoxGeometry(3.4, w.h + 2.4, 3.4), 3.4, w.h + 2.4, 3.4, 3.4);
          const pillar = new THREE.Mesh(pilGeo, towerMat);
          pillar.position.set(px, my + (w.h + 2.4) * 0.5, pz);
          pillar.rotation.y = ang;
          this.scene.add(pillar);
          this.addObbCollider(px, pz, 3.4, 3.4, ang);
        }
        const linGeo = scaleBoxUVs(new THREE.BoxGeometry(2.6, 1.8, 12.2), 2.6, 1.8, 12.2, 3.4);
        const lintel = new THREE.Mesh(linGeo, towerMat);
        lintel.position.set(mx, my + w.h + 0.6, mz);
        lintel.rotation.y = ang;
        this.scene.add(lintel);
      } else {
        const segGeo = scaleBoxUVs(new THREE.BoxGeometry(2.4, w.h, len + 0.6), 2.4, w.h, len + 0.6, 3.4);
        const seg = new THREE.Mesh(segGeo, wallMat);
        seg.position.set(mx, my + w.h * 0.5, mz);
        seg.rotation.y = ang;
        this.scene.add(seg);
        this.addObbCollider(mx, mz, 2.4, len + 0.6, ang);

        // Corner watchtower
        const towerGeo = new THREE.CylinderGeometry(2.2, 2.5, w.h + 2.2, 6);
        scalePlaneUVs(towerGeo, 3.5, (w.h + 2.2) / 3.4);
        const tower = new THREE.Mesh(towerGeo, towerMat);
        tower.position.set(w.x1, this.terrainHeight(w.x1, w.z1) + (w.h + 2.2) * 0.5, w.z1);
        this.scene.add(tower);
        this.addCircleCollider(w.x1, w.z1, 2.45);
      }
    }
  }

  buildBuildings() {
    const timberMat = new THREE.MeshStandardMaterial({
      color: 0x624834,
      map: this.tex.woodWall.map,
      bumpMap: this.tex.woodWall.bumpMap,
      bumpScale: 0.035,
      roughness: 0.9,
    });
    const floorMat = new THREE.MeshStandardMaterial({
      color: 0xa48058,
      map: this.tex.floorPlanks.map,
      bumpMap: this.tex.floorPlanks.bumpMap,
      bumpScale: 0.035,
      roughness: 0.88,
    });
    const windowMat = new THREE.MeshStandardMaterial({ color: 0xf0c97a, emissive: 0x5c3c0e, roughness: 0.4 });
    const doorLeafMat = new THREE.MeshStandardMaterial({
      color: 0x8a5d3b,
      map: this.tex.doorPlanks.map,
      bumpMap: this.tex.doorPlanks.bumpMap,
      bumpScale: 0.04,
      roughness: 0.86,
    });
    const ironStrapMat = new THREE.MeshStandardMaterial({ color: 0x2c3038, metalness: 0.5, roughness: 0.5 });
    const brassMat = new THREE.MeshStandardMaterial({ color: 0xd9ad50, metalness: 0.6, roughness: 0.35 });
    const darkBackMat = new THREE.MeshBasicMaterial({ color: 0x0c0e13, side: THREE.DoubleSide });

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
      const isRuin = b.kind === 'Historic Ruin';

      // Choose era- & archetype-appropriate painterly textures!
      const isWoodBase = ['Carpenter\'s Yard', 'Warehouse', 'Farmstead'].includes(b.kind);
      const isStoneUpper = ['Keep', 'Guardhouse', 'Civic Archive', 'Guild Hall', 'Market Hall', 'Historic Ruin'].includes(b.kind);
      const baseTex = isRuin
        ? this.tex.rampartStone
        : (isWoodBase ? this.tex.woodWall : this.tex.ashlarStone);
      const upperTex = isStoneUpper
        ? this.tex.ashlarStone
        : (isWoodBase ? this.tex.woodWall : this.tex.halfTimber);

      const baseMat = new THREE.MeshStandardMaterial({
        color: rgb(b.wc),
        map: baseTex.map,
        bumpMap: baseTex.bumpMap,
        bumpScale: 0.055,
        roughness: 0.88,
      });
      const upperMat = new THREE.MeshStandardMaterial({
        color: rgb(b.uc),
        map: upperTex.map,
        bumpMap: upperTex.bumpMap,
        bumpScale: 0.045,
        roughness: 0.86,
      });
      const roofMat = new THREE.MeshStandardMaterial({
        color: rgb(b.rc),
        map: this.tex.roofShingles.map,
        bumpMap: this.tex.roofShingles.bumpMap,
        bumpScale: 0.06,
        roughness: 0.84,
      });

      // Interior plank ground floor slab
      const floorGeo = scaleBoxUVs(new THREE.BoxGeometry(w - 0.1, 0.14, d - 0.1), w - 0.1, 0.14, d - 0.1, 2.4);
      const floorSlab = new THREE.Mesh(floorGeo, floorMat);
      floorSlab.position.y = 0.07;
      grp.add(floorSlab);

      const gHeight = isRuin ? fh * 0.65 : fh;
      const tileW = 3.2;

      // Ground floor hollow enterable walls with consistent world-space stone/wood UV tiling
      const backW = new THREE.Mesh(scaleBoxUVs(new THREE.BoxGeometry(w, gHeight, wallThick), w, gHeight, wallThick, tileW), baseMat);
      backW.position.set(0, gHeight * 0.5, -d * 0.5 + wallThick * 0.5);
      grp.add(backW);

      const leftW = new THREE.Mesh(scaleBoxUVs(new THREE.BoxGeometry(wallThick, gHeight, d), wallThick, gHeight, d, tileW), baseMat);
      leftW.position.set(-w * 0.5 + wallThick * 0.5, gHeight * 0.5, 0);
      grp.add(leftW);

      const rightW = new THREE.Mesh(scaleBoxUVs(new THREE.BoxGeometry(wallThick, gHeight, d), wallThick, gHeight, d, tileW), baseMat);
      rightW.position.set(w * 0.5 - wallThick * 0.5, gHeight * 0.5, 0);
      grp.add(rightW);

      const sideW = Math.max(0.4, (w - doorW) * 0.5);
      const frontL = new THREE.Mesh(scaleBoxUVs(new THREE.BoxGeometry(sideW, gHeight, wallThick), sideW, gHeight, wallThick, tileW), baseMat);
      frontL.position.set(-w * 0.5 + sideW * 0.5, gHeight * 0.5, d * 0.5 - wallThick * 0.5);
      grp.add(frontL);

      const frontR = new THREE.Mesh(scaleBoxUVs(new THREE.BoxGeometry(sideW, gHeight, wallThick), sideW, gHeight, wallThick, tileW), baseMat);
      frontR.position.set(w * 0.5 - sideW * 0.5, gHeight * 0.5, d * 0.5 - wallThick * 0.5);
      grp.add(frontR);

      if (!isRuin && gHeight > doorH) {
        const transH = gHeight - doorH;
        const transom = new THREE.Mesh(scaleBoxUVs(new THREE.BoxGeometry(doorW, transH, wallThick), doorW, transH, wallThick, tileW), baseMat);
        transom.position.set(0, doorH + transH * 0.5, d * 0.5 - wallThick * 0.5);
        grp.add(transom);

        const lintel = new THREE.Mesh(new THREE.BoxGeometry(doorW + 0.35, 0.22, wallThick + 0.12), timberMat);
        lintel.position.set(0, doorH, d * 0.5 - wallThick * 0.4);
        grp.add(lintel);

        // Dark recessed doorway backing plane (shown only when interior is culled so distant open doors look shadowed, not hollow!)
        const darkBacking = new THREE.Mesh(new THREE.PlaneGeometry(doorW - 0.04, doorH - 0.12), darkBackMat);
        darkBacking.position.set(0, doorH * 0.5 + 0.06, d * 0.5 - wallThick - 0.04);
        grp.add(darkBacking);
        b._darkBacking = darkBacking;

        // Hinged Textured Plank Door (closed by default; auto-opens for NPCs & [E] for players, auto-closes!)
        const doorPivot = new THREE.Group();
        doorPivot.position.set(-doorW * 0.5 + 0.04, 0.14, d * 0.5 - wallThick * 0.5);
        const leaf = new THREE.Mesh(new THREE.BoxGeometry(doorW - 0.08, doorH - 0.16, 0.12), doorLeafMat);
        leaf.position.set((doorW - 0.08) * 0.5, (doorH - 0.16) * 0.5, 0);
        const braceTop = new THREE.Mesh(new THREE.BoxGeometry(doorW - 0.16, 0.14, 0.16), ironStrapMat);
        braceTop.position.set((doorW - 0.08) * 0.5, doorH - 0.55, 0);
        const braceBot = new THREE.Mesh(new THREE.BoxGeometry(doorW - 0.16, 0.14, 0.16), ironStrapMat);
        braceBot.position.set((doorW - 0.08) * 0.5, 0.45, 0);
        const handleOut = new THREE.Mesh(new THREE.TorusGeometry(0.08, 0.025, 5, 10), brassMat);
        handleOut.position.set(doorW - 0.34, 1.05, 0.09);
        const handleIn = new THREE.Mesh(new THREE.TorusGeometry(0.08, 0.025, 5, 10), brassMat);
        handleIn.position.set(doorW - 0.34, 1.05, -0.09);
        doorPivot.add(leaf, braceTop, braceBot, handleOut, handleIn);
        grp.add(doorPivot);
        b._doorPivot = doorPivot;
      }

      b._doorOpen = false;
      b._doorAngle = 0;
      b._doorCloseTimer = 0;
      b._alwaysOpen = isRuin;
      b._interiorDoors = [];
      this.buildingById.set(b.id, b);

      // Helper: framed warm backlit casement window visible from both outside and inside!
      const addWindow = (wx, wy, wz, rotY = 0) => {
        const wg = new THREE.Group();
        const pane = new THREE.Mesh(new THREE.BoxGeometry(1.0, 1.2, 0.44), windowMat);
        const frameTop = new THREE.Mesh(new THREE.BoxGeometry(1.18, 0.12, 0.48), timberMat);
        frameTop.position.y = 0.62;
        const frameBot = new THREE.Mesh(new THREE.BoxGeometry(1.18, 0.12, 0.48), timberMat);
        frameBot.position.y = -0.62;
        const mullV = new THREE.Mesh(new THREE.BoxGeometry(0.08, 1.2, 0.47), timberMat);
        const mullH = new THREE.Mesh(new THREE.BoxGeometry(1.0, 0.08, 0.47), timberMat);
        wg.add(pane, frameTop, frameBot, mullV, mullH);
        wg.position.set(wx, wy, wz);
        wg.rotation.y = rotY;
        grp.add(wg);
      };

      // Ground floor side & front windows
      if (!isRuin) {
        const gWinY = Math.min(2.05, fh * 0.56);
        if (w >= 9.0) {
          addWindow(-w * 0.34, gWinY, d * 0.5 - wallThick * 0.5, 0);
          addWindow(w * 0.34, gWinY, d * 0.5 - wallThick * 0.5, 0);
        }
        addWindow(-w * 0.5 + wallThick * 0.5, gWinY, 0, Math.PI / 2);
        addWindow(w * 0.5 - wallThick * 0.5, gWinY, 0, Math.PI / 2);
      }

      // HOLLOW Multi-Story Upper Exterior Walls (truly walkable inside Floors 1 & 2!)
      let topY = gHeight;
      if (!isRuin && b.floors > 1) {
        const upperH = (b.floors - 1) * fh;
        const ucY = fh + upperH * 0.5;
        // 4 separate hollow upper exterior walls matching ground footprint
        const uBack = new THREE.Mesh(scaleBoxUVs(new THREE.BoxGeometry(w, upperH, wallThick), w, upperH, wallThick, tileW), upperMat);
        uBack.position.set(0, ucY, -d * 0.5 + wallThick * 0.5);
        const uFront = new THREE.Mesh(scaleBoxUVs(new THREE.BoxGeometry(w, upperH, wallThick), w, upperH, wallThick, tileW), upperMat);
        uFront.position.set(0, ucY, d * 0.5 - wallThick * 0.5);
        const uLeft = new THREE.Mesh(scaleBoxUVs(new THREE.BoxGeometry(wallThick, upperH, d), wallThick, upperH, d, tileW), upperMat);
        uLeft.position.set(-w * 0.5 + wallThick * 0.5, ucY, 0);
        const uRight = new THREE.Mesh(scaleBoxUVs(new THREE.BoxGeometry(wallThick, upperH, d), wallThick, upperH, d, tileW), upperMat);
        uRight.position.set(w * 0.5 - wallThick * 0.5, ucY, 0);
        grp.add(uBack, uFront, uLeft, uRight);

        // Hollow timber cornice belt frame using 4 strips so it never seals off the interior!
        const bFront = new THREE.Mesh(new THREE.BoxGeometry(w + 0.34, 0.24, 0.28), timberMat);
        bFront.position.set(0, fh, d * 0.5 + 0.04);
        const bBack = bFront.clone();
        bBack.position.z = -d * 0.5 - 0.04;
        const bLeft = new THREE.Mesh(new THREE.BoxGeometry(0.28, 0.24, d + 0.34), timberMat);
        bLeft.position.set(-w * 0.5 - 0.04, fh, 0);
        const bRight = bLeft.clone();
        bRight.position.x = w * 0.5 + 0.04;
        grp.add(bFront, bBack, bLeft, bRight);

        // Framed windows on every upper floor (front, back & sides!)
        for (let fl = 1; fl < b.floors; fl++) {
          const wy = fl * fh + fh * 0.54;
          for (const wx of [-w * 0.28, w * 0.28]) {
            addWindow(wx, wy, d * 0.5 - wallThick * 0.5, 0);
            addWindow(wx, wy, -d * 0.5 + wallThick * 0.5, 0);
          }
          for (const wz of [-d * 0.24, d * 0.24]) {
            addWindow(-w * 0.5 + wallThick * 0.5, wy, wz, Math.PI / 2);
            addWindow(w * 0.5 - wallThick * 0.5, wy, wz, Math.PI / 2);
          }
        }
        topY = fh * b.floors;
      }

      // Top roof ceiling slab closing the uppermost story cleanly underneath the roof
      if (!isRuin) {
        const topCeil = new THREE.Mesh(new THREE.BoxGeometry(w - 0.1, 0.2, d - 0.1), timberMat);
        topCeil.position.y = topY;
        grp.add(topCeil);
        // Exposed timber rafters inside tall 1-story industrial workshops (Smithy, Carpenter)
        if (b.floors === 1 && fh >= 4.2) {
          for (let rz = -d * 0.32; rz <= d * 0.33; rz += d * 0.32) {
            const beam = new THREE.Mesh(new THREE.BoxGeometry(w - 0.5, 0.24, 0.22), timberMat);
            beam.position.set(0, topY - 0.45, rz);
            grp.add(beam);
          }
        }
      }

      // Pitched Shingled Roof (or Crenellations for Keep/Guardhouse; open broken top for Ruins)
      if (!isRuin) {
        if (b.kind === 'Keep' || b.kind === 'Guardhouse') {
          const parGeo = scaleBoxUVs(new THREE.BoxGeometry(w + 0.5, 0.85, d + 0.5), w + 0.5, 0.85, d + 0.5, 3.2);
          const parapet = new THREE.Mesh(parGeo, baseMat);
          parapet.position.y = topY + 0.4;
          grp.add(parapet);
        } else {
          const roofH = Math.min(3.8, Math.max(1.9, Math.min(w, d) * 0.34));
          const roofGeo = new THREE.ConeGeometry(Math.hypot(w, d) * 0.56, roofH, 4);
          scalePlaneUVs(roofGeo, 4.0, 2.2);
          roofGeo.rotateY(Math.PI / 4);
          const roof = new THREE.Mesh(roofGeo, roofMat);
          roof.position.y = topY + roofH * 0.5;
          grp.add(roof);
        }
      }

      // Integrated 3D architectural signage: wrought-iron hanging trade emblems + carved lintel nameboards
      const signage = buildBuildingSignage(b, w, d, doorH);
      grp.add(signage);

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

      // Register doorway OBB collider (active only while door is closed!)
      if (!isRuin) {
        const dlz = d * 0.5 - wallThick * 0.5;
        const dwx = b.x + dlz * bSin;
        const dwz = b.z + dlz * bCos;
        this.doorColliders.set(b.id, this.makeObb(dwx, dwz, doorW, wallThick + 0.08, b.facing));
        b._doorWorldX = dwx;
        b._doorWorldZ = dwz;
      } else {
        b._doorWorldX = b.door[0];
        b._doorWorldZ = b.door[1];
      }

      this.scene.add(grp);
      b._group = grp;
    }
  }

  makeRoomPlateSprite(text, restricted = false) {
    const canvas = document.createElement('canvas');
    canvas.width = 256;
    canvas.height = 48;
    const ctx = canvas.getContext('2d');
    ctx.fillStyle = restricted ? '#3a221d' : '#2a2216';
    ctx.fillRect(4, 4, 248, 40);
    ctx.strokeStyle = restricted ? '#c46a52' : '#d4a853';
    ctx.lineWidth = 3;
    ctx.strokeRect(6, 6, 244, 36);
    ctx.fillStyle = restricted ? '#ffd5c4' : '#f5dca0';
    ctx.font = 'bold 17px Georgia, serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(text.slice(0, 24), 128, 24);
    const tex = new THREE.CanvasTexture(canvas);
    const mat = new THREE.SpriteMaterial({ map: tex, transparent: true, depthTest: true });
    const sp = new THREE.Sprite(mat);
    sp.scale.set(1.35, 0.26, 1);
    return sp;
  }

  ensureInteriorLoaded(b) {
    if (this.buildingInteriors.has(b.id)) return;
    const ig = new THREE.Group();
    const colliders = [];
    const interiorDoors = [];
    const bCos = Math.cos(b.facing);
    const bSin = Math.sin(b.facing);
    const addLocalObb = (lx, lz, pw, pd, rotLocal = 0, floor = 0) => {
      const wx = b.x + lx * bCos + lz * bSin;
      const wz = b.z - lx * bSin + lz * bCos;
      colliders.push(this.makeObb(wx, wz, pw, pd, b.facing + rotLocal, floor));
    };

    const { plankMat, timberMat, plasterMat, iDoorMat, brassMat } = this._interiorMats;

    const addSlab = (cx, yTop, cz, sw, sd) => {
      if (sw <= 0.1 || sd <= 0.1) return;
      const m = new THREE.Mesh(scaleBoxUVs(new THREE.BoxGeometry(sw, 0.22, sd), sw, 0.22, sd, 2.4), plankMat);
      m.position.set(cx, yTop - 0.11, cz);
      ig.add(m);
    };
    const addRailing = (x1, z1, x2, z2, floorIdx) => {
      const dx = x2 - x1;
      const dz = z2 - z1;
      const len = Math.hypot(dx, dz);
      if (len < 0.2) return;
      const yBase = floorIdx * b.fh + 0.14;
      const ang = Math.atan2(dx, dz);
      const mx = (x1 + x2) * 0.5;
      const mz = (z1 + z2) * 0.5;
      const rail = new THREE.Mesh(new THREE.BoxGeometry(0.12, 0.1, len), timberMat);
      rail.position.set(mx, yBase + 0.95, mz);
      rail.rotation.y = ang;
      ig.add(rail);
      const midRail = new THREE.Mesh(new THREE.BoxGeometry(0.08, 0.06, len), timberMat);
      midRail.position.set(mx, yBase + 0.5, mz);
      midRail.rotation.y = ang;
      ig.add(midRail);
      const posts = Math.max(2, Math.ceil(len / 1.2) + 1);
      for (let i = 0; i < posts; i++) {
        const t = i / (posts - 1);
        const post = new THREE.Mesh(new THREE.BoxGeometry(0.11, 0.98, 0.11), timberMat);
        post.position.set(x1 + dx * t, yBase + 0.49, z1 + dz * t);
        ig.add(post);
      }
      addLocalObb(mx, mz, 0.18, len, ang, floorIdx);
    };

    // 1. Upper Floor Decks (Mezzanine Gallery OR Stairwell-Cutout Upper Floors!)
    if (b.kind !== 'Historic Ruin' && b.floors > 1) {
      // Solid upper-story front-wall colliders sealing the ground-floor doorway opening on Floors 1 & 2!
      for (let fl = 1; fl < b.floors; fl++) {
        addLocalObb(0, b.d * 0.5 - 0.17, 2.3, 0.38, 0, fl);
      }
      const innerW = b.w - 0.68;
      const innerD = b.d - 0.68;
      const y1 = b.fh + 0.14;

      if (b.upper_layout === 'mezzanine') {
        // Grand Double-Height Hall with Perimeter Mezzanine Gallery (Floor 1) + Atrium Railings!
        const galW = 3.1;
        const ax = innerW * 0.5 - galW;
        const az = innerD * 0.5 - galW;
        // Back & Front strips full width
        addSlab(0, y1, -innerD * 0.5 + galW * 0.5, innerW, galW);
        addSlab(0, y1, innerD * 0.5 - galW * 0.5, innerW, galW);
        // Left & Right strips between front & back (leaving stairwell opening on left if needed!)
        const st0 = (b.stairs || []).find((s) => s.from === 0);
        if (st0) {
          // Left mezzanine landing bridge between back gallery edge and stair top (flush zero-gap arrival!)
          const backEdgeZ = -innerD * 0.5 + galW;
          if (st0.zt > backEdgeZ + 0.05) {
            const bridgeD = st0.zt - backEdgeZ;
            addSlab(-innerW * 0.5 + galW * 0.5, y1, backEdgeZ + bridgeD * 0.5, galW, bridgeD);
          }
          // Left mezzanine front strip between stair bottom and front gallery edge
          const frontEdgeZ = innerD * 0.5 - galW;
          if (frontEdgeZ > st0.zb + 0.35 + 0.05) {
            const leftMidD = frontEdgeZ - (st0.zb + 0.35);
            addSlab(-innerW * 0.5 + galW * 0.5, y1, (st0.zb + 0.35) + leftMidD * 0.5, galW, leftMidD);
          }
          // Inner handrail along stairwell edge on Floor 1
          addRailing(st0.x + st0.w * 0.5 + 0.08, st0.zt, st0.x + st0.w * 0.5 + 0.08, st0.zb + 0.35, 1);
        } else {
          addSlab(-innerW * 0.5 + galW * 0.5, y1, 0, galW, az * 2);
        }
        addSlab(innerW * 0.5 - galW * 0.5, y1, 0, galW, az * 2);

        // Atrium perimeter wooden balustrades overlooking the grand hall below!
        if (ax > 0.5 && az > 0.5) {
          addRailing(-ax, -az, ax, -az, 1); // back atrium rail
          addRailing(-ax, az, ax, az, 1);   // front atrium rail
          addRailing(ax, -az, ax, az, 1);   // right atrium rail
          if (!st0) {
            addRailing(-ax, -az, -ax, az, 1);
          } else {
            addRailing(-ax, st0.zb + 0.35, -ax, az, 1);
          }
        }
      } else {
        // Full Floor 1 deck with exact rectangular stairwell cutout above b.stairs[0]!
        const st0 = (b.stairs || []).find((s) => s.from === 0);
        if (st0) {
          const cutXMax = st0.x + st0.w * 0.5 + 0.12;
          const cutZMin = st0.zt;
          const cutZMax = st0.zb + 0.35;
          // Right main slab spanning full depth [cutXMax .. +innerW/2]
          const rW = innerW * 0.5 - cutXMax;
          addSlab(cutXMax + rW * 0.5, y1, 0, rW, innerD);
          // Back landing slab behind stairwell [-innerW/2 .. cutXMax], [-innerD/2 .. cutZMin]
          const lW = cutXMax - (-innerW * 0.5);
          const backD = cutZMin - (-innerD * 0.5);
          addSlab(-innerW * 0.5 + lW * 0.5, y1, -innerD * 0.5 + backD * 0.5, lW, backD);
          // Front slab in front of stairwell [-innerW/2 .. cutXMax], [cutZMax .. +innerD/2]
          const frontD = innerD * 0.5 - cutZMax;
          addSlab(-innerW * 0.5 + lW * 0.5, y1, cutZMax + frontD * 0.5, lW, frontD);

          // Safety balustrades bordering the open stairwell hole on Floor 1!
          addRailing(cutXMax + 0.04, cutZMin, cutXMax + 0.04, cutZMax, 1);
          addRailing(-innerW * 0.5 + 0.1, cutZMax, cutXMax + 0.04, cutZMax, 1);
        } else {
          addSlab(0, y1, 0, innerW, innerD);
        }
      }

      // 3rd Story Keep Deck (Floor 2) with right-side stairwell cutout for Floor 1->2 stairs
      if (b.floors >= 3) {
        const y2 = 2 * b.fh + 0.14;
        const st1 = (b.stairs || []).find((s) => s.from === 1);
        if (st1) {
          const cutXMin = st1.x - st1.w * 0.5 - 0.12;
          const cutZMin = st1.zt;
          const cutZMax = st1.zb + 0.35;
          const lW = cutXMin - (-innerW * 0.5);
          addSlab(-innerW * 0.5 + lW * 0.5, y2, 0, lW, innerD);
          const rW = innerW * 0.5 - cutXMin;
          const backD = cutZMin - (-innerD * 0.5);
          addSlab(cutXMin + rW * 0.5, y2, -innerD * 0.5 + backD * 0.5, rW, backD);
          const frontD = innerD * 0.5 - cutZMax;
          addSlab(cutXMin + rW * 0.5, y2, cutZMax + frontD * 0.5, rW, frontD);
          addRailing(cutXMin - 0.04, cutZMin, cutXMin - 0.04, cutZMax, 2);
          addRailing(cutXMin - 0.04, cutZMax, innerW * 0.5 - 0.1, cutZMax, 2);
        } else {
          addSlab(0, y2, 0, innerW, innerD);
        }
      }
    }

    // 2. Walkable Wooden Staircases (12 treads, stringer beams & handrails!)
    for (const st of b.stairs || []) {
      const yBot = st.from * b.fh + 0.14;
      const yTop = (st.from + 1) * b.fh + 0.14;
      const steps = 12;
      const runLen = st.zb - st.zt;
      const stepD = runLen / steps;
      const stepH = b.fh / steps;
      for (let i = 0; i < steps; i++) {
        const t = (i + 0.5) / steps;
        const sz = st.zb - t * runLen;
        const sy = yBot + (i + 0.5) * stepH;
        const tread = new THREE.Mesh(new THREE.BoxGeometry(st.w, stepH + 0.04, stepD + 0.05), plankMat);
        tread.position.set(st.x, sy, sz);
        ig.add(tread);
      }
      // Angled twin oak stringers + handrail along inner edge
      const slopeLen = Math.hypot(runLen, b.fh);
      const pitch = Math.atan2(b.fh, runLen);
      for (const side of [-1, 1]) {
        const str = new THREE.Mesh(new THREE.BoxGeometry(0.12, 0.22, slopeLen), timberMat);
        str.position.set(st.x + side * (st.w * 0.5 - 0.04), (yBot + yTop) * 0.5 - 0.08, (st.zb + st.zt) * 0.5);
        str.rotation.x = pitch;
        ig.add(str);
      }
      const railSide = st.x < 0 ? 1 : -1;
      const hrail = new THREE.Mesh(new THREE.BoxGeometry(0.1, 0.08, slopeLen), timberMat);
      hrail.position.set(st.x + railSide * (st.w * 0.5 - 0.02), (yBot + yTop) * 0.5 + 0.88, (st.zb + st.zt) * 0.5);
      hrail.rotation.x = pitch;
      ig.add(hrail);
    }

    // 3. Interior Partition Walls (Floor-aware colliders!)
    for (const iw of b.iwalls || []) {
      const h = b.fh - 0.18;
      const y = iw.fl * b.fh + 0.14 + h * 0.5;
      const wm = new THREE.Mesh(scaleBoxUVs(new THREE.BoxGeometry(iw.w, h, iw.d), iw.w, h, iw.d, 2.8), plasterMat);
      wm.position.set(iw.x, y, iw.z);
      ig.add(wm);
      addLocalObb(iw.x, iw.z, iw.w, iw.d, 0, iw.fl);
    }

    // 4. Openable Hinged Interior Doors with Brass Room Plates!
    for (const id of b.idoors || []) {
      const doorH = Math.min(2.35, b.fh - 0.35);
      const yBase = id.fl * b.fh + 0.14;
      const dGrp = new THREE.Group();
      dGrp.position.set(id.x, yBase, id.z);
      dGrp.rotation.y = id.r;

      // Transom above interior door up to ceiling
      const transH = Math.max(0.15, (b.fh - 0.18) - doorH);
      const trans = new THREE.Mesh(new THREE.BoxGeometry(id.w + 0.14, transH, 0.24), plasterMat);
      trans.position.set(0, doorH + transH * 0.5, 0);
      const lintel = new THREE.Mesh(new THREE.BoxGeometry(id.w + 0.2, 0.14, 0.28), timberMat);
      lintel.position.set(0, doorH, 0);
      dGrp.add(trans, lintel);

      // Hinged plank leaf
      const pivot = new THREE.Group();
      pivot.position.set(-id.w * 0.5 + 0.04, 0, 0);
      const leaf = new THREE.Mesh(new THREE.BoxGeometry(id.w - 0.08, doorH - 0.06, 0.1), iDoorMat);
      leaf.position.set((id.w - 0.08) * 0.5, (doorH - 0.06) * 0.5, 0);
      const knob1 = new THREE.Mesh(new THREE.SphereGeometry(0.06, 6, 5), brassMat);
      knob1.position.set(id.w - 0.26, 1.0, 0.08);
      const knob2 = knob1.clone();
      knob2.position.z = -0.08;
      pivot.add(leaf, knob1, knob2);
      dGrp.add(pivot);

      // Brass Room Name Plate above the interior doorway
      const plate = this.makeRoomPlateSprite(id.label, id.res);
      plate.position.set(0, doorH + 0.24, 0);
      dGrp.add(plate);
      ig.add(dGrp);

      const wx = b.x + id.x * bCos + id.z * bSin;
      const wz = b.z - id.x * bSin + id.z * bCos;
      const obb = this.makeObb(wx, wz, id.w, 0.28, b.facing + id.r, id.fl);
      interiorDoors.push({
        meta: id,
        pivot,
        open: false,
        angle: 0,
        closeTimer: 0,
        worldX: wx,
        worldY: b.y + yBase,
        worldZ: wz,
        floor: id.fl,
        obb,
      });
    }
    b._interiorDoors = interiorDoors;

    // 5. Furniture Props on ALL Floors (Floor-aware colliders!)
    for (const p of b.props) {
      const fl = p.fl || 0;
      ig.add(buildPropMesh(p, fl * b.fh));
      if (p.s !== false) {
        addLocalObb(p.x, p.z, p.w || 0.9, p.d || 0.9, p.r || 0, fl);
      }
    }

    // 6. Warm per-floor interior lanterns so both ground floor & upstairs glow warmly!
    if (b.kind !== 'Historic Ruin') {
      const numLights = Math.min(3, b.floors || 1);
      for (let fl = 0; fl < numLights; fl++) {
        const lamp = new THREE.PointLight(0xffd28a, fl === 0 ? 1.5 : 1.25, Math.max(b.w, b.d) * 1.5, 1.35);
        lamp.position.set(fl === 1 && b.upper_layout === 'rooms' ? 1.5 : 0, fl * b.fh + b.fh - 0.55, 0);
        ig.add(lamp);
      }
    }

    b._group.add(ig);
    this.buildingInteriors.set(b.id, ig);
    this.interiorColliders.set(b.id, colliders);
    this.interiorLoads += 1;
  }

  disposeSubtree(root) {
    if (!root) return;
    root.traverse((obj) => {
      if (obj.geometry) obj.geometry.dispose();
      const mats = Array.isArray(obj.material) ? obj.material : (obj.material ? [obj.material] : []);
      for (const m of mats) {
        if (!m || m.userData?.shared) continue;
        if (m.map && !m.map.userData?.shared) m.map.dispose();
        if (m.bumpMap && !m.bumpMap.userData?.shared) m.bumpMap.dispose();
        m.dispose();
      }
    });
  }

  unloadInterior(b) {
    const ig = this.buildingInteriors.get(b.id);
    if (ig) {
      b._group.remove(ig);
      this.disposeSubtree(ig);
      this.buildingInteriors.delete(b.id);
      this.interiorUnloads += 1;
    }
    this.interiorColliders.delete(b.id);
    b._interiorDoors = [];
  }

  getClientMetrics() {
    const info = this.renderer?.info || { memory: {}, render: {} };
    const pm = typeof performance !== 'undefined' && performance.memory ? performance.memory : null;
    const toMB = (v) => Math.round((v / (1024 * 1024)) * 100) / 100;
    return {
      js_heap_used_mb: pm ? toMB(pm.usedJSHeapSize) : null,
      js_heap_total_mb: pm ? toMB(pm.totalJSHeapSize) : null,
      js_heap_limit_mb: pm ? toMB(pm.jsHeapSizeLimit) : null,
      geometries: info.memory?.geometries ?? 0,
      textures: info.memory?.textures ?? 0,
      draw_calls: info.render?.calls ?? 0,
      triangles: info.render?.triangles ?? 0,
      loaded_interiors: this.buildingInteriors.size,
      interior_loads: this.interiorLoads,
      interior_unloads: this.interiorUnloads,
      npc_meshes: this.npcMap.size,
      clue_meshes: this.clueMeshes.size,
      remote_players: this.remotePlayers.size,
    };
  }

  toggleInteriorDoor(idr) {
    idr.open = !idr.open;
    idr.closeTimer = idr.open ? 4.5 : 0;
    if (this.hooks.onToast) {
      this.hooks.onToast(`${idr.open ? 'Opened' : 'Closed'} ${idr.meta.label}`);
    }
  }

  toggleDoor(b) {
    if (b._alwaysOpen) return;
    b._doorOpen = !b._doorOpen;
    if (b._doorOpen) {
      b._doorCloseTimer = 3.5;
      this.ensureInteriorLoaded(b);
      if (this.hooks.onToast) this.hooks.onToast(`Opened ${b.name} (${b.kind})`);
    } else {
      b._doorCloseTimer = 0;
      if (this.hooks.onToast) this.hooks.onToast(`Closed ${b.name}`);
    }
  }

  streamNearbyInteriors(dt = 0.016) {
    const px = this.playerPos.x;
    const pz = this.playerPos.z;
    let inside = null;

    // 1. Detect NPCs crossing any doorway threshold (within 48m of player) so NPCs visibly swing doors open!
    const npcInThreshold = new Set();
    for (const entry of this.npcMap.values()) {
      const nDistPlayer = Math.hypot(entry.curPos.x - px, entry.curPos.z - pz);
      if (nDistPlayer > 52) continue;
      const moved = entry.curPos.distanceToSquared(entry.targetPos) > 0.002;
      if (!moved) continue;
      for (const b of this.city.buildings) {
        if (b._alwaysOpen) continue;
        if (Math.hypot(b.x - px, b.z - pz) > 48) continue;
        const dDoor = Math.hypot(entry.curPos.x - b._doorWorldX, entry.curPos.z - b._doorWorldZ);
        if (dDoor < 1.95) {
          npcInThreshold.add(b.id);
          b._doorOpen = true;
          b._doorCloseTimer = Math.max(b._doorCloseTimer, 3.0);
        }
      }
    }

    // 2. Update every building's auto-close timer, distant culling (30m), and dark recessed doorway backing
    for (const b of this.city.buildings) {
      const dx = px - b.x;
      const dz = pz - b.z;
      const dist = Math.hypot(dx, dz);

      let playerIn = false;
      if (dist < Math.max(b.w, b.d)) {
        const cos = Math.cos(b.facing);
        const sin = Math.sin(b.facing);
        const lx = dx * cos - dz * sin;
        const lz = dx * sin + dz * cos;
        playerIn = Math.abs(lx) < b.w * 0.48 && Math.abs(lz) < b.d * 0.48;
        if (playerIn) inside = b;
      }

      // Shared ~3.5s auto-close timer for BOTH player and NPCs once nobody lingers in the doorway threshold
      if (!b._alwaysOpen && b._doorOpen) {
        const playerInDoor = Math.hypot(px - b._doorWorldX, pz - b._doorWorldZ) < 1.65;
        if (playerInDoor || npcInThreshold.has(b.id)) {
          b._doorCloseTimer = Math.max(b._doorCloseTimer, 1.8);
        } else {
          b._doorCloseTimer -= dt;
          if (b._doorCloseTimer <= 0) {
            b._doorOpen = false;
            b._doorCloseTimer = 0;
          }
        }
      }

      // Skip distant door hinge animation beyond 48m
      if (b._doorPivot && dist <= 48) {
        const targetAng = b._doorOpen ? Math.PI * 0.56 : 0;
        b._doorAngle += (targetAng - b._doorAngle) * Math.min(1, dt * 10);
        if (!b._doorOpen && b._doorAngle < 0.01) b._doorAngle = 0;
        b._doorPivot.rotation.y = b._doorAngle;
      }

      // Distant open-door culling: ALWAYS cull interiors beyond 30m even when a door is open!
      const withinInteriorRadius = dist < 30;
      const shouldRenderInterior = playerIn
        || (withinInteriorRadius && (b._alwaysOpen || b._doorOpen || b._doorAngle > 0.05));

      if (shouldRenderInterior) {
        this.ensureInteriorLoaded(b);
      } else if (this.buildingInteriors.has(b.id)) {
        this.unloadInterior(b);
      }

      // Animate & auto-close interior room doors when loaded (auto-opens for nearby NPCs too!)
      if (b._interiorDoors && b._interiorDoors.length > 0 && this.buildingInteriors.has(b.id)) {
        for (const idr of b._interiorDoors) {
          let npcNearIdoor = false;
          for (const entry of this.npcMap.values()) {
            if (entry.meta.insideBldg !== b.id) continue;
            if (Math.abs(entry.curPos.y - idr.worldY) < 1.6 && Math.hypot(entry.curPos.x - idr.worldX, entry.curPos.z - idr.worldZ) < 1.8) {
              npcNearIdoor = true;
              idr.open = true;
              idr.closeTimer = Math.max(idr.closeTimer, 2.8);
              break;
            }
          }
          if (idr.open) {
            const pNear = Math.abs(this.playerPos.y - idr.worldY) < 1.6 && Math.hypot(px - idr.worldX, pz - idr.worldZ) < 1.5;
            if (pNear || npcNearIdoor) {
              idr.closeTimer = Math.max(idr.closeTimer, 1.6);
            } else {
              idr.closeTimer -= dt;
              if (idr.closeTimer <= 0) {
                idr.open = false;
                idr.closeTimer = 0;
              }
            }
          }
          const tAng = idr.open ? Math.PI * 0.56 : 0;
          idr.angle += (tAng - idr.angle) * Math.min(1, dt * 10);
          if (!idr.open && idr.angle < 0.01) idr.angle = 0;
          idr.pivot.rotation.y = idr.angle;
        }
      }

      // Show dark recessed doorway backing whenever interior is culled so distant open doors never look hollow!
      if (b._darkBacking) {
        b._darkBacking.visible = !this.buildingInteriors.has(b.id);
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

  buildStreetFixtures() {
    const woodMat = new THREE.MeshStandardMaterial({ color: 0x825b38, map: this.tex.woodWall.map, bumpMap: this.tex.woodWall.bumpMap, bumpScale: 0.03, roughness: 0.88 });
    const darkWood = new THREE.MeshStandardMaterial({ color: 0x4f3521, roughness: 0.9 });
    const stoneMat = new THREE.MeshStandardMaterial({ color: 0x9c968c, map: this.tex.ashlarStone.map, bumpMap: this.tex.ashlarStone.bumpMap, bumpScale: 0.05, roughness: 0.9 });
    const roofMat = new THREE.MeshStandardMaterial({ color: 0x9c4e38, map: this.tex.roofShingles.map, bumpMap: this.tex.roofShingles.bumpMap, bumpScale: 0.05, roughness: 0.85 });
    const canopyMat = new THREE.MeshStandardMaterial({ color: 0xa63830, flatShading: true, roughness: 0.85 });
    const stripeMat = new THREE.MeshStandardMaterial({ color: 0xebe2cf, flatShading: true, roughness: 0.88 });
    const ironMat = new THREE.MeshStandardMaterial({ color: 0x2d3138, metalness: 0.5, roughness: 0.5 });
    const emberMat = new THREE.MeshStandardMaterial({ color: 0xff8c24, emissive: 0xe64b0e });
    const breadMat = new THREE.MeshStandardMaterial({ color: 0xc98a42, flatShading: true });
    const waterMat = new THREE.MeshStandardMaterial({ color: 0x205a80, roughness: 0.25 });

    for (const f of this.city.fixtures || []) {
      const g = new THREE.Group();
      g.position.set(f.x, f.y, f.z);
      g.rotation.y = f.r;

      if (f.kind === 'food_cart') {
        // Wheeled medieval street food cart with canopy, cauldron of hot stew & stacked bread!
        const body = new THREE.Mesh(new THREE.BoxGeometry(2.1, 0.72, 1.05), woodMat);
        body.position.y = 0.78;
        const counter = new THREE.Mesh(new THREE.BoxGeometry(2.24, 0.1, 1.18), darkWood);
        counter.position.y = 1.16;
        g.add(body, counter);

        // Twin wooden wheels
        for (const wx of [-0.95, 0.95]) {
          const wheel = new THREE.Mesh(new THREE.TorusGeometry(0.38, 0.06, 6, 12), darkWood);
          wheel.rotation.y = Math.PI / 2;
          wheel.position.set(wx, 0.4, 0);
          g.add(wheel);
        }
        // Canopy posts + striped awning
        for (const [px, pz] of [[-0.98, -0.48], [0.98, -0.48], [-0.98, 0.48], [0.98, 0.48]]) {
          const post = new THREE.Mesh(new THREE.BoxGeometry(0.08, 1.25, 0.08), darkWood);
          post.position.set(px, 1.78, pz);
          g.add(post);
        }
        const canopy = new THREE.Mesh(new THREE.BoxGeometry(2.35, 0.08, 1.32), canopyMat);
        canopy.position.set(0, 2.42, 0);
        canopy.rotation.x = 0.14;
        const stripe = new THREE.Mesh(new THREE.BoxGeometry(0.75, 0.09, 1.33), stripeMat);
        stripe.position.set(0, 2.43, 0);
        stripe.rotation.x = 0.14;
        // Steaming iron stew pot over glowing coals + bread loaves
        const pot = new THREE.Mesh(new THREE.CylinderGeometry(0.28, 0.22, 0.34, 8), ironMat);
        pot.position.set(-0.52, 1.36, 0);
        const fire = new THREE.Mesh(new THREE.CylinderGeometry(0.18, 0.2, 0.08, 6), emberMat);
        fire.position.set(-0.52, 1.22, 0);
        const loaf1 = new THREE.Mesh(new THREE.SphereGeometry(0.16, 7, 5), breadMat);
        loaf1.scale.set(1.3, 0.65, 0.9);
        loaf1.position.set(0.35, 1.28, 0.1);
        const loaf2 = loaf1.clone();
        loaf2.position.set(0.65, 1.28, -0.1);
        const label = makeLabelSprite(f.name, 'rgba(18,22,30,0.82)', '#f5c76b');
        label.position.set(0, 3.05, 0);
        g.add(canopy, stripe, pot, fire, loaf1, loaf2, label);
        this.addObbCollider(f.x, f.z, 2.25, 1.2, f.r);
      } else if (f.kind === 'town_well') {
        // Circular ashlar stone well with blue water, timber posts & shingled roof
        const rim = new THREE.Mesh(new THREE.CylinderGeometry(1.15, 1.25, 0.95, 10), stoneMat);
        rim.position.y = 0.48;
        const water = new THREE.Mesh(new THREE.CylinderGeometry(0.92, 0.92, 0.08, 10), waterMat);
        water.position.y = 0.78;
        const p1 = new THREE.Mesh(new THREE.BoxGeometry(0.14, 1.65, 0.14), darkWood);
        p1.position.set(-0.95, 1.55, 0);
        const p2 = p1.clone();
        p2.position.set(0.95, 1.55, 0);
        const roller = new THREE.Mesh(new THREE.CylinderGeometry(0.08, 0.08, 1.9, 7), woodMat);
        roller.rotation.z = Math.PI / 2;
        roller.position.y = 1.65;
        const roof = new THREE.Mesh(new THREE.ConeGeometry(1.65, 0.95, 4), roofMat);
        roof.rotation.y = Math.PI / 4;
        roof.position.y = 2.75;
        g.add(rim, water, p1, p2, roller, roof);
        this.addCircleCollider(f.x, f.z, 1.32);
      } else if (f.kind === 'bench') {
        const seat = new THREE.Mesh(new THREE.BoxGeometry(1.9, 0.1, 0.52), woodMat);
        seat.position.y = 0.48;
        const back = new THREE.Mesh(new THREE.BoxGeometry(1.9, 0.36, 0.08), woodMat);
        back.position.set(0, 0.76, -0.22);
        const legL = new THREE.Mesh(new THREE.BoxGeometry(0.12, 0.46, 0.46), darkWood);
        legL.position.set(-0.78, 0.23, 0);
        const legR = legL.clone();
        legR.position.set(0.78, 0.23, 0);
        g.add(seat, back, legL, legR);
        this.addObbCollider(f.x, f.z, 1.92, 0.56, f.r);
      }
      this.scene.add(g);
    }
  }

  buildCarriedProp(kind) {
    const g = new THREE.Group();
    if (kind === 'bread') {
      const m = new THREE.Mesh(new THREE.SphereGeometry(0.17, 7, 5), new THREE.MeshStandardMaterial({ color: 0xc98a42, flatShading: true }));
      m.scale.set(1.35, 0.68, 0.9);
      g.add(m);
    } else if (kind === 'grain_sack') {
      const m = new THREE.Mesh(new THREE.SphereGeometry(0.22, 7, 6), new THREE.MeshStandardMaterial({ color: 0xd8cdb8, flatShading: true }));
      m.scale.set(1.0, 1.3, 0.85);
      g.add(m);
    } else if (kind === 'firewood') {
      const mat = new THREE.MeshStandardMaterial({ color: 0x6b4a2b, flatShading: true });
      for (const [oy, oz] of [[-0.06, 0], [0.06, -0.05], [0.06, 0.05]]) {
        const log = new THREE.Mesh(new THREE.CylinderGeometry(0.06, 0.06, 0.48, 6), mat);
        log.rotation.z = Math.PI / 2;
        log.position.set(0, oy, oz);
        g.add(log);
      }
    } else if (kind === 'water_bucket') {
      const bucket = new THREE.Mesh(new THREE.CylinderGeometry(0.14, 0.11, 0.26, 7), new THREE.MeshStandardMaterial({ color: 0x6e4c30, flatShading: true }));
      const water = new THREE.Mesh(new THREE.CylinderGeometry(0.12, 0.12, 0.03, 7), new THREE.MeshStandardMaterial({ color: 0x2a6e99 }));
      water.position.y = 0.12;
      g.add(bucket, water);
    } else if (kind === 'basket') {
      const b = new THREE.Mesh(new THREE.CylinderGeometry(0.19, 0.14, 0.22, 7), new THREE.MeshStandardMaterial({ color: 0xb88b4a, flatShading: true }));
      g.add(b);
    } else if (kind === 'tools') {
      const handle = new THREE.Mesh(new THREE.CylinderGeometry(0.025, 0.025, 0.46, 5), new THREE.MeshStandardMaterial({ color: 0x6e4c30 }));
      handle.rotation.z = Math.PI / 3;
      const head = new THREE.Mesh(new THREE.BoxGeometry(0.18, 0.09, 0.09), new THREE.MeshStandardMaterial({ color: 0x8d97a6, metalness: 0.6 }));
      head.position.set(0.16, 0.12, 0);
      g.add(handle, head);
    } else {
      // Strapped wooden cargo crate
      const c = new THREE.Mesh(new THREE.BoxGeometry(0.36, 0.32, 0.36), new THREE.MeshStandardMaterial({ color: 0xa68054, flatShading: true }));
      g.add(c);
    }
    return g;
  }

  buildSignposts() {
    for (const sp of this.city.signposts || []) {
      const mesh = buildSignpostMesh(sp);
      this.scene.add(mesh);
      this.addCircleCollider(sp.x, sp.z, 0.34);
    }
  }

  mountHomeInnLantern(buildingId) {
    if (this.homeInnId === buildingId) return;
    this.homeInnId = buildingId;
    if (this.homeLanternMesh && this.homeLanternMesh.parent) {
      this.homeLanternMesh.parent.remove(this.homeLanternMesh);
    }
    if (buildingId === null || buildingId === undefined) return;
    const b = this.buildingById.get(buildingId);
    if (!b || !b._group) return;
    if (!this.homeLanternMesh) {
      this.homeLanternMesh = buildHomeInnLantern();
    }
    // Mount warmly on the left side of the front doorway (opposite the right-side trade bracket!)
    const lx = -Math.min(b.w * 0.5 - 0.45, 1.45);
    this.homeLanternMesh.position.set(lx, 2.55, b.d * 0.5);
    b._group.add(this.homeLanternMesh);
  }

  buildLocalPlayerAvatar() {
    this._localAvatarKey = null;
    this.playerMesh = createCharacterMesh({
      id: 0,
      cloakColor: 0xe0b352,
      isPlayer: true,
    });
    this.playerMesh.position.copy(this.playerPos);
    this.scene.add(this.playerMesh);
  }

  applyLiveTick(msg, localClientId) {
    this.minuteOfDay = msg.minute_of_day ?? this.minuteOfDay;
    this.updateSkyForTime(this.minuteOfDay);

    // Sync all living NPCs
    for (const row of msg.npcs || []) {
      const [id, x, y, z, yaw, r, g, b, name, profession, activity, insideBldg = -1, isWorking = false, carriedItem = '', age = 28] = row;
      let entry = this.npcMap.get(id);
      if (!entry) {
        const mesh = createCharacterMesh({
          id,
          cloakColor: new THREE.Color(r / 255, g / 255, b / 255),
          profession,
          age,
        });
        mesh.position.set(x, y, z);
        this.scene.add(mesh);
        entry = {
          group: mesh,
          curPos: new THREE.Vector3(x, y, z),
          targetPos: new THREE.Vector3(x, y, z),
          yaw,
          meta: { id, name, profession, activity, insideBldg, isWorking, carriedItem, age },
        };
        this.npcMap.set(id, entry);
      } else {
        entry.targetPos.set(x, y, z);
        entry.yaw = yaw;
        entry.meta.activity = activity;
        entry.meta.insideBldg = insideBldg;
        entry.meta.isWorking = isWorking;
        entry.meta.carriedItem = carriedItem;
      }

      // Update visible 3D carried item prop in the NPC's hands (disposing old geometries/materials!)
      if (entry.group.userData.carriedKind !== carriedItem) {
        const slot = entry.group.userData.carrySlot;
        while (slot.children.length > 0) {
          const old = slot.children[0];
          slot.remove(old);
          this.disposeSubtree(old);
        }
        if (carriedItem) {
          slot.add(this.buildCarriedProp(carriedItem));
        }
        entry.group.userData.carriedKind = carriedItem;
      }
    }

    // Sync all connected multiplayer players (including local player's server-assigned cloak color & appearance!)
    const seenPlayers = new Set();
    for (const p of msg.players || []) {
      if (p.id === localClientId) {
        if (p.home_inn_id !== undefined && p.home_inn_id !== null) {
          this.mountHomeInnLantern(p.home_inn_id);
        }
        const key = `${p.id}:${(p.color || []).join(',')}`;
        if (this._localAvatarKey !== key && p.color) {
          this._localAvatarKey = key;
          this.scene.remove(this.playerMesh);
          this.playerMesh = createCharacterMesh({
            id: p.id,
            cloakColor: rgb(p.color),
            isPlayer: true,
          });
          this.playerMesh.position.copy(this.playerPos);
          this.playerMesh.rotation.y = this.playerYaw;
          this.playerMesh.visible = !this.firstPerson;
          this.scene.add(this.playerMesh);
        }
        continue;
      }
      seenPlayers.add(p.id);
      let entry = this.remotePlayers.get(p.id);
      if (!entry) {
        const mesh = createCharacterMesh({
          id: p.id,
          cloakColor: rgb(p.color),
          isPlayer: true,
          labelText: p.name,
        });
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
        this.disposeSubtree(entry.group);
        this.remotePlayers.delete(pid);
      }
    }

    // Sync active 3D physical mystery clues inside buildings!
    const seenClues = new Set();
    for (const cl of msg.clues || []) {
      seenClues.add(cl.id);
      let ce = this.clueMeshes.get(cl.id);
      if (!ce) {
        const g = this.buildClueMesh(cl);
        g.position.set(cl.x, cl.y, cl.z);
        g.visible = this.buildingInteriors.has(cl.b);
        this.scene.add(g);
        ce = { group: g, meta: cl };
        this.clueMeshes.set(cl.id, ce);
      } else {
        ce.meta = cl;
        if (ce.group.userData.ring) {
          const hex = cl.found ? 0x6ec284 : (cl.locked ? 0x8f7a5e : (cl.grand ? 0xd94848 : 0xf0c256));
          ce.group.userData.ring.material.color.setHex(hex);
        }
      }
    }
    for (const [cid, ce] of this.clueMeshes.entries()) {
      if (!seenClues.has(cid)) {
        this.scene.remove(ce.group);
        this.disposeSubtree(ce.group);
        this.clueMeshes.delete(cid);
      }
    }
  }

  buildClueMesh(cl) {
    const g = new THREE.Group();
    const ringHex = cl.found ? 0x6ec284 : (cl.locked ? 0x8f7a5e : (cl.grand ? 0xd94848 : 0xf0c256));
    const ringMat = new THREE.MeshBasicMaterial({
      color: ringHex,
      transparent: true,
      opacity: cl.grand ? 0.9 : 0.78,
      side: THREE.DoubleSide,
    });
    const ring = new THREE.Mesh(new THREE.RingGeometry(cl.grand ? 0.28 : 0.26, cl.grand ? 0.42 : 0.36, 20), ringMat);
    ring.rotation.x = -Math.PI / 2;
    ring.position.y = -0.06;
    g.add(ring);
    g.userData.ring = ring;

    let item;
    if (cl.k === 'patron_letter' || cl.k === 'grand_ledger' || cl.k === 'vault_cipher') {
      // Wax-sealed parchment folio with bright crimson wax seal!
      item = new THREE.Group();
      const paper = new THREE.Mesh(
        new THREE.BoxGeometry(0.42, 0.06, 0.32),
        new THREE.MeshStandardMaterial({ color: 0xf2e4c2, emissive: 0x3b2a10 })
      );
      const seal = new THREE.Mesh(
        new THREE.CylinderGeometry(0.065, 0.07, 0.04, 10),
        new THREE.MeshStandardMaterial({ color: 0xb82424, emissive: 0x4a0b0b, roughness: 0.4 })
      );
      seal.position.set(0.04, 0.04, 0.04);
      item.add(paper, seal);
    } else if (cl.k === 'signet_cache') {
      // Velvet-wrapped crimson & brass signet coffer!
      item = new THREE.Group();
      const box = new THREE.Mesh(
        new THREE.BoxGeometry(0.36, 0.22, 0.28),
        new THREE.MeshStandardMaterial({ color: 0x6b1824, emissive: 0x26060b, roughness: 0.65 })
      );
      const clasp = new THREE.Mesh(
        new THREE.BoxGeometry(0.12, 0.08, 0.30),
        new THREE.MeshStandardMaterial({ color: 0xe6b94c, metalness: 0.7, roughness: 0.25 })
      );
      clasp.position.y = 0.02;
      item.add(box, clasp);
    } else if (cl.k === 'contraband_crate') {
      item = new THREE.Mesh(new THREE.BoxGeometry(0.42, 0.34, 0.42), new THREE.MeshStandardMaterial({ color: 0x8f6234, flatShading: true }));
    } else if (cl.k === 'vial') {
      item = new THREE.Mesh(new THREE.CylinderGeometry(0.08, 0.1, 0.28, 7), new THREE.MeshStandardMaterial({ color: 0x58c47a, emissive: 0x164022 }));
    } else if (cl.k === 'bootprints') {
      item = new THREE.Mesh(new THREE.BoxGeometry(0.38, 0.04, 0.22), new THREE.MeshStandardMaterial({ color: 0x5c422c }));
    } else if (cl.k === 'guild_token') {
      item = new THREE.Mesh(new THREE.CylinderGeometry(0.16, 0.16, 0.05, 8), new THREE.MeshStandardMaterial({ color: 0xe6b94c, metalness: 0.65, roughness: 0.3 }));
    } else {
      // Ledger / sealed note parchment
      item = new THREE.Mesh(new THREE.BoxGeometry(0.36, 0.07, 0.28), new THREE.MeshStandardMaterial({ color: 0xe8d9b4, emissive: 0x2b210e }));
    }
    item.position.y = 0.08;
    g.add(item);
    g.userData.item = item;
    return g;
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
      } else if (k === 'KeyC') {
        this.sneaking = !this.sneaking;
        if (this.hooks.onToggleSneak) this.hooks.onToggleSneak(this.sneaking);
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
    let bestD = 5.2;

    // 1. Check nearby hinged exterior doors (only on Ground Floor!)
    if (this.playerFloor === 0) {
      for (const b of this.city.buildings) {
        if (b._alwaysOpen) continue;
        const d = Math.hypot(b._doorWorldX - this.playerPos.x, b._doorWorldZ - this.playerPos.z);
        if (d < 3.1 && d < bestD) {
          bestD = d;
          best = { kind: 'door', data: b, dist: d };
        }
      }
    }

    // 1a. Check nearby interior room doors on current floor!
    if (this.currentBuilding && this.currentBuilding._interiorDoors) {
      for (const idr of this.currentBuilding._interiorDoors) {
        if (idr.floor !== this.playerFloor) continue;
        const d = Math.hypot(idr.worldX - this.playerPos.x, idr.worldZ - this.playerPos.z);
        if (d < 2.65 && d < bestD) {
          bestD = d;
          best = { kind: 'idoor', data: idr, dist: d };
        }
      }
    }

    // 1b. Check nearby visible 3D physical evidence clues inside open buildings (strict floor-level Y check!)
    for (const ce of this.clueMeshes.values()) {
      if (!ce.group.visible) continue;
      if (Math.abs(ce.meta.y - this.playerPos.y) > 1.9) continue;
      const d = Math.hypot(ce.meta.x - this.playerPos.x, ce.meta.z - this.playerPos.z);
      if (d < 3.4 && d < bestD) {
        bestD = d;
        best = { kind: 'clue', data: ce.meta, dist: d };
      }
    }

    // 2. Nearby visible NPCs (strict same-floor Y check & never through solid exterior walls!)
    const curBid = this.currentBuilding ? this.currentBuilding.id : -1;
    for (const entry of this.npcMap.values()) {
      if (!entry.group.visible) continue;
      if (Math.abs(entry.curPos.y - this.playerPos.y) > 1.9) continue;
      const npcBid = entry.meta.insideBldg ?? -1;
      if (curBid !== npcBid) {
        // Only allow talking across a threshold if the building's front door is open and player is right at the door
        const bCheck = curBid >= 0 ? this.currentBuilding : this.buildingById.get(npcBid);
        if (!bCheck || !bCheck._doorOpen || Math.hypot(bCheck._doorWorldX - this.playerPos.x, bCheck._doorWorldZ - this.playerPos.z) > 2.6) {
          continue;
        }
      }
      const d = Math.hypot(entry.curPos.x - this.playerPos.x, entry.curPos.z - this.playerPos.z);
      if (d < 4.5 && d < bestD) {
        bestD = d;
        best = { kind: 'npc', data: entry.meta, dist: d };
      }
    }

    // 3. Monuments (ground-level only!)
    if (this.playerFloor === 0 && !this.currentBuilding) {
      for (const m of this.city.monuments) {
        if (Math.abs(m.y - this.playerPos.y) > 2.2) continue;
        const d = Math.hypot(m.x - this.playerPos.x, m.z - this.playerPos.z);
        if (d < 5.0 && d < bestD) {
          bestD = d;
          best = { kind: 'monument', data: m, dist: d };
        }
      }
    }

    // 4. Inside Civic Archive OR standing by your actual upstairs Room 1 bed at Home Inn / Cottage!
    if (!best && this.currentBuilding) {
      if (this.currentBuilding.kind === 'Civic Archive') {
        best = { kind: 'archive', data: this.currentBuilding, dist: 0 };
      } else if (this.homeInnId !== null && this.currentBuilding.id === this.homeInnId) {
        const b = this.currentBuilding;
        if (b.bed && b.bed.length === 3) {
          const [blx, blz, bfl] = b.bed;
          const bCos = Math.cos(b.facing);
          const bSin = Math.sin(b.facing);
          const bwx = b.x + blx * bCos + blz * bSin;
          const bwz = b.z - blx * bSin + blz * bCos;
          const distBed = Math.hypot(bwx - this.playerPos.x, bwz - this.playerPos.z);
          if (this.playerFloor === bfl && distBed < 4.2) {
            best = { kind: 'home_bed', data: b, dist: distBed };
          }
        } else {
          best = { kind: 'home_bed', data: b, dist: 0 };
        }
      }
    }
    this.nearestInteract = best;
    return best;
  }

  triggerNearestInteract() {
    const target = this.findNearestInteract();
    if (!target) {
      if (this.hooks.onToast) this.hooks.onToast('Walk up to a door, citizen, clue, or monument and press [E].');
      return;
    }
    if (target.kind === 'door') {
      this.toggleDoor(target.data);
    } else if (target.kind === 'idoor') {
      this.toggleInteriorDoor(target.data);
    } else if (target.kind === 'clue' && this.hooks.onInspectClue) {
      this.hooks.onInspectClue(target.data);
    } else if (target.kind === 'npc' && this.hooks.onTalkNpc) {
      this.hooks.onTalkNpc(target.data.id);
    } else if (target.kind === 'monument' && this.hooks.onInspectMonument) {
      this.hooks.onInspectMonument(target.data);
    } else if (target.kind === 'archive' && this.hooks.onToggleArchive) {
      this.hooks.onToggleArchive('books');
    } else if (target.kind === 'home_bed' && this.hooks.onRestAtBed) {
      this.hooks.onRestAtBed();
    }
  }

  teleportTo(x, z, faceYaw = null) {
    this.playerFloor = 0;
    this.onStaircase = false;
    const gy = this.terrainHeight(x, z);
    this.playerPos.set(x, gy, z);
    const res = this.resolveCollisions(x, z, 0.42, true, gy);
    this.playerPos.set(res.x, this.walkableHeight(res.x, res.z, gy), res.z);
    if (faceYaw !== null) this.playerYaw = faceYaw;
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
      const sprinting = !this.sneaking && (this.keys.has('ShiftLeft') || this.keys.has('ShiftRight'));
      const speed = this.sneaking ? 4.1 : sprinting ? 13.5 : 7.5;
      const len = Math.hypot(fwd, strafe);
      const nf = fwd / len;
      const ns = strafe / len;
      const sin = Math.sin(this.playerYaw);
      const cos = Math.cos(this.playerYaw);
      const dx = (sin * nf + cos * ns) * speed * dt;
      const dz = (cos * nf - sin * ns) * speed * dt;
      const res = this.resolveCollisions(this.playerPos.x + dx, this.playerPos.z + dz, 0.42, true, this.playerPos.y);
      this.playerPos.x = res.x;
      this.playerPos.z = res.z;
    }
    this.playerPos.y = this.walkableHeight(this.playerPos.x, this.playerPos.z, this.playerPos.y);

    this.playerMesh.position.copy(this.playerPos);
    this.playerMesh.rotation.y = this.playerYaw;
    this.playerMesh.scale.y = this.sneaking ? 0.78 : 1.0;

    // Send position updates to server ~10Hz
    const now = performance.now();
    if (now - this.lastMoveSent > 100 && this.hooks.onPlayerMove) {
      this.lastMoveSent = now;
      this.hooks.onPlayerMove(this.playerPos.x, this.playerPos.y, this.playerPos.z, this.playerYaw);
    }

    // Update hinged doors & door-gated interior loading FIRST so NPC indoor culling is exact
    this.streamNearbyInteriors(dt);

    // Smoothly interpolate all NPCs, cull indoor NPCs whenever their building interior is culled (closed OR >30m away!), and animate work!
    const lerpK = Math.min(1, dt * 6.5);
    const tSec = now * 0.008;
    for (const entry of this.npcMap.values()) {
      const inB = entry.meta.insideBldg;
      if (inB !== undefined && inB >= 0) {
        const visible = this.buildingInteriors.has(inB);
        entry.group.visible = visible;
        if (!visible) {
          entry.curPos.copy(entry.targetPos);
          continue;
        }
      } else {
        entry.group.visible = true;
      }

      const moved = entry.curPos.distanceToSquared(entry.targetPos) > 0.015;
      entry.curPos.lerp(entry.targetPos, lerpK);
      const phase = tSec + entry.meta.id * 1.3;
      const bob = moved ? Math.abs(Math.sin(phase)) * 0.08 : (entry.meta.isWorking ? Math.abs(Math.sin(phase * 0.9)) * 0.03 : 0);
      entry.group.position.set(entry.curPos.x, entry.curPos.y + bob, entry.curPos.z);
      entry.group.rotation.y = entry.yaw;

      const la = entry.group.userData.leftArm;
      const ra = entry.group.userData.rightArm;
      if (la && ra) {
        if (entry.meta.carriedItem) {
          // Hold arms forward carrying crate / bread / basket / firewood / water bucket!
          la.rotation.x = -0.95;
          ra.rotation.x = -0.95;
        } else if (moved) {
          la.rotation.x = Math.sin(phase) * 0.55;
          ra.rotation.x = -Math.sin(phase) * 0.55;
        } else if (entry.meta.isWorking) {
          la.rotation.x = -0.55 + Math.sin(phase * 1.1) * 0.25;
          ra.rotation.x = -0.85 + Math.sin(phase * 1.45) * 0.48;
        } else {
          la.rotation.x = 0;
          ra.rotation.x = 0;
        }
      }
    }
    for (const entry of this.remotePlayers.values()) {
      entry.curPos.lerp(entry.targetPos, lerpK);
      entry.group.position.copy(entry.curPos);
      entry.group.rotation.y = entry.yaw;
    }

    // Update visibility & subtle pulse animation on 3D physical evidence clues
    for (const ce of this.clueMeshes.values()) {
      const vis = this.buildingInteriors.has(ce.meta.b);
      ce.group.visible = vis;
      if (vis && ce.group.userData.item) {
        ce.group.userData.item.rotation.y = now * 0.0014;
        ce.group.userData.item.position.y = 0.08 + Math.sin(now * 0.004) * 0.035;
      }
    }

    const near = this.findNearestInteract();
    if (this.hooks.onContextUpdate) {
      this.hooks.onContextUpdate({
        building: this.currentBuilding,
        floor: this.playerFloor,
        nearest: near,
        firstPerson: this.firstPerson,
      });
    }

    // Update camera (Auto-tightening 3rd-Person indoors & on stairs with strict ceiling/wall clamping!)
    const crouchDrop = this.sneaking ? 0.42 : 0.0;
    const sin = Math.sin(this.playerYaw);
    const cos = Math.cos(this.playerYaw);
    if (this.firstPerson) {
      const eyeY = this.playerPos.y + 1.62 - crouchDrop;
      this.camera.position.set(this.playerPos.x, eyeY, this.playerPos.z);
      this.camera.lookAt(
        this.playerPos.x + sin * 8,
        eyeY - Math.sin(this.camPitch) * 6,
        this.playerPos.z + cos * 8
      );
    } else {
      const targetDist = this.onStaircase ? 1.85 : this.currentBuilding ? 2.45 : 7.4;
      this._smoothCamDist += (targetDist - this._smoothCamDist) * Math.min(1, dt * 8);
      const camH = (this.currentBuilding ? (this.onStaircase ? 1.75 : 1.95) : (2.4 + Math.sin(this.camPitch) * 4.5)) - crouchDrop * 0.6;
      const horiz = Math.cos(this.camPitch) * this._smoothCamDist;
      let cx = this.playerPos.x - sin * horiz;
      let cz = this.playerPos.z - cos * horiz;
      const camRes = this.resolveCollisions(cx, cz, 0.34, !!this.currentBuilding, this.playerPos.y);
      cx = camRes.x;
      cz = camRes.z;
      const groundAtCam = this.terrainHeight(cx, cz);
      let camY = Math.max(groundAtCam + 0.55, this.playerPos.y + Math.max(1.05, camH));
      if (this.currentBuilding) {
        const b = this.currentBuilding;
        const ceilFl = (b.upper_layout === 'mezzanine' && this.playerFloor === 0) ? 2 : (this.playerFloor + 1);
        const ceilY = b.y + ceilFl * b.fh - 0.32;
        camY = Math.min(camY, ceilY);
      }
      this.camera.position.set(cx, camY, cz);
      this.camera.lookAt(this.playerPos.x, this.playerPos.y + 1.45 - crouchDrop, this.playerPos.z);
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
    for (const b of this.city.buildings) {
      if (this.buildingInteriors.has(b.id)) this.unloadInterior(b);
    }
    this.disposeSubtree(this.scene);
  }
}
