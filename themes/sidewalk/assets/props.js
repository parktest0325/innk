// B102. Street details are rendered into bounded, reusable object sprites.
import {project, rectangle as r, shape, disk, box, face, poly, random} from './projection.js';

import {lettering} from './buildings.js';

const bark = '#4c4135';
const leaves = [
  ['#203730', '#314a37', '#476033', '#667a3b', '#8fa749', '#bbbf60'],
  ['#263a30', '#364e3d', '#506539', '#6f8c45', '#97a958', '#c4ca70'],
  ['#40392a', '#5e5b2f', '#8d7a31', '#ae9235', '#d2b04a', '#f2ca64'],
  ['#203c37', '#2f5245', '#306155', '#537f58', '#7e9950', '#9ca857'],
];

// Each crown is built from shaded clusters so that trees can vary in shape,
// while keeping the trunk in the exact centre of its collision rectangle.
function crown(c, x, y, radius, palette, rnd) {
  const R = radius;
  const groups = [];
  for (let j = 0; j < 23; j++) {
    const a = 2.4 * j,
      dist = Math.sqrt(j / 23) * R * 0.87;
    const u = x + Math.cos(a) * dist,
      v = y + Math.sin(a) * dist * 0.83;
    const size = R * (0.21 + rnd() * 0.28);
    groups.push({u, v, size, order: v - u * 0.25});
  }
  disk(c, palette[0], x, y + R * 0.12, R * 0.95, R * 0.85);
  for (const blob of groups) disk(c, palette[0], blob.u, blob.v + 2, blob.size + 1);
  groups.sort((a, b) => b.order - a.order);
  for (const {u, v, size} of groups) {
    const light = (u - x) * 0.45 + (v - y) * 0.66;
    const t = light < -0.36 * R ? 3 : light > 0.07 * R ? 1 : 2;
    disk(c, palette[t], u, v, size, size * 0.9);
    for (let j = 0; j < Math.max(18, 4 * size); j++) {
      const phi = rnd() * Math.PI * 2,
        d = Math.sqrt(rnd()) * size;
      const dx = Math.cos(phi) * d,
        dy = Math.sin(phi) * d;
      const k = dx * 0.3 + dy < -0.15 * size ? t + 1 : t;
      const sx = Math.round(u + dx),
        sy = Math.round(v + dy);
      r(c, palette[k], sx, sy, 2 + Math.floor(rnd() * 4), 1 + Math.floor(rnd() * 3));
      if (rnd() < 0.58) r(c, palette[Math.min(5, k + 1)], sx - 1, sy - 1, 2, 1);
      if (rnd() < 0.26) r(c, palette[t - 1], sx + 1, sy + 2, 2, 2);
    }
  }
}

function plant(c, l) {
  const rnd = random(l.id + 147);
  if (l.model === 23) {
    const {w, d} = l;
    box(c, 0, 0, 0, w, d, 0.45, '#b69468', '#7e6146', '#76543e');
    for (let u = 0.2; u < Math.max(w, d); u += 0.33) {
      const pt = project(w > d ? u : w / 2, w > d ? d / 2 : u, 0.63);
      crown(c, ...pt, 6, leaves[0], rnd);
      for (let m = 0; m < 5; m++)
        r(c, l.tone === 1 ? '#ffc255' : '#eb7a54', pt[0] - 4 + rnd() * 8, pt[1] - rnd() * 7, 1.7, 1.7);
    }
    return;
  }
  const [x, y] = project(l.w * 0.5, l.d * 0.5);
  if (l.model === 11) {
    crown(c, x, y - 11, 10 + rnd() * 5, leaves[l.tone], rnd);
    return;
  }
  const size = 24 + rnd() * 10 + (l.tone === 1 ? 6 : 0);
  shape(c, '#382d2b', [
    [x - 5, y + 1],
    [x - 2, y - 29],
    [x - 7, y - 69],
    [x + 2, y - 66],
    [x + 4, y - 37],
    [x + 2, y - 8],
    [x + 6, y],
  ]);
  shape(
    c,
    null,
    [
      [x - 2, y],
      [x, y - 19],
      [x - 5, y - 54],
    ],
    '#887054',
    2.7
  );
  for (let i = 0; i < 7; i++) {
    const a = (i % 2 === 0 ? -1 : 1) * size * (0.5 + rnd() * 0.43);
    shape(
      c,
      null,
      [
        [x, y - 24 - 3 * i],
        [x + a * 0.67, y - 37 - i * 3],
        [x + a, y - 56 - i * 3],
      ],
      bark,
      2.8
    );
  }
  const pal = leaves[l.tone];
  crown(c, x + 5, y - 58, size * 0.84, pal, rnd);
  crown(c, x - 14, y - 70, size * 0.72, pal, rnd);
  crown(c, x + 3, y - 82, size * 0.84, pal, rnd);
}

