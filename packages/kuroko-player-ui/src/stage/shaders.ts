// The WGSL library: transitions between two backdrops, and screen effects
// over the whole stage. A program draws every frame only if it reads
// `nsh.time`, so the effects that move have a program of their own.
//
// These are for where the graphics card does not draw the stage itself:
// `crates/kuroko-stage-gpu/src/shaders` has the same looks, and there weather
// has depth and transitions can follow a mask.

const DISSOLVE = /* wgsl */ `
fn shade(uv: vec2f) -> vec4f {
  return mix(sample_from(uv), sample_to(uv), smoothstep(0.0, 1.0, nsh.progress));
}`;

/** Transitions by the name scripts use. `none` has no program. */
export const TRANSITIONS: Readonly<Record<string, string>> = {
  dissolve: DISSOLVE,
  // A program here has two pictures and no third for the mask.
  rule: DISSOLVE,
  fade_black: through("0.0"),
  fade_white: through("1.0"),
  wipe_left: /* wgsl */ `
fn shade(uv: vec2f) -> vec4f {
  let soft = 0.12;
  let edge = 1.0 - nsh.progress * (1.0 + soft);
  return mix(sample_from(uv), sample_to(uv), smoothstep(edge, edge + soft, uv.x));
}`,
  blinds: /* wgsl */ `
fn shade(uv: vec2f) -> vec4f {
  let slats = 12.0;
  let across = fract(uv.x * slats);
  let delay = floor(uv.x * slats) / slats * 0.35;
  let open = clamp((nsh.progress * 1.35 - delay), 0.0, 1.0);
  return mix(sample_from(uv), sample_to(uv), step(across, open));
}`,
};

/** Out to one shade, and in from it. */
function through(shade: string): string {
  return /* wgsl */ `
fn shade(uv: vec2f) -> vec4f {
  let cover = vec4f(vec3f(${shade}), 1.0);
  let p = nsh.progress;
  if (p < 0.5) {
    return mix(sample_from(uv), cover, smoothstep(0.0, 0.45, p));
  }
  return mix(cover, sample_to(uv), smoothstep(0.55, 1.0, p));
}`;
}

/** The effects of `@fx`, each a uniform from 0 to 1. */
export const EFFECTS = ["sepia", "blur", "vignette", "flash", "glitch", "rain", "snow", "sakura", "dust"] as const;
export type EffectName = (typeof EFFECTS)[number];

/** Whether an effect moves by itself. */
export const LIVE: ReadonlySet<EffectName> = new Set(["glitch", "rain", "snow", "sakura", "dust"]);

const COMMON = /* wgsl */ `
struct Uniforms {
  sepia: f32, blur: f32, vignette: f32, flash: f32, glitch: f32, rain: f32, snow: f32, sakura: f32, dust: f32,
}

fn blurred(uv: vec2f) -> vec4f {
  let radius = uniforms.blur * 0.022 * nsh.size.y / nsh.size;
  if (uniforms.blur < 0.004) {
    return sample_content(uv);
  }
  var sum = sample_content(uv);
  var weight = 1.0;
  for (var i = 1; i <= 24; i++) {
    let t = f32(i);
    let reach = sqrt(t / 24.0);
    let angle = t * 2.399963;
    let w = 1.0 - reach * 0.6;
    let at = clamp(uv + vec2f(cos(angle), sin(angle)) * reach * radius, vec2f(0.0), vec2f(1.0));
    sum += sample_content(at) * w;
    weight += w;
  }
  return sum / weight;
}

fn graded(color: vec4f, uv: vec2f) -> vec4f {
  var rgb = color.rgb;
  let tone = vec3f(
    dot(rgb, vec3f(0.393, 0.769, 0.189)),
    dot(rgb, vec3f(0.349, 0.686, 0.168)),
    dot(rgb, vec3f(0.272, 0.534, 0.131)),
  );
  rgb = mix(rgb, min(tone, vec3f(1.0)), uniforms.sepia);
  let away = length((uv - 0.5) * vec2f(1.15, 1.0)) * 1.42;
  rgb *= 1.0 - uniforms.vignette * 0.92 * smoothstep(0.42, 1.08, away);
  rgb = mix(rgb, vec3f(1.0), uniforms.flash);
  return vec4f(rgb, max(color.a, uniforms.flash));
}
`;

/** Every effect that stands still. */
export const STILL_EFFECTS = /* wgsl */ `${COMMON}
fn shade(uv: vec2f) -> vec4f {
  return graded(blurred(uv), uv);
}`;

