//! # WebAssembly FFI, Persistent VRAM Buffer & Virtual Layer Slice (`lib.rs`)
//!
//! Memisahkan:
//! 1. **Persistent Scene GPU Buffer** (`scene_shape_instances`): Hanya dibangun ulang saat `scene.generation`
//!    berubah! Saat Pan, Zoom, atau Hover di atas 20.000+ node, buffer ini tetap diam di VRAM GPU (0 byte upload).
//! 2. **Dynamic Overlay GPU Buffer** (`overlay_instances`): Hanya ~1-20 quad (hover, seleksi, 8 handle, smart guides).
//! 3. **Virtual Layer Slice** (`engine_get_layers_slice`): Hanya mengirim ~40 baris layer yang tampak di layar!

pub mod shaders;

use std::fmt::Write;

use core_engine::editor::EditorState;
use core_engine::json::write_escaped_str;
use core_engine::model::{NodeId, TextAlign, Tool};
use core_engine::render_list::{
    GpuShapeKind, ImageDrawCmd, RenderCommand, ShapeDrawCmd, TextDrawCmd,
};

pub const INSTANCE_STRIDE_FLOATS: usize = 16;

pub struct WasmDesignEngine {
    pub editor: EditorState,

    /// Buffer GPU statis untuk seluruh dokumen dalam World Space (disimpan persisten di VRAM WebGL2).
    pub scene_shape_instances: Vec<f32>,
    pub scene_draw_stream: Vec<u32>,
    pub scene_text_cmds_json: String,
    pub scene_image_cmds_json: String,
    cached_scene_generation: u64,
    cached_editing_text_id: Option<NodeId>,
    pub scene_gpu_version: u32,

    /// Buffer GPU dinamis kecil (~1-25 quad) untuk seleksi, hover, 8 handle resize, marquee, & smart guides.
    pub overlay_instances: Vec<f32>,

    pub out_str_buf: String,
    pub in_byte_buf: Vec<u8>,
}

impl Default for WasmDesignEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl WasmDesignEngine {
    pub fn new() -> Self {
        Self {
            editor: EditorState::new(),
            scene_shape_instances: Vec::with_capacity(8192),
            scene_draw_stream: Vec::with_capacity(128),
            scene_text_cmds_json: String::from("[]"),
            scene_image_cmds_json: String::from("[]"),
            cached_scene_generation: 0,
            cached_editing_text_id: None,
            scene_gpu_version: 0,
            overlay_instances: Vec::with_capacity(256),
            out_str_buf: String::with_capacity(4096),
            in_byte_buf: Vec::with_capacity(1024),
        }
    }

    fn set_out_str(&mut self, s: impl Into<String>) -> usize {
        self.out_str_buf = s.into();
        self.out_str_buf.len()
    }

    fn read_in_str(&self) -> &str {
        std::str::from_utf8(&self.in_byte_buf).unwrap_or("")
    }

    #[inline]
    fn push_shape_instance(buf: &mut Vec<f32>, cmd: &ShapeDrawCmd) {
        let kind_code = match cmd.kind {
            GpuShapeKind::RoundedRect => 0.0,
            GpuShapeKind::Ellipse => 1.0,
            GpuShapeKind::Line => 2.0,
        };
        buf.extend_from_slice(&[
            cmd.x,
            cmd.y,
            cmd.width,
            cmd.height,
            cmd.rotation_rad,
            cmd.corner_radius,
            kind_code,
            cmd.stroke_width,
            cmd.fill_rgba[0],
            cmd.fill_rgba[1],
            cmd.fill_rgba[2],
            cmd.fill_rgba[3],
            cmd.stroke_rgba[0],
            cmd.stroke_rgba[1],
            cmd.stroke_rgba[2],
            cmd.stroke_rgba[3],
        ]);
    }

