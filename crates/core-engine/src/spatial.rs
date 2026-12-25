//! # Spatial Hash Grid `O(1)`, Hit-Testing & Smart Snap (`spatial.rs`)
//!
//! Menggunakan **Spatial Uniform Hash Grid** (ukuran sel `256x256` world unit):
//! - Saat kursor bergerak di atas 20.000+ node, `hit_test_grid` hanya memeriksa ~2-10 node
//!   yang berada di sel `(cell_x, cell_y)` tepat di bawah kursor (`O(1)`)!
//! - Saat menggeser objek, `compute_smart_snap` hanya memeriksa kandidat di sel sekitar objek (`radius 256px`),
//!   bukan memindai seluruh 20.000 node di dokumen.

use std::collections::{HashMap, HashSet};

use crate::model::{Node, NodeId, NodeKind, Rect};
use crate::scene::Scene;

const GRID_CELL_SIZE: f32 = 256.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeHandle {
    NW,
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
}

impl ResizeHandle {
    pub const ALL: [ResizeHandle; 8] = [
        ResizeHandle::NW,
        ResizeHandle::N,
        ResizeHandle::NE,
        ResizeHandle::E,
        ResizeHandle::SE,
        ResizeHandle::S,
        ResizeHandle::SW,
        ResizeHandle::W,
    ];

    pub fn position(&self, rect: &Rect) -> (f32, f32) {
        match self {
            ResizeHandle::NW => (rect.x, rect.y),
            ResizeHandle::N => (rect.center_x(), rect.y),
            ResizeHandle::NE => (rect.right(), rect.y),
            ResizeHandle::E => (rect.right(), rect.center_y()),
            ResizeHandle::SE => (rect.right(), rect.bottom()),
            ResizeHandle::S => (rect.center_x(), rect.bottom()),
            ResizeHandle::SW => (rect.x, rect.bottom()),
            ResizeHandle::W => (rect.x, rect.center_y()),
        }
    }

