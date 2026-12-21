// B106. Floor coordinates use undistorted pixels (the map halves the second
// axis at projection). A planted foot stays at a fixed point on this plane.
// Motion is purely visual. The server still owns position and collisions.
import {STOMP, groundMove, contactMs} from './combat.js';
import {hasLegWound} from './survival/anatomy.js';
import {clamp, RISE, UNIT} from './projection.js';
const meter = UNIT * Math.SQRT2;
// B106. One metre on the ground projects longer than a metre of height.
// The standing figure spans 48 model units, including boots and hair.
const stature = 1.78;
export const WALKER_HEIGHT = Math.round(stature * RISE);
export const WALKER_SCALE = (stature * meter) / 48;
const rise = RISE / meter;
const tau = 2 * Math.PI;
const mix = (a, b, n) => a + (b - a) * n;
const smooth = (n) => (n <= 0 ? 0 : n >= 1 ? 1 : n * n * (3 - 2 * n));
const turn = (a, b) => Math.atan2(Math.sin(b - a), Math.cos(b - a));
const footprint = (g, f, forward, offset) => ({
  x: g.x + g.cos * forward + g.sin * f.side * offset,
  y: g.y + g.sin * forward - g.cos * f.side * offset,
});
function leg(side) {
  return {side, x: 0, y: 0, z: 0, pitch: 0, angle: 0, planted: true};
}
function rest(g, f) {
  const a = footprint(g, f, f.side * 0.78, 2.73);
  f.x = a.x;
  f.y = a.y;
  f.angle = g.angle + f.side * -0.11;
  f.z = f.pitch = 0;
  f.planted = true;
}
function create(p, angle) {
  const g = {
    x: p.u,
    y: p.v * 2,
    angle,
    cos: Math.cos(angle),
    sin: Math.sin(angle),
    phase: 0.22,
    stepScale: 1,
    effort: 0,
    jog: 0,
    speed: 0,
    active: false,
    settling: 0,
    low: p.sneaking ? 1 : 0,
    feet: [leg(-1), leg(1)],
  };
  for (const f of g.feet) rest(g, f);
  return g;
}

