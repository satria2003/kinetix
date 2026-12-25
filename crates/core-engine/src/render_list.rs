//! # Render List & Persistent GPU Packet Builder (`render_list.rs`)
//!
//! Memisahkan geometri dokumen statis (**Scene Commands** dalam World Space, disimpan permanen di VRAM GPU)
//! dari **Overlay Commands** dinamis (seleksi, hover, 8 handle resize, marquee, smart guides).
//! Hasilnya: saat pengguna melakukan Pan, Zoom, atau Hover pada 10.000+ node,
//! Rust dan WebGL2 **tidak perlu membangun atau meng-upload ulang buffer objek sama sekali**!

use crate::model::{NodeId, NodeKind, Rect, TextAlign, Viewport};
use crate::scene::Scene;
use crate::spatial::{ResizeHandle, SnapGuide};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum GpuShapeKind {
    RoundedRect = 0,
    Ellipse = 1,
    Line = 2,
}

#[derive(Debug, Clone)]
pub struct ShapeDrawCmd {
    pub kind: GpuShapeKind,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub rotation_rad: f32,
    pub corner_radius: f32,
    pub fill_rgba: [f32; 4],
    pub stroke_rgba: [f32; 4],
    pub stroke_width: f32,
}

#[derive(Debug, Clone)]
pub struct TextDrawCmd {
    pub node_id: NodeId,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub rotation_rad: f32,
    pub content: String,
    pub font_size: f32,
    pub font_weight: u16,
    pub line_height: f32,
    pub align: TextAlign,
    pub color_rgba: [f32; 4],
    pub is_frame_label: bool,
}

#[derive(Debug, Clone)]
pub struct ImageDrawCmd {
    pub node_id: NodeId,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub rotation_rad: f32,
    pub corner_radius: f32,
    pub opacity: f32,
    pub is_ellipse: bool,
    pub src: String,
}

#[derive(Debug, Clone)]
pub enum RenderCommand {
    Shape(ShapeDrawCmd),
    Shadow {
        kind: GpuShapeKind,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        rotation_rad: f32,
        corner_radius: f32,
        blur: f32,
        color_rgba: [f32; 4],
    },
    Text(TextDrawCmd),
    Image(ImageDrawCmd),
}

