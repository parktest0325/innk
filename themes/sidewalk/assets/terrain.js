// B102. The ground, road paint and projected shadows are static per visit.
import {prop} from './props.js';
import {UNIT, ground, disk, shape, rectangle as rect, surface, random, project} from './projection.js';

const paint = '#e6e2c9',
  faded = '#e8e5cfb0',
  asphalt = '#65696a';

function paving(c, w, d, tile, gap) {
  for (let x = 0; x < w; x += tile) rect(c, '#43474744', x, 0, gap, d);
  for (let y = 0; y < d; y += tile) rect(c, '#43474744', 0, y, w, gap);
}

function plot(c, lot, rnd) {
  const {x, y, w, d, model, tone} = lot;
  c.save();
  c.translate(x, y);
  if (model === 20) {
    rect(c, '#969687', 0, 0, w, d);
    paving(c, w, d, 1.8, 0.052);
    // Painted parking bays, worn away from the entrance.
    for (let u = 1; u + 2 < w; u += 2.5) rect(c, '#d1cdb1bb', u, d - 5.1, 0.083, 4.85);
  } else {
    rect(c, ['#7e8848', '#899252', '#b89d71'][tone] ?? '#8d9850', 0, 0, w, d);
    for (let i = 0; i < w * d * 1.7; ++i) {
      const dx = rnd() * w,
        dy = rnd() * d,
        r = 0.07 + rnd() * 0.5;
      disk(c, rnd() > 0.5 ? '#475b351e' : '#e7c56a20', dx, dy, r, r * 0.64);
    }
    for (let i = 0; i < w * d * 4; i++) {
      const dx = rnd() * w,
        dy = rnd() * d;
      rect(c, rnd() < 0.45 ? '#ddce7269' : '#45592e66', dx, dy, 0.06 + rnd() * 0.18, 0.07);
    }
  }
  c.restore();
}

function walkways(c, length, rnd) {
  rect(c, '#aeab98', -length, -5.6, 2 * length, 11.2);
  for (const edge of [-5.6, 3.6]) {
    c.save();
    c.translate(-length, edge);
    for (let x = 0; x < 2 * length; x += 0.66) {
      for (let j = 0; j < 3; j++) {
        const y = j * 0.67;
        rect(c, rnd() > 0.53 ? '#64696420' : '#fff7dc22', x, y, 0.66, 0.67);
      }
    }
    paving(c, 2 * length, 2, 0.66, 0.038);
    const lip = edge > 0 ? 0 : 1.78;
    rect(c, '#d3cdb3', 0, lip, 2 * length, 0.2);
    rect(c, '#505349a8', 0, lip + 0.18, 2 * length, 0.063);
    for (let i = 0; i < 2 * length; i += 1.08) rect(c, '#4a4d4799', i, lip, 0.05, 0.22);
    rect(c, '#51493243', 0, edge > 0 ? 1.85 : 0, 2 * length, 0.14);
    c.restore();
  }
}

function asphaltStrip(c, length) {
  rect(c, asphalt, -length, -3.6, 2 * length, 7.2);
  for (const y of [-3.6, 3.18]) {
    rect(c, '#222c374e', -length, y, length * 2, 0.42);
    rect(c, '#1b252844', -length, y + 0.04, length * 2, 0.08);
  }
  for (const y of [-2.72, -1.08, 0.78, 2.42]) rect(c, '#2930331a', -length, y, 2 * length, 0.34);
}

function crossing(c, at) {
  c.save();
  c.translate(at, 0);
  for (let side = 0; side < 2; side++) {
    c.rotate(Math.PI);
    // Zebra stripes, a stop line and tactile paving at the curb.
    for (let i = 0; i < 10; i++) rect(c, paint, 4.06, -3.43 + i * 0.706, 1.86, 0.405);
    rect(c, paint, 6.55, -3.07, 0.22, 3.05);
    for (const y of [-4.06, 3.63]) {
      rect(c, '#d1a043', 4.08, y, 1.84, 0.42);
      for (let j = 0; j < 8; j++) rect(c, '#f6d278', 4.14 + j * 0.22, y + 0.08, 0.08, 0.23);
    }
    rect(c, '#dba542', 6.44, -0.11, 7.62, 0.18);
    for (let x = 6.5; x < 14; x += 1.68) {
      rect(c, '#e7b444', x, 2.99, 1.03, 0.105);
      rect(c, '#e7b444', x, -3.09, 1.03, 0.105);
    }
    // Recessed storm drain.
    rect(c, '#2b353a', 7.83, 3.13, 0.81, 0.33);
    for (let j = 0; j < 6; j++) rect(c, '#788180', 7.87 + 0.13 * j, 3.15, 0.05, 0.28);
  }
  c.restore();
}

