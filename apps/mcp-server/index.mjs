#!/usr/bin/env node
/**
 * Kinetix MCP Server + Local WebSocket Bridge (Zero External Dependencies)
 *
 * Menghubungkan AI Agent di Antigravity, VS Code (Copilot/Cline), Cursor, atau Claude Code
 * ke kanvas Kinetix yang sedang terbuka di browser secara real-time.
 *
 * Arsitektur:
 * - stdio: JSON-RPC 2.0 Model Context Protocol (MCP 2024-11-05)
 * - Primary mode: Membuka WebSocket + HTTP relay pada 127.0.0.1:43110
 * - Secondary mode: Jika port 43110 sudah dipakai IDE lain, otomatis me-relay via HTTP POST /rpc
 */

import { createHash, randomUUID } from 'node:crypto';
import http from 'node:http';
import { createInterface } from 'node:readline';

const BRIDGE_HOST = '127.0.0.1';
const BRIDGE_PORT = Number(process.env.SIMPLEDESAIN_BRIDGE_PORT || 43110);
const WS_MAGIC_GUID = '258EAFA5-E914-47DA-95CA-C5AB0DC85B11';

const DSL_GUIDE = `Kinetix Declarative UI DSL Reference:
Elements:
- Containers (support nested { ... } children & 2-pass auto-layout):
  frame "Name" | card "Name" | row "Name" | column "Name"
- Leaf primitives:
  rect "Name" | ellipse "Name" | line "Name" | text "Content"

Attributes (key=value):
- Dimensions: w=<px|fill|auto> h=<px|auto> x=<px> y=<px>
- Auto-Layout: layout=column|row|none padding=<px> px=<px> py=<px> gap=<px> items=start|center|end justify=start|center|end|between
- Style: fill=#RRGGBB|none fill_a=<0..1> opacity=<0..1> radius=<px> stroke=#RRGGBB|none stroke_w=<px> shadow=false|true|sm|md|lg
- Typography: size=<px> weight=400|500|600|700 align=left|center|right lh=<float>

Design Preference:
- Prefer flat, clean, neutral UI with crisp 1px borders (#E5E5E5 / #D4D4D4), radius 0-6px, and shadow=false unless explicitly requested.`;

const TOOLS = [
  {
    name: 'get_dsl_guide',
    description:
      'Returns the Kinetix Declarative UI DSL syntax reference and layout rules. Call this before writing DSL if unsure of attribute names.',
    inputSchema: {
      type: 'object',
      properties: {},
      additionalProperties: false
    }
  },
  {
    name: 'get_canvas_dsl',
    description:
      'Reads the live Kinetix browser canvas (or only currently selected nodes) as compact, token-efficient DSL code.',
    inputSchema: {
      type: 'object',
      properties: {
        only_selected: {
          type: 'boolean',
          description: 'If true, only export currently selected nodes/frames.'
        }
      },
      additionalProperties: false
    }
  },
  {
    name: 'get_canvas_state',
    description:
      'Returns live metadata from Kinetix (project_name, total_nodes, zoom, selected_count, primary_selected).',
    inputSchema: {
      type: 'object',
      properties: {},
      additionalProperties: false
    }
  },
  {
    name: 'apply_dsl',
    description:
      'Compiles Kinetix Declarative DSL code into real editable vector nodes on the live WebGL2 canvas. Undoable with Ctrl+Z.',
    inputSchema: {
      type: 'object',
      properties: {
        code: {
          type: 'string',
          description: 'Kinetix DSL code (e.g. frame "Login" w=375 h=640 ... { ... }).'
        },
        mode: {
          type: 'string',
          enum: ['append', 'replace'],
          description: 'append (default) places new artboard to the right; replace replaces the canvas.'
        }
      },
      required: ['code'],
      additionalProperties: false
    }
  },
  {
    name: 'exec_ops',
    description:
      'Executes an atomic JSON-RPC batch of operations (dsl, update, rename, delete, select, clear, zoom_to_fit) in a single Undo step.',
    inputSchema: {
      type: 'object',
      properties: {
        ops: {
          type: 'array',
          description:
            'Array of operations, e.g. [{ "op": "update", "id": 5, "props": { "fill_color": "#171717" } }, { "op": "zoom_to_fit" }]',
          items: { type: 'object' }
        }
      },
      required: ['ops'],
      additionalProperties: false
    }
  },
  {
    name: 'export_svg',
    description: 'Exports the live Kinetix canvas as pure SVG 1.1 markup.',
    inputSchema: {
      type: 'object',
      properties: {},
      additionalProperties: false
    }
  }
];

