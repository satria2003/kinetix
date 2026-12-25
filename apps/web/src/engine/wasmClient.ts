import type {
  AgentOpsPayload,
  DslExecResult,
  FrameItemDto,
  HotspotRectDto,
  ImageRenderCmd,
  LayerItemDto,
  ProtoLinkDto,
  TextRenderCmd,
  ToolType,
  UiSnapshot
} from './types';

interface WasmExports {
  memory: WebAssembly.Memory;
  engine_create(): number;
  engine_destroy(ptr: number): void;
  wasm_alloc_input(ptr: number, len: number): number;
  wasm_out_str_ptr(ptr: number): number;
  wasm_out_str_len(ptr: number): number;
  engine_get_shader(ptr: number, id: number): number;
  engine_prepare_frame(ptr: number): number;
  engine_shape_buf_ptr(ptr: number): number;
  engine_shape_buf_len(ptr: number): number;
  engine_overlay_buf_ptr(ptr: number): number;
  engine_overlay_buf_len(ptr: number): number;
  engine_stream_buf_ptr(ptr: number): number;
  engine_stream_buf_len(ptr: number): number;
  engine_text_json_ptr(ptr: number): number;
  engine_text_json_len(ptr: number): number;
  engine_image_json_ptr(ptr: number): number;
  engine_image_json_len(ptr: number): number;
  engine_insert_image(
    ptr: number,
    nameLen: number,
    naturalW: number,
    naturalH: number,
    sx: number,
    sy: number,
    hasScreenPos: number
  ): number;
  engine_total_nodes(ptr: number): number;
  engine_resize_viewport(ptr: number, w: number, h: number): void;
  engine_get_pan_x(ptr: number): number;
  engine_get_pan_y(ptr: number): number;
  engine_get_zoom(ptr: number): number;
  engine_get_cursor(ptr: number): number;
  engine_pointer_down(
    ptr: number,
    sx: number,
    sy: number,
    button: number,
    shift: number,
    space: number
  ): void;
  engine_pointer_move(ptr: number, sx: number, sy: number, shift: number): void;
  engine_pointer_up(ptr: number): void;
  engine_double_click(ptr: number, sx: number, sy: number): void;
  engine_wheel(
    ptr: number,
    sx: number,
    sy: number,
    dx: number,
    dy: number,
    ctrl: number
  ): void;
  engine_zoom_at(ptr: number, sx: number, sy: number, factor: number): void;
  engine_zoom_to_fit(ptr: number): void;
  engine_is_ui_dirty(ptr: number): number;
  engine_take_ui_snapshot(ptr: number): number;
  engine_get_layers_slice(ptr: number, start: number, count: number): number;
  engine_set_tool(ptr: number, toolCode: number): void;
  engine_select_node(ptr: number, id: number, additive: number): void;
  engine_delete_selected(ptr: number): void;
  engine_duplicate_selected(ptr: number): void;
  engine_nudge_selected(ptr: number, dx: number, dy: number): void;
  engine_undo(ptr: number): number;
  engine_redo(ptr: number): number;
  engine_toggle_visibility(ptr: number, id: number): void;
  engine_toggle_lock(ptr: number, id: number): void;
  engine_toggle_collapse(ptr: number, id: number): void;
  engine_toggle_collapse_all(ptr: number): void;
  engine_rename_node(ptr: number, id: number): void;
  engine_set_project_name(ptr: number): void;
  engine_reorder_selected(ptr: number): void;
  engine_align_selected(ptr: number): void;
  engine_update_property(ptr: number, keyLen: number): void;
  engine_update_text_content(ptr: number, id: number, closeEditor: number): void;
  engine_spawn_stress_test(ptr: number, count: number): void;
  engine_clear_canvas(ptr: number): void;
  engine_reset_demo(ptr: number): void;
  engine_export_svg(ptr: number): number;
  engine_export_json(ptr: number): number;
  engine_import_json(ptr: number): number;
  engine_run_dsl(ptr: number, replaceMode: number, coalesceLive: number): number;
  engine_export_dsl(ptr: number, onlySelected: number): number;
  engine_exec_agent_ops(ptr: number): number;
  engine_get_frames(ptr: number): number;
  engine_get_proto_links(ptr: number): number;
  engine_hit_test_link(ptr: number, sx: number, sy: number): number;
  engine_get_frame_hotspots(ptr: number, frameId: number): number;
  engine_get_focus_viewport(ptr: number, nodeId: number, pad: number): number;
  engine_set_viewport(ptr: number, panX: number, panY: number, zoom: number): void;
  engine_set_present_frame(ptr: number, frameId: number): void;
}

