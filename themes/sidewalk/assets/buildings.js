// B102. Modular shopfronts and residences. Wall details are drawn in wall space.
import {box, face, ground, rectangle as r, shape, poly, disk, random, project} from './projection.js';

import {buildingHeight, doorHeight, doorWidth, glassTop, glassWidth, shop} from './facade.js';
export {buildingHeight};
const edge = '#22282d',
  charcoal = '#3e4e51',
  stucco = '#d4c6a3';
function windowPane(c, x, y, w, h, tone) {
  r(c, '#464946', x - 0.08, y - 0.1, w + 0.16, h + 0.21);
  r(c, '#786f5b', x - 0.04, y - 0.05, w + 0.08, h + 0.13);
  r(c, '#222e34', x, y, w, h);
  const tint = ['#759298', '#33444a', '#c49f65', '#546e72'][tone % 4];
  r(c, tint, x + 0.06, y + 0.13, w - 0.13, h - 0.2);
  r(c, '#14243173', x + 0.06, y + 0.12, w - 0.13, h * 0.23);
  if (tone % 3 === 0) {
    for (let i = 0.18; i < h - 0.16; i += 0.135) r(c, '#c2c6b84d', x + 0.07, y + i, w - 0.14, 0.042);
  } else {
    shape(c, '#c0dcd440', [
      [x + 0.12, y + h - 0.13],
      [x + w * 0.48, y + 0.15],
      [x + w * 0.8, y + 0.15],
      [x + w * 0.46, y + h - 0.13],
    ]);
    r(c, '#171e2966', x + w * 0.7, y + 0.14, w * 0.25, h - 0.23);
  }
  r(c, '#d9d5bc', x + w / 2 - 0.048, y, 0.08, h);
  r(c, '#e3d9b8', x - 0.13, y + h, w + 0.26, 0.09);
  r(c, '#4a423b88', x - 0.09, y + h + 0.09, w + 0.22, 0.13);
}

export function lettering(c, text, x, y, w, h, col) {
  c.save();
  c.translate(x, y);
  c.scale(w / (text.length * 32), h / 32);
  c.font = '900 32px "Noto Sans KR", "Malgun Gothic", sans-serif';
  c.textBaseline = 'middle';
  c.fillStyle = col;
  for (let i = 0; i < text.length; i++) c.fillText(text[i], i * 32, 17, 32);
  c.restore();
}

function brickwork(c, w, h, col) {
  for (let j = 0; j < h - 0.16; j += 0.19) {
    r(c, col, 0, j, w, 0.035);
    for (let i = (Math.round(j / 0.19) % 2) * 0.225; i < w; i += 0.45) r(c, col, i, j, 0.038, 0.18);
  }
}

function acUnit(c, x, y) {
  r(c, '#2b303473', x + 0.09, y + 0.09, 0.82, 0.58);
  r(c, '#cecab6', x, y, 0.82, 0.55);
  disk(c, charcoal, x + 0.31, y + 0.285, 0.222);
  disk(c, '#829090', x + 0.31, y + 0.285, 0.119);
  for (let i = 0; i < 5; i++) r(c, '#858574', x + 0.61, y + 0.105 + i * 0.08, 0.145, 0.035);
  r(c, '#b0aea0', x + 0.04, y + 0.57, 0.07, 0.28);
}

function door(c, x, y, w, h, col) {
  r(c, edge, x - 0.08, y - 0.1, w + 0.16, h + 0.1);
  r(c, col, x, y, w, h);
  r(c, '#172328', x + 0.04, y + 0.05, w - 0.08, h - 0.11);
  r(c, '#314343', x + 0.09, y + h - 0.44, w - 0.18, 0.41);
  r(c, '#e8dfca', x - 0.125, y + h - 0.075, w + 0.25, 0.075);
}

