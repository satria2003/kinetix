//! # GLSL ES 3.00 Shaders untuk WebGL2 (`shaders.rs`)
//!
//! Seluruh shader GPU disimpan langsung di dalam binary Rust WASM:
//! 1. **Infinite Adaptive Grid Shader**: Menggambar grid titik & sumbu tak terbatas dalam 1 draw call.
//! 2. **Instanced Uber SDF Shader**: Menggambar puluhan ribu Rounded Rectangle, Ellipse, Line,
//!    Stroke, dan Drop Shadow lembut menggunakan *Signed Distance Fields (SDF)* dengan *Premultiplied Alpha*.
//! 3. **HiDPI Text Quad Shader**: Menggambar tekstur teks tajam sesuai urutan Z-order kanvas.

pub const GRID_VERTEX_SHADER: &str = r#"#version 300 es
precision highp float;

const vec2 POS[4] = vec2[4](
    vec2(-1.0, -1.0),
    vec2( 1.0, -1.0),
    vec2(-1.0,  1.0),
    vec2( 1.0,  1.0)
);

uniform vec2 u_resolution;
out vec2 v_screen_px;

void main() {
    vec2 p = POS[gl_VertexID];
    // Konversi NDC [-1..1] ke koordinat layar CSS (0,0 di kiri atas)
    v_screen_px = vec2(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5) * u_resolution;
    gl_Position = vec4(p, 0.0, 1.0);
}
"#;

pub const GRID_FRAGMENT_SHADER: &str = r#"#version 300 es
precision highp float;

in vec2 v_screen_px;
uniform vec2 u_pan;
uniform float u_zoom;
uniform float u_light;

out vec4 outColor;

void main() {
    vec2 world = (v_screen_px - u_pan) / max(u_zoom, 0.001);

    // Kanvas netral datar: gelap (#1E1E1E) vs terang (#EAEAEA)
    vec3 bg = mix(vec3(0.118, 0.118, 0.118), vec3(0.918, 0.918, 0.918), u_light);
    vec3 dot_col = mix(vec3(0.185, 0.185, 0.185), vec3(0.815, 0.815, 0.815), u_light);
    vec3 axis_col = mix(vec3(0.23, 0.23, 0.23), vec3(0.76, 0.76, 0.76), u_light);

    // Skala langkah grid adaptif berdasarkan level zoom
    float step_size = 24.0;
    if (u_zoom < 0.25) {
        step_size = 120.0;
    } else if (u_zoom < 0.6) {
        step_size = 48.0;
    } else if (u_zoom > 4.0) {
        step_size = 8.0;
    }

    vec2 cell = mod(world + step_size * 0.5, step_size) - step_size * 0.5;
    float dist_px = length(cell) * u_zoom;
    float dot_mask = 1.0 - smoothstep(0.7, 1.6, dist_px);
    vec3 color = mix(bg, dot_col, dot_mask);

    // Garis sumbu netral halus di titik (0, 0)
    float axis_dist = min(abs(world.x), abs(world.y)) * u_zoom;
    float axis_mask = 1.0 - smoothstep(0.0, 1.0, axis_dist);
    color = mix(color, axis_col, axis_mask * 0.6);

    outColor = vec4(color, 1.0);
}
"#;

pub const SHAPE_VERTEX_SHADER: &str = r#"#version 300 es
precision highp float;

// Unit quad: [-0.5 .. +0.5]
layout(location = 0) in vec2 a_unit;
// Per-instance attributes (16 floats = 4 x vec4)
layout(location = 1) in vec4 a_rect;   // x, y, width, height (world space)
layout(location = 2) in vec4 a_meta;   // rotation_rad, corner_radius, kind, stroke_or_blur
layout(location = 3) in vec4 a_fill;   // r, g, b, a
layout(location = 4) in vec4 a_stroke; // r, g, b, a

uniform vec2 u_resolution;
uniform vec2 u_pan;
uniform float u_zoom;

out vec2 v_local;
out vec2 v_half_size;
out vec4 v_meta;
out vec4 v_fill;
out vec4 v_stroke;

void main() {
    float rot = a_meta.x;
    float kind = a_meta.z;
    float param = a_meta.w;

    // Tambahkan margin di sekeliling quad agar stroke, anti-aliasing, & blur shadow tidak terpotong
    float pad = (kind >= 2.5 ? param * 1.65 : param * 0.75) + (3.0 / max(u_zoom, 0.01));
    vec2 half_size = max(a_rect.zw * 0.5, vec2(0.001));
    vec2 expanded_half = half_size + vec2(pad);

    vec2 local_pos = a_unit * (expanded_half * 2.0);

    float c = cos(rot);
    float s = sin(rot);
    vec2 rotated = vec2(
        local_pos.x * c - local_pos.y * s,
        local_pos.x * s + local_pos.y * c
    );

    vec2 world_center = a_rect.xy + half_size;
    vec2 world_pos = world_center + rotated;
    vec2 screen_pos = world_pos * u_zoom + u_pan;

    vec2 ndc = (screen_pos / u_resolution) * 2.0 - 1.0;
    gl_Position = vec4(ndc.x, -ndc.y, 0.0, 1.0);

    v_local = local_pos;
    v_half_size = half_size;
    v_meta = a_meta;
    v_fill = a_fill;
    v_stroke = a_stroke;
}
"#;

pub const SHAPE_FRAGMENT_SHADER: &str = r#"#version 300 es
precision highp float;

in vec2 v_local;
in vec2 v_half_size;
in vec4 v_meta;
in vec4 v_fill;
in vec4 v_stroke;

uniform float u_zoom;

out vec4 outColor;

float sdRoundBox(vec2 p, vec2 b, float r) {
    float rad = clamp(r, 0.0, min(b.x, b.y));
    vec2 q = abs(p) - b + rad;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - rad;
}

