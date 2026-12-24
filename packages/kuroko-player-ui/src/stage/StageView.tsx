import { cleanup, effect, gpuView, type JSX, platform, reduceMotion, signal, untracked, View } from "nsh";
import { t } from "nsh/i18n";

import { follow } from "../follow";
import type { Player } from "../player";
import type { CharacterSnapshot } from "../runtime/protocol";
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

/**
 * The stage. The graphics card draws it (`crates/kuroko-stage-gpu`); where it cannot, as on the web, `StageRenderer`
 * draws the same picture with views. Mounted before there is a story, it is ready once there is one.
 */
export function StageView(props: StageViewProps): JSX.Element {
  return platform.os === "web" ? <Views {...props} /> : <Drawn {...props} />;
}

const stateOf = (props: StageViewProps) => props.state ?? props.player.stage();

/** The stage made of views, for as long as there is one. */
function Views(props: StageViewProps & { over?: boolean }) {
  return (
    <If when={stateOf(props) !== null}>
      <StageRenderer
        state={stateOf(props)}
        url={props.player.url}
        width={props.width}
        height={props.height}
        programs={props.player.game().effects}
        paused={props.paused}
        over={props.over}
      />
    </If>
  );
}

const GpuStage = gpuView<
  { stage: object; ahead: readonly string[]; paused: boolean; calm: boolean; background: string; effects: object },
  { drawn: { turn: number }; loaded: { files: readonly string[] } }
>("kuroko.stage", { props: ["stage", "ahead", "paused", "calm", "background", "effects"], events: ["drawn", "loaded"] });

/** A stage that is not on the screen after this long is drawn with views. It waits up to 1.5 s for pictures itself. */
const LATE_MS = 2500;

function Drawn(props: StageViewProps) {
  const { player } = props;
  /** Views stand in: until the graphics card has shown that it draws, when it falls behind, and for a video. */
  const standIn = signal(true);
  const stage = signal<{ turn: number; state: StageState | null }>({ turn: 0, state: null });
  let late: number | undefined;

  const show = (state: StageState | null) => {
    clearTimeout(late);
    if (state?.snapshot.video?.path != null) standIn.set(true);
    else if (!untracked(standIn)) late = setTimeout(() => standIn.set(true), LATE_MS);
    stage.set({ turn: untracked(stage).turn + 1, state: state && located(state, player.file) });
  };
  const drawn = ({ turn }: { turn: number }) => {
    const now = untracked(stage);
    if (turn !== now.turn) return;
    clearTimeout(late);
    if (now.state?.snapshot.video?.path == null) standIn.set(false);
  };
  const first = untracked(() => stateOf(props));
  if (first !== null) show(first);
  follow(() => stateOf(props), show);
  cleanup(() => clearTimeout(late));

  const pictures = new Pictures();
  effect(() => player.loadWith(standIn() ? null : pictures.load));
  cleanup(() => player.loadWith(null));

  const frame = () => {
    const { width, height, fit_mode } = stage().state?.snapshot ?? player.game().stage;
    if (fit_mode === "cover_safe") return { x: 0, y: 0, width: props.width, height: props.height };
    return stageRect(props.width, props.height, width / height);
  };
  return (
    <View class="pointer-events-none absolute inset-0">
      <GpuStage
        class="absolute bg-stage"
        accessibilityElementsHidden
        style={{ left: frame().x, top: frame().y, width: frame().width, height: frame().height }}
        stage={stage()}
        ahead={pictures.ahead()}
        paused={props.paused ?? false}
        calm={reduceMotion()}
        background={t("stage.background")}
        effects={player.game().effects}
        onDrawn={drawn}
        onLoaded={pictures.loaded}
      />
      <If when={standIn()}>
        <Views {...props} over />
      </If>
    </View>
  );
}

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

  readonly loaded = ({ files }: { files: readonly string[] }): void => {
    for (const file of files) {
      this.#waiting.get(file)?.tell();
      this.#waiting.delete(file);
    }
  };
}

/** The state with the addresses of its files. */
function located({ snapshot, cues, instant }: StageState, address: (path: string) => string): StageState {
  const file = <T extends { path: string | null }>(image: T | null): T | null =>
    image && image.path !== null ? { ...image, path: address(image.path) } : image;
  const person = (character: CharacterSnapshot) => ({ ...character, layers: character.layers.map(address) });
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
