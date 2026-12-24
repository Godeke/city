import * as THREE from '/vendor/three.module.min.js';
import { getCityTextures } from '/js/views/textures.js';

const TEX = getCityTextures();

// Shared stylized painterly low-poly material library (albedo + bump relief)
const MAT = {
  oak: new THREE.MeshStandardMaterial({ color: 0x8a6440, map: TEX.woodWall.map, bumpMap: TEX.woodWall.bumpMap, bumpScale: 0.03, roughness: 0.86 }),
  darkOak: new THREE.MeshStandardMaterial({ color: 0x5c402a, map: TEX.woodWall.map, bumpMap: TEX.woodWall.bumpMap, bumpScale: 0.035, roughness: 0.88 }),
  pine: new THREE.MeshStandardMaterial({ color: 0xbd986c, map: TEX.woodWall.map, bumpMap: TEX.woodWall.bumpMap, bumpScale: 0.025, roughness: 0.84 }),
  stone: new THREE.MeshStandardMaterial({ color: 0x908d86, map: TEX.ashlarStone.map, bumpMap: TEX.ashlarStone.bumpMap, bumpScale: 0.045, roughness: 0.9 }),
  darkStone: new THREE.MeshStandardMaterial({ color: 0x625f5a, map: TEX.rampartStone.map, bumpMap: TEX.rampartStone.bumpMap, bumpScale: 0.05, roughness: 0.93 }),
  brick: new THREE.MeshStandardMaterial({ color: 0xd08868, map: TEX.brick.map, bumpMap: TEX.brick.bumpMap, bumpScale: 0.045, roughness: 0.86 }),
  iron: new THREE.MeshStandardMaterial({ color: 0x363a42, flatShading: true, metalness: 0.55, roughness: 0.45 }),
  steel: new THREE.MeshStandardMaterial({ color: 0x9aa4b0, flatShading: true, metalness: 0.65, roughness: 0.35 }),
  brass: new THREE.MeshStandardMaterial({ color: 0xd4a64a, flatShading: true, metalness: 0.55, roughness: 0.38 }),
  ember: new THREE.MeshStandardMaterial({ color: 0xff8c24, emissive: 0xe64b0e, emissiveIntensity: 1.1 }),
  flame: new THREE.MeshStandardMaterial({ color: 0xffc84a, emissive: 0xf57c16, emissiveIntensity: 1.2 }),
  coal: new THREE.MeshStandardMaterial({ color: 0x202226, flatShading: true, roughness: 0.95 }),
  water: new THREE.MeshStandardMaterial({ color: 0x225a7a, roughness: 0.25, metalness: 0.1 }),
  indigo: new THREE.MeshStandardMaterial({ color: 0x2a3b7c, roughness: 0.4 }),
  flour: new THREE.MeshStandardMaterial({ color: 0xebe4d4, flatShading: true, roughness: 0.96 }),
  bread: new THREE.MeshStandardMaterial({ color: 0xc98a42, flatShading: true, roughness: 0.82 }),
  linen: new THREE.MeshStandardMaterial({ color: 0xd8cdb8, flatShading: true, roughness: 0.92 }),
  crimson: new THREE.MeshStandardMaterial({ color: 0x9c3832, flatShading: true, roughness: 0.86 }),
  forest: new THREE.MeshStandardMaterial({ color: 0x3a6e42, flatShading: true, roughness: 0.86 }),
  navy: new THREE.MeshStandardMaterial({ color: 0x2d4a73, flatShading: true, roughness: 0.86 }),
  ochre: new THREE.MeshStandardMaterial({ color: 0xc7963e, flatShading: true, roughness: 0.86 }),
  lavender: new THREE.MeshStandardMaterial({ color: 0x7b5ea3, flatShading: true, roughness: 0.85 }),
  glassGreen: new THREE.MeshStandardMaterial({ color: 0x4ec982, emissive: 0x103820, roughness: 0.2 }),
  glassAmber: new THREE.MeshStandardMaterial({ color: 0xe8a43a, emissive: 0x452605, roughness: 0.2 }),
  glassBlue: new THREE.MeshStandardMaterial({ color: 0x56a8e8, emissive: 0x0d2842, roughness: 0.2 }),
  parchment: new THREE.MeshStandardMaterial({ color: 0xf2e8cf, flatShading: true, roughness: 0.9 }),
};
for (const m of Object.values(MAT)) {
  m.userData = { shared: true };
}

