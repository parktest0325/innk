// B109, B110. Draw light and snow on the same geometry used for daytime art.
import {face, disk, poly, project, rectangle as rect, surface, random} from './projection.js';
import {buildingHeight, fascia, rooftop, chimney, signCross} from './buildings.js';

function light(c, x, y, w, h, core, rim, amount) {
  if (amount < 0.006) return;
  c.save();
  c.translate(x, y);
  c.scale(w, h);
  const g = c.createRadialGradient(0, 0, 0.02, 0, 0, 1);
  g.addColorStop(0, core);
  g.addColorStop(0.51, rim);
  g.addColorStop(1, '#ffad5200');
  c.globalAlpha *= amount;
  rect(c, g, -1, -1, 2, 2);
  c.restore();
}
function pane(c, x, y, w, h, cool, shade) {
  const colour = cool ? '#c8f9ec' : '#ffdb89';
  rect(c, cool ? '#81c3c6' : '#d18a4b', x + 0.07, y + 0.14, w - 0.14, h - 0.24);
  rect(c, colour, x + 0.08, y + 0.18, w - 0.18, h * 0.53);
  if (shade) {
    for (let k = 0.25; k < h - 0.14; k += 0.14) rect(c, '#58453090', x + 0.08, y + k, w - 0.19, 0.044);
  } else rect(c, '#56452d80', x + w * 0.63, y + 0.15, w * 0.27, h - 0.27);
  rect(c, '#383837', x + w * 0.5 - 0.042, y, 0.084, h);
  rect(c, '#fff1bf', x + 0.1, y + h - 0.12, w - 0.22, 0.038);
}
// B135. Reuse the openings cut into each facing wall. A night texture
// can only light those panes; the destructible one has its own live layer.
function windows(c, l) {
  const {model: m, w, d} = l;
  for (const {side, length, h, retail, bays, windows} of l.faces) {
    face(c, side, side ? w : 0, d, h, () => {
      if (retail) {
        const lift = h - 3.95;
        c.save();
        c.translate(0, lift);
        fascia(c, m, length);
        c.restore();
        rect(c, '#ffeca58c', 0.18, lift + 1.1, length - 0.36, 0.095);
        for (const {x, w} of bays) {
          rect(c, m === 2 ? '#b1fbe563' : '#ffb84d58', x + 0.05, lift + 1.99, w - 0.1, 1.38);
          rect(c, '#fff6c9', x + 0.07, lift + 2.02, w - 0.14, 0.07);
          rect(c, '#ffe39f7a', x + 0.1, lift + 3.16, (w - 0.18) * 0.57, 0.13);
        }
      }
      for (const p of windows) {
        if (!retail && (p.key < 5 || (m === 7 && !p.upper))) continue;
        pane(c, p.x, p.y, p.w, p.h, retail || p.key === 6, retail || p.key % 3 === 0);
      }
    });
  }
}

export function lamp(l) {
  const dir = [
    [-1, 0],
    [0, 1],
    [1, 0],
    [0, -1],
  ][l.tone % 4];
  return project(l.x + 0.12 + dir[0] * 1.28, l.y + 0.12 + dir[1] * 1.28);
}
function tintedSprite(l) {
  const c = surface(l.width, l.height);
  c.drawImage(l.img, 0, 0);
  c.globalCompositeOperation = 'source-atop';
  rect(c, '#051038b8', 0, 0, l.width, l.height);
  c.globalCompositeOperation = 'source-over';
  c.translate(l.left, l.top);
  if (l.model <= 7) windows(c, l);
  if (l.model === 2) signCross(c, l.w, l.d);
  return c.canvas;
}

