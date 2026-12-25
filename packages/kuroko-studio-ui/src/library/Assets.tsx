import { type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Playtest } from "../stage/playtest";
import type { Rehearsal } from "../stage/rehearsal";
import type { Studio } from "../studio";
import { Button, Icon, RING, searching, TextInput, Unfound } from "../ui";
import { t } from "../words";
import { variablesOf } from "../world/VariableForm";
import { Entry as Variable } from "../world/VariableList";
import { type Entry, FileDrop, filesOf } from "./Files";
import { type FileKind, FILES, PROGRAMS, SOUNDS } from "./items";
import { pictureKinds, Tile, Written } from "./Pictures";
import { beyondOf } from "./Putting";
import { Sound } from "./Sounds";

/** From how many points on the pictures stand three in a row. */
const THREE = 330;

export interface AssetsProps {
  studio: Studio;
  rehearsal: Rehearsal;
  playtest: Playtest;
}

/** What is put into the script most, beside it: pictures, sounds and variables. Only what there is has a place here. */
export function Assets(props: AssetsProps): JSX.Element {
  const { studio } = props;
  const { query, ref, clear } = searching();
  const folded = signal<readonly string[]>([]);
  const fold = (group: string) =>
    folded.update((now) => (now.includes(group) ? now.filter((other) => other !== group) : [...now, group]));
  const kinds = () => [...pictureKinds(studio), ...SOUNDS].filter((kind) => filesOf(studio, kind, query()).length > 0);
  const variables = () => variablesOf(studio.snapshot()).filter(({ path }) => path.toLowerCase().includes(query().trim().toLowerCase()));
  const nothing = () => kinds().length + variables().length === 0;
  return (
    <View class="flex-1">
      <View class="px-2 pb-2">
        <TextInput label={t("Find something to put in")} icon="search" placeholder={t("Find")} ref={ref} value={query()} onInput={query.set} />
      </View>
      <Scroll class="flex-1">
        <View class="gap-2 px-2 pb-6">
          <If when={nothing()}>
            <If when={query().trim() === ""} else={<Unfound title={t("Nothing is called that.")} onClear={clear} class="px-2" />}>
              <View class="items-start gap-3 px-2">
                <Text class="text-note text-pretty text-faint">{t("Pictures and sounds of the game are here, to be put into the script.")}</Text>
                <Button size="sm" icon="image" onPress={() => studio.open("pictures")}>{t("Bring some in")}</Button>
              </View>
            </If>
          </If>
          <Each of={kinds()} key={(kind) => kind}>
            {(kind) => (
              <FileDrop
                class="rounded-(--radius-card)"
                over="bg-chosen"
                onFiles={(files) => files.forEach((file) => studio.importAsset(kind(), null, file))}
              >
                <Group title={t(FILES[kind()].title)} count={filesOf(studio, kind(), query()).length} open={!folded().includes(kind())} onFold={() => fold(kind())}>
                  <Files studio={studio} kind={kind()} entries={filesOf(studio, kind(), query())} />
                </Group>
              </FileDrop>
            )}
          </Each>
          <If when={variables().length > 0}>
            <Group title={t("Variables")} count={variables().length} open={!folded().includes("variables")} onFold={() => fold("variables")}>
              <Each of={variables()} key={({ path }) => path}>
                {(variable) => (
                  <Variable
                    {...props}
                    variable={variable()}
                    onOpen={() => studio.open("variables")}
                  />
                )}
              </Each>
            </Group>
          </If>
        </View>
      </Scroll>
    </View>
  );
}

interface GroupProps {
  title: string;
  count: number;
  open: boolean;
  onFold: () => void;
  children: JSX.Element;
}

function Group(props: GroupProps): JSX.Element {
  return (
    <View>
      <Base
        accessibilityLabel={`${props.title}, ${props.count}`}
        accessibilityState={{ expanded: props.open }}
        onPress={props.onFold}
        class={`h-8 flex-row items-center gap-1.5 rounded-(--radius-control) px-1 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
      >
        <Icon name={props.open ? "chevronDown" : "chevronRight"} size="xs" class="tint-faint" />
        <Text class="min-w-0 truncate text-note font-semibold text-muted-foreground">{props.title}</Text>
        <Text class="text-note text-faint tabular-nums">{props.count}</Text>
      </Base>
      <If when={props.open}>{props.children}</If>
    </View>
  );
}

function Files(props: { studio: Studio; kind: FileKind; entries: Entry[] }): JSX.Element {
  const { studio, kind } = props;
  if ((SOUNDS as readonly string[]).includes(kind)) {
    return (
      <View class="gap-0.5">
        <Each of={props.entries} key={({ key }) => key}>{(entry) => <Sound small studio={studio} entry={entry()} />}</Each>
      </View>
    );
  }
  if ((PROGRAMS as readonly string[]).includes(kind)) return <Written studio={studio} entries={props.entries} />;
  const shown = ({ kind, key }: Entry) => studio.hand.scenery()?.kind === kind && studio.hand.scenery()?.key === key;
  const width = signal(0);
  const columns = () => (width() < THREE ? 2 : 3);
  return (
    <View onLayout={({ bounds }) => width.set(bounds.size.width)}>
      <View class={`grid gap-1 ${columns() === 2 ? "grid-cols-2" : "grid-cols-3"}`}>
        <Each of={props.entries} key={({ key }) => key}>
          {(entry, index) => (
            <Tile studio={studio} entry={entry()} marked={shown(entry())} mark={t("on the stage")} beyond={beyondOf(index(), columns(), width())} />
          )}
        </Each>
      </View>
    </View>
  );
}
