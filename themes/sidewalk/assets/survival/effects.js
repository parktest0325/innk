// B113, B114, B116. Short-lived feedback is derived from confirmed events.
// Nothing here creates game entities or changes a position.
import {groundMove} from '../combat.js';
import {clamp, project, rectangle as rect} from '../projection.js';
import {icon} from './items.js';

const spark = '#ffe094',
  hit = '#ff8566',
  aid = '#9cffcc';
function marks(c, fx, age, reduced) {
  const {x, y, local, label, item, colour} = fx;
  const p = clamp(age / 830, 0, 1);
  c.save();
  c.translate(Math.round(x), Math.round(y));
  if (fx.honk) {
    c.strokeStyle = '#ffde87';
    c.lineWidth = 1.9;
    for (const offset of [0, 0.26]) {
      const q = reduced ? 0.45 : p - offset;
      if (q < 0) continue;
      const r = 45 + 120 * q;
      c.globalAlpha = 0.81 * (1 - q);
      c.beginPath();
      c.ellipse(0, 0, r, r * 0.5, 0, 0, 2 * Math.PI);
      c.stroke();
    }
    c.restore();
    return;
  }
  c.globalAlpha = Math.min(1, (1 - p) * 3);
  const dy = reduced ? 0 : Math.round(18 * (1 - Math.pow(1 - p, 3)));
  if (item) c.drawImage(icon(item), -10, -45 - dy, 20, 20);
  if (label) {
    c.lineJoin = 'round';
    c.font = '800 ' + (local ? 13 : 11) + 'px Consolas,"Malgun Gothic",sans-serif';
    c.lineWidth = 3.8;
    c.textAlign = 'center';
    c.strokeStyle = '#151b22';
    c.fillStyle = colour;
    c.strokeText(label, 0, -29 - dy);
    c.fillText(label, 0, -29 - dy);
  }
  c.restore();
}
export function createEffects() {
  const active = [];
  let pulse = -Infinity;
  function append(fx) {
    if (active.length === 32) active.shift();
    active.push(fx);
  }
  function impact(a, b, e, p, t) {
    if (!a) return;
    const local = b === p || a === p;
    if (e.damage && b === p) pulse = t;
    if (a.room !== p.room) return;
    // B126. Displacement and the bodies themselves show a shove.
    // Keep damage readouts, never flash particles or stars on contact.
    if (!b || !e.damage) return;
    const [x, y] = project(b.x, b.y);
    const label = b.kind === 'player' ? '-' + e.damage : b.hp === 0 ? '처치' : String(e.damage);
    append({
      x,
      y: y - (groundMove(e.move) ? 9 : 17),
      label,
      t,
      room: a.room,
      local,
      colour: b === p || e.move === 4 ? hit : spark,
    });
  }
  function field(p, t, item, label) {
    const [x, y] = project(p.x, p.y);
    append({x, y: y - 16, room: p.room, t, item, label, colour: aid});
  }
  function paint(c, t, p, view, reduced) {
    let animate = false;
    for (let i = active.length - 1; i >= 0; i--) {
      const fx = active[i],
        age = t - fx.t;
      if (age >= 830) {
        active.splice(i, 1);
        continue;
      }
      if (
        p.room !== fx.room ||
        fx.x < view.x - 60 ||
        fx.y < view.y - 36 ||
        fx.x > view.x + view.w + 60 ||
        fx.y > view.y + view.h + 100
      )
        continue;
      marks(c, fx, age, reduced);
      animate = true;
    }
    if (t - pulse < 430 && !reduced) {
      const {x, y, w, h} = view;
      c.save();
      c.globalAlpha = 0.42 * Math.max(0, 1 - (t - pulse) / 430);
      const edge = c.createLinearGradient(0, y, 0, y + h);
      edge.addColorStop(0, '#f33721');
      edge.addColorStop(0.16, '#f3372100');
      edge.addColorStop(0.78, '#f3372100');
      edge.addColorStop(1, '#f33721');
      rect(c, edge, x, y, w, h);
      c.restore();
      animate = true;
    }
    return animate;
  }
  function horn(p, t) {
    const [x, y] = project(p.x, p.y);
    append({x, y, room: 0, t, honk: true});
  }
  return {
    paint,
    field,
    impact,
    horn,
    reset() {
      active.length = 0;
      pulse = -Infinity;
    },
  };
}
