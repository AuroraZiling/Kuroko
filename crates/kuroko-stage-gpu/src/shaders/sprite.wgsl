// A character, as one picture: the layers were put together before, so that
// fading shows nothing of what is under the uppermost.

struct Params {
  box: vec4f,
  // Where each face is in the box: from the box's uv to the face's.
  from_fit: vec4f,
  to_fit: vec4f,
  // What each color is multiplied by, and how opaque it is.
  light: vec4f,
  // The point of the view it is turned about, and the cosine and sine.
  pivot: vec2f,
  turn: vec2f,
  // The view's size in pixels.
  view: vec2f,
  mix: f32,
  flip: f32,
}

@group(0) @binding(0) var<uniform> params: Params;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Quad {
  let uv = corner(index);
  let away = (params.box.xy + uv * params.box.zw - params.pivot) * params.view;
  let c = params.turn.x;
  let s = params.turn.y;
  let turned = vec2f(away.x * c - away.y * s, away.x * s + away.y * c);
  return Quad(on_view(params.pivot + turned / params.view), uv);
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
  return vec4f(color.rgb * params.light.rgb, color.a) * params.light.a;
}
