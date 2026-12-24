import {
  type AnimatedValue,
  batch,
  computed,
  createAnimatedValue,
  Image,
  reduceMotion,
  ShaderTransition,
  signal,
  untracked,
  Video,
  View,
} from "nsh";

import { follow } from "../follow";
import { type Backdrop, spritesOf, type StageCue, type StageSnapshot } from "../runtime/protocol";
import { motion } from "../theme";
import { type EffectPrograms, Effects, EffectsState } from "./Effects";
import { BackdropPlaceholder } from "./Placeholder";
import { TRANSITIONS } from "./shaders";
import { type Move, Sprite, SpriteState } from "./Sprite";

/** What the stage shows, and how it gets there. */
export interface StageState {
  snapshot: StageSnapshot;
  cues: readonly StageCue[];
  /** Everything takes its place at once. */
  instant: boolean;
}

export interface StageRendererProps {
  state: StageState | null;
  /** The URL of a project-relative file. */
  url: (path: string) => string;
  /** The room there is, in points. The stage is fitted into it as the snapshot says. */
  width: number;
  height: number;
  /** The programs of the game's own effects. Those it has at first are the ones there are. */
  programs?: EffectPrograms;
  /** Effects that move by themselves stand still, as under a menu. */
  paused?: boolean;
  /** The same stage is drawn under it, and shows until its pictures are loaded. */
  over?: boolean;
}

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** The largest box of the stage's shape in the middle of `width` × `height`. */
export function stageRect(width: number, height: number, aspect: number): Rect {
  const w = Math.min(width, height * aspect);
  const h = w / aspect;
  return { x: (width - w) / 2, y: (height - h) / 2, width: w, height: h };
}

export const CAMERA_MS = 600;
/** How far the strongest shake moves the stage, against its height. */
const SHAKE = 0.035;
/** One swing of a shake. */
const SWING_MS = 45;

/** The picture's place in a decaying shake: alternating, never twice the same. */
function shakes(intensity: number, duration: number, phase: number): number[] {
  const swings = Math.max(4, Math.round(duration / SWING_MS));
  return Array.from({ length: swings + 1 }, (_, i) => {
    const left = 1 - i / swings;
    return i === 0 || i === swings ? 0 : Math.sin(i * 2.4 + phase) * intensity * SHAKE * left * left;
  });
}

/**
 * Draws a `StageSnapshot` with views: the backdrop, the characters, the camera and the screen effects. The snapshot says
 * what is where; cues only say how it gets there, so a stage without them shows the same picture. The graphics card draws
 * the same one (`StageView`); what changes here changes in `crates/kuroko-stage-gpu` too.
 */
