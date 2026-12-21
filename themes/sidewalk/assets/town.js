// B102–B134. Only the home page joins the town. The browser supplies intent,
// the World server checks collisions and publishes velocity changes.
import {WorldCodec, protocol} from '/_world/client.js';
import {createScene} from './scene.js';
import {createChat} from './chat.js';
import {strideFactor} from './survival/anatomy.js';
import {createField} from './survival/field.js';

const town = document.querySelector('#town');
const canvas = document.querySelector('#streets');
const presence = document.querySelector('#presence');
const expand = document.querySelector('#expand');
const plus = document.querySelector('#zoom-in'),
  minus = document.querySelector('#zoom-out');
const map = document.querySelector('#town-map');
const shade = document.querySelector('#map-shade');
const action = document.querySelector('#interact');
const actionLabel = action.querySelector('span');
const locationName = document.querySelector('#place');
const speedometer = document.querySelector('#speed');
const gear = document.querySelector('#gear'),
  kph = document.querySelector('#kph');
const tip = document.querySelector('#town-tip');
const stick = document.querySelector('#move-stick');
const chat = createChat(town, send, stop);
// B111–B134. All actions share the same socket, movement and focus policy.
const field = createField(town, {
  send,
  refresh,
  hint,
  append: chat.append,
  routing: () => path?.use,
  watch: () => path?.watch,
  stop,
  recenter: () => scene.recenter(),
  visible: () => visible && !document.hidden,
  interrupt(drag = false) {
    // B131. Keep a held key or thumb across the grab. A plotted route
    // must not drag the victim to a forgotten waypoint after release.
    if (drag && active && !path && (keys.size || contact?.drag)) {
      sprint(false);
      cancelPath();
    } else reset();
    if (detail) toggleMap(false);
  },
  beforeGuide() {
    stop();
    chat.deactivate();
    if (detail) toggleMap(false);
  },
  navigate(part) {
    if (scene.player?.pose) return;
    const target = field.targetOf(part);
    if (!target) return;
    startWalk(scene.planTo(target));
  },
});
const scene = createScene(canvas, map, display, chat, field);
let path,
  goal,
  goalTimer,
  tipTimer,
  detail = false;
const driving = () => !!scene.player?.car;
function put(node, text) {
  if (node.textContent !== text) node.textContent = text;
}
function hint(text) {
  clearTimeout(tipTimer);
  tip.hidden = !text;
  put(tip, text);
  if (text)
    tipTimer = setTimeout(() => {
      tip.hidden = true;
    }, 1800);
}
function display(p, home, near, hover) {
  const mode = p.car ? 'driving' : home ? 'inside' : 'walking';
  if (town.dataset.mode !== mode) town.dataset.mode = mode;
  locationName.hidden = !home;
  if (home) put(locationName, home.name + '  ·  1층');
  speedometer.hidden = !p.car;
  if (p.car) {
    put(gear, p.car.speed > 0 ? 'D' : p.car.speed < 0 ? 'R' : 'P');
    put(kph, String(Math.round(3.6 * Math.abs(p.car.speed))));
  }
  action.hidden = !near || !!path || !live || !!p.pose;
  if (near)
    put(actionLabel, p.car ? '내리기' : near.kind === 'vehicle' ? '탑승' : near.open ? '문 닫기' : '문 열기');
  const label =
    hover?.kind === 'vehicle'
      ? hover.driver
        ? '운전 중'
        : hover.model === 14
          ? '승합차'
          : '승용차'
      : hover?.name;
  if (label && canvas.title !== label) canvas.title = label;
  else if (!label && canvas.title) canvas.removeAttribute('title');
}

const keys = new Set();
const bindings = {
  KeyA: 'left',
  KeyD: 'right',
  KeyW: 'up',
  KeyS: 'down',
  ArrowUp: 'up',
  ArrowDown: 'down',
  ArrowLeft: 'left',
  ArrowRight: 'right',
};
let ws,
  codec,
  retry,
  held,
  contact,
  frame,
  lastDraw = 0,
  visible = true,
  hotkeys = true,
  closing = true;