function road(c, lot, stage, axes, rnd) {
  const {x, y, w, d, model} = lot;
  c.save();
  c.translate(x + w / 2, y + d / 2);
  if (model === 32) c.transform(0, 1, 1, 0, 0, 0);
  const extent = Math.max(w, d) / 2;
  if (stage === 0) walkways(c, extent, rnd);
  if (stage === 1) asphaltStrip(c, extent);
  if (stage === 2) {
    // Repaint the intersection so gutters never cross the through road.
    for (const at of axes) rect(c, asphalt, at - 3.68, -3.61, 7.36, 7.22);
    for (const at of axes) crossing(c, at);
    for (const side of [1, -1]) {
      const start = 14 + Math.max(...axes.map((a) => a * side));
      c.save();
      c.scale(side, side);
      rect(c, '#dba542', start, -0.11, extent - start, 0.18);
      for (let x = start; x < extent; x += 1.68) {
        for (const y of [-3.09, 2.99]) rect(c, '#e7b444', x, y, 1.03, 0.105);
      }
      c.restore();
    }
    for (const at of axes) {
      const dx = at + 10.4,
        dy = -1.65;
      shape(c, faded, [
        [dx - 1, dy],
        [dx - 0.14, dy - 0.46],
        [dx - 0.27, dy - 0.12],
        [dx + 1.2, dy - 0.12],
        [dx + 1.2, dy + 0.12],
        [dx - 0.27, dy + 0.12],
        [dx - 0.14, dy + 0.46],
      ]);
      // Faded speed markings for the residential lanes.
      c.save();
      c.translate(at - 13.4, 1.46);
      c.rotate(Math.PI / 2);
      if (model === 32) c.scale(-1, 1);
      c.scale(0.036, 0.057);
      c.font = 'bold 40px Arial, sans-serif';
      c.textAlign = 'center';
      c.textBaseline = 'middle';
      c.fillStyle = '#f2ecd394';
      c.fillText('30', 0, 1);
      c.strokeStyle = '#f2ecd394';
      c.lineWidth = 3.5;
      c.beginPath();
      c.ellipse(0, 0, 31, 25, 0, 0, Math.PI * 2);
      c.stroke();
      c.restore();
      disk(c, '#333d42', at - 8.7, 1.15, 0.43);
      disk(c, '#555958', at - 8.7, 1.15, 0.355);
      for (const y of [-0.15, 0, 0.15]) rect(c, '#343938', at - 8.94, 1.13 + y, 0.48, 0.05);
    }
  }
  if (stage === 3) {
    for (let j = 0; j < 138; j++) {
      let dx = rnd() * extent * 2 - extent,
        dy = rnd() * 6.6 - 3.3;
      const points = [[dx, dy]];
      for (let i = 0; i < 5; i++) {
        dx += 0.15 + rnd() * 0.38;
        dy += (rnd() - 0.5) * 0.6;
        points.push([dx, dy]);
      }
      shape(c, null, points, '#28333958', 0.035);
    }
    for (let i = 0; i < extent * 42; i++) {
      const dx = rnd() * extent * 2 - extent,
        dy = rnd() * 7.1 - 3.55;
      rect(c, rnd() > 0.5 ? '#443c3770' : '#a1a29150', dx, dy, 0.08 + rnd() * 0.23, 0.03 + rnd() * 0.05);
    }
    for (let i = 0; i < 135; i++) {
      const dx = (rnd() - 0.5) * extent * 2,
        dy = (rnd() > 0.5 ? 1 : -1) * (3.53 - rnd() * 0.74);
      rect(c, i % 2 ? '#a9883d' : '#dec280', dx, dy, 0.12, 0.08);
    }
    for (let i = 0; i < 35; i++) {
      const x = (rnd() - 0.5) * extent * 2,
        y = (rnd() - 0.5) * 6;
      rect(c, '#42484a', x + 0.04, y + 0.05, 0.22, 0.29);
      rect(c, i % 3 ? '#cac1a6' : '#babbb6', x, y, 0.21, 0.27);
    }
  }
  c.restore();
}

