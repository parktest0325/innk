// B103. A cutaway of the active ground floor. All furniture sizes and door
// offsets come from the same records used by the server for collision.
import {
  surface,
  ground,
  face,
  box,
  poly,
  disk,
  shape,
  rectangle as fill,
  random,
  project,
} from './projection.js';
import {doorWidth, doorHeight, glassTop, glassWidth} from './facade.js';
import {lettering} from './buildings.js';

const themes = [
  null,
  ['#326a53', '#519072', '#eee4c5', '#cec7ae', '한빛슈퍼', '신선식품'],
  ['#338082', '#59a6a1', '#f3f1db', '#cddbd1', '우리약국', '처방 · 조제'],
  ['#83523d', '#aa7851', '#e7cf9c', '#c7925c', '햇살빌라', ''],
  ['#505b6b', '#687679', '#e0d6b5', '#bc935c', '한빛빌라', ''],
  ['#9e3b2c', '#b1523a', '#f0ce90', '#bf956e', '골목분식', '떡볶이   김밥   라면'],
  ['#425759', '#667c7b', '#b8bda7', '#8b9490', '한빛카센터', '타이어 · 정비'],
  ['#365c79', '#5c7991', '#e8dfc2', '#c1b9a3', '한빛동 주민센터', '민원 안내'],
];
const edge = '#39332c',
  white = '#f7eed5';
const plank = ['#d3a267', '#c99458', '#dfb27b', '#cc9759'];
const wood = ['#886346', '#65432e', '#bf8d5c'];
function windowFrame(c, x, y, w, h, home) {
  fill(c, '#655a46', x - 0.1, y - 0.1, w + 0.2, h + 0.2);
  fill(c, '#efe0b7', x - 0.05, y - 0.05, w + 0.1, h + 0.12);
  fill(c, '#52737d', x, y, w, h);
  fill(c, '#a1bfb9', x + 0.06, y + 0.05, w - 0.12, h - 0.15);
  for (let i = 0; i < 3; i++) {
    const u = x + (i * w) / 3;
    fill(c, '#60756a', u + 0.025, y + h * 0.57, w * 0.29, h * 0.37);
    fill(c, '#718968', u + 0.19, y + h * 0.49, 0.22, h * 0.45);
    fill(c, '#ecd6a7', u, y, 0.065, h);
    shape(c, '#e1fcfa73', [
      [u + 0.08, y + 0.05],
      [u + w / 3 - 0.05, y + 0.06],
      [u + 0.15, y + h - 0.09],
    ]);
  }
  fill(c, '#988365', x, y + h * 0.48, w, 0.066);
  fill(c, '#fff0c4', x - 0.15, y + h, w + 0.3, 0.115);
  if (home)
    for (const dx of [x - 0.13, x + w - 0.2]) {
      fill(c, '#897252', dx, y - 0.11, 0.36, h + 0.28);
      fill(c, '#b4784b', dx + 0.05, y - 0.11, 0.26, h + 0.22);
      fill(c, '#e4ba78', dx + 0.11, y - 0.11, 0.069, h + 0.2);
    }
}