// B132. A change of effort is one command independent of direction.
let sprinting = false;
function sprint(enabled) {
  if (enabled === sprinting) return;
  sprinting = enabled;
  if (live) send({type: 'sprint', enabled});
}
let live = false,
  heading = '',
  active = false;
function status(state, text) {
  town.dataset.state = state;
  presence.textContent = text;
}
function send(cmd) {
  if (!live || ws?.readyState !== WebSocket.OPEN) return false;
  ws.send(codec.encode(cmd));
  return true;
}
function cancelPath() {
  path = goal = null;
  clearTimeout(goalTimer);
}
function reset(keepWalking = false) {
  sprint(false);
  keys.clear();
  clearInterval(held);
  cancelPath();
  active = keepWalking;
  contact = null;
  stick.hidden = true;
  heading = '';
  scene.clear();
  document.querySelectorAll('.wheel-controls .pressed').forEach((b) => b.classList.remove('pressed'));
}
function stop(release = true) {
  if (release) field.cancel();
  if (driving()) {
    if (active || scene.player.car.speed) send({type: 'drive', throttle: 0, steer: 0, brake: true});
  } else if (active) send({type: 'walk', horizontal: 0, vertical: 0});
  reset();
  refresh();
}

// B103. Wait for server-confirmed arrival at each corner. A manual movement,
// disconnect, failed interaction or moving obstacle cancels the remaining path.
function nextStep() {
  clearTimeout(goalTimer);
  const p = scene.player;
  while (path?.steps.length) {
    const point = path.steps.shift();
    const dx = point.x - p.startX,
      dy = point.y - p.startY;
    const length = Math.hypot(dx, dy);
    if (length < 0.03) continue;
    // B118. Keep each leg inside the 14 s server limit even at a crouch.
    const stride = strideFactor(p);
    const speed = (p.sneaking ? 1.34 : 4.6) * stride;
    const fraction = Math.min(1, (11.5 * speed) / length);
    if (fraction < 1) path.steps.unshift(point);
    const x = Math.round(100 * (p.startX + dx * fraction)),
      y = Math.round(100 * (p.startY + dy * fraction));
    goal = {x, y};
    active = true;
    send({type: 'go', x, y});
    goalTimer = setTimeout(
      () => {
        if (path) {
          stop();
          hint('길이 막혀 있어요');
        }
      },
      // B132. Allow time for bracing after an attack and for the last step.
      1700 + (1000 * length * fraction) / speed
    );
    return;
  }
  if (path?.use) {
    if (path.use.type === 'door') send(path.use);
    else if (path.use.type === 'use') {
      send(path.use);
      if (path.door || path.passage) {
        // B120, B134. Keep the final walking step cancellable until the
        // server confirms arrival, even if the roof was our only goal.
        path.entering = path.use.leave ? 0 : path.use.target;
        active = true;
        goal = null;
        goalTimer = setTimeout(() => {
          if (path?.entering != null) {
            stop();
            hint('문 앞이 막혀 있어요');
          }
        }, 4400);
        return;
      }
    } else field.run(path.use);
  }
  active = false;
  cancelPath();
  refresh();
}
function startWalk(plan) {
  if (plan?.blocked) {
    hint('먼저 출입문을 열어주세요');
    return;
  }
  if (plan?.occupied) {
    hint('이미 운전자가 있어요');
    return;
  }
  if (!plan) {
    hint('가까운 빈 곳을 선택하세요');
    return;
  }
  if (plan.watch) hint('백신 좀비 방향으로 이동 · 6m 앞에서 정지');
  else if (plan.stock && plan.steps.length)
    hint(plan.stock.name + ' 찾으러 가는 중' + (plan.door ? ' · ' + plan.door : ''));
  else hint('');
  path = plan;
  nextStep();
  refresh();
}
function use() {
  if (!live || detail || field.open || !scene.player.hp || scene.player.pose) return;
  // B134. A latch does not release held steering or teleport the player.
  const door = scene.nearDoor();
  if (door) {
    if (path) stop();
    send({type: 'door', target: door.id, open: !door.open});
    return;
  }
  stop();
  const plan = scene.plan();
  if (!plan) {
    hint('출입구나 차량 가까이 이동하세요');
    return;
  }
  startWalk(plan);
}
function arrived(msg) {
  const p = scene.player;
  for (const e of msg.events ?? [])
    if (e.type === 'denied' && e.player === p.id && (e.reason <= 3 || (e.reason >= 27 && e.reason <= 29))) {
      if (path?.entering != null) reset();
      if (e.reason > 3) continue;
      cancelPath();
      hint(
        ['', '출입구나 차량 가까이 이동하세요', '이미 운전자가 있어요', '옆에 빈 공간이 필요해요'][e.reason]
      );
    }
  if (!goal || !msg.entities.some((e) => e.id === p.id) || p.vx || p.vy) return;
  if (Math.hypot(p.startX * 100 - goal.x, p.startY * 100 - goal.y) < 6) nextStep();
}

