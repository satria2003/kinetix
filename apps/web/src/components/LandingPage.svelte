<script lang="ts">
  import { onMount } from 'svelte';
  import {
    LANDING_PALETTES,
    mountLandingThreeScene,
    type LandingPaletteId,
    type LandingSceneController,
    type LandingTelemetry
  } from '../engine/landingScene';

  interface Props {
    theme: 'dark' | 'light';
    onToggleTheme: () => void;
    onOpenDashboard: () => void;
    onQuickStartEditor: () => void;
  }

  let { theme, onToggleTheme, onOpenDashboard, onQuickStartEditor }: Props = $props();

  let canvasEl: HTMLCanvasElement;
  let scrollEl: HTMLDivElement;
  let sceneCtrl: LandingSceneController | null = null;

  let explodeVal = $state(62);
  let wireframeOn = $state(false);
  let autoSpinOn = $state(true);
  let activePalette = $state<LandingPaletteId>('prism');
  let morphLabel = $state('Galaxy Vortex');
  let activeChapter = $state(0);
  let telemetry = $state<LandingTelemetry>({
    fps: 60,
    particles: 7746,
    palette: 'prism',
    activeChapter: 0
  });

  const paletteIds: LandingPaletteId[] = ['prism', 'cyber', 'sunset', 'aurora'];
  const chapters = [
    { id: '01', name: '3D UI Sculpture' },
    { id: '02', name: 'GPU Swarm Engine' },
    { id: '03', name: 'AI Neural MCP' },
    { id: '04', name: '3D Multi-Device' },
    { id: '05', name: 'Warp Portal' }
  ];

  onMount(() => {
    sceneCtrl = mountLandingThreeScene(canvasEl, theme, activePalette, (t) => {
      telemetry = t;
      activeChapter = t.activeChapter;
    });
    return () => {
      sceneCtrl?.dispose();
      sceneCtrl = null;
    };
  });

  $effect(() => {
    sceneCtrl?.setTheme(theme);
  });

  function handleExplodeChange(val: number) {
    explodeVal = val;
    sceneCtrl?.setExplode(val / 100);
  }

  function toggleWireframe() {
    wireframeOn = !wireframeOn;
    sceneCtrl?.setWireframe(wireframeOn);
  }

  function toggleAutoSpin() {
    autoSpinOn = !autoSpinOn;
    sceneCtrl?.setAutoSpin(autoSpinOn);
  }

  function selectPalette(id: LandingPaletteId) {
    activePalette = id;
    sceneCtrl?.setPalette(id);
  }

  function handleCycleMorph() {
    if (!sceneCtrl) return;
    morphLabel = sceneCtrl.cycleMorphMode();
  }

  function handleScroll() {
    if (!scrollEl || !sceneCtrl) return;
    const maxScroll = Math.max(1, scrollEl.scrollHeight - scrollEl.clientHeight);
    const p = Math.max(0, Math.min(1, scrollEl.scrollTop / maxScroll));
    sceneCtrl.setScrollProgress(p);
    activeChapter = Math.max(0, Math.min(4, Math.round(p * 4)));
  }

  function jumpToChapter(index: number) {
    if (!scrollEl) return;
    const maxScroll = Math.max(1, scrollEl.scrollHeight - scrollEl.clientHeight);
    const targetTop = (index / 4) * maxScroll;
    scrollEl.scrollTo({ top: targetTop, behavior: 'smooth' });
  }

  const pal = $derived(LANDING_PALETTES[activePalette]);
</script>

<div
  class="landing-root"
  style={`--lp-c1: ${pal.c1}; --lp-c2: ${pal.c2}; --lp-c3: ${pal.c3}; --lp-c4: ${pal.c4}; --lp-c5: ${pal.c5};`}