function barrier(c, l) {
  const {w, d, tone} = l;
  const across = w > d;
  const n = Math.max(w, d);
  if (l.model === 12) {
    box(c, 0, 0, 0, w, d, 1.18, tone ? '#b8b39d' : '#aaa085', '#898779', '#d8caa9');
    box(c, -0.03, -0.03, 1.18, w + 0.06, d + 0.06, 0.115, '#665e50', '#474e50', '#a4a498');
    for (let x = 0.14; x < n; x += 1.9)
      box(
        c,
        across ? x : -0.025,
        across ? -0.025 : x,
        0,
        0.265,
        0.265,
        1.34,
        '#aaa08b',
        '#777265',
        '#dad0ac'
      );
    return;
  }
  const point = (v, z) => (across ? [v, d / 2, z] : [w / 2, v, z]);
  for (let z = 0.25; z < 1.16; z += 0.4) poly(c, null, [point(0, z), point(n, z)], '#3b4644', 2.3);
  for (let x = 0; x < n; x += 0.26) poly(c, null, [point(x, 0.14), point(x, 1.04)], '#464d4a', 1.1);
  for (let x = 0; x < n + 0.01; x += n / 4) {
    poly(c, null, [point(x, 0), point(x, 1.23)], '#273135', 3.6);
    poly(c, null, [point(x, 1.15), point(x, 1.27)], '#c8c6a6', 3.3);
  }
  poly(c, null, [point(0, 1.1), point(n, 1.1)], '#959783', 1);
}

// B105. Small bilingual street blades point down the streets on the inset.
function streetName(c, l) {
  const side = l.tone === 4;
  const height = l.model === 15 ? 3.63 : 4.14;
  const length = 3.26;
  face(c, side, 0.1, side ? length + 0.1 : 0.12, height, () => {
    r(c, '#1c272b', -0.045, -0.04, length + 0.1, 0.97);
    r(c, '#c7d5ce', 0, 0, length, 0.88);
    r(c, '#285475', 0.05, 0.049, length - 0.1, 0.78);
    lettering(c, side ? '한빛로' : '은행길', side ? 0.69 : 0.25, 0.061, 2.27, 0.54, '#f1edce');
    const x = side ? 0.96 : 0.45;
    lettering(c, side ? 'Hanbit-ro' : 'Eunhaeng-gil', x, 0.571, 1.73, 0.23, '#c1dcde');
    if (side)
      shape(c, '#eeeece', [
        [0.53, 0.17],
        [0.18, 0.41],
        [0.53, 0.64],
      ]);
    else
      shape(c, '#eeeece', [
        [length - 0.51, 0.17],
        [length - 0.16, 0.41],
        [length - 0.51, 0.64],
      ]);
  });
}
function pillar(c, l) {
  const wire = l.model === 16;
  const height = wire ? 6.3 : 4.95;
  const u = 0,
    v = l.w * 8;
  const h = height * 19.6;
  r(c, '#283036', u - 2, v - h, 5, h);
  r(c, wire ? '#aa9b7e' : '#8a9b98', u - 2, v - h, 2.6, h);
  r(c, '#313237', u - 3, v - 19, 6, 19);
  for (let i = 0; i < 3; i++) {
    r(c, '#e5aa38', u - 3, v - 18 + i * 5, 6, 2.35);
    r(c, '#8c621d', u + 1, v - 18 + i * 5, 2, 2.35);
  }
  if (wire) {
    for (const dy of [6, 18]) {
      r(c, '#282c32', u - 12, v - h + dy, 24, 2.7);
      for (let i = -10; i <= 10; i += 10) {
        r(c, '#252c36', u + i - 1, v - h + dy - 4, 2.4, 4);
        r(c, '#9d9980', u + i - 1.5, v - h + dy - 4, 3, 2);
      }
    }
    r(c, '#3e464b', u - 7, v - h + 28, 11, 16);
    r(c, '#8e9590', u - 6, v - h + 29, 7, 12);
    r(c, '#252d35', u + 4, v - h + 22, 3, 24);
  } else {
    const dir = [
      [-1, 0],
      [0, 1],
      [1, 0],
      [0, -1],
    ][l.tone % 4];
    const [xx, yy] = project(0.12 + dir[0] * 1.28, 0.12 + dir[1] * 1.28, height);
    shape(
      c,
      null,
      [
        [u, v - h + 20],
        [u, v - h + 5],
        [xx, yy],
      ],
      '#313b41',
      3.2
    );
    shape(
      c,
      null,
      [
        [u - 1, v - h + 19],
        [u - 1, v - h + 5],
        [xx, yy],
      ],
      '#98a49b',
      1.1
    );
    disk(c, '#222932', xx, yy, 7.2, 4.15);
    disk(c, '#eaddab', xx, yy + 1.35, 6, 2.7);
    disk(c, '#65747c', xx, yy - 1.6, 6.4, 2.7);
  }
  if (l.tone >= 4) streetName(c, l);
}

