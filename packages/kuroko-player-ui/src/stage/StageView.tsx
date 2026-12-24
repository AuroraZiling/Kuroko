import { cleanup, computed, effect, gpuView, type JSX, platform, reduceMotion, signal, untracked, Video, View } from "nsh";
import { t } from "nsh/i18n";

import { follow } from "../follow";
import type { Player } from "../player";
import type { CharacterSnapshot, StageCue, StageSnapshot } from "../runtime/protocol";
import { CameraState } from "./Camera";
import { filterOf, Strengths } from "./Effects";
import { isDrawn, learnShapes } from "./models";
import { Pulse } from "./pulse";
import type { Speech } from "./Sprite";
import { StageRenderer, stageRect, type StageState } from "./StageRenderer";

export interface StageViewProps {
  player: Player;
  /** Shown in place of the player's own stage, as while a character is dragged. */
  state?: StageState | null;
  /** The room there is, in points. The stage is fitted into it as the snapshot says. */
  width: number;
  height: number;
  /** Effects that move by themselves stand still, as under a menu. */
  paused?: boolean;
}

/** A browser has to have WebGPU for it. One that has it and no graphics card to go with it shows views, as others do. */
const hasCard = (): boolean => platform.os !== "web" || (globalThis as { navigator?: { gpu?: object } }).navigator?.gpu != null;

/**
 * The stage. The graphics card draws it (`crates/kuroko-stage-gpu`); where it cannot, as in some browsers,
 * `StageRenderer` draws the same picture with views. Mounted before there is a story, it is ready once there is one.
 */
export function StageView(props: StageViewProps): JSX.Element {
  return hasCard() ? <Drawn {...props} /> : <Views {...props} />;
}

const stateOf = (props: StageViewProps) => props.state ?? props.player.stage();

/** The stage made of views, for as long as there is one. */
function Views(props: StageViewProps & { over?: boolean; /** The card is getting ready. */ early?: boolean }) {
  return (
    <If when={stateOf(props) !== null}>
      <StageRenderer
        state={props.early ? withoutModels(stateOf(props)) : stateOf(props)}
        url={props.player.url}
        width={props.width}
        height={props.height}
        extras={props.player.game()}
        speech={props.player.speech()}
        paused={props.paused}
        over={props.over}
      />
    </If>
  );
}

/** The view that `crates/kuroko-stage-gpu` draws. */
export const GpuStage = gpuView<
  {
    stage: object;
    ahead: readonly string[];
    paused: boolean;
    calm: boolean;
    background: string;
    effects: object;
    transitions: object;
    particles: object;
    speech: Speech;
  },
  { drawn: { turn: number }; loaded: { files: readonly string[]; shapes?: Readonly<Record<string, number>> } }
>("kuroko.stage", {
  props: ["stage", "ahead", "paused", "calm", "background", "effects", "transitions", "particles", "speech"],
  events: ["drawn", "loaded"],
});

/** A stage that is not on the screen after this long is drawn with views. It waits up to 1.5 s for pictures itself. */
const LATE_MS = 2500;

