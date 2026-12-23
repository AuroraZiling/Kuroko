// A character, as one picture: the layers were put together before, so that
// fading shows nothing of what is under the uppermost.

struct Params {
  box: vec4f,
  // Where each face is in the box: from the box's uv to the face's.
  from_fit: vec4f,
  to_fit: vec4f,
  mix: f32,
  opacity: f32,
  light: f32,
  flip: f32,
}

@group(0) @binding(0) var<uniform> params: Params;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Quad {
  return boxed(params.box, index);
}

fn face(picture: texture_2d<f32>, fit: vec4f, uv: vec2f) -> vec4f {
  let at = uv * fit.xy + fit.zw;
  return within(picture, vec2f(mix(at.x, 1.0 - at.x, params.flip), at.y));
}

@fragment
fn fragment(quad: Quad) -> @location(0) vec4f {
  let before = face(first, params.from_fit, quad.uv);
  let after = face(second, params.to_fit, quad.uv);
  let color = mix(before, after, params.mix);
  return vec4f(color.rgb * params.light, color.a) * params.opacity;
}
