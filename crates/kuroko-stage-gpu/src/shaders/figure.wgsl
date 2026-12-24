// The meshes of a model, drawn into a picture of their own. Colors have alpha
// multiplied in, as everywhere on the stage.

struct Params {
  // From the model's measure to the picture: a factor and a way.
  scale: vec2f,
  offset: vec2f,
  // What each color is multiplied by, and how opaque it is.
  tint: vec4f,
  // A light over it. Then where a picture is there at all in a mask; below 0
  // it is there as much as it is opaque.
  screen: vec4f,
  // Whether a mask shows only a part of it, and whether it has a picture.
  masked: f32,
  pictured: f32,
  rest: vec2f,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var picture: texture_2d<f32>;
@group(0) @binding(3) var mask: texture_2d<f32>;

struct Corner {
  @builtin(position) at: vec4f,
  @location(0) uv: vec2f,
}

@vertex
fn mesh_corner(@location(0) at: vec2f, @location(1) uv: vec2f) -> Corner {
  return Corner(vec4f(at * params.scale + params.offset, 0.0, 1.0), uv);
}

/// The corners of a strip that covers everything.
@vertex
fn group_corner(@builtin(vertex_index) index: u32) -> Corner {
  let uv = vec2f(f32(index & 1u), f32(index >> 1u));
  return Corner(vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}

fn painted(seen: vec4f, at: vec4f) -> vec4f {
  let tinted = seen.rgb * params.tint.rgb;
  let lit = tinted + params.screen.rgb * seen.a - tinted * params.screen.rgb;
  let shown = mix(1.0, textureLoad(mask, vec2i(at.xy), 0).r, params.masked);
  return vec4f(lit, seen.a) * params.tint.a * shown;
}

@fragment
fn mesh(corner: Corner) -> @location(0) vec4f {
  return painted(textureSampleBias(picture, smooth_sampler, corner.uv, -0.5), corner.at);
}

@fragment
fn group(corner: Corner) -> @location(0) vec4f {
  return painted(textureLoad(picture, vec2i(corner.at.xy), 0), corner.at);
}

/// How much of a mask is here.
@fragment
fn shape(corner: Corner) -> @location(0) vec4f {
  let alpha = textureSample(picture, smooth_sampler, corner.uv).a;
  let edge = max(fwidth(alpha), 1e-3);
  let cut = clamp((alpha - params.screen.a) / edge + 0.5, 0.0, 1.0);
  let there = select(cut, alpha, params.screen.a < 0.0);
  return vec4f(mix(1.0, there, params.pictured));
}
