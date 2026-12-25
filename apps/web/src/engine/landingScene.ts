import * as THREE from 'three';
import { CHAPTER_Y, createScrollChapters } from './landingChapters';

export type LandingPaletteId = 'prism' | 'cyber' | 'sunset' | 'aurora';

export interface LandingTelemetry {
  fps: number;
  particles: number;
  palette: LandingPaletteId;
  activeChapter: number;
}

export interface LandingSceneController {
  setTheme: (theme: 'dark' | 'light') => void;
  setPalette: (palette: LandingPaletteId) => void;
  setExplode: (amount: number) => void;
  setWireframe: (enabled: boolean) => void;
  setAutoSpin: (enabled: boolean) => void;
  setScrollProgress: (progress: number) => void;
  triggerShockwave: () => void;
  cycleMorphMode: () => string;
  dispose: () => void;
}

interface PaletteConfig {
  label: string;
  c1: string; // Primary electric
  c2: string; // Secondary vivid
  c3: string; // Warm highlight
  c4: string; // Fresh accent
  c5: string; // Deep vibrant
  bgDark: number;
  bgLight: number;
}

export const LANDING_PALETTES: Record<LandingPaletteId, PaletteConfig> = {
  prism: {
    label: 'Prism',
    c1: '#00e5ff',
    c2: '#ff2e93',
    c3: '#ffb800',
    c4: '#00e676',
    c5: '#7c4dff',
    bgDark: 0x090a14,
    bgLight: 0xf4f6ff
  },
  cyber: {
    label: 'Cyber',
    c1: '#00f5d4',
    c2: '#f15bb5',
    c3: '#fee440',
    c4: '#00bbf9',
    c5: '#9b5de5',
    bgDark: 0x070812,
    bgLight: 0xf3f7ff
  },
  sunset: {
    label: 'Sunset',
    c1: '#ff5e5b',
    c2: '#ffbe0b',
    c3: '#fb5607',
    c4: '#ff006e',
    c5: '#8338ec',
    bgDark: 0x120914,
    bgLight: 0xfff6f2
  },
  aurora: {
    label: 'Aurora',
    c1: '#06ffa5',
    c2: '#00d2ff',
    c3: '#b5179e',
    c4: '#4cc9f0',
    c5: '#7209b7',
    bgDark: 0x061018,
    bgLight: 0xf0fbff
  }
};

// ============================================================================
// 1. FULL-COLOR AURORA PARTICLE WAVE FIELD SHADER (3 simultaneous shockwaves!)
// ============================================================================
const WAVE_VERTEX_SHADER = /* glsl */ `
  uniform float u_time;
  uniform vec2 u_mouse;
  uniform vec2 u_pulse_origins[3];
  uniform float u_pulse_ages[3];
  uniform float u_pixel_ratio;
  uniform vec3 u_c1;
  uniform vec3 u_c2;
  uniform vec3 u_c3;
  uniform vec3 u_c4;

  attribute float a_scale;
  attribute float a_seed;

  varying float v_energy;
  varying vec3 v_color;
  varying float v_alpha;

  void main() {
    vec3 pos = position;

    // Multi-layered fluid ocean wave interference
    float w1 = sin(pos.x * 0.42 + u_time * 1.35) * cos(pos.z * 0.38 + u_time * 1.05) * 0.48;
    float w2 = sin((pos.x * 0.65 - pos.z * 0.55) + u_time * 1.9 + a_seed * 6.28) * 0.22;
    float w3 = cos(length(pos.xz) * 0.45 - u_time * 1.4) * 0.24;
    float wave = w1 + w2 + w3;

    // Cursor magnetic swirl & lift vortex
    vec2 toMouse = pos.xz - u_mouse;
    float dMouse = length(toMouse);
    float mouseInf = exp(-dMouse * dMouse * 0.14);
    float swirlAngle = mouseInf * 1.25;
    float cs = cos(swirlAngle);
    float sn = sin(swirlAngle);
    vec2 swirled = vec2(toMouse.x * cs - toMouse.y * sn, toMouse.x * sn + toMouse.y * cs);
    pos.xz = u_mouse + swirled;
    float mouseLift = mouseInf * 1.55;

    // 3 overlapping rainbow shockwaves!
    float totalRing = 0.0;
    for (int i = 0; i < 3; i++) {
      float age = u_pulse_ages[i];
      if (age < 6.0) {
        float dPulse = length(pos.xz - u_pulse_origins[i]);
        float radius = age * 6.2;
        float ring = exp(-pow(dPulse - radius, 2.0) * 1.15) * exp(-age * 0.42);
        totalRing += ring;
      }
    }

    pos.y += wave + mouseLift + totalRing * 1.85;

    // Full-spectrum flowing aurora color
    float phase = fract(pos.x * 0.055 + pos.z * 0.045 - u_time * 0.12 + a_seed * 0.18 + totalRing * 0.45);
    vec3 col;
    if (phase < 0.33) {
      col = mix(u_c1, u_c2, phase * 3.0);
    } else if (phase < 0.66) {
      col = mix(u_c2, u_c3, (phase - 0.33) * 3.0);
    } else {
      col = mix(u_c3, u_c4, (phase - 0.66) * 3.0);
    }

    float energy = clamp(mouseInf * 1.2 + totalRing * 1.4 + (wave + 0.6) * 0.35, 0.0, 1.5);
    v_energy = energy;
    v_color = mix(col, vec3(1.0), clamp(totalRing * 0.55 + mouseInf * 0.35, 0.0, 0.75));

    // Distance fade near edges
    float edgeFade = 1.0 - smoothstep(10.5, 16.5, length(pos.xz));
    v_alpha = edgeFade * (0.45 + clamp(energy, 0.0, 1.0) * 0.55);

    vec4 mvPos = modelViewMatrix * vec4(pos, 1.0);
    gl_Position = projectionMatrix * mvPos;

    float ptSize = (4.2 + a_scale * 3.8 + energy * 4.5) * u_pixel_ratio * (8.5 / max(-mvPos.z, 1.0));
    gl_PointSize = clamp(ptSize, 1.8, 22.0);
  }
`;

const WAVE_FRAGMENT_SHADER = /* glsl */ `
  varying float v_energy;
  varying vec3 v_color;
  varying float v_alpha;

  void main() {
    vec2 uv = gl_PointCoord - 0.5;
    float d = length(uv);
    if (d > 0.5) discard;

    // Glowing bokeh disc with hot bright core
    float core = smoothstep(0.28, 0.0, d);
    float halo = smoothstep(0.5, 0.08, d);
    vec3 col = v_color + vec3(core * 0.45);
    float alpha = halo * v_alpha;
    gl_FragColor = vec4(col, alpha);
  }
`;

// ============================================================================
// 2. IRIDESCENT FRESNEL MORPHING SHADER (For orbiting TorusKnot & Crystal)
// ============================================================================
const IRIDESCENT_VERTEX_SHADER = /* glsl */ `
  uniform float u_time;
  uniform float u_morph;

  varying vec3 v_normal;
  varying vec3 v_viewDir;
  varying vec3 v_worldPos;

  void main() {
    vec3 displaced = position + normal * (
      sin(position.x * 4.5 + u_time * 2.6) *
      cos(position.y * 4.5 - u_time * 2.2) * 0.055 * u_morph
    );
    vec4 worldPos = modelMatrix * vec4(displaced, 1.0);
    v_worldPos = worldPos.xyz;
    v_normal = normalize(mat3(modelMatrix) * normal);
    v_viewDir = normalize(cameraPosition - worldPos.xyz);
    gl_Position = projectionMatrix * viewMatrix * worldPos;
  }
`;

