// One thing of the library, as large as the window. It is looked at, compared and tried here; nothing is written before
// its button is pressed.

import { type JSX, Scroll, signal, Text, untracked, View, type ViewRef } from "nsh";
import { Button as Base, Dialog } from "nsh/base";
import { follow, sizeOf } from "kuroko-player-ui";

import type { CharacterCard } from "../native/types";
import { HEIGHT } from "../stage/space";
import type { Rehearsal } from "../stage/rehearsal";
import type { Studio } from "../studio";
import { Button, Icon, IconButton, RING, Tabs } from "../ui";
import { phrases } from "../wording";
import { t, tn } from "../words";
import { Closeup } from "./Closeup";
import { reveal } from "./commands";
import { layersOf, spriteOf, usualFace } from "./faces";
import { bring } from "./Files";
import { type FileKind, FILES, type Item, lookOf, spaced } from "./items";
import { Film, PLAYED, Staged } from "./Moving";
import { idOf } from "./shown";
import { cropOf, Zoomed } from "./Zoomed";

/** What can be seen on the stage as well as by itself. */
const BOTH: readonly Item["kind"][] = ["bg", "cg", "prop", "character"];
/** What fills the stage, and loses its edges there. */
const FILLS: readonly Item["kind"][] = ["bg", "cg"];

const nameOf = (item: Item) => (item.kind === "character" ? `${item.key}/${item.expression ?? ""}` : idOf(item));

/** The files a thing is made of. */
function filesOf(studio: Studio, item: Item): string[] {
  if (item.kind === "character") {
    const card = studio.character(item.key);
    return card === undefined ? [] : (spriteOf(studio, card, item.expression ?? usualFace(card))?.layers ?? []);
  }
  const file = studio.snapshot().assets.find(({ kind, key }) => kind === item.kind && key === item.key)?.file;
  return file === undefined ? [] : [file];
}

export function Viewing(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio } = props;
  return (
    <If when={studio.viewer.item() !== null}>
      <Large {...props} />
    </If>
  );
}

