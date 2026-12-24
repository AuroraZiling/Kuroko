// What falls and floats over the stage. Every piece is an instance whose place
// follows from its number and the time, so nothing is kept between pictures.
// `packages/kuroko-player-ui/src/stage/particles.ts` does the same for views.
//
// The pieces hang before and behind the stage's plane: the camera passes the
// near ones faster than the far ones. Lengths are in heights of the stage.

struct Params {
  // Zoom, pan, and the stage's shape.
  zoom: f32,
  time: f32,
  pan: vec2f,
  // The stage's size in the view, and where a shake throws it.
  stage: vec2f,
  shake: vec2f,
  aspect: f32,
  // How many pieces there are; the last one is only partly there.
  pieces: f32,
  sway: f32,
  // Radians in a second, as the next one is.
  sway_rate: f32,
  drift: vec2f,
  speed: vec2f,
  size: vec2f,
  depth: vec2f,
  // The colors, and how opaque the pieces are beside the characters and
  // farthest from them.
  one: vec4f,
  other: vec4f,
  spin: f32,
  tumble: f32,
  glint: f32,
  glow: f32,
  // The shapes of the pictures: width over height.
  shapes: vec3f,
  // How many pictures there are; without any, what a piece looks like.
  pictures: u32,
  look: u32,
  // How far the camera turns the picture, in radians.
  roll: f32,
}

const STREAK = 0u;
const FLAKE = 1u;
const PETAL = 2u;
const MOTE = 3u;

@group(0) @binding(0) var<uniform> params: Params;