>
  <!-- FULLSCREEN UNIFIED 5-CHAPTER THREE.JS CANVAS -->
  <canvas bind:this={canvasEl} class="landing-three-canvas"></canvas>

  <!-- TOP NAVIGATION -->
  <header class="landing-nav">
    <div class="landing-nav-left">
      <div class="brand-mark landing-brand-prism">K</div>
      <span class="landing-brand-name">Kinetix</span>
      <span class="landing-version-tag">5 Interactive 3D Worlds • GLSL</span>
    </div>

    <div class="landing-nav-right">
      <span class="landing-telemetry-pill">
        <span class="telemetry-dot"></span>
        {telemetry.fps} FPS • {telemetry.particles.toLocaleString('id-ID')} GPU Objects
      </span>

      <button
        class="tool-btn"
        title={theme === 'dark' ? 'Mode Terang' : 'Mode Gelap'}
        onclick={onToggleTheme}
      >
        {#if theme === 'dark'}
          <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
            <circle cx="8" cy="8" r="3" />
            <path d="M8 1.5v1.8M8 12.7v1.8M1.5 8h1.8M12.7 8h1.8M3.4 3.4l1.3 1.3M11.3 11.3l1.3 1.3M12.6 3.4l-1.3 1.3M4.7 11.3l-1.3 1.3" />
          </svg>
        {:else}
          <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
            <path d="M13.2 10.1A5.5 5.5 0 015.9 2.8a5.5 5.5 0 107.3 7.3z" />
          </svg>
        {/if}
      </button>

      <button class="action-btn" onclick={onOpenDashboard}>Dashboard</button>
      <button class="landing-btn-prism-sm" onclick={onQuickStartEditor}>
        Buka Studio
      </button>
    </div>
  </header>

  <!-- FLOATING RIGHT-SIDE 3D CHAPTER NAVIGATOR RAIL -->
  <nav class="landing-chapter-rail" aria-label="3D Showcase Chapters">
    {#each chapters as ch, i}
      <button
        class={['chapter-rail-btn', activeChapter === i && 'active']}
        onclick={() => jumpToChapter(i)}
        title={`${ch.id} — ${ch.name}`}
      >
        <span class="chapter-rail-label">{ch.id} {ch.name}</span>
        <span class="chapter-rail-dot"></span>
      </button>
    {/each}
  </nav>

  <!-- PERSISTENT FLOATING 3D PLAYGROUND DOCK (Works across all 5 Chapters!) -->
  <div class="landing-floating-dock-wrap">
    <div class="landing-3d-dock">
      <div class="dock-palette-group" title="Ganti Palet Warna Semua Dunia 3D">
        {#each paletteIds as pid}
          <button
            class={['dock-palette-btn', activePalette === pid && 'active']}
            onclick={() => selectPalette(pid)}
          >
            <span
              class="palette-swatch-mini"
              style={`background: linear-gradient(135deg, ${LANDING_PALETTES[pid].c1}, ${LANDING_PALETTES[pid].c2}, ${LANDING_PALETTES[pid].c3});`}
            ></span>
            {LANDING_PALETTES[pid].label}
          </button>
        {/each}
      </div>

      <div class="dock-sep"></div>

      {#if activeChapter === 0}
        <div class="dock-control">
          <span class="dock-label">Explode Z</span>
          <input
            type="range"
            min="0"
            max="130"
            value={explodeVal}
            oninput={(e) => handleExplodeChange(Number((e.currentTarget as HTMLInputElement).value))}
          />
          <span class="dock-val">{explodeVal}%</span>
        </div>
      {:else if activeChapter === 1}
        <button class="landing-btn-prism-sm" onclick={handleCycleMorph}>
          Morph 3D: {morphLabel}
        </button>
      {/if}

      <button
        class={['dock-toggle-btn', autoSpinOn && 'active']}
        onclick={toggleAutoSpin}
      >
        Auto-Orbit
      </button>

      <button
        class={['dock-toggle-btn', wireframeOn && 'active']}
        onclick={toggleWireframe}
      >
        Wireframe
      </button>

      <button
        class="landing-btn-burst"
        onclick={() => sceneCtrl?.triggerShockwave()}
      >
        Burst &amp; Shockwave
      </button>
    </div>
  </div>

  <!-- 5-CHAPTER FULL-VIEWPORT SCROLLABLE JOURNEY -->
  <div class="landing-scroll" bind:this={scrollEl} onscroll={handleScroll}>
    <!-- CHAPTER 01: HERO — 3D EXPLODED UI SCULPTURE & AURORA WAVE -->
    <section class="landing-chapter ch-left">
      <div class="landing-hero-copy">
        <div class="landing-eyebrow-pill">
          <span class="eyebrow-dot"></span>
          CHAPTER 01 • RUST + WASM + CUSTOM GLSL
        </div>
        <h1 class="landing-h1">
          Desain UI/UX di <span class="landing-h1-prism">Kecepatan GPU.</span>
        </h1>
        <p class="landing-lead">
          Studio desain vektor berbasis <strong>Rust → WASM</strong> dengan kanvas WebGL2
          <strong>300.000+ node</strong>, <em>Declarative Code DSL</em> untuk AI Agent (MCP), dan
          Play Demo lintas perangkat.
        </p>

        <div class="landing-cta-row">
          <button class="landing-btn-primary landing-btn-prism" onclick={onOpenDashboard}>
            Buka Dashboard
          </button>
          <button class="landing-btn-secondary" onclick={onQuickStartEditor}>
            Langsung ke Editor
          </button>
          <button class="landing-btn-secondary" onclick={() => jumpToChapter(1)}>
            Jelajahi 5 Dunia 3D ↓
          </button>
        </div>
      </div>
    </section>

    <!-- CHAPTER 02: RUST GPU ENGINE — 2,400-INSTANCE MORPHING SWARM -->
    <section class="landing-chapter ch-right">
      <div class="landing-chapter-card card-c1">
        <span class="feature-num">CHAPTER 02 / RUST + WEBGL2 INSTANCING</span>
        <h2 class="landing-h2">
          <span class="landing-h1-prism">300.000+ Node</span> Tanpa Stutter.
        </h2>
        <p class="landing-lead">
          Di sebelah kiri adalah <strong>2.400 voxel 3D InstancedMesh</strong> yang bermorfosis
          real-time di GPU — memvisualisasikan <em>Dense Arena Scene Graph</em>,
          <strong>Spatial Hash Grid O(1)</strong>, dan <strong>Persistent VRAM VBO</strong> milik
          Kinetix.
        </p>
        <div class="chapter-stat-row">
          <div class="chapter-stat">
            <strong>0.004 ms</strong>
            <span>Pan &amp; Zoom</span>
          </div>
          <div class="chapter-stat">
            <strong>0.07 ms</strong>
            <span>O(1) Hit-Test</span>
          </div>
          <div class="chapter-stat">
            <strong>144 FPS</strong>
            <span>Zero Re-Upload</span>
          </div>
        </div>
        <div class="landing-cta-row">
          <button class="landing-btn-primary landing-btn-prism" onclick={handleCycleMorph}>
            Morph Formasi 3D ({morphLabel}) ↻
          </button>
        </div>
      </div>
    </section>

    <!-- CHAPTER 03: CODE DSL & AI AGENT — 3D NEURAL CONSTELLATION -->
    <section class="landing-chapter ch-left">
      <div class="landing-chapter-card card-c2">
        <span class="feature-num">CHAPTER 03 / CODE DSL &amp; MCP AI AGENT</span>
        <h2 class="landing-h2">
          Desain Lewat <span class="landing-h1-prism">Kode &amp; AI Agent.</span>
        </h2>
        <p class="landing-lead">
          Tulis antarmuka dengan <strong>Declarative UI DSL</strong> + <em>2-Pass Auto-Layout</em>,
          atau hubungkan <strong>VS Code &amp; Antigravity Agent</strong> langsung ke kanvas via
          WebSocket MCP Bridge — seperti konstelasi neural 3D di sebelah kanan.
        </p>
        <pre class="chapter-code-preview"><code>frame "Hero" w=420 h=auto layout=column gap=16 &#123;
  card "KPI" w=fill fill=#00e5ff radius=12
  row "Actions" justify=between &#123;
    rect "CTA" w=140 h=40 link_to="Checkout"
  &#125;
&#125;</code></pre>
      </div>
    </section>

    <!-- CHAPTER 04: PLAY DEMO — 3D FLOATING MULTI-DEVICE CAROUSEL -->
    <section class="landing-chapter ch-right">
      <div class="landing-chapter-card card-c3">
        <span class="feature-num">CHAPTER 04 / MULTI-DEVICE PLAY DEMO</span>
        <h2 class="landing-h2">
          Presentasi Interaktif <span class="landing-h1-prism">Lintas Layar.</span>
        </h2>
        <p class="landing-lead">
          Hubungkan tombol ke layar tujuan dengan panah prototipe, lalu uji langsung di dalam
          bingkai <strong>iPhone 16 Pro</strong>, <strong>Galaxy S24</strong>,
          <strong>iPad Pro</strong>, hingga <strong>Monitor Desktop 27&quot;</strong> — persis
          seperti galeri perangkat 3D yang mengambang di sebelah kiri.
        </p>
        <div class="chapter-stat-row">
          <div class="chapter-stat">
            <strong>iPhone / Galaxy</strong>
            <span>Mobile Mockup</span>
          </div>
          <div class="chapter-stat">
            <strong>iPad Pro 11&quot;</strong>
            <span>Tablet Frame</span>
          </div>
          <div class="chapter-stat">
            <strong>24&quot; – 27&quot;</strong>
            <span>Desktop Chrome</span>
          </div>
        </div>
      </div>
    </section>

    <!-- CHAPTER 05: FINALE — HYPER-SPEED CHROMATIC WORMHOLE PORTAL -->
    <section class="landing-chapter ch-center">
      <div class="landing-portal-card">
        <div class="landing-eyebrow-pill" style="align-self: center;">
          <span class="eyebrow-dot"></span>
          CHAPTER 05 • ENTER THE WORKSPACE
        </div>
        <h2 class="landing-h1" style="text-align: center;">
          Siap Membangun <span class="landing-h1-prism">Masa Depan UI?</span>
        </h2>
        <p class="landing-lead" style="text-align: center; max-width: 520px;">
          Masuk ke Dashboard proyek bergaya Figma atau langsung lompat ke Canvas Studio bertenaga
          Rust + WebAssembly sekarang juga.
        </p>
        <div class="landing-cta-row" style="justify-content: center;">
          <button class="landing-btn-primary landing-btn-prism" onclick={onOpenDashboard}>
            Masuk ke Dashboard -&gt;
          </button>
          <button class="landing-btn-secondary" onclick={onQuickStartEditor}>
            Buka Canvas Editor
          </button>
          <button class="landing-btn-secondary" onclick={() => jumpToChapter(0)}>
            Kembali ke Atas ↑
          </button>
        </div>
      </div>
    </section>
  </div>
</div>
