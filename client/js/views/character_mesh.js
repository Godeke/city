import * as THREE from '/vendor/three.module.min.js';

const SKIN_TONES = [0xf0cfb0, 0xe4bc98, 0xd4a47c, 0xb8845e, 0x8f6244];
const HAIR_COLORS = [0x2b2018, 0x4a3220, 0x704828, 0x9c6632, 0xc79f59, 0x7c3b24];
const ELDER_HAIR = [0xd8d6d0, 0xbdbab4, 0xe6e4de];

const SHARED = {
  leather: new THREE.MeshStandardMaterial({ color: 0x5c3c22, flatShading: true, roughness: 0.9 }),
  darkLeather: new THREE.MeshStandardMaterial({ color: 0x3b2616, flatShading: true, roughness: 0.92 }),
  whiteCloth: new THREE.MeshStandardMaterial({ color: 0xebe6dc, flatShading: true, roughness: 0.88 }),
  creamCloth: new THREE.MeshStandardMaterial({ color: 0xdfd4be, flatShading: true, roughness: 0.88 }),
  straw: new THREE.MeshStandardMaterial({ color: 0xd6b662, flatShading: true, roughness: 0.92 }),
  steel: new THREE.MeshStandardMaterial({ color: 0x9aa4b2, flatShading: true, metalness: 0.65, roughness: 0.35 }),
  darkIron: new THREE.MeshStandardMaterial({ color: 0x424852, flatShading: true, metalness: 0.55, roughness: 0.45 }),
  gold: new THREE.MeshStandardMaterial({ color: 0xe0b34c, flatShading: true, metalness: 0.55, roughness: 0.35 }),
  crimson: new THREE.MeshStandardMaterial({ color: 0x9c3230, flatShading: true, roughness: 0.84 }),
  ochre: new THREE.MeshStandardMaterial({ color: 0xc9963c, flatShading: true, roughness: 0.85 }),
  indigo: new THREE.MeshStandardMaterial({ color: 0x364478, flatShading: true, roughness: 0.86 }),
  wood: new THREE.MeshStandardMaterial({ color: 0x6b4a2b, flatShading: true, roughness: 0.9 }),
  vialGreen: new THREE.MeshStandardMaterial({ color: 0x48c97a, emissive: 0x10381e }),
  vialAmber: new THREE.MeshStandardMaterial({ color: 0xe8a43a, emissive: 0x402204 }),
  eye: new THREE.MeshBasicMaterial({ color: 0x1a1816 }),
  boot: new THREE.MeshStandardMaterial({ color: 0x32241a, flatShading: true, roughness: 0.92 }),
};

function hashInt(n) {
  let x = (n * 2654435761) >>> 0;
  x ^= x >>> 16;
  return x >>> 0;
}

