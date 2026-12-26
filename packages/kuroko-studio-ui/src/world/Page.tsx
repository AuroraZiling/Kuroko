import { type JSX, Scroll, signal, View } from "nsh";
import { TextView } from "nsh/base";

import type { Studio } from "../studio";
import { TextEditor } from "../text/TextEditor";
import { Tabs } from "../ui";
import { t } from "../words";

/** The front matter of a page is for Studio, not for its reader. */
function body(text: string): string {
  return text.replace(/^---\n[\s\S]*?\n---\n/, "");
}

/** A page of the writer's notes: written in Markdown on one side, read on the other. */
export function Page(props: { studio: Studio; file: string }): JSX.Element {
  const { studio, file } = props;
  const view = signal<"edit" | "both" | "read">("both");
  const buffer = studio.buffer(file);
  if (buffer === null) return <View />;
  return (
    <View class="flex-1">
      <View class="h-12 flex-row items-center px-3">
        <Tabs
          label={t("How the page is shown")}
          value={view()}
          onChange={view.set}
          items={[
            { value: "edit", label: t("Edit") },
            { value: "both", label: t("Side by side") },
            { value: "read", label: t("Read") },
          ]}
        />
      </View>
      {/* In a narrow pane the two sides stand one above the other. */}
      <View class="@container flex-1 border-t border-border">
        <View class="flex-1 flex-row @max-[560px]:flex-col">
          <View class={view() === "read" ? "hidden" : "flex-1"}>
            <TextEditor studio={studio} buffer={buffer} label={t("Page")} language="markdown" shown={() => view() !== "read" && studio.view() === "bible" && studio.section() === "notes"} />
          </View>
          <View class={view() === "edit" ? "hidden" : `flex-1 ${view() === "both" ? "border-border @max-[560px]:border-t @min-[560px]:border-l" : ""}`}>
            <Scroll class="flex-1">
              <TextView
                markdown={body(buffer.text())}
                class="w-full max-w-180 self-center px-8 py-6"
                classes={{ root: "text-lead text-foreground" }}
              />
            </Scroll>
          </View>
        </View>
      </View>
    </View>
  );
}
