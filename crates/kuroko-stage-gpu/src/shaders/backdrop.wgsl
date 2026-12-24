// The backdrop, and the way from one to the next. The transitions are those of
// `packages/kuroko-player-ui/src/stage/shaders.ts`; `rule` is only here.

struct Params {
  box: vec4f,
  // How each picture covers the box: scale and offset.
  from_fit: vec4f,
  to_fit: vec4f,
  mask_fit: vec4f,
  progress: f32,
  passage: u32,
  // The view's size in pixels, its middle, and the camera's cosine and sine.
  view: vec2f,
  pivot: vec2f,
  turn: vec2f,
}

@group(0) @binding(0) var<uniform> params: Params;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Quad {
  return boxed_turned(params.box, index, params.pivot, params.turn, params.view);
}

fn covering(picture: texture_2d<f32>, fit: vec4f, uv: vec2f) -> vec4f {
  return textureSampleBias(picture, smooth_sampler, uv * fit.xy + fit.zw, -0.5);
}

/// Out to one shade, and in from it.
fn through(shade: f32, before: vec4f, after: vec4f, p: f32) -> vec4f {
  let cover = vec4f(vec3f(shade), 1.0);
  if (p < 0.5) {
    return mix(before, cover, smoothstep(0.0, 0.45, p));
  }
  return mix(cover, after, smoothstep(0.55, 1.0, p));
}

@fragment
fn fragment(quad: Quad) -> @location(0) vec4f {
  let uv = quad.uv;
  let before = covering(first, params.from_fit, uv);
  let after = covering(second, params.to_fit, uv);
  let mask = covering(third, params.mask_fit, uv);
  let p = params.progress;
  switch params.passage {
    case 1u: { return through(0.0, before, after, p); }
    case 2u: { return through(1.0, before, after, p); }
    case 3u: {
      let soft = 0.12;
      let edge = 1.0 - p * (1.0 + soft);
      return mix(before, after, smoothstep(edge, edge + soft, uv.x));
    }
    case 4u: {
      let slats = 12.0;
      let across = fract(uv.x * slats);
      let delay = floor(uv.x * slats) / slats * 0.35;
      let open = clamp(p * 1.35 - delay, 0.0, 1.0);
      return mix(before, after, step(across, open));
    }
    case 5u: {
      // Black changes first. The edge is soft enough to hide the steps a
      // picture of 256 grays has.
      let soft = 0.14;
      let gray = dot(mask.rgb, vec3f(0.299, 0.587, 0.114));
      let there = clamp((p * (1.0 + soft) - gray) / soft, 0.0, 1.0);
      return mix(before, after, there * there * (3.0 - 2.0 * there));
    }
    default: { return mix(before, after, smoothstep(0.0, 1.0, p)); }
  }
}
