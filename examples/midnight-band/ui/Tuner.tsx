import { signal, Text, View } from "nsh";
import { Button, Slider } from "nsh/base";
import type { CallProps } from "kuroko/ui";

type Station = "ship" | "music" | "numbers";

/** Where the stations are on the dial, and how far from there they can be heard. */
const STATIONS: readonly { station: Station; at: number; width: number }[] = [
  { station: "music", at: 830, width: 60 },
  { station: "ship", at: 1180, width: 50 },
  // Past the last number that is printed.
  { station: "numbers", at: 1665, width: 45 },
];
const [LOW, HIGH] = [540, 1700];
const NUMBERS = [600, 800, 1000, 1200, 1400, 1600];
const BARS = Array.from({ length: 12 }, (_, bar) => bar);

const WORDS = {
  en: {
    title: "The green receiver",
    dial: "Dial",
    strength: "Signal",
    stay: "Stay here",
    noise: "Noise",
    near: "Something is there. A little further, or a little back",
    ship: "A carrier hum, steady: the ship channel",
    music: ["A dance orchestra, very far away", "The orchestra, and rain on somebody's roof", "The same dance as on the first night"],
    numbers: ["Somebody is reading numbers", "Somebody is reading numbers, and they rise", "Six point one. Six point one"],
  },
  "zh-CN": {
    title: "绿色接收机",
    dial: "旋钮",
    strength: "信号",
    stay: "停在这里",
    noise: "噪声",
    near: "那里有什么。再过去一点，或者回来一点",
    ship: "平稳的载波声：船舶频道",
    music: ["一支舞曲乐队，非常遥远", "那支乐队，还有落在谁家屋顶上的雨", "还是第一夜的那支舞曲"],
    numbers: ["有人在念数字", "有人在念数字，越念越高", "六点一。六点一"],
  },
};

/** The dial of the old receiver. Whoever stops at a station hears it, and the story goes where that leads. */
export default function Tuner(props: CallProps) {
  const words = () => (props.language.startsWith("zh") ? WORDS["zh-CN"] : WORDS.en);
  const night = Math.min(Math.max(Number(props.args.night) || 1, 1), 3) - 1;
  const at = signal(1010);
  const nearest = () => {
    const heard = STATIONS.map(({ station, at: place, width }) => ({ station, strength: Math.max(0, 1 - Math.abs(at() - place) / width) }));
    return heard.reduce((best, one) => (one.strength > best.strength ? one : best));
  };
  /** From 0 to 1: a station is heard from 0.5 on. */
  const strength = () => nearest().strength;
  const found = () => (strength() >= 0.5 ? nearest().station : null);
  const caption = () => {
    const station = found();
    if (station === null) return strength() > 0 ? words().near : words().noise;
    return station === "ship" ? words().ship : words()[station][night]!;
  };
  // A controller turns the dial with its left and right.
  const dial = props.reach(() => {}, {
    slide: (by) => at.set(Math.min(HIGH, Math.max(LOW, at() + by * 20))),
    label: () => words().dial,
    // What is heard there tells more than the number.
    state: () => `${at()}. ${caption()}`,
  });
  const stay = props.reach(() => props.complete(found() ?? "static"), { label: () => words().stay });
  const ring = "outline-2 outline-offset-2 outline-ring";
  const place = (value: number) => `${((value - LOW) / (HIGH - LOW)) * 100}%` as const;

  return (
    <View class="w-180 gap-7 rounded-(--radius-lg) border border-border bg-card p-9 shadow-xl">
      <View class="flex-row items-end justify-between">
        <Text role="header" class="text-xl font-semibold text-card-foreground">
          {words().title}
        </Text>
        <View role="image" accessibilityLabel={`${words().strength}: ${Math.round(strength() * 100)}%`} class="h-8 flex-row items-end gap-1">
          {BARS.map((bar) => (
            <View
              class={`w-1.5 rounded-full transition-colors duration-120 ${strength() * BARS.length > bar ? "bg-primary" : "bg-muted"}`}
              style={{ height: 8 + bar * 2 }}
            />
          ))}
        </View>
      </View>

      <View {...dial.props} class={`gap-1 rounded-(--radius) ${dial.marked() ? ring : ""}`}>
        <View class="relative h-12">
          {NUMBERS.map((number) => (
            <View class="absolute top-0 w-16 items-center gap-1" style={{ left: place(number), transform: [{ translateX: -32 }] }}>
              <Text class="text-base text-muted-foreground tabular-nums">{number}</Text>
              <View class="h-3 w-px bg-muted-foreground" />
            </View>
          ))}
        </View>
        <Slider
          ref={(dial) => queueMicrotask(() => dial.focus())}
          accessibilityLabel={words().dial}
          value={at()}
          min={LOW}
          max={HIGH}
          step={5}
          onChange={({ value }) => typeof value === "number" && at.set(value)}
          class="w-full"
          trackClass="h-11 justify-center"
          indicatorClass="h-1 rounded-full bg-muted"
          rangeClass="bg-transparent"
          thumbClass="h-11 w-2 rounded-full bg-primary shadow-sm transition-transform duration-120 active:scale-110 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-ring motion-reduce:active:scale-100"
        />
      </View>

      <View class="flex-row items-center justify-between gap-6">
        <Text accessibilityLiveRegion="polite" class={`min-w-0 flex-1 text-lg ${found() === null ? "text-muted-foreground" : "text-card-foreground"}`}>
          {caption()}
        </Text>
        <Button
          {...stay.props}
          onPress={stay.press}
          class={`h-12 items-center justify-center rounded-(--radius) bg-primary px-6 transition duration-120 hover:bg-primary/90 active:scale-97 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:active:scale-100 ${stay.marked() ? ring : ""}`}
        >
          <Text class="text-base font-medium text-primary-foreground">{words().stay}</Text>
        </Button>
      </View>
    </View>
  );
}
