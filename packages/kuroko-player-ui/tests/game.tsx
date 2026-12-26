// The app the tests open: the whole player at a game of `host.params`, either
// a `scene` in a small game, or the `files` of a whole one in the folder `root`.

import { host, mount, setTheme, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Application, Window } from "nsh/desktop";
import { KurokoSession } from "kuroko/runtime";

import Tuner from "../../../examples/midnight-band/ui/Tuner";
import { ownParts } from "./parts";
import type { PadEvent } from "../src/pad/buttons";
import type { CallProps, NamedAsset } from "../src/runtime/game-ui";
import type { SpeechSource } from "../src/voicing/source";
import type { PackState } from "../src/runtime/protocol";
import { collector, DEVICE_LANGUAGES, gameTheme, Player, PlayerView, type Session, type Sound, speak, STAND_INS } from "../src/index";

const {
  scene,
  files: whole,
  more = {},
  root,
  manifest,
  assets = [],
  theme,
  locales = {},
  hosted = false,
  parts = false,
  broken = false,
  listening = false,
  packs = [],
  updates = false,
  full = false,
  speaks = false,
  voiced = false,
} = host.params as {
  scene?: string;
  files?: Record<string, string>;
  /** Files of the small game, beside its own or in their place. */
  more?: Record<string, string>;
  root?: string;
  manifest?: object;
  assets?: string[];
  theme?: object;
  /** Translations by language. */
  locales?: Record<string, object>;
  /** The player is a part of another app, which has a bar at the top and runs nothing of the game's own. */
  hosted?: boolean;
  /** The game brings every part of the player itself. */
  parts?: boolean;
  /** They all fail. */
  broken?: boolean;
  /** The music and the interface's sounds that are played stand in a text, `id:heard`. */
  listening?: boolean;
  /** Voices take five seconds, and what the mouths on the stage follow stands in a text, `id:speech`. */
  voiced?: boolean;
  /** What lies beside the game, as if it were in a folder. */
  packs?: PackState[];
  /** It says where newer versions of it are. */
  updates?: boolean;
  /** Whether there is no room for anything. */
  full?: boolean;
  /** The device can read aloud: what it said stands in a text, `id:said`, with `…` where it was cut. */
  speaks?: boolean;
};

const files = whole ?? {
  "kuroko.json": JSON.stringify({
    schema_version: 1,
    id: "com.example.test",
    title: "Test Game",
    version: "1.0.0",
    entry_scene: "main",
    variables: { name: { type: "string", default: "Yuma" }, love: { type: "int", default: 0 } },
    ...manifest,
  }),
  "theme.json": JSON.stringify(theme ?? { hud: { enabled: true, items: [{ label: "Love", expr: "love" }] } }),
  "characters/rin.yaml": 'id: rin\nname: Rin\ntheme_color: "#f472b6"\nexpressions:\n  normal:\n    placeholder: "A work apron"\n  shy:\n    placeholder: "Turned away"\n',
  "ui/extensions.json": JSON.stringify({
    calls: {
      "ui:Sign": {
        kind: "ui",
        module: "./Sign.tsx",
        returns_schema: { type: "string" },
        mock_return: "Mock",
        collections: { seals: { fields: { name: { type: "string", localized: true }, mark: { type: "asset", kind: "ui" } } } },
      },
      "ui:Later": { kind: "ui", module: "./Later.tsx", returns_schema: { type: "string" }, mock_return: "Mock" },
      "logic:double": { kind: "logic", module: "./logic.ts", args_schema: { n: { type: "int" } }, returns_schema: { type: "int" }, mock_return: 0 },
    },
  }),
  "scenes/main.scene.md": scene!,
  ...more,
  ...Object.fromEntries(Object.entries(locales).map(([language, made]) => [`locales/${language}.json`, JSON.stringify(made)])),
};

/** A button of the game's own that a controller can go to. */
function Reachable(props: CallProps) {
  const { props: reached, press, marked } = props.reach(() => props.complete("Pad"), { label: () => "Sign with the controller" });
  return (
    <Button {...reached} accessibilityLabel="Sign with the controller" onPress={press}>
      <Text>{marked() ? "[Pad]" : "Pad"}</Text>
    </Button>
  );
}

/** What the screen of the game reads of its own, as the types that kuroko writes for it say. */
interface Seal {
  id: string;
  name: string;
  mark: NamedAsset;
}
const seals = (props: CallProps) => (props.records as unknown as (collection: string) => readonly Seal[])("seals");

const { api, ui } = collector();
api.screen("ui:Sign", (props) => (
  <View class="gap-2 bg-card p-4">
    <Text>{`Sign here${props.asset("bg", "room") === null ? "" : " on the picture"}`}</Text>
    <Button accessibilityLabel="Sign as Mio" onPress={() => props.complete("Mio")}>
      <Text>Mio</Text>
    </Button>
    <Reachable {...props} />
    {seals(props).map((seal) => (
      <Text>{`${seal.id}: ${seal.name}${seal.mark.src === null ? " (no picture)" : ""}`}</Text>
    ))}
    <Button accessibilityLabel="Sign with a number" onPress={() => props.complete(7)}>
      <Text>7</Text>
    </Button>
  </View>
));
api.screen("ui:Tuner", Tuner as never);
api.function("logic:double", ({ n }) => (n as number) * 2);