function Drawn(props: StageViewProps) {
  const { player } = props;
  /** Views stand in: until the graphics card has shown that it draws, and when it falls behind. */
  const standIn = signal(true);
  /** It has had no time yet to show anything. */
  const early = signal(true);
  const ready = setTimeout(() => early.set(false), LATE_MS);
  const stage = signal<{ turn: number; state: StageState | null }>({ turn: 0, state: null });
  let late: number | undefined;
  /** The video under the stage. It leaves once what comes after it is drawn. */
  const beneath = signal<string | null>(null);
  /** It has a picture to show. */
  const plays = signal(false);

  const send = (state: StageState | null) => {
    clearTimeout(late);
    if (!untracked(standIn)) late = setTimeout(() => standIn.set(true), LATE_MS);
    stage.set({ turn: untracked(stage).turn + 1, state: state && located(state, player.file) });
  };
  const show = (state: StageState | null) => {
    const file = state?.snapshot.video?.path ?? null;
    if (state === null || file === null) return send(state);
    if (file !== untracked(beneath)) {
      plays.set(false);
      beneath.set(file);
    }
    // What was there before covers a video that has no picture yet.
    send(untracked(plays) ? state : { ...state, snapshot: { ...state.snapshot, video: null } });
  };
  const playing = () => {
    if (plays()) return;
    plays.set(true);
    const state = untracked(() => stateOf(props));
    if (state?.snapshot.video?.path === beneath()) send({ ...state, cues: [] });
  };
  const drawn = ({ turn }: { turn: number }) => {
    const now = untracked(stage);
    if (turn !== now.turn) return;
    clearTimeout(late);
    clearTimeout(ready);
    early.set(false);
    standIn.set(false);
    if ((stateOf(props)?.snapshot.video?.path ?? null) === null) beneath.set(null);
  };
  const first = untracked(() => stateOf(props));
  if (first !== null) show(first);
  follow(() => stateOf(props), show);
  cleanup(() => {
    clearTimeout(late);
    clearTimeout(ready);
  });

  const pictures = new Pictures();
  effect(() => player.loadWith(standIn() ? null : pictures.load));
  cleanup(() => player.loadWith(null));

  const particles = computed(() => {
    const kinds = Object.entries(player.game().particles);
    return Object.fromEntries(kinds.map(([name, kind]) => [name, { ...kind, pictures: kind.pictures.map(player.file) }]));
  });
  const frame = () => {
    const { width, height, fit_mode } = stage().state?.snapshot ?? player.game().stage;
    if (fit_mode === "cover_safe") return { x: 0, y: 0, width: props.width, height: props.height };
    return stageRect(props.width, props.height, width / height);
  };
  const place = () => ({ left: frame().x, top: frame().y, width: frame().width, height: frame().height });
  return (
    <View class="pointer-events-none absolute inset-0">
      <View class="absolute overflow-hidden bg-stage" style={place()}>
        <Each of={beneath() === null ? [] : [beneath()!]} key={(file) => file}>
          {(file) => <Beneath {...props} src={player.url(file())} width={frame().width} height={frame().height} onPlaying={playing} />}
        </Each>
      </View>
      <GpuStage
        class="absolute"
        accessibilityElementsHidden
        style={place()}
        stage={stage()}
        ahead={pictures.ahead()}
        paused={props.paused ?? false}
        calm={reduceMotion()}
        background={t("stage.background")}
        effects={player.game().effects}
        transitions={player.game().transitions}
        particles={particles()}
        speech={player.speech()}
        onDrawn={drawn}
        onLoaded={pictures.loaded}
      />
      <If when={standIn()}>
        <Views {...props} over early={early()} />
      </If>
    </View>
  );
}

/** A video that has no picture after this long is shown as it is. */
const VIDEO_MS = 1500;

/**
 * The video of a stage that the graphics card draws: a view under it, moved by the same camera. The card draws nothing
 * where it is, and everything else above it.
 */
