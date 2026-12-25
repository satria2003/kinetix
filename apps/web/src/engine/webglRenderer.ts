import type { RustDesignEngine } from './wasmClient';
import type { ImageRenderCmd, TextRenderCmd } from './types';

interface CachedTextTexture {
  texture: WebGLTexture;
  lastUsedFrame: number;
}

interface CachedImageTexture {
  status: 'loading' | 'ready' | 'error';
  texture?: WebGLTexture;
  width: number;
  height: number;
}

const INSTANCE_BYTE_STRIDE = 16 * 4; // 64 bytes per instance

function compileShader(
  gl: WebGL2RenderingContext,
  type: number,
  source: string
): WebGLShader {
  const shader = gl.createShader(type);
  if (!shader) throw new Error('Gagal mengalokasikan WebGLShader');
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    const info = gl.getShaderInfoLog(shader);
    gl.deleteShader(shader);
    throw new Error(`GLSL Compile Error:\n${info}`);
  }
  return shader;
}

function linkProgram(
  gl: WebGL2RenderingContext,
  vsSource: string,
  fsSource: string
): WebGLProgram {
  const vs = compileShader(gl, gl.VERTEX_SHADER, vsSource);
  const fs = compileShader(gl, gl.FRAGMENT_SHADER, fsSource);
  const prog = gl.createProgram();
  if (!prog) throw new Error('Gagal mengalokasikan WebGLProgram');
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  gl.deleteShader(vs);
  gl.deleteShader(fs);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    const info = gl.getProgramInfoLog(prog);
    gl.deleteProgram(prog);
    throw new Error(`GLSL Link Error:\n${info}`);
  }
  return prog;
}

export class WebGl2CanvasRenderer {
  private gl: WebGL2RenderingContext;
  private gridProgram: WebGLProgram;
  private shapeProgram: WebGLProgram;
  private textProgram: WebGLProgram;
  private imageProgram: WebGLProgram;

  private emptyVao: WebGLVertexArrayObject;
  private sceneVao: WebGLVertexArrayObject;
  private overlayVao: WebGLVertexArrayObject;
  private textVao: WebGLVertexArrayObject;

  private quadVbo: WebGLBuffer;
  /** Persistent GPU VRAM Buffer untuk ribuan/puluhan ribu shape dokumen (0 upload saat Pan/Zoom/Hover!). */
  private sceneInstanceVbo: WebGLBuffer;
  /** Dynamic GPU Buffer kecil (~1 KB) khusus kotak seleksi, hover, 8 handle resize, & smart guides. */
  private overlayInstanceVbo: WebGLBuffer;

  private uploadedSceneGpuVersion = -1;
  private cachedStream = new Uint32Array(0);
  private cachedTextCmds: TextRenderCmd[] = [];
  private cachedImageCmds: ImageRenderCmd[] = [];
  private imageCache = new Map<string, CachedImageTexture>();
  private onAsyncTextureReady: () => void;

  private textCanvas: HTMLCanvasElement;
  private textCtx: CanvasRenderingContext2D;
  private textCache = new Map<string, CachedTextTexture>();
  private frameCounter = 0;

  private gridUniforms: {
    res: WebGLUniformLocation | null;
    pan: WebGLUniformLocation | null;
    zoom: WebGLUniformLocation | null;
    light: WebGLUniformLocation | null;
  };
  private shapeUniforms: {
    res: WebGLUniformLocation | null;
    pan: WebGLUniformLocation | null;
    zoom: WebGLUniformLocation | null;
  };
  private textUniforms: {
    res: WebGLUniformLocation | null;
    pan: WebGLUniformLocation | null;
    zoom: WebGLUniformLocation | null;
    rect: WebGLUniformLocation | null;
    rot: WebGLUniformLocation | null;
    tex: WebGLUniformLocation | null;
  };
  private imageUniforms: {
    res: WebGLUniformLocation | null;
    pan: WebGLUniformLocation | null;
    zoom: WebGLUniformLocation | null;
    rect: WebGLUniformLocation | null;
    rot: WebGLUniformLocation | null;
    tex: WebGLUniformLocation | null;
    size: WebGLUniformLocation | null;
    uvScale: WebGLUniformLocation | null;
    radius: WebGLUniformLocation | null;
    opacity: WebGLUniformLocation | null;
    isEllipse: WebGLUniformLocation | null;
  };

