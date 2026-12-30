/** How the panes of one tab share its space: a tree that is split in two at every branch. */
export type PaneTree<T> =
  | { kind: 'pane'; item: T }
  | {
      kind: 'split';
      /** `row` puts them side by side. */
      direction: 'row' | 'column';
      /** Part of the space the first one takes. */
      share: number;
      first: PaneTree<T>;
      second: PaneTree<T>;
    };

export function panes<T>(tree: PaneTree<T>): T[] {
  return tree.kind === 'pane' ? [tree.item] : [...panes(tree.first), ...panes(tree.second)];
}

/** Puts `added` beside `item`. */
export function split<T>(
  tree: PaneTree<T>,
  item: T,
  added: T,
  direction: 'row' | 'column',
): PaneTree<T> {
  if (tree.kind === 'split')
    return {
      ...tree,
      first: split(tree.first, item, added, direction),
      second: split(tree.second, item, added, direction),
    };
  if (tree.item !== item) return tree;
  return {
    kind: 'split',
    direction,
    share: 0.5,
    first: tree,
    second: { kind: 'pane', item: added },
  };
}

/** Takes `item` out; its neighbour gets the space. Nothing is left when it was the last. */
export function without<T>(tree: PaneTree<T>, item: T): PaneTree<T> | undefined {
  if (tree.kind === 'pane') return tree.item === item ? undefined : tree;
  const first = without(tree.first, item);
  const second = without(tree.second, item);
  return first && second ? { ...tree, first, second } : (first ?? second);
}