// ============================================================================
// Minimal RFC 6455 WebSocket Frame Encoder / Decoder (Pure Node.js)
// ============================================================================

function encodeWsFrame(opcode, payloadBuf) {
  const len = payloadBuf.length;
  let header;
  if (len < 126) {
    header = Buffer.allocUnsafe(2);
    header[0] = 0x80 | opcode;
    header[1] = len;
  } else if (len < 65536) {
    header = Buffer.allocUnsafe(4);
    header[0] = 0x80 | opcode;
    header[1] = 126;
    header.writeUInt16BE(len, 2);
  } else {
    header = Buffer.allocUnsafe(10);
    header[0] = 0x80 | opcode;
    header[1] = 127;
    header.writeBigUInt64BE(BigInt(len), 2);
  }
  return Buffer.concat([header, payloadBuf]);
}

function sendWsText(socket, obj) {
  if (!socket || socket.destroyed) return false;
  const payload = Buffer.from(JSON.stringify(obj), 'utf8');
  socket.write(encodeWsFrame(0x1, payload));
  return true;
}

class WsClientConnection {
  constructor(socket, onMessage, onClose) {
    this.socket = socket;
    this.onMessage = onMessage;
    this.onClose = onClose;
    this.buffer = Buffer.alloc(0);
    this.fragmentChunks = [];

    socket.on('data', (chunk) => this.handleData(chunk));
    socket.on('close', () => this.onClose(this));
    socket.on('error', () => this.onClose(this));
  }

  handleData(chunk) {
    this.buffer = Buffer.concat([this.buffer, chunk]);
    while (this.buffer.length >= 2) {
      const b0 = this.buffer[0];
      const b1 = this.buffer[1];
      const fin = (b0 & 0x80) !== 0;
      const opcode = b0 & 0x0f;
      const masked = (b1 & 0x80) !== 0;
      let payloadLen = b1 & 0x7f;
      let offset = 2;

      if (payloadLen === 126) {
        if (this.buffer.length < 4) return;
        payloadLen = this.buffer.readUInt16BE(2);
        offset = 4;
      } else if (payloadLen === 127) {
        if (this.buffer.length < 10) return;
        payloadLen = Number(this.buffer.readBigUInt64BE(2));
        offset = 10;
      }

      const maskLen = masked ? 4 : 0;
      const frameLen = offset + maskLen + payloadLen;
      if (this.buffer.length < frameLen) return;

      let payload = this.buffer.subarray(offset + maskLen, frameLen);
      if (masked) {
        const mask = this.buffer.subarray(offset, offset + 4);
        const unmasked = Buffer.allocUnsafe(payloadLen);
        for (let i = 0; i < payloadLen; i++) {
          unmasked[i] = payload[i] ^ mask[i & 3];
        }
        payload = unmasked;
      }

      this.buffer = this.buffer.subarray(frameLen);

      if (opcode === 0x8) {
        // Close
        this.socket.end(encodeWsFrame(0x8, Buffer.alloc(0)));
        return;
      }
      if (opcode === 0x9) {
        // Ping -> Pong
        this.socket.write(encodeWsFrame(0xa, payload));
        continue;
      }
      if (opcode === 0xa) {
        continue; // Pong
      }
      if (opcode === 0x1 || opcode === 0x0) {
        this.fragmentChunks.push(payload);
        if (fin) {
          const full = Buffer.concat(this.fragmentChunks).toString('utf8');
          this.fragmentChunks = [];
          try {
            this.onMessage(JSON.parse(full));
          } catch {
            // Ignore malformed JSON
          }
        }
      }
    }
  }
}