  constructor(
    canvas: HTMLCanvasElement,
    engine: RustDesignEngine,
    onAsyncTextureReady: () => void = () => {}
  ) {
    this.onAsyncTextureReady = onAsyncTextureReady;
    const gl = canvas.getContext('webgl2', {
      alpha: false,
      antialias: true,
      depth: false,
      stencil: false,
      premultipliedAlpha: true,
      preserveDrawingBuffer: true,
      powerPreference: 'high-performance'
    });
    if (!gl) {
      throw new Error('Browser tidak mendukung WebGL2');
    }
    this.gl = gl;

    this.gridProgram = linkProgram(
      gl,
      engine.getShaderSource(0),
      engine.getShaderSource(1)
    );
    this.shapeProgram = linkProgram(
      gl,
      engine.getShaderSource(2),
      engine.getShaderSource(3)
    );
    this.textProgram = linkProgram(
      gl,
      engine.getShaderSource(4),
      engine.getShaderSource(5)
    );
    this.imageProgram = linkProgram(
      gl,
      engine.getShaderSource(4),
      engine.getShaderSource(6)
    );

    this.gridUniforms = {
      res: gl.getUniformLocation(this.gridProgram, 'u_resolution'),
      pan: gl.getUniformLocation(this.gridProgram, 'u_pan'),
      zoom: gl.getUniformLocation(this.gridProgram, 'u_zoom'),
      light: gl.getUniformLocation(this.gridProgram, 'u_light')
    };
    this.shapeUniforms = {
      res: gl.getUniformLocation(this.shapeProgram, 'u_resolution'),
      pan: gl.getUniformLocation(this.shapeProgram, 'u_pan'),
      zoom: gl.getUniformLocation(this.shapeProgram, 'u_zoom')
    };
    this.textUniforms = {
      res: gl.getUniformLocation(this.textProgram, 'u_resolution'),
      pan: gl.getUniformLocation(this.textProgram, 'u_pan'),
      zoom: gl.getUniformLocation(this.textProgram, 'u_zoom'),
      rect: gl.getUniformLocation(this.textProgram, 'u_rect'),
      rot: gl.getUniformLocation(this.textProgram, 'u_rot'),
      tex: gl.getUniformLocation(this.textProgram, 'u_tex')
    };
    this.imageUniforms = {
      res: gl.getUniformLocation(this.imageProgram, 'u_resolution'),
      pan: gl.getUniformLocation(this.imageProgram, 'u_pan'),
      zoom: gl.getUniformLocation(this.imageProgram, 'u_zoom'),
      rect: gl.getUniformLocation(this.imageProgram, 'u_rect'),
      rot: gl.getUniformLocation(this.imageProgram, 'u_rot'),
      tex: gl.getUniformLocation(this.imageProgram, 'u_tex'),
      size: gl.getUniformLocation(this.imageProgram, 'u_size'),
      uvScale: gl.getUniformLocation(this.imageProgram, 'u_uv_scale'),
      radius: gl.getUniformLocation(this.imageProgram, 'u_radius'),
      opacity: gl.getUniformLocation(this.imageProgram, 'u_opacity'),
      isEllipse: gl.getUniformLocation(this.imageProgram, 'u_is_ellipse')
    };

    const unitQuad = new Float32Array([-0.5, -0.5, 0.5, -0.5, -0.5, 0.5, 0.5, 0.5]);
    this.quadVbo = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.quadVbo);
    gl.bufferData(gl.ARRAY_BUFFER, unitQuad, gl.STATIC_DRAW);

    this.sceneInstanceVbo = gl.createBuffer()!;
    this.overlayInstanceVbo = gl.createBuffer()!;

    this.emptyVao = gl.createVertexArray()!;

    // VAO 1: Persistent Scene VAO
    this.sceneVao = this.createInstancedVao(this.sceneInstanceVbo);
    // VAO 2: Dynamic Overlay VAO
    this.overlayVao = this.createInstancedVao(this.overlayInstanceVbo);