function lift(g, f, u) {
  f.planted = false;
  f.release = u;
  f.fromX = f.x;
  f.fromY = f.y;
  f.fromZ = f.z;
  f.fromAngle = f.angle;
  f.fromPitch = f.pitch;
}
function contactPoint(g, f, forward, lane) {
  return {
    x: g.x + g.travelX * forward + g.sin * f.side * lane,
    y: g.y + g.travelY * forward - g.cos * f.side * lane,
  };
}
function stride(p, g, f, oldPhase, cycle) {
  const offset = f.side > 0 ? 0 : 0.5;
  const u = (g.phase + offset) % 1;
  const previous = (oldPhase + offset) % 1;
  // B123. Release the injured support leg early and spend longer on
  // the other one. Grounded feet keep their true contact coordinates.
  const sore = f.side > 0 ? g.leftHurt : g.rightHurt;
  const opposite = f.side > 0 ? g.rightHurt : g.leftHurt;
  const contact = mix(0.605, 0.342, g.jog) + (sore ? -0.055 : opposite ? 0.065 : 0);
  const reach = mix(9.15, 9, g.jog) * g.stepScale;
  const lane = mix(2.46, 1.94, g.jog);
  const progress = u * cycle;
  if (u < previous) {
    // Land on the exact contact point, even when a frame was skipped.
    const at = contactPoint(g, f, reach - progress, lane);
    f.x = at.x;
    f.y = at.y;
    f.z = 0;
    f.angle = g.angle;
    f.planted = true;
    f.contact = contact;
    f.anchor = true;
    p.footprint = {u: at.x + g.cos, v: (at.y + g.sin) * 0.5, angle: g.angle};
  }
  if (f.planted) {
    const support = f.contact ?? contact;
    // Swivel on the supporting foot. Once the free leg can take the load,
    // lift before the turning hips pull the knee out to the side.
    const twist = turn(f.angle, g.angle);
    if (!f.anchor) f.angle += clamp(twist, -g.turnLimit, g.turnLimit);
    const rear = (g.x - f.x) * g.travelX + (g.y - f.y) * g.travelY;
    const hipX = g.x + g.sin * f.side * 2.27 * WALKER_SCALE;
    const hipY = g.y - g.cos * f.side * 2.27 * WALKER_SCALE;
    const limit = g.stepScale < 0.95 || Math.abs(twist) > 0.25 ? 13.4 : 14.7;
    const overreach = Math.hypot(hipX - f.x, hipY - f.y) > limit * WALKER_SCALE;
    const canLift = f.anchor || u >= 0.5 || g.jog > 0.28;
    if (u >= support || (canLift && (rear > 13.4 * WALKER_SCALE || Math.abs(twist) > 1.31 || overreach))) {
      lift(g, f, Math.min(u, 0.942));
    } else {
      // Heel strike, full sole, then roll over the planted toe for push-off.
      const t = u / support;
      f.pitch = (f.anchor ? 0.31 * (1 - smooth(t / 0.22)) : 0) - 0.93 * smooth((t - 0.73) / 0.27);
      return;
    }
  }
  const q = clamp((u - f.release) / (1 - f.release), 0, 1);
  const glide = smooth(q);
  const arc = Math.sin(Math.PI * q);
  const to = contactPoint(g, f, reach + cycle * (1 - u), lane);
  const liftHeight = mix(2.65, 7.7, g.jog);
  const backSwing = arc * (1 - q) * (1.34 + g.jog * 5.65);
  f.x = mix(f.fromX, to.x, glide) - backSwing * g.travelX;
  f.y = mix(f.fromY, to.y, glide) - backSwing * g.travelY;
  // The body angle is continuous. Wrapping the swing at ±π flips the boot mid-step.
  f.angle = mix(f.fromAngle, g.angle, glide);
  f.pitch = mix(f.fromPitch, 0.31, smooth((q - 0.27) / 0.64)) - 0.34 * arc;
  f.z = Math.max(f.fromZ * (1 - glide), arc * liftHeight * (1 + 0.34 * Math.cos(Math.PI * q)));
}
// Use the nearer, lower foot for a short pivot step. The other foot
// continues its swing, including when a new input interrupts a stop.
function transferWeight(g) {
  const [a, b] = g.feet;
  const gap = (f) => Math.hypot(f.x - g.x, f.y - g.y, f.z);
  const pivot = gap(a) < gap(b) ? a : b;
  const swing = pivot === a ? b : a;
  pivot.planted = true;
  pivot.pitch = pivot.z = 0;
  pivot.anchor = false;
  pivot.contact = 0.61;
  g.phase = pivot === a ? 0.86 : 0.36;
  lift(g, swing, 0.86);
}

function beginStop(g) {
  g.active = false;
  g.settling = 0.001;
  let max = -1;
  for (const f of g.feet) {
    f.fromX = f.x;
    f.fromY = f.y;
    f.fromZ = f.z;
    f.fromPitch = f.pitch;
    f.fromAngle = f.angle;
    const to = footprint(g, f, 0.78 * f.side, 2.73);
    const distance = Math.hypot(to.x - f.x, to.y - f.y) + (f.planted ? 0 : 16);
    if (distance > max) {
      max = distance;
      g.first = f;
    }
  }
}
function stop(g, dt) {
  g.settling += dt;
  for (const f of g.feet) {
    // Set down the raised foot first. Then take a short closing step with
    // the other foot instead of sliding both feet back underneath the hips.
    const t = clamp((g.settling - (f === g.first ? 0 : 0.145)) / 0.145, 0, 1);
    const blend = smooth(t);
    const to = footprint(g, f, f.side * 0.78, 2.73);
    const length = Math.hypot(to.x - f.fromX, to.y - f.fromY);
    f.x = mix(f.fromX, to.x, blend);
    f.y = mix(f.fromY, to.y, blend);
    f.z = f.fromZ * (1 - blend) + Math.sin(t * Math.PI) * Math.min(3.6, length * 0.57);
    f.angle = mix(f.fromAngle, g.angle - f.side * 0.11, blend);
    f.pitch = f.fromPitch * (1 - blend);
    f.planted = t === 1 || (t === 0 && f.planted);
  }
  if (g.settling >= 0.29) {
    g.settling = 0;
    g.effort = g.jog = g.speed = 0;
    g.phase = 0.22;
    for (const f of g.feet) rest(g, f);
  }
}

