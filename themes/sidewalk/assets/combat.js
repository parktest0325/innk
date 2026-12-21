// B122. A weapon is a rigid segment in the same model space as the walker's
// feet. Positive lateral is the actor's left, independent of camera heading.
import {clamp} from './projection.js';

// B126. The hands move fastest around contact. Loading and recovery
// take most of a stroke. Match encounter.lua without per-frame messages.
// B140. 4–6 are instant world contacts. Keep the values in encounter.lua.
export const STOMP = 7,
  SLAM = 8;
export const groundMove = (m) => m === STOMP || m === SLAM;
export const actionMs = [0, 1030, 900, 1180, 0, 0, 0, 1080, 1400];
export const contactMs = [0, 280, 260, 400, 0, 0, 0, 420, 550];
export const recoveryMs = [0, 1080, 940, 1240, 0, 0, 0, 1140, 1460];
const smooth = (t) => {
  t = clamp(t, 0, 1);
  return t * t * (3 - 2 * t);
};
const mix = (a, b, t) => a + (b - a) * t;

// ms, grip (left, forward, height relative to shoulder), shaft yaw and
// elevation, torso turn, weight shift, knee compression, lateral lean.
// The handle leads the head of the bat. It takes a low path back to guard.
// Carry it just outside the right shoulder. From the front it should
// clear the jacket. During recovery the barrel arcs upright first.
const guard = [0, -4.8, 5.85, -3.6, -2.71, 0.74, 0.57, 0, 0, 0];
const swing = [
  guard,
  [144, -5.43, 5.32, -2.41, -2.78, 1.07, 0.68, -1.14, 1.23, -0.64],
  [262, -6.45, 4.1, -1.31, -2.62, 0.88, 0.81, -0.47, 2, -0.84],
  [334, -3.28, 9.3, -1.82, -1.79, 0.42, 0.44, 1.59, 1.62, -0.26],
  [400, 1.26, 12.52, -3.13, 0.03, -0.17, -0.31, 3.86, 1.45, 0.61],
  [435, 1.98, 12.08, -3.43, 0.28, -0.22, -0.43, 4.03, 1.48, 0.83],
  [539, 6.15, 6.33, -6.51, 1.31, -0.61, -0.97, 3.11, 2.83, 1.43],
  [665, 6.65, 4.49, -7.25, 2.13, -0.68, -1.03, 2.13, 2.85, 1.21],
  [835, 3.3, 7.1, -8.25, 1.34, -0.08, -0.59, 0.91, 1.56, 0.74],
  [944, -0.47, 7.65, -7.62, 0.06, 0.72, -0.08, 0.28, 0.9, 0.22],
  [1060, -3.44, 6.72, -5.31, -1.64, 1.24, 0.35, 0.05, 0.31, 0.03],
  [1180, ...guard.slice(1)],
];
// B140. Both hands come up to the side of the head. Keep the
// barrel behind the wrists until the hips and shoulders drive down.
const overhead = [
  guard,
  [168, -5.54, 5.78, 2.51, -2.83, 1.13, 0.53, -0.36, 1.29, -0.63],
  [322, -3.37, 5.43, 9.41, -3.06, 0.76, 0.36, -1.37, 0.82, -0.41],
  [381, -2.8, 5.79, 9.98, -3.08, 0.91, 0.32, -0.77, 1.31, -0.41],
  [434, -1.73, 8.35, 7.11, -1.78, 1.52, 0.14, 1.93, 2.56, -0.13],
  [491, -0.62, 11.1, 1.1, -0.07, 0.52, -0.02, 5.41, 4.52, 0.11],
  [550, -0.13, 8.8, -8.61, 0, -0.57, -0.17, 8.83, 7, 0.15],
  [598, -0.11, 8.71, -8.52, 0, -0.53, -0.2, 8.92, 7.64, 0.19],
  [742, -0.42, 8.96, -7.95, 0.01, -0.35, -0.22, 7.15, 6.2, 0.12],
  [949, -1.37, 9.83, -5.36, -0.08, 0.06, 0.02, 3.1, 3.12, -0.28],
  [1133, -3.09, 7.7, -4.44, -0.79, 1.04, 0.19, 0.83, 1.61, -0.47],
  [1250, -4.68, 6.5, -3.11, -2.15, 1.28, 0.39, 0.21, 0.47, -0.2],
  [1400, ...guard.slice(1)],
];
// Shape-preserving slopes avoid wrist reversals at the ends of a stroke.
function sample(ms, swing) {
  if (ms <= 0 || ms >= swing[swing.length - 1][0]) return guard;
  let i = 1;
  while (swing[i][0] < ms) i++;
  const a = swing[i - 1],
    b = swing[i],
    prev = swing[i - 2],
    next = swing[i + 1];
  const d = b[0] - a[0],
    t = (ms - a[0]) / d,
    ease = t * t * (3 - 2 * t),
    output = [ms];
  for (let k = 1; k < a.length; k++) {
    const change = b[k] - a[k];
    const l = prev && change * (a[k] - prev[k]) > 0 ? ((b[k] - prev[k]) * d) / (b[0] - prev[0]) : 0;
    const r = next && change * (next[k] - b[k]) > 0 ? ((next[k] - a[k]) * d) / (next[0] - a[0]) : 0;
    output[k] = a[k] + change * ease + t * (1 - t) * (l * (1 - t) - r * t);
  }
  return output;
}
export function combatMotion(move, ms, armed, distance = 1) {
  const elapsed = clamp(ms || 0, 0, actionMs[move]);
  if (!move && !armed) return null;
  const club = move === SLAM || move === 3 || (armed && move !== STOMP);
  const k = move === 3 ? sample(elapsed, swing) : move === SLAM ? sample(elapsed, overhead) : guard;
  let [, x, y, z, yaw, angle, twist, drive, dip, sway] = k;
  let strength = 0,
    load = 0,
    transfer = 0;
  let advance = 0,
    fold = 0,
    lift = 0,
    plant = 0,
    reach = 0;
  if (groundMove(move)) {
    // A short step closes the last part of the distance to the body.
    // No simulation coordinate changes. Both feet return to their track.
    const gap = (clamp(distance, 0, 2.23) * 48) / 1.78;
    if (move === STOMP) {
      load = smooth(elapsed / 262);
      const down = smooth((elapsed - 267) / 153);
      const withdraw = smooth((elapsed - 558) / 345);
      transfer = load * (1 - smooth((elapsed - 596) / 480));
      lift = load * (1 - down) + 0.36 * Math.sin(Math.PI * withdraw);
      plant = down * (1 - withdraw);
      reach = clamp(gap - 3, 7.1, 16.6);
      advance = clamp(gap - reach - 3, 0, 23) * transfer;
      strength = plant;
      twist = 0.46 * lift - 0.28 * plant;
      sway = 1.31 * lift - 0.4 * plant;
      drive = -1.51 * lift + 4.26 * plant + transfer * 0.42;
      dip = 0.8 * lift + 3.2 * plant + 1.03 * transfer;
      fold = plant * 1.27;
    } else {
      transfer = smooth((elapsed - 82) / 360) * (1 - smooth((elapsed - 734) / 666));
      advance = clamp(gap - 35.6, -8, 23) * transfer;
      fold = 3.65 * smooth((elapsed - 364) / 186) * (1 - smooth((elapsed - 618) / 524));
    }
  } else if (move === 3) {
    transfer = smooth((elapsed - 110) / 262) * (1 - smooth((elapsed - 690) / 490));
  } else if (move) {
    const push = move === 1;
    const contact = contactMs[move];
    load =
      smooth(elapsed / (push ? 106 : 100)) *
      (1 - smooth((elapsed - (push ? 88 : 94)) / (contact - (push ? 88 : 94))));
    strength =
      smooth((elapsed - (push ? 72 : 88)) / (contact - (push ? 72 : 88))) *
      (1 - smooth((elapsed - contact - 55) / (push ? 398 : 306)));
    transfer =
      smooth(elapsed / contact) * (1 - smooth((elapsed - contact - 87) / (actionMs[move] - contact - 87)));
    drive = (push ? 3.74 : 3.4) * strength - 0.86 * load;
    twist = push ? 0.08 : 0.66 * load - 0.72 * strength;
    dip = load + 1.92 * transfer;
    sway = (push ? 0 : 0.72) * strength;
    if (club) {
      // Push with the grip and turn the barrel away from the face.
      x += 3.4 * strength;
      y += 6 * strength - load;
      z += 1.7 * strength + 0.73 * load;
      yaw += 1.28 * strength;
      angle -= 0.51 * strength;
      twist = guard[6] - 0.8 * strength;
    }
  }
  const engaged = move ? smooth(elapsed / 150) * (1 - smooth((elapsed - actionMs[move] + 230) / 230)) : 0;
  return {
    move,
    elapsed,
    club,
    x,
    y,
    z,
    yaw,
    angle,
    twist,
    drive,
    dip,
    sway,
    transfer,
    load,
    strength,
    engaged,
    advance,
    fold,
    lift,
    plant,
    reach,
  };
}

