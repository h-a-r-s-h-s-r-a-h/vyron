export interface Placeholder {
  name: string;
  fallback: string | undefined;
}

/** Stands for the files that were chosen. */
export const FILES = 'files';

/** The values a snippet asks for, each once. The same rule as in `snippets/mod.rs`. */
export function placeholders(script: string): Placeholder[] {
  const found: Placeholder[] = [];
  for (const [, inside = ''] of script.matchAll(/\{\{(.*?)\}\}/g)) {
    const [name = '', ...rest] = inside.split('=');
    const known = found.some((entry) => entry.name === name.trim());
    if (/^[A-Za-z][\w-]*$/.test(name.trim()) && !known)
      found.push({
        name: name.trim(),
        fallback: rest.length ? rest.join('=').trim() : undefined,
      });
  }
  return found;
}

/** Typed behind dots, and never remembered. */
export const looksSecret = (name: string) => /pass|secret|token|key/i.test(name);
