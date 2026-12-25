import * as THREE from 'three';

export type Primitive3DKind =
  | 'box'
  | 'sphere'
  | 'cylinder'
  | 'cone'
  | 'torus'
  | 'torusknot'
  | 'icosahedron';

export type MaterialPresetId = 'glossy' | 'matte' | 'metallic' | 'glass' | 'neon' | 'wireframe';
export type StudioEnvId = 'studio-dark' | 'studio-light' | 'cyber' | 'sunset' | 'mint';

export interface Scene3DObjectDto {
  id: string;
  name: string;
  kind: Primitive3DKind;
  visible: boolean;
  pos: [number, number, number];
  rotDeg: [number, number, number];
  scale: [number, number, number];
  color: string;
  metalness: number;
  roughness: number;
  opacity: number;
  emissiveIntensity: number;
  wireframe: boolean;
  animSpin: boolean;
  animFloat: boolean;
  animPulse: boolean;
}

export interface Studio3DSnapshot {
  objects: Scene3DObjectDto[];
  selectedId: string | null;
  env: StudioEnvId;
  playing: boolean;
  showGrid: boolean;
}

export interface Studio3DController {
  addPrimitive: (kind: Primitive3DKind) => string;
  select: (id: string | null) => void;
  updateObject: (id: string, patch: Partial<Scene3DObjectDto>) => void;
  applyMaterialPreset: (id: string, preset: MaterialPresetId) => void;
  duplicateSelected: () => void;
  deleteSelected: () => void;
  setEnv: (env: StudioEnvId) => void;
  setPlaying: (playing: boolean) => void;
  setShowGrid: (show: boolean) => void;
  resetCamera: () => void;
  exportPngDataUrl: () => string;
  exportObjText: () => string;
  dispose: () => void;
}

interface InternalObj {
  dto: Scene3DObjectDto;
  mesh: THREE.Mesh;
  mat: THREE.MeshPhysicalMaterial;
  baseY: number;
}

const ENV_PRESETS: Record<
  StudioEnvId,
  { bg: number; grid1: number; grid2: number; key: number; fill: number; rim: number; amb: number }
> = {
  'studio-dark': {
    bg: 0x11131b,
    grid1: 0x2c3248,
    grid2: 0x1c2030,
    key: 0xffffff,
    fill: 0x38bdf8,
    rim: 0xf472b6,
    amb: 0.55
  },
  'studio-light': {
    bg: 0xeef1f7,
    grid1: 0xcbd2e1,
    grid2: 0xdce1ec,
    key: 0xffffff,
    fill: 0x60a5fa,
    rim: 0xfb7185,
    amb: 0.95
  },
  cyber: {
    bg: 0x070814,
    grid1: 0x00f5d4,
    grid2: 0x1a1e38,
    key: 0x00f5d4,
    fill: 0xf15bb5,
    rim: 0x9b5de5,
    amb: 0.45
  },
  sunset: {
    bg: 0x160c14,
    grid1: 0xff5e5b,
    grid2: 0x2d1828,
    key: 0xffbe0b,
    fill: 0xff006e,
    rim: 0x8338ec,
    amb: 0.5
  },
  mint: {
    bg: 0xe6f7f2,
    grid1: 0x99d9c8,
    grid2: 0xc7ece2,
    key: 0xffffff,
    fill: 0x10b981,
    rim: 0x0ea5e9,
    amb: 0.9
  }
};

function makeGeometry(kind: Primitive3DKind): THREE.BufferGeometry {
  switch (kind) {
    case 'box':
      return new THREE.BoxGeometry(1.3, 1.3, 1.3);
    case 'sphere':
      return new THREE.SphereGeometry(0.82, 40, 32);
    case 'cylinder':
      return new THREE.CylinderGeometry(0.65, 0.65, 1.5, 36);
    case 'cone':
      return new THREE.ConeGeometry(0.75, 1.55, 36);
    case 'torus':
      return new THREE.TorusGeometry(0.82, 0.26, 24, 64);
    case 'torusknot':
      return new THREE.TorusKnotGeometry(0.72, 0.22, 128, 24);
    case 'icosahedron':
      return new THREE.IcosahedronGeometry(0.85, 0);
  }
}