// B127, B129. In a clinch the hands brace the attacking shoulder. At a
// sill one hand bears weight while the leading knee goes over the edge.
export function closeMotion(p, move, elapsed, t, reduced) {
  const grip = p.pose === 1;
  const to = p.crossing ?? 0;
  const push = combatMotion(1, grip && move === 1 ? elapsed : 0, false);
  const force = push.strength;
  push.engaged = 1;
  if (grip) {
    const tug = reduced ? 0 : Math.sin((t - p.poseAt) * 0.013) * 0.7 + Math.sin(t * 0.032) * 0.28;
    push.twist = -0.16 + 0.1 * tug + 0.22 * force;
    push.sway = tug;
    push.drive = -2.6 + 5.5 * force + tug;
    push.dip = 2.4 + 0.7 * tug - force;
    push.hold = true;
    push.transfer = 0.52 + force * 0.45;
  } else {
    const fold = Math.sin(to * Math.PI);
    push.twist = Math.sin(to * Math.PI * 2) * 0.43;
    push.transfer = fold;
    push.drive = 6.3 * fold;
    push.dip = 3 * fold;
    push.over = to;
  }
  return push;
}
export function tuckLegs(rig, f) {
  const lift = Math.sin(Math.PI * f);
  for (const leg of rig.legs) {
    const side = leg.side;
    const step = side > 0 ? 0 : 0.14;
    const curl = Math.sin(Math.PI * clamp((f + 0.04 - step) / 0.89, 0, 1));
    const bend = (side > 0 ? 7.3 : -2.1) + 4.6 * (f - 0.5);
    const fold = (part, y, z) => {
      const to = rig.at(3.1 * side, y, z);
      part[0] = mix(part[0], to[0], lift);
      part[1] = mix(part[1], to[1], lift);
    };
    fold(leg.knee, bend + 3.5, 9.4 + 8 * curl);
    fold(leg.ankle, bend - 4, 1.9 + 8.5 * curl);
    fold(leg.heel, bend - 5.5, 1 + 8 * curl);
    fold(leg.toe, bend - 0.8, 0.7 + 8.4 * curl);
  }
}

