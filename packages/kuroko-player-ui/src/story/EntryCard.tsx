import { Scroll, type ScrollRef, Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { t } from "nsh/i18n";

import { headingFont } from "../fonts";
import type { Lookup, Player } from "../player";
import { plain } from "../text";
import { FrameContext, IconButton, Layer, Settle } from "../ui";
import { plainLook } from "./look";
import { RichText } from "./RichText";

/** The size of what an entry says, for who reads at the theme's own. */
const SIZE = 18;

/** An entry of the glossary, over the story or the page of the menu it was opened from. The story waits for it. */
export function EntryCard(props: { player: Player }) {
  const { player } = props;
  const frame = FrameContext();
  // Its words stay while it goes away.
  let last: Lookup = { key: "", among: [], from: null };
  const lookup = () => (last = player.lookup() ?? last);
  const entry = () => (lookup().key === "" ? null : player.entry(lookup().key));
  const title = () => entry()?.title ?? "";
  const size = () => SIZE * player.textScale;
  const at = () => lookup().among.indexOf(lookup().key);
  let text: ScrollRef | null = null;
  let scrolled = 0;
  const step = (by: number) => {
    const { among } = lookup();
    player.look(among[(at() + by + among.length) % among.length]!, among);
  };
  return (
    <Dialog
      open={player.lookup() !== null}
      animation="fade"
      accessibilityLabel={title()}
      onOpenChange={({ open }) => !open && player.closeLookup()}
      backdropClass="bg-scrim"
      class="flex-1 items-center justify-center"
      style={{ pointerEvents: "box-none" }}
    >
      <Layer
        open={() => player.lookup() !== null}
        close={() => (lookup().from ? player.lookBack() : player.closeLookup())}
        turn={(by) => lookup().among.length > 1 && step(by)}
        scroll={(by) => text?.scrollTo({ y: Math.max(0, scrolled + by * size() * 6) })}
      >
        <Settle from={0.96}>
          <View
            testID="entry"
            class="w-140 gap-4 rounded-(--radius-lg) border border-border bg-card p-6 shadow-xl"
            style={{ transform: [{ scale: frame().scale }] }}
          >
            <View class="flex-row items-start gap-2">
              <If when={lookup().from}>
                <View class="-my-1.5 -ms-2">
                  <IconButton icon="back" label={t("glossary.back")} onPress={() => player.lookBack()} />
                </View>
              </If>
              <Text role="header" class="flex-1 text-xl font-semibold text-card-foreground" style={{ fontFamily: headingFont(player) }}>
                {title()}
              </Text>
              <View class="-my-1.5 -me-2 flex-row items-center">
                <If when={lookup().among.length > 1}>
                  <IconButton icon="previous" label={t("glossary.previous")} onPress={() => step(-1)} />
                  <Text class="px-1.5 text-sm text-muted-foreground tabular-nums">
                    {t("gallery.count", { seen: at() + 1, all: lookup().among.length })}
                  </Text>
                  <IconButton icon="next" label={t("glossary.next")} onPress={() => step(1)} />
                </If>
                <IconButton icon="close" label={t("glossary.close")} onPress={() => player.closeLookup()} />
              </View>
            </View>
            <Each of={entry() ? [entry()!] : []} key={(shown) => shown}>
              {(shown) => (
                <Scroll
                  ref={(ref) => {
                    text = ref;
                    scrolled = 0;
                  }}
                  onScroll={({ offset }) => (scrolled = offset.y)}
                  class="max-h-90"
                  contentClass="gap-3"
                >
                  <Each of={shown().paragraphs} key="index">
                    {(runs) => (
                      <View accessible accessibilityLabel={plain(runs())}>
                        <RichText
                          runs={runs()}
                          size={size()}
                          lineHeight={1.6}
                          color="text-card-foreground"
                          look={plainLook(player)}
                          onTerm={(key) => player.followTerm(key)}
                        />
                      </View>
                    )}
                  </Each>
                  <If when={shown().paragraphs.length === 0}>
                    <Text class="text-base text-muted-foreground">{t("glossary.nothing")}</Text>
                  </If>
                </Scroll>
              )}
            </Each>
          </View>
        </Settle>
      </Layer>
    </Dialog>
  );
}