export function StageRenderer(props: StageRendererProps) {
  const sprites = signal<readonly SpriteState[]>([]);
  const backdrop = signal<Backdrop | null>(null);
  const transition = signal({ name: "none", duration: 0 });
  const video = signal<StageSnapshot["video"]>(null);
  const size = signal({ aspect: 16 / 9, cover: false });
  const effects = new EffectsState(Object.keys(untracked(() => props.programs) ?? {}));
  const camera = { zoom: createAnimatedValue(1), x: createAnimatedValue(0), y: createAnimatedValue(0) };
  const shake = { x: createAnimatedValue(0), y: createAnimatedValue(0) };

  const move = (value: AnimatedValue, to: number, duration: number) => {
    if (duration === 0 || reduceMotion()) value.set(to);
    else void value.timing(to, { duration, easing: "easeInOut" });
  };

  const apply = ({ snapshot, cues, instant }: StageState) => {
    const cue = <K extends StageCue["cue"]>(kind: K) =>
      cues.find((cue): cue is StageCue & { cue: K } => cue.cue === kind);

    size.set({ aspect: snapshot.width / snapshot.height, cover: snapshot.fit_mode === "cover_safe" });
    const change = cue("backdrop");
    transition.set(
      instant || change === undefined
        ? { name: "none", duration: 0 }
        : { name: change.transition, duration: change.duration_ms },
    );
    const next = snapshot.backdrop;
    if (backdropKey(next) !== backdropKey(backdrop())) backdrop.set(next);
    const clip = video();
    if (snapshot.video?.key !== clip?.key || snapshot.video?.path !== clip?.path) video.set(snapshot.video);

    const duration = instant ? 0 : (cue("camera")?.duration_ms ?? CAMERA_MS);
    move(camera.zoom, snapshot.camera.zoom, duration);
    move(camera.x, snapshot.camera.x, duration);
    move(camera.y, snapshot.camera.y, duration);
    const jolt = cue("shake");
    if (jolt !== undefined && !reduceMotion()) {
      const { intensity, duration_ms } = jolt;
      void shake.x.keyframes(shakes(intensity, duration_ms, 0), { duration: duration_ms, easing: "linear" });
      void shake.y.keyframes(shakes(intensity * 0.6, duration_ms, 1.9), { duration: duration_ms, easing: "linear" });
    }
    effects.apply(snapshot, cues, instant);
    applyCharacters(snapshot, cues, instant);
  };

  const applyCharacters = (snapshot: StageSnapshot, cues: readonly StageCue[], instant: boolean) => {
    const before = sprites();
    const staying = new Map(before.filter((sprite) => !sprite.leaving).map((sprite) => [sprite.id, sprite]));
    const after: SpriteState[] = [];
    for (const character of spritesOf(snapshot)) {
      const known = staying.get(character.id);
      staying.delete(character.id);
      if (known !== undefined) {
        const walk = cues.find((cue): cue is Move => cue.cue === "move" && cue.character === character.id);
        known.place(character, walk, instant);
        after.push(known);
        continue;
      }
      const sprite = new SpriteState(character);
      const entrance = cues.find((cue) => cue.cue === "enter" && cue.character === character.id);
      if (!instant && entrance?.cue === "enter") sprite.enter(entrance.animation, entrance.duration_ms);
      after.push(sprite);
    }
    if (!instant) after.push(...before.filter((sprite) => sprite.leaving));
    for (const sprite of staying.values()) {
      const exit = cues.find((cue) => cue.cue === "exit" && cue.character.id === sprite.id);
      if (instant || exit?.cue !== "exit") continue;
      after.push(sprite);
      void sprite.exit(exit.animation, exit.duration_ms).then(() => {
        sprites.update((all) => all.filter((other) => other !== sprite));
      });
    }
    if (after.length !== before.length || after.some((sprite, i) => sprite !== before[i])) sprites.set(after);
  };

  const first = untracked(() => props.state);
  if (first !== null) apply(first);
  follow(
    () => props.state,
    (state) => state !== null && batch(() => apply(state)),
  );

  const rect = computed(() => stageRect(props.width, props.height, size().aspect));
  const frame = () => (size().cover ? { x: 0, y: 0, width: props.width, height: props.height } : rect());
  /** How far the backdrop reaches beyond the stage. */
  const bleed = () => (size().cover ? { x: rect().x, y: rect().y } : { x: 0, y: 0 });
  const program = () => (reduceMotion() ? undefined : TRANSITIONS[transition().name]);

  return (
    <View
      testID="stage-views"
      class={`absolute overflow-hidden ${props.over ? "" : "bg-stage"}`}
      accessibilityElementsHidden
      // A stage has its left at the left in every language.
      style={{ direction: "ltr", left: frame().x, top: frame().y, width: frame().width, height: frame().height }}
    >
      <Effects effects={effects} programs={props.programs} paused={props.paused}>
        <View
          class="absolute"
          style={{
            left: bleed().x,
            top: bleed().y,
            width: rect().width,
            height: rect().height,
            transform: [
              { translateX: camera.x.mul(camera.zoom).mul(-rect().width).add(shake.x.mul(rect().height)) },
              { translateY: camera.y.mul(camera.zoom).mul(-rect().height).add(shake.y.mul(rect().height)) },
              { scale: camera.zoom },
            ],
          }}
        >
          <ShaderTransition
            class="absolute"
            source={program()}
            value={backdropKey(backdrop())}
            duration={transition().duration || motion.fast}
            fallback={transition().name === "none" ? "none" : "fade"}
            style={{ left: -bleed().x, top: -bleed().y, right: -bleed().x, bottom: -bleed().y }}
          >
            <If when={backdrop()}>
              {(image) => <BackdropView backdrop={image()} url={props.url} height={rect().height} />}
            </If>
          </ShaderTransition>
          <If when={video()}>
            {(clip) => (
              <If when={clip().path} else={<BackdropPlaceholder backdrop={{ kind: "bg", key: clip().key, description: null }} height={rect().height} />}>
                {(path) => (
                  <Video
                    src={props.url(path())}
                    repeat
                    muted
                    class="absolute"
                    style={{ left: -bleed().x, top: -bleed().y, right: -bleed().x, bottom: -bleed().y, objectFit: "cover" }}
                  />
                )}
              </If>
            )}
          </If>
          <Each of={sprites()} key={(sprite) => sprite}>
            {(sprite) => <Sprite sprite={sprite()} url={props.url} width={rect().width} height={rect().height} />}
          </Each>
        </View>
      </Effects>
    </View>
  );
}

/** Two that look the same have the same one. In Studio a picture arrives, or is described anew, while it is shown. */
const backdropKey = (backdrop: Backdrop | null) =>
  backdrop === null ? "" : [backdrop.kind, backdrop.key, backdrop.path ?? `(${backdrop.description})`].join(":");

function BackdropView(props: { backdrop: Backdrop; url: (path: string) => string; height: number }) {
  return (
    <If when={props.backdrop.path} else={<BackdropPlaceholder backdrop={props.backdrop} height={props.height} />}>
      {(path) => <Image src={props.url(path())} fadeDuration={0} class="absolute inset-0 object-cover" />}
    </If>
  );
}
