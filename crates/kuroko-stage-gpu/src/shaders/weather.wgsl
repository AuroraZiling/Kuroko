// What falls and floats over the stage. Every piece is an instance whose place
// follows from its number and the time, so nothing is kept between pictures.
//
// The pieces hang before and behind the stage's plane: the camera passes the
// near ones faster than the far ones. Lengths are in heights of the stage.

struct Params {
  // Zoom, pan, and the stage's shape.
  zoom: f32,
  pan: vec2f,
  aspect: f32,
  // The stage's size in the view, and where a shake throws it.
  stage: vec2f,
  shake: vec2f,
  time: f32,
  // How many pieces there are; the last one is only partly there.
  pieces: f32,
}

@group(0) @binding(0) var<uniform> params: Params;

struct Piece {
  @builtin(position) at: vec4f,
  /// From -1 to 1 over the piece.
  @location(0) local: vec2f,
  @location(1) tint: vec4f,
  /// How far out of focus it is, and one number of its own.
  @location(2) kind: vec2f,
}

/// How much larger things are at `depth` than on the stage's plane at rest.
fn nearness(depth: f32) -> f32 {
  return 1.0 / (1.0 / params.zoom - depth);
}

/// The middle of a piece in the view, from the stage's middle. The field has
/// no end: what leaves on one side comes back on the other.
fn afloat(start: vec2f, drift: vec2f, depth: f32) -> vec2f {
  let pan = params.pan * vec2f(params.aspect, 1.0);
  let room = (max(1.0, 1.0 / params.zoom) - depth) * 1.2 * vec2f(params.aspect, 1.0) / params.stage;
  let at = (start * room + drift - pan) / room;
  return (fract(at + 0.5) - 0.5) * room * nearness(depth);
}

/// From heights of the stage around its middle to the view.
fn seen(at: vec2f) -> vec4f {
  return on_view(0.5 + at / vec2f(params.aspect, 1.0) * params.stage + params.shake);
}

fn there(index: u32) -> f32 {
  return clamp(params.pieces - f32(index), 0.0, 1.0);
}

fn around(vertex: u32) -> vec2f {
  return corner(vertex) * 2.0 - 1.0;
}

fn start(index: u32) -> vec2f {
  return vec2f(chance(index, 1u), chance(index, 2u));
}

fn turned(at: vec2f, angle: f32) -> vec2f {
  let c = cos(angle);
  let s = sin(angle);
  return vec2f(at.x * c - at.y * s, at.x * s + at.y * c);
}

// Rain

