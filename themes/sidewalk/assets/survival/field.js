// B111–B134. A projection of the shared simulation. Never invent damage or
// loot in this browser. Only velocity, timers and short-lived effects advance.
import {project, clamp, disk, rectangle as rect} from '../projection.js';
import {actionMs, contactMs, recoveryMs, groundMove, STOMP, SLAM} from '../combat.js';
import {survivorPalette} from '../walker.js';
import {animateWalker, prepareStrike} from '../gait.js';
import {floorHit} from './fall.js';
import {drawInfected, collapsed, markCollapse} from './infected.js';
import {items, paintSupply, paintRelay, countOf} from './items.js';
import {crossingAt} from './passage.js';
import {updatePane} from './breach.js';
import {acrossDoor} from '../streets.js';
import {updateDoor} from '../doors.js';
import {woundName} from './health.js';
import {createHud, denial} from './hud.js';
import {createEffects} from './effects.js';
import {soundBoard} from './sound.js';
import {createRally} from './rally.js';

const dist = (a, b) => (a.x - b.x) ** 2 + (a.y - b.y) ** 2;
const breeds = ['', '배회 좀비', '질주 좀비', '중장 좀비', '백신 좀비', '감염된 생존자'];
const nearby = (x, y, v) => x >= v.x - 40 && x <= v.x + v.w + 40 && y >= v.y - 26 && y <= v.y + v.h + 76;
// B143. A miss has only the wind-up. Neither impact nor crunch is
// inferred from a nearby target without the server's contact event.
const contacts = ['', 'shove', 'punch', 'hit', '', 'hit', 'snap', 'stomp', 'slam'];
const isPart = (o) => o.item >= 5 && o.item <= 7;
function face(a, b) {
  if (!a || !b) return;
  const dx = b.x - a.x,
    dy = b.y - a.y;
  if (Math.abs(dx) + Math.abs(dy) < 0.02) return;
  a.lookX = dx - dy;
  a.lookY = (dx + dy) * 0.5;
}
function ground(row) {
  const x = row.x / 100,
    y = row.y / 100,
    [u, v] = project(x, y);
  return {room: 0, ...row, x, y, u, v};
}
// B133. The matching bounded walk lives in server/hunt.lua. Both phases
// complete a whole number of cycles before the ten-minute clock wraps.
function wanderOffset(z, elapsed) {
  const phase = ((Math.PI * 2) / 600) * elapsed;
  const a = 41 + (z.id % 17);
  const s = 0.5 - 0.35 * Math.cos(a * phase) - 0.15 * Math.cos((a * 2 + 5) * phase);
  const side = z.curve ? 0.8 * s * (1 - s) * Math.sin((a + 3 + (z.id % 7)) * phase + (z.id % 13)) : 0;
  return [s * z.rx - side * z.ry, s * z.ry + side * z.rx];
}
function step(z, t, dt, view, still, clock) {
  const crossing = z.mode === 8 || z.mode === 9;
  const sec = crossing
    ? clamp((t - z.since) * 0.001, 0, 1)
    : still
      ? 0
      : clamp((t - z.stamp) * 0.001, 0, 0.88);
  const progress = crossing ? sec * sec * (3 - 2 * sec) : sec;
  let x = z.startX + z.vx * progress,
    y = z.startY + z.vy * progress;
  if (z.roaming) {
    const age = clock - z.began;
    const [dx, dy] = wanderOffset(z, age);
    x += dx;
    y += dy;
    // Follow the tangent through a turn instead of flipping in place.
    const [nextX, nextY] = wanderOffset(z, age + 0.16);
    const u = nextX - dx,
      v = nextY - dy;
    if (Math.abs(u) + Math.abs(v) > 0.004) {
      z.lookX = u - v;
      z.lookY = (u + v) * 0.5;
    }
  }
  z.crossing = crossing ? sec : 0;
  const px = z.x,
    py = z.y;
  const blend = crossing || z.roaming ? 1 : 1 - Math.exp(-dt * 19);
  z.x = Math.abs(px - x) < 0.003 ? x : px + (x - px) * blend;
  z.y = Math.abs(py - y) < 0.003 ? y : py + (y - py) * blend;
  [z.u, z.v] = project(z.x, z.y);
  if (!nearby(z.u, z.v, view)) {
    z.gait = null;
    return 0;
  }
  const moving = animateWalker(z, dt, Math.hypot(z.x - px, z.y - py), still);
  if (z.roaming) return 3;
  const busy =
    moving ||
    z.x !== x ||
    z.y !== y ||
    ((z.vx || z.vy) && sec < 0.88) ||
    z.mode === 10 ||
    z.mode === 12 ||
    z.mode === 13 ||
    z.mode === 7 ||
    z.mode === 14 ||
    crossing ||
    (z.mode !== 0 && t - z.since < 710) ||
    t - z.blowAt < 380 ||
    t - z.hitAt < 380;
  return busy ? 2 : 1;
}
export function createField(root, controls) {
  const infected = new Map(),
    goods = new Map(),
    visible = [],
    mission = new Map();
  const play = soundBoard(root.querySelector('#game-audio'));
  const rally = createRally(root, controls, play);
  const fx = createEffects(),
    hud = createHud(root, {...controls, run, hold, release, toggleStep, honk, cross});
  let me,
    people,
    cars,
    relay,
    town,
    offer,
    hover,
    online = false;
  let power = 100,
    spent = 0,
    ready = 0,
    started = 0,
    queue,
    resting = true;
  let held, buffered, marked, previousFoe, casualty, physical, passage;
  function clearQueue() {
    clearTimeout(queue);
    queue = buffered = undefined;
  }
  function release(source) {
    if (source && held !== source) return;
    held = previousFoe = null;
  }
  function hold(source) {
    if (held || !online || !me?.hp || me.pose || me.car || hud.open) return;
    held = source;
    run({type: 'strike', target: 0});
  }
  function toggleStep() {
    if (!online || !me.hp || me.pose || me.car) return;
    if (controls.send({type: 'sneak', enabled: !me.sneaking})) resting = false;
  }
  function honk() {
    if (online && me.car && !(performance.now() < me.car.hornUntil)) controls.send({type: 'horn'});
  }
  function interrupt(drag = false) {
    release();
    clearQueue();
    controls.interrupt(drag);
  }
  function cross() {
    if (!online || !passage || me.pose || me.car || !me.hp || hud.open) return;
    const cmd = {type: 'cross', target: passage.id, smash: !!passage.glass};
    controls.stop();
    run(cmd);
  }
  function run(cmd) {
    if (!online || !me || me.car || (!me.hp && cmd.type !== 'recover')) return;
    if (me.pose && me.hp && !(me.pose === 1 && cmd.type === 'shove')) return;
    if (cmd.type === 'guide') {
      hud.tab('mission');
      return;
    }
    const t = performance.now();
    if (buffered && cmd.type === 'strike' && buffered.type !== 'strike') return;
    clearQueue();
    if (t < ready && me.hp) {
      // B127. A held key cannot automate the struggle. A fresh push
      // just before recovery may be buffered, never an entire sequence.
      if (me.pose === 1 && ready - t > 230) return;
      // Buffer only the most recent press. Holding a button never floods
      // the socket and a pickup following a swing cannot vanish silently.
      buffered = cmd;
      queue = setTimeout(() => run(cmd), Math.ceil(ready - t) + 5);
      return;
    }
    if (!controls.send(cmd)) return;
    resting = false;
    const move = cmd.type === 'shove' ? 1 : cmd.type === 'strike' ? (me.gear >>> 12 ? 3 : 2) : 0;
    started = t;
    const crossing =
      cmd.type === 'cross' && (cmd.smash ? recoveryMs[me.gear >>> 12 ? 3 : 2] : passage?.pane ? 1380 : 1160);
    ready = t + (crossing || recoveryMs[move] || 160) + 42;
    controls.refresh();
  }
  function reset() {
    play.clear();
    release();
    clearQueue();
    infected.clear();
    goods.clear();
    mission.clear();
    visible.length = 0;
    offer = hover = relay = passage = physical = undefined;
    fx.reset();
    rally.clear(true);
    ready = spent = started = 0;
    power = 100;
    resting = true;
    online = true;
    hud.connect();
  }
  function object(id) {
    return people.get(id) ?? infected.get(id) ?? (relay?.id === id ? relay : goods.get(id));
  }
  // B143. Client audio is optional and independent of what the AI hears.
  function cue(key, p, priority = false, delay = 0) {
    if (controls.visible() && me && p) play.at(key, me, p, town.buildings, priority || p === me, delay);
  }
  function swish(move, a) {
    if (move !== 1 && move !== STOMP) cue('swing', a, a === me, Math.max(0, contactMs[move] - 113) * 0.001);
  }
  // B122. Share one start signal. All intervening bones are local.
  function wind(e, t) {
    const a = people.get(e.actor),
      b = object(e.target) ?? town.buildings.get(e.target)?.pane;
    if (!a || !b) return;
    a.actAt = t;
    a.move = a.windingMove = e.move;
    face(a, b);
    // B141. Plant and turn before the existing impact deadline.
    prepareStrike(a, b);
    // B140. Keep the event target through the downswing. The server
    // owns both the move and the instant at which it can connect.
    a.swingTarget = b.id;
    a.swingDistance = Math.sqrt(dist(a, b));
    if (a === me) {
      previousFoe = held && b.kind === 'infected' && e.move !== 1 ? b : null;
      if (groundMove(e.move)) ready = Math.max(ready, started + recoveryMs[e.move] + 42);
      power = e.energy;
      spent = t;
    }
    swish(e.move, a);
  }
  function applyImpact(e, t) {
    const a = object(e.actor),
      b = object(e.target);
    if (!a) return;
    if (e.move < 4 || groundMove(e.move)) {
      const prepared = a.windingMove === e.move && t - a.actAt < actionMs[e.move];
      a.windingMove = 0;
      a.move = e.move;
      // A network correction must not visibly play a swing backwards.
      // A late observer can still see the follow-through on a confirmed hit.
      if (prepared) a.actAt = Math.min(a.actAt, t - contactMs[e.move]);
      else {
        a.actAt = t - (b ? contactMs[e.move] : 0);
        a.swingTarget = b?.id;
        a.swingDistance = b ? Math.sqrt(dist(a, b)) : 1;
        face(a, b);
        if (b) prepareStrike(a, b);
        else swish(e.move, a);
      }
      if (a === me) {
        spent = t;
        power = e.energy;
        if ((e.move === 3 || e.move === SLAM) && b && !countOf(a.gear, 4))
          hud.message('방망이가 부러졌어요 · 맨손으로 전환');
      }
    }
    if (e.move === 4) a.blowAt = t;
    if (b && (e.damage || e.move === 1)) {
      if (e.move === 1) {
        if (b.kind === 'infected' && b.mode === 10) b.resistAt = t;
        else {
          b.hitAt = t;
          b.pushAt = t;
          // A pushed body recoils away from the contact, facing the pusher.
          if (!b.vx && !b.vy) face(b, a);
        }
      } else b.hitAt = t;
    }
    const critical = b === me && e.damage && b.hp > 0 && b.hp <= 30;
    const source = e.move === 5 && a.car ? {x: a.car.startX, y: a.car.startY, room: 0} : a;
    if (b) {
      const contact = e.move === 4 ? (e.damage >= 17 ? 'bite' : 'claw') : contacts[e.move];
      if (contact) cue(contact, e.move === 5 ? source : b, b === me || a === me);
    }
    if (critical) cue('low', b);
    fx.impact(source, b, e, me, t);
  }
  function applyField(e, t) {
    const a = people.get(e.actor),
      b = people.get(e.target),
      k = e.value;
    if (!a) return;
    const own = a === me;
    // B123, B124. The server tells us about new wounds even if a second
    // strike damages the same part and its packed chart hasn't changed.
    if (e.code === 16) {
      if (own) {
        power = k;
        spent = t;
      }
      cue('vault', a, own);
      return;
    }
    if (e.code === 15) {
      if (own) {
        if (k === 1) hud.message('백신이 떨어졌어요 · G로 줍기', '백신이 떨어졌어요 · 가까이서 줍기');
        else if (k === 2) hud.message('백신 발견 · 바닥에 자리가 나면 떨어져요');
        else hud.message('백신이 없었어요 · H로 다음 위치 찾기', '백신이 없었어요 · 체력 표시를 눌러 찾기');
      }
      const carrier = infected.get(e.target);
      if (carrier && k === 1) {
        fx.field(carrier, t, 11);
        cue('vial', carrier, own);
      }
      return;
    }
    if (e.code === 14) {
      if (own && a.hp) {
        // B138. Exposure is decided on the server, independently of the wound site.
        const exposed = (k & 32) !== 0 || (k & 3) === 3;
        const injury = woundName(k & 31) + (exposed ? ' · 좀비 감염' : '');
        if (a.pose === 1) hud.message(injury + ' · 밀쳐서 탈출');
        else hud.message(injury + ' · H로 확인', injury + ' · 체력 표시 터치');
      }
      return;
    }
    if (e.code === 13) {
      if (own) cue('low', a, true);
      return;
    }
    if (e.code === 12) {
      if (b) {
        fx.field(b, t, 11, '해독');
        cue('heal', b, b === me);
      }
      if (b === me) hud.message('감염 해소' + (b.body ? ' · 상처는 별도로 확인하세요' : ''));
      return;
    }
    // B118. Keep the pulse at the point where the sound was made.
    if (e.code === 11) {
      const car = cars.get(e.target);
      if (car) {
        car.hornUntil = t + 8000;
        const at = {x: car.startX, y: car.startY, room: 0};
        fx.horn(at, t);
        cue('horn', at, own);
      }
      if (own) hud.message('경적 · 4초간 좀비 유인');
      return;
    }
    const holder = e.code === 6 ? b : a;
    if (!holder) return;
    const title = items[k]?.title;
    let message, touchHint;
    switch (e.code) {
      case 1:
        fx.field(a, t, k);
        if (k === 11) {
          message = '백신 +1 · 5번으로 사용';
          touchHint = '백신 +1 · 건강 탭에서 사용';
        } else message = title + (k >= 5 && k <= 7 ? ' · 방송 부품 수집' : k === 4 ? ' 장착' : ' +1');
        if (!own && k >= 5 && k <= 7) hud.message('동료가 ' + title + ' 부품을 찾았어요');
        break;
      case 2:
        message = title + ' 놓음';
        break;
      case 3:
      case 4:
        message = e.code === 3 ? (k ? '구급상자 · 체력 +' + k : '상처 처치 완료') : '기력 +' + k;
        fx.field(a, t, null, k ? '+' + k : '처치 완료');
        if (own && e.code === 4) power = 100;
        break;
      case 5:
        message = '자명종 설치 · 7초간 유인';
        break;
      case 6:
        if (b === me) {
          power = 100;
          hud.message('동료가 구조했어요 · 3초간 보호');
        }
        message = '동료 구조 · 체력 55';
        fx.field(b, t, null, '+55');
        break;
      case 8:
        message = '철사 덫 설치 · 30초간 유지';
        break;
      case 9:
        message = '방망이 수리 · 내구도 +' + k;
        break;
      case 10:
        message = '철사 덫 작동 · ' + k + '마리 저지';
        break;
      case 7:
        // A cross-town respawn is a cut, never a sprint through walls.
        a.x = a.startX;
        a.y = a.startY;
        a.gait = null;
        if (own) {
          power = 100;
          interrupt();
          controls.recenter();
        }
        message = '사거리에서 다시 시작합니다';
        break;
    }
    if (own) {
      if (hud.open && [3, 4, 5, 8].includes(e.code) && !hud.examining) hud.close();
      hud.message(message, touchHint);
    }
    cue(
      ['', 'pickup', 'drop', 'heal', 'heal', 'bell', 'heal', 'heal', 'drop', 'pickup', 'snap'][e.code],
      holder
    );
  }
  function radio(row, t) {
    const prev = relay?.stage;
    relay = Object.assign(relay ?? {}, ground(row), {name: '한빛사거리 송신기', deadline: t + row.remaining});
    if (prev === undefined || prev !== row.stage) relay.announced = row.remaining <= 17000;
    if (prev === undefined || prev === row.stage) return;
    if (row.stage === 2) {
      power = 100;
      if (controls.visible()) play('win');
      hud.message('방송 성공 · 체력과 기력 회복 · 90초간 주변 안전');
    } else if (row.stage === 1) {
      if (controls.visible()) play('radio');
      hud.message('방송 시작 · 송신기를 30초 동안 지키세요');
    } else if (row.stage === 3) {
      if (controls.visible()) play('low');
      hud.message('송신기 파손 · 12초 뒤 재시도');
    } else hud.message(prev === 2 ? '새 부품이 다른 건물에 도착했어요' : '송신기 수리 완료');
  }
  let phase = 0,
    roamingVisible = false;
  function enemy(row, t) {
    const {id, x, y, vx, vy, mode, hp, breed, focus} = row;
    let z = infected.get(id);
    if (!z || (!z.hp && hp)) {
      z = {...ground(row), name: breeds[breed], since: t, lookX: Math.cos(id), lookY: Math.sin(id) * 0.5};
      // B139. A late observer sees the body on the pavement immediately.
      if (mode === 11) z.since = t - 650;
      infected.set(id, z);
    }
    if (mode === 13 && !z.coat) {
      z.owner = focus;
      z.coat = survivorPalette(focus, focus === me.id)[0];
      const old = people.get(focus);
      if (old) {
        z.lookX = old.lookX;
        z.lookY = old.lookY;
      }
    }
    // B139. Preserve the previous floor phase before overwriting its clock.
    if (z.hp && !hp) markCollapse(z, t);
    if (z.mode !== mode) {
      z.since = t;
      if (mode === 10) cue('grab', z, focus === me.id);
      if (mode === 11) cue('fall', z);
      if (mode === 9) cue('vault', z);
      if (mode === 7) {
        const pane = town.buildings.get(focus)?.pane;
        if (pane) pane.threat = t + 1220;
        if (me.room === focus) hud.message('창밖에 좀비가 있어요 · 침입 주의');
      }
    }
    z.roaming = !!(row.wander && !mode && hp);
    if (z.roaming) {
      z.curve = !!(row.wander & 0x80000000);
      z.began = ((row.wander >>> 16) & 32767) * 0.02;
      z.rx = (((row.wander >>> 8) & 255) - 128) * 0.01;
      z.ry = ((row.wander & 255) - 128) * 0.01;
    }
    Object.assign(z, {
      startX: x / 100,
      startY: y / 100,
      vx: vx / 100,
      vy: vy / 100,
      stamp: t,
      hp,
      mode,
      room: row.room,
      focus,
    });
    if (mode === 10) face(z, people.get(focus));
    else if (vx || vy) {
      z.lookX = vx - vy;
      z.lookY = (vx + vy) * 0.5;
    } else if (mode === 7) face(z, town.buildings.get(focus)?.pane);
    else if (mode === 14) face(z, town.buildings.get(focus)?.gate);
    else if (focus && mode !== 13) face(z, object(focus));
  }
  let effort;
  function sync(msg, actors, player, vehicles, layout, t) {
    cars = vehicles;
    me = player;
    people = actors;
    town = layout;
    if (msg.type === 'welcome') reset();
    // B132. Only transitions settle stamina. Never restart this clock
    // on a position correction, another visitor's action or a chat line.
    if (msg.type === 'welcome' || me.effort !== effort) {
      effort = me.effort;
      power = effort & 127;
      spent = t;
    }
    for (const row of msg.entities) {
      if (row.kind === 'sky') phase = row.beat * 0.01 - t * 0.001;
      else if (row.kind === 'infected') enemy(row, t);
      else if (row.kind === 'building') {
        const r = town.buildings.get(row.id);
        updatePane(r, row, msg.type === 'welcome', t, me, cue, hud.message);
        updateDoor(r, row, msg.type === 'welcome', t, me, cue, hud.message);
      } else if (row.kind === 'supply') {
        const o = Object.assign(goods.get(row.id) ?? {}, ground(row), {name: items[row.item].title});
        goods.set(row.id, o);
        if (isPart(o)) {
          mission.set(o.item, o);
          hud.destination(o.item, town.buildings.get(o.room));
        }
      } else if (row.kind === 'relay') radio(row, t);
    }

    if (!relay) throw new Error('Missing broadcast station');
    // Interrupt active targeting, a click-to-walk path and inventory
    // as soon as the server establishes a hold. Never restart an old J.
    if (physical !== me.pose) {
      const prior = physical;
      physical = me.pose;
      if (physical && physical !== 6) {
        interrupt(physical === 1);
        hud.close();
        if (physical === 1) {
          started = ready = 0;
          resting = false;
        }
        if (physical === 2) cue('fall', me, true);
      } else if (prior === 5 && me.hp) {
        // B129. Buffer an immediate return until both feet clear the sill.
        ready = Math.max(ready, t + 180);
      } else if (prior === 1 && me.hp) {
        clearQueue();
        hud.message('손아귀에서 벗어났어요');
      }
    }
    for (const p of people.values()) {
      if (p.pose === 1) face(p, infected.get(p.link));
    }
    for (const e of msg.events ?? []) {
      if (e.type === 'denied' && e.player === me.id) {
        if (e.reason === 6) previousFoe = null;
        if (denial[e.reason]) hud.message(denial[e.reason]);
      }
      if (e.type === 'rally') rally.receive(e, me, town, t);
      if (e.type === 'field') applyField(e, t);
      if (e.type === 'wind') wind(e, t);
      if (e.type === 'impact') applyImpact(e, t);
    }
    // B117. Render the final trap impact before forgetting its origin.
    for (const id of msg.removed) {
      goods.delete(id);
      infected.delete(id);
    }
    if (!me.hp && me.fellAt === t) {
      interrupt();
      hud.close();
    }
    if (me.vx || me.vy) resting = false;
    if (me.car) {
      release();
      clearQueue();
    }
  }

  function prompt() {
    if (me.car || !me.hp || me.pose || !online || controls.routing()) {
      hud.rescue(0);
      return;
    }
    casualty = null;
    let nearest,
      rank = Infinity;
    for (const b of people.values()) {
      if (b.hp || b.pose === 7 || b === me || !acrossDoor(town, me, b) || b.car) continue;
      const d = dist(b, me);
      if (d < rank) {
        casualty = b;
        rank = d;
      }
    }
    const carrying = countOf(me.gear, 1) > 0;
    const ready = carrying && rank <= 4;
    hud.rescue(casualty && !ready ? Math.max(1, Math.round(Math.sqrt(rank))) : 0, carrying);
    if (ready) return casualty;
    rank = Infinity;
    for (const o of goods.values()) {
      if (!o.amount || o.item === 8 || o.item === 10 || !acrossDoor(town, me, o)) continue;
      const d = dist(o, me);
      if (d > 1.95 ** 2) continue;
      const capped = !isPart(o) && countOf(me.gear, o.item, me.vials) + o.amount > items[o.item].limit;
      const score = d + (isPart(o) ? -10 : capped ? 10 : 0);
      if (score < rank) {
        rank = score;
        nearest = o;
      }
    }
    if (
      !me.room &&
      dist(me, relay) <= 2.15 ** 2 &&
      relay.stage === 0 &&
      (relay.parts === 7 || !nearest || rank > 4)
    )
      return relay;
    return nearest;
  }
  function describe(o) {
    if (!o) return;
    const key = o.kind + o.id;
    switch (o.kind) {
      case 'player':
        return {key, cmd: {type: 'aid', target: o.id}, icon: 1, label: '동료 구조'};
      case 'supply':
        return {key, cmd: {type: 'take', target: o.id}, icon: o.item, label: o.name + ' 줍기'};
      case 'infected':
        return {key, cmd: {type: 'strike', target: o.id}};
      case 'relay': {
        const start = relay.parts === 7 && !relay.stage;
        return {
          key: key + start,
          cmd: {type: start ? 'signal' : 'guide'},
          label: start ? '방송 시작' : '방송 부품 확인',
        };
      }
    }
  }
  function fight(t, energy) {
    const weapon = !!(me.gear >>> 12);
    marked = null;
    if (me.car || !me.hp || me.pose) {
      hud.fight(false, false, false);
      return;
    }
    const reach = weapon ? 2.23 : 1.62;
    let closest = Infinity,
      previousDistance = Infinity;
    for (const z of visible) {
      if (z.kind !== 'infected' || z.hp === 0 || !acrossDoor(town, me, z)) continue;
      const d = dist(me, z);
      if (z === previousFoe) previousDistance = d;
      if (d < closest) {
        closest = d;
        marked = z;
      }
    }
    // B141. A second pursuer can pass the first by just a few cm after
    // recoil. Avoid whipping around on held input. Allow a clear threat,
    // a released key or a lost target to switch immediately. Leave a
    // margin for a stale position near maximum reach.
    if (
      previousFoe &&
      previousDistance <= (reach - 0.14) ** 2 &&
      previousDistance <= (Math.sqrt(closest) + 0.32) ** 2
    ) {
      marked = previousFoe;
      closest = previousDistance;
    } else previousFoe = null;
    const strike = closest <= reach ** 2;
    const push = closest <= 1.74 ** 2 && (marked.mode < 11 || marked.mode === 14);
    if (!strike && !push) marked = null;
    hud.fight(!!held, strike, push);
    if (held && strike && !queue && t >= ready && energy >= (weapon ? 24 : 17)) {
      // B133. A rendered pursuer moves between AI samples. Avoid spending
      // an entire swing on the leading edge of an extrapolated position.
      // Manual taps still act immediately, including deliberate misses.
      const lead = Math.min((t - marked.stamp) * 0.001, 0.2);
      const dx = marked.x - me.x,
        dy = marked.y - me.y;
      const behind = (dx - lead * marked.vx) ** 2 + (dy - lead * marked.vy) ** 2;
      if (behind <= reach ** 2) run({type: 'strike', target: previousFoe?.id ?? 0});
    }
    // A tapped enemy may have moved toward us since the path was made.
    const action = controls.routing();
    if (action?.type === 'strike') {
      const target = infected.get(action.target);
      if (!target?.hp || !acrossDoor(town, me, target)) controls.stop();
      else if (dist(me, target) < (reach - 0.13) ** 2) {
        controls.stop();
        run(action);
      }
    }
  }
  function frame(t, dt, view, still, pointer) {
    let animate = false;
    hover = pointer;
    rally.refresh(t, people);
    visible.length = 0;
    roamingVisible = false;
    const clock = t * 0.001 + phase;
    for (const z of infected.values()) {
      if (!z.hp && !(t - z.fellAt < 4700)) continue;
      const state = step(z, t, dt, view, still, clock);
      if (state === 3) roamingVisible = true;
      if (state) visible.push(z);
      if (state === 2 || (!z.hp && state && t - z.fellAt > 3860)) animate = true;
    }
    for (const o of goods.values()) {
      if (!o.amount || !nearby(o.u, o.v, view)) continue;
      if (o.room && me.room !== o.room && !town.buildings.get(o.room)?.revealed) continue;
      visible.push(o);
      if (o.item === 8) animate = true;
    }
    if (nearby(relay.u, relay.v, view)) {
      visible.push(relay);
      if (relay.stage === 1) animate = true;
    }
    const carrier = controls.watch();
    if (carrier && (!carrier.hp || carrier.room !== me.room || dist(me, carrier) < 36)) {
      // Stop navigation without releasing a held attack key.
      controls.stop(false);
      hud.message(
        !carrier.hp
          ? '백신 좀비가 쓰러졌어요'
          : carrier.room !== me.room
            ? '백신 좀비가 건물을 드나들었어요'
            : '백신 좀비 접근 · 청록색 십자가'
      );
    }
    // B129. Offer exactly the action the nearby obstacle supports.
    passage =
      online && me.hp && !me.pose && !me.car && !controls.routing() ? crossingAt(town, me) : undefined;
    hud.passage(passage);
    const next = prompt();
    if (offer !== next || next === relay) {
      offer = next;
      hud.offer(describe(next));
    }
    if (!online) return false;
    if (controls.visible()) play.update(me, infected, town.buildings);
    const amount = clamp(power + Math.floor((t - spent) * (me.sprinting ? -0.021 : 0.018)), 0, 100);
    fight(t, amount);
    // B115. One countdown alert on the shared phase clock. Hidden tabs
    // do not need another timer or round trip for this warning.
    if (relay.stage === 1 && !relay.announced && relay.deadline - t <= 20000) {
      relay.announced = true;
      if (relay.deadline - t > 17000 && controls.visible()) {
        hud.message('두 번째 무리가 곧 도착해요');
        play('radio');
      }
    }
    hud.update(me, relay, t, amount, started, ready);
    for (const p of people.values()) {
      if (p.car || p.room !== me.room || !nearby(p.u, p.v, view)) continue;
      if (
        t - p.actAt < actionMs[p.move] + 34 ||
        t - p.hitAt < 365 ||
        t - p.fellAt < 540 ||
        (p.pose && p.pose !== 7)
      ) {
        animate = true;
        break;
      }
    }
    return animate || ready > t;
  }
  function paint(c, p, t, reduced) {
    const hot = p === offer || p === hover || p === marked;
    switch (p.kind) {
      case 'infected':
        if (!p.hp) c.globalAlpha = clamp((p.fellAt + 4700 - t) / 840, 0, 1);
        drawInfected(c, p, t, reduced, hot);
        break;
      case 'supply':
        paintSupply(c, p, reduced ? 0 : t, hot);
        break;
      case 'relay':
        if (!me.car && !me.room && Math.abs(me.u - p.u) < 22 && me.v <= p.v && p.v - me.v < 46)
          c.globalAlpha = 0.34;
        paintRelay(c, p, reduced ? 0 : t);
        break;
      default:
        collapsed(c, p, t, p === me, reduced);
    }
  }
  function markers(c, pt, room, full) {
    c.save();
    rally.map(c, pt, room, full);
    if (!room || full) {
      const [rx, ry] = pt(relay.x, relay.y);
      disk(c, '#102f3a', rx, ry, full ? 6 : 4.6);
      disk(c, '#83e5ff', rx, ry, full ? 4.6 : 3.45);
      disk(c, '#15242e', rx, ry, full ? 2.7 : 1.95);
    }
    for (const z of infected.values()) {
      if (!z.hp || (!full && z.room && !town.buildings.get(z.room)?.revealed)) continue;
      const [x, y] = pt(z.x, z.y),
        r = full ? 3.15 : 2.05;
      disk(c, '#571e2a', x, y, r + 1);
      disk(c, '#ff6b55', x, y, r);
      if (z.breed === 4) {
        disk(c, '#102d34', x, y, r + 1.6);
        rect(c, '#70ffed', x - r - 0.6, y - 1, 2 * r + 1.2, 2);
        rect(c, '#70ffed', x - 1, y - r - 0.6, 2, 2 * r + 1.2);
      }
    }
    for (const o of goods.values()) {
      if (o.item !== 11 || !o.amount || (room && !full && o.room !== room.id)) continue;
      const [x, y] = pt(o.x, o.y);
      disk(c, '#183d45', x, y, 5);
      disk(c, '#6affee', x, y, 3.5);
      rect(c, '#14323f', x - 1.5, y - 1.5, 3, 3);
    }
    for (const o of mission.values()) {
      if (!o.amount || (room && !full && o.room !== room.id)) continue;
      const [x, y] = pt(o.x, o.y),
        r = full ? 4.4 : 3;
      c.save();
      c.translate(x, y);
      c.rotate(Math.PI / 4);
      rect(c, '#392e20', -r - 1, -r - 1, 2 * r + 2, 2 * r + 2);
      rect(c, '#ffe579', -r, -r, 2 * r, 2 * r);
      c.restore();
    }
    for (const p of people.values()) {
      if (p.hp || p.pose === 7 || p === me || (!full && p.room !== me.room)) continue;
      const [x, y] = pt(p.x, p.y);
      disk(c, '#123f38', x, y, 5.8);
      rect(c, '#96ffcd', x - 4, y - 1.3, 8, 2.6);
      rect(c, '#96ffcd', x - 1.3, y - 4, 2.6, 8);
    }
    c.restore();
  }
  // B136. Scene order decides which overlapping target is on top.
  function hit(o, u, v, aim = false) {
    if (o === me || o.car || o.hp === 0 || o.item === 8 || o.item === 10 || o.amount === 0) return false;
    const low = o.kind === 'supply';
    if (aim ? low || o === relay : o.kind === 'player') return false;
    if ((o.mode >= 11 && o.mode <= 13) || o.pose === 2 || o.pose === 3) {
      return floorHit(o, u - o.u, v - o.v) && acrossDoor(town, me, o);
    }
    const dx = u - o.u,
      dy = (v - o.v + (low ? 7 : 17)) * (low ? 1 : 0.6);
    if (dx * dx + dy * dy >= (o === relay ? 17 : low ? 11 : 13) ** 2) return false;
    return acrossDoor(town, me, o);
  }
  function targetOf(part) {
    if (me.car) {
      hud.message('먼저 차에서 내려주세요');
      return;
    }
    if (part?.kind === 'rally') {
      if (!me.hp) {
        hud.message('구조를 받거나 다시 시작한 뒤 이동할 수 있어요');
        return;
      }
      if (me.room === part.room) return part;
      if (me.room) {
        hud.message('문을 열고 밖으로 이동하세요');
        return;
      }
      return town.buildings.get(part.room);
    }
    if (part === 'aid') {
      if (!casualty || casualty.hp || !people.has(casualty.id)) return;
      if (countOf(me.gear, 1)) return casualty;
      return search(1, true);
    }
    if (part?.kind === 'search') return search(part.item);
    const target = part ? mission.get(part) : relay;
    if (!target || (!target.amount && part)) {
      hud.message('이미 모은 부품이에요');
      return;
    }
    if (me.room !== target.room) {
      if (me.room) {
        hud.message('문을 열고 밖으로 이동하세요');
        return;
      }
      return town.buildings.get(target.room);
    }
    return target;
  }
  // B120. Build endpoints only on request. A street route may include
  // entering a store, but never leads someone out of a shelter by surprise.
  function search(item, rescue = false) {
    const goals = [];
    for (const stock of goods.values()) {
      if (stock.item !== item || !stock.amount) continue;
      if (stock.room === me.room) goals.push({x: stock.x, y: stock.y, stock});
      else if (!rescue && !me.room) {
        const home = town.buildings.get(stock.room);
        goals.push({...home.landing(0.79), stock});
      }
    }
    if (goals.length) return {kind: 'search', goals};
    // B124. Prefer any actual vial. Otherwise walk only to the edge
    // of the carrier's detection radius. No attack command is implied.
    if (item === 11) {
      for (const z of infected.values()) {
        if (z.hp && z.breed === 4 && z.room === me.room) goals.push({x: z.x, y: z.y, stock: z});
      }
      if (goals.length) return {kind: 'search', goals};
      if (me.room)
        hud.message(
          '이곳에 백신이 없어요 · 문을 열고 밖으로 이동하세요',
          '여기엔 백신이 없어요 · 문을 열고 나가세요'
        );
      else hud.message('백신 좀비가 모두 쓰러졌어요 · 잠시 후 다시 찾아보세요');
      return;
    }
    if (me.room) hud.message('이 건물엔 없어요 · 밖으로 이동해 다시 찾아보세요');
    else if (rescue) hud.message('거리에 구급상자가 없어요 · 약국을 찾아보세요');
    else hud.message(items[item].title + ' 보급 대기 중 · 잠시 후 다시 찾아보세요');
  }
  function plan(target, walk, guide = false) {
    if (target.kind === 'search') {
      const route = walk(target.goals);
      if (!route) return null;
      const o = route.stock;
      if (o.kind === 'infected') {
        route.watch = o;
        delete route.stock;
        return route;
      }
      if (o.room !== me.room) {
        route.use = {type: 'use', target: o.room, leave: false};
        route.door = town.buildings.get(o.room).name;
      } else {
        // Pick up at arm's length if the approach has no turns.
        const x = me.vx || me.vy ? me.x : me.startX;
        const y = me.vx || me.vy ? me.y : me.startY;
        if (route.steps.length < 2 && dist({x, y}, o) <= 1.85 ** 2) route.steps.length = 0;
        route.use = {type: 'take', target: o.id};
      }
      return route;
    }
    // B119. The receiving player has to opt in. A ping never executes
    // a strike or pickup, even if the sender moved after signalling.
    if (target.kind === 'rally') {
      if (dist(me, target) <= 1.44) {
        hud.message('이미 알림 위치에 있어요');
        return {steps: []};
      }
      return walk(target);
    }
    const action = describe(target);
    if (!action) return null;
    // B115. The mission page offers directions only. Wait beside the
    // transmitter for an explicit signal before committing the entire room.
    const cmd = guide && (target === relay || target.kind === 'player') ? null : action.cmd;
    const range =
      target.kind === 'infected' ? (countOf(me.gear, 4) ? 2.23 : 1.62) : target === relay ? 2.15 : 1.95;
    if (dist(me, target) <= range * range) return {steps: [], use: cmd};
    let path;
    if (target === relay || target.kind === 'player') {
      for (const [dx, dy] of [
        [-0.65, 0.63],
        [0.65, -0.63],
        [-1, -1],
        [1, 1],
      ]) {
        path = walk({x: target.x + dx, y: target.y + dy});
        const end = path?.steps?.at(-1);
        if (end && dist(end, target) < 4.1) break;
        path = null;
      }
    }
    path ??= walk(target);
    if (!path || path.blocked) return path;
    path.use = cmd;
    return path;
  }
  return {
    sync,
    frame,
    get roaming() {
      return online && roamingVisible;
    },
    paint,
    visible,
    markers,
    hit,
    plan,
    targetOf,
    remains: (p) => (p?.pose === 7 ? infected.get(p.link) : undefined),
    available: (o) => o.amount > 0 && goods.get(o.id) === o,
    run,
    release,
    cancel() {
      release();
      clearQueue();
    },
    effects(...args) {
      if (!online) return false;
      const beacon = rally.paint(...args);
      return fx.paint(...args) || beacon;
    },
    key(e) {
      if (online && me.pose !== 7 && e.code === 'KeyV') {
        e.preventDefault();
        if (!e.repeat) rally.ping();
        return true;
      }
      return hud.key(e, me);
    },
    dialogKey: hud.dialogKey,
    get open() {
      return hud.open;
    },
    close: hud.close,
    rest() {
      play.clear();
      clearQueue();
      if (!online || resting) return;
      resting = true;
      controls.send({type: 'rest'});
    },
    disconnect() {
      play.clear();
      online = false;
      release();
      clearQueue();
      hud.disconnect();
      fx.reset();
      rally.clear(false);
      for (const z of infected.values()) {
        z.roaming = false;
        z.startX = z.x;
        z.startY = z.y;
        z.vx = z.vy = 0;
      }
    },
  };
}
