import * as THREE from '/vendor/three.module.min.js';

const emblemCache = new Map();
const ironMat = new THREE.MeshStandardMaterial({ color: 0x22262e, metalness: 0.65, roughness: 0.45 });
const darkWoodEdgeMat = new THREE.MeshStandardMaterial({ color: 0x452d1a, roughness: 0.9 });

function drawWoodBackground(ctx, w, h, dark = false) {
  const grad = ctx.createLinearGradient(0, 0, 0, h);
  if (dark) {
    grad.addColorStop(0, '#3a2617');
    grad.addColorStop(0.5, '#2b1b10');
    grad.addColorStop(1, '#23150c');
  } else {
    grad.addColorStop(0, '#5a3c24');
    grad.addColorStop(0.5, '#482f1b');
    grad.addColorStop(1, '#3b2515');
  }
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, w, h);

  // Subtle plank grain lines
  ctx.strokeStyle = 'rgba(0,0,0,0.22)';
  ctx.lineWidth = 2;
  for (let y = 24; y < h; y += 26) {
    ctx.beginPath();
    ctx.moveTo(0, y);
    ctx.lineTo(w, y);
    ctx.stroke();
  }
  // Iron / brass perimeter frame & corner rivets
  ctx.strokeStyle = dark ? '#b8904a' : '#23262e';
  ctx.lineWidth = dark ? 5 : 10;
  ctx.strokeRect(6, 6, w - 12, h - 12);
  ctx.strokeStyle = 'rgba(232, 194, 114, 0.55)';
  ctx.lineWidth = 2;
  ctx.strokeRect(14, 14, w - 28, h - 28);

  ctx.fillStyle = '#c8a35c';
  for (const [rx, ry] of [[18, 18], [w - 18, 18], [18, h - 18], [w - 18, h - 18]]) {
    ctx.beginPath();
    ctx.arc(rx, ry, 4, 0, Math.PI * 2);
    ctx.fill();
  }
}

