import { type Signal, signal } from "nsh";
import { revealPath } from "nsh/desktop";

import { settings } from "../settings";
import type { Studio } from "../studio";
import { complain, counted, type IconName, say } from "../ui";

export const TARGETS: { readonly [target: string]: { title: string; hint: string; icon: IconName } } = {
  web: { title: "Web", hint: "A folder for any web server, or a page on itch.io.", icon: "globe" },
  windows: { title: "Windows", hint: "A folder with the game's program in it.", icon: "screen" },
  macos: { title: "macOS", hint: "An application.", icon: "screen" },
  linux: { title: "Linux", hint: "A folder with the game's program in it.", icon: "screen" },
};

/** `Report` of `kuroko-tools`. */
interface Report {
  ok: boolean;
  out: string;
  entry: string;
  files: number;
  bytes: number;
  diagnostics?: { message: string; file: string }[];
}

const size = (bytes: number) => (bytes < 1e6 ? `${Math.ceil(bytes / 1000)} kB` : `${(bytes / 1e6).toFixed(1)} MB`);

/** What came of an export, in words. */
export function outcome(report: Report): string {
  if (report.ok) return `Exported: ${counted(report.files, "file")}, ${size(report.bytes)}`;
  const problems = report.diagnostics ?? [];
  return `${counted(problems.length, "problem")} to solve first: ${problems[0]?.message ?? ""}`;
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
