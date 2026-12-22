import { type JSX, signal, View } from "nsh";

import type { Player } from "../player";
import { type Rect, StageRenderer, stageRect, type StageState } from "../stage/StageRenderer";
import { motion } from "../theme";
import { InterfaceFrame, Presence } from "../ui";
import { CallHost } from "./CallHost";
import { Choices } from "./Choices";
import { DialogueBox, DialoguePage } from "./Dialogue";
import { Ending } from "./Ending";
import { Hud } from "./Hud";
import { VideoScreen } from "./VideoScreen";

export interface StoryProps {
  player: Player;
  /** The room there is, in points. */
  width: number;
  height: number;
  /** A menu covers it: what moves by itself stands still. */
  paused?: boolean;
  /** Shown in place of the player's own stage, as while a character is dragged. */
  stage?: StageState | null;
  /** Over the stage and under what is read. */
  overStage?: JSX.Element;
  /** A picture of the game beside its script: there are no saves and no menus, and what opens them is only drawn. */
  rehearsal?: boolean;
}

/** Where the story's interface goes: on the stage, or over an upright window. */
export function storyRect(player: Player, width: number, height: number): Rect {
  if (height > width) return { x: 0, y: 0, width, height };
  const { stage } = player.game();
  return stageRect(width, height, stage.width / stage.height);
}

/** The story as it is played: the stage, and what is read and chosen on it. */
export function Story(props: StoryProps): JSX.Element {
  const { player } = props;
  const beat = () => player.view()?.beat;
  const frame = () => storyRect(player, props.width, props.height);
  const nvl = () => {
    const view = player.view();
    const reads = view?.beat.type === "line" || view?.beat.type === "choice" || view?.beat.type === "wait";
    return view?.mode === "nvl" && view.page.length > 0 && reads;
  };
  const adv = () => {
    const now = beat();
    return !nvl() && (now?.type === "line" || (now?.type === "choice" && now.prompt !== null));
  };
  const open = () => !player.hidden() && !player.staging();
  // Once the box was there its place is kept free: the values do not move with every beat.
  const taken = signal(0);
  return (
    <View class="absolute inset-0" style={{ pointerEvents: "box-none" }}>
      <StageRenderer
        state={props.stage ?? player.stage()}
        url={player.url}
        width={props.width}
        height={props.height}
        paused={props.paused}
      />
      {props.overStage}
      <VideoScreen player={player} rect={frame()} />
      <InterfaceFrame open picture={props.rehearsal} rect={frame()}>
        <Presence when={!player.hidden()} duration={motion.slow} class="absolute inset-0" open>
          <Hud player={player} taken={taken()} />
        </Presence>
        <Presence when={open() && nvl()} class="absolute inset-0" open>
          <DialoguePage player={player} rehearsal={props.rehearsal} />
        </Presence>
        <Presence when={open() && adv()} motion="rise" class="absolute inset-0" open>
          <DialogueBox player={player} rehearsal={props.rehearsal} onHeight={taken.set} />
        </Presence>
        <If when={open() && beat()?.type === "choice" && !nvl()}>
          <Choices player={player} rehearsal={props.rehearsal} />
        </If>
        <CallHost player={player} />
        <Ending player={player} />
      </InterfaceFrame>
    </View>
  );
}
