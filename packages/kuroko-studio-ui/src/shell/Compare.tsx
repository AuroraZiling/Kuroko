// Two versions of one file, beside each other and as large as the window. What each button puts in place of what is said
// right at it; nothing is written before one is pressed.

import { type JSX, Scroll, signal, Text, untracked, View, type ViewRef } from "nsh";
import { Button as Base, Dialog, DiffView, type DiffViewRef } from "nsh/base";
import { follow } from "kuroko-player-ui";

import type { Comparing, Comparison } from "../comparing";
import { urlOf } from "../files";
import { Film } from "../library/Moving";
import { Zoomed } from "../library/Zoomed";
import { size } from "../look/exports";
import type { Change, Passage, Version } from "../native/types";
import { remember, settings } from "../settings";
import type { Studio } from "../studio";
import { Button, counted, Empty, Icon, IconButton, RING, Tabs } from "../ui";
import { moment, phrases } from "../wording";
import { t, tn } from "../words";
import { kindOf } from "./Recovered";

/** The color of each side, wherever it is one. */
const SIDES = {
  left: { sign: "−", tint: "text-destructive", ground: "bg-destructive/8", word: "bg-destructive/25" },
  right: { sign: "+", tint: "text-success", ground: "bg-success/10", word: "bg-success/30" },
} as const;
type Side = keyof typeof SIDES;

/** More lines of one change than anybody reads in a list. */
const LINES = 60;

export function Compare(props: { studio: Studio }): JSX.Element {
  const { comparing } = props.studio;
  return (
    <If when={comparing.open() !== null}>
      <Large studio={props.studio} comparing={comparing} />
    </If>
  );
}

/** What the language of a file is called, for its colors. */
function languageOf(file: string): string | undefined {
  if (file.endsWith(".scene.md")) return "scene";
  return { md: "markdown", yaml: "yaml", json: "json" }[file.slice(file.lastIndexOf(".") + 1)];
}