// Snow stays on upward-facing surfaces. A sprite is generated on demand.
function frostedSprite(l) {
  const c = surface(l.width, l.height);
  c.translate(l.left, l.top);
  const {w, d, model: m} = l;
  const rng = random(l.id);
  if (m <= 7) {
    const h = buildingHeight(m);
    if (m === 3) {
      const mid = d * 0.5;
      poly(c, '#d6e6f6', [
        [-0.34, -0.33, h],
        [w + 0.34, -0.33, h],
        [w + 0.34, mid, h + 1.96],
        [-0.34, mid, h + 1.96],
      ]);
      poly(c, '#f4fbff', [
        [-0.34, d + 0.33, h],
        [w + 0.34, d + 0.33, h],
        [w + 0.34, mid, h + 1.96],
        [-0.34, mid, h + 1.96],
      ]);
      chimney(c, mid, h + 1.9);
      for (let j = 0; j < 60; j++) {
        const x = rng() * w,
          y = mid + (mid + 0.3) * rng();
        const z = h + (1.94 * (d + 0.33 - y)) / (mid + 0.33);
        disk(c, '#a0c0d560', ...project(x, y, z), 1 + rng() * 5, 0.7 + rng() * 0.9);
      }
    } else {
      poly(c, '#eef6ff', [
        [0, 0, h + 0.2],
        [w, 0, h + 0.2],
        [w, d, h + 0.2],
        [0, d, h + 0.2],
      ]);
      for (let j = 0; j < 30; j++)
        disk(c, '#bfd3e793', ...project(rng() * w, rng() * d, h + 0.23), rng() * 6 + 0.5, 1.5);
      rooftop(c, w, d, h);
      const x = w * 0.17,
        y = d * 0.23;
      poly(c, '#fcfdff', [
        [x, y, h + 1.25],
        [x + 1.8, y, h + 1.25],
        [x + 1.8, y + 1.57, h + 1.25],
        [x, y + 1.57, h + 1.25],
      ]);
      for (const px of [w - 1.45, w - 2.58])
        disk(c, '#f0f5ff', ...project(px + 0.42, d - 1.88, h + 0.73), 8, 4.12);
      if (w > 6) {
        const [u, v] = project(w * 0.68, d * 0.21, h + 0.18);
        disk(c, '#e0f0fd', u, v - 22, 15.25, 6.73);
        disk(c, '#f8feff', u - 1.1, v - 23, 13.4, 5.91);
      }
    }
    if (m === 1 || m === 2 || m === 5) {
      const edge = m === 2 ? d : w;
      const p = (u, a, z) => (m === 2 ? [w + a, d - u, z] : [u, d + a, z]);
      poly(c, '#f4f8ff', [p(0, 0, 2.66), p(edge, 0, 2.66), p(edge, 0.66, 2.44), p(0, 0.66, 2.44)]);
    }
  } else if (m === 10 || m === 11 || m === 23) {
    // Find leaf edges once. Leave gaps between individual clumps of snow.
    const img = l.img.getContext('2d').getImageData(0, 0, l.width, l.height).data;
    for (let x = 1; x < l.width; x += 3) {
      for (let y = 2; y < l.height - 10; y += 2) {
        if (img[(y * l.width + x) * 4 + 3] < 150) continue;
        if (rng() > 0.08) disk(c, '#f5fcff', x - l.left, y - l.top, 1.6 + 3 * rng(), 1 + rng() * 1.86);
        break;
      }
    }
    c.save();
    c.setTransform(1, 0, 0, 1, 0, 0);
    c.globalCompositeOperation = 'source-atop';
    for (let i = 0; i < 6; i++) disk(c, '#d7e7fc', rng() * l.width, rng() * l.height, 6, 2);
    c.restore();
  }
  return c.canvas;
}
function gleam(c, u, v, level) {
  if (level < 0.03) return;
  c.save();
  c.globalAlpha *= level * 0.52;
  for (let i = -4; i < 16; i++) {
    const dx = Math.sin(i * 8) * 7;
    rect(c, '#ffd295', u + dx - 4, v + i * 2.4, Math.sin(i * 38) * 3 + 9, 0.8);
  }
  c.restore();
}

