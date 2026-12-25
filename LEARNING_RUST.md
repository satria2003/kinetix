# Panduan Belajar Rust Lewat Proyek Kinetix

Selamat datang di **Kinetix**! Dokumen ini dibuat khusus sebagai panduan belajar **Rust + WebAssembly + WebGL2** dari nol menggunakan kode nyata yang ada di repositori ini.

---

## 1. Peta Arsitektur Monorepo

```text
simple_desain/
├── crates/
│   ├── core-engine/          # 100% Pure Rust (tanpa ketergantungan browser/JS)
│   │   └── src/
│   │       ├── model.rs      # Tipe data: Node, Color, Rect, Viewport, Tool
│   │       ├── scene.rs      # Pohon dokumen (Scene Graph), Frame & Children, Demo UI
│   │       ├── spatial.rs    # Hit-testing (klik/rotasi/ellipse) & Smart Snap Guides
│   │       ├── history.rs    # Sistem Undo & Redo berbasis snapshot
│   │       ├── render_list.rs# Frustum Viewport Culling & penyusun perintah GPU
│   │       ├── export.rs     # Generator vektor SVG 1.1 murni di Rust
│   │       ├── json.rs       # Parser & serializer JSON murni (Recursive Descent)
│   │       ├── dsl.rs        # Compiler Declarative UI DSL, 2-Pass Auto-Layout, & Decompiler
│   │       └── editor.rs     # State machine interaksi mouse, zoom, align, inspector & Agent RPC
│   │
│   └── wasm-bridge/          # Jembatan Rust -> WebAssembly (.wasm) + Shader GPU
│       └── src/
│           ├── shaders.rs    # Kode shader GPU GLSL ES 3.00 (Grid, SDF Shape/Shadow, Text)
│           └── lib.rs        # Zero-Copy Linear Memory FFI (`#[no_mangle] extern "C"`)
│
└── apps/
    └── web/                  # Svelte 5 + Vite + TypeScript (Tanpa React!)
        └── src/
            ├── engine/
            │   ├── wasmClient.ts     # Pembungkus TypeScript untuk memanggil fungsi WASM
            │   └── webglRenderer.ts  # Driver WebGL2 Instanced Rendering (60-120 FPS)
            └── App.svelte            # UI Studio ala Figma (Toolbar, Layers, Inspector)
```

---

## 2. Enam Konsep Penting Rust di Proyek Ini

### A. `struct` dan `impl` (Buka `crates/core-engine/src/model.rs`)
Di Rust tidak ada `class` atau `inheritance`. Data disimpan di `struct`, dan perilakunya (method) ditulis di blok `impl`:

```rust
pub struct Color {
    pub r: u8,   // unsigned integer 8-bit (0..=255)
    pub g: u8,
    pub b: u8,
    pub a: f32,  // float 32-bit (0.0..=1.0)
}