function wall(c, r, side) {
  const w = side ? r.d : r.w;
  const home = r.model === 3 || r.model === 4;
  const [dark, trim, plaster, , name, sign] = themes[r.model];
  const h = 3.25;
  face(c, side, 0, side ? r.d : 0, h, () => {
    fill(c, '#323733', -0.12, -0.1, w + 0.24, h + 0.2);
    fill(c, plaster, 0, 0, w, h);
    fill(c, trim, 0, h - 1.04, w, 1.04);
    fill(c, dark, 0, h - 0.2, w, 0.2);
    fill(c, dark, 0, h - 1.06, w, 0.08);
    fill(c, '#99805852', 0, 0, w, 0.31);
    fill(c, '#fff4d35c', 0, 0.32, w, 0.07);
    for (let x = 0; x < w; x += 0.53) fill(c, '#653b2833', x, home ? 0 : h - 1.02, 0.035, home ? h : 1);
    if (side) {
      // B135. High stock shelves leave room for a transom above them.
      const shelf = r.items.some((i) => i.x < 0.55 && (i.model === 1 || i.model === 2 || i.model === 4));
      windowFrame(c, w * 0.24, shelf ? 0.39 : 0.51, w * 0.47, shelf ? 0.72 : 1.4, home);
      if (w > 5) {
        fill(c, '#756445', 0.31, 0.73, 0.85, 1.16);
        fill(c, '#fae5b5', 0.36, 0.79, 0.74, 1.05);
        fill(c, dark, 0.36, 0.79, 0.74, 0.28);
        for (let j = 0; j < 4; j++) fill(c, '#967e57', 0.47, 1.19 + 0.14 * j, 0.5, 0.043);
      }
      for (let z = 0.24; z < 1.76; z += 0.29) fill(c, '#574e4066', w - 0.38, z, 0.13, 0.16);
    } else if (home) {
      windowFrame(c, w * 0.21, 0.43, w * 0.42, 1.58, true);
      fill(c, '#5d4636', w * 0.77, 0.52, 1.07, 1.16);
      fill(c, '#f9d395', w * 0.77 + 0.08, 0.61, 0.9, 0.99);
      fill(c, '#afc192', w * 0.77 + 0.13, 0.68, 0.79, 0.78);
      shape(c, '#587965', [
        [w * 0.77 + 0.14, 1.46],
        [w * 0.77 + 0.54, 0.84],
        [w * 0.77 + 0.91, 1.46],
      ]);
    } else {
      const tw = Math.min(w - 1.3, 5.8);
      fill(c, '#4834256f', 0.54, 0.42, tw, 0.94);
      fill(c, dark, 0.46, 0.34, tw, 0.91);
      fill(c, trim, 0.5, 0.38, tw - 0.08, 0.08);
      fill(c, '#ffda7b', 0.46, 1.16, tw, 0.085);
      const copy = r.model === 5 || r.model === 7 ? sign : name;
      lettering(c, copy, 0.72, 0.42, tw - 0.53, 0.66, white);
      if (w > 6) {
        fill(c, '#49453a', w - 0.99, 0.58, 0.59, 0.67);
        fill(c, '#e7e1c0', w - 0.93, 0.63, 0.46, 0.53);
        fill(c, '#665038', w - 0.75, 0.73, 0.069, 0.22);
        fill(c, '#665038', w - 0.75, 0.89, 0.15, 0.066);
      }
    }
    fill(c, side ? '#2e2a2063' : '#8a71401f', 0, 0, w, h);
  });
  const cap = side
    ? [
        [0, 0, h],
        [0, r.d, h],
        [-0.18, r.d, h],
        [-0.18, -0.18, h],
      ]
    : [
        [0, 0, h],
        [-0.18, -0.18, h],
        [r.w, -0.18, h],
        [r.w, 0, h],
      ];
  poly(c, '#ede2c0', cap, '#504937');
}
function floor(c, r) {
  const [dark, , , tile] = themes[r.model];
  const isHome = [3, 4].includes(r.model);
  const rand = random(r.id);
  const {w, d} = r;
  box(c, -0.1, -0.1, -0.22, w + 0.2, d + 0.2, 0.23, '#76614a', '#504639', tile);
  ground(c, () => {
    for (let y = 0; y < d; y += isHome ? 0.34 : 0.65) {
      const line = isHome ? 0.34 : 0.65;
      for (let x = 0; x < w;) {
        const step = isHome ? 1.05 + rand() * 1.84 : 0.65;
        const color = isHome ? plank[Math.floor(rand() * 4)] : rand() > 0.56 ? '#fff6d917' : '#62553615';
        fill(c, color, x, y, Math.min(w - x, step), Math.min(d - y, line));
        fill(c, '#533f3435', x, y, 0.04, Math.min(d - y, line));
        x += step;
      }
      fill(c, '#624a3c48', 0, y, w, 0.042);
    }
    const light = c.createLinearGradient(0, 0, w, d);
    light.addColorStop(0, '#14232d73');
    light.addColorStop(0.62, '#e9a64f14');
    light.addColorStop(1, '#ffd88848');
    fill(c, light, 0, 0, w, d);
    for (let i = 0; i < 3; i++) {
      const y = d * (0.2 + i * 0.13);
      shape(c, '#ffedab48', [
        [0.1, y],
        [w * 0.65, y + 0.84],
        [w * 0.65, y + 1.45],
        [0.1, y + d * 0.115],
      ]);
    }
    if (isHome) {
      fill(c, '#7f4635', w * 0.275, d - 2.87, w * 0.43, 2.37);
      fill(c, '#c87851', w * 0.275 + 0.09, d - 2.78, w * 0.43 - 0.18, 2.19);
      fill(c, '#985342', w * 0.275 + 0.19, d - 2.68, w * 0.43 - 0.38, 1.99);
    }
    for (const i of r.items) {
      fill(c, '#25242447', i.x - 0.08, i.y - 0.03, i.w + 0.26, i.d + 0.22);
      fill(c, '#24202233', i.x + 0.17, i.y + 0.04, i.w + 0.3, i.d + 0.08);
    }
    c.save();
    if (r.side) {
      c.translate(w, r.door);
      c.rotate(-Math.PI / 2);
    } else {
      c.translate(r.door, d);
    }
    const rug = doorWidth(r.model) / 2 + 0.05;
    fill(c, dark, -rug, -0.98, rug * 2, 0.98);
    for (let x = -rug + 0.12; x < rug - 0.1; x += 0.27) fill(c, '#ffebae88', x, -0.91, 0.091, 0.88);
    c.restore();
  });
  wall(c, r, true);
  wall(c, r, false);
}

