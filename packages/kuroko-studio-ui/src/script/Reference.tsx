import { cleanup, type JSX, Scroll, signal, Text, View } from "nsh";
import { HoverCard, TextView } from "nsh/base";
import { follow } from "kuroko-player-ui";

import { lookOf } from "../library/items";
import { Picture } from "../library/Lift";
import type { CharacterCard, GlossaryPage, LorePage } from "../native/types";
import type { Referent } from "../references";
import type { Studio } from "../studio";
import { Button, IconButton, POPUP } from "../ui";
import { listed } from "../wording";
import { t } from "../words";
import type { Visual } from "./visual";

/** How long the pointer rests before what is known shows: whoever only passes sees nothing. */
const REST_MS = 600;

export interface RefersProps {
  visual: Visual;
  at: () => number | null | undefined;
  about: () => Referent;
  /** What the script calls it. */
  words: () => string;
  /** Its form is open, which says it too. */
  busy?: () => boolean;
  class?: string;
  children: JSX.Element;
}

/** Something in the script with what the game knows of it, for whoever rests on it or asks. The caret stays where it is. */
export function Refers(props: RefersProps): JSX.Element {
  const { visual } = props;
  const open = signal(false);
  /** The writer asked for it: it stays until they go on, wherever the pointer is. */
  let asked = false;
  let from: number | undefined;
  const ask = () => {
    asked = true;
    from = visual.editor.selection.head;
    open.set(true);
  };
  cleanup(visual.record({ at: () => props.at() ?? null, about: () => props.about(), open: ask }));
  follow(() => props.busy?.() ?? false, (busy) => void (busy && open.set(false)));
  follow(visual.revision, () => void (asked && visual.editor.selection.head !== from && open.set(false)));
  return (
    <HoverCard
      open={open()}
      openDelay={REST_MS}
      placement="bottom"
      align="start"
      offset={6}
      margin={12}
      {...POPUP}
      popupClass={`${POPUP.popupClass} w-80 p-3`}
      // An input method has a window of its own at the caret.
      onOpenChange={({ open: now, reason }) => {
        if (!now && reason === "hover" && asked) return;
        asked = false;
        open.set(now && reason === "hover" && !visual.editor.composing && visual.carried() === null && !props.busy?.());
      }}
      trigger={
        <View class={props.class}>{props.children}</View>
      }
    >
      <View testID="reference">
        <Reference studio={visual.studio} about={props.about()} words={props.words()} onLeave={() => open.set(false)} />
      </View>
    </HoverCard>
  );
}

export interface ReferenceProps {
  studio: Studio;
  about: Referent;
  words: string;
  /** It stays beside the script, with all there is to read. */
  kept?: boolean;
  onLeave?: () => void;
}

/** What is known of something, to be read and not to be changed. */
export function Reference(props: ReferenceProps): JSX.Element {
  const { studio } = props;
  const { references } = studio;
  const known = () => references.of(props.about);
  const go = (does: () => void) => () => {
    props.onLeave?.();
    does();
  };
  return (
    <View class="gap-2.5">
      <If when={known()?.person}>{(card) => <Person studio={studio} card={card()} kept={props.kept} />}</If>
      <If when={known()?.page}>{(page) => <Written studio={studio} page={page()} kept={props.kept} />}</If>
      <If when={known() === null}>
        <Text class="text-body text-pretty text-popover-foreground">
          {props.about.kind === "person" ? t("Nobody in the cast is called “%{name}” yet.", { name: props.words }) : t("The glossary has nothing on “%{name}” yet.", { name: props.words })}
        </Text>
      </If>
      <View class="flex-row items-center gap-1">
        <If
          when={known() !== null}
          else={
            <Button size="sm" icon="plus" onPress={go(() => references.make(props.about, props.words))}>
              {props.about.kind === "person" ? t("New character") : t("New glossary entry")}
            </Button>
          }
        >
          <Button size="sm" onPress={go(() => references.open(props.about))}>{t("Open in Bible")}</Button>
          <If when={!props.kept}>
            <Button size="sm" variant="ghost" icon="pin" disabled={references.has(props.about)} onPress={go(() => {
                // The writer is in their line again.
                references.keep(props.about, true);
                studio.toCaret();
              })}>
              {t("Keep beside the script")}
            </Button>
          </If>
        </If>
      </View>
    </View>
  );
}

