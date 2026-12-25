//! # Scene Graph Berperforma Tinggi (`scene.rs`)
//!
//! Menggunakan **Data-Oriented Storage**:
//! - Seluruh `Node` disimpan berurutan di memori kontigu (`Vec<Node>`) agar ramah CPU L1/L2 Cache,
//!   dipetakan lewat `HashMap<NodeId, usize>` untuk pencarian `O(1)`.
//! - Urutan gambar (`draw_order_cache`) di-cache dan hanya dihitung ulang jika struktur layer berubah.

use std::collections::HashMap;

use crate::model::{
    Color, Node, NodeId, NodeKind, Rect, Stroke, TextAlign, TextData,
};

#[derive(Debug, Clone)]
pub struct Scene {
    pub name: String,
    /// Penyimpanan padat (contiguous memory) ramah cache CPU untuk ribuan hingga puluhan ribu node.
    pub nodes_arena: Vec<Node>,
    /// Pemetaan `O(1)` dari `NodeId` ke indeks di `nodes_arena`.
    id_to_idx: HashMap<NodeId, usize>,
    /// Urutan layer tingkat paling atas (dari belakang ke depan / painter's order).
    pub root_order: Vec<NodeId>,
    pub next_id: NodeId,
    /// Cache indeks `nodes_arena` sesuai urutan gambar (belakang ke depan, hanya yang `visible`).
    draw_order_cache: Vec<usize>,
    draw_order_dirty: bool,
    /// Versi struktur & geometri untuk memberi tahu Spatial Grid dan GPU VBO kapan perlu update.
    pub generation: u64,
}

impl Default for Scene {
    fn default() -> Self {
        Self::with_demo_template()
    }
}