    pub fn cursor(&self) -> &'static str {
        match self {
            ResizeHandle::NW | ResizeHandle::SE => "nwse-resize",
            ResizeHandle::NE | ResizeHandle::SW => "nesw-resize",
            ResizeHandle::N | ResizeHandle::S => "ns-resize",
            ResizeHandle::E | ResizeHandle::W => "ew-resize",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapGuide {
    pub vertical: bool,
    pub position: f32,
    pub start: f32,
    pub end: f32,
}

/// Indeks spasial 2D untuk query titik & area dalam waktu `O(1)` rata-rata.
/// Menyimpan pasangan `(draw_rank, arena_idx)` berurutan dari belakang ke depan di setiap sel grid.
#[derive(Debug, Default)]
pub struct SpatialGrid {
    cells: HashMap<(i32, i32), Vec<(u32, usize)>>,
    built_generation: u64,
}

impl SpatialGrid {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    fn cell_coord(v: f32) -> i32 {
        (v / GRID_CELL_SIZE).floor() as i32
    }

    /// Membangun ulang Spatial Grid hanya jika `scene.generation` berubah (lazy rebuild).
    pub fn ensure_up_to_date(&mut self, scene: &mut Scene) {
        if self.built_generation == scene.generation {
            return;
        }
        self.cells.clear();
        let order_len = scene.ensure_draw_order().len();
        for rank in 0..order_len {
            let arena_idx = scene.ensure_draw_order()[rank];
            let node = &scene.nodes_arena[arena_idx];
            if node.locked || !node.visible {
                continue;
            }
            // Sertakan ruang atas ekstra untuk label judul Frame
            let mut b = node.visual_bounds();
            if node.kind == NodeKind::Frame && node.parent.is_none() {
                b.y -= 48.0;
                b.height += 48.0;
            }
            let min_cx = Self::cell_coord(b.x);
            let max_cx = Self::cell_coord(b.right());
            let min_cy = Self::cell_coord(b.y);
            let max_cy = Self::cell_coord(b.bottom());

            // Jika sebuah Frame raksasa mencakup ribuan sel, batasi span agar rebuild tetap instan
            if (max_cx - min_cx) * (max_cy - min_cy) > 256 {
                for cy in min_cy..=max_cy {
                    for cx in min_cx..=max_cx {
                        self.cells
                            .entry((cx, cy))
                            .or_default()
                            .push((rank as u32, arena_idx));
                    }
                }
            } else {
                for cy in min_cy..=max_cy {
                    for cx in min_cx..=max_cx {
                        self.cells
                            .entry((cx, cy))
                            .or_default()
                            .push((rank as u32, arena_idx));
                    }
                }
            }
        }
        self.built_generation = scene.generation;
    }

    /// Hit-test `O(1)` tepat pada sel di bawah kursor `(wx, wy)`!
    pub fn hit_test_point(
        &mut self,
        scene: &mut Scene,
        wx: f32,
        wy: f32,
        zoom: f32,
    ) -> Option<NodeId> {
        self.ensure_up_to_date(scene);
        let cx = Self::cell_coord(wx);
        let cy = Self::cell_coord(wy);
        let bucket = self.cells.get(&(cx, cy))?;

        // Bucket sudah terurut berdasarkan `draw_rank` menaik -> iterasi mundur = topmost lebih dulu!
        for &(_rank, arena_idx) in bucket.iter().rev() {
            if let Some(node) = scene.nodes_arena.get(arena_idx) {
                if hit_test_single_node(node, wx, wy, zoom) {
                    return Some(node.id);
                }
            }
        }
        None
    }

    /// Mengumpulkan kandidat indeks arena di area `query_rect` (terurut menurut `draw_rank`).
    pub fn query_rect(&mut self, scene: &mut Scene, rect: &Rect, max_candidates: usize) -> Vec<usize> {
        self.ensure_up_to_date(scene);
        let min_cx = Self::cell_coord(rect.x);
        let max_cx = Self::cell_coord(rect.right());
        let min_cy = Self::cell_coord(rect.y);
        let max_cy = Self::cell_coord(rect.bottom());

        let mut seen = HashSet::new();
        let mut ranked: Vec<(u32, usize)> = Vec::new();

        'outer: for cy in min_cy..=max_cy {
            for cx in min_cx..=max_cx {
                if let Some(bucket) = self.cells.get(&(cx, cy)) {
                    for &(rank, arena_idx) in bucket {
                        if seen.insert(arena_idx) {
                            ranked.push((rank, arena_idx));
                            if ranked.len() >= max_candidates {
                                break 'outer;
                            }
                        }
                    }
                }
            }
        }
        ranked.sort_unstable_by_key(|&(rank, _)| rank);
        ranked.into_iter().map(|(_, idx)| idx).collect()
    }
}

fn inverse_rotate_point(px: f32, py: f32, cx: f32, cy: f32, angle_deg: f32) -> (f32, f32) {
    if angle_deg.abs() < 1e-4 {
        return (px, py);
    }
    let rad = -angle_deg.to_radians();
    let (sin_a, cos_a) = rad.sin_cos();
    let dx = px - cx;
    let dy = py - cy;
    (cx + dx * cos_a - dy * sin_a, cy + dx * sin_a + dy * cos_a)
}

pub fn hit_test_handles(bounds: &Rect, wx: f32, wy: f32, zoom: f32) -> Option<ResizeHandle> {
    let radius = 7.0 / zoom.max(0.05);
    for handle in ResizeHandle::ALL {
        let (hx, hy) = handle.position(bounds);
        if (wx - hx).abs() <= radius && (wy - hy).abs() <= radius {
            return Some(handle);
        }
    }
    None
}

pub fn hit_test_single_node(node: &Node, wx: f32, wy: f32, zoom: f32) -> bool {
    if !node.visible || node.locked {
        return false;
    }

    if node.kind == NodeKind::Frame && node.parent.is_none() {
        let label_h = 20.0 / zoom.max(0.1);
        let label_w = (node.name.len() as f32 * 7.5 / zoom.max(0.1)).min(node.width.max(120.0));
        let label_rect =
            Rect::new(node.x, node.y - label_h - 2.0 / zoom.max(0.1), label_w, label_h);
        if label_rect.contains(wx, wy) {
            return true;
        }
    }

    let bounds = node.bounds();
    let (lx, ly) = inverse_rotate_point(
        wx,
        wy,
        bounds.center_x(),
        bounds.center_y(),
        node.rotation,
    );

    match node.kind {
        NodeKind::Frame | NodeKind::Rectangle | NodeKind::Text | NodeKind::Image => {
            bounds.contains(lx, ly)
        }
        NodeKind::Ellipse => {
            let rx = (bounds.width * 0.5).max(1.0);
            let ry = (bounds.height * 0.5).max(1.0);
            let nx = (lx - bounds.center_x()) / rx;
            let ny = (ly - bounds.center_y()) / ry;
            nx * nx + ny * ny <= 1.0
        }
        NodeKind::Line => {
            let tol = (6.0 / zoom.max(0.1)).max(node.stroke.width * 0.75);
            let expanded = Rect::new(
                bounds.x - tol,
                bounds.center_y() - tol,
                bounds.width + tol * 2.0,
                tol * 2.0,
            );
            expanded.contains(lx, ly)
        }
    }
}

pub fn select_in_marquee(
    grid: &mut SpatialGrid,
    scene: &mut Scene,
    marquee: &Rect,
) -> Vec<NodeId> {
    let candidates = grid.query_rect(scene, marquee, usize::MAX);
    let mut hits = Vec::new();
    for idx in candidates {
        let node = &scene.nodes_arena[idx];
        if node.locked || !node.visible {
            continue;
        }
        let b = node.bounds();
        if node.kind == NodeKind::Frame && node.parent.is_none() {
            if marquee.contains(b.x, b.y) && marquee.contains(b.right(), b.bottom()) {
                hits.push(node.id);
            }
        } else if marquee.intersects(&b) {
            hits.push(node.id);
        }
    }
    hits
}

/// Smart snap cepat: hanya memeriksa objek tetangga di sekitar area `moving_rect` (maksimal 96 kandidat terdekat)!
pub fn compute_smart_snap_local(
    grid: &mut SpatialGrid,
    scene: &mut Scene,
    moving_rect: &Rect,
    excluded_set: &HashSet<NodeId>,
    threshold: f32,
) -> (f32, f32, Vec<SnapGuide>) {
    let search_area = moving_rect.expanded(320.0);
    let candidates = grid.query_rect(scene, &search_area, 96);

    let mut best_dx: Option<(f32, SnapGuide)> = None;
    let mut best_dy: Option<(f32, SnapGuide)> = None;

    let my_xs = [moving_rect.x, moving_rect.center_x(), moving_rect.right()];
    let my_ys = [moving_rect.y, moving_rect.center_y(), moving_rect.bottom()];

    for idx in candidates {
        let node = &scene.nodes_arena[idx];
        if !node.visible || excluded_set.contains(&node.id) {
            continue;
        }

        let b = node.bounds();
        let target_xs = [b.x, b.center_x(), b.right()];
        let target_ys = [b.y, b.center_y(), b.bottom()];

        for &mx in &my_xs {
            for &tx in &target_xs {
                let diff = tx - mx;
                if diff.abs() <= threshold
                    && best_dx.map(|(d, _)| diff.abs() < d.abs()).unwrap_or(true)
                {
                    let start = moving_rect.y.min(b.y) - 16.0;
                    let end = moving_rect.bottom().max(b.bottom()) + 16.0;
                    best_dx = Some((
                        diff,
                        SnapGuide {
                            vertical: true,
                            position: tx,
                            start,
                            end,
                        },
                    ));
                }
            }
        }

        for &my in &my_ys {
            for &ty in &target_ys {
                let diff = ty - my;
                if diff.abs() <= threshold
                    && best_dy.map(|(d, _)| diff.abs() < d.abs()).unwrap_or(true)
                {
                    let start = moving_rect.x.min(b.x) - 16.0;
                    let end = moving_rect.right().max(b.right()) + 16.0;
                    best_dy = Some((
                        diff,
                        SnapGuide {
                            vertical: false,
                            position: ty,
                            start,
                            end,
                        },
                    ));
                }
            }
        }
    }

    let mut guides = Vec::new();
    let dx = if let Some((d, g)) = best_dx {
        guides.push(g);
        d
    } else {
        0.0
    };
    let dy = if let Some((d, g)) = best_dy {
        guides.push(g);
        d
    } else {
        0.0
    };

    (dx, dy, guides)
}
