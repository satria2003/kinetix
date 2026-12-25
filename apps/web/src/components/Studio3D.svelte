<script lang="ts">
  import { onMount } from 'svelte';
  import {
    mountStudio3DEditor,
    type MaterialPresetId,
    type Primitive3DKind,
    type Scene3DObjectDto,
    type Studio3DController,
    type Studio3DSnapshot,
    type StudioEnvId
  } from '../engine/studio3d';

  interface Props {
    theme: 'dark' | 'light';
    onToggleTheme: () => void;
    onBackDashboard: () => void;
    onSwitchMode: (mode: 'design' | 'slides' | '3d') => void;
  }

  let { theme, onToggleTheme, onBackDashboard, onSwitchMode }: Props = $props();

  let canvasEl: HTMLCanvasElement;
  let ctrl: Studio3DController | null = null;
  let snap = $state<Studio3DSnapshot>({
    objects: [],
    selectedId: null,
    env: 'studio-dark',
    playing: true,
    showGrid: true
  });

  const PRIMITIVES: { kind: Primitive3DKind; label: string }[] = [
    { kind: 'box', label: 'Cube' },
    { kind: 'sphere', label: 'Sphere' },
    { kind: 'cylinder', label: 'Cylinder' },
    { kind: 'cone', label: 'Cone' },
    { kind: 'torus', label: 'Torus' },
    { kind: 'torusknot', label: 'Knot' },
    { kind: 'icosahedron', label: 'Prism' }
  ];

  const MAT_PRESETS: { id: MaterialPresetId; label: string }[] = [
    { id: 'glossy', label: 'Glossy' },
    { id: 'matte', label: 'Matte' },
    { id: 'metallic', label: 'Metallic' },
    { id: 'glass', label: 'Glass' },
    { id: 'neon', label: 'Neon' },
    { id: 'wireframe', label: 'Wire' }
  ];

  const ENVS: { id: StudioEnvId; label: string }[] = [
    { id: 'studio-dark', label: 'Studio Dark' },
    { id: 'studio-light', label: 'Studio Light' },
    { id: 'cyber', label: 'Cyber Neon' },
    { id: 'sunset', label: 'Sunset Warm' },
    { id: 'mint', label: 'Mint Clean' }
  ];

  const SWATCHES = ['#00d2ff', '#ff2e93', '#ffb800', '#10b981', '#7c4dff', '#f43f5e', '#ffffff', '#252a42'];

  let selectedObj = $derived<Scene3DObjectDto | null>(
    snap.objects.find((o) => o.id === snap.selectedId) ?? null
  );

  onMount(() => {
    ctrl = mountStudio3DEditor(canvasEl, theme, (nextSnap) => {
      snap = nextSnap;
    });
    return () => {
      ctrl?.dispose();
      ctrl = null;
    };
  });

  function updateVec(
    field: 'pos' | 'rotDeg' | 'scale',
    axisIdx: 0 | 1 | 2,
    raw: string
  ) {
    if (!selectedObj || !ctrl) return;
    const n = Number(raw);
    if (!Number.isFinite(n)) return;
    const next: [number, number, number] = [...selectedObj[field]];
    next[axisIdx] = field === 'scale' ? Math.max(0.05, n) : n;
    ctrl.updateObject(selectedObj.id, { [field]: next });
  }

  function handleExportPng() {
    if (!ctrl) return;
    const url = ctrl.exportPngDataUrl();
    const a = document.createElement('a');
    a.href = url;
    a.download = 'kinetix_3d_scene.png';
    a.click();
  }

  function handleExportObj() {
    if (!ctrl) return;
    const obj = ctrl.exportObjText();
    const blob = new Blob([obj], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'kinetix_3d_scene.obj';
    a.click();
    URL.revokeObjectURL(url);
  }
</script>

<div class="studio-shell">
  <!-- TOP 3D STUDIO TOOLBAR -->
  <header class="topbar">
    <div class="topbar-group">
      <div class="brand-badge">
        <button class="brand-home-btn" title="Kembali ke Dashboard" onclick={onBackDashboard}>
          <div class="brand-mark">K</div>
        </button>
        <span style="font-size: 12px; font-weight: 600; color: var(--text-strong); padding: 0 4px;">
          3D Studio
        </span>
      </div>

      <div class="mode-switch" title="Beralih antara Design, Slides & 3D Studio">
        <button class="mode-switch-btn" onclick={() => onSwitchMode('design')}>Design</button>
        <button class="mode-switch-btn" onclick={() => onSwitchMode('slides')}>Slides</button>
        <button class="mode-switch-btn active" onclick={() => onSwitchMode('3d')}>3D</button>
      </div>

      <div class="tool-strip">
        {#each PRIMITIVES as p}
          <button
            class="tool-btn"
            title={`Tambah ${p.label} 3D`}
            onclick={() => ctrl?.addPrimitive(p.kind)}
          >
            <span>+ {p.label}</span>
          </button>
        {/each}
      </div>
    </div>

    <div class="topbar-group">
      <button
        class={['action-btn', snap.playing && 'toggle-on']}
        onclick={() => ctrl?.setPlaying(!snap.playing)}
      >
        {snap.playing ? 'Pause Motion' : 'Play Motion'}
      </button>
      <button
        class={['action-btn', snap.showGrid && 'toggle-on']}
        onclick={() => ctrl?.setShowGrid(!snap.showGrid)}
      >
        Grid
      </button>
      <button class="action-btn" onclick={() => ctrl?.resetCamera()}>Reset View</button>
    </div>

    <div class="topbar-group">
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
      <button class="action-btn" title="Ekspor model 3D Wavefront .OBJ (Blender / Cinema4D / Unity)" onclick={handleExportObj}>
        Export .OBJ
      </button>
      <button class="action-btn primary" onclick={handleExportPng}>Export PNG</button>
    </div>
  </header>

  <!-- 3-COLUMN 3D WORKSPACE -->
  <div class="workspace-body">
    <!-- LEFT: 3D SCENE OUTLINER -->
    <aside class="sidebar-left">
      <div class="panel-header">
        <span>Scene Objects ({snap.objects.length})</span>
      </div>
      <div class="layer-list">
        {#each snap.objects as obj (obj.id)}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class={[
              'layer-row',
              obj.id === snap.selectedId && 'selected',
              !obj.visible && 'hidden-layer'
            ]}
            style="padding-left: 8px;"
            onclick={() => ctrl?.select(obj.id)}
          >
            <span
              class="studio3d-swatch-dot"
              style={`background: ${obj.color};`}
            ></span>
            <span class="layer-name">{obj.name}</span>
            <div class={['layer-mini-actions', !obj.visible && 'active-flag']}>
              <button
                class="icon-btn-tiny"
                title={obj.visible ? 'Hide' : 'Show'}
                onclick={(e) => {
                  e.stopPropagation();
                  ctrl?.updateObject(obj.id, { visible: !obj.visible });
                }}
              >
                <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2">
                  <path d="M1.2 6s1.8-3.2 4.8-3.2S10.8 6 10.8 6s-1.8 3.2-4.8 3.2S1.2 6 1.2 6z" />
                  <circle cx="6" cy="6" r="1.2" />
                  {#if !obj.visible}
                    <path d="M2 10L10 2" />
                  {/if}
                </svg>
              </button>
            </div>
          </div>
        {/each}
      </div>
    </aside>

    <!-- CENTER: INTERACTIVE 3D VIEWPORT -->
    <main class="canvas-stage">
      <canvas bind:this={canvasEl} class="webgl-canvas"></canvas>
      <div class="studio3d-hint-pill">
        Drag ruang kosong: Orbit 360° • Shift+Drag: Pan • Drag objek: Pindah • Scroll: Zoom
      </div>
    </main>

    <!-- RIGHT: 3D MATERIAL, TRANSFORM & LIGHTING INSPECTOR -->
    <aside class="sidebar-right">
      <div class="panel-header">
        <span>3D Inspector</span>
      </div>

      <!-- Environment Lighting -->
      <div class="inspector-section">
        <div class="section-title-row">
          <span>Environment</span>
        </div>
        <label class="prop-field">
          <select
            value={snap.env}
            onchange={(e) => ctrl?.setEnv((e.currentTarget as HTMLSelectElement).value as StudioEnvId)}
          >
            {#each ENVS as env}
              <option value={env.id}>{env.label}</option>
            {/each}
          </select>
        </label>
      </div>

      {#if selectedObj}
        <!-- Name -->
        <div class="inspector-section">
          <div class="section-title-row">
            <span>Object</span>
            <span style="font-weight:400">{selectedObj.kind}</span>
          </div>
          <label class="prop-field">
            <input
              type="text"
              value={selectedObj.name}
              onchange={(e) =>
                ctrl?.updateObject(selectedObj.id, {
                  name: (e.currentTarget as HTMLInputElement).value
                })}
            />
          </label>
        </div>

        <!-- Transform -->
        <div class="inspector-section">
          <div class="section-title-row">
            <span>Position (X / Y / Z)</span>
          </div>
          <div class="prop-grid-3">
            <label class="prop-field">
              <span class="prop-label">X</span>
              <input
                type="number"
                step="0.1"
                value={Number(selectedObj.pos[0].toFixed(2))}
                onchange={(e) => updateVec('pos', 0, (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
            <label class="prop-field">
              <span class="prop-label">Y</span>
              <input
                type="number"
                step="0.1"
                value={Number(selectedObj.pos[1].toFixed(2))}
                onchange={(e) => updateVec('pos', 1, (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
            <label class="prop-field">
              <span class="prop-label">Z</span>
              <input
                type="number"
                step="0.1"
                value={Number(selectedObj.pos[2].toFixed(2))}
                onchange={(e) => updateVec('pos', 2, (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
          </div>

          <div class="section-title-row" style="margin-top: 2px;">
            <span>Rotation (Deg)</span>
          </div>
          <div class="prop-grid-3">
            <label class="prop-field">
              <span class="prop-label">X</span>
              <input
                type="number"
                step="5"
                value={Math.round(selectedObj.rotDeg[0])}
                onchange={(e) => updateVec('rotDeg', 0, (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
            <label class="prop-field">
              <span class="prop-label">Y</span>
              <input
                type="number"
                step="5"
                value={Math.round(selectedObj.rotDeg[1])}
                onchange={(e) => updateVec('rotDeg', 1, (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
            <label class="prop-field">
              <span class="prop-label">Z</span>
              <input
                type="number"
                step="5"
                value={Math.round(selectedObj.rotDeg[2])}
                onchange={(e) => updateVec('rotDeg', 2, (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
          </div>

          <div class="section-title-row" style="margin-top: 2px;">
            <span>Scale</span>
          </div>
          <div class="prop-grid-3">
            <label class="prop-field">
              <span class="prop-label">X</span>
              <input
                type="number"
                step="0.1"
                min="0.1"
                value={Number(selectedObj.scale[0].toFixed(2))}
                onchange={(e) => updateVec('scale', 0, (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
            <label class="prop-field">
              <span class="prop-label">Y</span>
              <input
                type="number"
                step="0.1"
                min="0.1"
                value={Number(selectedObj.scale[1].toFixed(2))}
                onchange={(e) => updateVec('scale', 1, (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
            <label class="prop-field">
              <span class="prop-label">Z</span>
              <input
                type="number"
                step="0.1"
                min="0.1"
                value={Number(selectedObj.scale[2].toFixed(2))}
                onchange={(e) => updateVec('scale', 2, (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
          </div>
        </div>

        <!-- PBR Material & Presets -->
        <div class="inspector-section">
          <div class="section-title-row">
            <span>Material</span>
          </div>
          <div class="prop-grid-3">
            {#each MAT_PRESETS as mp}
              <button
                class="mini-btn"
                onclick={() => ctrl?.applyMaterialPreset(selectedObj.id, mp.id)}
              >
                {mp.label}
              </button>
            {/each}
          </div>

          <div class="color-row">
            <input
              class="color-swatch-input"
              type="color"
              value={selectedObj.color}
              oninput={(e) =>
                ctrl?.updateObject(selectedObj.id, {
                  color: (e.currentTarget as HTMLInputElement).value
                })}
            />
            <label class="prop-field" style="flex: 1;">
              <input
                type="text"
                value={selectedObj.color}
                onchange={(e) =>
                  ctrl?.updateObject(selectedObj.id, {
                    color: (e.currentTarget as HTMLInputElement).value
                  })}
              />
            </label>
          </div>
          <div class="palette-dots">
            {#each SWATCHES as hex}
              <button
                class="palette-dot"
                style={`background: ${hex};`}
                title={hex}
                onclick={() => ctrl?.updateObject(selectedObj.id, { color: hex })}
              ></button>
            {/each}
          </div>

          <label class="prop-field">
            <span class="prop-label">Metal</span>
            <input
              type="range"
              min="0"
              max="100"
              value={Math.round(selectedObj.metalness * 100)}
              oninput={(e) =>
                ctrl?.updateObject(selectedObj.id, {
                  metalness: Number((e.currentTarget as HTMLInputElement).value) / 100
                })}
            />
          </label>
          <label class="prop-field">
            <span class="prop-label">Rough</span>
            <input
              type="range"
              min="0"
              max="100"
              value={Math.round(selectedObj.roughness * 100)}
              oninput={(e) =>
                ctrl?.updateObject(selectedObj.id, {
                  roughness: Number((e.currentTarget as HTMLInputElement).value) / 100
                })}
            />
          </label>
          <label class="prop-field">
            <span class="prop-label">Glow</span>
            <input
              type="range"
              min="0"
              max="100"
              value={Math.round(selectedObj.emissiveIntensity * 100)}
              oninput={(e) =>
                ctrl?.updateObject(selectedObj.id, {
                  emissiveIntensity: Number((e.currentTarget as HTMLInputElement).value) / 100
                })}
            />
          </label>
        </div>

        <!-- Motion / Animation -->
        <div class="inspector-section">
          <div class="section-title-row">
            <span>Motion</span>
          </div>
          <div class="prop-grid-3">
            <button
              class={['mini-btn', selectedObj.animSpin && 'active']}
              onclick={() => ctrl?.updateObject(selectedObj.id, { animSpin: !selectedObj.animSpin })}
            >
              Spin
            </button>
            <button
              class={['mini-btn', selectedObj.animFloat && 'active']}
              onclick={() => ctrl?.updateObject(selectedObj.id, { animFloat: !selectedObj.animFloat })}
            >
              Float
            </button>
            <button
              class={['mini-btn', selectedObj.animPulse && 'active']}
              onclick={() => ctrl?.updateObject(selectedObj.id, { animPulse: !selectedObj.animPulse })}
            >
              Pulse
            </button>
          </div>
        </div>

        <!-- Actions -->
        <div class="inspector-section">
          <div class="prop-grid-2">
            <button class="action-btn" onclick={() => ctrl?.duplicateSelected()}>Duplicate</button>
            <button
              class="action-btn"
              style="color: var(--status-err);"
              onclick={() => ctrl?.deleteSelected()}
            >
              Delete
            </button>
          </div>
        </div>
      {:else}
        <div class="inspector-section">
          <p style="color: var(--text-muted); font-size: 11px; line-height: 1.5;">
            Klik objek 3D di kanvas atau di daftar kiri untuk mengatur posisi, rotasi, skala, material PBR, dan animasi.
          </p>
        </div>
      {/if}
    </aside>
  </div>
</div>
