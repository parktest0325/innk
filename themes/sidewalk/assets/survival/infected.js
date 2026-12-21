// B112–B114. Bone positions share the street projection with human walkers.
// A torn shirt, track jacket, road worker and B124 cold-chain courier.
import {fallPose} from './fall.js';
export {fallPose, markCollapse} from './fall.js';
import {survivorPalette} from '../walker.js';
import {skeleton, WALKER_SCALE} from '../gait.js';
import {contactShade, surface, clamp, disk, rectangle as rect, shape} from '../projection.js';

const tau = 2 * Math.PI;
const ink = '#182129',
  shade = '#3e4f47',
  skin = '#b3cf9d';
const fabric = [
  null,
  ['#85565b', '#542e40', '#e39477', '#273942', '#70838c'],
  ['#406576', '#273747', '#83bfbf', '#34293a', '#70445e'],
  ['#b67829', '#65402f', '#ffce63', '#21313c', '#505765'],
  ['#a2dcd5', '#315f70', '#e9ffec', '#215260', '#478a91'],
  ['#bb6739', '#552f2c', '#dba478', '#263541', '#43566b'],
];
export const fullHP = [0, 60, 42, 105, 68, 60];

function path(c, color, w, ...pts) {
  c.beginPath();
  for (const p of pts) c.lineTo(...p);
  c.lineWidth = w;
  c.strokeStyle = color;
  c.stroke();
}
function bone(c, color, w, a, b) {
  path(c, ink, w + 1.36, a, b);
  path(c, color, w, a, b);
}
function cloth(c, base, light, w, a, b) {
  bone(c, base, w, a, b);
  path(c, light, 1.15, [a[0] - w * 0.25, a[1] - 0.31], [b[0] - w * 0.28, b[1] - 0.33]);
}

