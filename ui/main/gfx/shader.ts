// The wall of dots, drawn in one pass (WebGL2). Every dot takes one value from the forms at its
// centre, so the forms come out in dots, as on the Antinomy Labs site.
//
// The forms: an ensō (a brush-stroke circle) that turns in space, the 道 glyph from a mask, and the
// effects of a dictation: waves while recording, a light that runs round the ring while working,
// one wave when the text goes in.

export const VERTEX = `#version 300 es
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
`;

export const FRAGMENT = `#version 300 es
precision highp float;
uniform vec2 uRes;      // device px
uniform float uDpr;
uniform float uPitch;   // css px between dots
uniform float uT;       // seconds of motion
uniform vec4 uRing;     // centre x, y, radius (css px), brightness
uniform vec4 uTurn;     // tilt axis angle, tilt, where the stroke starts, stroke width (share of radius)
uniform vec4 uFx;       // waves, running light, final wave age (s, < 0: none), dust
uniform vec2 uLook;     // resting dots, glyph (0: the ensō, 1: 道)
uniform vec3 uBox;      // glyph box: x, y, size (css px)
uniform vec3 uMouse;    // css px, strength
uniform sampler2D uGlyph;
out vec4 o;

const float TAU = 6.2831853;

float hash(vec2 q) {
  vec3 p3 = fract(vec3(q.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}
float noise(float x, float seed) {
  float i = floor(x), f = fract(x);
  f = f * f * (3.0 - 2.0 * f);
  return mix(hash(vec2(i, seed)), hash(vec2(i + 1.0, seed)), f);
}

// A point in the plane of the ring: distance from the centre and angle, after undoing the tilt.
vec2 ringSpace(vec2 q) {
  vec2 d = q - uRing.xy;
  float c = cos(uTurn.x), s = sin(uTurn.x);
  vec2 e = vec2(c * d.x + s * d.y, -s * d.x + c * d.y);
  e.y /= max(cos(uTurn.y), 0.18);
  return vec2(length(e), atan(e.y, e.x));
}

// The ensō: x is how much ink is here, y a smooth version of it for the glow.
vec2 enso(vec2 rs) {
  float th = rs.y;
  float R = uRing.z * (1.0 + 0.022 * sin(3.0 * th + 1.7) + 0.012 * sin(5.0 * th + 0.4));
  // 0 where the brush lands, 1 where it lifts; past 1 is the gap
  float along = fract((th - uTurn.z) / TAU) / 0.925;
  float w = uRing.z * uTurn.w * mix(1.15, 0.3, pow(min(along, 1.0), 1.3)) * (0.55 + 0.45 * smoothstep(0.0, 0.025, along));
  // the stroke grows outward more than inward, so its inner edge stays round
  float v = (rs.x - R - 0.4 * w) / max(w, 0.5);
  float ink = (1.0 - smoothstep(0.7, 1.0, abs(v))) * step(along, 1.0);
  // towards the end the brush runs dry and the bristles leave streaks
  float bristle = floor((v * 0.5 + 0.5) * 7.0);
  ink *= step(smoothstep(0.5, 1.0, along) * 0.62, noise(along * 15.0, bristle * 7.13));
  // the near half of the ring is lit, the far half in shadow
  float shade = mix(0.5, 1.0, 0.5 + 0.5 * sin(th));
  float glow = exp(-pow((rs.x - R - 0.4 * w) / (w * 2.4 + 4.0), 2.0)) * (1.0 - smoothstep(1.0, 1.06, along));
  // the running light while the text is being made
  float head = fract(uT * 0.42);
  float dh = abs(fract((th - uTurn.z) / TAU) - head);
  dh = min(dh, 1.0 - dh);
  float run = exp(-pow(dh * 15.0, 2.0)) * exp(-v * v * 0.35) * uFx.y;
  return vec2(ink * shade + run, glow * shade + run * 0.6) * uRing.w;
}

// Waves in the plane of the ring: three going out while recording, one when the text goes in.
float waves(vec2 rs) {
  float sum = 0.0;
  for (int i = 0; i < 3; i++) {
    float k = fract(uT * 0.55 + float(i) / 3.0);
    float rad = uRing.z * (1.12 + k * 1.5);
    sum += exp(-pow((rs.x - rad) / (2.5 + 4.0 * k), 2.0)) * pow(1.0 - k, 1.6);
  }
  sum *= uFx.x * 0.6;
  if (uFx.z >= 0.0) {
    float k = uFx.z / 1.3;
    float rad = uRing.z * (1.0 + k * 2.6);
    sum += exp(-pow((rs.x - rad) / (4.0 + 7.0 * k), 2.0)) * pow(max(1.0 - k, 0.0), 2.0) * 0.9;
  }
  return sum * max(uRing.w, 0.4);
}

void main() {
  vec2 p = vec2(gl_FragCoord.x, uRes.y - gl_FragCoord.y) / uDpr;
  vec2 cell = floor(p / uPitch);
  vec2 c = (cell + 0.5) * uPitch;
  float d = length(p - c);
  float h = hash(cell);

  // the value of this dot, from the forms at its centre
  vec2 rs = ringSpace(c);
  vec2 ring = enso(rs);
  float wave = waves(rs);
  vec2 gq = (c - uBox.xy) / max(uBox.z, 1.0);
  float inBox = step(0.0, gq.x) * step(gq.x, 1.0) * step(0.0, gq.y) * step(gq.y, 1.0);
  float glyph = smoothstep(0.3, 0.7, texture(uGlyph, gq).r) * inBox * (0.8 + 0.2 * sin(uT * 1.1 + h * 40.0));
  // between the two forms each dot changes on its own, at a moment of its own
  float swap = hash(cell + 7.7);
  float v = (swap >= uLook.y ? ring.x + wave : wave) + (swap < uLook.y ? glyph : 0.0);
  // dust: a few dots that come and go, more of them near the ring
  float tw = pow(0.5 + 0.5 * sin(uT * (0.5 + 2.0 * fract(h * 91.0)) + h * 300.0), 6.0);
  v += step(h, uFx.w * 0.016) * tw * 0.34;
  v += step(h, 0.14) * ring.y * (1.0 - uLook.y) * tw * 0.35;
  // the pointer lights the wall around it
  vec2 md = c - uMouse.xy;
  float near = exp(-dot(md, md) / 12000.0) * uMouse.z;
  v += near * 0.24 * step(hash(cell + 3.1), 0.32);
  v = clamp(v, 0.0, 1.0);

  // the ground, the resting dots, the glow, as on the site
  vec2 gp = (p - uBox.xy) / max(uBox.z, 1.0);
  float glyphGlow = textureLod(uGlyph, gp, 3.5).r * uLook.y;
  float glow = ring.y * (1.0 - uLook.y) * 0.55 + wave * 0.5 + glyphGlow * 0.45;
  vec3 col = vec3(0.030, 0.033, 0.037);
  float idle = 1.0 - smoothstep(0.35, 0.35 + 1.2 / uDpr, d);
  col += vec3(idle * (0.032 * uLook.x + glow * 0.10 + near * 0.05));
  vec2 vu = p / (uRes / uDpr) - 0.5;
  col *= 1.0 - 0.35 * dot(vu, vu);
  col += vec3(0.92, 0.95, 1.0) * glow * 0.055;

  float aa = 0.6 / uDpr;
  float rad = uPitch * (0.20 + 0.24 * sqrt(v));
  float disc = 1.0 - smoothstep(rad - aa, rad + aa, d);
  col += vec3(0.925, 0.93, 0.935) * disc * v * step(0.02, v);
  o = vec4(col, 1.0);
}
`;
