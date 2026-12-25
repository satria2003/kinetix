//! # SVG & JSON Exporter Murni di Rust (`export.rs`)

use std::fmt::Write;

use crate::model::{NodeKind, Rect, TextAlign};
use crate::scene::Scene;

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn export_svg(scene: &Scene) -> String {
    let order = scene.draw_order_ids();
    let mut acc: Option<Rect> = None;
    for &id in &order {
        if let Some(n) = scene.get(id) {
            let b = n.bounds();
            acc = Some(match acc {
                Some(prev) => prev.union(&b),
                None => b,
            });
        }
    }
    let bounds = acc
        .map(|b| b.expanded(32.0))
        .unwrap_or_else(|| Rect::new(0.0, 0.0, 800.0, 600.0));

    let mut svg = String::with_capacity(4096);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{:.1} {:.1} {:.1} {:.1}" width="{:.0}" height="{:.0}">"#,
        bounds.x,
        bounds.y,
        bounds.width.max(1.0),
        bounds.height.max(1.0),
        bounds.width.max(1.0),
        bounds.height.max(1.0)
    );

    let mut has_defs = false;
    for &id in &order {
        if let Some(n) = scene.get(id) {
            if n.shadow.enabled {
                if !has_defs {
                    let _ = writeln!(svg, "  <defs>");
                    has_defs = true;
                }
                let _ = writeln!(
                    svg,
                    r#"    <filter id="shadow-{id}" x="-30%" y="-30%" width="160%" height="160%">
      <feDropShadow dx="{:.1}" dy="{:.1}" stdDeviation="{:.1}" flood-color="{}" flood-opacity="{:.3}" />
    </filter>"#,
                    n.shadow.offset_x,
                    n.shadow.offset_y,
                    (n.shadow.blur * 0.5).max(0.5),
                    n.shadow.color.to_hex(),
                    n.shadow.color.a
                );
            }
        }
    }
    if has_defs {
        let _ = writeln!(svg, "  </defs>");
    }

    for &id in &order {
        let Some(n) = scene.get(id) else {
            continue;
        };

        let fill_attr = if n.fill.enabled {
            format!(
                r#"fill="{}" fill-opacity="{:.3}""#,
                n.fill.color.to_hex(),
                n.fill.color.a
            )
        } else {
            r#"fill="none""#.to_string()
        };

        let stroke_attr = if n.stroke.enabled && n.stroke.width > 0.0 {
            format!(
                r#"stroke="{}" stroke-opacity="{:.3}" stroke-width="{:.2}""#,
                n.stroke.color.to_hex(),
                n.stroke.color.a,
                n.stroke.width
            )
        } else {
            String::new()
        };

        let filter_attr = if n.shadow.enabled {
            format!(r#"filter="url(#shadow-{id})""#)
        } else {
            String::new()
        };

        let transform_attr = if n.rotation.abs() > 1e-3 {
            let cx = n.x + n.width * 0.5;
            let cy = n.y + n.height * 0.5;
            format!(r#"transform="rotate({:.2} {:.2} {:.2})""#, n.rotation, cx, cy)
        } else {
            String::new()
        };

        match n.kind {
            NodeKind::Frame | NodeKind::Rectangle => {
                let r = n.corner_radius.min(n.width * 0.5).min(n.height * 0.5);
                if n.fill.enabled && n.image_src.as_ref().map(|s| !s.is_empty()).unwrap_or(false) {
                    if let Some(src) = &n.image_src {
                        let _ = writeln!(
                            svg,
                            r#"  <image x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" href="{}" preserveAspectRatio="xMidYMid slice" opacity="{:.3}" {} {} />"#,
                            n.x, n.y, n.width, n.height, escape_xml(src), n.opacity * n.fill.color.a, filter_attr, transform_attr
                        );
                    }
                    if n.stroke.enabled && n.stroke.width > 0.0 {
                        let _ = writeln!(
                            svg,
                            r#"  <rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{:.2}" fill="none" opacity="{:.3}" {} {} />"#,
                            n.x, n.y, n.width, n.height, r, n.opacity, stroke_attr, transform_attr
                        );
                    }
                } else {
                    let _ = writeln!(
                        svg,
                        r#"  <rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{:.2}" opacity="{:.3}" {} {} {} {} />"#,
                        n.x, n.y, n.width, n.height, r, n.opacity, fill_attr, stroke_attr, filter_attr, transform_attr
                    );
                }
            }
            NodeKind::Ellipse => {
                let rx = n.width * 0.5;
                let ry = n.height * 0.5;
                if n.fill.enabled && n.image_src.as_ref().map(|s| !s.is_empty()).unwrap_or(false) {
                    if let Some(src) = &n.image_src {
                        let _ = writeln!(
                            svg,
                            r#"  <clipPath id="clip-{id}"><ellipse cx="{:.2}" cy="{:.2}" rx="{:.2}" ry="{:.2}" /></clipPath>"#,
                            n.x + rx, n.y + ry, rx, ry
                        );
                        let _ = writeln!(
                            svg,
                            r#"  <image x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" href="{}" preserveAspectRatio="xMidYMid slice" clip-path="url(#clip-{id})" opacity="{:.3}" {} {} />"#,
                            n.x, n.y, n.width, n.height, escape_xml(src), n.opacity * n.fill.color.a, filter_attr, transform_attr
                        );
                    }
                    if n.stroke.enabled && n.stroke.width > 0.0 {
                        let _ = writeln!(
                            svg,
                            r#"  <ellipse cx="{:.2}" cy="{:.2}" rx="{:.2}" ry="{:.2}" fill="none" opacity="{:.3}" {} {} />"#,
                            n.x + rx, n.y + ry, rx, ry, n.opacity, stroke_attr, transform_attr
                        );
                    }
                } else {
                    let _ = writeln!(
                        svg,
                        r#"  <ellipse cx="{:.2}" cy="{:.2}" rx="{:.2}" ry="{:.2}" opacity="{:.3}" {} {} {} {} />"#,
                        n.x + rx,
                        n.y + ry,
                        rx,
                        ry,
                        n.opacity,
                        fill_attr,
                        stroke_attr,
                        filter_attr,
                        transform_attr
                    );
                }
            }
            NodeKind::Line => {
                let cy = n.y + n.height * 0.5;
                let _ = writeln!(
                    svg,
                    r#"  <line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" opacity="{:.3}" {} {} />"#,
                    n.x,
                    cy,
                    n.x + n.width,
                    cy,
                    n.opacity,
                    stroke_attr,
                    transform_attr
                );
            }
            NodeKind::Image => {
                if let Some(src) = &n.image_src {
                    let _ = writeln!(
                        svg,
                        r#"  <image x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" href="{}" preserveAspectRatio="xMidYMid slice" opacity="{:.3}" {} {} />"#,
                        n.x,
                        n.y,
                        n.width,
                        n.height,
                        escape_xml(src),
                        n.opacity,
                        filter_attr,
                        transform_attr
                    );
                }
                if n.stroke.enabled && n.stroke.width > 0.0 {
                    let r = n.corner_radius.min(n.width * 0.5).min(n.height * 0.5);
                    let _ = writeln!(
                        svg,
                        r#"  <rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{:.2}" fill="none" opacity="{:.3}" {} {} />"#,
                        n.x, n.y, n.width, n.height, r, n.opacity, stroke_attr, transform_attr
                    );
                }
            }
            NodeKind::Text => {
                if let Some(t) = &n.text {
                    let (anchor, tx) = match t.align {
                        TextAlign::Left => ("start", n.x),
                        TextAlign::Center => ("middle", n.x + n.width * 0.5),
                        TextAlign::Right => ("end", n.x + n.width),
                    };
                    let color = n.fill.color.to_hex();
                    for (line_idx, line) in t.content.lines().enumerate() {
                        let ty =
                            n.y + t.font_size + (line_idx as f32) * (t.font_size * t.line_height);
                        let _ = writeln!(
                            svg,
                            r#"  <text x="{:.2}" y="{:.2}" font-family="Inter, system-ui, sans-serif" font-size="{:.1}" font-weight="{}" text-anchor="{}" fill="{}" opacity="{:.3}" {}>{}</text>"#,
                            tx,
                            ty,
                            t.font_size,
                            t.font_weight,
                            anchor,
                            color,
                            n.opacity * n.fill.color.a,
                            transform_attr,
                            escape_xml(line)
                        );
                    }
                }
            }
        }
    }

    let _ = writeln!(svg, "</svg>");
    svg
}

pub fn export_json(scene: &Scene) -> Result<String, String> {
    Ok(crate::json::scene_to_json(scene))
}

pub fn import_json(raw: &str) -> Result<Scene, String> {
    crate::json::scene_from_json(raw)
}
