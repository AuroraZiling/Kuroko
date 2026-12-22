// Scenes as the visual editor's documents, and back.

import { StudioScript } from "kuroko/studio";

import type { DocNode, Placed } from "./types";

/** A scene as a document. */
export const readScene = (source: string) => StudioScript.read(source) as Placed;

/** The scene `source` with the document `doc` in it. What did not change stays as it is written. */
export const mergeScene = (source: string, doc: DocNode) => StudioScript.merge(source, doc) as Placed & { text: string };
