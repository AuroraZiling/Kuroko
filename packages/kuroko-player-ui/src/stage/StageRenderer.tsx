import { batch, cleanup, computed, Image, reduceMotion, ShaderTransition, shadersAvailable, signal, untracked, Video, View } from "nsh";

import { follow } from "../follow";
import { type Backdrop, type GameInfo, spritesOf, type StageCue, type StageSnapshot } from "../runtime/protocol";
import { motion } from "../theme";
import { CameraState } from "./Camera";
import { Effects, filterOf, type How, Strengths } from "./Effects";
import { BackdropPlaceholder } from "./Placeholder";
import type { CameraPlace } from "./lens";
import { type Moment, Pulse } from "./pulse";
import { Rule } from "./Rule";
import { TRANSITIONS } from "./shaders";
import { SILENCE, type Speech, Sprite, SpriteState } from "./Sprite";
import { Weather, weatherOf } from "./Weather";

export { CAMERA_MS } from "./Camera";

/** What the stage shows, and how it gets there. */
export interface StageState {
  snapshot: StageSnapshot;
  cues: readonly StageCue[];
  /** Everything takes its place at once. */
  instant: boolean;
}

/** What a game brings to its stage itself; `player.game()` has it. */
export type StageExtras = Pick<GameInfo, "effects" | "transitions" | "particles">;

export interface StageRendererProps {
  state: StageState | null;
  /** The URL of a project-relative file. */
  url: (path: string) => string;
  /** The room there is, in points. The stage is fitted into it as the snapshot says. */
  width: number;
  height: number;
  /** The game's own effects, transitions and particles. Those it has at first are the ones there are. */
  extras?: StageExtras;
  /** Who speaks, for their mouths. */
  speech?: Speech;
  /** What moves by itself stands still, as under a menu. */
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

/** The next backdrop while a gray picture leads to it. */
interface Ruling {
  next: Backdrop & { path: string };
  mask: string;
  duration: number;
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
  const ruling = signal<Ruling | null>(null);
  const video = signal<StageSnapshot["video"]>(null);
  const size = signal({ aspect: 16 / 9, cover: false });
  const particles = () => props.extras?.particles ?? {};
  const effects = new Strengths();
  const camera = new CameraState(() => ({ view: frame(), stage: rect() }));
  const pulse = new Pulse(untracked(() => props.paused) ?? false);
  /** For what is drawn anew with each picture. */
  const weather = signal<CameraPlace & { time: number }>({ time: 0, zoom: 1, x: 0, y: 0, roll: 0 });

  const rect = computed(() => stageRect(props.width, props.height, size().aspect));
  const frame = () => (size().cover ? { x: 0, y: 0, width: props.width, height: props.height } : rect());

  const apply = ({ snapshot, cues, instant }: StageState) => {
    const how: How = instant ? "instant" : reduceMotion() ? "calm" : "moving";
    const at = pulse.moment;
    size.set({ aspect: snapshot.width / snapshot.height, cover: snapshot.fit_mode === "cover_safe" });
    change(snapshot.backdrop, cues, how);
    const clip = video();
    if (snapshot.video?.key !== clip?.key || snapshot.video?.path !== clip?.path) video.set(snapshot.video);
    camera.apply(snapshot, cues, at, how);
    effects.change(snapshot.effects, cues, undefined, at, how);
    applyCharacters(snapshot, cues, at, how);
  };

  const change = (next: Backdrop | null, cues: readonly StageCue[], how: How) => {
    const going = ruling();
    if (going !== null) {
      // One change at a time: the one before is over.
      transition.set({ name: "none", duration: 0 });
      backdrop.set(going.next);
      ruling.set(null);
    }
    const cue = cues.find((cue) => cue.cue === "backdrop");
    const led = how === "moving" && cue?.cue === "backdrop" && cue.transition === "rule" ? cue : undefined;
    const same = backdropKey(next) === backdropKey(backdrop());
    if (led?.mask !== undefined && !same && next !== null && next.path !== null && backdrop() !== null && shadersAvailable()) {
      ruling.set({ next: { ...next, path: next.path }, mask: led.mask, duration: led.duration_ms });
      return;
    }
    const named = how !== "instant" && cue?.cue === "backdrop" ? { name: cue.transition, duration: cue.duration_ms } : { name: "none", duration: 0 };
    transition.set(named);
    if (!same) backdrop.set(next);
  };
  const ruled = (done: Ruling) => {
    if (ruling() !== done) return;
    transition.set({ name: "none", duration: 0 });
    backdrop.set(done.next);
    // Not before the one under it is drawn.
    setTimeout(() => ruling() === done && ruling.set(null), 100);
  };

