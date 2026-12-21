// The level meter: a small dot matrix in which the voice enters in the middle and flows out to
// both sides, so each column shows the level of a moment ago. Levels arrive about 30 times a
// second, already on a decibel scale; the meter follows the microphone's noise floor and shows
// only what rises above it, so silence stays still and every syllable shows. It draws when a level
// arrives and at no other time: more often would show nothing new, and between recordings there
// is nothing to do.

const DOT = 2; // css px, the side of one square dot
const PITCH = 3; // css px from one dot to the next
const HALF = 3; // dots above (and below) the centre row
const ROWS = HALF * 2 + 1;
const UNLIT = 'rgba(235, 236, 236, 0.1)';
const lit = (alpha: number) => `rgba(235, 236, 236, ${alpha.toFixed(2)})`;
/** Rising follows the voice at once; falling lingers a little, like a VU meter. Per level. */
const ATTACK = 0.84;
const RELEASE = 0.33;
/** How far above the noise floor counts as full: about 20 dB on the 60 dB scale. */
const SPAN = 0.33;
/** Above the floor by less than this is still silence: about 2.5 dB. */
const GATE = 0.04;
/** The floor follows a quieter room at once and a louder one slowly (per level, ~30 a second). */
const FLOOR_RISE = 0.0015;
/** A barely visible breath while silent, so the meter looks alive. */
const BREATH = 0.06;
/** The voice moves one column outwards this often, whatever the display's frame rate. */
const STEP_MS = 22;

export class Meter {
  private readonly ctx: CanvasRenderingContext2D;
  /** The unlit dots, drawn once per size and copied under the lit ones. */
  private readonly unlit = document.createElement('canvas');
  private cols = 0;
  private ratio = 1;
  private left = 0; // css px, centres the matrix in the canvas
  private top = 0;
  private history = new Float32Array(0); // eased level per frame; [0] is now, [d] d frames ago
  private envelope = 0;
  private floor = 1;
  private steppedAt = 0;
  private active = false;

  /** `onEnvelope` gets the eased level each frame, for effects around the meter. */
  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly onEnvelope: (level: number) => void = () => {},
  ) {
    this.ctx = canvas.getContext('2d', { alpha: true })!;
    // the pill may still be on its way from another width when a recording starts
    new ResizeObserver(() => this.fit()).observe(canvas);
  }

  start() {
    this.fit();
    this.history.fill(0);
    this.envelope = 0;
    this.floor = 1; // the first levels set it
    this.active = true;
    this.draw(0);
  }

  stop() {
    this.active = false;
    this.onEnvelope(0);
  }

  /** `level`: 0..1, linear in decibels from -60 dB to full scale. */
  push(level: number) {
    level = Math.min(1, Math.max(0, level));
    this.floor = Math.min(level, this.floor + FLOOR_RISE);
    if (this.active) this.draw(Math.min(1, Math.max(0, level - this.floor - GATE) / SPAN));
  }

  /** Sizes the backing store to the element (and the display's pixel ratio). */
  private fit() {
    const width = this.canvas.clientWidth;
    const height = this.canvas.clientHeight;
    const ratio = devicePixelRatio || 1;
    if (width === 0 || (this.cols && this.canvas.width === Math.round(width * ratio))) return;
    this.canvas.width = Math.round(width * ratio);
    this.canvas.height = Math.round(height * ratio);
    this.ratio = ratio;
    this.cols = Math.max(1, Math.floor((width - DOT) / PITCH) + 1);
    this.left = Math.round((width - ((this.cols - 1) * PITCH + DOT)) / 2);
    this.top = Math.round((height - ((ROWS - 1) * PITCH + DOT)) / 2);
    this.history = new Float32Array(Math.ceil(this.cols / 2) + 1);
    this.drawUnlit(ratio);
  }

  private drawUnlit(ratio: number) {
    this.unlit.width = this.canvas.width;
    this.unlit.height = this.canvas.height;
    const ctx = this.unlit.getContext('2d')!;
    ctx.scale(ratio, ratio);
    ctx.fillStyle = UNLIT;
    for (let c = 0; c < this.cols; c++) {
      for (let r = 0; r < ROWS; r++) ctx.fillRect(this.left + c * PITCH, this.top + r * PITCH, DOT, DOT);
    }
  }

  /** `target`: how loud it is now, 0..1 above the noise. */
  private draw(target: number) {
    // the window may not have had a size yet when the recording started
    if (this.cols === 0) this.fit();
    if (this.cols === 0) return;
    const now = performance.now();
    this.envelope += (target - this.envelope) * (target > this.envelope ? ATTACK : RELEASE);
    this.onEnvelope(this.envelope);
    const { ctx, cols, left, top, history } = this;
    // as many columns outwards as the time since the last frame is worth
    const steps = Math.min(history.length - 1, Math.floor((now - this.steppedAt) / STEP_MS));
    if (steps > 0) {
      this.steppedAt = steps === history.length - 1 ? now : this.steppedAt + steps * STEP_MS;
      const before = history[0];
      history.copyWithin(steps, 0);
      for (let i = 1; i < steps; i++) history[i] = this.envelope + ((before - this.envelope) * i) / steps;
    }
    history[0] = this.envelope;

    const mid = (cols - 1) / 2;
    const breathing = BREATH * (0.5 + 0.5 * Math.sin(now / 450));
    const { width, height } = this.canvas;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, width, height);
    ctx.drawImage(this.unlit, 0, 0);
    ctx.setTransform(this.ratio, 0, 0, this.ratio, 0, 0);
    for (let c = 0; c < cols; c++) {
      const away = Math.abs(c - mid);
      const taper = 1 - 0.45 * (away / mid); // older and quieter towards the ends
      const level = Math.max(history[Math.round(away)], breathing) * taper;
      const reach = Math.min(1, level) * HALF;
      const full = Math.floor(reach);
      const fading = reach - full; // the next row out fades in with the level
      const alpha = 0.5 + 0.5 * taper;
      const x = left + c * PITCH;
      ctx.fillStyle = lit(alpha);
      for (let r = HALF - full; r <= HALF + full; r++) ctx.fillRect(x, top + r * PITCH, DOT, DOT);
      if (full < HALF && fading > 0.05) {
        ctx.fillStyle = lit(alpha * fading);
        ctx.fillRect(x, top + (HALF - full - 1) * PITCH, DOT, DOT);
        ctx.fillRect(x, top + (HALF + full + 1) * PITCH, DOT, DOT);
      }
    }
  }
}
