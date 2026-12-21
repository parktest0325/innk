// Pure project/pixel operations shared by the browser and the dependency-free tests.
export const DIRECTIONS = { se: '↘ 남동', s: '↓ 남', sw: '↙ 남서', w: '← 서', nw: '↖ 북서', n: '↑ 북', ne: '↗ 북동', e: '→ 동' };
export const MOTIONS = {
  idle: { name: 'Idle · 대기', frames: 8, fps: 8, loop: true, poses: 'subtle inhale, chest rises, shoulders relax, exhale; hair and cloak lag gently; feet planted; seamless breathing loop, not a static copy' },
  walk: { name: 'Walk · 걷기', frames: 8, fps: 10, loop: true, poses: 'left contact, down, passing, up, right contact, down, passing, up; alternating arms, convincing weight transfer, in-place seamless walk cycle' },
  run: { name: 'Run · 달리기', frames: 8, fps: 12, loop: true, poses: 'anticipation, left stride, flight, landing, right stride, flight, landing, recovery; forward lean and delayed cloth, in-place seamless run cycle' },
  roll: { name: 'Roll · 구르기', frames: 8, fps: 16, loop: false, poses: 'crouch anticipation, forward launch, tuck, half rotation, full rotation, feet contact, recovery, neutral; readable compact silhouette; no camera rotation' },
  attack: { name: 'Attack · 공격', frames: 8, fps: 12, loop: false, poses: 'anticipation, windup, windup hold, release, contact, follow-through, settle, neutral; only use equipment already present in character reference' },
  hurt: { name: 'Hurt · 피격', frames: 4, fps: 10, loop: false, poses: 'flinch, recoil, regain balance, neutral; preserve identity and proportions' },
};
export const LIMITS = { size: 256, clips: 48, frames: 32, totalFrames: 512, pixelBytes: 20 * 1024 * 1024, sourceBytes: 6 * 1024 * 1024 };
export const DEFAULT_PALETTE = ['#242536','#3c3548','#5d4552','#89605a','#bb8571','#e2b494','#f4d9b1','#fcf0cd','#304a53','#3d6971','#548c90','#83b1aa','#bfd1b5','#3d4c3d','#607450','#97a06b','#4c403d','#76604c','#a78960','#cbb889','#555572','#8080a0','#aca6b5','#dbccd3'];
export const trackKey = (motion, direction) => `${motion}/${direction}`;
const uuid = () => globalThis.crypto?.randomUUID?.() || `f-${Date.now()}-${Math.random().toString(36).slice(2)}`;
export function createFrame(size, duration = 125, pixels = null) {
  return { id: uuid(), duration, locked: false, offset: { x: 0, y: 0 }, pixels: pixels ? new Uint8ClampedArray(pixels) : new Uint8ClampedArray(size * size * 4) };
}
export function createProject(size = 64) {
  return { version: 1, name: '새로운 탐험가', size, pivot: { x: .5, y: .85 }, description: '짧은 갈색 머리, 청록색 망토, 크림색 셔츠, 갈색 가죽 가방과 부츠를 신은 작은 탐험가', style: '정교한 16-bit 도트, 읽기 쉬운 실루엣, 군집 단위 명암, 따뜻한 제한 팔레트, 좌측 상단 광원', palette: [...DEFAULT_PALETTE], reference: null, styleReference: null, sources: [], clips: [], updated: Date.now() };
}
export function ensureClip(project, motion, direction) {
  const key = trackKey(motion, direction); let clip = project.clips.find((entry) => entry.key === key);
  if (!clip) {
    if (project.clips.length >= LIMITS.clips) throw new Error('클립은 최대 48개입니다.');
    const preset = MOTIONS[motion] || { name: motion, fps: 10, loop: true };
    clip = { key, motion, direction, name: preset.name, loop: preset.loop, frames: [] }; project.clips.push(clip);
  }
  return clip;
}
export function capacity(project, additionalFrames = 0) {
  const total = project.clips.reduce((sum, clip) => sum + clip.frames.length, 0) + additionalFrames;
  if (total > LIMITS.totalFrames || total * project.size * project.size * 4 > LIMITS.pixelBytes) throw new Error('프로젝트 용량 한도입니다. 클립을 정리하거나 새 프로젝트로 나눠 주세요.');
}
export function duplicateFrame(frame) { return { ...frame, id: uuid(), offset: { ...frame.offset }, locked: false, pixels: new Uint8ClampedArray(frame.pixels) }; }
export function hexRGB(hex) { return [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16)); }
export function rgbHex(rgb) { return '#' + rgb.map((value) => Math.round(value).toString(16).padStart(2, '0')).join(''); }
export function bounds(pixels, size) {
  let left = size, top = size, right = -1, bottom = -1, count = 0;
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) if (pixels[(y * size + x) * 4 + 3]) { left = Math.min(left, x); top = Math.min(top, y); right = Math.max(right, x); bottom = Math.max(bottom, y); count++; }
  return count ? { left, top, right, bottom, width: right - left + 1, height: bottom - top + 1, count } : null;
}
export function shifted(frame, size) {
  const pixels = new Uint8ClampedArray(size * size * 4), { x: dx, y: dy } = frame.offset;
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) { const sx = x - dx, sy = y - dy; if (sx >= 0 && sy >= 0 && sx < size && sy < size) pixels.set(frame.pixels.subarray((sy * size + sx) * 4, (sy * size + sx) * 4 + 4), (y * size + x) * 4); }
  return pixels;
}
export function stroke(pixels, size, from, to, rgba, radius = 1) {
  let x = Math.round(from.x), y = Math.round(from.y), endX = Math.round(to.x), endY = Math.round(to.y);
  const dx = Math.abs(endX - x), dy = -Math.abs(endY - y), sx = x < endX ? 1 : -1, sy = y < endY ? 1 : -1; let error = dx + dy;
  for (;;) {
    for (let oy = 0; oy < radius; oy++) for (let ox = 0; ox < radius; ox++) { const px = x + ox, py = y + oy; if (px >= 0 && py >= 0 && px < size && py < size) pixels.set(rgba, (py * size + px) * 4); }
    if (x === endX && y === endY) break;
    const twice = 2 * error; if (twice >= dy) { error += dy; x += sx; } if (twice <= dx) { error += dx; y += sy; }
  }
}
export function flood(pixels, size, x, y, rgba) {
  const start = (y * size + x) * 4, old = Array.from(pixels.subarray(start, start + 4));
  if (old.every((value, i) => value === rgba[i])) return;
  const queue = [y * size + x]; pixels.set(rgba, start);
  while (queue.length) { const index = queue.pop(), cx = index % size, cy = Math.floor(index / size); for (const [nx, ny] of [[cx - 1, cy], [cx + 1, cy], [cx, cy - 1], [cx, cy + 1]]) {
    if (nx < 0 || ny < 0 || nx >= size || ny >= size) continue;
    const at = (ny * size + nx) * 4;
    if (old.every((value, i) => pixels[at + i] === value)) { pixels.set(rgba, at); queue.push(ny * size + nx); }
  } }
}
// One weighted median-cut palette for the ENTIRE imported sequence, never one palette per frame.
export function extractPalette(arrays, count = 32, alpha = 96, reservedColors = []) {
  if (!Array.isArray(reservedColors) || !reservedColors.every((color) => typeof color === 'string' && /^#[0-9a-f]{6}$/i.test(color))) throw new Error('Reserved palette colors must be #RRGGBB strings.');
  const reserved = [...new Set(reservedColors.map((color) => color.toLowerCase()))];
  if (reserved.length > count) throw new Error('Reserved colors exceed the palette size.');
  const extractedCount = count - reserved.length;
  if (!extractedCount) return reserved;
  const histogram = new Map();
  for (const pixels of arrays) for (let i = 0; i < pixels.length; i += 4) {
    if (pixels[i + 3] < alpha) continue;
    const key = (pixels[i] >> 3) * 1024 + (pixels[i + 1] >> 3) * 32 + (pixels[i + 2] >> 3);
    let bin = histogram.get(key); if (!bin) { bin = { color: [0, 0, 0], weight: 0 }; histogram.set(key, bin); }
    bin.weight++; for (let c = 0; c < 3; c++) bin.color[c] += pixels[i + c];
  }
  const colors = [...histogram.values()].map((bin) => ({ color: bin.color.map((value) => value / bin.weight), weight: bin.weight }));
  if (!colors.length) return reserved;
  const measure = (items) => { const range = [0, 1, 2].map((c) => Math.max(...items.map((item) => item.color[c])) - Math.min(...items.map((item) => item.color[c]))); return { items, range, weight: items.reduce((sum, item) => sum + item.weight, 0), axis: range.indexOf(Math.max(...range)) }; };
  const boxes = [measure(colors)];
  while (boxes.length < extractedCount) {
    boxes.sort((a, b) => Math.max(...b.range) * Math.sqrt(b.weight) - Math.max(...a.range) * Math.sqrt(a.weight));
    const index = boxes.findIndex((box) => box.items.length > 1 && Math.max(...box.range) > 0); if (index < 0) break;
    const box = boxes.splice(index, 1)[0]; box.items.sort((a, b) => a.color[box.axis] - b.color[box.axis]);
    let sum = 0, split = 1; for (let i = 0; i < box.items.length - 1; i++) { sum += box.items[i].weight; split = i + 1; if (sum >= box.weight / 2) break; }
    boxes.push(measure(box.items.slice(0, split)), measure(box.items.slice(split)));
  }
  return [...new Set([...reserved, ...boxes.map((box) => rgbHex([0, 1, 2].map((c) => box.items.reduce((sum, item) => sum + item.color[c] * item.weight, 0) / box.weight)))])].sort((a, b) => hexRGB(a).reduce((sum, value) => sum + value, 0) - hexRGB(b).reduce((sum, value) => sum + value, 0));
}
export function quantize(pixels, palette, alpha = 96) {
  const result = new Uint8ClampedArray(pixels.length), colors = palette.map(hexRGB), nearest = new Map();
  for (let i = 0; i < pixels.length; i += 4) {
    if (pixels[i + 3] < alpha || !colors.length) continue;
    const key = pixels[i] * 65536 + pixels[i + 1] * 256 + pixels[i + 2]; let color = nearest.get(key);
    if (!color) {
      let distance = Infinity; for (const candidate of colors) { const d = (pixels[i] - candidate[0]) ** 2 * .3 + (pixels[i + 1] - candidate[1]) ** 2 * .59 + (pixels[i + 2] - candidate[2]) ** 2 * .11; if (d < distance) { distance = d; color = candidate; } }
      nearest.set(key, color);
    }
    result.set([...color, 255], i);
  }
  return result;
}
export function removeEdgeBackground(pixels, width, height, hex, tolerance = 24) {
  const result = new Uint8ClampedArray(pixels), target = hexRGB(hex), seen = new Uint8Array(width * height), queue = [];
  const add = (x, y) => { const i = y * width + x, at = i * 4; if (seen[i]) return; seen[i] = 1; if (!result[at + 3] || Math.sqrt(target.reduce((sum, value, c) => sum + (value - result[at + c]) ** 2, 0)) <= tolerance) queue.push(i); };
  for (let x = 0; x < width; x++) { add(x, 0); add(x, height - 1); } for (let y = 0; y < height; y++) { add(0, y); add(width - 1, y); }
  for (let index = 0; index < queue.length; index++) { const i = queue[index], x = i % width, y = Math.floor(i / width); result.fill(0, i * 4, i * 4 + 4); if (x) add(x - 1, y); if (y) add(x, y - 1); if (x < width - 1) add(x + 1, y); if (y < height - 1) add(x, y + 1); }
  return result;
}
export function qualityReport(clip, size, palette, pivot) {
  const warnings = [], used = new Set(), boxes = [], nonempty = clip.frames.filter((frame) => bounds(frame.pixels, size));
  let partial = 0, clipped = 0;
  for (const frame of nonempty) {
    const box = bounds(shifted(frame, size), size); if (box) boxes.push(box);
    const original = bounds(frame.pixels, size); if (original.left + frame.offset.x < 0 || original.right + frame.offset.x >= size || original.top + frame.offset.y < 0 || original.bottom + frame.offset.y >= size) clipped++;
    for (let i = 0; i < frame.pixels.length; i += 4) if (frame.pixels[i + 3]) { if (frame.pixels[i + 3] !== 255) partial++; used.add(rgbHex(Array.from(frame.pixels.subarray(i, i + 3)))); }
  }
  if (!nonempty.length) warnings.push('아직 프레임이 없습니다. 샘플 또는 이미지를 가져와 시작하세요.');
  else {
    if (nonempty.length !== clip.frames.length) warnings.push('빈 프레임이 있습니다. 재생 중 깜빡일 수 있습니다.');
    if (boxes.some((box) => box.left === 0 || box.top === 0 || box.right === size - 1 || box.bottom === size - 1) || clipped) warnings.push('실루엣이 셀 경계에 닿거나 오프셋으로 잘립니다. 여백을 확인하세요.');
    if (partial) warnings.push('반투명 픽셀이 있습니다. 도트 정리에서 알파 임계값을 적용하세요.');
    if ([...used].some((color) => !palette.includes(color))) warnings.push('공통 팔레트 밖의 색이 있습니다. 전체 클립 색상 정리를 권장합니다.');
    if (clip.motion === 'idle' && boxes.length > 1 && Math.max(...boxes.map((box) => box.bottom)) - Math.min(...boxes.map((box) => box.bottom)) > 2) warnings.push('Idle의 발 높이가 2px 이상 흔들립니다. 오프셋과 기준선을 확인하세요.');
    if (clip.loop && nonempty.length > 1) { const first = shifted(clip.frames[0], size), last = shifted(clip.frames.at(-1), size); let difference = 0, visible = 0; for (let i = 0; i < first.length; i += 4) if (first[i + 3] || last[i + 3]) { visible++; if ([0, 1, 2, 3].some((c) => first[i + c] !== last[i + c])) difference++; } if (difference / Math.max(visible, 1) > .55) warnings.push('첫/마지막 프레임의 차이가 큽니다. 루프 연결을 직접 재생해 확인하세요.'); }
  }
  return { warnings, colors: used.size, frames: clip.frames.length, duration: clip.frames.reduce((sum, frame) => sum + frame.duration, 0), pivot: { x: Math.round(pivot.x * size), y: Math.round(pivot.y * size) } };
}
export function clipFrameAt(clip, elapsed) {
  const total = clip.frames.reduce((sum, frame) => sum + frame.duration, 0); if (!total) return 0;
  let time = clip.loop ? elapsed % total : Math.min(elapsed, total - 1);
  for (let i = 0; i < clip.frames.length; i++) { if (time < clip.frames[i].duration) return i; time -= clip.frames[i].duration; }
  return clip.frames.length - 1;
}
export function buildPrompt(project, clip, { mode = 'sheet', count = 8, instruction = '', frame = 0 } = {}) {
  const columns = Math.min(4, count), rows = Math.ceil(count / columns), motion = MOTIONS[clip.motion];
  return [
    'Production pixel-art game asset. Original artwork only. No text, labels, watermark, grid lines, borders, background scenery or cast shadows. Genuinely transparent background.',
    `Character brief: ${project.description}. Style bible: ${project.style}.`,
    project.reference ? 'Image 1 is the CANONICAL CHARACTER REFERENCE: preserve exact face, hair, outfit, equipment, proportions and palette. Do not redesign.' : 'Establish a clear consistent character identity from the brief.',
    project.styleReference ? 'The last attached image is a STYLE REFERENCE only. Match pixel clusters and lighting, not its subject.' : '',
    `View: fixed quarter-view/isometric game camera, facing ${DIRECTIONS[clip.direction] || clip.direction}. Do not change camera between frames.`,
    `Target logical resolution ${project.size}x${project.size} pixels per frame. Crisp intentional pixel clusters, selective outline, clean ramps, readable silhouette; no blur, painted texture, gradients or photographic detail. Palette guide: ${project.palette.slice(0, 48).join(', ')}.`,
    mode === 'reference' ? 'ONE centered full-body neutral pose, generous margin; establish canonical character reference.' : mode === 'frame' ? `ONE full-body animation pose: ${clip.motion}, frame ${frame + 1}/${count}. Neighbor image is pose continuity reference. Change only this pose. ${motion?.poses || clip.name}.` : `Exactly ${count} sequential full-body animation frames in ${columns} columns and ${rows} rows of equal-sized cells, left to right then top to bottom. Any unused last cells must be transparent. Motion ${clip.motion}: ${motion?.poses || clip.name}. ${clip.loop ? 'Seamless loop, last pose transitions naturally to first.' : 'One-shot action with anticipation and recovery.'}`,
    `Keep same character scale and body proportions; horizontal center at ${Math.round(project.pivot.x * 100)}% of each cell and ground/foot baseline at ${Math.round(project.pivot.y * 100)}% of each cell. Preserve real motion; do not normalize or re-center each pose independently. All parts fully inside their own cell.`,
    instruction ? `Specific art direction: ${instruction}` : '',
  ].filter(Boolean).join('\n\n');
}
export function bytesToBase64(bytes) { let result = ''; for (let i = 0; i < bytes.length; i += 16384) result += String.fromCharCode(...bytes.subarray(i, i + 16384)); return btoa(result); }
export function serialize(project) { return JSON.stringify({ ...project, updated: Date.now(), clips: project.clips.map((clip) => ({ ...clip, frames: clip.frames.map((frame) => ({ ...frame, pixels: bytesToBase64(frame.pixels) })) })) }); }
export function deserialize(text) {
  if (text.length > 80 * 1024 * 1024) throw new Error('프로젝트 파일이 너무 큽니다.');
  const value = JSON.parse(text), fail = () => { throw new Error('지원하지 않거나 손상된 프로젝트입니다.'); };
  if (value?.version !== 1 || ![32, 48, 64, 96, 128, 256].includes(value.size) || !Array.isArray(value.clips) || value.clips.length > LIMITS.clips) fail();
  const project = createProject(value.size); project.name = String(value.name || '').slice(0, 100); project.description = String(value.description || '').slice(0, 4000); project.style = String(value.style || '').slice(0, 2000);
  if (!value.pivot || !['x', 'y'].every((axis) => Number.isFinite(value.pivot[axis]) && value.pivot[axis] >= 0 && value.pivot[axis] <= 1)) fail();
  project.pivot = { x: value.pivot.x, y: value.pivot.y };
  if (!Array.isArray(value.palette) || value.palette.length > 64 || !value.palette.every((color) => /^#[0-9a-f]{6}$/i.test(color))) fail();
  project.palette = value.palette.map((color) => color.toLowerCase());
  const image = (data) => { if (!data) return null; if (typeof data !== 'string' || data.length > LIMITS.sourceBytes * 1.4 || !/^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/]+=*$/.test(data)) fail(); return data; };
  project.reference = image(value.reference); project.styleReference = image(value.styleReference);
  if (!Array.isArray(value.sources) || value.sources.length > 4) fail();
  project.sources = value.sources.map((source) => {
    if (!source || typeof source !== 'object' || typeof source.image !== 'string') fail();
    const record = { name: String(source.name || '').slice(0, 100), image: image(source.image), prompt: String(source.prompt || '').slice(0, 24000), mode: ['sheet', 'frame', 'reference'].includes(source.mode) ? source.mode : 'sheet' };
    if (source.grid) {
      if (!['cols', 'rows', 'count', 'start', 'margin'].every((key) => Number.isInteger(source.grid[key]) && source.grid[key] >= (key === 'margin' ? 0 : 1) && source.grid[key] <= (key === 'margin' ? 32 : key === 'count' ? 32 : key === 'start' ? 256 : 16))) fail();
      if (source.grid.start - 1 + source.grid.count > source.grid.cols * source.grid.rows) fail();
      record.grid = { cols: source.grid.cols, rows: source.grid.rows, count: source.grid.count, start: source.grid.start, margin: source.grid.margin };
    }
    return record;
  });
  const keys = new Set(); let total = 0;
  project.clips = value.clips.map((clip) => {
    if (!clip || !/^[\w-]{1,40}$/.test(clip.motion) || !Object.hasOwn(DIRECTIONS, clip.direction) || keys.has(clip.key) || clip.key !== trackKey(clip.motion, clip.direction) || !Array.isArray(clip.frames) || clip.frames.length > LIMITS.frames) fail();
    keys.add(clip.key); total += clip.frames.length; if (total > LIMITS.totalFrames || total * value.size * value.size * 4 > LIMITS.pixelBytes) fail();
    return { key: clip.key, motion: clip.motion, direction: clip.direction, name: String(clip.name || '').slice(0, 80), loop: Boolean(clip.loop), frames: clip.frames.map((frame) => {
      if (!frame || !Number.isInteger(frame.duration) || frame.duration < 20 || frame.duration > 2000 || !frame.offset || !['x', 'y'].every((axis) => Number.isInteger(frame.offset[axis]) && Math.abs(frame.offset[axis]) <= value.size) || typeof frame.pixels !== 'string' || frame.pixels.length > value.size * value.size * 4 * 1.4) fail();
      let bytes; try { bytes = Uint8ClampedArray.from(atob(frame.pixels), (char) => char.charCodeAt(0)); } catch { fail(); }
      if (bytes.length !== value.size * value.size * 4) fail();
      return { id: uuid(), duration: frame.duration, offset: { ...frame.offset }, locked: Boolean(frame.locked), pixels: bytes };
    }) };
  });
  return project;
}
export function atlasMetadata(project, clips, columns = 8, padding = 1) {
  const frames = [], animations = {}; let index = 0;
  for (const clip of clips) { const start = index; for (const frame of clip.frames) { const x = index % columns * (project.size + padding * 2) + padding, y = Math.floor(index / columns) * (project.size + padding * 2) + padding; frames.push({ filename: `${clip.key}/${index - start}`, frame: { x, y, w: project.size, h: project.size }, duration: frame.duration, pivot: { ...project.pivot }, offset: { ...frame.offset }, sourceSize: { w: project.size, h: project.size }, trimmed: false }); index++; } animations[clip.key] = { from: start, to: index - 1, loop: clip.loop, direction: clip.direction }; }
  return { format: 'pixel-motion-atlas-v1', image: 'sprites.png', size: { w: Math.min(columns, index) * (project.size + padding * 2), h: Math.ceil(index / columns) * (project.size + padding * 2) }, padding, palette: project.palette, frames, animations };
}
