import { Scroll, Text, View } from "nsh";
import { Button } from "nsh/base";
import { t } from "nsh/i18n";

import type { Player } from "../player";
import type { GlossaryEntry } from "../runtime/protocol";
import { plain } from "../text";
import { FrameContext, Icon, PRESSABLE, useControl } from "../ui";

function Row(props: { player: Player; entry: GlossaryEntry; onOpen: () => void }) {
  const { moved, press, ring } = useControl(() => props.onOpen(), { silent: true, label: () => props.entry.title, language: () => props.player.game().language });
  const start = () => plain(props.entry.paragraphs[0] ?? []);
  return (
    <Button
      {...moved}
      accessibilityLabel={props.entry.title}
      accessibilityDescription={start()}
      onPress={press}
      class={`flex-1 gap-1 rounded-(--radius) border border-border bg-card px-5 py-3.5 hover:border-primary ${PRESSABLE} ${ring()}`}
    >
      <Text class="text-base font-semibold text-card-foreground" style={{ numberOfLines: 1 }}>
        {props.entry.title}
      </Text>
      <Text class="text-sm leading-5 text-muted-foreground" style={{ numberOfLines: 2 }}>
        {start() || t("glossary.nothing")}
      </Text>
    </Button>
  );
}

/** The words of the story that the player has met and can look up. */
export function Glossary(props: { player: Player }) {
  const { player } = props;
  const frame = FrameContext();
  const page = () => {
    // Its words follow the language of the story.
    player.game();
    return player.glossary();
  };
  const keys = () => page().entries.map(({ key }) => key);
  const columns = () => (frame().compact ? 1 : 2);
  const rows = () => {
    const { entries } = page();
    return Array.from({ length: Math.ceil(entries.length / columns()) }, (_, at) => entries.slice(at * columns(), (at + 1) * columns()));
  };
  return (
    <View class="flex-1 gap-4">
      <Text class="text-sm text-muted-foreground tabular-nums">{t("gallery.count", { seen: page().entries.length, all: page().count })}</Text>
      <If
        when={page().entries.length > 0}
        else={
          <View class="items-center gap-3 py-24">
            <Icon name="glossary" size="lg" class="tint-muted-foreground" />
            <Text class="text-base text-muted-foreground">{t("glossary.empty")}</Text>
          </View>
        }
      >
        <Scroll class="flex-1" contentClass="gap-3 pb-6">
          <Each of={rows()} key="index">
            {(row) => (
              <View class="flex-row gap-3">
                <Each of={row()} key={(entry) => entry.key}>
                  {(entry) => <Row player={player} entry={entry()} onOpen={() => player.look(entry().key, keys())} />}
                </Each>
                <If when={row().length < columns()}>
                  <View class="flex-1" />
                </If>
              </View>
            )}
          </Each>
        </Scroll>
      </If>
    </View>
  );
}