export function nightGround(c, objects, n, view) {
  if (!n.night && !n.lights) return;
  const {x, y, w, h} = view;
  c.save();
  c.globalAlpha = 0.71 * n.night;
  rect(c, '#081731', x, y, w, h);
  c.globalAlpha = 1;
  if (n.lights)
    for (const l of objects) {
      const street = l.model === 15;
      if (!street && l.model !== 1 && l.model !== 2 && l.model !== 5) continue;
      const [u, v] = street ? lamp(l) : project(l.gate.x, l.gate.y);
      if (u < x - 118 || u > x + w + 118 || v < y - 65 || v > y + h + 65) continue;
      if (street) light(c, u, v, 113, 56, '#ffe69ae8', '#ffad5978', n.lights * 0.84);
      else
        light(
          c,
          u,
          v,
          88,
          36,
          l.model === 2 ? '#80fffab0' : '#ffcd93e0',
          l.model === 2 ? '#7ef4ff54' : '#ffa46666',
          n.lights * 0.87
        );
      gleam(c, u, v, n.wet * n.lights);
    }
  c.restore();
}

export function drawObject(c, l, n) {
  const alpha = c.globalAlpha;
  const shade = Math.max(n.night, n.lights * 0.67);
  // Keep the combined opacity of a cutaway constant during twilight.
  if (shade < 0.998) {
    if (alpha < 1) c.globalAlpha = (alpha * (1 - shade)) / (1 - alpha * shade);
    c.drawImage(l.img, l.u, l.v);
  }
  if (shade > 0.002) {
    l.dusk ??= tintedSprite(l);
    c.globalAlpha = alpha * shade;
    c.drawImage(l.dusk, l.u, l.v);
  }
  if (n.cover > 0.012 && (l.model <= 7 || l.model === 10 || l.model === 11 || l.model === 23)) {
    l.frost ??= frostedSprite(l);
    c.globalAlpha = alpha * Math.sqrt(n.cover) * (1 - n.night * 0.68);
    c.drawImage(l.frost, l.u, l.v);
  }
  c.globalAlpha = alpha;
  if (l.model === 15 && n.lights > 0.005) {
    const [u, v] = lamp(l);
    const top = v - 4.95 * 19.6;
    light(c, u, top, 57, 54, '#fffaafef', '#fbb94752', n.lights);
    c.globalAlpha = alpha * n.lights;
    disk(c, '#fff4c3', u, top, 6, 2.7);
    rect(c, '#fffdf1', u - 4, top - 0.8, 8, 1.5);
  }
  c.globalAlpha = alpha;
}

export function wash(c, n, view) {
  const {x, y, w, h} = view;
  c.save();
  if (n.grey > 0.005) {
    c.globalAlpha = n.grey * 0.31;
    rect(c, '#1a344c', x, y, w, h);
  }
  if (n.amber > 0.005) {
    const dawn = n.hour < 12;
    const gradient = c.createLinearGradient(x + (dawn ? 0 : w), y, x + (dawn ? w : 0), y + h * 0.67);
    gradient.addColorStop(0, '#ffbc64');
    gradient.addColorStop(0.56, '#f3795044');
    gradient.addColorStop(1, '#8c54852b');
    c.globalAlpha = n.amber * (1 - 0.63 * n.grey) * 0.56;
    rect(c, gradient, x, y, w, h);
  }
  if (n.night > 0.001) {
    const radius = Math.hypot(w, h) * 0.57;
    const glow = c.createRadialGradient(x + w * 0.5, y + h * 0.56, 0, x + w * 0.5, y + h * 0.56, radius);
    glow.addColorStop(0, '#0a153215');
    glow.addColorStop(0.62, '#08214932');
    glow.addColorStop(1, '#050922ae');
    c.globalAlpha = n.night;
    rect(c, glow, x, y, w, h);
  }
  c.restore();
}