const TOOL_TO_CODE: Record<ToolType, number> = {
  select: 0,
  hand: 1,
  frame: 2,
  rectangle: 3,
  ellipse: 4,
  line: 5,
  text: 6
};

const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8');

export class RustDesignEngine {
  private exports: WasmExports;
  private ptr: number;

  private constructor(exports: WasmExports) {
    this.exports = exports;
    this.ptr = exports.engine_create();
  }

  static async load(wasmUrl = '/wasm_bridge.wasm'): Promise<RustDesignEngine> {
    const response = await fetch(wasmUrl);
    if (!response.ok) {
      throw new Error(`Gagal memuat modul WASM (${response.status})`);
    }
    let instance: WebAssembly.Instance;
    if ('instantiateStreaming' in WebAssembly) {
      try {
        const res = await WebAssembly.instantiateStreaming(response.clone(), {});
        instance = res.instance;
      } catch {
        const bytes = await response.arrayBuffer();
        const res = await WebAssembly.instantiate(bytes, {});
        instance = res.instance;
      }
    } else {
      const bytes = await response.arrayBuffer();
      const res = await WebAssembly.instantiate(bytes, {});
      instance = res.instance;
    }
    return new RustDesignEngine(instance.exports as unknown as WasmExports);
  }

  destroy(): void {
    if (this.ptr) {
      this.exports.engine_destroy(this.ptr);
      this.ptr = 0;
    }
  }

  private writeInputString(text: string): number {
    const bytes = encoder.encode(text);
    const destPtr = this.exports.wasm_alloc_input(this.ptr, bytes.length);
    new Uint8Array(this.exports.memory.buffer, destPtr, bytes.length).set(bytes);
    return bytes.length;
  }

  private readOutputString(): string {
    const ptr = this.exports.wasm_out_str_ptr(this.ptr);
    const len = this.exports.wasm_out_str_len(this.ptr);
    if (len === 0) return '';
    const slice = new Uint8Array(this.exports.memory.buffer, ptr, len);
    return decoder.decode(slice);
  }

  getShaderSource(shaderId: number): string {
    this.exports.engine_get_shader(this.ptr, shaderId);
    return this.readOutputString();
  }

  /** Mengembalikan `scene_gpu_version`: jika tidak berubah dari frame lalu, VBO scene di VRAM tidak perlu di-upload ulang! */
  prepareFrame(): number {
    return this.exports.engine_prepare_frame(this.ptr);
  }

  getShapeInstanceBuffer(): Float32Array {
    const ptr = this.exports.engine_shape_buf_ptr(this.ptr);
    const len = this.exports.engine_shape_buf_len(this.ptr);
    return new Float32Array(this.exports.memory.buffer, ptr, len);
  }

  getOverlayInstanceBuffer(): Float32Array {
    const ptr = this.exports.engine_overlay_buf_ptr(this.ptr);
    const len = this.exports.engine_overlay_buf_len(this.ptr);
    return new Float32Array(this.exports.memory.buffer, ptr, len);
  }

  getDrawStreamBuffer(): Uint32Array {
    const ptr = this.exports.engine_stream_buf_ptr(this.ptr);
    const len = this.exports.engine_stream_buf_len(this.ptr);
    return new Uint32Array(this.exports.memory.buffer, ptr, len);
  }

  getTextCommands(): TextRenderCmd[] {
    const ptr = this.exports.engine_text_json_ptr(this.ptr);
    const len = this.exports.engine_text_json_len(this.ptr);
    if (len <= 2) return [];
    const json = decoder.decode(new Uint8Array(this.exports.memory.buffer, ptr, len));
    return JSON.parse(json) as TextRenderCmd[];
  }

  getImageCommands(): ImageRenderCmd[] {
    const ptr = this.exports.engine_image_json_ptr(this.ptr);
    const len = this.exports.engine_image_json_len(this.ptr);
    if (len <= 2) return [];
    const json = decoder.decode(new Uint8Array(this.exports.memory.buffer, ptr, len));
    return JSON.parse(json) as ImageRenderCmd[];
  }