function makeLabelSprite(text, bg = 'rgba(14,19,28,0.85)', color = '#9cd3ff') {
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

/**
 * Build a distinct, age-scaled, profession-garbed stylized low-poly character mesh.
 */
export function createCharacterMesh({
  id = 0,
  cloakColor = 0x807870,
  profession = '',
  age = 28,
  isPlayer = false,
  labelText = null,
}) {
  const g = new THREE.Group();
  const h = hashInt(id + 17);

  // Realistic age-based height scaling: children & youths are visibly shorter!
  let heightScale = 1.0;
  let headBoost = 1.0;
  if (isPlayer) {
    heightScale = 1.02;
  } else if (profession === 'Youth' || age < 17) {
    const a = Math.max(2, Math.min(16, age));
    // Age 2..16 scales cleanly from 0.54 up to 0.88!
    heightScale = 0.52 + ((a - 2) / 14) * 0.36;
    headBoost = 1.14 - ((a - 2) / 14) * 0.12;
  } else if (profession === 'Retired Elder' || age >= 64) {
    heightScale = 0.92 + ((h % 7) * 0.01);
  } else {
    heightScale = 0.95 + ((h % 13) * 0.01); // 0.95 .. 1.07 natural adult variety
  }

  const isElder = !isPlayer && (profession === 'Retired Elder' || age >= 64);
  const skinMat = new THREE.MeshStandardMaterial({
    color: SKIN_TONES[h % SKIN_TONES.length],
    flatShading: true,
    roughness: 0.85,
  });
  const hairCol = isElder ? ELDER_HAIR[h % ELDER_HAIR.length] : HAIR_COLORS[(h >> 4) % HAIR_COLORS.length];
  const hairMat = new THREE.MeshStandardMaterial({ color: hairCol, flatShading: true, roughness: 0.9 });
  const tunicMat = new THREE.MeshStandardMaterial({ color: cloakColor, flatShading: true, roughness: 0.88 });

  // Inner body root scaled by age/height
  const body = new THREE.Group();
  body.scale.set(heightScale, heightScale, heightScale);
  g.add(body);

  // Boots / feet
  body.add(
    box(0.14, 0.14, 0.22, SHARED.boot, -0.12, 0.07, 0.03),
    box(0.14, 0.14, 0.22, SHARED.boot, 0.12, 0.07, 0.03)
  );

  // Main tunic / robe silhouette (scholars, stewards & elders wear longer flowing robes)
  const isLongRobe = ['Archivist', 'Scribe', 'Steward', 'Guildmaster', 'Retired Elder'].includes(profession);
  const torso = cyl(0.24, isLongRobe ? 0.39 : 0.33, 1.12, 7, tunicMat, 0, 0.68, 0);
  body.add(torso);

  // Waist belt (leather for most, gold-trimmed for merchants/stewards/guildmasters)
  const beltMat = ['Merchant', 'Guildmaster', 'Steward'].includes(profession) ? SHARED.gold : SHARED.darkLeather;
  body.add(cyl(0.29, 0.30, 0.11, 7, beltMat, 0, 0.68, 0));

  // Head + eyes + hair cap
  const headGroup = new THREE.Group();
  headGroup.position.set(0, 1.44, 0);
  headGroup.scale.setScalar(headBoost);
  const head = new THREE.Mesh(new THREE.SphereGeometry(0.215, 8, 7), skinMat);
  headGroup.add(head);
  // Subtle dark eyes on +Z face so direction & face-to-face chatting read clearly!
  headGroup.add(
    box(0.035, 0.035, 0.03, SHARED.eye, -0.075, 0.02, 0.195),
    box(0.035, 0.035, 0.03, SHARED.eye, 0.075, 0.02, 0.195)
  );
  // Hair cap (back & crown of head)
  const hair = new THREE.Mesh(
    new THREE.SphereGeometry(0.225, 8, 6, 0, Math.PI * 2, 0, Math.PI * 0.58),
    hairMat
  );
  hair.rotation.x = -0.25;
  hair.position.y = 0.02;
  headGroup.add(hair);
  if ((h & 3) === 0 && !['City Guard', 'Baker', 'Farmer'].includes(profession) && !isPlayer) {
    // Low hair bun on back for varied silhouettes
    const bun = new THREE.Mesh(new THREE.SphereGeometry(0.09, 6, 5), hairMat);
    bun.position.set(0, -0.03, -0.21);
    headGroup.add(bun);
  }
  body.add(headGroup);

  // Articulated arms (with profession sleeve colors where appropriate)
  const sleeveMat = ['Baker', 'Tavernkeeper'].includes(profession) ? SHARED.whiteCloth : tunicMat;
  const makeArm = (xOff) => {
    const pivot = new THREE.Group();
    pivot.position.set(xOff, 1.18, 0);
    const sleeve = box(0.13, 0.46, 0.13, sleeveMat, 0, -0.21, 0);
    const hand = new THREE.Mesh(new THREE.SphereGeometry(0.065, 6, 5), skinMat);
    hand.position.y = -0.46;
    pivot.add(sleeve, hand);
    return pivot;
  };
  const leftArm = makeArm(-0.31);
  const rightArm = makeArm(0.31);
  body.add(leftArm, rightArm);

  // === Profession-Specific Medieval Garb, Headgear & Gear ===
  if (isPlayer) {
    // Arriving Traveler: broad-brimmed wayfarer hat, leather backpack, shoulder cloak clasp
    headGroup.add(
      cyl(0.36, 0.38, 0.05, 10, SHARED.darkLeather, 0, 0.14, 0),
      cyl(0.18, 0.22, 0.16, 8, SHARED.leather, 0, 0.24, 0)
    );
    body.add(
      box(0.36, 0.44, 0.2, SHARED.leather, 0, 0.96, -0.28),
      cyl(0.08, 0.08, 0.38, 6, SHARED.creamCloth, 0, 1.22, -0.28)
    );
    body.children[body.children.length - 1].rotation.z = Math.PI / 2;
  } else if (profession === 'City Guard') {
    // Iron kettle helmet + brim, steel pauldrons, chest cross-strap, and upright halberd!
    headGroup.add(
      cyl(0.32, 0.34, 0.04, 10, SHARED.steel, 0, 0.12, 0),
      new THREE.Mesh(new THREE.SphereGeometry(0.225, 8, 6, 0, Math.PI * 2, 0, Math.PI * 0.55), SHARED.steel)
    );
    headGroup.children[headGroup.children.length - 1].position.y = 0.12;
    body.add(
      box(0.22, 0.12, 0.24, SHARED.steel, -0.31, 1.22, 0),
      box(0.22, 0.12, 0.24, SHARED.steel, 0.31, 1.22, 0),
      box(0.38, 0.36, 0.34, SHARED.darkIron, 0, 1.0, 0.02)
    );
    // Upright steel-tipped halberd held in right hand!
    const shaft = cyl(0.028, 0.028, 1.95, 5, SHARED.wood, 0.05, 0.22, 0.12);
    const blade = box(0.04, 0.38, 0.22, SHARED.steel, 0.05, 1.12, 0.16);
    rightArm.add(shaft, blade);
  } else if (profession === 'Blacksmith') {
    // Heavy brown leather blacksmith apron + chest bib & shoulder straps
    body.add(
      box(0.42, 0.72, 0.08, SHARED.leather, 0, 0.68, 0.27),
      box(0.30, 0.26, 0.08, SHARED.leather, 0, 1.06, 0.24),
      box(0.14, 0.16, 0.14, SHARED.darkLeather, -0.31, 0.72, 0),
      box(0.14, 0.16, 0.14, SHARED.darkLeather, 0.31, 0.72, 0)
    );
  } else if (profession === 'Baker') {
    // Puffy white baker's toque cap + crisp white flour-dusted apron
    headGroup.add(
      cyl(0.20, 0.21, 0.1, 8, SHARED.whiteCloth, 0, 0.16, 0),
      new THREE.Mesh(new THREE.SphereGeometry(0.23, 8, 6), SHARED.whiteCloth)
    );
    headGroup.children[headGroup.children.length - 1].scale.set(1.05, 0.72, 1.05);
    headGroup.children[headGroup.children.length - 1].position.y = 0.28;
    body.add(
      box(0.42, 0.68, 0.07, SHARED.whiteCloth, 0, 0.66, 0.27),
      box(0.28, 0.24, 0.07, SHARED.whiteCloth, 0, 1.04, 0.24)
    );
  } else if (profession === 'Farmer') {
    // Wide-brimmed woven straw sun hat + neckerchief
    headGroup.add(
      cyl(0.40, 0.44, 0.05, 10, SHARED.straw, 0, 0.13, 0),
      cyl(0.18, 0.23, 0.15, 8, SHARED.straw, 0, 0.22, 0)
    );
    body.add(cyl(0.25, 0.26, 0.12, 7, SHARED.crimson, 0, 1.22, 0));
  } else if (profession === 'Merchant' || profession === 'Guildmaster') {
    // Broad velvet chaperon cap with feather + gold collar trim + coin pouch
    headGroup.add(
      cyl(0.29, 0.24, 0.14, 8, SHARED.crimson, 0, 0.18, 0),
      box(0.04, 0.28, 0.08, SHARED.whiteCloth, 0.22, 0.28, 0.02)
    );
    headGroup.children[headGroup.children.length - 1].rotation.z = -0.35;
    body.add(
      cyl(0.27, 0.29, 0.1, 7, SHARED.gold, 0, 1.2, 0),
      new THREE.Mesh(new THREE.SphereGeometry(0.09, 6, 5), SHARED.gold)
    );
    body.children[body.children.length - 1].position.set(0.28, 0.62, 0.12);
  } else if (profession === 'Steward') {
    // Civic beret + gold chain of office medallion
    headGroup.add(cyl(0.27, 0.22, 0.12, 8, SHARED.indigo, 0, 0.18, 0));
    body.add(
      new THREE.Mesh(new THREE.TorusGeometry(0.24, 0.032, 5, 12), SHARED.gold),
      box(0.12, 0.14, 0.04, SHARED.gold, 0, 1.06, 0.25)
    );
    body.children[body.children.length - 2].rotation.x = Math.PI / 2;
    body.children[body.children.length - 2].position.set(0, 1.2, 0);
  } else if (profession === 'Archivist' || profession === 'Scribe') {
    // Flat scholar's cap + cream shoulder stole + parchment scroll at hip
    headGroup.add(
      box(0.42, 0.05, 0.42, SHARED.indigo, 0, 0.23, 0),
      cyl(0.19, 0.21, 0.1, 8, SHARED.indigo, 0, 0.16, 0)
    );
    body.add(
      cyl(0.27, 0.34, 0.22, 7, SHARED.creamCloth, 0, 1.15, 0),
      cyl(0.04, 0.04, 0.32, 6, SHARED.whiteCloth, -0.28, 0.64, 0.12)
    );
  } else if (profession === 'Apothecary') {
    // Dark herbalist cap + chest satchel strap + glowing potion vials on belt!
    headGroup.add(cyl(0.22, 0.24, 0.12, 8, SHARED.darkLeather, 0, 0.17, 0));
    body.add(
      box(0.1, 0.56, 0.5, SHARED.leather, 0, 0.96, 0),
      cyl(0.04, 0.04, 0.15, 6, SHARED.vialGreen, -0.22, 0.68, 0.24),
      cyl(0.04, 0.04, 0.15, 6, SHARED.vialAmber, 0.22, 0.68, 0.24)
    );
    body.children[body.children.length - 3].rotation.z = 0.62;
  } else if (profession === 'Tavernkeeper') {
    // Crisp linen waist apron + warm russet shoulder vest
    body.add(
      box(0.44, 0.62, 0.07, SHARED.creamCloth, 0, 0.55, 0.28),
      box(0.46, 0.42, 0.34, SHARED.leather, 0, 1.0, -0.02)
    );
  } else if (profession === 'Carpenter') {
    // Tan tool apron + cloth cap + wooden mallet tucked at hip
    headGroup.add(cyl(0.21, 0.23, 0.09, 8, SHARED.ochre, 0, 0.16, 0));
    body.add(
      box(0.40, 0.58, 0.07, SHARED.straw, 0, 0.6, 0.27),
      cyl(0.03, 0.03, 0.28, 5, SHARED.wood, 0.30, 0.62, 0.1),
      box(0.14, 0.09, 0.09, SHARED.darkLeather, 0.30, 0.74, 0.1)
    );
  } else if (profession === 'Weaver') {
    // Colorful crimson & ochre woven shoulder shawl + tidy headscarf
    headGroup.add(cyl(0.23, 0.24, 0.1, 8, SHARED.crimson, 0, 0.15, 0));
    body.add(
      cyl(0.28, 0.36, 0.24, 7, SHARED.crimson, 0, 1.14, 0),
      cyl(0.29, 0.34, 0.08, 7, SHARED.ochre, 0, 1.06, 0)
    );
  } else if (profession === 'Laborer') {
    // Sturdy knit cap + heavy leather shoulder yoke
    headGroup.add(
      new THREE.Mesh(new THREE.SphereGeometry(0.23, 8, 6, 0, Math.PI * 2, 0, Math.PI * 0.52), SHARED.darkLeather)
    );
    headGroup.children[headGroup.children.length - 1].position.y = 0.04;
    body.add(box(0.56, 0.1, 0.22, SHARED.leather, 0, 1.24, 0));
  } else if (isElder) {
    // Warm draped shawl + carved wooden walking staff in right hand
    body.add(cyl(0.28, 0.36, 0.28, 7, SHARED.creamCloth, 0, 1.12, 0));
    const cane = cyl(0.03, 0.025, 1.28, 5, SHARED.wood, 0.04, -0.35, 0.14);
    rightArm.add(cane);
  }

  // Carried-item attachment slot inside body group (auto-scales cleanly for youths & adults!)
  const carrySlot = new THREE.Group();
  carrySlot.position.set(0, 0.92, 0.38);
  body.add(carrySlot);

  g.userData.leftArm = leftArm;
  g.userData.rightArm = rightArm;
  g.userData.carrySlot = carrySlot;
  g.userData.carriedKind = '';

  if (labelText) {
    const sp = makeLabelSprite(labelText, 'rgba(14,19,28,0.85)', '#9cd3ff');
    sp.position.y = 2.2 * heightScale;
    g.add(sp);
  }
  return g;
}