// B135. Merchandise occupies only the free bays. The shop entrance,
// the breakable window and the closed shutters each have their own opening.
function storefront(c, model, wall, rnd) {
  const {length, bays} = wall;
  r(c, '#414e4c', 0.12, 0.12, length - 0.24, 3.72);
  r(c, '#877b68', 0.18, 1.36, length - 0.36, 2.52);
  r(c, '#41443c', 0.22, 1.52, length - 0.44, 0.14);
  r(c, '#545547', 0.22, 3.41, length - 0.44, 0.37);
  r(c, '#e4d7bb', 0.24, 3.43, length - 0.48, 0.09);
  const tins = ['#9c6947', '#b7a46c', '#507165', '#a06346', '#56605c'];
  for (const {x, w} of bays) {
    r(c, '#172b32', x, 1.69, w, 1.75);
    r(c, '#294047', x + 0.04, 1.77, w - 0.08, 1.61);
    for (let k = 0; k < 3; k++) {
      const v = 2 + k * 0.46;
      for (let u = x + 0.08; u < x + w - 0.16; u += 0.16) {
        const ht = 0.14 + rnd() * 0.18;
        r(c, tins[Math.floor(rnd() * 5)], u, v + 0.31 - ht, 0.11, ht);
        r(c, '#fde6a961', u, v + 0.22, 0.11, 0.037);
      }
      r(c, '#afa887', x + 0.04, v + 0.32, w - 0.08, 0.044);
    }
    r(c, '#adc6b229', x + 0.04, 1.77, w - 0.08, 1.59);
    r(c, '#a6aba0', x + 0.01, 1.69, 0.046, 1.74);
    r(c, '#eee3a4', x + 0.09, 1.83, w - 0.18, 0.042);
    r(c, '#1b2838a8', x + 0.04, 1.77, w - 0.08, 0.13);
  }
  const poster = bays.find((b) => b.w > 0.9);
  if (poster) {
    const x = poster.x + 0.14;
    r(c, '#f4edc8', x, 2.26, 0.65, 0.78);
    r(c, '#cb4c38', x + 0.05, 2.31, 0.55, 0.18);
    r(c, '#cf9b3d', x + 0.15, 2.57, 0.36, 0.3);
  }
  fascia(c, model, length);
}
function fridges(c, h) {
  r(c, '#314345', 3.27, h - 1.96, 1.89, 1.93);
  for (const i of [0, 1]) {
    const x = 3.32 + i * 0.91,
      y = h - 1.91;
    r(c, i ? '#b34733' : '#365f79', x, y, 0.84, 1.83);
    r(c, '#233e4a', x + 0.046, y + 0.13, 0.75, 0.85);
    r(c, '#c9ccb0', x + 0.06, y + 0.052, 0.72, 0.062);
    for (let j = 0; j < 3; j++)
      for (let k = 0; k < 5; k++)
        r(c, (k + j) % 2 ? '#72b5ad' : '#ffdb86', x + 0.092 + k * 0.14, y + 0.19 + j * 0.26, 0.092, 0.18);
    r(c, '#101b25', x + 0.18, y + 1.47, 0.5, 0.17);
    r(c, '#d4e7df', x + 0.54, y + 1.08, 0.19, 0.14);
  }
}

// B109. Use the original lettering on the backlit storefront.
export function fascia(c, model, width) {
  const sign = model === 1 ? '#217b61' : model === 2 ? '#e8e4c8' : '#a34029';
  const ink = model === 2 ? '#254f46' : '#ffefcb';
  const stripe = model === 2 ? '#258871' : model === 1 ? '#ffab36' : '#dd8033';

  r(c, '#1b222b', 0.03, 0, width - 0.06, 1.34);
  r(c, sign, 0.05, 0.03, width - 0.1, 1.2);
  r(c, stripe, 0.05, 1.13, width - 0.1, 0.13);
  r(c, '#fffbddbb', 0.1, 0.07, width - 0.2, 0.055);
  const copy = model === 1 ? '한빛슈퍼' : model === 2 ? '우리약국' : '골목분식';
  const textW = Math.min(4.95, width - 1.9);
  const left = (width - textW + 0.94) / 2;
  lettering(c, copy, left, 0.05, textW, 1.01, ink);
  if (model === 2) {
    r(c, '#1a9074', left - 0.88, 0.4, 0.78, 0.27);
    r(c, '#1a9074', left - 0.63, 0.15, 0.28, 0.78);
  } else {
    disk(c, '#fec555', left - 0.6, 0.55, 0.383);
    r(c, '#fbf4d6', left - 0.94, 0.51, 0.61, 0.11);
    r(c, '#fbf4d6', left - 0.68, 0.26, 0.11, 0.61);
  }
}