// B104. Steering uses the same held-key and timeout policy as walking.
function walk(horizontal, vertical) {
  if (!live || detail || field.open || !scene.player.hp || scene.player.pose > 1) return;
  const shift = keys.has('ShiftLeft') || keys.has('ShiftRight') || contact?.fast;
  sprint(!!(shift && (horizontal || vertical) && !driving() && !scene.player.pose));
  const brake = driving() && keys.has('Space');
  const dir = [driving(), horizontal, vertical, brake].join(',');
  if (dir === heading) return;
  heading = dir;
  cancelPath();
  scene.clear();
  const cmd = driving()
    ? {type: 'drive', throttle: -vertical, steer: horizontal, brake}
    : {type: 'walk', horizontal, vertical};
  send(cmd);
  clearInterval(held);
  active = !!(horizontal || vertical || brake);
  if (active) held = setInterval(() => send(cmd), 450);
  refresh();
}
function steer() {
  const list = new Set([...keys].map((code) => bindings[code]));
  walk(+list.has('right') - +list.has('left'), +list.has('down') - +list.has('up'));
}
function toggleMap(open) {
  if (!live && !detail) return;
  stop();
  if (open) {
    field.close(false);
    chat.deactivate();
  }
  detail = open;
  shade.hidden = !open;
  map.setAttribute('aria-expanded', String(open));
  map.setAttribute('aria-label', open ? '전체 지도 닫기' : '전체 지도 열기');
  map.title = open ? '지도 접기 (M)' : '전체 지도 (M)';
  refresh();
}
// B116. Pointer users expect Space to shove and Enter to chat immediately.
// Keep Tab/Enter/Space navigation on buttons for keyboard users.
function streetControl(button, activate) {
  button.addEventListener('click', (e) => {
    if (e.detail > 0) canvas.focus({preventScroll: true});
    activate();
  });
}
streetControl(map, () => toggleMap(!detail));
streetControl(shade, () => toggleMap(false));
streetControl(action, use);
for (const button of town.querySelectorAll('[data-key]')) {
  const key = button.dataset.key;
  const release = () => {
    button.classList.remove('pressed');
    if (keys.delete(key)) steer();
  };
  button.addEventListener('pointerdown', (e) => {
    if (!driving() || !live || detail) return;
    e.preventDefault();
    button.setPointerCapture(e.pointerId);
    button.classList.add('pressed');
    keys.add(key);
    steer();
  });
  for (const event of ['pointerup', 'pointercancel', 'lostpointercapture'])
    button.addEventListener(event, release);
  button.addEventListener('contextmenu', (e) => e.preventDefault());
}
function zoom(delta) {
  const amount = scene.scale(delta);
  refresh();
  plus.disabled = amount >= 1.9;
  minus.disabled = amount <= 0.72;
}
// B109, B110, B133. Local idle cadence is independent of the server tick.
// Weather can repaint at 30 Hz without redrawing the town or minimap.
const airStep = 1000 / 30;
let dirty = true,
  wake,
  nextDraw = 0,
  nextAir = 0;
