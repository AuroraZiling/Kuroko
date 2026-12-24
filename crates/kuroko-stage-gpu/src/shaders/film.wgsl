// The screen effects over the whole picture, those of
// `packages/kuroko-player-ui/src/stage/shaders.ts`. What bends the picture
// comes before the weather, what colors it after.

struct Params {
  sepia: f32,
  blur: f32,
  vignette: f32,
  flash: f32,
  glitch: f32,
  time: f32,
  size: vec2f,
  // 1 where the picture is one character and not the stage.
  alone: f32,
}

@group(0) @binding(0) var<uniform> params: Params;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Quad {
  return boxed(vec4f(0.0, 0.0, 1.0, 1.0), index);
}

fn content(uv: vec2f) -> vec4f {
  return textureSampleLevel(first, smooth_sampler, clamp(uv, vec2f(0.0), vec2f(1.0)), 0.0);
}

fn blurred(uv: vec2f) -> vec4f {
  if (params.blur < 0.004) {
    return content(uv);
  }
  let radius = params.blur * 0.022 * params.size.y / params.size;
  var sum = content(uv);
  var weight = 1.0;
  for (var i = 1; i <= 24; i++) {
    let t = f32(i);
    let reach = sqrt(t / 24.0);
    let angle = t * 2.399963;
    let w = 1.0 - reach * 0.6;
    sum += content(uv + vec2f(cos(angle), sin(angle)) * reach * radius) * w;
    weight += w;
  }
  return sum / weight;
}

fn noise(cell: vec2f) -> f32 {
  var h = bitcast<vec2u>(vec2i(floor(cell)));
  h = h * vec2u(1597334677u, 3812015801u);
  var n = (h.x ^ h.y) * 1597334677u;
  n = n ^ (n >> 15u);
  return f32(n & 0xffffu) / 65535.0;
}

@fragment
fn bend(quad: Quad) -> @location(0) vec4f {
  let uv = quad.uv;
  let g = params.glitch;
  if (g < 0.004) {
    return blurred(uv);
  }
  let beat = floor(params.time * 11.0);
  let band = floor(uv.y * 26.0);
  let hit = step(1.0 - g * 0.42, noise(vec2f(band, beat)));
  let shift = (noise(vec2f(band + 71.0, beat)) - 0.5) * 0.11 * g * hit;
  let split = (0.0025 + 0.007 * hit) * g;
  let at = vec2f(uv.x + shift, uv.y);
  let base = blurred(at);
  let red = content(at + vec2f(split, 0.0));
  let blue = content(at - vec2f(split, 0.0));
  let scan = 1.0 - 0.07 * g * step(0.5, fract(uv.y * params.size.y * 0.25));
  return vec4f(vec3f(red.r, base.g, blue.b) * scan, max(base.a, max(red.a, blue.a)));
}

@fragment
fn grade(quad: Quad) -> @location(0) vec4f {
  let color = content(quad.uv);
  var rgb = color.rgb;
  let tone = vec3f(
    dot(rgb, vec3f(0.393, 0.769, 0.189)),
    dot(rgb, vec3f(0.349, 0.686, 0.168)),
    dot(rgb, vec3f(0.272, 0.534, 0.131)),
  );
  rgb = mix(rgb, min(tone, vec3f(color.a)), params.sepia);
  // Where a video plays beneath, dark is what covers it.
  let away = length((quad.uv - 0.5) * vec2f(1.15, 1.0)) * 1.42;
  let dark = params.vignette * 0.92 * smoothstep(0.42, 1.08, away);
  rgb *= 1.0 - dark;
  let there = mix(1.0, color.a, params.alone);
  let alpha = mix(mix(color.a, 1.0, dark), there, params.flash);
  return vec4f(mix(rgb, vec3f(there), params.flash), alpha);
}
