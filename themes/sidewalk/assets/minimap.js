// B105. A local street plan in the same orientation as the isometric view.
// The base layer is painted once. Only live markers and the crop move.
import {surface, rectangle as rect, shape, disk, clamp} from './projection.js';

const paint = ['', '#8eac92', '#9ecbc1', '#b28a6a', '#9c9990', '#c47e59', '#859799', '#8fa6bc'];
const bg = '#162126',
  ink = '#152529';
const grid = (c, k, x, y) => c.transform(k, k, -k, k, -k * (x - y), -k * (x + y));
function base(town) {
  const c = surface(1000, 1000);
  const span = town.extent.w;
  const basis = 482 / span;
  const extent = span / 2;
  c.translate(500, 500);
  c.save();
  grid(c, basis, 0, 0);
  rect(c, '#374137', -extent, -extent, span, span);
  c.beginPath();
  c.rect(-extent, -extent, span, span);
  c.clip();
  const streets = town.lots.filter((l) => l.model === 31 || l.model === 32);
  for (const l of town.lots) {
    if ([20, 21].includes(l.model))
      rect(c, l.model === 20 ? '#414643' : l.tone === 2 ? '#888066' : '#495a45', l.x, l.y, l.w, l.d);
  }
  for (const extra of [1.56, 0])
    for (const l of streets)
      rect(c, extra ? '#7b7c70' : '#4b575d', l.x - extra, l.y - extra, l.w + 2 * extra, l.d + 2 * extra);
  c.setLineDash([1.12, 0.79]);
  c.lineWidth = 0.21;
  c.strokeStyle = '#d4c89b88';
  for (const l of streets) {
    c.beginPath();
    if (l.model === 31) {
      c.moveTo(l.x, l.y + l.d / 2);
      c.lineTo(l.x + l.w, l.y + l.d / 2);
    } else {
      c.moveTo(l.x + l.w / 2, l.y);
      c.lineTo(l.x + l.w / 2, l.y + l.d);
    }
    c.stroke();
  }
  c.setLineDash([]);
  for (const l of town.lots) {
    if (l.model === 10) disk(c, '#67825c', l.x, l.y, 1.48);
    if (l.model === 12 || l.model === 22) rect(c, '#9d9d88', l.x, l.y, l.w, l.d);
    if (l.kind !== 'building') continue;
    rect(c, '#1b2427', l.x - 0.26, l.y - 0.26, l.w + 0.52, l.d + 0.52);
    rect(c, paint[l.model], l.x, l.y, l.w, l.d);
    rect(c, '#fff3c738', l.x, l.y, l.w, 0.49);
    rect(c, '#10212637', l.x, l.y + l.d - 0.91, l.w, 0.91);
    rect(c, '#f9d080', l.gate.x - 0.58, l.gate.y - 0.58, 1.16, 1.16);
  }
  c.restore();
  return {image: c.canvas, basis};
}

