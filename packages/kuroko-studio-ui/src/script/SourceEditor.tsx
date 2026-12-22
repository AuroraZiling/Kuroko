import type { JSX } from "nsh";

import type { Buffer } from "../buffer";
import type { CompletionItem } from "../native/types";
import type { Studio } from "../studio";
import { TextEditor } from "../text/TextEditor";

/** The characters after which something of the game can follow: `complete.rs` knows what. */
const TRIGGERS = "@/#=*({.: ";

/** A scene as it is written. */
export function SourceEditor(props: { studio: Studio; buffer: Buffer; shown: () => boolean }): JSX.Element {
  const { studio, buffer } = props;
  return (
    <TextEditor
      studio={studio}
      buffer={buffer}
      label="Script"
      language="scene"
      code
      shown={props.shown}
      onCaret={(at) => props.shown() && studio.look(buffer.file, at)}
      complete={(text, at) =>
        studio.project.complete(buffer.file, text, at.line, at.column) as unknown as CompletionItem[]
      }
      triggers={TRIGGERS}
    />
  );
}
