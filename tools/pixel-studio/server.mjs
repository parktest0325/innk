import http from 'node:http';
import { readFile, stat } from 'node:fs/promises';
import { watch } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const publicRoot = fileURLToPath(new URL('./public/', import.meta.url));
const MAX_BODY = 20 * 1024 * 1024;
const MIME = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.png': 'image/png', '.json': 'application/json; charset=utf-8' };
export const DEFAULT_MODEL = 'gpt-image-2.5-sunburst';
function problem(message, status = 400) { return Object.assign(new Error(message), { status }); }
export function imageRequest(input, model = DEFAULT_MODEL) {
  if (!input || input.confirmCost !== true) throw problem('유료 이미지 생성에 대한 확인이 필요합니다.');
  if (typeof input.prompt !== 'string' || !input.prompt.trim() || input.prompt.length > 24000) throw problem('프롬프트 길이를 확인하세요.');
  if (!['medium', 'high'].includes(input.quality)) throw problem('지원하지 않는 품질 설정입니다.');
  const references = input.references || [];
  if (!Array.isArray(references) || references.length > 3 || references.some((image) => typeof image !== 'string' || image.length > 8 * 1024 * 1024 || !/^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/]+=*$/.test(image))) throw problem('참고 이미지는 최대 3개, 각 6MB까지 가능합니다.');
  const payload = { model, prompt: input.prompt, n: 1, size: '1024x1024', quality: input.quality, background: 'transparent', output_format: 'png' };
  if (references.length) payload.images = references.map((image_url) => ({ image_url }));
  return { endpoint: references.length ? 'edits' : 'generations', payload };
}
async function jsonBody(request) {
  if (!request.headers['content-type']?.startsWith('application/json')) throw problem('JSON 요청만 지원합니다.', 415);
  const chunks = []; let length = 0;
  for await (const chunk of request) { length += chunk.length; if (length > MAX_BODY) throw problem('요청이 너무 큽니다.', 413); chunks.push(chunk); }
  try { return JSON.parse(Buffer.concat(chunks).toString('utf8')); } catch { throw problem('잘못된 JSON입니다.'); }
}
export function createStudioServer({ apiKey = process.env.OPENAI_API_KEY || '', model = process.env.OPENAI_IMAGE_MODEL || DEFAULT_MODEL, fetchImpl = globalThis.fetch, root = publicRoot } = {}) {
  let busy = false; const clients = new Set(), jobs = new Set();
  const server = http.createServer(async (request, response) => {
    const json = (status, data) => { if (!response.destroyed) { response.writeHead(status, { 'Content-Type': MIME['.json'] }); response.end(JSON.stringify(data)); } };
    response.setHeader('X-Content-Type-Options', 'nosniff'); response.setHeader('Referrer-Policy', 'no-referrer'); response.setHeader('Cache-Control', 'no-store');
    response.setHeader('Content-Security-Policy', "default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'");
    try {
      const address = server.address(), host = request.headers.host, allowedHosts = [`127.0.0.1:${address.port}`, `localhost:${address.port}`];
      if (!allowedHosts.includes(host)) throw problem('로컬 호스트만 접근할 수 있습니다.', 403);
      const origin = request.headers.origin;
      if (origin && !allowedHosts.map((entry) => `http://${entry}`).includes(origin)) throw problem('다른 사이트의 요청은 허용하지 않습니다.', 403);
      if (request.headers['sec-fetch-site'] === 'cross-site') throw problem('다른 사이트의 요청은 허용하지 않습니다.', 403);
      const url = new URL(request.url, `http://${host}`);
      if (request.method === 'GET' && url.pathname === '/api/status') return json(200, { configured: Boolean(apiKey), model, busy });
      if (request.method === 'GET' && url.pathname === '/events') {
        response.writeHead(200, { 'Content-Type': 'text/event-stream', Connection: 'keep-alive' }); response.write(': connected\n\n'); clients.add(response);
        const timer = setInterval(() => response.write(': keepalive\n\n'), 25000); timer.unref(); request.on('close', () => { clearInterval(timer); clients.delete(response); }); return;
      }
      if (request.method === 'POST' && url.pathname === '/api/generate') {
        const input = imageRequest(await jsonBody(request), model);
        if (!apiKey) throw problem('서버 실행 환경에 OPENAI_API_KEY를 설정하세요. 키를 채팅이나 브라우저에 입력하지 마세요.', 503);
        if (busy) throw problem('이미 생성 중입니다. 완료 후 다시 시도하세요.', 409);
        busy = true; const controller = new AbortController(); jobs.add(controller);
        const timer = setTimeout(() => controller.abort(), 600000); timer.unref();
        const disconnected = () => { if (!response.writableEnded) controller.abort(); }; response.once('close', disconnected);
        try {
          const upstream = await fetchImpl(`https://api.openai.com/v1/images/${input.endpoint}`, { method: 'POST', headers: { Authorization: `Bearer ${apiKey}`, 'Content-Type': 'application/json' }, body: JSON.stringify(input.payload), signal: controller.signal });
          // Read with a cap: no arbitrary URLs, SDK fallback, or unlimited image response buffers.
          const reader = upstream.body.getReader(), chunks = []; let length = 0;
          try { for (;;) { const { value, done } = await reader.read(); if (done) break; length += value.length; if (length > 32 * 1024 * 1024) { await reader.cancel(); throw problem('생성 이미지가 용량 한도를 초과했습니다.', 502); } chunks.push(Buffer.from(value)); } } finally { reader.releaseLock(); }
          let data; try { data = JSON.parse(Buffer.concat(chunks).toString('utf8')); } catch { throw problem('이미지 서비스의 응답을 읽을 수 없습니다.', 502); }
          if (!upstream.ok) throw problem(`이미지 생성 실패 (${upstream.status}). API 키·모델 접근 권한·사용량 한도를 확인하세요.`, 502);
          const image = data.data?.[0]?.b64_json;
          if (typeof image !== 'string' || image.length > 8 * 1024 * 1024 || !/^[A-Za-z0-9+/]+=*$/.test(image)) throw problem('가져올 수 없는 이미지 응답입니다. 6MB 이하 PNG가 필요합니다.', 502);
          json(200, { image: `data:image/png;base64,${image}`, model, revisedPrompt: data.data[0].revised_prompt || '', usage: data.usage || null });
        } catch (error) { if (controller.signal.aborted) throw problem('생성이 취소되거나 시간이 초과되었습니다. 이미 처리된 요청은 비용이 발생할 수 있습니다.', 504); throw error; }
        finally { clearTimeout(timer); response.off('close', disconnected); jobs.delete(controller); busy = false; }
        return;
      }
      if (request.method !== 'GET' && request.method !== 'HEAD') throw problem('지원하지 않는 요청입니다.', 405);
      // Explicit static whitelist: never expose project files, server source or credentials.
      const pathname = url.pathname === '/' ? '/index.html' : decodeURIComponent(url.pathname);
      if (!/^\/(index\.html|app\.js|core\.js|storage\.js|style\.css|assets\/[a-zA-Z0-9_-]+\.png)$/.test(pathname)) throw problem('파일이 없습니다.', 404);
      const filename = path.join(root, pathname.slice(1)); const info = await stat(filename); if (!info.isFile()) throw problem('파일이 없습니다.', 404);
      response.writeHead(200, { 'Content-Type': MIME[path.extname(filename)] || 'application/octet-stream' }); response.end(request.method === 'HEAD' ? undefined : await readFile(filename));
    } catch (error) { json(error.status || (error.code === 'ENOENT' ? 404 : 500), { error: error.status ? error.message : error.code === 'ENOENT' ? '파일이 없습니다.' : '요청을 처리하지 못했습니다.' }); }
  });
  server.requestTimeout = 610000; server.headersTimeout = 20000;
  server.notifyReload = () => { for (const client of clients) client.write('data: reload\n\n'); };
  server.on('close', () => { for (const job of jobs) job.abort(); for (const client of clients) client.end(); });
  server.stop = () => { for (const job of jobs) job.abort(); for (const client of clients) client.end(); server.close(); server.closeIdleConnections(); };
  return server;
}
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const port = Number(process.env.PIXEL_STUDIO_PORT || 8790);
  if (!Number.isInteger(port) || port < 1024 || port > 65535) throw new Error('PIXEL_STUDIO_PORT는 1024~65535여야 합니다.');
  const server = createStudioServer(); let reloadTimer;
  const watcher = watch(publicRoot, { recursive: true }, () => { clearTimeout(reloadTimer); reloadTimer = setTimeout(() => server.notifyReload(), 300); });
  server.on('error', (error) => { console.error(error.code === 'EADDRINUSE' ? `포트 ${port}가 사용 중입니다. PIXEL_STUDIO_PORT로 다른 포트를 지정하세요.` : error.message); watcher.close(); process.exitCode = 1; });
  server.listen(port, '127.0.0.1', () => { console.log(`Pixel Motion Studio · http://127.0.0.1:${port}`); console.log(process.env.OPENAI_API_KEY ? 'AI 연결 준비됨 · 생성 버튼 확인 후에만 API 호출' : 'API 키 미설정 · 샘플, 가져오기, 편집, 내보내기 사용 가능'); });
  for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => { watcher.close(); clearTimeout(reloadTimer); server.stop(); });
}
