// B110. Shadows, puddles, snow and imprints are anchored to the same ground
// coordinates as the road paint. They never appear in a World packet.
import {surface, rectangle as rect, random, project, disk, clamp, shape} from './projection.js';

const tau = 2 * Math.PI;
function patch(rng) {
  const path = new Path2D();
  for (let i = 0; i < 24; i++) {
    const a = (i / 24) * tau,
      d = 0.67 + rng() * 0.41;
    path.lineTo(Math.cos(a) * d, Math.sin(a) * d);
  }
  path.closePath();
  return path;
}
function pools(town) {
  const items = [],
    rng = random(77827);
  function add(x, y, r) {
    const [u, v] = project(x, y);
    items.push({
      u,
      v,
      w: r,
      h: r * (0.22 + 0.2 * rng()),
      angle: (rng() - 0.5) * 0.72,
      fill: patch(rng),
      opacity: 0.61 + rng() * 0.39,
      seed: rng(),
    });
  }
  for (const l of town.lots) {
    if (l.model !== 31 && l.model !== 32) continue;
    const horizontal = l.model === 31;
    const x = l.x + l.w / 2,
      y = l.y + l.d / 2;
    for (const side of [-1, 1]) {
      let t = -52;
      while (t < 52) {
        const curb = side * (2.51 + rng() * 1.22);
        add(x + (horizontal ? t : curb), y + (horizontal ? curb : t), 11 + rng() * 29);
        if (rng() < 0.55)
          add(x + (horizontal ? t + 1 : curb), y + (horizontal ? curb : t + 1), 6 + rng() * 9);
        t += 2.78 + 4.15 * rng();
      }
    }
  }
  add(-1.83, -1.16, 26);
  add(3.46, 2.54, 33);
  add(1.12, -3.52, 20);
  return items;
}
function drawPool(c, p, n, t) {
  const size = Math.sqrt(n.wet);
  c.save();
  c.translate(p.u, p.v);
  c.rotate(p.angle);
  const alpha = n.wet * p.opacity;
  c.globalAlpha = alpha;
  c.save();
  c.scale(p.w * size, p.h * size);
  c.fillStyle = '#243c49';
  c.fill(p.fill);
  c.translate(0, -0.17);
  c.fillStyle = n.night > 0.5 ? '#3e566c' : '#a1c1cd';
  c.fill(p.fill);
  c.clip(p.fill);
  c.fillStyle = n.night > 0.5 ? '#223954' : '#617e90';
  for (let i = -1; i <= 1; i += 0.17) {
    const depth = Math.sin(p.seed * 68 + i * 11) * 0.29 - 0.04;
    c.fillRect(i, -1, 0.183, 1 + depth);
  }
  // A reflected strip of sky, broken by fine wind-driven waves.
  c.fillStyle = '#d7e8fba6';
  for (let j = 0; j < 4; j++) {
    const x = Math.sin(p.seed * 34 + 3 * j + t * 0.93) * 0.4 - 0.18;
    c.fillRect(x, j * 0.32 - 0.36, 0.46, 0.043);
  }
  c.restore();
  if (n.showers > 0) {
    const a = (p.seed * 11 + t * (1.04 + n.showers * 0.9)) % 1;
    c.globalAlpha = alpha * (1 - a);
    c.beginPath();
    c.ellipse(p.w * 0.27 * (p.seed - 0.5), 0, 1 + a * 8, 0.65 + a * 3, 0, 0, tau);
    c.lineWidth = 0.82;
    c.strokeStyle = '#e4f5ff';
    c.stroke();
  }
  c.restore();
}
function snowTexture(c) {
  const ctx = surface(384, 256),
    rng = random(48163);
  rect(ctx, '#dcebf6', 0, 0, 384, 256);
  for (let i = 0; i < 530; i++) {
    disk(ctx, i % 2 ? '#9cbbde16' : '#ffffff3c', rng() * 384, rng() * 256, rng() * 17 + 3, rng() * 6 + 1);
  }
  for (let i = 0; i < 3600; i++)
    rect(ctx, i % 3 ? '#ffffff98' : '#52789630', rng() * 384, rng() * 256, rng() * 2.8 + 0.6, 1);
  return c.createPattern(ctx.canvas, 'repeat');
}
function roadside(town) {
  const rng = random(35989),
    banks = new Path2D();
  for (const l of town.lots) {
    if (l.model !== 31 && l.model !== 32) continue;
    const horizontal = l.model === 31;
    for (const sign of [-1, 1]) {
      for (let t = -52; t < 52; t += 0.38) {
        if (Math.abs(t - Math.round(t / 28) * 28) < 4.65) continue;
        const a = sign * (3.66 + rng() * 0.3);
        const [u, v] = project(l.x + l.w / 2 + (horizontal ? t : a), l.y + l.d / 2 + (horizontal ? a : t));
        banks.moveTo(u, v);
        banks.ellipse(u, v, 5.2 + rng() * 8, 1.3 + rng() * 3, horizontal ? 0.46 : -0.46, 0, tau);
      }
    }
  }
  return banks;
}

