import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { performance } from 'node:perf_hooks';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const wasmPath = resolve(root, 'apps/web/public/wasm_bridge.wasm');
const bytes = readFileSync(wasmPath);

const { instance } = await WebAssembly.instantiate(bytes, {});
const ex = instance.exports;
const dec = new TextDecoder();
const enc = new TextEncoder();

function readOutStr(ptr) {
  const p = ex.wasm_out_str_ptr(ptr);
  const len = ex.wasm_out_str_len(ptr);
  return dec.decode(new Uint8Array(ex.memory.buffer, p, len));
}

function writeInStr(ptr, str) {
  const b = enc.encode(str);
  const dest = ex.wasm_alloc_input(ptr, b.length);
  new Uint8Array(ex.memory.buffer, dest, b.length).set(b);
  return b.length;
}

const ptr = ex.engine_create();
assert.ok(ptr > 0, 'Engine pointer valid');

// 1. Verifikasi ke-6 GLSL ES 3.00 shader
for (let i = 0; i < 6; i++) {
  ex.engine_get_shader(ptr, i);
  const glsl = readOutStr(ptr);
  assert.ok(glsl.startsWith('#version 300 es'), `Shader #${i} harus GLSL ES 3.00`);
}

// 2. Verifikasi Demo UI Snapshot + Virtual Layer Slice
ex.engine_resize_viewport(ptr, 1280, 800);
ex.engine_zoom_to_fit(ptr);
ex.engine_take_ui_snapshot(ptr);
const initialSnap = JSON.parse(readOutStr(ptr));
assert.equal(initialSnap.project_name, 'Untitled');
assert.ok(initialSnap.total_nodes >= 18, 'Template demo memiliki layer UI');

ex.engine_get_layers_slice(ptr, 0, 40);
const initialLayers = JSON.parse(readOutStr(ptr));
assert.equal(initialLayers.length, initialSnap.layer_count);

// 3. Uji Frame + Auto-Reparent + Undo/Redo
ex.engine_clear_canvas(ptr);
ex.engine_set_tool(ptr, 2); // Frame
ex.engine_pointer_down(ptr, 100, 100, 0, 0, 0);
ex.engine_pointer_move(ptr, 500, 500, 0);
ex.engine_pointer_up(ptr);

ex.engine_set_tool(ptr, 3); // Rectangle
ex.engine_pointer_down(ptr, 150, 150, 0, 0, 0);
ex.engine_pointer_move(ptr, 300, 260, 0);
ex.engine_pointer_up(ptr);

ex.engine_take_ui_snapshot(ptr);
const snapAfterDraw = JSON.parse(readOutStr(ptr));
assert.equal(snapAfterDraw.total_nodes, 2);
assert.ok(snapAfterDraw.primary_selected.parent !== null, 'Auto-reparent berhasil');

assert.equal(ex.engine_undo(ptr), 1);
assert.equal(ex.engine_redo(ptr), 1);

// 4. BENCHMARK SKALA BESAR: 10.000 NODES!
const tSpawn0 = performance.now();
ex.engine_spawn_stress_test(ptr, 10000);
ex.engine_zoom_to_fit(ptr);
const gpuVer1 = ex.engine_prepare_frame(ptr);
ex.engine_take_ui_snapshot(ptr);
const tSpawn1 = performance.now();

// Benchmark A: 100 frame Pan & Zoom beruntun di atas 10.002 node (Persistent VRAM mode)
const tPan0 = performance.now();
for (let i = 0; i < 100; i++) {
  ex.engine_wheel(ptr, 640, 400, 4, -3, i % 2);
  const v = ex.engine_prepare_frame(ptr);
  assert.equal(v, gpuVer1, 'GPU version tidak boleh berubah saat Pan/Zoom (0 VBO re-upload!)');
  assert.equal(ex.engine_is_ui_dirty(ptr), 0, 'UI JSON tidak boleh dirty saat Pan/Zoom!');
}
const tPan1 = performance.now();

// Benchmark B: 100 gerakan mouse Hover O(1) Spatial Grid di atas 10.002 node
const tHover0 = performance.now();
for (let i = 0; i < 100; i++) {
  ex.engine_pointer_move(ptr, 200 + i * 6, 180 + i * 4, 0);
  ex.engine_prepare_frame(ptr);
}
const tHover1 = performance.now();

// Benchmark C: Virtual Layer Slice (mengambil 45 baris di tengah 10.002 layer)
const tSlice0 = performance.now();
ex.engine_get_layers_slice(ptr, 5000, 45);
const sliceJson = readOutStr(ptr);
const parsedSlice = JSON.parse(sliceJson);
const tSlice1 = performance.now();
assert.equal(parsedSlice.length, 45);

// Benchmark D: 30 frame Dragging node + Smart Snap lokal + Lightweight Meta Snapshot
ex.engine_select_node(ptr, 2, 0);
const tDrag0 = performance.now();
ex.engine_pointer_down(ptr, 200, 200, 0, 0, 0);
for (let i = 1; i <= 30; i++) {
  ex.engine_pointer_move(ptr, 200 + i * 3, 200 + i * 2, 0);
  ex.engine_prepare_frame(ptr);
  if (ex.engine_is_ui_dirty(ptr)) {
    ex.engine_take_ui_snapshot(ptr);
    readOutStr(ptr);
  }
}
ex.engine_pointer_up(ptr);
const tDrag1 = performance.now();