  insertImage(
    name: string,
    src: string,
    naturalW: number,
    naturalH: number,
    screenPos?: { x: number; y: number }
  ): number {
    const nameBytes = encoder.encode(name);
    const srcBytes = encoder.encode(src);
    const total = nameBytes.length + srcBytes.length;
    const destPtr = this.exports.wasm_alloc_input(this.ptr, total);
    const mem = new Uint8Array(this.exports.memory.buffer, destPtr, total);
    mem.set(nameBytes, 0);
    mem.set(srcBytes, nameBytes.length);
    return this.exports.engine_insert_image(
      this.ptr,
      nameBytes.length,
      naturalW,
      naturalH,
      screenPos?.x ?? 0,
      screenPos?.y ?? 0,
      screenPos ? 1 : 0
    );
  }

  getTotalNodes(): number {
    return this.exports.engine_total_nodes(this.ptr);
  }

  resizeViewport(width: number, height: number): void {
    this.exports.engine_resize_viewport(this.ptr, width, height);
  }

  getViewport(): { panX: number; panY: number; zoom: number } {
    return {
      panX: this.exports.engine_get_pan_x(this.ptr),
      panY: this.exports.engine_get_pan_y(this.ptr),
      zoom: this.exports.engine_get_zoom(this.ptr)
    };
  }

  getCursor(): string {
    this.exports.engine_get_cursor(this.ptr);
    return this.readOutputString() || 'default';
  }

  pointerDown(
    sx: number,
    sy: number,
    button: number,
    shiftKey: boolean,
    spaceKey: boolean
  ): void {
    this.exports.engine_pointer_down(
      this.ptr,
      sx,
      sy,
      button,
      shiftKey ? 1 : 0,
      spaceKey ? 1 : 0
    );
  }

  pointerMove(sx: number, sy: number, shiftKey: boolean): void {
    this.exports.engine_pointer_move(this.ptr, sx, sy, shiftKey ? 1 : 0);
  }

  pointerUp(): void {
    this.exports.engine_pointer_up(this.ptr);
  }

  doubleClick(sx: number, sy: number): void {
    this.exports.engine_double_click(this.ptr, sx, sy);
  }

  wheel(
    sx: number,
    sy: number,
    dx: number,
    dy: number,
    ctrlOrMeta: boolean
  ): void {
    this.exports.engine_wheel(this.ptr, sx, sy, dx, dy, ctrlOrMeta ? 1 : 0);
  }

  zoomAt(sx: number, sy: number, factor: number): void {
    this.exports.engine_zoom_at(this.ptr, sx, sy, factor);
  }

  zoomToFit(): void {
    this.exports.engine_zoom_to_fit(this.ptr);
  }

  isUiDirty(): boolean {
    return this.exports.engine_is_ui_dirty(this.ptr) !== 0;
  }

  takeUiSnapshot(): UiSnapshot {
    this.exports.engine_take_ui_snapshot(this.ptr);
    return JSON.parse(this.readOutputString()) as UiSnapshot;
  }

  /** Hanya mengambil ~35-50 baris layer pada area Virtual Scroll yang sedang tampil! */
  getLayersSlice(start: number, count: number): LayerItemDto[] {
    this.exports.engine_get_layers_slice(this.ptr, start, count);
    const raw = this.readOutputString();
    if (!raw || raw === '[]') return [];
    return JSON.parse(raw) as LayerItemDto[];
  }

  setTool(tool: ToolType): void {
    this.exports.engine_set_tool(this.ptr, TOOL_TO_CODE[tool] ?? 0);
  }

  selectNode(id: number, additive = false): void {
    this.exports.engine_select_node(this.ptr, id, additive ? 1 : 0);
  }

  deleteSelected(): void {
    this.exports.engine_delete_selected(this.ptr);
  }

  duplicateSelected(): void {
    this.exports.engine_duplicate_selected(this.ptr);
  }

  nudgeSelected(dx: number, dy: number): void {
    this.exports.engine_nudge_selected(this.ptr, dx, dy);
  }

  undo(): boolean {
    return this.exports.engine_undo(this.ptr) !== 0;
  }

  redo(): boolean {
    return this.exports.engine_redo(this.ptr) !== 0;
  }

  toggleVisibility(id: number): void {
    this.exports.engine_toggle_visibility(this.ptr, id);
  }

  toggleLock(id: number): void {
    this.exports.engine_toggle_lock(this.ptr, id);
  }

  toggleCollapse(id: number): void {
    this.exports.engine_toggle_collapse(this.ptr, id);
  }

  toggleCollapseAll(): void {
    this.exports.engine_toggle_collapse_all(this.ptr);
  }

