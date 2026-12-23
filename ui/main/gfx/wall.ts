// Runs the wall: sizes the canvas, follows the page, the dictation and the pointer, and draws as
// often as pace.ts says. With the window in the background, or the user away from it, it stops:
// no frame and no timer is left waiting, and the last picture stays on screen until an event goes
// on from there.

import { dictation } from '../state/dictation';
import { navigation } from '../state/navigation';
import { pace } from './pace';
import { approach, target, type Marks, type Shot } from './scene';
import { FRAGMENT, VERTEX } from './shader';

/** Device pixels the wall may draw per frame; the pixel ratio drops below 2 past this. */
const PIXEL_BUDGET = 2.4e6;
/** A frame is asked for this long before it is due: the display shows it a little after that. */
const AHEAD_MS = 6;
/** How long the pointer keeps lighting the wall after it stops, ms. */
const POINTER_LINGER = 1200;

export function startField(box: HTMLElement): () => void {
  const canvas = document.createElement('canvas');
  canvas.style.cssText = 'display:block;width:100%;height:100%';
  box.appendChild(canvas);
  const ctx = canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, powerPreference: 'low-power' });
  if (!ctx) {
    canvas.remove(); // the plain ground stays: nothing else depends on the wall
    return () => {};
  }
  const gl: WebGL2RenderingContext = ctx;
  let u = prepare(gl);

  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  const marks = markFinder();
  const pointer = { x: -9999, y: -9999, at: -Infinity, strength: 0 };
  let shot: Shot | null = null;
  let raf = 0;
  let timer = 0; // until the next frame is asked for, at rest
  let last = 0; // when the last frame was drawn; 0 after a stop, however long that was
  let userAt = performance.now(); // the last sign of the user in this window
  let moving = false; // in the last frame
  let clock = 0; // seconds of motion drawn; stands still with reduced motion
  let spin = 2.1; // where the brush stroke starts, radians
  let finalWave = -1; // seconds since a dictation ended, while its wave runs
  let phase = dictation.get().phase;
  let dpr = 1;
  let pitch = 5;

  function resize() {
    const w = box.clientWidth || innerWidth;
    const h = box.clientHeight || innerHeight;
    dpr = Math.max(0.75, Math.min(devicePixelRatio || 1, 2, Math.sqrt(PIXEL_BUDGET / Math.max(1, w * h))));
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    pitch = Math.min(7, Math.max(4, Math.round(w / 200)));
    gl.viewport(0, 0, canvas.width, canvas.height);
    wake();
  }

  function frame(now: number) {
    raf = 0;
    const dt = last ? Math.min((now - last) / 1000, 0.1) : 1 / 60;
    last = now;
    // what has just begun to move began now, not with the last frame, long ago at rest
    const step = moving ? dt : Math.min(dt, 1 / 60);
    const still = reduce.matches;
    const next = dictation.get().phase;
    if (phase !== 'idle' && next === 'idle' && !still) finalWave = 0;
    phase = next;

    const vw = box.clientWidth || innerWidth;
    const to = target(navigation.get().page, phase, { vw, vh: box.clientHeight || innerHeight, ...marks() }, shot);
    if (!shot || still) shot = { ...to };
    const settled = approach(shot, to, step);
    pointer.strength += ((now - pointer.at < POINTER_LINGER ? 1 : 0) - pointer.strength) * (1 - Math.exp(-step * 4));
    if (finalWave >= 0) finalWave = finalWave > 1.3 ? -1 : finalWave + step;
    moving = !settled || finalWave >= 0 || pointer.strength > 0.01;

    if (!still) {
      clock += dt;
      spin -= dt * 0.15 * shot.speed;
    }
    draw(shot);

    // A dictation goes into another app: once the wall has taken its look, it rests with the rest
    // of a window that is not in front.
    const wait = pace({
      moving,
      dictating: phase !== 'idle',
      inFront: document.visibilityState === 'visible' && document.hasFocus(),
      quiet: now - userAt,
      still,
    });
    if (wait === null) last = 0;
    else if (wait === 0) raf = requestAnimationFrame(frame);
    else timer = window.setTimeout(wake, wait - AHEAD_MS);
  }

  function draw(s: Shot) {
    const breath = 1 + 0.025 * Math.sin(clock * 2.6) * s.waves;
    gl.uniform2f(u.res, canvas.width, canvas.height);
    gl.uniform1f(u.dpr, dpr);
    gl.uniform1f(u.pitch, pitch);
    gl.uniform1f(u.t, clock);
    gl.uniform4f(u.ring, s.x, s.y, s.r * breath, s.a);
    // the ring turns slowly about an axis that wanders, so it reads as a thing in space
    gl.uniform4f(u.turn, 0.35 + 0.25 * Math.sin(clock * 0.11), 0.5 + 0.22 * Math.sin(clock * 0.17), spin, 0.2);
    gl.uniform4f(u.fx, s.waves, s.run, finalWave, s.dust);
    gl.uniform2f(u.look, s.wall, s.glyph);
    gl.uniform3f(u.box, s.gx, s.gy, s.gs);
    gl.uniform3f(u.mouse, pointer.x, pointer.y, pointer.strength);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  /** Draws with the display's next frame, and goes on from there. */
  function wake() {
    clearTimeout(timer);
    timer = 0;
    if (!raf && !gl.isContextLost()) raf = requestAnimationFrame(frame);
  }
  function stop() {
    cancelAnimationFrame(raf);
    clearTimeout(timer);
    raf = timer = last = 0;
  }
  const onUser = () => {
    userAt = performance.now();
    wake();
  };
  // a key or a click moves nothing: it only starts the wall again when it had stopped
  const onPress = () => {
    userAt = performance.now();
    if (!raf && !timer && !reduce.matches) wake();
  };
  const onPointer = (e: PointerEvent) => {
    pointer.x = e.clientX;
    pointer.y = e.clientY;
    pointer.at = performance.now();
    onUser();
  };
  const onLeave = () => {
    pointer.at = -Infinity;
    wake();
  };

  // The system took the graphics away, e.g. on sleep or a switch of graphics chips.
  const onLost = (e: Event) => {
    e.preventDefault(); // else they are not given back
    stop();
  };
  const onRestored = () => {
    u = prepare(gl);
    resize();
  };

  const observer = new ResizeObserver(resize);
  observer.observe(box);
  const unsubscribe = [dictation.subscribe(onUser), navigation.subscribe(onUser)];
  const listeners: [EventTarget, string, EventListener][] = [
    [window, 'pointermove', onPointer as EventListener],
    [document, 'pointerleave', onLeave],
    [window, 'pointerdown', onPress],
    [window, 'keydown', onPress],
    [window, 'focus', onUser],
    [window, 'blur', wake],
    [document, 'visibilitychange', wake],
    [document, 'scroll', onUser], // a page scrolls inside the window: its marks move
    [reduce, 'change', wake],
  ];
  for (const [where, type, fn] of listeners) where.addEventListener(type, fn, { passive: true, capture: true });
  canvas.addEventListener('webglcontextlost', onLost);
  canvas.addEventListener('webglcontextrestored', onRestored);
  resize();

  return () => {
    stop();
    observer.disconnect();
    unsubscribe.forEach((end) => end());
    for (const [where, type, fn] of listeners) where.removeEventListener(type, fn, { capture: true });
    canvas.removeEventListener('webglcontextlost', onLost);
    gl.getExtension('WEBGL_lose_context')?.loseContext();
    canvas.remove();
  };
}