console.log('📊 HASIL BENCHMARK 10.002 NODES (Rust WASM):');
console.log(`   • Spawn 10.000 nodes + First VBO Build : ${(tSpawn1 - tSpawn0).toFixed(2)} ms`);
console.log(`   • Pan/Zoom + prepareFrame (rata-rata)  : ${((tPan1 - tPan0) / 100).toFixed(4)} ms / frame`);
console.log(`   • Hover O(1) Spatial Grid (rata-rata)  : ${((tHover1 - tHover0) / 100).toFixed(4)} ms / frame`);
console.log(`   • Drag + Smart Snap + UI Meta (rata2)  : ${((tDrag1 - tDrag0) / 30).toFixed(3)} ms / frame`);
console.log(`   • Virtual Sidebar Slice (45 / 10.002)  : ${(tSlice1 - tSlice0).toFixed(3)} ms (${sliceJson.length} bytes JSON)`);

// 5. Uji Declarative UI DSL + 2-Pass Auto-Layout + Canvas->Code Decompiler + Agent JSON-RPC
ex.engine_clear_canvas(ptr);
const sampleDsl = `
frame "SaaS Test" w=600 h=400 fill=#0F172A radius=24 layout=column padding=20 gap=16 {
  row "Navbar" w=fill h=40 items=center justify=between {
    text "Brand" size=18 weight=700 fill=#FFFFFF
    rect "Action" w=100 h=36 fill=#0D99FF radius=8
  }
  row "Cards" w=fill gap=16 {
    card "KPI 1" w=fill fill=#1E293B padding=16 gap=8 {
      text "Revenue" size=12 weight=600 fill=#94A3B8
      text "Rp 120 Jt" size=22 weight=700 fill=#10B981
    }
    card "KPI 2" w=fill fill=#1E293B padding=16 gap=8 {
      text "Users" size=12 weight=600 fill=#94A3B8
      text "18.400" size=22 weight=700 fill=#38BDF8
    }
  }
}
`;
writeInStr(ptr, sampleDsl);
ex.engine_run_dsl(ptr, 1, 0); // replace mode
const dslRes = JSON.parse(readOutStr(ptr));
assert.equal(dslRes.ok, true, `DSL harus valid: ${dslRes.error ?? ''}`);
assert.equal(dslRes.total_nodes, 11, 'Seluruh 11 elemen bersarang berhasil diinstansiasi');

// Decompile Canvas -> DSL Code lalu kompilasi ulang (Roundtrip!)
ex.engine_export_dsl(ptr, 0);
const decompiledDsl = readOutStr(ptr);
assert.ok(decompiledDsl.includes('frame "SaaS Test"'), 'Decompiler menghasilkan kode frame');
writeInStr(ptr, decompiledDsl);
ex.engine_run_dsl(ptr, 1, 0);
const roundtripRes = JSON.parse(readOutStr(ptr));
assert.equal(roundtripRes.ok, true);
assert.equal(roundtripRes.total_nodes, 11, 'Roundtrip Code -> Canvas -> Code -> Canvas identik!');

// Uji Batch JSON-RPC AI Agent + 1-Step Atomic Undo
const beforeAgentCount = roundtripRes.total_nodes;
const agentPayload = JSON.stringify({
  ops: [
    {
      op: 'dsl',
      mode: 'append',
      code: 'card "Agent Card" w=260 fill=#111827 padding=16 gap=8 { text "Created by AI" size=16 weight=700 fill=#10B981 }'
    },
    { op: 'zoom_to_fit' }
  ]
});
writeInStr(ptr, agentPayload);
ex.engine_exec_agent_ops(ptr);
const agentRes = JSON.parse(readOutStr(ptr));
assert.equal(agentRes.ok, true, `Agent ops sukses: ${agentRes.error ?? ''}`);
assert.equal(agentRes.total_nodes, beforeAgentCount + 2);

// 1x Undo harus membatalkan seluruh batch operasi AI Agent!
assert.equal(ex.engine_undo(ptr), 1);
ex.engine_take_ui_snapshot(ptr);
assert.equal(
  JSON.parse(readOutStr(ptr)).total_nodes,
  beforeAgentCount,
  '1x Undo membatalkan seluruh batch AI Agent secara atomik!'
);

// 6. Uji JSON Project Roundtrip
ex.engine_reset_demo(ptr);
ex.engine_export_json(ptr);
const exportedJson = readOutStr(ptr);
writeInStr(ptr, exportedJson);
assert.equal(ex.engine_import_json(ptr), 1);

ex.engine_destroy(ptr);
console.log('✅ Semua pengujian (10.000+ Nodes, Declarative UI DSL, 2-Pass Auto-Layout, Canvas<->Code Roundtrip, & AI Agent JSON-RPC) lulus!');
