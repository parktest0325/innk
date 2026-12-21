// B106. Legs follow world contacts. Only guests in a large moving crowd share stride poses.
import {
  combatMotion,
  weaponRig,
  tipOf,
  actionMs,
  closeMotion,
  tuckLegs,
  STOMP,
  SLAM,
  contactMs,
} from './combat.js';
import {codeAt, armPart, legPart} from './survival/anatomy.js';
import {skeleton, WALKER_HEIGHT, WALKER_SCALE} from './gait.js';
import {contactShade, surface, rectangle as rect, disk, shape} from './projection.js';

const tau = 2 * Math.PI;
const ink = '#171f2b',
  seam = '#342a28',
  palm = '#e4a778';
const jackets = [
  ['#ed812e', '#b54920', '#ffbd53', '#78371e', '#25232b', '#514135'],
  ['#47a8a3', '#235a60', '#9eebcc', '#1c4247', '#342838', '#66403c'],
  ['#c6554b', '#7a3241', '#ffa16d', '#4a2730', '#403229', '#856047'],
  ['#abb76a', '#637344', '#ebe59a', '#3f4732', '#222736', '#514349'],
  ['#6d85c8', '#3a4786', '#b5d6ff', '#272e57', '#2e2531', '#694545'],
];
// B126, B130. Use the same coat through falls and reanimation.
const jacketFor = (id, local) => (local ? 0 : 1 + (id % 4));
export const survivorPalette = (id, local) => jackets[jacketFor(id, local)];
const atlas = new Map();
function line(c, colour, width, ...points) {
  c.lineWidth = width;
  c.strokeStyle = colour;
  c.beginPath();
  for (const v of points) c.lineTo(v[0], v[1]);
  c.stroke();
}
function part(c, a, b, width, base, edge, glint) {
  line(c, ink, width + 1.5, a, b);
  line(c, base, width, a, b);
  line(c, edge, width * 0.47, [a[0] + width * 0.2, a[1]], [b[0] + width * 0.2, b[1]]);
  if (glint) line(c, glint, 0.85, [a[0] - width * 0.27, a[1] - 0.32], [b[0] - width * 0.27, b[1] - 0.32]);
}

function boot(c, {ankle, heel, toe}) {
  line(c, '#131d25', 3.53, heel, toe);
  line(c, '#795441', 2.29, ankle, heel, toe);
  line(c, '#a4815d', 1.01, ankle, [toe[0], toe[1] - 0.4]);
  line(c, '#e1c187', 0.79, [heel[0], heel[1] + 1.04], [toe[0], toe[1] + 1.04]);
  rect(c, '#f6d790', toe[0] - 0.94, toe[1] - 0.92, 1.58, 0.84);
}
function barrel(c, point) {
  const tip = point(20.5);
  line(c, '#cb8845', 2.84, point(8.9), tip);
  line(c, '#ffd18a', 1.4, point(10.4), tip);
  line(c, '#ffefbf', 0.69, point(17.4), point(20.3));
  line(c, '#89582d', 2.95, point(16.9), point(17.6));
}

