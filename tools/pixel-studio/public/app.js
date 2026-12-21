import { DIRECTIONS, MOTIONS, LIMITS, createProject, createFrame, ensureClip, capacity, trackKey, duplicateFrame, hexRGB, rgbHex, bounds, shifted, stroke, flood, extractPalette, quantize, removeEdgeBackground, qualityReport, clipFrameAt, buildPrompt, serialize, deserialize, atlasMetadata } from './core.js';
import { loadProject, saveProject } from './storage.js';

const $ = (id) => document.getElementById(id), stage = $('stage'), preview = $('preview'), native = $('native');
const ctx = stage.getContext('2d'), previewCtx = preview.getContext('2d'), nativeCtx = native.getContext('2d');
let project = createProject(), motion = 'idle', direction = 'se', selected = 0, tool = 'pen', brush = '#548c90';
let playing = false, animation = 0, playStart = 0, playingIndex = -1, pointer = null, source = null, sourceMode = 'sheet';
let generating = null, aiConfigured = false, dirty = false, saveTimer, saveChain = Promise.resolve(), revision = 0, toastTimer;
let undo = [], redo = [], undoBytes = 0; const frameCache = new Map();
let librarySignature = '', timelineSignature = '', paletteSignature = '', directionsInstalled = false;
const currentClip = () => ensureClip(project, motion, direction), currentFrame = () => currentClip().frames[selected];
const clampInt = (value, min, max, fallback = min) => Math.max(min, Math.min(max, Number.isFinite(Number(value)) ? Math.round(Number(value)) : fallback));
const on = (id, type, handler) => $(id).addEventListener(type, async (event) => { try { await handler(event); } catch (error) { notice(error.message || '처리하지 못했습니다.'); console.warn(error.message); } });
function notice(text) { $('toast').textContent = text; $('toast').hidden = false; clearTimeout(toastTimer); toastTimer = setTimeout(() => $('toast').hidden = true, 4500); }
function stop() { playing = false; cancelAnimationFrame(animation); animation = 0; playingIndex = -1; $('play').textContent = '▶ 재생'; draw(); }
function checkpoint() {
  stop(); const snapshot = structuredClone(project), bytes = project.clips.reduce((sum, clip) => sum + clip.frames.length * project.size * project.size * 4, 0) + project.sources.reduce((sum, item) => sum + (item.image?.length || 0), 0) + (project.reference?.length || 0);
  undo.push({ project: snapshot, motion, direction, selected, bytes }); undoBytes += bytes; redo = [];
  while (undo.length > 25 || (undoBytes > 12 * 1024 * 1024 && undo.length > 1)) undoBytes -= undo.shift().bytes;
}
function scheduleSave() {
  dirty = true; revision++; $('save-state').textContent = '저장 중…'; clearTimeout(saveTimer);
  saveTimer = setTimeout(flushSave, 400);
}
function flushSave() {
  clearTimeout(saveTimer); const now = revision, text = serialize(project);
  saveChain = saveChain.catch(() => {}).then(() => saveProject(text)).then(() => { if (revision === now) { dirty = false; $('save-state').textContent = '이 브라우저에 자동 저장됨'; } }).catch(() => { dirty = true; $('save-state').textContent = '자동 저장 실패 · .json 저장 필요'; notice('브라우저 저장 용량이 부족하거나 사용할 수 없습니다. .json으로 저장하세요.'); });
  return saveChain;
}
function changed() { frameCache.clear(); scheduleSave(); render(); }
function canvasFor(frame, applyOffset = true) {
  const key = `${frame.id}/${applyOffset}`; if (frameCache.has(key)) return frameCache.get(key);
  const canvas = document.createElement('canvas'); canvas.width = canvas.height = project.size;
  canvas.getContext('2d').putImageData(new ImageData(applyOffset ? shifted(frame, project.size) : frame.pixels, project.size, project.size), 0, 0);
  frameCache.set(key, canvas); return canvas;
}
function background(context, width, height) {
  const mode = $('background').value; context.clearRect(0, 0, width, height);
  if (mode !== 'transparent') { context.fillStyle = mode === 'night' ? '#28313a' : '#586d53'; context.fillRect(0, 0, width, height); return; }
  const square = width > 256 ? 16 : 8;
  context.fillStyle = '#f3f2e9'; context.fillRect(0, 0, width, height); context.fillStyle = '#e8e9dd';
  for (let y = 0; y < height; y += square) for (let x = 0; x < width; x += square) if ((x / square + y / square) % 2) context.fillRect(x, y, square, square);
}
function drawStage(index = selected) {
  const clip = currentClip(), frame = clip.frames[index], scale = stage.width / project.size;
  ctx.imageSmoothingEnabled = false; background(ctx, stage.width, stage.height);
  if ($('onion').checked && !playing) {
    for (const [offset, alpha] of [[-1, .22], [1, .12]]) { const neighbor = clip.frames[index + offset]; if (neighbor) { ctx.globalAlpha = alpha; ctx.drawImage(canvasFor(neighbor), 0, 0, stage.width, stage.height); } }
    ctx.globalAlpha = 1;
  }
  if (frame) ctx.drawImage(canvasFor(frame), 0, 0, stage.width, stage.height);
  if ($('grid').checked && scale >= 3) { ctx.strokeStyle = '#68725a20'; ctx.lineWidth = 1; ctx.beginPath(); for (let i = 1; i < project.size; i++) { const pos = Math.floor(i * scale) + .5; ctx.moveTo(pos, 0); ctx.lineTo(pos, stage.height); ctx.moveTo(0, pos); ctx.lineTo(stage.width, pos); } ctx.stroke(); }
  if ($('guides').checked) {
    const x = Math.round(project.pivot.x * stage.width) + .5, y = Math.round(project.pivot.y * stage.height) + .5;
    ctx.strokeStyle = '#aa835280'; ctx.lineWidth = 1; ctx.setLineDash([4, 4]); ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(stage.width, y); ctx.moveTo(x, 0); ctx.lineTo(x, stage.height); ctx.stroke(); ctx.setLineDash([]);
    ctx.strokeStyle = '#b17e4f'; ctx.beginPath(); ctx.moveTo(x - 5, y); ctx.lineTo(x + 5, y); ctx.moveTo(x, y - 5); ctx.lineTo(x, y + 5); ctx.stroke();
  }
  $('stage-caption').textContent = `FRAME ${String(index + 1).padStart(2, '0')} / ${String(clip.frames.length).padStart(2, '0')}${frame?.locked ? ' · LOCKED' : ''}`;
  $('stage-empty').hidden = clip.frames.length > 0;
}
function drawPreview(index) {
  const frame = currentClip().frames[index], size = project.size;
  previewCtx.imageSmoothingEnabled = nativeCtx.imageSmoothingEnabled = false;
  background(previewCtx, preview.width, preview.height); background(nativeCtx, size, size);
  if (frame) { const image = canvasFor(frame); previewCtx.drawImage(image, 0, 0, preview.width, preview.height); nativeCtx.drawImage(image, 0, 0); }
}
function draw() { drawStage(playingIndex >= 0 ? playingIndex : selected); drawPreview(playingIndex >= 0 ? playingIndex : selected); }
function playback(time) {
  if (!playing) return;
  const clip = currentClip(), elapsed = (time - playStart) * Number($('speed').value), total = clip.frames.reduce((sum, frame) => sum + frame.duration, 0);
  const index = clipFrameAt(clip, elapsed);
  if (index !== playingIndex) { playingIndex = index; draw(); [...$('frames').children].forEach((button, at) => button.classList.toggle('playing', at === index)); }
  if (!clip.loop && elapsed >= total) { selected = index; stop(); render(); return; }
  animation = requestAnimationFrame(playback);
}
function play() { if (playing) return stop(); if (!currentClip().frames.length) return notice('먼저 프레임을 가져오세요.'); playing = true; playStart = performance.now(); playingIndex = -1; $('play').textContent = 'Ⅱ 일시정지'; animation = requestAnimationFrame(playback); }
function switchClip(nextMotion, nextDirection = direction) {
  stop(); motion = nextMotion; direction = nextDirection; selected = 0; ensureClip(project, motion, direction); $('fps').value = MOTIONS[motion]?.fps || 10; render();
}
function renderLibrary() {
  const names = new Map(Object.entries(MOTIONS).map(([key, value]) => [key, value.name])); for (const clip of project.clips) if (!names.has(clip.motion)) names.set(clip.motion, clip.name);
  const signature = JSON.stringify([...names]);
  if (signature !== librarySignature) {
    librarySignature = signature; $('motions').replaceChildren();
    for (const [key, name] of names) { const button = document.createElement('button'); button.className = 'motion-button'; button.dataset.motion = key;
      const label = document.createElement('span'), count = document.createElement('span'); label.textContent = name;
      button.append(label, count); button.addEventListener('click', () => { try { switchClip(key); } catch (error) { notice(error.message); } }); $('motions').append(button);
    }
  }
  for (const button of $('motions').children) { button.classList.toggle('active', button.dataset.motion === motion); button.lastElementChild.textContent = `${project.clips.filter((clip) => clip.motion === button.dataset.motion && clip.frames.length).length}/8`; }
  if (!directionsInstalled) {
    directionsInstalled = true;
    for (const [key, name] of Object.entries(DIRECTIONS)) { const button = document.createElement('button'); button.dataset.direction = key; button.textContent = name; button.addEventListener('click', () => { try { switchClip(motion, key); } catch (error) { notice(error.message); } }); $('directions').append(button); }
  }
  for (const button of $('directions').children) button.classList.toggle('active', button.dataset.direction === direction);
  $('clip-count').textContent = `${project.clips.filter((clip) => clip.frames.length).length} CLIPS`;
  $('reference-image').hidden = !project.reference; $('reference-empty').hidden = Boolean(project.reference); if (project.reference) $('reference-image').src = project.reference;
}
function renderTimeline() {
  const clip = currentClip(), signature = clip.key + '/' + clip.frames.map((frame) => frame.id).join(',');
  if (signature !== timelineSignature) {
    timelineSignature = signature; $('frames').replaceChildren();
    if (!clip.frames.length) { const empty = document.createElement('span'); empty.className = 'frames-empty'; empty.textContent = '아직 프레임이 없습니다. 원본 시트를 가져오거나 빈 프레임부터 그려보세요.'; $('frames').append(empty); }
    clip.frames.forEach((frame, index) => { const button = document.createElement('button'); button.className = 'frame'; button.dataset.index = index; button.append(document.createElement('canvas'), document.createElement('span')); button.addEventListener('click', () => { stop(); selected = index; render(); }); $('frames').append(button); });
  }
  clip.frames.forEach((frame, index) => {
    const button = $('frames').children[index]; button.classList.toggle('active', selected === index); button.classList.remove('playing'); button.setAttribute('aria-label', `프레임 ${index + 1}, ${frame.duration}ms${frame.locked ? ', 잠금' : ''}`);
    const thumbnail = button.firstElementChild; thumbnail.width = thumbnail.height = project.size; thumbnail.getContext('2d').drawImage(canvasFor(frame), 0, 0);
    button.lastElementChild.textContent = `${String(index + 1).padStart(2, '0')} · ${frame.duration}ms${frame.locked ? ' ◈' : ''}`;
  });
  const frame = currentFrame(); $('duration').value = frame?.duration || 125; $('offset-x').value = frame?.offset.x || 0; $('offset-y').value = frame?.offset.y || 0; $('frame-lock').checked = Boolean(frame?.locked);
  for (const id of ['duration', 'offset-x', 'offset-y', 'frame-copy', 'frame-delete', 'frame-left', 'frame-right', 'frame-lock']) $(id).disabled = !frame;
  for (const id of ['duration', 'offset-x', 'offset-y']) $(id).disabled ||= Boolean(frame?.locked);
  $('total-time').textContent = `${clip.frames.reduce((sum, frame) => sum + frame.duration, 0)} ms`;
  $('loop').checked = clip.loop;
}
function renderPalette() {
  $('palette-count').textContent = `${project.palette.length} COLORS`;
  const signature = project.palette.join(',');
  if (signature !== paletteSignature) {
    paletteSignature = signature; $('palette').replaceChildren();
    for (const color of project.palette) { const button = document.createElement('button'); button.className = 'swatch'; button.dataset.color = color; button.style.backgroundColor = color; button.title = color; button.setAttribute('aria-label', `색상 ${color}`); button.addEventListener('click', () => { brush = color; $('color').value = color; renderPalette(); }); $('palette').append(button); }
  }
  for (const button of $('palette').children) button.classList.toggle('active', brush === button.dataset.color);
}
function renderQuality() {
  const report = qualityReport(currentClip(), project.size, project.palette, project.pivot);
  $('quality-metrics').textContent = `${report.frames} FRAMES / ${report.colors} COLORS / ${report.duration} ms`;
  $('quality-tag').textContent = report.warnings.length ? `${report.warnings.length} 확인` : '구조 정상'; $('quality-tag').classList.toggle('muted', Boolean(report.warnings.length));
  $('quality-warnings').replaceChildren(); for (const text of report.warnings) { const li = document.createElement('li'); li.textContent = text; $('quality-warnings').append(li); }
}
function render() {
  const clip = currentClip(); selected = Math.max(0, Math.min(selected, clip.frames.length - 1));
  $('project-name').value = project.name; $('description').value = project.description; $('style').value = project.style; $('size').value = project.size;
  $('style-name').textContent = project.styleReference ? '스타일 이미지 연결됨' : '스타일 이미지 없음';
  $('source-history').replaceChildren();
  if (!project.sources.length) { const option = document.createElement('option'); option.textContent = '원본 없음'; option.value = ''; $('source-history').append(option); }
  project.sources.forEach((item, index) => { const option = document.createElement('option'); option.value = index; option.textContent = item.name; option.selected = source?.data === item.image; $('source-history').append(option); });
  $('clip-title').textContent = clip.name; $('clip-meta').textContent = `${project.size} × ${project.size} · ${DIRECTIONS[direction].slice(2)}`;
  const width = Math.min(1024, project.size * Number($('zoom').value)); stage.width = stage.height = width; stage.style.width = Math.min(576, width) + 'px';
  preview.width = preview.height = project.size * Math.max(1, Math.floor(160 / project.size)); native.width = native.height = project.size;
  $('native-caption').textContent = '원본 크기 미리보기';
  $('undo').disabled = !undo.length; $('redo').disabled = !redo.length;
  renderLibrary(); renderTimeline(); renderPalette(); renderQuality(); draw();
  document.body.dataset.ready = 'true'; document.body.dataset.motion = motion; document.body.dataset.direction = direction; document.body.dataset.frames = clip.frames.length;
}
function requireEditable() { const frame = currentFrame(); if (!frame) throw new Error('먼저 ＋ 빈 프레임을 추가하거나 이미지를 가져오세요.'); if (frame.locked) throw new Error('잠긴 프레임입니다. 잠금을 해제한 뒤 수정하세요.'); return frame; }
function setTool(next) { tool = next; stage.dataset.tool = tool; for (const button of $('tools').children) button.classList.toggle('active', button.dataset.tool === tool); }
function logicalPoint(event) { const box = stage.getBoundingClientRect(); return { x: clampInt((event.clientX - box.left) / box.width * project.size - .5, 0, project.size - 1), y: clampInt((event.clientY - box.top) / box.height * project.size - .5, 0, project.size - 1) }; }
stage.addEventListener('pointerdown', (event) => {
  if (event.button !== 0) return; event.preventDefault(); stage.focus(); stop(); const point = logicalPoint(event);
  try {
    if (tool === 'pivot') { checkpoint(); project.pivot = { x: (point.x + .5) / project.size, y: (point.y + .5) / project.size }; changed(); return; }
    const frame = requireEditable(), local = { x: point.x - frame.offset.x, y: point.y - frame.offset.y };
    if (tool === 'picker') { const at = (local.y * project.size + local.x) * 4; if (local.x >= 0 && local.y >= 0 && local.x < project.size && local.y < project.size && frame.pixels[at + 3]) { brush = rgbHex(Array.from(frame.pixels.subarray(at, at + 3))); $('color').value = brush; renderPalette(); } return; }
    checkpoint(); stage.setPointerCapture(event.pointerId); pointer = { id: event.pointerId, start: point, last: local, offset: { ...frame.offset } };
    if (tool === 'fill') { if (local.x >= 0 && local.y >= 0 && local.x < project.size && local.y < project.size) flood(frame.pixels, project.size, local.x, local.y, [...hexRGB(brush), 255]); }
    else if (tool !== 'move') stroke(frame.pixels, project.size, local, local, tool === 'eraser' ? [0, 0, 0, 0] : [...hexRGB(brush), 255]);
    frameCache.clear(); draw();
  } catch (error) { notice(error.message); }
});
stage.addEventListener('pointermove', (event) => {
  if (!pointer || pointer.id !== event.pointerId) return;
  const frame = currentFrame(), point = logicalPoint(event), local = { x: point.x - frame.offset.x, y: point.y - frame.offset.y };
  if (tool === 'move') frame.offset = { x: clampInt(pointer.offset.x + point.x - pointer.start.x, -project.size, project.size), y: clampInt(pointer.offset.y + point.y - pointer.start.y, -project.size, project.size) };
  else if (tool === 'pen' || tool === 'eraser') stroke(frame.pixels, project.size, pointer.last, local, tool === 'eraser' ? [0, 0, 0, 0] : [...hexRGB(brush), 255]);
  pointer.last = local; frameCache.clear(); draw();
});
function endStroke() { if (pointer) { pointer = null; changed(); } }
for (const type of ['pointerup', 'pointercancel', 'lostpointercapture']) stage.addEventListener(type, endStroke);
$('tools').addEventListener('click', (event) => { const button = event.target.closest('[data-tool]'); if (button) setTool(button.dataset.tool); });
on('undo', 'click', () => { if (!undo.length) return; stop(); redo.push({ project: structuredClone(project), motion, direction, selected }); const snapshot = undo.pop(); undoBytes -= snapshot.bytes; ({ project, motion, direction, selected } = snapshot); changed(); });
on('redo', 'click', () => { if (!redo.length) return; stop(); const snapshot = redo.pop(); const remaining = redo; checkpoint(); redo = remaining; ({ project, motion, direction, selected } = snapshot); changed(); });
on('frame-add', 'click', () => { const clip = currentClip(); if (clip.frames.length >= LIMITS.frames) throw new Error('클립당 최대 32프레임입니다.'); capacity(project, 1); checkpoint(); clip.frames.push(createFrame(project.size, Math.round(1000 / clampInt($('fps').value, 1, 50, 8)))); selected = clip.frames.length - 1; changed(); });
on('frame-copy', 'click', () => { const clip = currentClip(), frame = currentFrame(); if (!frame) return; if (clip.frames.length >= LIMITS.frames) throw new Error('클립당 최대 32프레임입니다.'); capacity(project, 1); checkpoint(); clip.frames.splice(selected + 1, 0, duplicateFrame(frame)); selected++; changed(); });
on('frame-delete', 'click', () => { requireEditable(); checkpoint(); currentClip().frames.splice(selected, 1); changed(); });
for (const [id, step] of [['frame-left', -1], ['frame-right', 1]]) on(id, 'click', () => { const clip = currentClip(), next = selected + step; if (next < 0 || next >= clip.frames.length) return; requireEditable(); if (clip.frames[next].locked) throw new Error('옆 프레임이 잠겨 있습니다.'); checkpoint(); [clip.frames[selected], clip.frames[next]] = [clip.frames[next], clip.frames[selected]]; selected = next; changed(); });
on('duration', 'change', () => { const frame = requireEditable(); checkpoint(); frame.duration = clampInt($('duration').value, 20, 2000, 125); changed(); });
for (const axis of ['x', 'y']) on(`offset-${axis}`, 'change', () => { const frame = requireEditable(); checkpoint(); frame.offset[axis] = clampInt($(`offset-${axis}`).value, -project.size, project.size); changed(); });
on('frame-lock', 'change', () => { const frame = currentFrame(); if (!frame) return; checkpoint(); frame.locked = $('frame-lock').checked; changed(); });
on('baseline', 'click', () => { const clip = currentClip(); if (!clip.frames.length) return; if (!confirm('발 높이를 통일합니다. 점프·달리기·구르기의 자연스러운 높이 변화가 사라질 수 있습니다. 적용할까요?')) return;
  const boxes = clip.frames.map((frame) => bounds(shifted(frame, project.size), project.size)), bottoms = boxes.filter(Boolean).map((box) => box.bottom); if (!bottoms.length) return;
  const target = Math.max(...bottoms); checkpoint(); clip.frames.forEach((frame, index) => { if (boxes[index] && !frame.locked) frame.offset.y += target - boxes[index].bottom; }); changed();
});
on('timing', 'click', () => { checkpoint(); const duration = Math.round(1000 / clampInt($('fps').value, 1, 50, 8)); for (const frame of currentClip().frames) if (!frame.locked) frame.duration = duration; changed(); });
on('loop', 'change', () => { checkpoint(); currentClip().loop = $('loop').checked; changed(); });
on('play', 'click', play); on('step', 'click', () => { stop(); selected = (selected + 1) % Math.max(1, currentClip().frames.length); render(); });
on('speed', 'change', () => { if (playing) { playStart = performance.now(); playingIndex = -1; } });
for (const id of ['onion', 'grid', 'guides', 'background']) on(id, 'change', draw); on('zoom', 'change', render);
on('color', 'input', () => { brush = $('color').value; renderPalette(); });
on('color-add', 'click', () => { if (project.palette.includes(brush)) return; if (project.palette.length >= 64) throw new Error('공통 팔레트는 최대 64색입니다.'); checkpoint(); project.palette.push(brush); changed(); });
on('palette-extract', 'click', () => { const palette = extractPalette(currentClip().frames.map((frame) => frame.pixels), Number($('palette-size').value), Number($('alpha').value)); if (!palette.length) throw new Error('추출할 색상이 없습니다.'); checkpoint(); project.palette = palette; changed(); });
on('palette-apply', 'click', () => { if (!confirm('프로젝트의 잠기지 않은 모든 프레임을 공통 팔레트로 정리합니다. 계속할까요?')) return; checkpoint(); for (const clip of project.clips) for (const frame of clip.frames) if (!frame.locked) frame.pixels = quantize(frame.pixels, project.palette, clampInt($('alpha').value, 1, 255, 96)); changed(); });
for (const [id, key] of [['project-name', 'name'], ['description', 'description'], ['style', 'style']]) {
  on(id, 'focus', checkpoint);
  on(id, 'input', () => { project[key] = $(id).value; scheduleSave(); });
}
on('custom-motion', 'click', () => { const name = prompt('모션 이름 (예: 책 읽기, 낚시, 인사)'); if (!name?.trim()) return; checkpoint(); const key = 'custom-' + Date.now().toString(36); const clip = ensureClip(project, key, direction); clip.name = name.trim().slice(0, 60); switchClip(key); changed(); });
async function pickFile(accept, use) { const input = $('file-input'); input.accept = accept; input.value = ''; input.onchange = async () => { const file = input.files[0]; if (!file) return; try { await use(file); } catch (error) { notice(error.message); } }; input.click(); }
async function imageFrom(data) { return new Promise((resolve, reject) => { const image = new Image(); image.onload = () => { if (image.width * image.height > 4194304 || image.width > 4096 || image.height > 4096) reject(new Error('참고 이미지는 최대 4096px, 총 4백만 픽셀까지 가능합니다.')); else resolve(image); }; image.onerror = () => reject(new Error('이미지를 읽을 수 없습니다.')); image.src = data; }); }
async function readImage(file) {
  if (!['image/png', 'image/jpeg', 'image/webp'].includes(file.type) || file.size > LIMITS.sourceBytes) throw new Error('PNG·JPG·WebP, 최대 6MB 이미지가 필요합니다.');
  const data = await new Promise((resolve, reject) => { const reader = new FileReader(); reader.onload = () => resolve(reader.result); reader.onerror = () => reject(new Error('파일 읽기 실패')); reader.readAsDataURL(file); });
  await imageFrom(data); return data;
}
function retainSource(data, name, prompt = '', metadata = {}) {
  const existing = project.sources.find((item) => item.image === data);
  project.sources = project.sources.filter((item) => item.image !== data);
  project.sources.push({ ...existing, image: data, name, prompt: prompt || existing?.prompt || '', ...metadata }); project.sources = project.sources.slice(-4);
}
async function setSource(data, name, mode = 'sheet', grid = null) {
  const image = await imageFrom(data); source = { data, image, name }; sourceMode = mode;
  $('source-image').src = data; $('source-name').textContent = name; $('source-preview').hidden = false; $('import-apply').disabled = false;
  $('import-apply').textContent = mode === 'reference' ? '캐릭터 기준으로 적용' : mode === 'frame' ? '선택 프레임에 적용' : '현재 모션에 적용';
  $('import-start').value = 1;
  if (mode !== 'sheet') { $('import-cols').value = $('import-rows').value = $('import-count').value = 1; }
  if (grid) for (const [key, value] of Object.entries(grid)) $(`import-${key}`).value = value;
}
on('source-history', 'change', async () => { const item = project.sources[Number($('source-history').value)]; if (item) await setSource(item.image, item.name, item.mode || 'sheet', item.grid); });
on('reference-upload', 'click', () => pickFile('image/png,image/jpeg,image/webp', async (file) => { const data = await readImage(file); checkpoint(); project.reference = data; changed(); }));
on('reference-current', 'click', () => { const frame = currentFrame(); if (!frame || !bounds(frame.pixels, project.size)) throw new Error('기준으로 사용할 프레임이 없습니다.'); checkpoint(); project.reference = canvasFor(frame).toDataURL('image/png'); changed(); });
on('style-upload', 'click', () => pickFile('image/png,image/jpeg,image/webp', async (file) => { const data = await readImage(file); checkpoint(); project.styleReference = data; changed(); }));
on('style-clear', 'click', () => { checkpoint(); project.styleReference = null; changed(); });
on('source-upload', 'click', () => pickFile('image/png,image/jpeg,image/webp', async (file) => { const data = await readImage(file); await setSource(data, file.name); retainSource(data, file.name, '', { mode: 'sheet' }); scheduleSave(); render(); }));
function sliced(image, cols, rows, count, { paletteMode = 'existing', paletteCount = 32, alpha = 96, removeBackground = false, start = 0, margin = 0 } = {}) {
  if (start + count > cols * rows) throw new Error('시작 셀과 사용 수가 열 × 행 범위를 벗어납니다.');
  if (cols > image.width || rows > image.height) throw new Error('셀의 열·행이 원본 픽셀보다 많습니다.');
  const size = project.size, tileWidth = image.width / cols, tileHeight = image.height / rows, canvas = document.createElement('canvas'); canvas.width = canvas.height = size;
  const context = canvas.getContext('2d', { willReadFrequently: true }); context.imageSmoothingEnabled = false;
  const arrays = [];
  for (let index = 0; index < count; index++) {
    context.clearRect(0, 0, size, size);
    // Preserve the cell aspect ratio AND all pose placement. Letterbox non-square cells; never trim each pose independently.
    const available = size - margin * 2, ratio = Math.min(available / tileWidth, available / tileHeight), width = Math.round(tileWidth * ratio), height = Math.round(tileHeight * ratio), cell = index + start;
    context.drawImage(image, cell % cols * tileWidth, Math.floor(cell / cols) * tileHeight, tileWidth, tileHeight, Math.floor((size - width) / 2), Math.floor((size - height) / 2), width, height);
    let pixels = context.getImageData(0, 0, size, size).data;
    if (removeBackground) pixels = removeEdgeBackground(pixels, size, size, $('bg-color').value);
    arrays.push(pixels);
  }
  const palette = paletteMode === 'extract' ? extractPalette(arrays, paletteCount, alpha) : project.palette;
  if (!palette.length) throw new Error('추출할 픽셀이 없습니다. 알파 임계값과 배경색을 확인하세요.');
  return { palette, arrays: arrays.map((pixels) => quantize(pixels, palette, alpha)) };
}
on('import-apply', 'click', () => {
  if (!source) return;
  if (sourceMode === 'reference') { checkpoint(); project.reference = source.data; retainSource(source.data, source.name); changed(); notice('캐릭터 기준 이미지를 연결했습니다. 이제 모션을 생성하세요.'); return; }
  const cols = clampInt($('import-cols').value, 1, 16, 4), rows = clampInt($('import-rows').value, 1, 16, 2), count = clampInt($('import-count').value, 1, 32, 8), clip = currentClip();
  const append = sourceMode !== 'frame' && $('append').checked;
  if (append && clip.frames.length + count > LIMITS.frames) throw new Error('클립당 최대 32프레임입니다.');
  if (sourceMode === 'frame' && currentFrame()?.locked) throw new Error('잠긴 프레임은 교체할 수 없습니다.');
  if (!append && sourceMode !== 'frame' && clip.frames.slice(count).some((frame) => frame.locked)) throw new Error('새 시트보다 뒤에 잠긴 프레임이 있습니다. 사용 수를 늘리거나 잠금을 해제하세요.');
  capacity(project, sourceMode === 'frame' ? Number(!currentFrame()) : append ? count : count - clip.frames.length);
  const result = sliced(source.image, cols, rows, count, { paletteMode: $('palette-mode').value, paletteCount: Number($('palette-size').value), alpha: clampInt($('alpha').value, 1, 255, 96), removeBackground: $('remove-bg').checked, start: clampInt($('import-start').value, 1, 256, 1) - 1, margin: clampInt($('import-margin').value, 0, Math.min(32, Math.floor(project.size / 4)), 4) });
  if (!append && sourceMode !== 'frame' && clip.frames.length && !confirm('현재 모션의 잠기지 않은 프레임을 교체합니다. 실행 취소할 수 있습니다. 적용할까요?')) return;
  checkpoint();
  if (sourceMode === 'frame') { const frame = currentFrame(); if (frame) frame.pixels = result.arrays[0]; else clip.frames.push(createFrame(project.size, 125, result.arrays[0])); }
  else { const imported = result.arrays.map((pixels, index) => !append && clip.frames[index]?.locked ? clip.frames[index] : createFrame(project.size, Math.round(1000 / clampInt($('fps').value, 1, 50, 8)), pixels)); clip.frames = append ? [...clip.frames, ...imported] : imported; }
  project.palette = result.palette;
  retainSource(source.data, source.name, '', { mode: sourceMode, grid: { cols, rows, count, start: Number($('import-start').value), margin: clampInt($('import-margin').value, 0, Math.min(32, Math.floor(project.size / 4)), 4) } });
  selected = 0; changed(); notice('원본을 보존하고 프레임을 적용했습니다. 재생으로 루프를 확인하세요.');
});
async function openSample(ask = true) {
  if (ask && !confirm('현재 작업을 샘플로 바꿉니다. .json 저장으로 현재 프로젝트를 보관했나요?')) return;
  const response = await fetch('/assets/adventurer-motions.png'); if (!response.ok) throw new Error('샘플 에셋을 읽지 못했습니다.');
  const data = await readImage(new File([await response.blob()], 'adventurer-motions.png', { type: 'image/png' })), image = await imageFrom(data);
  checkpoint(); project = createProject(96); project.name = '샘플 · 작은 탐험가'; project.sources = [{ name: 'AI 원본 · 탐험가 4×4', image: data, mode: 'sheet', grid: { cols: 4, rows: 4, count: 4, start: 1, margin: 4 }, prompt: 'Original quarter-view adventurer, teal cloak, cream shirt, leather satchel; 4x4 sprite sheet: idle, walk, run, roll; consistent identity, transparent background.' }];
  const result = sliced(image, 4, 4, 16, { paletteMode: 'extract', paletteCount: 48, margin: 4 }); project.palette = result.palette;
  ['idle', 'walk', 'run', 'roll'].forEach((name, row) => { const clip = ensureClip(project, name, 'se'); clip.frames = result.arrays.slice(row * 4, row * 4 + 4).map((pixels) => createFrame(project.size, Math.round(1000 / (name === 'idle' ? 5 : name === 'roll' ? 10 : 8)), pixels)); });
  motion = 'idle'; direction = 'se'; selected = 0; frameCache.clear(); project.reference = canvasFor(currentFrame()).toDataURL('image/png');
  $('palette-mode').value = 'existing'; $('fps').value = 5; $('zoom').value = 4; await setSource(data, 'AI 원본 · 4×4 샘플', 'sheet', project.sources[0].grid);
  changed();
}
on('sample', 'click', () => openSample());
on('new-project', 'click', () => { if (!confirm('새 프로젝트를 만듭니다. 기존 작업은 .json으로 저장했나요?')) return; checkpoint(); project = createProject(Number($('size').value)); source = null; sourceMode = 'sheet'; $('source-preview').hidden = true; $('import-apply').disabled = true; motion = 'idle'; direction = 'se'; selected = 0; changed(); });
on('size', 'change', () => {
  const next = Number($('size').value), total = project.clips.reduce((sum, clip) => sum + clip.frames.length, 0);
  if (next === project.size) return; if (total * next * next * 4 > LIMITS.pixelBytes) { $('size').value = project.size; throw new Error('새 해상도에서 프로젝트 용량 한도를 초과합니다.'); }
  if (!confirm(`모든 프레임을 ${next}×${next}로 변환합니다. 잠긴 프레임도 프로젝트 해상도에 맞춰집니다. 원본 시트를 다시 가져오면 더 좋은 결과를 얻을 수 있습니다. 계속할까요?`)) { $('size').value = project.size; return; }
  checkpoint(); const old = project.size, canvas = document.createElement('canvas'); canvas.width = canvas.height = next; const context = canvas.getContext('2d', { willReadFrequently: true }); context.imageSmoothingEnabled = false;
  for (const clip of project.clips) for (const frame of clip.frames) { context.clearRect(0, 0, next, next); context.drawImage(canvasFor(frame, false), 0, 0, next, next); frame.pixels = context.getImageData(0, 0, next, next).data; frame.offset = { x: Math.round(frame.offset.x * next / old), y: Math.round(frame.offset.y * next / old) }; }
  project.size = next; changed();
});
function download(blob, name) { const url = URL.createObjectURL(blob), a = document.createElement('a'); a.href = url; a.download = name; a.click(); setTimeout(() => URL.revokeObjectURL(url), 30000); }
function downloadJSON(value, name) { download(new Blob([typeof value === 'string' ? value : JSON.stringify(value, null, 2)], { type: 'application/json' }), name); }
async function downloadCanvas(canvas, name) { const blob = await new Promise((resolve) => canvas.toBlob(resolve, 'image/png')); if (!blob) throw new Error('PNG를 만들지 못했습니다.'); download(blob, name); }
on('save-project', 'click', () => { downloadJSON(serialize(project), 'pixel-motion-project.json'); notice('프로젝트와 원본 이미지를 .json으로 저장했습니다.'); });
on('load-project', 'click', () => pickFile('.json,application/json', async (file) => { if (file.size > 80 * 1024 * 1024) throw new Error('프로젝트는 최대 80MB입니다.'); const next = deserialize(await file.text()); if (!confirm('현재 작업을 이 프로젝트로 바꿀까요?')) return; checkpoint(); project = next; const clip = next.clips.find((entry) => entry.frames.length) || ensureClip(next, 'idle', 'se'); motion = clip.motion; direction = clip.direction; selected = 0; source = null; $('source-preview').hidden = true; $('import-apply').disabled = true; if (next.sources.length) { const item = next.sources.at(-1); await setSource(item.image, item.name, item.mode || 'sheet', item.grid); } changed(); }));
function exportPlan() {
  const clips = ($('export-scope').value === 'clip' ? [currentClip()] : project.clips).filter((clip) => clip.frames.length);
  if (!clips.length) throw new Error('내보낼 프레임이 없습니다.');
  const metadata = atlasMetadata(project, clips, clampInt($('export-cols').value, 1, 16, 8), clampInt($('export-padding').value, 0, 8, 1));
  if (metadata.size.w > 8192 || metadata.size.h > 8192 || metadata.size.w * metadata.size.h > 16777216) throw new Error('PNG 시트가 너무 큽니다. 열 수를 조정하거나 현재 모션만 내보내세요.');
  return { clips, metadata };
}
on('export-open', 'click', () => $('export-dialog').showModal());
on('export-png', 'click', async () => { const { clips, metadata } = exportPlan(), canvas = document.createElement('canvas'); canvas.width = metadata.size.w; canvas.height = metadata.size.h; const context = canvas.getContext('2d'); let index = 0;
  for (const clip of clips) for (const frame of clip.frames) { const rect = metadata.frames[index++].frame; context.drawImage(canvasFor(frame), rect.x, rect.y); } await downloadCanvas(canvas, 'sprites.png'); });
