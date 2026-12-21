// B104. The same centre, heading and half-extents drive the map, approach
// points and vehicle panels. Angles increase clockwise on the ground plane.
import {clamp, project, shape, disk, RISE, UNIT} from './projection.js';

const colors = [
  ['#e5e5d8', '#aead9e', '#7f898b', '#faf5db'],
  ['#94aab9', '#617c8f', '#354a65', '#bfced3'],
  ['#77a49d', '#477472', '#2f505b', '#a9d3c5'],
  ['#dd6441', '#b03a2d', '#742b29', '#f19962'],
];
export function updateCar(cars, row, stamp) {
  const {id, x, y, heading, speed, turn, driver} = row;
  const v = cars.get(id) ?? {
    id,
    kind: 'vehicle',
    model: row.model,
    tone: row.tone,
    length: row.length / 100,
    width: row.width / 100,
    x: x / 100,
    y: y / 100,
    angle: heading / 1000,
    cos: Math.cos(heading / 1000),
    sin: Math.sin(heading / 1000),
  };
  Object.assign(v, {
    driver,
    startX: x / 100,
    startY: y / 100,
    heading: heading / 1000,
    speed: speed / 100,
    turn: turn / 1000,
    stamp,
  });
  cars.set(id, v);
}

export function advanceCar(v, t, ease, blend) {
  const dt = clamp((t - v.stamp) / 1000, 0, v.turn ? 0.2 : 0.55);
  const half = v.turn * dt * 0.5;
  const dist = v.speed * dt;
  v.x = ease(v.x, v.startX + Math.cos(v.heading + half) * dist, blend, 0.003);
  v.y = ease(v.y, v.startY + Math.sin(v.heading + half) * dist, blend, 0.003);
  const delta = v.heading + 2 * half - v.angle;
  v.angle = ease(v.angle, v.angle + Math.atan2(Math.sin(delta), Math.cos(delta)), blend, 0.0005);
  v.cos = Math.cos(v.angle);
  v.sin = Math.sin(v.angle);
  [v.u, v.v] = project(v.x, v.y);
  return v.speed !== 0 && dt < (v.turn ? 0.2 : 0.55);
}

function geometry(car) {
  return (a, b, h = 0) => project(car.cos * a - car.sin * b, car.sin * a + car.cos * b, h);
}

export function carShadow(c, v, sky) {
  const pt = geometry(v);
  const x = v.length / 2,
    y = v.width / 2;
  c.save();
  c.translate(v.u, v.v);
  shape(c, '#101b24aa', [pt(-x, -y), pt(x, -y), pt(x, y), pt(-x, y)]);
  // B109. The cones follow steering and widen when the lights come on.
  if (v.driver)
    for (const side of [-1, 1]) {
      const b = side * (y - 0.27);
      const length = 3.4 + 4.2 * sky.lights,
        spread = 1.03 + 1.24 * sky.lights;
      const [u0, v0] = pt(x, b),
        [u1, v1] = pt(x + length, b);
      const cone = c.createLinearGradient(u0, v0, u1, v1);
      cone.addColorStop(0, 'rgba(255,228,155,' + (0.29 + 0.57 * sky.lights) + ')');
      cone.addColorStop(1, '#ffee9500');
      shape(c, cone, [
        pt(x, b - 0.18),
        pt(x + length, b - spread),
        pt(x + length, b + spread),
        pt(x, b + 0.18),
      ]);
    }
  c.restore();
}

// B136. One body profile for the panels, visibility and pointer tests.
// The windscreen overhang is different on a van and a compact car.
function profile(v) {
  if (v.profile) return v.profile;
  const a = v.length / 2,
    b = v.width / 2,
    van = v.model === 14;
  return (v.profile = {
    a,
    b,
    van,
    body: van ? 1.08 : 0.87,
    H: van ? 2.06 : 1.48,
    tail: van ? -a + 0.025 : -a + 0.43,
    nose: van ? a - 0.38 : a - 0.91,
    rear: van ? -a + 0.09 : -a + 0.84,
    hood: van ? a - 0.91 : a - 1.49,
    roof: b - 0.145,
  });
}

