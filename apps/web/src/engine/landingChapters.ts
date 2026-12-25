import * as THREE from 'three';

export interface ChapterPalette {
  c1: string;
  c2: string;
  c3: string;
  c4: string;
  c5: string;
}

export interface ScrollChaptersHandle {
  groups: THREE.Group[];
  extraGpuCount: number;
  update: (
    elapsed: number,
    dt: number,
    cameraY: number,
    pointerNdc: THREE.Vector2,
    userRotY: number,
    userRotX: number,
    bounceScale: number
  ) => void;
  syncColors: (p: ChapterPalette, isLight: boolean) => void;
  setWireframe: (enabled: boolean) => void;
  cycleMorphMode: () => string;
  updatePlacement: (aspect: number) => void;
}

export const CHAPTER_Y = [0, -11.5, -23.0, -34.5, -46.0] as const;

export function createScrollChapters(
  scene: THREE.Scene,
  screenMat: THREE.ShaderMaterial,
  iridMat: THREE.ShaderMaterial,
  initialPal: ChapterPalette
): ScrollChaptersHandle {
  const matPool: THREE.MeshStandardMaterial[] = [];
  const lineColorTargets: { mat: THREE.LineBasicMaterial; slot: keyof ChapterPalette }[] = [];
  const basicColorTargets: { mat: THREE.MeshBasicMaterial; slot: keyof ChapterPalette }[] = [];
  const stdColorTargets: { mat: THREE.MeshStandardMaterial; slot: keyof ChapterPalette }[] = [];

  function makeStdMat(slot: keyof ChapterPalette, emissiveIntensity = 0.35) {
    const m = new THREE.MeshStandardMaterial({
      color: initialPal[slot],
      emissive: initialPal[slot],
      emissiveIntensity,
      roughness: 0.22,
      metalness: 0.35
    });
    matPool.push(m);
    stdColorTargets.push({ mat: m, slot });
    return m;
  }

  // ==========================================================================
  // CHAPTER 02 (y = -11.5): RUST ENGINE — 2,400-Instance Morphing GPU Swarm
  // Morphs smoothly between: 0 = Spiral Galaxy Vortex, 1 = Spatial Hash Cube, 2 = DNA Double Helix
  // ==========================================================================
  const ch2Root = new THREE.Group();
  ch2Root.position.set(-1.85, CHAPTER_Y[1], 0);
  scene.add(ch2Root);

  const ch2Spin = new THREE.Group();
  ch2Root.add(ch2Spin);

  const SWARM_COUNT = 2400;
  const swarmGeo = new THREE.BoxGeometry(0.11, 0.11, 0.11);
  const swarmMat = new THREE.MeshStandardMaterial({
    color: 0xffffff,
    roughness: 0.25,
    metalness: 0.35,
    emissive: 0x111122,
    emissiveIntensity: 0.3
  });
  matPool.push(swarmMat);

  const swarmMesh = new THREE.InstancedMesh(swarmGeo, swarmMat, SWARM_COUNT);
  ch2Spin.add(swarmMesh);

  // Precompute 3 target formations for smooth GPU-style morphing!
  const targetGalaxy = new Float32Array(SWARM_COUNT * 3);
  const targetCube = new Float32Array(SWARM_COUNT * 3);
  const targetHelix = new Float32Array(SWARM_COUNT * 3);
  const currentPos = new Float32Array(SWARM_COUNT * 3);

  const gridDim = 13; // ~2197 inside cube
  for (let i = 0; i < SWARM_COUNT; i++) {
    // 0: Spiral Galaxy Tornado
    const arm = i % 4;
    const t = i / SWARM_COUNT;
    const radius = 0.4 + Math.pow(t, 0.72) * 3.5;
    const angle = arm * (Math.PI / 2) + radius * 1.45 + (Math.random() - 0.5) * 0.45;
    const ySpread = (Math.random() - 0.5) * (1.2 - t * 0.7);
    targetGalaxy[i * 3] = Math.cos(angle) * radius;
    targetGalaxy[i * 3 + 1] = ySpread;
    targetGalaxy[i * 3 + 2] = Math.sin(angle) * radius;

    // 1: 3D Spatial Hash Grid Cube
    const gx = (i % gridDim) - (gridDim - 1) / 2;
    const gy = (Math.floor(i / gridDim) % gridDim) - (gridDim - 1) / 2;
    const gz = (Math.floor(i / (gridDim * gridDim)) % gridDim) - (gridDim - 1) / 2;
    targetCube[i * 3] = gx * 0.34;
    targetCube[i * 3 + 1] = gy * 0.34;
    targetCube[i * 3 + 2] = gz * 0.34;

    // 2: DNA Double Helix
    const strand = i % 2;
    const hAngle = t * Math.PI * 10 + strand * Math.PI;
    const hRad = 1.65 + (Math.random() - 0.5) * 0.32;
    targetHelix[i * 3] = Math.cos(hAngle) * hRad;
    targetHelix[i * 3 + 1] = (t - 0.5) * 5.6;
    targetHelix[i * 3 + 2] = Math.sin(hAngle) * hRad;

    currentPos[i * 3] = targetGalaxy[i * 3];
    currentPos[i * 3 + 1] = targetGalaxy[i * 3 + 1];
    currentPos[i * 3 + 2] = targetGalaxy[i * 3 + 2];
  }

  // Outer Spatial Hash Wireframe Bounding Cube + Glowing Core
  const hashCubeWireMat = new THREE.LineBasicMaterial({
    color: initialPal.c1,
    transparent: true,
    opacity: 0.45
  });
  lineColorTargets.push({ mat: hashCubeWireMat, slot: 'c1' });
  const hashCubeWire = new THREE.LineSegments(
    new THREE.EdgesGeometry(new THREE.BoxGeometry(4.4, 4.4, 4.4, 3, 3, 3)),
    hashCubeWireMat
  );
  ch2Spin.add(hashCubeWire);

  const ch2Core = new THREE.Mesh(new THREE.IcosahedronGeometry(0.62, 2), iridMat);
  ch2Spin.add(ch2Core);

  let morphMode = 0; // 0: Galaxy, 1: Spatial Cube, 2: DNA Helix
  const morphLabels = ['Galaxy Vortex', 'Spatial Hash Cube', 'DNA Helix'];
  const dummy = new THREE.Object3D();

  // ==========================================================================
  // CHAPTER 03 (y = -23.0): CODE DSL & AI AGENT — 3D Neural Constellation
  // 48 Glowing Synaptic Nodes + Dynamic Neural Links + Auto-Layout Blueprint Core
  // ==========================================================================
  const ch3Root = new THREE.Group();
  ch3Root.position.set(1.85, CHAPTER_Y[2], 0);
  scene.add(ch3Root);

  const ch3Spin = new THREE.Group();
  ch3Root.add(ch3Spin);

  const NODE_COUNT = 46;
  const neuralNodes: {
    mesh: THREE.Mesh;
    basePos: THREE.Vector3;
    phase: number;
    speed: number;
  }[] = [];

  const nodeGeo = new THREE.SphereGeometry(0.095, 14, 14);
  const nodeMats = [
    makeStdMat('c1', 0.6),
    makeStdMat('c2', 0.6),
    makeStdMat('c3', 0.6),
    makeStdMat('c4', 0.6),
    makeStdMat('c5', 0.6)
  ];

  // Fibonacci sphere distribution for balanced 3D constellation
  const goldenAngle = Math.PI * (3 - Math.sqrt(5));
  for (let i = 0; i < NODE_COUNT; i++) {
    const y = 1 - (i / (NODE_COUNT - 1)) * 2;
    const r = Math.sqrt(1 - y * y);
    const theta = goldenAngle * i;
    const rad = 2.05 + (i % 3) * 0.45;
    const pos = new THREE.Vector3(Math.cos(theta) * r * rad, y * rad, Math.sin(theta) * r * rad);

    const mesh = new THREE.Mesh(nodeGeo, nodeMats[i % nodeMats.length]);
    mesh.position.copy(pos);
    ch3Spin.add(mesh);
    neuralNodes.push({
      mesh,
      basePos: pos,
      phase: i * 0.55,
      speed: 0.9 + (i % 4) * 0.25
    });
  }

  // Connect nearby neural nodes with glowing synaptic edges
  const linkPairs: [number, number][] = [];
  for (let i = 0; i < NODE_COUNT; i++) {
    for (let j = i + 1; j < NODE_COUNT; j++) {
      if (neuralNodes[i].basePos.distanceTo(neuralNodes[j].basePos) < 1.65) {
        linkPairs.push([i, j]);
      }
    }
  }
  const linkPositions = new Float32Array(linkPairs.length * 6);
  const linkGeo = new THREE.BufferGeometry();
  linkGeo.setAttribute('position', new THREE.BufferAttribute(linkPositions, 3));
  const linkMat = new THREE.LineBasicMaterial({
    color: initialPal.c1,
    transparent: true,
    opacity: 0.42
  });
  lineColorTargets.push({ mat: linkMat, slot: 'c1' });
  const linkLines = new THREE.LineSegments(linkGeo, linkMat);
  ch3Spin.add(linkLines);

  // Racing AI Data Packets traveling along neural links!
  const PACKET_COUNT = 18;
  const packets: { mesh: THREE.Mesh; pairIdx: number; t: number; speed: number }[] = [];
  const packetGeo = new THREE.SphereGeometry(0.055, 10, 10);
  const packetMat = new THREE.MeshBasicMaterial({ color: 0xffffff });
  for (let i = 0; i < PACKET_COUNT; i++) {
    const m = new THREE.Mesh(packetGeo, packetMat);
    ch3Spin.add(m);
    packets.push({
      mesh: m,
      pairIdx: Math.floor((i / PACKET_COUNT) * Math.max(1, linkPairs.length)),
      t: Math.random(),
      speed: 0.65 + Math.random() * 0.75
    });
  }

  // Central Holographic Blueprint Core (Counter-rotating Geodesic + Auto-Layout Frames)
  const blueprintCore = new THREE.Mesh(new THREE.OctahedronGeometry(0.82, 1), iridMat);
  ch3Spin.add(blueprintCore);

  const blueprintOuterMat = new THREE.LineBasicMaterial({
    color: initialPal.c2,
    transparent: true,
    opacity: 0.7
  });
  lineColorTargets.push({ mat: blueprintOuterMat, slot: 'c2' });
  const blueprintOuter = new THREE.LineSegments(
    new THREE.EdgesGeometry(new THREE.IcosahedronGeometry(1.38, 1)),
    blueprintOuterMat
  );
  ch3Spin.add(blueprintOuter);

  const layoutRingMat = new THREE.MeshBasicMaterial({
    color: initialPal.c3,
    transparent: true,
    opacity: 0.45,
    blending: THREE.AdditiveBlending
  });
  basicColorTargets.push({ mat: layoutRingMat, slot: 'c3' });
  const layoutRing = new THREE.Mesh(new THREE.TorusGeometry(2.85, 0.018, 10, 80), layoutRingMat);
  layoutRing.rotation.x = Math.PI * 0.46;
  ch3Spin.add(layoutRing);

  // ==========================================================================
  // CHAPTER 04 (y = -34.5): PLAY DEMO — 3D Floating Multi-Device Carousel!
  // iPhone 3D + Tablet 3D + Ultra-Wide Studio Monitor 3D + Prototype Arcs
  // ==========================================================================
  const ch4Root = new THREE.Group();
  ch4Root.position.set(-1.55, CHAPTER_Y[3], 0);
  scene.add(ch4Root);

  const ch4Spin = new THREE.Group();
  ch4Root.add(ch4Spin);

  const deviceBodyMat = new THREE.MeshStandardMaterial({
    color: 0x16192b,
    roughness: 0.22,
    metalness: 0.65
  });
  matPool.push(deviceBodyMat);

  function build3DDevice(
    w: number,
    h: number,
    d: number,
    edgeSlot: keyof ChapterPalette,
    hasStand = false
  ) {
    const g = new THREE.Group();
    const bodyGeo = new THREE.BoxGeometry(w, h, d);
    const body = new THREE.Mesh(bodyGeo, deviceBodyMat);
    g.add(body);

    const edgeMat = new THREE.LineBasicMaterial({
      color: initialPal[edgeSlot],
      transparent: true,
      opacity: 0.9
    });
    lineColorTargets.push({ mat: edgeMat, slot: edgeSlot });
    body.add(new THREE.LineSegments(new THREE.EdgesGeometry(bodyGeo), edgeMat));

    // Glowing Live GLSL Holographic Screen on front!
    const scr = new THREE.Mesh(new THREE.PlaneGeometry(w * 0.88, h * 0.88), screenMat);
    scr.position.z = d / 2 + 0.012;
    g.add(scr);

    if (hasStand) {
      const neck = new THREE.Mesh(new THREE.BoxGeometry(0.28, 0.65, 0.1), deviceBodyMat);
      neck.position.set(0, -h / 2 - 0.3, -0.05);
      const foot = new THREE.Mesh(new THREE.BoxGeometry(1.15, 0.07, 0.45), deviceBodyMat);
      foot.position.set(0, -h / 2 - 0.62, 0.05);
      g.add(neck, foot);
    }
    return g;
  }

  // 1. 3D Ultra-Wide Studio Monitor (Center-Back)
  const monitor3D = build3DDevice(3.15, 1.85, 0.12, 'c1', true);
  monitor3D.position.set(0.1, 0.35, -0.55);
  ch4Spin.add(monitor3D);

  // 2. 3D iPad / Tablet (Right-Front, angled)
  const tablet3D = build3DDevice(1.45, 1.95, 0.09, 'c2', false);
  tablet3D.position.set(2.05, -0.25, 0.72);
  tablet3D.rotation.y = -0.38;
  ch4Spin.add(tablet3D);

  // 3. 3D iPhone Pro (Left-Front, angled)
  const phone3D = build3DDevice(0.88, 1.72, 0.09, 'c3', false);
  phone3D.position.set(-1.92, -0.35, 0.95);
  phone3D.rotation.y = 0.42;
  ch4Spin.add(phone3D);

  // Glowing Prototype Transition Beams jumping Phone -> Monitor -> Tablet!
  const devCurve1 = new THREE.CatmullRomCurve3([
    new THREE.Vector3(-1.5, 0.1, 1.0),
    new THREE.Vector3(-0.85, 1.45, 0.65),
    new THREE.Vector3(-0.2, 0.65, -0.4)
  ]);
  const devCurve2 = new THREE.CatmullRomCurve3([
    new THREE.Vector3(0.4, 0.55, -0.4),
    new THREE.Vector3(1.35, 1.35, 0.55),
    new THREE.Vector3(1.75, 0.1, 0.8)
  ]);

  const devBeam1Mat = new THREE.MeshBasicMaterial({
    color: initialPal.c1,
    transparent: true,
    opacity: 0.75
  });
  const devBeam2Mat = new THREE.MeshBasicMaterial({
    color: initialPal.c2,
    transparent: true,
    opacity: 0.75
  });
  basicColorTargets.push({ mat: devBeam1Mat, slot: 'c1' }, { mat: devBeam2Mat, slot: 'c2' });
  ch4Spin.add(
    new THREE.Mesh(new THREE.TubeGeometry(devCurve1, 40, 0.024, 8, false), devBeam1Mat),
    new THREE.Mesh(new THREE.TubeGeometry(devCurve2, 40, 0.024, 8, false), devBeam2Mat)
  );

  const devPulse1 = new THREE.Mesh(new THREE.SphereGeometry(0.085, 14, 14), packetMat);
  const devPulse2 = new THREE.Mesh(new THREE.SphereGeometry(0.085, 14, 14), packetMat);
  ch4Spin.add(devPulse1, devPulse2);

  // ==========================================================================
  // CHAPTER 05 (y = -46.0): FINALE — Hyper-Speed Chromatic Wormhole Portal!
  // 26 Concentric Neon Rings + 400 Warp-Speed Star Streaks flying toward camera!
  // ==========================================================================
  const ch5Root = new THREE.Group();
  ch5Root.position.set(0, CHAPTER_Y[4], -1.5);
  scene.add(ch5Root);

  const PORTAL_RINGS = 26;
  const portalRings: {
    mesh: THREE.Mesh;
    mat: THREE.MeshBasicMaterial;
    slot: keyof ChapterPalette;
    zOffset: number;
    sides: number;
  }[] = [];
  const ringSlots: (keyof ChapterPalette)[] = ['c1', 'c2', 'c3', 'c4', 'c5'];

  for (let i = 0; i < PORTAL_RINGS; i++) {
    const slot = ringSlots[i % ringSlots.length];
    const mat = new THREE.MeshBasicMaterial({
      color: initialPal[slot],
      transparent: true,
      opacity: 0.52,
      blending: THREE.AdditiveBlending
    });
    basicColorTargets.push({ mat, slot });
    const geo = new THREE.TorusGeometry(3.75 + (i % 3) * 0.28, 0.026, 8, i % 2 === 0 ? 6 : 48);
    const mesh = new THREE.Mesh(geo, mat);
    const zOff = -i * 1.15;
    mesh.position.z = zOff;
    mesh.rotation.z = i * 0.22;
    ch5Root.add(mesh);
    portalRings.push({ mesh, mat, slot, zOffset: zOff, sides: i % 2 === 0 ? 6 : 48 });
  }

  // 420 Warp-Speed Hyper-Stars flying through the Wormhole!
  const WARP_STARS = 420;
  const warpPos = new Float32Array(WARP_STARS * 3);
  const warpCol = new Float32Array(WARP_STARS * 3);
  for (let i = 0; i < WARP_STARS; i++) {
    const a = Math.random() * Math.PI * 2;
    const rad = 1.6 + Math.random() * 5.2;
    warpPos[i * 3] = Math.cos(a) * rad;
    warpPos[i * 3 + 1] = Math.sin(a) * rad;
    warpPos[i * 3 + 2] = -Math.random() * 28;
  }
  const warpGeo = new THREE.BufferGeometry();
  warpGeo.setAttribute('position', new THREE.BufferAttribute(warpPos, 3));
  warpGeo.setAttribute('color', new THREE.BufferAttribute(warpCol, 3));
  const warpMat = new THREE.PointsMaterial({
    size: 0.14,
    vertexColors: true,
    transparent: true,
    opacity: 0.85,
    blending: THREE.AdditiveBlending,
    depthWrite: false
  });
  const warpStarsMesh = new THREE.Points(warpGeo, warpMat);
  ch5Root.add(warpStarsMesh);

  // ==========================================================================
  // Color & Theme Synchronization across all 4 Scroll Chapters
  // ==========================================================================
  function syncColors(p: ChapterPalette, isLight: boolean) {
    const paletteCols = [
      new THREE.Color(p.c1),
      new THREE.Color(p.c2),
      new THREE.Color(p.c3),
      new THREE.Color(p.c4),
      new THREE.Color(p.c5)
    ];

    // Color all 2,400 GPU swarm instances
    for (let i = 0; i < SWARM_COUNT; i++) {
      swarmMesh.setColorAt(i, paletteCols[i % paletteCols.length]);
    }
    if (swarmMesh.instanceColor) swarmMesh.instanceColor.needsUpdate = true;

    // Color warp stars
    for (let i = 0; i < WARP_STARS; i++) {
      const c = paletteCols[i % paletteCols.length];
      warpCol[i * 3] = c.r;
      warpCol[i * 3 + 1] = c.g;
      warpCol[i * 3 + 2] = c.b;
    }
    warpGeo.attributes.color.needsUpdate = true;
    warpMat.blending = isLight ? THREE.NormalBlending : THREE.AdditiveBlending;

    for (const item of stdColorTargets) {
      item.mat.color.set(p[item.slot]);
      item.mat.emissive.set(p[item.slot]);
      item.mat.emissiveIntensity = isLight ? 0.2 : 0.48;
    }
    for (const item of lineColorTargets) {
      item.mat.color.set(p[item.slot]);
    }
    for (const item of basicColorTargets) {
      item.mat.color.set(p[item.slot]);
      item.mat.blending = isLight ? THREE.NormalBlending : THREE.AdditiveBlending;
    }

    deviceBodyMat.color.setHex(isLight ? 0xe6e9f8 : 0x16192b);
  }

  syncColors(initialPal, false);

  function updatePlacement(aspect: number) {
    if (aspect > 1.15) {
      ch2Root.position.x = -1.95;
      ch2Root.scale.setScalar(0.92);
      ch3Root.position.x = 1.95;
      ch3Root.scale.setScalar(0.92);
      ch4Root.position.x = -1.65;
      ch4Root.scale.setScalar(0.92);
    } else {
      ch2Root.position.x = 0;
      ch2Root.scale.setScalar(0.7);
      ch3Root.position.x = 0;
      ch3Root.scale.setScalar(0.7);
      ch4Root.position.x = 0;
      ch4Root.scale.setScalar(0.68);
    }
  }
  updatePlacement(window.innerWidth / Math.max(window.innerHeight, 1));

  // ==========================================================================
  // Per-Frame Update (Only animates chapters near camera for locked 144 FPS!)
  // ==========================================================================
  function update(
    elapsed: number,
    dt: number,
    cameraY: number,
    pointerNdc: THREE.Vector2,
    userRotY: number,
    userRotX: number,
    bounceScale: number
  ) {
    const px = pointerNdc.x <= 1.1 ? pointerNdc.x : 0;
    const py = pointerNdc.y <= 1.1 ? pointerNdc.y : 0;

    // --- CHAPTER 02: Instanced GPU Swarm ---
    if (Math.abs(cameraY - CHAPTER_Y[1]) < 14) {
      ch2Root.visible = true;
      ch2Spin.rotation.y = elapsed * 0.28 + userRotY * 0.55;
      ch2Spin.rotation.x = Math.sin(elapsed * 0.4) * 0.16 + userRotX * 0.4;
      ch2Spin.scale.setScalar(bounceScale);

      const targetArr =
        morphMode === 0 ? targetGalaxy : morphMode === 1 ? targetCube : targetHelix;
      const lerpFactor = Math.min(1, dt * 4.5);

      for (let i = 0; i < SWARM_COUNT; i++) {
        const i3 = i * 3;
        currentPos[i3] += (targetArr[i3] - currentPos[i3]) * lerpFactor;
        currentPos[i3 + 1] += (targetArr[i3 + 1] - currentPos[i3 + 1]) * lerpFactor;
        currentPos[i3 + 2] += (targetArr[i3 + 2] - currentPos[i3 + 2]) * lerpFactor;

        const wave = Math.sin(elapsed * 2.2 + i * 0.04) * 0.12;
        dummy.position.set(
          currentPos[i3],
          currentPos[i3 + 1] + wave,
          currentPos[i3 + 2]
        );
        dummy.rotation.set(elapsed * 0.8 + i * 0.01, elapsed * 0.6 + i * 0.02, 0);
        const s = 0.72 + Math.sin(elapsed * 3.0 + i * 0.08) * 0.35;
        dummy.scale.setScalar(s);
        dummy.updateMatrix();
        swarmMesh.setMatrixAt(i, dummy.matrix);
      }
      swarmMesh.instanceMatrix.needsUpdate = true;

      hashCubeWire.rotation.y = -elapsed * 0.22;
      hashCubeWire.rotation.z = elapsed * 0.15;
      ch2Core.rotation.x = elapsed * 0.8;
      ch2Core.rotation.y = elapsed * 1.1;
    } else {
      ch2Root.visible = false;
    }

    // --- CHAPTER 03: AI Neural Constellation ---
    if (Math.abs(cameraY - CHAPTER_Y[2]) < 14) {
      ch3Root.visible = true;
      ch3Spin.rotation.y = elapsed * 0.22 + userRotY * 0.55;
      ch3Spin.rotation.x = Math.cos(elapsed * 0.35) * 0.12 + userRotX * 0.4;
      ch3Spin.scale.setScalar(bounceScale);

      for (let i = 0; i < NODE_COUNT; i++) {
        const n = neuralNodes[i];
        const lift = Math.sin(elapsed * n.speed + n.phase) * 0.16;
        n.mesh.position.set(
          n.basePos.x * (1 + lift * 0.18),
          n.basePos.y + lift,
          n.basePos.z * (1 + lift * 0.18)
        );
        const pulse = 0.85 + Math.sin(elapsed * 3.2 + n.phase) * 0.28;
        n.mesh.scale.setScalar(pulse);
      }

      // Update dynamic synaptic edges
      for (let i = 0; i < linkPairs.length; i++) {
        const [a, b] = linkPairs[i];
        const pa = neuralNodes[a].mesh.position;
        const pb = neuralNodes[b].mesh.position;
        linkPositions[i * 6] = pa.x;
        linkPositions[i * 6 + 1] = pa.y;
        linkPositions[i * 6 + 2] = pa.z;
        linkPositions[i * 6 + 3] = pb.x;
        linkPositions[i * 6 + 4] = pb.y;
        linkPositions[i * 6 + 5] = pb.z;
      }
      linkGeo.attributes.position.needsUpdate = true;

      // Move AI data packets along synaptic links
      for (const pk of packets) {
        pk.t += dt * pk.speed;
        if (pk.t >= 1) {
          pk.t = 0;
          pk.pairIdx = (pk.pairIdx + 7) % Math.max(1, linkPairs.length);
        }
        const [a, b] = linkPairs[pk.pairIdx];
        pk.mesh.position.lerpVectors(
          neuralNodes[a].mesh.position,
          neuralNodes[b].mesh.position,
          pk.t
        );
      }

      blueprintCore.rotation.x = elapsed * 0.65;
      blueprintCore.rotation.y = -elapsed * 0.85;
      blueprintOuter.rotation.y = elapsed * 0.4;
      blueprintOuter.rotation.z = -elapsed * 0.3;
      layoutRing.rotation.z = elapsed * 0.5;
    } else {
      ch3Root.visible = false;
    }

    // --- CHAPTER 04: 3D Multi-Device Play Demo Carousel ---
    if (Math.abs(cameraY - CHAPTER_Y[3]) < 14) {
      ch4Root.visible = true;
      ch4Spin.rotation.y = Math.sin(elapsed * 0.45) * 0.36 + px * 0.25 + userRotY * 0.35;
      ch4Spin.rotation.x = Math.cos(elapsed * 0.35) * 0.08 - py * 0.12 + userRotX * 0.25;
      ch4Spin.scale.setScalar(bounceScale);

      monitor3D.position.y = 0.35 + Math.sin(elapsed * 1.1) * 0.14;
      tablet3D.position.y = -0.25 + Math.sin(elapsed * 1.4 + 1.4) * 0.18;
      phone3D.position.y = -0.35 + Math.sin(elapsed * 1.65 + 2.6) * 0.2;

      devCurve1.getPointAt((elapsed * 0.55) % 1.0, devPulse1.position);
      devCurve2.getPointAt((elapsed * 0.55 + 0.5) % 1.0, devPulse2.position);
    } else {
      ch4Root.visible = false;
    }

    // --- CHAPTER 05: Hyper-Speed Wormhole Portal ---
    if (Math.abs(cameraY - CHAPTER_Y[4]) < 15) {
      ch5Root.visible = true;
      ch5Root.rotation.x = -py * 0.14;
      ch5Root.rotation.y = px * 0.18;

      const tunnelLen = PORTAL_RINGS * 1.15;
      for (let i = 0; i < PORTAL_RINGS; i++) {
        const r = portalRings[i];
        r.mesh.position.z += dt * 7.5;
        if (r.mesh.position.z > 4.5) {
          r.mesh.position.z -= tunnelLen;
        }
        r.mesh.rotation.z += dt * (i % 2 === 0 ? 0.55 : -0.45);
        const depthNorm = Math.max(0, Math.min(1, (r.mesh.position.z + tunnelLen) / tunnelLen));
        r.mat.opacity = Math.sin(depthNorm * Math.PI) * 0.65;
      }

      for (let i = 0; i < WARP_STARS; i++) {
        warpPos[i * 3 + 2] += dt * 16.0;
        if (warpPos[i * 3 + 2] > 6.5) {
          warpPos[i * 3 + 2] = -26.0;
        }
      }
      warpGeo.attributes.position.needsUpdate = true;
    } else {
      ch5Root.visible = false;
    }
  }

  return {
    groups: [ch2Root, ch3Root, ch4Root, ch5Root],
    extraGpuCount: SWARM_COUNT + NODE_COUNT + WARP_STARS,
    update,
    syncColors,
    setWireframe(enabled) {
      for (const m of matPool) {
        m.wireframe = enabled;
      }
    },
    cycleMorphMode() {
      morphMode = (morphMode + 1) % 3;
      return morphLabels[morphMode];
    },
    updatePlacement
  };
}
