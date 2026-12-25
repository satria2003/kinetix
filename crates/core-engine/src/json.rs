//! # Serializer & Parser JSON Murni di Rust (`json.rs`)
//!
//! Ditulis 100% dengan standard library Rust (`std`) tanpa proc-macro eksternal:
//! 1. Waktu kompilasi super cepat (< 2 detik).
//! 2. Tidak membutuhkan linker C++ Windows (`link.exe` / Visual Studio Build Tools 7 GB) saat kompilasi ke WASM.
//! 3. Sangat bagus untuk belajar cara kerja parser rekursif (*Recursive Descent Parser*) di Rust!

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::editor::{EditingTextDto, LayerItemDto, UiMetaSnapshot};
use crate::model::{
    Color, Node, NodeId, NodeKind, Paint, Shadow, Stroke, TextAlign, TextData, Tool,
};
use crate::scene::Scene;

/// Menulis string JSON yang aman (dengan escaping karakter khusus).
pub fn write_escaped_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn tool_as_str(t: Tool) -> &'static str {
    match t {
        Tool::Select => "select",
        Tool::Hand => "hand",
        Tool::Frame => "frame",
        Tool::Rectangle => "rectangle",
        Tool::Ellipse => "ellipse",
        Tool::Line => "line",
        Tool::Text => "text",
    }
}

pub fn kind_as_str(k: NodeKind) -> &'static str {
    match k {
        NodeKind::Frame => "frame",
        NodeKind::Rectangle => "rectangle",
        NodeKind::Ellipse => "ellipse",
        NodeKind::Line => "line",
        NodeKind::Text => "text",
        NodeKind::Image => "image",
    }
}

fn kind_from_str(s: &str) -> NodeKind {
    match s {
        "frame" => NodeKind::Frame,
        "ellipse" => NodeKind::Ellipse,
        "line" => NodeKind::Line,
        "text" => NodeKind::Text,
        "image" => NodeKind::Image,
        _ => NodeKind::Rectangle,
    }
}

fn align_as_str(a: TextAlign) -> &'static str {
    match a {
        TextAlign::Left => "left",
        TextAlign::Center => "center",
        TextAlign::Right => "right",
    }
}

fn align_from_str(s: &str) -> TextAlign {
    match s {
        "center" => TextAlign::Center,
        "right" => TextAlign::Right,
        _ => TextAlign::Left,
    }
}

fn write_color_json(out: &mut String, c: &Color) {
    let _ = write!(
        out,
        r#"{{"r":{},"g":{},"b":{},"a":{:.4},"hex":"{}"}}"#,
        c.r,
        c.g,
        c.b,
        c.a,
        c.to_hex()
    );
}