// B113. Hand and club trajectories use the same projected shoulder as locomotion.
function pose(c, style, rig, breath, action = null, recoil = 0, reduced = false, body = 0) {
  c.save();
  c.scale(WALKER_SCALE, WALKER_SCALE);
  const {legs, cos: side, sin: front, pelvis, sway, swing, weight, jog} = rig;
  const lean = rig.lean + (action?.club ? 0.76 : 0) + (action?.drive || 0) - recoil * 4.9;
  c.lineCap = c.lineJoin = 'round';
  const flank = Math.abs(side);
  const [fabric, shadow, light, under, hair, streak] = jackets[style];
  const back = front < -0.3;
  const run = weight * jog;
  const shoulder = pelvis + 12.04 - run * 0.47 + breath * 0.36 - (action?.fold || 0);
  const neck = shoulder + 1.26;
  const near = side >= 0 ? -1 : 1;
  const twist = action?.twist || 0;
  const turn = Math.cos(twist),
    rise = Math.sin(twist);
  const at = (lateral, forward, h) => {
    const shoulderWeight = Math.max(0, Math.min(1, (h - pelvis) / 9));
    return rig.at(
      lateral * (1 + (turn - 1) * shoulderWeight) +
        sway * (h > shoulder ? 0.38 : 0.81) +
        (action?.sway || 0) * shoulderWeight,
      forward + rise * lateral * shoulderWeight + (action?.transfer || 0) * (1 - shoulderWeight) * 2,
      h
    );
  };

  // B123. Place a torn cuff or a dressing across the actual joint.
  // Both the still sprite and the articulated model use this paint pass.
  function dressing(slot, a, b, radius = 1.98) {
    const code = codeAt(body, slot);
    if (!code) return;
    const x = a[0] * 0.56 + b[0] * 0.44,
      y = a[1] * 0.56 + b[1] * 0.44;
    const dx = b[0] - a[0],
      dy = b[1] - a[1];
    const k = radius / Math.max(0.5, Math.hypot(dx, dy));
    const start = [x - dy * k, y + dx * k],
      end = [x + dy * k, y - dx * k];
    line(c, '#3b2731', 3.2, start, end);
    line(c, code & 4 ? '#ebecdb' : code & 8 ? '#f6a345' : '#c3483c', 2.21, start, end);
    rect(c, code & 4 ? '#b3c5bc' : '#ff9e77', x - 1, y - 0.65, 1.3, 1.1);
  }
  function leg(joint, far) {
    const {hip, knee, ankle, heel, toe} = joint;
    const dim = far && flank > 0.25;
    part(c, hip, knee, 4.38, dim ? '#364154' : '#52637a', '#273244', dim ? null : '#94a0ac');
    part(c, knee, ankle, 3.65, dim ? '#283345' : '#435469', '#222939', dim ? null : '#7b8492');
    line(c, '#252f40', 1.24, [knee[0] - 1.48, knee[1] + 0.58], [knee[0] + 1.21, knee[1] + 0.06]);
    if (body) dressing(legPart(joint.side), hip, knee, 2.3);
    boot(c, joint);
  }

  function arm(sign) {
    const forward = -sign * weight * swing;
    const x = sign * 4.81;
    const y = lean + forward * 0.87;
    const h = shoulder - 0.92;
    const upper = forward * (0.51 + jog * 0.35) - (0.16 + run * 0.33) + recoil * 0.45;
    const lower = upper + 0.27 + weight * (0.22 + 1.01 * jog);
    const elbowY = y + 6.44 * Math.sin(upper),
      elbowH = h - 6.44 * Math.cos(upper);
    const collar = at(x, y, h);
    const elbow = at(sign * (5.65 + 0.35 * weight), elbowY, elbowH);
    const hand = at(
      sign * (5.87 - Math.max(0, forward) * 1.82),
      elbowY + 6.37 * Math.sin(lower),
      elbowH - 6.37 * Math.cos(lower)
    );
    const dim = sign !== near && flank > 0.25;
    sleeve(collar, elbow, dim);
    forearm(elbow, hand, dim, sign);
    palmAt(elbow, hand, dim);
  }
  function sleeve(collar, elbow, dim) {
    part(c, collar, elbow, 3.65, dim ? shadow : fabric, under, dim ? null : light);
    rect(c, light, collar[0] - 1.12, collar[1] - 0.78, 1.54, 0.85);
  }
  function forearm(elbow, hand, dim, sign) {
    part(c, elbow, hand, 3.16, dim ? under : shadow, under, dim ? null : fabric);
    if (body) dressing(armPart(sign), elbow, hand, 1.58);
  }
  function palmAt(elbow, hand, dim) {
    const cuff = [hand[0] * 0.82 + elbow[0] * 0.18, hand[1] * 0.82 + elbow[1] * 0.18];
    line(c, '#202c34', 3.7, hand, cuff);
    disk(c, ink, ...hand, 1.96, 2.02);
    disk(c, dim ? '#a97552' : palm, hand[0] - 0.2, hand[1] - 0.08, 1.37, 1.44);
    if (!dim) rect(c, '#ffe1ad', hand[0] - 0.99, hand[1] - 1.11, 1.32, 0.64);
  }
  // B122. Both hands keep their side of the same grip even on a camera
  // reversal. Sort segments separately when a forearm crosses the jacket.
  const weapon = action ? weaponRig(rig, action, shoulder, lean) : null;
  function layer(frontLayer) {
    const project = weapon.project;
    for (const a of weapon.arms) {
      const dim = a.sign !== near && flank > 0.25;
      if (a.upperFront === frontLayer) sleeve(project(a.collar), project(a.elbow), dim);
      if (a.lowerFront === frontLayer) forearm(project(a.elbow), project(a.hand), dim, a.sign);
    }
    if (action.club && (weapon.cut || weapon.front === frontLayer)) {
      const point = (q) => project(weapon.shaft(q));
      const handle = point(-3.34),
        tip = point(20.5);
      // B141. The front half is clipped in the projected shaft's
      // coordinates. Leave a continuous bat behind the character.
      if (weapon.cut && frontLayer) {
        const q = point(weapon.cut);
        const a = Math.atan2(tip[1] - handle[1], tip[0] - handle[0]);
        c.save();
        c.translate(...q);
        c.rotate(a);
        c.beginPath();
        c.rect(weapon.tipFront ? 0 : -42, -30, 42, 60);
        c.clip();
        c.rotate(-a);
        c.translate(-q[0], -q[1]);
      }
      if (
        (!weapon.cut || weapon.tipFront === frontLayer) &&
        action.move === 3 &&
        !reduced &&
        action.elapsed > 346 &&
        action.elapsed < 515
      ) {
        // The sweep follows the projected end of the same rigid bat.
        const path = [tip];
        for (const offset of [12, 25, 38, 51]) {
          const prev = combatMotion(3, action.elapsed - offset, true);
          path.push(tipOf(rig, prev, shoulder + action.dip - prev.dip, lean - action.drive + prev.drive));
        }
        line(c, '#ffe5a31a', 2.5, ...path);
        line(c, '#fff3cc47', 1.1, ...path.slice(0, 3));
      }
      line(c, ink, 3.32, handle, tip);
      line(c, ink, 4.47, point(10.6), tip);
      line(c, '#90603d', 2.02, handle, tip);
      barrel(c, point);
      line(c, '#253139', 2.12, handle, point(3.96));
      line(c, '#f1e6c6', 2.01, point(3.03), point(4.16));
      line(c, ink, 3.88, handle, point(-3.12));
      line(c, '#df9b57', 2.35, handle, point(-3.12));
      if (weapon.cut && frontLayer) c.restore();
    }
    for (const a of weapon.arms)
      if (a.handFront === frontLayer)
        palmAt(project(a.elbow), project(a.hand), a.sign !== near && flank > 0.25);
  }
  function bag() {
    const [x, y] = at(0, lean - 3.62, shoulder - 2.9);
    const width = 4.52 - flank * 1.83;
    const q = width;
    c.save();
    c.translate(x, y);
    c.rotate(side * run * 0.12 + weight * swing * 0.045 + twist * 0.13);
    shape(
      c,
      '#42362e',
      [
        [-q, -0.93],
        [-q * 0.68, -2.35],
        [q * 0.87, -1.98],
        [q + 0.32, 0.4],
        [q - 0.19, 8.05],
        [q * 0.55, 9.1],
        [-q + 0.7, 8.86],
        [-q - 0.3, 7.48],
      ],
      ink,
      1.4
    );
    rect(c, '#776345', -q + 0.47, -1.07, 2 * q - 1.06, 7.58);
    rect(c, '#9d8a62', -q + 0.44, -0.97, q * 1.78, 2.12);
    rect(c, '#3f493e', -q + 0.3, 2.7, 2 * q - 0.9, 4.1);
    rect(c, '#b4b294', -q + 0.4, 2.74, 2 * q - 1.07, 0.81);
    rect(c, '#354047', -0.71, -1.44, 1.37, 3.9);
    rect(c, '#b9e3c3', -0.92, 4.43, 2, 0.94);
    rect(c, '#daa85b', q - 0.62, 0.1, 1, 1.27);
    c.restore();
  }
  function jacket() {
    const y = at(0, lean, shoulder - 1.26),
      hip = at(0, 0, pelvis + 0.41);
    part(c, y, hip, 8.78 - flank * 1.42, fabric, shadow, light);
    const hood = at(0, lean - 0.56, neck);
    disk(c, ink, ...hood, 5.43, 2.84);
    disk(c, shadow, hood[0], hood[1] + 0.14, 4.72, 2.18);
    line(c, light, 1.2, [hood[0] - 3.9, hood[1] - 0.49], [hood[0] - 0.42, hood[1] + 0.33]);
    if (!back) {
      // Padded jacket, zipper, pocket and backpack webbing.
      for (const sign of [-1, 1]) {
        const a = at(sign * 3.14, lean + 1.09, shoulder - 0.33);
        const b = at(sign * 2.83, lean * 0.58 + 2.14, shoulder - 6.73);
        line(c, '#393632', 1.61, a, b);
        rect(c, '#d8ae6c', b[0] - 0.64, b[1] - 0.82, 1.04, 0.82);
      }
      const a = at(0, lean + 2.98, shoulder + 0.04),
        b = at(0, 3.1, pelvis + 0.13);
      line(c, under, 1.03, a, b);
      rect(c, light, a[0] - 0.46, a[1] + 1.46, 1, 0.98);
      const [x, v] = at(-1.9, lean + 2.22, shoulder - 3.78);
      rect(c, '#f0dbac', x - 1, v, 1.6, 0.9);
    }
    if (body) dressing(2, at(0, lean + 2.9, shoulder - 2), hip, 3.75);
    line(c, '#202832', 2.4, [hip[0] - 3.5, hip[1] + 0.34], [hip[0] + 3.5, hip[1] + 0.76]);
    if (!back) rect(c, '#98805a', hip[0] + side * 2 - 0.88, hip[1] - 0.26, 1.8, 1.25);
  }
  function head() {
    const [x, y] = at(0, lean + 0.66, neck + 4.67 + breath * 0.15);
    c.save();
    c.translate(x, y);
    if (side < 0) c.scale(-1, 1);
    c.rotate(flank * (run * 0.097 - 0.043 + (action?.drive || 0) * 0.034));
    // Chin and neck beneath an asymmetric silhouette. Hair covers the nape
    // on back views, the turned profile leaves a cheek and one ear visible.
    rect(c, '#9c6245', -1.75, 1.8, 3.5, 3.66);
    const outline = [
      [-4.6, -1.55],
      [-3.8, -3.86],
      [-0.73, -4.81],
      [2.72, -4.25],
      [4.22, -2.94],
      [3.86, 1.62],
      [2.7, 3.6],
      [0.15, 4.46],
      [-2.54, 3.42],
      [-4.06, 1.43],
    ];
    shape(c, back ? hair : '#bf7954', outline, ink, 1.37);
    if (!back) {
      shape(c, '#ffcc93', [
        [flank * 2.81 - 2.8, -1.87],
        [3.4, -2.16],
        [3.74, 0.15],
        [3.58 + flank * 0.88, 1.21],
        [3.28, 1.48],
        [2.66, 3.04],
        [0.42 + flank, 3.62],
        [-1.87 + flank * 2, 1.24],
      ]);
      rect(c, '#e29368', -0.51 + flank * 2.26, 0.72, 1, 1);
      if (flank < 0.89) rect(c, ink, -2.04 + flank * 2.07, -0.39, 1.07, 1.53);
      rect(c, ink, 1.29 + flank * 0.85, -0.51, 1.18, 1.6);
      rect(c, '#944a38', -0.34 + flank * 2.1, 2.47, 1.55, 0.7);
      disk(c, palm, -3.8 + flank * 2.64, 0.71, 0.97, 1.23);
    }
    shape(c, hair, [
      [-4, 1.86],
      [-4.52, -2.69],
      [-3.54, -3.98],
      [-4.05, -4.7],
      [-2, -4.31],
      [-0.74, -5.54],
      [1.14, -4.83],
      [3.27, -4.31],
      [4.94, -2.65],
      [3.05, -1.82],
      [2.21, -0.86],
      [1.06, -1.84],
      [-0.12, -1.11],
      [-1.04, -0.64],
      [-0.8, -1.73],
      [-2.26 + flank * 1.83, -0.21],
      [-2.69 + flank * 1.48, 1.3],
      [-3.11, 1.02],
    ]);
    shape(c, streak, [
      [-3.9, -2.18],
      [-1.53, -4.15],
      [1.26, -3.94],
      [-0.95, -3.38],
      [-1.93, -2.5],
      [-1.89, -3.11],
    ]);
    rect(c, '#a18364', -1.96, -4.44, 1.48, 0.54);
    if (back) {
      rect(c, '#141b26', -3.29, 1.04, 6.03, 1.82);
      rect(c, streak, -3.66, -0.07, 1.55, 0.76);
      if (flank > 0.32) disk(c, '#c18357', 3.46, 1.19, 0.83, 1.14);
    }
    if (body) dressing(1, [0.85, -5], [-0.51, -0.2], 3.97);
    c.restore();
  }

  leg(legs[0], true);
  leg(legs[1], false);
  const swingInFront = front > 0.44 && near * swing > 0 && weight > 0.05;
  if (weapon) layer(false);
  else if (!swingInFront) arm(-near);
  if (!back) bag();
  jacket();
  if (back) bag();
  const headBehind = weapon?.front && front > 0.2;
  if (headBehind) head();
  if (weapon) layer(true);
  else {
    if (swingInFront) arm(-near);
    arm(near);
  }
  if (!headBehind) head();
  c.restore();
  if (action?.move === SLAM) return weapon;
}