// B141. A swing has a fixed impact time. Use its preparation to turn,
// then recover before following a held movement key. A nearly exact
// half-turn leads with the same shoulder on either side of the angle seam.
function arc(from, to, ms, handed) {
  let delta = turn(from, to);
  if (Math.abs(delta) > Math.PI - 0.045 && delta * handed < 0) delta += handed * tau;
  return {from, delta, ms: ms * (0.27 + 0.73 * Math.min(1, Math.abs(delta) / Math.PI))};
}
export function prepareStrike(p, target) {
  const aim = Math.atan2(2 * p.lookY, p.lookX);
  const hit = contactMs[p.move];
  const ms = Math.min(p.move === STOMP ? 238 : 321, hit - 32);
  const plan = arc(p.gait?.angle ?? aim, aim, ms, -1);
  plan.target = target;
  plan.until = hit;
  plan.trim = plan.last = 0;
  p.strike = plan;
  // After contact the long club is still travelling across the chest.
  plan.hold = hit + (p.move === 3 ? 270 : groundMove(p.move) ? 305 : 150);
}
function pivotEase(t) {
  const ramp = 0.19;
  if (t < ramp) return (t * t) / (2 * ramp * (1 - ramp));
  if (t > 1 - ramp) return 1 - ((1 - t) * (1 - t)) / (2 * ramp * (1 - ramp));
  return (t - ramp * 0.5) / (1 - ramp);
}
export function steerStrike(p, t) {
  const plan = p.strike;
  if (!plan) return;
  const elapsed = t - p.actAt;
  let path = plan,
    time = elapsed;
  if (elapsed >= plan.hold) {
    // Release to the live travel vector, never a saved pre-hit heading.
    // The first return turn is continuous even with a full reversal.
    if (p.vx || p.vy) {
      p.lookX = p.vx - p.vy;
      p.lookY = (p.vx + p.vy) * 0.5;
      const travel = Math.atan2(2 * p.lookY, p.lookX);
      path = plan.out ??= arc(plan.from + plan.delta + plan.trim, travel, 300, plan.delta < 0 ? 1 : -1);
      time = elapsed - plan.hold;
      // If the key changed during recovery, hand control to the normal
      // turn limiter immediately instead of finishing an obsolete turn.
      if (Math.abs(turn(path.from + path.delta, travel)) > 0.09) time = path.ms;
    }
    if (path === plan || time >= path.ms) {
      p.strike = null;
      p.winding = false;
      return;
    }
  } else {
    // Follow a sidestep during wind-up without ever swapping targets
    // or reversing the pivot when the aim crosses the angle seam.
    const aim = plan.from + plan.delta;
    const b = plan.target;
    if (b?.hp && elapsed <= plan.until) {
      const x = b.x - p.x,
        y = b.y - p.y;
      const delta = turn(aim, Math.atan2(x + y, x - y));
      if (x * x + y * y > 0.16 && Math.abs(delta) < Math.PI / 2) {
        const step = 0.004 * Math.max(0, elapsed - plan.last);
        plan.trim += clamp(clamp(delta, -0.48, 0.48) - plan.trim, -step, step);
      }
      plan.last = elapsed;
    }
    p.lookX = Math.cos(aim + plan.trim);
    p.lookY = 0.5 * Math.sin(aim + plan.trim);
  }
  p.winding = path === plan;
  const u = clamp(time / path.ms, 0, 1);
  plan.progress = pivotEase(u);
  plan.angle = path.from + plan.progress * (path.delta + (path === plan ? plan.trim : 0));
  // The shoulders lead the belt by a fraction of a step.
  plan.lead = Math.sin(Math.PI * u) * clamp(path.delta * 0.111, -0.32, 0.32);
}

// Two short steps around a planted foot, followed by closing the stance.
// This is evaluated from the same absolute clock as the strike. Skipping
// a paint cannot leave a foot on the wrong side of the pivot.
function pivotFeet(g, plan) {
  const u = plan.progress;
  const first = plan.delta < 0 ? -1 : 1;
  const stride = Math.min(1, Math.abs(plan.delta) * 0.62);
  for (const f of g.feet) {
    const a = f.side === first;
    const phase = a ? (u < 0.5 ? u / 0.31 : (u - 0.69) / 0.31) : (u - 0.31) / 0.38;
    const t = clamp(phase, 0, 1);
    const pos = a ? (u < 0.5 ? 0 : 0.5) + 0.5 * smooth(t) : smooth(t);
    const angle = plan.from + (plan.delta + plan.trim) * pos;
    const rise = Math.sin(Math.PI * t) * stride;
    const along = f.side * 0.78,
      lane = f.side * (2.73 + rise * 1.38);
    const cos = Math.cos(angle),
      sin = Math.sin(angle);
    f.x = g.x + cos * along + sin * lane;
    f.y = g.y + sin * along - cos * lane;
    f.angle = angle - f.side * 0.11;
    f.pitch = 0.16 * rise;
    f.z = 2.45 * rise;
    f.anchor = false;
    f.planted = t === 0 || t === 1;
  }
}

