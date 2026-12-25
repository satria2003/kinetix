# Kinetix

**Kinetix** adalah studio desain UI/UX bergaya Figma berkecepatan GPU yang dibangun dengan arsitektur *hybrid*: **Rust + WebAssembly (WASM) + WebGL2** untuk *core engine*, **Svelte 5 + TypeScript** untuk antarmuka studio, **Three.js + Custom GLSL Shaders** untuk *landing showcase*, serta **MCP Server** agar AI Agent (VS Code / Antigravity) dapat membaca dan mendesain langsung di kanvas secara *real-time*.

---

## Fitur Utama

### 1. Core Design Engine Berkecepatan GPU (`Rust → WASM + WebGL2`)
- **300.000+ Node Tanpa Stutter:** *Dense Arena Scene Graph* (`Vec<Node>`) murni Rust (tanpa dependensi crate eksternal) dengan **O(1) Spatial Hash Grid** untuk *hit-testing* & *smart snap guides*.
- **Persistent VRAM VBO:** Buffer geometri di VRAM hanya di-upload saat scene berubah (`0` upload ulang saat *pan*, *zoom*, maupun *hover*).
- **Custom GLSL ES 3.00 Shaders:** *Infinite Adaptive Grid* (Dark & Light), *Instanced Uber SDF Shapes & Drop Shadows*, *HiDPI Text Quads*, serta *Rounded / Ellipse Cover-Fit Image Quads*.
- **Virtualized Layer Tree:** Panel Layers hanya me-render ~45 baris DOM yang terlihat di layar meskipun kanvas berisi ratusan ribu node.

### 2. Studio Editor Bergaya Figma (`Svelte 5`)
- **Alat Lengkap:** Select (`V`), Frame (`F`), Rectangle (`R`), Ellipse (`O`), Line (`L`), Text (`T`), Image (`I` — mendukung *picker*, *Drag & Drop*, dan *Paste* `Ctrl+V`), serta Hand (`H` / `Space+Drag`).
- **Fill Solid & Image:** Setiap shape maupun frame mendukung pengisian warna solid maupun gambar (*cover-fit clipping*).
- **Inspector Accordion & Context Menu:** Panel properti dapat di-*collapse/expand* (`Layout`, `Fill`, `Stroke`, `Shadow`, `Text`, `Prototype`), dilengkapi klik-kanan *context menu*, pencarian layer (`Search layers...`), *Dark & Light Mode*, serta ekspor **JSON, SVG 1.1, dan PNG**.
- **Play Demo Lintas Perangkat:** Hubungkan tombol ke layar tujuan dengan panah prototipe, lalu presentasikan langsung di dalam bingkai **iPhone 16 Pro / SE**, **Galaxy S24**, **Pixel 9**, **iPad Pro 11"**, **Laptop 13"–15"**, hingga **Monitor 24"–27"**.

### 3. Outer Dashboard Workspace
- Manajemen proyek ala Figma (`Recents`, `Drafts`, `Starred`, `Trash`), pencarian file, tampilan **Grid / List**, *Starter Templates*, *inline rename*, duplikasi, serta *auto-save* ke `localStorage` lengkap dengan *thumbnail* SVG otomatis dari Rust.

### 4. Code-First DSL & AI Agent Integration (MCP)
- **Declarative UI DSL:** Tulis desain lewat kode (`frame`, `card`, `row`, `column`, `rect`, `ellipse`, `text`) lengkap dengan *2-Pass Auto-Layout* (`w=fill`, `h=auto`, `gap`, `padding`, `justify=between`) dan dekompilasi dua arah (**Canvas ↔ Code**).
- **Zero-Dependency MCP Server (`apps/mcp-server`):** Hubungkan **VS Code Copilot / Antigravity / Claude** ke kanvas Kinetix yang sedang terbuka via WebSocket Bridge (`ws://127.0.0.1:43110`).
- **Browser Runtime SDK:** Akses langsung lewat `window.kinetix` (`runCode`, `toCode`, `execOps`, `getState`, `exportSvg`).

### 5. Interactive 5-Chapter Three.js Landing Page
- 5 dunia 3D dalam satu kanvas WebGL *scroll-driven* (144 FPS): **3D Exploded UI Sculpture & Aurora Wave Field**, **2.400-Instance Morphing GPU Swarm** (*Galaxy Vortex ↔ Spatial Hash Cube ↔ DNA Helix*), **AI Neural Constellation**, **3D Multi-Device Carousel**, dan **Hyper-Speed Chromatic Wormhole Portal** dengan 4 palet warna (*Prism*, *Cyber*, *Sunset*, *Aurora*).

---

## Arsitektur Monorepo

```text
kinetix/
├── crates/
│   ├── core-engine/       # 100% Pure Rust (Scene Graph, Spatial Hash, Auto-Layout DSL, History, SVG/JSON)
│   └── wasm-bridge/       # Zero-copy WASM FFI + GLSL ES 3.00 WebGL2 Shaders
├── apps/
│   ├── web/               # Svelte 5 + Vite + TypeScript + Three.js Studio UI
│   └── mcp-server/        # Zero-dependency Node.js MCP Stdio Server + WebSocket Bridge
├── scripts/               # Build WASM (@yowasp/clang), benchmark WASM, dan tes end-to-end MCP
├── .vscode/mcp.json       # Konfigurasi MCP siap pakai untuk VS Code
├── mcp_config.example.json# Contoh konfigurasi MCP untuk Antigravity / Claude
└── LEARNING_RUST.md       # Panduan belajar Rust lewat kode nyata proyek ini
```

---

## Cara Menjalankan

### Prasyarat
- **Node.js** 18+
- **Rust** (`rustup` + target `wasm32-unknown-unknown`) — hanya dibutuhkan jika ingin memodifikasi kode Rust (`wasm_bridge.wasm` hasil kompilasi sudah disertakan di `apps/web/public/`).

### 1. Instal Dependensi
```bash
npm install
npm --prefix apps/web install
```

### 2. Kompilasi Rust ke WebAssembly (Opsional jika mengubah `crates/`)
```bash
npm run build:wasm
```

### 3. Jalankan Dev Server
```bash
npm run dev
```
Buka `http://localhost:5173` di browser.

### 4. Pengujian & Build Produksi
```bash
npm run test:wasm          # Benchmark 10.000+ node, DSL Auto-Layout, & Agent RPC
npm run test:mcp           # Tes end-to-end MCP Server + WebSocket Bridge
npm --prefix apps/web run build
```

---

## Menghubungkan AI Agent (MCP)
Konfigurasi siap pakai sudah tersedia di [`.vscode/mcp.json`](./.vscode/mcp.json) dan [`mcp_config.example.json`](./mcp_config.example.json):
```json
{
  "mcpServers": {
    "kinetix": {
      "command": "node",
      "args": ["apps/mcp-server/index.mjs"]
    }
  }
}
```
Saat tab browser **Kinetix** terbuka, indikator `mcp: connected` di pojok kiri bawah editor akan aktif dan AI Agent dapat langsung membaca maupun menggambar di kanvas.

---

## Panduan Belajar Rust
Baca **[LEARNING_RUST.md](./LEARNING_RUST.md)** untuk panduan terstruktur mempelajari konsep Rust (*Ownership*, *Arena Pattern*, *Spatial Hashing*, *FFI Linear Memory*) langsung dari kode sumber Kinetix.