export function mountStudio3DEditor(
  canvas: HTMLCanvasElement,
  initialTheme: 'dark' | 'light',
  onChange: (snap: Studio3DSnapshot) => void
): Studio3DController {
  const renderer = new THREE.WebGLRenderer({
    canvas,
    antialias: true,
    preserveDrawingBuffer: true,
    powerPreference: 'high-performance'
  });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFShadowMap;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.15;

  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(44, 1, 0.1, 150);

  // Studio Lighting Rig
  const ambientLight = new THREE.AmbientLight(0xffffff, 0.6);
  scene.add(ambientLight);

  const keyLight = new THREE.DirectionalLight(0xffffff, 1.6);
  keyLight.position.set(6, 10, 7);
  keyLight.castShadow = true;
  keyLight.shadow.mapSize.set(1024, 1024);
  keyLight.shadow.camera.near = 1;
  keyLight.shadow.camera.far = 30;
  keyLight.shadow.camera.left = -8;
  keyLight.shadow.camera.right = 8;
  keyLight.shadow.camera.top = 8;
  keyLight.shadow.camera.bottom = -8;
  scene.add(keyLight);

  const fillLight = new THREE.PointLight(0x38bdf8, 4.0, 22, 1.4);
  fillLight.position.set(-5.5, 4.5, 4.5);
  scene.add(fillLight);

  const rimLight = new THREE.PointLight(0xf472b6, 4.2, 22, 1.4);
  rimLight.position.set(5.5, 3.2, -5.5);
  scene.add(rimLight);

  // Subtle shadow-catching studio floor
  const floorMat = new THREE.ShadowMaterial({ opacity: 0.22 });
  const floorMesh = new THREE.Mesh(new THREE.PlaneGeometry(40, 40), floorMat);
  floorMesh.rotation.x = -Math.PI / 2;
  floorMesh.position.y = -0.002;
  floorMesh.receiveShadow = true;
  scene.add(floorMesh);

  let gridHelper = new THREE.GridHelper(24, 24, 0x2c3248, 0x1c2030);
  scene.add(gridHelper);

  let selectionBox: THREE.BoxHelper | null = null;

  let currentEnv: StudioEnvId = initialTheme === 'light' ? 'studio-light' : 'studio-dark';
  let playing = true;
  let showGrid = true;
  let selectedId: string | null = null;
  let nextObjNum = 1;
  const items: InternalObj[] = [];

  // Spherical Orbit Camera State
  let camTarget = new THREE.Vector3(0, 1.2, 0);
  let camTheta = 0.62;
  let camPhi = 1.12;
  let camRadius = 9.2;

  function updateCameraTransform() {
    const sinPhi = Math.sin(camPhi);
    camera.position.set(
      camTarget.x + camRadius * sinPhi * Math.sin(camTheta),
      camTarget.y + camRadius * Math.cos(camPhi),
      camTarget.z + camRadius * sinPhi * Math.cos(camTheta)
    );
    camera.lookAt(camTarget);
  }
  updateCameraTransform();

  function emitSnapshot() {
    onChange({
      objects: items.map((it) => ({
        ...it.dto,
        pos: [...it.dto.pos],
        rotDeg: [...it.dto.rotDeg],
        scale: [...it.dto.scale]
      })),
      selectedId,
      env: currentEnv,
      playing,
      showGrid
    });
  }

  function refreshSelectionBox() {
    if (selectionBox) {
      scene.remove(selectionBox);
      selectionBox.dispose();
      selectionBox = null;
    }
    const sel = items.find((i) => i.dto.id === selectedId);
    if (sel && sel.dto.visible) {
      selectionBox = new THREE.BoxHelper(sel.mesh, 0x0d99ff);
      scene.add(selectionBox);
    }
  }

  function applyDtoToMesh(it: InternalObj) {
    const d = it.dto;
    it.mesh.visible = d.visible;
    it.mesh.position.set(d.pos[0], d.pos[1], d.pos[2]);
    it.baseY = d.pos[1];
    it.mesh.rotation.set(
      THREE.MathUtils.degToRad(d.rotDeg[0]),
      THREE.MathUtils.degToRad(d.rotDeg[1]),
      THREE.MathUtils.degToRad(d.rotDeg[2])
    );
    it.mesh.scale.set(d.scale[0], d.scale[1], d.scale[2]);
    it.mat.color.set(d.color);
    it.mat.metalness = d.metalness;
    it.mat.roughness = d.roughness;
    it.mat.opacity = d.opacity;
    it.mat.transparent = d.opacity < 0.99;
    it.mat.emissive.set(d.color);
    it.mat.emissiveIntensity = d.emissiveIntensity;
    it.mat.wireframe = d.wireframe;
    it.mat.needsUpdate = true;
  }

  function createObject(partial: Partial<Scene3DObjectDto> & { kind: Primitive3DKind }): string {
    const id = `obj_${nextObjNum++}`;
    const labelMap: Record<Primitive3DKind, string> = {
      box: 'Cube',
      sphere: 'Sphere',
      cylinder: 'Cylinder',
      cone: 'Cone',
      torus: 'Torus Ring',
      torusknot: 'Sculpt Knot',
      icosahedron: 'Crystal Prism'
    };
    const dto: Scene3DObjectDto = {
      id,
      name: partial.name ?? `${labelMap[partial.kind]} ${nextObjNum - 1}`,
      kind: partial.kind,
      visible: partial.visible ?? true,
      pos: partial.pos ?? [0, 1.1, 0],
      rotDeg: partial.rotDeg ?? [0, 0, 0],
      scale: partial.scale ?? [1, 1, 1],
      color: partial.color ?? '#0d99ff',
      metalness: partial.metalness ?? 0.25,
      roughness: partial.roughness ?? 0.22,
      opacity: partial.opacity ?? 1.0,
      emissiveIntensity: partial.emissiveIntensity ?? 0.08,
      wireframe: partial.wireframe ?? false,
      animSpin: partial.animSpin ?? false,
      animFloat: partial.animFloat ?? false,
      animPulse: partial.animPulse ?? false
    };

    const mat = new THREE.MeshPhysicalMaterial({
      color: dto.color,
      metalness: dto.metalness,
      roughness: dto.roughness,
      clearcoat: 0.45,
      clearcoatRoughness: 0.15
    });
    const mesh = new THREE.Mesh(makeGeometry(dto.kind), mat);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    mesh.userData.studioId = id;
    scene.add(mesh);

    const internal: InternalObj = { dto, mesh, mat, baseY: dto.pos[1] };
    applyDtoToMesh(internal);
    items.push(internal);
    return id;
  }

  function applyEnv(env: StudioEnvId) {
    currentEnv = env;
    const cfg = ENV_PRESETS[env];
    scene.background = new THREE.Color(cfg.bg);
    ambientLight.intensity = cfg.amb;
    keyLight.color.setHex(cfg.key);
    fillLight.color.setHex(cfg.fill);
    rimLight.color.setHex(cfg.rim);

    scene.remove(gridHelper);
    gridHelper.dispose();
    gridHelper = new THREE.GridHelper(24, 24, cfg.grid1, cfg.grid2);
    gridHelper.visible = showGrid;
    scene.add(gridHelper);
    emitSnapshot();
  }

  // Seed a stunning Starter 3D Composition!
  const heroId = createObject({
    kind: 'torusknot',
    name: 'Hero Sculpture',
    pos: [0, 1.85, 0],
    color: '#00d2ff',
    metalness: 0.45,
    roughness: 0.14,
    emissiveIntensity: 0.18,
    animSpin: true,
    animFloat: true
  });
  createObject({
    kind: 'cylinder',
    name: 'Studio Pedestal',
    pos: [0, 0.28, 0],
    scale: [2.4, 0.36, 2.4],
    color: '#252a42',
    metalness: 0.3,
    roughness: 0.35,
    emissiveIntensity: 0.0
  });
  createObject({
    kind: 'sphere',
    name: 'Magenta Orb',
    pos: [-2.45, 1.75, 0.85],
    scale: [0.68, 0.68, 0.68],
    color: '#ff2e93',
    metalness: 0.2,
    roughness: 0.12,
    emissiveIntensity: 0.22,
    animFloat: true,
    animPulse: true
  });
  createObject({
    kind: 'icosahedron',
    name: 'Amber Crystal',
    pos: [2.5, 1.55, -0.65],
    scale: [0.75, 0.75, 0.75],
    color: '#ffb800',
    metalness: 0.6,
    roughness: 0.18,
    emissiveIntensity: 0.15,
    animSpin: true
  });
  createObject({
    kind: 'torus',
    name: 'Halo Ring',
    pos: [0, 1.85, 0],
    rotDeg: [72, 18, 0],
    scale: [2.35, 2.35, 0.45],
    color: '#7c4dff',
    metalness: 0.5,
    roughness: 0.15,
    opacity: 0.78,
    emissiveIntensity: 0.35,
    animSpin: true
  });

  selectedId = heroId;
  applyEnv(currentEnv);
  refreshSelectionBox();

  // ==========================================================================
  // Pointer Interaction: Click-to-Select, Drag Selected on XZ Plane, Orbit/Pan
  // ==========================================================================
  const raycaster = new THREE.Raycaster();
  const dragPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
  const dragIntersect = new THREE.Vector3();
  const dragOffset = new THREE.Vector3();

  let dragMode: 'none' | 'orbit' | 'pan' | 'move-obj' = 'none';
  let lastX = 0;
  let lastY = 0;
  let downX = 0;
  let downY = 0;

  function pointerToNdc(e: PointerEvent): THREE.Vector2 {
    const r = canvas.getBoundingClientRect();
    return new THREE.Vector2(
      ((e.clientX - r.left) / Math.max(1, r.width)) * 2 - 1,
      -((e.clientY - r.top) / Math.max(1, r.height)) * 2 + 1
    );
  }

  const onPointerDown = (e: PointerEvent) => {
    canvas.setPointerCapture(e.pointerId);
    lastX = e.clientX;
    lastY = e.clientY;
    downX = e.clientX;
    downY = e.clientY;

    if (e.button === 2 || (e.button === 0 && e.shiftKey)) {
      dragMode = 'pan';
      return;
    }

    if (e.button === 0) {
      raycaster.setFromCamera(pointerToNdc(e), camera);
      const hits = raycaster.intersectObjects(
        items.filter((i) => i.dto.visible).map((i) => i.mesh),
        false
      );
      if (hits.length > 0) {
        const hitId = String(hits[0].object.userData.studioId);
        selectedId = hitId;
        refreshSelectionBox();
        emitSnapshot();

        // Start dragging object smoothly on its horizontal plane
        const sel = items.find((i) => i.dto.id === hitId);
        if (sel) {
          dragPlane.setFromNormalAndCoplanarPoint(new THREE.Vector3(0, 1, 0), sel.mesh.position);
          if (raycaster.ray.intersectPlane(dragPlane, dragIntersect)) {
            dragOffset.copy(sel.mesh.position).sub(dragIntersect);
            dragMode = 'move-obj';
            return;
          }
        }
      }
      dragMode = 'orbit';
    }
  };

  const onPointerMove = (e: PointerEvent) => {
    if (dragMode === 'none') return;
    const dx = e.clientX - lastX;
    const dy = e.clientY - lastY;
    lastX = e.clientX;
    lastY = e.clientY;

    if (dragMode === 'orbit') {
      camTheta -= dx * 0.008;
      camPhi = Math.max(0.18, Math.min(Math.PI * 0.48, camPhi - dy * 0.008));
      updateCameraTransform();
    } else if (dragMode === 'pan') {
      const panSpeed = camRadius * 0.0014;
      const right = new THREE.Vector3();
      const up = new THREE.Vector3();
      camera.matrix.extractBasis(right, up, new THREE.Vector3());
      camTarget.addScaledVector(right, -dx * panSpeed);
      camTarget.addScaledVector(up, dy * panSpeed);
      updateCameraTransform();
    } else if (dragMode === 'move-obj' && selectedId) {
      const sel = items.find((i) => i.dto.id === selectedId);
      if (sel) {
        raycaster.setFromCamera(pointerToNdc(e), camera);
        if (raycaster.ray.intersectPlane(dragPlane, dragIntersect)) {
          const nx = Math.round((dragIntersect.x + dragOffset.x) * 20) / 20;
          const nz = Math.round((dragIntersect.z + dragOffset.z) * 20) / 20;
          sel.dto.pos[0] = nx;
          sel.dto.pos[2] = nz;
          sel.mesh.position.x = nx;
          sel.mesh.position.z = nz;
          if (selectionBox) selectionBox.update();
          emitSnapshot();
        }
      }
    }
  };

  const onPointerUp = (e: PointerEvent) => {
    if (canvas.hasPointerCapture(e.pointerId)) {
      canvas.releasePointerCapture(e.pointerId);
    }
    const moved = Math.hypot(e.clientX - downX, e.clientY - downY);
    if (dragMode === 'orbit' && moved < 4) {
      // Clicked empty space -> deselect
      selectedId = null;
      refreshSelectionBox();
      emitSnapshot();
    }
    dragMode = 'none';
  };

  const onWheel = (e: WheelEvent) => {
    e.preventDefault();
    camRadius = Math.max(2.5, Math.min(28, camRadius * (1 + e.deltaY * 0.001)));
    updateCameraTransform();
  };

  const onContextMenu = (e: MouseEvent) => e.preventDefault();

  canvas.addEventListener('pointerdown', onPointerDown);
  canvas.addEventListener('pointermove', onPointerMove);
  canvas.addEventListener('pointerup', onPointerUp);
  canvas.addEventListener('wheel', onWheel, { passive: false });
  canvas.addEventListener('contextmenu', onContextMenu);

  const resize = () => {
    const p = canvas.parentElement;
    if (!p) return;
    const w = Math.max(1, p.clientWidth);
    const h = Math.max(1, p.clientHeight);
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
    renderer.setSize(w, h, false);
  };
  const ro = new ResizeObserver(resize);
  if (canvas.parentElement) ro.observe(canvas.parentElement);
  resize();

  let rafId = 0;
  let disposed = false;
  let lastMs = performance.now();
  let animTime = 0;

  const loop = () => {
    if (disposed) return;
    rafId = requestAnimationFrame(loop);

    const now = performance.now();
    const dt = Math.min((now - lastMs) / 1000, 0.05);
    lastMs = now;

    if (playing) {
      animTime += dt;
      for (let i = 0; i < items.length; i++) {
        const it = items[i];
        if (!it.dto.visible) continue;
        if (it.dto.animSpin) {
          it.mesh.rotation.y += dt * 0.85;
          it.mesh.rotation.x += dt * 0.25;
        }
        if (it.dto.animFloat) {
          it.mesh.position.y = it.baseY + Math.sin(animTime * 2.0 + i * 1.3) * 0.18;
        }
        if (it.dto.animPulse) {
          const p = 1 + Math.sin(animTime * 3.0 + i) * 0.08;
          it.mesh.scale.set(
            it.dto.scale[0] * p,
            it.dto.scale[1] * p,
            it.dto.scale[2] * p
          );
        }
      }
      if (selectionBox) selectionBox.update();
    }

    renderer.render(scene, camera);
  };
  loop();

  return {
    addPrimitive(kind) {
      const offset = (items.length % 5) * 0.65 - 1.3;
      const colors = ['#00d2ff', '#ff2e93', '#ffb800', '#10b981', '#7c4dff'];
      const id = createObject({
        kind,
        pos: [offset, 1.2, (items.length % 3) * 0.6 - 0.6],
        color: colors[items.length % colors.length]
      });
      selectedId = id;
      refreshSelectionBox();
      emitSnapshot();
      return id;
    },
    select(id) {
      selectedId = id;
      refreshSelectionBox();
      emitSnapshot();
    },
    updateObject(id, patch) {
      const it = items.find((i) => i.dto.id === id);
      if (!it) return;
      Object.assign(it.dto, patch);
      applyDtoToMesh(it);
      refreshSelectionBox();
      emitSnapshot();
    },
    applyMaterialPreset(id, preset) {
      const presets: Record<MaterialPresetId, Partial<Scene3DObjectDto>> = {
        glossy: { metalness: 0.2, roughness: 0.12, opacity: 1, emissiveIntensity: 0.08, wireframe: false },
        matte: { metalness: 0.0, roughness: 0.88, opacity: 1, emissiveIntensity: 0.0, wireframe: false },
        metallic: { metalness: 0.92, roughness: 0.18, opacity: 1, emissiveIntensity: 0.05, wireframe: false },
        glass: { metalness: 0.1, roughness: 0.06, opacity: 0.42, emissiveIntensity: 0.1, wireframe: false },
        neon: { metalness: 0.15, roughness: 0.2, opacity: 1, emissiveIntensity: 0.85, wireframe: false },
        wireframe: { metalness: 0.2, roughness: 0.3, opacity: 1, emissiveIntensity: 0.3, wireframe: true }
      };
      const it = items.find((i) => i.dto.id === id);
      if (!it) return;
      Object.assign(it.dto, presets[preset]);
      applyDtoToMesh(it);
      emitSnapshot();
    },
    duplicateSelected() {
      const src = items.find((i) => i.dto.id === selectedId);
      if (!src) return;
      const id = createObject({
        ...src.dto,
        name: `${src.dto.name} Copy`,
        pos: [src.dto.pos[0] + 1.2, src.dto.pos[1], src.dto.pos[2] + 0.4]
      });
      selectedId = id;
      refreshSelectionBox();
      emitSnapshot();
    },
    deleteSelected() {
      const idx = items.findIndex((i) => i.dto.id === selectedId);
      if (idx === -1) return;
      const [removed] = items.splice(idx, 1);
      scene.remove(removed.mesh);
      removed.mesh.geometry.dispose();
      removed.mat.dispose();
      selectedId = items[0]?.dto.id ?? null;
      refreshSelectionBox();
      emitSnapshot();
    },
    setEnv(env) {
      applyEnv(env);
    },
    setPlaying(p) {
      playing = p;
      emitSnapshot();
    },
    setShowGrid(show) {
      showGrid = show;
      gridHelper.visible = show;
      emitSnapshot();
    },
    resetCamera() {
      camTarget.set(0, 1.2, 0);
      camTheta = 0.62;
      camPhi = 1.12;
      camRadius = 9.2;
      updateCameraTransform();
    },
    exportPngDataUrl() {
      const prevSel = selectionBox?.visible ?? false;
      if (selectionBox) selectionBox.visible = false;
      renderer.render(scene, camera);
      const url = canvas.toDataURL('image/png');
      if (selectionBox) selectionBox.visible = prevSel;
      return url;
    },
    exportObjText() {
      let out = '# Kinetix 3D Studio Export (.OBJ)\n';
      let vOffset = 1;
      const v = new THREE.Vector3();
      for (const it of items) {
        if (!it.dto.visible) continue;
        it.mesh.updateMatrixWorld(true);
        const geo = it.mesh.geometry;
        const posAttr = geo.attributes.position;
        if (!posAttr) continue;
        out += `o ${it.dto.name.replace(/\s+/g, '_')}\n`;
        for (let i = 0; i < posAttr.count; i++) {
          v.fromBufferAttribute(posAttr, i).applyMatrix4(it.mesh.matrixWorld);
          out += `v ${v.x.toFixed(4)} ${v.y.toFixed(4)} ${v.z.toFixed(4)}\n`;
        }
        const index = geo.index;
        if (index) {
          for (let i = 0; i < index.count; i += 3) {
            const a = index.getX(i) + vOffset;
            const b = index.getX(i + 1) + vOffset;
            const c = index.getX(i + 2) + vOffset;
            out += `f ${a} ${b} ${c}\n`;
          }
        } else {
          for (let i = 0; i < posAttr.count; i += 3) {
            out += `f ${i + vOffset} ${i + 1 + vOffset} ${i + 2 + vOffset}\n`;
          }
        }
        vOffset += posAttr.count;
      }
      return out;
    },
    dispose() {
      disposed = true;
      cancelAnimationFrame(rafId);
      ro.disconnect();
      canvas.removeEventListener('pointerdown', onPointerDown);
      canvas.removeEventListener('pointermove', onPointerMove);
      canvas.removeEventListener('pointerup', onPointerUp);
      canvas.removeEventListener('wheel', onWheel);
      canvas.removeEventListener('contextmenu', onContextMenu);
      for (const it of items) {
        it.mesh.geometry.dispose();
        it.mat.dispose();
      }
      if (selectionBox) selectionBox.dispose();
      gridHelper.dispose();
      floorMesh.geometry.dispose();
      floorMat.dispose();
      renderer.dispose();
    }
  };
}
