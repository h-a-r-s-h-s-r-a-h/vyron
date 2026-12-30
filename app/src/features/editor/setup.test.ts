import { EditorState } from '@codemirror/state';
import { describe, expect, it } from 'vitest';

import { languageOf } from './languages';
import { detectIndent, textOf, usesCrlf } from './setup';

const round = (text: string) => {
  const separator = EditorState.lineSeparator.of(usesCrlf(text) ? '\r\n' : '\n');
  return textOf(EditorState.create({ doc: text, extensions: separator }));
};

describe('editor', () => {
  it('keeps every line ending and the end of the file', () => {
    for (const text of [
      '',
      'a',
      'a\n',
      'a\r\nb',
      'a\r\nb\r\n',
      'a\nb\r\nc',
      'a\rb',
      '\n\n',
      'a\r\r\n',
    ])
      expect(round(text)).toBe(text);
  });

  it('finds the indentation', () => {
    expect(detectIndent('a:\n    b\n        c')).toBe('    ');
    expect(detectIndent('a\n\tb\n\tc\n  d')).toBe('\t');
    expect(detectIndent('a')).toBe('  ');
  });

  it('knows languages by name', async () => {
    for (const path of [
      '/a/.env',
      '/a/.env.local',
      '/a/prod.env',
      '/a/Dockerfile',
      '/etc/nginx/sites-available/x',
      '/a/b.php',
      '/a/.htaccess',
    ])
      expect(await languageOf(path)?.(), path).toBeDefined();
    expect(languageOf('/a/environment')).toBeUndefined();
    expect(languageOf('/a/README')).toBeUndefined();
  });
});
