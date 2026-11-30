// 고화질 Alt+1 판서 배경 렌더러(WebGL2 Anti-Ringing Catmull-Rom + 1.0× 무손실 패스스루).
// 순수 계산(`computeBgShaderParams`)은 Node 단위 테스트에서도 검증 가능하도록 DOM 의존성 없이 분리한다.

/**
 * 현재 뷰·문서·텍스처·출력 크기에서 배경 셰이더 파라미터를 계산한다.
 * @param {{ s: number, tx: number, ty: number }} view
 * @param {{ w: number, h: number }} docSize
 * @param {{ w: number, h: number }} texSize
 * @param {{ w: number, h: number }} outSize
 * @param {number} dprX
 * @param {number} [dprY]
 */
export function computeBgShaderParams(view, docSize, texSize, outSize, dprX, dprY = dprX) {
  const s = Number.isFinite(view?.s) && view.s > 0 ? view.s : 1;
  const tx = Number.isFinite(view?.tx) ? view.tx : 0;
  const ty = Number.isFinite(view?.ty) ? view.ty : 0;
  const docW = Math.max(1, docSize?.w || 1);
  const docH = Math.max(1, docSize?.h || 1);
  const texW = Math.max(1, texSize?.w || 1);
  const texH = Math.max(1, texSize?.h || 1);
  const outW = Math.max(1, outSize?.w || 1);
  const outH = Math.max(1, outSize?.h || 1);
  const effDprX = Number.isFinite(dprX) && dprX > 0 ? dprX : 1;
  const effDprY = Number.isFinite(dprY) && dprY > 0 ? dprY : effDprX;

  const scaleX = texW / docW;
  const scaleY = texH / docH;
  const stepX = scaleX / (effDprX * s);
  const stepY = scaleY / (effDprY * s);
  const originX = (-tx / s) * scaleX;
  const originY = (-ty / s) * scaleY;

  const passthrough =
    Math.abs(s - 1) < 1e-4 &&
    Math.abs(tx) < 1e-3 &&
    Math.abs(ty) < 1e-3 &&
    texW === outW &&
    texH === outH &&
    Math.abs(stepX - 1) < 1e-4 &&
    Math.abs(stepY - 1) < 1e-4;

  return { originX, originY, stepX, stepY, passthrough };
}

const FRAME_PLACEHOLDER_RGB = [0x2a / 255, 0x2b / 255, 0x2e / 255];

const VERT_SRC = `#version 300 es
precision highp float;
const vec2 POS[3] = vec2[3](vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
void main() {
  gl_Position = vec4(POS[gl_VertexID], 0.0, 1.0);
}
`;

const FRAG_SRC = `#version 300 es
precision highp float;
uniform sampler2D uTex;
uniform vec2 uOrigin;
uniform vec2 uStep;
uniform vec2 uTexSize;
uniform vec2 uOutSize;
uniform int uPassthrough;
uniform vec3 uPlaceholder;
out vec4 fragColor;

vec4 catmullWeights(float f) {
  float f2 = f * f;
  float f3 = f2 * f;
  return vec4(
    -0.5 * f + f2 - 0.5 * f3,
    1.0 - 2.5 * f2 + 1.5 * f3,
    0.5 * f + 2.0 * f2 - 1.5 * f3,
    -0.5 * f2 + 0.5 * f3
  );
}

vec3 loadPx(ivec2 p, ivec2 maxP) {
  return texelFetch(uTex, clamp(p, ivec2(0), maxP), 0).rgb;
}

void main() {
  ivec2 maxP = ivec2(uTexSize) - ivec2(1, 1);
  vec2 outPx = vec2(gl_FragCoord.x, uOutSize.y - gl_FragCoord.y);
  vec2 srcPx = uOrigin + outPx * uStep;
  if (srcPx.x < 0.0 || srcPx.y < 0.0 || srcPx.x > uTexSize.x || srcPx.y > uTexSize.y) {
    fragColor = vec4(uPlaceholder, 1.0);
    return;
  }
  if (uPassthrough != 0) {
    fragColor = vec4(loadPx(ivec2(outPx), maxP), 1.0);
    return;
  }
  vec2 tc = srcPx - 0.5;
  ivec2 base = ivec2(floor(tc));
  vec2 f = tc - vec2(base);

  vec4 wx = catmullWeights(f.x);
  vec4 wy = catmullWeights(f.y);

  vec3 c = vec3(0.0);
  for (int dy = -1; dy <= 2; dy++) {
    vec3 row = vec3(0.0);
    for (int dx = -1; dx <= 2; dx++) {
      row += loadPx(base + ivec2(dx, dy), maxP) * wx[dx + 1];
    }
    c += row * wy[dy + 1];
  }

  vec3 p00 = loadPx(base, maxP);
  vec3 p10 = loadPx(base + ivec2(1, 0), maxP);
  vec3 p01 = loadPx(base + ivec2(0, 1), maxP);
  vec3 p11 = loadPx(base + ivec2(1, 1), maxP);
  vec3 cmin = min(min(p00, p10), min(p01, p11));
  vec3 cmax = max(max(p00, p10), max(p01, p11));
  fragColor = vec4(clamp(c, cmin, cmax), 1.0);
}
`;