    // VAO 3: Text Quad VAO
    this.textVao = gl.createVertexArray()!;
    gl.bindVertexArray(this.textVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.quadVbo);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);

    gl.bindVertexArray(null);

    this.textCanvas = document.createElement('canvas');
    const ctx = this.textCanvas.getContext('2d');
    if (!ctx) throw new Error('Gagal membuat 2D context untuk rasterisasi teks');
    this.textCtx = ctx;
  }

  private createInstancedVao(instBuffer: WebGLBuffer): WebGLVertexArrayObject {
    const gl = this.gl;
    const vao = gl.createVertexArray()!;
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.quadVbo);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);

    gl.bindBuffer(gl.ARRAY_BUFFER, instBuffer);
    for (let i = 0; i < 4; i++) {
      const loc = 1 + i;
      gl.enableVertexAttribArray(loc);
      gl.vertexAttribPointer(loc, 4, gl.FLOAT, false, INSTANCE_BYTE_STRIDE, i * 16);
      gl.vertexAttribDivisor(loc, 1);
    }
    return vao;
  }

  private getOrBakeTextTexture(
    cmd: TextRenderCmd,
    effectiveSize: number,
    effectiveW: number,
    effectiveH: number,
    zoom: number,
    dpr: number
  ): WebGLTexture {
    const rawScale = Math.min(Math.max(zoom * dpr, 1.0), 3.5);
    const scaleBucket = Math.max(1, Math.round(rawScale));

    const key = `${cmd.text}|${effectiveSize.toFixed(1)}|${cmd.weight}|${cmd.align}|${cmd.r},${cmd.g},${cmd.b},${cmd.a.toFixed(2)}|${Math.round(effectiveW)}|${Math.round(effectiveH)}|${scaleBucket}`;

    const cached = this.textCache.get(key);
    if (cached) {
      cached.lastUsedFrame = this.frameCounter;
      return cached.texture;
    }

    const pxW = Math.min(Math.max(Math.ceil(effectiveW * scaleBucket), 8), 2048);
    const pxH = Math.min(Math.max(Math.ceil(effectiveH * scaleBucket), 8), 2048);

    this.textCanvas.width = pxW;
    this.textCanvas.height = pxH;

    const ctx = this.textCtx;
    ctx.clearRect(0, 0, pxW, pxH);
    ctx.save();
    ctx.scale(pxW / Math.max(effectiveW, 1), pxH / Math.max(effectiveH, 1));

    ctx.font = `${cmd.weight} ${effectiveSize}px Inter, system-ui, -apple-system, sans-serif`;
    ctx.fillStyle = `rgba(${cmd.r}, ${cmd.g}, ${cmd.b}, ${cmd.a})`;
    ctx.textBaseline = 'top';
    ctx.textAlign = cmd.align;

    const anchorX =
      cmd.align === 'center'
        ? effectiveW * 0.5
        : cmd.align === 'right'
          ? effectiveW
          : 0;

    const lines = cmd.text.split('\n');
    const lineStep = effectiveSize * cmd.lh;
    for (let i = 0; i < lines.length; i++) {
      ctx.fillText(lines[i], anchorX, i * lineStep);
    }
    ctx.restore();

    const gl = this.gl;
    const tex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      gl.RGBA,
      gl.RGBA,
      gl.UNSIGNED_BYTE,
      this.textCanvas
    );
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

    this.textCache.set(key, {
      texture: tex,
      lastUsedFrame: this.frameCounter
    });

    return tex;
  }

  private getOrLoadImageTexture(src: string): CachedImageTexture {
    const existing = this.imageCache.get(src);
    if (existing) return existing;

    const entry: CachedImageTexture = { status: 'loading', width: 1, height: 1 };
    this.imageCache.set(src, entry);

    const img = new Image();
    if (/^https?:\/\//i.test(src)) {
      img.crossOrigin = 'anonymous';
    }
    img.onload = () => {
      const gl = this.gl;
      const tex = gl.createTexture();
      if (!tex) {
        entry.status = 'error';
        return;
      }
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

      entry.texture = tex;
      entry.width = img.naturalWidth || img.width || 1;
      entry.height = img.naturalHeight || img.height || 1;
      entry.status = 'ready';
      this.onAsyncTextureReady();
    };
    img.onerror = () => {
      entry.status = 'error';
    };
    img.src = src;
    return entry;
  }

  private pruneTextCache(): void {
    if (this.textCache.size < 220) return;
    const cutoff = this.frameCounter - 180;
    for (const [k, v] of this.textCache.entries()) {
      if (v.lastUsedFrame < cutoff) {
        this.gl.deleteTexture(v.texture);
        this.textCache.delete(k);
      }
    }
  }

  renderFrame(
    engine: RustDesignEngine,
    cssWidth: number,
    cssHeight: number,
    dpr: number,
    isLightMode = false,
    presentBackdrop: 'grid' | 'custom-rgb' | 'clean-stage' = 'grid',
    customBgRgb: [number, number, number] = [1, 1, 1]
  ): { drawCalls: number; vramCached: boolean } {
    this.frameCounter++;
    const gl = this.gl;
    const pixelW = Math.max(1, Math.floor(cssWidth * dpr));
    const pixelH = Math.max(1, Math.floor(cssHeight * dpr));

    if (gl.canvas.width !== pixelW || gl.canvas.height !== pixelH) {
      gl.canvas.width = pixelW;
      gl.canvas.height = pixelH;
    }

    gl.viewport(0, 0, pixelW, pixelH);

    const gpuVersion = engine.prepareFrame();
    const { panX, panY, zoom } = engine.getViewport();

    // 1. Upload Scene VBO HANYA jika dokumen benar-benar berubah! Saat Pan/Zoom/Hover = 0 byte upload!
    let vramCached = true;
    if (gpuVersion !== this.uploadedSceneGpuVersion) {
      vramCached = false;
      const shapeFloats = engine.getShapeInstanceBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, this.sceneInstanceVbo);
      gl.bufferData(gl.ARRAY_BUFFER, shapeFloats, gl.STATIC_DRAW);

      // Salin draw stream kecil (~10-40 u32) dan daftar teks agar tidak parse JSON tiap frame!
      this.cachedStream = new Uint32Array(engine.getDrawStreamBuffer());
      this.cachedTextCmds = engine.getTextCommands();
      this.cachedImageCmds = engine.getImageCommands();
      this.uploadedSceneGpuVersion = gpuVersion;
    }

    // 2. Background: Infinite Grid (Editor) atau latar bersih datar (Play Demo / Device Frame)
    gl.disable(gl.BLEND);
    let drawCalls = 0;
    if (presentBackdrop === 'grid') {
      gl.useProgram(this.gridProgram);
      gl.uniform2f(this.gridUniforms.res, cssWidth, cssHeight);
      gl.uniform2f(this.gridUniforms.pan, panX, panY);
      gl.uniform1f(this.gridUniforms.zoom, zoom);
      gl.uniform1f(this.gridUniforms.light, isLightMode ? 1.0 : 0.0);
      gl.bindVertexArray(this.emptyVao);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      drawCalls = 1;
    } else if (presentBackdrop === 'custom-rgb') {
      gl.clearColor(customBgRgb[0], customBgRgb[1], customBgRgb[2], 1.0);
      gl.clear(gl.COLOR_BUFFER_BIT);
    } else {
      const c = isLightMode ? 0.918 : 0.118;
      gl.clearColor(c, c, c, 1.0);
      gl.clear(gl.COLOR_BUFFER_BIT);
    }

    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

    // Hitung batas layar World Space untuk menculling Text di luar layar
    const viewLeft = -panX / zoom;
    const viewTop = -panY / zoom;
    const viewRight = (cssWidth - panX) / zoom;
    const viewBottom = (cssHeight - panY) / zoom;

    const stream = this.cachedStream;
    const textCmds = this.cachedTextCmds;

    // 3. Gambar seluruh Scene langsung dari VRAM `sceneInstanceVbo`
    for (let i = 0; i < stream.length; i += 3) {
      const opKind = stream[i];
      const start = stream[i + 1];
      const count = stream[i + 2];

      if (opKind === 0 && count > 0) {
        gl.useProgram(this.shapeProgram);
        gl.uniform2f(this.shapeUniforms.res, cssWidth, cssHeight);
        gl.uniform2f(this.shapeUniforms.pan, panX, panY);
        gl.uniform1f(this.shapeUniforms.zoom, zoom);

        gl.bindVertexArray(this.sceneVao);
        gl.bindBuffer(gl.ARRAY_BUFFER, this.sceneInstanceVbo);
        const baseByteOffset = start * INSTANCE_BYTE_STRIDE;
        for (let a = 0; a < 4; a++) {
          gl.vertexAttribPointer(
            1 + a,
            4,
            gl.FLOAT,
            false,
            INSTANCE_BYTE_STRIDE,
            baseByteOffset + a * 16
          );
        }
        gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count);
        drawCalls++;
      } else if (opKind === 1) {
        const cmd = textCmds[start];
        if (!cmd || !cmd.text) continue;

        let drawX = cmd.x;
        let drawY = cmd.y;
        let drawW = cmd.w;
        let drawH = cmd.h;
        let drawSize = cmd.size;

        if (cmd.label) {
          // Lewati label Frame saat di-zoom sangat jauh keluar
          if (zoom < 0.16) continue;
          const inv = 1 / Math.min(Math.max(zoom, 0.25), 3.0);
          drawSize = 11.5 * inv;
          drawH = drawSize * 1.45;
          drawY = cmd.y + 20.0 - drawH - 3.0 * inv;
          drawW = Math.max(cmd.w, 220 * inv);
        }

        // Viewport Culling untuk Text Quads
        if (
          drawX + drawW < viewLeft ||
          drawX > viewRight ||
          drawY + drawH < viewTop ||
          drawY > viewBottom
        ) {
          continue;
        }

        const renderCmd =
          cmd.label && isLightMode
            ? { ...cmd, r: 92, g: 92, b: 92, a: 0.95 }
            : cmd;

        const tex = this.getOrBakeTextTexture(
          renderCmd,
          drawSize,
          drawW,
          drawH,
          zoom,
          dpr
        );

        gl.useProgram(this.textProgram);
        gl.uniform2f(this.textUniforms.res, cssWidth, cssHeight);
        gl.uniform2f(this.textUniforms.pan, panX, panY);
        gl.uniform1f(this.textUniforms.zoom, zoom);
        gl.uniform4f(this.textUniforms.rect, drawX, drawY, drawW, drawH);
        gl.uniform1f(this.textUniforms.rot, cmd.rot);

        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, tex);
        gl.uniform1i(this.textUniforms.tex, 0);

        gl.bindVertexArray(this.textVao);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
        drawCalls++;
      } else if (opKind === 2) {
        const imgCmd = this.cachedImageCmds[start];
        if (!imgCmd || !imgCmd.src) continue;
        if (
          imgCmd.x + imgCmd.w < viewLeft ||
          imgCmd.x > viewRight ||
          imgCmd.y + imgCmd.h < viewTop ||
          imgCmd.y > viewBottom
        ) {
          continue;
        }

        const cachedImg = this.getOrLoadImageTexture(imgCmd.src);
        if (cachedImg.status !== 'ready' || !cachedImg.texture) continue;

        // Object-fit: cover UV scaling agar foto tidak gepeng saat di-resize (seperti Figma Fill!)
        const boxAspect = imgCmd.w / Math.max(imgCmd.h, 1);
        const imgAspect = cachedImg.width / Math.max(cachedImg.height, 1);
        let uvScaleX = 1.0;
        let uvScaleY = 1.0;
        if (boxAspect > imgAspect) {
          uvScaleY = imgAspect / boxAspect;
        } else {
          uvScaleX = boxAspect / imgAspect;
        }

        gl.useProgram(this.imageProgram);
        gl.uniform2f(this.imageUniforms.res, cssWidth, cssHeight);
        gl.uniform2f(this.imageUniforms.pan, panX, panY);
        gl.uniform1f(this.imageUniforms.zoom, zoom);
        gl.uniform4f(this.imageUniforms.rect, imgCmd.x, imgCmd.y, imgCmd.w, imgCmd.h);
        gl.uniform1f(this.imageUniforms.rot, imgCmd.rot);
        gl.uniform2f(this.imageUniforms.size, imgCmd.w, imgCmd.h);
        gl.uniform2f(this.imageUniforms.uvScale, uvScaleX, uvScaleY);
        gl.uniform1f(this.imageUniforms.radius, imgCmd.r);
        gl.uniform1f(this.imageUniforms.opacity, imgCmd.op);
        gl.uniform1f(this.imageUniforms.isEllipse, imgCmd.ell ? 1.0 : 0.0);

        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, cachedImg.texture);
        gl.uniform1i(this.imageUniforms.tex, 0);

        gl.bindVertexArray(this.textVao);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
        drawCalls++;
      }
    }

    // 4. Gambar Overlay dinamis (seleksi, hover, 8 handle resize, marquee, smart guides) dalam 1 draw call
    const overlayFloats = engine.getOverlayInstanceBuffer();
    const overlayCount = (overlayFloats.length / 16) | 0;
    if (overlayCount > 0) {
      gl.useProgram(this.shapeProgram);
      gl.uniform2f(this.shapeUniforms.res, cssWidth, cssHeight);
      gl.uniform2f(this.shapeUniforms.pan, panX, panY);
      gl.uniform1f(this.shapeUniforms.zoom, zoom);

      gl.bindVertexArray(this.overlayVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.overlayInstanceVbo);
      gl.bufferData(gl.ARRAY_BUFFER, overlayFloats, gl.DYNAMIC_DRAW);
      for (let a = 0; a < 4; a++) {
        gl.vertexAttribPointer(
          1 + a,
          4,
          gl.FLOAT,
          false,
          INSTANCE_BYTE_STRIDE,
          a * 16
        );
      }
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, overlayCount);
      drawCalls++;
    }

    gl.bindVertexArray(null);
    this.pruneTextCache();

    return { drawCalls, vramCached };
  }
}
