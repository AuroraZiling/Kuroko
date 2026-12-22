import { type JSX, Scroll, signal, Text, View } from "nsh";
import { revealPath } from "nsh/desktop";
import { StudioProject } from "kuroko/studio";

import { pickFolder } from "../files";
import { remember, settings } from "../settings";
import type { Studio } from "../studio";
import { Button, complain, counted, Field, Icon, type IconName, Section, TextInput } from "../ui";

const TARGETS: { [target: string]: { title: string; hint: string; icon: IconName } } = {
  web: { title: "Web", hint: "A folder for any web server, or a page on itch.io.", icon: "globe" },
  windows: { title: "Windows", hint: "A folder with the game's program in it.", icon: "screen" },
  macos: { title: "macOS", hint: "An application.", icon: "screen" },
  linux: { title: "Linux", hint: "A folder with the game's program in it.", icon: "screen" },
};

/** `Report` of `kuroko-tools`. */
interface Report {
  ok: boolean;
  out: string;
  entry: string;
  files: number;
  bytes: number;
  diagnostics?: { message: string; file: string }[];
}

const size = (bytes: number) => (bytes < 1e6 ? `${Math.ceil(bytes / 1000)} kB` : `${(bytes / 1e6).toFixed(1)} MB`);

/** What the game is called, and the game as files that others can play. */
export function ExportPanel(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const manifest = () => studio.snapshot().manifest;
  /** One export at a time: they build into the same folders. */
  const working = signal<string | null>(null);
  return (
    <Scroll class="flex-1">
      <View class="gap-7 px-4 py-4">
        <Section title="The game">
          <View class="gap-2.5">
            <Field layout="row" label="Title">
              <TextInput
                label="Title of the game"
                value={manifest().title}
                onChange={(title) => title.trim() !== "" && studio.setManifest(["title"], title.trim())}
              />
            </Field>
            <Field layout="row" label="Version">
              <TextInput label="Version" value={manifest().version} onChange={(version) => studio.setManifest(["version"], version.trim())} />
            </Field>
          </View>
        </Section>
        <Section title="Export" hint="Everything the game needs, ready to give away.">
          <View class="gap-2.5">
            <Each of={StudioProject.targets()} key={(target) => target}>
              {(target) => (
                <Target
                  studio={studio}
                  target={target()}
                  busy={working() !== null}
                  onWork={(on) => working.set(on ? target() : null)}
                />
              )}
            </Each>
          </View>
        </Section>
      </View>
    </Scroll>
  );
}

interface TargetProps {
  studio: Studio;
  target: string;
  busy: boolean;
  onWork: (on: boolean) => void;
}

function Target(props: TargetProps): JSX.Element {
  const { studio, target } = props;
  const { title, hint, icon } = TARGETS[target] ?? { title: target, hint: "", icon: "export" };
  const doing = signal<string | null>(null);
  const report = signal<Report | null>(null);
  const game = () => studio.snapshot().folder;
  const folder = () => settings().exports[game()]?.[target] ?? `${game()}/dist/${target}`;

  const run = async () => {
    if (!studio.save()) return complain("The game was not exported", "Some changes could not be saved.");
    props.onWork(true);
    doing.set("Getting ready");
    report.set(null);
    try {
      report.set((await studio.project.export(target, folder(), (what) => doing.set(what))) as Report);
    } catch (error) {
      complain("The game was not exported", error);
    } finally {
      doing.set(null);
      props.onWork(false);
    }
  };
  const elsewhere = async () => {
    const chosen = await pickFolder(`Where to export for ${title}`, "Export here", folder());
    if (chosen === null) return;
    const { exports } = settings();
    remember({ exports: { ...exports, [game()]: { ...exports[game()], [target]: chosen } } });
  };
  const place = () => folder().replace(`${game()}/`, "");
  return (
    <View class="gap-3 rounded-(--radius-card) border border-border bg-card p-3">
      <View class="flex-row items-center gap-3">
        <Icon name={icon} class="tint-muted-foreground" />
        <View class="flex-1 gap-0.5">
          <Text class="text-sm font-semibold text-foreground">{title}</Text>
          <Text class="text-xs leading-4 text-muted-foreground">{hint}</Text>
        </View>
        <Button variant="primary" size="sm" disabled={props.busy} onPress={() => void run()}>{`Export for ${title}`}</Button>
      </View>
      <View class="flex-row items-center gap-2">
        <Text class="truncate flex-1 font-mono text-xs text-faint">{place()}</Text>
        <Button variant="ghost" size="sm" disabled={props.busy} onPress={() => void elsewhere()}>Another folder…</Button>
      </View>
      <If when={doing()}>
        {(what) => (
          <View accessibilityLiveRegion="polite" class="gap-2">
            <View class="h-1 overflow-hidden rounded-full bg-muted">
              <View class="h-full w-1/3 animate-pulse rounded-full bg-accent motion-reduce:animate-none" />
            </View>
            <Text class="text-xs text-muted-foreground">{what()}</Text>
          </View>
        )}
      </If>
      <If when={report()}>
        {(done) => (
          <View accessibilityLiveRegion="polite" class="flex-row items-center gap-2 border-t border-border pt-3">
            <Icon name={done().ok ? "check" : "error"} size="sm" class={done().ok ? "tint-success" : "tint-destructive"} />
            <Text class="flex-1 text-xs leading-4 text-foreground">
              {done().ok
                ? `Exported: ${counted(done().files, "file")}, ${size(done().bytes)}`
                : `${counted(done().diagnostics?.length ?? 0, "problem")} to solve first: ${done().diagnostics?.[0]?.message ?? ""}`}
            </Text>
            <If when={done().ok}>
              <Button
                size="sm"
                icon="folder"
                onPress={() => void revealPath(done().out).catch((error: unknown) => complain("The folder was not shown", error))}
              >
                Show it
              </Button>
            </If>
          </View>
        )}
      </If>
    </View>
  );
}