// B139. A body keeps its uniform, satchel, direction and visible
// head through impact, a moment on the pavement and the rise.
export function collapsed(c, p, t, local, reduced = false) {
  p.floorFrame = t;
  const {zombie, turning, age, at, dx, dy, low, drape, hip, spine, neck, head, back, near, roll} = fallPose(
    p,
    t,
    reduced
  );
  const [colour, shadow, light, pants, trim] = zombie ? fabric[p.breed] : survivorPalette(p.id, local);
  const coat = p.coat || colour;
  const sick = zombie && (!turning || age > 1220);
  const tone = sick ? skin : '#e3a477';
  const quick = p.breed === 2,
    heavy = p.breed === 3;
  const size = heavy ? 1.17 : quick ? 0.9 : 1;
  const a = at(hip),
    collar = at(neck),
    face = at(head);
  const side = (len, w = 0) => at(spine(len, w * size));
  const flat = (pt) => at([pt[0], 0, pt[2]]);
  function leg(v, far) {
    const foot = at(v.foot),
      knee = at(v.knee),
      toe = at(v.toe);
    const leg = zombie ? pants : '#334151';
    cloth(c, leg, far ? leg : zombie ? trim : '#64758a', 3.97 * size, at(v.root), knee);
    bone(c, leg, 3.14 * size, knee, foot);
    path(c, far ? '#39444d' : '#677371', 1.25, [knee[0], knee[1] - 0.4], [foot[0], foot[1] - 0.44]);
    path(c, ink, 3.72 * size, foot, toe);
    path(c, '#8c8475', 1.09, foot, toe);
    if (!far) disk(c, '#797566', ...knee, 1.51 * size, 0.89 * size);
  }
  function arm(v, far) {
    const arm = at(v.shoulder),
      elbow = at(v.elbow),
      hand = at(v.wrist);
    cloth(c, far ? shadow : coat, far ? coat : light, 3.44 * size, arm, elbow);
    bone(c, zombie ? (far ? shade : '#8ea481') : shadow, 2.46 * size, elbow, hand);
    const finger = [hand[0] + (hand[0] - elbow[0]) * 0.25, hand[1] + (hand[1] - elbow[1]) * 0.24];
    bone(c, far ? '#8e9a78' : tone, 2.21, hand, finger);
    if (!far) disk(c, tone, hand[0] - 0.53, hand[1] - 0.37, 1.14, 1.28);
  }
  function torso() {
    const chest = side(6),
      hem = side(0.36);
    // Taper the jacket towards the waist. The highlights follow the
    // body's own axis rather than the screen's horizontal axis.
    bone(c, shadow, 7.52 * size, a, collar);
    path(c, coat, 6.3 * size, a, collar);
    path(c, coat, 7.85 * size, side(6.5), side(8.7));
    path(c, shadow, 1.37, side(9.05, -3.15), side(9.05, 3.15));
    path(c, light, 1.25, side(1, -2.5), side(7.8, -3), side(8.56, -1.5));
    path(c, ink, 1.44, side(-0.05, 2.58), side(-0.05, -2.68));
    if (!zombie || p.breed === 5) {
      path(c, light, 1.2, hem, collar);
      path(c, '#654736', 1.98, side(9, 3.33), chest, side(0.55, -3.05));
    } else if (p.breed === 4) {
      path(c, '#234c57', 1.9, side(8, -3.6), side(3.2, 3.6));
      c.save();
      c.translate(...chest);
      c.rotate(roll);
      rect(c, ink, -3.7, -3.55, 7.4, 7.1);
      rect(c, '#127372', -3.15, -2.98, 6.3, 5.98);
      rect(c, '#c2fff0', -2.18, -0.65, 4.36, 1.3);
      rect(c, '#c2fff0', -0.65, -2.16, 1.3, 4.32);
      c.restore();
    } else if (heavy) {
      path(c, '#ead26d', 1.95, side(4.1, -3.57), side(4.1, 3.57));
      path(c, shadow, 1.12, side(2.2, 1.82), side(9.36, 2.4));
    } else {
      path(c, quick ? '#c9dac4' : '#5a2633', 1.48, side(2.3, 2), side(5.3, 0.3), side(8, 1.44));
      path(c, shadow, 1.22, side(0.5, 2.01), side(1.84, -0.2));
    }
  }
  c.save();
  c.lineCap = c.lineJoin = 'round';
  // Distinct contact under the back, shins and palms instead of a
  // single hovering ellipse under the centre of a horizontal body.
  contactShade(c, 0, 0.6, 12 - 2 * low, 4.7, 0.68);
  if (low > 0.04) {
    c.save();
    c.globalAlpha *= low;
    path(c, '#11151e66', 7.3 * size, flat(hip), flat(neck), flat(head));
    for (const v of [near, back]) {
      path(c, '#11151e4b', 3.64, flat(v.foot), flat(v.knee), flat(v.root));
      path(c, '#1016234d', 3.25, flat(v.elbow), flat(v.wrist));
    }
    c.restore();
  }
  arm(back, true);
  leg(back, true);
  leg(near, false);
  torso();
  arm(near, false);
  c.save();
  c.translate(...face);
  c.rotate(roll + 0.17 * (p.id % 2 ? 1 : -1));
  if (sick) {
    const cos = -dx * (1 - drape) + (p.id % 2 ? 0.49 : -0.49) * drape;
    c.scale(WALKER_SCALE, WALKER_SCALE);
    drawHead(c, p, cos, dy > 0.38 && drape < 0.34, !p.hp);
  } else {
    disk(c, ink, 0, 0, 4.95, 4.8);
    disk(c, tone, 0, 0.43, 3.82, 3.65);
    disk(c, trim, 0, -1.48, 4.02, 2.24);
    if (p.lookY < -0.16 && low < 0.6) disk(c, trim, 0, 0, 4.17, 3.89);
    else {
      rect(c, ink, -1.98, 0.1, 1.05, 1.03);
      rect(c, ink, 1, 0.1, 1.05, 1.03);
    }
  }
  c.restore();
  if (!zombie && !p.hp) {
    rect(c, ink, -6, -25, 12, 12);
    rect(c, '#ed6556', -5, -24, 10, 10);
    rect(c, '#fff9db', -1, -22, 2, 6);
    rect(c, '#fff9db', -3, -20, 6, 2);
  }
  c.restore();
}

