import { cleanup, type JSX, View, type ViewRef } from "nsh";

import type { Buffer } from "../buffer";
import { Spot } from "../library/hand";
import { sourceOf } from "../library/items";
import type { CompletionItem } from "../native/types";
import type { Studio } from "../studio";
import { TextEditor } from "../text/TextEditor";
import { t } from "../words";
import { passage, writeBelow } from "./passage";

/** The characters after which something of the game can follow: `complete.rs` knows what. */
const TRIGGERS = "@/#=*({.: ";

/** A scene as it is written. */
export function SourceEditor(props: { studio: Studio; buffer: Buffer; shown: () => boolean }): JSX.Element {
  const { studio, buffer } = props;
  let view: ViewRef | undefined;
  const spot = new Spot(() => view);
  // The editor does not say which line is under the pointer.
  cleanup(
    studio.hand.place({
      over: (_, page) => (props.shown() && spot.has(page) ? { lands: true, says: t("Below the line at the caret") } : null),
      leave: () => {},
      drop: (item) => {
        studio.toScript();
        writeBelow(studio, sourceOf(studio, item));
      },
    }),
  );
  return (
    <View
      ref={(made) => {
        view = made;
      }}
      class="flex-1"
    >
      <TextEditor
        studio={studio}
        buffer={buffer}
        label={t("Script")}
        language="scene"
        code
        shown={props.shown}
        onCaret={(at) => props.shown() && studio.look(buffer.file, at)}
        caret={() => {
          const caret = studio.caret();
          return caret?.file === buffer.file ? caret.at : null;
        }}
        after={() => {
          const end = passage(studio)?.range?.end;
          const lines = buffer.text().split("\n");
          const line = Math.min(end === undefined ? lines.length - 1 : end.column === 0 && end.line > 0 ? end.line - 1 : end.line, lines.length - 1);
          return { line, column: lines[line]!.length };
        }}
        marked={() => {
          const on = studio.staged() ? studio.staging() : null;
          return on?.file === buffer.file ? on.at.line : null;
        }}
        complete={(text, at) =>
          studio.project.complete(buffer.file, text, at.line, at.column) as unknown as CompletionItem[]
        }
        triggers={TRIGGERS}
      />
    </View>
  );
}
