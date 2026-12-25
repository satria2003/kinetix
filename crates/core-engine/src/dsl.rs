//! # SimpleDesain Declarative UI DSL & Agent Protocol (`dsl.rs`)
//!
//! Memungkinkan pengguna maupun **AI Agent** membuat dan memodifikasi desain UI/UX lewat kode deklaratif:
//!
//! ```text
//! frame "Login App" w=375 h=720 fill=#0F172A radius=32 layout=column padding=24 gap=16 {
//!   text "Selamat Datang" size=24 weight=700 fill=#F8FAFC
//!   card "Form" w=fill fill=#1E293B padding=20 gap=12 stroke=#334155 stroke_w=1 {
//!     rect "Email Input" w=fill h=44 fill=#0F172A radius=10 stroke=#334155 stroke_w=1
//!     frame "CTA" w=fill h=46 fill=#0D99FF radius=12 layout=row items=center justify=center {
//!       text "Masuk Sekarang" size=14 weight=600 fill=#FFFFFF align=center
//!     }
//!   }
//! }
//! ```
//!
//! Dilengkapi **2-Pass Auto-Layout Solver** (`row` / `column`, `w=fill`, `h=auto`, `padding`, `gap`,
//! `items=start|center|end`, `justify=start|center|end|between`) serta **Canvas -> DSL Decompiler**!

use std::fmt::Write;