function detail(c, z, hot) {
  // B124. The marker and the satchel match the map symbol.
  if (z.breed === 4) {
    const y = hot || z.hp < fullHP[z.breed] ? -48 : -43,
      x = z.mode ? 12 : 0;
    disk(c, '#122333', x, y, 6.3);
    disk(c, '#156662', x, y, 5.1);
    rect(c, '#79ffeb', x - 3.6, y - 1.2, 7.2, 2.4);
    rect(c, '#79ffeb', x - 1.2, y - 3.6, 2.4, 7.2);
  }
  if (z.hp < fullHP[z.breed] || hot) {
    const y = z.breed === 3 ? -42 : -39;
    rect(c, ink, -11, y, 22, 4);
    rect(c, '#f3694d', -10, y + 1, Math.ceil((20 * z.hp) / fullHP[z.breed]), 2);
  }
}

export function drawInfected(c, z, t, reduced, hot) {
  if (z.hp === 0 || (z.mode >= 11 && z.mode <= 13)) return collapsed(c, z, t, false, reduced);
  const g = z.gait;
  if (!g) return;
  // B116. Still infected cost one blit during someone else's walk.
  // There is at most one tiny tile per infected, even after many revivals.
  if (!hot && !z.mode && !g.active && !g.settling && !(t - z.hitAt < 200)) {
    if (!z.tile) {
      z.tile = surface(56, 64);
      z.tile.translate(28, 54);
    }
    if (z.angle !== g.angle || z.health !== z.hp) {
      z.tile.clearRect(-28, -54, 56, 64);
      paint(z.tile, z, g, t, reduced, false);
      z.angle = g.angle;
      z.health = z.hp;
    }
    c.drawImage(z.tile.canvas, -28, -54);
    return;
  }
  paint(c, z, g, t, reduced, hot);
}
function paint(c, z, g, t, reduced, hot) {
  const rig = skeleton(g, reduced);
  const [clothColor, dark, light, trousers, knee] = fabric[z.breed];
  const base = z.coat || clothColor;
  const heavy = z.breed === 3,
    quick = z.breed === 2;
  // B125. Brace against the frame, tuck the leading knee and swing the
  // trailing foot over the sill. The shadow stays on the pavement.
  const climbing = z.mode === 8 || z.mode === 9;
  const progress = climbing ? z.crossing : 0;
  const arch = climbing ? Math.sin(Math.PI * progress) : 0;
  const thump = z.mode === 7 || z.mode === 14;
  const cycle = thump ? ((t - z.since) % 1000) / 1000 : 0;
  const punch = thump ? Math.max(0, 1 - Math.min(Math.abs(1 - cycle), cycle) / 0.24) : 0;
  const coil = thump ? Math.sin(cycle * Math.PI) : 0;
  // B127. Arms reach the chest during a hold. A claw motion only
  // follows a resolved contact. No client-side wind-up clock exists.
  const gripping = z.mode === 10;
  const resistance = gripping && t - z.resistAt < 340 ? Math.sin((Math.PI * (t - z.resistAt)) / 340) : 0;
  const struggle = gripping && !reduced ? Math.sin((t - z.since) * 0.013) - 3.7 * resistance : 0;
  const lunge = Math.max(0, 1 - (t - (z.blowAt ?? -Infinity)) / 345);
  const brace =
    z.mode === 4 || t - z.pushAt < 370 ? Math.max(0, 1 - (t - (z.mode === 4 ? z.since : z.pushAt)) / 370) : 0;
  const back = g.sin < -0.32;
  const front = g.cos < 0 ? 1 : -1;
  const shamble = Math.sin(g.phase * tau + z.id) * g.effort;
  const size = heavy ? 1.18 : quick ? 0.86 : 1;
  const hurt = t - z.hitAt < 180;
  const lateral = rig.sway + 1.03 * shamble;
  const at = (x, y, h) => rig.at(x + lateral, y, h);
  const hip = rig.pelvis;
  const bend =
    arch * 6.4 +
    punch * 4.45 -
    coil * 3.3 +
    (3.4 + (quick ? 2.56 : 0) + shamble * 1.32 + 5 * lunge + (gripping ? 3 + struggle : 0) - 9 * brace);
  const shoulder =
    hip +
    10.18 +
    (heavy ? 2 : 0) -
    (quick ? 2.1 : 0) -
    (gripping ? 1.1 : 0) -
    Math.abs(shamble) * 0.81 -
    arch * 4.5 -
    punch * 1.74;
  c.save();
  c.lineJoin = c.lineCap = 'round';
  contactShade(c, 0, 0.7, 13.8 * size, 5, 0.81);
  detail(c, z, hot);
  if (climbing) c.translate(0, -arch * (z.mode === 8 ? 10.1 : 12.8));
  c.scale(WALKER_SCALE, WALKER_SCALE);
  for (const joint of rig.legs) {
    if (climbing) {
      const side = joint.side;
      const reach = side > 0 ? 8.5 : -2.9;
      const tuck = arch * arch;
      const slide = (base, forward, h) => {
        const [x, y] = rig.at(3.1 * side, forward, h);
        base[0] += arch * (x - base[0]);
        base[1] += arch * (y - base[1]);
      };
      slide(joint.knee, reach + 2.1, 16 + 3 * tuck);
      slide(joint.ankle, reach - 6, 7.2 + 3 * tuck);
      slide(joint.heel, reach - 7, 5 + 3 * tuck);
      slide(joint.toe, reach - 2.9, 5 + 2 * tuck);
    }
    const colour = joint.side === front ? knee : trousers;
    cloth(c, colour, knee, 4.5 * size, joint.hip, joint.knee);
    bone(c, trousers, 3.35 * size, joint.knee, joint.ankle);
    path(c, '#1c2227', 3.84, joint.heel, joint.toe);
    path(c, '#76645a', 1.34, joint.heel, joint.toe);
    if (joint.side === 1) disk(c, '#8a987f', ...joint.knee, 1.8, 1.1);
  }
  function arm(s) {
    const raised = z.mode === 1 || gripping || lunge > 0 || z.mode === 6 || climbing || thump;
    const lift = raised ? (quick ? 6.3 : 5.4) + s * shamble * 1.1 : 2 + Math.sin(z.id + s) * 1.8;
    const y = bend + lift - struggle;
    const h = shoulder - (raised ? 2.4 : 5.2) - s * 0.81 + (gripping ? 1.2 : 0);
    const collar = at(s * 4.7 * size, bend, shoulder - 0.5);
    const elbow = at(s * 5.5 * size, y - 4.8 * arch - 3.3 * coil, h + 3.8 * coil - 3.95 * arch);
    const wrist = at(
      s * 4.6 * size,
      y + lift + (gripping ? 1.4 : 4 * lunge) - coil * 5.65 - arch * (8 + 7 * progress),
      h - (raised ? 1.9 : 5.68) + 2 * lunge + 10.7 * coil - arch * 9.35
    );
    cloth(c, s === front ? base : dark, light, 3.83 * size, collar, elbow);
    bone(c, s === front ? '#87a080' : shade, 2.7 * size, elbow, wrist);
    disk(c, ink, ...wrist, 2.15, 2.3);
    disk(c, s === front ? skin : '#8ca27f', ...wrist, 1.48, 1.72);
  }
  arm(-front);
  const collar = at(0, bend, shoulder - 0.6);
  const waist = at(0, 1, hip);
  cloth(c, hurt && !reduced ? '#fff0c5' : base, light, 9.5 * size, collar, waist);
  const band = at(0, bend * 0.65, hip + 3.3);
  if (z.breed === 4) {
    const x = band[0] - g.cos * 3.25,
      y = band[1] - 1.7;
    path(c, '#265363', 2.4, [collar[0] + g.cos * 4, collar[1] - 2], [x, y]);
    rect(c, ink, x - 5.1, y - 4.7, 10.2, 10.4);
    rect(c, '#127372', x - 4, y - 3.6, 8, 8.2);
    rect(c, '#a6fff0', x - 3, y - 3.7, 6, 1.3);
    rect(c, '#e4fff5', x - 2.5, y, 5, 1.7);
    rect(c, '#e4fff5', x - 0.85, y - 1.65, 1.7, 5);
  } else if (heavy) {
    path(c, '#efdd7d', 2.14, [band[0] - 5, band[1] - 0.58], [band[0] + 4.9, band[1] + 0.35]);
    path(c, dark, 1.48, [band[0] - 3.3, band[1] + 1], [collar[0] - 3, collar[1] - 1]);
  } else {
    path(
      c,
      quick ? '#e4ecca' : '#542938',
      1.25,
      [band[0] - 3, band[1] + 1.6],
      [collar[0] + 0.2, collar[1] - 0.79]
    );
    rect(c, dark, waist[0] - 3, waist[1] + 1, 1.4, 4.1);
    rect(c, dark, waist[0] + 0.35, waist[1] + 0.7, 2, 3.6);
  }
  arm(front);
  const [x, y] = at(1.14, bend + 1.43, shoulder + 4.5 - brace);
  c.translate(x, y);
  c.rotate((quick ? -0.22 : 0.22) + shamble * 0.13 + brace * 0.32);
  drawHead(c, z, g.cos, back, false);
  c.restore();
}