function Large(props: { studio: Studio; comparing: Comparing }): JSX.Element {
  const { studio, comparing } = props;
  // It is there until the dialog has gone, which is a moment longer than what it shows.
  let last = untracked(() => comparing.open())!;
  const now = (): Comparison => (last = comparing.open() ?? last);
  const compared = () => now().compared;
  const kept = () => now().copy !== null;
  const media = () => compared().left.state === "media" || compared().right.state === "media";
  const same = () => compared().count === 0 && compared().left.state === "text" && compared().right.state === "text";
  const way = () => settings().comparing;
  const at = signal(-1);
  let diff: DiffViewRef | undefined;
  const rows = new Map<number, ViewRef>();
  const goTo = (to: number) => {
    at.set(to);
    if (untracked(way) === "list") rows.get(to)?.focus();
    else diff?.goToHunk(to);
  };
  const names = (side: Side) =>
    side === "left" ? (kept() ? t("As it is now") : t("On disk, from the other program")) : kept() ? t("The kept version") : t("Yours, not saved yet");
  // Other texts have other changes.
  follow(compared, () => at.set(-1));
  // Somebody writes to it while it is looked at.
  follow(studio.revision, () => comparing.check());
  const count = () => compared().count;
  /** The list has the first ones only. */
  const reach = () => (way() === "list" ? compared().changes.length : count());
  return (
    <Dialog
      open
      animation="fade"
      accessibilityLabel={t("Two versions of %{file}", { file: now().file })}
      onOpenChange={({ open }) => !open && comparing.close()}
      backdropClass="bg-veil"
      class="flex-1 p-8"
      style={{ pointerEvents: "box-none" }}
    >
      <View testID="comparison" class="flex-1 overflow-hidden rounded-(--radius-popup) border border-border bg-popover shadow-xl">
        <View class="min-h-13 flex-row items-center gap-3 border-b border-border pr-2 pl-4">
          <View class="min-w-0 flex-1">
            <Text role="header" class="truncate text-body font-semibold text-popover-foreground">{now().file}</Text>
            <Text testID="differs" class="truncate text-note text-faint">
              {phrases([
                kept() ? t("A version that was kept") : t("Another program changed it while you were writing in it"),
                !media() && (same() ? t("no difference") : tn(count(), "1 change", "%{count} changes")),
              ])}
            </Text>
          </View>
          <If when={!media() && !same()}>
            <Tabs
              size="sm"
              label={t("How the versions are shown")}
              value={way()}
              items={[
                { value: "split", label: t("Side by side") },
                { value: "unified", label: t("In one column") },
                { value: "list", label: t("Changes only") },
              ]}
              onChange={(comparing) => {
                at.set(-1);
                remember({ comparing });
              }}
            />
            <View class="flex-row items-center gap-0.5">
              <IconButton size="sm" icon="up" label={t("The change before")} disabled={at() < 1} onPress={() => goTo(at() - 1)} />
              <Text testID="which-change" accessibilityLiveRegion="polite" class="min-w-12 text-center text-note text-muted-foreground tabular-nums">
                {at() < 0 ? `${count()}` : t("%{at} of %{count}", { at: at() + 1, count: count() })}
              </Text>
              <IconButton size="sm" icon="down" label={t("The next change")} disabled={at() >= reach() - 1} onPress={() => goTo(at() + 1)} />
            </View>
          </If>
          <If when={!kept()}>
            <Button size="sm" variant="ghost" onPress={() => comparing.postpone(now().file)}>{t("Decide later")}</Button>
          </If>
          <IconButton icon="close" label={t("Close")} keys="escape" onPress={() => comparing.close()} />
        </View>
        <View accessibilityLiveRegion="polite">
          <If when={comparing.late()}>
            <View class="flex-row items-center gap-2.5 border-b border-border bg-warning/12 px-4 py-2">
              <Icon name="warning" class="tint-warning" />
              <Text class="flex-1 text-body text-foreground">{t("The file was changed again meanwhile. Nothing was written. Look at the newest version before you choose.")}</Text>
              <Button size="sm" variant="primary" onPress={() => comparing.renew()}>{t("Show the newest")}</Button>
            </View>
          </If>
        </View>
        <View class="flex-row border-b border-border">
          <Head side="left" name={names("left")} version={compared().left} conflict={!kept()} />
          <Head side="right" name={names("right")} version={compared().right} conflict={!kept()} />
        </View>
        <Each of={[compared()]} key={({ seen }) => seen}>
          {(shown) => {
            const { file, left, right, changes, count } = untracked(shown);
            if (untracked(media)) {
              return (
                <View class="flex-1 flex-row">
                  <Media studio={studio} file={file} version={left} name={names("left")} />
                  <Media studio={studio} file={file} version={right} name={names("right")} last />
                </View>
              );
            }
            if (untracked(same)) return <Empty icon="check" title={t("Both are the same")} hint={t("There is nothing to choose between them.")} />;
            return (
              <If
                when={way() === "list"}
                else={
                  <DiffView
                    ref={(ref: DiffViewRef) => {
                      diff = ref;
                    }}
                    testID="diff"
                    accessibilityLabel={t("Two versions of %{file}", { file })}
                    class="flex-1"
                    oldValue={left.text ?? ""}
                    newValue={right.text ?? ""}
                    language={languageOf(file)}
                    layout={way() === "unified" ? "unified" : "split"}
                    indicators="classic"
                    softWrap
                    classes={{
                      gutter: "bg-transparent",
                      lineNumber: "text-faint",
                      lineDeleted: SIDES.left.ground,
                      lineAdded: SIDES.right.ground,
                      wordDeleted: SIDES.left.word,
                      wordAdded: SIDES.right.word,
                      indicatorDeleted: SIDES.left.tint,
                      indicatorAdded: SIDES.right.tint,
                      filler: "bg-track",
                      separator: "bg-panel",
                    }}
                    renderSeparator={({ gap, lines }) => (
                      <Base onPress={() => diff?.expand(gap, null, lines)} class={`h-5 flex-1 items-center justify-center bg-panel hover:bg-hover active:bg-press ${RING}`}>
                        <Text class="text-note leading-5 text-muted-foreground">{tn(lines, "%{count} line that is the same", "%{count} lines that are the same")}</Text>
                      </Base>
                    )}
                  />
                }
              >
                <Changes file={file} changes={changes} count={count} left={names("left")} right={names("right")} rows={rows} />
              </If>
            );
          }}
        </Each>
        <Decision studio={studio} comparing={comparing} now={now} same={same()} />
      </View>
    </Dialog>
  );
}

