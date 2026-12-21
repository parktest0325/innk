// B111, B114–B121. Client-only presentation. Inventory and mission progress
// are replaced from the server even if an action fails or two people race.
import {items, parts, countOf, hasPart, putIcon} from './items.js';

import {healthPanel} from './health.js';

export const denial = {
  5: '이미 누군가 가져갔어요',
  6: '조금 더 가까이 다가가세요',
  7: '기력이 부족해요 · 잠시 쉬거나 음료를 마시세요',
  8: '이 물건은 더 담을 수 없어요',
  9: '가방에 필요한 물자가 없어요',
  10: '이미 가득 찼어요',
  11: '바닥에 더 놓을 공간이 없어요',
  12: '설치는 건물 밖에서만 할 수 있어요',
  13: '잠시 후 다시 시작할 수 있어요',
  14: '부품 세 개를 모은 뒤 송신기를 켜세요',
  15: '수리할 방망이가 없어요',
  16: '잠시 후 다시 경적을 울릴 수 있어요',
  17: '방금 밀린 동료는 잠시 보호돼요',
  18: '이곳에는 치료할 상처가 없어요',
  19: '좀비 감염이 없어 백신을 아꼈어요',
  21: '붙잡혔어요 · 여러 번 밀쳐서 벗어나세요',
  22: '창문이 바뀌었어요 · 창 상태를 확인하세요',
  23: '창틀에 누군가 있어요',
  24: '넘어갈 자리가 막혀 있어요',
  26: '이미 좀비로 변해 구조할 수 없어요',
  27: '누군가 문턱에 있어요 · 거리를 벌려주세요',
  28: '문이 부서져서 닫을 수 없어요',
  29: '문이 움직이고 있어요',
};
const text = (node, s) => {
  if (node.textContent !== String(s)) node.textContent = String(s);
};
const create = (type, label) => {
  const n = document.createElement(type);
  if (label !== undefined) n.textContent = label;
  return n;
};
function entry(container, key) {
  const info = items[key],
    row = create('div'),
    plate = create('figure');
  const icon = create('canvas'),
    label = create('div'),
    count = create('em');
  row.className = 'ration';
  putIcon(icon, key);
  plate.setAttribute('aria-hidden', 'true');
  plate.append(icon);
  const description = create('small', info.desc);
  label.append(create('b', info.title), count, description);
  row.append(plate, label);
  container.append(row);
  function action(name, cmd, fn) {
    const button = create('button', name);
    button.type = 'button';
    button.dataset[cmd] = String(key);
    button.setAttribute('aria-label', info.title + ' ' + name);
    button.addEventListener('click', fn);
    row.append(button);
    return button;
  }
  return {row, count, action, description};
}

