import { type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { pickText } from "../files";
import { FileDrop } from "../library/Files";
import type { LorePage } from "../native/types";
import { ListHeading } from "../shell/ListHeading";
import type { Studio } from "../studio";
import { ContextMenu, IconButton, RING, TextInput } from "../ui";

/** The writer's notes: pages in Markdown. */
export function NoteList(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const query = signal("");
  const pages = () => studio.snapshot().lore;
  const found = () => {
    const words = query().trim().toLowerCase();
    return pages().filter(({ title, tags, excerpt }) => [title, ...tags, excerpt].join(" ").toLowerCase().includes(words));
  };
  const bring = async () => {
    const file = await pickText();
    if (file !== null) studio.importPages([file]);
  };
  return (
    <FileDrop class="flex-1" over="bg-chosen" onFiles={(files) => studio.importPages(files)}>
      <ListHeading studio={studio} title="Notes" count={pages().length}>
        <IconButton icon="export" size="sm" label="Take in a text file" onPress={() => void bring()} />
        <IconButton icon="plus" size="sm" label="New page" onPress={() => studio.making.set("page")} />
      </ListHeading>
      <If
        when={pages().length > 0}
        else={<Text class="px-4 text-note text-pretty text-faint">Pages are here. Texts you have already can be dropped on this list: .md and .txt.</Text>}
      >
        <View class="gap-2 px-3 pb-2">
          <TextInput label="Find a page" icon="search" placeholder="Find" value={query()} onInput={query.set} />
          <If when={found().length === 0}>
            <Text class="px-1 text-note text-faint">Nothing is called that.</Text>
          </If>
        </View>
        <Scroll class="flex-1">
          <View class="gap-1 px-2 pb-6">
            <Each of={found()} key={(page) => page.file}>
              {(page) => <Entry studio={studio} page={page()} />}
            </Each>
          </View>
        </Scroll>
      </If>
    </FileDrop>
  );
}

function Entry(props: { studio: Studio; page: LorePage }): JSX.Element {
  const { studio } = props;
  const chosen = () => studio.page() === props.page.file;
  const unsaved = () => studio.snapshot().unsaved.includes(props.page.file);
  const open = () => studio.page.set(props.page.file);
  return (
    <ContextMenu
      commands={[
        { label: "Open", icon: "book", run: open },
        null,
        { label: "Remove", icon: "trash", danger: true, run: () => studio.remove(props.page.file, props.page.title) },
      ]}
    >
      <Base
        accessibilityLabel={[props.page.title, unsaved() && "unsaved"].filter(Boolean).join(", ")}
        accessibilityState={{ selected: chosen() }}
        onPress={open}
        class={`gap-0.5 rounded-(--radius-card) px-3 py-2 transition-colors duration-120 ${RING} ${chosen() ? "bg-selected" : "hover:bg-hover active:bg-press"}`}
      >
        <View class="flex-row items-center gap-2">
          <Text class={`min-w-0 flex-1 truncate text-body text-foreground ${chosen() ? "font-semibold" : "font-medium"}`}>{props.page.title}</Text>
          <If when={unsaved()}>
            <View class="size-2 rounded-full bg-accent" />
          </If>
        </View>
        <Text class="line-clamp-2 text-note text-muted-foreground">{props.page.excerpt || "Nothing in it yet"}</Text>
        <If when={props.page.tags.length > 0}>
          <Text class="truncate text-note text-faint">{props.page.tags.join(" · ")}</Text>
        </If>
      </Base>
    </ContextMenu>
  );
}