function Large(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  const { viewer, hand } = studio;
  // It is there until the dialog has gone, which is a moment longer than what it shows.
  let last = untracked(() => viewer.item())!;
  const item = (): Item => (last = viewer.item() ?? last);
  const look = () => lookOf(studio, item());
  const kind = () => item().kind;
  const files = () => filesOf(studio, item());
  const missing = () => studio.snapshot().unresolved.find((asset) => asset.kind === kind() && asset.key === item().key);
  const aim = () => (viewer.goal() ?? hand).aim(item());
  const able = () => aim().does !== "nothing" && (viewer.goal() !== null || (kind() !== "font" && kind() !== "ui"));
  const put = () => {
    if (!able()) return;
    const now = item();
    const goal = viewer.goal() ?? hand;
    viewer.close();
    goal.put(now);
  };
  const about = () => {
    const now = item();
    if (now.kind === "character") return t("Expression of %{name}", { name: studio.character(now.key)?.name ?? now.key });
    if (now.kind === "animation") return t("Movement");
    return now.kind in FILES ? t(FILES[now.kind as FileKind].title) : "";
  };
  const size = () => sizeOf(look().layers[0]?.url ?? "");
  const facts = () =>
    phrases([
      about(),
      size() && !PLAYED.includes(kind()) && `${size()!.width} × ${size()!.height}`,
      files().length === 1 && /\.([^./]+)$/.exec(files()[0]!)?.[1]?.toUpperCase(),
      files().length > 1 && tn(files().length, "%{count} layer", "%{count} layers"),
    ]);
  const staged = () => viewer.way() === "staged" && BOTH.includes(kind());
  const walk = (key: string) => {
    if (key === "ArrowLeft") viewer.step(-1);
    if (key === "ArrowRight") viewer.step(1);
  };
  let body: ViewRef | undefined;
  const arrive = () => body?.focus();
  // What had the keyboard is of the one before.
  follow(
    () => `${nameOf(item())} ${viewer.way()}`,
    () => requestAnimationFrame(arrive),
  );
  return (
    <Dialog
      open
      animation="fade"
      accessibilityLabel={t("%{name}, large", { name: look().name })}
      onOpenChange={({ open }) => !open && viewer.close()}
      backdropClass="bg-veil"
      class="flex-1 p-8"
      style={{ pointerEvents: "box-none" }}
    >
      <View
        testID="viewer"
        // What a control has no use for goes through the list from it as well.
        onKeyDown={({ key, defaultPrevented }) => !defaultPrevented && walk(key)}
        class="flex-1 overflow-hidden rounded-(--radius-popup) border border-border bg-popover shadow-xl"
      >
        <View class="h-13 flex-row items-center gap-3 border-b border-border pr-2 pl-4">
          <View class="min-w-0 shrink">
            <Text role="header" class="truncate text-body font-semibold text-popover-foreground">{look().name}</Text>
            <Text testID="facts" class="truncate text-note text-faint">{facts()}</Text>
          </View>
          <View class="flex-1" />
          <If when={BOTH.includes(kind())}>
            <Tabs
              size="sm"
              label={t("How it is shown")}
              value={viewer.way()}
              items={[
                { value: "alone", label: t("By itself") },
                { value: "staged", label: t("On the stage") },
              ]}
              onChange={viewer.way.set}
            />
          </If>
          <If when={viewer.around().length > 1}>
            <View class="flex-row items-center gap-0.5">
              <IconButton size="sm" icon="previous" label={t("The one before")} keys="left" disabled={viewer.at() < 1} onPress={() => viewer.step(-1)} />
              <Text testID="which" class="min-w-12 text-center text-note text-muted-foreground tabular-nums">{t("%{at} of %{count}", { at: viewer.at() + 1, count: viewer.around().length })}</Text>
              <IconButton size="sm" icon="next" label={t("The next one")} keys="right" disabled={viewer.at() >= viewer.around().length - 1} onPress={() => viewer.step(1)} />
            </View>
          </If>
          <IconButton icon="close" label={t("Close")} keys="escape" onPress={() => viewer.close()} />
        </View>
        <View class="flex-1">
          {/* It has the keyboard, and stands beside the controls and not around them: those keep the keys they use. */}
          <View
            ref={(view) => {
              body = view;
              requestAnimationFrame(arrive);
            }}
            focusable
            role="group"
            testID="viewed"
            accessibilityLabel={t("The preview. Left and right go through the list, Space closes it")}
            captureKeys={["space", "enter", "left", "right"]}
            onKeyDown={({ key, repeat }) => {
              if (key === " " && !repeat) viewer.close();
              else if (key === "Enter" && !repeat) put();
              else walk(key);
            }}
            class="absolute inset-0 outline-none"
          />
          <Each of={[{ key: `${nameOf(item())} ${staged()} ${files().map((file) => studio.url(file)).join()}` }]} key={({ key }) => key}>
            {() => <Shown studio={studio} rehearsal={rehearsal} item={item()} staged={staged()} />}
          </Each>
        </View>
        <If when={kind() === "character" ? studio.character(item().key) : undefined}>{(card) => <Faces studio={studio} card={card()} item={item()} />}</If>
        <View class="min-h-14 flex-row items-center gap-3 border-t border-border px-4 py-2">
          <Text testID="aim" class="min-w-0 flex-1 text-note text-pretty text-muted-foreground">{aim().says}</Text>
          <If when={missing()?.file}>
            {(file) => (
              <Button
                variant="ghost"
                onPress={() => {
                  const { line } = missing()!;
                  viewer.close();
                  studio.go(file(), { line, column: 0 });
                }}
              >
                {t("Show where it is used")}
              </Button>
            )}
          </If>
          <If when={kind() === "character" ? studio.character(item().key) : undefined}>
            {(card) => (
              <Button
                variant="ghost"
                icon="person"
                onPress={() => {
                  const { id } = card();
                  viewer.close();
                  studio.openPerson(id);
                }}
              >
                {t("Open %{name}'s card", { name: card().name })}
              </Button>
            )}
          </If>
          <Button variant="primary" disabled={!able()} onPress={put}>
            {aim().does === "replace" ? t("Replace this one") : t("Insert here")}
          </Button>
        </View>
      </View>
    </Dialog>
  );
}

