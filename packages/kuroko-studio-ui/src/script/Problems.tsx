import { type JSX, List, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { pickAsset } from "../files";
import type { AssetKind, Problem } from "../native/types";
import type { Studio } from "../studio";
import { Button, Empty, Icon, IconButton, RING } from "../ui";
import { t, tn, w } from "../words";

const ROW = `h-9 flex-1 flex-row items-center gap-2.5 rounded-(--radius-control) px-2 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`;

/** What the kinds of files are called. */
const KINDS: Record<string, string> = {
  bg: w("Background"),
  cg: w("Event picture"),
  sprite: w("Character"),
  face: w("Face"),
  model: w("Model"),
  mask: w("Mask"),
  video: w("Video"),
  bgm: w("Music"),
  bgs: w("Ambience"),
  se: w("Sound"),
  voice: w("Voice"),
};

const kindOf = (asset: { kind: string }) => t(KINDS[asset.kind] ?? asset.kind);

const SEVERITY: Record<string, string> = { error: w("Error"), warning: w("Warning") };

/** Pictures of a character are taken in on their card. */
const ofSomebody = (kind: AssetKind) => kind === "sprite" || kind === "face" || kind === "model";

/** The code of a file that is not there: those have a list of their own. */
const MISSING = "KRK-W001";

/** What the checks found, everywhere in the game, but for the files still to be made. The worst come first. */
export function problemsOf(studio: Studio): Problem[] {
  return studio
    .snapshot()
    .problems.filter((problem) => problem.code !== MISSING)
    .toSorted((a, b) => Number(a.severity !== "error") - Number(b.severity !== "error"));
}

/** What is wrong with the game. */
export function Problems(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const problems = () => problemsOf(studio);
  return (
    <View class="flex-1">
      <If when={studio.snapshot().broken}>
        {(why) => (
          <View class="flex-row items-center gap-2 border-b border-border bg-destructive/10 px-3 py-2">
            <Icon name="error" size="sm" class="tint-destructive" />
            <Text class="flex-1 text-body text-foreground">{why()}</Text>
          </View>
        )}
      </If>
      <If when={problems().length === 0}>
        <Empty icon="check" title={t("Nothing is wrong")} hint={t("Broken jumps, unknown names and mistakes in the script would be here.")}>
          <If when={studio.snapshot().unresolved.length > 0}>
            <Button size="sm" onPress={() => studio.checks.set("missing")}>{t("See the files that are missing")}</Button>
          </If>
        </Empty>
      </If>
      <List
        class={problems().length === 0 ? "hidden" : "flex-1"}
        contentClass="px-1.5 py-1.5"
        accessibilityLabel={t("Problems")}
        each={problems()}
        keyExtractor={(problem, index) => `${problem.file}:${problem.range.start.line}:${problem.code}:${index}`}
        estimatedItemSize={36}
      >
        {(problem) => (
          <Base
            accessibilityLabel={t("%{severity}: %{message}, %{file} line %{line}", { severity: t(SEVERITY[problem().severity] ?? problem().severity), message: problem().message, file: problem().file, line: problem().range.start.line + 1 })}
            onPress={() => studio.go(problem().file, problem().range.start)}
            class={ROW}
          >
            <Icon
              name={problem().severity === "error" ? "error" : "warning"}
              size="sm"
              class={problem().severity === "error" ? "tint-destructive" : "tint-warning"}
            />
            <Text class="truncate shrink text-body text-foreground">{problem().message}</Text>
            <Text class="truncate flex-1 text-note text-muted-foreground">{problem().help ?? ""}</Text>
            <Text class="font-mono text-note text-faint">{problem().code}</Text>
            <Text class="text-note text-faint tabular-nums">{`${problem().file}:${problem().range.start.line + 1}`}</Text>
          </Base>
        )}
      </List>
    </View>
  );
}

/** The files the script asks for that are not there: the game plays with placeholders. */
export function Unresolved(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const missing = () => studio.snapshot().unresolved;
  return (
    <View class="flex-1">
      <If when={missing().length === 0}>
        <Empty icon="check" title={t("Every file is there")} hint={t("Pictures and sounds that are still to be made would be here.")} />
      </If>
      <List
        class={missing().length === 0 ? "hidden" : "flex-1"}
        contentClass="px-1.5 py-1.5"
        accessibilityLabel={t("Missing assets")}
        each={missing()}
        keyExtractor={(asset) => `${asset.kind}:${asset.key}`}
        estimatedItemSize={36}
      >
        {(asset) => (
          <View class="flex-row items-center gap-1">
            <Base
              accessibilityLabel={`${kindOf(asset())} ${asset().key}, ${asset().uses === 1 ? t("used once") : t("used %{uses} times", { uses: asset().uses })}`}
              onPress={() => asset().file !== null && studio.go(asset().file!, { line: asset().line, column: 0 })}
              class={ROW}
            >
              <Text class="w-24 text-note text-muted-foreground">{kindOf(asset())}</Text>
              <Text class="truncate shrink-0 text-body text-foreground">{asset().key}</Text>
              <Text class="truncate flex-1 text-note text-muted-foreground">{asset().description ?? ""}</Text>
              <Text class="truncate max-w-80 font-mono text-note text-faint">{asset().expected[0] ?? ""}</Text>
              <Text class="w-14 text-right text-note text-faint tabular-nums">
                {tn(asset().uses, "once", "%{count} times")}
              </Text>
            </Base>
            <If when={!ofSomebody(asset().kind)} else={<View class="w-7" />}>
              <IconButton
                size="sm"
                icon="export"
                label={t("Import a file for %{key}", { key: asset().key })}
                onPress={() => {
                  const { kind, key } = asset();
                  void pickAsset(kind).then((file) => file !== null && studio.importAsset(kind, key, file));
                }}
              />
            </If>
          </View>
        )}
      </List>
    </View>
  );
}