/** @param {WebGL2RenderingContext} gl @param {number} type @param {string} src */
function compileShader(gl, type, src) {
  const sh = gl.createShader(type);
  if (!sh) return null;
  gl.shaderSource(sh, src);
  gl.compileShader(sh);
  if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
    gl.deleteShader(sh);
    return null;
  }
  return sh;
}

/** @param {any} img */
function imageSizeOf(img) {
  const w = img?.naturalWidth || img?.videoWidth || img?.width || 0;
  const h = img?.naturalHeight || img?.videoHeight || img?.height || 0;
  return { w, h };
}

/**
 * WebGL2 고화질 배경 렌더러를 만든다. 미지원이면 null을 반환한다.
 * @param {HTMLCanvasElement} canvas
 * @param {{ onContextLost?: () => void, onContextRestored?: () => void }} [hooks]
 */
export function createWebglBg(canvas, hooks = {}) {
  /** @type {WebGL2RenderingContext | null} */
  let gl = null;
  try {
    gl = canvas.getContext('webgl2', {
      alpha: false,
      antialias: false,
      depth: false,
      stencil: false,
      preserveDrawingBuffer: false,
      powerPreference: 'high-performance',
    });
  } catch {
    gl = null;
  }
  if (!gl) return null;

  /** @type {WebGLProgram | null} */
  let prog = null;
  /** @type {WebGLVertexArrayObject | null} */
  let vao = null;
  /** @type {WebGLTexture | null} */
  let tex = null;
  /** @type {Record<string, WebGLUniformLocation | null>} */
  let loc = {};
  /** @type {any} */
  let uploadedImage = null;
  let texSize = { w: 0, h: 0 };
  let lost = false;

  function initResources() {
    if (!gl || gl.isContextLost()) return false;
    const vs = compileShader(gl, gl.VERTEX_SHADER, VERT_SRC);
    const fs = compileShader(gl, gl.FRAGMENT_SHADER, FRAG_SRC);
    if (!vs || !fs) {
      if (vs) gl.deleteShader(vs);
      if (fs) gl.deleteShader(fs);
      return false;
    }
    const p = gl.createProgram();
    if (!p) {
      gl.deleteShader(vs);
      gl.deleteShader(fs);
      return false;
    }
    gl.attachShader(p, vs);
    gl.attachShader(p, fs);
    gl.linkProgram(p);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
      gl.deleteProgram(p);
      return false;
    }
    prog = p;
    vao = gl.createVertexArray();
    tex = gl.createTexture();
    loc = {
      uTex: gl.getUniformLocation(p, 'uTex'),
      uOrigin: gl.getUniformLocation(p, 'uOrigin'),
      uStep: gl.getUniformLocation(p, 'uStep'),
      uTexSize: gl.getUniformLocation(p, 'uTexSize'),
      uOutSize: gl.getUniformLocation(p, 'uOutSize'),
      uPassthrough: gl.getUniformLocation(p, 'uPassthrough'),
      uPlaceholder: gl.getUniformLocation(p, 'uPlaceholder'),
    };
    if (tex) {
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    }
    uploadedImage = null;
    texSize = { w: 0, h: 0 };
    return true;
  }

  if (!initResources()) return null;

  /** @param {Event} e */
  function handleContextLost(e) {
    e.preventDefault();
    lost = true;
    uploadedImage = null;
    hooks.onContextLost?.();
  }

  function handleContextRestored() {
    lost = !initResources();
    if (!lost) hooks.onContextRestored?.();
  }

  canvas.addEventListener('webglcontextlost', handleContextLost);
  canvas.addEventListener('webglcontextrestored', handleContextRestored);

  /**
   * @param {{ image: CanvasImageSource | null, view: { s: number, tx: number, ty: number }, docSize: { w: number, h: number }, dpr: number, dprX?: number, dprY?: number, canvasW: number, canvasH: number }} o
   * @returns {boolean}  WebGL로 정상 렌더링했는지(false면 2D 폴백)
   */
  function render(o) {
    if (!gl || lost || gl.isContextLost() || !prog || !tex || !vao || !o.image) return false;
    const sz = imageSizeOf(o.image);
    if (sz.w <= 0 || sz.h <= 0 || o.canvasW <= 0 || o.canvasH <= 0) return false;

    if (uploadedImage !== o.image || texSize.w !== sz.w || texSize.h !== sz.h) {
      const maxTex = Number(gl.getParameter(gl.MAX_TEXTURE_SIZE)) || 0;
      if (maxTex > 0 && (sz.w > maxTex || sz.h > maxTex)) {
        uploadedImage = null;
        texSize = { w: 0, h: 0 };
        return false;
      }
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      while (gl.getError() !== gl.NO_ERROR) {}
      try {
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, o.image);
      } catch {
        uploadedImage = null;
        texSize = { w: 0, h: 0 };
        return false;
      }
      if (gl.getError() !== gl.NO_ERROR) {
        uploadedImage = null;
        texSize = { w: 0, h: 0 };
        return false;
      }
      uploadedImage = o.image;
      texSize = sz;
    }

    const dprX = o.dprX ?? o.dpr;
    const dprY = o.dprY ?? dprX;
    const params = computeBgShaderParams(o.view, o.docSize, texSize, { w: o.canvasW, h: o.canvasH }, dprX, dprY);
    gl.viewport(0, 0, o.canvasW, o.canvasH);
    gl.useProgram(prog);
    gl.bindVertexArray(vao);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.uniform1i(loc.uTex, 0);
    gl.uniform2f(loc.uOrigin, params.originX, params.originY);
    gl.uniform2f(loc.uStep, params.stepX, params.stepY);
    gl.uniform2f(loc.uTexSize, texSize.w, texSize.h);
    gl.uniform2f(loc.uOutSize, o.canvasW, o.canvasH);
    gl.uniform1i(loc.uPassthrough, params.passthrough ? 1 : 0);
    gl.uniform3f(loc.uPlaceholder, FRAME_PLACEHOLDER_RGB[0], FRAME_PLACEHOLDER_RGB[1], FRAME_PLACEHOLDER_RGB[2]);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    return true;
  }

  function destroy() {
    canvas.removeEventListener('webglcontextlost', handleContextLost);
    canvas.removeEventListener('webglcontextrestored', handleContextRestored);
    if (gl && !gl.isContextLost()) {
      if (tex) gl.deleteTexture(tex);
      if (vao) gl.deleteVertexArray(vao);
      if (prog) gl.deleteProgram(prog);
      try {
        gl.getExtension('WEBGL_lose_context')?.loseContext();
      } catch {
        // 컨텍스트 강제 해제 미지원 환경 무시
      }
    }
    canvas.width = 0;
    canvas.height = 0;
    gl = null;
    uploadedImage = null;
    prog = null;
    vao = null;
    tex = null;
  }

  return {
    render,
    destroy,
    isLost: () => lost,
  };
}
