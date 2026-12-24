import { type JSX, signal, Text, View } from "nsh";
import { Command, Dialog } from "nsh/base";
import { follow } from "kuroko-player-ui";

import type { Found } from "../native/types";
import type { Studio } from "../studio";
import { complain, Icon, type IconName, POPUP_ROW } from "../ui";
import { t, w } from "../words";

const KINDS: Record<Found["hit"]["kind"], { icon: IconName; group: string }> = {
  line: { icon: "speech", group: w("Script") },
  label: { icon: "label", group: w("Labels") },
  character: { icon: "person", group: w("Cast") },
  lore: { icon: "book", group: w("Notes") },
  glossary: { icon: "book", group: w("Glossary") },
};

/** Finds words in every scene, card and page. */
export function Finder(props: { studio: Studio; open: boolean; onClose: () => void }): JSX.Element {
  const { studio } = props;
  const found = signal<Found[]>([]);
  const query = signal("");
  const look = (words: string) => {
    query.set(words);
    if (words.trim() === "") {
      found.set([]);
      return;
    }
    try {
      found.set(studio.search(words));
    } catch (error) {
      complain(t("The search did not work"), error);
    }
  };
  // It starts empty; what it found stays while it fades away.
  follow(
    () => props.open,
    (open) => open && look(""),
  );
  return (
    <Dialog
      open={props.open}
      animation="fade"
      accessibilityLabel={t("Find anything")}
      onOpenChange={({ open }) => !open && props.onClose()}
      backdropClass="bg-veil"
      class="flex-1 items-center pt-24"
      style={{ pointerEvents: "box-none" }}
    >
      <View class="w-160 overflow-hidden rounded-(--radius-popup) border border-border bg-popover shadow-xl">
        <Command
          accessibilityLabel={t("Find anything")}
          autoFocus
          filterable={false}
          placeholder={t("Words of a line, a name, a page")}
          query={query()}
          items={found().map(({ hit }, index) => ({ id: `${index}`, label: hit.excerpt || hit.title, group: t(KINDS[hit.kind].group) }))}
          onQueryChange={(event) => look(event.query)}
          onCancel={props.onClose}
          onSelect={({ id }) => {
            const place = found()[Number(id)];
            props.onClose();
            if (place) studio.go(place.hit.file, place.at);
          }}
          searchBarClass="h-12 flex-row items-center gap-2.5 border-b border-border px-4"
          searchPrefix={<Icon name="search" class="tint-faint" />}
          searchClass="flex-1 self-stretch bg-transparent text-lead text-foreground placeholder:text-faint outline-none"
          listClass="max-h-100 p-1.5"
          groupClass="px-2 pt-2 pb-1 text-note font-medium text-faint"
          itemClass={`${POPUP_ROW} h-11 selected:bg-chosen`}
          empty={
            <Text class="px-4 py-6 text-center text-body text-muted-foreground">
              {query().trim() === "" ? t("Lines, labels, characters and notes show up here.") : t("Nothing has these words.")}
            </Text>
          }
          renderItem={(item) => (
            // A row may be drawn once more after its place in the list is gone.
            <If when={found()[Number(item.id)]?.hit}>
              {(hit) => (
                <View class="flex-1 flex-row items-center gap-3">
                  <Icon name={KINDS[hit().kind].icon} size="sm" class="tint-faint" />
                  <View class="flex-1">
                    <Text class="truncate text-body text-popover-foreground">{hit().excerpt || hit().title}</Text>
                    <Text class="truncate text-note text-faint">{hit().title ? `${hit().title} · ${hit().file}` : hit().file}</Text>
                  </View>
                </View>
              )}
            </If>
          )}
        />
      </View>
    </Dialog>
  );
}