// B116. With a large crowd, visitors in the same direction and stride
// phase can share a pose. Keep local, injured and combat poses exact.
// Recycle old tile buffers so a long session cannot grow the atlas.
const runningTiles = new Map(),
  turnTiles = new Map();
function crowdTile(g, style, armed, reduced) {
  const facing = ((Math.round((g.angle * 16) / tau) % 16) + 16) % 16;
  // B141. When a whole street turns, keep the outside boot consistent
  // with the turn. Reserve 96 of the 320 idle buffers for these short
  // poses. They cannot evict the regular run cycle every time people turn.
  const turn = g.stepScale > 0.88 ? 0 : g.turnSide > 0 ? 1 : 2;
  const steps = turn ? 12 : 16;
  const phase = Math.round(g.phase * steps) % steps;
  const key =
    phase +
    16 * facing +
    256 * (style + (armed ? 5 : 0) + (reduced ? 10 : 0) + (g.jog > 0.5 ? 20 : 0) + turn * 40);
  const tiles = turn ? turnTiles : runningTiles;
  let tile = tiles.get(key);
  if (tile) return tile.canvas;
  if (tiles.size >= (turn ? 96 : 256)) {
    const oldest = tiles.keys().next().value;
    tile = tiles.get(oldest);
    tiles.delete(oldest);
    tile.clearRect(-28, -54, 56, 70);
  } else {
    tile = surface(56, 70);
    tile.translate(28, 54);
  }
  const guard = combatMotion(0, 0, armed);
  pose(tile, style, skeleton(g, reduced, guard), 0, guard);
  tiles.set(key, tile);
  return tile.canvas;
}
export function walker(c, p, t, local, still, reduced, crowd = false) {
  const g = p.gait;
  const armed = Boolean(p.gear >>> 12);
  const elapsed = t - p.actAt;
  const move = elapsed >= 0 && elapsed < actionMs[p.move] ? p.move : 0;
  const recoil = t - p.hitAt < 330 ? Math.max(0, 1 - (t - p.hitAt) / 330) : 0;
  const crossing = p.pose === 4 || p.pose === 5;
  const contact = p.pose === 1 || crossing;
  const motion = contact || g.active || g.settling > 0 || move || recoil || (g.low > 0 && g.low < 1);
  const breath = reduced || still || motion ? 0 : Math.round(Math.sin(t * 0.00174 + p.id * 1.24));
  const style = jacketFor(p.id, local);
  const share =
    crowd &&
    !contact &&
    !g.low &&
    !local &&
    !move &&
    !recoil &&
    g.active &&
    g.effort > 0.78 &&
    !p.body &&
    !p.strike &&
    (g.jog < 0.18 || g.jog > 0.85);
  const action = contact
    ? closeMotion(p, move, elapsed, t, reduced)
    : motion && !share
      ? combatMotion(move, elapsed, armed, p.swingDistance)
      : null;
  const rig = motion && !share ? skeleton(g, reduced, action) : null;
  // B140. Root motion only affects the drawing. The marker stays
  // at the server position while the attacker takes the short step.
  const step = (action?.advance || 0) * WALKER_SCALE;
  const reachX = step * g.cos,
    reachY = step * g.sin * 0.5;
  if (step) {
    c.save();
    c.translate(reachX, reachY);
  }
  const dx = rig ? (rig.sway * g.sin + g.cos * rig.lean * 0.35) * WALKER_SCALE : 0;
  contactShade(c, dx, 0.3, (14.25 + g.effort) * WALKER_SCALE, 4.6, 0.65);
  if (crossing) {
    // The cast shadow stays on the street throughout the vault.
    tuckLegs(rig, p.crossing);
  } else
    for (const f of g.feet) {
      if (move === STOMP && f.side === -1) continue;
      contactShade(c, f.x - g.x, (f.y - g.y) * 0.5 + 0.34, 5.1, 1.94, f.z < 1 ? 1 : 0.34);
    }
  if (local) {
    c.beginPath();
    c.ellipse(-reachX, -reachY, 11.6, 5.3, 0, 0.13, Math.PI - 0.13);
    c.strokeStyle = '#79ffcf';
    c.lineWidth = 1.32;
    c.stroke();
  }
  if (crossing) c.translate(0, -jump(p));
  let weapon;
  if (share) c.drawImage(crowdTile(g, style, armed, reduced), -28, -54);
  else if (motion) {
    weapon = pose(c, style, rig, breath, action, recoil, reduced, p.body);
  } else {
    const key =
      ((style + (armed ? jackets.length : 0) + (p.sneaking ? 2 * jackets.length : 0)) * 32 +
        (((Math.round((g.angle * 32) / tau) % 32) + 32) % 32)) *
        3 +
      breath +
      (p.body || 0) * 4096;
    let sprite = atlas.get(key);
    if (!sprite) {
      const tile = surface(56, 62);
      tile.translate(28, 54);
      const guard = combatMotion(0, 0, armed);
      pose(tile, style, skeleton(g, reduced, guard), breath, guard, 0, reduced, p.body);
      sprite = tile.canvas;
      if (atlas.size >= 224) atlas.delete(atlas.keys().next().value);
      atlas.set(key, sprite);
    }
    c.drawImage(sprite, -28, -54);
  }
  if (step) c.restore();
  // B140. Only the striking end crosses the plane of a nearer body.
  // Hand the exact pose to the same frame, never run the solver twice.
  if (
    (move === STOMP || move === SLAM) &&
    p.swingTarget &&
    !contact &&
    elapsed >= contactMs[move] - 96 &&
    elapsed <= contactMs[move] + 169
  ) {
    return {
      p,
      id: p.swingTarget,
      reachX,
      reachY,
      weapon,
      foot: weapon ? null : rig.legs.find((j) => j.side === -1),
    };
  }
}