/** Finds the `data-field` marks, again only when the ones found have left the page. */
function markFinder(): () => Pick<Marks, 'ring' | 'glyph'> {
  let ring: Element | null = null;
  let glyph: Element | null = null;
  return () => {
    if (!ring?.isConnected) ring = document.querySelector('[data-field="ring"]');
    if (!glyph?.isConnected) glyph = document.querySelector('[data-field="glyph"]');
    return { ring: ring?.getBoundingClientRect() ?? null, glyph: glyph?.getBoundingClientRect() ?? null };
  };
}

/** The program, its glyph, and where its values go. Again after the context was lost, which takes them. */
function prepare(gl: WebGL2RenderingContext) {
  const program = link(gl);
  const at = (name: string) => gl.getUniformLocation(program, name);
  gl.useProgram(program);
  gl.bindVertexArray(gl.createVertexArray());
  gl.uniform1i(at('uGlyph'), 0);
  uploadGlyph(gl);
  return {
    res: at('uRes'), dpr: at('uDpr'), pitch: at('uPitch'), t: at('uT'), ring: at('uRing'), turn: at('uTurn'),
    fx: at('uFx'), look: at('uLook'), box: at('uBox'), mouse: at('uMouse'),
  };
}

/** 道 in white on black, with mipmaps so its glow can be read from a blurred level. */
function uploadGlyph(gl: WebGL2RenderingContext) {
  const size = 256;
  const mask = document.createElement('canvas');
  mask.width = mask.height = size;
  const g = mask.getContext('2d')!;
  g.fillStyle = '#000';
  g.fillRect(0, 0, size, size);
  g.fillStyle = '#fff';
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  g.font = `600 ${Math.round(size * 0.84)}px "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", "Noto Sans CJK SC", "Source Han Sans SC", sans-serif`;
  g.fillText('道', size / 2, size * 0.53);
  gl.activeTexture(gl.TEXTURE0);
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, mask);
  gl.generateMipmap(gl.TEXTURE_2D);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
}

function link(gl: WebGL2RenderingContext): WebGLProgram {
  const program = gl.createProgram()!;
  for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
    const shader = gl.createShader(type)!;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader) ?? 'shader');
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program) ?? 'link');
  return program;
}
