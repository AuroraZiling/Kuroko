// One color over everything.

struct Params {
  color: vec4f,
}

@group(0) @binding(0) var<uniform> params: Params;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Quad {
  return boxed(vec4f(0.0, 0.0, 1.0, 1.0), index);
}

@fragment
fn fragment(quad: Quad) -> @location(0) vec4f {
  return params.color;
}
