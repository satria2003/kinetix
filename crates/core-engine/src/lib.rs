//! # Core Design Engine (`core-engine`)
//!
//! Crate ini 100% Pure Rust — tidak bergantung pada DOM, WebGL, maupun JavaScript.
//! Seluruh struktur data, algoritma geometri, seleksi, perataan (alignment),
//! riwayat Undo/Redo, hingga ekspor SVG/JSON diuji langsung lewat `cargo test`.

pub mod dsl;
pub mod editor;
pub mod export;
pub mod history;
pub mod json;
pub mod model;
pub mod render_list;
pub mod scene;
pub mod spatial;

#[cfg(test)]
mod tests {
    use super::editor::EditorState;
    use super::model::{Color, NodeKind, Tool};

    #[test]
    fn test_color_hex_roundtrip() {
        let c = Color::from_hex("#0D99FF").expect("valid hex");
        assert_eq!((c.r, c.g, c.b), (13, 153, 255));
        assert_eq!(c.to_hex(), "#0D99FF");
    }

    #[test]
    fn test_create_drag_undo_redo_and_svg_export() {
        let mut editor = EditorState::new();
        editor.clear_canvas();
        assert_eq!(editor.scene.len(), 0);

        editor.set_tool(Tool::Frame);
        editor.viewport.pan_x = 0.0;
        editor.viewport.pan_y = 0.0;
        editor.viewport.zoom = 1.0;

        editor.on_pointer_down(100.0, 100.0, 0, false, false);
        editor.on_pointer_move(500.0, 400.0, false);
        editor.on_pointer_up();

        assert_eq!(editor.scene.len(), 1);
        let frame_id = editor.selected_ids[0];
        assert_eq!(editor.scene.get(frame_id).unwrap().kind, NodeKind::Frame);
        assert_eq!(editor.scene.get(frame_id).unwrap().width, 400.0);

        editor.set_tool(Tool::Rectangle);
        editor.on_pointer_down(150.0, 150.0, 0, false, false);
        editor.on_pointer_move(250.0, 220.0, false);
        editor.on_pointer_up();

        let rect_id = editor.selected_ids[0];
        assert_eq!(editor.scene.get(rect_id).unwrap().parent, Some(frame_id));
        assert!(editor
            .scene
            .get(frame_id)
            .unwrap()
            .children
            .contains(&rect_id));

        editor.select_single(frame_id, false);
        editor.on_pointer_down(120.0, 120.0, 0, false, false);
        editor.on_pointer_move(170.0, 140.0, false);
        editor.on_pointer_up();

        assert_eq!(editor.scene.get(frame_id).unwrap().x, 150.0);
        assert_eq!(editor.scene.get(rect_id).unwrap().x, 200.0);

        assert!(editor.undo());
        assert_eq!(editor.scene.get(frame_id).unwrap().x, 100.0);
        assert_eq!(editor.scene.get(rect_id).unwrap().x, 150.0);

        assert!(editor.redo());
        assert_eq!(editor.scene.get(frame_id).unwrap().x, 150.0);

        let svg = editor.export_svg();
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("<rect "));
    }
}