export function drawCar(c, v, local, sky) {
  const {a, b, van, body, H, tail, nose, rear, hood, roof} = profile(v);
  const pt = geometry(v);
  const front = v.sin + v.cos >= 0 ? 1 : -1;
  const side = v.cos - v.sin >= 0 ? 1 : -1;
  const [bright, mid, shade, trim] = colors[v.tone % colors.length];
  const ink = '#18252b';
  const s = side * b,
    f = front * a;
  const panel = (color, points, line = ink, weight = 0.72) =>
    shape(
      c,
      color,
      points.map((p) => pt(...p)),
      line,
      weight
    );
  const line = (color, points, width) => panel(null, points, color, width);
  const wheel = (off) => {
    const [u, y] = pt(off, s, 0.37);
    c.save();
    c.translate(u, y);
    c.transform((v.cos - v.sin) * 0.68, (v.sin + v.cos) * 0.34, 0, 1, 0, 0);
    disk(c, '#101620', 0, 0, 7.7, 7.5);
    disk(c, '#262e34', 0, -0.4, 6.4, 6.5);
    disk(c, '#acb2a6', 0, 0, 4.3, 4.35);
    disk(c, '#41474a', 0, 0, 2.49, 2.6);
    disk(c, '#d1d3bc', 0, 0, 1.2, 1.2);
    c.restore();
  };
  c.save();
  c.translate(Math.round(v.u), Math.round(v.v));
  panel(side === 1 ? mid : shade, [
    [-a, s, 0.31],
    [a, s, 0.31],
    [a, s, body],
    [-a, s, body],
  ]);
  panel(front === 1 ? mid : shade, [
    [f, -b, 0.31],
    [f, b, 0.31],
    [f, b, body],
    [f, -b, body],
  ]);
  panel(bright, [
    [-a, -b, body],
    [a, -b, body],
    [a, b, body],
    [-a, b, body],
  ]);
  line(
    trim,
    [
      [-a, s, body - 0.06],
      [a, s, body - 0.06],
    ],
    1.25
  );
  line(
    '#222c33',
    [
      [-a, s, 0.42],
      [a, s, 0.42],
    ],
    1.78
  );
  for (const x of [-a + 0.69, a - 0.71]) wheel(x);
  for (const x of [-0.68, 0.4])
    line(
      ink,
      [
        [x, s, 0.31],
        [x, s, body],
      ],
      0.85
    );
  for (const x of [-0.61, 0.49])
    line(
      trim,
      [
        [x, s, body - 0.17],
        [x + 0.19, s, body - 0.17],
      ],
      1.3
    );
  const glass = '#24343e',
    shine = '#68909a';
  // B136. A sloped pane can face the elevated camera even when the
  // vertical panel below it faces away. Fill that narrow far lip before
  // the near windows and roof, particularly while a van turns broadside.
  const rise = ((H - body) * RISE) / UNIT;
  const opposite = front > 0 ? tail : nose;
  const ridge = front > 0 ? rear : hood;
  if (Math.abs(opposite - ridge) > Math.abs(v.cos + v.sin) * rise) {
    panel(front > 0 ? '#2f4148' : '#456675', [
      [opposite, -b, body],
      [opposite, b, body],
      [ridge, roof, H],
      [ridge, -roof, H],
    ]);
  }
  if (b - roof > Math.abs(v.cos - v.sin) * rise) {
    panel(glass, [
      [tail, -s, body],
      [nose, -s, body],
      [hood, -roof * side, H],
      [rear, -roof * side, H],
    ]);
  }
  panel(glass, [
    [tail, s, body],
    [nose, s, body],
    [hood, roof * side, H],
    [rear, roof * side, H],
  ]);
  line(
    '#97b2ae',
    [
      [tail + 0.12, s, body + 0.07],
      [nose - 0.12, s, body + 0.07],
    ],
    0.91
  );
  const pillar = van ? 0.17 : -0.15;
  line(
    shade,
    [
      [pillar, s, body],
      [pillar, side * roof, H],
    ],
    2.64
  );
  if (van)
    line(
      mid,
      [
        [-1, s, body],
        [-1, side * roof, H],
      ],
      2.1
    );
  if (v.driver) {
    const [u, y] = pt(0.23, s, body + 0.23);
    disk(c, local ? '#e98433' : '#6bb1af', u, y, 3.8, 2.8);
    disk(c, '#332c2d', u, y - 3.1, 3.2, 3.1);
    disk(c, '#e9ad75', u + 0.52, y - 2.55, 2, 1.55);
  }
  const glassLow = front > 0 ? nose : tail,
    glassHigh = front > 0 ? hood : rear;
  panel(front === 1 ? '#3b5761' : '#2f4148', [
    [glassLow, -b, body],
    [glassLow, b, body],
    [glassHigh, roof, H],
    [glassHigh, -roof, H],
  ]);
  panel(
    shine,
    [
      [glassLow, -b + 0.1, body + 0.04],
      [glassLow, -b * 0.48, body + 0.04],
      [glassHigh, 0.04, H - 0.03],
      [glassHigh, -roof + 0.1, H - 0.03],
    ],
    null
  );
  panel(
    bright,
    [
      [rear, -roof, H],
      [hood, -roof, H],
      [hood, roof, H],
      [rear, roof, H],
    ],
    ink,
    1.02
  );
  line(
    trim,
    [
      [rear + 0.04, roof, H],
      [hood, roof, H],
    ],
    1.29
  );
  if (van)
    for (const x of [-1.5, -0.72, 0.06])
      line(
        mid,
        [
          [x, -roof + 0.1, H],
          [x, roof - 0.1, H],
        ],
        0.87
      );
  // B110. The snow cap follows the roof and bonnet as the car turns.
  if (sky.cover > 0.012) {
    c.save();
    const cap = Math.sqrt(sky.cover);
    c.globalAlpha = cap * (1 - 0.52 * sky.night);
    const z = H + cap * 0.085;
    panel(
      '#f6fbff',
      [
        [rear, -roof, z],
        [hood, -roof, z],
        [hood, roof, z],
        [rear, roof, z],
      ],
      '#c5e4f4',
      0.84
    );
    if (front > 0 || !van) {
      const start = front > 0 ? nose : -a,
        end = front > 0 ? a : tail;
      const level = body + 0.05 * cap;
      panel(
        '#e1effb',
        [
          [start, -b, level],
          [end, -b, level],
          [end, b, level],
          [start, b, level],
        ],
        null
      );
    }
    for (let i = 0; i < 15; i++) {
      const [u, v] = pt(rear + ((hood - rear) * i) / 15, side * roof, z);
      disk(c, '#e3eff9', u, v, 1.18 + Math.sin(i * 3.6) * 0.42, 0.82 + cap * (0.84 + 0.38 * Math.cos(i * 2)));
    }
    line(
      '#c0d6eb',
      [
        [rear + 0.15, -roof * 0.6, z],
        [hood - 0.07, -roof * 0.6, z],
      ],
      0.9
    );
    line(
      '#dbeefe',
      [
        [rear + 0.24, roof * 0.61, z],
        [hood - 0.16, roof * 0.61, z],
      ],
      1.16
    );
    c.restore();
  }
  for (const n of [-1, 1]) {
    const y = n * (b - 0.26);
    panel(front === 1 ? (v.driver ? '#fffbd0' : '#ead6a0') : '#eb4533', [
      [f, y - 0.174, 0.62],
      [f, y + 0.174, 0.62],
      [f, y + 0.174, 0.81],
      [f, y - 0.174, 0.81],
    ]);
    if (v.driver && sky.lights > 0.01) {
      const [u, vv] = pt(f, y, 0.72);
      c.save();
      c.globalAlpha = sky.lights * 0.43;
      disk(c, front > 0 ? '#ffe99a' : '#ff2b23', u, vv, 9.4, 6.5);
      c.restore();
    }
  }
  panel('#d7d9cc', [
    [f, -0.25, 0.4],
    [f, 0.25, 0.4],
    [f, 0.25, 0.54],
    [f, -0.25, 0.54],
  ]);
  line(
    ink,
    [
      [f, -b, 0.36],
      [f, b, 0.36],
    ],
    1.94
  );
  if (local) {
    const y = -H * 19.6 - 15;
    shape(
      c,
      '#63ffda',
      [
        [-6, y],
        [6, y],
        [0, y + 7],
      ],
      ink,
      1.3
    );
    const tip = pt(a + 0.87, 0),
      l = pt(a + 0.29, -0.4),
      r = pt(a + 0.29, 0.4);
    shape(c, null, [l, tip, r], '#142a2afa', 3.6);
    shape(c, null, [l, tip, r], '#78ffe1', 1.78);
  }
  c.restore();
}

