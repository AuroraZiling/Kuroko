import { type JSX, reduceMotion, signal, untracked, View } from "nsh";

import { follow } from "../follow";
import type { CharacterSnapshot, ModelSnapshot, StageSnapshot } from "../runtime/protocol";
import { shapeOf } from "./models";
import { SILENCE, SPRITE_HEIGHT } from "./Sprite";
import { GpuStage, learned, located } from "./StageView";

export interface ModelViewProps {
  /** The model, and what it does. */
  model: ModelSnapshot;
  /** Where a file of the game is. */
  file: (path: string) => string;
  /** Their mouth moves as if they spoke. */
  talking?: boolean;
  class?: string;
  accessibilityLabel?: string;
}

const WHO = "model";
/** How much of the room they fill. */
const FILLED = 0.96;

/** A model by itself, moving and blinking as it does on the stage. Only a graphics card draws it. */
export function ModelView(props: ModelViewProps): JSX.Element {
  const size = signal({ width: 0, height: 0 });
  /** What the stage has of somebody alone, as large as there is room. */
  const snapshot = (): StageSnapshot | null => {
    const { width, height } = size();
    if (width === 0 || height === 0) return null;
    const shape = shapeOf(props.file(props.model.file)) ?? 0;
    const tall = shape * height > width ? width / (shape * height) : 1;
    const alone: CharacterSnapshot = {
      id: WHO, name: "", color: "#94a3b8", expression: "", layers: [], placeholder: null, facing: "right",
      x: 0.5, y: 1 - (1 - FILLED) / 2, anchor_x: 0.5, anchor_y: 1, scale: (tall * FILLED) / SPRITE_HEIGHT,
      flip: false, z: 0, brightness: 1, speaking: false, model: props.model,
    };
    return {
      width, height, fit_mode: "letterbox", backdrop: null, video: null, characters: [alone],
      camera: { zoom: 1, x: 0, y: 0 }, effects: [],
    };
  };
  const stage = signal<{ turn: number; state: object | null }>({ turn: 0, state: null });
  const show = (snapshot: StageSnapshot | null) => {
    const state = snapshot && located({ snapshot, cues: [], instant: false }, props.file);
    stage.set({ turn: untracked(stage).turn + 1, state });
  };
  follow(snapshot, show);
  return (
    <View
      role="image"
      accessibilityLabel={props.accessibilityLabel}
      class={props.class ?? "flex-1"}
      onLayout={({ bounds }) => size.set({ width: Math.round(bounds.size.width), height: Math.round(bounds.size.height) })}
    >
      <GpuStage
        class="absolute inset-0"
        accessibilityElementsHidden
        stage={stage()}
        ahead={NOTHING}
        paused={false}
        calm={reduceMotion()}
        background=""
        effects={NONE}
        transitions={NONE}
        particles={NONE}
        speech={props.talking ? { mouths: {}, talking: WHO } : SILENCE}
        onLoaded={learned}
      />
    </View>
  );
}

const NOTHING: readonly string[] = [];
const NONE = {};