// B139. Share facial features and headgear at every inclination.
function drawHead(c, z, cos, back, dead) {
  const quick = z.breed === 2,
    heavy = z.breed === 3;

  disk(c, ink, 0, 0, 5.44, 5.58);
  disk(c, '#77836a', 0, 0.18, 4.64, 4.94);
  disk(c, skin, cos * 0.75, 0.04, 3.91, 4.6);
  if (!back) {
    const face = cos * 2.16;
    rect(c, '#322129', face - 2.97, -0.81, 5.81, 2.44);
    for (const i of [-1, 1])
      rect(
        c,
        dead ? '#422c31' : quick ? '#ff6436' : '#ffd084',
        face + i * (1.8 - Math.abs(cos) * 0.6) - 0.6,
        -0.33,
        1.36,
        1.19
      );
    rect(c, '#532829', face - 1.92, 2.52, 3.42, 1.7);
    rect(c, '#e9e2b2', face - 1.88, 2.49, 1.66, 0.73);
  } else disk(c, '#313430', -0.47, -0.22, 4.38, 4.35);
  if (z.breed === 4) {
    disk(c, ink, 0, -3.4, 5.8, 3);
    disk(c, '#effcea', 0, -3.6, 5.1, 2.4);
    rect(c, '#1e9186', -5.8, -3, 11.6, 1.75);
    if (!back) rect(c, '#60b4a9', cos * 1.85 - 3.4, 1.64, 6.8, 2.9);
  } else if (heavy) {
    disk(c, ink, 0, -3, 5.65, 3.38);
    disk(c, '#dc952d', 0, -3, 5.24, 2.8);
    rect(c, '#ffe274', -5.8, -2.7, 11.6, 1.56);
  } else {
    shape(c, quick ? '#413035' : '#39362e', [
      [-4.8, -1.2],
      [-4.91, -5],
      [-1.8, -4.85],
      [-1.9, -6.5],
      [1.34, -5.15],
      [3.73, -5.4],
      [5, -1.8],
      [1.28, -3],
      [0.32, -1],
      [-1.46, -2.81],
    ]);
  }
}
