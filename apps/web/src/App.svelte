<script lang="ts">
  import { onMount, tick } from 'svelte';
  import Dashboard from './components/Dashboard.svelte';
  import LandingPage from './components/LandingPage.svelte';
  import { RustDesignEngine } from './engine/wasmClient';
  import { WebGl2CanvasRenderer } from './engine/webglRenderer';
  import {
    AGENT_SYSTEM_PROMPT,
    attachGlobalAgentSdk,
    CODE_TEMPLATES
  } from './engine/agentSdk';
  import {
    startMcpBrowserBridge,
    type McpBridgeHandle,
    type McpBridgeStatus
  } from './engine/mcpBridge';
  import {
    generateProjectId,
    loadProjects,
    saveProjects,
    type ProjectRecord
  } from './engine/projectStore';
  import {
    SLIDE_LAYOUTS,
    buildSlideDsl,
    buildStandaloneDeckHtml,
    buildStarterDeckDsl,
    type SlideLayoutId
  } from './engine/slideTemplates';
  import type {
    FrameItemDto,
    HotspotRectDto,
    LayerItemDto,
    ProtoLinkDto,
    ToolType,
    UiSnapshot
  } from './engine/types';

  const LAYER_ROW_HEIGHT = 28;

  let canvasEl: HTMLCanvasElement;
  let stageEl: HTMLDivElement;
  let layerListEl = $state<HTMLDivElement | undefined>(undefined);
  let fileInputEl = $state<HTMLInputElement | undefined>(undefined);
  let imageInputEl = $state<HTMLInputElement | undefined>(undefined);
  let replaceImageInputEl = $state<HTMLInputElement | undefined>(undefined);
  let isDragOverCanvas = $state(false);

  let engine = $state<RustDesignEngine | null>(null);
  let renderer: WebGl2CanvasRenderer | null = null;
  let ui = $state<UiSnapshot | null>(null);
  let visibleLayers = $state<LayerItemDto[]>([]);
  let zoomDisplay = $state(100);
  let loadError = $state<string | null>(null);

  // Screen router: Landing (Three.js 3D) -> Dashboard -> Editor
  let viewScreen = $state<'landing' | 'dashboard' | 'editor'>('landing');
  let projects = $state<ProjectRecord[]>([]);
  let activeProjectId = $state<string | null>(null);

  let editingText = $derived(ui?.editing_text ?? null);
  let primarySelected = $derived(ui?.primary_selected ?? null);
  let fillModeOverride = $state<'solid' | 'image' | null>(null);
  let lastSelectedIdForFill = -1;
  let activeFillTab = $derived<'solid' | 'image'>(
    fillModeOverride ?? (primarySelected?.image_src ? 'image' : 'solid')
  );

  let canvasCursor = $state('default');
  let spacePressed = $state(false);
  let renamingLayerId = $state<number | null>(null);
  let renameDraft = $state('');
  let layerSearch = $state('');
  let showLabMenu = $state(false);
  let studioMode = $state<'design' | 'slides'>('design');
  let showSlideLayoutMenu = $state(false);
  let activeSlideEditId = $state<number | null>(null);
  let ctxMenu = $state<{ x: number; y: number } | null>(null);
  let presentHudVisible = $state(true);
  let isBrowserFullscreen = $state(false);
  let presentHudTimer: ReturnType<typeof setTimeout> | null = null;

  // Hard-lock scroll, trackpad pan, pinch-zoom, and touch-drag during Presentation Mode
  $effect(() => {
    if (!presentMode) return;
    const blockWheel = (e: WheelEvent) => {
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    const blockTouch = (e: TouchEvent) => {
      if ((e.target as HTMLElement | null)?.closest('.present-floating-hud')) return;
      e.preventDefault();
    };
    const blockMiddleMouse = (e: MouseEvent) => {
      if (e.button === 1) e.preventDefault();
    };
    const prevOverscroll = document.documentElement.style.overscrollBehavior;
    document.documentElement.style.overscrollBehavior = 'none';
    window.addEventListener('wheel', blockWheel, { passive: false, capture: true });
    window.addEventListener('touchmove', blockTouch, { passive: false, capture: true });
    window.addEventListener('mousedown', blockMiddleMouse, { capture: true });
    return () => {
      document.documentElement.style.overscrollBehavior = prevOverscroll;
      window.removeEventListener('wheel', blockWheel, { capture: true });
      window.removeEventListener('touchmove', blockTouch, { capture: true });
      window.removeEventListener('mousedown', blockMiddleMouse, { capture: true });
    };
  });

  function bumpPresentHud() {
    if (!presentMode) return;
    presentHudVisible = true;
    if (presentHudTimer) clearTimeout(presentHudTimer);
    presentHudTimer = setTimeout(() => {
      if (presentMode) presentHudVisible = false;
    }, 2200);
  }

  function toggleBrowserFullscreen() {
    if (!document.fullscreenElement) {
      document.documentElement
        .requestFullscreen?.()
        .then(() => {
          isBrowserFullscreen = true;
          if (activeSlideId !== null) fitActiveSlideAfterLayout(activeSlideId, true);
        })
        .catch(() => {});
    } else {
      document
        .exitFullscreen?.()
        .then(() => {
          isBrowserFullscreen = false;
          if (activeSlideId !== null) fitActiveSlideAfterLayout(activeSlideId, true);
        })
        .catch(() => {});
    }
  }
  let openSections = $state({
    layout: true,
    fill: true,
    stroke: true,
    shadow: true,
    text: true,
    proto: true
  });
  let mcpBridge: McpBridgeHandle | null = null;

  let displayedLayers = $derived.by(() => {
    const q = layerSearch.trim().toLowerCase();
    if (!q) return visibleLayers;
    if (!engine || !ui) return visibleLayers;
    const all = engine.getLayersSlice(0, Math.min(ui.layer_count, 2000));
    return all.filter((l) => l.name.toLowerCase().includes(q));
  });

  function openCanvasContextMenu(e: MouseEvent) {
    if (presentMode) return;
    e.preventDefault();
    const menuW = 204;
    const menuH = 260;
    const x = Math.min(e.clientX, window.innerWidth - menuW - 8);
    const y = Math.min(e.clientY, window.innerHeight - menuH - 8);
    ctxMenu = { x: Math.max(8, x), y: Math.max(8, y) };
    showLabMenu = false;
  }

  function closeFloatingMenus() {
    ctxMenu = null;
    showLabMenu = false;
    showSlideLayoutMenu = false;
  }

  function focusSlideInEditor(slideId: number) {
    if (!engine) return;
    activeSlideEditId = slideId;
    engine.selectNode(slideId, false);
    animateCameraToNode(slideId, false);
    syncUiIfNeeded();
  }

  function addSlideFromLayout(layout: SlideLayoutId) {
    if (!engine) return;
    showSlideLayoutMenu = false;
    const nextNum = framesList.length + 1;
    const dsl = buildSlideDsl(layout, nextNum, theme === 'dark');
    engine.runDsl(dsl, 'append', false);
    syncUiIfNeeded(true);
    const updatedFrames = engine.getFrames();
    framesList = updatedFrames;
    const newest = updatedFrames[updatedFrames.length - 1];
    if (newest) {
      focusSlideInEditor(newest.id);
    }
    saveCurrentProjectToStore();
  }

  function duplicateSlideById(slideId: number) {
    if (!engine) return;
    engine.selectNode(slideId, false);
    engine.duplicateSelected();
    syncUiIfNeeded(true);
    framesList = engine.getFrames();
    saveCurrentProjectToStore();
  }

  function deleteSlideById(slideId: number) {
    if (!engine) return;
    engine.selectNode(slideId, false);
    engine.deleteSelected();
    syncUiIfNeeded(true);
    framesList = engine.getFrames();
    if (activeSlideEditId === slideId) {
      activeSlideEditId = framesList[0]?.id ?? null;
    }
    saveCurrentProjectToStore();
  }

  function startSlidesPresentation() {
    presentDeviceId = 'none';
    startPlayDemo();
    if (!document.fullscreenElement) {
      document.documentElement
        .requestFullscreen?.()
        .then(() => {
          isBrowserFullscreen = true;
          if (activeSlideId !== null) fitActiveSlideAfterLayout(activeSlideId, true);
        })
        .catch(() => {});
    }
  }

  function handleExportDeckHtml() {
    if (!engine) return;
    const slides = engine.getFrames();
    if (slides.length === 0) return;
    const fullSvg = engine.exportSvg();
    const html = buildStandaloneDeckHtml(ui?.project_name ?? 'Presentation', fullSvg, slides);
    const blob = new Blob([html], { type: 'text/html;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${(ui?.project_name ?? 'presentation').replace(/\s+/g, '_').toLowerCase()}_deck.html`;
    a.click();
    URL.revokeObjectURL(url);
  }
  let theme = $state<'dark' | 'light'>(
    typeof window !== 'undefined' && localStorage.getItem('simpledesain_theme') === 'light'
      ? 'light'
      : 'dark'
  );

  function toggleTheme() {
    theme = theme === 'dark' ? 'light' : 'dark';
    document.documentElement.dataset.theme = theme;
    localStorage.setItem('simpledesain_theme', theme);
    wakeRenderer();
  }

  // Prototype Arrows & Play Demo (Presentation) state
  interface DevicePreset {
    id: string;
    label: string;
    group: 'none' | 'mobile' | 'tablet' | 'desktop';
    width: number;
    height: number;
    inch: string;
    bezelClass: string;
    camera: 'none' | 'pill' | 'dot' | 'classic';
  }

  const DEVICE_PRESETS: DevicePreset[] = [
    {
      id: 'none',
      label: 'Canvas (Fit)',
      group: 'none',
      width: 0,
      height: 0,
      inch: '',
      bezelClass: '',
      camera: 'none'
    },
    {
      id: 'iphone-16-pro',
      label: 'iPhone 16 Pro (6.3")',
      group: 'mobile',
      width: 393,
      height: 852,
      inch: '6.3"',
      bezelClass: 'kind-phone',
      camera: 'pill'
    },
    {
      id: 'iphone-se',
      label: 'iPhone SE (4.7")',
      group: 'mobile',
      width: 375,
      height: 667,
      inch: '4.7"',
      bezelClass: 'kind-phone-classic',
      camera: 'classic'
    },
    {
      id: 'galaxy-s24',
      label: 'Galaxy S24 (6.2")',
      group: 'mobile',
      width: 360,
      height: 780,
      inch: '6.2"',
      bezelClass: 'kind-phone',
      camera: 'dot'
    },
    {
      id: 'pixel-9',
      label: 'Pixel 9 (6.3")',
      group: 'mobile',
      width: 412,
      height: 915,
      inch: '6.3"',
      bezelClass: 'kind-phone',
      camera: 'dot'
    },
    {
      id: 'ipad-11',
      label: 'iPad Pro (11")',
      group: 'tablet',
      width: 834,
      height: 1194,
      inch: '11"',
      bezelClass: 'kind-tablet',
      camera: 'none'
    },
    {
      id: 'laptop-13',
      label: 'Laptop 13" (1280×800)',
      group: 'desktop',
      width: 1280,
      height: 800,
      inch: '13.3"',
      bezelClass: 'kind-laptop',
      camera: 'none'
    },
    {
      id: 'laptop-15',
      label: 'Laptop 15" (1440×900)',
      group: 'desktop',
      width: 1440,
      height: 900,
      inch: '15.6"',
      bezelClass: 'kind-laptop',
      camera: 'none'
    },
    {
      id: 'monitor-24',
      label: 'Desktop 24" (1920×1080)',
      group: 'desktop',
      width: 1920,
      height: 1080,
      inch: '24" FHD',
      bezelClass: 'kind-monitor',
      camera: 'none'
    },
    {
      id: 'monitor-27',
      label: 'Desktop 27" (2560×1440)',
      group: 'desktop',
      width: 2560,
      height: 1440,
      inch: '27" QHD',
      bezelClass: 'kind-monitor',
      camera: 'none'
    }
  ];

  let showProtoArrows = $state(true);
  let protoLinks = $state<ProtoLinkDto[]>([]);
  let framesList = $state<FrameItemDto[]>([]);
  let presentMode = $state(false);
  let presentDeviceId = $state('iphone-16-pro');
  let deviceLandscape = $state(false);
  let stageSize = $state({ w: 1280, h: 760 });
  let activeSlideId = $state<number | null>(null);
  let presentHistory = $state<number[]>([]);
  let flashHotspots = $state<HotspotRectDto[]>([]);
  let savedEditorViewport: { panX: number; panY: number; zoom: number } | null = null;
  let cameraAnimId = 0;
  let hotspotTimer: ReturnType<typeof setTimeout> | null = null;

  let activeDevice = $derived(
    DEVICE_PRESETS.find((d) => d.id === presentDeviceId) ?? DEVICE_PRESETS[0]
  );
  let isDeviceFrameActive = $derived(presentMode && activeDevice.group !== 'none');

  let deviceScreenMetrics = $derived.by(() => {
    if (!isDeviceFrameActive) {
      return { w: stageSize.w, h: stageSize.h, logicW: 0, logicH: 0, scale: 1 };
    }
    const canRotate = activeDevice.group === 'mobile' || activeDevice.group === 'tablet';
    const logicW = canRotate && deviceLandscape ? activeDevice.height : activeDevice.width;
    const logicH = canRotate && deviceLandscape ? activeDevice.width : activeDevice.height;
    const availW = Math.max(200, stageSize.w - 96);
    const availH = Math.max(200, stageSize.h - 130);
    const scale = Math.min(availW / logicW, availH / logicH, 1.0);
    return {
      w: Math.max(120, Math.round(logicW * scale)),
      h: Math.max(120, Math.round(logicH * scale)),
      logicW,
      logicH,
      scale
    };
  });

  let activeSlideIdx = $derived(
    framesList.findIndex((f) => f.id === activeSlideId)
  );
  let activeSlideObj = $derived(
    framesList.find((f) => f.id === activeSlideId) ?? null
  );
  let activeSlideName = $derived(activeSlideObj?.name ?? 'Demo');

  function hexToRgb01(hex: string): [number, number, number] {
    const clean = hex.replace('#', '');
    if (clean.length !== 6) return [1, 1, 1];
    return [
      parseInt(clean.slice(0, 2), 16) / 255,
      parseInt(clean.slice(2, 4), 16) / 255,
      parseInt(clean.slice(4, 6), 16) / 255
    ];
  }

  let activeSlideIsDark = $derived.by(() => {
    const [r, g, b] = hexToRgb01(activeSlideObj?.fill_hex ?? '#FFFFFF');
    return 0.299 * r + 0.587 * g + 0.114 * b < 0.5;
  });

  // Cocokkan backdrop layar perangkat: jika Frame portrait di dalam HP, pakai warna fill Frame itu sendiri (seamless!);
  // jika Frame sempit di dalam Monitor Desktop 24", pakai latar netral lembut agar batas artboard jelas!
  let deviceCanvasBackdrop = $derived.by((): {
    mode: 'grid' | 'custom-rgb' | 'clean-stage';
    rgb: [number, number, number];
  } => {
    if (!presentMode) return { mode: 'grid', rgb: [1, 1, 1] };
    if (!isDeviceFrameActive) return { mode: 'custom-rgb', rgb: [0.035, 0.04, 0.055] };
    const fr = activeSlideObj;
    if (fr && activeDevice.group === 'mobile' && fr.h >= fr.w) {
      return { mode: 'custom-rgb', rgb: hexToRgb01(fr.fill_hex) };
    }
    if (fr && activeDevice.group === 'desktop' && fr.w >= fr.h * 1.15) {
      return { mode: 'custom-rgb', rgb: hexToRgb01(fr.fill_hex) };
    }
    return {
      mode: 'custom-rgb',
      rgb: theme === 'light' ? [0.925, 0.925, 0.925] : [0.105, 0.105, 0.105]
    };
  });

  // Code & AI Agent Studio state
  let showCodeDrawer = $state(false);
  let drawerTab = $state<'dsl' | 'agent'>('dsl');
  let dslCode = $state(CODE_TEMPLATES[0].code);
  let dslMode = $state<'append' | 'replace'>('append');
  let liveSyncDsl = $state(false);
  let dslStatus = $state<{ ok: boolean; msg: string } | null>(null);
  let promptCopied = $state(false);
  let sampleRpcJson = $state(
    JSON.stringify(
      {
        ops: [
          {
            op: 'dsl',
            mode: 'append',
            code: `card "Notice" w=300 fill=#FFFFFF radius=4 padding=16 gap=6 stroke=#D4D4D4 stroke_w=1 shadow=false {\n  text "Agent RPC Ready" size=14 weight=600 fill=#171717\n  text "Elemen dibuat via JSON-RPC dan dapat di-Undo." size=12 weight=400 fill=#737373\n}`
          },
          { op: 'zoom_to_fit' }
        ]
      },
      null,
      2
    )
  );
  let liveDebounceTimer: ReturnType<typeof setTimeout> | null = null;

  // Virtual Scroll state untuk Sidebar Layers
  let layerScrollTop = $state(0);
  let layerViewportHeight = $state(760);
  let lastFetchedLayersVersion = -1;
  let lastFetchedStart = -1;
  let lastFetchedCount = -1;

  let virtualStartIdx = $derived(
    Math.max(0, Math.floor(layerScrollTop / LAYER_ROW_HEIGHT) - 8)
  );
  let virtualWindowCount = $derived(
    Math.ceil(layerViewportHeight / LAYER_ROW_HEIGHT) + 18
  );

  // Telemetry
  let fps = $state(60);
  let gpuDrawCalls = $state(1);
  let vramCachedHit = $state(true);
  let mcpStatus = $state<McpBridgeStatus>('disconnected');

  let needsRender = true;
  let activeUntil = 0;

  const SWATCHES = [
    '#171717',
    '#525252',
    '#A3A3A3',
    '#E5E5E5',
    '#FFFFFF',
    '#0D99FF',
    '#16A34A',
    '#DC2626'
  ];

  const TOOLS: { id: ToolType; label: string; key: string }[] = [
    { id: 'select', label: 'Select', key: 'V' },
    { id: 'hand', label: 'Hand', key: 'H' },
    { id: 'frame', label: 'Frame', key: 'F' },
    { id: 'rectangle', label: 'Rect', key: 'R' },
    { id: 'ellipse', label: 'Ellipse', key: 'O' },
    { id: 'line', label: 'Line', key: 'L' },
    { id: 'text', label: 'Text', key: 'T' }
  ];

  function wakeRenderer() {
    needsRender = true;
    activeUntil = performance.now() + 350;
  }

  function refreshVirtualLayers(force = false) {
    if (!engine || !ui) return;
    const start = virtualStartIdx;
    const count = virtualWindowCount;
    if (
      force ||
      ui.layers_version !== lastFetchedLayersVersion ||
      start !== lastFetchedStart ||
      count !== lastFetchedCount
    ) {
      visibleLayers = engine.getLayersSlice(start, count);
      lastFetchedLayersVersion = ui.layers_version;
      lastFetchedStart = start;
      lastFetchedCount = count;
    }
  }

  function persistProjects(next: ProjectRecord[]) {
    projects = next;
    saveProjects(next);
  }

  function saveCurrentProjectToStore() {
    if (!engine || !activeProjectId) return;
    const snap = engine.takeUiSnapshot();
    const sceneJson = engine.exportJson();
    const thumbnailSvg = snap.total_nodes > 0 && snap.total_nodes <= 1200 ? engine.exportSvg() : '';
    const updated = projects.map((p) =>
      p.id === activeProjectId
        ? {
            ...p,
            name: snap.project_name || p.name,
            updatedAt: Date.now(),
            nodeCount: snap.total_nodes,
            sceneJson,
            thumbnailSvg
          }
        : p
    );
    persistProjects(updated);
  }

  function seedInitialProjectsIfEmpty(loaded: RustDesignEngine) {
    const existing = loadProjects();
    if (existing.length > 0) {
      projects = existing;
      return;
    }

    const seeded: ProjectRecord[] = [];

    // 1. Mobile App Prototype (default demo)
    loaded.resetDemo();
    loaded.setProjectName('Mobile App Prototype');
    seeded.push({
      id: generateProjectId(),
      name: 'Mobile App Prototype',
      updatedAt: Date.now(),
      nodeCount: loaded.getTotalNodes(),
      starred: true,
      trashed: false,
      sceneJson: loaded.exportJson(),
      thumbnailSvg: loaded.exportSvg()
    });

    // 2. Web Dashboard starter
    const webTpl = CODE_TEMPLATES.find((t) => t.id === 'web-dashboard');
    if (webTpl) {
      loaded.clearCanvas();
      loaded.setProjectName('Web Analytics Dashboard');
      loaded.runDsl(webTpl.code, 'replace', false);
      seeded.push({
        id: generateProjectId(),
        name: 'Web Analytics Dashboard',
        updatedAt: Date.now() - 1000 * 60 * 14,
        nodeCount: loaded.getTotalNodes(),
        starred: false,
        trashed: false,
        sceneJson: loaded.exportJson(),
        thumbnailSvg: loaded.exportSvg()
      });
    }

    persistProjects(seeded);
  }

  async function openProjectInEditor(id: string) {
    if (!engine) return;
    const proj = projects.find((p) => p.id === id);
    if (!proj) return;
    activeProjectId = id;
    if (proj.sceneJson) {
      engine.importJson(proj.sceneJson);
    } else {
      engine.clearCanvas();
      engine.setProjectName(proj.name);
    }
    viewScreen = 'editor';
    await tick();
    requestAnimationFrame(() => {
      if (!engine || !stageEl) return;
      const r = stageEl.getBoundingClientRect();
      stageSize = { w: r.width || 1280, h: r.height || 760 };
      engine.resizeViewport(r.width, r.height);
      engine.zoomToFit();
      syncUiIfNeeded(true);
    });
  }

  function backToDashboard() {
    if (presentMode) exitPlayDemo();
    saveCurrentProjectToStore();
    viewScreen = 'dashboard';
  }

  async function createProjectFromTemplate(
    tplId: 'blank' | 'demo' | 'slides-deck' | 'login-mobile' | 'web-dashboard'
  ) {
    if (!engine) return;
    const id = generateProjectId();
    let title = 'Untitled';

    if (tplId === 'blank') {
      engine.clearCanvas();
      title = `Untitled ${projects.filter((p) => !p.trashed).length + 1}`;
      engine.setProjectName(title);
      studioMode = 'design';
    } else if (tplId === 'slides-deck') {
      engine.clearCanvas();
      title = 'Pitch Deck Presentation';
      engine.setProjectName(title);
      engine.runDsl(buildStarterDeckDsl(), 'replace', false);
      studioMode = 'slides';
    } else if (tplId === 'demo') {
      engine.resetDemo();
      title = 'Mobile App Prototype';
      engine.setProjectName(title);
      studioMode = 'design';
    } else {
      const tpl = CODE_TEMPLATES.find((t) => t.id === tplId);
      engine.clearCanvas();
      title = tpl?.label.replace(/\s*\(Flat\)/, '') ?? 'New Design';
      engine.setProjectName(title);
      if (tpl) engine.runDsl(tpl.code, 'replace', false);
      studioMode = 'design';
    }

    const rec: ProjectRecord = {
      id,
      name: title,
      updatedAt: Date.now(),
      nodeCount: engine.getTotalNodes(),
      starred: false,
      trashed: false,
      sceneJson: engine.exportJson(),
      thumbnailSvg: engine.getTotalNodes() > 0 ? engine.exportSvg() : ''
    };
    persistProjects([rec, ...projects]);
    activeProjectId = id;
    viewScreen = 'editor';
    await tick();
    requestAnimationFrame(() => {
      if (!engine || !stageEl) return;
      const r = stageEl.getBoundingClientRect();
      stageSize = { w: r.width || 1280, h: r.height || 760 };
      engine.resizeViewport(r.width, r.height);
      if (tplId === 'slides-deck') {
        const fl = engine.getFrames();
        framesList = fl;
        if (fl[0]) {
          activeSlideEditId = fl[0].id;
          animateCameraToNode(fl[0].id, false);
        } else {
          engine.zoomToFit();
        }
      } else if (tplId !== 'blank') {
        engine.zoomToFit();
      }
      syncUiIfNeeded(true);
    });
  }

  async function importProjectIntoDashboard(file: File) {
    if (!engine) return;
    const text = await file.text();
    if (!engine.importJson(text)) return;
    const snap = engine.takeUiSnapshot();
    const id = generateProjectId();
    const rec: ProjectRecord = {
      id,
      name: snap.project_name || file.name.replace(/\.json$/i, ''),
      updatedAt: Date.now(),
      nodeCount: snap.total_nodes,
      starred: false,
      trashed: false,
      sceneJson: engine.exportJson(),
      thumbnailSvg: snap.total_nodes > 0 && snap.total_nodes <= 1200 ? engine.exportSvg() : ''
    };
    persistProjects([rec, ...projects]);
    openProjectInEditor(id);
  }

  function handleDashboardToggleStar(id: string) {
    persistProjects(projects.map((p) => (p.id === id ? { ...p, starred: !p.starred } : p)));
  }

  function handleDashboardDuplicate(id: string) {
    const src = projects.find((p) => p.id === id);
    if (!src) return;
    const copy: ProjectRecord = {
      ...src,
      id: generateProjectId(),
      name: `${src.name} (Copy)`,
      updatedAt: Date.now(),
      starred: false,
      trashed: false
    };
    persistProjects([copy, ...projects]);
  }

  function handleDashboardRename(id: string, name: string) {
    persistProjects(
      projects.map((p) => (p.id === id ? { ...p, name, updatedAt: Date.now() } : p))
    );
  }

  function handleDashboardTrash(id: string) {
    persistProjects(projects.map((p) => (p.id === id ? { ...p, trashed: true } : p)));
  }

  function handleDashboardRestore(id: string) {
    persistProjects(projects.map((p) => (p.id === id ? { ...p, trashed: false } : p)));
  }

  function quickOpenFirstProject() {
    const firstActive = projects.find((p) => !p.trashed);
    if (firstActive) {
      openProjectInEditor(firstActive.id);
    } else {
      createProjectFromTemplate('demo');
    }
  }

  function handleDashboardDeleteForever(id: string) {
    persistProjects(projects.filter((p) => p.id !== id));
  }

  function syncUiIfNeeded(force = false) {
    if (!engine) return;
    zoomDisplay = Math.round(engine.getViewport().zoom * 100);
    if (force || engine.isUiDirty()) {
      ui = engine.takeUiSnapshot();
      const curId = ui.primary_selected?.id ?? -1;
      if (curId !== lastSelectedIdForFill) {
        lastSelectedIdForFill = curId;
        fillModeOverride = null;
      }
      framesList = engine.getFrames();
      refreshVirtualLayers(force);
    }
    if (showProtoArrows && !presentMode) {
      protoLinks = engine.getProtoLinks();
    }
    if (!presentMode) {
      canvasCursor = spacePressed ? 'grab' : engine.getCursor();
    }
    wakeRenderer();
  }

  function animateCameraToNode(targetId: number, instant = false) {
    if (!engine || !canvasEl) return;
    cancelAnimationFrame(cameraAnimId);

    const bounds = canvasEl.getBoundingClientRect();
    engine.resizeViewport(bounds.width, bounds.height);
    let pad = presentMode ? 0 : 56;
    if (isDeviceFrameActive) {
      if (activeDevice.group === 'mobile') {
        pad = activeDevice.camera === 'classic' ? -1 : -26;
      } else if (activeDevice.group === 'desktop') {
        pad = 32;
      } else {
        pad = 12;
      }
    }
    const goal = engine.getFocusViewport(targetId, pad);

    if (instant) {
      engine.setViewport(goal.pan_x, goal.pan_y, goal.zoom);
      zoomDisplay = Math.round(goal.zoom * 100);
      wakeRenderer();
      return;
    }

    const start = engine.getViewport();
    const t0 = performance.now();
    const duration = 240;

    const step = (now: number) => {
      if (!engine) return;
      const t = Math.min(1, (now - t0) / duration);
      // Cubic ease-out
      const ease = 1 - Math.pow(1 - t, 3);
      const px = start.panX + (goal.pan_x - start.panX) * ease;
      const py = start.panY + (goal.pan_y - start.panY) * ease;
      const zm = start.zoom + (goal.zoom - start.zoom) * ease;
      engine.setViewport(px, py, zm);
      zoomDisplay = Math.round(zm * 100);
      wakeRenderer();
      if (t < 1) {
        cameraAnimId = requestAnimationFrame(step);
      }
    };
    cameraAnimId = requestAnimationFrame(step);
  }

  async function fitActiveSlideAfterLayout(targetId: number, instant = true) {
    await tick();
    requestAnimationFrame(() => {
      if (stageEl) {
        const sr = stageEl.getBoundingClientRect();
        stageSize = { w: sr.width || 1280, h: sr.height || 760 };
      }
      requestAnimationFrame(() => {
        animateCameraToNode(targetId, instant);
      });
    });
  }

  function startPlayDemo() {
    if (!engine) return;
    framesList = engine.getFrames();
    if (framesList.length === 0) return;

    savedEditorViewport = engine.getViewport();
    let startId = framesList[0].id;
    if (primarySelected) {
      if (primarySelected.kind === 'frame' && framesList.some((f) => f.id === primarySelected.id)) {
        startId = primarySelected.id;
      } else if (
        primarySelected.parent &&
        framesList.some((f) => f.id === primarySelected.parent)
      ) {
        startId = primarySelected.parent;
      }
    }

    presentMode = true;
    presentHistory = [];
    activeSlideId = startId;
    flashHotspots = [];
    canvasCursor = 'default';
    engine.setPresentFrame(startId);
    bumpPresentHud();

    fitActiveSlideAfterLayout(startId, true);
  }

  function exitPlayDemo() {
    cancelAnimationFrame(cameraAnimId);
    if (presentHudTimer) {
      clearTimeout(presentHudTimer);
      presentHudTimer = null;
    }
    presentMode = false;
    presentHudVisible = true;
    flashHotspots = [];
    presentHistory = [];
    engine?.setPresentFrame(0);
    if (document.fullscreenElement) {
      document.exitFullscreen?.().catch(() => {});
      isBrowserFullscreen = false;
    }
    if (engine && savedEditorViewport) {
      const sv = savedEditorViewport;
      savedEditorViewport = null;
      tick().then(() => {
        requestAnimationFrame(() => {
          if (!engine || !canvasEl) return;
          const b = canvasEl.getBoundingClientRect();
          engine.resizeViewport(b.width, b.height);
          engine.setViewport(sv.panX, sv.panY, sv.zoom);
          syncUiIfNeeded(true);
        });
      });
    } else {
      syncUiIfNeeded(true);
    }
  }

  function navigateSlideTo(targetId: number, pushHistory = true) {
    if (pushHistory && activeSlideId !== null && activeSlideId !== targetId) {
      presentHistory = [...presentHistory, activeSlideId];
    }
    activeSlideId = targetId;
    flashHotspots = [];
    engine?.setPresentFrame(targetId);
    animateCameraToNode(targetId, isDeviceFrameActive);
  }

  function stepSlide(delta: number) {
    if (framesList.length === 0) return;
    const cur = activeSlideIdx >= 0 ? activeSlideIdx : 0;
    const next = (cur + delta + framesList.length) % framesList.length;
    navigateSlideTo(framesList[next].id, false);
  }

  function goBackSlide() {
    if (presentHistory.length === 0) return;
    const prev = presentHistory[presentHistory.length - 1];
    presentHistory = presentHistory.slice(0, -1);
    activeSlideId = prev;
    flashHotspots = [];
    engine?.setPresentFrame(prev);
    animateCameraToNode(prev, isDeviceFrameActive);
  }

  function triggerHotspotFlash() {
    if (!engine || activeSlideId === null) return;
    flashHotspots = engine.getFrameHotspots(activeSlideId);
    if (hotspotTimer) clearTimeout(hotspotTimer);
    hotspotTimer = setTimeout(() => {
      flashHotspots = [];
    }, 750);
  }

  function bezierPathForLink(link: ProtoLinkDto): string {
    const dx = Math.abs(link.x2 - link.x1);
    const curve = Math.max(48, Math.min(dx * 0.45, 160));
    const dir = link.x2 >= link.x1 ? 1 : -1;
    const cx1 = link.x1 + curve * dir;
    const cx2 = link.x2 - curve * dir;
    return `M ${link.x1} ${link.y1} C ${cx1} ${link.y1}, ${cx2} ${link.y2}, ${link.x2} ${link.y2}`;
  }

  onMount(() => {
    let rafId = 0;
    let destroyed = false;
    let frames = 0;
    let lastFpsTick = performance.now();

    const resizeObserver = new ResizeObserver(() => {
      if (stageEl) {
        const sr = stageEl.getBoundingClientRect();
        stageSize = { w: sr.width || 1280, h: sr.height || 760 };
      }
      if (layerListEl) {
        layerViewportHeight = layerListEl.clientHeight || 760;
        refreshVirtualLayers(true);
      }
      if (presentMode && activeSlideId !== null) {
        requestAnimationFrame(() => {
          if (activeSlideId !== null) animateCameraToNode(activeSlideId, true);
        });
      }
      wakeRenderer();
    });
    if (stageEl) resizeObserver.observe(stageEl);
    if (layerListEl) resizeObserver.observe(layerListEl);

    const detachAgentSdk = attachGlobalAgentSdk(
      () => engine,
      () => syncUiIfNeeded(true)
    );
    mcpBridge = startMcpBrowserBridge((st) => {
      mcpStatus = st;
    });

    document.documentElement.dataset.theme = theme;

    (async () => {
      try {
        const loaded = await RustDesignEngine.load('/wasm_bridge.wasm?v=12');
        if (destroyed) {
          loaded.destroy();
          return;
        }
        renderer = new WebGl2CanvasRenderer(canvasEl, loaded, () => wakeRenderer());
        const rect = stageEl.getBoundingClientRect();
        stageSize = { w: rect.width || 1280, h: rect.height || 760 };
        loaded.resizeViewport(rect.width, rect.height);
        loaded.zoomToFit();
        if (layerListEl) {
          layerViewportHeight = layerListEl.clientHeight || 760;
        }
        engine = loaded;
        seedInitialProjectsIfEmpty(loaded);
        syncUiIfNeeded(true);

        const handleBeforeUnload = () => {
          if (viewScreen === 'editor') saveCurrentProjectToStore();
        };
        window.addEventListener('beforeunload', handleBeforeUnload);

        const loop = (now: number) => {
          if (destroyed || !engine || !renderer) return;

          if (viewScreen === 'editor' && (needsRender || now < activeUntil)) {
            needsRender = false;
            const bounds = canvasEl.getBoundingClientRect();
            if (bounds.width > 1 && bounds.height > 1) {
              engine.resizeViewport(bounds.width, bounds.height);

              const bd = deviceCanvasBackdrop;
              const stats = renderer.renderFrame(
                engine,
                bounds.width,
                bounds.height,
                window.devicePixelRatio || 1,
                theme === 'light',
                bd.mode,
                bd.rgb
              );
              gpuDrawCalls = stats.drawCalls;
              vramCachedHit = stats.vramCached;

              frames++;
              if (now - lastFpsTick >= 400) {
                fps = Math.round((frames * 1000) / (now - lastFpsTick));
                frames = 0;
                lastFpsTick = now;
              }
            }
          } else {
            frames = 0;
            lastFpsTick = now;
          }

          rafId = requestAnimationFrame(loop);
        };
        rafId = requestAnimationFrame(loop);
      } catch (err) {
        loadError = err instanceof Error ? err.message : String(err);
      }
    })();

    return () => {
      destroyed = true;
      mcpBridge?.stop();
      mcpBridge = null;
      detachAgentSdk();
      resizeObserver.disconnect();
      cancelAnimationFrame(rafId);
      engine?.destroy();
    };
  });

  function isTypingInInput(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) return false;
    const tag = target.tagName;
    return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || target.isContentEditable;
  }

  function handleWindowKeyDown(e: KeyboardEvent) {
    if (!engine || viewScreen !== 'editor') return;

    if (presentMode) {
      if (e.key === 'Escape') {
        e.preventDefault();
        exitPlayDemo();
      } else if (e.key === 'ArrowRight' || e.code === 'Space') {
        e.preventDefault();
        stepSlide(1);
      } else if (e.key === 'ArrowLeft') {
        e.preventDefault();
        stepSlide(-1);
      } else if (e.key === 'Backspace') {
        e.preventDefault();
        goBackSlide();
      } else if (e.key === 'f' || e.key === 'F') {
        e.preventDefault();
        toggleBrowserFullscreen();
      }
      return;
    }

    if ((e.ctrlKey || e.metaKey) && e.key === '`') {
      e.preventDefault();
      showCodeDrawer = !showCodeDrawer;
      return;
    }
    if (e.code === 'Space' && !isTypingInInput(e.target)) {
      spacePressed = true;
      canvasCursor = 'grab';
    }

    if (isTypingInInput(e.target)) return;

    const ctrl = e.ctrlKey || e.metaKey;
    if (ctrl && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey) engine.redo();
      else engine.undo();
      syncUiIfNeeded();
      return;
    }
    if (ctrl && e.key.toLowerCase() === 'y') {
      e.preventDefault();
      engine.redo();
      syncUiIfNeeded();
      return;
    }
    if (ctrl && e.key.toLowerCase() === 'd') {
      e.preventDefault();
      engine.duplicateSelected();
      syncUiIfNeeded();
      return;
    }

    switch (e.key.toLowerCase()) {
      case 'v':
        engine.setTool('select');
        break;
      case 'h':
        engine.setTool('hand');
        break;
      case 'f':
        engine.setTool('frame');
        break;
      case 'r':
        engine.setTool('rectangle');
        break;
      case 'o':
        engine.setTool('ellipse');
        break;
      case 'l':
        engine.setTool('line');
        break;
      case 't':
        engine.setTool('text');
        break;
      case 'i':
        imageInputEl?.click();
        return;
      case 'delete':
      case 'backspace':
        e.preventDefault();
        engine.deleteSelected();
        break;
      case 'arrowleft':
        e.preventDefault();
        engine.nudgeSelected(e.shiftKey ? -10 : -1, 0);
        break;
      case 'arrowright':
        e.preventDefault();
        engine.nudgeSelected(e.shiftKey ? 10 : 1, 0);
        break;
      case 'arrowup':
        e.preventDefault();
        engine.nudgeSelected(0, e.shiftKey ? -10 : -1);
        break;
      case 'arrowdown':
        e.preventDefault();
        engine.nudgeSelected(0, e.shiftKey ? 10 : 1);
        break;
      default:
        return;
    }
    syncUiIfNeeded();
  }

  function handleWindowKeyUp(e: KeyboardEvent) {
    if (e.code === 'Space') {
      spacePressed = false;
      if (engine) canvasCursor = engine.getCursor();
    }
  }

  function canvasCoords(e: MouseEvent | PointerEvent | WheelEvent): { x: number; y: number } {
    const r = canvasEl.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  }

  function handlePointerDown(e: PointerEvent) {
    if (!engine) return;
    const { x, y } = canvasCoords(e);
    if (presentMode) {
      if (e.button === 0) {
        const targetId = engine.hitTestLink(x, y);
        if (targetId > 0) {
          navigateSlideTo(targetId, true);
        } else {
          triggerHotspotFlash();
        }
      }
      return;
    }
    canvasEl.setPointerCapture(e.pointerId);
    engine.pointerDown(x, y, e.button, e.shiftKey, spacePressed);
    syncUiIfNeeded();
  }

  function handlePointerMove(e: PointerEvent) {
    if (!engine) return;
    const { x, y } = canvasCoords(e);
    if (presentMode) {
      const targetId = engine.hitTestLink(x, y);
      canvasCursor = targetId > 0 ? 'pointer' : 'default';
      return;
    }
    engine.pointerMove(x, y, e.shiftKey);
    syncUiIfNeeded();
  }

  function handlePointerUp(e: PointerEvent) {
    if (!engine || presentMode) return;
    if (canvasEl.hasPointerCapture(e.pointerId)) {
      canvasEl.releasePointerCapture(e.pointerId);
    }
    engine.pointerUp();
    syncUiIfNeeded();
  }

  function handleDoubleClick(e: MouseEvent) {
    if (!engine || presentMode) return;
    const { x, y } = canvasCoords(e);
    engine.doubleClick(x, y);
    syncUiIfNeeded();
  }

  function handleWheel(e: WheelEvent) {
    if (!engine) return;
    if (presentMode) {
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    e.preventDefault();
    const { x, y } = canvasCoords(e);
    const scale = e.deltaMode === 1 ? 24 : e.deltaMode === 2 ? 400 : 1;
    let dx = e.deltaX * scale;
    let dy = e.deltaY * scale;
    if (e.shiftKey && !e.ctrlKey && !e.metaKey && Math.abs(dx) < 0.01) {
      dx = dy;
      dy = 0;
    }
    engine.wheel(x, y, dx, dy, e.ctrlKey || e.metaKey);
    syncUiIfNeeded();
  }

  function handleLayerScroll(e: Event) {
    layerScrollTop = (e.currentTarget as HTMLDivElement).scrollTop;
    refreshVirtualLayers(false);
  }

  function zoomStep(factor: number) {
    if (!engine || !stageEl) return;
    const r = stageEl.getBoundingClientRect();
    engine.zoomAt(r.width * 0.5, r.height * 0.5, factor);
    syncUiIfNeeded();
  }

  function startRenameLayer(id: number, currentName: string) {
    renamingLayerId = id;
    renameDraft = currentName;
  }

  function commitRenameLayer() {
    if (engine && renamingLayerId !== null) {
      engine.renameNode(renamingLayerId, renameDraft);
      renamingLayerId = null;
      syncUiIfNeeded(true);
    }
  }

  function downloadBlob(content: BlobPart, filename: string, mime: string) {
    const blob = new Blob([content], { type: mime });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    a.click();
    URL.revokeObjectURL(url);
  }

  function handleExportSvg() {
    if (!engine || !ui) return;
    const svg = engine.exportSvg();
    const safeName = ui.project_name.toLowerCase().replace(/[^a-z0-9]+/g, '-') || 'design';
    downloadBlob(svg, `${safeName}.svg`, 'image/svg+xml;charset=utf-8');
  }

  function handleExportPng() {
    if (!canvasEl || !ui) return;
    const safeName = ui.project_name.toLowerCase().replace(/[^a-z0-9]+/g, '-') || 'design';
    canvasEl.toBlob((blob) => {
      if (blob) downloadBlob(blob, `${safeName}.png`, 'image/png');
    }, 'image/png');
  }

  function handleSaveJson() {
    if (!engine || !ui) return;
    const json = engine.exportJson();
    const safeName = ui.project_name.toLowerCase().replace(/[^a-z0-9]+/g, '-') || 'design';
    downloadBlob(json, `${safeName}.desain.json`, 'application/json');
  }

  async function handleImportJsonFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file || !engine) return;
    const text = await file.text();
    engine.importJson(text);
    input.value = '';
    syncUiIfNeeded(true);
  }

  function setProp(key: string, value: string | number | boolean) {
    if (!engine) return;
    engine.updateProperty(key, String(value));
    syncUiIfNeeded();
  }

  function autoFocusEditor(el: HTMLTextAreaElement) {
    requestAnimationFrame(() => {
      el.focus();
      el.select();
    });
  }

  function executeDslNow(isLiveKeystroke = false) {
    if (!engine) return;
    const modeToUse = isLiveKeystroke ? 'replace' : dslMode;
    const res = engine.runDsl(dslCode, modeToUse, isLiveKeystroke);
    if (res.ok) {
      dslStatus = {
        ok: true,
        msg: `OK (${modeToUse}) — ${res.created_ids?.length ?? 0} root, total ${res.total_nodes ?? 0} nodes`
      };
      syncUiIfNeeded(true);
    } else {
      dslStatus = {
        ok: false,
        msg: res.error ?? 'Error memproses kode DSL'
      };
    }
  }

  function handleDslTextareaInput(val: string) {
    dslCode = val;
    if (liveSyncDsl) {
      if (liveDebounceTimer) clearTimeout(liveDebounceTimer);
      liveDebounceTimer = setTimeout(() => executeDslNow(true), 120);
    }
  }

  function handleDslKeyDown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
      e.preventDefault();
      executeDslNow(false);
      return;
    }
    if (e.key === 'Tab') {
      e.preventDefault();
      const ta = e.currentTarget as HTMLTextAreaElement;
      const start = ta.selectionStart;
      const end = ta.selectionEnd;
      dslCode = dslCode.slice(0, start) + '  ' + dslCode.slice(end);
      requestAnimationFrame(() => {
        ta.selectionStart = ta.selectionEnd = start + 2;
      });
    }
  }

  function pullCodeFromCanvas(onlySelected: boolean) {
    if (!engine) return;
    dslCode = engine.exportDsl(onlySelected);
    dslStatus = {
      ok: true,
      msg: onlySelected ? 'Diekstrak dari seleksi' : 'Diekstrak dari seluruh kanvas'
    };
  }

  async function copyAgentPrompt() {
    await navigator.clipboard.writeText(AGENT_SYSTEM_PROMPT);
    promptCopied = true;
    setTimeout(() => (promptCopied = false), 2000);
  }

  function runSampleAgentRpc() {
    if (!engine) return;
    const res = engine.execAgentOps(sampleRpcJson);
    if (res.ok) {
      dslStatus = {
        ok: true,
        msg: `RPC OK — total ${res.total_nodes} nodes (Ctrl+Z untuk Undo)`
      };
      syncUiIfNeeded(true);
    } else {
      dslStatus = { ok: false, msg: res.error ?? 'RPC error' };
    }
  }

  function readFileAsImageData(file: File): Promise<{ dataUrl: string; width: number; height: number }> {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onerror = () => reject(new Error('Gagal membaca file gambar'));
      reader.onload = () => {
        const dataUrl = String(reader.result || '');
        const img = new Image();
        img.onload = () =>
          resolve({
            dataUrl,
            width: img.naturalWidth || img.width || 300,
            height: img.naturalHeight || img.height || 200
          });
        img.onerror = () => reject(new Error('Format gambar tidak didukung'));
        img.src = dataUrl;
      };
      reader.readAsDataURL(file);
    });
  }

  async function insertImageFiles(files: FileList | File[], screenPos?: { x: number; y: number }) {
    if (!engine) return;
    const list = Array.from(files).filter((f) => f.type.startsWith('image/'));
    for (let i = 0; i < list.length; i++) {
      const file = list[i];
      try {
        const { dataUrl, width, height } = await readFileAsImageData(file);
        const cleanName = file.name.replace(/\.[^.]+$/, '') || 'Image';
        const pos = screenPos
          ? { x: screenPos.x + i * 24, y: screenPos.y + i * 24 }
          : undefined;
        engine.insertImage(cleanName, dataUrl, width, height, pos);
      } catch {
        // Skip invalid image
      }
    }
    syncUiIfNeeded(true);
  }

  async function handleImagePickerChange(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    if (input.files && input.files.length > 0) {
      await insertImageFiles(input.files);
      input.value = '';
    }
  }

  async function handleReplaceImageChange(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file || !engine) return;
    try {
      const { dataUrl } = await readFileAsImageData(file);
      engine.updateProperty('image_src', dataUrl);
      syncUiIfNeeded(true);
    } catch {
      // Ignore invalid image
    }
    input.value = '';
  }

  function handleCanvasDragOver(e: DragEvent) {
    if (e.dataTransfer?.types.includes('Files')) {
      e.preventDefault();
      isDragOverCanvas = true;
    }
  }

  function handleCanvasDragLeave() {
    isDragOverCanvas = false;
  }

  async function handleCanvasDrop(e: DragEvent) {
    e.preventDefault();
    isDragOverCanvas = false;
    if (!e.dataTransfer?.files?.length) return;
    const r = canvasEl.getBoundingClientRect();
    await insertImageFiles(e.dataTransfer.files, {
      x: e.clientX - r.left,
      y: e.clientY - r.top
    });
  }

  async function handleWindowPaste(e: ClipboardEvent) {
    if (isTypingInInput(e.target) || !e.clipboardData) return;
    const imgFiles: File[] = [];
    for (const item of Array.from(e.clipboardData.items)) {
      if (item.type.startsWith('image/')) {
        const f = item.getAsFile();
        if (f) imgFiles.push(f);
      }
    }
    if (imgFiles.length > 0) {
      e.preventDefault();
      await insertImageFiles(imgFiles);
    }
  }