if (parts) ownParts(api);
if (broken) {
  const fails = () => {
    throw new Error("out of order");
  };
  for (const part of ["hud", "title", "dialogue", "bubble", "chat", "choices", "menu"] as const) api[part](fails);
}

const heard = signal<string[]>([]);
/** The voice that plays: whose it is, and what to do once it is over. */
let voice: { of: string; end: () => void } | null = null;
const hush = () => voice?.end();
const utter = (of: string) => {
  hush();
  const late = setTimeout(() => hush(), 5000);
  let over!: () => void;
  const end = new Promise<void>((resolve) => (over = resolve));
  voice = {
    of,
    end: () => {
      clearTimeout(late);
      voice = null;
      over();
    },
  };
  ended = end;
};
let ended: Promise<void> = Promise.resolve();
const silent: Sound = {
  run(commands) {
    for (const command of commands as { op: string; character?: string }[]) {
      if (voiced && command.op === "play_voice") utter(command.character!);
      if (["advance", "stop_voice", "stop_all"].includes(command.op)) hush();
    }
    for (const command of commands as { op: string; key?: string; path?: string }[]) {
      if (command.op === "play_interface") heard.update((all) => [...all, command.path!.split("/").at(-1)!.replace(/\.\w+$/, "")]);
      if (command.op === "play_bgm") heard.update((all) => [...all, `music ${command.key!}`]);
      if (command.op === "stop_bgm" || command.op === "stop_all") heard.update((all) => [...all, "no music"]);
    }
  },
  configure() {},
  preload() {},
  voiceEnd: () => ended,
  mouths: () => (voice === null ? {} : { [voice.of]: 0.9 }),
  dispose() {},
};
const said = signal<string[]>([]);
/** Takes 10 ms for each letter. */
const speech: SpeechSource = (() => {
  let cut = () => {};
  return {
    open: () =>
      Promise.resolve([
        { id: "ann", name: "Ann", language: "en-US" },
        { id: "ben", name: "Ben", language: "en-GB" },
        { id: "rei", name: "Rei", language: "ja-JP" },
      ]),
    say(text, { language, voice, speed }) {
      cut();
      const manner = `${language}${voice === null ? "" : ` ${voice}`}${speed === 1 ? "" : ` ${speed}`}`;
      said.update((all) => [...all, `${manner}| ${text}`]);
      return new Promise((over) => {
        const end = setTimeout(() => {
          cut = () => {};
          over();
        }, text.length * 10);
        cut = () => {
          cut = () => {};
          clearTimeout(end);
          said.update((all) => [...all.slice(0, -1), `${all.at(-1)}…`]);
          over();
        };
      });
    },
    stop: () => cut(),
  };
})();
const alone = new KurokoSession(JSON.stringify({ format: 1, files, assets })) as unknown as Session;
const session = new Proxy(alone, {
  get(session, key: keyof Session) {
    if (key === "game") return { ...session.game, packs, updates };
    if (key === "keepPacks" && full) return () => Promise.reject(new Error("the disk is full"));
    const value = session[key];
    return typeof value === "function" ? value.bind(session) : value;
  },
});
setTheme(gameTheme(session.game.theme));
const player = new Player({
  session,
  sound: silent,
  url: (path) => (root ?? "file:///") + path,
  custom: hosted ? STAND_INS : ui,
  languages: DEVICE_LANGUAGES,
  onLanguage: speak,
  pads: { listen: (hear) => host.on("pad", (event) => hear(event as PadEvent)) },
  speech: speaks ? speech : undefined,
  quit: () => heard.update((all) => [...all, "quit"]),
  // The pictures of a small game do not exist.
  ...(root === undefined ? { loadImage: () => Promise.resolve() } : {}),
});
void player.open();
Application.on("quit", () => player.leave());

const away = signal(false);
const bar = () => (
  <View class="h-10 bg-card">
    <Button onPress={() => away.set(true)}>
      <Text>{away() ? "Gone" : "Leave the game"}</Text>
    </Button>
  </View>
);

mount(() => (
  <Window id="main" defaultSize={{ width: 1280, height: 720 }}>
    <If when={hosted} else={<PlayerView player={player} ownWindow />}>
      {bar()}
      <PlayerView player={player} bar={bar} />
    </If>
    <If when={speaks}>
      <Text testID="said" class="pointer-events-none absolute opacity-0">
        {said().join("\n")}
      </Text>
    </If>
    <If when={voiced}>
      <Text testID="speech" class="pointer-events-none absolute opacity-0">
        {JSON.stringify(player.speech())}
      </Text>
    </If>
    <If when={listening}>
      <Text testID="heard" class="pointer-events-none absolute opacity-0">
        {heard().join(", ")}
      </Text>
    </If>
  </Window>
));
