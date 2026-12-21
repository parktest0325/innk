const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const zlib = require('node:zlib');
const { pathToFileURL } = require('node:url');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const output = path.resolve(__dirname, '../../../target/pixel-studio-check');
function chunks(png) {
  assert.deepEqual([...png.subarray(0, 8)], [137, 80, 78, 71, 13, 10, 26, 10]);
  const result = []; let at = 8;
  while (at < png.length) { const length = png.readUInt32BE(at), type = png.toString('ascii', at + 4, at + 8), data = png.subarray(at + 8, at + 8 + length); result.push({ type, data }); at += length + 12; }
  assert.equal(at, png.length); return result;
}
(async () => {
  await fs.mkdir(output, { recursive: true });
  const { createStudioServer } = await import(pathToFileURL(path.resolve(__dirname, '../server.mjs')));
  const core = await import(pathToFileURL(path.resolve(__dirname, '../public/core.js')));
  const sample = await fs.readFile(path.resolve(__dirname, '../public/assets/adventurer-motions.png'));
  const server = createStudioServer({ apiKey: '' }); await new Promise(resolve => server.listen(0, '127.0.0.1', resolve)); const origin = `http://127.0.0.1:${server.address().port}`;
  let calls = 0, apiPayload;
  const mock = createStudioServer({ apiKey: 'not-a-real-key', fetchImpl: async (url, request) => { calls++; apiPayload = JSON.parse(request.body); return new Response(JSON.stringify({ data: [{ b64_json: sample.toString('base64') }] }), { headers: { 'Content-Type': 'application/json' } }); } });
  await new Promise(resolve => mock.listen(0, '127.0.0.1', resolve)); const mockOrigin = `http://127.0.0.1:${mock.address().port}`;
  const browser = await chromium.launch({ headless: true, executablePath: process.env.PLAYWRIGHT_CHROMIUM });
  const context = await browser.newContext({ viewport: { width: 1440, height: 1100 }, acceptDownloads: true });
  const page = await context.newPage(), errors = []; page.on('pageerror', error => errors.push(error.message)); page.on('dialog', dialog => dialog.accept());
  async function ready(target = page) { await target.waitForSelector('body[data-ready=true]'); await target.waitForFunction(() => document.getElementById('save-state').textContent !== '저장 중…'); }
  async function saved() { await page.waitForFunction(() => /자동 저장됨|복원됨/.test(document.getElementById('save-state').textContent)); }
  async function snapshot() { await saved(); return core.deserialize(await page.evaluate(async () => (await import('/storage.js')).loadProject())); }
  async function download(button, name) { const pending = page.waitForEvent('download'); await page.locator(button).click(); const file = await pending; const destination = path.join(output, name || file.suggestedFilename()); await file.saveAs(destination); return destination; }
  try {
    await page.goto(origin); await ready();
    assert.equal(await page.locator('body').getAttribute('data-frames'), '4'); assert.equal(await page.locator('#size').inputValue(), '96'); assert(await page.locator('#generate').isDisabled());
    assert.equal((await snapshot()).clips.filter(clip => clip.frames.length).length, 4);
    await page.screenshot({ path: path.join(output, 'studio-desktop.png'), fullPage: true });
    const firstPreview = await page.locator('#preview').evaluate(canvas => canvas.toDataURL()); await page.locator('#play').click(); await page.waitForTimeout(270);
    const nextPreview = await page.locator('#preview').evaluate(canvas => canvas.toDataURL()); assert.notEqual(nextPreview, firstPreview, 'idle actually animates'); await page.locator('#play').click();
    const original = (await snapshot()).clips.find(clip => clip.key === 'idle/se').frames[0].pixels.slice(0, 4);
    await page.locator('#onion').uncheck(); await page.locator('#guides').uncheck(); await page.locator('#color').evaluate(input => { input.value = '#548c90'; input.dispatchEvent(new Event('input', { bubbles: true })); });
    const box = await page.locator('#stage').boundingBox(); await page.mouse.click(box.x + box.width / 192, box.y + box.height / 192);
    assert.deepEqual(Array.from((await snapshot()).clips.find(clip => clip.key === 'idle/se').frames[0].pixels.subarray(0, 4)), [84, 140, 144, 255], 'pixel editor writes actual RGBA');
    await page.locator('#undo').click(); assert.deepEqual((await snapshot()).clips.find(clip => clip.key === 'idle/se').frames[0].pixels.subarray(0, 4), original, 'undo restores pixels');
    await page.locator('#redo').click(); assert.equal((await snapshot()).clips.find(clip => clip.key === 'idle/se').frames[0].pixels[3], 255); await page.locator('#undo').click();
    await page.locator('#frame-copy').click(); await page.waitForSelector('body[data-frames="5"]'); await page.locator('#frame-delete').click(); await page.waitForSelector('body[data-frames="4"]');
    await page.locator('#frame-lock').check(); await page.locator('#frame-delete').click(); assert((await page.locator('#toast').textContent()).includes('잠긴')); assert.equal(await page.locator('body').getAttribute('data-frames'), '4'); await page.locator('#frame-lock').uncheck();
    await page.locator('#duration').fill('250'); await page.locator('#duration').dispatchEvent('change'); await page.locator('#offset-x').fill('2'); await page.locator('#offset-x').dispatchEvent('change');
    const edited = await snapshot(); const frame = edited.clips.find(clip => clip.key === 'idle/se').frames[1]; assert.equal(frame.duration, 250); assert.equal(frame.offset.x, 2);
    await page.locator('button[data-direction="nw"]').click(); await page.waitForSelector('body[data-direction="nw"][data-frames="0"]'); await page.locator('#frame-add').click(); await page.waitForSelector('body[data-frames="1"]');
    await page.locator('button[data-direction="se"]').click(); await page.waitForSelector('body[data-direction="se"][data-frames="4"]');
    const projectFile = await download('#save-project', 'project.json'); const exportedProject = core.deserialize(await fs.readFile(projectFile, 'utf8')); assert.equal(exportedProject.size, 96);
    await page.locator('#export-open').click(); const pngPath = await download('#export-png', 'sprites.png'), metadataPath = await download('#export-meta', 'animations.json');
    const metadata = JSON.parse(await fs.readFile(metadataPath, 'utf8')), png = chunks(await fs.readFile(pngPath)); const ihdr = png.find(chunk => chunk.type === 'IHDR').data;
    assert.equal(ihdr.readUInt32BE(0), metadata.size.w); assert.equal(ihdr.readUInt32BE(4), metadata.size.h); assert.equal(metadata.frames.length, 17); assert.equal(metadata.animations['idle/nw'].from, 16); assert.equal(metadata.frames[1].duration, 250);
    const animatedPath = await download('#export-apng', 'idle-animated.png'), apng = chunks(await fs.readFile(animatedPath)), controls = apng.filter(chunk => chunk.type === 'fcTL');
    assert.equal(controls.length, 4); assert.equal(apng.find(chunk => chunk.type === 'acTL').data.readUInt32BE(0), 4); assert.equal(controls[1].data.readUInt16BE(20), 250);
    assert.equal(zlib.inflateSync(apng.find(chunk => chunk.type === 'IDAT').data).length, (96 * 4 + 1) * 96); assert.equal(apng.filter(chunk => chunk.type === 'fdAT').length, 3);
    for (const chunk of apng.filter(chunk => chunk.type === 'fdAT')) assert.equal(zlib.inflateSync(chunk.data.subarray(4)).length, (96 * 4 + 1) * 96);
    await page.locator('#export-dialog button[aria-label="닫기"]').click();
    await page.reload(); await ready(); assert.equal(await page.locator('#size').inputValue(), '96'); assert.equal((await snapshot()).clips.find(clip => clip.key === 'idle/se').frames[1].duration, 250, 'indexedDB reload restores timing');
    await page.locator('[data-motion="hurt"]').click(); const bad = JSON.parse(await fs.readFile(projectFile, 'utf8')); bad.size = 8192;
    const choose = page.waitForEvent('filechooser'); await page.locator('#load-project').click(); await (await choose).setFiles({ name: 'invalid.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(bad)) }); await page.waitForFunction(() => document.getElementById('toast').textContent.includes('손상')); assert.equal(await page.locator('#size').inputValue(), '96');
    await page.locator('#import-cols').fill('4'); await page.locator('#import-rows').fill('4'); await page.locator('#import-count').fill('4'); await page.locator('#import-apply').click(); await page.waitForSelector('body[data-motion="hurt"][data-frames="4"]');
    await page.locator('.frame[data-index="0"]').click(); await page.locator('#frame-lock').check(); const lockedPixels = (await snapshot()).clips.find(clip => clip.key === 'hurt/se').frames[0].pixels;
    await page.locator('#import-count').fill('8'); await page.locator('#import-apply').click(); await page.waitForSelector('body[data-frames="8"]'); assert.deepEqual((await snapshot()).clips.find(clip => clip.key === 'hurt/se').frames[0].pixels, lockedPixels, 'locked frame survives sheet replacement');
    await page.screenshot({ path: path.join(output, 'studio-import-and-inspect.png'), fullPage: true });
    await page.setViewportSize({ width: 390, height: 844 }); await page.screenshot({ path: path.join(output, 'studio-mobile.png'), fullPage: true }); assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), '390px has no page overflow');
    await page.setViewportSize({ width: 320, height: 740 }); assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), '320px has no page overflow'); await page.screenshot({ path: path.join(output, 'studio-small.png'), fullPage: true });
    const ai = await context.newPage(); ai.on('pageerror', error => errors.push(error.message)); await ai.goto(mockOrigin); await ready(ai); await ai.waitForFunction(() => !document.getElementById('generate').disabled);
    assert.equal(calls, 0); await ai.locator('#generate').click(); assert.equal(calls, 0); await ai.locator('#cost-dialog button[value="cancel"]').click(); assert.equal(calls, 0);
    await ai.locator('#generate').click(); await ai.locator('#cost-dialog button[value="confirm"]').click(); await ai.waitForFunction(() => document.getElementById('job-state').textContent.includes('생성 완료'));
    assert.equal(calls, 1); assert.equal(apiPayload.images.length, 1); assert.equal(apiPayload.n, 1); assert.equal(await ai.locator('body').getAttribute('data-frames'), '4', 'generation is staged, not auto-applied');
    assert.equal(await ai.locator('#import-count').inputValue(), '8'); assert.equal(await ai.locator('#import-cols').inputValue(), '4'); assert.equal(await ai.locator('#import-rows').inputValue(), '2');
    await ai.screenshot({ path: path.join(output, 'studio-ai-staged.png'), fullPage: true });
    await ai.waitForFunction(() => document.getElementById('save-state').textContent.includes('자동 저장됨'));
    await ai.reload(); await ready(ai); assert.equal(await ai.locator('body').getAttribute('data-frames'), '4'); assert.equal(await ai.locator('#import-count').inputValue(), '8'); assert.equal(await ai.locator('#import-rows').inputValue(), '2'); assert((await ai.locator('#source-name').textContent()).startsWith('AI idle/se'), 'unapplied generated original survives reload'); assert.equal(calls, 1);
    assert.deepEqual(errors, []); console.log('PASS: idle animation, pixel edits, undo/redo, locks, timings, directions, persistence, import validation, PNG/JSON/APNG, 390/320px, and cost-confirmed mocked AI staging. No paid API calls.');
  } catch (error) { console.log('browser diagnostics:', errors, await page.evaluate(() => ({ motion: document.body.dataset.motion, direction: document.body.dataset.direction, frames: document.body.dataset.frames, toast: document.getElementById('toast').textContent }))); await page.screenshot({ path: path.join(output, 'failure.png'), fullPage: true }); throw error; }
  finally { await browser.close(); server.stop(); mock.stop(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