    fn append_text_cmd_json(out: &mut String, idx: usize, t: &TextDrawCmd) {
        if idx > 0 {
            out.push(',');
        }
        let align_str = match t.align {
            TextAlign::Left => "left",
            TextAlign::Center => "center",
            TextAlign::Right => "right",
        };
        let _ = write!(
            out,
            r#"{{"x":{:.2},"y":{:.2},"w":{:.2},"h":{:.2},"rot":{:.4},"size":{:.2},"weight":{},"lh":{:.2},"align":"{}","r":{},"g":{},"b":{},"a":{:.3},"label":{},"text":"#,
            t.x,
            t.y,
            t.width,
            t.height,
            t.rotation_rad,
            t.font_size,
            t.font_weight,
            t.line_height,
            align_str,
            (t.color_rgba[0] * 255.0).round() as u8,
            (t.color_rgba[1] * 255.0).round() as u8,
            (t.color_rgba[2] * 255.0).round() as u8,
            t.color_rgba[3],
            t.is_frame_label
        );
        write_escaped_str(out, &t.content);
        out.push('}');
    }

    fn append_image_cmd_json(out: &mut String, idx: usize, img: &ImageDrawCmd) {
        if idx > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            r#"{{"x":{:.2},"y":{:.2},"w":{:.2},"h":{:.2},"rot":{:.4},"r":{:.2},"op":{:.4},"ell":{},"src":"#,
            img.x,
            img.y,
            img.width,
            img.height,
            img.rotation_rad,
            img.corner_radius,
            img.opacity,
            img.is_ellipse
        );
        write_escaped_str(out, &img.src);
        out.push('}');
    }

    /// Memperbarui `scene_shape_instances` HANYA jika dokumen berubah, dan selalu memperbarui `overlay_instances` ringan.
    /// Mengembalikan `scene_gpu_version` agar WebGL2 tahu apakah perlu upload VBO atau cukup pakai VRAM cache!
    pub fn prepare_frame(&mut self) -> u32 {
        let cur_gen = self.editor.scene.generation;
        let cur_edit_txt = self.editor.editing_text_id;

        if self.cached_scene_generation != cur_gen || self.cached_editing_text_id != cur_edit_txt {
            let commands = self.editor.build_scene_gpu_commands();
            self.scene_shape_instances.clear();
            self.scene_shape_instances.reserve(commands.len() * INSTANCE_STRIDE_FLOATS);
            self.scene_draw_stream.clear();
            self.scene_text_cmds_json.clear();
            self.scene_text_cmds_json.push('[');
            self.scene_image_cmds_json.clear();
            self.scene_image_cmds_json.push('[');

            let mut batch_start: u32 = 0;
            let mut batch_count: u32 = 0;
            let mut text_idx: u32 = 0;
            let mut image_idx: u32 = 0;

            for cmd in &commands {
                match cmd {
                    RenderCommand::Shape(s) => {
                        Self::push_shape_instance(&mut self.scene_shape_instances, s);
                        batch_count += 1;
                    }
                    RenderCommand::Shadow {
                        kind,
                        x,
                        y,
                        width,
                        height,
                        rotation_rad,
                        corner_radius,
                        blur,
                        color_rgba,
                    } => {
                        let shadow_kind = match kind {
                            GpuShapeKind::Ellipse => 4.0,
                            _ => 3.0,
                        };
                        self.scene_shape_instances.extend_from_slice(&[
                            *x,
                            *y,
                            *width,
                            *height,
                            *rotation_rad,
                            *corner_radius,
                            shadow_kind,
                            *blur,
                            color_rgba[0],
                            color_rgba[1],
                            color_rgba[2],
                            color_rgba[3],
                            0.0,
                            0.0,
                            0.0,
                            0.0,
                        ]);
                        batch_count += 1;
                    }
                    RenderCommand::Text(t) => {
                        if batch_count > 0 {
                            self.scene_draw_stream
                                .extend_from_slice(&[0, batch_start, batch_count]);
                            batch_start += batch_count;
                            batch_count = 0;
                        }
                        Self::append_text_cmd_json(
                            &mut self.scene_text_cmds_json,
                            text_idx as usize,
                            t,
                        );
                        self.scene_draw_stream
                            .extend_from_slice(&[1, text_idx, 1]);
                        text_idx += 1;
                    }
                    RenderCommand::Image(img) => {
                        if batch_count > 0 {
                            self.scene_draw_stream
                                .extend_from_slice(&[0, batch_start, batch_count]);
                            batch_start += batch_count;
                            batch_count = 0;
                        }
                        Self::append_image_cmd_json(
                            &mut self.scene_image_cmds_json,
                            image_idx as usize,
                            img,
                        );
                        self.scene_draw_stream
                            .extend_from_slice(&[2, image_idx, 1]);
                        image_idx += 1;
                    }
                }
            }

            if batch_count > 0 {
                self.scene_draw_stream
                    .extend_from_slice(&[0, batch_start, batch_count]);
            }
            self.scene_text_cmds_json.push(']');
            self.scene_image_cmds_json.push(']');

            self.cached_scene_generation = cur_gen;
            self.cached_editing_text_id = cur_edit_txt;
            self.scene_gpu_version = self.scene_gpu_version.wrapping_add(1).max(1);
        }

        // Overlay selalu ringan (~0-25 quad)
        let overlays = self.editor.build_overlay_gpu_commands();
        self.overlay_instances.clear();
        for ov in &overlays {
            Self::push_shape_instance(&mut self.overlay_instances, ov);
        }

        self.scene_gpu_version
    }
}