function rack(c, i) {
  const {w, d, model: m} = i;
  const fridge = m === 2,
    medical = m === 4;
  const h = fridge ? 2.21 : medical ? 1.98 : 1.6;
  const rand = random(i.id);
  const paint = fridge ? '#415860' : medical ? '#567e78' : '#6e573f';
  const colors = medical
    ? ['#e9f2e2', '#71a298', '#ebe7b2', '#fff5de', '#418f87']
    : ['#cc6437', '#ffbd44', '#629987', '#f0d687', '#8b4b36', '#be4742', '#4e766d'];
  box(c, 0, 0, 0, w, d, h, paint, paint, fridge ? '#b8c2b7' : '#d8bd83');
  const side = d > w;
  const length = side ? d : w;
  face(c, side, side ? w : 0, d, h, () => {
    fill(c, '#272e2e', 0.06, 0.14, length - 0.12, h - 0.24);
    for (let j = 0; j < 4; j++) {
      const level = 0.19 + (j * (h - 0.28)) / 4;
      const step = (h - 0.32) / 4;
      for (let dx = 0.12; dx < length - 0.2; dx += 0.19) {
        const dy = step * (0.51 + rand() * 0.45);
        fill(c, colors[Math.floor(rand() * colors.length)], dx, level + step - dy, 0.16, dy);
        fill(c, '#fff1cebe', dx, level + step - dy * 0.66, 0.16, 0.05);
      }
      fill(c, '#dcc795', 0.07, level + step, length - 0.14, 0.062);
    }
    if (fridge) {
      for (let dx = 0.08; dx < length; dx += 0.98) {
        fill(c, '#252f35', dx, 0.07, 0.09, h - 0.18);
        fill(c, '#91c2d345', dx + 0.1, 0.09, Math.min(length - dx - 0.12, 0.91), h - 0.17);
        fill(c, '#dce2cd', dx + 0.18, h * 0.45, 0.068, 0.32);
      }
      fill(c, '#f6f2c5', 0.09, 0.11, length - 0.18, 0.073);
    }
  });
  if (!fridge)
    for (let a = 0.12; a < length - 0.22; a += 0.4) {
      const x = side ? 0.25 : a,
        y = side ? a : 0.26;
      box(c, x, y, h, 0.24, 0.22, 0.14, '#a88656', '#695341', '#ffe69f');
    }
}
function fixture(c, i, r) {
  const {w, d, model: m} = i;
  const [dark, trim] = themes[r.model];
  if (m === 1 || m === 2 || m === 4) return rack(c, i);
  if (m === 8) {
    box(c, 0, 0, 0, w, d, 0.33, ...wood);
    box(c, 0, 0, 0.33, w, d, 0.24, '#ba9d73', '#937c5e', '#fff1bc');
    box(c, 0, 0, 0.14, w, 0.18, 1.03, ...wood);
    for (let x = 0.2; x < w - 0.52; x += w * 0.46)
      box(c, x, 0.25, 0.57, w * 0.39, 0.43, 0.14, '#d3cbad', '#b4a88a', '#fffae3');
    box(c, -0.03, 0.85, 0.38, w + 0.06, d - 0.8, 0.26, '#3e5d69', '#385662', '#638f96');
    for (let y = 1; y < d; y += 0.4) box(c, 0, y, 0.64, w, 0.061, 0.01, '#4e7480', '#476770', '#adc4ae');
    return;
  }
  if (m === 9 || m === 15) {
    const main = m === 9 ? '#887553' : trim;
    const back = m === 9 ? '#654636' : dark;
    const n = Math.round(w / 0.83);
    for (let j = 0; j < n; j++) {
      const a = w / n;
      box(c, j * a, 0, 0.14, a - 0.03, d, 0.34, back, back, main);
      box(c, j * a, d - 0.2, 0.46, a - 0.03, 0.21, 0.48, back, main, main);
      if (m === 9) box(c, j * a + 0.08, 0.09, 0.48, a - 0.16, d - 0.4, 0.09, back, back, '#ba8954');
    }
    return;
  }
  if (m === 11) {
    box(c, 0, 0, 0, w, d, 2.1, ...wood);
    const side = d > w,
      length = Math.max(w, d);
    face(c, side, side ? w : 0, d, 2.1, () => {
      for (let x = 0.1; x < length - 0.16; x += 0.55) {
        const span = Math.min(length - x - 0.04, 0.51);
        fill(c, '#5f432d', x, 0.12, span, 1.86);
        fill(c, '#b88651', x + 0.03, 0.16, span - 0.06, 1.76);
        fill(c, white, x + 0.1, 1.03, 0.06, 0.26);
      }
    });
    return;
  }
  if (m === 13) {
    for (let j = 0; j < 2; j++)
      for (let k = 0; k < 3; k++) {
        const [a, b] = project(w * 0.46, j * d * 0.49 + 0.49, 0.3 + k * 0.31);
        disk(c, '#141d22', a, b + 5, 10, 5);
        fill(c, '#263036', a - 10, b, 20, 5);
        disk(c, '#414b4e', a, b, 10, 5);
        disk(c, '#12191c', a, b, 5.4, 2.7);
      }
    return;
  }
  if (m === 14) {
    box(c, 0, 0, 0, w, d, 1.45, '#907e5e', '#be9b66', '#ead5a6');
    for (let y = 0.15; y < d; y += 0.44) box(c, w, y, 0, 0.025, 0.05, 1.45, ...wood);
    return;
  }
  if (m === 17) {
    box(c, 0, 0, 0, w, d, 0.52, '#9d5639', '#723822', '#45382d');
    const [x, y] = project(w / 2, d / 2, 0.87);
    for (let a = 0; a < 8; a++)
      disk(c, a % 2 ? '#79893e' : '#415735', x + 6 * Math.cos(a * 2), y - a * 1.24, 5.5, 4);
    return;
  }
  if (m === 18) {
    for (const [x, y, z] of [
      [0, 0, 0],
      [0.43, 0.05, 0],
      [0.14, 0.18, 0.48],
    ]) {
      box(c, x, y, z, 0.49, 0.73, 0.48, '#b7874d', '#7e5939', '#cba571');
      box(c, x + 0.22, y, z + 0.48, 0.084, 0.73, 0.01, '#876447', '#ab8756', '#f2cf8e');
    }
    return;
  }
  if (m === 6 || m === 19) {
    const y = m === 6 ? 0.54 : 0;
    const height = m === 6 ? 0.74 : 0.35;
    for (const x of [0.09, w - 0.19])
      for (const a of [y + 0.02, d - y - 0.18])
        box(c, x, a, 0, 0.124, 0.13, height, '#504539', '#272929', '#b67f4e');
    box(c, 0, y, height, w, d - 2 * y, 0.12, '#8f482b', '#663d2a', '#e1a365');
    if (m === 6)
      for (const dy of [0.19, d - 0.2])
        for (const x of [0.31, w - 0.28]) {
          const [a, b] = project(x, dy, 0.49);
          fill(c, '#493b39', a - 2, b, 4, 9);
          disk(c, '#812e21', a, b + 2, 6, 3.2);
          disk(c, '#da5031', a, b, 6, 3);
        }
    const [a, b] = project(w * 0.47, d * 0.4, height + 0.15);
    disk(c, '#593f2a', a, b, 5, 3);
    disk(c, white, a, b - 1, 5, 3);
    disk(c, '#c65625', a, b - 2, 3, 1.7);
    box(c, w - 0.31, d * 0.56, height + 0.13, 0.17, 0.15, 0.24, '#c5cfb6', '#778f84', '#f1f4d8');
    return;
  }
  const h = m === 10 ? 0.48 : 0.96;
  const top = m === 12 ? '#969992' : m === 7 ? '#c0c9c0' : m === 3 || m === 5 ? '#efe3bf' : '#cd9c65';
  box(c, 0, 0, 0, w, d, h, dark, trim, top);
  box(c, -0.045, -0.045, h, w + 0.09, d + 0.09, 0.07, '#e4c78f', '#a59877', top);
  if (m === 10) {
    box(c, 0.17, 0.2, h + 0.05, w - 0.3, 0.09, 0.88, '#131c22', '#272f32', '#4c565b');
    face(c, false, 0.17, 0.3, h + 0.94, () => fill(c, '#3c4d54', 0.08, 0.08, w - 0.46, 0.7));
  } else if (m === 7 || m === 12) {
    for (let x = 0.14; x < w - 0.52; x += 0.72) {
      box(c, x, 0.33, h + 0.07, 0.51, 0.54, 0.05, '#40535b', '#4b5153', '#566263');
      const [a, b] = project(x + 0.26, 0.56, h + 0.13);
      if (m === 7) {
        disk(c, '#1f2529', a, b, 6.1, 3);
        disk(c, '#998870', a, b - 2, 5, 2.5);
      } else {
        fill(c, '#81402c', a - 3, b - 6, 8, 6);
        fill(c, '#c1492b', a - 3, b - 6, 8, 2);
      }
    }
  } else {
    const px = w > 0.96 ? w * 0.48 : 0.16;
    box(c, px, 0.17, h + 0.07, 0.57, 0.34, 0.16, '#474e50', '#313638', '#637379');
    box(c, px, 0.28, h + 0.22, 0.61, 0.1, 0.52, '#263237', '#213338', '#3c5352');
    face(c, false, px, 0.39, h + 0.74, () => fill(c, '#89b9ad', 0.06, 0.063, 0.47, 0.36));
    if (w > 1.6) box(c, 0.19, 0.28, h + 0.07, 0.49, 0.46, 0.056, '#dac7a0', '#9a7d60', '#fffae3');
  }
}

