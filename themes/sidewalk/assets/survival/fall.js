// B126, B130, B139. Floor geometry in local (length, height, side)
// coordinates. Project after the hips, hands and feet meet the pavement.
// The renderer and pointer test use the same joints and the same frame.
import {clamp} from '../projection.js';

const smooth = (value) => {
  const x = clamp(value, 0, 1);
  return x * x * (3 - 2 * x);
};

// Keep both bones the same length when an extended leg straightens,
// and let a planted palm lift once the rising shoulder is out of reach.
function joint(a, b, length, arm = 0, roll = 0) {
  let f = b[0] - a[0],
    h = b[1] - a[1],
    s = b[2] - a[2];
  let d2 = f * f + h * h + s * s;
  const limit = 1.999 * length;
  if (d2 > limit * limit) {
    const k = limit / Math.sqrt(d2);
    b[0] = a[0] + (f *= k);
    b[1] = a[1] + (h *= k);
    b[2] = a[2] + (s *= k);
    d2 = limit * limit;
  }
  let x = h,
    y = -f,
    z = 0;
  if (arm) {
    // Open the elbow away from the ribs, above the floor.
    x = 1;
    y = 0.84;
    z = arm * 2.65;
  } else if (roll) z = roll * Math.hypot(f, h);
  const n = (x * f + y * h + z * s) / d2;
  x -= f * n;
  y -= h * n;
  z -= s * n;
  const half = Math.sqrt(length * length - 0.25 * d2) / Math.hypot(x, y, z);
  return [a[0] + f * 0.5 + x * half, a[1] + h * 0.5 + y * half, a[2] + s * 0.5 + z * half];
}

export function markCollapse(p, t) {
  p.fellAt = t;
  const z = p.kind === 'infected';
  const mode = z ? p.mode : p.pose === 2 ? 11 : p.pose === 3 ? 12 : 0;
  const start = z ? p.since : p.poseAt;
  p.onFloor = mode >= 11 && mode <= 13 ? {start, mode} : null;
}

