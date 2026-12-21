// B125. A facade shares one mutable pane with its cutaway. Damage doesn't
// invalidate the cached shop, furniture, lighting or terrain textures.
import {face, project, shape, rectangle as rect, clamp} from '../projection.js';
import {glassTop} from '../facade.js';

export function paneOf(r) {
  const side = !!(r.sill & 128);
  const offset = (r.sill & 127) / 10;
  const x = r.x + (side ? r.w : offset),
    y = r.y + (side ? offset : r.d);
  const [u, v] = project(x, y);
  return {x, y, u, v, side, strength: r.glass, hit: -Infinity, threat: -Infinity};
}
export function updatePane(r, row, initial, now, me, cue, notice) {
  const pane = r.pane;
  const damaged = row.glass < pane.strength;
  pane.strength = r.glass = row.glass;
  if (initial || !damaged) {
    pane.hit = pane.threat = -Infinity;
    return;
  }
  pane.hit = now;
  pane.threat = now + (row.glass ? 1320 : 860);
  const inside = me.room === r.id;
  // B143. The facade is audible from both sides. A listener in a
  // different room hears the same contact through their own walls.
  cue(row.glass ? 'glass' : 'shatter', {x: pane.x, y: pane.y, room: inside ? r.id : 0}, inside);
  if (inside) {
    if (row.glass) notice('창문에 금이 갔어요 · ' + row.glass + '/3');
    else notice('창문이 깨졌어요 · B로 통과할 수 있어요', '창문이 깨졌어요 · 가까이서 창 넘기');
  }
}