  const applyCharacters = (snapshot: StageSnapshot, cues: readonly StageCue[], at: Moment, how: How) => {
    const before = sprites();
    const staying = new Map(before.filter((sprite) => !sprite.leaving).map((sprite) => [sprite.id, sprite]));
    const after: SpriteState[] = [];
    for (const character of spritesOf(snapshot)) {
      const known = staying.get(character.id);
      staying.delete(character.id);
      if (known !== undefined) {
        known.place(character, cues, at, how);
        after.push(known);
        continue;
      }
      const sprite = new SpriteState(character, at, () => props.speech ?? SILENCE);
      sprite.animate(cues, at, how);
      const entrance = cues.find((cue) => cue.cue === "enter" && cue.character === character.id);
      if (how !== "instant" && entrance?.cue === "enter") sprite.enter(entrance.animation, entrance.duration_ms);
      after.push(sprite);
    }
    if (how !== "instant") after.push(...before.filter((sprite) => sprite.leaving));
    for (const sprite of staying.values()) {
      const exit = cues.find((cue) => cue.cue === "exit" && cue.character.id === sprite.id);
      if (how === "instant" || exit?.cue !== "exit") continue;
      after.push(sprite);
      void sprite.exit(exit.animation, exit.duration_ms).then(() => {
        sprites.update((all) => all.filter((other) => other !== sprite));
      });
    }
    if (after.length !== before.length || after.some((sprite, i) => sprite !== before[i])) sprites.set(after);
  };

  pulse.join((at) => camera.step(at));
  pulse.join((at) => effects.step(at));
  pulse.join((at) => untracked(sprites).reduce<true | number | null>((next, sprite) => {
    const own = sprite.step(at);
    return next === true || own === true ? true : next === null || own === null ? (next ?? own) : Math.min(next, own);
  }, null));
  pulse.join((at) => {
    if (weatherOf(untracked(effects.now), particles()).length === 0) return null;
    weather.set({ time: at.alive, ...camera.at(at) });
    return at.alive;
  });
  cleanup(() => pulse.stop());

  const first = untracked(() => props.state);
  if (first !== null) apply(first);
  pulse.beat();
  follow(
    () => props.state,
    (state) => {
      if (state === null) return;
      batch(() => apply(state));
      pulse.beat();
    },
  );
  follow(
    () => props.paused ?? false,
    (paused) => pulse.pause(paused),
  );
  follow(
    () => props.speech,
    () => pulse.beat(),
  );
  follow(reduceMotion, () => pulse.beat());
  // How near a camera goes that leans follows from the room there is.
  follow(frame, () => pulse.beat());

  /** How far the backdrop reaches beyond the stage. */
  const bleed = () => (size().cover ? { x: rect().x, y: rect().y } : { x: 0, y: 0 });
  const wide = () => ({ left: -bleed().x, top: -bleed().y, width: rect().width + 2 * bleed().x, height: rect().height + 2 * bleed().y });
  const program = () => {
    const { name } = transition();
    // A mask that is not there leads nowhere: then it is a change like any other.
    return reduceMotion() || name === "none" ? undefined : (TRANSITIONS[name] ?? props.extras?.transitions[name] ?? TRANSITIONS.dissolve);
  };

  return (
    <View
      testID="stage-views"
      class={`absolute overflow-hidden ${props.over ? "" : "bg-stage"}`}
      accessibilityElementsHidden
      // A stage has its left at the left in every language.
      style={{ direction: "ltr", left: frame().x, top: frame().y, width: frame().width, height: frame().height }}
    >
      <View class="absolute inset-0" style={{ filter: filterOf(effects.now(), rect().height, false) || "none" }}>
        <Effects effects={effects} programs={props.extras?.effects} paused={props.paused}>
          <View
            class="absolute"
            style={{
              left: bleed().x,
              top: bleed().y,
              width: rect().width,
              height: rect().height,
              transform: camera.transform(rect().width, rect().height),
            }}
          >
            <ShaderTransition
              class="absolute"
              source={program()}
              value={backdropKey(backdrop())}
              duration={transition().duration || motion.fast}
              fallback={transition().name === "none" ? "none" : "fade"}
              style={wide()}
            >
              <If when={backdrop()}>
                {(image) => <BackdropView backdrop={image()} url={props.url} height={rect().height} />}
              </If>
            </ShaderTransition>
            <Each of={ruling() === null ? [] : [ruling()!]} key={(change) => change}>
              {(change) => (
                <View class="absolute" style={wide()}>
                  <Rule
                    picture={props.url(change().next.path)}
                    mask={props.url(change().mask)}
                    duration={change().duration}
                    width={wide().width}
                    height={wide().height}
                    onDone={() => ruled(change())}
                  />
                </View>
              )}
            </Each>
            <If when={video()}>
              {(clip) => (
                <If when={clip().path} else={<BackdropPlaceholder backdrop={{ kind: "bg", key: clip().key, description: null }} height={rect().height} />}>
                  {(path) => <Video src={props.url(path())} repeat muted class="absolute" style={{ ...wide(), objectFit: "cover" }} />}
                </If>
              )}
            </If>
            <Each of={sprites()} key={(sprite) => sprite}>
              {(sprite) => (
                <Sprite sprite={sprite()} url={props.url} width={rect().width} height={rect().height} programs={props.extras?.effects} paused={props.paused} />
              )}
            </Each>
          </View>
        </Effects>
      </View>
      <If when={weatherOf(effects.now(), particles()).length > 0}>
        <Weather
          effects={effects}
          particles={particles()}
          url={props.url}
          time={weather().time}
          lens={{ ...weather(), aspect: rect().width / rect().height, width: frame().width / rect().width, height: frame().height / rect().height }}
          width={frame().width}
          height={frame().height}
          stage={rect().height}
        />
      </If>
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
