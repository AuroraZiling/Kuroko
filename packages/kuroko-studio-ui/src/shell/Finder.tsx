import { type JSX, signal, Text, View } from "nsh";
import { Command, Dialog } from "nsh/base";

import type { Found } from "../native/types";
import type { Studio } from "../studio";
import { complain, Icon, type IconName, POPUP_ROW } from "../ui";

const KINDS: Record<Found["hit"]["kind"], { icon: IconName; group: string }> = {
  line: { icon: "speech", group: "Script" },
  label: { icon: "label", group: "Labels" },
  character: { icon: "person", group: "Cast" },
  lore: { icon: "book", group: "Lorebook" },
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
      complain("The search did not work", error);
    }
  };
  const close = () => {
    props.onClose();
    look("");
  };
  return (
    <Dialog
      open={props.open}
      animation="fade"
      accessibilityLabel="Find anything"
      onOpenChange={({ open }) => !open && close()}
      backdropClass="bg-veil"
      class="flex-1 items-center pt-24"
      style={{ pointerEvents: "box-none" }}
    >
      <View class="w-160 overflow-hidden rounded-(--radius-popup) border border-border bg-popover shadow-xl">
        <Command
          accessibilityLabel="Find anything"
          autoFocus
          filterable={false}
          placeholder="Words of a line, a name, a page"
          query={query()}
          items={found().map(({ hit }, index) => ({ id: `${index}`, label: hit.excerpt || hit.title, group: KINDS[hit.kind].group }))}
          onQueryChange={(event) => look(event.query)}
          onCancel={close}
          onSelect={({ id }) => {
            const place = found()[Number(id)];
            close();
            if (place) studio.go(place.hit.file, place.at);
          }}
          searchBarClass="h-12 flex-row items-center gap-2.5 border-b border-border px-4"
          searchPrefix={<Icon name="search" class="tint-faint" />}
          searchClass="flex-1 self-stretch bg-transparent text-base text-foreground placeholder:text-faint outline-none"
          listClass="max-h-100 p-1.5"
          groupClass="px-2 pt-2 pb-1 text-xs font-medium text-faint"
          itemClass={`${POPUP_ROW} h-11 selected:bg-chosen`}
          empty={
            <Text class="px-4 py-6 text-center text-sm text-muted-foreground">
              {query().trim() === "" ? "Lines, labels, characters and lore show up here." : "Nothing has these words."}
            </Text>
          }
          renderItem={(item) => {
            const { hit } = found()[Number(item.id)]!;
            return (
              <View class="flex-1 flex-row items-center gap-3">
                <Icon name={KINDS[hit.kind].icon} size="sm" class="tint-faint" />
                <View class="flex-1">
                  <Text class="truncate text-sm text-popover-foreground">{hit.excerpt || hit.title}</Text>
                  <Text class="truncate text-xs text-faint">{hit.title ? `${hit.title} · ${hit.file}` : hit.file}</Text>
                </View>
              </View>
            );
          }}
        />
      </View>
    </Dialog>
  );
}