function awning(c, w, d, model, side) {
  const base = model === 1 ? '#1c7662' : model === 2 ? '#1b7e6c' : '#9f3a26';
  const light = model === 1 ? '#e7bc53' : '#e8dbb8';
  const len = side ? d : w;
  const point = (u, over, z) => (side ? [w + over, d - u, z] : [u, d + over, z]);
  const cuts = 2 * Math.round(len / 1.02) + 1;
  for (let i = 0; i < cuts; i++) {
    const u = 0.04 + (i * (len - 0.08)) / cuts,
      v = u + (len - 0.08) / cuts + 0.015;
    const fill = i % 2 ? light : base;
    poly(c, fill, [point(u, 0, 2.72), point(v, 0, 2.72), point(v, 0.39, 2.63), point(u, 0.39, 2.63)]);
    poly(c, i % 2 ? '#c9aa6d' : base, [
      point(u, 0.39, 2.63),
      point(v, 0.39, 2.63),
      point(v, 0.39, 2.5),
      point(u, 0.39, 2.5),
    ]);
  }
  poly(c, null, [point(0.03, 0.39, 2.49), point(len - 0.03, 0.39, 2.49)], edge, 0.8);
  poly(c, null, [point(0.03, 0.39, 2.61), point(len - 0.03, 0.39, 2.61)], '#feeeae', 0.7);
}

function flatRoof(c, w, d, h, tone) {
  const cap = '#ded5bb';
  box(c, -0.09, -0.09, h, w + 0.18, d + 0.18, 0.13, '#c5bca5', '#847f77', cap);
  poly(c, tone % 2 ? '#667e72' : '#517775', [
    [0.12, 0.12, h + 0.14],
    [w - 0.12, 0.12, h + 0.14],
    [w - 0.12, d - 0.12, h + 0.14],
    [0.12, d - 0.12, h + 0.14],
  ]);
  box(c, 0.02, 0.02, h + 0.13, w - 0.04, 0.12, 0.23, '#a49b8a', '#655f55', cap);
  box(c, 0, 0.02, h + 0.13, 0.12, d - 0.04, 0.23, '#b1ab96', '#897f73', cap);
  rooftop(c, w, d, h);
  box(c, 0.02, d - 0.11, h + 0.13, w - 0.04, 0.12, 0.23, '#b2ad99', '#746d63', cap);
  box(c, w - 0.12, 0.02, h + 0.13, 0.12, d - 0.15, 0.23, '#9c8a7b', '#686462', cap);
}

export function rooftop(c, w, d, h) {
  const x = w * 0.17,
    y = d * 0.23;
  box(c, x, y, h + 0.14, 1.76, 1.54, 0.94, '#b5ae99', '#796f65', '#dfd3ba');
  box(c, x - 0.07, y - 0.07, h + 1.08, 1.9, 1.68, 0.085, '#a29784', '#615b53', '#d4cdb4');
  for (const px of [w - 1.45, w - 2.58]) {
    box(c, px, d - 2.23, h + 0.15, 0.85, 0.72, 0.52, '#c9c6b4', '#767c74', '#e5e2ca');
    const center = project(px + 0.42, d - 1.88, h + 0.68);
    disk(c, '#3c4b50', ...center, 7, 3.7);
    disk(c, '#919b95', ...center, 4, 2.2);
  }
  const tx = w * 0.68,
    ty = d * 0.21;
  const [u, v] = project(tx, ty, h + 0.18);
  if (w > 6) {
    r(c, '#17374077', u, v - 6, 25, 8);
    disk(c, '#183b4c', u, v, 15.5, 7);
    r(c, '#255976', u - 15, v - 21, 30, 21);
    r(c, '#458898', u - 14, v - 21, 12, 22);
    r(c, '#64a7b2', u - 12, v - 21, 3, 22);
    for (const a of [5, 13])
      shape(
        c,
        null,
        [
          [u - 15, v - a],
          [u, v - a + 5],
          [u + 15, v - a],
        ],
        '#183d4f',
        1.1
      );
    disk(c, '#39728b', u, v - 21, 15.5, 7.1);
    disk(c, '#648fa4', u - 1, v - 22, 13, 6);
    disk(c, '#234958', u, v - 24, 5, 2);
  }
}