use crate::json::write_escaped_str;
use crate::model::{Color, Node, NodeId, NodeKind, Shadow, Stroke, TextAlign, TextData};
use crate::scene::Scene;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DslApplyMode {
    /// Menambahkan elemen baru di sebelah kanan konten kanvas saat ini (cocok untuk AI Agent menambah layar baru).
    Append,
    /// Mengganti seluruh isi kanvas dengan hasil kompilasi kode (cocok untuk mode Live-Coding).
    Replace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LayoutDir {
    None,
    Row,
    Column,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AxisAlign {
    Start,
    Center,
    End,
    Between,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum SizeSpec {
    Fixed(f32),
    Fill,
    Auto,
}

#[derive(Debug, Clone)]
struct AstNode {
    kind: NodeKind,
    tag_name: String,
    label_or_text: Option<String>,
    explicit_name: Option<String>,
    explicit_text: Option<String>,
    image_src: Option<String>,
    x: Option<f32>,
    y: Option<f32>,
    w: SizeSpec,
    h: SizeSpec,
    rotation: f32,
    opacity: f32,
    corner_radius: Option<f32>,
    fill_none: bool,
    fill_color: Option<Color>,
    fill_alpha: Option<f32>,
    stroke_color: Option<Color>,
    stroke_width: Option<f32>,
    shadow_enabled: Option<bool>,
    shadow_blur: Option<f32>,
    shadow_y: Option<f32>,
    font_size: f32,
    font_weight: u16,
    line_height: f32,
    text_align: TextAlign,

    // Auto-layout props
    layout: LayoutDir,
    pad_x: f32,
    pad_y: f32,
    gap: f32,
    items_align: AxisAlign,
    justify: AxisAlign,

    // Hasil kalkulasi 2-pass layout
    resolved_w: f32,
    resolved_h: f32,
    resolved_x: f32,
    resolved_y: f32,

    children: Vec<AstNode>,
}

impl AstNode {
    fn new_for_tag(tag: &str) -> Result<Self, String> {
        let lower = tag.to_ascii_lowercase();
        let (kind, layout, fill_none, default_radius) = match lower.as_str() {
            "frame" | "artboard" | "box" => (NodeKind::Frame, LayoutDir::None, false, None),
            "card" => (NodeKind::Frame, LayoutDir::Column, false, Some(18.0)),
            "row" | "hstack" => (NodeKind::Frame, LayoutDir::Row, true, Some(0.0)),
            "col" | "column" | "vstack" => (NodeKind::Frame, LayoutDir::Column, true, Some(0.0)),
            "rect" | "rectangle" => (NodeKind::Rectangle, LayoutDir::None, false, None),
            "ellipse" | "circle" | "avatar" => (NodeKind::Ellipse, LayoutDir::None, false, None),
            "line" | "divider" => (NodeKind::Line, LayoutDir::None, true, Some(0.0)),
            "text" | "label" => (NodeKind::Text, LayoutDir::None, false, Some(0.0)),
            "image" | "img" => (NodeKind::Image, LayoutDir::None, true, Some(0.0)),
            other => {
                return Err(format!(
                    "Elemen '{}' tidak dikenal. Gunakan: frame, card, row, column, rect, ellipse, line, atau text",
                    other
                ));
            }
        };

        Ok(Self {
            kind,
            tag_name: lower,
            label_or_text: None,
            explicit_name: None,
            explicit_text: None,
            image_src: None,
            x: None,
            y: None,
            w: SizeSpec::Auto,
            h: SizeSpec::Auto,
            rotation: 0.0,
            opacity: 1.0,
            corner_radius: default_radius,
            fill_none,
            fill_color: None,
            fill_alpha: None,
            stroke_color: None,
            stroke_width: None,
            shadow_enabled: if fill_none { Some(false) } else { None },
            shadow_blur: None,
            shadow_y: None,
            font_size: 16.0,
            font_weight: 500,
            line_height: 1.35,
            text_align: TextAlign::Left,
            layout,
            pad_x: 0.0,
            pad_y: 0.0,
            gap: 0.0,
            items_align: AxisAlign::Start,
            justify: AxisAlign::Start,
            resolved_w: 100.0,
            resolved_h: 100.0,
            resolved_x: 0.0,
            resolved_y: 0.0,
            children: Vec::new(),
        })
    }
}

// ============================================================================
// Tokenizer (Lexer) dengan pelacakan nomor baris untuk pesan error jelas
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
enum TokenKind {
    Ident(String),
    Str(String),
    LBrace,
    RBrace,
    Equals,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
    line: usize,
}

fn tokenize(src: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut line = 1usize;
    let mut tokens = Vec::new();

    while i < chars.len() {
        let ch = chars[i];

        if ch == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if ch.is_whitespace() || ch == ',' || ch == ';' {
            i += 1;
            continue;
        }
        // Komentar `// ...`
        if ch == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        // Komentar `/* ... */`
        if ch == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                if chars[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            i += 2;
            continue;
        }

        match ch {
            '{' => {
                tokens.push(Token {
                    kind: TokenKind::LBrace,
                    line,
                });
                i += 1;
            }
            '}' => {
                tokens.push(Token {
                    kind: TokenKind::RBrace,
                    line,
                });
                i += 1;
            }
            '=' | ':' => {
                tokens.push(Token {
                    kind: TokenKind::Equals,
                    line,
                });
                i += 1;
            }
            '"' | '\'' => {
                let quote = ch;
                let start_line = line;
                i += 1;
                let mut s = String::new();
                let mut closed = false;
                while i < chars.len() {
                    let c = chars[i];
                    if c == quote {
                        i += 1;
                        closed = true;
                        break;
                    }
                    if c == '\\' && i + 1 < chars.len() {
                        i += 1;
                        match chars[i] {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            other => s.push(other),
                        }
                        i += 1;
                    } else {
                        if c == '\n' {
                            line += 1;
                        }
                        s.push(c);
                        i += 1;
                    }
                }
                if !closed {
                    return Err(format!(
                        "Baris {}: Tanda kutip string belum ditutup",
                        start_line
                    ));
                }
                tokens.push(Token {
                    kind: TokenKind::Str(s),
                    line: start_line,
                });
            }
            _ => {
                let start = i;
                while i < chars.len() {
                    let c = chars[i];
                    if c.is_whitespace()
                        || matches!(c, '{' | '}' | '=' | ':' | ',' | ';' | '"' | '\'')
                    {
                        break;
                    }
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                tokens.push(Token {
                    kind: TokenKind::Ident(word),
                    line,
                });
            }
        }
    }

    Ok(tokens)
}

// ============================================================================
// Parser DSL -> Pohon AST
// ============================================================================

struct DslParser {
    tokens: Vec<Token>,
    pos: usize,
}

impl DslParser {
    fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_next(&self) -> Option<&Token> {
        self.tokens.get(self.pos + 1)
    }

    fn next_tok(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let t = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(t)
        } else {
            None
        }
    }

    fn parse_document(&mut self) -> Result<Vec<AstNode>, String> {
        let mut roots = Vec::new();
        while self.peek().is_some() {
            if matches!(self.peek().map(|t| &t.kind), Some(TokenKind::RBrace)) {
                let line = self.peek().unwrap().line;
                return Err(format!("Baris {}: Kurung kurawal tutup '}}' berlebih", line));
            }
            roots.push(self.parse_element()?);
        }
        Ok(roots)
    }

    fn parse_element(&mut self) -> Result<AstNode, String> {
        let head = self
            .next_tok()
            .ok_or_else(|| "Unexpected end of code".to_string())?;
        let (tag, line) = match head.kind {
            TokenKind::Ident(s) => (s, head.line),
            other => {
                return Err(format!(
                    "Baris {}: Diharapkan nama elemen (frame, rect, text, dll.), ditemukan {:?}",
                    head.line, other
                ))
            }
        };

        let mut node =
            AstNode::new_for_tag(&tag).map_err(|msg| format!("Baris {}: {}", line, msg))?;

        // Cek string opsional setelah nama elemen: `frame "Home Screen"` atau `text "Halo!"`
        if let Some(Token {
            kind: TokenKind::Str(_),
            ..
        }) = self.peek()
        {
            if let Some(Token {
                kind: TokenKind::Str(s),
                ..
            }) = self.next_tok()
            {
                node.label_or_text = Some(s);
            }
        }

        // Parse daftar atribut `key=value` sampai bertemu `{`, `}`, atau elemen berikutnya!
        while let Some(tok) = self.peek() {
            match &tok.kind {
                TokenKind::LBrace => {
                    let brace_line = tok.line;
                    self.next_tok(); // konsumsi '{'
                    while let Some(inner) = self.peek() {
                        if matches!(inner.kind, TokenKind::RBrace) {
                            break;
                        }
                        node.children.push(self.parse_element()?);
                    }
                    match self.next_tok() {
                        Some(Token {
                            kind: TokenKind::RBrace,
                            ..
                        }) => {}
                        _ => {
                            return Err(format!(
                                "Baris {}: Blok '{{' belum ditutup dengan '}}'",
                                brace_line
                            ))
                        }
                    }
                    break;
                }
                TokenKind::RBrace => break,
                TokenKind::Ident(_) => {
                    // Jika token berikutnya adalah `=`, maka ini adalah atribut `key=value`!
                    // Jika bukan `=`, berarti ini adalah awal elemen saudara berikutnya!
                    if matches!(self.peek_next().map(|t| &t.kind), Some(TokenKind::Equals)) {
                        let key_tok = self.next_tok().unwrap();
                        let prop_line = key_tok.line;
                        let TokenKind::Ident(key) = key_tok.kind else {
                            unreachable!()
                        };
                        self.next_tok(); // konsumsi '='
                        let val_tok = self.next_tok().ok_or_else(|| {
                            format!("Baris {}: Nilai untuk atribut '{}' kosong", prop_line, key)
                        })?;
                        let val_str = match val_tok.kind {
                            TokenKind::Ident(s) | TokenKind::Str(s) => s,
                            _ => {
                                return Err(format!(
                                    "Baris {}: Nilai atribut '{}' tidak valid",
                                    prop_line, key
                                ))
                            }
                        };
                        apply_ast_prop(&mut node, &key, &val_str, prop_line)?;
                    } else {
                        break;
                    }
                }
                _ => {
                    return Err(format!(
                        "Baris {}: Token tidak terduga di dalam elemen '{}'",
                        tok.line, tag
                    ));
                }
            }
        }

        Ok(node)
    }
}

fn parse_short_or_full_hex(raw: &str) -> Option<Color> {
    let clean = raw.trim().trim_start_matches('#');
    if clean.len() == 3 {
        let r = u8::from_str_radix(&clean[0..1], 16).ok()? * 17;
        let g = u8::from_str_radix(&clean[1..2], 16).ok()? * 17;
        let b = u8::from_str_radix(&clean[2..3], 16).ok()? * 17;
        return Some(Color::rgb(r, g, b));
    }
    Color::from_hex(raw)
}

fn parse_size_spec(val: &str, line: usize, prop: &str) -> Result<SizeSpec, String> {
    match val.to_ascii_lowercase().as_str() {
        "fill" | "100%" | "stretch" | "full" => Ok(SizeSpec::Fill),
        "auto" | "fit" => Ok(SizeSpec::Auto),
        other => other
            .trim_end_matches("px")
            .parse::<f32>()
            .map(|n| SizeSpec::Fixed(n.max(1.0)))
            .map_err(|_| format!("Baris {}: Nilai {}='{}' bukan angka/fill/auto", line, prop, val)),
    }
}

fn parse_num(val: &str, line: usize, prop: &str) -> Result<f32, String> {
    val.trim_end_matches("px")
        .trim_end_matches("deg")
        .parse::<f32>()
        .map_err(|_| format!("Baris {}: Nilai {}='{}' harus berupa angka", line, prop, val))
}

fn apply_ast_prop(node: &mut AstNode, key: &str, val: &str, line: usize) -> Result<(), String> {
    match key.to_ascii_lowercase().as_str() {
        "name" | "id" => node.explicit_name = Some(val.to_string()),
        "text" | "content" => node.explicit_text = Some(val.to_string()),
        "src" | "url" | "href" => node.image_src = Some(val.to_string()),
        "x" => node.x = Some(parse_num(val, line, key)?),
        "y" => node.y = Some(parse_num(val, line, key)?),
        "w" | "width" => node.w = parse_size_spec(val, line, key)?,
        "h" | "height" => node.h = parse_size_spec(val, line, key)?,
        "r" | "radius" | "corner_radius" | "rounded" => {
            node.corner_radius = Some(parse_num(val, line, key)?.max(0.0))
        }
        "rot" | "rotation" | "angle" => node.rotation = parse_num(val, line, key)?,
        "opacity" => node.opacity = parse_num(val, line, key)?.clamp(0.0, 1.0),
        "fill" | "bg" | "background" | "color" => {
            if matches!(val.to_ascii_lowercase().as_str(), "none" | "transparent") {
                node.fill_none = true;
            } else if let Some(c) = parse_short_or_full_hex(val) {
                node.fill_none = false;
                node.fill_color = Some(c);
            } else {
                return Err(format!(
                    "Baris {}: Warna '{}' tidak valid (gunakan format #RRGGBB atau none)",
                    line, val
                ));
            }
        }
        "fill_a" | "alpha" => node.fill_alpha = Some(parse_num(val, line, key)?.clamp(0.0, 1.0)),
        "stroke" | "border" => {
            if matches!(val.to_ascii_lowercase().as_str(), "none" | "transparent") {
                node.stroke_color = None;
                node.stroke_width = Some(0.0);
            } else if let Some(c) = parse_short_or_full_hex(val) {
                node.stroke_color = Some(c);
                if node.stroke_width.is_none() {
                    node.stroke_width = Some(1.0);
                }
            } else {
                return Err(format!("Baris {}: Warna stroke '{}' tidak valid", line, val));
            }
        }
        "stroke_w" | "sw" | "border_w" => {
            node.stroke_width = Some(parse_num(val, line, key)?.max(0.0))
        }
        "shadow" => {
            node.shadow_enabled = Some(matches!(
                val.to_ascii_lowercase().as_str(),
                "true" | "1" | "yes" | "lg" | "md" | "sm"
            ));
            match val.to_ascii_lowercase().as_str() {
                "sm" => {
                    node.shadow_blur = Some(8.0);
                    node.shadow_y = Some(3.0);
                }
                "md" => {
                    node.shadow_blur = Some(18.0);
                    node.shadow_y = Some(8.0);
                }
                "lg" => {
                    node.shadow_blur = Some(32.0);
                    node.shadow_y = Some(14.0);
                }
                _ => {}
            }
        }
        "shadow_blur" => {
            node.shadow_enabled = Some(true);
            node.shadow_blur = Some(parse_num(val, line, key)?.max(0.0));
        }
        "shadow_y" => {
            node.shadow_enabled = Some(true);
            node.shadow_y = Some(parse_num(val, line, key)?);
        }
        "size" | "font_size" => node.font_size = parse_num(val, line, key)?.clamp(6.0, 240.0),
        "weight" | "font_weight" => {
            node.font_weight = match val.to_ascii_lowercase().as_str() {
                "regular" | "normal" => 400,
                "medium" => 500,
                "semibold" => 600,
                "bold" => 700,
                other => (parse_num(other, line, key)? as u16).clamp(100, 900),
            };
        }
        "lh" | "line_height" => node.line_height = parse_num(val, line, key)?.clamp(0.8, 3.0),
        "align" | "text_align" => {
            node.text_align = match val.to_ascii_lowercase().as_str() {
                "center" | "middle" => TextAlign::Center,
                "right" | "end" => TextAlign::Right,
                _ => TextAlign::Left,
            };
        }
        "layout" | "dir" => {
            node.layout = match val.to_ascii_lowercase().as_str() {
                "row" | "horizontal" | "h" => LayoutDir::Row,
                "col" | "column" | "vertical" | "v" => LayoutDir::Column,
                _ => LayoutDir::None,
            };
        }
        "pad" | "padding" | "p" => {
            let p = parse_num(val, line, key)?.max(0.0);
            node.pad_x = p;
            node.pad_y = p;
        }
        "px" | "pad_x" => node.pad_x = parse_num(val, line, key)?.max(0.0),
        "py" | "pad_y" => node.pad_y = parse_num(val, line, key)?.max(0.0),
        "gap" | "spacing" => node.gap = parse_num(val, line, key)?.max(0.0),
        "items" | "align_items" => {
            node.items_align = match val.to_ascii_lowercase().as_str() {
                "center" | "middle" => AxisAlign::Center,
                "end" | "right" | "bottom" => AxisAlign::End,
                _ => AxisAlign::Start,
            };
        }
        "justify" | "justify_content" => {
            node.justify = match val.to_ascii_lowercase().as_str() {
                "center" | "middle" => AxisAlign::Center,
                "end" | "right" | "bottom" => AxisAlign::End,
                "between" | "space-between" | "space_between" => AxisAlign::Between,
                _ => AxisAlign::Start,
            };
        }
        other => {
            return Err(format!(
                "Baris {}: Atribut '{}' tidak dikenali",
                line, other
            ));
        }
    }
    Ok(())
}

// ============================================================================
// 2-Pass Auto-Layout Resolver (Width/Height Measurement -> World X/Y Placement)
// ============================================================================

fn estimate_intrinsic_size(node: &AstNode) -> (f32, f32) {
    match node.kind {
        NodeKind::Text => {
            let txt = node
                .explicit_text
                .as_deref()
                .or(node.label_or_text.as_deref())
                .unwrap_or("Teks");
            let mut max_chars = 1usize;
            let mut lines = 0usize;
            for l in txt.lines() {
                lines += 1;
                max_chars = max_chars.max(l.chars().count());
            }
            lines = lines.max(1);
            let est_w = (max_chars as f32 * node.font_size * 0.56 + 8.0).max(24.0);
            let est_h = (lines as f32 * node.font_size * node.line_height + 4.0).max(18.0);
            (est_w.round(), est_h.round())
        }
        NodeKind::Frame => (360.0, 240.0),
        NodeKind::Rectangle => (140.0, 48.0),
        NodeKind::Ellipse => (48.0, 48.0),
        NodeKind::Line => (160.0, 2.0),
        NodeKind::Image => (240.0, 160.0),
    }
}

/// Pass 1: Menentukan `resolved_w` dan `resolved_h` untuk seluruh subtree.
fn resolve_sizes(node: &mut AstNode, avail_parent_inner_w: Option<f32>) {
    let (est_w, est_h) = estimate_intrinsic_size(node);

    // Tentukan lebar awal (jika Fixed atau Fill terhadap parent)
    let prelim_w = match node.w {
        SizeSpec::Fixed(w) => Some(w),
        SizeSpec::Fill => avail_parent_inner_w,
        SizeSpec::Auto => {
            if node.kind == NodeKind::Text || node.children.is_empty() {
                Some(est_w)
            } else {
                None
            }
        }
    };

    let child_avail_w = prelim_w.map(|pw| (pw - node.pad_x * 2.0).max(8.0));

    // Jika `layout == Row` dan ada anak dengan `w=fill`, bagi sisa ruang secara adil!
    if node.layout == LayoutDir::Row && !node.children.is_empty() {
        let mut fixed_sum = 0.0f32;
        let mut fill_count = 0usize;
        for ch in &mut node.children {
            if ch.w == SizeSpec::Fill {
                fill_count += 1;
            } else {
                resolve_sizes(ch, None);
                fixed_sum += ch.resolved_w;
            }
        }
        let total_gaps = node.gap * (node.children.len().saturating_sub(1) as f32);
        let share = if let (Some(caw), true) = (child_avail_w, fill_count > 0) {
            ((caw - fixed_sum - total_gaps) / (fill_count as f32)).max(16.0)
        } else {
            120.0
        };
        for ch in &mut node.children {
            if ch.w == SizeSpec::Fill {
                resolve_sizes(ch, Some(share));
            }
        }
    } else {
        for ch in &mut node.children {
            resolve_sizes(ch, child_avail_w);
        }
    }

    // Finalisasi `resolved_w`
    node.resolved_w = match prelim_w {
        Some(w) => w,
        None => match node.layout {
            LayoutDir::Row => {
                let sum_w: f32 = node.children.iter().map(|c| c.resolved_w).sum();
                let gaps = node.gap * (node.children.len().saturating_sub(1) as f32);
                (sum_w + gaps + node.pad_x * 2.0).max(24.0)
            }
            LayoutDir::Column => {
                let max_w = node
                    .children
                    .iter()
                    .map(|c| c.resolved_w)
                    .fold(0.0f32, f32::max);
                (max_w + node.pad_x * 2.0).max(24.0)
            }
            LayoutDir::None => {
                let max_right = node
                    .children
                    .iter()
                    .map(|c| c.x.unwrap_or(0.0) + c.resolved_w)
                    .fold(est_w, f32::max);
                max_right + node.pad_x
            }
        },
    };

    // Jika Text memiliki `resolved_w` lebih sempit dari panjang teks 1 baris, sesuaikan tinggi estimasi wrap
    let text_wrapped_h = if node.kind == NodeKind::Text {
        let (raw_w, raw_h) = (est_w, est_h);
        if node.resolved_w > 10.0 && raw_w > node.resolved_w {
            let wrap_factor = (raw_w / node.resolved_w).ceil().max(1.0);
            raw_h * wrap_factor
        } else {
            raw_h
        }
    } else {
        est_h
    };

    // Finalisasi `resolved_h`
    node.resolved_h = match node.h {
        SizeSpec::Fixed(h) => h,
        SizeSpec::Fill | SizeSpec::Auto => {
            if node.children.is_empty() {
                if node.kind == NodeKind::Line {
                    8.0
                } else {
                    text_wrapped_h
                }
            } else {
                match node.layout {
                    LayoutDir::Column => {
                        let sum_h: f32 = node.children.iter().map(|c| c.resolved_h).sum();
                        let gaps = node.gap * (node.children.len().saturating_sub(1) as f32);
                        (sum_h + gaps + node.pad_y * 2.0).max(16.0)
                    }
                    LayoutDir::Row => {
                        let max_h = node
                            .children
                            .iter()
                            .map(|c| c.resolved_h)
                            .fold(0.0f32, f32::max);
                        (max_h + node.pad_y * 2.0).max(16.0)
                    }
                    LayoutDir::None => {
                        let max_bot = node
                            .children
                            .iter()
                            .map(|c| c.y.unwrap_or(0.0) + c.resolved_h)
                            .fold(est_h, f32::max);
                        max_bot + node.pad_y
                    }
                }
            }
        }
    };
}

/// Pass 2: Menentukan koordinat dunia `(resolved_x, resolved_y)` secara rekursif.
fn resolve_positions(node: &mut AstNode, origin_x: f32, origin_y: f32) {
    node.resolved_x = origin_x.round();
    node.resolved_y = origin_y.round();

    if node.children.is_empty() {
        return;
    }

    let inner_x = node.resolved_x + node.pad_x;
    let inner_y = node.resolved_y + node.pad_y;
    let inner_w = (node.resolved_w - node.pad_x * 2.0).max(0.0);
    let inner_h = (node.resolved_h - node.pad_y * 2.0).max(0.0);

    match node.layout {
        LayoutDir::Column => {
            let total_child_h: f32 = node.children.iter().map(|c| c.resolved_h).sum();
            let count = node.children.len();
            let base_gaps = node.gap * (count.saturating_sub(1) as f32);
            let free_h = (inner_h - total_child_h - base_gaps).max(0.0);

            let (mut cursor_y, step_gap) = match node.justify {
                AxisAlign::Start => (inner_y, node.gap),
                AxisAlign::Center => (inner_y + free_h * 0.5, node.gap),
                AxisAlign::End => (inner_y + free_h, node.gap),
                AxisAlign::Between if count > 1 => {
                    (inner_y, (inner_h - total_child_h).max(0.0) / ((count - 1) as f32))
                }
                AxisAlign::Between => (inner_y, node.gap),
            };

            for ch in &mut node.children {
                let cx = if let Some(ex) = ch.x {
                    node.resolved_x + ex
                } else {
                    match node.items_align {
                        AxisAlign::Start | AxisAlign::Between => inner_x,
                        AxisAlign::Center => inner_x + (inner_w - ch.resolved_w) * 0.5,
                        AxisAlign::End => inner_x + (inner_w - ch.resolved_w),
                    }
                };
                let cy = ch.y.map(|ey| node.resolved_y + ey).unwrap_or(cursor_y);
                resolve_positions(ch, cx, cy);
                cursor_y += ch.resolved_h + step_gap;
            }
        }
        LayoutDir::Row => {
            let total_child_w: f32 = node.children.iter().map(|c| c.resolved_w).sum();
            let count = node.children.len();
            let base_gaps = node.gap * (count.saturating_sub(1) as f32);
            let free_w = (inner_w - total_child_w - base_gaps).max(0.0);

            let (mut cursor_x, step_gap) = match node.justify {
                AxisAlign::Start => (inner_x, node.gap),
                AxisAlign::Center => (inner_x + free_w * 0.5, node.gap),
                AxisAlign::End => (inner_x + free_w, node.gap),
                AxisAlign::Between if count > 1 => {
                    (inner_x, (inner_w - total_child_w).max(0.0) / ((count - 1) as f32))
                }
                AxisAlign::Between => (inner_x, node.gap),
            };

            for ch in &mut node.children {
                let cy = if let Some(ey) = ch.y {
                    node.resolved_y + ey
                } else {
                    match node.items_align {
                        AxisAlign::Start | AxisAlign::Between => inner_y,
                        AxisAlign::Center => inner_y + (inner_h - ch.resolved_h) * 0.5,
                        AxisAlign::End => inner_y + (inner_h - ch.resolved_h),
                    }
                };
                let cx = ch.x.map(|ex| node.resolved_x + ex).unwrap_or(cursor_x);
                resolve_positions(ch, cx, cy);
                cursor_x += ch.resolved_w + step_gap;
            }
        }
        LayoutDir::None => {
            for ch in &mut node.children {
                let cx = node.resolved_x + ch.x.unwrap_or(node.pad_x);
                let cy = node.resolved_y + ch.y.unwrap_or(node.pad_y);
                resolve_positions(ch, cx, cy);
            }
        }
    }
}

fn instantiate_ast_into_scene(
    scene: &mut Scene,
    ast: &AstNode,
    parent_id: Option<NodeId>,
    created_ids: &mut Vec<NodeId>,
) -> NodeId {
    let id = scene.alloc_id();
    let mut node = Node::new_shape(
        id,
        ast.kind,
        ast.resolved_x,
        ast.resolved_y,
        ast.resolved_w,
        ast.resolved_h,
    );

    let chosen_name = ast
        .explicit_name
        .clone()
        .or_else(|| ast.label_or_text.clone())
        .unwrap_or_else(|| format!("{} {}", ast.tag_name, id));
    node.name = chosen_name;
    node.rotation = ast.rotation;
    node.opacity = ast.opacity;

    if let Some(r) = ast.corner_radius {
        node.corner_radius = r;
    }

    if ast.fill_none {
        node.fill.enabled = false;
    } else if let Some(mut c) = ast.fill_color {
        if let Some(a) = ast.fill_alpha {
            c.a = a;
        }
        node.fill.enabled = true;
        node.fill.color = c;
    } else if let Some(a) = ast.fill_alpha {
        node.fill.color.a = a;
    }

    if let Some(sc) = ast.stroke_color {
        node.stroke = Stroke {
            enabled: ast.stroke_width.unwrap_or(1.0) > 0.0,
            color: sc,
            width: ast.stroke_width.unwrap_or(1.0),
        };
    } else if let Some(sw) = ast.stroke_width {
        node.stroke.width = sw;
        node.stroke.enabled = sw > 0.0;
    }

    if let Some(sh_en) = ast.shadow_enabled {
        node.shadow.enabled = sh_en;
        if sh_en {
            node.shadow = Shadow {
                enabled: true,
                color: Color::rgba(0, 0, 0, 0.28),
                offset_x: 0.0,
                offset_y: ast.shadow_y.unwrap_or(10.0),
                blur: ast.shadow_blur.unwrap_or(24.0),
            };
        }
    }

    if ast.image_src.is_some() {
        node.image_src = ast.image_src.clone();
        node.fill.enabled = true;
    }

    if ast.kind == NodeKind::Text {
        let content = ast
            .explicit_text
            .clone()
            .or_else(|| ast.label_or_text.clone())
            .unwrap_or_else(|| "Teks".to_string());
        node.text = Some(TextData {
            content,
            font_size: ast.font_size,
            font_weight: ast.font_weight,
            align: ast.text_align,
            line_height: ast.line_height,
        });
    }

    scene.insert_node(node, parent_id);
    created_ids.push(id);

    let child_parent = if ast.kind == NodeKind::Frame {
        Some(id)
    } else {
        parent_id
    };

    for ch in &ast.children {
        instantiate_ast_into_scene(scene, ch, child_parent, created_ids);
    }

    id
}

/// Mengompilasi dan menerapkan kode DSL ke `Scene`, mengembalikan daftar `NodeId` root baru yang dibuat.
pub fn execute_dsl(
    scene: &mut Scene,
    code: &str,
    mode: DslApplyMode,
) -> Result<Vec<NodeId>, String> {
    let tokens = tokenize(code)?;
    if tokens.is_empty() {
        return Err("Kode DSL masih kosong".into());
    }
    let mut parser = DslParser::new(tokens);
    let mut roots = parser.parse_document()?;

    if mode == DslApplyMode::Replace {
        let title = scene.name.clone();
        *scene = Scene::new(title);
    }

    // Tentukan titik awal X otomatis agar artboard baru tersusun rapi di sebelah kanan konten yang sudah ada!
    let mut auto_cursor_x = match scene.content_bounds() {
        Some(b) => (b.right() + 80.0).round(),
        None => 80.0,
    };
    let default_y = 60.0;

    let mut root_ids = Vec::with_capacity(roots.len());
    let mut all_created = Vec::new();

    for root in &mut roots {
        resolve_sizes(root, None);
        let start_x = root.x.unwrap_or_else(|| {
            let x = auto_cursor_x;
            auto_cursor_x += root.resolved_w + 80.0;
            x
        });
        let start_y = root.y.unwrap_or(default_y);
        resolve_positions(root, start_x, start_y);

        let rid = instantiate_ast_into_scene(scene, root, None, &mut all_created);
        root_ids.push(rid);
    }

    scene.mark_structure_dirty();
    Ok(root_ids)
}

// ============================================================================
// Decompiler: Mengubah `Scene` (atau pilihan layer) kembali menjadi Kode DSL!
// ============================================================================

pub fn export_scene_to_dsl(scene: &Scene, selected_only: &[NodeId]) -> String {
    let mut out = String::with_capacity(2048);
    let _ = writeln!(out, "// SimpleDesain Declarative UI Code");
    let _ = writeln!(out, "// Proyek: {}\n", scene.name);

    let roots: Vec<NodeId> = if !selected_only.is_empty() {
        selected_only
            .iter()
            .copied()
            .filter(|&id| {
                !selected_only
                    .iter()
                    .any(|&other| other != id && scene.is_ancestor(other, id))
            })
            .collect()
    } else {
        scene.root_order.clone()
    };

    for (idx, rid) in roots.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        write_node_dsl(scene, *rid, None, 0, &mut out);
    }

    out
}

fn write_node_dsl(
    scene: &Scene,
    id: NodeId,
    parent_origin: Option<(f32, f32)>,
    indent: usize,
    out: &mut String,
) {
    let Some(n) = scene.get(id) else {
        return;
    };
    if !n.visible {
        return;
    }

    let pad = "  ".repeat(indent);
    let tag = match n.kind {
        NodeKind::Frame => "frame",
        NodeKind::Rectangle => "rect",
        NodeKind::Ellipse => "ellipse",
        NodeKind::Line => "line",
        NodeKind::Text => "text",
        NodeKind::Image => "image",
    };

    let _ = write!(out, "{}{}", pad, tag);

    // Nama atau konten teks utama
    let primary_str = if let Some(t) = &n.text {
        &t.content
    } else {
        &n.name
    };
    out.push(' ');
    write_escaped_str(out, primary_str);

    if n.kind == NodeKind::Text && n.name != *primary_str {
        out.push_str(" name=");
        write_escaped_str(out, &n.name);
    }

    // Koordinat relatif terhadap induk Frame agar mudah dibaca manusia & AI Agent!
    let (rel_x, rel_y) = match parent_origin {
        Some((px, py)) => (n.x - px, n.y - py),
        None => (n.x, n.y),
    };
    let _ = write!(
        out,
        " x={:.0} y={:.0} w={:.0} h={:.0}",
        rel_x, rel_y, n.width, n.height
    );

    if let Some(src) = &n.image_src {
        if !src.is_empty() {
            out.push_str(" src=");
            write_escaped_str(out, src);
        }
    }

    if n.kind != NodeKind::Line && n.kind != NodeKind::Image {
        if n.fill.enabled {
            let _ = write!(out, " fill={}", n.fill.color.to_hex());
            if (n.fill.color.a - 1.0).abs() > 0.01 {
                let _ = write!(out, " fill_a={:.2}", n.fill.color.a);
            }
        } else {
            out.push_str(" fill=none");
        }
    }

    if n.corner_radius > 0.1
        && matches!(n.kind, NodeKind::Frame | NodeKind::Rectangle | NodeKind::Image)
    {
        let _ = write!(out, " radius={:.0}", n.corner_radius);
    }

    if n.stroke.enabled && n.stroke.width > 0.0 {
        let _ = write!(
            out,
            " stroke={} stroke_w={:.1}",
            n.stroke.color.to_hex(),
            n.stroke.width
        );
    }

    if n.shadow.enabled && n.kind != NodeKind::Frame {
        let _ = write!(
            out,
            " shadow=true shadow_blur={:.0} shadow_y={:.0}",
            n.shadow.blur, n.shadow.offset_y
        );
    }

    if (n.opacity - 1.0).abs() > 0.01 {
        let _ = write!(out, " opacity={:.2}", n.opacity);
    }
    if n.rotation.abs() > 0.1 {
        let _ = write!(out, " rot={:.0}", n.rotation);
    }

    if let Some(t) = &n.text {
        let _ = write!(out, " size={:.0} weight={}", t.font_size, t.font_weight);
        match t.align {
            TextAlign::Left => {}
            TextAlign::Center => out.push_str(" align=center"),
            TextAlign::Right => out.push_str(" align=right"),
        }
    }

    if !n.children.is_empty() {
        out.push_str(" {\n");
        for &cid in &n.children {
            write_node_dsl(scene, cid, Some((n.x, n.y)), indent + 1, out);
        }
        let _ = writeln!(out, "{}}}", pad);
    } else {
        out.push('\n');
    }
}