// B135. The cutaway leaves masonry beneath the glass and a pair of
// jambs around the real doorway. These are on the two near wall planes.
function cutWall(c, r, wall) {
  // Two low wall sections either side of a real opening. Turn the short
  // returns of the sill into the wall, with a cap and outer drip edge.
  const {side, length, gate, paneAt} = wall;
  const [trim, light] = themes[r.model];
  const brick = r.model === 3 || (r.model === 4 && r.tone % 2);
  const front = brick ? '#ae6a4a' : '#cbbba0',
    shade = brick ? '#794833' : '#918578';
  function course(a, b, depth, height, z = 0, top = '#efe1bb') {
    if (b <= a) return;
    // Distances run to the right on each painted wall. Convert the
    // second wall back to increasing Y only when drawing a solid box.
    box(
      c,
      side ? r.w : a,
      side ? length - b : r.d,
      z,
      side ? depth : b - a,
      side ? b - a : depth,
      height,
      front,
      shade,
      top
    );
  }
  const half = doorWidth(r.model) / 2;
  if (gate === null) course(0, length, 0.14, 0.34);
  else {
    course(0, gate - half, 0.14, 0.34);
    course(gate + half, length, 0.14, 0.34);
  }
  if (gate === null && paneAt === null) return;
  if (paneAt !== null) {
    const a = paneAt - glassWidth / 2,
      b = paneAt + glassWidth / 2;
    const cap = glassTop - 1.39;
    course(a - 0.13, b + 0.13, 0.14, cap - 0.32, 0.32);
    course(a - 0.16, b + 0.16, 0.18, 0.09, cap - 0.07, '#e9dbc0');
    for (const u of [a - 0.12, b - 0.015]) course(u, u + 0.14, 0.103, glassTop - cap + 0.11, cap);
    course(a - 0.14, b + 0.14, 0.13, 0.09, glassTop + 0.04);
  }
  face(c, side, side ? r.w + 0.14 : 0, side ? r.d : r.d + 0.14, 0, () => {
    const base = (from, to) => {
      if (from >= to) return;
      fill(c, '#383639', from, -0.135, to - from, 0.135);
      fill(c, trim, from, -0.235, to - from, 0.108);
      fill(c, '#fff0d38f', from, -0.322, to - from, 0.035);
    };
    base(0, gate === null ? length : gate - half);
    if (gate !== null) base(gate + half, length);
    if (paneAt !== null) {
      for (const u of [paneAt - glassWidth / 2 - 0.112, paneAt + glassWidth / 2 + 0.026]) {
        fill(c, trim, u, -glassTop - 0.04, 0.076, 1.42);
        fill(c, '#fff5df98', u + 0.009, -glassTop - 0.021, 0.019, 1.36);
      }
    }
    if (gate !== null) {
      const h = doorHeight(r.model) + 0.07;
      for (const u of [gate - half - 0.12, gate + half]) {
        fill(c, '#252c2f', u, -h, 0.125, h);
        fill(c, light, u + 0.018, -h, 0.082, h - 0.08);
        fill(c, '#f0dac2', u - 0.016, -h - 0.03, 0.152, 0.074);
        fill(c, '#2a3039', u - 0.004, -0.27, 0.133, 0.27);
      }
    }
  });
}