function area(focus) {
  const {x, y} = focus;
  if (Math.abs(x) < 5.6 && Math.abs(y) < 5.6) return '한빛사거리';
  if (Math.abs(x) < 5.6) return '은행길';
  if (Math.abs(y) < 5.6) return '한빛로';
  if (Math.max(Math.abs(x), Math.abs(y)) > 23) return '한빛동 외곽';
  if (x > 0 && y > 0) return '느티공원';
  return x > 0 ? '주택가' : '한빛동';
}
function label(c, text, x, y, max) {
  c.textAlign = 'center';
  c.textBaseline = 'middle';
  c.lineWidth = 3.6;
  c.lineJoin = 'round';
  c.strokeStyle = '#162329f2';
  c.strokeText(text, x, y, max);
  c.fillStyle = '#e7dfc6';
  c.fillText(text, x, y, max);
}
export function createMinimap(button) {
  const canvas = button.querySelector('canvas');
  const title = button.querySelector('.location');
  const c = canvas.getContext('2d');
  let map, world;
  return (town, people, vehicles, p, focus, room, field) => {
    if (world !== town) {
      world = town;
      map = base(town);
    }
    const full = button.getAttribute('aria-expanded') === 'true';
    // B134. Retain the street beneath the floor. Approaching an open
    // entrance brings the plan closer without a jump at the threshold.
    let plan = full ? null : room;
    if (!plan && !full)
      for (const r of town.buildings.values()) {
        if (r.revealed) {
          plan = r;
          break;
        }
      }
    let approach = 0;
    if (plan) {
      const dx = focus.x - plan.gate.x,
        dy = focus.y - plan.gate.y;
      const along = Math.abs(plan.side ? dy : dx),
        depth = plan.side ? dx : dy;
      const width = 1.18 + Math.max(0, depth) * 0.55;
      const side = clamp((width - along) / 0.6, 0, 1);
      const k = room ? 1 : side * clamp(1 - depth / 4.6, 0, 1);
      approach = k * k * (3 - 2 * k);
    }
    const w = canvas.clientWidth,
      h = canvas.clientHeight;
    if (!w || !h) return;
    const scale = 2;
    if (canvas.width !== w * scale || canvas.height !== h * scale) {
      canvas.width = w * scale;
      canvas.height = h * scale;
    }
    c.setTransform(scale, 0, 0, scale, (w * scale) / 2, (h * scale) / 2);
    const big = Math.min(w, h);
    const floorScale = plan ? (big * 0.75) / (plan.w + plan.d) : 0;
    const k = full ? (big * 0.46) / town.extent.w : (w / 77) * (1 - approach) + floorScale * approach;
    const x = full ? 0 : focus.x + (plan ? (plan.x + plan.w / 2 - focus.x) * 0.69 * approach : 0);
    const y = full ? 0 : focus.y + (plan ? (plan.y + plan.d / 2 - focus.y) * 0.69 * approach : 0);
    const pt = (x0, y0) => [(x0 - x - (y0 - y)) * k, (x0 - x + y0 - y) * k];
    rect(c, bg, -w / 2, -h / 2, w, h);
    for (let i = -w / 2; i < w / 2; i += 19) rect(c, '#49646727', i, -h / 2, 0.75, h);
    for (let i = -h / 2; i < h / 2; i += 19) rect(c, '#49646727', -w / 2, i, w, 0.75);
    const [u, v] = pt(0, 0);
    const width = (1000 * k) / map.basis;
    c.drawImage(map.image, u - width / 2, v - width / 2, width, width);
    if (plan) {
      c.save();
      c.globalAlpha = approach;
      grid(c, k, x - plan.x, y - plan.y);
      rect(c, '#aeac95', -0.16, -0.16, plan.w + 0.32, plan.d + 0.32);
      rect(c, '#58605b', 0, 0, plan.w, plan.d);
      for (const i of plan.items) rect(c, '#2d393d', i.x, i.y, i.w, i.d);
      c.restore();
      const [a, b] = pt(plan.gate.x, plan.gate.y);
      disk(c, !plan.wood ? '#d9927a' : plan.open ? '#76dfc1' : '#fcc67a', a, b, 3.7);
      if (plan.open) disk(c, bg, a, b, 1.7);
    }
    for (const vehicle of vehicles.values()) {
      const [a, b] = pt(vehicle.x, vehicle.y);
      const length = Math.max(5, k * vehicle.length * 1.4);
      c.save();
      c.translate(a, b);
      c.rotate(vehicle.angle + Math.PI / 4);
      rect(c, ink, -length / 2 - 1, -length * 0.24 - 1, length + 2, length * 0.48 + 2);
      rect(c, vehicle.driver ? '#6bdbc7' : '#ede7ca', -length / 2, -length * 0.24, length, length * 0.48);
      c.restore();
    }
    if (full) {
      c.font = '650 ' + Math.max(10, big * 0.033) + 'px "Malgun Gothic",sans-serif';
      const names = [
        ['한빛로', -37, 0],
        ['은행길', 0, -37],
        ['느티공원', 15, 15],
        ['주택가', 17, -14],
        ['한빛슈퍼', -13, -11],
        ['우리약국', -10, 12],
      ];
      for (const [name, a, b] of names) {
        const [u, v] = pt(a, b),
          dx = focus.x - a,
          dy = focus.y - b;
        const bump = Math.abs((dx - dy) * k) < big * 0.085 && Math.abs((dx + dy) * k) < big * 0.043;
        label(c, name, u, v + (bump ? (v < 0 ? -1 : 1) * big * 0.047 : 0), big * 0.168);
      }
    } else {
      for (const place of town.buildings.values()) {
        if (place === plan && approach > 0.4) continue;
        if (place.model !== 2 && place.model !== 1) continue;
        const [a, b] = pt(place.x + place.w / 2, place.y + place.d / 2);
        if (place.model === 2) {
          disk(c, '#276853', a, b, 5.5);
          rect(c, '#efffed', a - 3.5, b - 1, 7, 2);
          rect(c, '#efffed', a - 1, b - 3.5, 2, 7);
        } else {
          rect(c, '#275542', a - 4, b - 4, 8, 8);
          rect(c, '#fff4b9', a - 3, b - 3, 6, 2);
          rect(c, '#f1eed1', a - 2, b, 4, 2);
        }
      }
    }
    for (const other of people.values()) {
      if (
        other === p ||
        other.pose === 7 ||
        other.car ||
        (!full && other.room && !town.buildings.get(other.room)?.revealed)
      )
        continue;
      const [a, b] = pt(other.x, other.y);
      disk(c, ink, a, b, 3.42);
      disk(c, '#83bbff', a, b, 2.38);
    }
    // B115, B116. Keep the visitor above danger and rescue markers.
    field.markers(c, pt, room, full);
    const [a, b] = pt(focus.x, focus.y);
    const bearing = p.car ? p.car.angle + Math.PI / 4 : Math.atan2(focus.lookY * 2, focus.lookX);
    c.save();
    c.translate(a, b);
    c.rotate(bearing);
    disk(c, p.pose === 7 ? '#d96a5145' : '#67efcf45', 0, 0, full ? 11 : 9);
    shape(
      c,
      p.pose === 7 ? '#ee785b' : '#75ffdb',
      [
        [8, 0],
        [-5, -5],
        [-2, 0],
        [-5, 5],
      ],
      '#082827',
      1.5
    );
    c.restore();
    const caption = full ? '한빛동  ·  전체 지도' : (room?.name ?? area(focus));
    if (title.textContent !== caption) title.textContent = caption;
    c.font = 'bold 10px Consolas,monospace';
    label(c, 'N', w / 2 - 12, -h / 2 + 13, 10);
    shape(
      c,
      '#eee4c9',
      [
        [w / 2 - 12, -h / 2 + 18],
        [w / 2 - 15, -h / 2 + 26],
        [w / 2 - 12, -h / 2 + 24],
        [w / 2 - 9, -h / 2 + 26],
      ],
      '#273737',
      0.72
    );
  };
}