// A walk always has at least one foot on the ground. At street running
// speed there is a short flight between contacts and a longer swing.
export function animateWalker(p, dt, distance, still) {
  const plan = p.strike;
  const direction = plan?.angle ?? Math.atan2(p.lookY * 2, p.lookX);
  p.footprint = null;
  if (!p.gait || still || distance > 0.9) {
    p.gait = create(p, direction);
    return false;
  }
  const g = p.gait;
  g.leftHurt = hasLegWound(p, 1);
  g.rightHurt = hasLegWound(p, -1);
  // B118. Bend the knees while keeping the feet anchored. Do not scale
  // the standing avatar, even when the change begins mid-stride.
  const level = p.sneaking ? 1 : 0;
  g.low = Math.abs(level - g.low) < 0.01 ? level : mix(g.low, level, 1 - Math.exp(-dt * 16));
  const difference = turn(g.angle, direction);
  g.turnLimit = plan ? Math.max(dt * 16, Math.abs(difference)) : dt * 16;
  const turning = clamp(difference, -g.turnLimit, g.turnLimit);
  // B141. Keep left and right transitions separate in shared street art.
  if (Math.abs(turning) > 0.04) g.turnSide = Math.sign(turning);
  g.angle += turning;
  // Shorten both the landing distance and stride in a tight turn.
  const turnRate = g.turnLimit ? Math.abs(turning) / g.turnLimit : 0;
  g.stepScale = mix(g.stepScale, 1 - turnRate * 0.5, 1 - Math.exp(-dt * 10));
  g.cos = Math.cos(g.angle);
  g.sin = Math.sin(g.angle);
  g.x = p.u;
  g.y = p.v * 2;
  const pace = Math.hypot(p.vx, p.vy);
  g.lead = plan?.lead || 0;
  g.pivoting = false;
  // Backpedalling and sidesteps keep the next contact in the travel
  // direction, not several pixels beyond the planted foot toward the foe.
  g.travelX = g.cos;
  g.travelY = g.sin;
  if (plan && pace > 0.1) {
    g.travelX = (p.vx - p.vy) / (Math.SQRT2 * pace);
    g.travelY = (p.vx + p.vy) / (Math.SQRT2 * pace);
  }
  const tethered = p.pose === 1 || p.mode === 10;
  const moving = (distance > 0.001 && (pace > 0.1 || p.roaming)) || distance > dt * 0.28 || distance > 0.018;
  if (moving) {
    if (!g.active) {
      if (g.settling) transferWeight(g);
      else {
        for (const f of g.feet) {
          f.anchor = false;
          f.contact = 0.605;
          f.planted = true;
        }
        g.phase = 0.22;
      }
      g.settling = 0;
      g.active = true;
    }
    const speed = clamp(distance / Math.max(0.001, dt), 0, 6.8);
    g.speed = mix(g.speed, speed, 1 - Math.exp(-dt * 15));
    // B106. A sharp turn can briefly cancel the interpolated displacement.
    // Keep the running pose when the server still reports running speed.
    g.jog = smooth((Math.max(g.speed, pace) - 2.16) / 1.85);
    g.effort = Math.min(1, g.effort + dt * 9.8);
    // B131–B133. Shuffling feet stay close below braced shoulders.
    // A sprint lengthens the flight phase without scaling the skeleton.
    const cycle = tethered
      ? 0.51
      : p.roaming
        ? 0.63
        : mix(1.68 - 0.48 * g.low, p.sprinting ? 3.16 : 2.75, g.jog);
    const strideLength = cycle * g.stepScale * (g.leftHurt || g.rightHurt ? 0.915 : 1);
    const old = g.phase;
    g.phase = (old + distance / strideLength) % 1;
    for (const f of g.feet) stride(p, g, f, old, meter * strideLength);
    // During a sharp change in direction a walk needs an earlier transfer
    // of weight. Keep the supporting foot still as the other leg pivots.
    if (g.jog < 0.28 && !g.feet[0].planted && !g.feet[1].planted) {
      transferWeight(g);
    }
  } else {
    if (g.active) beginStop(g);
    if (g.settling) {
      g.effort = Math.max(0, g.effort - dt * 4.78);
      stop(g, dt);
    } else if (plan && !plan.out && plan.progress < 1 && Math.abs(plan.delta) > 0.18) {
      pivotFeet(g, plan);
      g.pivoting = true;
    } else for (const f of g.feet) rest(g, f);
  }
  return g.active || g.low !== level || g.settling > 0 || Math.abs(difference) > 0.002;
}

