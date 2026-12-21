import test from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import { createStudioServer, imageRequest, DEFAULT_MODEL } from '../server.mjs';

async function launch(options) { const server = createStudioServer(options); await new Promise(resolve => server.listen(0, '127.0.0.1', resolve)); const origin = `http://127.0.0.1:${server.address().port}`; return { server, origin }; }
const data = { prompt: 'Original pixel adventurer', quality: 'high', confirmCost: true };
test('generation schema uses explicit verified model, references use JSON edit endpoint', () => {
  const request = imageRequest(data); assert.equal(request.endpoint, 'generations'); assert.equal(request.payload.model, DEFAULT_MODEL); assert.equal(request.payload.n, 1); assert.equal(request.payload.background, 'transparent');
  const edited = imageRequest({ ...data, references: ['data:image/png;base64,YWJjZA=='] }); assert.equal(edited.endpoint, 'edits'); assert.equal(edited.payload.images[0].image_url, 'data:image/png;base64,YWJjZA=='); assert(!('input_fidelity' in edited.payload));
  assert.throws(() => imageRequest({ ...data, confirmCost: false })); assert.throws(() => imageRequest({ ...data, references: ['https://private.example/a.png'] })); assert.throws(() => imageRequest({ ...data, quality: 'unknown' }));
});
test('missing key is explicit; no fake generated result; static server cannot expose source', async t => {
  const { server, origin } = await launch({ apiKey: '' }); t.after(() => server.stop());
  const status = await (await fetch(origin + '/api/status')).json(); assert.equal(status.configured, false); assert(!('apiKey' in status));
  const response = await fetch(origin + '/api/generate', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(data) }); assert.equal(response.status, 503); assert((await response.json()).error.includes('OPENAI_API_KEY'));
  assert.equal((await fetch(origin + '/server.mjs')).status, 404); assert.equal((await fetch(origin + '/..%2fserver.mjs')).status, 404);
  assert.equal((await fetch(origin + '/')).status, 200);
});
test('cross-site writes and DNS rebinding hosts are refused before provider requests', async t => {
  let calls = 0; const { server, origin } = await launch({ apiKey: 'not-a-real-key', fetchImpl: async () => { calls++; throw new Error('should not call'); } }); t.after(() => server.stop());
  const response = await fetch(origin + '/api/generate', { method: 'POST', headers: { Origin: 'https://example.org', 'Content-Type': 'application/json' }, body: JSON.stringify(data) }); assert.equal(response.status, 403);
  // Node fetch normalizes Host; a raw HTTP request exercises actual rebinding protection.
  const hostStatus = await new Promise((resolve, reject) => { const request = http.get(origin + '/api/status', { headers: { Host: 'malicious.example' } }, response => { response.resume(); resolve(response.statusCode); }); request.on('error', reject); });
  assert.equal(hostStatus, 403); assert.equal(calls, 0);
});
test('mock provider success/edit/error handling never leaks credentials and never retries', async t => {
  let calls = 0, mode = 'ok'; const requests = [];
  const { server, origin } = await launch({ apiKey: 'not-a-real-secret', fetchImpl: async (url, input) => { calls++; requests.push({ url, payload: JSON.parse(input.body) }); return new Response(JSON.stringify(mode === 'ok' ? { data: [{ b64_json: 'YWJjZA==' }], usage: { total_tokens: 12 } } : { error: { message: 'secret-in-provider-error' } }), { status: mode === 'ok' ? 200 : 401, headers: { 'Content-Type': 'application/json' } }); } }); t.after(() => server.stop());
  const post = (body) => fetch(origin + '/api/generate', { method: 'POST', headers: { 'Content-Type': 'application/json', Origin: origin }, body: JSON.stringify(body) });
  const result = await (await post({ ...data, references: ['data:image/png;base64,YWJjZA=='] })).json(); assert.equal(result.image, 'data:image/png;base64,YWJjZA=='); assert.equal(requests[0].url, 'https://api.openai.com/v1/images/edits');
  mode = 'error'; const failed = await post(data); assert.equal(failed.status, 502); assert(!(await failed.text()).includes('secret')); assert.equal(calls, 2);
  const denied = await post({ ...data, confirmCost: false }); assert.equal(denied.status, 400); assert.equal(calls, 2);
});
test('only one provider job; disconnect aborts it and clears busy state', async t => {
  let calls = 0, aborted = false;
  const { server, origin } = await launch({ apiKey: 'not-a-real-key', fetchImpl: async (_, request) => {
    calls++;
    return new Promise((resolve, reject) => request.signal.addEventListener('abort', () => { aborted = true; reject(new Error('cancelled mock')); }, { once: true }));
  } }); t.after(() => server.stop());
  const controller = new AbortController(), first = fetch(origin + '/api/generate', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(data), signal: controller.signal }).catch(error => error);
  for (let i = 0; i < 20 && !(await (await fetch(origin + '/api/status')).json()).busy; i++) await new Promise(resolve => setTimeout(resolve, 10));
  const second = await fetch(origin + '/api/generate', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(data) }); assert.equal(second.status, 409); assert.equal(calls, 1);
  controller.abort(); await first;
  for (let i = 0; i < 20 && (await (await fetch(origin + '/api/status')).json()).busy; i++) await new Promise(resolve => setTimeout(resolve, 10));
  assert(aborted); assert.equal((await (await fetch(origin + '/api/status')).json()).busy, false);
});