  renameNode(id: number, newName: string): void {
    this.writeInputString(newName);
    this.exports.engine_rename_node(this.ptr, id);
  }

  setProjectName(name: string): void {
    this.writeInputString(name);
    this.exports.engine_set_project_name(this.ptr);
  }

  reorderSelected(action: 'front' | 'forward' | 'backward' | 'back'): void {
    this.writeInputString(action);
    this.exports.engine_reorder_selected(this.ptr);
  }

  alignSelected(
    mode: 'left' | 'center_h' | 'right' | 'top' | 'center_v' | 'bottom'
  ): void {
    this.writeInputString(mode);
    this.exports.engine_align_selected(this.ptr);
  }

  updateProperty(key: string, value: string): void {
    const keyBytes = encoder.encode(key);
    const valBytes = encoder.encode(value);
    const total = keyBytes.length + valBytes.length;
    const destPtr = this.exports.wasm_alloc_input(this.ptr, total);
    const mem = new Uint8Array(this.exports.memory.buffer, destPtr, total);
    mem.set(keyBytes, 0);
    mem.set(valBytes, keyBytes.length);
    this.exports.engine_update_property(this.ptr, keyBytes.length);
  }

  updateTextContent(id: number, content: string, closeEditor: boolean): void {
    this.writeInputString(content);
    this.exports.engine_update_text_content(this.ptr, id, closeEditor ? 1 : 0);
  }

  spawnStressTest(count: number): void {
    this.exports.engine_spawn_stress_test(this.ptr, count);
  }

  clearCanvas(): void {
    this.exports.engine_clear_canvas(this.ptr);
  }

  resetDemo(): void {
    this.exports.engine_reset_demo(this.ptr);
  }

  exportSvg(): string {
    this.exports.engine_export_svg(this.ptr);
    return this.readOutputString();
  }

  exportJson(): string {
    this.exports.engine_export_json(this.ptr);
    return this.readOutputString();
  }

  importJson(raw: string): boolean {
    this.writeInputString(raw);
    return this.exports.engine_import_json(this.ptr) !== 0;
  }

  runDsl(
    code: string,
    mode: 'append' | 'replace' = 'append',
    coalesceLive = false
  ): DslExecResult {
    this.writeInputString(code);
    this.exports.engine_run_dsl(
      this.ptr,
      mode === 'replace' ? 1 : 0,
      coalesceLive ? 1 : 0
    );
    return JSON.parse(this.readOutputString()) as DslExecResult;
  }

  exportDsl(onlySelected = false): string {
    this.exports.engine_export_dsl(this.ptr, onlySelected ? 1 : 0);
    return this.readOutputString();
  }

  execAgentOps(payload: AgentOpsPayload | string): DslExecResult {
    const raw = typeof payload === 'string' ? payload : JSON.stringify(payload);
    this.writeInputString(raw);
    this.exports.engine_exec_agent_ops(this.ptr);
    return JSON.parse(this.readOutputString()) as DslExecResult;
  }

  getFrames(): FrameItemDto[] {
    this.exports.engine_get_frames(this.ptr);
    const raw = this.readOutputString();
    return raw ? (JSON.parse(raw) as FrameItemDto[]) : [];
  }

  getProtoLinks(): ProtoLinkDto[] {
    this.exports.engine_get_proto_links(this.ptr);
    const raw = this.readOutputString();
    return raw ? (JSON.parse(raw) as ProtoLinkDto[]) : [];
  }

  hitTestLink(sx: number, sy: number): number {
    return this.exports.engine_hit_test_link(this.ptr, sx, sy);
  }

  getFrameHotspots(frameId: number): HotspotRectDto[] {
    this.exports.engine_get_frame_hotspots(this.ptr, frameId);
    const raw = this.readOutputString();
    return raw ? (JSON.parse(raw) as HotspotRectDto[]) : [];
  }

  getFocusViewport(
    nodeId: number,
    pad = 64
  ): { pan_x: number; pan_y: number; zoom: number } {
    this.exports.engine_get_focus_viewport(this.ptr, nodeId, pad);
    return JSON.parse(this.readOutputString()) as {
      pan_x: number;
      pan_y: number;
      zoom: number;
    };
  }

  setViewport(panX: number, panY: number, zoom: number): void {
    this.exports.engine_set_viewport(this.ptr, panX, panY, zoom);
  }

  setPresentFrame(frameId: number): void {
    this.exports.engine_set_present_frame(this.ptr, frameId);
  }
}