export function fallPose(p, t, reduced = false) {
  const zombie = p.kind === 'infected';
  const prior = !p.hp && p.onFloor;
  const mode = prior ? prior.mode : !p.hp ? 0 : zombie ? p.mode : p.pose === 2 ? 11 : p.pose === 3 ? 12 : 0;
  const turning = mode === 13 && !!p.hp;
  const begin = prior ? prior.start : mode ? (zombie ? p.since : p.poseAt) : p.fellAt;
  const age = t - (begin ?? t - 900);
  const recovering = (ms) => (mode === 13 ? (ms - 1840) / 1690 : mode === 12 ? ms / 1150 : -1);
  // Preserve the old floor frame when a finishing blow interrupts a rise.
  const recover = prior
    ? Math.min(1, recovering(p.fellAt - prior.start)) - (t - p.fellAt) / 490
    : recovering(age);
  const sit = smooth(recover / 0.57),
    stand = smooth((recover - 0.36) / 0.64);
  const brace = sit - stand;
  const fall = mode === 12 ? 1 : smooth(age / 465);
  const low = fall * (1 - stand);
  const drape = low - brace;
  const turn = p.id % 2 ? 1 : -1;
  const side = p.id % 5 < 2 ? -1 : 1;
  const stagger = mode === 12 ? 0 : Math.sin(Math.PI * fall);
  const flat = mode === 12 ? 1 : smooth((age - 72) / 425);
  const shift = clamp((t - (p.hitAt ?? -1000)) / 240, 0, 1);
  const recoil = reduced ? 0 : Math.sin(shift * Math.PI) * (1 - shift) * drape;
  const breath =
    reduced || (!p.hp && !prior)
      ? 0
      : Math.sin((prior ? p.fellAt - begin : age) * 0.005 + p.id) *
        0.18 *
        drape *
        (prior ? 1 - smooth((t - p.fellAt) / 260) : 1);
  // Hips hit first. The shoulders lag a fraction, then settle. From
  // the floor tuck one heel, turn to a palm and push through the knee.
  const pitch = 1.525 * flat * (1 - sit) - 0.66 * brace - 0.11 * (1 - low) + 0.055 * recoil;
  const fore = Math.sin(pitch),
    up = Math.cos(pitch);
  const hip = [0.44 * low - 2.3 * brace + 1.65 * stagger, 17.1 - 14.9 * low + 1.65 * brace, 0];
  const spine = (length, s = 0) => [
    hip[0] + length * fore,
    hip[1] + length * up + breath + turn * s * 0.16 * drape,
    s + side * length * 0.068 * drape,
  ];
  const neck = spine(10.3);
  const head = spine(14.87, turn * (0.98 * drape + recoil));
  head[1] += drape * 0.64 + 0.88 * recoil;
  let dx = p.lookX || 0,
    dy = (p.lookY || 0) * 2;
  if (Math.abs(dx) + Math.abs(dy) < 0.001) dx = 1;
  const sign = (mode === 11 || mode === 12 ? -1 : 1) / Math.hypot(dx, dy);
  const twist = turn * low * (0.09 + 0.28 * Math.abs(dy * sign));
  const c = Math.cos(twist) * sign,
    s = Math.sin(twist) * sign;
  [dx, dy] = [dx * c - dy * s, dx * s + dy * c];
  const at = ([f, h, s]) => [dx * f - dy * s, (dy * f + dx * s) * 0.5 - h];
  const front = dx >= 0 ? 1 : -1;
  const limbs = (s) => {
    const folded = s === side;
    const root = [hip[0], hip[1], s * 1.84];
    const foot = [
      -(folded ? 12.35 : 15.55) * low + (folded ? 11.8 : 7.45) * brace,
      1.1 + s * 0.14 * drape,
      s * (2.42 + (folded ? 2.82 : 1.54) * drape),
    ];
    const knee = joint(root, foot, 8.25, 0, s * (folded ? 1.21 : 0.47) * drape);
    const toe = [
      foot[0] - 1.12 * drape - 2.8 * (1 - low),
      foot[1] + (folded ? 1.1 : 2.27) * drape - 0.6 * (1 - low),
      foot[2] + s * (folded ? 2.39 : 1.12) * drape,
    ];
    const shoulder = spine(9, s * 3.49);
    const bent = s === turn;
    const wrist = [
      (bent ? 13.9 : 1.25) * drape + (bent ? -8 : 1.44) * brace - 6.42 * (1 - low) - 3 * stagger,
      (zombie ? 19 : 15.2) * (1 - low) + 1.24 * low + (bent ? 6.7 : 0) * brace + 3.85 * stagger,
      s * (4.57 + (bent ? 7.59 : 5.46) * drape + brace + 3.7 * stagger),
    ];
    const elbow = joint(shoulder, wrist, 6.25, s);
    return {s, root, knee, foot, toe, shoulder, elbow, wrist};
  };
  const roll = Math.atan2(dx * fore, up - 0.5 * dy * fore);
  return {
    zombie,
    turning,
    age,
    at,
    dx,
    dy,
    roll,
    low,
    drape,
    hip,
    spine,
    neck,
    head,
    back: limbs(-front),
    near: limbs(front),
  };
}

// B139. The old upright ellipse admitted empty air over a downed
// target, and excluded the head and shoes on an east-west street.
export function floorHit(p, u, v) {
  if (Math.abs(u) > 29 || v > 18 || v < -42) return false;
  const f = fallPose(p, p.floorFrame ?? p.since ?? p.poseAt ?? 0);
  function near(a, b, width) {
    const [x, y] = f.at(a),
      [x2, y2] = f.at(b);
    const dx = x2 - x,
      dy = y2 - y;
    const t = clamp(((u - x) * dx + (v - y) * dy) / (dx * dx + dy * dy || 1), 0, 1);
    return (u - x - t * dx) ** 2 + (v - y - t * dy) ** 2 <= width * width;
  }
  if (near(f.hip, f.head, 8.35)) return true;
  for (const limb of [f.back, f.near]) {
    if (
      near(limb.root, limb.knee, 5.3) ||
      near(limb.knee, limb.toe, 5.3) ||
      near(limb.shoulder, limb.elbow, 4.8) ||
      near(limb.elbow, limb.wrist, 4.8)
    )
      return true;
  }
  return false;
}
