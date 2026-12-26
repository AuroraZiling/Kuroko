import { type JSX, Text, untracked, View } from "nsh";

import type { TextRow } from "../native/types";
import type { Studio } from "../studio";
import { Button, Icon, TextInput } from "../ui";
import { t } from "../words";
import type { Texts } from "./reviewing";
import { who } from "./Texts";

/** The text that is open, with its translation to be written; or why the one on the stage is not. */
export function TextForm(props: { studio: Studio; queue: Texts; tag: string; name: string }): JSX.Element {
  const { studio, queue } = props;
  const { row, rows, astray } = queue;
  /** Another form for another text, and for each time one is opened. */
  const forms = () => {
    const now = row();
    return now === null ? [] : [{ key: now.key, form: `${props.tag} ${queue.opened()} ${now.key}` }];
  };
  return (
    <>
      <Each of={forms()} key={({ form }) => form}>
        {(shown) => (
          <If when={row()?.key === shown().key ? row() : null}>
            {(now) => <Editor studio={studio} queue={queue} tag={props.tag} name={props.name} row={now()} />}
          </If>
        )}
      </Each>
      <If when={astray()}>
        {(line) => (
          <LeftOut
            studio={studio}
            row={rows().find(({ key }) => key === line().key) ?? null}
            named={line().key !== null}
            onShow={() => queue.reveal(line().key)}
          />
        )}
      </If>
      <If when={row() === null && astray() === null}>
        <Text class="text-body text-pretty text-muted-foreground">{t("Choose a text in the list, or press the words on the stage.")}</Text>
      </If>
    </>
  );
}

interface LeftOutProps {
  studio: Studio;
  /** The text, where the game has it. */
  row: TextRow | null;
  /** Whether it has an id. */
  named: boolean;
  /** Shows it in the list, whatever is looked for there. */
  onShow: () => void;
}

/** In place of a text to be written: why the one on the stage is not in the list, and the way to it. */
function LeftOut(props: LeftOutProps): JSX.Element {
  const title = () => (props.row !== null ? t("The list leaves this line out") : props.named ? t("This line is no text of its own") : t("This line has no id yet"));
  const reason = () =>
    props.row !== null
      ? t("The filter or the search hides it. Here it can only be read.")
      : props.named
        ? t("It is said by something else than the script.")
        : t("Translations hold on to the ids of lines.");
  return (
    <View role="group" accessibilityLabel={t("The line on the stage")} class="gap-3">
      <View class="min-h-8 flex-row items-center gap-2">
        <Icon name="info" size="sm" class="tint-muted-foreground" />
        <View class="flex-1">
          <Text class="text-body font-semibold text-foreground">{title()}</Text>
          <Text class="text-note text-pretty text-muted-foreground">{reason()}</Text>
        </View>
        <If when={props.row !== null}>
          <Button size="sm" onPress={props.onShow}>{t("Show it in the list")}</Button>
        </If>
        <If when={!props.named}>
          <Button size="sm" onPress={() => props.studio.nameLines()}>{t("Give them ids")}</Button>
        </If>
      </View>
      <If when={props.row}>
        {(row) => (
          <>
            <Text class="text-lead text-pretty text-foreground">{row().source}</Text>
            <Text class="text-lead text-pretty text-muted-foreground">{row().text || t("Not translated yet")}</Text>
          </>
        )}
      </If>
    </View>
  );
}

interface EditorProps {
  studio: Studio;
  queue: Texts;
  tag: string;
  name: string;
  row: TextRow;
}

/** One text and its translation. What is typed is kept when the field is left. */
function Editor(props: EditorProps): JSX.Element {
  const { studio, queue } = props;
  // The field may be left because another text is there.
  const { tag, name, key } = untracked(() => ({ tag: props.tag, name: props.name, key: props.row.key }));
  const typed = queue.takeTyped(tag, key);
  const place = () => (props.row.file === undefined ? "" : `${props.row.file}:${props.row.line}`);
  return (
    <View role="group" accessibilityLabel={t("Translate")} class="gap-3">
      <View class="min-h-7 flex-row items-center gap-2.5">
        <Text class="shrink-0 text-body font-semibold text-foreground">{who(props.row)}</Text>
        <View class="min-w-0 flex-1">
          <Text class="truncate text-note text-faint">{[props.row.key, place()].filter(Boolean).join(" · ")}</Text>
        </View>
        <If when={props.row.file}>
          {(file) => (
            <If
              when={props.row.kind === "record"}
              else={
                <Button size="sm" variant="ghost" icon="scene" hint={t("Opens the script at this line")} onPress={() => studio.go(file(), { line: (props.row.line ?? 1) - 1, column: 0 })}>
                  {t("Edit in Write")}
                </Button>
              }
            >
              <Button size="sm" variant="ghost" icon="book" hint={t("Opens the record this is from")} onPress={() => studio.go(file())}>
                {t("Edit in the Bible")}
              </Button>
            </If>
          )}
        </If>
      </View>
      <Text class="text-lead text-pretty text-foreground">{props.row.source || props.row.key}</Text>
      <If when={props.row.was}>
        {(was) => (
          <View class="flex-row items-center gap-2.5 rounded-(--radius-control) bg-muted px-2.5 py-2">
            <Icon name="warning" size="sm" class="tint-warning" />
            <Text class="flex-1 text-note text-pretty text-muted-foreground">{t("The script said before: %{was}", { was: was() })}</Text>
            <Button size="sm" onPress={() => studio.confirmText(tag, key)}>{t("It is still right")}</Button>
          </View>
        )}
      </If>
      <TextInput
        label={t("In %{name}", { name })}
        rows={3}
        value={props.row.text}
        placeholder={t("In %{name}", { name })}
        typed={typed}
        keep={(text) => queue.keep(tag, key, text)}
      />
      <Each of={props.row.problems ?? []} key={(problem) => problem}>
        {(problem) => (
          <View class="flex-row items-center gap-2">
            <Icon name="warning" size="sm" class="tint-warning" />
            <Text class="flex-1 text-note text-foreground">{said(problem())}</Text>
          </View>
        )}
      </Each>
    </View>
  );
}

/** What the checks say about a translation, in the language of Studio where it is one of the usual things. */
function said(problem: string): string {
  const lost = /^leaves out `(.+)`$/.exec(problem)?.[1];
  if (lost !== undefined) return t("It leaves out %{what}", { what: lost });
  const unknown = /^undeclared variable `(.+)`$/.exec(problem)?.[1];
  return unknown === undefined ? problem : t("The game has no variable %{what}", { what: unknown });
}