const IRIDESCENT_FRAGMENT_SHADER = /* glsl */ `
  uniform float u_time;
  uniform vec3 u_c1;
  uniform vec3 u_c2;
  uniform vec3 u_c3;
  uniform vec3 u_c5;

  varying vec3 v_normal;
  varying vec3 v_viewDir;
  varying vec3 v_worldPos;

  void main() {
    vec3 n = normalize(v_normal);
    vec3 v = normalize(v_viewDir);
    float fresnel = pow(1.0 - max(dot(n, v), 0.0), 2.2);

    float band = fract(dot(n, vec3(0.4, 0.7, 0.5)) * 0.65 + u_time * 0.25 + v_worldPos.y * 0.2);
    vec3 grad1 = mix(u_c1, u_c2, smoothstep(0.0, 0.5, band));
    vec3 grad2 = mix(u_c3, u_c5, smoothstep(0.5, 1.0, band));
    vec3 baseCol = mix(grad1, grad2, sin(u_time * 1.1 + v_worldPos.x) * 0.5 + 0.5);

    // Specular highlight
    vec3 lightDir = normalize(vec3(0.5, 0.8, 0.6));
    float spec = pow(max(dot(reflect(-lightDir, n), v), 0.0), 28.0);

    vec3 finalCol = baseCol * (0.45 + fresnel * 1.15) + vec3(spec * 0.9);
    gl_FragColor = vec4(finalCol, 0.92);
  }
`;

// ============================================================================
// 3. LIVE ANIMATED HOLOGRAPHIC SCREEN SHADER (On the 3D Hero Card!)
// ============================================================================
const SCREEN_VERTEX_SHADER = /* glsl */ `
  varying vec2 v_uv;
  void main() {
    v_uv = uv;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }
`;

const SCREEN_FRAGMENT_SHADER = /* glsl */ `
  uniform float u_time;
  uniform vec3 u_c1;
  uniform vec3 u_c2;
  uniform vec3 u_c3;
  uniform vec3 u_c5;
  uniform float u_light_mode;

  varying vec2 v_uv;

  void main() {
    vec2 uv = v_uv;

    // Animated flowing gradient mesh
    float n1 = sin(uv.x * 5.0 + u_time * 1.5) * 0.5 + 0.5;
    float n2 = cos(uv.y * 4.5 - u_time * 1.2 + uv.x * 2.0) * 0.5 + 0.5;
    vec3 bg = mix(mix(u_c5, u_c1, n1), mix(u_c2, u_c3, n2), 0.52);

    // Subtle crisp HUD grid
    vec2 grid = abs(fract(uv * vec2(12.0, 6.0) - 0.5) - 0.5) / fwidth(uv * vec2(12.0, 6.0));
    float gridLine = 1.0 - min(min(grid.x, grid.y), 1.0);

    // Live animated glowing waveform curve across the card!
    float waveY = 0.5 + sin(uv.x * 9.0 - u_time * 3.4) * 0.18 + cos(uv.x * 16.0 + u_time * 2.2) * 0.08;
    float distWave = abs(uv.y - waveY);
    float waveGlow = exp(-distWave * 28.0);
    float waveCore = smoothstep(0.025, 0.0, distWave);

    // Second harmonic wave
    float waveY2 = 0.45 + cos(uv.x * 7.0 + u_time * 2.6) * 0.16;
    float waveGlow2 = exp(-abs(uv.y - waveY2) * 24.0);

    // Scanning beam
    float scanX = fract(u_time * 0.35);
    float scan = exp(-abs(uv.x - scanX) * 18.0) * 0.35;

    vec3 col = bg * (u_light_mode > 0.5 ? 0.88 : 0.72);
    col += vec3(1.0) * gridLine * 0.12;
    col += mix(u_c1, vec3(1.0), 0.55) * waveGlow * 0.95;
    col += u_c3 * waveGlow2 * 0.55;
    col += vec3(1.0) * waveCore * 0.9;
    col += vec3(1.0) * scan;

    gl_FragColor = vec4(col, 0.96);
  }
`;

// ============================================================================
// 4. 3D FIREWORK / CONFETTI BURST PARTICLE SHADER
// ============================================================================
const BURST_VERTEX_SHADER = /* glsl */ `
  uniform float u_pixel_ratio;
  attribute vec3 a_color;
  attribute float a_life;
  attribute float a_size;
  varying vec3 v_color;
  varying float v_life;

  void main() {
    v_color = a_color;
    v_life = a_life;
    vec4 mvPos = modelViewMatrix * vec4(position, 1.0);
    gl_Position = projectionMatrix * mvPos;
    float sz = a_size * max(a_life, 0.0) * u_pixel_ratio * (10.0 / max(-mvPos.z, 1.0));
    gl_PointSize = clamp(sz, 0.0, 28.0);
  }
`;

const BURST_FRAGMENT_SHADER = /* glsl */ `
  varying vec3 v_color;
  varying float v_life;

  void main() {
    if (v_life <= 0.01) discard;
    vec2 uv = gl_PointCoord - 0.5;
    float d = length(uv);
    if (d > 0.5) discard;
    float glow = smoothstep(0.5, 0.0, d);
    vec3 col = v_color + vec3(smoothstep(0.22, 0.0, d) * 0.6);
    gl_FragColor = vec4(col, glow * v_life);
  }
`;

// ============================================================================
// 5. AMBIENT FLOATING BOKEH DUST SHADER
// ============================================================================
const DUST_VERTEX_SHADER = /* glsl */ `
  uniform float u_time;
  uniform float u_pixel_ratio;
  attribute vec3 a_color;
  attribute float a_phase;
  attribute float a_size;
  varying vec3 v_color;
  varying float v_alpha;

  void main() {
    vec3 pos = position;
    pos.y += sin(u_time * 0.65 + a_phase) * 0.55;
    pos.x += cos(u_time * 0.45 + a_phase * 1.3) * 0.42;
    pos.z += sin(u_time * 0.35 + a_phase * 0.7) * 0.35;

    v_color = a_color;
    v_alpha = 0.35 + 0.35 * sin(u_time * 1.8 + a_phase * 2.0);

    vec4 mvPos = modelViewMatrix * vec4(pos, 1.0);
    gl_Position = projectionMatrix * mvPos;
    gl_PointSize = clamp(a_size * u_pixel_ratio * (9.0 / max(-mvPos.z, 1.0)), 2.0, 26.0);
  }
`;

const DUST_FRAGMENT_SHADER = /* glsl */ `
  varying vec3 v_color;
  varying float v_alpha;

  void main() {
    float d = length(gl_PointCoord - 0.5);
    if (d > 0.5) discard;
    float soft = smoothstep(0.5, 0.05, d);
    gl_FragColor = vec4(v_color, soft * v_alpha);
  }
`;

interface FloatingLayer {
  mesh: THREE.Mesh;
  edges: THREE.LineSegments;
  baseZ: number;
  explodeZ: number;
  hoverOffset: number;
  hoverVel: number;
  phase: number;
  colorSlot: 'base' | 'card' | 'c1' | 'c2' | 'c3' | 'c4' | 'c5';
}

