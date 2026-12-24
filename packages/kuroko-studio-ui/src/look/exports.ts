import { platform, type Signal, signal } from "nsh";
import { revealPath } from "nsh/desktop";

import { settings } from "../settings";
import type { Studio } from "../studio";
import { complain, counted, type IconName, say } from "../ui";

export const TARGETS: { readonly [target: string]: { title: string; hint: string; icon: IconName } } = {
  web: { title: "Web", hint: "To play in a browser: on itch.io, or any web server.", icon: "globe" },
  windows: { title: "Windows", hint: "A program that needs nothing to be installed.", icon: "screen" },
  macos: { title: "macOS", hint: "An application.", icon: "screen" },
  linux: { title: "Linux", hint: "A program that needs nothing to be installed.", icon: "screen" },
};

/** `Report` of `kuroko-tools`. */
interface Report {
  ok: boolean;
  out: string;
  entry: string;
  files: number;
  bytes: number;
  /** What the files of the game weigh, by their kind: in the export, and in the game's folder. */
  assets?: { kind: string; files: number; bytes: number; before: number }[];
  /** Files that nothing uses. */
  left_out?: string[];
  diagnostics?: { message: string; file: string }[];
}

const size = (bytes: number) => (bytes < 1e6 ? `${Math.ceil(bytes / 1000)} kB` : `${(bytes / 1e6).toFixed(1)} MB`);

/** What a writer calls the kinds of files; those of one line belong together. */
const KINDS: readonly (readonly [title: string, kinds: readonly string[]])[] = [
  ["Pictures", ["bg", "cg", "sprite", "face", "prop", "mask"]],
  ["Music and sounds", ["bgm", "bgs", "se"]],
  ["Voices", ["voice"]],
  ["Videos", ["video"]],
];

/** A line of what an export weighs. */
export interface Weight {
  title: string;
  size: string;
  /** What it was in the game's folder, if that was more. */
  before: string | null;
}

/** What an export weighs, from the most to the least. */
export function weights(report: Report): Weight[] {
  const assets = report.assets ?? [];
  const named = KINDS.flatMap(([, kinds]) => kinds);
  const sum = (title: string, belongs: (kind: string) => boolean) => {
    const those = assets.filter(({ kind }) => belongs(kind));
    const add = (of: "bytes" | "before") => those.reduce((sum, asset) => sum + asset[of], 0);
    return { title, bytes: add("bytes"), before: add("before") };
  };
  const all = [
    ...KINDS.map(([title, kinds]) => sum(title, (kind) => kinds.includes(kind))),
    sum("Other files", (kind) => !named.includes(kind)),
  ];
  const program = report.bytes - all.reduce((sum, { bytes }) => sum + bytes, 0);
  return [...all, { title: "The player", bytes: program, before: program }]
    .filter(({ bytes }) => bytes > 0)
    .sort((a, b) => b.bytes - a.bytes)
    .map(({ title, bytes, before }) => ({ title, size: size(bytes), before: before > bytes * 1.02 ? size(before) : null }));
}

/** Which files stayed behind, in a few words. */
export function leftOut(report: Report): string | null {
  const files = report.left_out ?? [];
  if (files.length === 0) return null;
  const names = files.slice(0, 3).map((file) => file.slice(file.lastIndexOf("/") + 1));
  const more = files.length > names.length ? ` and ${files.length - names.length} more` : "";
  return `Left out, because no scene uses ${files.length === 1 ? "it" : "them"}: ${names.join(", ")}${more}`;
}

/** What came of an export, in words. */
export function outcome(report: Report): string {
  if (report.ok) return `Exported: ${counted(report.files, "file")}, ${size(report.bytes)}`;
  const problems = report.diagnostics ?? [];
  return `${counted(problems.length, "problem")} to solve first: ${problems[0]?.message ?? ""}`;
}

/** What is left to do with an export until others can play it. */
export function nextStep(target: string, { entry }: Pick<Report, "entry">, here: string = platform.os): string {
  if (target === "web") return "Zip what is in the folder and put it online. From the disk, browsers do not play it.";
  if (target === "macos") return `Sign “${entry}” on a Mac before you hand it on. macOS opens no app that was changed after it was signed.`;
  if (target === "linux" && here === "windows")
    return `Zip the folder on Linux and hand it on. A zip made on Windows does not say that “${entry}” is a program, and players would have to allow it to run.`;
  return `Zip the folder and hand it on. Players start “${entry}” in it.`;
}

export function showFolder(folder: string): void {
  void revealPath(folder).catch((error: unknown) => complain("The folder was not shown", error));
}

/** The exports of an open game. They go on when nobody looks at them, one at a time: they build into the same folders. */
export class Exports {
  readonly #studio: Studio;
  /** What is exported now, and what is being done for it. */
  readonly doing: Signal<{ target: string; what: string } | null> = signal(null);
  /** What came of the last one of each target. */
  readonly reports: Signal<{ readonly [target: string]: Report }> = signal({});
  /** Whether the writer sees how it goes. */
  watched: () => boolean = () => false;

  constructor(studio: Studio) {
    this.#studio = studio;
  }

  folder(target: string): string {
    const game = this.#studio.snapshot().folder;
    return settings().exports[game]?.[target] ?? `${game}/dist/${target}`;
  }

  async run(target: string): Promise<void> {
    if (this.doing() !== null) return;
    const studio = this.#studio;
    if (!studio.save()) return complain("The game was not exported", "Some changes could not be saved.");
    const { [target]: _, ...others } = this.reports();
    this.reports.set(others);
    this.doing.set({ target, what: "Getting ready" });
    try {
      const report = (await studio.project.export(target, this.folder(target), (what) => this.doing.set({ target, what }))) as Report;
      this.reports.set({ ...others, [target]: report });
      if (!this.watched()) this.#tell(target, report);
    } catch (error) {
      complain("The game was not exported", error);
    } finally {
      this.doing.set(null);
    }
  }

  #tell(target: string, report: Report): void {
    const title = TARGETS[target]?.title ?? target;
    say({
      kind: report.ok ? "done" : "problem",
      title: report.ok ? `The game is ready for ${title}` : `The game was not exported for ${title}`,
      detail: outcome(report),
      action: report.ok ? { label: "Show it", run: () => showFolder(report.out) } : undefined,
    });
  }
}