function unit(x, y, z) {
  const len = Math.hypot(x, y, z) || 1;
  return [x / len, y / len, z / len];
}
// Intersection of equal-radius shoulder and wrist spheres. Project a
// down-and-out elbow pole into that plane so the elbow never flips sides.
function solve(origin, hand, sign) {
  const [x, y, z] = origin;
  const dx = hand[0] - x,
    dy = hand[1] - y,
    dz = hand[2] - z;
  const axis = unit(dx, dy, dz);
  const span = Math.hypot(dx, dy, dz);
  const pole = [sign * 0.66, -0.62, -1];
  const dot = pole[0] * axis[0] + pole[1] * axis[1] + pole[2] * axis[2];
  const dir = unit(pole[0] - dot * axis[0], pole[1] - dot * axis[1], pole[2] - dot * axis[2]);
  const bend = Math.sqrt(Math.max(0.02, 7.35 * 7.35 - span * span * 0.25));
  return [x + dx * 0.5 + dir[0] * bend, y + dy * 0.5 + dir[1] * bend, z + dz * 0.5 + dir[2] * bend];
}

// The four ghost tip samples in the trail need no elbow IK or arm sorting.
function gripFrame(rig, action, shoulder, lean) {
  const {weight, jog, swing: stride, sway} = rig;
  const {twist, engaged} = action;
  const bob = weight * (1 - engaged);
  const gait = bob * stride;
  const turn = twist + gait * 0.057;
  const center = sway * 0.81 + action.sway;
  const grip = [
    center + action.x + gait * 0.26,
    lean + action.y + bob * (jog * 0.41 - 0.33 * stride),
    shoulder + action.z + bob * (0.38 - 0.55 * stride),
  ];
  const yaw = action.yaw + gait * 0.06,
    angle = action.angle + gait * 0.056;
  const axis = [Math.sin(yaw) * Math.cos(angle), Math.cos(yaw) * Math.cos(angle), Math.sin(angle)];
  const shaft = (d) => [grip[0] + d * axis[0], grip[1] + d * axis[1], grip[2] + d * axis[2]];
  return {center, turn, grip, axis, shaft};
}
export function tipOf(rig, action, shoulder, lean) {
  const tip = gripFrame(rig, action, shoulder, lean).shaft(20.5);
  return rig.at(...tip);
}
export function weaponRig(rig, action, shoulder, lean) {
  const {weight, jog, swing: stride, at, sway} = rig;
  const {club, engaged} = action;
  const {center, turn, grip, axis, shaft} = gripFrame(rig, action, shoulder, lean);
  const depth = ([x, y]) => rig.sin * (y - lean) - rig.cos * (x - center);
  function arm(sign) {
    const collar = [
      center + sign * 4.46 * Math.cos(turn),
      lean + sign * 4.46 * Math.sin(turn),
      shoulder - 0.93 + sign * turn * 0.27,
    ];
    let hand, lowered;
    if (action.hold) {
      hand = [center + sign * 4.6, lean + 8 + 4.2 * action.strength, shoulder - 1.6 + sign * 1.35];
    } else if (action.over !== undefined) {
      const f = action.over;
      const plant = smooth(f / 0.36) * (1 - smooth((f - 0.64) / 0.36));
      hand = [center + sign * 5.3, lean + (8 - 17 * f) * plant, shoulder - 12.4 + plant * 3.1];
    } else if (club) hand = shaft(-1.41 * sign);
    else {
      const punch = sign < 0 || action.move === 1;
      const power = punch ? action.strength : 0;
      const forward = -sign * weight * stride;
      const a = forward * (0.51 + jog * 0.35) - (0.16 + weight * jog * 0.33);
      const b = a + 0.27 + weight * (0.22 + 1.01 * jog);
      // Begin and finish on the exact walk pose. Blend out of the
      // relaxed elbow as the hands close instead of popping into guard.
      lowered = [
        sway * 0.81 + sign * (5.65 + 0.35 * weight),
        lean + 0.87 * forward + 6.44 * Math.sin(a),
        shoulder - 0.92 - 6.44 * Math.cos(a),
      ];
      collar[0] = mix(sway * 0.81 + sign * 4.81, collar[0], engaged);
      collar[1] = mix(lean + 0.87 * forward, collar[1], engaged);
      const rest = [
        sway * 0.81 + sign * (5.87 - Math.max(0, forward) * 1.82),
        lean + 0.87 * forward + 6.44 * Math.sin(a) + 6.37 * Math.sin(b),
        shoulder - 0.92 - 6.44 * Math.cos(a) - 6.37 * Math.cos(b),
      ];
      const lateral = action.move === 1 ? 3.8 : punch ? 4.42 - 3.76 * power : 4.1;
      // B140. Counterbalance the raised foot with open forearms.
      const aim =
        action.move === STOMP
          ? [
              center + sign * (7 + action.lift * 2.42),
              lean + 4.76 - sign * (action.lift * 3.72 - action.plant * 2.18),
              shoulder - 5.8 + 1.26 * action.lift - sign * 1.6,
            ]
          : [
              center + sign * lateral,
              lean + 5.65 + power * (action.move === 1 ? 7.1 : 10) - action.load,
              shoulder - (punch ? 4.33 - 3.47 * power : 1.18),
            ];
      hand = rest.map((v, i) => mix(v, aim[i], engaged));
    }
    const elbow = solve(collar, hand, sign);
    if (lowered && engaged < 1) for (let i = 0; i < 3; i++) elbow[i] = mix(lowered[i], elbow[i], engaged);
    return {
      sign,
      collar,
      elbow,
      hand,
      upperFront: depth(collar) + depth(elbow) > 0,
      lowerFront: depth(elbow) + depth(hand) > 0,
      handFront: depth(hand) > -1.8,
    };
  }
  const arms = [arm(-1), arm(1)];
  // B141. The hand and bat tip can occupy opposite sides of the
  // jacket during a reverse swing. Split at the depth of the chest.
  const gripZ = depth(grip) + 0.9;
  const slope = rig.sin * axis[1] - rig.cos * axis[0];
  const cut = club && Math.abs(slope) > 0.08 ? -gripZ / slope : -10;
  return {
    arms,
    shaft,
    grip,
    axis,
    front: gripZ + slope * 9 > 0,
    cut: cut > 2 && cut < 20.5 ? cut : 0,
    tipFront: slope > 0,
    project: (p) => at(p[0], p[1], p[2]),
  };
}