function pitchedRoof(c, w, d, h, tone) {
  const tones = [
    ['#b75c36', '#63372b', '#dc8452'],
    ['#4d7076', '#34444e', '#789192'],
    ['#8a4b3b', '#522f29', '#be7255'],
    ['#6d7460', '#383f40', '#9d9d75'],
  ][tone % 4];
  const [sun, shade, lip] = tones;
  const x0 = -0.33,
    x1 = w + 0.33,
    y0 = -0.34,
    y1 = d + 0.34,
    mid = d * 0.5;
  const ridge = h + 1.9;
  poly(
    c,
    '#c0a682',
    [
      [w, 0, h],
      [w, mid, ridge],
      [w, d, h],
    ],
    edge
  );
  poly(
    c,
    shade,
    [
      [x0, y0, h],
      [x1, y0, h],
      [x1, mid, ridge],
      [x0, mid, ridge],
    ],
    edge
  );
  poly(
    c,
    sun,
    [
      [x0, y1, h],
      [x0, mid, ridge],
      [x1, mid, ridge],
      [x1, y1, h],
    ],
    edge
  );
  for (let x = x0; x < x1; x += 0.25) {
    poly(
      c,
      null,
      [
        [x, mid, ridge],
        [x, y1, h],
      ],
      '#552f2e87',
      1.5
    );
    poly(
      c,
      null,
      [
        [x + 0.06, mid, ridge],
        [x + 0.06, y1, h],
      ],
      lip,
      0.75
    );
  }
  for (let i = 0; i < 10; i++) {
    const y = mid + ((y1 - mid) * i) / 10,
      z = ridge - (1.9 * i) / 10;
    poly(
      c,
      null,
      [
        [x0, y, z],
        [x1, y, z],
      ],
      '#261d265c',
      0.85
    );
    poly(
      c,
      null,
      [
        [x0, d - y, z],
        [x1, d - y, z],
      ],
      '#1d242e88',
      0.7
    );
  }
  poly(
    c,
    null,
    [
      [x0, y1, h],
      [x1, y1, h],
      [x1, mid, ridge],
      [x1, y0, h],
    ],
    '#392c29',
    3
  );
  poly(
    c,
    null,
    [
      [x0, y1, h],
      [x1, y1, h],
      [x1, mid, ridge],
      [x1, y0, h],
    ],
    lip,
    1.1
  );
  poly(
    c,
    null,
    [
      [x0, mid, ridge],
      [x1, mid, ridge],
    ],
    lip,
    3
  );
  chimney(c, mid, ridge);
}
export function chimney(c, mid, ridge) {
  box(c, 1.2, mid + 0.19, ridge - 0.68, 0.63, 0.63, 1.18, '#b57551', '#7d4b39', '#e0b98b');
  box(c, 1.13, mid + 0.12, ridge + 0.5, 0.77, 0.77, 0.12, '#c7c1a0', '#79736a', '#91887c');
}

// The front pier keeps the projecting cross clear of the side sign.
export function signCross(c, w, d) {
  const [x, y] = project(w, d, 3.49);
  r(c, '#242f35', x - 17, y - 1, 17, 4);
  r(c, '#1a2b2c', x - 27, y - 11, 23, 23);
  r(c, '#d2e5bf', x - 25, y - 9, 19, 19);
  r(c, '#138970', x - 18, y - 7, 5, 15);
  r(c, '#138970', x - 23, y - 2, 15, 5);
}

