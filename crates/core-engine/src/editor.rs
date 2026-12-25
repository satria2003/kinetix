//! # State Editor Skala Besar (`editor.rs`)
//!
//! Dirancang untuk menangani **10.000+ hingga 50.000+ node** tanpa lag:
//! 1. **Spatial Hash Grid `O(1)`**: Hover, klik, marquee, dan smart snap tidak memindai seluruh dokumen.
//! 2. **Split UI Dirty Flags**:
//!    - Pan & Zoom tidak memicu serialisasi JSON sama sekali!
//!    - Dragging & edit properti hanya men-serialisasi **1 node terpilih (~350 byte)**, bukan ribuan layer.
//! 3. **Virtualized Layer Slice (`get_layers_slice_json`)**:
//!    - Rust hanya mengirim ~35-50 baris layer yang sedang terlihat di area scroll Sidebar!
//! 4. **Coalesced Slider History**:
//!    - Menggeser slider warna/opacity beruntun tidak menduplikasi snapshot 10.000 node berkali-kali.

use std::collections::HashSet;
use std::fmt::Write;

use crate::dsl::{execute_dsl, export_scene_to_dsl, DslApplyMode};
use crate::export::{export_json, export_svg, import_json};
use crate::history::History;
use crate::json::{layers_slice_to_json, parse_json_value, ui_meta_to_json, write_escaped_str};
use crate::model::{Color, Node, NodeId, NodeKind, Rect, TextAlign, Tool, Viewport};
use crate::render_list::{
    build_overlay_commands, build_scene_commands, RenderCommand, ShapeDrawCmd,
};
use crate::scene::Scene;
use crate::spatial::{
    compute_smart_snap_local, hit_test_handles, select_in_marquee, ResizeHandle, SnapGuide,
    SpatialGrid,
};