on('export-meta', 'click', () => downloadJSON(exportPlan().metadata, 'animations.json'));
on('export-frame', 'click', () => { const frame = currentFrame(); if (!frame) throw new Error('선택된 프레임이 없습니다.'); return downloadCanvas(canvasFor(frame), `${motion}-${direction}-${String(selected + 1).padStart(2, '0')}.png`); });
// Real APNG encoder, full RGBA frames, per-frame timing. No fake GIF or moving static-image CSS.
const crcTable = Uint32Array.from({ length: 256 }, (_, n) => { let c = n; for (let i = 0; i < 8; i++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c >>> 0; });
function pngChunk(type, bytes = new Uint8Array()) {
  const result = new Uint8Array(bytes.length + 12), view = new DataView(result.buffer); view.setUint32(0, bytes.length);
  const name = new TextEncoder().encode(type); result.set(name, 4); result.set(bytes, 8); let crc = 0xffffffff;
  for (const value of result.subarray(4, bytes.length + 8)) crc = crcTable[(crc ^ value) & 255] ^ (crc >>> 8); view.setUint32(bytes.length + 8, (crc ^ 0xffffffff) >>> 0); return result;
}
async function animatedPNG(clip) {
  if (!clip.frames.length) throw new Error('프레임이 없습니다.'); if (!globalThis.CompressionStream) throw new Error('이 브라우저는 APNG 압축을 지원하지 않습니다. 최신 브라우저 또는 시트 PNG를 사용하세요.');
  const size = project.size, header = new Uint8Array(13), hv = new DataView(header.buffer); hv.setUint32(0, size); hv.setUint32(4, size); header[8] = 8; header[9] = 6;
  const actl = new Uint8Array(8), av = new DataView(actl.buffer); av.setUint32(0, clip.frames.length); av.setUint32(4, clip.loop ? 0 : 1);
  const chunks = [new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]), pngChunk('IHDR', header), pngChunk('acTL', actl)]; let sequence = 0;
  for (let index = 0; index < clip.frames.length; index++) {
    const frame = clip.frames[index], control = new Uint8Array(26), v = new DataView(control.buffer); v.setUint32(0, sequence++); v.setUint32(4, size); v.setUint32(8, size); v.setUint16(20, frame.duration); v.setUint16(22, 1000); chunks.push(pngChunk('fcTL', control));
    const pixels = shifted(frame, size), raw = new Uint8Array((size * 4 + 1) * size); for (let y = 0; y < size; y++) raw.set(pixels.subarray(y * size * 4, (y + 1) * size * 4), y * (size * 4 + 1) + 1);
    const compressed = new Uint8Array(await new Response(new Blob([raw]).stream().pipeThrough(new CompressionStream('deflate'))).arrayBuffer());
    if (!index) chunks.push(pngChunk('IDAT', compressed)); else { const data = new Uint8Array(compressed.length + 4); new DataView(data.buffer).setUint32(0, sequence++); data.set(compressed, 4); chunks.push(pngChunk('fdAT', data)); }
  }
  chunks.push(pngChunk('IEND')); return new Blob(chunks, { type: 'image/png' });
}
on('export-apng', 'click', async () => { const clip = structuredClone(currentClip()); download(await animatedPNG(clip), `${motion}-${direction}-animated.png`); });
function promptOptions() { return { mode: $('generate-mode').value, count: $('generate-mode').value === 'frame' ? Math.max(1, currentClip().frames.length) : Number($('generate-count').value), instruction: $('instruction').value, frame: selected }; }
on('copy-prompt', 'click', async () => { const text = buildPrompt(project, currentClip(), promptOptions()); try { await navigator.clipboard.writeText(text); notice('프롬프트를 복사했습니다. 생성한 시트를 가져오기로 연결하세요.'); } catch { download(new Blob([text], { type: 'text/plain' }), `${motion}-${direction}-prompt.txt`); notice('클립보드를 사용할 수 없어 프롬프트 파일로 저장했습니다.'); } });
async function status() {
  const response = await fetch('/api/status'); if (!response.ok) throw new Error('로컬 서버 상태를 확인하지 못했습니다.'); const data = await response.json(); aiConfigured = data.configured;
  $('ai-status').textContent = aiConfigured ? 'AI 연결 준비' : 'AI 키 미설정'; $('ai-status').classList.toggle('muted', !aiConfigured); $('generate').disabled = !aiConfigured || Boolean(generating);
  $('generation-info').textContent = aiConfigured ? `${data.model} · 버튼 확인 후 1장만 생성. 참고 이미지는 외부 API로 전송됩니다.` : '서버 실행 환경에 OPENAI_API_KEY를 설정하면 생성이 활성화됩니다. 키 없이도 프롬프트 복사·가져오기·편집 가능.';
}
on('generate', 'click', () => {
  if (generating || !aiConfigured) return;
  if ($('generate-mode').value !== 'reference' && !project.reference) throw new Error('모션 일관성을 위해 먼저 캐릭터 기준 이미지를 지정하세요.');
  if ($('generate-mode').value === 'frame') requireEditable(); $('cost-dialog').showModal();
});
$('cost-dialog').addEventListener('close', async () => {
  if ($('cost-dialog').returnValue !== 'confirm' || generating) return;
  const options = promptOptions(), promptText = buildPrompt(project, currentClip(), options), clipKey = currentClip().key, frameIndex = selected, startRevision = revision;
  const references = []; if (project.reference) references.push(project.reference);
  if (options.mode === 'frame' && currentFrame()) references.push(canvasFor(currentFrame()).toDataURL('image/png'));
  if (project.styleReference) references.push(project.styleReference);
  generating = new AbortController(); $('generate').disabled = true; $('cancel-generate').hidden = false; $('job-state').textContent = '생성 중 · 수 분 걸릴 수 있습니다. 결과는 검토 후 직접 적용합니다.';
  try {
    const response = await fetch('/api/generate', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ prompt: promptText, references, quality: $('quality').value, confirmCost: true }), signal: generating.signal });
    const result = await response.json(); if (!response.ok) throw new Error(result.error || '이미지 생성 실패');
    await setSource(result.image, `AI ${clipKey} · ${new Date().toLocaleTimeString('ko-KR')}`, options.mode);
    if (options.mode === 'sheet') { $('import-cols').value = Math.min(4, options.count); $('import-rows').value = Math.ceil(options.count / Math.min(4, options.count)); $('import-count').value = options.count; }
    const targetChanged = startRevision !== revision || currentClip().key !== clipKey || (options.mode === 'frame' && selected !== frameIndex);
    const grid = { cols: Number($('import-cols').value), rows: Number($('import-rows').value), count: Number($('import-count').value), start: 1, margin: clampInt($('import-margin').value, 0, 32, 4) };
    retainSource(result.image, source.name, promptText, { mode: options.mode, grid }); scheduleSave(); render();
    $('job-state').dataset.prompt = promptText; $('job-state').textContent = `생성 완료 · ${clipKey}\n${targetChanged ? '작업 대상이 바뀌었습니다. 적용할 모션/방향·프레임을 다시 확인하세요.' : '원본은 자동 저장됩니다. 셀 구성을 확인한 뒤 아래에서 적용하세요.'}`;
  } catch (error) { $('job-state').textContent = error.name === 'AbortError' ? '생성을 취소했습니다. 이미 처리된 요청에는 비용이 발생할 수 있습니다.' : error.message; }
  finally { generating = null; $('cancel-generate').hidden = true; $('generate').disabled = !aiConfigured; }
});
on('cancel-generate', 'click', () => generating?.abort());
document.addEventListener('keydown', (event) => {
  if (event.target.closest('input,textarea,select,dialog') || pointer) return;
  const key = event.key.toLowerCase();
  if ((event.ctrlKey || event.metaKey) && key === 'z') { event.preventDefault(); $(event.shiftKey ? 'redo' : 'undo').click(); return; }
  if (event.ctrlKey || event.metaKey || event.altKey) return;
  if (event.code === 'Space') { event.preventDefault(); play(); }
  else if (['ArrowLeft', 'ArrowRight'].includes(event.key)) { event.preventDefault(); stop(); selected = (selected + (event.key === 'ArrowRight' ? 1 : -1) + currentClip().frames.length) % Math.max(1, currentClip().frames.length); render(); }
  else if ({ b: 'pen', e: 'eraser', f: 'fill', i: 'picker', m: 'move' }[key]) setTool({ b: 'pen', e: 'eraser', f: 'fill', i: 'picker', m: 'move' }[key]);
});
window.addEventListener('beforeunload', (event) => { if (dirty || generating) { event.preventDefault(); event.returnValue = ''; } });
document.addEventListener('visibilitychange', () => { if (document.hidden) { stop(); if (dirty) flushSave(); } });
const reload = new EventSource('/events'); reload.onmessage = async () => { if (generating || pointer) { notice('파일이 변경되었습니다. 생성/편집을 마치고 새로고침하세요.'); return; } await flushSave(); if (!dirty) location.reload(); };
async function boot() {
  try { const saved = await loadProject(); if (saved) { project = deserialize(saved); const clip = project.clips.find((item) => item.frames.length) || ensureClip(project, 'idle', 'se'); motion = clip.motion; direction = clip.direction; $('save-state').textContent = '이 브라우저에서 복원됨'; if (project.sources.length) { const item = project.sources.at(-1); await setSource(item.image, item.name, item.mode || 'sheet', item.grid); } } else { await openSample(false); } }
  catch (error) { notice(`작업 복원 실패: ${error.message}. 프로젝트 파일을 열거나 샘플로 시작하세요.`); $('save-state').textContent = '프로젝트 파일 저장 권장'; }
  render(); status().catch((error) => notice(error.message));
}
boot();