// Warning boards sit just outside the walkable area at every road exit.
function roadblock(c, l) {
  const across = l.w > l.d,
    span = Math.max(l.w, l.d);
  const point = (a, b, z) => (across ? [a, b, z] : [b, a, z]);
  function board(start, len) {
    for (const x of [start + 0.3, start + len - 0.3]) {
      box(c, ...point(x, 0, 0), 0.17, 0.17, 1.18, '#b1aa8b', '#535553', '#e3d3a6');
      const [u, v] = project(...point(x + 0.08, 0.08, 1.23));
      disk(c, '#5a3526', u, v, 3.4);
      disk(c, '#ef812a', u, v - 0.6, 2.57);
      disk(c, '#ffcc59', u - 0.6, v - 1.6, 1.35);
    }
    const a = start,
      b = start + len;
    poly(
      c,
      '#e0c372',
      [point(a, 0.2, 0.53), point(b, 0.2, 0.53), point(b, 0.2, 1.02), point(a, 0.2, 1.02)],
      '#392e2a',
      1.2
    );
    for (let i = a + 0.05; i < b - 0.52; i += 0.59) {
      poly(c, '#453e38', [
        point(i, 0.2, 0.54),
        point(i + 0.28, 0.2, 0.54),
        point(i + 0.49, 0.2, 1),
        point(i + 0.21, 0.2, 1),
      ]);
    }
  }
  board(0.2, span * 0.5 - 0.4);
  board(span * 0.5 + 0.2, span * 0.5 - 0.4);
}

export function prop(c, l) {
  switch (l.model) {
    case 10:
    case 11:
    case 23:
      plant(c, l);
      break;
    case 12:
    case 22:
      barrier(c, l);
      break;
    case 15:
    case 16:
      pillar(c, l);
      break;
    case 24:
      roadblock(c, l);
      break;
    case 17:
      box(c, 0, 0, 0, 0.35, 0.35, 0.08, '#3a3430', '#2a3030', '#3c3a3a');
      shape(
        c,
        '#f57025',
        [
          [-4, 2],
          [0, -9],
          [4, 2],
        ],
        '#673629',
        0.65
      );
      r(c, '#ffecd8', -2, -4, 4, 2.2);
      break;
    case 18:
      for (const [x, z] of [
        [0, 0],
        [0.8, 0],
        [0.32, 0.54],
      ]) {
        box(c, x, 0, z, 0.77, 0.59, 0.54, '#b38951', '#895f34', '#d1a868');
        face(c, false, x, 0.59, z + 0.54, () => r(c, '#725333', 0.14, 0.1, 0.45, 0.1));
      }
      break;
    case 19:
      for (const x of [0.18, 1.95]) box(c, x, 0, 0, 0.14, 0.6, 0.48, '#424f57', '#353939', '#252529');
      box(c, 0, 0, 0.44, 2.3, 0.62, 0.11, '#814829', '#5f3727', '#ae7041');
      for (const z of [0.64, 0.91]) box(c, 0, 0, z, 2.3, 0.075, 0.21, '#ab6d42', '#6a4231', '#d1985f');
      break;
  }
}
