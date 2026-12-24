import { remember, settings } from "../settings";
import type { Commands } from "../ui";
import { LANGUAGES, t } from "../words";

/** The languages Studio speaks, as commands of a menu. Each has its own name for itself. */
export const tongues = (): Commands => [
  { label: t("As the system has it"), checked: settings().language === null, run: () => remember({ language: null }) },
  null,
  ...LANGUAGES.map(({ value, title }) => ({
    label: title,
    checked: settings().language === value,
    run: () => remember({ language: value }),
  })),
];