function render(t) {
  frame = 0;
  if (!visible || document.hidden || closing || !scene.ready) return;
  if ((dirty || t >= nextDraw) && t - lastDraw >= 15) {
    dirty = scene.draw(t);
    lastDraw = t;
    nextDraw = Math.min(t + scene.idleInterval, scene.nextClock);
    nextAir = t;
  }
  // B110. Keep the deadline on the 30 Hz clock. Starting each interval
  // at the last paint halves the rate on displays just above 30 Hz.
  if (t + 1 >= nextAir) {
    const due = t - nextAir < airStep ? nextAir : t;
    nextAir = scene.paintAir(t) ? due + airStep : Infinity;
  }
  if (!live) return;
  // Use the display clock while rain or snow is visible. The main street
  // only follows visible patrols or the next lighting sample.
  if (dirty || nextAir !== Infinity) frame = requestAnimationFrame(render);
  else
    wake = setTimeout(
      () => {
        if (!frame) frame = requestAnimationFrame(render);
      },
      Math.max(1, nextDraw - t)
    );
}
function refresh() {
  dirty = true;
  clearTimeout(wake);
  if (!frame) frame = requestAnimationFrame(render);
}
// B149. Only join.js can start a new session. One recovery attempt is allowed
// after a live session is interrupted, never for a rejected initial handshake.
let arrivedInTown, returnHome;
export function enter(ready, leave) {
  if (!closing) return;
  arrivedInTown = ready;
  returnHome = leave;
  closing = false;
  status('loading', '연결 중');
  connect();
}
function backToLobby(message) {
  closing = true;
  if (document.fullscreenElement === town) document.exitFullscreen().catch(() => {});
  town.classList.remove('expanded');
  returnHome(message);
}
function connect() {
  clearTimeout(retry);
  if (closing) return;
  if (town.dataset.protocol !== protocol) {
    backToLobby('월드 설정 확인 필요');
    return;
  }
  const url = new URL('/_world/' + encodeURIComponent(town.dataset.room), location.href);
  url.protocol = location.protocol === 'https:' ? 'wss:' : 'ws:';
  let socket;
  try {
    socket = new WebSocket(url, protocol);
  } catch {
    backToLobby('서버에 연결할 수 없어요. 잠시 후 다시 시도해 주세요.');
    return;
  }
  const timeout = setTimeout(() => socket.close(), 12000);
  let invalid = false;
  live = false;
  ws = socket;
  codec = new WorldCodec();
  socket.binaryType = 'arraybuffer';
  socket.onmessage = (e) => {
    if (ws !== socket || closing) return;
    try {
      const msg = codec.decode(e.data);
      if (msg.type === 'schema') {
        chat.schema(msg);
        return;
      }
      const previous = scene.player;
      const seat = previous?.car?.id,
        sneaking = previous?.sneaking;
      const count = scene.update(msg);
      const stock = path?.stock;
      if (stock && !field.available(stock)) {
        stop(false);
        hint('물자가 사라졌어요 · 가방에서 다시 찾아보세요');
      } else if (seat !== scene.player.car?.id) {
        reset();
      } else if (
        path?.entering === scene.player.room &&
        scene.player.hp &&
        !scene.player.vx &&
        !scene.player.vy
      ) {
        // B134. A floor tag changes mid-stride. Finish stepping through
        // the door before planning the remaining trip among shelves.
        active = false;
        cancelPath();
        if (stock) startWalk(scene.planTo({kind: 'search', goals: [{x: stock.x, y: stock.y, stock}]}));
      } else if (goal && sneaking !== scene.player.sneaking) {
        // A changed pace invalidates the client deadline for this leg.
        path.steps.unshift({x: goal.x / 100, y: goal.y / 100});
        nextStep();
      }
      if (msg.type === 'welcome') chat.join(msg.id);
      for (const event of msg.events) chat.receive(event);
      arrived(msg);
      if (msg.type === 'welcome') {
        clearTimeout(timeout);
        live = true;
        arrivedInTown?.();
        arrivedInTown = undefined;
        scene.resume();
        scene.resize();
      }
      refresh();
      const text = count + '명 접속 중';
      if (presence.textContent !== text) status('live', text);
    } catch (error) {
      // A rejected schema or missing map needs a configuration fix.
      invalid = true;
      console.error('town', error);
      socket.close();
    }
  };
  socket.onclose = () => {
    clearTimeout(timeout);
    if (ws !== socket) return;
    const recover = live && !document.hidden;
    live = false;
    chat.disconnect();
    field.disconnect();
    if (detail) toggleMap(false);
    stop();
    scene.stop();
    if (closing) return;
    if (invalid || !recover) {
      backToLobby(invalid ? '마을 설정 확인 필요' : '접속이 끊겼어요. 다시 접속해 주세요.');
      return;
    }
    status('error', '다시 연결 중');
    retry = setTimeout(connect, 2800 + Math.random() * 1000);
  };
}