struct Piece {
  @builtin(position) at: vec4f,
  /// From -1 to 1 over the piece.
  @location(0) local: vec2f,
  @location(1) tint: vec4f,
  /// How far out of focus it is.
  @location(2) far: f32,
  /// The number of its picture.
  @location(3) @interpolate(flat) picture: u32,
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

fn turned(at: vec2f, angle: f32) -> vec2f {
  let c = cos(angle);
  let s = sin(angle);
  return vec2f(at.x * c - at.y * s, at.x * s + at.y * c);
}

/// From heights of the stage around its middle to the view.
fn seen(at: vec2f) -> vec4f {
  let rolled = turned(at, params.roll);
  return on_view(0.5 + rolled / vec2f(params.aspect, 1.0) * params.stage + params.shake);
}

@vertex
fn vertex(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Piece {
  let time = params.time;
  let drawn = params.pictures > 0u;
  let streak = !drawn && params.look == STREAK;
  let soft = !drawn && (params.look == FLAKE || params.look == MOTE);
  // More of them far away, as a room is wider there.
  let away = pow(chance(index, 3u), select(1.35, 1.0, streak));
  let depth = mix(params.depth.x, params.depth.y, away);
  let phase = chance(index, 6u) * 6.2832;
  let rate = params.sway_rate * mix(0.65, 1.35, chance(index, 5u));
  let way = sin(time * rate + phase);
  // What hardly drifts wanders about; what falls sways.
  let idle = 1.0 - smoothstep(0.01, 0.06, length(params.drift));
  let about = cos(time * rate * 0.8 + phase * 1.7);
  let sway = vec2f(way, mix(way * way * 0.34, about, idle)) * params.sway;
  let speed = mix(params.speed.x, params.speed.y, chance(index, 4u));
  let start = vec2f(chance(index, 1u), chance(index, 2u));
  let middle = afloat(start, sway + params.drift * speed * time, depth);

  let far = abs(depth);
  var high = mix(params.size.x, params.size.y, chance(index, 7u)) * 0.5 * nearness(depth);
  // What is out of focus is larger.
  high *= select(1.0, 1.0 + far * select(0.7, 1.4, params.look == MOTE), soft);
  let picture = index % max(params.pictures, 1u);
  var wide = high * select(1.0, params.shapes[picture], drawn);
  var angle = (chance(index, 8u) * 2.0 - 1.0) * params.spin * time;
  if (params.spin > 0.0) {
    angle += phase;
  }
  if (streak) {
    wide = 0.0011 * nearness(depth);
    // Along its way.
    angle = atan2(-params.drift.x, params.drift.y);
  }
  // As it turns over it is a line for a moment.
  let tilt = mix(1.0, cos(time * mix(1.1, 2.4, chance(index, 9u)) + phase), params.tumble);
  let local = corner(vertex) * 2.0 - 1.0;
  let flat_ = local * vec2f(wide * mix(0.22, 1.0, abs(tilt)), high);
  let shade = mix(0.86, 1.0, tilt * 0.5 + 0.5);
  let rgb = mix(params.one.rgb, params.other.rgb, chance(index, 10u)) * shade;

  let farthest = max(max(abs(params.depth.x), abs(params.depth.y)), 0.001);
  let blink = sin(time * mix(0.5, 1.4, chance(index, 9u)) + phase * 2.0);
  let strength = mix(params.one.a, params.other.a, clamp(far / farthest, 0.0, 1.0))
    * (1.0 - params.glint + params.glint * blink)
    * clamp(params.pieces - f32(index), 0.0, 1.0);
  return Piece(seen(middle + turned(flat_, angle)), local, vec4f(rgb, strength), far, picture);
}

/// How much of the piece is at a place of it, and its color there.
fn looks(at: vec2f, far: f32) -> vec4f {
  // An egg with its point below and a notch above.
  let up = -at.y;
  let egg = length(vec2f(at.x / (0.66 + 0.2 * up), at.y / 0.94));
  let edge = fwidth(egg);
  switch params.look {
    case STREAK: {
      let along = at.y * 0.5 + 0.5;
      let alpha = smoothstep(0.0, 0.85, along) * smoothstep(1.0, 0.94, along);
      return vec4f(1.0, 1.0, 1.0, alpha * (1.0 - at.x * at.x));
    }
    case PETAL: {
      let notch = up - (0.70 + abs(at.x) * 1.7);
      let soft = mix(0.05, 0.42, clamp(far * 1.2 - 0.15, 0.0, 1.0)) + edge;
      let alpha = (1.0 - smoothstep(1.0 - soft, 1.0, egg)) * (1.0 - smoothstep(-soft, 0.0, notch));
      // Deeper where it grew.
      return vec4f(mix(vec3f(1.0), vec3f(0.95, 0.76, 0.83), smoothstep(0.1, -0.9, up)), alpha);
    }
    case MOTE: {
      let left = 1.0 - min(length(at), 1.0);
      return vec4f(1.0, 1.0, 1.0, left * left);
    }
    default: {
      let inner = mix(0.55, 0.0, clamp(far, 0.0, 1.0));
      return vec4f(1.0, 1.0, 1.0, 1.0 - smoothstep(inner, 1.0, length(at)));
    }
  }
}

@fragment
fn fragment(piece: Piece) -> @location(0) vec4f {
  let uv = piece.local * 0.5 + 0.5;
  let drawn = looks(piece.local, piece.far);
  // What is out of focus is read from a smaller picture.
  let blur = piece.far * 2.0 - 0.5;
  let one = textureSampleBias(first, smooth_sampler, uv, blur);
  let two = textureSampleBias(second, smooth_sampler, uv, blur);
  let three = textureSampleBias(third, smooth_sampler, uv, blur);
  var color = vec4f(drawn.rgb * drawn.a, drawn.a);
  if (params.pictures > 0u) {
    color = one;
    if (piece.picture == 1u) {
      color = two;
    } else if (piece.picture == 2u) {
      color = three;
    }
  }
  // What glows lights what is behind it more than it covers it.
  let cover = mix(1.0, 0.35, params.glow);
  return vec4f(color.rgb * piece.tint.rgb, color.a * cover) * piece.tint.a;
}
