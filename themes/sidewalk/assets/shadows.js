// B142. Project the shared street onto its ground plane. Solid silhouettes
// share one small, opaque mask, so overlapping crowds do not multiply the
// darkness. No pixel reads, full-map buffers or CSS blur.
import {UNIT, RISE, clamp, project} from './projection.js';
import {lamp} from './lighting.js';
import {actionMs, combatMotion, STOMP} from './combat.js';
import {WALKER_SCALE} from './gait.js';
import {fallPose} from './survival/fall.js';

const height = [
  0, 4.5, 6.4, 5.4, 7, 4.6, 3.3, 6, 0, 0, 4.5, 1.2, 1.2, 1.5, 2.2, 4.7, 5.5, 0.5, 1, 1, 0, 0, 1, 1,
];
const tau = Math.PI * 2;
export function sunCast(sky) {
  const elevation = clamp(Math.sin(((sky.hour - 6) * Math.PI) / 13), 0, 1);
  const angle = (sky.hour - 12) * 0.207 + 0.91;
  const span = 16.5 + 29 * (1 - elevation) ** 2;
  return {
    u: Math.sin(angle) * span,
    v: Math.cos(angle) * span * 0.5,
    alpha: (1 - sky.night) * (0.31 - 0.264 * sky.grey) * (1 - 0.14 * sky.wet),
  };
}

function ellipse(c, u, v, w, h) {
  c.beginPath();
  c.ellipse(u, v, w, h, 0, 0, tau);
  c.fill();
}
function stroke(c, w, x, y, u, v) {
  c.lineWidth = w;
  c.beginPath();
  c.moveTo(x, y);
  c.lineTo(u, v);
  c.stroke();
}
// Sweep a rotated footprint along the light vector. Flipping the two
// basis vectors to face the cast gives a six-vertex convex outline.
function box(c, u, v, w, d, cos, sin, x, y) {
  let ax = (cos - sin) * UNIT * w,
    ay = (cos + sin) * UNIT * 0.5 * w;
  let bx = -(sin + cos) * UNIT * d,
    by = (cos - sin) * UNIT * 0.5 * d;
  if (ax * y < ay * x) {
    ax = -ax;
    ay = -ay;
  }
  if (x * by < y * bx) {
    bx = -bx;
    by = -by;
  }
  u -= (ax + bx) * 0.5;
  v -= (ay + by) * 0.5;
  c.beginPath();
  c.moveTo(u, v);
  c.lineTo(u + ax, v + ay);
  c.lineTo(u + ax + x, v + ay + y);
  c.lineTo(u + ax + bx + x, v + ay + by + y);
  c.lineTo(u + bx + x, v + by + y);
  c.lineTo(u + bx, v + by);
  c.closePath();
  c.fill();
}

