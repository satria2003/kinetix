import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const serverPath = resolve(root, 'apps/mcp-server/index.mjs');
const testPort = 43199;

const child = spawn(process.execPath, [serverPath], {
  env: { ...process.env, SIMPLEDESAIN_BRIDGE_PORT: String(testPort) },
  stdio: ['pipe', 'pipe', 'pipe']
});

const rl = createInterface({ input: child.stdout });
const pending = new Map();
let nextId = 1;

rl.on('line', (line) => {
  const msg = JSON.parse(line);
  if (msg.id && pending.has(msg.id)) {
    const fn = pending.get(msg.id);
    pending.delete(msg.id);
    fn(msg);
  }
});

function rpc(method, params = {}) {
  const id = nextId++;
  return new Promise((resolveFn, rejectFn) => {
    const timer = setTimeout(() => rejectFn(new Error(`RPC timeout: ${method}`)), 5000);
    pending.set(id, (msg) => {
      clearTimeout(timer);
      resolveFn(msg);
    });
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n');
  });
}

let ws;
try {
  // 1. MCP initialize & tools/list
  const initRes = await rpc('initialize', { protocolVersion: '2024-11-05' });
  assert.equal(initRes.result.serverInfo.name, 'simple-desain');

  const listRes = await rpc('tools/list');
  const names = listRes.result.tools.map((t) => t.name);
  assert.ok(names.includes('apply_dsl') && names.includes('get_canvas_dsl') && names.includes('exec_ops'));

  // 2. Call local tool (get_dsl_guide)
  const guideRes = await rpc('tools/call', { name: 'get_dsl_guide', arguments: {} });
  assert.equal(guideRes.result.isError, false);
  assert.ok(guideRes.result.content[0].text.includes('SimpleDesain Declarative UI DSL'));

  // 3. Connect simulated browser WebSocket client
  ws = new WebSocket(`ws://127.0.0.1:${testPort}`);
  await new Promise((res, rej) => {
    ws.addEventListener('open', res, { once: true });
    ws.addEventListener('error', rej, { once: true });
  });

  ws.addEventListener('message', (ev) => {
    const data = JSON.parse(String(ev.data));
    if (data.reqId && data.method === 'runCode') {
      assert.equal(data.params.mode, 'append');
      ws.send(
        JSON.stringify({
          reqId: data.reqId,
          result: { ok: true, created_ids: [42], total_nodes: 25 }
        })
      );
    }
  });

  // 4. Call apply_dsl over MCP stdio -> relayed to Browser WS -> returns result!
  const applyRes = await rpc('tools/call', {
    name: 'apply_dsl',
    arguments: { code: 'rect "Test" w=100 h=50 fill=#171717', mode: 'append' }
  });
  assert.equal(applyRes.result.isError, false);
  const parsedBody = JSON.parse(applyRes.result.content[0].text);
  assert.equal(parsedBody.ok, true);
  assert.deepEqual(parsedBody.created_ids, [42]);

  console.log('✅ MCP Server (stdio) + WebSocket Bridge end-to-end test lulus!');
} finally {
  ws?.close();
  child.kill();
}
