// The lines `key: value` at the top of a scene.

export function headerValue(raw: string, key: string): string {
  const value = new RegExp(`^${key}:[ \\t]*(.*)$`, "m").exec(raw)?.[1]?.trim() ?? "";
  try {
    return value.startsWith('"') ? (JSON.parse(value) as string) : value.replace(/^'(.*)'$/, "$1");
  } catch {
    return value;
  }
}

export function withHeaderValue(raw: string, key: string, value: string): string {
  // As a plain scalar where YAML reads it as text, else quoted.
  const plain = /^[\p{L}][\p{L}\p{N} ,.'!?()-]*$/u.test(value) && !/^(true|false|null|yes|no|on|off)$/i.test(value);
  const line = `${key}: ${plain ? value : JSON.stringify(value)}`;
  const known = new RegExp(`^${key}:.*$`, "m");
  return known.test(raw) ? raw.replace(known, () => line) : `${raw}\n${line}`.trim();
}
