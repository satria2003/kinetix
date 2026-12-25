//! # Model Data Dasar (`model.rs`)
//!
//! File ini mendefinisikan tipe data inti untuk aplikasi desain kita.
//! Catatan belajar Rust:
//! - `struct` mirip dengan class/interface data di TypeScript, tapi tanpa inheritance.
//! - `enum` di Rust sangat kuat (Algebraic Data Types): bisa merepresentasikan varian status atau jenis node.
//! - `#[derive(...)]` adalah macro otomatis agar compiler membuatkan kode `Clone`, `Debug`, dan serialisasi JSON (`Serialize`, `Deserialize`).

/// ID unik untuk setiap objek/layer di kanvas.
pub type NodeId = u64;

/// Tool yang sedang aktif di toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Hand,
    Frame,
    Rectangle,
    Ellipse,
    Line,
    Text,
}

/// Jenis-jenis elemen desain di dalam Scene Graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Frame,
    Rectangle,
    Ellipse,
    Line,
    Text,
    Image,
}

/// Representasi warna RGBA (`r, g, b` dalam 0..=255, `a` dalam 0.0..=1.0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    /// Mengubah string hex seperti `"#0D99FF"` atau `"0D99FF"` menjadi `Color`.
    pub fn from_hex(hex: &str) -> Option<Self> {
        let clean = hex.trim().trim_start_matches('#');
        match clean.len() {
            6 => {
                let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
                let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
                let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
                Some(Self::rgb(r, g, b))
            }
            8 => {
                let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
                let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
                let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
                let a = u8::from_str_radix(&clean[6..8], 16).ok()? as f32 / 255.0;
                Some(Self::rgba(r, g, b, a))
            }
            _ => None,
        }
    }

    /// Mengembalikan format `#RRGGBB`.
    pub fn to_hex(&self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Mengembalikan array `[r, g, b, a]` dalam rentang `0.0..=1.0` untuk dikirim ke shader WebGL.
    pub fn to_gl_rgba(&self, opacity_multiplier: f32) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            (self.a * opacity_multiplier).clamp(0.0, 1.0),
        ]
    }
}

/// Properti warna isi (Fill).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paint {
    pub enabled: bool,
    pub color: Color,
}

/// Properti garis tepi (Stroke).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub enabled: bool,
    pub color: Color,
    pub width: f32,
}

/// Properti bayangan (Drop Shadow).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub enabled: bool,
    pub color: Color,
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
}

/// Perataan teks horizontal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

/// Data khusus untuk node bertipe `Text`.
#[derive(Debug, Clone, PartialEq)]
pub struct TextData {
    pub content: String,
    pub font_size: f32,
    pub font_weight: u16,
    pub align: TextAlign,
    pub line_height: f32,
}

impl Default for TextData {
    fn default() -> Self {
        Self {
            content: "Teks Baru".to_string(),
            font_size: 20.0,
            font_weight: 500,
            align: TextAlign::Left,
            line_height: 1.3,
        }
    }
}

/// Kotak pembatas (Axis-Aligned Bounding Box) di ruang koordinat kanvas (World Space).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Membuat `Rect` yang selalu memiliki `width >= 0` dan `height >= 0` dari dua titik bebas.
    pub fn from_points(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        let min_x = x1.min(x2);
        let min_y = y1.min(y2);
        let max_x = x1.max(x2);
        let max_y = y1.max(y2);
        Self {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn center_x(&self) -> f32 {
        self.x + self.width * 0.5
    }

    pub fn center_y(&self) -> f32 {
        self.y + self.height * 0.5
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        self.x <= other.right()
            && self.right() >= other.x
            && self.y <= other.bottom()
            && self.bottom() >= other.y
    }

    pub fn union(&self, other: &Rect) -> Self {
        let min_x = self.x.min(other.x);
        let min_y = self.y.min(other.y);
        let max_x = self.right().max(other.right());
        let max_y = self.bottom().max(other.bottom());
        Self {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        }
    }

    pub fn expanded(&self, pad: f32) -> Self {
        Self {
            x: self.x - pad,
            y: self.y - pad,
            width: self.width + pad * 2.0,
            height: self.height + pad * 2.0,
        }
    }
}

/// Representasi satu objek desain (Node) di dalam Scene Graph.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: NodeId,
    pub name: String,
    pub kind: NodeKind,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// Rotasi dalam satuan derajat (`-180.0..=180.0` atau `0.0..360.0`).
    pub rotation: f32,
    pub corner_radius: f32,
    pub opacity: f32,
    pub visible: bool,
    pub locked: bool,
    pub fill: Paint,
    pub stroke: Stroke,
    pub shadow: Shadow,
    pub text: Option<TextData>,
    pub image_src: Option<String>,
    /// Target `NodeId` saat elemen diklik dalam mode Play Demo / Prototype.
    pub link_to: Option<NodeId>,
}

impl Node {
    pub fn bounds(&self) -> Rect {
        Rect::new(self.x, self.y, self.width, self.height)
    }

    /// Bounding box konservatif yang memperhitungkan rotasi dan blur bayangan (untuk viewport culling).
    pub fn visual_bounds(&self) -> Rect {
        let base = self.bounds();
        let diag = (base.width.hypot(base.height) - base.width.min(base.height)) * 0.5;
        let shadow_pad = if self.shadow.enabled {
            self.shadow.blur
                + self
                    .shadow
                    .offset_x
                    .abs()
                    .max(self.shadow.offset_y.abs())
        } else {
            0.0
        };
        let stroke_pad = if self.stroke.enabled {
            self.stroke.width
        } else {
            0.0
        };
        base.expanded(diag + shadow_pad + stroke_pad + 4.0)
    }

