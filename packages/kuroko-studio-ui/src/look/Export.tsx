import { type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";
import { StudioProject } from "kuroko/studio";

import { pickFolder } from "../files";
import { problemsOf } from "../script/Problems";
import { remember, settings } from "../settings";
import { Cover } from "../shell/Cover";
import { openChecks } from "../shell/diagnosis";
import type { ChecksPart, Studio } from "../studio";
import { Button, counted, Field, Icon, type IconName, RING, Switch, TextInput, Tooltip } from "../ui";
import { t, tn, told } from "../words";
import { type Exports, leftOut, nextStep, outcome, showFolder, TARGETS, weights } from "./exports";

export interface ExportPanelProps {
  studio: Studio;
  exports: Exports;
  /** The writer goes to something else in the window. */
  onLeave: () => void;
}

/** What the game is called, whether it is ready, and the game as files that others can play. */
export function ExportPanel(props: ExportPanelProps): JSX.Element {
  const { studio, exports } = props;
  return (
    <View class="gap-4">
      <About studio={studio} onLeave={props.onLeave} />
      <Ready studio={studio} onLeave={props.onLeave} />
      <Files studio={studio} />
      <View class="gap-2.5">
        <Each of={StudioProject.targets()} key={(target) => target}>
          {(target) => <Target studio={studio} exports={exports} target={target()} />}
        </Each>
      </View>
    </View>
  );
}

/** The game as players find it: its cover, its title, its version. */
function About(props: { studio: Studio; onLeave: () => void }): JSX.Element {
  const { studio } = props;
  const manifest = () => studio.snapshot().manifest;
  const picture = () => studio.snapshot().assets.find(({ kind, key }) => kind === "bg" && key === "title")?.file ?? null;
  return (
    <View class="flex-row items-start gap-4">
      <Base
        accessibilityLabel={t("Change the title screen")}
        onPress={() => {
          props.onLeave();
          studio.openLook("title");
        }}
        class={`rounded-(--radius-card) ${RING}`}
      >
        <Cover
          title={manifest().title}
          picture={picture() === null ? null : studio.url(picture()!)}
          look={studio.snapshot().look}
          class="w-40 rounded-(--radius-card)"
        />
        <Tooltip label={t("Change the title screen")} />
      </Base>
      <View class="flex-1 gap-2.5">
        <TextInput
          label={t("Title of the game")}
          value={manifest().title}
          onChange={(title) => title.trim() !== "" && studio.setManifest(["title"], title.trim())}
        />
        <View class="w-44">
          <Field layout="row" label={t("Version")}>
            <TextInput label={t("Version")} value={manifest().version} onChange={(version) => studio.setManifest(["version"], version.trim())} />
          </Field>
        </View>
      </View>
    </View>
  );
}

const broken = (studio: Studio) =>
  problemsOf(studio).filter(({ severity }) => severity === "error").length + (studio.snapshot().broken === null ? 0 : 1);

/** What players would come across, before anything is exported. */
function Ready(props: { studio: Studio; onLeave: () => void }): JSX.Element {
  const { studio } = props;
  const errors = () => broken(studio);
  const warnings = () => problemsOf(studio).length - problemsOf(studio).filter(({ severity }) => severity === "error").length;
  const missing = () => studio.snapshot().unresolved.length;
  const wrong = (count: number) => ({ part: "problems" as const, button: count === 1 ? t("See it") : t("See them") });
  const line = (icon: IconName, tint: string, words: string, look?: { part: ChecksPart; button: string }) => (
    <View class="min-h-8 flex-row items-center gap-2.5">
      <Icon name={icon} size="sm" class={tint} />
      <Text class="flex-1 text-body text-foreground">{words}</Text>
      <If when={look}>
        {(look) => (
          <Button
            size="sm"
            variant="ghost"
            onPress={() => {
              props.onLeave();
              openChecks(studio, look().part);
            }}
          >
            {look().button}
          </Button>
        )}
      </If>
    </View>
  );
  return (
    <View role="group" accessibilityLabel={t("Before you share it")} class="gap-0.5 rounded-(--radius-card) border border-border bg-muted py-2 pr-1.5 pl-3.5">
      <If when={errors() > 0}>
        {line("error", "tint-destructive", tn(errors(), "%{count} problem to solve before it can be exported", "%{count} problems to solve before it can be exported"), wrong(errors()))}
      </If>
      <If when={warnings() > 0}>
        {line("warning", "tint-warning", tn(warnings(), "%{count} thing to look at", "%{count} things to look at"), wrong(warnings()))}
      </If>
      <If when={missing() > 0}>
        {line("image", "tint-muted-foreground", tn(missing(), "%{count} file is still to be made. Players see a storyboard instead", "%{count} files are still to be made. Players see a storyboard instead"), {
          part: "missing",
          button: t("See which"),
        })}
      </If>
      <If when={errors() + warnings() + missing() === 0}>
        {line("check", "tint-success", t("Nothing is wrong, and every file is there"))}
      </If>
    </View>
  );
}

/** How the game's files travel. Those in its folder stay as they are. */
function Files(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const set = (what: "webp" | "pack", on: boolean) => studio.setManifest(["export", what], on || null);
  const settings = () => studio.snapshot().manifest.export ?? {};
  return (
    <View role="group" accessibilityLabel={t("Files of the game")} class="gap-1.5">
      <Switch
        label={t("Smaller pictures")}
        hint={t("Kept as WebP, without any loss. Your own files stay as they are.")}
        checked={settings().webp ?? false}
        onChange={(on) => set("webp", on)}
      />
      <Switch
        label={t("All files in one")}
        hint={t("In a program, players do not come across a picture before its scene. It is no lock.")}
        checked={settings().pack ?? false}
        onChange={(on) => set("pack", on)}
      />
    </View>
  );
}

function Target(props: { studio: Studio; exports: Exports; target: string }): JSX.Element {
  const { studio, exports, target } = props;
  const { title, hint, icon } = told([TARGETS[target] ?? { title: target, hint: "", icon: "export" as const }])[0]!;
  const game = () => studio.snapshot().folder;
  const busy = () => exports.doing() !== null;
  const doing = () => {
    const now = exports.doing();
    return now?.target === target ? now.what : null;
  };
  const elsewhere = async () => {
    const chosen = await pickFolder(t("Where to export for %{title}", { title }), t("Export here"), exports.folder(target));
    if (chosen === null) return;
    const { exports: places } = settings();
    remember({ exports: { ...places, [game()]: { ...places[game()], [target]: chosen } } });
  };
  const place = () => exports.folder(target).replace(`${game()}/`, "");
  return (
    <View class="gap-3 rounded-(--radius-card) border border-border bg-card p-3.5">
      <View class="flex-row items-start gap-3">
        <Icon name={icon} class="mt-0.5 tint-muted-foreground" />
        <View class="min-w-0 flex-1 gap-0.5">
          <Text class="text-body font-semibold text-foreground">{title}</Text>
          <Text class="text-note text-muted-foreground">{hint}</Text>
          <Base
            accessibilityLabel={t("It goes to %{place}. Another folder…", { place: place() })}
            disabled={busy()}
            onPress={() => void elsewhere()}
            class={`-ml-1 max-w-full flex-row items-center gap-1 self-start rounded-sm px-1 py-0.5 transition-colors duration-120 hover:bg-hover active:bg-press disabled:opacity-45 ${RING}`}
          >
            <Text class="truncate shrink text-note text-faint">{t("Into %{place}", { place: place() })}</Text>
            <Icon name="chevronDown" size="sm" class="tint-faint" />
            <Tooltip label={t("Another folder…")} />
          </Base>
        </View>
        <Button size="sm" disabled={busy() || broken(studio) > 0} onPress={() => void exports.run(target)}>{t("Export for %{title}", { title })}</Button>
      </View>
      <If when={doing()}>
        {(what) => (
          <View accessibilityLiveRegion="polite" class="gap-2">
            <View class="h-1 overflow-hidden rounded-full bg-muted">
              <View class="h-full w-1/3 animate-pulse rounded-full bg-accent motion-reduce:animate-none" />
            </View>
            <Text class="text-note text-muted-foreground">{what()}</Text>
          </View>
        )}
      </If>
      <If when={exports.reports()[target]}>
        {(done) => (
          <View accessibilityLiveRegion="polite" class="flex-row items-start gap-2 border-t border-border pt-3">
            <Icon name={done().ok ? "check" : "error"} size="sm" class={`mt-0.5 ${done().ok ? "tint-success" : "tint-destructive"}`} />
            <View class="flex-1 gap-0.5">
              <Text class="text-note font-medium text-foreground">{outcome(done())}</Text>
              <If when={done().ok}>
                <Text class="text-note text-muted-foreground">{nextStep(target, done())}</Text>
                <View role="group" accessibilityLabel={t("What it weighs")} class="gap-0.5 py-1.5">
                  <Each of={weights(done())} key={({ title }) => title}>
                    {(weight) => (
                      <View class="flex-row justify-between gap-3">
                        <Text class="text-note text-muted-foreground">{weight().title}</Text>
                        <Text class="text-note text-foreground tabular-nums">
                          {weight().before === null ? weight().size : t("%{size}, was %{before}", { size: weight().size, before: weight().before! })}
                        </Text>
                      </View>
                    )}
                  </Each>
                </View>
                <If when={leftOut(done())}>{(files) => <Text class="text-note text-faint">{files()}</Text>}</If>
              </If>
            </View>
            <If when={done().ok}>
              <Button size="sm" icon="folder" onPress={() => showFolder(done().out)}>{t("Show it")}</Button>
            </If>
          </View>
        )}
      </If>
    </View>
  );
}