// B136. At one screen column, intersect the lower panels, roof and
// sloping window edges. The wheel line is the lower interaction limit.
// Rebuild the outline only when steering, and only on an overlap or click.
function outline(v) {
  const {cos, sin} = v;
  if (v.outline?.cos === cos && v.outline.sin === sin) return v.outline;
  const {a, b, body, H, tail, nose, rear, hood, roof} = profile(v);
  const pt = geometry(v);
  const ring = (x1, x2, w, h) => [pt(x1, -w, h), pt(x2, -w, h), pt(x2, w, h), pt(x1, w, h)];
  return (v.outline = {
    cos,
    sin,
    base: ring(-a, a, b, body),
    glass: ring(tail, nose, b, body),
    top: ring(rear, hood, roof, H),
    rise: body * RISE,
  });
}
export function hitCar(v, u, top, bottom = top) {
  const offset = u - Math.round(v.u);
  if (Math.abs(offset) > v.foot.du + 1) return false;
  const x = clamp(offset, -v.foot.du, v.foot.du);
  const {base, glass, top: roof, rise} = outline(v);
  let low = -Infinity,
    high = Infinity;
  function edge(a, b, ground = false) {
    // Test the width of a pixel, including the thin painted outline.
    // A vertical test alone misses the steep edge of a turning windscreen.
    if (a[0] > b[0]) {
      const t = a;
      a = b;
      b = t;
    }
    if (x < a[0] - 0.62 || x > b[0] + 0.62) return;
    const dx = b[0] - a[0],
      dy = b[1] - a[1];
    const y1 = dx < 0.0001 ? a[1] : a[1] + dy * clamp((x - 0.62 - a[0]) / dx, 0, 1);
    const y2 = dx < 0.0001 ? b[1] : a[1] + dy * clamp((x + 0.62 - a[0]) / dx, 0, 1);
    high = Math.min(high, y1, y2);
    if (ground) low = Math.max(low, y1 + rise, y2 + rise);
  }
  for (let i = 0; i < 4; i++) {
    const j = (i + 1) % 4;
    edge(base[i], base[j], true);
    edge(roof[i], roof[j]);
    edge(glass[i], roof[i]);
  }
  const y = Math.round(v.v);
  return top <= y + low + 1 && bottom >= y + high - 1;
}

export function coversCar(v, p) {
  if (Math.abs(v.u - p.u) > v.foot.du + 6 || v.v - p.v > v.foot.dv + 45 || p.v - v.v > v.foot.dv + 28)
    return false;
  return (
    hitCar(v, p.u, p.v - 32, p.v - 5) ||
    hitCar(v, p.u - 5, p.v - 27, p.v - 9) ||
    hitCar(v, p.u + 5, p.v - 27, p.v - 9)
  );
}