/** Whose version a side is, and what there is to know about it. */
function Head(props: { side: Side; name: string; version: Version; conflict: boolean }): JSX.Element {
  const look = SIDES[props.side];
  const version = () => props.version;
  const about = () => {
    const { state, line, at, size: bytes } = version();
    if (state === "gone") return props.conflict ? t("The other program deleted the file.") : t("The game has no such file now.");
    if (state === "unreadable") return t("It cannot be read as text: line %{line} is not UTF-8.", { line: line ?? 1 });
    return phrases([
      at !== null && t("Written %{when}", { when: moment(at) }),
      state === "media" && bytes !== null && size(bytes),
      props.conflict && props.side === "right" && t("The stage shows this one until you choose."),
    ]);
  };
  return (
    <View class={`min-w-0 flex-1 gap-0.5 px-4 py-2 ${props.side === "left" ? "border-r border-border" : ""}`} testID={`version-${props.side}`}>
      <View class="flex-row items-center gap-2">
        <Text accessible={false} class={`font-mono text-body font-semibold ${look.tint}`}>{look.sign}</Text>
        <Text class="min-w-0 flex-1 truncate text-body font-medium text-popover-foreground">{props.name}</Text>
      </View>
      <If when={about() || undefined}>{(about) => <Text class="text-note text-muted-foreground">{about()}</Text>}</If>
      <If when={version().path?.startsWith(".cache/") && version().path}>
        {(path) => <Text class="font-mono text-note text-muted-foreground" style={{ userSelect: "text" }}>{path()}</Text>}
      </If>
      <If when={version().wrong}>
        {(wrong) => (
          <View class="flex-row items-start gap-1.5">
            <View class="pt-0.5">
              <Icon name="error" size="xs" class="tint-destructive" />
            </View>
            <Text class="line-clamp-3 min-w-0 flex-1 text-note text-foreground">
              {[
                phrases([counted(wrong().count, "problem"), wrong().first !== null && t("line %{line}", { line: wrong().first!.line })]),
                wrong().message,
              ].join(": ")}
              {wrong().breaks ? ` ${t("The files make no game with it. The stage would stay at the last version that did.")}` : ""}
            </Text>
          </View>
        )}
      </If>
    </View>
  );
}

/** The changes one below the other, each to be read by itself: short, and said in full to who does not see them. */
function Changes(props: { file: string; changes: readonly Change[]; count: number; left: string; right: string; rows: Map<number, ViewRef> }): JSX.Element {
  const { file, changes, count, left, right, rows } = untracked(() => ({ ...props }));
  const label = ({ before, after }: Change, at: number) => {
    const which = t("Change %{at} of %{count}, line %{line}", { at: at + 1, count, line: after.line });
    const text = ({ lines }: Passage) => lines.map((parts) => parts.join("")).join("\n");
    const said = [before.lines.length > 0 && `${left}: ${text(before)}`, after.lines.length > 0 && `${right}: ${text(after)}`];
    return [which, ...said.filter(Boolean)].join("\n");
  };
  return (
    <Scroll class="flex-1" testID="changes">
      <View role="list" accessibilityLabel={t("What differs in %{file}", { file })} class="gap-2 p-3">
        <Each of={changes} key={(_, at) => at}>
          {(change, at) => (
            <View
              ref={(row: ViewRef) => {
                rows.set(untracked(at), row);
              }}
              role="group"
              focusable
              accessibilityLabel={label(untracked(change), untracked(at))}
              class="overflow-hidden rounded-(--radius-control) border border-border focus-visible:outline-2 focus-visible:outline-ring"
            >
              <Text class="border-b border-border bg-panel px-3 py-1 text-note text-muted-foreground tabular-nums">{t("Line %{line}", { line: change().after.line })}</Text>
              <Lines side="left" passage={change().before} />
              <Lines side="right" passage={change().after} />
            </View>
          )}
        </Each>
        <If when={count > changes.length}>
          <Text class="px-1 text-note text-muted-foreground">{t("These are the first %{count}. The others are there side by side.", { count: changes.length })}</Text>
        </If>
      </View>
    </Scroll>
  );
}

