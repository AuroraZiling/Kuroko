import {
  type AnimatedNode,
  type AnimatedValue,
  Animated,
  cleanup,
  createAnimatedValue,
  type JSX,
  reduceMotion,
  Text,
  type TextShadowLayer,
  View,
} from "nsh";

import { familyOf } from "../fonts";
import type { TextRun } from "../runtime/protocol";
import { joined, type Unit, units, whole } from "../text";
import type { Typewriter } from "../typewriter";
import { FrameContext } from "../ui/frame";

/** What the words have beside their size and color. */
export interface TextLook {
  /** Another font than the interface's, as `fontFamily` takes it. */
  font?: string;
  /** The fonts `{font=<name>}` names, as the theme has them. Without them all words stay in one. */
  fonts?: Readonly<Record<string, string>>;
  /** The size of words the shadow and the outline are made for. Smaller and larger ones have them in proportion. */
  base?: number;
  shadow?: TextShadowLayer;
  /** A line around each letter. */
  outline?: { color: string; width: number };
}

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
  look?: TextLook;
  /**
   * Hears a press on a word of the glossary. `shown` is false for one the typewriter has yet to write. Without it such a
   * word looks like the others.
   */
  onTerm?: (key: string, shown: boolean) => void;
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

/** Letters that are written from the right. */
const FROM_RIGHT = /[\p{Script=Arabic}\p{Script=Hebrew}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Nko}]/u;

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

/** Where the words lie again for their outline. Each casts one more of itself to the other side, as a shadow. */
const RING = [
  [-1, 0],
  [0, -1],
  [-Math.SQRT1_2, -Math.SQRT1_2],
  [Math.SQRT1_2, -Math.SQRT1_2],
] as const;

/**
 * One paragraph. It is laid out whole and never again: the typewriter only turns the visibility of its characters, so
 * no word moves to another line while it is written.
 */
export function RichText(props: RichTextProps): JSX.Element {
  const scale = () => props.size / (props.look?.base ?? props.size);
  const shadow = () => props.look?.shadow && scaled(props.look.shadow, scale());
  const font = () => props.look?.font;
  // NSH draws no outlines: the same words lie behind these in the outline's color, a little to every side.
  const under = ({ color, width }: { color: string; width: number }, x: number, y: number, cast: TextShadowLayer) => (
    <View class="absolute inset-0" accessibilityElementsHidden style={{ transform: [{ translateX: x * width }, { translateY: y * width }] }}>
      <Words
        {...props}
        end={null}
        onTerm={undefined}
        ink={color}
        away={{ x: x * width, y: y * width }}
        look={{ font: font(), fonts: props.look?.fonts, shadow: cast }}
      />
    </View>
  );
  return (
    <If when={props.look?.outline} else={<Words {...props} look={{ font: font(), fonts: props.look?.fonts, shadow: shadow() }} />}>
      {(outline) => {
        const line = () => ({ color: outline().color, width: outline().width * scale() });
        const ring = (x: number, y: number) => {
          const { color, width } = line();
          return under(line(), x, y, { x: -2 * x * width, y: -2 * y * width, blur: 0, color });
        };
        return (
          <View>
            {shadow() && under(line(), 0, 0, shadow()!)}
            {RING.map(([x, y]) => ring(x, y))}
            <Words {...props} look={{ font: font(), fonts: props.look?.fonts }} />
          </View>
        );
      }}
    </If>
  );
}

const scaled = (shadow: TextShadowLayer, by: number): TextShadowLayer => ({
  ...shadow,
  x: (shadow.x ?? 0) * by,
  y: (shadow.y ?? 0) * by,
  blur: (shadow.blur ?? 0) * by,
});

/** How large a reading is beside the letters it stands over. */
const NOTE = 0.5;

interface WordsProps extends RichTextProps {
  /** All of them are in it if there is one, whatever colors the writer gave them. */
  ink?: string;
  /** How far these lie from the words they are the outline of. */
  away?: { x: number; y: number };
}

/** How a word looks that can be looked up. */
const TERM = "underline decoration-dotted underline-offset-4 hover:decoration-solid";

