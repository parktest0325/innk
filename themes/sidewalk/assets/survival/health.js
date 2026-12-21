// B123, B124. A packed wound diagram. Only the victim computes a local
// countdown. Damage, treatment, recovery and the deadline belong to the room.
import {codeAt} from './anatomy.js';
import {putIcon} from './items.js';

const parts = ['', '머리', '몸통', '왼팔', '오른팔', '왼다리', '오른다리'];
const wounds = ['', '찰과상', '열상', '물림'];
const status = (n) => (n & 4 ? '회복 중' : n & 8 ? '염증' : n ? '출혈' : '양호');
const severity = (n) => (!n ? 0 : n & 4 ? 1 : (n & 3) + 1 + (n & 8 ? 4 : 0));
export const woundName = (n) => parts[n >> 2] + ' ' + wounds[n & 3];
const time = (seconds) => Math.floor(seconds / 60) + ':' + String(seconds % 60).padStart(2, '0');

export function healthPanel(id, run, navigate) {
  const open = id('health-toggle'),
    alert = id('health-alert');
  const driver = id('driver-health');
  const page = id('health-page'),
    list = id('injuries');
  const meter = id('virus-status'),
    phase = id('infection-phase'),
    clock = id('infection-time');
  const level = meter.querySelector('i'),
    need = id('rescue-need');
  const caption = id('symptom');
  const dress = id('dress'),
    vaccine = id('vaccine');
  const medText = dress.querySelector('span'),
    vialText = vaccine.querySelector('span');
  const rows = [];
  let selected = 1,
    worst = 1,
    bits = -1,
    supplies = -1,
    count = -1,
    stage = -1,
    seconds = -1,
    alive;
  let timer = 0,
    disease,
    paused,
    lastReport,
    drivingHp;
  for (const c of page.querySelectorAll('canvas')) putIcon(c, +c.dataset.spriteId);
  for (const area of page.querySelectorAll('[data-slot]')) {
    const i = +area.dataset.slot;
    const row = document.createElement('button');
    const title = document.createElement('strong'),
      injury = document.createElement('span'),
      mark = document.createElement('b');
    row.type = 'button';
    row.dataset.part = String(i);
    title.textContent = parts[i];
    row.append(title, injury, mark);
    list.append(row);
    const select = () => {
      selected = i;
      chart();
    };
    area.addEventListener('click', select);
    row.addEventListener('click', select);
    rows.push({area, row, i, injury, mark});
  }
  dress.addEventListener('click', () => {
    if (!supplies) navigate({kind: 'search', item: 1});
    else if (severity(codeAt(bits, selected)) > 1) run({type: 'dress', part: selected});
  });
  vaccine.addEventListener('click', () => {
    if (!count) navigate({kind: 'search', item: 11});
    else if (disease) run({type: 'consume', item: 11});
  });
  function chart() {
    for (const {i, area, row, injury, mark} of rows) {
      const n = codeAt(bits, i);
      const state = n & 4 ? 'clean' : n & 8 ? 'hot' : n ? 'open' : 'well';
      row.dataset.wound = area.dataset.wound = state;
      area.classList.toggle('selected', i === selected);
      row.setAttribute('aria-pressed', String(i === selected));
      injury.textContent = wounds[n & 3] || '—';
      mark.textContent = status(n);
    }
    const n = codeAt(bits, selected);
    const treat = severity(n) > 1;
    const label = parts[selected] + ' · ';
    const penalty = selected >= 5 ? '이동 속도 감소' : selected >= 3 ? '타격력 감소' : '체력 감소';
    caption.textContent =
      label +
      (!n
        ? '상처 없음'
        : n & 4
          ? '처치 완료 · 저절로 아물어요'
          : (n & 8 ? '출혈과 염증' : '출혈') + ' · ' + penalty);
    medText.textContent = !supplies ? '구급상자 찾기' : parts[selected] + ' 치료 ×' + supplies;
    dress.disabled = !!supplies && !treat;
    dress.classList.toggle('use', !!supplies && treat);
    vialText.textContent = !count ? '백신 찾기' : '백신 사용 ×' + count;
    vaccine.disabled = !!count && !disease;
    vaccine.classList.toggle('use', !!count && disease);
    open.toggleAttribute('data-wound', !!(bits || disease));
    alert.hidden = !(bits || disease);
    need.textContent = disease
      ? '남은 몸은 좀비가 되어 다른 생존자를 쫓아가요.'
      : '근처 동료가 구급상자로 구조할 수 있어요.';
  }
  function update(p, t) {
    const disabled = !p.hp || !!p.pose;
    if (open.disabled !== disabled) open.disabled = disabled;
    const kits = p.gear & 7;
    const changed = p.virus !== lastReport;
    if (changed) {
      lastReport = p.virus;
      disease = p.virus & 127;
      paused = !!(p.virus & 128);
      timer = t + 1000 * (disease - 1);
    }
    const left = disease ? Math.max(0, paused ? disease - 1 : Math.ceil((timer - t) / 1000)) : 0;
    const redraw = bits !== p.body || supplies !== kits || count !== p.vials || alive !== !!p.hp || changed;
    const driving = p.car && p.hp ? p.hp : 0;
    if (!redraw && seconds === left && driving === drivingHp) return;
    drivingHp = driving;
    if (redraw) {
      if (bits !== p.body) {
        worst = 1;
        for (let i = 2; i <= 6; i++)
          if (severity(codeAt(p.body, i)) > severity(codeAt(p.body, worst))) worst = i;
        if (page.hidden || bits < 0 || severity(codeAt(p.body, selected)) < 2) selected = worst;
        bits = p.body;
      }
      supplies = kits;
      count = p.vials;
      alive = !!p.hp;
      chart();
    }
    seconds = left;
    const next = !disease ? 0 : disease === 1 ? 4 : left <= 30 ? 3 : left <= 90 ? 2 : 1;
    if (stage !== next || changed) {
      stage = next;
      phase.textContent = [
        '감염 없음',
        '좀비 감염 · 잠복기',
        '좀비 감염 · 발열',
        '좀비 감염 · 위독',
        '감염 사망',
      ][stage];
      meter.dataset.phase = open.dataset.phase = String(stage);
    }
    const stamp = time(seconds);
    clock.textContent = stage ? (paused && alive ? '일시 정지 · ' : '') + stamp : '';
    level.style.transform = 'scaleX(' + (disease ? seconds / 120 : 1) + ')';
    const wound = codeAt(bits, worst);
    const short = !alive
      ? disease
        ? '감염 사망'
        : '구조 대기'
      : stage
        ? (stage >= 3 ? '위독' : '감염') + ' ' + stamp
        : bits
          ? parts[worst] + ' ' + status(wound)
          : '';
    alert.textContent = short;
    // The usual vitals are hidden while driving. The wound still advances.
    driver.hidden = !driving || !short;
    if (!driver.hidden) {
      driver.textContent = '체력 ' + driving + ' · ' + short;
      driver.classList.toggle('critical', stage >= 3 || driving <= 30);
    }
    const detail =
      (bits ? parts[worst] + ' ' + wounds[wound & 3] + ' · ' + status(wound) + ' · ' : '') +
      (stage ? phase.textContent + ' ' + stamp + ' · ' : '');
    open.title = alive ? detail + '건강 확인 (H)' : short;
    open.setAttribute('aria-label', open.title);
  }
  return {
    update,
    open,
    reset() {
      bits = -1;
      lastReport = undefined;
    },
  };
}
