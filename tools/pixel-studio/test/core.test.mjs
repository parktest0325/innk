import test from 'node:test';
import assert from 'node:assert/strict';
import { createProject, createFrame, ensureClip, duplicateFrame, capacity, bounds, stroke, flood, shifted, quantize, extractPalette, removeEdgeBackground, qualityReport, clipFrameAt, buildPrompt, serialize, deserialize, atlasMetadata } from '../public/core.js';

test('project serialization roundtrip and hostile/corrupt file limits', () => {
  const project = createProject(32), clip = ensureClip(project, 'idle', 'se');
  clip.frames.push(createFrame(32)); stroke(clip.frames[0].pixels, 32, { x: 2, y: 3 }, { x: 8, y: 3 }, [12, 34, 56, 255]); clip.frames[0].locked = true;
  const restored = deserialize(serialize(project)); assert.deepEqual(restored.clips[0].frames[0].pixels, clip.frames[0].pixels); assert(restored.clips[0].frames[0].locked);
  assert.notEqual(restored.clips[0].frames[0].id, clip.frames[0].id);
  for (const mutate of [value => value.version = 9, value => value.size = 4096, value => value.palette = ['javascript:alert(1)'], value => value.reference = 'https://example.com/a.png', value => value.clips[0].frames[0].pixels = 'broken', value => value.clips[0].frames[0].duration = 0, value => value.clips.push(value.clips[0]), value => value.clips[0].direction = '__proto__', value => value.pivot.x = -1]) {
    const value = JSON.parse(serialize(project)); mutate(value); assert.throws(() => deserialize(JSON.stringify(value)));
  }
});
test('stroke/fill stay inside the grid and produce independent frames', () => {
  const frame = createFrame(32); stroke(frame.pixels, 32, { x: -3, y: 0 }, { x: 35, y: 0 }, [10, 20, 30, 255]);
  assert.equal(bounds(frame.pixels, 32).count, 32); flood(frame.pixels, 32, 4, 4, [50, 60, 70, 255]); assert.equal(bounds(frame.pixels, 32).count, 1024);
  const copy = duplicateFrame(frame); copy.pixels[0] = 1; assert.equal(frame.pixels[0], 10); assert.notEqual(frame.id, copy.id);
  frame.offset = { x: 1, y: -1 }; const moved = shifted(frame, 32); assert.equal(moved[3], 0); assert.deepEqual(Array.from(moved.subarray(4, 8)), [50, 60, 70, 255]);
});
test('sequence palette is deterministic/shared and removes fractional alpha', () => {
  const arrays = [new Uint8ClampedArray([255, 0, 0, 255, 0, 255, 0, 255]), new Uint8ClampedArray([0, 0, 255, 255, 250, 1, 1, 80])];
  const palette = extractPalette(arrays, 3, 96); assert.equal(palette.length, 3); assert.deepEqual(extractPalette(arrays, 3, 96), palette);
  const result = quantize(arrays[1], palette, 96); assert.deepEqual(Array.from(result.subarray(4)), [0, 0, 0, 0]); assert.equal(result[3], 255);
  assert.deepEqual(extractPalette([new Uint8ClampedArray(8)], 32), []);
});
test('reserved palette accents survive rare-pixel export within the common color limit', () => {
  const background = new Uint8ClampedArray(2048 * 4);
  for (let i = 0; i < background.length; i += 4) background.set([180 + (i / 4) % 50, 175, 170, 255], i);
  const accents = new Uint8ClampedArray([249, 204, 48, 255, 207, 35, 64, 255, 255, 250, 242, 255, 249, 204, 48, 20]);
  const arrays = [background, accents], reserved = ['#F9CC30', '#cf2340', '#fffaf2', '#f9cc30'];
  const palette = extractPalette(arrays, 8, 220, reserved);
  assert(palette.length <= 8);
  for (const color of ['#f9cc30', '#cf2340', '#fffaf2']) assert(palette.includes(color));
  assert.deepEqual(extractPalette(arrays, 8, 220, reserved), palette);
  const result = quantize(accents, palette, 220);
  assert.deepEqual(Array.from(result.subarray(0, 12)), Array.from(accents.subarray(0, 12)));
  assert.deepEqual(Array.from(result.subarray(12)), [0, 0, 0, 0]);
  assert.deepEqual(extractPalette(arrays, 8, 220, []), extractPalette(arrays, 8, 220));
});
test('reserved palette colors validate input and handle empty or fully reserved palettes', () => {
  const arrays = [new Uint8ClampedArray(8)];
  assert.deepEqual(extractPalette(arrays, 3, 220, ['#ABCDEF', '#abcdef']), ['#abcdef']);
  assert.deepEqual(extractPalette(arrays, 1, 220, ['#abcdef']), ['#abcdef']);
  assert.throws(() => extractPalette(arrays, 1, 220, ['#abcdef', '#fedcba']));
  for (const invalid of ['#ffffff', ['bad'], [null], ['#ffff'], ['#zzzzzz']]) assert.throws(() => extractPalette(arrays, 8, 220, invalid));
});
test('background removal only floods edge-connected colors, preserves interior costume', () => {
  const data = new Uint8ClampedArray(5 * 5 * 4).fill(255);
  for (let y = 1; y <= 3; y++) for (let x = 1; x <= 3; x++) if (x !== 2 || y !== 2) data.set([20, 20, 20, 255], (y * 5 + x) * 4);
  const result = removeEdgeBackground(data, 5, 5, '#ffffff', 0);
  assert.equal(result[3], 0); assert.equal(result[(2 * 5 + 2) * 4 + 3], 255); assert.equal(result[(1 * 5 + 1) * 4 + 3], 255);
});
test('quality warnings are structural, include clipping and idle baseline jitter', () => {
  const project = createProject(32), clip = ensureClip(project, 'idle', 'se'); clip.frames = [createFrame(32), createFrame(32)];
  stroke(clip.frames[0].pixels, 32, { x: 4, y: 20 }, { x: 10, y: 20 }, [84, 140, 144, 255]); stroke(clip.frames[1].pixels, 32, { x: 4, y: 26 }, { x: 10, y: 26 }, [84, 140, 144, 255]);
  assert(qualityReport(clip, 32, project.palette, project.pivot).warnings.some(text => text.includes('발 높이')));
  clip.frames[1].offset.x = -10; assert(qualityReport(clip, 32, project.palette, project.pivot).warnings.some(text => text.includes('잘립니다')));
});
test('per-frame durations and looping/one-shot semantics', () => {
  const clip = { loop: true, frames: [{ duration: 100 }, { duration: 200 }, { duration: 50 }] };
  assert.equal(clipFrameAt(clip, 99), 0); assert.equal(clipFrameAt(clip, 100), 1); assert.equal(clipFrameAt(clip, 300), 2); assert.equal(clipFrameAt(clip, 350), 0);
  clip.loop = false; assert.equal(clipFrameAt(clip, 2000), 2);
});
test('atlas maps each real cell with padding, durations, offsets and all directions', () => {
  const project = createProject(32), first = ensureClip(project, 'idle', 'se'), second = ensureClip(project, 'walk', 'nw');
  first.frames = [createFrame(32, 125), createFrame(32, 250)]; second.frames = [createFrame(32, 100)]; second.frames[0].offset.x = 2;
  const meta = atlasMetadata(project, project.clips, 2, 1); assert.deepEqual(meta.size, { w: 68, h: 68 }); assert.deepEqual(meta.frames[2].frame, { x: 1, y: 35, w: 32, h: 32 }); assert.equal(meta.frames[1].duration, 250); assert.equal(meta.animations['walk/nw'].from, 2); assert.equal(meta.frames[2].offset.x, 2);
});
test('prompt locks identity, palette, direction, breathing and uniform cell placement', () => {
  const project = createProject(96); project.reference = 'data:image/png;base64,abcd'; const clip = ensureClip(project, 'idle', 'nw');
  const prompt = buildPrompt(project, clip, { count: 8, instruction: 'cloak drifts gently' });
  for (const text of ['CANONICAL', '96x96', '8 sequential', '4 columns', '2 rows', 'breathing', 'do not normalize', 'cloak drifts gently']) assert(prompt.toLowerCase().includes(text.toLowerCase()));
  assert(buildPrompt(project, clip, { mode: 'frame', frame: 1, count: 8 }).includes('frame 2/8'));
  assert(buildPrompt(project, clip, { mode: 'reference' }).includes('ONE centered'));
});
test('bounded clip and pixel budgets', () => {
  const project = createProject(256), clip = ensureClip(project, 'idle', 'se'); clip.frames = Array(80).fill({});
  assert.throws(() => capacity(project, 1));
  const crowded = createProject(); for (let i = 0; i < 48; i++) ensureClip(crowded, `custom-${i}`, 'se'); assert.throws(() => ensureClip(crowded, 'extra', 'se'));
});