function imprint(c, mark, alpha) {
  c.save();
  c.translate(mark.u, mark.v);
  c.scale(1, 0.5);
  c.rotate(mark.angle);
  c.globalAlpha = alpha;
  if (mark.width) {
    for (const s of [-1, 1]) {
      const y = s * mark.width;
      rect(c, '#5a6c78', -5.5, y - 2.75, 11, 5.5);
      rect(c, '#abc0cf', -5.5, y - 0.5, 11, 1);
      rect(c, '#e3effb', -5.5, y + 2.6, 11, 1.13);
    }
  } else {
    c.scale(1.08, 1.23);
    disk(c, '#e9f3f7', 1.14, 1.25, 3.67, 1.97);
    disk(c, '#53687a', 1.08, 0.19, 2.94, 1.72);
    rect(c, '#415868', -4.05, -1.15, 2.08, 2.62);
    rect(c, '#a6bdcf', 0.26, -1.09, 0.77, 2.28);
    rect(c, '#a6bdcf', 1.8, -1, 0.77, 2);
  }
  c.restore();
}
// The mark budget is per browser, independent of uptime or the number of visitors.
export function groundWeather() {
  let town, water, texture, banks;
  const trail = [];
  let last;
  function stampTyres(car, seconds) {
    const {x, y} = car;
    const from = last.get(car);
    if (!from) {
      last.set(car, {x, y});
      return;
    }
    const dx = x - from.x,
      dy = y - from.y;
    const distance = Math.hypot(dx, dy);
    if (distance < 0.38) return;
    // Fill fast turns without drawing a line across a reconnect or teleport.
    if (distance < 2.9) {
      const pieces = Math.ceil(distance / 0.44);
      for (let i = 1; i <= pieces; i++) {
        const [u, v] = project(from.x + (dx * i) / pieces, from.y + (dy * i) / pieces);
        trail.push({u, v, width: (car.width - 0.32) * 11.31, angle: car.angle + Math.PI / 4, time: seconds});
      }
    }
    from.x = x;
    from.y = y;
  }
  return (c, layout, people, vehicles, n, view, seconds) => {
    const {x, y, w, h} = view;
    if (town !== layout) {
      town = layout;
      water = pools(layout);
      trail.length = 0;
      banks = null;
      last = null;
    }
    c.save();
    if (n.wet > 0.01) {
      c.globalAlpha = n.wet * 0.48;
      rect(c, '#1c3249', x, y, w, h);
      for (const p of water) {
        if (p.u < x - 50 || p.u > x + w + 50 || p.v < y - 25 || p.v > y + h + 25) continue;
        drawPool(c, p, n, seconds);
      }
    }
    if (n.cover > 0.008) {
      texture ??= snowTexture(c);
      banks ??= roadside(town);
      const snow = Math.sqrt(n.cover);
      c.globalAlpha = snow * 0.775;
      rect(c, texture, x, y, w, h);
      c.globalAlpha = snow * 0.89;
      c.fillStyle = '#f4f9fe';
      c.fill(banks);
      for (const p of people.values()) {
        if (p.room || p.car || !p.footprint) continue;
        trail.push({...p.footprint, time: seconds});
      }
      last ??= new WeakMap();
      for (const v of vehicles.values()) stampTyres(v, seconds);
      const life = 54 - 29 * n.flakes;
      let first = Math.max(trail.length - 1000, 0);
      while (first < trail.length && seconds - trail[first].time > life) first++;
      if (first) trail.splice(0, first);
      for (const m of trail) {
        if (m.u < x - 40 || m.u > x + w + 40 || m.v < y - 20 || m.v > y + h + 20) continue;
        const fade = clamp((life - seconds + m.time) / 9, 0, 1);
        imprint(c, m, fade * (m.width ? 0.45 : 0.9) * snow);
      }
    } else if (last) {
      // Start from each car's new position when the next snow arrives.
      last = null;
      trail.length = 0;
    }
    c.restore();
  };
}
