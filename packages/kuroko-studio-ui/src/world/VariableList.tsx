import { type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";
import { follow } from "kuroko-player-ui";

import { Lift } from "../library/Lift";
import { Puttable } from "../library/Putting";
import type { Json } from "../native/types";
import type { Playtest } from "../stage/playtest";
import type { Rehearsal } from "../stage/rehearsal";
import { Oddity } from "../stage/Stage";
import type { Studio } from "../studio";
import { Button, ContextMenu, Empty, Heading, IconButton, Popover, RING, searching, TextInput, Tooltip, Unfound } from "../ui";
import { t } from "../words";
import { SetValue, type SetValueProps, show, TYPES, type Variable, VariableForm, variablesOf } from "./VariableForm";

/** Every variable the story counts on, with what it is at the line on the stage. */
export function VariableList(props: { studio: Studio; rehearsal: Rehearsal; playtest: Playtest }): JSX.Element {
  const { studio, rehearsal, playtest } = props;
  const { query, ref, clear } = searching();
  const asked = signal<{ was: Variable | null } | null>(null);
  const { sought } = studio.library;
  // Who is led to one of them finds it, whatever was looked for before.
  follow(sought, (to) => void (to?.id.startsWith("variable/") && clear()));
  const all = () => variablesOf(studio.snapshot());
  const found = (kept: boolean) =>
    all().filter((variable) => variable.kept === kept && variable.path.toLowerCase().includes(query().trim().toLowerCase()));
  const groups = () =>
    [
      { title: t("In one game"), hint: t("Loading and going back restore them."), variables: found(false) },
      { title: t("Across games"), hint: t("They stay, whatever is loaded."), variables: found(true) },
    ].filter(({ variables }) => variables.length > 0);
  return (
    <View class="flex-1">
      <Heading title={t("Variables")}>
        {/* The stage says so too, and is not beside this page. */}
        <If when={rehearsal.oddity() === "by hand"}>
          <Oddity rehearsal={rehearsal} />
        </If>
        <If when={all().length > 0}>
          <TextInput class="w-56" label={t("Find a variable")} ref={ref} icon="search" placeholder={t("Find")} value={query()} onInput={query.set} />
        </If>
        <IconButton icon="plus" label={t("New variable")} onPress={() => asked.set({ was: null })} />
      </Heading>
      <If
        when={all().length > 0}
        else={
          <Empty icon="variable" title={t("Remember what the reader did")} hint={t("Count affection, keep promises, remember endings, and let the story go on by it.")}>
            <Button variant="primary" icon="plus" onPress={() => asked.set({ was: null })}>{t("New variable")}</Button>
          </Empty>
        }
      >
        <If when={groups().length === 0} else={<Text class="px-4 pb-2 text-note text-faint">{t("Drag one into words to say its value, or between lines to change it there.")}</Text>}>
          <Unfound title={t("Nothing is called that.")} onClear={clear} class="px-4 pb-2" />
        </If>
        <Scroll class="flex-1">
          <View class="@container gap-5 px-2 pt-1 pb-8">
            <Each of={groups()} key={({ title }) => title}>
              {(group) => (
                <View class="gap-1">
                  <View class="px-2 pb-1">
                    <Text role="header" class="text-note font-semibold text-muted-foreground">{group().title}</Text>
                    <Text class="text-note text-faint">{group().hint}</Text>
                  </View>
                  <View class="grid grid-cols-1 gap-x-3 gap-y-0.5 @min-[640px]:grid-cols-2 @min-[1000px]:grid-cols-3">
                    <Each of={group().variables} key={({ path }) => path}>
                      {(variable) => (
                        <Entry
                          studio={studio}
                          rehearsal={rehearsal}
                          playtest={playtest}
                          variable={variable()}
                          onPress={() => asked.set({ was: variable() })}
                          onOpen={() => asked.set({ was: variable() })}
                        />
                      )}
                    </Each>
                  </View>
                </View>
              )}
            </Each>
          </View>
        </Scroll>
      </If>
      <VariableForm studio={studio} rehearsal={rehearsal} asked={asked()} taken={all().map(({ path }) => path)} onClose={() => asked.set(null)} />
    </View>
  );
}

export interface EntryProps {
  studio: Studio;
  rehearsal: Rehearsal;
  playtest: Playtest;
  variable: Variable;
  /** What a press does. Without it, it tries another value, and can be put in at this line. */
  onPress?: () => void;
  /** Opens what it is. */
  onOpen: () => void;
}

/** A variable, with what it is at the line on the stage. Another value can be tried there. */
export function Entry(props: EntryProps): JSX.Element {
  const { studio, rehearsal, playtest } = props;
  const { hand } = studio;
  const path = () => props.variable.path;
  const item = () => ({ kind: "variable" as const, key: path() });
  const value = () => rehearsal.values()[path()] ?? props.variable.value;
  const places = (): SetValueProps["places"] => [
    { label: t("Set"), set: (value) => rehearsal.set(path(), value) },
    ...(playtest.state() === "running" ? [{ label: t("In the game's window"), set: (value: Json) => playtest.set(path(), value) }] : []),
  ];
  const detail = () => {
    const { type, uses } = props.variable;
    const used = uses === 0 ? t("not used yet") : uses === 1 ? t("used once") : t("used %{uses} times", { uses });
    return `${t(TYPES.find(({ value }) => value === type)!.title)} · ${used}`;
  };
  const now = () => {
    const is = value();
    return typeof is === "boolean" ? (is ? t("yes") : t("no")) : show(is) || t("empty");
  };
  const setting = signal(false);
  const sought = () => props.onPress !== undefined && studio.library.sought()?.id === `variable/${path()}`;
  return (
    <ContextMenu
      commands={[
        { label: t("Try another value…"), icon: "play", run: () => setting.set(true) },
        { label: t("Change what it is…"), icon: "variable", run: props.onOpen },
        { label: t("Say its value in this line"), icon: "speech", run: () => studio.type(`{{${path()}}}`) },
        { label: t("Change it at this line"), icon: "enter", run: () => hand.put({ kind: "variable", key: path() }) },
      ]}
    >
      <View class="flex-row items-center gap-1">
        <Puttable off={props.onPress !== undefined} studio={studio} item={item()} class="min-w-0 flex-1" buttonClass="top-2.75 right-1">
          <Lift enters={props.onPress === undefined} studio={studio} item={item()}>
            <Base
              accessibilityLabel={t("%{path}, %{detail}, now %{now}", { path: path(), detail: detail(), now: now() })}
              onPress={() => (props.onPress ? props.onPress() : setting.set(true))}
              class={`rounded-(--radius-card) px-2 py-1.5 transition-colors duration-120 hover:bg-hover active:bg-press ${sought() ? "bg-chosen" : ""} ${RING}`}
            >
              <Text class="truncate text-body font-medium text-foreground">{path().replace(/^persistent\./, "")}</Text>
              <Text class="truncate text-note text-faint">{detail()}</Text>
            </Base>
          </Lift>
        </Puttable>
        <Popover
          label={t("Try another value")}
          placement="right"
          open={setting()}
          onOpenChange={setting.set}
          trigger={
            <View
              accessibilityLabel={t("%{name} is %{value} at this line", { name: path(), value: now() })}
              class={`mr-1 h-7 max-w-24 justify-center rounded-(--radius-control) bg-muted px-2 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
            >
              <Text class="truncate text-note text-foreground tabular-nums">{now()}</Text>
              <Tooltip label={t("Its value at the line on the stage. Press to try another")} placement="right" />
            </View>
          }
        >
          <SetValue variable={props.variable} now={value()} places={places()} />
        </Popover>
      </View>
    </ContextMenu>
  );
}