function fullState() {
  const full = !!document.fullscreenElement || town.classList.contains('expanded');
  expand.setAttribute('aria-pressed', String(full));
  expand.setAttribute('aria-label', full ? '전체 화면 종료' : '전체 화면');
  expand.title = full ? '전체 화면 종료 (Esc)' : '전체 화면 (F)';
  scene.resize();
  refresh();
}
async function toggleFull() {
  if (document.fullscreenElement) await document.exitFullscreen();
  else if (town.classList.contains('expanded')) town.classList.remove('expanded');
  else {
    try {
      await town.requestFullscreen();
    } catch {
      town.classList.add('expanded');
    }
  }
  fullState();
}
streetControl(expand, toggleFull);
document.addEventListener('fullscreenchange', fullState);
streetControl(minus, () => zoom(-0.16));
streetControl(plus, () => zoom(0.16));
canvas.addEventListener(
  'wheel',
  (e) => {
    if (!live || e.ctrlKey || e.metaKey || !(document.activeElement === canvas || document.fullscreenElement))
      return;
    e.preventDefault();
    zoom(e.deltaY > 0 ? -0.12 : 0.12);
  },
  {passive: false}
);

document.addEventListener('keydown', (e) => {
  if (field.dialogKey(e)) return;
  if (e.key === 'Escape' && detail) {
    e.preventDefault();
    toggleMap(false);
    return;
  }
  if (e.key === 'Escape' && town.classList.contains('expanded')) {
    town.classList.remove('expanded');
    fullState();
  }
  if (
    !live ||
    !visible ||
    !hotkeys ||
    e.altKey ||
    e.metaKey ||
    e.ctrlKey ||
    e.isComposing ||
    !(e.target instanceof Element) ||
    e.target.closest('input,textarea,a,summary,select,[contenteditable]') ||
    (!town.contains(e.target) && e.target.closest('button'))
  )
    return;
  if (chat.active) return;
  if (e.key === 'Escape' && path) {
    e.preventDefault();
    stop();
    return;
  }
  if (!detail && chat.enabled && e.key === 'Enter' && !e.repeat && !e.target.closest('button')) {
    e.preventDefault();
    chat.activate();
    return;
  }
  if (e.code === 'KeyM' && !e.repeat) {
    e.preventDefault();
    toggleMap(!detail);
    return;
  }
  if (detail) return;
  if (e.code === 'Space' && e.target.closest('button') && !driving() && scene.player.pose !== 1) return;
  if (field.key(e, scene.player)) return;
  if ((e.code === 'ShiftLeft' || e.code === 'ShiftRight') && !driving()) {
    if (!e.repeat && scene.player.hp && !scene.player.pose) {
      keys.add(e.code);
      if (active && !path) steer();
    }
    return;
  }
  if (scene.player.pose > 1 && scene.player.hp && bindings[e.code]) {
    e.preventDefault();
    return;
  }
  if (e.code === 'KeyE' && !e.repeat) {
    e.preventDefault();
    use();
    return;
  }
  if (bindings[e.code] || (driving() && e.code === 'Space')) {
    e.preventDefault();
    if (!keys.has(e.code)) {
      keys.add(e.code);
      steer();
    }
  } else if (e.code === 'KeyF' && !e.repeat) toggleFull();
  else if (e.key === '+' || e.key === '=') zoom(0.16);
  else if (e.key === '-') zoom(-0.16);
});
document.addEventListener('keyup', (e) => {
  if (e.code === 'KeyJ') field.release('keyboard');
  if (keys.delete(e.code) && (bindings[e.code] || e.code === 'Space' || (active && !path))) steer();
});
canvas.addEventListener('pointerdown', (e) => {
  if (
    !live ||
    detail ||
    field.open ||
    !scene.player.hp ||
    scene.player.pose > 1 ||
    e.button !== 0 ||
    contact ||
    (!e.isPrimary && e.pointerType !== 'touch')
  )
    return;
  // B106. Allow a tap or drag to replace the old order directly. Holding
  // still for longer cancels it, just like releasing a movement key.
  if (active && !driving()) {
    reset(true);
    goalTimer = setTimeout(() => walk(0, 0), 200);
  } else stop(false);
  canvas.focus({preventScroll: true});
  canvas.setPointerCapture(e.pointerId);
  contact = {id: e.pointerId, x: e.clientX, y: e.clientY, drag: false};
  if (e.pointerType === 'touch' && !driving()) {
    const bounds = canvas.getBoundingClientRect();
    stick.style.left = e.clientX - bounds.left + 'px';
    stick.style.top = e.clientY - bounds.top + 'px';
  }
});
canvas.addEventListener('contextmenu', (e) => {
  if (!live || detail || field.open || driving() || !scene.player.hp) return;
  e.preventDefault();
  // B127. At arm's length the two silhouettes can overlap completely.
  // A deliberate right click always pushes the actual holder.
  if (scene.player.pose === 1) return field.run({type: 'shove', target: 0});
  if (scene.player.pose) return;
  const target = scene.aim(e.clientX, e.clientY);
  if (target) field.run({type: 'shove', target: target.id});
  else hint('밀칠 상대를 우클릭하세요');
});
canvas.addEventListener('pointerleave', () => {
  if (scene.highlight(null)) refresh();
});
canvas.addEventListener('pointermove', (e) => {
  if (!contact && live && !detail && e.pointerType === 'mouse') {
    if (scene.highlight(e.clientX, e.clientY)) refresh();
    return;
  }
  if (contact?.id !== e.pointerId) return;
  const x = e.clientX - contact.x,
    y = e.clientY - contact.y;
  const radius = Math.hypot(x, y);
  if (e.pointerType === 'touch' && !driving() && (contact.drag || radius >= 10)) {
    // B116. A single local thumb guide, off until a drag actually starts.
    stick.hidden = false;
    // B132. A deliberate long drag sprints. Hysteresis avoids flicker.
    contact.fast = radius > (contact.fast ? 68 : 88);
    const k = radius < 10 ? 0 : Math.min(1, 25 / radius);
    stick.firstElementChild.style.transform =
      'translate(' + Math.round(x * k) + 'px,' + Math.round(y * k) + 'px)';
  }
  if (radius < 10) {
    if (contact.drag) walk(0, 0);
    return;
  }
  contact.drag = true;
  const axis = (a, b) => (Math.abs(a) > 0.41 * Math.abs(b) ? Math.sign(a) : 0);
  walk(axis(x, y), axis(y, x));
});
canvas.addEventListener('pointerup', (e) => {
  if (contact?.id !== e.pointerId) return;
  if (contact.drag || driving() || scene.player.pose) return stop(false);
  const replacing = active;
  reset();
  startWalk(scene.plan(e.clientX, e.clientY));
  if (replacing && !active) send({type: 'walk', horizontal: 0, vertical: 0});
});
canvas.addEventListener('lostpointercapture', (e) => {
  if (contact?.id === e.pointerId) stop();
});
canvas.addEventListener('pointercancel', stop);
window.addEventListener('blur', stop);
function rest() {
  stop();
  field.rest();
}
document.addEventListener('visibilitychange', () => (document.hidden ? rest() : refresh()));
new ResizeObserver(() => {
  scene.resize();
  refresh();
}).observe(town);
new IntersectionObserver(
  ([entry]) => {
    // B116. Never keep fighting or capture page scrolling over the post list.
    const listening = entry.isIntersecting && entry.intersectionRatio >= 0.5;
    if (!listening && hotkeys) {
      field.close(false);
      chat.deactivate();
      rest();
    }
    hotkeys = listening;
    visible = entry.isIntersecting && entry.intersectionRatio >= 0.12;
    if (visible) refresh();
    else if (active) rest();
  },
  {threshold: [0, 0.12, 0.5, 1]}
).observe(town);
window.addEventListener('pagehide', () => {
  closing = true;
  status('idle', '접속 대기');
  stop();
  clearTimeout(retry);
  clearTimeout(wake);
  cancelAnimationFrame(frame);
  frame = 0;
  live = false;
  ws?.close();
});