// B135. Both faces share the server's one floor plan. Lighting uses
// the very same bays in lighting.js, including the wall with no entrance.
export function building(c, l) {
  const {model: m, w, d, tone} = l;
  const h = buildingHeight(m);
  const rnd = random(l.id);
  const brick = m === 3 || (m === 4 && tone % 2);
  const light = brick ? '#b87452' : m === 6 ? '#92a4a1' : stucco;
  const dark = brick ? '#85513e' : m === 6 ? '#566468' : '#958e7b';
  box(c, 0, 0, 0, w, d, h, light, dark, '#898375');
  for (const wall of l.faces) {
    const {side, length, retail, gate, paneAt} = wall;
    face(c, side, side ? w : 0, d, h, () => {
      if (brick) brickwork(c, length, h, '#522d2880');
      for (let i = 0; i < length * 2; i++) r(c, '#3d302515', rnd() * (length - 0.19), 0, 0.19, rnd() * h);
      r(c, '#433f3788', 0, 0, length, 0.18);
      r(c, '#414843', 0, h - 0.35, length, 0.35);
      if (retail) {
        c.save();
        c.translate(0, h - 3.95);
        storefront(c, m, wall, rnd);
        c.restore();
      } else if (m === 6) {
        const shutter = (a, b) => {
          if (b - a < 0.36) return;
          r(c, '#2d4146', a, h - 2.54, b - a, 2.51);
          r(c, '#768782', a + 0.05, h - 2.48, b - a - 0.1, 2.38);
          for (let z = 0.14; z < 2.46; z += 0.17) r(c, '#27333794', a + 0.06, h - z, b - a - 0.12, 0.055);
        };
        if (!side) {
          shutter(0.31, gate - 0.85);
          shutter(gate + 0.85, length - 0.31);
        } else {
          for (let x = 0.37; x < length - 0.28; x += 0.26) r(c, '#27333740', x, 0.44, 0.052, h - 0.8);
          r(c, '#697878', 0.24, h - 2.49, length - 0.48, 0.13);
        }
        r(c, '#bec4a4', 0.18, 0.25, length - 0.36, 0.13);
      } else if (h > 5) {
        r(c, '#65564788', 0, h - 3.09, length, 0.17);
        r(c, '#cfb895', 0, h - 3.19, length, 0.14);
      }
      if (side && m === 1) {
        r(c, '#19745d', 0, 0.06, length, 0.64);
        r(c, '#e9af40', 0, 0.7, length, 0.15);
        r(c, '#eae3c6', 0, 0.88, length, 0.08);
        fridges(c, h);
      }
      for (const p of wall.windows) windowPane(c, p.x, p.y, p.w, p.h, p.key + tone);
      if (wall.unit) acUnit(c, 0.46, h - 3.12);
      if (wall.entry) {
        const width = doorWidth(m) + 0.02,
          height = doorHeight(m);
        door(
          c,
          gate - width / 2,
          h - height - 0.01,
          width,
          height,
          retail ? '#adae99' : m === 6 ? '#a8bcb8' : '#6c644b'
        );
      }
      if (paneAt !== null) {
        // The exterior recess is part of the baked wall. Only the glass,
        // reflections, cracks and sill are repainted when its state changes.
        const a = paneAt - glassWidth / 2;
        r(c, '#393931', a - 0.06, h - glassTop - 0.1, glassWidth + 0.12, 1.69);
        r(c, retail ? '#e1d9bb' : '#ad9981', a - 0.033, h - glassTop - 0.07, glassWidth + 0.066, 1.59);
        r(c, '#181e2482', a - 0.01, h - glassTop + 1.5, glassWidth + 0.09, 0.19);
      }
      if (!side && (m === 6 || m === 7)) {
        const width = Math.min(5.46, length - 0.34);
        const y = m === 6 ? 0.09 : h - 3.45;
        r(c, '#152228', 0.14, y - 0.06, width, 0.94);
        r(c, m === 6 ? '#893e2c' : '#2e5b79', 0.18, y, width - 0.08, 0.82);
        r(c, '#efdba4', 0.24, y + 0.74, width - 0.21, 0.052);
        lettering(
          c,
          m === 6 ? '한빛카센터' : '한빛동 주민센터',
          0.33,
          y + 0.06,
          width - 0.38,
          0.64,
          '#fbeabf'
        );
      }
      if (wall.mailbox) {
        r(c, '#243139', 2.09, h - 2.26, 0.78, 0.53);
        r(c, '#2e5e78', 2.13, h - 2.22, 0.7, 0.43);
        lettering(c, String(10 + (l.id % 87)), 2.2, h - 2.2, 0.57, 0.34, '#f1e9c8');
        r(c, '#634c41', 2.11, h - 1.56, 0.41, 0.47);
        r(c, '#b8ab90', 2.14, h - 1.55, 0.31, 0.43);
        r(c, '#3b4c4c', 2.19, h - 1.5, 0.22, 0.14);
        r(c, '#853d32', 2.1, h - 1.08, 0.7, 0.5);
        r(c, '#d97848', 2.08, h - 1.12, 0.74, 0.11);
        r(c, '#382e29', 2.19, h - 1, 0.52, 0.06);
      }
      for (const x of [0.08, length - 0.22]) {
        r(c, '#2f333d80', x + 0.07, 0.2, 0.13, h - 0.2);
        r(c, '#b6b5a6', x, 0.16, 0.085, h - 0.16);
        for (let y = 0.45; y < h; y += 1.68) r(c, '#565953', x - 0.03, y, 0.14, 0.095);
      }
    });
  }
  if (m === 3) pitchedRoof(c, w, d, h, tone);
  else flatRoof(c, w, d, h, tone);
  if (shop(m)) awning(c, w, d, m, l.side);
  if (m === 2) signCross(c, w, d);
}