/** The words once. */
function Words(props: WordsProps) {
  const list = props.typewriter?.units ?? units(props.runs);
  const visible = (index: number) => props.typewriter?.shown(index) ?? true;
  const moves = props.runs.some((run) => run.wave || run.shake) && !reduceMotion();
  const waves = moves ? useClock(WAVE_MS) : null;
  const shakes = moves ? useClock(SHAKE_MS) : null;
  const sizeOf = (run: TextRun) => props.size * (run.size ?? 1);
  const colorOf = (run: TextRun) => {
    const color = props.ink ?? run.color;
    return color ? { color } : {};
  };
  /** The weight, the slant and the font the writer gave a run. */
  const drawnAs = (run: TextRun) => {
    const font = run.font === undefined ? undefined : props.look?.fonts?.[run.font];
    return {
      ...(run.bold ? { fontWeight: 700 as const } : {}),
      ...(run.italic ? { fontStyle: "italic" as const } : {}),
      ...(font === undefined ? {} : { fontFamily: familyOf(font) }),
    };
  };
  const frame = FrameContext();
  const isTerm = (run: TextRun) => run.term !== undefined && props.onTerm !== undefined;
  /** What makes a word of the glossary one that can be pressed. */
  const leads = (run: TextRun, first: number) =>
    isTerm(run)
      ? ({ role: "link", focusable: !frame().picture, onPress: () => props.onTerm?.(run.term!, visible(first)) } as const)
      : {};
  /** What text in a box of its own does not take from the paragraph. */
  const look = () => ({
    ...(props.look?.font ? { fontFamily: props.look.font } : {}),
    ...(props.look?.shadow ? { textShadow: [props.look.shadow] } : {}),
  });

  const letter = ({ unit, index }: Piece["units"][number]) => {
    const size = sizeOf(unit.run);
    const steps = [];
    if (unit.run.wave && waves !== null) steps.push({ translateY: wave(waves, index, size) });
    if (unit.run.shake && shakes !== null) {
      steps.push({ translateX: shake(shakes, index, size, 0) }, { translateY: shake(shakes, index, size, 1) });
    }
    return (
      <View style={{ visibility: visible(index) ? "visible" : "hidden", transform: steps }}>
        <Text class={`${props.color} ${isTerm(unit.run) ? TERM : ""}`} style={{ ...look(), ...drawnAs(unit.run), fontSize: size, ...colorOf(unit.run) }}>
          {unit.text}
        </Text>
      </View>
    );
  };

  const piece = ({ kind, units: parts }: Piece): JSX.Element => {
    const { run } = parts[0]!.unit;
    const style = () => ({
      ...drawnAs(run),
      ...colorOf(run),
      ...(run.size ? { fontSize: sizeOf(run) } : {}),
    });
    if (kind === "word") {
      const name = parts.map(({ unit }) => unit.text).join("");
      // Letters that hang together move as one.
      const boxes = joined(name) ? [{ unit: { ...parts[0]!.unit, text: name }, index: parts[0]!.index }] : parts;
      return (
        <View
          {...leads(run, parts[0]!.index)}
          accessibilityLabel={isTerm(run) ? name : undefined}
          class="flex-row"
          style={{ direction: FROM_RIGHT.test(name) ? "rtl" : "ltr" }}
        >
          {boxes.map(letter)}
        </View>
      );
    }
    if (kind === "ruby") {
      const { unit, index } = parts[0]!;
      const size = () => sizeOf(run);
      const small = () => ({
        ...look(),
        ...drawnAs(run),
        ...(props.look?.shadow ? { textShadow: [scaled(props.look.shadow, NOTE)] } : {}),
        ...colorOf(run),
        fontSize: size() * NOTE,
        lineHeight: size() * 0.6,
      });
      // Its outline is as fine as its letters: it lies less far away than that of the words.
      const back = () => (props.away ? [{ translateX: props.away.x * (NOTE - 1) }, { translateY: props.away.y * (NOTE - 1) }] : []);
      return (
        <View
          {...leads(run, index)}
          accessibilityLabel={isTerm(run) ? unit.text : undefined}
          class="items-center"
          style={{ visibility: visible(index) ? "visible" : "hidden" }}
        >
          <Text class={`${props.color} ${isTerm(run) ? TERM : ""}`} style={{ ...look(), ...drawnAs(run), ...colorOf(run), fontSize: size() }}>
            {unit.text}
          </Text>
          {/* As wide as the note, but no taller than nothing. */}
          <View class="invisible h-0 overflow-hidden" accessibilityElementsHidden>
            <Text class={props.color} style={small()}>{run.ruby}</Text>
          </View>
          <View class="absolute items-center" style={{ bottom: "100%", marginBottom: -size() * 0.22, transform: back() }}>
            <Text class={props.color} style={small()}>{run.ruby}</Text>
          </View>
        </View>
      );
    }
    // NSH joins neighbors of one look and measures a text again when the joints move, which each character that shows
    // would do. A hair of the thickness of a line under them keeps neighbors apart, so the text is measured once.
    const term = isTerm(run) ? TERM : undefined;
    if (props.typewriter === undefined) {
      return (
        <Text {...leads(run, parts[0]!.index)} class={term} style={style()}>
          {parts.map(({ unit }) => unit.text).join("")}
        </Text>
      );
    }
    return (
      <Text {...leads(run, parts[0]!.index)} class={term} style={style()}>
        {whole(parts).map(({ text, index }, at) => (
          <Text style={{ visibility: visible(index) ? "visible" : "hidden", textDecorationThickness: 1 + (at % 2) / 100 }}>{text}</Text>
        ))}
      </Text>
    );
  };

  return (
    <Text
      class={`${props.color} ${props.class ?? ""}`}
      style={{ ...look(), fontSize: props.size, lineHeight: props.size * props.lineHeight, ...(props.ink ? { color: props.ink } : {}) }}
    >
      {pieces(list).map(piece)}
      {props.end}
    </Text>
  );
}