// ============================================================================
// Bridge Hub (Primary WebSocket Server + Secondary HTTP Relay)
// ============================================================================

const browserClients = new Set();
const pendingRequests = new Map();
let isPrimaryHub = false;

function callBrowserPrimary(method, params) {
  const client = [...browserClients].at(-1);
  if (!client || client.socket.destroyed) {
    return Promise.reject(
      new Error(
        'Belum ada tab browser Kinetix yang terhubung ke ws://127.0.0.1:' +
          BRIDGE_PORT +
          '. Pastikan http://localhost:5173 sudah dibuka di browser.'
      )
    );
  }

  return new Promise((resolve, reject) => {
    const reqId = randomUUID();
    const timer = setTimeout(() => {
      pendingRequests.delete(reqId);
      reject(new Error(`Timeout menunggu respons browser untuk '${method}'`));
    }, 10000);

    pendingRequests.set(reqId, {
      resolve: (val) => {
        clearTimeout(timer);
        resolve(val);
      },
      reject: (err) => {
        clearTimeout(timer);
        reject(err);
      }
    });

    sendWsText(client.socket, { reqId, method, params });
  });
}

async function callBrowser(method, params = {}) {
  if (isPrimaryHub) {
    return callBrowserPrimary(method, params);
  }
  // Secondary mode: relay ke Primary Hub via HTTP POST /rpc
  const res = await fetch(`http://${BRIDGE_HOST}:${BRIDGE_PORT}/rpc`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ method, params })
  });
  const data = await res.json();
  if (!data.ok) {
    throw new Error(data.error || 'Bridge relay error');
  }
  return data.result;
}

function startBridgeHub() {
  return new Promise((resolve) => {
    const server = http.createServer(async (req, res) => {
      if (req.method === 'GET' && req.url === '/health') {
        res.writeHead(200, { 'content-type': 'application/json' });
        res.end(
          JSON.stringify({
            ok: true,
            connected_browsers: browserClients.size,
            port: BRIDGE_PORT
          })
        );
        return;
      }

      if (req.method === 'POST' && req.url === '/rpc') {
        let body = '';
        req.on('data', (c) => (body += c));
        req.on('end', async () => {
          try {
            const { method, params } = JSON.parse(body);
            const result = await callBrowserPrimary(method, params);
            res.writeHead(200, { 'content-type': 'application/json' });
            res.end(JSON.stringify({ ok: true, result }));
          } catch (err) {
            res.writeHead(200, { 'content-type': 'application/json' });
            res.end(
              JSON.stringify({
                ok: false,
                error: err instanceof Error ? err.message : String(err)
              })
            );
          }
        });
        return;
      }

      res.writeHead(404);
      res.end('Kinetix MCP Bridge');
    });

    server.on('upgrade', (req, socket) => {
      const key = req.headers['sec-websocket-key'];
      if (!key) {
        socket.destroy();
        return;
      }
      const accept = createHash('sha1')
        .update(key + WS_MAGIC_GUID)
        .digest('base64');

      socket.write(
        [
          'HTTP/1.1 101 Switching Protocols',
          'Upgrade: websocket',
          'Connection: Upgrade',
          `Sec-WebSocket-Accept: ${accept}`,
          '\r\n'
        ].join('\r\n')
      );

      const conn = new WsClientConnection(
        socket,
        (msg) => {
          if (msg.reqId && pendingRequests.has(msg.reqId)) {
            const p = pendingRequests.get(msg.reqId);
            pendingRequests.delete(msg.reqId);
            if (msg.error) p.reject(new Error(msg.error));
            else p.resolve(msg.result);
          }
        },
        (closedConn) => {
          browserClients.delete(closedConn);
        }
      );
      browserClients.add(conn);
      sendWsText(socket, { type: 'welcome', bridge: 'simple-desain-mcp' });
    });

    server.on('error', (err) => {
      if (err && err.code === 'EADDRINUSE') {
        isPrimaryHub = false;
        resolve();
      } else {
        process.stderr.write(`[simple-desain-mcp] Bridge error: ${err.message}\n`);
        resolve();
      }
    });

    server.listen(BRIDGE_PORT, BRIDGE_HOST, () => {
      isPrimaryHub = true;
      resolve();
    });
  });
}