function lotShadow(c, o, du, dv) {
  const {u, v, l, h} = o;
  const x = du * h,
    y = dv * h;
  if (l.model === 10 || l.model === 11) {
    const tree = l.model === 10;
    const r = tree ? (l.tone === 1 ? 38 : 31) : 15;
    const a = u + x * 0.79,
      b = v + y * 0.79;
    if (tree) stroke(c, 3.6, u, v, a, b);
    ellipse(c, a, b, r * 0.88, r * 0.43);
    // A few interlocking lobes follow the branch rather than sliding
    // independently across the ground as the sun moves.
    for (let i = 0; i < 7; i++) {
      const angle = (i * tau) / 7 + l.tone;
      const w = r * (0.29 + 0.047 * ((i + l.id) % 4));
      ellipse(c, a + Math.cos(angle) * r * 0.65, b + Math.sin(angle) * r * 0.32, w, w * 0.56);
    }
  } else if (l.model === 15 || l.model === 16) {
    stroke(c, 3.1, u, v, u + x, v + y);
    if (l.model === 15) {
      stroke(c, 2.3, u + x, v + y, o.lampU + x, o.lampV + y);
      ellipse(c, o.lampU + x, o.lampV + y, 4.8, 2.65);
    } else {
      stroke(c, 3.4, u + x - 10, v + y - 5, u + x + 10, v + y + 5);
    }
  } else box(c, u, v, l.w, l.d, 1, 0, x, y);
}
function down(c, p, t, reduced, x, y) {
  const f = fallPose(p, t, reduced);
  const pt = ([a, h, b]) => [
    p.u + f.dx * a - f.dy * b + (h * x) / RISE,
    p.v + (f.dy * a + f.dx * b) * 0.5 + (h * y) / RISE,
  ];
  const hip = pt(f.hip),
    neck = pt(f.neck),
    head = pt(f.head);
  stroke(c, 8.8, ...hip, ...neck);
  ellipse(c, ...head, 4.6, 3.1);
  for (const leg of [f.back, f.near]) {
    const knee = pt(leg.knee);
    stroke(c, 3.6, ...hip, ...knee);
    stroke(c, 3.2, ...knee, ...pt(leg.toe));
    stroke(c, 3.1, ...neck, ...pt(leg.elbow));
    stroke(c, 2.6, ...pt(leg.elbow), ...pt(leg.wrist));
  }
}
function castBody(c, p, t, reduced, du, dv, crowd) {
  const z = p.kind === 'infected';
  if (!p.hp || p.pose === 2 || p.pose === 3 || (z && p.mode >= 11 && p.mode <= 13)) {
    if (p.hp || t - p.fellAt < 3900) down(c, p, t, reduced, du, dv);
    return;
  }
  const g = p.gait;
  if (!g) return;
  const scale = z && p.breed === 3 ? 1.16 : z && p.breed === 2 ? 0.9 : 1;
  const elapsed = t - p.actAt;
  const move = !z && elapsed >= 0 && elapsed < actionMs[p.move] ? p.move : 0;
  const action = move ? combatMotion(move, elapsed, p.gear >>> 12, p.swingDistance) : null;
  const step = (action?.advance || 0) * WALKER_SCALE;
  const crossing = p.pose === 4 || p.pose === 5 || p.mode === 8 || p.mode === 9;
  const jump = crossing ? 0.56 * Math.sin(Math.PI * (p.crossing || 0)) : 0;
  const x = p.u + step * g.cos + du * jump,
    y = p.v + step * g.sin * 0.5 + dv * jump;
  const knee = g.low * 0.22 + (action?.dip || 0) * 0.035;
  const fold = (action?.fold || 0) * 0.038;
  const h = (z ? 1.34 : 1.48) * scale - knee - fold;
  const lean = (z ? 4 : 1) + g.low * 3 + (action?.drive || 0) * WALKER_SCALE + g.effort * 1.25;
  const hipX = x + du * (0.82 * scale - knee),
    hipY = y + dv * (0.82 * scale - knee);
  const u = x + du * h + g.cos * lean,
    v = y + dv * h + g.sin * lean * 0.5;
  for (const f of g.feet) {
    const raised = move === STOMP && f.side === -1;
    const lift = raised ? (action.lift * 12.6 + action.plant * 5.18) * 0.037 : f.z / RISE;
    const reach = raised ? (action.lift * 5.65 + action.plant * action.reach) * WALKER_SCALE : 0;
    stroke(
      c,
      3.5 * scale,
      hipX,
      hipY,
      x + f.x - g.x + lift * du + g.cos * reach,
      y + (f.y - g.y + g.sin * reach) * 0.5 + lift * dv
    );
  }
  stroke(c, 8.9 * scale, hipX, hipY, u, v);
  ellipse(c, u + du * 0.17 * scale, v + dv * 0.17 * scale, 4.9 * scale, 3.45 * scale);
  if (crowd && !move && !z) return;
  if (action?.club || (!move && p.gear >>> 12)) {
    const k = action ?? guard;
    const a = g.angle + (g.lead || 0);
    const cos = Math.cos(a),
      sin = Math.sin(a);
    const gripX = u + WALKER_SCALE * (k.y * cos + k.x * sin + (du * k.z) / 27);
    const gripY = v + WALKER_SCALE * ((k.y * sin - k.x * cos) * 0.5 + (dv * k.z) / 27);
    const len = 20.5 * WALKER_SCALE;
    const rise = Math.sin(k.angle) / 27;
    stroke(c, 3.4, u, v, gripX, gripY);
    stroke(
      c,
      2.85,
      gripX,
      gripY,
      gripX + len * (Math.cos(a - k.yaw) * Math.cos(k.angle) + du * rise),
      gripY + len * (0.5 * Math.sin(a - k.yaw) * Math.cos(k.angle) + dv * rise)
    );
  } else {
    for (const side of [-1, 1]) {
      const arm = z ? 9 : move ? 6 + 8 * action.strength : g.effort * side * 6;
      const drop = z ? 0.17 : move ? 0.1 : 0.42;
      stroke(
        c,
        3.5,
        u,
        v,
        u + g.cos * arm + g.sin * side * 5 - du * drop,
        v + (g.sin * arm - g.cos * side * 5) * 0.5 - dv * drop
      );
    }
  }
}
const guard = combatMotion(0, 0, true);

