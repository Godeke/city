import * as THREE from '/vendor/three.module.min.js';

function makeRng(seed) {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

function makeCanvas(size = 256) {
  const c = document.createElement('canvas');
  c.width = size;
  c.height = size;
  return [c, c.getContext('2d')];
}

function finishTexture(canvas, isColor = true) {
  const tex = new THREE.CanvasTexture(canvas);
  tex.wrapS = THREE.RepeatWrapping;
  tex.wrapT = THREE.RepeatWrapping;
  tex.anisotropy = 4;
  if (isColor && THREE.SRGBColorSpace) {
    tex.colorSpace = THREE.SRGBColorSpace;
  }
  tex.needsUpdate = true;
  return tex;
}

function genAshlarStone(seed, heavy = false) {
  const size = 256;
  const [ac, a] = makeCanvas(size);
  const [bc, b] = makeCanvas(size);
  const rng = makeRng(seed);

  // Neutral mortar base (so material.color tints cleanly!)
  a.fillStyle = heavy ? '#8c8a84' : '#b2aea6';
  a.fillRect(0, 0, size, size);
  b.fillStyle = '#383838';
  b.fillRect(0, 0, size, size);

  const rows = heavy ? 6 : 8;
  const rowH = size / rows;
  const mortar = heavy ? 3.2 : 2.4;

  for (let r = 0; r < rows; r++) {
    const cols = heavy ? (3 + (r % 2)) : (4 + (r % 2));
    const offset = (r % 2) * (size / (cols * 2));
    const colW = size / cols;
    const y = r * rowH;

    for (let c = -1; c <= cols; c++) {
      const x = c * colW + offset;
      const shade = Math.round((heavy ? 182 : 212) + (rng() - 0.5) * 34);
      const warm = Math.round((rng() - 0.45) * 14);
      a.fillStyle = `rgb(${shade + warm}, ${shade}, ${shade - warm})`;
      a.fillRect(x + mortar * 0.5, y + mortar * 0.5, colW - mortar, rowH - mortar);

      // Subtle painterly chisel & edge highlight
      a.fillStyle = 'rgba(255,255,255,0.09)';
      a.fillRect(x + mortar * 0.5, y + mortar * 0.5, colW - mortar, 3);
      a.fillStyle = 'rgba(0,0,0,0.09)';
      a.fillRect(x + mortar * 0.5, y + rowH - mortar * 0.5 - 3, colW - mortar, 3);

      // Occasional subtle moss dab on heavy ramparts
      if (heavy && rng() < 0.22) {
        a.fillStyle = 'rgba(92, 118, 72, 0.24)';
        a.fillRect(x + mortar, y + rowH - mortar - 7, colW * 0.45, 6);
      }

      // Bump height per stone
      const bh = Math.round(188 + (rng() - 0.5) * 36);
      b.fillStyle = `rgb(${bh},${bh},${bh})`;
      b.fillRect(x + mortar, y + mortar, colW - mortar * 2, rowH - mortar * 2);
    }
  }

  // Soft painterly grain pass
  for (let i = 0; i < 420; i++) {
    const gx = rng() * size;
    const gy = rng() * size;
    const gw = 4 + rng() * 14;
    a.fillStyle = rng() < 0.5 ? 'rgba(255,255,255,0.04)' : 'rgba(0,0,0,0.05)';
    a.fillRect(gx, gy, gw, 2);
  }

  return { map: finishTexture(ac, true), bumpMap: finishTexture(bc, false) };
}

function genHalfTimber(seed) {
  const size = 256;
  const [ac, a] = makeCanvas(size);
  const [bc, b] = makeCanvas(size);
  const rng = makeRng(seed);

  // Warm bright lime-plaster infill (neutral so building uc color tints it cleanly)
  a.fillStyle = '#e8e2d6';
  a.fillRect(0, 0, size, size);
  b.fillStyle = '#9a9a9a';
  b.fillRect(0, 0, size, size);

  // Painterly plaster trowel strokes
  for (let i = 0; i < 360; i++) {
    const x = rng() * size;
    const y = rng() * size;
    a.fillStyle = rng() < 0.5 ? 'rgba(255,255,255,0.08)' : 'rgba(130,115,95,0.07)';
    a.fillRect(x, y, 10 + rng() * 24, 4 + rng() * 8);
    b.fillStyle = rng() < 0.5 ? 'rgba(180,180,180,0.12)' : 'rgba(120,120,120,0.12)';
    b.fillRect(x, y, 8 + rng() * 16, 4 + rng() * 8);
  }

  // Dark oak framing beams (horizontal sills, vertical posts, and classic corner braces)
  const drawBeam = (x1, y1, x2, y2, w) => {
    a.strokeStyle = '#5c4330';
    a.lineWidth = w;
    a.lineCap = 'square';
    a.beginPath();
    a.moveTo(x1, y1);
    a.lineTo(x2, y2);
    a.stroke();

    a.strokeStyle = 'rgba(32,20,12,0.45)';
    a.lineWidth = 2;
    a.stroke();

    b.strokeStyle = '#efefef';
    b.lineWidth = w;
    b.lineCap = 'square';
    b.beginPath();
    b.moveTo(x1, y1);
    b.lineTo(x2, y2);
    b.stroke();
  };

  const bw = 15;
  drawBeam(0, bw * 0.5, size, bw * 0.5, bw);
  drawBeam(0, size * 0.5, size, size * 0.5, bw - 2);
  drawBeam(0, size - bw * 0.5, size, size - bw * 0.5, bw);
  drawBeam(bw * 0.5, 0, bw * 0.5, size, bw);
  drawBeam(size * 0.5, 0, size * 0.5, size, bw - 2);
  drawBeam(size - bw * 0.5, 0, size - bw * 0.5, size, bw);
  // Subtle diagonal timber braces in top panels
  drawBeam(bw, size * 0.5 - 6, size * 0.28, bw, 9);
  drawBeam(size - bw, size * 0.5 - 6, size * 0.72, bw, 9);

  return { map: finishTexture(ac, true), bumpMap: finishTexture(bc, false) };
}

function genWoodPlanks(seed, vertical = false, warmBase = false) {
  const size = 256;
  const [ac, a] = makeCanvas(size);
  const [bc, b] = makeCanvas(size);
  const rng = makeRng(seed);

  a.fillStyle = warmBase ? '#9a734a' : '#c8b8a2';
  a.fillRect(0, 0, size, size);
  b.fillStyle = '#404040';
  b.fillRect(0, 0, size, size);

  const planks = vertical ? 6 : 8;
  const step = size / planks;

  for (let i = 0; i < planks; i++) {
    const shade = (warmBase ? 156 : 204) + Math.round((rng() - 0.5) * 26);
    const col = warmBase
      ? `rgb(${shade + 12}, ${Math.round(shade * 0.78)}, ${Math.round(shade * 0.52)})`
      : `rgb(${shade + 6}, ${shade}, ${shade - 8})`;
    const bh = 180 + Math.round((rng() - 0.5) * 26);

    if (vertical) {
      a.fillStyle = col;
      a.fillRect(i * step + 1.5, 0, step - 3, size);
      b.fillStyle = `rgb(${bh},${bh},${bh})`;
      b.fillRect(i * step + 2, 0, step - 4, size);
      // Grain lines
      for (let g = 0; g < 18; g++) {
        const gx = i * step + 3 + rng() * (step - 6);
        a.fillStyle = rng() < 0.5 ? 'rgba(0,0,0,0.08)' : 'rgba(255,255,255,0.06)';
        a.fillRect(gx, 0, 1.5, size);
      }
    } else {
      a.fillStyle = col;
      a.fillRect(0, i * step + 1.5, size, step - 3);
      b.fillStyle = `rgb(${bh},${bh},${bh})`;
      b.fillRect(0, i * step + 2, size, step - 4);
      // Plank end-joint & nail dots
      const joint = Math.round(((i * 97 + 43) % 210) + 20);
      a.fillStyle = 'rgba(35,22,12,0.55)';
      a.fillRect(joint, i * step + 1.5, 2, step - 3);
      b.fillStyle = '#383838';
      b.fillRect(joint, i * step + 1.5, 2, step - 3);
      for (let g = 0; g < 16; g++) {
        const gy = i * step + 3 + rng() * (step - 6);
        a.fillStyle = rng() < 0.5 ? 'rgba(0,0,0,0.07)' : 'rgba(255,255,255,0.05)';
        a.fillRect(0, gy, size, 1.5);
      }
    }
  }

  return { map: finishTexture(ac, true), bumpMap: finishTexture(bc, false) };
}

function genRoofShingles(seed) {
  const size = 256;
  const [ac, a] = makeCanvas(size);
  const [bc, b] = makeCanvas(size);
  const rng = makeRng(seed);

  a.fillStyle = '#9e9c98';
  a.fillRect(0, 0, size, size);
  b.fillStyle = '#4a4a4a';
  b.fillRect(0, 0, size, size);

  const rows = 10;
  const cols = 8;
  const rh = size / rows;
  const cw = size / cols;

  for (let r = 0; r < rows; r++) {
    const off = (r % 2) * (cw * 0.5);
    const y = r * rh;
    for (let c = -1; c <= cols; c++) {
      const x = c * cw + off;
      const v = 196 + Math.round((rng() - 0.5) * 34);
      a.fillStyle = `rgb(${v},${v - 2},${v - 4})`;
      a.beginPath();
      a.roundRect(x + 1.5, y + 1, cw - 3, rh + 3, [2, 2, 7, 7]);
      a.fill();
      a.strokeStyle = 'rgba(25,20,18,0.42)';
      a.lineWidth = 1.6;
      a.stroke();

      const bv = 190 + Math.round((rng() - 0.5) * 30);
      b.fillStyle = `rgb(${bv},${bv},${bv})`;
      b.beginPath();
      b.roundRect(x + 2, y + 2, cw - 4, rh, [2, 2, 6, 6]);
      b.fill();
    }
  }

  return { map: finishTexture(ac, true), bumpMap: finishTexture(bc, false) };
}

function genCobblestone(seed) {
  const size = 256;
  const [ac, a] = makeCanvas(size);
  const [bc, b] = makeCanvas(size);
  const rng = makeRng(seed);

  a.fillStyle = '#5c574d';
  a.fillRect(0, 0, size, size);
  b.fillStyle = '#323232';
  b.fillRect(0, 0, size, size);

  const rows = 9;
  const cols = 7;
  const rh = size / rows;
  const cw = size / cols;

  for (let r = 0; r < rows; r++) {
    const off = (r % 2) * (cw * 0.5);
    for (let c = -1; c <= cols; c++) {
      const x = c * cw + off + (rng() - 0.5) * 3;
      const y = r * rh + (rng() - 0.5) * 2;
      const v = 136 + Math.round((rng() - 0.5) * 36);
      const w = Math.round((rng() - 0.4) * 14);
      a.fillStyle = `rgb(${v + w}, ${v}, ${v - w})`;
      a.beginPath();
      a.roundRect(x + 2.5, y + 2.5, cw - 5, rh - 5, 7);
      a.fill();

      const bv = 195 + Math.round((rng() - 0.5) * 35);
      b.fillStyle = `rgb(${bv},${bv},${bv})`;
      b.beginPath();
      b.roundRect(x + 3, y + 3, cw - 6, rh - 6, 6);
      b.fill();
    }
  }
  return { map: finishTexture(ac, true), bumpMap: finishTexture(bc, false) };
}

function genDirtAndMeadow(seed, isDirt) {
  const size = 256;
  const [ac, a] = makeCanvas(size);
  const [bc, b] = makeCanvas(size);
  const rng = makeRng(seed);

  a.fillStyle = isDirt ? '#867258' : '#e6e4de'; // Meadow stays bright neutral to multiply with vertexColors!
  a.fillRect(0, 0, size, size);
  b.fillStyle = '#808080';
  b.fillRect(0, 0, size, size);

  for (let i = 0; i < 650; i++) {
    const x = rng() * size;
    const y = rng() * size;
    const w = isDirt ? (3 + rng() * 8) : (4 + rng() * 14);
    const h = isDirt ? (3 + rng() * 7) : (2 + rng() * 8);
    a.fillStyle = rng() < 0.5
      ? (isDirt ? 'rgba(215,190,155,0.16)' : 'rgba(255,255,255,0.08)')
      : (isDirt ? 'rgba(65,48,32,0.16)' : 'rgba(70,82,52,0.09)');
    a.fillRect(x, y, w, h);
    b.fillStyle = rng() < 0.5 ? 'rgba(175,175,175,0.22)' : 'rgba(95,95,95,0.22)';
    b.fillRect(x, y, w, h);
  }
  return { map: finishTexture(ac, true), bumpMap: finishTexture(bc, false) };
}

function genBrick(seed) {
  const size = 256;
  const [ac, a] = makeCanvas(size);
  const [bc, b] = makeCanvas(size);
  const rng = makeRng(seed);

  a.fillStyle = '#b9afa2';
  a.fillRect(0, 0, size, size);
  b.fillStyle = '#383838';
  b.fillRect(0, 0, size, size);

  const rows = 10;
  const cols = 5;
  const rh = size / rows;
  const cw = size / cols;
  for (let r = 0; r < rows; r++) {
    const off = (r % 2) * (cw * 0.5);
    for (let c = -1; c <= cols; c++) {
      const x = c * cw + off;
      const y = r * rh;
      const rr = 166 + Math.round((rng() - 0.5) * 28);
      const gg = 84 + Math.round((rng() - 0.5) * 18);
      const bb = 58 + Math.round((rng() - 0.5) * 16);
      a.fillStyle = `rgb(${rr},${gg},${bb})`;
      a.fillRect(x + 2, y + 2, cw - 4, rh - 4);
      b.fillStyle = '#c8c8c8';
      b.fillRect(x + 2.5, y + 2.5, cw - 5, rh - 5);
    }
  }
  return { map: finishTexture(ac, true), bumpMap: finishTexture(bc, false) };
}

function genWardFlagstone(seed) {
  const size = 256;
  const [ac, a] = makeCanvas(size);
  const [bc, b] = makeCanvas(size);
  const rng = makeRng(seed);

  a.fillStyle = '#8b8374';
  a.fillRect(0, 0, size, size);
  b.fillStyle = '#3c3c3c';
  b.fillRect(0, 0, size, size);

  const rows = 6;
  const rh = size / rows;
  for (let r = 0; r < rows; r++) {
    let x = -((r % 2) * 24);
    while (x < size) {
      const cw = 34 + rng() * 28;
      const shade = 186 + Math.round((rng() - 0.5) * 28);
      const warm = Math.round(10 + (rng() - 0.5) * 10);
      a.fillStyle = `rgb(${shade + warm}, ${shade + 4}, ${shade - 8})`;
      a.fillRect(x + 2.5, r * rh + 2.5, cw - 5, rh - 5);
      a.fillStyle = 'rgba(255,255,255,0.08)';
      a.fillRect(x + 3, r * rh + 3, cw - 6, 3);
      const bh = 180 + Math.round((rng() - 0.5) * 32);
      b.fillStyle = `rgb(${bh},${bh},${bh})`;
      b.fillRect(x + 3, r * rh + 3, cw - 6, rh - 6);
      x += cw;
    }
  }
  return { map: finishTexture(ac, true), bumpMap: finishTexture(bc, false) };
}

function genOldScarCobble(seed) {
  const size = 256;
  const [ac, a] = makeCanvas(size);
  const [bc, b] = makeCanvas(size);
  const rng = makeRng(seed);

  // Mossy earth & grass overtaking sunken Era 1 stones
  a.fillStyle = '#6c7652';
  a.fillRect(0, 0, size, size);
  b.fillStyle = '#555555';
  b.fillRect(0, 0, size, size);

  for (let i = 0; i < 48; i++) {
    const x = rng() * size;
    const y = rng() * size;
    const rw = 14 + rng() * 22;
    const rh = 10 + rng() * 18;
    const shade = 148 + Math.round((rng() - 0.5) * 34);
    a.fillStyle = `rgba(${shade}, ${shade - 4}, ${shade - 12}, ${0.55 + rng() * 0.35})`;
    a.fillRect(x, y, rw, rh);
    b.fillStyle = '#b4b4b4';
    b.fillRect(x + 1, y + 1, rw - 2, rh - 2);
  }
  for (let i = 0; i < 240; i++) {
    a.fillStyle = rng() < 0.6 ? 'rgba(72, 98, 52, 0.28)' : 'rgba(104, 88, 62, 0.24)';
    a.fillRect(rng() * size, rng() * size, 6 + rng() * 14, 4 + rng() * 10);
  }
  return { map: finishTexture(ac, true), bumpMap: finishTexture(bc, false) };
}

let cached = null;

export function getCityTextures() {
  if (cached) return cached;
  cached = {
    ashlarStone: genAshlarStone(101, false),
    rampartStone: genAshlarStone(202, true),
    halfTimber: genHalfTimber(303),
    woodWall: genWoodPlanks(404, false, false),
    doorPlanks: genWoodPlanks(505, true, true),
    floorPlanks: genWoodPlanks(606, false, true),
    roofShingles: genRoofShingles(707),
    cobblestone: genCobblestone(808),
    wardFlagstone: genWardFlagstone(848),
    oldScarCobble: genOldScarCobble(888),
    dirtRoad: genDirtAndMeadow(909, true),
    meadowGround: genDirtAndMeadow(1010, false),
    brick: genBrick(1111),
  };
  return cached;
}

/**
 * Scale UV coordinates directly on a BufferGeometry so one shared GPU texture
 * tiles cleanly at consistent world-space scale on any box/plane dimensions.
 */
export function scaleBoxUVs(geo, w, h, d, tileSize = 3.2) {
  const uv = geo.attributes.uv;
  if (!uv || uv.count !== 24) return geo;
  // Three.js BoxGeometry face order: +X (d,h), -X (d,h), +Y (w,d), -Y (w,d), +Z (w,h), -Z (w,h)
  const dims = [
    [d, h], [d, h],
    [w, d], [w, d],
    [w, h], [w, h],
  ];
  for (let f = 0; f < 6; f++) {
    const [sx, sy] = dims[f];
    const rx = Math.max(0.5, sx / tileSize);
    const ry = Math.max(0.5, sy / tileSize);
    for (let k = 0; k < 4; k++) {
      const i = f * 4 + k;
      uv.setXY(i, uv.getX(i) * rx, uv.getY(i) * ry);
    }
  }
  uv.needsUpdate = true;
  return geo;
}

export function scalePlaneUVs(geo, repeatX, repeatY) {
  const uv = geo.attributes.uv;
  if (!uv) return geo;
  for (let i = 0; i < uv.count; i++) {
    uv.setXY(i, uv.getX(i) * repeatX, uv.getY(i) * repeatY);
  }
  uv.needsUpdate = true;
  return geo;
}