</script>

<svelte:window
  onkeydown={handleWindowKeyDown}
  onkeyup={handleWindowKeyUp}
  onpaste={handleWindowPaste}
  onclick={closeFloatingMenus}
  onpointermove={() => {
    if (presentMode) bumpPresentHud();
  }}
  onfullscreenchange={() => {
    isBrowserFullscreen = Boolean(document.fullscreenElement);
    if (presentMode && activeSlideId !== null) {
      fitActiveSlideAfterLayout(activeSlideId, true);
    }
  }}
/>

{#if viewScreen === 'landing'}
  <LandingPage
    {theme}
    onToggleTheme={toggleTheme}
    onOpenDashboard={() => (viewScreen = 'dashboard')}
    onQuickStartEditor={quickOpenFirstProject}
  />
{:else if viewScreen === 'dashboard'}
  <Dashboard
    {projects}
    {theme}
    onToggleTheme={toggleTheme}
    onGoLanding={() => (viewScreen = 'landing')}
    onOpenProject={openProjectInEditor}
    onCreateFromTemplate={createProjectFromTemplate}
    onImportJsonFile={importProjectIntoDashboard}
    onToggleStar={handleDashboardToggleStar}
    onDuplicateProject={handleDashboardDuplicate}
    onRenameProject={handleDashboardRename}
    onTrashProject={handleDashboardTrash}
    onRestoreProject={handleDashboardRestore}
    onDeleteForever={handleDashboardDeleteForever}
  />
{/if}

<div
  class={['studio-shell', presentMode && 'is-presenting']}
  style={viewScreen !== 'editor' ? 'display: none;' : ''}
>
  <!-- TOPBAR (Hidden in Fullscreen Presentation Mode — replaced by auto-hiding floating pill!) -->
  {#if !presentMode}
  <header class="topbar">
    <div class="topbar-group">
      <div class="brand-badge">
        <button
          class="brand-home-btn"
          title="Kembali ke Dashboard (Auto-Save)"
          onclick={backToDashboard}
        >
          <div class="brand-mark">K</div>
        </button>
        <input
          class="project-title-input"
          type="text"
          value={ui?.project_name ?? 'Untitled'}
          onchange={(e) => {
            engine?.setProjectName((e.currentTarget as HTMLInputElement).value);
            syncUiIfNeeded();
            saveCurrentProjectToStore();
          }}
        />
      </div>

      <div class="mode-switch" title="Beralih antara UI Design & Presentation Slides">
        <button
          class={['mode-switch-btn', studioMode === 'design' && 'active']}
          onclick={() => (studioMode = 'design')}
        >
          Design
        </button>
        <button
          class={['mode-switch-btn', studioMode === 'slides' && 'active']}
          onclick={() => {
            studioMode = 'slides';
            if (engine) {
              framesList = engine.getFrames();
              if (framesList.length > 0 && !activeSlideEditId) {
                activeSlideEditId = framesList[0].id;
              }
            }
          }}
        >
          Slides
        </button>
      </div>

      <div class="tool-strip">
        {#each TOOLS as t}
          <button
            class={['tool-btn', ui?.active_tool === t.id && 'active']}
            title={`${t.label} (${t.key})`}
            onclick={() => {
              engine?.setTool(t.id);
              syncUiIfNeeded();
            }}
          >
            <span>{t.label}</span>
            <span class="kbd-hint">{t.key}</span>
          </button>
        {/each}
        <button
          class="tool-btn"
          title="Insert Image (I) — atau Drag & Drop / Paste Ctrl+V ke kanvas"
          onclick={() => imageInputEl?.click()}
        >
          <span>Image</span>
          <span class="kbd-hint">I</span>
        </button>
      </div>
      <input
        bind:this={imageInputEl}
        type="file"
        accept="image/*"
        multiple
        style="display: none"
        onchange={handleImagePickerChange}
      />
      <input
        bind:this={replaceImageInputEl}
        type="file"
        accept="image/*"
        style="display: none"
        onchange={handleReplaceImageChange}
      />
    </div>

    <div class="topbar-group">
      <button
        class="tool-btn"
        title="Undo (Ctrl+Z)"
        disabled={!ui?.can_undo}
        onclick={() => {
          engine?.undo();
          syncUiIfNeeded();
        }}
      >
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5">
          <path d="M5 4L2 7l3 3" /><path d="M2 7h8a4 4 0 110 8H7" />
        </svg>
      </button>
      <button
        class="tool-btn"
        title="Redo (Ctrl+Y)"
        disabled={!ui?.can_redo}
        onclick={() => {
          engine?.redo();
          syncUiIfNeeded();
        }}
      >
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5">
          <path d="M11 4l3 3-3 3" /><path d="M14 7H6a4 4 0 100 8h3" />
        </svg>
      </button>

      <div class="divider-v"></div>

      <button
        class={['action-btn', showProtoArrows && 'toggle-on']}
        title="Tampilkan / Sembunyikan Panah Navigasi Prototype"
        onclick={() => {
          showProtoArrows = !showProtoArrows;
          if (showProtoArrows && engine) protoLinks = engine.getProtoLinks();
        }}
      >
        Links
      </button>

      <button
        class="action-btn primary"
        title={studioMode === 'slides' ? 'Presentasikan Slide (16:9 Fullscreen)' : 'Play Demo Presentasi Interaktif'}
        onclick={() => (studioMode === 'slides' ? startSlidesPresentation() : startPlayDemo())}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" fill="currentColor">
          <path d="M2 1.5l7 3.5-7 3.5V1.5z" />
        </svg>
        <span>{studioMode === 'slides' ? 'Present' : 'Play'}</span>
      </button>

      <button
        class={['action-btn', showCodeDrawer && 'toggle-on']}
        title="Buka/Tutup Panel Code & Agent (Ctrl+`)"
        onclick={() => {
          showCodeDrawer = !showCodeDrawer;
        }}
      >
        Code
      </button>

      <div class="toolbar-dropdown-wrap">
        <button
          class={['action-btn', showLabMenu && 'toggle-on']}
          title="Stress Test & Benchmark Tools"
          onclick={(e) => {
            e.stopPropagation();
            showLabMenu = !showLabMenu;
            ctxMenu = null;
          }}
        >
          <span>Lab</span>
          <svg width="9" height="9" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.4">
            <path d="M2 3.5l3 3 3-3" />
          </svg>
        </button>

        {#if showLabMenu}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="toolbar-dropdown-menu" onclick={(e) => e.stopPropagation()}>
            <button
              class="dropdown-item-btn"
              onclick={() => {
                showLabMenu = false;
                engine?.spawnStressTest(1000);
                engine?.zoomToFit();
                syncUiIfNeeded();
              }}
            >
              <span>Spawn +1.000 Nodes</span>
              <span class="ctx-shortcut">Perf</span>
            </button>
            <button
              class="dropdown-item-btn"
              onclick={() => {
                showLabMenu = false;
                engine?.spawnStressTest(5000);
                engine?.zoomToFit();
                syncUiIfNeeded();
              }}
            >
              <span>Spawn +5.000 Nodes</span>
              <span class="ctx-shortcut">Stress</span>
            </button>
            <div class="dropdown-sep"></div>
            <button
              class="dropdown-item-btn danger"
              onclick={() => {
                showLabMenu = false;
                engine?.resetDemo();
                if (layerListEl) layerListEl.scrollTop = 0;
                layerScrollTop = 0;
                syncUiIfNeeded(true);
              }}
            >
              <span>Reset Demo Canvas</span>
            </button>
          </div>
        {/if}
      </div>
    </div>

    <div class="topbar-group">
      <button
        class="tool-btn"
        title={theme === 'dark' ? 'Ganti ke Mode Terang' : 'Ganti ke Mode Gelap'}
        onclick={toggleTheme}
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

      <div class="zoom-pill">
        <button title="Zoom Out" onclick={() => zoomStep(0.8)}>-</button>
        <span class="zoom-readout">{zoomDisplay}%</span>
        <button title="Zoom In" onclick={() => zoomStep(1.25)}>+</button>
        <button
          title="Zoom to Fit"
          onclick={() => {
            engine?.zoomToFit();
            syncUiIfNeeded();
          }}
        >
          Fit
        </button>
      </div>

      <input
        bind:this={fileInputEl}
        type="file"
        accept=".json"
        style="display: none"
        onchange={handleImportJsonFile}
      />
      <button class="action-btn" onclick={() => fileInputEl?.click()}>Open</button>
      <button class="action-btn" onclick={handleSaveJson}>Save</button>
      <button class="action-btn" onclick={handleExportSvg}>SVG</button>
      <button class="action-btn primary" onclick={handleExportPng}>Export PNG</button>
    </div>
  </header>
  {/if}

  <!-- WORKSPACE -->
  <div
    class={[
      'workspace-body',
      !presentMode && showCodeDrawer && 'with-code-drawer',
      presentMode && 'present-mode'
    ]}
  >
    <!-- LEFT: LAYERS OR SLIDES FILMSTRIP -->
    {#if !presentMode}
    <aside class="sidebar-left">
      {#if studioMode === 'slides'}
        <div class="panel-header">
          <span>Slides ({framesList.length})</span>
          <div class="toolbar-dropdown-wrap">
            <button
              class="action-btn primary"
              style="height: 22px; padding: 0 8px; font-size: 10.5px;"
              onclick={(e) => {
                e.stopPropagation();
                showSlideLayoutMenu = !showSlideLayoutMenu;
                showLabMenu = false;
                ctxMenu = null;
              }}
            >
              + Slide
            </button>

            {#if showSlideLayoutMenu}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div class="toolbar-dropdown-menu slide-layout-menu" onclick={(e) => e.stopPropagation()}>
                {#each SLIDE_LAYOUTS as lay (lay.id)}
                  <button
                    class="slide-layout-item"
                    onclick={() => addSlideFromLayout(lay.id)}
                  >
                    <strong>{lay.label}</strong>
                    <span>{lay.desc}</span>
                  </button>
                {/each}
              </div>
            {/if}
          </div>
        </div>

        <div class="slide-filmstrip">
          {#if framesList.length === 0}
            <div class="slide-empty-hint">
              <p>Belum ada slide 16:9.</p>
              <button class="action-btn primary" onclick={() => addSlideFromLayout('title')}>
                + Buat Slide Pertama
              </button>
            </div>
          {:else}
            {#each framesList as sl, idx (sl.id)}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class={[
                  'slide-thumb-card',
                  (activeSlideEditId === sl.id || primarySelected?.id === sl.id) && 'active'
                ]}
                onclick={() => focusSlideInEditor(sl.id)}
              >
                <div class="slide-thumb-num">{String(idx + 1).padStart(2, '0')}</div>
                <div class="slide-thumb-body">
                  <div
                    class="slide-thumb-preview"
                    style={`background: ${sl.fill_hex || '#ffffff'};`}
                  >
                    <span
                      class="slide-thumb-preview-title"
                      style={`color: ${hexToRgb01(sl.fill_hex || '#ffffff')[0] < 0.45 ? '#f8fafc' : '#111827'};`}
                    >
                      {sl.name}
                    </span>
                  </div>
                  <div class="slide-thumb-meta">
                    <span>{Math.round(sl.w)}×{Math.round(sl.h)}</span>
                    <div class="slide-thumb-actions" onclick={(e) => e.stopPropagation()}>
                      <button
                        class="icon-btn-tiny"
                        title="Duplicate Slide"
                        onclick={() => duplicateSlideById(sl.id)}
                      >
                        <svg width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                          <rect x="5" y="5" width="8" height="8" rx="1" />
                          <path d="M3 11V3.5A.5.5 0 013.5 3H11" />
                        </svg>
                      </button>
                      <button
                        class="icon-btn-tiny"
                        title="Delete Slide"
                        onclick={() => deleteSlideById(sl.id)}
                      >
                        <svg width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                          <path d="M3 4.5h10M6 4.5V3h4v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5" />
                        </svg>
                      </button>
                    </div>
                  </div>
                </div>
              </div>
            {/each}
          {/if}
        </div>

        <div class="slide-panel-footer">
          <button
            class="action-btn primary"
            style="flex: 1; justify-content: center;"
            disabled={framesList.length === 0}
            onclick={startSlidesPresentation}
          >
            Present 16:9
          </button>
          <button
            class="action-btn"
            title="Ekspor seluruh slide menjadi presentasi HTML5 mandiri (mendukung Print / PDF)"
            disabled={framesList.length === 0}
            onclick={handleExportDeckHtml}
          >
            Export Deck
          </button>
        </div>
      {:else}
      <div class="panel-header">
        <span>Layers ({(ui?.total_nodes ?? 0).toLocaleString('id-ID')})</span>
        <div style="display:flex; align-items:center; gap:2px;">
          <button
            class="icon-btn-tiny"
            title="Minimize / Expand Semua Section"
            onclick={() => {
              engine?.toggleCollapseAll();
              syncUiIfNeeded();
            }}
          >
            <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
              <path d="M3 4.5L6 2l3 2.5M3 7.5L6 10l3-2.5" />
            </svg>
          </button>
          <button
            class="icon-btn-tiny"
            title="Bersihkan Kanvas"
            onclick={() => {
              engine?.clearCanvas();
              if (layerListEl) layerListEl.scrollTop = 0;
              layerScrollTop = 0;
              syncUiIfNeeded(true);
            }}
          >
            <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5">
              <path d="M2 2l8 8M10 2L2 10" />
            </svg>
          </button>
        </div>
      </div>

      <div class="layer-search-wrap">
        <label class="layer-search-box">
          <svg width="11" height="11" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.4">
            <circle cx="6" cy="6" r="4.2" />
            <path d="M9.2 9.2L12.5 12.5" />
          </svg>
          <input
            type="text"
            placeholder="Search layers..."
            bind:value={layerSearch}
          />
          {#if layerSearch}
            <button
              class="icon-btn-tiny"
              style="width:16px; height:16px;"
              title="Clear filter"
              onclick={() => (layerSearch = '')}
            >
              <svg width="9" height="9" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.5">
                <path d="M2 2l6 6M8 2L2 8" />
              </svg>
            </button>
          {/if}
        </label>
      </div>

      <div
        class="layer-list"
        bind:this={layerListEl}
        onscroll={handleLayerScroll}
      >
        {#if ui}
          <div
            style={layerSearch.trim()
              ? 'position: relative; width: 100%;'
              : `height: ${ui.layer_count * LAYER_ROW_HEIGHT}px; position: relative; width: 100%;`}
          >
            <div
              style={layerSearch.trim()
                ? 'width: 100%;'
                : `position: absolute; top: 0; left: 0; right: 0; transform: translateY(${virtualStartIdx * LAYER_ROW_HEIGHT}px);`}
            >
              {#each displayedLayers as layer (layer.id)}
                <!-- svelte-ignore a11y_click_events_have_key_events -->
                <!-- svelte-ignore a11y_no_static_element_interactions -->
                <div
                  class={[
                    'layer-row',
                    layer.selected && 'selected',
                    !layer.visible && 'hidden-layer'
                  ]}
                  style={`padding-left: ${4 + layer.depth * 14}px`}
                  onclick={(e) => {
                    engine?.selectNode(layer.id, e.shiftKey);
                    syncUiIfNeeded();
                  }}
                  ondblclick={() => startRenameLayer(layer.id, layer.name)}
                >
                  {#if layer.child_count > 0}
                    <button
                      class="icon-btn-tiny"
                      style="width:16px; height:16px; flex-shrink:0;"
                      title={layer.collapsed ? 'Expand section' : 'Minimize section'}
                      onclick={(e) => {
                        e.stopPropagation();
                        engine?.toggleCollapse(layer.id);
                        syncUiIfNeeded();
                      }}
                    >
                      <svg
                        width="10"
                        height="10"
                        viewBox="0 0 10 10"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.4"
                        style={layer.collapsed ? '' : 'transform: rotate(90deg);'}
                      >
                        <path d="M3.5 2L6.8 5L3.5 8" />
                      </svg>
                    </button>
                  {:else}
                    <span style="width:16px; flex-shrink:0;"></span>
                  {/if}

                  <span class="layer-kind-icon">
                    {#if layer.kind === 'frame'}
                      <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
                        <path d="M3.5 1v10M8.5 1v10M1 3.5h10M1 8.5h10" />
                      </svg>
                    {:else if layer.kind === 'rectangle'}
                      <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
                        <rect x="2" y="2" width="8" height="8" />
                      </svg>
                    {:else if layer.kind === 'ellipse'}
                      <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
                        <circle cx="6" cy="6" r="4" />
                      </svg>
                    {:else if layer.kind === 'line'}
                      <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
                        <path d="M2 10L10 2" />
                      </svg>
                    {:else if layer.kind === 'image'}
                      <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2">
                        <rect x="1.5" y="2" width="9" height="8" rx="1" />
                        <path d="M1.5 8.5l2.5-2.5 2 2 1.5-1.5 3 2.5" />
                      </svg>
                    {:else}
                      <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
                        <path d="M2 2.5h8M6 2.5v7.5" />
                      </svg>
                    {/if}
                  </span>

                  {#if renamingLayerId === layer.id}
                    <input
                      class="layer-rename-input"
                      type="text"
                      bind:value={renameDraft}
                      onblur={commitRenameLayer}
                      onkeydown={(e) => {
                        if (e.key === 'Enter') commitRenameLayer();
                        if (e.key === 'Escape') renamingLayerId = null;
                      }}
                    />
                  {:else}
                    <span class="layer-name">{layer.name}</span>
                  {/if}

                  <div
                    class={[
                      'layer-mini-actions',
                      (!layer.visible || layer.locked) && 'active-flag'
                    ]}
                  >
                    <button
                      class="icon-btn-tiny"
                      title={layer.locked ? 'Unlock' : 'Lock'}
                      onclick={(e) => {
                        e.stopPropagation();
                        engine?.toggleLock(layer.id);
                        syncUiIfNeeded();
                      }}
                    >
                      <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2">
                        <rect x="2.5" y="5.5" width="7" height="5" rx="1" />
                        {#if layer.locked}
                          <path d="M4 5.5V4a2 2 0 114 0v1.5" />
                        {:else}
                          <path d="M4 5.5V4a2 2 0 013.7-1" />
                        {/if}
                      </svg>
                    </button>
                    <button
                      class="icon-btn-tiny"
                      title={layer.visible ? 'Hide' : 'Show'}
                      onclick={(e) => {
                        e.stopPropagation();
                        engine?.toggleVisibility(layer.id);
                        syncUiIfNeeded();
                      }}
                    >
                      <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2">
                        <path d="M1.2 6s1.8-3.2 4.8-3.2S10.8 6 10.8 6s-1.8 3.2-4.8 3.2S1.2 6 1.2 6z" />
                        <circle cx="6" cy="6" r="1.2" />
                        {#if !layer.visible}
                          <path d="M2 10L10 2" />
                        {/if}
                      </svg>
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </div>
      {/if}
    </aside>
    {/if}

    <!-- CENTER: WEBGL2 CANVAS -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <main
      class={['canvas-stage', isDeviceFrameActive && 'device-preview-active']}
      style={isDragOverCanvas ? 'outline: 2px solid #0d99ff; outline-offset: -2px;' : ''}
      bind:this={stageEl}
      oncontextmenu={openCanvasContextMenu}
      ondragover={handleCanvasDragOver}
      ondragleave={handleCanvasDragLeave}
      ondrop={handleCanvasDrop}
    >
      {#if loadError}
        <div style="padding: 24px; color: #fca5a5;">
          <strong>Engine Error:</strong> {loadError}
        </div>
      {/if}

      <div
        class={isDeviceFrameActive ? 'device-shell' : ''}
        style={isDeviceFrameActive ? '' : 'position: relative; width: 100%; height: 100%;'}
      >
        <div
          class={isDeviceFrameActive ? `device-bezel ${activeDevice.bezelClass}` : ''}
          style={isDeviceFrameActive ? '' : 'width: 100%; height: 100%; position: relative;'}
        >
          <div
            class={isDeviceFrameActive ? 'device-screen-frame' : ''}
            style={isDeviceFrameActive
              ? `width: ${deviceScreenMetrics.w}px; height: ${deviceScreenMetrics.h}px;`
              : 'width: 100%; height: 100%; position: relative;'}
          >
            {#if isDeviceFrameActive && activeDevice.bezelClass === 'kind-phone'}
              <div
                class="device-status-bar"
                style={`color: ${activeSlideIsDark && deviceCanvasBackdrop.rgb[0] < 0.5 ? '#f5f5f5' : '#171717'}`}
              >
                <span>9:41</span>
                <svg width="26" height="10" viewBox="0 0 26 10" fill="currentColor">
                  <rect x="0" y="6" width="2" height="4" rx="0.5" />
                  <rect x="3.5" y="4" width="2" height="6" rx="0.5" />
                  <rect x="7" y="2" width="2" height="8" rx="0.5" />
                  <rect x="12" y="1.5" width="11.5" height="7" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.1" />
                  <rect x="13.5" y="3" width="7.5" height="4" rx="0.5" />
                  <rect x="24.5" y="3.5" width="1.2" height="3" rx="0.4" />
                </svg>
              </div>
            {:else if isDeviceFrameActive && activeDevice.group === 'desktop'}
              <div class="device-desktop-topbar">
                <div class="desktop-dots">
                  <span class="desktop-dot"></span>
                  <span class="desktop-dot"></span>
                  <span class="desktop-dot"></span>
                </div>
                <span>{activeSlideName}</span>
                <span style="width:28px"></span>
              </div>
            {/if}

            {#if isDeviceFrameActive && activeDevice.camera === 'pill'}
              <div class="device-notch-pill"></div>
            {:else if isDeviceFrameActive && activeDevice.camera === 'dot'}
              <div class="device-punchhole"></div>
            {/if}

            {#if isDeviceFrameActive && activeDevice.bezelClass === 'kind-phone'}
              <div
                class="device-home-indicator"
                style={`background: ${activeSlideIsDark && deviceCanvasBackdrop.rgb[0] < 0.5 ? '#ffffff' : '#171717'}`}
              ></div>
            {/if}

            <canvas
              bind:this={canvasEl}
              class="webgl-canvas"
              style={`cursor: ${canvasCursor}`}
              onpointerdown={handlePointerDown}
              onpointermove={handlePointerMove}
              onpointerup={handlePointerUp}
              ondblclick={handleDoubleClick}
              onwheel={handleWheel}
            ></canvas>

            <!-- PROTOTYPE NAVIGATION ARROWS OVERLAY -->
            {#if showProtoArrows && !presentMode && protoLinks.length > 0}
              <svg class="proto-arrows-layer">
                <defs>
                  <marker
                    id="proto-arrowhead"
                    markerWidth="8"
                    markerHeight="8"
                    refX="7"
                    refY="4"
                    orient="auto"
                  >
                    <path d="M 0 0.8 L 7.5 4 L 0 7.2 z" fill="#0d99ff" />
                  </marker>
                </defs>
                {#each protoLinks as link (`${link.source_id}-${link.target_id}`)}
                  <path
                    d={bezierPathForLink(link)}
                    fill="none"
                    stroke="#0d99ff"
                    stroke-width={link.selected ? '2.2' : '1.5'}
                    stroke-opacity={link.selected ? '1' : '0.72'}
                    marker-end="url(#proto-arrowhead)"
                  />
                  <circle cx={link.x1} cy={link.y1} r="3.5" fill="#ffffff" stroke="#0d99ff" stroke-width="1.6" />
                {/each}
              </svg>
            {/if}

            <!-- PLAY DEMO HOTSPOT HINTS -->
            {#if presentMode && flashHotspots.length > 0}
              {#each flashHotspots as hs (hs.id)}
                <div
                  class="hotspot-hint"
                  style={`left:${hs.x}px; top:${hs.y}px; width:${hs.w}px; height:${hs.h}px;`}
                ></div>
              {/each}
            {/if}
          </div>

          {#if isDeviceFrameActive && activeDevice.camera === 'classic'}
            <div class="device-home-ring"></div>
          {/if}
        </div>

        {#if isDeviceFrameActive && activeDevice.bezelClass === 'kind-laptop'}
          <div
            class="device-laptop-base"
            style={`width: ${deviceScreenMetrics.w + 72}px;`}
          ></div>
        {:else if isDeviceFrameActive && activeDevice.bezelClass === 'kind-monitor'}
          <div class="device-monitor-neck"></div>
          <div class="device-monitor-foot"></div>
        {/if}

        {#if isDeviceFrameActive}
          <div class="device-caption">
            {activeDevice.label} • {deviceScreenMetrics.logicW} × {deviceScreenMetrics.logicH} px •
            {Math.round(deviceScreenMetrics.scale * 100)}%
          </div>
        {/if}
      </div>

      {#if editingText}
        <textarea
          {@attach autoFocusEditor}
          class="inline-text-editor"
          style={`left:${editingText.screen_x}px; top:${editingText.screen_y}px; width:${editingText.screen_w}px; min-height:${editingText.screen_h}px; font-size:${editingText.font_size_px}px; font-weight:${editingText.font_weight}; line-height:${editingText.line_height}; color:${editingText.color_hex}; text-align:${editingText.align};`}
          value={editingText.content}
          oninput={(e) => {
            engine?.updateTextContent(
              editingText.id,
              (e.currentTarget as HTMLTextAreaElement).value,
              false
            );
            wakeRenderer();
          }}
          onblur={(e) => {
            engine?.updateTextContent(
              editingText.id,
              (e.currentTarget as HTMLTextAreaElement).value,
              true
            );
            syncUiIfNeeded(true);
          }}
          onkeydown={(e) => {
            if (e.key === 'Escape' || (e.key === 'Enter' && (e.ctrlKey || e.metaKey))) {
              e.preventDefault();
              engine?.updateTextContent(
                editingText.id,
                (e.currentTarget as HTMLTextAreaElement).value,
                true
              );
              syncUiIfNeeded(true);
            }
          }}
        ></textarea>
      {/if}

      {#if presentMode}
        <!-- AUTO-HIDING FLOATING FULLSCREEN PRESENTATION HUD -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class={['present-floating-hud', !presentHudVisible && 'is-hidden']}
          onpointerenter={() => {
            if (presentHudTimer) clearTimeout(presentHudTimer);
            presentHudVisible = true;
          }}
          onpointerleave={bumpPresentHud}
        >
          {#if presentHistory.length > 0}
            <button class="present-hud-btn" onclick={goBackSlide}>Back</button>
          {/if}
          <button class="present-hud-btn" title="Slide Sebelumnya (←)" onclick={() => stepSlide(-1)}>
            Prev
          </button>
          <span class="present-hud-counter">
            {activeSlideIdx >= 0 ? activeSlideIdx + 1 : 1} / {Math.max(1, framesList.length)}
          </span>
          <button class="present-hud-btn" title="Slide Berikutnya (→ / Space)" onclick={() => stepSlide(1)}>
            Next
          </button>

          <div class="present-hud-sep"></div>

          <select
            class="present-hud-select"
            value={presentDeviceId}
            title="Mode Tampilan (Fullscreen 16:9 / HP / Tablet / Desktop)"
            onchange={(e) => {
              presentDeviceId = (e.currentTarget as HTMLSelectElement).value;
              deviceLandscape = false;
              if (activeSlideId !== null) fitActiveSlideAfterLayout(activeSlideId, true);
            }}
          >
            <option value="none">Fullscreen (16:9)</option>
            <optgroup label="Mobile">
              {#each DEVICE_PRESETS.filter((d) => d.group === 'mobile') as dev}
                <option value={dev.id}>{dev.label}</option>
              {/each}
            </optgroup>
            <optgroup label="Tablet">
              {#each DEVICE_PRESETS.filter((d) => d.group === 'tablet') as dev}
                <option value={dev.id}>{dev.label}</option>
              {/each}
            </optgroup>
            <optgroup label="Desktop / Laptop">
              {#each DEVICE_PRESETS.filter((d) => d.group === 'desktop') as dev}
                <option value={dev.id}>{dev.label}</option>
              {/each}
            </optgroup>
          </select>

          {#if activeDevice.group === 'mobile' || activeDevice.group === 'tablet'}
            <button
              class="present-hud-btn"
              onclick={() => {
                deviceLandscape = !deviceLandscape;
                if (activeSlideId !== null) fitActiveSlideAfterLayout(activeSlideId, true);
              }}
            >
              {deviceLandscape ? 'Landscape' : 'Portrait'}
            </button>
          {/if}

          <button
            class="present-hud-btn"
            title="Toggle OS Fullscreen (F)"
            onclick={toggleBrowserFullscreen}
          >
            {isBrowserFullscreen ? 'Windowed' : 'Fullscreen'}
          </button>

          <button
            class={['present-hud-btn', flashHotspots.length > 0 && 'active']}
            onclick={triggerHotspotFlash}
          >
            Hotspots
          </button>

          <button class="present-hud-btn primary" onclick={exitPlayDemo}>
            Exit (Esc)
          </button>
        </div>
      {/if}

      {#if presentMode && framesList.length > 1}
        <div class="present-progress-track">
          <div
            class="present-progress-fill"
            style={`width: ${(((activeSlideIdx >= 0 ? activeSlideIdx : 0) + 1) / framesList.length) * 100}%;`}
          ></div>
        </div>
      {/if}

      {#if !presentMode}
        <div class="telemetry-hud">
          <span>{fps} fps</span>
          <span>|</span>
          <span>{(ui?.total_nodes ?? 0).toLocaleString('id-ID')} layers</span>
          <span>|</span>
          <button
            class="telemetry-mcp-btn"
            style={mcpStatus === 'connected' ? 'color: var(--status-ok)' : ''}
            title={mcpStatus === 'connected'
              ? 'Terhubung ke AI Agent'
              : 'Klik untuk mencoba menyambungkan ulang AI Agent'}
            onclick={() => mcpBridge?.reconnect()}
          >
            agent: {mcpStatus === 'connected' ? 'connected' : 'ready'}
          </button>
        </div>
      {/if}

      {#if ctxMenu && !presentMode}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="canvas-context-menu"
          style={`left: ${ctxMenu.x}px; top: ${ctxMenu.y}px;`}
          onclick={(e) => e.stopPropagation()}
        >
          {#if primarySelected}
            <button
              class="dropdown-item-btn"
              onclick={() => {
                ctxMenu = null;
                engine?.duplicateSelected();
                syncUiIfNeeded();
              }}
            >
              <span>Duplicate</span>
              <span class="ctx-shortcut">Ctrl+D</span>
            </button>
            <button
              class="dropdown-item-btn"
              onclick={() => {
                ctxMenu = null;
                engine?.reorderSelected('front');
                syncUiIfNeeded();
              }}
            >
              <span>Bring to Front</span>
              <span class="ctx-shortcut">]</span>
            </button>
            <button
              class="dropdown-item-btn"
              onclick={() => {
                ctxMenu = null;
                engine?.reorderSelected('back');
                syncUiIfNeeded();
              }}
            >
              <span>Send to Back</span>
              <span class="ctx-shortcut">[</span>
            </button>
            <div class="dropdown-sep"></div>
            <button
              class="dropdown-item-btn"
              onclick={() => {
                ctxMenu = null;
                engine?.toggleLock(primarySelected.id);
                syncUiIfNeeded();
              }}
            >
              <span>{primarySelected.locked ? 'Unlock Layer' : 'Lock Layer'}</span>
            </button>
            <button
              class="dropdown-item-btn"
              onclick={() => {
                ctxMenu = null;
                engine?.toggleVisibility(primarySelected.id);
                syncUiIfNeeded();
              }}
            >
              <span>{primarySelected.visible ? 'Hide Layer' : 'Show Layer'}</span>
            </button>
            <div class="dropdown-sep"></div>
            <button
              class="dropdown-item-btn danger"
              onclick={() => {
                ctxMenu = null;
                engine?.deleteSelected();
                syncUiIfNeeded();
              }}
            >
              <span>Delete</span>
              <span class="ctx-shortcut">Del</span>
            </button>
            <div class="dropdown-sep"></div>
          {/if}
          <button
            class="dropdown-item-btn"
            onclick={() => {
              ctxMenu = null;
              engine?.zoomToFit();
              syncUiIfNeeded();
            }}
          >
            <span>Zoom to Fit</span>
            <span class="ctx-shortcut">Shift+1</span>
          </button>
          <button
            class="dropdown-item-btn"
            onclick={() => {
              ctxMenu = null;
              showProtoArrows = !showProtoArrows;
              if (showProtoArrows && engine) protoLinks = engine.getProtoLinks();
            }}
          >
            <span>{showProtoArrows ? 'Hide Prototype Arrows' : 'Show Prototype Arrows'}</span>
          </button>
        </div>
      {/if}
    </main>

    <!-- CODE & AGENT DRAWER -->
    {#if showCodeDrawer && !presentMode}
      <section class="code-drawer">
        <div class="drawer-tabs">
          <button
            class={['drawer-tab', drawerTab === 'dsl' && 'active']}
            onclick={() => (drawerTab = 'dsl')}
          >
            DSL Code
          </button>
          <button
            class={['drawer-tab', drawerTab === 'agent' && 'active']}
            onclick={() => (drawerTab = 'agent')}
          >
            Agent SDK
          </button>
          <div style="flex: 1;"></div>
          <button
            class="icon-btn-tiny"
            title="Tutup Code Drawer (Ctrl+`)"
            onclick={() => (showCodeDrawer = false)}
          >
            <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5">
              <path d="M2.5 2.5l7 7M9.5 2.5l-7 7" />
            </svg>
          </button>
        </div>

        {#if drawerTab === 'dsl'}
          <div class="code-toolbar">
            <select
              class="code-select"
              onchange={(e) => {
                const tpl = CODE_TEMPLATES.find(
                  (t) => t.id === (e.currentTarget as HTMLSelectElement).value
                );
                if (tpl) {
                  dslCode = tpl.code;
                  if (liveSyncDsl) executeDslNow(true);
                }
              }}
            >
              {#each CODE_TEMPLATES as tpl}
                <option value={tpl.id}>{tpl.label}</option>
              {/each}
            </select>

            <button
              class="mini-btn"
              style="padding: 0 7px;"
              title="Ekstrak layer terpilih atau seluruh kanvas menjadi kode DSL"
              onclick={() => pullCodeFromCanvas((ui?.selected_count ?? 0) > 0)}
            >
              Canvas -&gt; Code
            </button>
          </div>

          <textarea
            class="code-editor-area"
            spellcheck="false"
            value={dslCode}
            oninput={(e) =>
              handleDslTextareaInput((e.currentTarget as HTMLTextAreaElement).value)}
            onkeydown={handleDslKeyDown}
          ></textarea>

          <div class="code-footer">
            {#if dslStatus}
              <div class={['code-status', dslStatus.ok ? 'ok' : 'err']}>
                {dslStatus.msg}
              </div>
            {/if}

            <div style="display:flex; align-items:center; justify-content:space-between; gap:6px;">
              <div style="display:flex; align-items:center; gap:6px;">
                <select
                  class="code-select"
                  value={dslMode}
                  disabled={liveSyncDsl}
                  onchange={(e) =>
                    (dslMode = (e.currentTarget as HTMLSelectElement).value as
                      | 'append'
                      | 'replace')}
                >
                  <option value="append">Append</option>
                  <option value="replace">Replace</option>
                </select>

                <label
                  style="display:flex; align-items:center; gap:4px; cursor:pointer; color:var(--text-muted); font-size:11px;"
                >
                  <input
                    type="checkbox"
                    checked={liveSyncDsl}
                    onchange={(e) => {
                      liveSyncDsl = (e.currentTarget as HTMLInputElement).checked;
                      if (liveSyncDsl) {
                        dslMode = 'replace';
                        executeDslNow(true);
                      }
                    }}
                  />
                  <span>Live</span>
                </label>
              </div>

              <button
                class="action-btn primary"
                onclick={() => executeDslNow(false)}
                title="Jalankan Kode (Ctrl+Enter)"
              >
                Run
              </button>
            </div>
          </div>
        {:else}
          <div class="agent-panel-scroll">
            <div style="display:flex; flex-direction:column; gap:6px;">
              <div class="section-title-row">
                <span>Agent System Prompt</span>
              </div>
              <p style="color: var(--text-muted); line-height: 1.5;">
                Salin spesifikasi DSL &amp; JSON-RPC untuk diberikan ke AI Agent.
              </p>
              <button class="action-btn primary" onclick={copyAgentPrompt}>
                {promptCopied ? 'Tersalin' : 'Copy System Prompt'}
              </button>
            </div>

            <div style="display:flex; flex-direction:column; gap:6px;">
              <div class="section-title-row">
                <span>Browser SDK</span>
              </div>
              <div class="code-snippet-box">
{`window.kinetix.runCode(dsl, 'append')
window.kinetix.toCode(onlySelected)
window.kinetix.execOps({ ops: [...] })
window.kinetix.getState()`}
              </div>
            </div>

            <div style="display:flex; flex-direction:column; gap:6px; flex:1;">
              <div class="section-title-row">
                <span>Test JSON-RPC</span>
              </div>
              <textarea
                class="text-content-box"
                style="font-family: 'JetBrains Mono', monospace; font-size: 10.5px; min-height: 150px;"
                spellcheck="false"
                bind:value={sampleRpcJson}
              ></textarea>
              <button class="action-btn" onclick={runSampleAgentRpc}>
                Run RPC Payload
              </button>
              {#if dslStatus}
                <div class={['code-status', dslStatus.ok ? 'ok' : 'err']}>
                  {dslStatus.msg}
                </div>
              {/if}
            </div>
          </div>
        {/if}
      </section>
    {/if}

    <!-- RIGHT: INSPECTOR -->
    {#if !presentMode}
    <aside class="sidebar-right">
      <div class="panel-header">
        <span>Inspector</span>
        {#if ui && ui.selected_count > 0}
          <span>{ui.selected_count} selected</span>
        {/if}
      </div>

      {#if primarySelected}
        <!-- Alignment & Order -->
        <div class="inspector-section">
          <div class="align-grid">
            <button
              class="mini-btn"
              title="Align Left"
              onclick={() => {
                engine?.alignSelected('left');
                syncUiIfNeeded();
              }}
            >
              <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
                <path d="M2 1v10" /><rect x="4" y="3" width="6" height="2.2" fill="currentColor" stroke="none" /><rect x="4" y="6.8" width="4" height="2.2" fill="currentColor" stroke="none" />
              </svg>
            </button>
            <button
              class="mini-btn"
              title="Align Center H"
              onclick={() => {
                engine?.alignSelected('center_h');
                syncUiIfNeeded();
              }}
            >
              <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
                <path d="M6 1v10" /><rect x="2.5" y="3" width="7" height="2.2" fill="currentColor" stroke="none" /><rect x="3.5" y="6.8" width="5" height="2.2" fill="currentColor" stroke="none" />
              </svg>
            </button>
            <button
              class="mini-btn"
              title="Align Right"
              onclick={() => {
                engine?.alignSelected('right');
                syncUiIfNeeded();
              }}
            >
              <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
                <path d="M10 1v10" /><rect x="2" y="3" width="6" height="2.2" fill="currentColor" stroke="none" /><rect x="4" y="6.8" width="4" height="2.2" fill="currentColor" stroke="none" />
              </svg>
            </button>
            <button
              class="mini-btn"
              title="Align Top"
              onclick={() => {
                engine?.alignSelected('top');
                syncUiIfNeeded();
              }}
            >
              <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
                <path d="M1 2h10" /><rect x="3" y="4" width="2.2" height="6" fill="currentColor" stroke="none" /><rect x="6.8" y="4" width="2.2" height="4" fill="currentColor" stroke="none" />
              </svg>
            </button>
            <button
              class="mini-btn"
              title="Align Center V"
              onclick={() => {
                engine?.alignSelected('center_v');
                syncUiIfNeeded();
              }}
            >
              <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
                <path d="M1 6h10" /><rect x="3" y="2.5" width="2.2" height="7" fill="currentColor" stroke="none" /><rect x="6.8" y="3.5" width="2.2" height="5" fill="currentColor" stroke="none" />
              </svg>
            </button>
            <button
              class="mini-btn"
              title="Align Bottom"
              onclick={() => {
                engine?.alignSelected('bottom');
                syncUiIfNeeded();
              }}
            >
              <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
                <path d="M1 10h10" /><rect x="3" y="2" width="2.2" height="6" fill="currentColor" stroke="none" /><rect x="6.8" y="4" width="2.2" height="4" fill="currentColor" stroke="none" />
              </svg>
            </button>
          </div>

          <div class="prop-grid-2">
            <button
              class="mini-btn"
              onclick={() => {
                engine?.reorderSelected('front');
                syncUiIfNeeded();
              }}>Bring Front</button
            >
            <button
              class="mini-btn"
              onclick={() => {
                engine?.reorderSelected('back');
                syncUiIfNeeded();
              }}>Send Back</button
            >
          </div>
        </div>

        <!-- Transform -->
        <div class="inspector-section">
          <div class="section-title-row">
            <button
              class="section-collapse-btn"
              onclick={() => (openSections.layout = !openSections.layout)}
            >
              <svg
                width="9"
                height="9"
                viewBox="0 0 10 10"
                fill="none"
                stroke="currentColor"
                stroke-width="1.5"
                style={openSections.layout ? 'transform: rotate(90deg);' : ''}
              >
                <path d="M3.5 2L6.8 5L3.5 8" />
              </svg>
              <span>Layout</span>
            </button>
            <span style="font-weight:400">{primarySelected.kind}</span>
          </div>
          {#if openSections.layout}
          <div class="prop-grid-2">
            <label class="prop-field">
              <span class="prop-label">X</span>
              <input
                type="number"
                value={Math.round(primarySelected.x)}
                onchange={(e) => setProp('x', (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
            <label class="prop-field">
              <span class="prop-label">Y</span>
              <input
                type="number"
                value={Math.round(primarySelected.y)}
                onchange={(e) => setProp('y', (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
            <label class="prop-field">
              <span class="prop-label">W</span>
              <input
                type="number"
                min="2"
                value={Math.round(primarySelected.width)}
                onchange={(e) => setProp('width', (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
            <label class="prop-field">
              <span class="prop-label">H</span>
              <input
                type="number"
                min="2"
                value={Math.round(primarySelected.height)}
                onchange={(e) => setProp('height', (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
            <label class="prop-field">
              <span class="prop-label">Deg</span>
              <input
                type="number"
                value={Math.round(primarySelected.rotation)}
                onchange={(e) => setProp('rotation', (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
            <label class="prop-field">
              <span class="prop-label">Rad</span>
              <input
                type="number"
                min="0"
                value={Math.round(primarySelected.corner_radius)}
                onchange={(e) =>
                  setProp('corner_radius', (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
          </div>

          <label class="prop-field">
            <span class="prop-label">Op</span>
            <input
              type="range"
              min="0"
              max="100"
              value={Math.round(primarySelected.opacity * 100)}
              oninput={(e) =>
                setProp('opacity', Number((e.currentTarget as HTMLInputElement).value) / 100)}
            />
            <span style="font-family: 'JetBrains Mono', monospace; width: 34px; text-align:right">
              {Math.round(primarySelected.opacity * 100)}%
            </span>
          </label>
          {/if}
        </div>

        <!-- Fill (Solid Color or Image Fill — like Figma!) -->
        {#if primarySelected.kind !== 'line'}
          <div class="inspector-section">
            <div class="section-title-row">
              <button
                class="section-collapse-btn"
                onclick={() => (openSections.fill = !openSections.fill)}
              >
                <svg
                  width="9"
                  height="9"
                  viewBox="0 0 10 10"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.5"
                  style={openSections.fill ? 'transform: rotate(90deg);' : ''}
                >
                  <path d="M3.5 2L6.8 5L3.5 8" />
                </svg>
                <span>Fill</span>
              </button>
              <input
                type="checkbox"
                checked={primarySelected.fill.enabled || primarySelected.kind === 'image'}
                onchange={(e) =>
                  setProp('fill_enabled', (e.currentTarget as HTMLInputElement).checked)}
              />
            </div>

            {#if openSections.fill}

            {#if primarySelected.kind !== 'text'}
              <div class="prop-grid-2">
                <button
                  class={['mini-btn', activeFillTab === 'solid' && 'active']}
                  onclick={() => {
                    fillModeOverride = 'solid';
                    if (primarySelected.image_src && primarySelected.kind !== 'image') {
                      setProp('image_src', '');
                    }
                  }}
                >
                  Solid
                </button>
                <button
                  class={['mini-btn', activeFillTab === 'image' && 'active']}
                  onclick={() => {
                    fillModeOverride = 'image';
                  }}
                >
                  Image
                </button>
              </div>
            {/if}

            {#if activeFillTab === 'image' && primarySelected.kind !== 'text'}
              {#if primarySelected.image_src}
                <div
                  style="height: 84px; border: 1px solid var(--border); border-radius: 3px; overflow: hidden; background: var(--bg-input);"
                >
                  <img
                    src={primarySelected.image_src}
                    alt="Fill preview"
                    style="width: 100%; height: 100%; object-fit: cover; display: block;"
                  />
                </div>
              {/if}

              <div class="prop-grid-2">
                <button
                  class="action-btn"
                  style={primarySelected.image_src ? '' : 'grid-column: span 2;'}
                  onclick={() => replaceImageInputEl?.click()}
                >
                  {primarySelected.image_src ? 'Replace Image' : 'Choose Image'}
                </button>
                {#if primarySelected.image_src && primarySelected.kind !== 'image'}
                  <button
                    class="action-btn"
                    onclick={() => {
                      setProp('image_src', '');
                      fillModeOverride = 'solid';
                    }}
                  >
                    Remove
                  </button>
                {/if}
              </div>

              <label class="prop-field">
                <span class="prop-label">URL</span>
                <input
                  type="text"
                  placeholder="https://..."
                  value={primarySelected.image_src?.startsWith('data:')
                    ? ''
                    : (primarySelected.image_src ?? '')}
                  onchange={(e) => {
                    const url = (e.currentTarget as HTMLInputElement).value.trim();
                    if (url) setProp('image_src', url);
                  }}
                />
              </label>
            {:else}
              <div class="color-row">
                <input
                  class="color-swatch-input"
                  type="color"
                  value={primarySelected.fill.color.hex}
                  oninput={(e) => setProp('fill_color', (e.currentTarget as HTMLInputElement).value)}
                />
                <label class="prop-field" style="flex: 1">
                  <input
                    type="text"
                    value={primarySelected.fill.color.hex}
                    onchange={(e) =>
                      setProp('fill_color', (e.currentTarget as HTMLInputElement).value)}
                  />
                </label>
                <label class="prop-field" style="flex: 0 0 68px; min-width: 68px;">
                  <input
                    type="number"
                    min="0"
                    max="100"
                    value={Math.round(primarySelected.fill.color.a * 100)}
                    onchange={(e) =>
                      setProp(
                        'fill_alpha',
                        Number((e.currentTarget as HTMLInputElement).value) / 100
                      )}
                  />
                  <span class="prop-label">%</span>
                </label>
              </div>
              <div class="palette-dots">
                {#each SWATCHES as hex}
                  <button
                    class="palette-dot"
                    style={`background: ${hex}`}
                    title={hex}
                    onclick={() => {
                      setProp('fill_enabled', true);
                      setProp('fill_color', hex);
                    }}
                  ></button>
                {/each}
              </div>
            {/if}
            {/if}
          </div>
        {/if}

        <!-- Stroke -->
        <div class="inspector-section">
          <div class="section-title-row">
            <button
              class="section-collapse-btn"
              onclick={() => (openSections.stroke = !openSections.stroke)}
            >
              <svg
                width="9"
                height="9"
                viewBox="0 0 10 10"
                fill="none"
                stroke="currentColor"
                stroke-width="1.5"
                style={openSections.stroke ? 'transform: rotate(90deg);' : ''}
              >
                <path d="M3.5 2L6.8 5L3.5 8" />
              </svg>
              <span>Stroke</span>
            </button>
            <input
              type="checkbox"
              checked={primarySelected.stroke.enabled}
              onchange={(e) =>
                setProp('stroke_enabled', (e.currentTarget as HTMLInputElement).checked)}
            />
          </div>
          {#if openSections.stroke}
          <div class="color-row">
            <input
              class="color-swatch-input"
              type="color"
              value={primarySelected.stroke.color.hex}
              oninput={(e) =>
                setProp('stroke_color', (e.currentTarget as HTMLInputElement).value)}
            />
            <label class="prop-field" style="flex: 1">
              <input
                type="text"
                value={primarySelected.stroke.color.hex}
                onchange={(e) =>
                  setProp('stroke_color', (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
            <label class="prop-field" style="width: 64px">
              <span class="prop-label">W</span>
              <input
                type="number"
                min="0"
                step="0.5"
                value={primarySelected.stroke.width}
                onchange={(e) =>
                  setProp('stroke_width', (e.currentTarget as HTMLInputElement).value)}
              />
            </label>
          </div>
          {/if}
        </div>

        <!-- Shadow -->
        <div class="inspector-section">
          <div class="section-title-row">
            <button
              class="section-collapse-btn"
              onclick={() => (openSections.shadow = !openSections.shadow)}
            >
              <svg
                width="9"
                height="9"
                viewBox="0 0 10 10"
                fill="none"
                stroke="currentColor"
                stroke-width="1.5"
                style={openSections.shadow ? 'transform: rotate(90deg);' : ''}
              >
                <path d="M3.5 2L6.8 5L3.5 8" />
              </svg>
              <span>Shadow</span>
            </button>
            <input
              type="checkbox"
              checked={primarySelected.shadow.enabled}
              onchange={(e) =>
                setProp('shadow_enabled', (e.currentTarget as HTMLInputElement).checked)}
            />
          </div>
          {#if openSections.shadow && primarySelected.shadow.enabled}
            <div class="prop-grid-2">
              <label class="prop-field">
                <span class="prop-label">Blur</span>
                <input
                  type="number"
                  min="0"
                  value={Math.round(primarySelected.shadow.blur)}
                  onchange={(e) =>
                    setProp('shadow_blur', (e.currentTarget as HTMLInputElement).value)}
                />
              </label>
              <label class="prop-field">
                <span class="prop-label">Y</span>
                <input
                  type="number"
                  value={Math.round(primarySelected.shadow.offset_y)}
                  onchange={(e) =>
                    setProp('shadow_y', (e.currentTarget as HTMLInputElement).value)}
                />
              </label>
            </div>
          {/if}
        </div>

        <!-- Typography -->
        {#if primarySelected.text}
          <div class="inspector-section">
            <div class="section-title-row">
              <button
                class="section-collapse-btn"
                onclick={() => (openSections.text = !openSections.text)}
              >
                <svg
                  width="9"
                  height="9"
                  viewBox="0 0 10 10"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.5"
                  style={openSections.text ? 'transform: rotate(90deg);' : ''}
                >
                  <path d="M3.5 2L6.8 5L3.5 8" />
                </svg>
                <span>Text</span>
              </button>
            </div>
            {#if openSections.text}
            <textarea
              class="text-content-box"
              value={primarySelected.text.content}
              oninput={(e) =>
                setProp('text_content', (e.currentTarget as HTMLTextAreaElement).value)}
            ></textarea>
            <div class="prop-grid-2">
              <label class="prop-field">
                <span class="prop-label">Sz</span>
                <input
                  type="number"
                  min="6"
                  max="240"
                  value={primarySelected.text.font_size}
                  onchange={(e) =>
                    setProp('font_size', (e.currentTarget as HTMLInputElement).value)}
                />
              </label>
              <label class="prop-field">
                <select
                  value={String(primarySelected.text.font_weight)}
                  onchange={(e) =>
                    setProp('font_weight', (e.currentTarget as HTMLSelectElement).value)}
                >
                  <option value="400">Regular</option>
                  <option value="500">Medium</option>
                  <option value="600">SemiBold</option>
                  <option value="700">Bold</option>
                </select>
              </label>
            </div>
            <div class="prop-grid-2" style="grid-template-columns: repeat(3, 1fr)">
              <button
                class={['mini-btn', primarySelected.text.align === 'left' && 'active']}
                onclick={() => setProp('text_align', 'left')}>Left</button
              >
              <button
                class={['mini-btn', primarySelected.text.align === 'center' && 'active']}
                onclick={() => setProp('text_align', 'center')}>Center</button
              >
              <button
                class={['mini-btn', primarySelected.text.align === 'right' && 'active']}
                onclick={() => setProp('text_align', 'right')}>Right</button
              >
            </div>
            {/if}
          </div>
        {/if}

        <!-- Prototype / Interaction Link -->
        <div class="inspector-section">
          <div class="section-title-row">
            <button
              class="section-collapse-btn"
              onclick={() => (openSections.proto = !openSections.proto)}
            >
              <svg
                width="9"
                height="9"
                viewBox="0 0 10 10"
                fill="none"
                stroke="currentColor"
                stroke-width="1.5"
                style={openSections.proto ? 'transform: rotate(90deg);' : ''}
              >
                <path d="M3.5 2L6.8 5L3.5 8" />
              </svg>
              <span>Prototype (On Click)</span>
            </button>
          </div>
          {#if openSections.proto}
          <label class="prop-field">
            <span class="prop-label">Go</span>
            <select
              value={String(primarySelected.link_to ?? 0)}
              onchange={(e) => {
                setProp('link_to', (e.currentTarget as HTMLSelectElement).value);
                if (engine) protoLinks = engine.getProtoLinks();
              }}
            >
              <option value="0">None</option>
              {#each framesList as fr (fr.id)}
                {#if fr.id !== primarySelected.id}
                  <option value={String(fr.id)}>{fr.name}</option>
                {/if}
              {/each}
            </select>
          </label>
          {/if}
        </div>

        <!-- Actions -->
        <div class="inspector-section">
          <div class="prop-grid-2">
            <button
              class="action-btn"
              onclick={() => {
                engine?.duplicateSelected();
                syncUiIfNeeded();
              }}>Duplicate</button
            >
            <button
              class="action-btn"
              style="color: var(--status-err);"
              onclick={() => {
                engine?.deleteSelected();
                syncUiIfNeeded();
              }}>Delete</button
            >
          </div>
        </div>
      {:else}
        <div class="inspector-section">
          <div class="section-title-row">
            <span>Shortcuts</span>
          </div>
          <div class="shortcut-list">
            <div class="shortcut-item">
              <span>Select / Hand</span>
              <span class="kbd-pill">V / H</span>
            </div>
            <div class="shortcut-item">
              <span>Frame / Rect</span>
              <span class="kbd-pill">F / R</span>
            </div>
            <div class="shortcut-item">
              <span>Ellipse / Line / Text</span>
              <span class="kbd-pill">O / L / T</span>
            </div>
            <div class="shortcut-item">
              <span>Code Panel</span>
              <span class="kbd-pill">Ctrl+`</span>
            </div>
            <div class="shortcut-item">
              <span>Pan Canvas</span>
              <span class="kbd-pill">Space+Drag</span>
            </div>
            <div class="shortcut-item">
              <span>Zoom</span>
              <span class="kbd-pill">Ctrl+Wheel</span>
            </div>
            <div class="shortcut-item">
              <span>Undo / Redo</span>
              <span class="kbd-pill">Ctrl+Z / Y</span>
            </div>
            <div class="shortcut-item">
              <span>Edit Text</span>
              <span class="kbd-pill">Double Click</span>
            </div>
          </div>
        </div>
      {/if}
    </aside>
    {/if}
  </div>
</div>
