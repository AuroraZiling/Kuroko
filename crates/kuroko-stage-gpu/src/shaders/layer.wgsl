// One picture into a box: a layer of a character, or a picture into one half
// its size.

struct Params {
  box: vec4f,
}

@group(0) @binding(0) var<uniform> params: Params;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Quad {
  return boxed(params.box, index);
}

@fragment
fn fragment(quad: Quad) -> @location(0) vec4f {
  return textureSample(first, smooth_sampler, quad.uv);
}
