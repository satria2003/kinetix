# Kinetix — UI/UX Design Studio (Rust + WebAssembly + WebGL2 + Svelte 5 + Three.js)

Editor desain UI/UX bergaya Figma dengan arsitektur hybrid berperforma tinggi:
- **Core Design Engine (`crates/core-engine`):** 100% Pure Rust tanpa dependensi eksternal (Scene Graph, Frame & Children auto-reparenting, Smart Snap Guides, Hit-Testing, Marquee Selection, Alignment, Undo/Redo, SVG & JSON Exporter).
- **WASM & GPU Shaders (`crates/wasm-bridge`):** Zero-copy WebAssembly Linear Memory + Custom GLSL ES 3.00 WebGL2 Shaders (Infinite Adaptive Grid + Instanced SDF Shapes & Drop Shadows + HiDPI Text Texture Cache).
- **Studio UI (`apps/web`):** Svelte 5 + Vite + TypeScript (tanpa React).

## Cara Menjalankan

1. **Kompilasi Rust ke WebAssembly (`.wasm`):**
   ```powershell
   npm run build:wasm
   ```
2. **Jalankan Dev Server Svelte + Vite:**
   ```powershell
   npm run dev
   ```
3. Buka `http://localhost:5173` di browser.

## Panduan Belajar Rust
Baca **[LEARNING_RUST.md](./LEARNING_RUST.md)** untuk penjelasan konsep Rust yang digunakan langsung di dalam proyek ini.
