import { describe, expect, it } from 'vitest';

import { type PaneTree, panes, split, without } from './terminal-layout';

describe('the panes of a tab', () => {
  it('splits, nests and closes', () => {
    let tree: PaneTree<string> = { kind: 'pane', item: 'a' };
    tree = split(tree, 'a', 'b', 'row');
    tree = split(tree, 'b', 'c', 'column');
    expect(panes(tree)).toEqual(['a', 'b', 'c']);
    const rest = without(tree, 'b');
    expect(rest && panes(rest)).toEqual(['a', 'c']);
    expect(rest).toMatchObject({ direction: 'row', second: { kind: 'pane', item: 'c' } });
    expect(without({ kind: 'pane', item: 'a' }, 'a')).toBeUndefined();
  });
});
