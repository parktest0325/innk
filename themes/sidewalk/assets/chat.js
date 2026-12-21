// B107. The log stays on the street. Only the entry field takes keyboard focus.
import {WALKER_HEIGHT} from './gait.js';
const encoder = new TextEncoder();
const historyLimit = 50;
export function createChat(town, send, stop) {
  const get = (id) => town.querySelector('#chat-' + id);
  const panel = get('panel'),
    form = get('form'),
    input = get('input'),
    log = get('log');
  const info = get('info'),
    submit = get('send'),
    size = get('length');
  const intro = log.firstElementChild;
  const layer = town.querySelector('#voices');
  const bubbles = new Map();
  const measure = document.createElement('canvas').getContext('2d');
  measure.font = '600 13px "Malgun Gothic",sans-serif';
  let me = 0,
    limit = 0,
    composing = false,
    notice,
    readyAt = 0,
    resetTimer;

  function clear() {
    clearTimeout(notice);
    clearTimeout(resetTimer);
    bubbles.clear();
    layer.replaceChildren();
    log.replaceChildren(intro);
    info.hidden = true;
    input.value = '';
    composing = false;
    readyAt = 0;
  }
  function hint(msg) {
    clearTimeout(notice);
    info.textContent = msg;
    info.hidden = false;
    notice = setTimeout(() => (info.hidden = true), 2400);
  }
  function count() {
    const n = encoder.encode(input.value.trim()).length;
    const invalid = n > limit || /[\x00-\x1f\x7f-\x9f]/.test(input.value);
    submit.disabled = input.readOnly || !me || !n || invalid || performance.now() < readyAt;
    input.setAttribute('aria-invalid', String(invalid));
    size.textContent = n && n >= limit * 0.66 ? n + '/' + limit : '';
    size.classList.toggle('over', invalid);
    return !submit.disabled;
  }
  function activate() {
    if (!me || !limit || !input.readOnly) return;
    stop();
    input.readOnly = false;
    input.placeholder = '메시지 입력';
    input.focus({preventScroll: true});
    count();
  }
  function deactivate(returnFocus = false) {
    if (input.readOnly) return;
    input.readOnly = true;
    input.placeholder = '마을 채팅';
    composing = false;
    count();
    if (returnFocus) town.querySelector('#streets').focus({preventScroll: true});
    else if (form.contains(document.activeElement)) document.activeElement.blur();
  }
  function post() {
    if (input.readOnly || composing) return;
    const message = input.value.trim();
    if (message) {
      if (!count()) {
        if (performance.now() < readyAt) hint('잠시 후 다시 보내세요.');
        return;
      }
      if (!send({type: 'say', message})) return;
      readyAt = performance.now() + 1050;
      resetTimer = setTimeout(count, 1080);
    }
    input.value = '';
    info.hidden = true;
    deactivate(true);
  }

  // Activate within the pointer gesture so a phone can open its keyboard.
  form.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    if (e.target !== input) e.preventDefault();
    if (!submit.contains(e.target)) activate();
  });
  input.addEventListener('focus', activate);
  form.addEventListener('focusout', (e) => {
    if (!form.contains(e.relatedTarget)) deactivate();
  });
  window.addEventListener('blur', () => deactivate());
  input.addEventListener('compositionstart', () => (composing = true));
  input.addEventListener('compositionend', () => {
    composing = false;
    count();
  });
  input.addEventListener('input', count);
  form.addEventListener('keydown', (e) => {
    e.stopPropagation();
    if (e.isComposing || composing || e.keyCode === 229) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      deactivate(true);
    } else if (e.key === 'Enter' && e.target === input) {
      e.preventDefault();
      if (!e.repeat) post();
    }
  });
  form.addEventListener('submit', (e) => {
    e.preventDefault();
    post();
  });
  // B107, B119. Both chat and rally notices respect the history and scroll limits.
  function append(line, mine) {
    const follow = mine || log.scrollTop + log.clientHeight >= log.scrollHeight - 18;
    if (log.firstElementChild === intro) intro.remove();
    log.append(line);
    if (log.childElementCount > historyLimit) log.firstElementChild.remove();
    if (follow) log.scrollTop = log.scrollHeight;
  }
  function receive(event) {
    if (event.type === 'denied' && event.player === me && event.reason === 4) {
      hint('잠시 후 다시 보내세요.');
      return;
    }
    if (event.type !== 'chat' || !me) return;
    const mine = event.speaker === me;
    const line = document.createElement('p'),
      author = document.createElement('b'),
      body = document.createElement('span');
    author.textContent = mine ? '나' : '방문자 ' + event.speaker;
    author.className = mine ? 'self' : '';
    body.textContent = event.message;
    line.append(author, ' ', body);
    append(line, mine);
    // B107. Keep text in the DOM at native resolution, above precipitation.
    const node = bubbles.get(event.speaker)?.node ?? document.createElement('span');
    node.classList.toggle('mine', mine);
    node.textContent = event.message;
    node.hidden = true;
    if (!node.isConnected) layer.append(node);
    bubbles.delete(event.speaker);
    bubbles.set(event.speaker, {
      node,
      until: performance.now() + 4300,
      width: Math.min(250, Math.ceil(measure.measureText(event.message).width) + 26),
    });
    // Rendering pauses when the town scrolls offscreen. Bound pending voices
    // even if many visitors join, speak and leave before the next paint.
    if (bubbles.size > historyLimit) {
      const [id, oldest] = bubbles.entries().next().value;
      oldest.node.remove();
      bubbles.delete(id);
    }
  }

  function paint(ctx, people, w, h, time, room) {
    if (!bubbles.size) return;
    const matrix = ctx.getTransform();
    const sx = w / ctx.canvas.width,
      sy = h / ctx.canvas.height;
    const used = [];
    // New messages get priority when a crowd would cover the whole view.
    for (const [id, item] of [...bubbles].reverse()) {
      const p = people.get(id),
        node = item.node;
      if (item.until <= time || !p) {
        node.remove();
        bubbles.delete(id);
        continue;
      }
      if (used.length >= 8 || (p.room && p.room !== room?.id)) {
        node.hidden = true;
        continue;
      }
      const f = p.car ?? p;
      const pos = matrix.transformPoint({x: f.u, y: f.v - (p.car ? 58 : WALKER_HEIGHT + 19)});
      const ax = pos.x * sx,
        ay = pos.y * sy;
      if (ax < 0 || ax > w || ay < 6 || ay > h) {
        node.hidden = true;
        continue;
      }
      const width = Math.min(w - 22, item.width);
      const x = Math.max(width / 2 + 6, Math.min(w - 6 - width / 2, ax));
      let y = ay - 17;
      let conflict;
      do {
        conflict = used.find(
          (old) => Math.abs(old.x - x) < (width + old.width) / 2 + 3 && Math.abs(y - old.y) < 34
        );
        if (conflict) y = conflict.y - 35;
      } while (conflict);
      if (y < 17) {
        node.hidden = true;
        continue;
      }
      used.push({x, y, width});
      node.hidden = false;
      node.style.width = width + 'px';
      node.style.transform = 'translate(' + Math.round(x - width / 2) + 'px,' + Math.round(y - 15) + 'px)';
    }
  }
  return {
    paint,
    append,
    receive,
    activate,
    deactivate,
    get active() {
      return !input.readOnly;
    },
    get enabled() {
      return !!me && !!limit;
    },
    schema(data) {
      limit = data.text_limit ?? 0;
    },
    join(id) {
      clear();
      me = id;
      panel.hidden = !limit;
      input.disabled = !limit;
      input.placeholder = '마을 채팅';
      count();
    },
    disconnect() {
      me = 0;
      deactivate();
      clear();
      input.disabled = true;
      input.placeholder = '연결 대기 중';
    },
  };
}
