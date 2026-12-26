import { type JSX, Scroll, Text, View } from "nsh";

import type { WrittenName } from "../native/types";
import type { Studio } from "../studio";
import { Dialog, Icon, Select, Switch, Tabs, Tooltip } from "../ui";
import { listed } from "../wording";
import { t, tn, told, w } from "../words";
import { sourceIcon } from "./directives";
import { glance } from "./glance";
import { type Becomes, type Pasting, type Shown, type Who } from "./pasting";

const BECOMES: { value: Becomes; label: string }[] = [
  { value: "dialogue", label: w("Dialogue") },
  { value: "narration", label: w("Narration") },
  { value: "choice", label: w("Choice") },
];

/** So much of a long text shows what becomes of it. */
const SHOWN = 200;

/** Shows what a text becomes in the script, and asks what is not clear about it. */
export function PasteDialog(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  return (
    <Each of={studio.pasting() === null ? [] : [studio.pasting()!]} key={(pasting) => pasting}>
      {(pasting) => <Becoming studio={studio} pasting={pasting()} />}
    </Each>
  );
}

function Becoming(props: { studio: Studio; pasting: Pasting }): JSX.Element {
  const { studio, pasting } = props;
  const { read, shown, becomes } = pasting;
  const { instead } = pasting.goal;
  const talk = () => becomes() === "dialogue";
  const unsure = () => (talk() ? read().names.filter((name) => pasting.unsure(name)).length : 0);
  const cast = () => studio.snapshot().characters.map(({ id, name }) => ({ value: `id:${id}`, title: name, group: t("Cast") }));
  const taken = () => read().taken;
  return (
    <Dialog
      open
      wide
      title={instead ? t("Make these lines something else") : t("Paste as dialogue")}
      message={instead ? t("They are as they were until you say so.") : t("It goes below the line at the caret, once you say so.")}
      action={instead ? t("Change the lines") : t("Paste")}
      disabled={shown().length === 0}
      onClose={() => studio.pasting.set(null)}
      onConfirm={() => pasting.confirm()}
    >
      <View class="gap-4">
        <View class="flex-row flex-wrap items-center justify-between gap-3">
          <Tabs size="sm" label={t("What it becomes")} items={told(BECOMES)} value={becomes()} onChange={becomes.set} />
          <Switch label={t("Every line is a paragraph")} checked={read().lines} onChange={(on) => pasting.each.set(on)} />
        </View>
        <If when={talk() && (read().names.length > 0 || (instead && pasting.unnamed()))}>
          <View class="gap-1.5">
            <Text role="header" class="text-note font-medium text-muted-foreground">{t("Who speaks")}</Text>
            <Scroll class="max-h-40">
              <View class="gap-1.5 p-0.5">
                <Each of={read().names} key={({ written }) => written}>
                  {(name) => (
                    <Named name={name()} unsure={pasting.unsure(name())}>
                      <Select
                        class="w-52"
                        label={t("Who “%{name}” is", { name: name().written })}
                        searchable={cast().length > 8}
                        options={[
                          { value: "words", title: t("Nobody: keep the words") },
                          ...(name().who.length === 1 ? [] : [{ value: "new", title: t("Somebody new") }]),
                          ...cast(),
                        ]}
                        value={pasting.whoOf(name())}
                        onChange={(who) => who !== null && pasting.choose(name(), who as Who)}
                      />
                    </Named>
                  )}
                </Each>
                <If when={instead && pasting.unnamed()}>
                  <View class="min-h-9 flex-row items-center gap-2.5">
                    <Text class="min-w-0 flex-1 text-body text-muted-foreground">{t("Lines without a name")}</Text>
                    <Select
                      class="w-52"
                      label={t("Who says the lines without a name")}
                      searchable={cast().length > 8}
                      options={[{ value: "words", title: t("Nobody: it is told") }, ...cast()]}
                      value={pasting.rest()}
                      onChange={(who) => who !== null && pasting.rest.set(who as Who)}
                    />
                  </View>
                </If>
              </View>
            </Scroll>
          </View>
        </If>
        <View class="gap-1.5">
          <Text role="header" class="text-note font-medium text-muted-foreground">{t("What it becomes")}</Text>
          <Scroll class="max-h-72 rounded-(--radius-control) border border-border bg-card" accessibilityLabel={t("What it becomes")}>
            <View class="gap-2 px-3 py-2.5">
              <Each of={shown().slice(0, SHOWN)} key={(_, index) => index}>
                {(row) => <Line studio={studio} row={row()} />}
              </Each>
              <If when={shown().length > SHOWN}>
                <Text class="text-note text-faint">{t("And %{count} more", { count: shown().length - SHOWN })}</Text>
              </If>
            </View>
          </Scroll>
        </View>
        <View class="gap-1">
          <If when={unsure() > 0}>
            <Note warns words={tn(unsure(), "One name is not clear. Until you choose, it stays among the words.", "%{count} names are not clear. Until you choose, they stay among the words.")} />
          </If>
          <If when={pasting.newcomers().length > 0}>
            <Note words={t("Comes into the cast, to be drawn later: %{names}", { names: listed(pasting.newcomers()) })} />
          </If>
          <If when={taken().length > 0}>
            <Note words={t("In the game already, so these lines come without it or with another: %{ids}", { ids: listed(taken()) })} />
          </If>
        </View>
      </View>
    </Dialog>
  );
}

