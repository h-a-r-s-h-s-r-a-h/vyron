/** Which overlays are open. Kept apart from the layout so dialogs can be opened from anywhere. */
class Ui {
  paletteOpen = $state(false);
  aboutOpen = $state(false);
  shortcutsOpen = $state(false);
}

export const ui = new Ui();