/** One of them. Another one is drawn anew: nothing of the one before is left meanwhile. */
function Shown(props: { studio: Studio; rehearsal: Rehearsal; item: Item; staged: boolean }): JSX.Element {
  const { studio, rehearsal } = props;
  const { item, staged } = untracked(() => ({ item: props.item, staged: props.staged }));
  const { viewer } = studio;
  const failed = signal<string | null>(null);
  const look = lookOf(studio, item);
  const [file] = filesOf(studio, item);
  const layers = item.kind === "ui" && file !== undefined ? [{ url: studio.url(file) }] : look.layers;
  const label = t("%{name}, as it is", { name: look.name });
  const stage = () => studio.snapshot().manifest.stage;
  const missing = !PLAYED.includes(item.kind) && (item.kind === "video" ? file === undefined : layers.length === 0);
  const cropped = signal(true);
  /** What the stage makes of its size. */
  const told = () => {
    const size = sizeOf(layers[0]?.url ?? "");
    if (size === null) return "";
    if (FILLS.includes(item.kind)) {
      const { left, top } = cropOf(size, stage());
      const [x, y] = [Math.round(left), Math.round(top)];
      if (x > 0) return t("The stage leaves out %{count} pixels at the left and at the right.", { count: x });
      if (y > 0) return t("The stage leaves out %{count} pixels at the top and at the bottom.", { count: y });
      return t("The stage shows all of it.");
    }
    if (item.kind !== "character") return "";
    const drawn = (studio.character(item.key)?.default_scale ?? 1) * HEIGHT * stage().height;
    return t("On the stage it is drawn at %{percent}% of its size.", { percent: Math.round((drawn / size.height) * 100) });
  };
  const picture = (which: Item, side = false): JSX.Element => {
    const own = which === item ? layers : lookOf(studio, which).layers;
    return (
      <View class={`flex-1 ${side ? "border-r border-border" : ""}`}>
        <If when={side || viewer.held() !== null}>
          <View class="h-9 flex-row items-center gap-1 border-b border-border px-3">
            <If when={side}>
              <Icon name="pin" size="xs" class="tint-accent" />
            </If>
            <Text class="min-w-0 flex-1 truncate text-note font-medium text-muted-foreground">{lookOf(studio, which).name}</Text>
            <If when={side}>
              <IconButton size="sm" icon="close" label={t("Compare no longer")} onPress={() => viewer.held.set(null)} />
            </If>
          </View>
        </If>
        <Zoomed
          layers={own}
          label={which === item ? label : lookOf(studio, which).name}
          clear={!FILLS.includes(which.kind)}
          crop={FILLS.includes(which.kind) && cropped() ? stage() : null}
          onFailed={(message) => which === item && failed.set(message)}
        >
          <If when={!side}>
            <If when={FILLS.includes(item.kind)}>
              <Button size="sm" variant="ghost" onPress={() => cropped.update((on) => !on)}>{cropped() ? t("Without the stage’s edges") : t("With the stage’s edges")}</Button>
            </If>
            {/* Beside another picture there is room for the controls alone. */}
            <Text testID="told" class="min-w-0 flex-1 truncate px-2 text-note text-faint">{viewer.held() === null ? told() : ""}</Text>
            <If when={viewer.held() === null && viewer.around().length > 1}>
              <Button size="sm" icon="columns" hint={t("Keeps it beside the others, to tell them apart")} onPress={() => viewer.held.set(item)}>{t("Compare")}</Button>
            </If>
          </If>
        </Zoomed>
      </View>
    );
  };
  if (missing) return <Lacking studio={studio} item={item} />;
  return (
    <If when={failed() === null} else={<Lacking studio={studio} item={item} why={failed()} onRetry={() => failed.set(null)} />}>
      <If
        when={!staged && !PLAYED.includes(item.kind)}
        else={
          <Staged studio={studio} rehearsal={rehearsal} item={item} label={t("%{name} on the stage", { name: look.name })}>
            <Text class="min-w-0 flex-1 truncate px-2 text-note text-faint">{t("A copy of the stage. Nothing is written.")}</Text>
          </Staged>
        }
      >
        <If when={item.kind === "video"} else={
          <View class="flex-1 flex-row">
            <If when={viewer.held()}>{(held) => picture(held(), true)}</If>
            {picture(item)}
          </View>
        }>
          <Film studio={studio} src={studio.url(file!)} label={label} onFailed={failed.set} />
        </If>
      </If>
    </If>
  );
}