function drawTradeGlyph(ctx, kind, cx, cy, s) {
  ctx.save();
  ctx.translate(cx, cy);
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';

  if (kind === 'Smithy') {
    // Anvil + crossed hammer
    ctx.fillStyle = '#cfd6df';
    ctx.strokeStyle = '#1b1f26';
    ctx.lineWidth = s * 0.05;
    ctx.beginPath();
    ctx.moveTo(-s * 0.62, -s * 0.05);
    ctx.lineTo(s * 0.48, -s * 0.05);
    ctx.lineTo(s * 0.72, -s * 0.22);
    ctx.lineTo(s * 0.28, s * 0.14);
    ctx.lineTo(s * 0.36, s * 0.45);
    ctx.lineTo(-s * 0.44, s * 0.45);
    ctx.lineTo(-s * 0.32, s * 0.14);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    // Hammer
    ctx.strokeStyle = '#c68b4b';
    ctx.lineWidth = s * 0.12;
    ctx.beginPath();
    ctx.moveTo(-s * 0.42, -s * 0.55);
    ctx.lineTo(s * 0.22, -s * 0.18);
    ctx.stroke();
    ctx.fillStyle = '#e8a248';
    ctx.fillRect(-s * 0.56, -s * 0.7, s * 0.32, s * 0.22);
  } else if (kind === 'Bakery') {
    // Golden scored bread loaf + wheat
    ctx.fillStyle = '#e5a94c';
    ctx.strokeStyle = '#6e3d14';
    ctx.lineWidth = s * 0.06;
    ctx.beginPath();
    ctx.ellipse(0, s * 0.12, s * 0.62, s * 0.34, 0, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    ctx.strokeStyle = '#7c4518';
    ctx.lineWidth = s * 0.06;
    for (const ox of [-0.28, 0, 0.28]) {
      ctx.beginPath();
      ctx.moveTo(s * (ox - 0.08), -s * 0.08);
      ctx.lineTo(s * (ox + 0.08), s * 0.14);
      ctx.stroke();
    }
    // Golden wheat stalk above
    ctx.strokeStyle = '#f2d379';
    ctx.lineWidth = s * 0.06;
    ctx.beginPath();
    ctx.moveTo(-s * 0.45, -s * 0.42);
    ctx.quadraticCurveTo(0, -s * 0.62, s * 0.45, -s * 0.42);
    ctx.stroke();
  } else if (kind === 'Tavern') {
    // Foamy oak tankard
    ctx.fillStyle = '#c88d42';
    ctx.strokeStyle = '#2d1c0e';
    ctx.lineWidth = s * 0.06;
    ctx.fillRect(-s * 0.36, -s * 0.22, s * 0.62, s * 0.72);
    ctx.strokeRect(-s * 0.36, -s * 0.22, s * 0.62, s * 0.72);
    // Handle
    ctx.strokeStyle = '#c88d42';
    ctx.lineWidth = s * 0.11;
    ctx.beginPath();
    ctx.arc(s * 0.28, s * 0.14, s * 0.22, -Math.PI * 0.5, Math.PI * 0.5);
    ctx.stroke();
    // Foam top
    ctx.fillStyle = '#f7efe0';
    for (const [fx, fy, fr] of [[-0.22, -0.28, 0.18], [0, -0.34, 0.22], [0.18, -0.26, 0.17]]) {
      ctx.beginPath();
      ctx.arc(s * fx, s * fy, s * fr, 0, Math.PI * 2);
      ctx.fill();
    }
  } else if (kind === 'Apothecary') {
    // Mortar, pestle & green herb sprig
    ctx.fillStyle = '#d7cbb5';
    ctx.strokeStyle = '#2c2924';
    ctx.lineWidth = s * 0.05;
    ctx.beginPath();
    ctx.arc(0, s * 0.05, s * 0.48, 0, Math.PI);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    ctx.fillRect(-s * 0.28, s * 0.46, s * 0.56, s * 0.12);
    // Pestle
    ctx.strokeStyle = '#efe7d6';
    ctx.lineWidth = s * 0.13;
    ctx.beginPath();
    ctx.moveTo(s * 0.05, 0);
    ctx.lineTo(s * 0.38, -s * 0.52);
    ctx.stroke();
    // Green leaves
    ctx.fillStyle = '#6ec284';
    ctx.beginPath();
    ctx.ellipse(-s * 0.25, -s * 0.3, s * 0.14, s * 0.26, -0.5, 0, Math.PI * 2);
    ctx.fill();
    ctx.beginPath();
    ctx.ellipse(-s * 0.04, -s * 0.42, s * 0.12, s * 0.22, 0.2, 0, Math.PI * 2);
    ctx.fill();
  } else if (kind === 'Market Hall') {
    // Brass balance scales
    ctx.strokeStyle = '#f0ca78';
    ctx.lineWidth = s * 0.08;
    ctx.beginPath();
    ctx.moveTo(0, -s * 0.56);
    ctx.lineTo(0, s * 0.52);
    ctx.moveTo(-s * 0.34, s * 0.52);
    ctx.lineTo(s * 0.34, s * 0.52);
    ctx.moveTo(-s * 0.56, -s * 0.34);
    ctx.lineTo(s * 0.56, -s * 0.34);
    ctx.stroke();
    ctx.lineWidth = s * 0.04;
    for (const sx of [-0.52, 0.52]) {
      ctx.beginPath();
      ctx.moveTo(s * sx, -s * 0.34);
      ctx.lineTo(s * (sx - 0.18), s * 0.12);
      ctx.moveTo(s * sx, -s * 0.34);
      ctx.lineTo(s * (sx + 0.18), s * 0.12);
      ctx.stroke();
      ctx.fillStyle = '#f0ca78';
      ctx.beginPath();
      ctx.arc(s * sx, s * 0.12, s * 0.2, 0, Math.PI);
      ctx.fill();
    }
  } else if (kind === "Weaver's Hall") {
    // Dyed cloth spool & loom shuttle
    ctx.fillStyle = '#c85a72';
    ctx.strokeStyle = '#f2d9b8';
    ctx.lineWidth = s * 0.05;
    ctx.beginPath();
    ctx.ellipse(0, 0, s * 0.62, s * 0.26, -0.35, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = '#f2d9b8';
    ctx.beginPath();
    ctx.ellipse(0, 0, s * 0.24, s * 0.11, -0.35, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = '#79c2e8';
    ctx.lineWidth = s * 0.06;
    ctx.beginPath();
    ctx.moveTo(-s * 0.55, s * 0.36);
    ctx.bezierCurveTo(-s * 0.1, s * 0.56, s * 0.2, s * 0.15, s * 0.58, s * 0.38);
    ctx.stroke();
  } else if (kind === "Carpenter's Yard") {
    // Hand saw & square
    ctx.fillStyle = '#c9d2dc';
    ctx.strokeStyle = '#23272e';
    ctx.lineWidth = s * 0.05;
    ctx.beginPath();
    ctx.moveTo(-s * 0.58, s * 0.26);
    ctx.lineTo(s * 0.42, -s * 0.42);
    ctx.lineTo(s * 0.56, -s * 0.2);
    ctx.lineTo(-s * 0.34, s * 0.42);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = '#c68442';
    ctx.fillRect(-s * 0.66, s * 0.16, s * 0.26, s * 0.3);
  } else if (kind === 'Guardhouse') {
    // Iron heater shield + chevron
    ctx.fillStyle = '#8fa4bd';
    ctx.strokeStyle = '#f0ca78';
    ctx.lineWidth = s * 0.07;
    ctx.beginPath();
    ctx.moveTo(-s * 0.48, -s * 0.52);
    ctx.lineTo(s * 0.48, -s * 0.52);
    ctx.lineTo(s * 0.44, s * 0.08);
    ctx.quadraticCurveTo(0, s * 0.62, 0, s * 0.62);
    ctx.quadraticCurveTo(0, s * 0.62, -s * 0.44, s * 0.08);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    ctx.strokeStyle = '#24344c';
    ctx.lineWidth = s * 0.09;
    ctx.beginPath();
    ctx.moveTo(-s * 0.28, -s * 0.08);
    ctx.lineTo(0, s * 0.18);
    ctx.lineTo(s * 0.28, -s * 0.08);
    ctx.stroke();
  } else if (kind === 'Civic Archive' || kind === 'Scriptorium') {
    // Scroll / open book & quill
    ctx.fillStyle = '#efe2c2';
    ctx.strokeStyle = '#5a4326';
    ctx.lineWidth = s * 0.05;
    ctx.fillRect(-s * 0.44, -s * 0.46, s * 0.88, s * 0.92);
    ctx.strokeRect(-s * 0.44, -s * 0.46, s * 0.88, s * 0.92);
    ctx.strokeStyle = '#5a4326';
    ctx.lineWidth = s * 0.04;
    for (const ly of [-0.22, 0, 0.22]) {
      ctx.beginPath();
      ctx.moveTo(-s * 0.28, s * ly);
      ctx.lineTo(s * 0.26, s * ly);
      ctx.stroke();
    }
    // Quill feather
    ctx.strokeStyle = '#7ec8f2';
    ctx.lineWidth = s * 0.09;
    ctx.beginPath();
    ctx.moveTo(s * 0.06, s * 0.34);
    ctx.lineTo(s * 0.54, -s * 0.46);
    ctx.stroke();
  } else if (kind === 'Guild Hall') {
    // Golden guild compass & square
    ctx.strokeStyle = '#f2c868';
    ctx.lineWidth = s * 0.1;
    ctx.beginPath();
    ctx.moveTo(0, -s * 0.56);
    ctx.lineTo(-s * 0.46, s * 0.48);
    ctx.moveTo(0, -s * 0.56);
    ctx.lineTo(s * 0.46, s * 0.48);
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(0, s * 0.05, s * 0.36, 0.25, Math.PI - 0.25);
    ctx.stroke();
  } else if (kind === 'Keep') {
    // Crowned rampart crest
    ctx.fillStyle = '#f0ca78';
    ctx.beginPath();
    ctx.moveTo(-s * 0.52, s * 0.36);
    ctx.lineTo(-s * 0.52, -s * 0.28);
    ctx.lineTo(-s * 0.22, s * 0.02);
    ctx.lineTo(0, -s * 0.48);
    ctx.lineTo(s * 0.22, s * 0.02);
    ctx.lineTo(s * 0.52, -s * 0.28);
    ctx.lineTo(s * 0.52, s * 0.36);
    ctx.closePath();
    ctx.fill();
  } else if (kind === 'Warehouse') {
    // Hooped cargo barrel
    ctx.fillStyle = '#b9834c';
    ctx.strokeStyle = '#2c2015';
    ctx.lineWidth = s * 0.05;
    ctx.beginPath();
    ctx.ellipse(0, 0, s * 0.44, s * 0.54, 0, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    ctx.strokeStyle = '#cfd6df';
    ctx.lineWidth = s * 0.07;
    for (const by of [-0.22, 0.22]) {
      ctx.beginPath();
      ctx.moveTo(-s * 0.4, s * by);
      ctx.lineTo(s * 0.4, s * by);
      ctx.stroke();
    }
  } else {
    // Farmstead: golden wheat sheaf
    ctx.strokeStyle = '#f0cb6c';
    ctx.lineWidth = s * 0.08;
    for (const ang of [-0.32, -0.14, 0, 0.14, 0.32]) {
      ctx.beginPath();
      ctx.moveTo(0, s * 0.52);
      ctx.lineTo(Math.sin(ang) * s * 0.95, -s * 0.48);
      ctx.stroke();
    }
    ctx.strokeStyle = '#b8523a';
    ctx.lineWidth = s * 0.1;
    ctx.beginPath();
    ctx.moveTo(-s * 0.24, s * 0.16);
    ctx.lineTo(s * 0.24, s * 0.16);
    ctx.stroke();
  }
  ctx.restore();
}

function getEmblemTexture(kind) {
  if (emblemCache.has(kind)) return emblemCache.get(kind);
  const cv = document.createElement('canvas');
  cv.width = 256;
  cv.height = 256;
  const ctx = cv.getContext('2d');
  drawWoodBackground(ctx, 256, 256, false);
  drawTradeGlyph(ctx, kind, 128, 128, 118);
  const tex = new THREE.CanvasTexture(cv);
  tex.colorSpace = THREE.SRGBColorSpace;
  emblemCache.set(kind, tex);
  return tex;
}

function makeLintelNameboardTexture(name, kind, eraBuilt) {
  const cv = document.createElement('canvas');
  cv.width = 512;
  cv.height = 128;
  const ctx = cv.getContext('2d');
  drawWoodBackground(ctx, 512, 128, true);

  const isResidence = kind === 'Residence';
  if (!isResidence) {
    // Small trade emblem medal on left end of lintel board
    ctx.fillStyle = 'rgba(20, 14, 9, 0.72)';
    ctx.beginPath();
    ctx.arc(62, 64, 38, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = '#c8a35c';
    ctx.lineWidth = 2.5;
    ctx.stroke();
    drawTradeGlyph(ctx, kind, 62, 64, 34);
  }

  const textCenterX = isResidence ? 256 : 292;
  const maxTextW = isResidence ? 440 : 370;

  let fontSize = isResidence ? 34 : 36;
  ctx.font = `700 ${fontSize}px Georgia, serif`;
  while (ctx.measureText(name).width > maxTextW && fontSize > 18) {
    fontSize -= 2;
    ctx.font = `700 ${fontSize}px Georgia, serif`;
  }
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = '#18100a';
  ctx.fillText(name, textCenterX + 2, isResidence ? 56 : 52);
  ctx.fillStyle = kind === 'Civic Archive' ? '#9fd3f7' : '#f4d996';
  ctx.fillText(name, textCenterX, isResidence ? 54 : 50);

  ctx.font = '600 18px system-ui, sans-serif';
  ctx.fillStyle = '#c8b89a';
  const sub = isResidence ? `Est. Era ${eraBuilt}` : `${kind.toUpperCase()}  •  ERA ${eraBuilt}`;
  ctx.fillText(sub, textCenterX, 94);

  const tex = new THREE.CanvasTexture(cv);
  tex.colorSpace = THREE.SRGBColorSpace;
  return tex;
}

/**
 * Build integrated 3D architectural signage for a building:
 * - Commercial & civic buildings: projecting wrought-iron hanging bracket trade emblem + carved wooden lintel nameboard
 * - Residences: modest carved wooden lintel street-address plaque
 */
export function buildBuildingSignage(b, w, d, doorH) {
  const grp = new THREE.Group();
  const isRuin = b.kind === 'Historic Ruin';
  const isResidence = b.kind === 'Residence';
  const frontZ = d * 0.5;

  // 1. Carved Wooden Lintel Nameboard mounted right over the front doorway
  const boardW = isResidence ? Math.min(w - 1.2, 2.0) : Math.min(w - 1.45, 2.85);
  const boardH = isResidence ? 0.5 : 0.72;
  const nameTex = makeLintelNameboardTexture(b.name, b.kind, b.era_built || 1);
  const nameFaceMat = new THREE.MeshStandardMaterial({ map: nameTex, roughness: 0.72 });
  const boardMats = [
    darkWoodEdgeMat,
    darkWoodEdgeMat,
    darkWoodEdgeMat,
    darkWoodEdgeMat,
    nameFaceMat, // +Z front facing street
    darkWoodEdgeMat,
  ];
  const lintelBoard = new THREE.Mesh(new THREE.BoxGeometry(boardW, boardH, 0.08), boardMats);
  lintelBoard.position.set(0, isRuin ? 1.85 : doorH + boardH * 0.5 + 0.14, frontZ + 0.05);
  grp.add(lintelBoard);

  // 2. Projecting Wrought-Iron Hanging Trade Emblem Sign (mounted cleanly beside the lintel nameboard!)
  if (!isResidence && !isRuin) {
    const signX = Math.min(w * 0.5 - 0.32, boardW * 0.5 + 0.42);
    const bracketY = doorH + 0.85;
    const armLen = 1.18;

    const bracket = new THREE.Group();
    bracket.position.set(signX, bracketY, frontZ);

    // Wall mount plate
    const plate = new THREE.Mesh(new THREE.BoxGeometry(0.14, 0.62, 0.06), ironMat);
    plate.position.set(0, -0.12, 0.03);
    bracket.add(plate);

    // Horizontal projecting wrought-iron arm
    const arm = new THREE.Mesh(new THREE.BoxGeometry(0.06, 0.06, armLen), ironMat);
    arm.position.set(0, 0.12, armLen * 0.5);
    bracket.add(arm);

    // Diagonal decorative scroll brace
    const brace = new THREE.Mesh(new THREE.BoxGeometry(0.045, 0.045, 0.68), ironMat);
    brace.position.set(0, -0.1, 0.28);
    brace.rotation.x = -Math.PI / 4;
    bracket.add(brace);

    // Two hanging iron links
    for (const cz of [0.36, 0.92]) {
      const link = new THREE.Mesh(new THREE.CylinderGeometry(0.018, 0.018, 0.18, 5), ironMat);
      link.position.set(0, 0.02, cz);
      bracket.add(link);
    }

    // Double-sided illustrated wooden emblem board (faces BOTH ways down the street along +/-X!)
    const emblemTex = getEmblemTexture(b.kind);
    const emblemFaceMat = new THREE.MeshStandardMaterial({ map: emblemTex, roughness: 0.72 });
    const signMats = [
      emblemFaceMat, // +X right street view
      emblemFaceMat, // -X left street view
      darkWoodEdgeMat,
      darkWoodEdgeMat,
      darkWoodEdgeMat,
      darkWoodEdgeMat,
    ];
    const hangingBoard = new THREE.Mesh(new THREE.BoxGeometry(0.08, 0.78, 0.78), signMats);
    hangingBoard.position.set(0, -0.44, 0.64);
    bracket.add(hangingBoard);

    grp.add(bracket);
  }

  return grp;
}