/** Every effect. */
export const LIVE_EFFECTS = /* wgsl */ `${COMMON}
fn noise(cell: vec2f) -> f32 {
  var h = bitcast<vec2u>(vec2i(floor(cell)));
  h = h * vec2u(1597334677u, 3812015801u);
  var n = (h.x ^ h.y) * 1597334677u;
  n = n ^ (n >> 15u);
  return f32(n & 0xffffu) / 65535.0;
}

fn torn(uv: vec2f) -> vec4f {
  let g = uniforms.glitch;
  if (g < 0.004) {
    return blurred(uv);
  }
  let beat = floor(nsh.time * 11.0);
  let band = floor(uv.y * 26.0);
  let hit = step(1.0 - g * 0.42, noise(vec2f(band, beat)));
  let shift = (noise(vec2f(band + 71.0, beat)) - 0.5) * 0.11 * g * hit;
  let split = (0.0025 + 0.007 * hit) * g;
  let at = vec2f(uv.x + shift, uv.y);
  let base = blurred(clamp(at, vec2f(0.0), vec2f(1.0)));
  let red = sample_content(clamp(at + vec2f(split, 0.0), vec2f(0.0), vec2f(1.0))).r;
  let blue = sample_content(clamp(at - vec2f(split, 0.0), vec2f(0.0), vec2f(1.0))).b;
  let scan = 1.0 - 0.07 * g * step(0.5, fract(uv.y * nsh.size.y * 0.25));
  return vec4f(vec3f(red, base.g, blue) * scan, base.a);
}

fn drops(uv: vec2f, columns: f32, speed: f32) -> f32 {
  let aspect = nsh.size.x / nsh.size.y;
  let x = (uv.x * aspect + uv.y * 0.1) * columns;
  let lane = floor(x);
  let start = noise(vec2f(lane, 7.0));
  let pace = speed * (0.8 + 0.4 * noise(vec2f(lane, 19.0)));
  let y = uv.y * 1.6 - nsh.time * pace + start * 9.0;
  let falls = step(0.45, noise(vec2f(lane, floor(y))));
  let along = fract(y);
  let across = abs(fract(x) - 0.5);
  return falls * smoothstep(0.42, 0.98, along) * step(along, 0.985) * smoothstep(0.12, 0.0, across);
}

/// One sheet of things that float: each cell of a drifting grid holds at most
/// one, somewhere in its middle. Where the nearest is, and two numbers of its
/// own; without one it is far away.
fn afloat(uv: vec2f, cells: f32, drift: vec2f, share: f32, salt: f32) -> vec4f {
  let at = (uv * vec2f(nsh.size.x / nsh.size.y, 1.0) - drift * nsh.time) * cells + salt;
  let cell = floor(at);
  let own = vec2f(noise(cell + 13.0), noise(cell + 57.0));
  if (noise(cell + salt) > share) {
    return vec4f(9.0, 9.0, own);
  }
  let sway = vec2f(sin(nsh.time * (0.5 + own.x) + own.y * 6.2832) * 0.12, 0.0);
  return vec4f(fract(at) - 0.5 - (own - 0.5) * 0.5 - sway, own);
}

fn disc(piece: vec4f, radius: f32, soft: f32) -> f32 {
  return 1.0 - smoothstep(radius * (1.0 - soft), radius, length(piece.xy));
}

fn petal(piece: vec4f, size: f32) -> f32 {
  let turn = nsh.time * (piece.z - 0.5) * 1.8 + piece.w * 6.2832;
  let c = cos(turn);
  let s = sin(turn);
  let flat = mix(0.3, 1.0, abs(cos(nsh.time * (0.8 + piece.w) + piece.z * 6.2832)));
  let at = vec2f(piece.x * c - piece.y * s, piece.x * s + piece.y * c) / size;
  return 1.0 - smoothstep(0.8, 1.0, length(vec2f(at.x / (flat * (0.62 + 0.2 * at.y)), at.y)));
}

fn weathered(color: vec4f, uv: vec2f) -> vec4f {
  var rgb = color.rgb;
  if (uniforms.snow > 0.004) {
    let share = uniforms.snow * 0.6;
    let flakes = disc(afloat(uv, 26.0, vec2f(-0.01, 0.06), share, 3.0), 0.09, 0.4) * 0.6
      + disc(afloat(uv, 13.0, vec2f(-0.015, 0.09), share, 11.0), 0.085, 0.5) * 0.9
      + disc(afloat(uv, 6.0, vec2f(-0.02, 0.14), share * 0.7, 23.0), 0.075, 0.9) * 0.7;
    rgb = mix(rgb, vec3f(0.96, 0.98, 1.0), min(flakes, 1.0));
  }
  if (uniforms.sakura > 0.004) {
    let share = uniforms.sakura * 0.34;
    let far = petal(afloat(uv, 11.0, vec2f(-0.05, 0.07), share, 5.0), 0.14);
    let near = petal(afloat(uv, 5.0, vec2f(-0.08, 0.1), share, 17.0), 0.1);
    rgb = mix(rgb, vec3f(0.98, 0.80, 0.87), far * 0.8);
    rgb = mix(rgb, vec3f(1.0, 0.87, 0.92), near * 0.92);
  }
  if (uniforms.dust > 0.004) {
    let share = uniforms.dust * 0.5;
    let motes = disc(afloat(uv, 14.0, vec2f(0.006, -0.008), share, 7.0), 0.07, 1.0) * 0.5
      + disc(afloat(uv, 6.0, vec2f(0.01, -0.012), share, 29.0), 0.06, 1.0) * 0.45;
    rgb = mix(rgb, vec3f(1.0, 0.92, 0.76), min(motes, 1.0));
  }
  return vec4f(rgb, color.a);
}

fn shade(uv: vec2f) -> vec4f {
  var color = torn(uv);
  if (uniforms.rain > 0.004) {
    let wet = drops(uv, 62.0, 2.7) * 0.34 + drops(uv + vec2f(0.37, 0.0), 108.0, 2.1) * 0.2;
    color = vec4f(mix(color.rgb * (1.0 - 0.14 * uniforms.rain), vec3f(0.82, 0.88, 0.96), wet * uniforms.rain), color.a);
  }
  return graded(weathered(color, uv), uv);
}`;
