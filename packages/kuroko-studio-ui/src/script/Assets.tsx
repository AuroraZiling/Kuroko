import { Image, type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { droppedFiles, pickAsset } from "../files";
import type { AssetFile, AssetKind, MissingAsset } from "../native/types";
import { ListHeading } from "../shell/ListHeading";
import type { Studio } from "../studio";
import { type Commands, ContextMenu, Icon, IconButton, type IconName, RING, TextInput } from "../ui";
import { writeBelow } from "./passage";

interface Kind {
  kind: AssetKind;
  title: string;
  icon: IconName;
  /** What shows or plays one. */
  write: (key: string) => string;
}

const PICTURES: readonly Kind[] = [
  { kind: "bg", title: "Backgrounds", icon: "image", write: (key) => `@bg ${key}` },
  { kind: "cg", title: "Event pictures", icon: "image", write: (key) => `@cg ${key}` },
  // The background is a storyboard until one is chosen.
  { kind: "mask", title: "Transition masks", icon: "image", write: (key) => `@bg next_place transition=rule("${key}", 1s)` },
  { kind: "video", title: "Videos", icon: "film", write: (key) => `@video ${key}` },
];

const SOUNDS: readonly Kind[] = [
  { kind: "bgm", title: "Music", icon: "music", write: (key) => `@bgm ${key}` },
  { kind: "bgs", title: "Ambience", icon: "music", write: (key) => `@bgs ${key} ${key}` },
  { kind: "se", title: "Sounds", icon: "sound", write: (key) => `@se ${key}` },
  { kind: "voice", title: "Voices", icon: "speech", write: (key) => `@voice ${key}` },
];

/** Everything the script shows. */
export function Pictures(props: { studio: Studio }): JSX.Element {
  return <Assets studio={props.studio} title="Pictures" kinds={PICTURES} />;
}

/** Everything the script plays. */
export function Sounds(props: { studio: Studio }): JSX.Element {
  return <Assets studio={props.studio} title="Sound" kinds={SOUNDS} />;
}

/** Files of a few kinds: what is there, and what is still to be made. */
function Assets(props: { studio: Studio; title: string; kinds: readonly Kind[] }): JSX.Element {
  const { studio } = props;
  const query = signal("");
  const over = signal<string | null>(null);
  const fits = (key: string) => key.toLowerCase().includes(query().trim().toLowerCase());
  const there = (kind: AssetKind) => studio.snapshot().assets.filter((asset) => asset.kind === kind && fits(asset.key));
  const missing = (kind: AssetKind) =>
    studio.snapshot().unresolved.filter((asset) => asset.kind === kind && fits(asset.key));
  const bring = async (kind: AssetKind, key: string | null) => {
    const file = await pickAsset(kind);
    if (file !== null) studio.importAsset(kind, key, file);
  };
  const take = (kind: AssetKind, key: string | null, files: readonly string[]) => {
    over.set(null);
    for (const file of key === null ? files : files.slice(0, 1)) studio.importAsset(kind, key, file);
  };
  return (
    <View class="flex-1">
      <ListHeading studio={studio} title={props.title} />
      <View class="px-3 pb-2">
        <TextInput label="Find a file" icon="search" placeholder="Find" value={query()} onInput={query.set} />
      </View>
      <Scroll class="flex-1">
        <View class="gap-3 px-2 pb-4">
          <Each of={props.kinds as Kind[]} key={({ kind }) => kind}>
            {(kind) => (
              <View
                onFileDragEnter={() => over.set(kind().kind)}
                onFileDragLeave={() => over() === kind().kind && over.set(null)}
                onFileDrop={({ uris }) => take(kind().kind, null, droppedFiles(uris))}
                class={`rounded-(--radius-card) border border-dashed transition-colors duration-120 ${over() === kind().kind ? "border-accent bg-chosen" : "border-transparent"}`}
              >
                <View class="h-8 flex-row items-center gap-2 pr-0.5 pl-2">
                  <Text class="text-note font-semibold text-muted-foreground">{kind().title}</Text>
                  <Text class="flex-1 text-note text-faint tabular-nums">
                    {there(kind().kind).length + missing(kind().kind).length || ""}
                  </Text>
                  <IconButton
                    size="sm"
                    icon="plus"
                    label={`Import into ${kind().title.toLowerCase()}`}
                    onPress={() => void bring(kind().kind, null)}
                  />
                </View>
                <Each of={missing(kind().kind)} key={(asset) => asset.key}>
                  {(asset) => (
                    <Missing
                      studio={studio}
                      kind={kind()}
                      asset={asset()}
                      over={over() === `${asset().kind}:${asset().key}`}
                      onOver={(now) => over.set(now ? `${asset().kind}:${asset().key}` : null)}
                      onImport={() => void bring(asset().kind, asset().key)}
                      onDrop={(files) => take(asset().kind, asset().key, files)}
                    />
                  )}
                </Each>
                <Each of={there(kind().kind)} key={(asset) => asset.file}>
                  {(asset) => (
                    <Present
                      studio={studio}
                      kind={kind()}
                      asset={asset()}
                      onReplace={() => void bring(kind().kind, asset().key)}
                    />
                  )}
                </Each>
              </View>
            )}
          </Each>
        </View>
      </Scroll>
    </View>
  );
}

const ROW = `h-10 flex-row items-center gap-2.5 rounded-(--radius-control) px-2 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`;

function Present(props: { studio: Studio; kind: Kind; asset: AssetFile; onReplace: () => void }): JSX.Element {
  const { studio } = props;
  const pictured = () => ["bg", "cg", "mask"].includes(props.asset.kind ?? "");
  const write = () => writeBelow(studio, props.kind.write(props.asset.key));
  return (
    <ContextMenu
      commands={[
        { label: "Write into the script", icon: "enter", run: write },
        { label: "Put another file in its place…", icon: "export", run: props.onReplace },
      ]}
    >
      <Base
        accessibilityLabel={`${props.asset.key}, write into the script`}
        onPress={write}
        class={ROW}
      >
        <If
          when={pictured()}
          else={
            <View class="h-6.5 w-11 items-center justify-center rounded-sm bg-muted">
              <Icon name={props.kind.icon} size="sm" class="tint-muted-foreground" />
            </View>
          }
        >
          <Image src={studio.url(props.asset.file)} class="h-6.5 w-11 rounded-sm object-cover" />
        </If>
        <Text class="truncate flex-1 text-body text-foreground">{props.asset.key}</Text>
      </Base>
    </ContextMenu>
  );
}

interface MissingProps {
  studio: Studio;
  kind: Kind;
  asset: MissingAsset;
  over: boolean;
  onOver: (over: boolean) => void;
  onImport: () => void;
  onDrop: (files: readonly string[]) => void;
}

function Missing(props: MissingProps): JSX.Element {
  const show = () => props.asset.file !== null && props.studio.go(props.asset.file, { line: props.asset.line, column: 0 });
  const commands = (): Commands => [
    { label: "Import its file…", icon: "export", run: props.onImport },
    { label: "Show where it is used", icon: "scene", disabled: props.asset.file === null, run: show },
  ];
  return (
    <ContextMenu commands={commands()}>
      <View
        onFileDragEnter={() => props.onOver(true)}
        onFileDragLeave={() => props.onOver(false)}
        onFileDrop={({ uris }) => props.onDrop(droppedFiles(uris))}
      >
        <Base
          accessibilityLabel={`${props.asset.key}, still to be made`}
          onPress={show}
          class={`${ROW} ${props.over ? "bg-chosen" : ""}`}
        >
          <View class="h-6.5 w-11 items-center justify-center rounded-sm border border-dashed border-warning/60">
            <Icon name={props.kind.icon} size="sm" class="tint-warning" />
          </View>
          <Text class="truncate shrink text-body text-foreground">{props.asset.key}</Text>
          <Text class="truncate flex-1 text-note text-faint">{props.asset.description ?? "still to be made"}</Text>
        </Base>
      </View>
    </ContextMenu>
  );
}
