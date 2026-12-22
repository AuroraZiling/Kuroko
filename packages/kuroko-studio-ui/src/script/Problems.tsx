import { type JSX, List, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { pickAsset } from "../files";
import type { Studio } from "../studio";
import { Empty, Icon, IconButton, RING } from "../ui";

const ROW = `h-8 flex-1 flex-row items-center gap-2.5 rounded-(--radius-control) px-2 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`;

/** What the checks found, everywhere in the game. */
export function Problems(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const problems = () =>
    studio.snapshot().problems.toSorted((a, b) => Number(a.severity !== "error") - Number(b.severity !== "error"));
  return (
    <View class="flex-1">
      <If when={studio.snapshot().broken}>
        {(why) => (
          <View class="flex-row items-center gap-2 border-b border-border bg-destructive/10 px-3 py-2">
            <Icon name="error" size="sm" class="tint-destructive" />
            <Text class="flex-1 text-sm text-foreground">{why()}</Text>
          </View>
        )}
      </If>
      <If when={problems().length === 0}>
        <Empty icon="check" title="Nothing is wrong" hint="Broken jumps, unknown names and mistakes in the script would be here." />
      </If>
      <List
        class={problems().length === 0 ? "hidden" : "flex-1"}
        contentClass="px-1.5 py-1.5"
        accessibilityLabel="Problems"
        each={problems()}
        keyExtractor={(problem, index) => `${problem.file}:${problem.range.start.line}:${problem.code}:${index}`}
        estimatedItemSize={32}
      >
        {(problem) => (
          <Base
            accessibilityLabel={`${problem().severity}: ${problem().message}, ${problem().file} line ${problem().range.start.line + 1}`}
            onPress={() => studio.go(problem().file, problem().range.start)}
            class={ROW}
          >
            <Icon
              name={problem().severity === "error" ? "error" : "warning"}
              size="sm"
              class={problem().severity === "error" ? "tint-destructive" : "tint-warning"}
            />
            <Text class="truncate shrink text-sm text-foreground">{problem().message}</Text>
            <Text class="truncate flex-1 text-xs text-muted-foreground">{problem().help ?? ""}</Text>
            <Text class="font-mono text-xs text-faint">{problem().code}</Text>
            <Text class="text-xs text-faint tabular-nums">{`${problem().file}:${problem().range.start.line + 1}`}</Text>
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
        <Empty icon="check" title="Every file is there" hint="Pictures and sounds that are still to be made would be here." />
      </If>
      <List
        class={missing().length === 0 ? "hidden" : "flex-1"}
        contentClass="px-1.5 py-1.5"
        accessibilityLabel="Unresolved assets"
        each={missing()}
        keyExtractor={(asset) => `${asset.kind}:${asset.key}`}
        estimatedItemSize={32}
      >
        {(asset) => (
          <View class="flex-row items-center gap-1">
            <Base
              accessibilityLabel={`${asset().kind} ${asset().key}, used ${asset().uses} times`}
              onPress={() => asset().file !== null && studio.go(asset().file!, { line: asset().line, column: 0 })}
              class={ROW}
            >
              <Text class="w-12 font-mono text-xs text-faint">{asset().kind}</Text>
              <Text class="truncate shrink-0 text-sm text-foreground">{asset().key}</Text>
              <Text class="truncate flex-1 text-xs text-muted-foreground">{asset().description ?? ""}</Text>
              <Text class="truncate max-w-80 font-mono text-xs text-faint">{asset().expected[0] ?? ""}</Text>
              <Text class="text-xs text-faint tabular-nums">{asset().uses === 1 ? "once" : `${asset().uses} times`}</Text>
            </Base>
            <If when={asset().kind !== "sprite"}>
              <IconButton
                size="sm"
                icon="export"
                label={`Import a file for ${asset().key}`}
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
