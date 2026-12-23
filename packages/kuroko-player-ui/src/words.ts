import en from "../locales/en.json";
import ja from "../locales/ja.json";
import zh from "../locales/zh-CN.json";

/**
 * The interface's words by language, for `addTranslations`: an app ships only the translations of its own folder, so one
 * that shows this interface adds them itself.
 */
export const TRANSLATIONS: Readonly<Record<string, Record<string, string>>> = { en, ja, "zh-CN": zh };