interface FlowStream {
  curve: THREE.CatmullRomCurve3;
  tubeMat: THREE.MeshBasicMaterial;
  comets: { mesh: THREE.Mesh; offset: number; speed: number }[];
  colorSlot: 'c1' | 'c2' | 'c3';
}

export function mountLandingThreeScene(
  canvas: HTMLCanvasElement,
  initialTheme: 'dark' | 'light',
  initialPalette: LandingPaletteId = 'prism',
  onTelemetry?: (t: LandingTelemetry) => void
): LandingSceneController {
  const renderer = new THREE.WebGLRenderer({
    canvas,
    antialias: true,
    alpha: false,
    powerPreference: 'high-performance'
  });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.setSize(window.innerWidth, window.innerHeight, false);
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.18;

  const scene = new THREE.Scene();

  const camera = new THREE.PerspectiveCamera(
    42,
    window.innerWidth / Math.max(window.innerHeight, 1),
    0.1,
    120
  );
  camera.position.set(0, 1.15, 8.2);

  // ==========================================================================
  // Dynamic Multi-Color Lighting Rig
  // ==========================================================================
  const ambientLight = new THREE.AmbientLight(0xffffff, 0.65);
  scene.add(ambientLight);

  const keyLight = new THREE.DirectionalLight(0xffffff, 1.15);
  keyLight.position.set(5, 8, 7);
  scene.add(keyLight);

  const pointLight1 = new THREE.PointLight(0x00e5ff, 3.2, 18, 1.5);
  const pointLight2 = new THREE.PointLight(0xff2e93, 3.0, 18, 1.5);
  const pointLight3 = new THREE.PointLight(0xffb800, 2.4, 16, 1.5);
  const pointerLight = new THREE.PointLight(0x7c4dff, 2.6, 14, 1.4);
  scene.add(pointLight1, pointLight2, pointLight3, pointerLight);

  let currentTheme: 'dark' | 'light' = initialTheme;
  let currentPalette: LandingPaletteId = initialPalette;
  const pal = () => LANDING_PALETTES[currentPalette];

  // ==========================================================================
  // 1. 4,200-Particle Full-Color GLSL Aurora Wave Field
  // ==========================================================================
  const COLS = 70;
  const ROWS = 60;
  const WAVE_COUNT = COLS * ROWS;
  const positions = new Float32Array(WAVE_COUNT * 3);
  const scales = new Float32Array(WAVE_COUNT);
  const seeds = new Float32Array(WAVE_COUNT);

  let idx = 0;
  for (let r = 0; r < ROWS; r++) {
    for (let c = 0; c < COLS; c++) {
      const x = (c - COLS / 2) * 0.42;
      const z = (r - ROWS / 2) * 0.42 - 1.4;
      positions[idx * 3] = x;
      positions[idx * 3 + 1] = -2.45;
      positions[idx * 3 + 2] = z;
      scales[idx] = 0.5 + ((c * 19 + r * 37) % 100) / 100;
      seeds[idx] = ((c * 13 + r * 29) % 100) / 100;
      idx++;
    }
  }

  const waveGeo = new THREE.BufferGeometry();
  waveGeo.setAttribute('position', new THREE.BufferAttribute(positions, 3));
  waveGeo.setAttribute('a_scale', new THREE.BufferAttribute(scales, 1));
  waveGeo.setAttribute('a_seed', new THREE.BufferAttribute(seeds, 1));

  const pulseOrigins = [
    new THREE.Vector2(0, 0),
    new THREE.Vector2(0, 0),
    new THREE.Vector2(0, 0)
  ];
  const pulseAges = [99, 99, 99];
  let nextPulseSlot = 0;

  const waveUniforms = {
    u_time: { value: 0 },
    u_mouse: { value: new THREE.Vector2(99, 99) },
    u_pulse_origins: { value: pulseOrigins },
    u_pulse_ages: { value: pulseAges },
    u_pixel_ratio: { value: Math.min(window.devicePixelRatio || 1, 2) },
    u_c1: { value: new THREE.Color(pal().c1) },
    u_c2: { value: new THREE.Color(pal().c2) },
    u_c3: { value: new THREE.Color(pal().c3) },
    u_c4: { value: new THREE.Color(pal().c4) }
  };

  const waveMat = new THREE.ShaderMaterial({
    vertexShader: WAVE_VERTEX_SHADER,
    fragmentShader: WAVE_FRAGMENT_SHADER,
    uniforms: waveUniforms,
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending
  });

  const wavePoints = new THREE.Points(waveGeo, waveMat);
  scene.add(wavePoints);

  // ==========================================================================
  // 2. Ambient Floating 3D Chromatic Bokeh Dust (320 particles)
  // ==========================================================================
  const DUST_COUNT = 320;
  const dustPos = new Float32Array(DUST_COUNT * 3);
  const dustColors = new Float32Array(DUST_COUNT * 3);
  const dustPhases = new Float32Array(DUST_COUNT);
  const dustSizes = new Float32Array(DUST_COUNT);

  for (let i = 0; i < DUST_COUNT; i++) {
    dustPos[i * 3] = (Math.random() - 0.5) * 20;
    dustPos[i * 3 + 1] = (Math.random() - 0.5) * 10 + 0.5;
    dustPos[i * 3 + 2] = (Math.random() - 0.5) * 14 - 1.5;
    dustPhases[i] = Math.random() * Math.PI * 2;
    dustSizes[i] = 3.5 + Math.random() * 8.5;
  }

  const dustGeo = new THREE.BufferGeometry();
  dustGeo.setAttribute('position', new THREE.BufferAttribute(dustPos, 3));
  dustGeo.setAttribute('a_color', new THREE.BufferAttribute(dustColors, 3));
  dustGeo.setAttribute('a_phase', new THREE.BufferAttribute(dustPhases, 1));
  dustGeo.setAttribute('a_size', new THREE.BufferAttribute(dustSizes, 1));

  const dustUniforms = {
    u_time: { value: 0 },
    u_pixel_ratio: { value: Math.min(window.devicePixelRatio || 1, 2) }
  };

  const dustMat = new THREE.ShaderMaterial({
    vertexShader: DUST_VERTEX_SHADER,
    fragmentShader: DUST_FRAGMENT_SHADER,
    uniforms: dustUniforms,
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending
  });
  const dustPoints = new THREE.Points(dustGeo, dustMat);
  scene.add(dustPoints);

  // ==========================================================================
  // 3. Interactive 3D Firework / Confetti Burst Pool (360 particles)
  // ==========================================================================
  const BURST_POOL = 360;
  const burstPos = new Float32Array(BURST_POOL * 3);
  const burstVel = new Float32Array(BURST_POOL * 3);
  const burstCol = new Float32Array(BURST_POOL * 3);
  const burstLife = new Float32Array(BURST_POOL);
  const burstSize = new Float32Array(BURST_POOL);
  let burstCursor = 0;

  const burstGeo = new THREE.BufferGeometry();
  burstGeo.setAttribute('position', new THREE.BufferAttribute(burstPos, 3));
  burstGeo.setAttribute('a_color', new THREE.BufferAttribute(burstCol, 3));
  burstGeo.setAttribute('a_life', new THREE.BufferAttribute(burstLife, 1));
  burstGeo.setAttribute('a_size', new THREE.BufferAttribute(burstSize, 1));

  const burstUniforms = {
    u_pixel_ratio: { value: Math.min(window.devicePixelRatio || 1, 2) }
  };
  const burstMat = new THREE.ShaderMaterial({
    vertexShader: BURST_VERTEX_SHADER,
    fragmentShader: BURST_FRAGMENT_SHADER,
    uniforms: burstUniforms,
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending
  });
  const burstPoints = new THREE.Points(burstGeo, burstMat);
  scene.add(burstPoints);

  function spawnFireworkBurst(origin: THREE.Vector3, count = 72) {
    const p = pal();
    const paletteCols = [
      new THREE.Color(p.c1),
      new THREE.Color(p.c2),
      new THREE.Color(p.c3),
      new THREE.Color(p.c4),
      new THREE.Color(p.c5)
    ];

    for (let i = 0; i < count; i++) {
      const slot = burstCursor % BURST_POOL;
      burstCursor++;

      const theta = Math.random() * Math.PI * 2;
      const phi = Math.acos(2 * Math.random() - 1);
      const speed = 2.4 + Math.random() * 4.8;

      burstPos[slot * 3] = origin.x;
      burstPos[slot * 3 + 1] = origin.y;
      burstPos[slot * 3 + 2] = origin.z;

      burstVel[slot * 3] = Math.sin(phi) * Math.cos(theta) * speed;
      burstVel[slot * 3 + 1] = Math.cos(phi) * speed + 1.8;
      burstVel[slot * 3 + 2] = Math.sin(phi) * Math.sin(theta) * speed;

      const c = paletteCols[i % paletteCols.length];
      burstCol[slot * 3] = c.r;
      burstCol[slot * 3 + 1] = c.g;
      burstCol[slot * 3 + 2] = c.b;

      burstLife[slot] = 1.0;
      burstSize[slot] = 6.5 + Math.random() * 8.5;
    }

    burstGeo.attributes.position.needsUpdate = true;
    burstGeo.attributes.a_color.needsUpdate = true;
    burstGeo.attributes.a_life.needsUpdate = true;
    burstGeo.attributes.a_size.needsUpdate = true;
  }

  // ==========================================================================
  // 4. Full-Color 3D Exploded UI Architecture Sculpture
  // ==========================================================================
  const rootGroup = new THREE.Group();
  scene.add(rootGroup);

  const sculptureGroup = new THREE.Group();
  rootGroup.add(sculptureGroup);

  const layers: FloatingLayer[] = [];
  const barMeshes: { mesh: THREE.Mesh; baseH: number; phase: number; speed: number }[] = [];

  const matSlots = {
    base: new THREE.MeshStandardMaterial({
      color: 0x16182c,
      roughness: 0.32,
      metalness: 0.25
    }),
    card: new THREE.MeshStandardMaterial({
      color: 0x1e2240,
      roughness: 0.28,
      metalness: 0.22
    }),
    c1: new THREE.MeshStandardMaterial({
      color: pal().c1,
      emissive: pal().c1,
      emissiveIntensity: 0.32,
      roughness: 0.2,
      metalness: 0.35
    }),
    c2: new THREE.MeshStandardMaterial({
      color: pal().c2,
      emissive: pal().c2,
      emissiveIntensity: 0.32,
      roughness: 0.2,
      metalness: 0.35
    }),
    c3: new THREE.MeshStandardMaterial({
      color: pal().c3,
      emissive: pal().c3,
      emissiveIntensity: 0.28,
      roughness: 0.22,
      metalness: 0.35
    }),
    c4: new THREE.MeshStandardMaterial({
      color: pal().c4,
      emissive: pal().c4,
      emissiveIntensity: 0.28,
      roughness: 0.22,
      metalness: 0.35
    }),
    c5: new THREE.MeshStandardMaterial({
      color: pal().c5,
      emissive: pal().c5,
      emissiveIntensity: 0.3,
      roughness: 0.2,
      metalness: 0.35
    })
  };

  function addUiLayer(
    w: number,
    h: number,
    d: number,
    x: number,
    y: number,
    baseZ: number,
    explodeZ: number,
    slot: FloatingLayer['colorSlot'],
    phase = 0
  ): FloatingLayer {
    const geo = new THREE.BoxGeometry(w, h, d);
    const mesh = new THREE.Mesh(geo, matSlots[slot]);
    mesh.position.set(x, y, baseZ);
    const edgeGeo = new THREE.EdgesGeometry(geo);
    const edgeColor =
      slot === 'base' || slot === 'card' ? new THREE.Color(pal().c1) : new THREE.Color(0xffffff);
    const edges = new THREE.LineSegments(
      edgeGeo,
      new THREE.LineBasicMaterial({
        color: edgeColor,
        transparent: true,
        opacity: slot === 'base' ? 0.55 : 0.82
      })
    );
    mesh.add(edges);
    sculptureGroup.add(mesh);

    const item: FloatingLayer = {
      mesh,
      edges,
      baseZ,
      explodeZ,
      hoverOffset: 0,
      hoverVel: 0,
      phase,
      colorSlot: slot
    };
    layers.push(item);
    return item;
  }

  // Base Primary Artboard
  addUiLayer(2.65, 3.95, 0.08, -0.35, 0.15, 0.0, -0.5, 'base', 0.0);

  // Header pill + Vibrant Avatar Disc
  addUiLayer(1.5, 0.22, 0.06, -0.7, 1.72, 0.1, 0.28, 'c5', 0.4);
  const avatarGeo = new THREE.CylinderGeometry(0.2, 0.2, 0.08, 32);
  avatarGeo.rotateX(Math.PI / 2);
  const avatarMesh = new THREE.Mesh(avatarGeo, matSlots.c2);
  avatarMesh.position.set(0.55, 1.72, 0.15);
  const avatarEdges = new THREE.LineSegments(
    new THREE.EdgesGeometry(avatarGeo),
    new THREE.LineBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.9 })
  );
  avatarMesh.add(avatarEdges);
  sculptureGroup.add(avatarMesh);
  layers.push({
    mesh: avatarMesh,
    edges: avatarEdges,
    baseZ: 0.15,
    explodeZ: 0.78,
    hoverOffset: 0,
    hoverVel: 0,
    phase: 0.9,
    colorSlot: 'c2'
  });

  // Hero Live Holographic Shader Screen Card!
  const screenUniforms = {
    u_time: { value: 0 },
    u_c1: { value: new THREE.Color(pal().c1) },
    u_c2: { value: new THREE.Color(pal().c2) },
    u_c3: { value: new THREE.Color(pal().c3) },
    u_c5: { value: new THREE.Color(pal().c5) },
    u_light_mode: { value: initialTheme === 'light' ? 1.0 : 0.0 }
  };
  const screenMat = new THREE.ShaderMaterial({
    vertexShader: SCREEN_VERTEX_SHADER,
    fragmentShader: SCREEN_FRAGMENT_SHADER,
    uniforms: screenUniforms,
    transparent: true
  });
  const heroCardLayer = addUiLayer(2.22, 1.18, 0.08, -0.35, 0.78, 0.12, 0.46, 'card', 1.2);
  const screenPlane = new THREE.Mesh(new THREE.PlaneGeometry(2.12, 1.08), screenMat);
  screenPlane.position.z = 0.045;
  heroCardLayer.mesh.add(screenPlane);

  // Floating Primary CTA Button (Electric Cyan)
  addUiLayer(1.06, 0.28, 0.09, -0.82, 0.42, 0.22, 1.12, 'c1', 1.7);
  // Secondary Floating Pill Badge (Solar Amber)
  addUiLayer(0.68, 0.24, 0.08, 0.28, 0.42, 0.2, 0.96, 'c3', 2.1);

  // Two Colorful Metric Cards
  addUiLayer(1.04, 0.62, 0.07, -0.94, -0.32, 0.1, 0.42, 'card', 2.5);
  addUiLayer(1.04, 0.62, 0.07, 0.24, -0.32, 0.1, 0.56, 'card', 2.9);

  // 6 Animated Full-Color Equalizer 3D Metric Bars
  const barColors: FloatingLayer['colorSlot'][] = ['c1', 'c2', 'c3', 'c4', 'c5', 'c1'];
  const barHeights = [0.28, 0.46, 0.36, 0.54, 0.42, 0.32];
  for (let i = 0; i < 6; i++) {
    const h = barHeights[i];
    const barLayer = addUiLayer(
      0.13,
      h,
      0.09,
      -0.12 + i * 0.145,
      -0.36,
      0.18,
      0.88 + i * 0.06,
      barColors[i],
      i * 0.55
    );
    barMeshes.push({
      mesh: barLayer.mesh,
      baseH: h,
      phase: i * 0.85,
      speed: 2.2 + (i % 3) * 0.65
    });
  }

  // Spectrum Color Swatch Strip (5 vibrant floating cubes!)
  const swatchSlots: FloatingLayer['colorSlot'][] = ['c1', 'c2', 'c3', 'c4', 'c5'];
  for (let i = 0; i < 5; i++) {
    addUiLayer(
      0.34,
      0.32,
      0.08,
      -1.22 + i * 0.43,
      -1.14,
      0.14 + i * 0.015,
      0.52 + i * 0.14,
      swatchSlots[i],
      3.2 + i * 0.4
    );
  }

  // Floating Right Inspector Satellite Panel
  addUiLayer(1.24, 2.28, 0.08, 1.88, 0.36, 0.24, 0.85, 'card', 3.8);
  addUiLayer(0.92, 0.18, 0.07, 1.88, 1.15, 0.32, 1.25, 'c2', 4.1);
  addUiLayer(0.92, 0.18, 0.07, 1.88, 0.82, 0.32, 1.18, 'c1', 4.4);
  addUiLayer(0.92, 0.18, 0.07, 1.88, 0.49, 0.32, 1.12, 'c4', 4.7);
  addUiLayer(0.92, 0.46, 0.07, 1.88, -0.04, 0.32, 1.32, 'c5', 5.0);

  // ==========================================================================
  // 5. Three Multi-Color 3D Prototype Flow Energy Streams + 9 Racing Comets!
  // ==========================================================================
  const flowStreams: FlowStream[] = [];

  function createFlowStream(
    points: THREE.Vector3[],
    colorSlot: 'c1' | 'c2' | 'c3',
    cometCount = 3
  ) {
    const curve = new THREE.CatmullRomCurve3(points);
    const tubeGeo = new THREE.TubeGeometry(curve, 52, 0.022, 8, false);
    const tubeMat = new THREE.MeshBasicMaterial({
      color: pal()[colorSlot],
      transparent: true,
      opacity: 0.72
    });
    const tubeMesh = new THREE.Mesh(tubeGeo, tubeMat);
    sculptureGroup.add(tubeMesh);

    const comets: FlowStream['comets'] = [];
    for (let i = 0; i < cometCount; i++) {
      const cometGeo = new THREE.SphereGeometry(0.068, 16, 16);
      const cometMat = new THREE.MeshBasicMaterial({ color: 0xffffff });
      const comet = new THREE.Mesh(cometGeo, cometMat);

      // Outer colored glow halo
      const haloGeo = new THREE.SphereGeometry(0.135, 16, 16);
      const haloMat = new THREE.MeshBasicMaterial({
        color: pal()[colorSlot],
        transparent: true,
        opacity: 0.45,
        blending: THREE.AdditiveBlending,
        depthWrite: false
      });
      comet.add(new THREE.Mesh(haloGeo, haloMat));

      sculptureGroup.add(comet);
      comets.push({
        mesh: comet,
        offset: i / cometCount,
        speed: 0.34 + (colorSlot === 'c2' ? 0.1 : colorSlot === 'c3' ? -0.05 : 0)
      });
    }

    flowStreams.push({ curve, tubeMat, comets, colorSlot });
  }

  createFlowStream(
    [
      new THREE.Vector3(-0.32, 0.42, 0.36),
      new THREE.Vector3(0.55, 1.05, 1.05),
      new THREE.Vector3(1.42, 0.65, 0.65),
      new THREE.Vector3(1.88, 0.82, 0.42)
    ],
    'c1',
    3
  );

  createFlowStream(
    [
      new THREE.Vector3(0.55, 1.72, 0.25),
      new THREE.Vector3(1.45, 2.05, 0.85),
      new THREE.Vector3(2.35, 1.45, 0.65),
      new THREE.Vector3(1.88, 1.15, 0.4)
    ],
    'c2',
    3
  );

  createFlowStream(
    [
      new THREE.Vector3(1.88, -0.04, 0.4),
      new THREE.Vector3(1.35, -1.25, 1.0),
      new THREE.Vector3(0.1, -1.55, 0.85),
      new THREE.Vector3(-0.78, -1.14, 0.32)
    ],
    'c3',
    3
  );

  // ==========================================================================
  // 6. Iridescent Morphing TorusKnot, Energy Halo Rings & Orbiting Crystal
  // ==========================================================================
  const iridUniforms = {
    u_time: { value: 0 },
    u_morph: { value: 1.0 },
    u_c1: { value: new THREE.Color(pal().c1) },
    u_c2: { value: new THREE.Color(pal().c2) },
    u_c3: { value: new THREE.Color(pal().c3) },
    u_c5: { value: new THREE.Color(pal().c5) }
  };
  const iridMat = new THREE.ShaderMaterial({
    vertexShader: IRIDESCENT_VERTEX_SHADER,
    fragmentShader: IRIDESCENT_FRAGMENT_SHADER,
    uniforms: iridUniforms,
    transparent: true
  });

  const knotMesh = new THREE.Mesh(new THREE.TorusKnotGeometry(0.46, 0.14, 110, 20), iridMat);
  knotMesh.position.set(-2.35, 1.55, 0.2);
  sculptureGroup.add(knotMesh);

  const crystalMesh = new THREE.Mesh(new THREE.OctahedronGeometry(0.44, 0), iridMat);
  crystalMesh.position.set(2.52, -1.35, 0.55);
  const crystalWire = new THREE.LineSegments(
    new THREE.EdgesGeometry(new THREE.OctahedronGeometry(0.56, 0)),
    new THREE.LineBasicMaterial({ color: pal().c1, transparent: true, opacity: 0.7 })
  );
  crystalMesh.add(crystalWire);
  sculptureGroup.add(crystalMesh);

  // Two Concentric Tilted Energy Halo Rings around the entire UI Sculpture!
  const haloRing1Mat = new THREE.MeshBasicMaterial({
    color: pal().c1,
    transparent: true,
    opacity: 0.32,
    blending: THREE.AdditiveBlending
  });
  const haloRing1 = new THREE.Mesh(new THREE.TorusGeometry(3.35, 0.018, 12, 96), haloRing1Mat);
  haloRing1.rotation.x = Math.PI * 0.42;
  haloRing1.rotation.y = 0.2;
  sculptureGroup.add(haloRing1);

  const haloRing2Mat = new THREE.MeshBasicMaterial({
    color: pal().c2,
    transparent: true,
    opacity: 0.28,
    blending: THREE.AdditiveBlending
  });
  const haloRing2 = new THREE.Mesh(new THREE.TorusGeometry(3.85, 0.015, 12, 96), haloRing2Mat);
  haloRing2.rotation.x = -Math.PI * 0.36;
  haloRing2.rotation.z = 0.35;
  sculptureGroup.add(haloRing2);

  // Orbiting Floating Color Orbs
  const orbitOrbs: { mesh: THREE.Mesh; radius: number; speed: number; yOff: number; phase: number }[] = [];
  const orbSlots: ('c1' | 'c2' | 'c3' | 'c4' | 'c5')[] = ['c1', 'c2', 'c3', 'c4', 'c5'];
  for (let i = 0; i < 5; i++) {
    const orb = new THREE.Mesh(new THREE.SphereGeometry(0.11 + (i % 2) * 0.04, 20, 20), matSlots[orbSlots[i]]);
    sculptureGroup.add(orb);
    orbitOrbs.push({
      mesh: orb,
      radius: 3.1 + (i % 3) * 0.45,
      speed: 0.42 + i * 0.11,
      yOff: -0.9 + i * 0.45,
      phase: (i / 5) * Math.PI * 2
    });
  }

  // ==========================================================================
  // 7. Mount Scroll Chapters 02, 03, 04, 05 along the 3D Vertical Flight Path!
  // ==========================================================================
  const scrollChapters = createScrollChapters(scene, screenMat, iridMat, pal());

  // ==========================================================================
  // Palette & Theme Synchronization
  // ==========================================================================
  function syncColors() {
    const p = pal();
    const isLight = currentTheme === 'light';

    scene.background = new THREE.Color(isLight ? p.bgLight : p.bgDark);

    // Lights
    ambientLight.intensity = isLight ? 1.0 : 0.62;
    keyLight.intensity = isLight ? 0.95 : 1.15;
    pointLight1.color.set(p.c1);
    pointLight2.color.set(p.c2);
    pointLight3.color.set(p.c3);
    pointerLight.color.set(p.c5);

    // Wave Field
    waveUniforms.u_c1.value.set(p.c1);
    waveUniforms.u_c2.value.set(p.c2);
    waveUniforms.u_c3.value.set(p.c3);
    waveUniforms.u_c4.value.set(p.c4);
    waveMat.blending = isLight ? THREE.NormalBlending : THREE.AdditiveBlending;
    waveMat.needsUpdate = true;

    // Dust colors
    const dCols = [
      new THREE.Color(p.c1),
      new THREE.Color(p.c2),
      new THREE.Color(p.c3),
      new THREE.Color(p.c4),
      new THREE.Color(p.c5)
    ];
    for (let i = 0; i < DUST_COUNT; i++) {
      const c = dCols[i % dCols.length];
      dustColors[i * 3] = c.r;
      dustColors[i * 3 + 1] = c.g;
      dustColors[i * 3 + 2] = c.b;
    }
    dustGeo.attributes.a_color.needsUpdate = true;
    dustMat.blending = isLight ? THREE.NormalBlending : THREE.AdditiveBlending;
    dustMat.needsUpdate = true;

    // UI Materials
    matSlots.base.color.setHex(isLight ? 0xffffff : 0x15182b);
    matSlots.card.color.setHex(isLight ? 0xf7f8ff : 0x1e2240);
    for (const k of ['c1', 'c2', 'c3', 'c4', 'c5'] as const) {
      matSlots[k].color.set(p[k]);
      matSlots[k].emissive.set(p[k]);
      matSlots[k].emissiveIntensity = isLight ? 0.16 : 0.34;
    }

    // Layer edges
    for (const l of layers) {
      const edgeMat = l.edges.material as THREE.LineBasicMaterial;
      if (l.colorSlot === 'base' || l.colorSlot === 'card') {
        edgeMat.color.set(isLight ? p.c5 : p.c1);
      } else {
        edgeMat.color.setHex(0xffffff);
      }
    }

    // Screen & Iridescent Shaders
    screenUniforms.u_c1.value.set(p.c1);
    screenUniforms.u_c2.value.set(p.c2);
    screenUniforms.u_c3.value.set(p.c3);
    screenUniforms.u_c5.value.set(p.c5);
    screenUniforms.u_light_mode.value = isLight ? 1.0 : 0.0;

    iridUniforms.u_c1.value.set(p.c1);
    iridUniforms.u_c2.value.set(p.c2);
    iridUniforms.u_c3.value.set(p.c3);
    iridUniforms.u_c5.value.set(p.c5);

    // Flow streams & halo rings
    for (const s of flowStreams) {
      s.tubeMat.color.set(p[s.colorSlot]);
      for (const cm of s.comets) {
        const halo = cm.mesh.children[0] as THREE.Mesh;
        (halo.material as THREE.MeshBasicMaterial).color.set(p[s.colorSlot]);
      }
    }
    haloRing1Mat.color.set(p.c1);
    haloRing2Mat.color.set(p.c2);
    (crystalWire.material as THREE.LineBasicMaterial).color.set(p.c1);

    scrollChapters.syncColors(p, isLight);
  }

  syncColors();

  // ==========================================================================
  // Interactivity, Spring Physics & Placement
  // ==========================================================================
  let targetExplode = 0.62;
  let currentExplode = 0.62;
  let wireframeEnabled = false;
  let autoSpinEnabled = true;
  let scrollProgress = 0;
  let smoothCameraY = 1.15;
  let prevCameraY = 1.15;
  let activeChapter = 0;

  let bounceScale = 1.0;
  let bounceVel = 0.0;

  let pointerNdc = new THREE.Vector2(99, 99);
  let hoveredMesh: THREE.Object3D | null = null;

  let isDragging = false;
  let lastDragX = 0;
  let lastDragY = 0;
  let userRotY = -0.32;
  let userRotX = 0.14;
  let targetRotY = -0.32;
  let targetRotX = 0.14;

  const raycaster = new THREE.Raycaster();
  const groundPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 2.45);
  const frontPlane = new THREE.Plane(new THREE.Vector3(0, 0, 1), 0);
  const groundHit = new THREE.Vector3();
  const frontHit = new THREE.Vector3();

  const startTimeMs = performance.now();
  let lastFrameMs = startTimeMs;
  let fpsFrames = 0;
  let fpsTimer = 0;

  function updateSculpturePlacement() {
    const aspect = window.innerWidth / Math.max(window.innerHeight, 1);
    if (aspect > 1.15) {
      rootGroup.position.set(1.75, 0.1, 0);
      rootGroup.scale.setScalar(0.95);
    } else {
      rootGroup.position.set(0, -0.45, -1.2);
      rootGroup.scale.setScalar(0.75);
    }
  }
  updateSculpturePlacement();

  function triggerPulseAtNdc(ndcX: number, ndcY: number) {
    raycaster.setFromCamera(new THREE.Vector2(ndcX, ndcY), camera);
    const slot = nextPulseSlot % 3;
    nextPulseSlot++;

    if (raycaster.ray.intersectPlane(groundPlane, groundHit)) {
      pulseOrigins[slot].set(groundHit.x, groundHit.z);
    } else {
      pulseOrigins[slot].set(0, 0);
    }
    pulseAges[slot] = 0.0;

    // 3D Firework burst at click point in 3D space (at current chapter height!)
    if (raycaster.ray.intersectPlane(frontPlane, frontHit)) {
      spawnFireworkBurst(frontHit, 78);
    } else {
      spawnFireworkBurst(new THREE.Vector3(0, camera.position.y, 0), 78);
    }

    // Kinetic spring kick on the sculpture!
    bounceVel += 1.65;
  }

  const onPointerMove = (e: PointerEvent) => {
    const nx = (e.clientX / window.innerWidth) * 2 - 1;
    const ny = -(e.clientY / window.innerHeight) * 2 + 1;
    pointerNdc.set(nx, ny);

    if (isDragging) {
      const dx = e.clientX - lastDragX;
      const dy = e.clientY - lastDragY;
      targetRotY += dx * 0.0085;
      targetRotX = Math.max(-0.85, Math.min(0.85, targetRotX + dy * 0.0065));
      lastDragX = e.clientX;
      lastDragY = e.clientY;
    }
  };

  const onPointerDown = (e: PointerEvent) => {
    const target = e.target as HTMLElement | null;
    if (
      target?.closest(
        'button, input, select, a, .landing-nav, .landing-3d-dock, .landing-feature-card, .landing-footer-box, .landing-chapter-card, .landing-portal-card, .landing-chapter-rail'
      )
    ) {
      return;
    }
    isDragging = true;
    lastDragX = e.clientX;
    lastDragY = e.clientY;
    const nx = (e.clientX / window.innerWidth) * 2 - 1;
    const ny = -(e.clientY / window.innerHeight) * 2 + 1;
    triggerPulseAtNdc(nx, ny);
  };

  const onPointerUp = () => {
    isDragging = false;
  };

  const onResize = () => {
    const w = window.innerWidth;
    const h = Math.max(window.innerHeight, 1);
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    renderer.setPixelRatio(dpr);
    renderer.setSize(w, h, false);
    waveUniforms.u_pixel_ratio.value = dpr;
    dustUniforms.u_pixel_ratio.value = dpr;
    burstUniforms.u_pixel_ratio.value = dpr;
    updateSculpturePlacement();
    scrollChapters.updatePlacement(w / h);
  };

  window.addEventListener('pointermove', onPointerMove, { passive: true });
  window.addEventListener('pointerdown', onPointerDown, { passive: true });
  window.addEventListener('pointerup', onPointerUp, { passive: true });
  window.addEventListener('resize', onResize);

  // Opening welcome burst!
  setTimeout(() => {
    if (!disposed) {
      pulseOrigins[0].set(1.5, 0);
      pulseAges[0] = 0;
      spawnFireworkBurst(new THREE.Vector3(1.75, 0.2, 0.5), 90);
    }
  }, 350);

  let rafId = 0;
  let disposed = false;

  const animate = () => {
    if (disposed) return;
    rafId = requestAnimationFrame(animate);

    const nowMs = performance.now();
    const dt = Math.min((nowMs - lastFrameMs) / 1000, 0.05);
    lastFrameMs = nowMs;
    const elapsed = (nowMs - startTimeMs) / 1000;

    // Smooth 5-Chapter Cinematic Camera Flight along scrollProgress (0..1)!
    const totalFlightSpan = CHAPTER_Y[4] - CHAPTER_Y[0]; // -46.0
    const targetCamY = 1.15 + scrollProgress * totalFlightSpan;
    prevCameraY = smoothCameraY;
    smoothCameraY += (targetCamY - smoothCameraY) * Math.min(1, dt * 6.5);
    const camVelY = smoothCameraY - prevCameraY;

    camera.position.y = smoothCameraY;
    camera.position.x = (pointerNdc.x <= 1.1 ? pointerNdc.x * 0.35 : 0);
    camera.rotation.z = Math.max(-0.08, Math.min(0.08, -camVelY * 0.045));
    camera.lookAt(0, smoothCameraY - 0.55, 0);

    // Move floating bokeh dust along with the camera so all 5 chapters have cosmic depth!
    dustPoints.position.y = smoothCameraY;

    // Determine active chapter (0..4)
    const chFloat = scrollProgress * 4;
    activeChapter = Math.max(0, Math.min(4, Math.round(chFloat)));

    // Telemetry FPS report every ~0.35s
    fpsFrames++;
    fpsTimer += dt;
    if (fpsTimer >= 0.35) {
      if (onTelemetry) {
        onTelemetry({
          fps: Math.round(fpsFrames / fpsTimer),
          particles: WAVE_COUNT + DUST_COUNT + BURST_POOL + scrollChapters.extraGpuCount,
          palette: currentPalette,
          activeChapter
        });
      }
      fpsFrames = 0;
      fpsTimer = 0;
    }

    // Advance shaders
    waveUniforms.u_time.value = elapsed;
    dustUniforms.u_time.value = elapsed;
    screenUniforms.u_time.value = elapsed;
    iridUniforms.u_time.value = elapsed;

    for (let i = 0; i < 3; i++) {
      if (pulseAges[i] < 12) {
        pulseAges[i] += dt;
      }
    }

    // Orbiting dynamic colored lights travel with the camera through all 5 chapters!
    pointLight1.position.set(
      Math.cos(elapsed * 0.9) * 5.2,
      smoothCameraY + 2.2 + Math.sin(elapsed * 1.1) * 1.4,
      3.8
    );
    pointLight2.position.set(
      Math.sin(elapsed * 0.75) * 5.4,
      smoothCameraY - 1.4 + Math.cos(elapsed * 0.9) * 1.6,
      3.2
    );
    pointLight3.position.set(
      Math.cos(elapsed * 0.6 + 2.0) * 4.5,
      smoothCameraY + 2.8,
      Math.sin(elapsed * 0.6) * 4.5
    );

    // Update 3D firework burst physics
    let anyBurstAlive = false;
    for (let i = 0; i < BURST_POOL; i++) {
      if (burstLife[i] > 0) {
        anyBurstAlive = true;
        burstLife[i] = Math.max(0, burstLife[i] - dt * 0.85);
        burstVel[i * 3] *= 0.985;
        burstVel[i * 3 + 1] = burstVel[i * 3 + 1] * 0.985 - 4.5 * dt;
        burstVel[i * 3 + 2] *= 0.985;

        burstPos[i * 3] += burstVel[i * 3] * dt;
        burstPos[i * 3 + 1] += burstVel[i * 3 + 1] * dt;
        burstPos[i * 3 + 2] += burstVel[i * 3 + 2] * dt;
      }
    }
    if (anyBurstAlive) {
      burstGeo.attributes.position.needsUpdate = true;
      burstGeo.attributes.a_life.needsUpdate = true;
    }

    // Pointer raycasting + pointer light tracking
    if (pointerNdc.x <= 1.1 && pointerNdc.y <= 1.1) {
      raycaster.setFromCamera(pointerNdc, camera);
      if (raycaster.ray.intersectPlane(groundPlane, groundHit)) {
        waveUniforms.u_mouse.value.lerp(new THREE.Vector2(groundHit.x, groundHit.z), 0.18);
      }
      if (raycaster.ray.intersectPlane(frontPlane, frontHit)) {
        pointerLight.position.lerp(new THREE.Vector3(frontHit.x, frontHit.y, 3.5), 0.15);
      }
      const hits = raycaster.intersectObjects(
        layers.map((l) => l.mesh),
        false
      );
      hoveredMesh = hits.length > 0 ? hits[0].object : null;
    }

    // Spring-damper bounce on sculpture
    const springF = (1.0 - bounceScale) * 140.0;
    bounceVel = (bounceVel + springF * dt) * Math.exp(-8.5 * dt);
    bounceScale += bounceVel * dt;
    sculptureGroup.scale.setScalar(bounceScale);

    // Smooth camera & sculpture choreography
    const scrollExplodeBonus = scrollProgress * 0.4;
    currentExplode += (targetExplode + scrollExplodeBonus - currentExplode) * 0.09;

    const autoSwayY = autoSpinEnabled ? Math.sin(elapsed * 0.52) * 0.68 : 0;
    const autoSwayX = autoSpinEnabled ? Math.cos(elapsed * 0.38) * 0.14 : 0;

    const parallaxY = pointerNdc.x <= 1.1 ? pointerNdc.x * 0.24 : 0;
    const parallaxX = pointerNdc.y <= 1.1 ? -pointerNdc.y * 0.16 : 0;
    const scrollSpin = scrollProgress * 1.1;

    userRotY += (targetRotY + autoSwayY + parallaxY - scrollSpin - userRotY) * 0.08;
    userRotX += (targetRotX + autoSwayX + parallaxX - userRotX) * 0.08;

    sculptureGroup.rotation.y = userRotY;
    sculptureGroup.rotation.x = userRotX + Math.sin(elapsed * 0.65) * 0.06;
    sculptureGroup.rotation.z = Math.cos(elapsed * 0.5) * 0.035;
    sculptureGroup.position.y = Math.sin(elapsed * 1.25) * 0.16;

    // Only animate Chapter 01 hero sculpture when near top
    const ch1Visible = smoothCameraY > -14;
    rootGroup.visible = ch1Visible;
    wavePoints.visible = ch1Visible;

    if (ch1Visible) {
      // Dynamic Z-Explode + breathing wave + spring hover lift for every UI layer!
      for (const l of layers) {
        const isHover = l.mesh === hoveredMesh;
        const targetHover = isHover ? 0.42 : 0.0;
        const f = (targetHover - l.hoverOffset) * 160.0;
        l.hoverVel = (l.hoverVel + f * dt) * Math.exp(-10.0 * dt);
        l.hoverOffset += l.hoverVel * dt;

        const breathe = Math.sin(elapsed * 1.9 + l.phase) * 0.055;
        l.mesh.position.z = l.baseZ + l.explodeZ * currentExplode + l.hoverOffset + breathe;

        const edgeMat = l.edges.material as THREE.LineBasicMaterial;
        edgeMat.opacity = isHover ? 1.0 : wireframeEnabled ? 0.95 : 0.72;
      }

      // Equalizer bounce on 3D metric bars
      for (const b of barMeshes) {
        const eq = 0.72 + Math.abs(Math.sin(elapsed * b.speed + b.phase)) * 0.75;
        b.mesh.scale.y = eq;
      }

      // Racing glowing comets along all 3 Prototype Flow Bezier streams
      for (const s of flowStreams) {
        for (const cm of s.comets) {
          const t = (elapsed * cm.speed + cm.offset) % 1.0;
          s.curve.getPointAt(t, cm.mesh.position);
          const pulseS = 0.85 + Math.sin(elapsed * 8.0 + cm.offset * 12.0) * 0.25;
          cm.mesh.scale.setScalar(pulseS);
        }
      }

      // Animate iridescent TorusKnot, Crystal, Halo Rings & Orbiting Orbs
      knotMesh.rotation.x = elapsed * 0.75;
      knotMesh.rotation.y = elapsed * 1.05;
      knotMesh.position.y = 1.55 + Math.sin(elapsed * 1.6) * 0.22;

      crystalMesh.rotation.x = -elapsed * 0.6;
      crystalMesh.rotation.y = elapsed * 0.95;
      crystalMesh.position.y = -1.35 + Math.cos(elapsed * 1.45) * 0.22;

      haloRing1.rotation.z = elapsed * 0.45;
      haloRing1.rotation.x = Math.PI * 0.42 + Math.sin(elapsed * 0.7) * 0.14;
      haloRing2.rotation.z = -elapsed * 0.35;
      haloRing2.rotation.y = Math.cos(elapsed * 0.55) * 0.25;

      for (const o of orbitOrbs) {
        const ang = elapsed * o.speed + o.phase;
        o.mesh.position.set(
          Math.cos(ang) * o.radius,
          o.yOff + Math.sin(elapsed * 2.1 + o.phase) * 0.32,
          Math.sin(ang) * (o.radius * 0.62)
        );
        const s = 0.85 + Math.sin(elapsed * 3.0 + o.phase) * 0.25;
        o.mesh.scale.setScalar(s);
      }
    }

    // Update Scroll Chapters 02, 03, 04, 05!
    scrollChapters.update(
      elapsed,
      dt,
      smoothCameraY,
      pointerNdc,
      userRotY,
      userRotX,
      bounceScale
    );

    renderer.render(scene, camera);
  };

  animate();

  return {
    setTheme(theme) {
      currentTheme = theme;
      syncColors();
    },
    setPalette(palette) {
      currentPalette = palette;
      syncColors();
      bounceVel += 1.25;
      spawnFireworkBurst(new THREE.Vector3(0, smoothCameraY - 0.5, 0), 65);
    },
    setExplode(amount) {
      targetExplode = Math.max(0, Math.min(1.5, amount));
    },
    setWireframe(enabled) {
      wireframeEnabled = enabled;
      for (const m of Object.values(matSlots)) {
        m.wireframe = enabled;
      }
      iridMat.wireframe = enabled;
      scrollChapters.setWireframe(enabled);
    },
    setAutoSpin(enabled) {
      autoSpinEnabled = enabled;
    },
    setScrollProgress(progress) {
      scrollProgress = Math.max(0, Math.min(1, progress));
    },
    triggerShockwave() {
      triggerPulseAtNdc(0.28, 0.05);
    },
    cycleMorphMode() {
      bounceVel += 1.45;
      spawnFireworkBurst(new THREE.Vector3(-1.85, CHAPTER_Y[1], 0.6), 75);
      return scrollChapters.cycleMorphMode();
    },
    dispose() {
      disposed = true;
      cancelAnimationFrame(rafId);
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerdown', onPointerDown);
      window.removeEventListener('pointerup', onPointerUp);
      window.removeEventListener('resize', onResize);
      scene.traverse((obj) => {
        if ((obj as THREE.Mesh).geometry) {
          (obj as THREE.Mesh).geometry.dispose();
        }
        const mat = (obj as THREE.Mesh).material;
        if (Array.isArray(mat)) {
          mat.forEach((m) => m.dispose());
        } else if (mat) {
          mat.dispose();
        }
      });
      renderer.dispose();
    }
  };
}
