// The app the tests open: the whole player at a game of `host.params`, either
// a `scene` in a small game, or the `files` of a whole one in the folder `root`.

import { host, mount, setTheme, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Application, Window } from "nsh/desktop";
import { KurokoSession } from "kuroko/runtime";

import { ownParts } from "./parts";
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
  /** What lies beside the game, as if it were in a folder. */
  packs?: PackState[];
  /** It says where newer versions of it are. */
  updates?: boolean;
  /** Whether there is no room for anything. */
  full?: boolean;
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
      "ui:Sign": { kind: "ui", module: "./Sign.tsx", returns_schema: { type: "string" }, mock_return: "Mock" },
      "ui:Later": { kind: "ui", module: "./Later.tsx", returns_schema: { type: "string" }, mock_return: "Mock" },
      "logic:double": { kind: "logic", module: "./logic.ts", args_schema: { n: { type: "int" } }, returns_schema: { type: "int" }, mock_return: 0 },
    },
  }),
  "scenes/main.scene.md": scene!,
  ...more,
  ...Object.fromEntries(Object.entries(locales).map(([language, made]) => [`locales/${language}.json`, JSON.stringify(made)])),
};

const { api, ui } = collector();
api.screen("ui:Sign", (props) => (
  <View class="gap-2 bg-card p-4">
    <Text>Sign here</Text>
    <Button accessibilityLabel="Sign as Mio" onPress={() => props.complete("Mio")}>
      <Text>Mio</Text>
    </Button>
    <Button accessibilityLabel="Sign with a number" onPress={() => props.complete(7)}>
      <Text>7</Text>
    </Button>
  </View>
));
api.function("logic:double", ({ n }) => (n as number) * 2);

if (parts) ownParts(api);
if (broken) {
  const fails = () => {
    throw new Error("out of order");
  };
  for (const part of ["hud", "title", "dialogue", "choices", "menu"] as const) api[part](fails);
}

const heard = signal<string[]>([]);
const silent: Sound = {
  run(commands) {
    for (const command of commands as { op: string; key?: string; path?: string }[]) {
      if (command.op === "play_interface") heard.update((all) => [...all, command.path!.split("/").at(-1)!.replace(/\.\w+$/, "")]);
      if (command.op === "play_bgm") heard.update((all) => [...all, `music ${command.key!}`]);
      if (command.op === "stop_bgm" || command.op === "stop_all") heard.update((all) => [...all, "no music"]);
    }
  },
  configure() {},
  preload() {},
  voiceEnd: () => Promise.resolve(),
  dispose() {},
};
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
    <If when={listening}>
      <Text testID="heard" class="pointer-events-none absolute opacity-0">
        {heard().join(", ")}
      </Text>
    </If>
  </Window>
));