function box(w, h, d, mat, x = 0, y = 0, z = 0) {
  const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), mat);
  m.position.set(x, y, z);
  return m;
}

function cyl(rt, rb, h, segs, mat, x = 0, y = 0, z = 0) {
  const m = new THREE.Mesh(new THREE.CylinderGeometry(rt, rb, h, segs), mat);
  m.position.set(x, y, z);
  return m;
}

function addLegs(g, w, d, h, thick, mat) {
  const ox = w * 0.5 - thick;
  const oz = d * 0.5 - thick;
  g.add(
    box(thick, h, thick, mat, -ox, h * 0.5, -oz),
    box(thick, h, thick, mat, ox, h * 0.5, -oz),
    box(thick, h, thick, mat, -ox, h * 0.5, oz),
    box(thick, h, thick, mat, ox, h * 0.5, oz)
  );
}

export function buildPropMesh(prop, floorYOffset = 0) {
  const g = new THREE.Group();
  const k = prop.k;

  if (k === 'forge') {
    g.add(
      box(2.1, 0.95, 1.2, MAT.stone, 0, 0.475, 0),
      box(1.4, 0.14, 0.78, MAT.ember, -0.1, 0.98, 0.06),
      box(0.55, 0.28, 0.45, MAT.coal, -0.45, 1.05, 0.08),
      // Sloped stone chimney hood
      box(1.9, 1.35, 0.95, MAT.darkStone, 0, 2.25, -0.1),
      box(0.24, 0.9, 0.24, MAT.stone, -0.82, 1.35, 0.35),
      box(0.24, 0.9, 0.24, MAT.stone, 0.82, 1.35, 0.35),
      // Wooden bellows on right
      box(0.45, 0.22, 0.7, MAT.darkOak, 0.85, 1.12, 0.1),
      box(0.35, 0.12, 0.52, MAT.crimson, 0.85, 1.24, 0.08)
    );
    const fl = new THREE.Mesh(new THREE.ConeGeometry(0.22, 0.45, 5), MAT.flame);
    fl.position.set(-0.05, 1.22, 0.06);
    g.add(fl);
  } else if (k === 'anvil') {
    g.add(
      cyl(0.32, 0.36, 0.52, 8, MAT.darkOak, 0, 0.26, 0),
      box(0.52, 0.12, 0.32, MAT.iron, 0, 0.58, 0),
      box(0.36, 0.18, 0.22, MAT.iron, 0, 0.72, 0),
      box(0.66, 0.14, 0.28, MAT.steel, -0.04, 0.87, 0)
    );
    const horn = new THREE.Mesh(new THREE.ConeGeometry(0.11, 0.36, 6), MAT.steel);
    horn.rotation.z = -Math.PI / 2;
    horn.position.set(0.44, 0.87, 0);
    g.add(horn);
  } else if (k === 'quench_trough') {
    g.add(
      box(1.1, 0.55, 0.62, MAT.darkOak, 0, 0.28, 0),
      box(0.96, 0.06, 0.48, MAT.water, 0, 0.54, 0)
    );
  } else if (k === 'bakery_oven') {
    g.add(
      box(2.2, 0.9, 1.4, MAT.stone, 0, 0.45, 0),
      new THREE.Mesh(new THREE.SphereGeometry(0.98, 10, 7, 0, Math.PI * 2, 0, Math.PI * 0.55), MAT.brick)
    );
    g.children[1].position.set(0, 0.88, -0.05);
    g.add(
      box(0.75, 0.55, 0.35, MAT.darkStone, 0, 1.15, 0.65),
      box(0.52, 0.32, 0.18, MAT.ember, 0, 1.08, 0.78),
      cyl(0.22, 0.26, 1.2, 7, MAT.brick, 0, 2.15, -0.25),
      // Baker's wooden peel leaning against side
      box(0.34, 0.05, 0.42, MAT.pine, 1.12, 0.24, 0.55),
      cyl(0.03, 0.03, 1.65, 5, MAT.pine, 1.12, 1.05, 0.42)
    );
  } else if (k === 'kneading_table') {
    addLegs(g, 1.85, 0.95, 0.84, 0.09, MAT.darkOak);
    g.add(
      box(1.9, 0.1, 1.0, MAT.pine, 0, 0.88, 0),
      box(0.9, 0.02, 0.55, MAT.flour, -0.25, 0.94, 0),
      new THREE.Mesh(new THREE.SphereGeometry(0.16, 7, 5), MAT.flour),
      new THREE.Mesh(new THREE.SphereGeometry(0.15, 7, 5), MAT.bread),
      new THREE.Mesh(new THREE.SphereGeometry(0.15, 7, 5), MAT.bread),
      cyl(0.04, 0.04, 0.44, 6, MAT.oak, -0.58, 0.96, 0.15)
    );
    g.children[6].scale.set(1.3, 0.55, 0.9);
    g.children[6].position.set(-0.2, 0.98, 0.02);
    g.children[7].scale.set(1.3, 0.65, 0.9);
    g.children[7].position.set(0.45, 0.98, -0.15);
    g.children[8].scale.set(1.3, 0.65, 0.9);
    g.children[8].position.set(0.55, 0.98, 0.18);
    g.children[9].rotation.z = Math.PI / 2;
  } else if (k === 'loom') {
    g.add(
      box(0.12, 2.1, 0.12, MAT.darkOak, -0.82, 1.05, -0.25),
      box(0.12, 2.1, 0.12, MAT.darkOak, 0.82, 1.05, -0.25),
      box(0.12, 1.3, 0.12, MAT.darkOak, -0.82, 0.65, 0.32),
      box(0.12, 1.3, 0.12, MAT.darkOak, 0.82, 0.65, 0.32),
      box(1.8, 0.12, 0.14, MAT.oak, 0, 2.02, -0.25),
      box(1.8, 0.14, 0.14, MAT.oak, 0, 0.82, 0.32),
      // Woven colorful tapestry + warp threads
      box(1.42, 0.88, 0.04, MAT.crimson, 0, 1.2, -0.1),
      box(1.42, 0.24, 0.05, MAT.ochre, 0, 1.35, -0.09),
      box(1.42, 0.45, 0.02, MAT.linen, 0, 1.76, -0.2)
    );
  } else if (k === 'spinning_wheel') {
    g.add(
      box(0.85, 0.08, 0.32, MAT.oak, 0, 0.48, 0),
      box(0.07, 0.48, 0.07, MAT.darkOak, -0.32, 0.24, 0),
      box(0.07, 0.48, 0.07, MAT.darkOak, 0.32, 0.24, 0.1),
      box(0.07, 0.48, 0.07, MAT.darkOak, 0.32, 0.24, -0.1),
      new THREE.Mesh(new THREE.TorusGeometry(0.36, 0.035, 6, 14), MAT.darkOak),
      cyl(0.03, 0.03, 0.65, 5, MAT.pine, -0.32, 0.82, 0),
      new THREE.Mesh(new THREE.SphereGeometry(0.11, 6, 5), MAT.linen)
    );
    g.children[4].position.set(0.24, 0.88, 0);
    g.children[6].position.set(-0.32, 1.12, 0);
  } else if (k === 'cloth_rack') {
    g.add(
      box(0.1, 1.65, 0.55, MAT.darkOak, -0.78, 0.82, 0),
      box(0.1, 1.65, 0.55, MAT.darkOak, 0.78, 0.82, 0),
      box(1.6, 0.08, 0.5, MAT.oak, 0, 0.52, 0),
      box(1.6, 0.08, 0.5, MAT.oak, 0, 1.05, 0),
      box(1.6, 0.08, 0.5, MAT.oak, 0, 1.56, 0)
    );
    const mats = [MAT.crimson, MAT.navy, MAT.ochre, MAT.forest, MAT.lavender, MAT.linen];
    for (let i = 0; i < 6; i++) {
      const roll = cyl(0.11, 0.11, 0.44, 7, mats[i], -0.46 + (i % 3) * 0.46, i < 3 ? 0.68 : 1.2, 0);
      roll.rotation.x = Math.PI / 2;
      g.add(roll);
    }
  } else if (k === 'dye_vat') {
    g.add(
      cyl(0.52, 0.46, 0.82, 10, MAT.darkOak, 0, 0.41, 0),
      cyl(0.46, 0.46, 0.05, 10, MAT.indigo, 0, 0.8, 0),
      box(0.07, 1.15, 0.05, MAT.pine, 0.14, 0.92, 0)
    );
  } else if (k === 'workbench') {
    addLegs(g, 2.0, 0.82, 0.84, 0.1, MAT.darkOak);
    g.add(
      box(2.1, 0.12, 0.88, MAT.oak, 0, 0.88, 0),
      box(1.9, 0.07, 0.68, MAT.darkOak, 0, 0.25, 0),
      // Front vise + hand plane + mallet
      box(0.32, 0.18, 0.14, MAT.iron, -0.68, 0.82, 0.48),
      box(0.28, 0.11, 0.12, MAT.pine, 0.15, 0.99, 0.05),
      box(0.24, 0.14, 0.14, MAT.darkOak, 0.62, 1.01, -0.1)
    );
  } else if (k === 'sawhorse') {
    g.add(
      box(1.1, 0.1, 0.12, MAT.darkOak, -0.5, 0.72, 0),
      box(1.1, 0.1, 0.12, MAT.darkOak, 0.5, 0.72, 0),
      box(0.08, 0.75, 0.08, MAT.oak, -0.5, 0.36, -0.22),
      box(0.08, 0.75, 0.08, MAT.oak, -0.5, 0.36, 0.22),
      box(0.08, 0.75, 0.08, MAT.oak, 0.5, 0.36, -0.22),
      box(0.08, 0.75, 0.08, MAT.oak, 0.5, 0.36, 0.22),
      // Long oak plank resting across trestles
      box(1.88, 0.09, 0.34, MAT.pine, 0, 0.81, 0)
    );
  } else if (k === 'timber_stack') {
    for (let r = 0; r < 3; r++) {
      for (let c = 0; c < 3; c++) {
        g.add(box(1.75, 0.18, 0.26, r % 2 === 0 ? MAT.pine : MAT.oak, 0, 0.1 + r * 0.2, -0.3 + c * 0.3));
      }
    }
  } else if (k === 'tool_rack' || k === 'weapon_rack') {
    g.add(
      box(1.55, 1.65, 0.12, MAT.darkOak, 0, 0.84, -0.14),
      box(1.55, 0.12, 0.44, MAT.oak, 0, 0.08, 0.04)
    );
    const count = 4;
    for (let i = 0; i < count; i++) {
      const x = -0.54 + i * 0.36;
      g.add(
        cyl(0.025, 0.025, 1.45, 5, MAT.pine, x, 0.86, 0.06),
        box(0.12, 0.32, 0.03, MAT.steel, x, 1.5, 0.06)
      );
    }
    if (k === 'weapon_rack') {
      const shield = cyl(0.32, 0.32, 0.05, 8, MAT.navy, 0, 0.62, 0.16);
      shield.rotation.x = Math.PI / 2;
      g.add(shield);
    }
  } else if (k === 'alembic_bench') {
    addLegs(g, 2.05, 0.82, 0.84, 0.09, MAT.darkOak);
    g.add(
      box(2.15, 0.1, 0.88, MAT.oak, 0, 0.88, 0),
      // Brass burner + glass alembic + colorful potion bottles + mortar
      cyl(0.14, 0.16, 0.18, 7, MAT.brass, -0.55, 1.02, 0),
      new THREE.Mesh(new THREE.SphereGeometry(0.2, 8, 6), MAT.glassGreen),
      cyl(0.07, 0.09, 0.24, 7, MAT.glassAmber, 0.1, 1.05, -0.12),
      cyl(0.06, 0.08, 0.22, 7, MAT.glassBlue, 0.32, 1.04, 0.06),
      cyl(0.07, 0.09, 0.26, 7, MAT.glassGreen, 0.55, 1.06, -0.08),
      cyl(0.15, 0.11, 0.14, 8, MAT.stone, 0.8, 1.0, 0.14)
    );
    g.children[6].position.set(-0.55, 1.24, 0);
  } else if (k === 'apothecary_cabinet') {
    g.add(
      box(1.85, 1.05, 0.55, MAT.darkOak, 0, 0.525, 0),
      box(1.85, 1.05, 0.36, MAT.oak, 0, 1.56, -0.08)
    );
    const jars = [MAT.glassGreen, MAT.glassAmber, MAT.glassBlue, MAT.lavender, MAT.crimson];
    for (let i = 0; i < 5; i++) {
      g.add(cyl(0.08, 0.08, 0.22, 6, jars[i], -0.68 + i * 0.34, 1.28, 0.02));
      g.add(cyl(0.07, 0.07, 0.2, 6, jars[(i + 2) % 5], -0.68 + i * 0.34, 1.72, 0.02));
    }
  } else if (k === 'herb_rack') {
    g.add(
      box(0.08, 1.85, 0.4, MAT.darkOak, -0.78, 0.92, 0),
      box(0.08, 1.85, 0.4, MAT.darkOak, 0.78, 0.92, 0),
      box(1.62, 0.08, 0.08, MAT.oak, 0, 1.76, 0),
      box(1.62, 0.08, 0.08, MAT.oak, 0, 1.15, 0)
    );
    const herbMats = [MAT.forest, MAT.lavender, MAT.ochre, MAT.forest, MAT.lavender];
    for (let i = 0; i < 5; i++) {
      const bun = new THREE.Mesh(new THREE.ConeGeometry(0.11, 0.38, 5), herbMats[i]);
      bun.rotation.x = Math.PI;
      bun.position.set(-0.56 + i * 0.28, 1.52, 0);
      g.add(bun);
    }
  } else if (k === 'bar_counter' || k === 'counter') {
    const w = k === 'bar_counter' ? 3.1 : 2.1;
    g.add(
      box(w, 0.96, 0.76, MAT.darkOak, 0, 0.48, 0),
      box(w + 0.14, 0.1, 0.9, MAT.oak, 0, 1.0, 0)
    );
    if (k === 'bar_counter') {
      g.add(
        cyl(0.03, 0.03, w, 6, MAT.brass, 0, 0.18, 0.46),
        cyl(0.07, 0.08, 0.18, 6, MAT.steel, -0.7, 1.14, 0.08),
        cyl(0.07, 0.08, 0.18, 6, MAT.steel, -0.45, 1.14, -0.05),
        cyl(0.18, 0.18, 0.36, 8, MAT.oak, 0.95, 1.22, -0.1)
      );
      g.children[2].rotation.z = Math.PI / 2;
      g.children[5].rotation.x = Math.PI / 2;
    } else {
      // Brass balance scale + parchment ledger
      g.add(
        cyl(0.03, 0.08, 0.36, 6, MAT.brass, -0.45, 1.22, 0),
        box(0.42, 0.03, 0.03, MAT.brass, -0.45, 1.38, 0),
        box(0.38, 0.04, 0.3, MAT.parchment, 0.38, 1.07, 0.05)
      );
    }
  } else if (k === 'keg_rack') {
    g.add(
      box(1.75, 0.65, 0.65, MAT.darkOak, 0, 0.32, 0)
    );
    for (let i = -1; i <= 1; i++) {
      const keg = cyl(0.24, 0.24, 0.62, 8, MAT.oak, i * 0.54, 0.84, 0);
      keg.rotation.x = Math.PI / 2;
      g.add(keg);
    }
  } else if (k === 'market_stall') {
    addLegs(g, 2.15, 0.95, 0.85, 0.09, MAT.darkOak);
    g.add(
      box(2.25, 0.1, 1.05, MAT.oak, 0, 0.88, 0),
      // 4 canopy posts + angled crimson/linen striped awning
      box(0.08, 1.45, 0.08, MAT.pine, -1.04, 1.6, -0.46),
      box(0.08, 1.45, 0.08, MAT.pine, 1.04, 1.6, -0.46),
      box(0.08, 1.25, 0.08, MAT.pine, -1.04, 1.5, 0.46),
      box(0.08, 1.25, 0.08, MAT.pine, 1.04, 1.5, 0.46)
    );
    const awning = box(2.36, 0.07, 1.22, MAT.crimson, 0, 2.24, 0);
    awning.rotation.x = 0.18;
    const stripe = box(0.75, 0.08, 1.23, MAT.linen, 0, 2.25, 0);
    stripe.rotation.x = 0.18;
    g.add(
      awning,
      stripe,
      box(0.45, 0.26, 0.38, MAT.pine, -0.62, 1.06, 0.08),
      cyl(0.22, 0.18, 0.24, 7, MAT.ochre, 0.05, 1.05, 0),
      box(0.45, 0.24, 0.38, MAT.bread, 0.65, 1.05, 0.05)
    );
  } else if (k === 'bookshelf' || k === 'shelf') {
    const w = k === 'bookshelf' ? 1.95 : 1.55;
    g.add(
      box(w, 2.15, 0.48, MAT.darkOak, 0, 1.075, -0.02)
    );
    const bookColors = [MAT.crimson, MAT.navy, MAT.forest, MAT.ochre, MAT.lavender];
    for (let row = 0; row < 4; row++) {
      const y = 0.38 + row * 0.46;
      g.add(box(w - 0.12, 0.05, 0.46, MAT.oak, 0, y - 0.14, 0.04));
      if (k === 'bookshelf') {
        for (let b = 0; b < 7; b++) {
          const bx = -(w * 0.42) + b * ((w * 0.84) / 6.2);
          g.add(box(0.14, 0.32, 0.28, bookColors[(row * 3 + b) % bookColors.length], bx, y + 0.04, 0.12));
        }
      } else {
        for (let b = 0; b < 4; b++) {
          const bx = -(w * 0.34) + b * 0.34;
          g.add(box(0.24, 0.16, 0.22, MAT.bread, bx, y, 0.12));
        }
      }
    }
  } else if (k === 'lectern') {
    g.add(
      box(0.65, 0.12, 0.55, MAT.darkOak, 0, 0.06, 0),
      box(0.22, 1.05, 0.22, MAT.darkOak, 0, 0.58, 0)
    );
    const top = box(0.86, 0.08, 0.62, MAT.oak, 0, 1.16, 0.04);
    top.rotation.x = 0.35;
    const book = box(0.56, 0.06, 0.4, MAT.parchment, 0, 1.22, 0.06);
    book.rotation.x = 0.35;
    g.add(top, book);
  } else if (k === 'writing_desk' || k === 'dining_table' || k === 'council_table' || k === 'table') {
    const w = k === 'council_table' ? 2.0 : (k === 'writing_desk' ? 1.45 : 1.55);
    const d = k === 'council_table' ? 3.1 : (k === 'writing_desk' ? 0.78 : 0.96);
    addLegs(g, w - 0.12, d - 0.12, 0.78, 0.09, MAT.darkOak);
    g.add(box(w, 0.09, d, MAT.oak, 0, 0.82, 0));
    if (k === 'writing_desk') {
      g.add(
        box(0.45, 0.02, 0.32, MAT.parchment, -0.1, 0.88, 0),
        cyl(0.05, 0.05, 0.1, 6, MAT.coal, 0.28, 0.91, -0.12),
        cyl(0.04, 0.05, 0.22, 6, MAT.brass, 0.48, 0.97, -0.18)
      );
    } else if (k === 'council_table') {
      g.add(
        box(0.75, 0.02, d - 0.3, MAT.crimson, 0, 0.87, 0),
        box(0.55, 0.03, 0.75, MAT.parchment, 0, 0.89, 0.2),
        cyl(0.05, 0.09, 0.35, 6, MAT.brass, 0, 1.04, -0.95)
      );
    } else {
      g.add(
        cyl(0.15, 0.15, 0.04, 8, MAT.linen, -0.32, 0.88, 0),
        cyl(0.14, 0.14, 0.04, 8, MAT.linen, 0.32, 0.88, 0.05),
        cyl(0.09, 0.11, 0.22, 7, MAT.brick, 0.02, 0.97, -0.12)
      );
    }
  } else if (k === 'chair') {
    addLegs(g, 0.46, 0.46, 0.46, 0.05, MAT.darkOak);
    g.add(
      box(0.48, 0.06, 0.48, MAT.oak, 0, 0.48, 0),
      box(0.05, 0.56, 0.05, MAT.darkOak, -0.2, 0.76, -0.21),
      box(0.05, 0.56, 0.05, MAT.darkOak, 0.2, 0.76, -0.21),
      box(0.46, 0.14, 0.05, MAT.oak, 0, 0.94, -0.21),
      box(0.46, 0.1, 0.05, MAT.oak, 0, 0.72, -0.21)
    );
  } else if (k === 'stool') {
    g.add(
      cyl(0.22, 0.22, 0.07, 8, MAT.oak, 0, 0.48, 0),
      box(0.05, 0.48, 0.05, MAT.darkOak, -0.12, 0.24, -0.12),
      box(0.05, 0.48, 0.05, MAT.darkOak, 0.12, 0.24, -0.12),
      box(0.05, 0.48, 0.05, MAT.darkOak, 0, 0.24, 0.14)
    );
  } else if (k === 'bench') {
    g.add(
      box(1.25, 0.08, 0.4, MAT.oak, 0, 0.46, 0),
      box(0.08, 0.44, 0.36, MAT.darkOak, -0.5, 0.22, 0),
      box(0.08, 0.44, 0.36, MAT.darkOak, 0.5, 0.22, 0)
    );
  } else if (k === 'bed') {
    g.add(
      box(1.2, 0.36, 1.98, MAT.darkOak, 0, 0.22, 0),
      box(1.22, 0.95, 0.12, MAT.darkOak, 0, 0.48, -0.94),
      box(1.08, 0.18, 1.82, MAT.linen, 0, 0.48, 0.02),
      box(1.1, 0.16, 1.25, MAT.crimson, 0, 0.56, 0.26),
      box(0.76, 0.15, 0.36, MAT.flour, 0, 0.62, -0.62)
    );
  } else if (k === 'wardrobe') {
    g.add(
      box(1.1, 1.95, 0.52, MAT.darkOak, 0, 0.975, 0),
      box(0.04, 0.12, 0.04, MAT.brass, -0.08, 1.0, 0.28),
      box(0.04, 0.12, 0.04, MAT.brass, 0.08, 1.0, 0.28)
    );
  } else if (k === 'hearth') {
    g.add(
      box(1.45, 1.65, 0.72, MAT.stone, 0, 0.825, 0),
      box(1.6, 0.12, 0.82, MAT.darkOak, 0, 1.68, 0.02),
      box(0.82, 0.68, 0.45, MAT.coal, 0, 0.36, 0.16),
      box(0.55, 0.14, 0.25, MAT.ember, 0, 0.2, 0.22)
    );
    const fl = new THREE.Mesh(new THREE.ConeGeometry(0.22, 0.48, 5), MAT.flame);
    fl.position.set(0, 0.45, 0.22);
    g.add(fl);
  } else if (k === 'coal_bin') {
    g.add(
      box(0.95, 0.62, 0.85, MAT.darkOak, 0, 0.31, 0),
      box(0.82, 0.22, 0.72, MAT.coal, 0, 0.64, 0)
    );
  } else if (k === 'flour_sacks') {
    for (const [sx, sy, sz, sc] of [[-0.22, 0.34, 0, 1], [0.24, 0.32, 0.08, 0.95], [0, 0.3, -0.22, 0.9]]) {
      const s = new THREE.Mesh(new THREE.SphereGeometry(0.28 * sc, 7, 6), MAT.linen);
      s.scale.set(1, 1.35, 0.9);
      s.position.set(sx, sy, sz);
      g.add(s);
    }
  } else if (k === 'barrel') {
    g.add(
      cyl(0.32, 0.34, 0.86, 8, MAT.oak, 0, 0.43, 0),
      cyl(0.35, 0.35, 0.06, 8, MAT.iron, 0, 0.22, 0),
      cyl(0.35, 0.35, 0.06, 8, MAT.iron, 0, 0.65, 0)
    );
  } else if (k === 'rug') {
    g.add(
      box(prop.w || 2.0, 0.025, prop.d || 2.4, MAT.crimson, 0, 0.155, 0),
      box((prop.w || 2.0) - 0.35, 0.03, (prop.d || 2.4) - 0.35, MAT.ochre, 0, 0.158, 0)
    );
  } else if (k === 'rubble_pile') {
    g.add(
      box(0.85, 0.45, 0.72, MAT.stone, -0.2, 0.22, 0.1),
      box(0.62, 0.62, 0.55, MAT.darkStone, 0.28, 0.31, -0.15),
      box(0.42, 0.3, 0.4, MAT.stone, 0.05, 0.55, 0.12)
    );
  } else if (k === 'ancient_altar') {
    g.add(
      box(1.35, 0.25, 0.85, MAT.darkStone, 0, 0.125, 0),
      box(1.05, 0.72, 0.62, MAT.stone, 0, 0.6, 0),
      box(1.22, 0.12, 0.76, MAT.stone, 0, 1.0, 0)
    );
  } else {
    // Detailed strapped wooden crate fallback
    g.add(
      box(0.88, 0.8, 0.88, MAT.pine, 0, 0.4, 0),
      box(0.92, 0.12, 0.92, MAT.oak, 0, 0.74, 0),
      box(0.92, 0.12, 0.92, MAT.oak, 0, 0.08, 0)
    );
  }

  g.position.set(prop.x, 0.14 + floorYOffset, prop.z);
  g.rotation.y = prop.r;
  return g;
}
