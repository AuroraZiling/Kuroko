import { type AnimatedNode, type AnimatedValue, Animated, cleanup, createAnimatedValue, type JSX, reduceMotion, Text, View } from "nsh";

import type { TextRun } from "../runtime/protocol";
import { type Unit, units } from "../text";
import type { Typewriter } from "../typewriter";

export interface RichTextProps {
  runs: readonly TextRun[];
  /** Reveals the text; without it everything shows. */
  typewriter?: Typewriter;
  size: number;
  lineHeight: number;
  /** The text's color, as a `text-*` class. */
  color: string;
  class?: string;
  /** What follows the last character. */
  end?: JSX.Element;
}

const WAVE_MS = 1100;
const SHAKE_MS = 420;
/** Letters per wave. */
const WAVELENGTH = 9;

/** A stretch of text that is drawn one way, and the units in it. */
interface Piece {
  kind: "plain" | "word" | "space" | "ruby";
  units: { unit: Unit; index: number }[];
}

/** Cuts a line where its drawing changes. A word of moving letters is one box, so that it never breaks across lines. */
function pieces(list: readonly Unit[]): Piece[] {
  const result: Piece[] = [];
  list.forEach((unit, index) => {
    const moving = unit.run.wave || unit.run.shake;
    const kind = unit.run.ruby !== undefined ? "ruby" : !moving ? "plain" : /^\s+$/.test(unit.text) ? "space" : "word";
    const last = result.at(-1);
    const joins =
      last !== undefined &&
      last.kind === kind &&
      kind !== "ruby" &&
      last.units[0]!.unit.run === unit.run &&
      // Between ideographs a line may break.
      !(kind === "word" && /[\u2e80-\u9fff\uac00-\ud7af\uff00-\uffef]/.test(unit.text));
    if (joins) last.units.push({ unit, index });
    else result.push({ kind, units: [{ unit, index }] });
  });
  return result;
}

/** The clock the moving letters of one line share. */
function useClock(ms: number): AnimatedValue {
  const clock = createAnimatedValue(0);
  const loop = Animated.loop(Animated.timing(clock, { toValue: 1, duration: ms, easing: "linear" }));
  void loop.start();
  cleanup(() => loop.stop());
  return clock;
}

const STEPS = 12;
const at = Array.from({ length: STEPS + 1 }, (_, i) => i / STEPS);

function wave(clock: AnimatedValue, index: number, size: number): AnimatedNode {
  const height = (t: number) => Math.sin((t - index / WAVELENGTH) * 2 * Math.PI) * size * 0.14;
  return clock.interpolate({ inputRange: at, outputRange: at.map(height) });
}

function shake(clock: AnimatedValue, index: number, size: number, axis: number): AnimatedNode {
  const jitter = (step: number) => {
    const turn = Math.sin((step % STEPS) * 12.9898 + index * 78.233 + axis * 37.719) * 43758.5453;
    return (turn - Math.floor(turn) - 0.5) * size * 0.11;
  };
  return clock.interpolate({ inputRange: at, outputRange: at.map((_, step) => jitter(step)) });
}

/**
 * One paragraph. It is laid out whole and never again: the typewriter only turns the visibility of its characters, so
 * no word moves to another line while it is written.
 */
export function RichText(props: RichTextProps) {
  const list = props.typewriter?.units ?? units(props.runs);
  const visible = (index: number) => props.typewriter?.shown(index) ?? true;
  const moves = props.runs.some((run) => run.wave || run.shake) && !reduceMotion();
  const waves = moves ? useClock(WAVE_MS) : null;
  const shakes = moves ? useClock(SHAKE_MS) : null;
  const sizeOf = (run: TextRun) => props.size * (run.size ?? 1);

  const letter = ({ unit, index }: Piece["units"][number]) => {
    const size = sizeOf(unit.run);
    const steps = [];
    if (unit.run.wave && waves !== null) steps.push({ translateY: wave(waves, index, size) });
    if (unit.run.shake && shakes !== null) {
      steps.push({ translateX: shake(shakes, index, size, 0) }, { translateY: shake(shakes, index, size, 1) });
    }
    return (
      <View style={{ visibility: visible(index) ? "visible" : "hidden", transform: steps }}>
        <Text class={props.color} style={{ fontSize: size, ...(unit.run.color ? { color: unit.run.color } : {}) }}>
          {unit.text}
        </Text>
      </View>
    );
  };

  const piece = ({ kind, units: parts }: Piece): JSX.Element => {
    const { run } = parts[0]!.unit;
    const style = {
      ...(run.color ? { color: run.color } : {}),
      ...(run.size ? { fontSize: sizeOf(run) } : {}),
    };
    if (kind === "word") return <View class="flex-row">{parts.map(letter)}</View>;
    if (kind === "ruby") {
      const { unit, index } = parts[0]!;
      const size = sizeOf(run);
      const note = <Text class={props.color} style={{ ...style, fontSize: size * 0.5, lineHeight: size * 0.6 }}>{run.ruby}</Text>;
      return (
        <View class="items-center" style={{ visibility: visible(index) ? "visible" : "hidden" }}>
          <Text class={props.color} style={{ ...style, fontSize: size }}>{unit.text}</Text>
          {/* As wide as the note, but no taller than nothing. */}
          <View class="invisible h-0 overflow-hidden" accessibilityElementsHidden>{note}</View>
          <View class="absolute items-center" style={{ bottom: "100%", marginBottom: -size * 0.22 }}>
            <Text class={props.color} style={{ ...style, fontSize: size * 0.5, lineHeight: size * 0.6 }}>{run.ruby}</Text>
          </View>
        </View>
      );
    }
    // NSH joins neighbors of one look and measures a text again when the joints move, which each character that shows
    // would do. The thickness of a line nobody draws keeps neighbors apart, so the text is measured once.
    if (props.typewriter === undefined) return <Text style={style}>{parts.map(({ unit }) => unit.text).join("")}</Text>;
    return (
      <Text style={style}>
        {parts.map(({ unit, index }) => (
          <Text style={{ visibility: visible(index) ? "visible" : "hidden", textDecorationThickness: 1 + (index % 2) }}>
            {unit.text}
          </Text>
        ))}
      </Text>
    );
  };

  return (
    <Text class={`${props.color} ${props.class ?? ""}`} style={{ fontSize: props.size, lineHeight: props.size * props.lineHeight }}>
      {pieces(list).map(piece)}
      {props.end}
    </Text>
  );
}

