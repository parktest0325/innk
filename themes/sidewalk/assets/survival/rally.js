// B119. A game-space rendezvous, not device geolocation. The 10 s pulse
// lives on current clients only. No timers, history or routes on the server.
import {disk, project, rectangle} from '../projection.js';

const colors = ['#86eeff', '#ffac78', '#86ffd1'];
const labels = ['집결', '좀비 주의', '구조 요청'];
const lifetime = 10000;

export function createRally(root, controls, play) {
  const button = root.querySelector('#rally');
  const canvas = root.querySelector('#streets');
  const calls = new Map();
  let next = 0,
    lastTone = -Infinity;
  function ping() {
    if (button.hidden || button.disabled) return;
    if (controls.send({type: 'rally'})) {
      button.disabled = true;
      next = performance.now() + 8100;
      controls.refresh();
    }
  }
  button.addEventListener('click', () => {
    ping();
    canvas.focus({preventScroll: true});
  });
  function clear(online) {
    calls.clear();
    button.hidden = !online;
    next = 0;
    button.disabled = false;
  }
  function expire(id) {
    const point = calls.get(id);
    if (!point) return;
    calls.delete(id);
    // Leave an inert note if the line is still part of the chat history.
    if (point.line.isConnected) point.line.textContent = point.label + ' · 종료';
  }
  function receive(e, me, town, t) {
    const own = e.actor === me.id;
    const x = e.x / 100,
      y = e.y / 100;
    const [u, v] = project(x, y);
    const room = town.buildings.get(e.room);
    const label =
      (own ? '나' : '방문자 ' + e.actor) + ' · ' + (room ? room.name + ' ' : '') + labels[e.context];
    const line = document.createElement('p');
    line.className = 'rally-line';
    const point = {
      kind: 'rally',
      actor: e.actor,
      room: e.room,
      x,
      y,
      u,
      v,
      t,
      line,
      label,
      color: colors[e.context],
    };
    expire(e.actor);
    if (calls.size === 6) expire(calls.keys().next().value);
    calls.set(e.actor, point);
    if (own) line.textContent = label + ' · 10초';
    else {
      const link = document.createElement('button');
      link.type = 'button';
      link.className = 'follow-call';
      link.textContent = label + ' ↗';
      link.setAttribute('aria-label', label + ' 위치로 이동');
      link.title = '알린 위치로 이동';
      link.addEventListener('click', () => {
        if (calls.get(e.actor) !== point || performance.now() - point.t >= lifetime) return;
        controls.beforeGuide();
        canvas.focus({preventScroll: true});
        controls.navigate(point);
      });
      line.append(link);
      if (controls.visible() && t - lastTone > 1300) {
        play('pin');
        lastTone = t;
      }
    }
    controls.append(line, own);
  }
  function refresh(t, people) {
    if (button.disabled && t >= next) button.disabled = false;
    for (const [actor, o] of calls) {
      if (t - o.t >= lifetime || !people.has(actor)) expire(actor);
    }
  }
  function map(ctx, pt, room, full) {
    for (const o of calls.values()) {
      if (!full && room && o.room !== room.id) continue;
      const [x, y] = pt(o.x, o.y);
      ctx.beginPath();
      ctx.arc(x, y, full ? 8.5 : 6, 0, Math.PI * 2);
      ctx.strokeStyle = '#09191e';
      ctx.lineWidth = 3.75;
      ctx.stroke();
      ctx.strokeStyle = o.color;
      ctx.lineWidth = 2;
      ctx.stroke();
    }
  }
  function paint(c, t, p, view, reduced) {
    let active = false;
    for (const o of calls.values()) {
      if (
        o.room !== p.room ||
        o.u < view.x - 32 ||
        o.u > view.x + view.w + 32 ||
        o.v < view.y - 8 ||
        o.v > view.y + view.h + 68
      )
        continue;
      const age = t - o.t;
      if (age >= lifetime) continue;
      const amp = reduced ? 0 : Math.max(0, 1 - age / 680);
      c.save();
      c.translate(Math.round(o.u), Math.round(o.v));
      c.beginPath();
      c.ellipse(0, 0, 16 + amp * 9, 8 + amp * 4.5, 0, 0, 2 * Math.PI);
      c.strokeStyle = '#081319b0';
      c.lineWidth = 3.8;
      c.stroke();
      c.strokeStyle = o.color;
      c.lineWidth = 1.7;
      c.stroke();
      // Offset the pin so the speaker and their aim arrow stay readable.
      c.translate(15, -35 - Math.round(amp * 8));
      rectangle(c, '#0a1520', -1, -2, 3, 18);
      rectangle(c, o.color, 0, 0, 1, 15);
      disk(c, '#0a1520', 0, -3, 6);
      disk(c, o.color, 0, -3, 5);
      disk(c, '#123243', 0, -3, 2.6);
      c.restore();
      if (amp > 0) active = true;
    }
    return active;
  }
  return {ping, clear, receive, refresh, map, paint};
}
