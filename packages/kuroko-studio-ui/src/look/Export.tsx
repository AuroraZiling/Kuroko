import { type JSX, Text, View } from "nsh";
import { StudioProject } from "kuroko/studio";

import { pickFolder } from "../files";
import { remember, settings } from "../settings";
import type { Studio } from "../studio";
import { Button, Field, Icon, Section, TextInput } from "../ui";
import { type Exports, outcome, showFolder, TARGETS } from "./exports";

/** What the game is called, and the game as files that others can play. */
export function ExportPanel(props: { studio: Studio; exports: Exports }): JSX.Element {
  const { studio, exports } = props;
  const manifest = () => studio.snapshot().manifest;
  return (
    <View class="gap-7">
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
      <Section title="Give it to players" hint="Everything the game needs, ready to put online or hand over.">
        <View class="gap-2.5">
          <Each of={StudioProject.targets()} key={(target) => target}>
            {(target) => <Target studio={studio} exports={exports} target={target()} />}
          </Each>
        </View>
      </Section>
    </View>
  );
}

function Target(props: { studio: Studio; exports: Exports; target: string }): JSX.Element {
  const { studio, exports, target } = props;
  const { title, hint, icon } = TARGETS[target] ?? { title: target, hint: "", icon: "export" };
  const game = () => studio.snapshot().folder;
  const busy = () => exports.doing() !== null;
  const doing = () => {
    const now = exports.doing();
    return now?.target === target ? now.what : null;
  };
  const elsewhere = async () => {
    const chosen = await pickFolder(`Where to export for ${title}`, "Export here", exports.folder(target));
    if (chosen === null) return;
    const { exports: places } = settings();
    remember({ exports: { ...places, [game()]: { ...places[game()], [target]: chosen } } });
  };
  const place = () => exports.folder(target).replace(`${game()}/`, "");
  return (
    <View class="gap-3 rounded-(--radius-card) border border-border bg-card p-3.5">
      <View class="flex-row items-center gap-3">
        <Icon name={icon} class="tint-muted-foreground" />
        <View class="flex-1 gap-0.5">
          <Text class="text-body font-semibold text-foreground">{title}</Text>
          <Text class="text-note text-muted-foreground">{hint}</Text>
        </View>
        <Button size="sm" disabled={busy()} onPress={() => void exports.run(target)}>{`Export for ${title}`}</Button>
      </View>
      <View class="flex-row items-center gap-2">
        <Text class="truncate flex-1 font-mono text-note text-faint">{place()}</Text>
        <Button variant="ghost" size="sm" disabled={busy()} onPress={() => void elsewhere()}>Another folder…</Button>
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
          <View accessibilityLiveRegion="polite" class="flex-row items-center gap-2 border-t border-border pt-3">
            <Icon name={done().ok ? "check" : "error"} size="sm" class={done().ok ? "tint-success" : "tint-destructive"} />
            <Text class="flex-1 text-note text-foreground">{outcome(done())}</Text>
            <If when={done().ok}>
              <Button size="sm" icon="folder" onPress={() => showFolder(done().out)}>Show it</Button>
            </If>
          </View>
        )}
      </If>
    </View>
  );
}