// ============================================================================
// MCP JSON-RPC 2.0 over stdio
// ============================================================================

function sendJsonRpc(msg) {
  process.stdout.write(JSON.stringify(msg) + '\n');
}

async function handleToolCall(name, args = {}) {
  switch (name) {
    case 'get_dsl_guide':
      return DSL_GUIDE;
    case 'get_canvas_dsl': {
      const code = await callBrowser('toCode', {
        onlySelected: Boolean(args.only_selected)
      });
      return String(code ?? '');
    }
    case 'get_canvas_state': {
      const state = await callBrowser('getState', {});
      return JSON.stringify(state, null, 2);
    }
    case 'apply_dsl': {
      const res = await callBrowser('runCode', {
        code: String(args.code ?? ''),
        mode: args.mode === 'replace' ? 'replace' : 'append'
      });
      return JSON.stringify(res, null, 2);
    }
    case 'exec_ops': {
      const res = await callBrowser('execOps', {
        ops: Array.isArray(args.ops) ? args.ops : []
      });
      return JSON.stringify(res, null, 2);
    }
    case 'export_svg': {
      const svg = await callBrowser('exportSvg', {});
      return String(svg ?? '');
    }
    default:
      throw new Error(`Unknown tool: ${name}`);
  }
}

async function handleRpcMessage(msg) {
  if (!msg || typeof msg !== 'object') return;
  const { id, method, params } = msg;

  // Notifications tidak memerlukan balasan
  if (id === undefined || id === null) return;

  try {
    if (method === 'initialize') {
      sendJsonRpc({
        jsonrpc: '2.0',
        id,
        result: {
          protocolVersion: params?.protocolVersion || '2024-11-05',
          capabilities: { tools: {} },
          serverInfo: {
            name: 'simple-desain',
            version: '0.1.0'
          }
        }
      });
      return;
    }

    if (method === 'ping') {
      sendJsonRpc({ jsonrpc: '2.0', id, result: {} });
      return;
    }

    if (method === 'tools/list') {
      sendJsonRpc({ jsonrpc: '2.0', id, result: { tools: TOOLS } });
      return;
    }

    if (method === 'tools/call') {
      const toolName = params?.name;
      const toolArgs = params?.arguments || {};
      try {
        const text = await handleToolCall(toolName, toolArgs);
        sendJsonRpc({
          jsonrpc: '2.0',
          id,
          result: {
            content: [{ type: 'text', text }],
            isError: false
          }
        });
      } catch (toolErr) {
        sendJsonRpc({
          jsonrpc: '2.0',
          id,
          result: {
            content: [
              {
                type: 'text',
                text: toolErr instanceof Error ? toolErr.message : String(toolErr)
              }
            ],
            isError: true
          }
        });
      }
      return;
    }

    sendJsonRpc({
      jsonrpc: '2.0',
      id,
      error: { code: -32601, message: `Method not found: ${method}` }
    });
  } catch (err) {
    sendJsonRpc({
      jsonrpc: '2.0',
      id,
      error: {
        code: -32603,
        message: err instanceof Error ? err.message : String(err)
      }
    });
  }
}

await startBridgeHub();

const rl = createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on('line', (line) => {
  const trimmed = line.trim();
  if (!trimmed) return;
  try {
    const parsed = JSON.parse(trimmed);
    handleRpcMessage(parsed);
  } catch {
    // Ignore non-JSON noise
  }
});