/// Membangun daftar perintah gambar seluruh Scene (atau hanya 1 Frame terisolasi saat mode Play Demo).
pub fn build_scene_commands(
    scene: &mut Scene,
    editing_text_id: Option<NodeId>,
    isolated_frame_id: Option<NodeId>,
) -> Vec<RenderCommand> {
    let order_len = scene.ensure_draw_order().len();
    let mut commands = Vec::with_capacity(order_len + 16);

    for rank in 0..order_len {
        let arena_idx = scene.ensure_draw_order()[rank];
        let node = &scene.nodes_arena[arena_idx];
        let id = node.id;

        if let Some(iso_id) = isolated_frame_id {
            if id != iso_id && !scene.is_ancestor(iso_id, id) {
                continue;
            }
        }

        let rot_rad = node.rotation.to_radians();

        if isolated_frame_id.is_none() && node.kind == NodeKind::Frame && node.parent.is_none() {
            commands.push(RenderCommand::Text(TextDrawCmd {
                node_id: id ^ 0x8000_0000_0000_0000,
                x: node.x,
                y: node.y - 20.0,
                width: node.width.max(220.0),
                height: 18.0,
                rotation_rad: 0.0,
                content: node.name.clone(),
                font_size: 12.0,
                font_weight: 600,
                line_height: 1.2,
                align: TextAlign::Left,
                color_rgba: [0.62, 0.66, 0.73, 0.92],
                is_frame_label: true,
            }));
        }

        match node.kind {
            NodeKind::Frame | NodeKind::Rectangle | NodeKind::Ellipse | NodeKind::Line => {
                let gpu_kind = match node.kind {
                    NodeKind::Frame | NodeKind::Rectangle => GpuShapeKind::RoundedRect,
                    NodeKind::Ellipse => GpuShapeKind::Ellipse,
                    NodeKind::Line => GpuShapeKind::Line,
                    NodeKind::Text | NodeKind::Image => unreachable!(),
                };

                if node.shadow.enabled && node.shadow.color.a > 0.001 && node.kind != NodeKind::Line
                {
                    commands.push(RenderCommand::Shadow {
                        kind: gpu_kind,
                        x: node.x + node.shadow.offset_x,
                        y: node.y + node.shadow.offset_y,
                        width: node.width,
                        height: node.height,
                        rotation_rad: rot_rad,
                        corner_radius: node.corner_radius,
                        blur: node.shadow.blur.max(1.0),
                        color_rgba: node.shadow.color.to_gl_rgba(node.opacity),
                    });
                }

                let has_image_fill = node.fill.enabled
                    && node.kind != NodeKind::Line
                    && node.image_src.as_ref().map(|s| !s.is_empty()).unwrap_or(false);

                let suppress_root_stroke =
                    isolated_frame_id == Some(id) && node.kind == NodeKind::Frame;
                let (stroke_rgba, stroke_width) =
                    if !suppress_root_stroke && node.stroke.enabled && node.stroke.width > 0.0 {
                        (
                            node.stroke.color.to_gl_rgba(node.opacity),
                            node.stroke.width,
                        )
                    } else {
                        ([0.0, 0.0, 0.0, 0.0], 0.0)
                    };

                if has_image_fill {
                    if let Some(src) = &node.image_src {
                        commands.push(RenderCommand::Image(ImageDrawCmd {
                            node_id: id,
                            x: node.x,
                            y: node.y,
                            width: node.width,
                            height: node.height,
                            rotation_rad: rot_rad,
                            corner_radius: node.corner_radius,
                            opacity: (node.opacity * node.fill.color.a).clamp(0.0, 1.0),
                            is_ellipse: node.kind == NodeKind::Ellipse,
                            src: src.clone(),
                        }));
                    }
                    if stroke_width > 0.0 {
                        commands.push(RenderCommand::Shape(ShapeDrawCmd {
                            kind: gpu_kind,
                            x: node.x,
                            y: node.y,
                            width: node.width,
                            height: node.height,
                            rotation_rad: rot_rad,
                            corner_radius: node.corner_radius,
                            fill_rgba: [0.0, 0.0, 0.0, 0.0],
                            stroke_rgba,
                            stroke_width,
                        }));
                    }
                } else {
                    let fill_rgba = if node.fill.enabled && node.kind != NodeKind::Line {
                        node.fill.color.to_gl_rgba(node.opacity)
                    } else {
                        [0.0, 0.0, 0.0, 0.0]
                    };

                    commands.push(RenderCommand::Shape(ShapeDrawCmd {
                        kind: gpu_kind,
                        x: node.x,
                        y: node.y,
                        width: node.width,
                        height: node.height,
                        rotation_rad: rot_rad,
                        corner_radius: node.corner_radius,
                        fill_rgba,
                        stroke_rgba,
                        stroke_width,
                    }));
                }
            }
            NodeKind::Image => {
                if node.shadow.enabled && node.shadow.color.a > 0.001 {
                    commands.push(RenderCommand::Shadow {
                        kind: GpuShapeKind::RoundedRect,
                        x: node.x + node.shadow.offset_x,
                        y: node.y + node.shadow.offset_y,
                        width: node.width,
                        height: node.height,
                        rotation_rad: rot_rad,
                        corner_radius: node.corner_radius,
                        blur: node.shadow.blur.max(1.0),
                        color_rgba: node.shadow.color.to_gl_rgba(node.opacity),
                    });
                }
                if let Some(src) = &node.image_src {
                    commands.push(RenderCommand::Image(ImageDrawCmd {
                        node_id: id,
                        x: node.x,
                        y: node.y,
                        width: node.width,
                        height: node.height,
                        rotation_rad: rot_rad,
                        corner_radius: node.corner_radius,
                        opacity: node.opacity,
                        is_ellipse: false,
                        src: src.clone(),
                    }));
                }
                if node.stroke.enabled && node.stroke.width > 0.0 {
                    commands.push(RenderCommand::Shape(ShapeDrawCmd {
                        kind: GpuShapeKind::RoundedRect,
                        x: node.x,
                        y: node.y,
                        width: node.width,
                        height: node.height,
                        rotation_rad: rot_rad,
                        corner_radius: node.corner_radius,
                        fill_rgba: [0.0, 0.0, 0.0, 0.0],
                        stroke_rgba: node.stroke.color.to_gl_rgba(node.opacity),
                        stroke_width: node.stroke.width,
                    }));
                }
            }
            NodeKind::Text => {
                if Some(id) == editing_text_id {
                    continue;
                }
                if let Some(t) = &node.text {
                    commands.push(RenderCommand::Text(TextDrawCmd {
                        node_id: id,
                        x: node.x,
                        y: node.y,
                        width: node.width.max(16.0),
                        height: node.height.max(t.font_size * 1.3),
                        rotation_rad: rot_rad,
                        content: t.content.clone(),
                        font_size: t.font_size,
                        font_weight: t.font_weight,
                        line_height: t.line_height,
                        align: t.align,
                        color_rgba: if node.fill.enabled {
                            node.fill.color.to_gl_rgba(node.opacity)
                        } else {
                            [1.0, 1.0, 1.0, node.opacity]
                        },
                        is_frame_label: false,
                    }));
                }
            }
        }
    }

    commands
}