    pub fn new_shape(id: NodeId, kind: NodeKind, x: f32, y: f32, width: f32, height: f32) -> Self {
        let (name, fill_color, stroke, corner_radius, shadow, text) = match kind {
            NodeKind::Frame => (
                format!("Frame {}", id),
                Color::rgb(255, 255, 255),
                Stroke {
                    enabled: true,
                    color: Color::rgba(255, 255, 255, 0.14),
                    width: 1.0,
                },
                12.0,
                Shadow {
                    enabled: true,
                    color: Color::rgba(0, 0, 0, 0.28),
                    offset_x: 0.0,
                    offset_y: 12.0,
                    blur: 32.0,
                },
                None,
            ),
            NodeKind::Rectangle => (
                format!("Rectangle {}", id),
                Color::rgb(59, 130, 246),
                Stroke {
                    enabled: false,
                    color: Color::rgb(255, 255, 255),
                    width: 1.5,
                },
                8.0,
                Shadow {
                    enabled: false,
                    color: Color::rgba(0, 0, 0, 0.25),
                    offset_x: 0.0,
                    offset_y: 6.0,
                    blur: 16.0,
                },
                None,
            ),
            NodeKind::Ellipse => (
                format!("Ellipse {}", id),
                Color::rgb(139, 92, 246),
                Stroke {
                    enabled: false,
                    color: Color::rgb(255, 255, 255),
                    width: 1.5,
                },
                0.0,
                Shadow {
                    enabled: false,
                    color: Color::rgba(0, 0, 0, 0.25),
                    offset_x: 0.0,
                    offset_y: 6.0,
                    blur: 16.0,
                },
                None,
            ),
            NodeKind::Line => (
                format!("Line {}", id),
                Color::rgb(148, 163, 184),
                Stroke {
                    enabled: true,
                    color: Color::rgb(148, 163, 184),
                    width: 2.5,
                },
                0.0,
                Shadow {
                    enabled: false,
                    color: Color::rgba(0, 0, 0, 0.2),
                    offset_x: 0.0,
                    offset_y: 2.0,
                    blur: 6.0,
                },
                None,
            ),
            NodeKind::Text => (
                format!("Text {}", id),
                Color::rgb(15, 23, 42),
                Stroke {
                    enabled: false,
                    color: Color::rgb(0, 0, 0),
                    width: 1.0,
                },
                0.0,
                Shadow {
                    enabled: false,
                    color: Color::rgba(0, 0, 0, 0.2),
                    offset_x: 0.0,
                    offset_y: 2.0,
                    blur: 4.0,
                },
                Some(TextData::default()),
            ),
            NodeKind::Image => (
                format!("Image {}", id),
                Color::rgb(38, 38, 38),
                Stroke {
                    enabled: false,
                    color: Color::rgb(212, 212, 212),
                    width: 1.0,
                },
                0.0,
                Shadow {
                    enabled: false,
                    color: Color::rgba(0, 0, 0, 0.2),
                    offset_x: 0.0,
                    offset_y: 6.0,
                    blur: 16.0,
                },
                None,
            ),
        };

        Self {
            id,
            name,
            kind,
            parent: None,
            children: Vec::new(),
            x,
            y,
            width,
            height,
            rotation: 0.0,
            corner_radius,
            opacity: 1.0,
            visible: true,
            locked: false,
            fill: Paint {
                enabled: kind != NodeKind::Line && kind != NodeKind::Image,
                color: fill_color,
            },
            stroke,
            shadow,
            text,
            image_src: None,
            link_to: None,
        }
    }
}

/// Kamera / Viewport untuk Infinite Canvas (Zoom & Pan).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    pub screen_width: f32,
    pub screen_height: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            pan_x: 220.0,
            pan_y: 80.0,
            zoom: 0.85,
            screen_width: 1280.0,
            screen_height: 800.0,
        }
    }
}

impl Viewport {
    /// Konversi titik layar (pixel CSS dari kiri-atas canvas) ke koordinat dunia (World Space).
    pub fn screen_to_world(&self, sx: f32, sy: f32) -> (f32, f32) {
        (
            (sx - self.pan_x) / self.zoom,
            (sy - self.pan_y) / self.zoom,
        )
    }

    /// Konversi koordinat dunia (World Space) ke titik layar (pixel CSS).
    pub fn world_to_screen(&self, wx: f32, wy: f32) -> (f32, f32) {
        (
            wx * self.zoom + self.pan_x,
            wy * self.zoom + self.pan_y,
        )
    }

    /// Zoom dengan mempertahankan titik di bawah kursor (`focal_sx`, `focal_sy`) agar tidak bergeser!
    pub fn zoom_at(&mut self, focal_sx: f32, focal_sy: f32, factor: f32) {
        let (wx, wy) = self.screen_to_world(focal_sx, focal_sy);
        self.zoom = (self.zoom * factor).clamp(0.08, 24.0);
        self.pan_x = focal_sx - wx * self.zoom;
        self.pan_y = focal_sy - wy * self.zoom;
    }

    /// Area World Space yang saat ini terlihat oleh kamera.
    pub fn world_bounds(&self) -> Rect {
        let (x, y) = self.screen_to_world(0.0, 0.0);
        Rect::new(
            x,
            y,
            self.screen_width / self.zoom,
            self.screen_height / self.zoom,
        )
    }
}