function prepare(r) {
  const left = Math.ceil(r.d * 16) + 22;
  const c = surface((r.w + r.d) * 16 + 44, (r.w + r.d) * 8 + 100);
  c.translate(left, 80);
  floor(c, r);
  const [u, v] = project(r.x, r.y);
  const parts = r.items.map((i) => {
    const [px, py] = project(i.x, i.y);
    const pad = Math.ceil(i.d * 16) + 12;
    const sprite = surface((i.w + i.d) * 16 + 24, 68 + (i.w + i.d) * 8);
    sprite.translate(pad, 54);
    fixture(sprite, i, r);
    return {
      ...i,
      room: r.id,
      x: r.x + i.x,
      y: r.y + i.y,
      img: sprite.canvas,
      u: u + px - pad,
      v: v + py - 54,
    };
  });
  return {floor: c.canvas, left, parts, u, v};
}
// B136. Floor, furniture and both lips enter the street's depth pass.
// Only the artwork is cached. The shelves can occlude someone on the
// street through the door and a visitor inside in the same frame.
export function prepareInterior(r) {
  return (r.art ??= prepare(r));
}
export function drawInteriorFloor(c, r) {
  const {floor, left} = r.art;
  c.drawImage(floor, r.art.u - left, r.art.v - 80);
}
export function drawCutWall(c, r, side) {
  c.save();
  c.translate(r.art.u, r.art.v);
  cutWall(c, r, r.faces[+side]);
  c.restore();
}