/// Membangun daftar overlay dinamis yang sangat ringan (~1-25 quad: hover, seleksi, 8 handle, marquee, smart guides).
pub fn build_overlay_commands(
    scene: &Scene,
    viewport: &Viewport,
    selected_ids: &[NodeId],
    hovered_id: Option<NodeId>,
    marquee: Option<Rect>,
    guides: &[SnapGuide],
) -> Vec<ShapeDrawCmd> {
    let mut overlays = Vec::with_capacity(24);
    let px = 1.0 / viewport.zoom.max(0.05);

    // 1. Hover outline
    if let Some(hid) = hovered_id {
        if !selected_ids.contains(&hid) {
            if let Some(hn) = scene.get(hid) {
                overlays.push(ShapeDrawCmd {
                    kind: GpuShapeKind::RoundedRect,
                    x: hn.x,
                    y: hn.y,
                    width: hn.width,
                    height: hn.height,
                    rotation_rad: hn.rotation.to_radians(),
                    corner_radius: 0.0,
                    fill_rgba: [0.0, 0.0, 0.0, 0.0],
                    stroke_rgba: [0.05, 0.60, 1.0, 0.65],
                    stroke_width: 1.25 * px,
                });
            }
        }
    }

    // 2. Selection outline & 8 resize handles (batasi outline individu maksimal 64 jika user memilih ribuan node sekaligus!)
    if !selected_ids.is_empty() {
        let mut group_bounds: Option<Rect> = None;
        let draw_individual = selected_ids.len() <= 64;

        for &sid in selected_ids {
            if let Some(sn) = scene.get(sid) {
                if draw_individual {
                    overlays.push(ShapeDrawCmd {
                        kind: GpuShapeKind::RoundedRect,
                        x: sn.x,
                        y: sn.y,
                        width: sn.width,
                        height: sn.height,
                        rotation_rad: sn.rotation.to_radians(),
                        corner_radius: 0.0,
                        fill_rgba: [0.0, 0.0, 0.0, 0.0],
                        stroke_rgba: [0.05, 0.60, 1.0, 1.0],
                        stroke_width: 1.6 * px,
                    });
                }
                let b = sn.bounds();
                group_bounds = Some(match group_bounds {
                    Some(acc) => acc.union(&b),
                    None => b,
                });
            }
        }

        if let Some(gb) = group_bounds {
            if selected_ids.len() > 1 {
                overlays.push(ShapeDrawCmd {
                    kind: GpuShapeKind::RoundedRect,
                    x: gb.x,
                    y: gb.y,
                    width: gb.width,
                    height: gb.height,
                    rotation_rad: 0.0,
                    corner_radius: 0.0,
                    fill_rgba: [0.0, 0.0, 0.0, 0.0],
                    stroke_rgba: [0.05, 0.60, 1.0, 0.9],
                    stroke_width: 1.4 * px,
                });
            }

            let handle_size = 8.0 * px;
            for h in ResizeHandle::ALL {
                let (hx, hy) = h.position(&gb);
                overlays.push(ShapeDrawCmd {
                    kind: GpuShapeKind::RoundedRect,
                    x: hx - handle_size * 0.5,
                    y: hy - handle_size * 0.5,
                    width: handle_size,
                    height: handle_size,
                    rotation_rad: 0.0,
                    corner_radius: 1.5 * px,
                    fill_rgba: [1.0, 1.0, 1.0, 1.0],
                    stroke_rgba: [0.05, 0.60, 1.0, 1.0],
                    stroke_width: 1.6 * px,
                });
            }
        }
    }

    // 3. Smart Snap Guides
    for g in guides {
        let thickness = 1.4 * px;
        if g.vertical {
            overlays.push(ShapeDrawCmd {
                kind: GpuShapeKind::RoundedRect,
                x: g.position - thickness * 0.5,
                y: g.start,
                width: thickness,
                height: (g.end - g.start).max(thickness),
                rotation_rad: 0.0,
                corner_radius: 0.0,
                fill_rgba: [0.96, 0.25, 0.58, 0.95],
                stroke_rgba: [0.0, 0.0, 0.0, 0.0],
                stroke_width: 0.0,
            });
        } else {
            overlays.push(ShapeDrawCmd {
                kind: GpuShapeKind::RoundedRect,
                x: g.start,
                y: g.position - thickness * 0.5,
                width: (g.end - g.start).max(thickness),
                height: thickness,
                rotation_rad: 0.0,
                corner_radius: 0.0,
                fill_rgba: [0.96, 0.25, 0.58, 0.95],
                stroke_rgba: [0.0, 0.0, 0.0, 0.0],
                stroke_width: 0.0,
            });
        }
    }

    // 4. Marquee Drag-Selection
    if let Some(m) = marquee {
        overlays.push(ShapeDrawCmd {
            kind: GpuShapeKind::RoundedRect,
            x: m.x,
            y: m.y,
            width: m.width.max(px),
            height: m.height.max(px),
            rotation_rad: 0.0,
            corner_radius: 0.0,
            fill_rgba: [0.05, 0.60, 1.0, 0.12],
            stroke_rgba: [0.05, 0.60, 1.0, 0.9],
            stroke_width: 1.2 * px,
        });
    }

    overlays
}