impl Scene {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            nodes_arena: Vec::new(),
            id_to_idx: HashMap::new(),
            root_order: Vec::new(),
            next_id: 1,
            draw_order_cache: Vec::new(),
            draw_order_dirty: true,
            generation: 1,
        }
    }

    pub fn from_parts(name: String, nodes: Vec<Node>, root_order: Vec<NodeId>, next_id: NodeId) -> Self {
        let mut id_to_idx = HashMap::with_capacity(nodes.len());
        for (idx, n) in nodes.iter().enumerate() {
            id_to_idx.insert(n.id, idx);
        }
        Self {
            name,
            nodes_arena: nodes,
            id_to_idx,
            root_order,
            next_id,
            draw_order_cache: Vec::new(),
            draw_order_dirty: true,
            generation: 1,
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.nodes_arena.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.nodes_arena.is_empty()
    }

    #[inline]
    pub fn contains(&self, id: NodeId) -> bool {
        self.id_to_idx.contains_key(&id)
    }

    #[inline]
    pub fn index_of(&self, id: NodeId) -> Option<usize> {
        self.id_to_idx.get(&id).copied()
    }

    #[inline]
    pub fn get(&self, id: NodeId) -> Option<&Node> {
        let idx = *self.id_to_idx.get(&id)?;
        self.nodes_arena.get(idx)
    }

    #[inline]
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.generation = self.generation.wrapping_add(1);
        let idx = *self.id_to_idx.get(&id)?;
        self.nodes_arena.get_mut(idx)
    }

    #[inline]
    pub fn mark_structure_dirty(&mut self) {
        self.draw_order_dirty = true;
        self.generation = self.generation.wrapping_add(1);
    }

    #[inline]
    pub fn bump_generation(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn alloc_id(&mut self) -> NodeId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Menambahkan node baru ke dalam scene (opsional sebagai anak dari sebuah `Frame`).
    pub fn insert_node(&mut self, mut node: Node, parent: Option<NodeId>) -> NodeId {
        let id = node.id;
        if id >= self.next_id {
            self.next_id = id + 1;
        }

        let valid_parent = parent.filter(|&pid| {
            self.get(pid)
                .map(|p| p.kind == NodeKind::Frame)
                .unwrap_or(false)
        });

        node.parent = valid_parent;
        if let Some(&existing_idx) = self.id_to_idx.get(&id) {
            self.nodes_arena[existing_idx] = node;
        } else {
            let idx = self.nodes_arena.len();
            self.nodes_arena.push(node);
            self.id_to_idx.insert(id, idx);
        }

        if let Some(pid) = valid_parent {
            if let Some(p) = self.get_mut(pid) {
                if !p.children.contains(&id) {
                    p.children.push(id);
                }
            }
        } else if !self.root_order.contains(&id) {
            self.root_order.push(id);
        }

        self.mark_structure_dirty();
        id
    }

    /// Menghapus sebuah node beserta seluruh anaknya secara rekursif dalam `O(1)` swap-remove per node.
    pub fn remove_node(&mut self, id: NodeId) {
        let Some(idx) = self.id_to_idx.remove(&id) else {
            return;
        };
        let removed = self.nodes_arena.swap_remove(idx);
        // Jika elemen terakhir dipindah ke `idx`, perbarui indeksnya di HashMap
        if idx < self.nodes_arena.len() {
            let moved_id = self.nodes_arena[idx].id;
            self.id_to_idx.insert(moved_id, idx);
        }

        if let Some(pid) = removed.parent {
            if let Some(parent) = self.get_mut(pid) {
                parent.children.retain(|&cid| cid != id);
            }
        } else {
            self.root_order.retain(|&rid| rid != id);
        }

        for child_id in removed.children {
            self.remove_node(child_id);
        }
        self.mark_structure_dirty();
    }

    /// Menggeser node beserta seluruh anak di dalamnya.
    pub fn translate_subtree(&mut self, id: NodeId, dx: f32, dy: f32) {
        let children = if let Some(node) = self.get_mut(id) {
            node.x += dx;
            node.y += dy;
            if node.children.is_empty() {
                return;
            }
            node.children.clone()
        } else {
            return;
        };

        for cid in children {
            self.translate_subtree(cid, dx, dy);
        }
    }

    /// Mengecek apakah `ancestor` adalah induk dari `node_id`.
    pub fn is_ancestor(&self, ancestor: NodeId, mut node_id: NodeId) -> bool {
        while let Some(parent_id) = self.get(node_id).and_then(|n| n.parent) {
            if parent_id == ancestor {
                return true;
            }
            node_id = parent_id;
        }
        false
    }

    /// Mencari `Frame` terbuka yang melingkupi titik `(wx, wy)`.
    pub fn find_frame_at(&self, wx: f32, wy: f32, exclude: Option<NodeId>) -> Option<NodeId> {
        for &rid in self.root_order.iter().rev() {
            if Some(rid) == exclude {
                continue;
            }
            if let Some(node) = self.get(rid) {
                if node.kind == NodeKind::Frame
                    && node.visible
                    && !node.locked
                    && node.bounds().contains(wx, wy)
                {
                    return Some(rid);
                }
            }
        }
        None
    }

    /// Otomatis memasukkan elemen ke dalam `Frame` jika titik tengahnya berada di dalam `Frame`.
    pub fn auto_reparent(&mut self, id: NodeId) {
        let Some(node) = self.get(id) else {
            return;
        };
        if node.kind == NodeKind::Frame {
            return;
        }
        let cx = node.bounds().center_x();
        let cy = node.bounds().center_y();
        let current_parent = node.parent;
        let target_parent = self.find_frame_at(cx, cy, Some(id));

        if current_parent == target_parent {
            return;
        }

        if let Some(old_pid) = current_parent {
            if let Some(old_p) = self.get_mut(old_pid) {
                old_p.children.retain(|&cid| cid != id);
            }
        } else {
            self.root_order.retain(|&rid| rid != id);
        }

        if let Some(n) = self.get_mut(id) {
            n.parent = target_parent;
        }
        if let Some(new_pid) = target_parent {
            if let Some(new_p) = self.get_mut(new_pid) {
                new_p.children.push(id);
            }
        } else {
            self.root_order.push(id);
        }
        self.mark_structure_dirty();
    }

    /// Menduplikasi daftar node dengan offset `+24px`.
    pub fn duplicate_nodes(&mut self, ids: &[NodeId]) -> Vec<NodeId> {
        let mut new_selection = Vec::new();
        for &id in ids {
            if ids
                .iter()
                .any(|&other| other != id && self.is_ancestor(other, id))
            {
                continue;
            }
            if let Some(cloned_id) = self.clone_subtree(id, None, 24.0, 24.0) {
                new_selection.push(cloned_id);
            }
        }
        new_selection
    }

    fn clone_subtree(
        &mut self,
        source_id: NodeId,
        override_parent: Option<NodeId>,
        dx: f32,
        dy: f32,
    ) -> Option<NodeId> {
        let src = self.get(source_id)?.clone();
        let new_id = self.alloc_id();
        let parent = override_parent.or(src.parent);

        let mut copy = src.clone();
        copy.id = new_id;
        copy.name = if override_parent.is_none() {
            format!("{} Copy", src.name)
        } else {
            src.name.clone()
        };
        copy.x += dx;
        copy.y += dy;
        copy.children.clear();

        self.insert_node(copy, parent);

        for child_id in src.children {
            self.clone_subtree(child_id, Some(new_id), dx, dy);
        }

        Some(new_id)
    }

    pub fn reorder_node(&mut self, id: NodeId, action: &str) {
        let parent = match self.get(id) {
            Some(n) => n.parent,
            None => return,
        };

        let changed = if let Some(pid) = parent {
            let Some(p) = self.get_mut(pid) else {
                return;
            };
            Self::reorder_vec(&mut p.children, id, action)
        } else {
            Self::reorder_vec(&mut self.root_order, id, action)
        };

        if changed {
            self.mark_structure_dirty();
        }
    }

    fn reorder_vec(list: &mut Vec<NodeId>, id: NodeId, action: &str) -> bool {
        let Some(pos) = list.iter().position(|&x| x == id) else {
            return false;
        };
        match action {
            "forward" if pos + 1 < list.len() => {
                list.swap(pos, pos + 1);
                true
            }
            "backward" if pos > 0 => {
                list.swap(pos, pos - 1);
                true
            }
            "front" if pos + 1 < list.len() => {
                list.remove(pos);
                list.push(id);
                true
            }
            "back" if pos > 0 => {
                list.remove(pos);
                list.insert(0, id);
                true
            }
            _ => false,
        }
    }

    /// Memastikan `draw_order_cache` selalu mutakhir dan mengembalikan slice indeks arena tanpa alokasi!
    pub fn ensure_draw_order(&mut self) -> &[usize] {
        if self.draw_order_dirty {
            self.draw_order_cache.clear();
            self.draw_order_cache.reserve(self.nodes_arena.len());
            // Clone root_order sementara hanya jika dirty, atau iterasi indeks
            for i in 0..self.root_order.len() {
                let rid = self.root_order[i];
                self.collect_draw_indices(rid);
            }
            self.draw_order_dirty = false;
        }
        &self.draw_order_cache
    }

    fn collect_draw_indices(&mut self, id: NodeId) {
        let Some(&idx) = self.id_to_idx.get(&id) else {
            return;
        };
        if !self.nodes_arena[idx].visible {
            return;
        }
        self.draw_order_cache.push(idx);
        let child_len = self.nodes_arena[idx].children.len();
        for c in 0..child_len {
            let cid = self.nodes_arena[idx].children[c];
            self.collect_draw_indices(cid);
        }
    }

    /// Versi immutable (misalnya untuk SVG exporter).
    pub fn draw_order_ids(&self) -> Vec<NodeId> {
        let mut out = Vec::with_capacity(self.nodes_arena.len());
        for &rid in &self.root_order {
            self.collect_ids_immut(rid, &mut out);
        }
        out
    }

    fn collect_ids_immut(&self, id: NodeId, out: &mut Vec<NodeId>) {
        let Some(node) = self.get(id) else {
            return;
        };
        if !node.visible {
            return;
        }
        out.push(id);
        for &cid in &node.children {
            self.collect_ids_immut(cid, out);
        }
    }

    pub fn content_bounds(&mut self) -> Option<Rect> {
        self.ensure_draw_order();
        let mut acc: Option<Rect> = None;
        for &idx in &self.draw_order_cache {
            let b = self.nodes_arena[idx].bounds();
            acc = Some(match acc {
                Some(prev) => prev.union(&b),
                None => b,
            });
        }
        acc
    }

    /// Menambahkan ribuan elemen sekaligus secara batch `O(N)` tanpa rebuild berulang!
    pub fn spawn_stress_test(&mut self, count: usize) {
        let existing = self.nodes_arena.len();
        self.nodes_arena.reserve(count);
        self.id_to_idx.reserve(count);
        self.root_order.reserve(count);

        let cols = ((existing + count) as f32).sqrt().ceil().max(25.0) as usize;
        let base_x = 1120.0;
        let base_y = 60.0;
        let palette = [
            Color::rgb(13, 153, 255),
            Color::rgb(139, 92, 246),
            Color::rgb(16, 185, 129),
            Color::rgb(245, 158, 11),
            Color::rgb(236, 72, 153),
            Color::rgb(6, 182, 212),
        ];

        for i in 0..count {
            let idx_global = existing + i;
            let col = idx_global % cols;
            let row = idx_global / cols;
            let x = base_x + (col as f32) * 54.0;
            let y = base_y + (row as f32) * 54.0;
            let id = self.alloc_id();
            let kind = if idx_global % 3 == 0 {
                NodeKind::Ellipse
            } else {
                NodeKind::Rectangle
            };
            let mut node = Node::new_shape(id, kind, x, y, 40.0, 40.0);
            node.name = format!("Node #{}", id);
            node.fill.color = palette[idx_global % palette.len()];
            node.corner_radius = if kind == NodeKind::Rectangle { 10.0 } else { 0.0 };

            let arena_idx = self.nodes_arena.len();
            self.nodes_arena.push(node);
            self.id_to_idx.insert(id, arena_idx);
            self.root_order.push(id);
        }
        self.mark_structure_dirty();
    }

    pub fn with_demo_template() -> Self {
        let mut scene = Self::new("Untitled");

        // 1. Mobile Wireframe / Flat UI Artboard (375 x 720)
        let frame_id = scene.alloc_id();
        let mut mobile = Node::new_shape(frame_id, NodeKind::Frame, 80.0, 60.0, 375.0, 720.0);
        mobile.name = "Mobile — Home".into();
        mobile.fill.color = Color::rgb(255, 255, 255);
        mobile.corner_radius = 0.0;
        mobile.shadow.enabled = false;
        mobile.stroke = Stroke {
            enabled: true,
            color: Color::rgb(224, 224, 224),
            width: 1.0,
        };
        scene.insert_node(mobile, None);

        // Top Bar inside mobile artboard
        let title_id = scene.alloc_id();
        let mut title = Node::new_shape(title_id, NodeKind::Text, 104.0, 96.0, 220.0, 26.0);
        title.name = "Screen Title".into();
        title.fill.color = Color::rgb(23, 23, 23);
        title.text = Some(TextData {
            content: "Ringkasan".into(),
            font_size: 20.0,
            font_weight: 600,
            align: TextAlign::Left,
            line_height: 1.25,
        });
        scene.insert_node(title, Some(frame_id));

        let avatar_id = scene.alloc_id();
        let mut avatar = Node::new_shape(avatar_id, NodeKind::Ellipse, 399.0, 92.0, 32.0, 32.0);
        avatar.name = "Avatar".into();
        avatar.fill.color = Color::rgb(23, 23, 23);
        scene.insert_node(avatar, Some(frame_id));

        let div_id = scene.alloc_id();
        let mut div = Node::new_shape(div_id, NodeKind::Line, 104.0, 140.0, 327.0, 4.0);
        div.name = "Header Divider".into();
        div.stroke = Stroke {
            enabled: true,
            color: Color::rgb(235, 235, 235),
            width: 1.0,
        };
        scene.insert_node(div, Some(frame_id));

        // Flat Summary Block
        let card_id = scene.alloc_id();
        let mut card = Node::new_shape(card_id, NodeKind::Rectangle, 104.0, 164.0, 327.0, 148.0);
        card.name = "Summary Box".into();
        card.fill.color = Color::rgb(247, 247, 247);
        card.corner_radius = 6.0;
        card.stroke = Stroke {
            enabled: true,
            color: Color::rgb(229, 229, 229),
            width: 1.0,
        };
        scene.insert_node(card, Some(frame_id));

        let lbl_id = scene.alloc_id();
        let mut lbl = Node::new_shape(lbl_id, NodeKind::Text, 124.0, 184.0, 180.0, 18.0);
        lbl.name = "Label".into();
        lbl.fill.color = Color::rgb(115, 115, 115);
        lbl.text = Some(TextData {
            content: "Total Saldo".into(),
            font_size: 12.0,
            font_weight: 500,
            align: TextAlign::Left,
            line_height: 1.2,
        });
        scene.insert_node(lbl, Some(frame_id));

        let bal_id = scene.alloc_id();
        let mut bal = Node::new_shape(bal_id, NodeKind::Text, 124.0, 208.0, 260.0, 34.0);
        bal.name = "Amount".into();
        bal.fill.color = Color::rgb(23, 23, 23);
        bal.text = Some(TextData {
            content: "Rp 48.750.000".into(),
            font_size: 26.0,
            font_weight: 600,
            align: TextAlign::Left,
            line_height: 1.2,
        });
        scene.insert_node(bal, Some(frame_id));

        let btn_id = scene.alloc_id();
        let mut btn = Node::new_shape(btn_id, NodeKind::Rectangle, 124.0, 258.0, 118.0, 34.0);
        btn.name = "Primary Button".into();
        btn.fill.color = Color::rgb(23, 23, 23);
        btn.corner_radius = 4.0;
        scene.insert_node(btn, Some(frame_id));

        let btn_txt_id = scene.alloc_id();
        let mut btn_txt = Node::new_shape(btn_txt_id, NodeKind::Text, 124.0, 267.0, 118.0, 18.0);
        btn_txt.name = "Button Label".into();
        btn_txt.fill.color = Color::rgb(255, 255, 255);
        btn_txt.text = Some(TextData {
            content: "Tambah Saldo".into(),
            font_size: 12.0,
            font_weight: 500,
            align: TextAlign::Center,
            line_height: 1.2,
        });
        scene.insert_node(btn_txt, Some(frame_id));

        // Two flat metric cells
        let stat1_id = scene.alloc_id();
        let mut stat1 = Node::new_shape(stat1_id, NodeKind::Rectangle, 104.0, 332.0, 156.0, 88.0);
        stat1.name = "Metric Left".into();
        stat1.fill.color = Color::rgb(255, 255, 255);
        stat1.corner_radius = 6.0;
        stat1.stroke = Stroke {
            enabled: true,
            color: Color::rgb(229, 229, 229),
            width: 1.0,
        };
        scene.insert_node(stat1, Some(frame_id));

        let stat1_t = scene.alloc_id();
        let mut s1t = Node::new_shape(stat1_t, NodeKind::Text, 120.0, 350.0, 124.0, 52.0);
        s1t.name = "Metric Left Text".into();
        s1t.fill.color = Color::rgb(23, 23, 23);
        s1t.text = Some(TextData {
            content: "Masuk\nRp 12,4 Jt".into(),
            font_size: 14.0,
            font_weight: 600,
            align: TextAlign::Left,
            line_height: 1.45,
        });
        scene.insert_node(s1t, Some(frame_id));

        let stat2_id = scene.alloc_id();
        let mut stat2 = Node::new_shape(stat2_id, NodeKind::Rectangle, 275.0, 332.0, 156.0, 88.0);
        stat2.name = "Metric Right".into();
        stat2.fill.color = Color::rgb(255, 255, 255);
        stat2.corner_radius = 6.0;
        stat2.stroke = Stroke {
            enabled: true,
            color: Color::rgb(229, 229, 229),
            width: 1.0,
        };
        scene.insert_node(stat2, Some(frame_id));

        let stat2_t = scene.alloc_id();
        let mut s2t = Node::new_shape(stat2_t, NodeKind::Text, 291.0, 350.0, 124.0, 52.0);
        s2t.name = "Metric Right Text".into();
        s2t.fill.color = Color::rgb(23, 23, 23);
        s2t.text = Some(TextData {
            content: "Keluar\nRp 3,2 Jt".into(),
            font_size: 14.0,
            font_weight: 600,
            align: TextAlign::Left,
            line_height: 1.45,
        });
        scene.insert_node(s2t, Some(frame_id));

        // Flat list section
        let act_title = scene.alloc_id();
        let mut at = Node::new_shape(act_title, NodeKind::Text, 104.0, 448.0, 240.0, 22.0);
        at.name = "Section Heading".into();
        at.fill.color = Color::rgb(23, 23, 23);
        at.text = Some(TextData {
            content: "Aktivitas".into(),
            font_size: 14.0,
            font_weight: 600,
            align: TextAlign::Left,
            line_height: 1.3,
        });
        scene.insert_node(at, Some(frame_id));

        for (idx, label) in [
            ("Cloud Server              -Rp 450.000",),
            ("Dividen Saham           +Rp 1.850.000",),
            ("Domain Tahunan            -Rp 199.000",),
        ]
        .into_iter()
        .enumerate()
        {
            let row_y = 484.0 + idx as f32 * 56.0;
            let row_bg_id = scene.alloc_id();
            let mut row_bg = Node::new_shape(row_bg_id, NodeKind::Rectangle, 104.0, row_y, 327.0, 44.0);
            row_bg.name = format!("Row {}", idx + 1);
            row_bg.fill.color = Color::rgb(250, 250, 250);
            row_bg.corner_radius = 4.0;
            row_bg.stroke = Stroke {
                enabled: true,
                color: Color::rgb(235, 235, 235),
                width: 1.0,
            };
            scene.insert_node(row_bg, Some(frame_id));

            let txt_id = scene.alloc_id();
            let mut txt = Node::new_shape(txt_id, NodeKind::Text, 118.0, row_y + 13.0, 298.0, 20.0);
            txt.name = format!("Row Label {}", idx + 1);
            txt.fill.color = Color::rgb(38, 38, 38);
            txt.text = Some(TextData {
                content: label.0.into(),
                font_size: 12.5,
                font_weight: 500,
                align: TextAlign::Left,
                line_height: 1.2,
            });
            scene.insert_node(txt, Some(frame_id));
        }

        // 2. Second Artboard: Flat Notes / Style Guide
        let comp_frame_id = scene.alloc_id();
        let mut comp_frame =
            Node::new_shape(comp_frame_id, NodeKind::Frame, 520.0, 60.0, 420.0, 260.0);
        comp_frame.name = "Style Guide".into();
        comp_frame.fill.color = Color::rgb(255, 255, 255);
        comp_frame.corner_radius = 0.0;
        comp_frame.shadow.enabled = false;
        comp_frame.stroke = Stroke {
            enabled: true,
            color: Color::rgb(224, 224, 224),
            width: 1.0,
        };
        scene.insert_node(comp_frame, None);

        let comp_h = scene.alloc_id();
        let mut ch = Node::new_shape(comp_h, NodeKind::Text, 548.0, 88.0, 360.0, 26.0);
        ch.name = "Palette Title".into();
        ch.fill.color = Color::rgb(23, 23, 23);
        ch.text = Some(TextData {
            content: "Neutral Palette".into(),
            font_size: 16.0,
            font_weight: 600,
            align: TextAlign::Left,
            line_height: 1.3,
        });
        scene.insert_node(ch, Some(comp_frame_id));

        for (i, col) in [
            Color::rgb(23, 23, 23),
            Color::rgb(82, 82, 82),
            Color::rgb(163, 163, 163),
            Color::rgb(229, 229, 229),
            Color::rgb(13, 153, 255),
        ]
        .into_iter()
        .enumerate()
        {
            let sid = scene.alloc_id();
            let mut sw = Node::new_shape(
                sid,
                NodeKind::Rectangle,
                548.0 + i as f32 * 74.0,
                132.0,
                60.0,
                60.0,
            );
            sw.name = format!("Swatch {}", i + 1);
            sw.fill.color = col;
            sw.corner_radius = 4.0;
            sw.stroke = Stroke {
                enabled: true,
                color: Color::rgb(212, 212, 212),
                width: 1.0,
            };
            scene.insert_node(sw, Some(comp_frame_id));
        }

        let tip_id = scene.alloc_id();
        let mut tip = Node::new_shape(tip_id, NodeKind::Text, 548.0, 216.0, 360.0, 64.0);
        tip.name = "Shortcuts".into();
        tip.fill.color = Color::rgb(115, 115, 115);
        tip.text = Some(TextData {
            content: "V Select   F Frame   R Rect   O Ellipse   T Text\nDouble-click text to edit   |   Space + Drag to pan".into(),
            font_size: 12.0,
            font_weight: 400,
            align: TextAlign::Left,
            line_height: 1.55,
        });
        scene.insert_node(tip, Some(comp_frame_id));

        let back_btn_id = scene.alloc_id();
        let mut back_btn = Node::new_shape(back_btn_id, NodeKind::Rectangle, 818.0, 84.0, 94.0, 28.0);
        back_btn.name = "Back Button".into();
        back_btn.fill.color = Color::rgb(23, 23, 23);
        back_btn.corner_radius = 4.0;
        back_btn.link_to = Some(frame_id);
        scene.insert_node(back_btn, Some(comp_frame_id));

        let back_txt_id = scene.alloc_id();
        let mut back_txt = Node::new_shape(back_txt_id, NodeKind::Text, 818.0, 90.0, 94.0, 16.0);
        back_txt.name = "Back Label".into();
        back_txt.fill.color = Color::rgb(255, 255, 255);
        back_txt.text = Some(TextData {
            content: "<- Home".into(),
            font_size: 11.5,
            font_weight: 500,
            align: TextAlign::Center,
            line_height: 1.2,
        });
        back_txt.link_to = Some(frame_id);
        scene.insert_node(back_txt, Some(comp_frame_id));

        // Hubungkan contoh interaksi Prototype: klik "Tambah Saldo" -> ke "Style Guide"
        if let Some(b) = scene.get_mut(btn_id) {
            b.link_to = Some(comp_frame_id);
        }
        if let Some(bt) = scene.get_mut(btn_txt_id) {
            bt.link_to = Some(comp_frame_id);
        }

        scene
    }
}