function Lines(props: { side: Side; passage: Passage }): JSX.Element {
  const { side, passage } = untracked(() => ({ ...props }));
  const look = SIDES[side];
  const more = passage.lines.length - LINES;
  return (
    <If when={passage.lines.length > 0}>
      <View class={look.ground}>
        <Each of={passage.lines.slice(0, LINES)} key={(_, at) => at}>
          {(line) => (
            <View class="flex-row items-start gap-2 px-3 py-0.5">
              <Text class={`font-mono text-note leading-5 ${look.tint}`}>{look.sign}</Text>
              <Text class="min-w-0 flex-1 font-mono text-note leading-5 text-foreground">
                {line()[0]}
                <Text class={`rounded-sm ${look.word}`}>{line()[1]}</Text>
                {line()[2]}
              </Text>
            </View>
          )}
        </Each>
        <If when={more > 0}>
          <Text class="px-3 py-0.5 text-note text-muted-foreground">{tn(more, "and %{count} more line", "and %{count} more lines")}</Text>
        </If>
      </View>
    </If>
  );
}

/** A version that is no text: seen, or heard. */
function Media(props: { studio: Studio; file: string; version: Version; name: string; last?: boolean }): JSX.Element {
  const { studio, file, version, name } = untracked(() => ({ ...props }));
  const failed = signal<string | null>(null);
  const kind = kindOf(file);
  const { path } = version;
  // What is in the game may have been replaced while NSH has the picture of before.
  const url = path === null ? "" : path.startsWith(".cache/") ? urlOf(`${studio.snapshot().folder}/${path}`) : studio.url(path);
  const heard = () => path !== null && studio.listener.heard() === path;
  const nothing = (why: string) => (
    <View class="flex-1 items-center justify-center bg-track p-6">
      <Text class="text-center text-note text-pretty text-muted-foreground">{why}</Text>
    </View>
  );
  const shown = () => {
    if (path === null) return nothing(t("There is no file."));
    if (kind === "picture") return <Zoomed clear layers={[{ url }]} label={name} onFailed={failed.set} />;
    if (kind === "video") return <Film studio={studio} src={url} label={name} onFailed={failed.set} />;
    if (kind === "sound") {
      return (
        <View class="flex-1 items-center justify-center bg-track p-6">
          <Button icon={heard() ? "stop" : "play"} onPress={() => studio.listener.toggle(path)}>{heard() ? t("Stop") : t("Listen")}</Button>
        </View>
      );
    }
    return nothing(t("This kind of file cannot be shown here."));
  };
  return (
    <View role="group" accessibilityLabel={name} class={`min-w-0 flex-1 ${props.last ? "" : "border-r border-border"}`}>
      <If when={failed()} else={shown()}>{(why) => nothing(t("The file cannot be shown: %{why}", { why: why() }))}</If>
    </View>
  );
}

/** The buttons, each with what it puts in place of what. */
function Decision(props: { studio: Studio; comparing: Comparing; now: () => Comparison; same: boolean }): JSX.Element {
  const { comparing, now } = props;
  const left = () => now().compared.left;
  const off = () => comparing.late();
  const theirs = () =>
    left().state === "gone" ? t("The file stays deleted. What you wrote goes to .cache/recovered.") : t("Takes the version on disk into Studio. What you wrote goes to .cache/recovered.");
  const mine = () =>
    left().state === "gone" ? t("Writes the file again, with what you wrote.") : t("Writes yours over the file on disk. The other version goes to .cache/recovered.");
  const back = () => {
    if (props.same) return t("The file has this in it already.");
    return left().state === "gone" ? t("Puts the kept version into the game.") : t("Puts the kept version in place of the one of now, which goes to .cache/recovered.");
  };
  const says = "min-w-0 flex-1 text-note text-pretty text-muted-foreground";
  return (
    <View class="min-h-14 flex-row items-stretch border-t border-border">
      <If
        when={now().copy === null}
        else={
          <View class="flex-1 flex-row items-center gap-3 px-4 py-2.5">
            <Text testID="puts-back" class={says}>{back()}</Text>
            <Button variant="primary" disabled={off() || props.same} onPress={() => comparing.putBack()}>{t("Put it back")}</Button>
          </View>
        }
      >
        <View class="flex-1 flex-row items-center gap-3 border-r border-border px-4 py-2.5">
          <Button disabled={off()} onPress={() => comparing.decide(false)}>{t("Take theirs")}</Button>
          <Text testID="theirs" class={says}>{theirs()}</Text>
        </View>
        <View class="flex-1 flex-row items-center gap-3 px-4 py-2.5">
          <Button variant="primary" disabled={off()} onPress={() => comparing.decide(true)}>{t("Keep mine")}</Button>
          <Text testID="mine" class={says}>{mine()}</Text>
        </View>
      </If>
    </View>
  );
}