function Note(props: { words: string; warns?: boolean }): JSX.Element {
  return (
    <View class="flex-row items-start gap-2">
      <View class="pt-0.5">
        <Icon name={props.warns ? "warning" : "info"} size="sm" class={props.warns ? "tint-warning" : "tint-faint"} />
      </View>
      <Text class="min-w-0 flex-1 text-note text-pretty text-muted-foreground">{props.words}</Text>
    </View>
  );
}

/** A name as it is written, with the first of what is said under it. */
function Named(props: { name: WrittenName; unsure: boolean; children: JSX.Element }): JSX.Element {
  const about = () => {
    const { count, says, who } = props.name;
    const lines = tn(count, "%{count} line", "%{count} lines");
    return who.length > 1 ? t("%{lines} · several are called that", { lines }) : `${lines} · ${says}`;
  };
  return (
    <View class="min-h-9 flex-row items-center gap-2.5">
      <View class="min-w-0 flex-1">
        <View class="flex-row items-center gap-1.5">
          <Text class="shrink truncate text-body font-medium text-popover-foreground">{props.name.written}</Text>
          <If when={props.unsure}>
            <View accessible role="image" accessibilityLabel={t("Not clear")}>
              <Icon name="warning" size="xs" class="tint-warning" />
              <Tooltip label={t("Studio cannot tell who this is, or that it is a name")} />
            </View>
          </If>
        </View>
        <Text class="truncate text-note text-faint">{about()}</Text>
      </View>
      {props.children}
    </View>
  );
}

/** What a paragraph becomes, as it stands in the script. */
function Line(props: { studio: Studio; row: Shown }): JSX.Element {
  const card = () => {
    const source = props.row.block.attrs?.["source"];
    return typeof source === "string" ? source : null;
  };
  return (
    <View class="flex-row items-start gap-3">
      <View class="w-26 shrink-0 flex-row items-center gap-1.5">
        <If when={props.row.name !== null}>
          <View class="size-2.5 shrink-0 rounded-full border border-input" style={{ backgroundColor: props.row.color ?? "transparent" }} />
          <Text class="min-w-0 shrink truncate text-body font-semibold text-foreground">{props.row.name}</Text>
        </If>
        <If when={props.row.unsure}>
          <Icon name="warning" size="xs" class="tint-warning" />
        </If>
      </View>
      <If
        when={card()}
        else={
          <If
            when={props.row.block.type === "choice_block"}
            else={
              <Text class={`min-w-0 flex-1 text-body ${props.row.block.type === "label_heading" ? "font-semibold" : props.row.block.type === "raw_block" ? "font-mono text-warning" : ""} text-foreground`}>
                {props.row.words}
              </Text>
            }
          >
            <View class="min-w-0 flex-1 gap-1">
              <Each of={props.row.words.split(" / ")} key={(_, index) => index}>
                {(option) => <Text class="rounded-(--radius-control) border border-border px-2 py-1 text-body text-foreground">{option()}</Text>}
              </Each>
            </View>
          </If>
        }
      >
        {(source) => (
          <View class="min-w-0 flex-1 flex-row items-center gap-2">
            <Icon name={sourceIcon(source())} size="sm" class="tint-muted-foreground" />
            <Text class="min-w-0 shrink truncate text-body text-muted-foreground">{glance(props.studio, source()).words}</Text>
          </View>
        )}
      </If>
    </View>
  );
}
