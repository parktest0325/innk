// B111, B115, B116. Original 20 px sprites. The street and the belt share
// a single tiny atlas, including on high-DPI screens.
import {surface, disk, rectangle as rect, shape, box} from '../projection.js';

export const items = [
  null,
  {title: '구급상자', desc: '상처 한 곳 치료 · 체력 45 회복 · 동료 구조', limit: 4},
  {title: '에너지 음료', desc: '기력을 즉시 가득 채웁니다.', limit: 4},
  {title: '자명종', desc: '길에 놓으면 7초 동안 좀비를 유인합니다.', limit: 3},
  {title: '야구방망이', desc: '자동 장착 · 타격 피해 37', limit: 12},
  {title: '수신기'},
  {title: '축전지'},
  {title: '퓨즈'},
  {title: '울리는 자명종'},
  {title: '공구함', desc: '덫 하나 설치 또는 방망이 내구도 +6', limit: 3},
  {title: '철사 덫'},
  {title: '백신', desc: '좀비 감염 제거 · 5번으로 사용', limit: 2},
];
// B117. Keep tools and alarms separate inside the same four-bit slot.
export const countOf = (gear, n, vials = 0) =>
  n === 11
    ? vials
    : n === 9
      ? (gear >>> 10) & 3
      : (gear >>> (4 * (n - 1))) & (n === 3 ? 3 : n === 1 ? 7 : 15);