@vertex
fn rain(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Piece {
  let depth = mix(-1.1, 0.35, chance(index, 3u));
  let way = normalize(vec2f(-0.1, 1.0));
  let speed = mix(2.0, 2.7, chance(index, 4u));
  let middle = afloat(start(index), way * speed * params.time, depth);
  let near = nearness(depth);
  let size = vec2f(0.0011, mix(0.035, 0.06, chance(index, 5u))) * near;
  let local = around(vertex);
  let across = vec2f(way.y, -way.x);
  let at = middle + across * local.x * size.x + way * local.y * size.y;
  let strength = mix(0.22, 0.6, clamp((depth + 1.1) / 1.45, 0.0, 1.0));
  return Piece(seen(at), local, vec4f(0.82, 0.88, 0.96, strength * there(index)), vec2f(0.0));
}

@fragment
fn rain_color(piece: Piece) -> @location(0) vec4f {
  let along = piece.local.y * 0.5 + 0.5;
  let alpha = smoothstep(0.0, 0.85, along) * smoothstep(1.0, 0.94, along) * (1.0 - piece.local.x * piece.local.x);
  return vec4f(piece.tint.rgb, 1.0) * piece.tint.a * alpha;
}

// Snow

@vertex
fn snow(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Piece {
  let depth = mix(-1.0, 0.5, pow(chance(index, 3u), 1.4));
  let phase = chance(index, 6u) * 6.2832;
  let speed = mix(0.055, 0.12, chance(index, 4u));
  let sway = sin(params.time * mix(0.5, 1.1, chance(index, 5u)) + phase) * 0.02;
  let drift = vec2f(sway - 0.018 * params.time, speed * params.time);
  let middle = afloat(start(index), drift, depth);
  let far = abs(depth);
  let radius = mix(0.0028, 0.0052, chance(index, 7u)) * nearness(depth) * (1.0 + far * 0.7);
  let local = around(vertex);
  let strength = mix(0.95, 0.5, clamp(far, 0.0, 1.0)) * there(index);
  return Piece(seen(middle + local * radius), local, vec4f(0.96, 0.98, 1.0, strength), vec2f(far, 0.0));
}

@fragment
fn snow_color(piece: Piece) -> @location(0) vec4f {
  let away = length(piece.local);
  let alpha = 1.0 - smoothstep(mix(0.55, 0.0, clamp(piece.kind.x, 0.0, 1.0)), 1.0, away);
  return vec4f(piece.tint.rgb, 1.0) * piece.tint.a * alpha;
}

// Cherry petals

@vertex
fn sakura(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Piece {
  let depth = mix(-0.9, 0.55, pow(chance(index, 3u), 1.3));
  let phase = chance(index, 6u) * 6.2832;
  let slow = mix(0.7, 1.3, chance(index, 5u));
  let speed = mix(0.06, 0.1, chance(index, 4u));
  let sway = sin(params.time * slow + phase);
  let drift = vec2f(sway * 0.035 - 0.055 * params.time, speed * params.time + sway * sway * 0.012);
  let middle = afloat(start(index), drift, depth);
  // It tumbles: seen from the side it is a line.
  let turn = phase + params.time * mix(-0.9, 0.9, chance(index, 8u));
  let tilt = cos(params.time * mix(1.1, 2.4, chance(index, 9u)) + phase);
  let size = mix(0.0095, 0.0145, chance(index, 7u)) * nearness(depth);
  let local = around(vertex);
  let flat = local * vec2f(size * mix(0.22, 1.0, abs(tilt)), size);
  let light = mix(0.86, 1.0, tilt * 0.5 + 0.5);
  let tint = mix(vec3f(1.0, 0.90, 0.94), vec3f(0.97, 0.71, 0.80), chance(index, 10u)) * light;
  let far = abs(depth);
  let strength = mix(0.96, 0.62, clamp(far, 0.0, 1.0)) * there(index);
  return Piece(seen(middle + turned(flat, turn)), local, vec4f(tint, strength), vec2f(far, 0.0));
}

@fragment
fn sakura_color(piece: Piece) -> @location(0) vec4f {
  let at = piece.local;
  // An egg with its point below and a notch above.
  let up = -at.y;
  let wide = 0.66 + 0.2 * up;
  let egg = length(vec2f(at.x / wide, at.y / 0.94));
  let notch = up - (0.70 + abs(at.x) * 1.7);
  let soft = mix(0.05, 0.42, clamp(piece.kind.x * 1.2 - 0.15, 0.0, 1.0)) + fwidth(egg);
  let alpha = (1.0 - smoothstep(1.0 - soft, 1.0, egg)) * (1.0 - smoothstep(-soft, 0.0, notch));
  // Deeper where it grew.
  let rgb = piece.tint.rgb * mix(vec3f(1.0), vec3f(0.95, 0.76, 0.83), smoothstep(0.1, -0.9, up));
  return vec4f(rgb, 1.0) * piece.tint.a * alpha;
}

// Dust in the light

@vertex
fn dust(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Piece {
  let depth = mix(-0.8, 0.55, chance(index, 3u));
  let phase = chance(index, 6u) * 6.2832;
  let slow = mix(0.15, 0.4, chance(index, 5u));
  let wander = vec2f(sin(params.time * slow + phase), cos(params.time * slow * 0.8 + phase * 1.7)) * 0.05;
  let drift = wander + vec2f(0.006, -0.008) * params.time;
  let middle = afloat(start(index), drift, depth);
  let far = abs(depth);
  let radius = mix(0.003, 0.0058, chance(index, 7u)) * nearness(depth) * (1.0 + far * 1.4);
  let local = around(vertex);
  let glint = 0.62 + 0.38 * sin(params.time * mix(0.5, 1.4, chance(index, 9u)) + phase * 2.0);
  let strength = glint * mix(0.85, 0.35, clamp(far, 0.0, 1.0)) * there(index);
  return Piece(seen(middle + local * radius), local, vec4f(1.0, 0.92, 0.76, strength), vec2f(far, 0.0));
}

@fragment
fn dust_color(piece: Piece) -> @location(0) vec4f {
  let away = min(length(piece.local), 1.0);
  let glow = (1.0 - away) * (1.0 - away);
  // It lights what is behind it more than it covers it.
  return vec4f(piece.tint.rgb, 0.35) * piece.tint.a * glow;
}