export function createHud(town, controls) {
  const id = (s) => town.querySelector('#' + s);
  const hp = id('hp-value'),
    hpBar = id('hp-bar');
  const energy = id('energy-value'),
    energyBar = id('energy-bar');
  const kills = id('kill-count'),
    vitals = id('vitals'),
    belt = id('belt');
  const strike = id('strike'),
    shove = id('shove'),
    weapon = strike.querySelector('canvas');
  const durability = id('durability'),
    take = id('scavenge');
  const aid = id('aid-route'),
    aidText = aid.querySelector('span');
  const quiet = id('sneak'),
    horn = id('horn');
  const pack = id('pack-toggle'),
    objective = id('objective'),
    title = id('task-title'),
    score = id('task-count');
  const segments = [...id('task-track').children],
    desc = id('mission-description');
  const cross = id('cross'),
    crossTitle = cross.querySelector('span');
  const state = id('physical-state'),
    downTitle = id('down-title');
  let posture, barrier;
  const down = id('downed'),
    respawn = id('respawn'),
    wins = id('rescues');
  const guide = id('field-guide'),
    content = guide.querySelector('.guide-content'),
    note = id('guide-note');
  const tabs = [...guide.querySelectorAll('[data-tab]')],
    closeButton = id('guide-close');
  const prompt = take.querySelector('span'),
    promptIcon = take.querySelector('canvas');
  const rows = [],
    goals = [];
  const focus = () => id('streets').focus({preventScroll: true});
  const health = healthPanel(id, controls.run, navigate);
  health.open.addEventListener('click', () => tab('health'));
  let stealth, vials;
  let current,
    feedback,
    choice,
    gear,
    life,
    charge,
    mission,
    countdown,
    cooldown = 0,
    online = false;
  for (const icon of belt.querySelectorAll('canvas'))
    putIcon(icon, +icon.dataset.spriteId || icon.dataset.spriteId);
  for (const n of [1, 2, 3, 9, 4, 11]) {
    const {row, count, action} = entry(id('pack-items'), n);
    const use = () => controls.run({type: 'consume', item: n});
    const button = belt.querySelector('[data-consume="' + n + '"]');
    button?.addEventListener('click', () => {
      use();
      focus();
    });
    const consume = n === 4 ? null : action(n === 9 ? '덫 설치' : n === 3 ? '설치' : '사용', 'consume', use);
    const repair = n === 9 ? action('수리', 'repair', () => controls.run({type: 'repair'})) : null;
    if (repair) repair.setAttribute('aria-label', '공구함으로 방망이 수리');
    const drop = action('놓기', 'drop', () => controls.run({type: 'drop', item: n}));
    // B120. Empty slots offer one action instead of disabled controls.
    const locate = action('찾으러 가기', 'locate', () => navigate({kind: 'search', item: n}));
    rows.push({row, count, n, consume, repair, drop, locate, button, badge: button?.querySelector('b')});
  }
  for (const n of parts) {
    const {row, action, description} = entry(id('mission-parts'), n);
    const got = create('b', '수집 완료');
    got.className = 'collected';
    row.append(got);
    const go = action('길 찾기', 'find', () => navigate(n));
    goals.push({n, row, got, go, description});
  }

  // B123, B127, B129. Follow the same primary pointer as the action bar.
  // A health or glass notification must still be useful without a keyboard.
  const touch = matchMedia('(pointer: coarse)');
  function message(s, touchHint) {
    if (touchHint && touch.matches) s = touchHint;
    if (!s) return;
    if (guide.hidden) {
      controls.hint(s);
      return;
    }
    clearTimeout(feedback);
    text(note, s);
    note.hidden = false;
    feedback = setTimeout(() => {
      note.hidden = true;
    }, 2100);
  }
  function close(restore = true) {
    if (guide.hidden) return;
    guide.hidden = true;
    current = null;
    for (const o of [objective, pack, health.open]) o.setAttribute('aria-expanded', 'false');
    if (restore) focus();
  }
  function tab(which) {
    if (!online || life === 0 || posture) return;
    if (!current) {
      controls.beforeGuide();
      guide.hidden = false;
    }
    note.hidden = true;
    current = which;
    health.open.setAttribute('aria-expanded', String(which === 'health'));
    pack.setAttribute('aria-expanded', String(which === 'pack'));
    objective.setAttribute('aria-expanded', String(which === 'mission'));
    for (const t of tabs) {
      const active = t.dataset.tab === which;
      t.setAttribute('aria-pressed', String(active));
      id(t.getAttribute('aria-controls')).hidden = !active;
      if (active) t.focus({preventScroll: true});
    }
    content.scrollTop = 0;
  }
  function navigate(key) {
    close();
    controls.navigate(key);
  }
  function dialogKey(e) {
    if (!current) return false;
    if (e.altKey || e.metaKey || e.ctrlKey || e.isComposing) return true;
    if (e.code === 'KeyH' && current !== 'health') {
      if (!e.repeat) tab('health');
      e.preventDefault();
    } else if (e.code === 'Digit5' && current === 'health') {
      if (!e.repeat) controls.run({type: 'consume', item: 11});
      e.preventDefault();
    } else if (e.code === 'Escape' || e.code === 'KeyI' || e.code === 'KeyH') {
      if (!e.repeat) close();
      e.preventDefault();
    } else if (e.code === 'Tab') {
      const controls = [...guide.querySelectorAll('button:not(:disabled)')].filter((b) => b.offsetWidth);
      const i = controls.indexOf(document.activeElement);
      const next = e.shiftKey ? i - 1 : i + 1;
      if (next < 0 || next === controls.length || i === -1) {
        controls[e.shiftKey ? controls.length - 1 : 0]?.focus({preventScroll: true});
        e.preventDefault();
      }
    } else if (['PageDown', 'PageUp', 'ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.code)) {
      const limit = content.scrollHeight;
      const step = e.code.startsWith('Page')
        ? content.clientHeight * 0.8
        : e.code.startsWith('Arrow')
          ? 42
          : limit;
      content.scrollTop += ['PageDown', 'ArrowDown', 'End'].includes(e.code) ? step : -step;
      e.preventDefault();
    } else if (e.code !== 'Enter' && e.code !== 'Space') e.preventDefault();
    return true;
  }
  for (const t of tabs) t.addEventListener('click', () => tab(t.dataset.tab));
  // B113. Touch and keyboard share the server-paced attack. A tap still
  // produces one swing and releasing the button cancels further swings.
  let finger;
  strike.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || finger !== undefined) return;
    e.preventDefault();
    finger = e.pointerId;
    strike.setPointerCapture(finger);
    controls.hold('pointer');
  });
  for (const name of ['pointerup', 'pointercancel', 'lostpointercapture']) {
    strike.addEventListener(name, (e) => {
      if (e.pointerId !== finger) return;
      finger = undefined;
      controls.release('pointer');
      if (name === 'pointerup') focus();
    });
  }
  strike.addEventListener('contextmenu', (e) => e.preventDefault());
  strike.addEventListener('click', (e) => {
    if (!e.detail) controls.run({type: 'strike', target: 0});
    focus();
  });
  shove.addEventListener('click', () => {
    controls.run({type: 'shove', target: 0});
    focus();
  });
  aid.addEventListener('click', () => {
    controls.beforeGuide();
    focus();
    navigate('aid');
  });
  cross.addEventListener('click', () => {
    controls.cross();
    focus();
  });
  quiet.addEventListener('click', () => {
    controls.toggleStep();
    focus();
  });
  horn.addEventListener('click', () => {
    controls.honk();
    focus();
  });
  take.addEventListener('click', () => {
    focus();
    grab();
  });
  id('find-radio').addEventListener('click', () => navigate(0));
  respawn.addEventListener('click', () => {
    controls.run({type: 'recover'});
    focus();
  });
  pack.addEventListener('click', () => tab('pack'));
  objective.addEventListener('click', () => tab('mission'));
  closeButton.addEventListener('click', () => close());
  guide.addEventListener('click', (e) => {
    if (e.target === guide) close();
  });
  function grab() {
    if (!choice) {
      message('물자나 쓰러진 동료 가까이 다가가세요');
      return;
    }
    if (choice.cmd.type === 'guide') tab('mission');
    else controls.run(choice.cmd);
  }
  function offer(next) {
    if (choice?.key === next?.key) return;
    choice = next;
    take.hidden = !next;
    if (!next) return;
    text(prompt, next.label);
    promptIcon.hidden = !next.icon;
    if (next.icon) putIcon(promptIcon, next.icon);
  }
  function bag(bits, v) {
    if (gear === bits && vials === v) return;
    vials = v;
    gear = bits;
    for (const {row, count, n, button, badge, consume, repair, drop, locate} of rows) {
      const amount = countOf(gear, n, vials);
      row.classList.toggle('depleted', amount === 0);
      text(count, amount + '/' + items[n].limit);
      locate.hidden = !!amount;
      drop.hidden = drop.disabled = !amount;
      if (consume) consume.hidden = !amount;
      if (repair) repair.hidden = !amount;
      if (repair) repair.disabled = !amount || !countOf(gear, 4) || countOf(gear, 4) >= items[4].limit;
      if (button) {
        consume.disabled = !amount;
        button.disabled = !amount || belt.hasAttribute('data-locked');
        text(badge, amount);
      } else if (n === 4) {
        durability.hidden = !amount;
        text(durability, amount);
        strike.title = (amount ? '야구방망이 · 내구도 ' + amount : '맨손') + ' 공격 (J)';
        putIcon(weapon, amount ? 4 : 'fist');
      }
    }
    if (current && (document.activeElement?.disabled || document.activeElement?.hidden)) {
      closeButton.focus({preventScroll: true});
    }
  }

  function report(r, t) {
    if (!r) return;
    const left = r.stage ? Math.max(0, Math.ceil((r.deadline - t) / 1000)) : 0;
    const key = r.parts + 8 * r.stage + 32 * r.integrity + 4096 * left + 1048576 * r.wins;
    if (key === mission) return;
    mission = key;
    let found = 0;
    for (const [i, {n, go, got}] of goals.entries()) {
      const done = hasPart(r.parts, n);
      if (done) found++;
      go.hidden = done;
      got.hidden = !done;
      segments[i].classList.toggle('collected', done);
    }
    objective.dataset.stage = String(r.stage);
    segments[0].style.transform = r.stage === 1 ? 'scaleX(' + r.integrity / 100 + ')' : '';
    const ready = r.parts === 7;
    const label = ['비상방송 복구', '송신기 방어', '방송 성공', '송신기 정비'][r.stage];
    text(
      title,
      r.stage === 1 ? '송신기 ' + r.integrity + '%' : r.stage === 0 && ready ? '송신기 켜기' : label
    );
    objective.toggleAttribute('data-danger', r.stage === 1 && r.integrity <= 40);
    text(score, r.stage ? left + '초' : found + '/3');
    text(wins, r.wins);
    const msg = [
      ready
        ? '한빛사거리 송신기 앞에서 G로 방송을 시작하세요. 30초 동안 좀비를 막아야 합니다.'
        : '한빛사거리를 기준으로 표시한 세 곳에서 G로 부품을 모으세요. 동료가 찾은 부품도 함께 쓸 수 있어요.',
      (left > 17 ? '첫 번째 무리' : '두 번째 무리') +
        ' · 송신기 내구도 ' +
        r.integrity +
        '% · ' +
        left +
        '초 남음. 좀비가 송신기에 접근하지 못하게 밀어내세요.',
      '방송 성공! ' + left + '초 동안 송신기 주변은 안전해요. 다음 부품은 다른 건물에 도착해요.',
      '송신기가 부서졌어요. 부품은 그대로예요. ' + left + '초 후 다시 시도할 수 있어요.',
    ];
    text(desc, msg[r.stage]);
    objective.title = msg[r.stage];
    objective.setAttribute('aria-label', title.textContent + ' ' + score.textContent + ' · 작전 보기');
  }
  function cooldownBar(t, start, end) {
    if (end <= t && !cooldown) return;
    const amount = Math.max(0, (end - t) / (end - start || 1));
    const percent = Math.ceil(amount * 30);
    if (cooldown === percent) return;
    cooldown = percent;
    for (const button of [strike, shove]) {
      button.dataset.ready = String(!percent);
      button.style.setProperty('--cooldown', String(percent / 30));
    }
  }
  // B126–B130. Offer only physical actions still possible right now.
  function stance(p) {
    if (posture === p.pose) return;
    posture = p.pose;
    const label = ['', '붙잡힘', '넘어짐', '일어나는 중', '담 넘는 중', '창 넘는 중', '', ''][posture];
    text(state, label);
    state.hidden = !label;
    if (posture === 1) state.setAttribute('aria-label', '붙잡힘. Space나 밀치기 버튼을 여러 번 누르세요.');
    else state.removeAttribute('aria-label');
    town.dataset.pose = String(posture);
    const locked = posture > 0 && posture < 6;
    belt.toggleAttribute('data-locked', locked);
    for (const {button, n} of rows) {
      if (button) button.disabled = locked || !countOf(p.gear, n);
    }
    strike.disabled = pack.disabled = quiet.disabled = locked;
    shove.disabled = locked && posture !== 1;
    objective.disabled = locked || posture === 7;
    if (posture === 1) {
      shove.title = '여러 번 밀어내기 (Space)';
      if (
        !document.hidden &&
        controls.visible() &&
        town.contains(document.activeElement) &&
        !town.querySelector('#chat-input:focus')
      )
        focus();
    } else shove.title = '좀비 또는 가까운 방문자 밀치기 (Space)';
    if (posture === 7 || posture === 0) {
      text(downTitle, posture === 7 ? '좀비로 변했어요' : '구조 대기 중');
      down.setAttribute('aria-label', downTitle.textContent);
    }
  }
  function update(p, r, t, power, start, end) {
    if (!online) return;
    stance(p);
    if (town.hasAttribute('data-sprinting') !== p.sprinting)
      town.toggleAttribute('data-sprinting', p.sprinting);
    if (stealth !== p.sneaking) {
      if (stealth !== undefined && !p.car && p.hp)
        message(p.sneaking ? '조용히 걷기 · 들키기 전만 효과가 있어요' : '일반 이동');
      stealth = p.sneaking;
      quiet.setAttribute('aria-pressed', String(stealth));
    }
    if (p.car) {
      const cooling = t < p.car.hornUntil;
      if (horn.disabled !== cooling) horn.disabled = cooling;
    }
    if (life !== p.hp) {
      life = p.hp;
      text(hp, life);
      hpBar.style.transform = 'scaleX(' + life / 100 + ')';
      town.toggleAttribute('data-critical', life > 0 && life <= 30);
      town.toggleAttribute('data-downed', life === 0);
      down.hidden = life !== 0;
      belt.hidden = life === 0;
      if (life === 0) {
        close();
        offer(null);
      }
    }
    if (life === 0) {
      const wait = Math.ceil(Math.max(0, p.fellAt + (p.pose === 7 ? 4000 : 3000) - t) / 1000);
      if (wait !== countdown) {
        countdown = wait;
        respawn.disabled = wait !== 0;
        text(respawn, wait ? '다시 시작까지 ' + wait + '초' : '사거리에서 다시 시작 (R)');
      }
    } else if (countdown !== undefined) {
      countdown = undefined;
      respawn.disabled = true;
    }
    if (charge !== power) {
      charge = power;
      energyBar.style.transform = 'scaleX(' + power / 100 + ')';
      text(energy, power);
    }
    if (kills.textContent !== String(p.kills)) text(kills, p.kills);
    health.update(p, t);
    bag(p.gear, p.vials);
    cooldownBar(t, start, end);
    report(r, t);
  }
  function key(e, p) {
    if (!online || !p) return false;
    const k = e.code;
    let action;
    if (p.pose && p.hp) {
      if (p.pose === 1 && k === 'Space' && !e.repeat) controls.run({type: 'shove', target: 0});
      if (['Space', 'KeyE', 'KeyI', 'KeyG', 'KeyJ', 'KeyB', 'KeyH', 'KeyC'].includes(k)) {
        e.preventDefault();
        return true;
      }
      return false;
    }
    if (k === 'KeyB' && p.hp && !p.car)
      action = () => {
        if (cross.hidden) message('넘을 담이나 창 가까이 다가가세요');
        else controls.cross();
      };
    if (k === 'KeyC' && p.hp && !p.car) action = controls.toggleStep;
    if (k === 'KeyQ' && p.car) action = controls.honk;
    if (k === 'KeyH' && p.hp && !p.car) action = () => tab('health');
    if (k === 'Digit5' && p.hp && !p.car) action = () => controls.run({type: 'consume', item: 11});
    if (k === 'KeyI' && p.hp && !p.car) action = () => tab('pack');
    if (k === 'KeyR' && !p.hp) action = () => controls.run({type: 'recover'});
    if (!p.car && p.hp) {
      if (k === 'KeyG') action = grab;
      if (k === 'Space') action = () => controls.run({type: 'shove', target: 0});
      if (k === 'KeyJ') action = () => controls.hold('keyboard');
      if (/^Digit[1234]$/.test(k))
        action = () => controls.run({type: 'consume', item: k === 'Digit4' ? 9 : Number(k[5])});
    }
    if (!action) return false;
    e.preventDefault();
    if (!e.repeat) action();
    return true;
  }
  return {
    update,
    offer,
    tab,
    key,
    dialogKey,
    close,
    message,
    // B121. The direction from the crossing follows the rotated street
    // plan, so two stores with the same sign still have distinct labels.
    destination(part, home) {
      const x = home.x + home.w / 2;
      const y = home.y + home.d / 2;
      const octant = (Math.round((Math.atan2(x + y, x - y) * 4) / Math.PI) + 8) % 8;
      const dir = ['동', '남동', '남', '남서', '서', '북서', '북', '북동'][octant];
      const place = dir + (Math.max(Math.abs(x), Math.abs(y)) > 28 ? '쪽 외곽 · ' : '쪽 · ') + home.name;
      const goal = goals.find((g) => g.n === part);
      text(goal.description, place);
      goal.go.setAttribute('aria-label', items[part].title + ' 길 찾기 · ' + place);
    },
    get examining() {
      return current === 'health';
    },
    passage(item) {
      const key = item ? (item.pane ? (item.glass ? 1 : 2) : item.model === 22 ? 3 : 4) : 0;
      if (key === barrier) return;
      barrier = key;
      cross.hidden = !key;
      text(crossTitle, ['', '창 깨기', '창 넘기', '울타리 넘기', '담 넘기'][key]);
      cross.title = key === 1 ? '창 깨기 (B) · 맨손이면 팔을 다쳐요' : crossTitle.textContent + ' (B)';
    },
    rescue(metres, carrying) {
      const show = !!metres;
      if (aid.hidden === show) aid.hidden = !show;
      if (show) text(aidText, '동료 ' + metres + 'm · ' + (carrying ? '이동' : '구급상자 찾기'));
    },
    fight(held, reach, push) {
      if (strike.hasAttribute('data-held') !== held) strike.toggleAttribute('data-held', held);
      if (strike.hasAttribute('data-target') !== reach) strike.toggleAttribute('data-target', reach);
      if (shove.hasAttribute('data-target') !== push) shove.toggleAttribute('data-target', push);
    },
    get open() {
      return !!current;
    },
    connect() {
      online = true;
      health.reset();
      countdown = posture = barrier = undefined;
      stealth = life = gear = mission = charge = undefined;
      vitals.hidden = objective.hidden = false;
    },
    disconnect() {
      online = false;
      close(false);
      offer(null);
      aid.hidden = vitals.hidden = objective.hidden = belt.hidden = down.hidden = true;
      town.removeAttribute('data-pose');
      state.hidden = cross.hidden = true;
      town.removeAttribute('data-downed');
      town.removeAttribute('data-critical');
    },
  };
}
