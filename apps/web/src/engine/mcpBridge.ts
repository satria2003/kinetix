import type { AgentOpsPayload } from './types';

export type McpBridgeStatus = 'connected' | 'disconnected';

export interface McpBridgeHandle {
  stop: () => void;
  reconnect: () => void;
}

interface BridgeRequest {
  reqId?: string;
  method?: string;
  params?: Record<string, unknown>;
}

const MAX_AUTO_RETRIES = 2;

export function startMcpBrowserBridge(
  onStatusChange: (status: McpBridgeStatus) => void,
  wsUrl = 'ws://127.0.0.1:43110'
): McpBridgeHandle {
  let ws: WebSocket | null = null;
  let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  let stopped = false;
  let retries = 0;

  const scheduleReconnect = () => {
    if (stopped || reconnectTimer) return;
    if (retries >= MAX_AUTO_RETRIES) return;
    retries++;
    const delayMs = retries * 2500;
    reconnectTimer = setTimeout(() => {
      reconnectTimer = null;
      connect();
    }, delayMs);
  };

  const handleRequest = (req: BridgeRequest) => {
    if (!req.reqId || !req.method || !ws || ws.readyState !== WebSocket.OPEN) return;
    const api = window.kinetix ?? window.simpleDesain;
    if (!api) {
      ws.send(JSON.stringify({ reqId: req.reqId, error: 'Kinetix SDK belum siap' }));
      return;
    }

    try {
      let result: unknown;
      const p = req.params || {};
      switch (req.method) {
        case 'toCode':
          result = api.toCode(Boolean(p.onlySelected));
          break;
        case 'getState':
          result = api.getState();
          break;
        case 'runCode':
          result = api.runCode(
            String(p.code ?? ''),
            p.mode === 'replace' ? 'replace' : 'append'
          );
          break;
        case 'execOps':
          result = api.execOps({
            ops: Array.isArray(p.ops) ? (p.ops as AgentOpsPayload['ops']) : []
          });
          break;
        case 'exportSvg':
          result = api.exportSvg();
          break;
        default:
          throw new Error(`Method tidak dikenal: ${req.method}`);
      }
      ws.send(JSON.stringify({ reqId: req.reqId, result }));
    } catch (err) {
      ws.send(
        JSON.stringify({
          reqId: req.reqId,
          error: err instanceof Error ? err.message : String(err)
        })
      );
    }
  };

  const connect = () => {
    if (stopped) return;
    if (ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) {
      return;
    }
    try {
      const socket = new WebSocket(wsUrl);
      ws = socket;

      socket.onopen = () => {
        retries = 0;
        if (!stopped) onStatusChange('connected');
      };

      socket.onmessage = (ev) => {
        try {
          const parsed = JSON.parse(String(ev.data)) as BridgeRequest;
          if (parsed.reqId && parsed.method) {
            handleRequest(parsed);
          }
        } catch {
          // Ignore invalid JSON frames
        }
      };

      socket.onclose = () => {
        if (ws === socket) ws = null;
        if (!stopped) {
          onStatusChange('disconnected');
          scheduleReconnect();
        }
      };

      socket.onerror = () => {
        // onclose handles retry silently
      };
    } catch {
      onStatusChange('disconnected');
      scheduleReconnect();
    }
  };

  connect();

  return {
    reconnect() {
      if (stopped) return;
      retries = 0;
      if (reconnectTimer) {
        clearTimeout(reconnectTimer);
        reconnectTimer = null;
      }
      connect();
    },
    stop() {
      stopped = true;
      if (reconnectTimer) {
        clearTimeout(reconnectTimer);
        reconnectTimer = null;
      }
      if (ws) {
        ws.close();
        ws = null;
      }
    }
  };
}
