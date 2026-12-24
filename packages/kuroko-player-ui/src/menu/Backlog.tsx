import { List, Text, View } from "nsh";
import { t } from "nsh/i18n";

import type { Player } from "../player";
import type { BacklogEntry } from "../runtime/protocol";
import { plainLook } from "../story/look";
import { RichText } from "../story/RichText";
import { Subtitle } from "../story/Subtitle";
import { plain } from "../text";
import { FrameContext, IconButton } from "../ui";

/** The size of what was said, for who reads at the theme's own. */
const SIZE = 18;

function Entry(props: { player: Player; entry: BacklogEntry }) {
  const { player } = props;
  const frame = FrameContext();
  const size = () => SIZE * player.textScale;
  const look = () => plainLook(player);
  const entry = () => props.entry;
  const says = () => plain(entry().runs);
  return (
    <View class="group flex-row items-start gap-4 rounded-(--radius) px-4 py-3 hover:bg-muted">
      <Text
        class={`pt-1 text-base font-semibold text-muted-foreground ${frame().compact ? "w-24" : "w-36"}`}
        style={{ numberOfLines: 2 }}
      >
        {entry().speaker?.name ?? ""}
      </Text>
      <View class="flex-1 pt-0.5">
        <Each of={[entry()]} key={(item) => item.runs}>
          {(item) => (
            <>
              <RichText
                runs={item().runs}
                size={size()}
                lineHeight={1.55}
                color="text-foreground"
                look={look()}
                onTerm={(key) => player.look(key)}
              />
              <Subtitle runs={item().subtitle} size={size()} color="text-muted-foreground" look={look()} />
            </>
          )}
        </Each>
      </View>
      {/* Taller than a line of text: centered on the first one. */}
      <View class="-mt-1.5 flex-row">
        <If when={entry().voice?.path ? entry().voice : null}>
          {(voice) => <IconButton icon="voice" label={t("backlog.voice", { line: says() })} onPress={() => player.replayVoice(voice())} />}
        </If>
        <If when={entry().steps > 0}>
          <IconButton icon="rewind" label={t("backlog.back", { line: says() })} onPress={() => player.rollback(entry().steps)} />
        </If>
      </View>
    </View>
  );
}

/** What was said, newest last. Each line can be gone back to. */
export function Backlog(props: { player: Player }) {
  const entries = props.player.backlog();
  return (
    <List
      each={entries}
      keyExtractor={(entry) => String(entry.steps)}
      estimatedItemSize={64}
      initialScrollAtEnd
      class="flex-1"
      contentStyle={{ gap: 4, paddingBottom: 24 }}
      empty={
        <View class="items-center py-24">
          <Text class="text-base text-muted-foreground">{t("backlog.empty")}</Text>
        </View>
      }
    >
      {(entry) => <Entry player={props.player} entry={entry()} />}
    </List>
  );
}