function Beneath(props: StageViewProps & { src: string; onPlaying: () => void }) {
  const { width, height } = untracked(() => stateOf(props)?.snapshot ?? props.player.game().stage);
  const rect = () => stageRect(props.width, props.height, width / height);
  const camera = new CameraState(() => ({ view: { width: props.width, height: props.height }, stage: rect() }));
  const effects = new Strengths();
  const pulse = new Pulse(untracked(() => props.paused) ?? false);
  pulse.join((at) => camera.step(at));
  pulse.join((at) => effects.step(at));
  const apply = (snapshot: StageSnapshot, cues: readonly StageCue[], instant: boolean) => {
    const how = instant ? "instant" : reduceMotion() ? "calm" : "moving";
    camera.apply(snapshot, cues, pulse.moment, how);
    effects.change(snapshot.effects, cues, undefined, pulse.moment, how);
    pulse.beat();
  };
  const first = untracked(() => stateOf(props));
  if (first !== null) apply(first.snapshot, [], true);
  follow(
    () => stateOf(props),
    (state) => state !== null && apply(state.snapshot, state.cues, state.instant),
  );
  follow(
    () => props.paused ?? false,
    (paused) => pulse.pause(paused),
  );
  follow(
    () => [props.width, props.height],
    () => pulse.beat(),
  );
  const late = setTimeout(props.onPlaying, VIDEO_MS);
  cleanup(() => {
    pulse.stop();
    clearTimeout(late);
  });
  return (
    <View
      class="absolute inset-0"
      accessibilityElementsHidden
      style={{ transform: camera.transform(rect().width, rect().height), filter: filterOf(effects.now(), rect().height, false, true) || "none" }}
    >
      <Video src={props.src} repeat muted class="absolute inset-0" style={{ objectFit: "cover" }} onLoad={() => props.onPlaying()} />
    </View>
  );
}

/** Hears how wide the models are that were opened. */
export const learned = ({ shapes }: { shapes?: Readonly<Record<string, number>> }): void => learnShapes(shapes);

/** Pictures the graphics card is asked to load ahead. */
class Pictures {
  readonly #waiting = new Map<string, { there: Promise<void>; tell: () => void }>();
  readonly #ahead = signal<readonly string[]>([]);
  #asked = false;

  get ahead() {
    return this.#ahead;
  }

  /** Done once the picture is there, or never will be. */
  readonly load = (file: string): Promise<void> => {
    const waiting = this.#waiting.get(file);
    if (waiting !== undefined) return waiting.there;
    let tell!: () => void;
    const there = new Promise<void>((resolve) => (tell = resolve));
    this.#waiting.set(file, { there, tell });
    // Pictures are asked for one by one, and sent together.
    if (!this.#asked) {
      this.#asked = true;
      queueMicrotask(() => {
        this.#asked = false;
        this.#ahead.set([...this.#waiting.keys()]);
      });
    }
    return there;
  };

  readonly loaded = ({ files, shapes }: { files: readonly string[]; shapes?: Readonly<Record<string, number>> }): void => {
    learnShapes(shapes);
    for (const file of files) {
      this.#waiting.get(file)?.tell();
      this.#waiting.delete(file);
    }
  };
}

/** The state without those the graphics card is about to show: nobody stands in for them for a moment. */
function withoutModels(state: StageState | null): StageState | null {
  if (state === null || !state.snapshot.characters.some(isDrawn)) return state;
  const characters = state.snapshot.characters.filter((character) => !isDrawn(character));
  return { ...state, snapshot: { ...state.snapshot, characters } };
}

/** The state with the addresses of its files. */
export function located({ snapshot, cues, instant }: StageState, address: (path: string) => string): StageState {
  const file = <T extends { path: string | null }>(image: T | null): T | null =>
    image && image.path !== null ? { ...image, path: address(image.path) } : image;
  const person = (character: CharacterSnapshot): CharacterSnapshot => {
    const { model, layers, frames, mouth, blink } = character;
    return {
      ...character,
      model: model && { ...model, file: address(model.file) },
      layers: layers.map(address),
      frames: frames && { ...frames, files: frames.files.map(address) },
      mouth: mouth?.map(address),
      blink: blink?.map(address),
    };
  };
  return {
    snapshot: {
      ...snapshot,
      backdrop: file(snapshot.backdrop),
      video: file(snapshot.video),
      characters: snapshot.characters.map(person),
      props: snapshot.props?.map(person),
    },
    cues: cues.map((cue) => {
      if (cue.cue === "exit") return { ...cue, character: person(cue.character) };
      return cue.cue === "backdrop" && cue.mask !== undefined ? { ...cue, mask: address(cue.mask) } : cue;
    }),
    instant,
  };
}