impl Color {
    // `&self` berarti meminjam (borrow) tanpa mengubah isi struct
    pub fn to_hex(&self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}
```

### B. `enum` & `match` (Buka `crates/core-engine/src/editor.rs`)
`enum` di Rust jauh lebih kuat dibanding TypeScript karena **setiap varian bisa menyimpan data yang berbeda** (disebut *Algebraic Data Types*):

```rust
enum Interaction {
    Idle,
    Panning { last_sx: f32, last_sy: f32 },
    Creating { node_id: NodeId, start_wx: f32, start_wy: f32 },
}
```
Saat kamu menggunakan `match`, compiler Rust **memaksa** semua kemungkinan ditangani. Kalau ada 1 varian lupa ditulis, program tidak akan mau dikompilasi — mencegah bug di runtime!

### C. Ownership & Borrowing (`&` vs `&mut`)
Ini fitur paling terkenal di Rust yang membuatnya secepat C++ tanpa Garbage Collector:
* Setiap nilai di Rust punya **satu pemilik (owner)**.
* `&Scene` = **Immutable Borrow** (boleh dibaca banyak tempat sekaligus, tidak boleh diubah).
* `&mut Scene` = **Mutable Borrow** (boleh diubah, tapi hanya boleh ada **satu** peminjam aktif pada saat yang sama).

Contoh nyata ada di `history.rs`:
```rust
pub fn undo(&mut self, scene: &mut Scene) -> bool
```
Fungsi `undo` meminjam `self` (`History`) dan `scene` secara `&mut` untuk menukar isi kanvas dengan snapshot sebelumnya.

### D. `Option<T>` & `Result<T, E>` (Selamat tinggal `null` / `undefined`!)
Di Rust **tidak ada nilai `null`**.
* Jika sesuatu bisa kosong (misalnya node punya induk `Frame` atau tidak), tipenya adalah `Option<NodeId>`:
  * `Some(id)` jika ada
  * `None` jika kosong
* Jika fungsi bisa gagal (misalnya membaca file JSON di `json.rs`), tipenya adalah `Result<Scene, String>`:
  * `Ok(scene)` jika berhasil
  * `Err(pesan_error)` jika gagal
  * Operator tanda tanya `?` otomatis mengembalikan error ke pemanggil jika gagal!

### E. Zero-Copy WebAssembly Memory (Buka `crates/wasm-bridge/src/lib.rs`)
Kenapa kanvas kita tetap mulus saat menampilkan ribuan elemen?
1. Di Rust, `WasmDesignEngine` menyusun data koordinat & warna semua elemen ke dalam `Vec<f32>` (`shape_instances`: 16 angka float per elemen).
2. Rust hanya mengirim **alamat pointer memori (`as_ptr()`)** dan **panjangnya (`len()`)** ke TypeScript.
3. Di `wasmClient.ts`, TypeScript langsung membuat view di atas RAM WebAssembly:
   ```ts
   new Float32Array(this.exports.memory.buffer, ptr, len)
   ```
   **Tidak ada proses copy objek satu per satu ke JavaScript**, lalu WebGL2 menggambarnya sekaligus dengan `gl.drawArraysInstanced`!

### F. Compiler DSL & 2-Pass Auto-Layout (Buka `crates/core-engine/src/dsl.rs`)
Salah satu keunggulan terbesar Rust adalah membuat **bahasa domain khusus (DSL)** yang sangat cepat dan aman:
1. **Tokenizer (`tokenize`)**: Memecah kode teks (`frame "Login" w=375 { ... }`) menjadi daftar `Token` lengkap dengan nomor baris untuk pesan error yang akurat.
2. **Recursive AST Parser (`DslParser`)**: Menyusun pohon elemen (`AstNode`) bersarang.
3. **2-Pass Layout Solver (`resolve_sizes` & `resolve_positions`)**:
   - *Pass 1* menghitung ukuran otomatis (`w=fill` membagi rata ruang tersisa di dalam `row`, dan `h=auto` menjumlahkan tinggi anak + `gap` + `padding`).
   - *Pass 2* menempatkan koordinat dunia `(x, y)` sesuai `items=center` atau `justify=between`.
4. **Decompiler (`export_scene_to_dsl`)**: Mengubah objek visual di kanvas kembali menjadi kode DSL bersih agar AI Agent bisa membaca isi kanvas secara hemat token!

---

## 3. Latihan Pertama untuk Belajar Modifikasi Kode Rust

Coba lakukan eksperimen kecil ini untuk merasakan alur kerja Rust → WASM:

1. **Ubah Template Awal atau Warna Palette Benchmark:**
   * Buka `crates/core-engine/src/scene.rs`, cari fungsi `spawn_stress_test` atau `with_demo_template`.
   * Ubah warna atau teksnya, lalu jalankan `npm run build:wasm` untuk mengompilasi ulang Rust ke `.wasm`!
2. **Tambah Fitur Baru (`Flip Horizontal`):**
   * Di `crates/core-engine/src/editor.rs`, tambahkan fungsi `pub fn flip_horizontal(&mut self)` yang membalik posisi objek terpilih.
   * Ekspor fungsinya dengan `#[no_mangle] pub unsafe extern "C" fn engine_flip_h(...)` di `crates/wasm-bridge/src/lib.rs`.
   * Panggil dari tombol baru di `apps/web/src/App.svelte`!

---

## 4. Roadmap Menuju Skala Besar (Fase Berikutnya)

Fondasi ini sudah memisahkan **`core-engine`** dari **`renderer`**, sehingga kamu bisa terus mengembangkan fitur kelas produksi:
1. **Fase 2 — Auto-Layout & Vector Path:**
   * Integrasi crate **`taffy`** di `core-engine` untuk fitur *Auto-Layout* (Flexbox/Grid ala Figma).
   * Integrasi Pen Tool (kurva Bezier cubic) dan Boolean Operations (Union, Subtract, Intersect).
2. **Fase 3 — Spatial Index R-Tree:**
   * Mengganti loop hit-testing linear di `spatial.rs` dengan R-Tree agar pencarian objek di dokumen 100.000+ node tetap instan ($O(\log N)$).
3. **Fase 4 — Multiplayer Kolaborasi Real-Time:**
   * Mengubah mutasi `EditorState` menjadi operasi CRDT (menggunakan **`yrs`** atau **`Loro`** di Rust) yang disinkronkan lewat WebSockets zodat banyak desainer bisa mengedit kanvas yang sama secara bersamaan.