/** What stands for something that cannot be seen: what it is to be, why it is not there, and what helps. */
function Lacking(props: { studio: Studio; item: Item; why?: string | null; onRetry?: () => void }): JSX.Element {
  const { studio, item } = props;
  const kind = item.kind as FileKind;
  const missing = () => studio.snapshot().unresolved.find((asset) => asset.kind === kind && asset.key === item.key);
  const words = () =>
    item.kind === "character" ? studio.character(item.key)?.sprites[item.expression ?? ""]?.description : missing()?.description;
  const [file] = filesOf(studio, item);
  return (
    <View class="flex-1 items-center justify-center gap-4 bg-track p-8">
      <Icon name={lookOf(studio, item).icon} size="lg" class="tint-faint" />
      <View class="max-w-130 items-center gap-1.5">
        <Text role="header" class="text-center text-lead font-semibold text-popover-foreground">{lookOf(studio, item).name}</Text>
        <If when={words()}>{(words) => <Text class="text-center text-body text-pretty text-muted-foreground">{words()}</Text>}</If>
        <Text testID="why" class={`text-center text-note text-pretty ${props.why ? "text-destructive" : "text-faint"}`}>
          {props.why ? t("The file cannot be shown: %{why}", { why: props.why }) : t("It has no file yet. The game shows this in its place.")}
        </Text>
        <Text class="text-center font-mono text-note text-faint">{file ?? missing()?.expected[0] ?? ""}</Text>
      </View>
      <View class="flex-row gap-2">
        <If when={props.onRetry}>{(retry) => <Button icon="restart" onPress={retry()}>{t("Try again")}</Button>}</If>
        <If when={item.kind in FILES}>
          <Button variant="primary" icon="export" onPress={() => void bring(studio, kind, item.key)}>{props.why ? t("Replace its file…") : t("Import its file…")}</Button>
        </If>
        <If when={file}>{(file) => <Button variant="ghost" icon="folder" onPress={() => reveal(studio, file())}>{t("Show its file")}</Button>}</If>
      </View>
    </View>
  );
}

/** Their other expressions, from near by. */
function Faces(props: { studio: Studio; card: CharacterCard; item: Item }): JSX.Element {
  const { studio } = props;
  const shown = () => (props.item.kind === "character" ? (props.item.expression ?? usualFace(props.card)) : "");
  return (
    <Scroll horizontal class="shrink-0 border-t border-border" contentClass="p-2">
      <View class="flex-row gap-1.5">
        <Each of={Object.keys(props.card.expressions)} key={(name) => name}>
          {(name) => (
            <Base
              accessibilityLabel={spaced(name())}
              accessibilityState={{ selected: shown() === name() }}
              onPress={() => studio.viewer.turn({ kind: "character", key: props.card.id, expression: name() })}
              class={`w-20 items-center gap-1 rounded-(--radius-control) p-1 transition-colors duration-120 hover:bg-hover active:bg-press ${shown() === name() ? "bg-chosen" : ""} ${RING}`}
            >
              <View class="h-15 w-18 overflow-hidden rounded-(--radius-control) bg-muted">
                <Closeup character={props.card} layers={layersOf(studio, props.card, name())} />
              </View>
              <Text class={`w-18 truncate text-center text-note ${shown() === name() ? "font-semibold text-foreground" : "text-muted-foreground"}`}>{spaced(name())}</Text>
            </Base>
          )}
        </Each>
      </View>
    </Scroll>
  );
}
