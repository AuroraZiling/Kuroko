import { type JSX, Scroll, signal, View } from "nsh";
import { TextView } from "nsh/base";

import type { Studio } from "../studio";
import { TextEditor } from "../text/TextEditor";
import { Tabs } from "../ui";

/** The front matter of a page is for Studio, not for its reader. */
function body(text: string): string {
  return text.replace(/^---\n[\s\S]*?\n---\n/, "");
}

/** A page of the lorebook: written in Markdown on one side, read on the other. */
export function Page(props: { studio: Studio; file: string }): JSX.Element {
  const { studio, file } = props;
  const view = signal<"write" | "both" | "read">("both");
  const buffer = studio.buffer(file);
  if (buffer === null) return <View />;
  return (
    <View class="flex-1">
      <View class="h-11 flex-row items-center px-3">
        <Tabs
          label="View"
          value={view()}
          onChange={view.set}
          items={[
            { value: "write", label: "Write" },
            { value: "both", label: "Side by side" },
            { value: "read", label: "Read" },
          ]}
        />
      </View>
      <View class="flex-1 flex-row border-t border-border">
        <View class={view() === "read" ? "hidden" : "flex-1"}>
          <TextEditor studio={studio} buffer={buffer} label="Page" language="markdown" shown={() => view() !== "read"} />
        </View>
        <View class={view() === "write" ? "hidden" : `flex-1 ${view() === "both" ? "border-l border-border" : ""}`}>
          <Scroll class="flex-1">
            <TextView
              markdown={body(buffer.text())}
              class="w-full max-w-180 self-center px-8 py-6"
              classes={{ root: "text-base text-foreground" }}
            />
          </Scroll>
        </View>
      </View>
    </View>
  );
}