#[derive(Debug)]
enum Interaction {
    Idle,
    Panning {
        last_sx: f32,
        last_sy: f32,
    },
    Dragging {
        start_wx: f32,
        start_wy: f32,
        /// `(arena_id, initial_x, initial_y)` untuk semua node di subtree yang digeser.
        initial_positions: Vec<(NodeId, f32, f32)>,
        excluded_set: HashSet<NodeId>,
        initial_group_bounds: Rect,
        pre_snapshot: Option<Scene>,
        moved: bool,
    },
    Resizing {
        handle: ResizeHandle,
        initial_group_bounds: Rect,
        initial_rects: Vec<(NodeId, Rect)>,
        pre_snapshot: Option<Scene>,
        moved: bool,
    },
    Creating {
        node_id: NodeId,
        start_wx: f32,
        start_wy: f32,
    },
    Marquee {
        start_wx: f32,
        start_wy: f32,
        base_selection: Vec<NodeId>,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct LayerFlatRow {
    pub id: NodeId,
    pub depth: usize,
}

#[derive(Debug)]
pub struct LayerItemDto {
    pub id: NodeId,
    pub name: String,
    pub kind: NodeKind,
    pub depth: usize,
    pub visible: bool,
    pub locked: bool,
    pub selected: bool,
    pub child_count: usize,
    pub collapsed: bool,
}

#[derive(Debug)]
pub struct EditingTextDto {
    pub id: NodeId,
    pub screen_x: f32,
    pub screen_y: f32,
    pub screen_w: f32,
    pub screen_h: f32,
    pub font_size_px: f32,
    pub font_weight: u16,
    pub line_height: f32,
    pub color_hex: String,
    pub align: TextAlign,
    pub content: String,
}

/// Snapshot metadata ringan (~350 byte!) tanpa ribuan item layer.
#[derive(Debug)]
pub struct UiMetaSnapshot {
    pub project_name: String,
    pub active_tool: Tool,
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub can_undo: bool,
    pub can_redo: bool,
    pub total_nodes: usize,
    pub layer_count: usize,
    pub layers_version: u32,
    pub selected_count: usize,
    pub primary_selected: Option<Node>,
    pub editing_text: Option<EditingTextDto>,
}

pub struct EditorState {
    pub scene: Scene,
    pub spatial_grid: SpatialGrid,
    pub viewport: Viewport,
    pub history: History,
    pub active_tool: Tool,
    pub selected_ids: Vec<NodeId>,
    selected_set: HashSet<NodeId>,
    pub hovered_id: Option<NodeId>,
    pub editing_text_id: Option<NodeId>,
    /// Jika diset (`Some(frame_id)`), hanya Frame tersebut & anak-anaknya yang dirender (untuk Play Demo / Device Preview).
    pub present_frame_id: Option<NodeId>,
    pub active_guides: Vec<SnapGuide>,
    pub marquee_rect: Option<Rect>,
    pub cursor: &'static str,

    /// Hanya `true` saat Inspector / Toolbar / Metadata perlu diperbarui (~350 byte JSON).
    pub ui_dirty: bool,
    /// Versi daftar layer (naik saat struktur pohon, nama, lock/visible, atau seleksi berubah).
    pub layers_version: u32,
    layer_rows_cache: Vec<LayerFlatRow>,
    layer_tree_dirty: bool,
    collapsed_ids: HashSet<NodeId>,

    /// Mencegah duplikasi snapshot Undo saat slider digeser terus-menerus.
    coalesced_prop_key: Option<String>,
    interaction: Interaction,
}

impl Default for EditorState {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorState {
    pub fn new() -> Self {
        Self {
            scene: Scene::with_demo_template(),
            spatial_grid: SpatialGrid::new(),
            viewport: Viewport::default(),
            history: History::new(),
            active_tool: Tool::Select,
            selected_ids: Vec::new(),
            selected_set: HashSet::new(),
            hovered_id: None,
            editing_text_id: None,
            present_frame_id: None,
            active_guides: Vec::new(),
            marquee_rect: None,
            cursor: "default",
            ui_dirty: true,
            layers_version: 1,
            layer_rows_cache: Vec::new(),
            layer_tree_dirty: true,
            collapsed_ids: HashSet::new(),
            coalesced_prop_key: None,
            interaction: Interaction::Idle,
        }
    }

    fn sync_selected_set(&mut self) {
        self.selected_set.clear();
        for &id in &self.selected_ids {
            self.selected_set.insert(id);
        }
        self.layers_version = self.layers_version.wrapping_add(1);
        self.ui_dirty = true;
        self.coalesced_prop_key = None;
    }

    fn mark_layers_tree_dirty(&mut self) {
        self.layer_tree_dirty = true;
        self.layers_version = self.layers_version.wrapping_add(1);
        self.ui_dirty = true;
    }

    pub fn resize_viewport(&mut self, width: f32, height: f32) {
        let w = width.max(1.0);
        let h = height.max(1.0);
        if (self.viewport.screen_width - w).abs() < 0.5
            && (self.viewport.screen_height - h).abs() < 0.5
        {
            return;
        }
        self.viewport.screen_width = w;
        self.viewport.screen_height = h;
        if self.editing_text_id.is_some() {
            self.ui_dirty = true;
        }
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.active_tool = tool;
        self.editing_text_id = None;
        self.coalesced_prop_key = None;
        self.cursor = match tool {
            Tool::Select => "default",
            Tool::Hand => "grab",
            _ => "crosshair",
        };
        self.ui_dirty = true;
    }

    pub fn selection_bounds(&self) -> Option<Rect> {
        let mut acc: Option<Rect> = None;
        for &id in &self.selected_ids {
            if let Some(n) = self.scene.get(id) {
                let b = n.bounds();
                acc = Some(match acc {
                    Some(prev) => prev.union(&b),
                    None => b,
                });
            }
        }
        acc
    }

    fn collect_subtree_positions(
        &self,
        roots: &[NodeId],
        seen: &mut HashSet<NodeId>,
        out: &mut Vec<(NodeId, f32, f32)>,
    ) {
        for &id in roots {
            if !seen.insert(id) {
                continue;
            }
            if let Some(node) = self.scene.get(id) {
                out.push((id, node.x, node.y));
                if !node.children.is_empty() {
                    self.collect_subtree_positions(&node.children, seen, out);
                }
            }
        }
    }

    fn collect_subtree_rects(
        &self,
        roots: &[NodeId],
        seen: &mut HashSet<NodeId>,
        out: &mut Vec<(NodeId, Rect)>,
    ) {
        for &id in roots {
            if !seen.insert(id) {
                continue;
            }
            if let Some(node) = self.scene.get(id) {
                out.push((id, node.bounds()));
                if !node.children.is_empty() {
                    self.collect_subtree_rects(&node.children, seen, out);
                }
            }
        }
    }

    pub fn on_pointer_down(
        &mut self,
        sx: f32,
        sy: f32,
        button: u8,
        shift_key: bool,
        space_key: bool,
    ) {
        self.coalesced_prop_key = None;

        if button == 1 || space_key || self.active_tool == Tool::Hand {
            self.interaction = Interaction::Panning {
                last_sx: sx,
                last_sy: sy,
            };
            self.cursor = "grabbing";
            return;
        }

        if button != 0 {
            return;
        }

        if self.editing_text_id.is_some() {
            self.editing_text_id = None;
            self.ui_dirty = true;
        }

        let (wx, wy) = self.viewport.screen_to_world(sx, sy);

        match self.active_tool {
            Tool::Select => {
                if let Some(gb) = self.selection_bounds() {
                    if let Some(handle) = hit_test_handles(&gb, wx, wy, self.viewport.zoom) {
                        let mut initial_rects = Vec::new();
                        let mut seen = HashSet::new();
                        self.collect_subtree_rects(&self.selected_ids, &mut seen, &mut initial_rects);
                        self.cursor = handle.cursor();
                        self.interaction = Interaction::Resizing {
                            handle,
                            initial_group_bounds: gb,
                            initial_rects,
                            pre_snapshot: None,
                            moved: false,
                        };
                        return;
                    }
                }

                // Hit-test `O(1)` menggunakan Spatial Hash Grid!
                if let Some(hit_id) =
                    self.spatial_grid
                        .hit_test_point(&mut self.scene, wx, wy, self.viewport.zoom)
                {
                    if shift_key {
                        if let Some(pos) = self.selected_ids.iter().position(|&x| x == hit_id) {
                            self.selected_ids.remove(pos);
                        } else {
                            self.selected_ids.push(hit_id);
                        }
                        self.sync_selected_set();
                    } else if !self.selected_set.contains(&hit_id) {
                        self.selected_ids = vec![hit_id];
                        self.sync_selected_set();
                    }

                    if let Some(gb) = self.selection_bounds() {
                        // Pastikan Spatial Grid sudah siap SEBELUM mulai drag agar tidak rebuild saat drag
                        self.spatial_grid.ensure_up_to_date(&mut self.scene);
                        let mut initial_positions = Vec::new();
                        let mut excluded_set = HashSet::new();
                        self.collect_subtree_positions(
                            &self.selected_ids,
                            &mut excluded_set,
                            &mut initial_positions,
                        );
                        self.interaction = Interaction::Dragging {
                            start_wx: wx,
                            start_wy: wy,
                            initial_positions,
                            excluded_set,
                            initial_group_bounds: gb,
                            pre_snapshot: None,
                            moved: false,
                        };
                    }
                } else {
                    if !shift_key && !self.selected_ids.is_empty() {
                        self.selected_ids.clear();
                        self.sync_selected_set();
                    }
                    self.spatial_grid.ensure_up_to_date(&mut self.scene);
                    self.interaction = Interaction::Marquee {
                        start_wx: wx,
                        start_wy: wy,
                        base_selection: self.selected_ids.clone(),
                    };
                }
            }
            Tool::Text => {
                self.history.push_snapshot(&self.scene);
                let id = self.scene.alloc_id();
                let parent = self.scene.find_frame_at(wx, wy, None);
                let mut node = Node::new_shape(id, NodeKind::Text, wx, wy - 12.0, 220.0, 34.0);
                if parent.is_none() {
                    node.fill.color = Color::rgb(248, 250, 252);
                }
                self.scene.insert_node(node, parent);
                self.selected_ids = vec![id];
                self.sync_selected_set();
                self.active_tool = Tool::Select;
                self.editing_text_id = Some(id);
                self.cursor = "default";
                self.mark_layers_tree_dirty();
            }
            Tool::Frame | Tool::Rectangle | Tool::Ellipse | Tool::Line => {
                self.history.push_snapshot(&self.scene);
                let kind = match self.active_tool {
                    Tool::Frame => NodeKind::Frame,
                    Tool::Rectangle => NodeKind::Rectangle,
                    Tool::Ellipse => NodeKind::Ellipse,
                    Tool::Line => NodeKind::Line,
                    _ => unreachable!(),
                };
                let id = self.scene.alloc_id();
                let parent = if kind == NodeKind::Frame {
                    None
                } else {
                    self.scene.find_frame_at(wx, wy, None)
                };
                let node = Node::new_shape(id, kind, wx, wy, 2.0, 2.0);
                self.scene.insert_node(node, parent);
                self.selected_ids = vec![id];
                self.sync_selected_set();
                self.mark_layers_tree_dirty();
                self.interaction = Interaction::Creating {
                    node_id: id,
                    start_wx: wx,
                    start_wy: wy,
                };
            }
            Tool::Hand => {}
        }
    }

    pub fn on_pointer_move(&mut self, sx: f32, sy: f32, shift_key: bool) {
        let (wx, wy) = self.viewport.screen_to_world(sx, sy);

        match &mut self.interaction {
            Interaction::Idle => {
                if self.active_tool == Tool::Hand {
                    self.cursor = "grab";
                    return;
                }
                if self.active_tool != Tool::Select {
                    self.cursor = "crosshair";
                    return;
                }

                if let Some(gb) = self.selection_bounds() {
                    if let Some(h) = hit_test_handles(&gb, wx, wy, self.viewport.zoom) {
                        self.cursor = h.cursor();
                        return;
                    }
                }

                // `O(1)` Spatial Grid hover hit-test (tidak men-trigger `ui_dirty`!)
                self.hovered_id =
                    self.spatial_grid
                        .hit_test_point(&mut self.scene, wx, wy, self.viewport.zoom);
                self.cursor = if self.hovered_id.is_some() {
                    "move"
                } else {
                    "default"
                };
            }
            Interaction::Panning { last_sx, last_sy } => {
                self.viewport.pan_x += sx - *last_sx;
                self.viewport.pan_y += sy - *last_sy;
                *last_sx = sx;
                *last_sy = sy;
                // PENTING: Panning TIDAK men-trigger `ui_dirty` (0 byte JSON!) kecuali sedang inline text edit!
                if self.editing_text_id.is_some() {
                    self.ui_dirty = true;
                }
            }
            Interaction::Dragging {
                start_wx,
                start_wy,
                initial_positions,
                excluded_set,
                initial_group_bounds,
                pre_snapshot,
                moved,
            } => {
                let mut dx = wx - *start_wx;
                let mut dy = wy - *start_wy;
                if !*moved && dx.hypot(dy) * self.viewport.zoom < 2.0 {
                    return;
                }
                if !*moved {
                    // Hanya clone snapshot Undo TEPAT SEKALI saat objek benar-benar mulai bergeser!
                    *pre_snapshot = Some(self.scene.clone());
                    *moved = true;
                }

                if shift_key {
                    if dx.abs() >= dy.abs() {
                        dy = 0.0;
                    } else {
                        dx = 0.0;
                    }
                }

                let candidate = Rect::new(
                    initial_group_bounds.x + dx,
                    initial_group_bounds.y + dy,
                    initial_group_bounds.width,
                    initial_group_bounds.height,
                );
                let threshold = 6.0 / self.viewport.zoom.max(0.1);

                // Simpan generasi SpatialGrid sementara agar tidak rebuild 10.000 node di tengah drag!
                let (snap_dx, snap_dy, guides) = compute_smart_snap_local(
                    &mut self.spatial_grid,
                    &mut self.scene,
                    &candidate,
                    excluded_set,
                    threshold,
                );

                let final_dx = (dx + snap_dx).round();
                let final_dy = (dy + snap_dy).round();
                self.active_guides = guides;

                for &(id, ix, iy) in initial_positions.iter() {
                    if let Some(idx) = self.scene.index_of(id) {
                        self.scene.nodes_arena[idx].x = ix + final_dx;
                        self.scene.nodes_arena[idx].y = iy + final_dy;
                    }
                }
                self.scene.bump_generation();
                // Pertahankan `built_generation` SpatialGrid selama drag berlangsung (objek diam tidak berubah!)
                self.ui_dirty = true;
            }
            Interaction::Resizing {
                handle,
                initial_group_bounds,
                initial_rects,
                pre_snapshot,
                moved,
            } => {
                if !*moved {
                    *pre_snapshot = Some(self.scene.clone());
                    *moved = true;
                }
                let mut left = initial_group_bounds.x;
                let mut top = initial_group_bounds.y;
                let mut right = initial_group_bounds.right();
                let mut bottom = initial_group_bounds.bottom();

                match handle {
                    ResizeHandle::NW => {
                        left = wx.min(right - 4.0);
                        top = wy.min(bottom - 4.0);
                    }
                    ResizeHandle::N => top = wy.min(bottom - 4.0),
                    ResizeHandle::NE => {
                        right = wx.max(left + 4.0);
                        top = wy.min(bottom - 4.0);
                    }
                    ResizeHandle::E => right = wx.max(left + 4.0),
                    ResizeHandle::SE => {
                        right = wx.max(left + 4.0);
                        bottom = wy.max(top + 4.0);
                    }
                    ResizeHandle::S => bottom = wy.max(top + 4.0),
                    ResizeHandle::SW => {
                        left = wx.min(right - 4.0);
                        bottom = wy.max(top + 4.0);
                    }
                    ResizeHandle::W => left = wx.min(right - 4.0),
                }

                let new_w = (right - left).max(4.0);
                let mut new_h = (bottom - top).max(4.0);

                if shift_key && initial_group_bounds.height > 0.1 {
                    let ratio = initial_group_bounds.width / initial_group_bounds.height;
                    new_h = (new_w / ratio).max(4.0);
                }

                let sx_ratio = new_w / initial_group_bounds.width.max(1.0);
                let sy_ratio = new_h / initial_group_bounds.height.max(1.0);

                for &(id, orig) in initial_rects.iter() {
                    if let Some(idx) = self.scene.index_of(id) {
                        let node = &mut self.scene.nodes_arena[idx];
                        node.x = (left + (orig.x - initial_group_bounds.x) * sx_ratio).round();
                        node.y = (top + (orig.y - initial_group_bounds.y) * sy_ratio).round();
                        node.width = (orig.width * sx_ratio).max(4.0).round();
                        node.height = (orig.height * sy_ratio).max(4.0).round();
                    }
                }
                self.scene.bump_generation();
                self.ui_dirty = true;
            }
            Interaction::Creating {
                node_id,
                start_wx,
                start_wy,
            } => {
                let mut rect = Rect::from_points(*start_wx, *start_wy, wx, wy);
                if shift_key {
                    let side = rect.width.max(rect.height);
                    rect.width = side;
                    rect.height = side;
                }
                if let Some(node) = self.scene.get_mut(*node_id) {
                    if node.kind == NodeKind::Line {
                        node.x = rect.x.round();
                        node.y = (rect.center_y() - 4.0).round();
                        node.width = rect.width.max(8.0).round();
                        node.height = 8.0;
                    } else {
                        node.x = rect.x.round();
                        node.y = rect.y.round();
                        node.width = rect.width.max(2.0).round();
                        node.height = rect.height.max(2.0).round();
                    }
                }
                self.ui_dirty = true;
            }
            Interaction::Marquee {
                start_wx,
                start_wy,
                base_selection,
            } => {
                let rect = Rect::from_points(*start_wx, *start_wy, wx, wy);
                let mut hits = base_selection.clone();
                let base_set: HashSet<NodeId> = hits.iter().copied().collect();
                for id in select_in_marquee(&mut self.spatial_grid, &mut self.scene, &rect) {
                    if !base_set.contains(&id) {
                        hits.push(id);
                    }
                }
                let changed = hits.len() != self.selected_ids.len() || hits != self.selected_ids;
                self.selected_ids = hits;
                self.marquee_rect = Some(rect);
                if changed {
                    self.sync_selected_set();
                }
            }
        }
    }

    pub fn on_pointer_up(&mut self) {
        let prev = std::mem::replace(&mut self.interaction, Interaction::Idle);
        self.active_guides.clear();
        self.marquee_rect = None;

        match prev {
            Interaction::Dragging {
                moved,
                pre_snapshot,
                ..
            } => {
                if moved {
                    if let Some(snap) = pre_snapshot {
                        self.history.push_snapshot(&snap);
                    }
                    // Hanya auto-reparent jika yang digeser <= 32 objek agar batch drag ribuan node instan
                    if self.selected_ids.len() <= 32 {
                        let sel = self.selected_ids.clone();
                        for id in sel {
                            if !self
                                .selected_ids
                                .iter()
                                .any(|&other| other != id && self.scene.is_ancestor(other, id))
                            {
                                self.scene.auto_reparent(id);
                            }
                        }
                        self.mark_layers_tree_dirty();
                    } else {
                        self.scene.bump_generation();
                        self.ui_dirty = true;
                    }
                }
            }
            Interaction::Resizing {
                moved,
                pre_snapshot,
                ..
            } => {
                if moved {
                    if let Some(snap) = pre_snapshot {
                        self.history.push_snapshot(&snap);
                    }
                    self.scene.bump_generation();
                    self.ui_dirty = true;
                }
            }
            Interaction::Creating { node_id, .. } => {
                if let Some(node) = self.scene.get_mut(node_id) {
                    if node.width < 6.0 && node.height < 6.0 {
                        let (dw, dh) = match node.kind {
                            NodeKind::Frame => (375.0, 667.0),
                            NodeKind::Rectangle => (160.0, 110.0),
                            NodeKind::Ellipse => (120.0, 120.0),
                            NodeKind::Line => (180.0, 8.0),
                            NodeKind::Text => (200.0, 32.0),
                            NodeKind::Image => (240.0, 160.0),
                        };
                        node.width = dw;
                        node.height = dh;
                    }
                }
                self.scene.auto_reparent(node_id);
                self.active_tool = Tool::Select;
                self.cursor = "default";
                self.mark_layers_tree_dirty();
            }
            Interaction::Panning { .. } => {
                self.cursor = if self.active_tool == Tool::Hand {
                    "grab"
                } else {
                    "default"
                };
            }
            _ => {}
        }
    }

    pub fn on_double_click(&mut self, sx: f32, sy: f32) {
        let (wx, wy) = self.viewport.screen_to_world(sx, sy);
        if let Some(hit_id) =
            self.spatial_grid
                .hit_test_point(&mut self.scene, wx, wy, self.viewport.zoom)
        {
            if let Some(node) = self.scene.get(hit_id) {
                if node.kind == NodeKind::Text {
                    self.selected_ids = vec![hit_id];
                    self.sync_selected_set();
                    self.editing_text_id = Some(hit_id);
                    self.ui_dirty = true;
                }
            }
        }
    }

    pub fn on_wheel(&mut self, sx: f32, sy: f32, delta_x: f32, delta_y: f32, ctrl_or_meta: bool) {
        if ctrl_or_meta {
            let factor = (-delta_y * 0.0018).exp().clamp(0.75, 1.35);
            self.viewport.zoom_at(sx, sy, factor);
        } else {
            self.viewport.pan_x -= delta_x;
            self.viewport.pan_y -= delta_y;
        }
        // PENTING: Wheel pan/zoom TIDAK men-set `ui_dirty` kecuali inline text editor terbuka!
        if self.editing_text_id.is_some() {
            self.ui_dirty = true;
        }
    }

    pub fn zoom_to_fit(&mut self) {
        if let Some(bounds) = self.scene.content_bounds() {
            let pad = 96.0;
            let avail_w = (self.viewport.screen_width - pad * 2.0).max(120.0);
            let avail_h = (self.viewport.screen_height - pad * 2.0).max(120.0);
            let zx = avail_w / bounds.width.max(1.0);
            let zy = avail_h / bounds.height.max(1.0);
            let zoom = zx.min(zy).clamp(0.08, 2.0);
            self.viewport.zoom = zoom;
            self.viewport.pan_x =
                (self.viewport.screen_width - bounds.width * zoom) * 0.5 - bounds.x * zoom;
            self.viewport.pan_y =
                (self.viewport.screen_height - bounds.height * zoom) * 0.5 - bounds.y * zoom;
            if self.editing_text_id.is_some() {
                self.ui_dirty = true;
            }
        }
    }

    pub fn select_single(&mut self, id: NodeId, additive: bool) {
        if additive {
            if let Some(pos) = self.selected_ids.iter().position(|&x| x == id) {
                self.selected_ids.remove(pos);
            } else {
                self.selected_ids.push(id);
            }
        } else {
            self.selected_ids = vec![id];
        }
        self.editing_text_id = None;
        self.sync_selected_set();
    }

    pub fn delete_selected(&mut self) {
        if self.selected_ids.is_empty() {
            return;
        }
        self.history.push_snapshot(&self.scene);
        let ids = std::mem::take(&mut self.selected_ids);
        for id in ids {
            self.scene.remove_node(id);
        }
        self.editing_text_id = None;
        self.hovered_id = None;
        self.sync_selected_set();
        self.mark_layers_tree_dirty();
    }

    pub fn duplicate_selected(&mut self) {
        if self.selected_ids.is_empty() {
            return;
        }
        self.history.push_snapshot(&self.scene);
        let new_ids = self.scene.duplicate_nodes(&self.selected_ids);
        self.selected_ids = new_ids;
        self.sync_selected_set();
        self.mark_layers_tree_dirty();
    }

    pub fn nudge_selected(&mut self, dx: f32, dy: f32) {
        if self.selected_ids.is_empty() {
            return;
        }
        if self.coalesced_prop_key.as_deref() != Some("nudge") {
            self.history.push_snapshot(&self.scene);
            self.coalesced_prop_key = Some("nudge".into());
        }
        let sel = self.selected_ids.clone();
        for id in sel {
            if !self
                .selected_ids
                .iter()
                .any(|&other| other != id && self.scene.is_ancestor(other, id))
            {
                self.scene.translate_subtree(id, dx, dy);
            }
        }
        self.ui_dirty = true;
    }

    pub fn align_selected(&mut self, mode: &str) {
        if self.selected_ids.is_empty() {
            return;
        }
        let target_bounds = if self.selected_ids.len() == 1 {
            let id = self.selected_ids[0];
            self.scene
                .get(id)
                .and_then(|n| n.parent)
                .and_then(|pid| self.scene.get(pid))
                .map(|p| p.bounds())
        } else {
            self.selection_bounds()
        };

        let Some(tb) = target_bounds else {
            return;
        };

        self.history.push_snapshot(&self.scene);
        self.coalesced_prop_key = None;
        let sel = self.selected_ids.clone();
        for id in sel {
            let Some(node) = self.scene.get(id) else {
                continue;
            };
            let nb = node.bounds();
            let (dx, dy) = match mode {
                "left" => (tb.x - nb.x, 0.0),
                "center_h" => (tb.center_x() - nb.center_x(), 0.0),
                "right" => (tb.right() - nb.right(), 0.0),
                "top" => (0.0, tb.y - nb.y),
                "center_v" => (0.0, tb.center_y() - nb.center_y()),
                "bottom" => (0.0, tb.bottom() - nb.bottom()),
                _ => (0.0, 0.0),
            };
            if dx.abs() > 0.01 || dy.abs() > 0.01 {
                self.scene.translate_subtree(id, dx.round(), dy.round());
            }
        }
        self.ui_dirty = true;
    }

    pub fn toggle_visibility(&mut self, id: NodeId) {
        self.history.push_snapshot(&self.scene);
        self.coalesced_prop_key = None;
        if let Some(n) = self.scene.get_mut(id) {
            n.visible = !n.visible;
            let now_vis = n.visible;
            self.scene.mark_structure_dirty();
            if !now_vis {
                self.selected_ids.retain(|&sid| sid != id);
                self.sync_selected_set();
            }
            self.mark_layers_tree_dirty();
        }
    }

    pub fn toggle_lock(&mut self, id: NodeId) {
        self.history.push_snapshot(&self.scene);
        self.coalesced_prop_key = None;
        if let Some(n) = self.scene.get_mut(id) {
            n.locked = !n.locked;
            self.mark_layers_tree_dirty();
        }
    }

    pub fn toggle_collapse(&mut self, id: NodeId) {
        if !self.collapsed_ids.remove(&id) {
            self.collapsed_ids.insert(id);
        }
        self.mark_layers_tree_dirty();
    }

    pub fn toggle_collapse_all(&mut self) {
        let parents: Vec<NodeId> = self
            .scene
            .nodes_arena
            .iter()
            .filter(|n| !n.children.is_empty())
            .map(|n| n.id)
            .collect();
        let any_expanded = parents.iter().any(|id| !self.collapsed_ids.contains(id));
        if any_expanded {
            for id in parents {
                self.collapsed_ids.insert(id);
            }
        } else {
            self.collapsed_ids.clear();
        }
        self.mark_layers_tree_dirty();
    }

    pub fn rename_node(&mut self, id: NodeId, name: &str) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        self.history.push_snapshot(&self.scene);
        self.coalesced_prop_key = None;
        if let Some(n) = self.scene.get_mut(id) {
            n.name = trimmed.to_string();
            self.mark_layers_tree_dirty();
        }
    }

    pub fn reorder_selected(&mut self, action: &str) {
        if let Some(&id) = self.selected_ids.first() {
            self.history.push_snapshot(&self.scene);
            self.coalesced_prop_key = None;
            self.scene.reorder_node(id, action);
            self.mark_layers_tree_dirty();
        }
    }

    pub fn update_text_content(&mut self, id: NodeId, content: &str, close_editor: bool) {
        if self.coalesced_prop_key.as_deref() != Some("inline_text") {
            self.history.push_snapshot(&self.scene);
            self.coalesced_prop_key = Some("inline_text".into());
        }
        if let Some(node) = self.scene.get_mut(id) {
            if let Some(t) = &mut node.text {
                t.content = content.to_string();
                let lines = content.lines().count().max(1) as f32;
                let min_h = (lines * t.font_size * t.line_height + 6.0).round();
                if node.height < min_h {
                    node.height = min_h;
                }
            }
        }
        if close_editor {
            self.editing_text_id = None;
            self.coalesced_prop_key = None;
            self.ui_dirty = true;
        }
    }

    pub fn update_property(&mut self, key: &str, value: &str) {
        if self.selected_ids.is_empty() {
            return;
        }
        // Coalesce snapshot untuk perubahan slider kontinu pada properti yang sama!
        if self.coalesced_prop_key.as_deref() != Some(key) {
            self.history.push_snapshot(&self.scene);
            self.coalesced_prop_key = Some(key.to_string());
        }
        let sel = self.selected_ids.clone();

        for id in sel {
            match key {
                "x" => {
                    if let Ok(new_x) = value.parse::<f32>() {
                        if let Some(n) = self.scene.get(id) {
                            let dx = new_x - n.x;
                            self.scene.translate_subtree(id, dx, 0.0);
                        }
                    }
                }
                "y" => {
                    if let Ok(new_y) = value.parse::<f32>() {
                        if let Some(n) = self.scene.get(id) {
                            let dy = new_y - n.y;
                            self.scene.translate_subtree(id, 0.0, dy);
                        }
                    }
                }
                _ => {
                    let Some(n) = self.scene.get_mut(id) else {
                        continue;
                    };
                    match key {
                        "width" => {
                            if let Ok(v) = value.parse::<f32>() {
                                n.width = v.max(2.0);
                            }
                        }
                        "height" => {
                            if let Ok(v) = value.parse::<f32>() {
                                n.height = v.max(2.0);
                            }
                        }
                        "rotation" => {
                            if let Ok(v) = value.parse::<f32>() {
                                n.rotation = v.clamp(-360.0, 360.0);
                            }
                        }
                        "corner_radius" => {
                            if let Ok(v) = value.parse::<f32>() {
                                n.corner_radius = v.max(0.0);
                            }
                        }
                        "opacity" => {
                            if let Ok(v) = value.parse::<f32>() {
                                n.opacity = v.clamp(0.0, 1.0);
                            }
                        }
                        "fill_enabled" => n.fill.enabled = value == "true",
                        "fill_color" => {
                            if let Some(c) = Color::from_hex(value) {
                                n.fill.color.r = c.r;
                                n.fill.color.g = c.g;
                                n.fill.color.b = c.b;
                            }
                        }
                        "fill_alpha" => {
                            if let Ok(v) = value.parse::<f32>() {
                                n.fill.color.a = v.clamp(0.0, 1.0);
                            }
                        }
                        "stroke_enabled" => n.stroke.enabled = value == "true",
                        "stroke_color" => {
                            if let Some(c) = Color::from_hex(value) {
                                n.stroke.color.r = c.r;
                                n.stroke.color.g = c.g;
                                n.stroke.color.b = c.b;
                            }
                        }
                        "stroke_width" => {
                            if let Ok(v) = value.parse::<f32>() {
                                n.stroke.width = v.clamp(0.0, 64.0);
                            }
                        }
                        "shadow_enabled" => n.shadow.enabled = value == "true",
                        "shadow_blur" => {
                            if let Ok(v) = value.parse::<f32>() {
                                n.shadow.blur = v.clamp(0.0, 128.0);
                            }
                        }
                        "shadow_y" => {
                            if let Ok(v) = value.parse::<f32>() {
                                n.shadow.offset_y = v.clamp(-100.0, 100.0);
                            }
                        }
                        "font_size" => {
                            if let (Some(t), Ok(v)) = (&mut n.text, value.parse::<f32>()) {
                                t.font_size = v.clamp(6.0, 240.0);
                            }
                        }
                        "font_weight" => {
                            if let (Some(t), Ok(v)) = (&mut n.text, value.parse::<u16>()) {
                                t.font_weight = v.clamp(100, 900);
                            }
                        }
                        "text_align" => {
                            if let Some(t) = &mut n.text {
                                t.align = match value {
                                    "center" => TextAlign::Center,
                                    "right" => TextAlign::Right,
                                    _ => TextAlign::Left,
                                };
                            }
                        }
                        "text_content" => {
                            if let Some(t) = &mut n.text {
                                t.content = value.to_string();
                            }
                        }
                        "image_src" => {
                            if value.trim().is_empty() {
                                n.image_src = None;
                            } else {
                                n.image_src = Some(value.to_string());
                                n.fill.enabled = true;
                            }
                        }
                        "link_to" => {
                            let v = value.trim();
                            if v.is_empty() || v == "0" || v.eq_ignore_ascii_case("none") {
                                n.link_to = None;
                            } else if let Ok(tid) = v.parse::<u64>() {
                                if tid != n.id {
                                    n.link_to = Some(tid);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        self.ui_dirty = true;
    }

    /// Menambahkan node Gambar baru ke kanvas (dari File Picker, Drag & Drop, atau Paste Clipboard).
    pub fn insert_image(
        &mut self,
        name: &str,
        src: String,
        natural_w: f32,
        natural_h: f32,
        screen_pos: Option<(f32, f32)>,
    ) -> NodeId {
        self.history.push_snapshot(&self.scene);
        self.coalesced_prop_key = None;

        // Skala otomatis proporsional jika gambar terlalu besar (maks 440px sisi terpanjang)
        let nw = natural_w.max(16.0);
        let nh = natural_h.max(16.0);
        let max_side = 440.0f32;
        let scale = (max_side / nw.max(nh)).min(1.0);
        let w = (nw * scale).round().max(24.0);
        let h = (nh * scale).round().max(24.0);

        let (center_wx, center_wy) = match screen_pos {
            Some((sx, sy)) => self.viewport.screen_to_world(sx, sy),
            None => self.viewport.screen_to_world(
                self.viewport.screen_width * 0.5,
                self.viewport.screen_height * 0.5,
            ),
        };
        let x = (center_wx - w * 0.5).round();
        let y = (center_wy - h * 0.5).round();

        let id = self.scene.alloc_id();
        let parent = self.scene.find_frame_at(center_wx, center_wy, None);
        let mut node = Node::new_shape(id, NodeKind::Image, x, y, w, h);
        let clean_name = name.trim();
        if !clean_name.is_empty() {
            node.name = clean_name.to_string();
        }
        node.image_src = Some(src);
        self.scene.insert_node(node, parent);

        self.selected_ids = vec![id];
        self.active_tool = Tool::Select;
        self.cursor = "default";
        self.sync_selected_set();
        self.mark_layers_tree_dirty();
        id
    }

    /// Mengembalikan daftar seluruh top-level Frame (termasuk warna fill & dimensi untuk Device Preview).
    pub fn get_frames_list_json(&self) -> String {
        let mut out = String::from("[");
        let mut first = true;
        for &rid in &self.scene.root_order {
            if let Some(n) = self.scene.get(rid) {
                if n.visible && n.kind == NodeKind::Frame {
                    if !first {
                        out.push(',');
                    }
                    first = false;
                    let _ = write!(
                        out,
                        r#"{{"id":{},"w":{:.0},"h":{:.0},"fill_hex":"{}","name":"#,
                        n.id,
                        n.width,
                        n.height,
                        n.fill.color.to_hex()
                    );
                    write_escaped_str(&mut out, &n.name);
                    out.push('}');
                }
            }
        }
        out.push(']');
        out
    }

    /// Mengembalikan koordinat layar (screen px) untuk menggambar panah navigasi Prototype.
    pub fn get_prototype_links_json(&self) -> String {
        let mut out = String::from("[");
        let mut first = true;
        for n in &self.scene.nodes_arena {
            if !n.visible {
                continue;
            }
            let Some(target_id) = n.link_to else {
                continue;
            };
            let Some(target) = self.scene.get(target_id) else {
                continue;
            };
            if !target.visible {
                continue;
            }

            let sb = n.bounds();
            let tb = target.bounds();
            // Pilih tepi kiri/kanan terdekat agar panah melengkung rapi seperti Figma
            let (wx1, wy1, wx2, wy2) = if tb.center_x() >= sb.center_x() {
                (sb.right(), sb.center_y(), tb.x, tb.center_y())
            } else {
                (sb.x, sb.center_y(), tb.right(), tb.center_y())
            };

            let (x1, y1) = self.viewport.world_to_screen(wx1, wy1);
            let (x2, y2) = self.viewport.world_to_screen(wx2, wy2);
            let is_sel = self.selected_set.contains(&n.id) || self.selected_set.contains(&target_id);

            if !first {
                out.push(',');
            }
            first = false;
            let _ = write!(
                out,
                r#"{{"source_id":{},"target_id":{},"x1":{:.1},"y1":{:.1},"x2":{:.1},"y2":{:.1},"selected":{}}}"#,
                n.id, target_id, x1, y1, x2, y2, is_sel
            );
        }
        out.push(']');
        out
    }

    /// Mengecek apakah titik layar `(sx, sy)` mengenai elemen yang memiliki `link_to` (saat mode Play Demo).
    pub fn hit_test_link_at(&mut self, sx: f32, sy: f32) -> Option<NodeId> {
        let (wx, wy) = self.viewport.screen_to_world(sx, sy);
        let hit_id = self
            .spatial_grid
            .hit_test_point(&mut self.scene, wx, wy, self.viewport.zoom)?;

        let mut cur = Some(hit_id);
        while let Some(cid) = cur {
            let Some(node) = self.scene.get(cid) else {
                break;
            };
            if let Some(target) = node.link_to {
                if self.scene.contains(target) {
                    return Some(target);
                }
            }
            cur = node.parent;
        }
        None
    }

    /// Mengembalikan kotak hotspot (screen px) untuk elemen yang bisa diklik di dalam `frame_id`.
    /// Otomatis menyaring kotak teks/anak yang berada sepenuhnya di dalam kotak tombol lain agar tidak dobel!
    pub fn get_frame_hotspots_json(&self, frame_id: NodeId) -> String {
        let mut rects: Vec<(NodeId, Rect)> = Vec::new();
        for n in &self.scene.nodes_arena {
            if !n.visible || n.link_to.is_none() {
                continue;
            }
            if n.id == frame_id || self.scene.is_ancestor(frame_id, n.id) {
                rects.push((n.id, n.bounds()));
            }
        }

        let mut out = String::from("[");
        let mut first = true;
        for (i, &(id, b)) in rects.iter().enumerate() {
            let contained_in_larger = rects.iter().enumerate().any(|(j, &(_, other))| {
                i != j
                    && other.x <= b.x + 1.0
                    && other.y <= b.y + 1.0
                    && other.right() >= b.right() - 1.0
                    && other.bottom() >= b.bottom() - 1.0
                    && (other.width * other.height) > (b.width * b.height)
            });
            if contained_in_larger {
                continue;
            }
            let (sx, sy) = self.viewport.world_to_screen(b.x, b.y);
            let sw = b.width * self.viewport.zoom;
            let sh = b.height * self.viewport.zoom;
            if !first {
                out.push(',');
            }
            first = false;
            let _ = write!(
                out,
                r#"{{"id":{},"x":{:.1},"y":{:.1},"w":{:.1},"h":{:.1}}}"#,
                id, sx, sy, sw, sh
            );
        }
        out.push(']');
        out
    }

    /// Menghitung `(pan_x, pan_y, zoom)` ideal untuk memusatkan `node_id` di layar (untuk Play Demo / Device Frame!).
    /// Jika `pad < 0.0`, memakai mode top-aligned width-fit (ideal untuk layar HP/Laptop saat frame setara lebar layar).
    pub fn get_focus_viewport_json(&self, node_id: NodeId, pad: f32) -> String {
        let Some(n) = self.scene.get(node_id) else {
            return format!(
                r#"{{"pan_x":{:.2},"pan_y":{:.2},"zoom":{:.4}}}"#,
                self.viewport.pan_x, self.viewport.pan_y, self.viewport.zoom
            );
        };
        if pad < 0.0 {
            // Mode Device Phone/Tablet: isi lebar layar penuh (top-aligned), cocok untuk app mobile!
            let top_safe = (-pad).min(48.0);
            let avail_w = self.viewport.screen_width.max(60.0);
            let avail_h = (self.viewport.screen_height - top_safe).max(60.0);
            let zx = avail_w / n.width.max(1.0);
            let zy = avail_h / n.height.max(1.0);
            // Jika proporsi artboard portrait (mirip layar HP), isi penuh lebar layar; jika kartu lebar, tetap fit
            let zoom = if n.height >= n.width {
                zx.clamp(0.08, 4.0)
            } else {
                zx.min(zy).clamp(0.08, 4.0)
            };
            let pan_x = (self.viewport.screen_width - n.width * zoom) * 0.5 - n.x * zoom;
            let pan_y = if n.height >= n.width {
                top_safe - n.y * zoom
            } else {
                top_safe + (avail_h - n.height * zoom) * 0.5 - n.y * zoom
            };
            return format!(
                r#"{{"pan_x":{:.2},"pan_y":{:.2},"zoom":{:.4}}}"#,
                pan_x, pan_y, zoom
            );
        }

        let safe_pad = pad.max(0.0);
        let avail_w = (self.viewport.screen_width - safe_pad * 2.0).max(60.0);
        let avail_h = (self.viewport.screen_height - safe_pad * 2.0).max(60.0);
        let zx = avail_w / n.width.max(1.0);
        let zy = avail_h / n.height.max(1.0);
        let zoom = zx.min(zy).clamp(0.08, 4.0);
        let pan_x = (self.viewport.screen_width - n.width * zoom) * 0.5 - n.x * zoom;
        let pan_y = (self.viewport.screen_height - n.height * zoom) * 0.5 - n.y * zoom;
        format!(
            r#"{{"pan_x":{:.2},"pan_y":{:.2},"zoom":{:.4}}}"#,
            pan_x, pan_y, zoom
        )
    }

    pub fn set_viewport(&mut self, pan_x: f32, pan_y: f32, zoom: f32) {
        self.viewport.pan_x = pan_x;
        self.viewport.pan_y = pan_y;
        self.viewport.zoom = zoom.clamp(0.08, 24.0);
    }

    pub fn set_present_frame(&mut self, frame_id: Option<NodeId>) {
        if self.present_frame_id != frame_id {
            self.present_frame_id = frame_id;
            self.scene.bump_generation();
        }
    }

    pub fn undo(&mut self) -> bool {
        let changed = self.history.undo(&mut self.scene);
        if changed {
            self.scene.mark_structure_dirty();
            self.selected_ids.retain(|&id| self.scene.contains(id));
            self.editing_text_id = None;
            self.sync_selected_set();
            self.mark_layers_tree_dirty();
        }
        changed
    }

    pub fn redo(&mut self) -> bool {
        let changed = self.history.redo(&mut self.scene);
        if changed {
            self.scene.mark_structure_dirty();
            self.selected_ids.retain(|&id| self.scene.contains(id));
            self.editing_text_id = None;
            self.sync_selected_set();
            self.mark_layers_tree_dirty();
        }
        changed
    }

    pub fn spawn_stress_test(&mut self, count: usize) {
        self.history.push_snapshot(&self.scene);
        self.coalesced_prop_key = None;
        self.scene.spawn_stress_test(count);
        self.mark_layers_tree_dirty();
    }

    pub fn clear_canvas(&mut self) {
        self.history.push_snapshot(&self.scene);
        self.coalesced_prop_key = None;
        self.scene = Scene::new(self.scene.name.clone());
        self.selected_ids.clear();
        self.editing_text_id = None;
        self.sync_selected_set();
        self.mark_layers_tree_dirty();
    }

    pub fn reset_demo(&mut self) {
        self.history.push_snapshot(&self.scene);
        self.coalesced_prop_key = None;
        self.scene = Scene::with_demo_template();
        self.selected_ids.clear();
        self.editing_text_id = None;
        self.zoom_to_fit();
        self.sync_selected_set();
        self.mark_layers_tree_dirty();
    }

    pub fn export_svg(&self) -> String {
        export_svg(&self.scene)
    }

    pub fn export_json(&self) -> Result<String, String> {
        export_json(&self.scene)
    }

    pub fn import_json(&mut self, raw: &str) -> Result<(), String> {
        let loaded = import_json(raw)?;
        self.history.push_snapshot(&self.scene);
        self.scene = loaded;
        self.selected_ids.clear();
        self.editing_text_id = None;
        self.zoom_to_fit();
        self.sync_selected_set();
        self.mark_layers_tree_dirty();
        Ok(())
    }

    /// Menjalankan kode deklaratif UI DSL (`mode`: `"append"` atau `"replace"`).
    /// Mengembalikan JSON hasil eksekusi: `{"ok":true,"created_ids":[...],"total_nodes":...}` atau error baris.
    pub fn run_dsl_json(&mut self, code: &str, mode_str: &str, coalesce_live: bool) -> String {
        let mode = if mode_str.eq_ignore_ascii_case("replace") {
            DslApplyMode::Replace
        } else {
            DslApplyMode::Append
        };

        // Parse & validasi terlebih dahulu di atas clone ringan atau langsung setelah snapshot
        let pre_snap = self.scene.clone();
        match execute_dsl(&mut self.scene, code, mode) {
            Ok(root_ids) => {
                if coalesce_live {
                    if self.coalesced_prop_key.as_deref() != Some("dsl_live") {
                        self.history.push_snapshot(&pre_snap);
                        self.coalesced_prop_key = Some("dsl_live".into());
                    }
                } else {
                    self.history.push_snapshot(&pre_snap);
                    self.coalesced_prop_key = None;
                }

                if mode == DslApplyMode::Append {
                    self.selected_ids = root_ids.clone();
                    self.zoom_to_fit();
                } else {
                    self.selected_ids.clear();
                    self.hovered_id = None;
                }
                self.editing_text_id = None;
                self.sync_selected_set();
                self.mark_layers_tree_dirty();

                let mut res = String::from(r#"{"ok":true,"created_ids":["#);
                for (i, id) in root_ids.iter().enumerate() {
                    if i > 0 {
                        res.push(',');
                    }
                    let _ = write!(res, "{}", id);
                }
                let _ = write!(res, r#"],"total_nodes":{}}}"#, self.scene.len());
                res
            }
            Err(err_msg) => {
                self.scene = pre_snap;
                let mut res = String::from(r#"{"ok":false,"error":"#);
                write_escaped_str(&mut res, &err_msg);
                res.push('}');
                res
            }
        }
    }

    /// Mengekspor kanvas saat ini (atau hanya layer yang dipilih) menjadi kode DSL bersih!
    pub fn export_dsl(&self, only_selected: bool) -> String {
        if only_selected && !self.selected_ids.is_empty() {
            export_scene_to_dsl(&self.scene, &self.selected_ids)
        } else {
            export_scene_to_dsl(&self.scene, &[])
        }
    }

    /// Menjalankan batch perintah JSON-RPC dari AI Agent dalam satu transaksi Undo atomik!
    pub fn exec_agent_ops_json(&mut self, payload: &str) -> String {
        let parsed = match parse_json_value(payload) {
            Ok(v) => v,
            Err(e) => {
                let mut out = String::from(r#"{"ok":false,"error":"#);
                write_escaped_str(&mut out, &format!("JSON tidak valid: {}", e));
                out.push('}');
                return out;
            }
        };

        let Some(ops) = parsed.get("ops").and_then(|v| v.as_arr()) else {
            return r#"{"ok":false,"error":"Field 'ops' (array) wajib ada"}"#.to_string();
        };

        let pre_snap = self.scene.clone();
        let mut created_ids: Vec<NodeId> = Vec::new();

        for (idx, item) in ops.iter().enumerate() {
            let op_name = item.get("op").and_then(|v| v.as_str()).unwrap_or("");
            match op_name {
                "dsl" => {
                    let code = item.get("code").and_then(|v| v.as_str()).unwrap_or("");
                    let mode = match item.get("mode").and_then(|v| v.as_str()) {
                        Some("replace") => DslApplyMode::Replace,
                        _ => DslApplyMode::Append,
                    };
                    match execute_dsl(&mut self.scene, code, mode) {
                        Ok(ids) => created_ids.extend(ids),
                        Err(e) => {
                            self.scene = pre_snap;
                            let mut out = String::from(r#"{"ok":false,"error":"#);
                            write_escaped_str(&mut out, &format!("Op #{idx} (dsl): {e}"));
                            out.push('}');
                            return out;
                        }
                    }
                }
                "update" => {
                    if let Some(id) = item.get("id").and_then(|v| v.as_u64()) {
                        if let Some(props) = item.get("props").and_then(|v| v.as_obj()) {
                            let prev_sel = self.selected_ids.clone();
                            self.selected_ids = vec![id];
                            for (k, v) in props {
                                let val_str = v.to_prop_string();
                                self.apply_single_prop_no_history(id, k, &val_str);
                            }
                            self.selected_ids = prev_sel;
                        }
                    }
                }
                "rename" => {
                    if let (Some(id), Some(name)) = (
                        item.get("id").and_then(|v| v.as_u64()),
                        item.get("name").and_then(|v| v.as_str()),
                    ) {
                        if let Some(n) = self.scene.get_mut(id) {
                            n.name = name.trim().to_string();
                        }
                    }
                }
                "delete" => {
                    if let Some(arr) = item.get("ids").and_then(|v| v.as_arr()) {
                        for v in arr {
                            if let Some(id) = v.as_u64() {
                                self.scene.remove_node(id);
                                self.selected_ids.retain(|&s| s != id);
                            }
                        }
                    }
                }
                "select" => {
                    if let Some(arr) = item.get("ids").and_then(|v| v.as_arr()) {
                        self.selected_ids = arr.iter().filter_map(|v| v.as_u64()).collect();
                    }
                }
                "clear" => {
                    self.scene = Scene::new(self.scene.name.clone());
                    self.selected_ids.clear();
                }
                "zoom_to_fit" => {
                    self.zoom_to_fit();
                }
                other => {
                    self.scene = pre_snap;
                    let mut out = String::from(r#"{"ok":false,"error":"#);
                    write_escaped_str(&mut out, &format!("Op #{idx} tidak dikenal: '{other}'"));
                    out.push('}');
                    return out;
                }
            }
        }

        self.history.push_snapshot(&pre_snap);
        self.coalesced_prop_key = None;
        self.editing_text_id = None;
        self.sync_selected_set();
        self.mark_layers_tree_dirty();

        let mut res = String::from(r#"{"ok":true,"created_ids":["#);
        for (i, id) in created_ids.iter().enumerate() {
            if i > 0 {
                res.push(',');
            }
            let _ = write!(res, "{}", id);
        }
        let _ = write!(res, r#"],"total_nodes":{}}}"#, self.scene.len());
        res
    }

    fn apply_single_prop_no_history(&mut self, id: NodeId, key: &str, value: &str) {
        match key {
            "x" => {
                if let (Ok(new_x), Some(n)) = (value.parse::<f32>(), self.scene.get(id)) {
                    let dx = new_x - n.x;
                    self.scene.translate_subtree(id, dx, 0.0);
                }
            }
            "y" => {
                if let (Ok(new_y), Some(n)) = (value.parse::<f32>(), self.scene.get(id)) {
                    let dy = new_y - n.y;
                    self.scene.translate_subtree(id, 0.0, dy);
                }
            }
            _ => {
                let Some(n) = self.scene.get_mut(id) else {
                    return;
                };
                match key {
                    "width" | "w" => {
                        if let Ok(v) = value.parse::<f32>() {
                            n.width = v.max(2.0);
                        }
                    }
                    "height" | "h" => {
                        if let Ok(v) = value.parse::<f32>() {
                            n.height = v.max(2.0);
                        }
                    }
                    "rotation" => {
                        if let Ok(v) = value.parse::<f32>() {
                            n.rotation = v.clamp(-360.0, 360.0);
                        }
                    }
                    "corner_radius" | "radius" => {
                        if let Ok(v) = value.parse::<f32>() {
                            n.corner_radius = v.max(0.0);
                        }
                    }
                    "opacity" => {
                        if let Ok(v) = value.parse::<f32>() {
                            n.opacity = v.clamp(0.0, 1.0);
                        }
                    }
                    "fill_color" | "fill" => {
                        if let Some(c) = Color::from_hex(value) {
                            n.fill.enabled = true;
                            n.fill.color.r = c.r;
                            n.fill.color.g = c.g;
                            n.fill.color.b = c.b;
                        }
                    }
                    "stroke_color" | "stroke" => {
                        if let Some(c) = Color::from_hex(value) {
                            n.stroke.enabled = true;
                            n.stroke.color = c;
                        }
                    }
                    "stroke_width" => {
                        if let Ok(v) = value.parse::<f32>() {
                            n.stroke.width = v.max(0.0);
                            n.stroke.enabled = v > 0.0;
                        }
                    }
                    "text_content" | "text" => {
                        if let Some(t) = &mut n.text {
                            t.content = value.to_string();
                        }
                    }
                    "font_size" => {
                        if let (Some(t), Ok(v)) = (&mut n.text, value.parse::<f32>()) {
                            t.font_size = v.clamp(6.0, 240.0);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    pub fn build_scene_gpu_commands(&mut self) -> Vec<RenderCommand> {
        build_scene_commands(&mut self.scene, self.editing_text_id, self.present_frame_id)
    }

    pub fn build_overlay_gpu_commands(&self) -> Vec<ShapeDrawCmd> {
        if self.present_frame_id.is_some() {
            return Vec::new();
        }
        build_overlay_commands(
            &self.scene,
            &self.viewport,
            &self.selected_ids,
            self.hovered_id,
            self.marquee_rect,
            &self.active_guides,
        )
    }

    fn ensure_layer_rows_cache(&mut self) {
        if !self.layer_tree_dirty {
            return;
        }
        self.layer_rows_cache.clear();
        self.layer_rows_cache.reserve(self.scene.len());
        let roots = self.scene.root_order.clone();
        self.collect_flat_rows(&roots, 0);
        self.layer_tree_dirty = false;
    }

    fn collect_flat_rows(&mut self, ids: &[NodeId], depth: usize) {
        for &id in ids.iter().rev() {
            if let Some(node) = self.scene.get(id) {
                self.layer_rows_cache.push(LayerFlatRow { id, depth });
                if !node.children.is_empty() && !self.collapsed_ids.contains(&id) {
                    let children = node.children.clone();
                    self.collect_flat_rows(&children, depth + 1);
                }
            }
        }
    }

    /// Mengembalikan jumlah baris di panel Layer tanpa serialisasi JSON.
    pub fn layer_row_count(&mut self) -> usize {
        self.ensure_layer_rows_cache();
        self.layer_rows_cache.len()
    }

    /// Hanya men-serialisasi ~35-50 baris layer pada jendela Virtual Scroll `[start .. start + count]`!
    pub fn get_layers_slice_json(&mut self, start: usize, count: usize) -> String {
        self.ensure_layer_rows_cache();
        let total = self.layer_rows_cache.len();
        if start >= total || count == 0 {
            return "[]".to_string();
        }
        let end = (start + count).min(total);
        let mut slice_items = Vec::with_capacity(end - start);
        for row in &self.layer_rows_cache[start..end] {
            if let Some(node) = self.scene.get(row.id) {
                slice_items.push(LayerItemDto {
                    id: node.id,
                    name: node.name.clone(),
                    kind: node.kind,
                    depth: row.depth,
                    visible: node.visible,
                    locked: node.locked,
                    selected: self.selected_set.contains(&node.id),
                    child_count: node.children.len(),
                    collapsed: self.collapsed_ids.contains(&node.id),
                });
            }
        }
        layers_slice_to_json(&slice_items)
    }

    pub fn take_ui_meta_json(&mut self) -> String {
        self.ui_dirty = false;
        self.ensure_layer_rows_cache();

        let primary_selected = self
            .selected_ids
            .first()
            .and_then(|&id| self.scene.get(id))
            .cloned();

        let editing_text = self.editing_text_id.and_then(|id| {
            let n = self.scene.get(id)?;
            let t = n.text.as_ref()?;
            let (sx, sy) = self.viewport.world_to_screen(n.x, n.y);
            Some(EditingTextDto {
                id,
                screen_x: sx,
                screen_y: sy,
                screen_w: (n.width * self.viewport.zoom).max(120.0),
                screen_h: (n.height * self.viewport.zoom).max(32.0),
                font_size_px: t.font_size * self.viewport.zoom,
                font_weight: t.font_weight,
                line_height: t.line_height,
                color_hex: n.fill.color.to_hex(),
                align: t.align,
                content: t.content.clone(),
            })
        });

        let meta = UiMetaSnapshot {
            project_name: self.scene.name.clone(),
            active_tool: self.active_tool,
            zoom: self.viewport.zoom,
            pan_x: self.viewport.pan_x,
            pan_y: self.viewport.pan_y,
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            total_nodes: self.scene.len(),
            layer_count: self.layer_rows_cache.len(),
            layers_version: self.layers_version,
            selected_count: self.selected_ids.len(),
            primary_selected,
            editing_text,
        };
        ui_meta_to_json(&meta)
    }
}