// Coordinates in glass metres. Cracks follow the blow rather than the
// camera, and a broken pane has a genuinely empty centre in a cutaway.
function fracture(c, strength) {
  const lines = [
    [
      [-0.17, 0.7],
      [-0.28, 0.53],
      [-0.23, 0.38],
      [-0.54, 0.04],
    ],
    [
      [-0.17, 0.7],
      [-0.52, 0.83],
      [-0.59, 0.77],
      [-0.93, 0.98],
    ],
    [
      [-0.17, 0.7],
      [0.13, 0.71],
      [0.46, 0.46],
      [0.85, 0.32],
    ],
    [
      [-0.17, 0.7],
      [0.03, 0.95],
      [0.01, 1.21],
      [0.23, 1.44],
    ],
    [
      [0.13, 0.71],
      [0.32, 0.93],
      [0.57, 1.08],
      [0.8, 1.07],
    ],
    [
      [0.45, 0.46],
      [0.47, 0.17],
      [0.64, 0.06],
    ],
    [
      [-0.17, 0.7],
      [-0.32, 0.92],
      [-0.46, 0.99],
      [-0.62, 1.41],
    ],
    [
      [-0.28, 0.53],
      [-0.47, 0.5],
      [-0.78, 0.22],
    ],
    [
      [-0.32, 0.92],
      [0.03, 0.95],
      [0.13, 0.71],
      [-0.06, 0.45],
      [-0.28, 0.53],
    ],
  ];
  c.beginPath();
  for (let i = 0; i < (strength === 2 ? 4 : lines.length); i++) {
    const line = lines[i];
    c.moveTo(...line[0]);
    for (let k = 1; k < line.length; k++) c.lineTo(...line[k]);
  }
  c.strokeStyle = '#172635';
  c.lineWidth = 0.102;
  c.stroke();
  c.strokeStyle = '#e1fbfa';
  c.lineWidth = 0.045;
  c.stroke();
}
const broken = [
  [
    [-0.9, 0.06],
    [-0.38, 0.06],
    [-0.51, 0.23],
    [-0.72, 0.13],
    [-0.92, 0.53],
  ],
  [
    [0.9, 0.06],
    [0.31, 0.06],
    [0.58, 0.43],
    [0.67, 0.2],
    [0.92, 0.42],
  ],
  [
    [-0.92, 1.01],
    [-0.67, 1.37],
    [-0.41, 1.19],
    [-0.26, 1.4],
    [-0.92, 1.4],
  ],
  [
    [0.93, 0.91],
    [0.92, 1.4],
    [0.31, 1.4],
    [0.48, 1.15],
    [0.58, 1.3],
  ],
];
export function paintWindow(c, r, sky, t, cutaway, reduced) {
  const p = r.pane;
  if (!p) return;
  const {x, y, u, v, side, strength} = p;
  const age = t - p.hit;
  const danger = t < p.threat;
  const jiggle = !reduced && age >= 0 && age < 200 ? 0.077 * Math.sin(age * 0.097) * (1 - age / 200) : 0;
  face(c, side, x, y, glassTop, () => {
    const alpha = c.globalAlpha;
    const border = danger ? '#ffb169' : cutaway > 0.5 ? '#8baeb1' : '#36484b';
    if (cutaway < 1) {
      c.globalAlpha = alpha * (1 - cutaway);
      rect(c, '#19292f', -1, -0.04, 2, 1.58);
      c.globalAlpha = alpha;
    }
    c.translate(jiggle, 0);
    if (strength) {
      c.globalAlpha = alpha * (1 - 0.63 * cutaway);
      rect(c, '#365462', -0.94, 0.03, 1.88, 1.4);
      if (sky.lights > 0) {
        const alpha = c.globalAlpha;
        c.globalAlpha *= sky.lights;
        rect(c, r.model === 2 ? '#8bb2b3' : '#bd8c55', -0.94, 0.03, 1.88, 1.4);
        rect(c, r.model === 2 ? '#d4ffef' : '#ffe0a0', -0.86, 0.17, 1.72, 0.67);
        c.globalAlpha = alpha;
      }
      rect(c, '#192d385a', -0.94, 0.03, 1.88, 0.22);
      shape(c, '#a8ddd852', [
        [-0.91, 0.03],
        [0.34, 0.03],
        [-0.47, 1.43],
        [-0.91, 1.43],
      ]);
      shape(c, '#d8ffea45', [
        [0.54, 0.03],
        [0.74, 0.03],
        [-0.07, 1.43],
        [-0.27, 1.43],
      ]);
      rect(c, '#25343a', -0.05, 0.02, 0.09, 1.38);
      rect(c, '#a5b3a2', -0.015, 0.05, 0.045, 1.3);
      rect(c, '#2f383c', -0.94, 0.05, 1.88, 0.07);
      rect(c, '#aabcd1', -0.91, 1.29, 1.82, 0.034);
      c.globalAlpha = alpha;
      if (strength < 3) fracture(c, strength);
    } else {
      if (cutaway < 1) {
        c.globalAlpha = alpha * (1 - cutaway);
        rect(c, '#101b22', -0.94, 0.03, 1.88, 1.4);
        c.globalAlpha = alpha;
      }
      for (const q of broken) shape(c, '#64999c', q, '#baebeb', 0.037);
    }
    c.globalAlpha = alpha * (danger ? 1 : 1 - 0.28 * cutaway);
    for (const x of [-1, 0.91]) rect(c, border, x, 0, 0.09, 1.45);
    rect(c, border, -1, -0.025, 2, 0.105);
    rect(c, '#172e35', -1.05, 1.39, 2.1, 0.18);
    rect(c, danger ? '#ffbb6b' : '#a0b1a7', -1.06, 1.38, 2.12, 0.1);
  });
  if (!strength) {
    const amount = reduced ? 1 : clamp(age / 460, 0, 1);
    for (let i = 0; i < 11; i++) {
      const a = i * 19.63,
        spread = i % 2 === 0 ? 0.86 : -0.62;
      const dx = Math.sin(a) * 0.86,
        dy = spread * ((i % 3) + 1) * 0.35;
      const [px, py] = project(
        x + amount * (side ? dy : dx),
        y + amount * (side ? dx : dy),
        (1 - amount * amount) * (1.63 + (i % 3) * 0.09)
      );
      shape(
        c,
        i % 3 ? '#b4f2e9' : '#70bbc7',
        [
          [px - 2, py],
          [px, py - 1.7],
          [px + 1.6, py + 0.88],
        ],
        '#133643',
        0.45
      );
    }
  }
  if (danger) {
    const base = v - 52 - (reduced ? 0 : Math.sin(t * 0.018) * 1.4);
    rect(c, '#0f1e27', u - 12, base - 1, 24, 6);
    for (let i = 0; i < 3; i++)
      rect(c, i < strength ? '#ffaf59' : '#7b4031', u - 10 + 7 * i, base + 1, 6, 2.65);
  }
}