function Person(props: { studio: Studio; card: CharacterCard; kept?: boolean }): JSX.Element {
  const look = () => lookOf(props.studio, { kind: "character", key: props.card.id });
  const others = () => props.card.aliases.filter((alias) => alias !== props.card.name);
  return (
    <View class="flex-row gap-3">
      <Picture layers={look().layers} icon={look().icon} face class="size-14 rounded-(--radius-control)" />
      <View class="min-w-0 flex-1 gap-0.5">
        <View class="flex-row items-center gap-2">
          <View class="size-2.5 rounded-full" style={{ backgroundColor: props.card.theme_color }} />
          <Text class="min-w-0 shrink truncate text-body font-semibold text-popover-foreground">{props.card.name}</Text>
        </View>
        <If when={others().length > 0}>
          <Text class="text-note text-muted-foreground">{t("Also called %{names}", { names: listed(others()) })}</Text>
        </If>
        <Text class={`text-note text-pretty text-muted-foreground ${props.kept ? "" : "line-clamp-4"}`}>{props.card.profile.trim() || t("Nothing is written about them yet")}</Text>
      </View>
    </View>
  );
}

/** What stands above a page for Studio, and its title, which is said already. */
const body = (text: string): string => text.replace(/^---\n[\s\S]*?\n---\n/, "").replace(/^\s*# [^\n]*\n/, "").trim();

function Written(props: { studio: Studio; page: LorePage | GlossaryPage; kept?: boolean }): JSX.Element {
  const text = () => body(props.studio.buffer(props.page.file)?.text() ?? "");
  return (
    <View class="gap-1">
      <Text class="text-body font-semibold text-popover-foreground">{props.page.title}</Text>
      <If
        when={props.kept && text() !== ""}
        else={<Text class="line-clamp-6 text-note text-pretty text-muted-foreground">{props.page.excerpt || t("Nothing in it yet")}</Text>}
      >
        <TextView markdown={text()} classes={{ root: "text-body text-muted-foreground" }} />
      </If>
    </View>
  );
}

/** What stays beside the script, to be read while the writer goes on. */
export function Beside(props: { studio: Studio }): JSX.Element {
  const { references } = props.studio;
  const words = (about: Referent) => (about.kind === "person" ? about.name : about.kind === "term" ? about.key : about.file);
  const title = (about: Referent) => {
    const known = references.of(about);
    return known === null ? words(about) : (known.person?.name ?? known.page!.title);
  };
  return (
    <If when={references.kept().length > 0}>
      <View
        role="group"
        accessibilityLabel={t("Beside the script")}
        class="border-b border-border bg-background @min-[900px]:w-72 @min-[900px]:border-b-0 @min-[900px]:border-l"
      >
        <Scroll class="max-h-48 @min-[900px]:max-h-none @min-[900px]:flex-1">
          <View class="gap-2 p-2">
            <Each of={[...references.kept()]} key={(about) => `${about.kind}/${words(about)}`}>
              {(about) => (
                <View class="rounded-(--radius-card) border border-border bg-card p-3" role="group" accessibilityLabel={title(about())}>
                  <Reference studio={props.studio} about={about()} words={words(about())} kept />
                  <View class="absolute top-1.5 right-1.5">
                    <IconButton size="sm" icon="close" label={t("Keep %{name} here no longer", { name: title(about()) })} onPress={() => references.keep(about(), false)} />
                  </View>
                </View>
              )}
            </Each>
          </View>
        </Scroll>
      </View>
    </If>
  );
}
