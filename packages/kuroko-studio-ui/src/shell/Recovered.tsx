// The versions in `.cache/recovered`: what was replaced, taken out or not chosen, with the way back.

import { type JSX, List, signal, Text, View } from "nsh";
import { Button as Base, Dialog } from "nsh/base";
import { follow } from "kuroko-player-ui";

import { reveal } from "../library/commands";
import { size } from "../look/exports";
import type { Kept } from "../native/types";
import type { Studio } from "../studio";
import { Empty, Icon, IconButton, type IconName, RING, TextInput, Tooltip } from "../ui";
import { moment, phrases } from "../wording";
import { t, w } from "../words";

const FOLDER = ".cache/recovered";
/** More than can be seen at once are looked through by name. */
const MANY = 8;

const KINDS: { readonly [kind in Kept["kind"]]: { icon: IconName; label: string } } = {
  text: { icon: "paragraph", label: w("Text") },
  picture: { icon: "image", label: w("Picture") },
  sound: { icon: "sound", label: w("Sound") },
  video: { icon: "film", label: w("Video") },
  other: { icon: "layers", label: w("File") },
};

const FOLDERS: readonly (readonly [string, Kept["kind"]])[] = [
  ["audio", "sound"],
  ["video", "video"],
];
const PICTURED: readonly string[] = [".png", ".webp", ".jpg", ".jpeg"];

/** What a file that is no text is looked at as. */
export function kindOf(file: string): Kept["kind"] {
  const known = FOLDERS.find(([folder]) => file.startsWith(`assets/${folder}/`));
  if (known !== undefined) return known[1];
  return PICTURED.some((end) => file.toLowerCase().endsWith(end)) ? "picture" : "other";
}

export function Recovered(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const { comparing } = studio;
  const sought = signal("");
  follow(comparing.listing, (open) => open && sought.set(""));
  return (
    <Dialog
      open={comparing.listing()}
      animation="fade"
      accessibilityLabel={t("Kept versions")}
      onOpenChange={({ open }) => !open && comparing.listing.set(false)}
      backdropClass="bg-veil"
      class="flex-1 items-center justify-center p-8"
      style={{ pointerEvents: "box-none" }}
    >
      <View testID="kept" class="h-150 max-h-full w-170 overflow-hidden rounded-(--radius-popup) border border-border bg-popover shadow-xl">
        <View class="flex-row items-start gap-3 border-b border-border py-3 pr-2 pl-4">
          <View class="min-w-0 flex-1 gap-0.5">
            <Text role="header" class="text-lead font-semibold text-popover-foreground">{t("Kept versions")}</Text>
            <Text class="text-note text-pretty text-muted-foreground">{t("What was replaced, removed or not chosen stays in %{folder}. Nothing of it is in the game.", { folder: FOLDER })}</Text>
          </View>
          <IconButton icon="close" label={t("Close")} keys="escape" onPress={() => comparing.listing.set(false)} />
        </View>
        <If when={comparing.listing()}>
          {() => {
            const all = comparing.kept();
            const found = () => {
              const words = sought().trim().toLowerCase();
              return all.filter(({ file, name }) => (file ?? name).toLowerCase().includes(words));
            };
            if (all.length === 0) {
              return <Empty icon="clock" title={t("Nothing was kept yet")} hint={t("Once something is replaced or removed, the version of before is here.")} />;
            }
            return (
              <>
                <If when={all.length > MANY}>
                  <View class="px-3 pt-3">
                    <TextInput label={t("Find a file")} placeholder={t("Find a file")} value={sought()} onInput={sought.set} />
                  </View>
                </If>
                <List
                  class="flex-1"
                  contentClass="p-2"
                  accessibilityLabel={t("Kept versions")}
                  each={found()}
                  keyExtractor={({ name }) => name}
                  estimatedItemSize={48}
                >
                  {(kept) => <Row studio={studio} kept={kept()} />}
                </List>
              </>
            );
          }}
        </If>
      </View>
    </Dialog>
  );
}

function Row(props: { studio: Studio; kept: Kept }): JSX.Element {
  const { studio } = props;
  const kept = () => props.kept;
  const name = () => kept().file ?? kept().name;
  const about = () => phrases([t(KINDS[kept().kind].label), moment(kept().at), size(kept().size), kept().file === null && t("nobody knows which file it was")]);
  const show = () => reveal(studio, `${FOLDER}/${kept().name}`);
  return (
    <View class="h-12 flex-row items-center gap-1">
      <Base
        accessibilityLabel={phrases([name(), about()])}
        disabled={kept().file === null}
        onPress={() => studio.comparing.showKept(kept().name, kept().file!)}
        class={`h-11 min-w-0 flex-1 flex-row items-center gap-2.5 rounded-(--radius-control) px-2 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
      >
        <Icon name={KINDS[kept().kind].icon} size="sm" class="tint-faint" />
        <View class="min-w-0 flex-1">
          <Text class="truncate text-body text-popover-foreground">{name()}</Text>
          <Text class="truncate text-note text-faint">{about()}</Text>
        </View>
        <If when={kept().file !== null}>
          <Tooltip label={t("Compare it with the one of now")} />
        </If>
      </Base>
      <IconButton size="sm" icon="folder" label={t("Show its file")} onPress={show} />
    </View>
  );
}
