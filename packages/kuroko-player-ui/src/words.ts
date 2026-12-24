import de from "../locales/de.json";
import en from "../locales/en.json";
import es from "../locales/es.json";
import fr from "../locales/fr.json";
import ja from "../locales/ja.json";
import ko from "../locales/ko.json";
import pt from "../locales/pt-BR.json";
import ru from "../locales/ru.json";
import zhCN from "../locales/zh-CN.json";
import zhTW from "../locales/zh-TW.json";

export type MenuWords = Readonly<Record<string, string>>;

/**
 * The interface's words by language, for `addTranslations`: an app ships only the translations of its own folder, so one
 * that shows this interface adds them itself.
 */
export const TRANSLATIONS: Readonly<Record<string, Record<string, string>>> = {
  de,
  en,
  es,
  fr,
  ja,
  ko,
  "pt-BR": pt,
  ru,
  "zh-CN": zhCN,
  "zh-TW": zhTW,
};

/** Whether `tag` is Chinese in the traditional script. */
const traditional = (tag: string) => /^zh\b.*-(hant|tw|hk|mo)\b/i.test(tag);

/** The language of these that serves `tag`: the same in another country is better than English. `null` for none. */
export function servedBy(tag: string): string | null {
  if (traditional(tag)) return "zh-TW";
  const first = (of: string) => of.split("-")[0]!.toLowerCase();
  return Object.keys(TRANSLATIONS).find((known) => first(known) === first(tag)) ?? null;
}

/** All words for `tag`, in English where there are none, with `own` in their place where a game has some. */
export function wordsIn(tag: string, own: MenuWords = {}): Record<string, string> {
  return { ...en, ...TRANSLATIONS[servedBy(tag) ?? "en"], ...own };
}