// Screen-space skeleton with a two-link IK solution in the sagittal plane.
// Ankle and boot rotate around the contact point when the foot rolls.
export function skeleton(g, reduced, action = null) {
  // B140. A stomp loads the support foot even when the movement
  // key is held. Resolve the knee from the ankle, using the walking IK.
  const brace = groundMove(action?.move) ? action.engaged : 0;
  const stomp = action?.move === STOMP;
  const jog = g.jog,
    weight = g.effort * (1 - brace);
  const phase = g.phase;
  const swing = Math.cos((phase - 0.035) * tau);
  const passing = Math.sin((phase - 0.13) * tau * 2);
  const wave = Math.sin((phase + 0.12) * tau);
  const impact = Math.cos((phase - 0.15) * tau * 2);
  const vertical = mix(passing * 0.92 + 0.19, -impact * 1.56 - 0.3, jog);
  const pressure = Math.cos((phase - 0.21) * tau);
  const left = g.leftHurt ? Math.max(0, pressure) : 0;
  const right = g.rightHurt ? Math.max(0, -pressure) : 0;
  const shift = weight * (reduced ? 0.38 : 1);
  const sway = weight * wave * (reduced ? 0.34 : 1.05) * (1 - jog * 0.42) + (right - left) * shift * 1.3;
  // At rest the legs straighten. They bend under load during the stride.
  let pelvis = mix(22.89, 21.56 - 0.61 * jog + vertical * (reduced ? 0.53 : 1), weight);
  const low = (g.low ?? 0) * (1 - brace);
  // B122. The leading foot steps first. The trailing boot stays planted.
  // Walking or running retains the regular contact solver at full weight.
  const planted = (1 - weight) * (reduced && !brace ? 0.56 : 1);
  const step = (action?.transfer || 0) * planted;
  const stagger = action?.club ? planted : 0;
  const load = (action?.dip || 0) * (1 - weight * 0.6);
  pelvis -= low * 5.36 + load + stagger * 0.42 + shift * (right + left) * 2.24;
  if (g.pivoting) pelvis -= Math.abs(g.lead) * 2.8;
  const lean = weight * mix(0.86, 3.42, jog) + low * 3.9;
  const at = (right, forward, height) => [
    g.sin * right + g.cos * forward,
    0.5 * (-g.cos * right + g.sin * forward) - height * rise,
  ];
  // A change of direction can put a planted foot farther from the hips.
  // Lower the pelvis to keep both shins and thighs at their actual length.
  const segment = 10.55;
  const reach = segment * 2 - 0.03;
  const feet = g.feet.map((f) => {
    const {side, x, y, z, pitch, angle} = f;
    // Solve the legs in model units, keeping both foot contacts in the street.
    const lead = side === 1 && !stomp ? step : 0;
    // Keep the staggered guard stance relative to each planted sole.
    const c = g.pivoting ? Math.cos(f.angle + side * 0.11) : g.cos;
    const s = g.pivoting ? Math.sin(f.angle + side * 0.11) : g.sin;
    const footX =
      (x - g.x) / WALKER_SCALE +
      lead * (g.cos * 4.35 + g.sin * 0.61) +
      side * stagger * (c * 1.81 + s * 0.56);
    const footY =
      (y - g.y) / WALKER_SCALE +
      lead * (g.sin * 4.35 - g.cos * 0.61) +
      side * stagger * (s * 1.81 - c * 0.56);
    const liftStep = Math.sin(lead * Math.PI) * 1.18;
    const rear = pitch < 0 ? 3.61 : -1.22;
    const sole = (offset, h) => {
      const along = rear + (offset - rear) * Math.cos(pitch) - h * Math.sin(pitch);
      return [
        footX + along * Math.cos(angle),
        0.5 * (footY + along * Math.sin(angle)) -
          (z + liftStep + (offset - rear) * Math.sin(pitch) + h * Math.cos(pitch)) * rise,
      ];
    };
    const heel = sole(-1.12, 1.03);
    const toe = sole(3.63, 0.94);
    const lift = rear * (1 - Math.cos(pitch)) - 1.96 * Math.sin(pitch);
    const dx = footX + lift * Math.cos(angle),
      dy = footY + lift * Math.sin(angle);
    let ankleX = dx * g.sin - dy * g.cos;
    let ankleY = dx * g.cos + dy * g.sin;
    let ankleZ = z + liftStep - rear * Math.sin(pitch) + 1.96 * Math.cos(pitch);
    if (brace) {
      const raised = stomp && side === -1;
      const extra = raised ? action.lift * 12.6 + action.plant * 5.18 : 0;
      const advance = raised
        ? action.lift * 5.65 + action.plant * (action.reach - 1.16)
        : lead * 4.35 + side * stagger * 1.81;
      const lift = raised ? extra : liftStep;
      const lateral = side * (raised ? 1.26 : 2.54);
      ankleX = mix(ankleX, lateral, brace);
      ankleY = mix(ankleY, advance, brace);
      ankleZ = mix(ankleZ, 1.96 + lift, brace);
      const boot = (pt, offset, height) => {
        const q = at(lateral, advance + offset, height + lift - (raised ? 0.28 * offset * action.lift : 0));
        pt[0] = mix(pt[0], q[0], brace);
        pt[1] = mix(pt[1], q[1], brace);
      };
      boot(heel, -1.12, 1.03);
      boot(toe, 3.63, 0.94);
    }
    const hipX = 2.27 * side + sway,
      hipY = 0.87 * weight * side * swing + step * (2.34 + side * 0.49);
    const roll = 0.33 * weight * wave * side;
    if (f.planted || brace) {
      const maximumHeight = Math.sqrt(
        Math.max(0, reach * reach - (ankleX - hipX) ** 2 - (ankleY - hipY) ** 2)
      );
      pelvis = Math.min(pelvis, ankleZ + maximumHeight + roll);
    }
    return {f, heel, toe, ankleX, ankleY, ankleZ, hipX, hipY, roll};
  });
  const legs = feet.map(({f, heel, toe, ankleX, ankleY, ankleZ, hipX, hipY, roll}) => {
    const {side} = f;
    const hipZ = pelvis - roll;
    const span = Math.hypot(ankleX - hipX, ankleY - hipY, hipZ - ankleZ);
    if (!f.planted && span > reach) {
      const boot = at(ankleX, ankleY, ankleZ);
      const k = reach / span;
      ankleX = mix(hipX, ankleX, k);
      ankleY = mix(hipY, ankleY, k);
      ankleZ = mix(hipZ, ankleZ, k);
      const next = at(ankleX, ankleY, ankleZ);
      for (const point of [heel, toe]) {
        point[0] += next[0] - boot[0];
        point[1] += next[1] - boot[1];
      }
    }
    const dz = hipZ - ankleZ,
      df = ankleY - hipY;
    const length = Math.max(1, Math.min(reach, span));
    const bend = Math.sqrt(Math.max(0, segment * segment - length * length * 0.25));
    const kneeX = mix(hipX, ankleX, 0.55) + side * 0.28;
    const kneeY = mix(hipY, ankleY, 0.5) + (bend * dz) / length;
    const kneeZ = mix(hipZ, ankleZ, 0.5) + (bend * df) / length;
    const hip = at(hipX, hipY, hipZ),
      knee = at(kneeX, kneeY, kneeZ),
      ankle = at(ankleX, ankleY, ankleZ);
    const depth = ankleY * g.sin - ankleX * g.cos + kneeY * g.sin - kneeX * g.cos;
    return {side, hip, knee, ankle, heel, toe, depth};
  });
  if (legs[0].depth > legs[1].depth) legs.reverse();
  if (g.lead) {
    const angle = g.angle + g.lead,
      cos = Math.cos(angle),
      sin = Math.sin(angle);
    return {
      legs,
      cos,
      sin,
      pelvis,
      sway,
      swing,
      weight,
      lean,
      jog,
      at: (r, f, h) => [sin * r + cos * f, 0.5 * (-cos * r + sin * f) - h * rise],
    };
  }
  return {legs, cos: g.cos, sin: g.sin, pelvis, sway, swing, weight, lean, jog, at};
}