// B142. Only permanent contact shadows belong in the terrain cache.
// Project the time-dependent silhouettes in shadows.js.
function shadow(c, {model, x, y, w, d, tone}) {
  if (model === 20 || model === 21 || model >= 30) return;
  if (model === 10 || model === 11) {
    const r = model === 10 ? (tone === 1 ? 1.17 : 0.96) : 0.45;
    disk(c, '#1e261f73', x + w / 2, y + d / 2, r, r);
  } else if (model !== 8 && model !== 9) {
    rect(c, '#101b2533', x - 0.22, y - 0.22, w + 0.44, d + 0.44);
    rect(c, '#101b2550', x - 0.1, y - 0.1, w + 0.2, d + 0.2);
  }
}

// Bake the woods beyond the last block into the landscape. They cannot be
// reached by a player, so no individual trees have to exist on the server.
export const haze = '#819487';
function outskirts(c, streets, bounds) {
  const rng = random(279);
  const images = Array.from({length: 10}, (_, i) => {
    const sprite = surface(132, 148);
    sprite.translate(66, 134);
    prop(sprite, {model: 10, id: 100 + i, w: 0.5, d: 0.5, tone: [3, 1, 0, 3, 0, 3, 0, 1, 2, 0][i]});
    return sprite.canvas;
  });
  const outside = Math.max(bounds.w, bounds.d) * 0.5 + 1.5;
  const limit = 64;
  const trees = [];
  const onRoad = (x, y) =>
    streets.some((l) =>
      l.model === 31 ? Math.abs(y - l.y - l.d / 2) < 6.2 : Math.abs(x - l.x - l.w / 2) < 6.2
    );
  ground(c, () => {
    for (let x = -limit; x <= limit; x += 2.6)
      for (let y = -limit; y <= limit; y += 2.6) {
        const a = x + rng() * 2.3,
          b = y + rng() * 2.3;
        if (Math.max(Math.abs(a), Math.abs(b)) < outside + rng() * 1.4 || onRoad(a, b)) continue;
        disk(c, '#162f2c79', a + 1, b - 0.6, 2.4, 1.95);
        trees.push({pt: project(a, b), img: images[Math.floor(rng() * images.length)]});
      }
  });
  trees.sort((a, b) => a.pt[1] - b.pt[1]);
  for (const {pt, img} of trees) c.drawImage(img, pt[0] - 66, pt[1] - 134);
  ground(c, () => {
    for (let i = 0; i < 4; i++) {
      c.rotate(Math.PI / 2);
      const fog = c.createLinearGradient(outside - 4, 0, limit, 0);
      fog.addColorStop(0, haze + '00');
      fog.addColorStop(0.55, haze + '52');
      fog.addColorStop(1, haze);
      rect(c, fog, outside - 4, -140, 140, 280);
    }
  });
}

export function terrain(lots) {
  const size = UNIT * 256;
  const c = surface(size, size / 2);
  const rnd = random(2117);
  const streets = lots.filter((l) => l.model === 31 || l.model === 32);
  rect(c, '#7d854f', 0, 0, size, size / 2);
  c.translate(size / 2, size / 4);
  ground(c, () => {
    for (const l of lots) if (l.model === 20 || l.model === 21) plot(c, l, rnd);
    const xs = streets.filter((l) => l.model === 32).map((l) => l.x + l.w / 2);
    const ys = streets.filter((l) => l.model === 31).map((l) => l.y + l.d / 2);
    for (let pass = 0; pass < 4; pass++) {
      for (const l of streets) road(c, l, pass, l.model === 31 ? xs : ys, rnd);
    }
    for (const l of lots) shadow(c, l);
  });
  outskirts(
    c,
    streets,
    lots.find((l) => l.model === 30)
  );
  // Fine dry grain and texture, not re-randomized on each frame.
  const grain = surface(256, 256);
  for (let i = 0; i < 750; i++) {
    rect(grain, i % 2 ? '#0e1c2825' : '#fff4ce21', Math.floor(rnd() * 256), Math.floor(rnd() * 256), 1, 1);
  }
  rect(c, c.createPattern(grain.canvas, 'repeat'), -size / 2, -size / 4, size, size / 2);
  return c.canvas;
}