float sdEllipseApprox(vec2 p, vec2 ab) {
    vec2 safe_ab = max(ab, vec2(0.25));
    vec2 pn = p / safe_ab;
    float len = length(pn);
    if (len < 1e-4) {
        return -min(safe_ab.x, safe_ab.y);
    }
    vec2 grad = pn / safe_ab;
    return (len - 1.0) * len / max(length(grad), 1e-5);
}

float sdSegment(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a;
    vec2 ba = b - a;
    float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0.0, 1.0);
    return length(pa - ba * h);
}

void main() {
    float radius = v_meta.y;
    float kind = v_meta.z;
    float param = v_meta.w;
    float aa = 0.85 / max(u_zoom, 0.01);

    // Kind 2.0: Line segment
    if (abs(kind - 2.0) < 0.25) {
        float half_w = max(param * 0.5, 0.5 / max(u_zoom, 0.01));
        float d_line = sdSegment(v_local, vec2(-v_half_size.x, 0.0), vec2(v_half_size.x, 0.0)) - half_w;
        float mask = 1.0 - smoothstep(-aa, aa, d_line);
        float a = v_stroke.a * mask;
        outColor = vec4(v_stroke.rgb * a, a);
        return;
    }

    // Hitung jarak SDF (Rect vs Ellipse)
    bool is_ellipse = (abs(kind - 1.0) < 0.25) || (abs(kind - 4.0) < 0.25);
    float d = is_ellipse
        ? sdEllipseApprox(v_local, v_half_size)
        : sdRoundBox(v_local, v_half_size, radius);

    // Kind 3.0 & 4.0: Drop Shadow lembut
    if (kind >= 2.5) {
        float blur = max(param, 1.0);
        float t = 1.0 - smoothstep(-blur * 0.35, blur * 1.45, d);
        float a = v_fill.a * (t * t);
        outColor = vec4(v_fill.rgb * a, a);
        return;
    }

    // Kind 0.0 & 1.0: Shape Fill + Border Stroke (Premultiplied Alpha)
    float fill_mask = 1.0 - smoothstep(-aa, aa, d);
    float fill_a = v_fill.a * fill_mask;
    vec4 fill_c = vec4(v_fill.rgb * fill_a, fill_a);

    float stroke_mask = 0.0;
    if (param > 0.0001 && v_stroke.a > 0.0001) {
        float half_sw = param * 0.5;
        stroke_mask = 1.0 - smoothstep(half_sw - aa, half_sw + aa, abs(d));
    }
    float stroke_a = v_stroke.a * stroke_mask;
    vec4 stroke_c = vec4(v_stroke.rgb * stroke_a, stroke_a);

    outColor = stroke_c + fill_c * (1.0 - stroke_c.a);
}
"#;

pub const TEXT_VERTEX_SHADER: &str = r#"#version 300 es
precision highp float;

layout(location = 0) in vec2 a_unit; // [-0.5 .. +0.5]

uniform vec2 u_resolution;
uniform vec2 u_pan;
uniform float u_zoom;
uniform vec4 u_rect; // x, y, w, h (world space)
uniform float u_rot;

out vec2 v_uv;

void main() {
    vec2 half_size = u_rect.zw * 0.5;
    vec2 local_pos = a_unit * u_rect.zw;
    float c = cos(u_rot);
    float s = sin(u_rot);
    vec2 rotated = vec2(
        local_pos.x * c - local_pos.y * s,
        local_pos.x * s + local_pos.y * c
    );
    vec2 world_pos = u_rect.xy + half_size + rotated;
    vec2 screen_pos = world_pos * u_zoom + u_pan;
    vec2 ndc = (screen_pos / u_resolution) * 2.0 - 1.0;

    gl_Position = vec4(ndc.x, -ndc.y, 0.0, 1.0);
    v_uv = a_unit + vec2(0.5);
}
"#;

pub const TEXT_FRAGMENT_SHADER: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;
uniform sampler2D u_tex;

out vec4 outColor;

void main() {
    outColor = texture(u_tex, v_uv);
}
"#;

pub const IMAGE_FRAGMENT_SHADER: &str = r#"#version 300 es
precision highp float;

in vec2 v_uv;
uniform sampler2D u_tex;
uniform vec2 u_size;
uniform vec2 u_uv_scale;
uniform float u_radius;
uniform float u_opacity;
uniform float u_zoom;
uniform float u_is_ellipse;

out vec4 outColor;

float sdRoundBox(vec2 p, vec2 b, float r) {
    float rad = clamp(r, 0.0, min(b.x, b.y));
    vec2 q = abs(p) - b + rad;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - rad;
}

float sdEllipseApprox(vec2 p, vec2 ab) {
    vec2 safe_ab = max(ab, vec2(0.25));
    vec2 pn = p / safe_ab;
    float len = length(pn);
    if (len < 1e-4) {
        return -min(safe_ab.x, safe_ab.y);
    }
    vec2 grad = pn / safe_ab;
    return (len - 1.0) * len / max(length(grad), 1e-5);
}

void main() {
    vec2 p = (v_uv - 0.5) * u_size;
    float d = u_is_ellipse > 0.5
        ? sdEllipseApprox(p, u_size * 0.5)
        : sdRoundBox(p, u_size * 0.5, u_radius);
    float aa = 0.85 / max(u_zoom, 0.01);
    float mask = 1.0 - smoothstep(-aa, aa, d);

    vec2 cover_uv = (v_uv - 0.5) * u_uv_scale + 0.5;
    vec4 tex = texture(u_tex, cover_uv);
    float factor = u_opacity * mask;
    outColor = vec4(tex.rgb * factor, tex.a * factor);
}
"#;
