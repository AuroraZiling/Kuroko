// The WGSL library: transitions between two backdrops, and screen effects
// over the whole stage. A program draws every frame only if it reads
// `nsh.time`, so the effect that moves has a program of its own.
//
// These are for where the graphics card does not draw the stage itself:
// `crates/kuroko-stage-gpu/src/shaders` has the same looks.

const DISSOLVE = /* wgsl */ `
fn shade(uv: vec2f) -> vec4f {
  return mix(sample_from(uv), sample_to(uv), smoothstep(0.0, 1.0, nsh.progress));
}`;

/** Transitions by the name scripts use. `none` has no program. */
export const TRANSITIONS: Readonly<Record<string, string>> = {
  dissolve: DISSOLVE,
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

/**
 * The way to the next backdrop that a gray picture leads, dark first. A transition reads two pictures and no third, so
 * the next one comes over the last as an effect whose box is twice as wide: the picture on the left, the mask on the
 * right, where nothing is drawn.
 */
export const RULE = /* wgsl */ `
fn shade(uv: vec2f) -> vec4f {
  if (uv.x > 0.5) {
    return vec4f(0.0);
  }
  let soft = 0.14;
  let mask = sample_content(vec2f(min(uv.x + 0.5, 0.9995), uv.y));
  let gray = dot(mask.rgb, vec3f(0.299, 0.587, 0.114));
  let there = clamp((nsh.progress * (1.0 + soft) - gray) / soft, 0.0, 1.0);
  let next = sample_content(vec2f(min(uv.x, 0.4995), uv.y));
  return vec4f(next.rgb, next.a * there * there * (3.0 - 2.0 * there));
}`;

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

/** The effects of `@fx` that change what is there, each a uniform from 0 to 1. */
export const EFFECTS = ["sepia", "blur", "vignette", "flash", "glitch"] as const;
export type EffectName = (typeof EFFECTS)[number];

const COMMON = /* wgsl */ `
struct Uniforms {
  // What the colors are multiplied by.
  tint: vec4f,
  sepia: f32, blur: f32, vignette: f32, flash: f32, glitch: f32,
  // 1 where it is one character and not the stage.
  alone: f32,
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
  var rgb = color.rgb * uniforms.tint.rgb;
  let tone = vec3f(
    dot(rgb, vec3f(0.393, 0.769, 0.189)),
    dot(rgb, vec3f(0.349, 0.686, 0.168)),
    dot(rgb, vec3f(0.272, 0.534, 0.131)),
  );
  rgb = mix(rgb, min(tone, vec3f(1.0)), uniforms.sepia);
  let away = length((uv - 0.5) * vec2f(1.15, 1.0)) * 1.42;
  rgb *= 1.0 - uniforms.vignette * 0.92 * smoothstep(0.42, 1.08, away);
  rgb = mix(rgb, vec3f(1.0), uniforms.flash);
  return vec4f(rgb, max(color.a, uniforms.flash * (1.0 - uniforms.alone)));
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

fn shade(uv: vec2f) -> vec4f {
  return graded(torn(uv), uv);
}`;
