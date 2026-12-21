// B110. Precipitation has its own transparent canvas. A stationary street
// need not be repainted for every raindrop. All particles are local.
import {project, clamp, random, disk, rectangle as rect} from './projection.js';
import {STORM} from './sky.js';

const wrap = (v, m) => v - m * Math.floor(v / m);
function shelter(c, r) {
  if (!r) return;
  const right = r.x + r.w,
    bottom = r.y + r.d;
  c.globalCompositeOperation = 'destination-out';
  c.fillStyle = '#000';
  c.beginPath();
  for (const v of [
    [r.x, r.y, 3.28],
    [right, r.y, 3.28],
    [right, r.y, 0],
    [right, bottom, 0],
    [r.x, bottom, 0],
    [r.x, bottom, 3.28],
  ]) {
    c.lineTo(...project(...v));
  }
  c.closePath();
  c.fill();
  c.globalCompositeOperation = 'source-over';
}

function flash(c, n, view) {
  // A single soft pulse with a long falloff, never a rapid sequence.
  const cycle = 24 - n.strength * 12;
  const t = wrap(n.age + cycle * 0.69, cycle);
  if (t > 0.92) return;
  const {x, y, w, h} = view;
  const seed = Math.floor((n.age + cycle * 0.69) / cycle);
  const rnd = random(25411 + seed * 74491);
  const u = x + w * (0.1 + 0.8 * rnd());
  const glow = c.createRadialGradient(u, y, 10, u, y, w * 0.77);
  glow.addColorStop(0, '#dadfff');
  glow.addColorStop(1, '#819df499');
  c.globalAlpha = clamp(t / 0.095, 0, 1) * Math.exp(-t * 3.98) * 0.69 * n.strength;
  rect(c, glow, x, y, w, h);
  if (t < 0.29) {
    c.save();
    c.lineJoin = 'bevel';
    let prev = u;
    c.beginPath();
    c.moveTo(u, y);
    for (let i = 1; i < 13; i++) {
      prev += (rnd() - 0.52) * 21;
      c.lineTo(prev, y + i * h * 0.015);
    }
    c.strokeStyle = '#b7c3ff';
    c.lineWidth = 5;
    c.stroke();
    c.strokeStyle = '#ffffff';
    c.lineWidth = 1.5;
    c.stroke();
    c.restore();
  }
}
export function createAir(canvas) {
  const c = canvas.getContext('2d');
  const rnd = random(15268);
  const seeds = Array.from({length: 680}, () => [rnd(), rnd(), rnd()]);
  let visible = false;
  return function paint(camera, n, shelters, reduced, seconds = n.age) {
    if (!n.showers && !n.flakes) {
      if (visible) c.clearRect(0, 0, canvas.width, canvas.height);
      visible = false;
      return;
    }
    visible = true;
    const {x, y, w, h, scale} = camera;
    const width = Math.round(w * scale),
      height = Math.round(h * scale);
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    c.clearRect(0, 0, width, height);
    c.save();
    c.setTransform(scale, 0, 0, scale, -x * scale, -y * scale);
    const snow = n.flakes > 0;
    const strength = snow ? n.flakes : n.showers;
    const volume = Math.min(
      seeds.length,
      Math.ceil(w * h * (snow ? 0.00105 : 0.00135) * (0.09 + strength * 0.91))
    );
    const wind = Math.sin(seconds * 0.35) * 0.14 + strength * 0.22;
    for (let z = 0; z < 3; z++) {
      const fall = snow ? 30 + z * 20 : 420 + z * 165;
      if (!snow) c.beginPath();
      c.globalAlpha = (snow ? 0.44 : 0.19) + z * (snow ? 0.18 : 0.083);
      for (let i = z; i < volume; i += 3) {
        const [a, b, d] = seeds[i];
        const offset = fall * seconds * (1 + d * 0.3);
        const u =
          x -
          34 +
          wrap(
            a * (w + 68) -
              x * (1 + z * 0.13) -
              offset * 0.19 +
              (snow ? Math.sin(seconds * 1.9 + a * 9.1) * 21 : 0),
            w + 68
          );
        const v = y - 30 + wrap(b * (h + 60) - y * (1 + z * 0.08) + offset, h + 60);
        if (snow) {
          const radius = 0.53 + z * 0.45 + d * 0.7;
          if (z === 0) rect(c, '#fbfeff', u, v, 1, 1);
          else disk(c, '#fdffff', u, v, radius, radius * 1.06);
        } else {
          const length = (6 + z * 3 + d * 5) * (0.6 + 0.65 * strength);
          c.moveTo(u, v);
          c.lineTo(u - length * (0.14 + wind), v + length);
        }
      }
      if (!snow) {
        c.strokeStyle = n.night > 0.6 ? '#a1c8ed' : '#e3f4ff';
        c.lineWidth = 0.68 + z * 0.22;
        c.stroke();
      }
    }
    if (n.weather === STORM && !reduced) flash(c, n, camera);
    c.globalAlpha = 1;
    // B134. A doorway can expose the dry floor before the visitor enters.
    if (shelters) for (const r of shelters) shelter(c, r);
    c.restore();
  };
}
