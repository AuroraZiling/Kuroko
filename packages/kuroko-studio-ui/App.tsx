import { exists } from "fs/promises";
import { cleanup, type JSX, mount, resource, signal, View } from "nsh";
import { Application, Window } from "nsh/desktop";
import { addTranslations } from "nsh/i18n";
import { TRANSLATIONS } from "kuroko-player-ui";
import { StudioProject } from "kuroko/studio";

import { pickFolder } from "./src/files";
import { loadSettings, remember, rememberGame, settings } from "./src/settings";
import { Shell } from "./src/shell/Shell";
import { Welcome } from "./src/shell/Welcome";
import { Studio } from "./src/studio";
import { wear } from "./src/theme";
import { complain, Dialog, Toaster } from "./src/ui";
import { language, speakStudio, t } from "./src/words";

const studio = signal<Studio | null>(null);
const leaving = signal(false);

/** Opens the game in `folder`, in place of the one that is open. */
function open(folder: string): void {
  let next: Studio;
  try {
    next = new Studio(StudioProject.open(folder));
  } catch (error) {
    complain(t("The game did not open"), error);
    return;
  }
  studio()?.close();
  const { folder: place, manifest, look } = next.snapshot();
  wear(look);
  studio.set(next);
  rememberGame(place, manifest.title);
}

function create(folder: string, title: string, starter: boolean): void {
  try {
    StudioProject.create(folder, title, starter);
  } catch (error) {
    complain(t("The game was not made"), error);
    return;
  }
  open(folder);
  const place = studio()?.snapshot().folder;
  if (!starter && place !== undefined) remember({ first: { folder: place, played: false } });
}

function leave(): void {
  const now = studio();
  if (now === null) return;
  const { folder, manifest } = now.snapshot();
  now.close();
  // It may have got another title meanwhile.
  rememberGame(folder, manifest.title);
  studio.set(null);
}

/** Closes the window, unless something is unsaved that only the writer can settle. */
function close(): void {
  const now = studio();
  if (now !== null && !now.save()) leaving.set(true);
  else quit();
}

function quit(): void {
  leave();
  Application.quit();
}

function App(): JSX.Element {
  const ready = resource(async () => {
    await loadSettings();
    // `kuroko-studio <folder>` opens that game. The development host has arguments of its own.
    for (const arg of Application.launch().args) {
      if (!(await exists(`${arg}/kuroko.json`).catch(() => false))) continue;
      open(arg);
      break;
    }
    return true;
  });
  cleanup(leave);
  const openAnother = async () => {
    const folder = await pickFolder(t("Open a game"), t("Open"), settings().recents[0]?.folder ?? null);
    if (folder !== null) open(folder);
  };
  return (
    <View class="flex-1 bg-panel">
      <If when={ready()}>
        {/* Everything is written anew in another language. */}
        <Each of={[language()]} key={(language) => language}>
          {() => (
            <Each of={[studio()]} key={(studio) => studio}>
              {(shown) => {
                const now = shown();
                return now === null ? (
                  <Welcome onOpen={open} onCreate={create} />
                ) : (
                  <Shell studio={now} onOpen={() => void openAnother()} onLeave={leave} />
                );
              }}
            </Each>
          )}
        </Each>
      </If>
      <Dialog
        open={leaving()}
        danger
        title={t("Close without your last changes?")}
        message={t("%{conflicts}: another program changed it too, and nobody chose a version yet. Yours is not kept in the game; a copy stays in .cache/recovered.", { conflicts: studio()?.snapshot().conflicts.join(", ") ?? "" })}
        action={t("Close")}
        onClose={() => leaving.set(false)}
        onConfirm={quit}
      />
      <Toaster />
    </View>
  );
}

// Studio shows the player, whose words come with its own app only. It speaks the computer's language until the settings are read.
addTranslations(TRANSLATIONS);
speakStudio(null);

mount(() => (
  <Window
    id="main"
    title={studio() ? `${studio()!.snapshot().manifest.title} — Kuroko Studio` : "Kuroko Studio"}
    titleBar={{ style: "hidden", height: 48 }}
    defaultSize={{ width: 1480, height: 920 }}
    minSize={{ width: 1024, height: 640 }}
    restoreBounds
    closeOnPress={false}
    onClosePress={close}
    onFocusChange={({ focused }) => !focused && studio()?.save()}
  >
    <App />
  </Window>
));