pub fn write_node_json(out: &mut String, n: &Node) {
    out.push_str(r#"{"id":"#);
    let _ = write!(out, "{}", n.id);
    out.push_str(r#","name":"#);
    write_escaped_str(out, &n.name);
    let _ = write!(out, r#","kind":"{}""#, kind_as_str(n.kind));

    out.push_str(r#","parent":"#);
    match n.parent {
        Some(pid) => {
            let _ = write!(out, "{}", pid);
        }
        None => out.push_str("null"),
    }

    out.push_str(r#","children":["#);
    for (i, cid) in n.children.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{}", cid);
    }
    out.push(']');

    let _ = write!(
        out,
        r#","x":{:.2},"y":{:.2},"width":{:.2},"height":{:.2},"rotation":{:.2},"corner_radius":{:.2},"opacity":{:.4},"visible":{},"locked":{}"#,
        n.x,
        n.y,
        n.width,
        n.height,
        n.rotation,
        n.corner_radius,
        n.opacity,
        n.visible,
        n.locked
    );

    out.push_str(r#","fill":{"enabled":"#);
    let _ = write!(out, r#"{},"color":"#, n.fill.enabled);
    write_color_json(out, &n.fill.color);
    out.push('}');

    out.push_str(r#","stroke":{"enabled":"#);
    let _ = write!(out, r#"{},"width":{:.2},"color":"#, n.stroke.enabled, n.stroke.width);
    write_color_json(out, &n.stroke.color);
    out.push('}');

    out.push_str(r#","shadow":{"enabled":"#);
    let _ = write!(
        out,
        r#"{},"offset_x":{:.2},"offset_y":{:.2},"blur":{:.2},"color":"#,
        n.shadow.enabled, n.shadow.offset_x, n.shadow.offset_y, n.shadow.blur
    );
    write_color_json(out, &n.shadow.color);
    out.push('}');

    out.push_str(r#","text":"#);
    if let Some(t) = &n.text {
        out.push_str(r#"{"content":"#);
        write_escaped_str(out, &t.content);
        let _ = write!(
            out,
            r#","font_size":{:.2},"font_weight":{},"align":"{}","line_height":{:.2}}}"#,
            t.font_size,
            t.font_weight,
            align_as_str(t.align),
            t.line_height
        );
    } else {
        out.push_str("null");
    }

    out.push_str(r#","image_src":"#);
    match &n.image_src {
        Some(src) => write_escaped_str(out, src),
        None => out.push_str("null"),
    }

    out.push_str(r#","link_to":"#);
    match n.link_to {
        Some(tid) => {
            let _ = write!(out, "{}", tid);
        }
        None => out.push_str("null"),
    }

    out.push('}');
}

fn write_layer_item_json(out: &mut String, item: &LayerItemDto) {
    out.push_str(r#"{"id":"#);
    let _ = write!(out, "{}", item.id);
    out.push_str(r#","name":"#);
    write_escaped_str(out, &item.name);
    let _ = write!(
        out,
        r#","kind":"{}","depth":{},"visible":{},"locked":{},"selected":{},"child_count":{},"collapsed":{}}}"#,
        kind_as_str(item.kind),
        item.depth,
        item.visible,
        item.locked,
        item.selected,
        item.child_count,
        item.collapsed
    );
}

fn write_editing_text_json(out: &mut String, e: &EditingTextDto) {
    out.push_str(r#"{"id":"#);
    let _ = write!(
        out,
        r#"{},"screen_x":{:.2},"screen_y":{:.2},"screen_w":{:.2},"screen_h":{:.2},"font_size_px":{:.2},"font_weight":{},"line_height":{:.2},"color_hex":"{}","align":"{}","content":"#,
        e.id,
        e.screen_x,
        e.screen_y,
        e.screen_w,
        e.screen_h,
        e.font_size_px,
        e.font_weight,
        e.line_height,
        e.color_hex,
        align_as_str(e.align)
    );
    write_escaped_str(out, &e.content);
    out.push('}');
}

/// Mengubah slice pendek `LayerItemDto` (~40 baris Virtual Scroll) menjadi JSON array.
pub fn layers_slice_to_json(items: &[LayerItemDto]) -> String {
    let mut out = String::with_capacity(items.len() * 96 + 4);
    out.push('[');
    for (i, layer) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_layer_item_json(&mut out, layer);
    }
    out.push(']');
    out
}

/// Mengubah `UiMetaSnapshot` ringan (~350 byte!) menjadi string JSON untuk Svelte 5.
pub fn ui_meta_to_json(snap: &UiMetaSnapshot) -> String {
    let mut out = String::with_capacity(512);
    out.push_str(r#"{"project_name":"#);
    write_escaped_str(&mut out, &snap.project_name);
    let _ = write!(
        out,
        r#","active_tool":"{}","zoom":{:.4},"pan_x":{:.2},"pan_y":{:.2},"can_undo":{},"can_redo":{},"total_nodes":{},"layer_count":{},"layers_version":{},"selected_count":{}"#,
        tool_as_str(snap.active_tool),
        snap.zoom,
        snap.pan_x,
        snap.pan_y,
        snap.can_undo,
        snap.can_redo,
        snap.total_nodes,
        snap.layer_count,
        snap.layers_version,
        snap.selected_count
    );

    out.push_str(r#","primary_selected":"#);
    match &snap.primary_selected {
        Some(node) => write_node_json(&mut out, node),
        None => out.push_str("null"),
    }

    out.push_str(r#","editing_text":"#);
    match &snap.editing_text {
        Some(et) => write_editing_text_json(&mut out, et),
        None => out.push_str("null"),
    }

    out.push('}');
    out
}

/// Mengekspor seluruh dokumen `Scene` menjadi JSON.
pub fn scene_to_json(scene: &Scene) -> String {
    let mut out = String::with_capacity(scene.len() * 256 + 128);
    out.push_str("{\n  \"name\": ");
    write_escaped_str(&mut out, &scene.name);
    let _ = write!(out, ",\n  \"next_id\": {},\n  \"root_order\": [", scene.next_id);
    for (i, rid) in scene.root_order.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "{}", rid);
    }
    out.push_str("],\n  \"nodes\": [\n");
    for (i, node) in scene.nodes_arena.iter().enumerate() {
        if i > 0 {
            out.push_str(",\n");
        }
        out.push_str("    ");
        write_node_json(&mut out, node);
    }
    out.push_str("\n  ]\n}\n");
    out
}

// ============================================================================
// Recursive Descent JSON Parser (untuk membuka/import file proyek `.json`)
// ============================================================================

#[derive(Debug, Clone)]
pub enum JsonVal {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(BTreeMap<String, JsonVal>),
}

impl JsonVal {
    pub fn get(&self, key: &str) -> Option<&JsonVal> {
        match self {
            JsonVal::Obj(map) => map.get(key),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsonVal::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_f32(&self) -> Option<f32> {
        match self {
            JsonVal::Num(n) => Some(*n as f32),
            _ => None,
        }
    }
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            JsonVal::Num(n) => Some(*n as u64),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            JsonVal::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_arr(&self) -> Option<&[JsonVal]> {
        match self {
            JsonVal::Arr(v) => Some(v),
            _ => None,
        }
    }
    pub fn as_obj(&self) -> Option<&BTreeMap<String, JsonVal>> {
        match self {
            JsonVal::Obj(m) => Some(m),
            _ => None,
        }
    }
    pub fn to_prop_string(&self) -> String {
        match self {
            JsonVal::Null => String::new(),
            JsonVal::Bool(b) => b.to_string(),
            JsonVal::Num(n) => format!("{}", n),
            JsonVal::Str(s) => s.clone(),
            _ => String::new(),
        }
    }
}

pub fn parse_json_value(raw: &str) -> Result<JsonVal, String> {
    let mut parser = Parser::new(raw);
    parser.parse_val()
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn parse_val(&mut self) -> Result<JsonVal, String> {
        match self.peek().ok_or("Unexpected EOF")? {
            b'{' => self.parse_obj(),
            b'[' => self.parse_arr(),
            b'"' => self.parse_str().map(JsonVal::Str),
            b't' => {
                self.expect_bytes(b"true")?;
                Ok(JsonVal::Bool(true))
            }
            b'f' => {
                self.expect_bytes(b"false")?;
                Ok(JsonVal::Bool(false))
            }
            b'n' => {
                self.expect_bytes(b"null")?;
                Ok(JsonVal::Null)
            }
            c if c == b'-' || c.is_ascii_digit() => self.parse_num(),
            other => Err(format!("Unexpected character '{}'", other as char)),
        }
    }

    fn expect_bytes(&mut self, expected: &[u8]) -> Result<(), String> {
        self.skip_ws();
        if self.bytes.get(self.pos..self.pos + expected.len()) == Some(expected) {
            self.pos += expected.len();
            Ok(())
        } else {
            Err("Invalid JSON literal".into())
        }
    }

    fn parse_str(&mut self) -> Result<String, String> {
        self.skip_ws();
        if self.bytes.get(self.pos) != Some(&b'"') {
            return Err("Expected '\"'".into());
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self.bytes.get(self.pos).ok_or("EOF in escape")?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let hex_slice = self
                            .bytes
                            .get(self.pos..self.pos + 4)
                            .ok_or("Invalid unicode escape")?;
                        let hex_str =
                            std::str::from_utf8(hex_slice).map_err(|e| e.to_string())?;
                        let code = u32::from_str_radix(hex_str, 16).map_err(|e| e.to_string())?;
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                        self.pos += 4;
                    }
                    other => out.push(other as char),
                }
            } else {
                // Decode full UTF-8 char starting at self.pos
                let rest = std::str::from_utf8(&self.bytes[self.pos..])
                    .map_err(|_| "Invalid UTF-8 in JSON string")?;
                let ch = rest.chars().next().ok_or("Unexpected EOF")?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err("Unterminated JSON string".into())
    }

    fn parse_num(&mut self) -> Result<JsonVal, String> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_digit() || matches!(b, b'-' | b'+' | b'.' | b'e' | b'E') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|e| e.to_string())?;
        let val = s.parse::<f64>().map_err(|e| e.to_string())?;
        Ok(JsonVal::Num(val))
    }

    fn parse_arr(&mut self) -> Result<JsonVal, String> {
        self.skip_ws();
        self.pos += 1; // '['
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonVal::Arr(items));
        }
        loop {
            items.push(self.parse_val()?);
            match self.peek().ok_or("EOF in array")? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    break;
                }
                _ => return Err("Expected ',' or ']'".into()),
            }
        }
        Ok(JsonVal::Arr(items))
    }

    fn parse_obj(&mut self) -> Result<JsonVal, String> {
        self.skip_ws();
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonVal::Obj(map));
        }
        loop {
            let key = self.parse_str()?;
            if self.peek() != Some(b':') {
                return Err("Expected ':' in object".into());
            }
            self.pos += 1;
            let val = self.parse_val()?;
            map.insert(key, val);
            match self.peek().ok_or("EOF in object")? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    break;
                }
                _ => return Err("Expected ',' or '}'".into()),
            }
        }
        Ok(JsonVal::Obj(map))
    }
}

fn parse_color_val(v: &JsonVal) -> Color {
    Color {
        r: v.get("r").and_then(|x| x.as_u64()).unwrap_or(255) as u8,
        g: v.get("g").and_then(|x| x.as_u64()).unwrap_or(255) as u8,
        b: v.get("b").and_then(|x| x.as_u64()).unwrap_or(255) as u8,
        a: v.get("a").and_then(|x| x.as_f32()).unwrap_or(1.0),
    }
}

pub fn scene_from_json(raw: &str) -> Result<Scene, String> {
    let mut parser = Parser::new(raw);
    let root = parser.parse_val()?;

    let name = root
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Imported Project")
        .to_string();
    let next_id = root.get("next_id").and_then(|v| v.as_u64()).unwrap_or(1);

    let root_order: Vec<NodeId> = root
        .get("root_order")
        .and_then(|v| v.as_arr())
        .map(|arr| arr.iter().filter_map(|x| x.as_u64()).collect())
        .unwrap_or_default();

    let mut nodes_vec = Vec::new();
    let mut max_id = 0u64;
    if let Some(arr) = root.get("nodes").and_then(|v| v.as_arr()) {
        nodes_vec.reserve(arr.len());
        for item in arr {
            let Some(id) = item.get("id").and_then(|v| v.as_u64()) else {
                continue;
            };
            let kind = kind_from_str(
                item.get("kind")
                    .and_then(|v| v.as_str())
                    .unwrap_or("rectangle"),
            );
            let parent = item.get("parent").and_then(|v| v.as_u64());
            let children: Vec<NodeId> = item
                .get("children")
                .and_then(|v| v.as_arr())
                .map(|a| a.iter().filter_map(|x| x.as_u64()).collect())
                .unwrap_or_default();

            let fill_obj = item.get("fill");
            let fill = Paint {
                enabled: fill_obj
                    .and_then(|f| f.get("enabled"))
                    .and_then(|x| x.as_bool())
                    .unwrap_or(true),
                color: fill_obj
                    .and_then(|f| f.get("color"))
                    .map(parse_color_val)
                    .unwrap_or(Color::rgb(59, 130, 246)),
            };

            let stroke_obj = item.get("stroke");
            let stroke = Stroke {
                enabled: stroke_obj
                    .and_then(|s| s.get("enabled"))
                    .and_then(|x| x.as_bool())
                    .unwrap_or(false),
                width: stroke_obj
                    .and_then(|s| s.get("width"))
                    .and_then(|x| x.as_f32())
                    .unwrap_or(1.0),
                color: stroke_obj
                    .and_then(|s| s.get("color"))
                    .map(parse_color_val)
                    .unwrap_or(Color::rgb(255, 255, 255)),
            };

            let shadow_obj = item.get("shadow");
            let shadow = Shadow {
                enabled: shadow_obj
                    .and_then(|s| s.get("enabled"))
                    .and_then(|x| x.as_bool())
                    .unwrap_or(false),
                offset_x: shadow_obj
                    .and_then(|s| s.get("offset_x"))
                    .and_then(|x| x.as_f32())
                    .unwrap_or(0.0),
                offset_y: shadow_obj
                    .and_then(|s| s.get("offset_y"))
                    .and_then(|x| x.as_f32())
                    .unwrap_or(8.0),
                blur: shadow_obj
                    .and_then(|s| s.get("blur"))
                    .and_then(|x| x.as_f32())
                    .unwrap_or(16.0),
                color: shadow_obj
                    .and_then(|s| s.get("color"))
                    .map(parse_color_val)
                    .unwrap_or(Color::rgba(0, 0, 0, 0.25)),
            };

            let text = item.get("text").and_then(|t| match t {
                JsonVal::Obj(_) => Some(TextData {
                    content: t
                        .get("content")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    font_size: t
                        .get("font_size")
                        .and_then(|x| x.as_f32())
                        .unwrap_or(16.0),
                    font_weight: t
                        .get("font_weight")
                        .and_then(|x| x.as_u64())
                        .unwrap_or(500) as u16,
                    align: align_from_str(
                        t.get("align").and_then(|x| x.as_str()).unwrap_or("left"),
                    ),
                    line_height: t
                        .get("line_height")
                        .and_then(|x| x.as_f32())
                        .unwrap_or(1.3),
                }),
                _ => None,
            });

            let image_src = item
                .get("image_src")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let link_to = item.get("link_to").and_then(|v| v.as_u64());

            let node = Node {
                id,
                name: item
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Layer")
                    .to_string(),
                kind,
                parent,
                children,
                x: item.get("x").and_then(|v| v.as_f32()).unwrap_or(0.0),
                y: item.get("y").and_then(|v| v.as_f32()).unwrap_or(0.0),
                width: item.get("width").and_then(|v| v.as_f32()).unwrap_or(100.0),
                height: item.get("height").and_then(|v| v.as_f32()).unwrap_or(100.0),
                rotation: item.get("rotation").and_then(|v| v.as_f32()).unwrap_or(0.0),
                corner_radius: item
                    .get("corner_radius")
                    .and_then(|v| v.as_f32())
                    .unwrap_or(0.0),
                opacity: item.get("opacity").and_then(|v| v.as_f32()).unwrap_or(1.0),
                visible: item
                    .get("visible")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true),
                locked: item
                    .get("locked")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                fill,
                stroke,
                shadow,
                text,
                image_src,
                link_to,
            };
            max_id = max_id.max(id);
            nodes_vec.push(node);
        }
    }

    let computed_next = next_id.max(max_id + 1);
    Ok(Scene::from_parts(name, nodes_vec, root_order, computed_next))
}