// ============================================================================
// Ekspor Fungsi C-ABI untuk WebAssembly
// ============================================================================

#[no_mangle]
pub extern "C" fn engine_create() -> *mut WasmDesignEngine {
    Box::into_raw(Box::new(WasmDesignEngine::new()))
}

#[no_mangle]
pub unsafe extern "C" fn engine_destroy(ptr: *mut WasmDesignEngine) {
    if !ptr.is_null() {
        drop(Box::from_raw(ptr));
    }
}

#[no_mangle]
pub unsafe extern "C" fn wasm_alloc_input(ptr: *mut WasmDesignEngine, len: usize) -> *mut u8 {
    let eng = &mut *ptr;
    eng.in_byte_buf.clear();
    eng.in_byte_buf.resize(len, 0);
    eng.in_byte_buf.as_mut_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn wasm_out_str_ptr(ptr: *const WasmDesignEngine) -> *const u8 {
    let eng = &*ptr;
    eng.out_str_buf.as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn wasm_out_str_len(ptr: *const WasmDesignEngine) -> usize {
    let eng = &*ptr;
    eng.out_str_buf.len()
}

#[no_mangle]
pub unsafe extern "C" fn engine_get_shader(ptr: *mut WasmDesignEngine, id: u32) -> usize {
    let eng = &mut *ptr;
    let src = match id {
        0 => shaders::GRID_VERTEX_SHADER,
        1 => shaders::GRID_FRAGMENT_SHADER,
        2 => shaders::SHAPE_VERTEX_SHADER,
        3 => shaders::SHAPE_FRAGMENT_SHADER,
        4 => shaders::TEXT_VERTEX_SHADER,
        5 => shaders::TEXT_FRAGMENT_SHADER,
        6 => shaders::IMAGE_FRAGMENT_SHADER,
        _ => "",
    };
    eng.set_out_str(src)
}

#[no_mangle]
pub unsafe extern "C" fn engine_prepare_frame(ptr: *mut WasmDesignEngine) -> u32 {
    let eng = &mut *ptr;
    eng.prepare_frame()
}

#[no_mangle]
pub unsafe extern "C" fn engine_shape_buf_ptr(ptr: *const WasmDesignEngine) -> *const f32 {
    let eng = &*ptr;
    eng.scene_shape_instances.as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn engine_shape_buf_len(ptr: *const WasmDesignEngine) -> usize {
    let eng = &*ptr;
    eng.scene_shape_instances.len()
}

#[no_mangle]
pub unsafe extern "C" fn engine_overlay_buf_ptr(ptr: *const WasmDesignEngine) -> *const f32 {
    let eng = &*ptr;
    eng.overlay_instances.as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn engine_overlay_buf_len(ptr: *const WasmDesignEngine) -> usize {
    let eng = &*ptr;
    eng.overlay_instances.len()
}

#[no_mangle]
pub unsafe extern "C" fn engine_stream_buf_ptr(ptr: *const WasmDesignEngine) -> *const u32 {
    let eng = &*ptr;
    eng.scene_draw_stream.as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn engine_stream_buf_len(ptr: *const WasmDesignEngine) -> usize {
    let eng = &*ptr;
    eng.scene_draw_stream.len()
}

#[no_mangle]
pub unsafe extern "C" fn engine_text_json_ptr(ptr: *const WasmDesignEngine) -> *const u8 {
    let eng = &*ptr;
    eng.scene_text_cmds_json.as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn engine_text_json_len(ptr: *const WasmDesignEngine) -> usize {
    let eng = &*ptr;
    eng.scene_text_cmds_json.len()
}

#[no_mangle]
pub unsafe extern "C" fn engine_image_json_ptr(ptr: *const WasmDesignEngine) -> *const u8 {
    let eng = &*ptr;
    eng.scene_image_cmds_json.as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn engine_image_json_len(ptr: *const WasmDesignEngine) -> usize {
    let eng = &*ptr;
    eng.scene_image_cmds_json.len()
}

#[no_mangle]
pub unsafe extern "C" fn engine_insert_image(
    ptr: *mut WasmDesignEngine,
    name_len: usize,
    natural_w: f32,
    natural_h: f32,
    sx: f32,
    sy: f32,
    has_screen_pos: u32,
) -> u32 {
    let eng = &mut *ptr;
    let full = eng.read_in_str().to_string();
    if name_len > full.len() {
        return 0;
    }
    let (name, src) = full.split_at(name_len);
    let pos = if has_screen_pos != 0 {
        Some((sx, sy))
    } else {
        None
    };
    eng.editor
        .insert_image(name, src.to_string(), natural_w, natural_h, pos) as u32
}

#[no_mangle]
pub unsafe extern "C" fn engine_total_nodes(ptr: *const WasmDesignEngine) -> u32 {
    let eng = &*ptr;
    eng.editor.scene.len() as u32
}

#[no_mangle]
pub unsafe extern "C" fn engine_resize_viewport(ptr: *mut WasmDesignEngine, w: f32, h: f32) {
    let eng = &mut *ptr;
    eng.editor.resize_viewport(w, h);
}

#[no_mangle]
pub unsafe extern "C" fn engine_get_pan_x(ptr: *const WasmDesignEngine) -> f32 {
    let eng = &*ptr;
    eng.editor.viewport.pan_x
}

#[no_mangle]
pub unsafe extern "C" fn engine_get_pan_y(ptr: *const WasmDesignEngine) -> f32 {
    let eng = &*ptr;
    eng.editor.viewport.pan_y
}

#[no_mangle]
pub unsafe extern "C" fn engine_get_zoom(ptr: *const WasmDesignEngine) -> f32 {
    let eng = &*ptr;
    eng.editor.viewport.zoom
}

#[no_mangle]
pub unsafe extern "C" fn engine_get_cursor(ptr: *mut WasmDesignEngine) -> usize {
    let eng = &mut *ptr;
    let c = eng.editor.cursor;
    eng.set_out_str(c)
}

#[no_mangle]
pub unsafe extern "C" fn engine_pointer_down(
    ptr: *mut WasmDesignEngine,
    sx: f32,
    sy: f32,
    button: u32,
    shift: u32,
    space: u32,
) {
    let eng = &mut *ptr;
    eng.editor
        .on_pointer_down(sx, sy, button as u8, shift != 0, space != 0);
}

#[no_mangle]
pub unsafe extern "C" fn engine_pointer_move(
    ptr: *mut WasmDesignEngine,
    sx: f32,
    sy: f32,
    shift: u32,
) {
    let eng = &mut *ptr;
    eng.editor.on_pointer_move(sx, sy, shift != 0);
}

#[no_mangle]
pub unsafe extern "C" fn engine_pointer_up(ptr: *mut WasmDesignEngine) {
    let eng = &mut *ptr;
    eng.editor.on_pointer_up();
}

#[no_mangle]
pub unsafe extern "C" fn engine_double_click(ptr: *mut WasmDesignEngine, sx: f32, sy: f32) {
    let eng = &mut *ptr;
    eng.editor.on_double_click(sx, sy);
}

#[no_mangle]
pub unsafe extern "C" fn engine_wheel(
    ptr: *mut WasmDesignEngine,
    sx: f32,
    sy: f32,
    dx: f32,
    dy: f32,
    ctrl: u32,
) {
    let eng = &mut *ptr;
    eng.editor.on_wheel(sx, sy, dx, dy, ctrl != 0);
}

#[no_mangle]
pub unsafe extern "C" fn engine_zoom_at(
    ptr: *mut WasmDesignEngine,
    sx: f32,
    sy: f32,
    factor: f32,
) {
    let eng = &mut *ptr;
    eng.editor.viewport.zoom_at(sx, sy, factor);
    if eng.editor.editing_text_id.is_some() {
        eng.editor.ui_dirty = true;
    }
}

#[no_mangle]
pub unsafe extern "C" fn engine_zoom_to_fit(ptr: *mut WasmDesignEngine) {
    let eng = &mut *ptr;
    eng.editor.zoom_to_fit();
}

#[no_mangle]
pub unsafe extern "C" fn engine_is_ui_dirty(ptr: *const WasmDesignEngine) -> u32 {
    let eng = &*ptr;
    u32::from(eng.editor.ui_dirty)
}

#[no_mangle]
pub unsafe extern "C" fn engine_take_ui_snapshot(ptr: *mut WasmDesignEngine) -> usize {
    let eng = &mut *ptr;
    let json = eng.editor.take_ui_meta_json();
    eng.set_out_str(json)
}

#[no_mangle]
pub unsafe extern "C" fn engine_get_layers_slice(
    ptr: *mut WasmDesignEngine,
    start: u32,
    count: u32,
) -> usize {
    let eng = &mut *ptr;
    let json = eng
        .editor
        .get_layers_slice_json(start as usize, count as usize);
    eng.set_out_str(json)
}

#[no_mangle]
pub unsafe extern "C" fn engine_set_tool(ptr: *mut WasmDesignEngine, tool_code: u32) {
    let eng = &mut *ptr;
    let tool = match tool_code {
        1 => Tool::Hand,
        2 => Tool::Frame,
        3 => Tool::Rectangle,
        4 => Tool::Ellipse,
        5 => Tool::Line,
        6 => Tool::Text,
        _ => Tool::Select,
    };
    eng.editor.set_tool(tool);
}

#[no_mangle]
pub unsafe extern "C" fn engine_select_node(
    ptr: *mut WasmDesignEngine,
    id: u32,
    additive: u32,
) {
    let eng = &mut *ptr;
    eng.editor.select_single(id as u64, additive != 0);
}

#[no_mangle]
pub unsafe extern "C" fn engine_delete_selected(ptr: *mut WasmDesignEngine) {
    let eng = &mut *ptr;
    eng.editor.delete_selected();
}

#[no_mangle]
pub unsafe extern "C" fn engine_duplicate_selected(ptr: *mut WasmDesignEngine) {
    let eng = &mut *ptr;
    eng.editor.duplicate_selected();
}

#[no_mangle]
pub unsafe extern "C" fn engine_nudge_selected(ptr: *mut WasmDesignEngine, dx: f32, dy: f32) {
    let eng = &mut *ptr;
    eng.editor.nudge_selected(dx, dy);
}

#[no_mangle]
pub unsafe extern "C" fn engine_undo(ptr: *mut WasmDesignEngine) -> u32 {
    let eng = &mut *ptr;
    u32::from(eng.editor.undo())
}

#[no_mangle]
pub unsafe extern "C" fn engine_redo(ptr: *mut WasmDesignEngine) -> u32 {
    let eng = &mut *ptr;
    u32::from(eng.editor.redo())
}

#[no_mangle]
pub unsafe extern "C" fn engine_toggle_visibility(ptr: *mut WasmDesignEngine, id: u32) {
    let eng = &mut *ptr;
    eng.editor.toggle_visibility(id as u64);
}

#[no_mangle]
pub unsafe extern "C" fn engine_toggle_lock(ptr: *mut WasmDesignEngine, id: u32) {
    let eng = &mut *ptr;
    eng.editor.toggle_lock(id as u64);
}

#[no_mangle]
pub unsafe extern "C" fn engine_toggle_collapse(ptr: *mut WasmDesignEngine, id: u32) {
    let eng = &mut *ptr;
    eng.editor.toggle_collapse(id as u64);
}

#[no_mangle]
pub unsafe extern "C" fn engine_toggle_collapse_all(ptr: *mut WasmDesignEngine) {
    let eng = &mut *ptr;
    eng.editor.toggle_collapse_all();
}

#[no_mangle]
pub unsafe extern "C" fn engine_rename_node(ptr: *mut WasmDesignEngine, id: u32) {
    let eng = &mut *ptr;
    let name = eng.read_in_str().to_string();
    eng.editor.rename_node(id as u64, &name);
}

#[no_mangle]
pub unsafe extern "C" fn engine_set_project_name(ptr: *mut WasmDesignEngine) {
    let eng = &mut *ptr;
    let name = eng.read_in_str().trim().to_string();
    if !name.is_empty() {
        eng.editor.scene.name = name;
        eng.editor.ui_dirty = true;
    }
}

#[no_mangle]
pub unsafe extern "C" fn engine_reorder_selected(ptr: *mut WasmDesignEngine) {
    let eng = &mut *ptr;
    let action = eng.read_in_str().to_string();
    eng.editor.reorder_selected(&action);
}

#[no_mangle]
pub unsafe extern "C" fn engine_align_selected(ptr: *mut WasmDesignEngine) {
    let eng = &mut *ptr;
    let mode = eng.read_in_str().to_string();
    eng.editor.align_selected(&mode);
}

#[no_mangle]
pub unsafe extern "C" fn engine_update_property(
    ptr: *mut WasmDesignEngine,
    key_len: usize,
) {
    let eng = &mut *ptr;
    let full = eng.read_in_str().to_string();
    if key_len <= full.len() {
        let (key, val) = full.split_at(key_len);
        eng.editor.update_property(key, val);
    }
}

#[no_mangle]
pub unsafe extern "C" fn engine_update_text_content(
    ptr: *mut WasmDesignEngine,
    id: u32,
    close_editor: u32,
) {
    let eng = &mut *ptr;
    let content = eng.read_in_str().to_string();
    eng.editor
        .update_text_content(id as u64, &content, close_editor != 0);
}

#[no_mangle]
pub unsafe extern "C" fn engine_spawn_stress_test(ptr: *mut WasmDesignEngine, count: u32) {
    let eng = &mut *ptr;
    eng.editor.spawn_stress_test(count as usize);
}

#[no_mangle]
pub unsafe extern "C" fn engine_clear_canvas(ptr: *mut WasmDesignEngine) {
    let eng = &mut *ptr;
    eng.editor.clear_canvas();
}

#[no_mangle]
pub unsafe extern "C" fn engine_reset_demo(ptr: *mut WasmDesignEngine) {
    let eng = &mut *ptr;
    eng.editor.reset_demo();
}

#[no_mangle]
pub unsafe extern "C" fn engine_export_svg(ptr: *mut WasmDesignEngine) -> usize {
    let eng = &mut *ptr;
    let svg = eng.editor.export_svg();
    eng.set_out_str(svg)
}

#[no_mangle]
pub unsafe extern "C" fn engine_export_json(ptr: *mut WasmDesignEngine) -> usize {
    let eng = &mut *ptr;
    let json = eng.editor.export_json().unwrap_or_default();
    eng.set_out_str(json)
}

#[no_mangle]
pub unsafe extern "C" fn engine_import_json(ptr: *mut WasmDesignEngine) -> u32 {
    let eng = &mut *ptr;
    let raw = eng.read_in_str().to_string();
    u32::from(eng.editor.import_json(&raw).is_ok())
}

#[no_mangle]
pub unsafe extern "C" fn engine_run_dsl(
    ptr: *mut WasmDesignEngine,
    replace_mode: u32,
    coalesce_live: u32,
) -> usize {
    let eng = &mut *ptr;
    let code = eng.read_in_str().to_string();
    let mode_str = if replace_mode != 0 { "replace" } else { "append" };
    let res_json = eng
        .editor
        .run_dsl_json(&code, mode_str, coalesce_live != 0);
    eng.set_out_str(res_json)
}

#[no_mangle]
pub unsafe extern "C" fn engine_export_dsl(
    ptr: *mut WasmDesignEngine,
    only_selected: u32,
) -> usize {
    let eng = &mut *ptr;
    let dsl = eng.editor.export_dsl(only_selected != 0);
    eng.set_out_str(dsl)
}

#[no_mangle]
pub unsafe extern "C" fn engine_exec_agent_ops(ptr: *mut WasmDesignEngine) -> usize {
    let eng = &mut *ptr;
    let payload = eng.read_in_str().to_string();
    let res_json = eng.editor.exec_agent_ops_json(&payload);
    eng.set_out_str(res_json)
}

#[no_mangle]
pub unsafe extern "C" fn engine_get_frames(ptr: *mut WasmDesignEngine) -> usize {
    let eng = &mut *ptr;
    let json = eng.editor.get_frames_list_json();
    eng.set_out_str(json)
}

#[no_mangle]
pub unsafe extern "C" fn engine_get_proto_links(ptr: *mut WasmDesignEngine) -> usize {
    let eng = &mut *ptr;
    let json = eng.editor.get_prototype_links_json();
    eng.set_out_str(json)
}

#[no_mangle]
pub unsafe extern "C" fn engine_hit_test_link(
    ptr: *mut WasmDesignEngine,
    sx: f32,
    sy: f32,
) -> u32 {
    let eng = &mut *ptr;
    eng.editor.hit_test_link_at(sx, sy).unwrap_or(0) as u32
}

#[no_mangle]
pub unsafe extern "C" fn engine_get_frame_hotspots(
    ptr: *mut WasmDesignEngine,
    frame_id: u32,
) -> usize {
    let eng = &mut *ptr;
    let json = eng.editor.get_frame_hotspots_json(frame_id as u64);
    eng.set_out_str(json)
}

#[no_mangle]
pub unsafe extern "C" fn engine_get_focus_viewport(
    ptr: *mut WasmDesignEngine,
    node_id: u32,
    pad: f32,
) -> usize {
    let eng = &mut *ptr;
    let json = eng.editor.get_focus_viewport_json(node_id as u64, pad);
    eng.set_out_str(json)
}

#[no_mangle]
pub unsafe extern "C" fn engine_set_viewport(
    ptr: *mut WasmDesignEngine,
    pan_x: f32,
    pan_y: f32,
    zoom: f32,
) {
    let eng = &mut *ptr;
    eng.editor.set_viewport(pan_x, pan_y, zoom);
}

#[no_mangle]
pub unsafe extern "C" fn engine_set_present_frame(ptr: *mut WasmDesignEngine, frame_id: u32) {
    let eng = &mut *ptr;
    eng.editor
        .set_present_frame(if frame_id == 0 { None } else { Some(frame_id as u64) });
}
