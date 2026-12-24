// What every program of the stage starts with. Colors are what the screen
// shows: sRGB values, with alpha multiplied in.

@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var first: texture_2d<f32>;
@group(0) @binding(3) var second: texture_2d<f32>;
@group(0) @binding(4) var third: texture_2d<f32>;

struct Quad {
  @builtin(position) at: vec4f,
  @location(0) uv: vec2f,
}

/// The corners of a strip of two triangles, from 0 to 1.
fn corner(vertex: u32) -> vec2f {
  return vec2f(f32(vertex & 1u), f32(vertex >> 1u));
}

/// A place in the view, from its upper left corner at 0 to its lower right at 1.
fn on_view(at: vec2f) -> vec4f {
  return vec4f(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0);
}

/// A box of the view: its corner and its size.
fn boxed(box: vec4f, vertex: u32) -> Quad {
  let uv = corner(vertex);
  return Quad(on_view(box.xy + uv * box.zw), uv);
}

/// The same box, turned about a point of the view. `turn` is the cosine and
/// the sine, and `view` the view's size in pixels.
fn boxed_turned(box: vec4f, vertex: u32, pivot: vec2f, turn: vec2f, view: vec2f) -> Quad {
  let uv = corner(vertex);
  let away = (box.xy + uv * box.zw - pivot) * view;
  let turned = vec2f(away.x * turn.x - away.y * turn.y, away.x * turn.y + away.y * turn.x);
  return Quad(on_view(pivot + turned / view), uv);
}

/// A picture, clear beyond its edges. The bias keeps small ones crisp.
fn within(picture: texture_2d<f32>, uv: vec2f) -> vec4f {
  let color = textureSampleBias(picture, smooth_sampler, uv, -0.5);
  let edge = clamp(min(uv, 1.0 - uv) / max(fwidth(uv), vec2f(1e-6)) + 0.5, vec2f(0.0), vec2f(1.0));
  return color * edge.x * edge.y;
}

/// A hash of two numbers, from 0 to 1.
fn chance(index: u32, salt: u32) -> f32 {
  var n = index * 747796405u + salt * 2891336453u + 1u;
  n = ((n >> ((n >> 28u) + 4u)) ^ n) * 277803737u;
  return f32(((n >> 22u) ^ n) & 0xffffffu) / 16777215.0;
}
