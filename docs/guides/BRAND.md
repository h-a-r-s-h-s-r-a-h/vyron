# Brand assets: logo, mark, icons

Everything in `brand/` and how to rebuild or re-check it.

| File | What it is | Used for |
|---|---|---|
| `brand/vyron-logo.png` | The owner's logo, 1536×1024: mark above the wordmark on a near-black indigo background | README header; source of the next one |
| `brand/vyron-logo-small.png` | The same picture at 768×512 | Splash and unlock screen, About dialog |
| `brand/vyron-icon.svg`, `brand/vyron-icon-small.svg` | Generated app icon, large and small composition | Platform icons, favicon |
| `brand/vyron-mark.svg` | Vector trace of the mark only (the folded V joined to the terminal frame with the `>_` prompt) | Sidebar mark, favicon, source of the app icon |

Rules (from the brief):

- The logo is the owner's. Reproduce it accurately; never redesign it.
- Never typeset the wordmark in a lookalike font. Where the wordmark is needed, use the image.
- Committed assets must carry no embedded metadata (see step 1).

## 1. Replacing the logo image

Do this whenever the owner supplies a new logo file.

1. Strip the metadata while copying it into place. The picture itself is copied byte for byte:

   ```sh
   node scripts/brand/strip-png-metadata.mjs "/path/to/new-logo.png" brand/vyron-logo.png
   ```

   The script prints which chunks it dropped.

2. Run the banned-words scan. It also reads image files:

   ```sh
   node scripts/rule0-scan.mjs --tree
   ```

3. Do **not** copy the supplied file into the repository under any other name. If it sits in the project folder,
   add its name to `.git/info/exclude` (never to `.gitignore`) or delete it once step 1 is verified.

4. Make the smaller picture of the interface: `node scripts/brand/build-ui-logo.mjs`

5. If the artwork changed, redo the trace (section 2) and the icons (section 3).

## 2. The mark (`brand/vyron-mark.svg`)

### How it was made

No tracing tool was used. Automatic colour tracers turn the logo's smooth gradients into bands, so the mark
was written by hand from measurements of the logo's pixels:

- The SVG keeps the logo's own pixel coordinates (the group is shifted by `translate(-420 -212)` so the mark sits
  in a 680×294 box). Any point in the SVG can therefore be checked against the same pixel in `vyron-logo.png`.
- **Edges:** scanline runs of the bright pixels every 6 rows gave the straight edges
  (for example the right arm's left edge is `x = 744 − 0.6814 · (y − 290)`).
- **Corners:** each fillet radius was chosen so that a circle tangent to both edges matches the measured runs
  (left arm top corner r = 57, right arm top-left r = 50, bottom-right r = 44, inner notch r = 13,
  frame corners r = 24 and 10 at the top, r = 90 and 50 at the bottom).
- **Gradients:** colours were sampled (3×3 pixel average) along lines parallel to each ribbon and turned into
  gradient stops. The fold's shaded underside is a base gradient plus a dark overlay that fades away from the fold line.
- **Frame:** drawn as three overlapping pieces (top bar, bottom bar with its corner, right side) because the
  colour runs along the frame and SVG has no gradient-along-a-path. The right side fades out at its lower end so
  no seam shows.
- **Left out on purpose:** the soft outer glow. It is a blur, not a shape, and it muddies the mark at small sizes.
  Where the design wants glow, the app adds it with CSS.

### How to check it against the logo

You need Node and a Chromium-based browser (`google-chrome` or `chromium`).

1. Render the mark at 2× on the logo's background colour:

   ```sh
   cat > /tmp/mark.html <<HTML
   <!doctype html><body style="margin:0;background:#020210;overflow:hidden">
   <img src="file://$PWD/brand/vyron-mark.svg" style="display:block;width:1360px;height:588px"></body>
   HTML
   google-chrome --headless=new --hide-scrollbars --force-device-scale-factor=1 \
     --window-size=1360,588 --screenshot=/tmp/mark.png file:///tmp/mark.html
   ```

2. Open `/tmp/mark.png` next to `brand/vyron-logo.png` cropped to x 420–1100, y 212–506 and scaled 2×.
   Shapes, corners and colours should line up; only the glow differs.

Recorded result of the last check (29 December 2026, Linux, Chrome): mean absolute difference 6.2 of 255 per
colour channel over the whole crop, with the glow included; 1.1% of pixels differ by more than 60.
Not checked: rendering in Safari/WebKit on macOS and in WebView2 on Windows.

### Using the mark in the app

- The gradient ids all start with `vy-`, so the SVG can be inlined in a page without clashing with other ids.
- It has a transparent background and is meant for dark surfaces.
- Keep clear space around it of at least the height of the `>_` prompt.

## 3. App icon and platform icons

```sh
node scripts/brand/build-icon.mjs             # brand/vyron-icon*.svg and the favicon, from the mark
node scripts/brand/build-platform-icons.mjs   # app/src-tauri/icons, every platform size
```

Run both after any change to `brand/vyron-mark.svg`, then commit the results.

Sizes up to 48 px (`32x32.png` and the small entries of `icon.ico`) use `vyron-icon-small.svg`: the same artwork with less
padding. `icon.icns` (macOS) uses the large composition for every size.

Checked by eye at 256 to 16 px in Chrome on Linux. **At 16×16 the V and its colours read clearly, but the terminal frame
and the `>_` prompt do not.** That is a limit of the artwork at that size; it was not redesigned.