export const parts = [5, 6, 7];
export const hasPart = (mask, n) => Boolean(mask & (1 << (n - 5)));
const palette = {
  '#': '#101923',
  s: '#384756',
  a: '#6e8291',
  b: '#95b4bf',
  c: '#dce7dd',
  w: '#fffce5',
  d: '#4c2e27',
  t: '#965135',
  k: '#d67c41',
  h: '#f4bd6d',
  l: '#ffe5a0',
  r: '#932d37',
  v: '#f35249',
  p: '#ff9890',
  y: '#ffcb49',
  o: '#fb922e',
  g: '#125853',
  m: '#239988',
  e: '#65ecc5',
  i: '#c8ffdc',
  u: '#275184',
  f: '#4289ca',
  j: '#8ad6fa',
  n: '#6a4442',
  q: '#d48c63',
  z: '#f4bd92',
  x: '#fff2c4',
  A: '#506448',
  B: '#8b9560',
  C: '#ccd085',
};
const sprites = {
  // B124. Cold vial, metal cap and cross label.
  11: [
    '......#######......',
    '.....#cwwwwbc#.....',
    '.....#ajjjjfu#.....',
    '......#bsssb#......',
    '......#wbbbf#......',
    '.....#wiibbbf#.....',
    '....#wiiiiiibf#....',
    '....#iwcciiibf#....',
    '....#wegggggmf#....',
    '....#weggwggmf#....',
    '....#wewwwiwmf#....',
    '....#weggwggmf#....',
    '....#iegggggmf#....',
    '....#iemeeeemf#....',
    '....#immmmemmf#....',
    '.....#gjjjjfg#.....',
    '......#######......',
  ],
  9: [
    '..###.........##...',
    '.#abc#......##ab#..',
    '.#a#w#....##cb#a#..',
    '.#baa##.##cb##a#...',
    '..##ba##cb##aa#....',
    '....#bbc##asa#.....',
    '...##bc#bab##......',
    '..#bc##bb#b#.......',
    '.#################.',
    '#hyhhyhhyhhyhhyhyo#',
    '#oyoyoyoyoyoyoyooo#',
    '#s####ss###ss####s#',
    '#ofjjf#ca#fjjffofu#',
    '#ofuuf#cs#ffffffuu#',
    '#ofjjf#as#fjjffofu#',
    '.#uuuuuuuuuuuuuuu#.',
    '..###############..',
  ],
  10: [
    '...##..........##..',
    '..#yb#........#by#.',
    '..#sa##......##as#.',
    '..#bcac######cacb#.',
    '..#ys##acbbca##sy#.',
    '..#sb#.#aaaa#.#bs#.',
    '.##sa##ba##ab##as##',
    '#abbcaa#....#aacbba',
    '#f##y#a######a#y##f',
    '.#bcs##wwbbww##scb#',
    '.#ayc#saa##aas#cya#',
    '..####........####.',
  ],

  1: [
    '......######.......',
    '.....#bccccb#......',
    '.....#a####a#......',
    '..####s####s####...',
    '.#cppppppppppppv#..',
    '#pvvvvvvvvvvvvvrr#.',
    '#pvvvvvwwvvvvvvrr#.',
    '#pvvvvvwwvvvvvvrr#.',
    '#pvvvwwwwwwvvvvrr#.',
    '#pvrrwwwwwwrrrrrr#.',
    '##vvvrrwwrrvvvr##..',
    '#pvvvvvwwvvvvvvrr#.',
    '#vvvrvvvvvvvrvvrr#.',
    '#vrr#rrrrrrr#rrrr#.',
    '.#rrbrrrrrrrbrrr#..',
    '..##############...',
  ],
  2: [
    '.....########......',
    '....#cwwwbbac#.....',
    '.....#asssaa#......',
    '....#jiieeeem#.....',
    '....#efmmmggg#.....',
    '....#immmyygg#.....',
    '....#immlyogg#.....',
    '....#emlyoggg#.....',
    '....#emlyyygg#.....',
    '....#emgoyggg#.....',
    '....#eegyyggg#.....',
    '....#megogggg#.....',
    '....#mmgggmmg#.....',
    '....#gggmmgga#.....',
    '.....#bbcccc#......',
    '....#abbbbbaa#.....',
    '.....########......',
  ],
  3: [
    '...###..###..###...',
    '..#hpv#.#y#.#vph#..',
    '.#hvvvr##s##rvvvh#.',
    '.#vvr##cwwwc##rvv#.',
    '..###cwwwwwwwc###..',
    '...#bwww#wwwwwb#...',
    '..#fwwws#wwwwwcb#..',
    '..#fwwww#wwwwwca#..',
    '..#acwww#ssswcca#..',
    '..#acwwwvwwwccba#..',
    '..#abccccccccbbs#..',
    '...#abbbbbbbbbx#...',
    '....#saaaasass#....',
    '....#v#######v#....',
    '...#v#.......#v#...',
    '...##.........##...',
  ],
  4: [
    '..............###..',
    '.............#llh#.',
    '............#lwhkt#',
    '...........#lwhkkd#',
    '..........#lwhktd#.',
    '.........#lhhktd#..',
    '........#lhhktd#...',
    '.......#lhhhkd#....',
    '.......#hhkkd#.....',
    '......#hhkdd#......',
    '.....#hktd##.......',
    '....#hktd#.........',
    '...#cbd##..........',
    '...#as#............',
    '..#cb#.............',
    '.#as#..............',
    '#kb#...............',
    '#th#...............',
    '.##................',
  ],
  5: [
    '...##..............',
    '...#b#.............',
    '...#b#.............',
    '...#b#......###....',
    '...#a#......#h#....',
    '..##s########s##...',
    '.#abbccccccbbbb#...',
    '.#as##########s#...',
    '.#ab#eememeei#a#...',
    '.#as##########s#...',
    '.#abbbbbbbbbbas#...',
    '.#as#######bbvs#...',
    '.#absssssssbsrs#...',
    '.#as#######bbys#...',
    '.#absssssssbsos#...',
    '.#assssssssssss#...',
    '..#############....',
  ],
  6: [
    '....###.....###....',
    '....#p#.....#b#....',
    '..###############..',
    '.#bccbccccbbbbbas#.',
    '.#vrrrrrrrrrrrrrr#.',
    '.#hyyyyyyyyyyyyok#.',
    '.#ywylyyyyyoyyyok#.',
    '.#ywwwyyyodowwwok#.',
    '.#ywylyyoddoyyyok#.',
    '.#yyyyyydddodyyok#.',
    '.#oyyyoddddoyyokk#.',
    '.#koyyyyyddoyokkt#.',
    '.#kkooooydoookktt#.',
    '.#ttttttotttttttd#.',
    '..###############..',
  ],
  7: [
    '....##......##....',
    '...#lb#....#lb#...',
    '...#ba#....#ba#...',
    '...#ba#....#ba#...',
    '..##############..',
    '.#oyyyyyyyyyyyok#.',
    '.#ylhkkkkkkkkyok#.',
    '.#ylkllkkkllkyok#.',
    '.#ylkklkkklkkook#.',
    '.#ylkkllkllkkook#.',
    '.#ylkkklllkkkook#.',
    '.#yhkkkkkkkkkoak#.',
    '.#oooooooooooktk#.',
    '..#tttttttttttd#..',
    '...############...',
  ],
  pack: [
    '......#####.......',
    '....##AAAAA##.....',
    '...#ABCCCCCBA#....',
    '..#BCCCCBCCCBA#...',
    '..#BCCCCCCCCBA#...',
    '.##BBBBBBBBBAA##..',
    '#ta#AAAAAAAAd#at#.',
    '#kaA##bdddb##Aat#.',
    '#kAAABbkkkbBAAAt#.',
    '#kA##########AAt#.',
    '#tA#hkkkkkkt#AAt#.',
    '.#A#koooooht#AA#..',
    '.#A#kkhhlhkt#AA#..',
    '.#A#tkkkkktt#AA#..',
    '.#A#dddddddd#AA#..',
    '..#############...',
  ],
  fist: [
    '.......###.........',
    '....###xzx###......',
    '..##xz#zzq#zx###...',
    '.#zxzq#zzq#zz#zx#..',
    '.#zzqq#zzq#zq#zz#..',
    '.#zqqq#qqn#qq#zq#..',
    '.#qn######nnn#qq#..',
    '.#zzzzzzzz#nnnqn#..',
    '.#qxxxxxqq#zzqqn#..',
    '..#qqqqqn#qzzqn#...',
    '..#nzzzzzzqqqqn#...',
    '...#nqqqqqqqqn#....',
    '...#nnnnnnnnnn#....',
    '...#cccccccccb#....',
    '...#vrrrrrrrrr#....',
    '....##########.....',
  ],
  push: [
    '........##.........',
    '.....###ii###......',
    '....#ci#ee#ic##....',
    '....#ci#em#ee#i#...',
    '....#ce#em#em#e#...',
    '..###ce#em#em#e#...',
    '.#ic#ceeeeeem#e#...',
    '.#ee#meeeemeeme#...',
    '..#emeeeeeemeem#...',
    '..#emeeeeeeeemm#...',
    '...#emeeeeeemm#....',
    '...#gmeeeeemmg#....',
    '....#gmmmmmmg#.....',
    '....##########.....',
    '....#ccbcccbc#.....',
    '....#sasasasas#....',
    '.....#########.....',
  ],
};
const icons = new Map();
export function icon(key) {
  if (key === 8) key = 3;
  if (!icons.has(key)) {
    const c = surface(20, 20);
    const rows = sprites[key];
    const dy = Math.floor((20 - rows.length) / 2);
    rows.forEach((row, y) => {
      const dx = Math.floor((20 - row.length) / 2);
      for (let x = 0; x < row.length; x++) {
        const colour = palette[row[x]];
        if (colour) rect(c, colour, x + dx, y + dy, 1, 1);
      }
    });
    icons.set(key, c.canvas);
  }
  return icons.get(key);
}
export function putIcon(canvas, key) {
  if (canvas.dataset.sprite === String(key)) return;
  canvas.dataset.sprite = key;
  canvas.width = canvas.height = 20;
  canvas.getContext('2d').drawImage(icon(key), 0, 0);
}