export function streetShadows() {
  let rows,
    mask,
    ratio = 0;
  const solids = [],
    lights = [];
  function prepare(lots) {
    rows = lots;
    solids.length = lights.length = 0;
    for (const l of lots) {
      const h = height[l.model];
      if (!h) continue;
      const [u, v] = project(l.x + l.w * 0.5, l.y + l.d * 0.5);
      const shape = {l, u, v, h, margin: (l.w + l.d) * 8 + 52 * h + 40};
      solids.push(shape);
      if (l.model === 15) {
        [shape.lampU, shape.lampV] = lamp(l);
        lights.push([shape.lampU, shape.lampV]);
      } else if (l.gate && (l.model === 1 || l.model === 2 || l.model === 5))
        lights.push(project(l.gate.x, l.gate.y));
    }
  }
  return function cast(c, objects, vehicles, items, sky, view, t, reduced, crowd) {
    if (objects !== rows) prepare(objects);
    const sun = sunCast(sky);
    const lamps = 0.245 * sky.lights * sky.night;
    if (Math.max(lamps, sun.alpha) < 0.012) return;
    const res = view.w > 1600 || view.h > 1300 ? 0.375 : 0.625;
    const x = Math.floor(view.x * res),
      y = Math.floor(view.y * res);
    const w = Math.ceil(view.w * res) + 2,
      h = Math.ceil(view.h * res) + 2;
    if (!mask || mask.canvas.width !== w || mask.canvas.height !== h || ratio !== res) {
      ratio = res;
      const layer = document.createElement('canvas');
      layer.width = w;
      layer.height = h;
      mask = layer.getContext('2d');
      mask.lineCap = mask.lineJoin = 'round';
      mask.fillStyle = mask.strokeStyle = '#0b162b';
    }
    mask.setTransform(res, 0, 0, res, -x, -y);
    function paint(opacity, dusk) {
      if (opacity < 0.012) return;
      mask.clearRect(x / res, y / res, w / res, h / res);
      if (!dusk)
        for (const o of solids) {
          if (
            o.u + o.margin < view.x ||
            o.u - o.margin > view.x + view.w ||
            o.v + o.margin < view.y ||
            o.v - o.margin > view.y + view.h
          )
            continue;
          lotShadow(mask, o, sun.u, sun.v);
        }
      // Headlights and the permanent contact patch are drawn separately.
      for (const v of vehicles) {
        const z = v.model === 14 ? 2.05 : 1.47;
        if (!dusk) box(mask, v.u, v.v, v.length - 0.17, v.width - 0.08, v.cos, v.sin, sun.u * z, sun.v * z);
      }
      for (const n of items) {
        const p = n.item;
        if (n.type !== 'actor' || n.room || (p.kind !== 'player' && p.kind !== 'infected')) continue;
        let du = sun.u,
          dv = sun.v;
        if (dusk) {
          // Blend nearby light directions. Taper the length to the contact
          // patch at the edge of a lamp's pool without a hard switch.
          let sum = 0,
            u = 0,
            v = 0;
          for (const l of lights) {
            const x = p.u - l[0],
              y = p.v - l[1];
            const d = x * x + 4 * y * y;
            if (d >= 130 * 130) continue;
            const w = (1 - d / (130 * 130)) ** 2;
            sum += w;
            u += x * w;
            v += y * w;
          }
          if (sum < 0.001) continue;
          const scale = 0.39 / Math.max(0.22, sum);
          du = u * scale;
          dv = v * scale;
        }
        castBody(mask, p, t, reduced, du, dv, crowd);
      }
      c.save();
      c.imageSmoothingEnabled = true;
      c.globalAlpha = opacity;
      c.drawImage(mask.canvas, x / res, y / res, w / res, h / res);
      c.restore();
    }
    paint(sun.alpha, false);
    paint(lamps, true);
  };
}