export function paintContact(c, hit, target) {
  const {p, reachX, reachY, weapon, foot} = hit;
  c.save();
  c.beginPath();
  c.ellipse(0, -3, 22, 13, 0, 0, tau);
  c.clip();
  c.translate(
    Math.round(p.u) - Math.round(target.u) + reachX,
    Math.round(p.v) - Math.round(target.v) + reachY
  );
  c.scale(WALKER_SCALE, WALKER_SCALE);
  c.lineCap = c.lineJoin = 'round';
  if (weapon) {
    const point = (d) => weapon.project(weapon.shaft(d));
    line(c, ink, 4.47, point(10.6), point(20.5));
    barrel(c, point);
  } else boot(c, foot);
  c.restore();
}

// B136. The small local marker belongs above the scene even when another
// survivor or a post briefly hides the player's head. The boots stay below.
export function leadMarker(c, p) {
  c.save();
  c.translate(Math.round(p.u), Math.round(p.v) - jump(p));
  const g = p.gait;
  // A close target directly above the player can occupy the marker.
  if (p.strike && p.lookY < 0 && Math.abs(p.lookX) < 0.92 * -p.lookY) c.globalAlpha *= 0.32;
  const y = -WALKER_HEIGHT - 13 + 4 * g.low;
  shape(
    c,
    '#65ffda',
    [
      [-5.6, y],
      [5.6, y],
      [0, y + 6.56],
    ],
    '#132933',
    1.23
  );
  rect(c, '#e5fff7', -2.55, y + 0.56, 5.1, 0.74);
  c.restore();
}

function jump(p) {
  if (p.pose !== 4 && p.pose !== 5) return 0;
  return Math.sin(p.crossing * Math.PI) * (p.pose === 4 ? 13 : 10.7);
}
