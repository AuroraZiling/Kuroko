import { type JSX, Scroll, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { pickText } from "../files";
import { FileDrop } from "../library/Files";
import type { GlossaryPage, LorePage } from "../native/types";
import type { Referent } from "../references";
import type { Studio } from "../studio";
import { ContextMenu, Heading, IconButton, OPEN, RING, searching, SHUT, TextInput, Unfound } from "../ui";
import { phrases } from "../wording";
import { t } from "../words";

const QUIET = "px-2 text-note text-pretty text-faint";

/** The writer's notes, and the words that the game explains to its players: pages in Markdown. */
export function NoteList(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const { query, ref, clear } = searching();
  const pages = () => studio.snapshot().lore;
  const terms = () => studio.snapshot().glossary;
  const has = (...texts: string[]) => texts.join(" ").toLowerCase().includes(query().trim().toLowerCase());
  const found = () => pages().filter(({ title, tags, excerpt }) => has(title, ...tags, excerpt));
  const explained = () => terms().filter(({ title, key, excerpt }) => has(title, key, excerpt));
  const bring = async () => {
    const file = await pickText();
    if (file !== null) studio.importPages([file]);
  };
  return (
    <FileDrop class="flex-1" over="bg-chosen" onFiles={(files) => studio.importPages(files)}>
      <Heading title={t("Notes")}>
        <IconButton icon="export" size="sm" label={t("Take in a text file")} onPress={() => void bring()} />
        <IconButton icon="plus" size="sm" label={t("New page")} onPress={() => studio.making.set("page")} />
      </Heading>
      <If when={pages().length + terms().length > 0}>
        <View class="gap-2 px-3 pb-2">
          <TextInput label={t("Find a page")} ref={ref} icon="search" placeholder={t("Find")} value={query()} onInput={query.set} />
          <If when={found().length + explained().length === 0}>
            <Unfound title={t("Nothing is called that.")} onClear={clear} class="px-1" />
          </If>
        </View>
      </If>
      <Scroll class="flex-1">
        <View class="gap-1 px-2 pb-6">
          <If when={pages().length === 0}>
            <Text class={QUIET}>{t("Pages are here. Texts you have already can be dropped on this list: .md and .txt.")}</Text>
          </If>
          <Each of={found()} key={(page) => page.file}>
            {(page) => <Entry studio={studio} page={page()} />}
          </Each>
          <View class="mt-4 flex-row items-center gap-1 border-t border-border pt-2 pl-2">
            <Text role="header" class="flex-1 text-note font-semibold text-muted-foreground">{t("Glossary")}</Text>
            <IconButton icon="plus" size="sm" label={t("New glossary entry")} onPress={() => studio.making.set("entry")} />
          </View>
          <If when={terms().length === 0}>
            <Text class={QUIET}>{t("Words that players can press to read what they mean. In the script, a curly bracket or “Explain” puts them in.")}</Text>
          </If>
          <Each of={explained()} key={(term) => term.file}>
            {(term) => (
              <Entry studio={studio} page={term()} />
            )}
          </Each>
        </View>
      </Scroll>
    </FileDrop>
  );
}

function Entry(props: { studio: Studio; page: LorePage | GlossaryPage }): JSX.Element {
  const { studio } = props;
  const chosen = () => studio.page() === props.page.file;
  const unsaved = () => studio.snapshot().unsaved.includes(props.page.file);
  const open = () => studio.openPage(props.page.file);
  const about = (): Referent => ({ kind: "page", file: props.page.file });
  const kept = () => studio.references.has(about());
  const tags = () => ("tags" in props.page ? props.page.tags : []);
  return (
    <ContextMenu
      commands={[
        { label: t("Open"), icon: "book", run: open },
        { label: t("Keep beside the script"), icon: "pin", checked: kept(), run: () => studio.references.keep(about(), !kept()) },
        null,
        { label: t("Remove"), icon: "trash", danger: true, run: () => studio.remove(props.page.file, props.page.title) },
      ]}
    >
      <Base
        accessibilityLabel={phrases([props.page.title, unsaved() && t("unsaved")])}
        accessibilityState={{ selected: chosen() }}
        onPress={open}
        class={`gap-0.5 rounded-(--radius-card) px-3 py-2 transition-colors duration-120 ${RING} ${chosen() ? OPEN : SHUT}`}
      >
        <View class="flex-row items-center gap-2">
          <Text class={`min-w-0 flex-1 truncate text-body text-foreground ${chosen() ? "font-semibold" : "font-medium"}`}>{props.page.title}</Text>
          <If when={unsaved()}>
            <View class="size-2 rounded-full bg-accent" />
          </If>
        </View>
        <Text class="line-clamp-2 text-note text-muted-foreground">{props.page.excerpt || t("Nothing in it yet")}</Text>
        <If when={tags().length > 0}>
          <Text class="truncate text-note text-faint">{tags().join(" · ")}</Text>
        </If>
      </Base>
    </ContextMenu>
  );
}
