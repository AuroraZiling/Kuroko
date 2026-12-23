import { type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { Lift } from "../library/Lift";
import { ListHeading } from "../shell/ListHeading";
import type { Rehearsal } from "../stage/rehearsal";
import type { Studio } from "../studio";
import { Button, ContextMenu, Empty, IconButton, RING, TextInput, Tooltip } from "../ui";
import { show, TYPES, type Variable, VariableForm, variablesOf } from "./VariableForm";

/** Every variable the story counts on, with what it is at the line on the stage. */
export function VariableList(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  const query = signal("");
  const asked = signal<{ was: Variable | null } | null>(null);
  const all = () => variablesOf(studio.snapshot());
  const found = (kept: boolean) =>
    all().filter((variable) => variable.kept === kept && variable.path.toLowerCase().includes(query().trim().toLowerCase()));
  const groups = () =>
    [
      { title: "In one game", hint: "Loading and going back restore them.", variables: found(false) },
      { title: "Across games", hint: "They stay, whatever is loaded.", variables: found(true) },
    ].filter(({ variables }) => variables.length > 0);
  return (
    <View class="flex-1">
      <ListHeading studio={studio} title="Variables" count={all().length}>
        <IconButton icon="plus" size="sm" label="New variable" onPress={() => asked.set({ was: null })} />
      </ListHeading>
      <If
        when={all().length > 0}
        else={
          <Empty icon="variable" title="Remember what the reader did" hint="Count affection, keep promises, remember endings, and let the story go on by it.">
            <Button variant="primary" icon="plus" onPress={() => asked.set({ was: null })}>New variable</Button>
          </Empty>
        }
      >
        <View class="gap-2 px-3 pb-2">
          <TextInput label="Find a variable" icon="search" placeholder="Find" value={query()} onInput={query.set} />
          <Text class="px-1 text-note text-faint">
            {groups().length === 0 ? "Nothing is called that." : "Drag one into words to say its value, or between lines to change it there."}
          </Text>
        </View>
        <Scroll class="flex-1">
          <View class="gap-4 px-2 pb-6">
            <Each of={groups()} key={({ title }) => title}>
              {(group) => (
                <View class="gap-0.5">
                  <View class="px-2 pb-1">
                    <Text role="header" class="text-note font-semibold text-muted-foreground">{group().title}</Text>
                    <Text class="text-note text-faint">{group().hint}</Text>
                  </View>
                  <Each of={group().variables} key={({ path }) => path}>
                    {(variable) => (
                      <Entry
                        studio={studio}
                        variable={variable()}
                        now={rehearsal.values()[variable().path] ?? variable().value}
                        onOpen={() => asked.set({ was: variable() })}
                      />
                    )}
                  </Each>
                </View>
              )}
            </Each>
          </View>
        </Scroll>
      </If>
      <VariableForm studio={studio} asked={asked()} taken={all().map(({ path }) => path)} onClose={() => asked.set(null)} />
    </View>
  );
}

interface EntryProps {
  studio: Studio;
  variable: Variable;
  /** What it is at the line on the stage. */
  now: Variable["value"];
  onOpen: () => void;
}

function Entry(props: EntryProps): JSX.Element {
  const { studio } = props;
  const { hand } = studio;
  const path = () => props.variable.path;
  const detail = () => {
    const { type, uses } = props.variable;
    const used = uses === 0 ? "not used yet" : uses === 1 ? "used once" : `used ${uses} times`;
    return `${TYPES.find(({ value }) => value === type)!.title} · ${used}`;
  };
  const now = () => (typeof props.now === "boolean" ? (props.now ? "yes" : "no") : show(props.now) || "empty");
  return (
    <ContextMenu
      commands={[
        { label: "Change what it is…", icon: "variable", run: props.onOpen },
        { label: "Say its value in this line", icon: "speech", run: () => studio.type(`{{${path()}}}`) },
        { label: "Change it at this line", icon: "enter", run: () => hand.put({ kind: "variable", key: path() }) },
      ]}
    >
      <Lift studio={studio} item={{ kind: "variable", key: path() }}>
        <Base
          accessibilityLabel={`${path()}, ${detail()}, now ${now()}`}
          onPress={props.onOpen}
          class={`flex-row items-center gap-3 rounded-(--radius-card) px-2 py-1.5 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
        >
          <View class="min-w-0 flex-1">
            <Text class="truncate text-body font-medium text-foreground">{path().replace(/^persistent\./, "")}</Text>
            <Text class="truncate text-note text-faint">{detail()}</Text>
          </View>
          <View class="max-w-24 rounded-(--radius-control) bg-muted px-2 py-0.5">
            <Text class="truncate text-note text-foreground tabular-nums">{now()}</Text>
          </View>
          <Tooltip label="Its value at the line on the stage" placement="right" />
        </Base>
      </Lift>
    </ContextMenu>
  );
}