// Small highlights mark loose goods. No timer or sprite is allocated per drop.
export function glint(c, x, y, ink, wide = false) {
  rect(c, '#162324', x - 1, y - 4, 3, 9);
  rect(c, '#162324', x - 4, y - 1, 9, 3);
  rect(c, ink, x, y - 3, 1, 7);
  rect(c, ink, x - 3, y, 7, 1);
  if (wide) rect(c, ink, x - 1, y - 1, 3, 3);
  rect(c, '#fffdeb', x, y, 1, 1);
}
export function paintSupply(c, o, time, hot) {
  if (o.item === 10) {
    c.save();
    c.strokeStyle = '#f5c64bc2';
    c.lineWidth = 1.24;
    c.beginPath();
    c.ellipse(0, 0, 33, 16.5, 0, 0, 2 * Math.PI);
    c.stroke();
    c.fillStyle = '#ffba4d2a';
    c.fill();
    c.drawImage(icon(10), -12, -15, 24, 24);
    c.restore();
    return;
  }
  const part = o.item >= 5 && o.item <= 7;
  const pulse = (Math.sin(time * 0.003 + o.id) + 1) * 0.5;
  const ink = o.item === 8 ? '#fc7867' : part ? '#ffe273' : '#9bffde';
  disk(c, '#101a2494', 1, 1, 10.2, 3.9);
  if (hot || part) {
    c.strokeStyle = ink;
    c.lineWidth = 1;
    c.beginPath();
    c.ellipse(0, 0, 12.6, 5, 0, 0, 2 * Math.PI);
    c.stroke();
  }
  const size = part || o.item === 4 ? 18 : 15;
  c.drawImage(icon(o.item), -Math.floor(size / 2), 3 - size, size, size);
  if (o.item === 8) {
    c.lineWidth = 1;
    for (let i = 0; i < 2; i++) {
      const phase = (time * 0.0013 + i * 0.5) % 1;
      c.strokeStyle = ink;
      c.globalAlpha = 1 - phase;
      c.beginPath();
      c.ellipse(0, 0, 11 + 42 * phase, 5 + 20 * phase, 0, 0, 2 * Math.PI);
      c.stroke();
    }
    c.globalAlpha = 1;
  } else {
    glint(c, 7, -size - Math.round(1.8 * pulse), ink, hot || pulse > 0.76);
  }
}
let station;
function transmitter() {
  const c = surface(64, 72);
  c.translate(32, 58);
  c.lineJoin = 'round';
  const edge = '#1b2832';
  disk(c, '#111e2590', 1, 2, 20, 7);
  box(c, -0.6, -0.49, 0, 1.2, 0.98, 0.22, '#33404c', '#222c37', '#778386', edge);
  box(c, -0.52, -0.46, 0.22, 1.04, 0.92, 0.67, '#b57732', '#71412b', '#ffe7a5', edge);
  box(c, -0.56, -0.47, 0.89, 1.12, 0.94, 0.18, '#374957', '#263141', '#a4b3af', edge);
  box(c, -0.4, -0.33, 1.07, 0.65, 0.52, 0.52, '#293b42', '#1a2932', '#879190', edge);
  box(c, 0.28, -0.33, 1.07, 0.18, 0.5, 0.39, '#a53928', '#923728', '#ffb95e', edge);
  rect(c, edge, -4, -46, 3, 19);
  rect(c, '#d0d6c9', -3, -46, 1, 18);
  rect(c, edge, -12, -8, 4, 2);
  rect(c, '#ffdd75', -9, -12, 3, 4);
  rect(c, edge, 4, -9, 6, 1);
  rect(c, edge, 4, -7, 6, 1);
  for (let i = 0; i < 3; i++) rect(c, '#56dfb3', -10 + 2 * i, -27 + i, 1, 2);
  rect(c, '#292735', -5, -47, 5, 5);
  rect(c, '#b2ced4', -4, -46, 3, 3);
  return c.canvas;
}
export function paintRelay(c, r, t) {
  station ??= transmitter();
  const colour =
    r.stage === 2 ? '#83ffcf' : r.stage === 3 ? '#ff6464' : r.stage === 1 ? '#52e6ff' : '#ffd96e';
  c.drawImage(station, -32, -58);
  rect(c, colour, -4, -46, 3, 3);
  c.strokeStyle = '#1a2330';
  c.lineWidth = 2.6;
  for (const side of [-1, 1]) {
    for (let i = 0; i < 2; i++) {
      const a = side === 1 ? 0 : Math.PI;
      c.beginPath();
      c.arc(-2.5, -44.5, 5 + i * 4, a - 0.64, a + 0.64);
      c.strokeStyle = '#19292e';
      c.lineWidth = 2.7;
      c.stroke();
      c.strokeStyle = colour;
      c.lineWidth = 1.4;
      c.stroke();
    }
  }
  if (r.stage === 1 || r.stage === 2) {
    const p = (t * 0.00065) % 1;
    c.strokeStyle = colour;
    c.globalAlpha = (1 - p) * 0.76;
    c.beginPath();
    c.ellipse(0, 0, 20 + 71 * p, 8 + 35 * p, 0, 0, Math.PI * 2);
    c.stroke();
    c.globalAlpha = 1;
  }
}
