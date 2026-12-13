# Aestra brand guide

This directory is the canonical brand collection for **Aestra**: the **Cell Mesh** symbol, solid
Cantarell ExtraBold lettering, and the **Graphite** palette. Use these masters for repository,
browser, desktop, and release artwork rather than redrawing or recoloring the logo.

- Machine-readable tokens: [color-tokens.json](color-tokens.json)
- Asset inventory and checksums: [manifest.json](manifest.json)
- Prepared GitHub description and topics: [github-metadata.md](github-metadata.md)
- Visual authority: [approved design book](../../.scratch/aestra-branding/design/Aestra-Design-Book-v1.pdf)

The repository presentation, installed executables (`aestra` primary, `sls` compatibility alias),
browser UI, and macOS tray artwork use the Aestra identity. Native macOS tray appearance acceptance
on a desktop Mac remains pending as recorded in
[ticket 04](../../.scratch/aestra-branding/issues/04-apply-aestra-to-browser-and-tray.md).

## Variant selection

Every lockup is supplied in four treatments as an SVG master plus a PNG export:

- **Light** (`*-light`): Slate symbol with an Ink wordmark. Use on Paper or other light surfaces.
- **Dark** (`*-dark`): Silver symbol with a Paper wordmark. Use on Graphite Ink surfaces.
- **Black** (`*-black`): pure black (`#000000`) for single-color reproduction on light surfaces.
- **White** (`*-white`): pure white (`#FFFFFF`) for single-color reproduction on dark surfaces.

Choose the composition by surface:

| Composition           | Directory                              | Use case                                                                         |
| --------------------- | -------------------------------------- | -------------------------------------------------------------------------------- |
| Horizontal lockup     | [assets/lockups/](assets/lockups/)     | Default README, documentation, and application header (`537×148`).               |
| Descriptor lockup     | [assets/lockups/](assets/lockups/)     | Cover pages and posters where the `5G NR SYSTEM-LEVEL SIMULATOR` line is useful. |
| Stacked lockup        | [assets/stacked/](assets/stacked/)     | Narrow or square layouts such as title pages and splash cards.                   |
| Cell Mesh symbol      | [assets/symbol/](assets/symbol/)       | Compact navigation, avatars, and icons (minimum 24 px).                          |
| Wordmark              | [assets/wordmark/](assets/wordmark/)   | Situations where the symbol is already present nearby.                           |
| Application icon      | [assets/icons/](assets/icons/)         | Silver symbol on a rounded Ink container (`16`–`1024` px PNG + SVG).             |
| Browser favicon       | [assets/icons/](assets/icons/)         | Dedicated small-size Ink tile: SVG, `16/32/48` px PNG, and ICO.                  |
| Native tray template  | [assets/tray/](assets/tray/)           | Black-with-alpha `36` px menu bar and `72` px menu-header rasters.               |
| GitHub social preview | [assets/social/](assets/social/)       | `1280×640` px Ink card with Silver symbol and Paper outlined type.               |
| Clear-space diagram   | [assets/reference/](assets/reference/) | Construction and `x`-unit spacing reference (`520×320` viewBox).                 |

Keep the treatment flat: do not add gradients, glows, drop shadows, outlines, or a new accent
palette. Preserve all three hexagonal cell openings, their arrangement, and the symbol's
proportions; do not rotate individual cells or rebuild the wordmark with live text.

## Typography

- **Wordmark and brand headlines:** Cantarell ExtraBold (weight 800), sentence case, with
  restrained letter spacing. Reference display scale is 48–64 px at weight 800.
- **Section labels:** Cantarell Bold (weight 700), 24–32 px.
- **Supporting prose:** Cantarell Regular (weight 400), 16–18 px; captions 12–14 px.
- **Interface text:** system sans-serif stack (`system-ui, sans-serif`).
- **Commands, identifiers, units, and numerical values:** system monospace stack
  (`ui-monospace, SFMono-Regular, Consolas, monospace`).

All SVGs in this collection—including every logo, lockup, wordmark, icon, social preview, and the
`x` dimension marker in the clear-space diagram—store lettering as outlined paths, so they render
identically without any installed font or external font service.

The three Cantarell OpenType faces are distributed unmodified in [fonts/](fonts/) under the
**SIL Open Font License 1.1**. Keep [fonts/Cantarell-LICENSE.txt](fonts/Cantarell-LICENSE.txt)
with any redistributed copies of the font files; the license does not restrict documents or
outlined artwork created with the fonts.

## Graphite color roles

| Token        | Hex       | Role                                                   |
| ------------ | --------- | ------------------------------------------------------ |
| Graphite Ink | `#1D2329` | Primary dark surface; primary text on light surfaces.  |
| Paper        | `#F6F7F9` | Primary light surface; primary text on dark surfaces.  |
| Silver       | `#C6CDD5` | Cell Mesh symbol and brand accent on dark surfaces.    |
| Slate        | `#59636C` | Cell Mesh symbol and secondary text on light surfaces. |

Measured sRGB contrast ratios exceed 4.5:1 for the approved pairs: Ink on Paper `14.79:1`,
Silver on Ink `9.89:1`, and Slate on Paper `5.72:1`. These are color-pair measurements, not a
product-wide accessibility audit. Functional status colors (success, failure, cancellation, and
server readiness) stay separate from Graphite and always retain explicit state labels.

## Clear space and minimum sizes

The symbol is drawn on a 100-unit construction field with a reference clear-space unit
**`x = 12` units**. Leave at least `x` of empty space around the visible bounds of the complete
lockup, and preserve the symbol-to-wordmark gap supplied in the horizontal SVG master. The
[clear-space diagram](assets/reference/aestra-clearspace.svg) illustrates the boundary.

Screen minimums from the approved design book:

| Asset                       | Minimum screen size     |
| --------------------------- | ----------------------- |
| Standalone Cell Mesh symbol | `24` px                 |
| Horizontal logo             | `160` px wide           |
| Descriptor lockup           | `480` px wide           |
| Browser favicon             | `16` px supplied export |

Use the dedicated favicon exports below the ordinary 24 px symbol minimum. At small sizes, judge
the rendered pixels rather than the vector file: all three cell openings must remain visible. If
rasterization closes the openings on a low-density or print surface, switch to a larger size or a
higher-contrast treatment.

## Small icons and native tray templates

- **Browser:** prefer [assets/icons/aestra-favicon.svg](assets/icons/aestra-favicon.svg) with
  [assets/icons/aestra-favicon.ico](assets/icons/aestra-favicon.ico) (containing true `16×16`,
  `32×32`, and `48×48` frames) as the fallback for older browsers.
- **Desktop/application icon:** [assets/icons/aestra-app-icon.svg](assets/icons/aestra-app-icon.svg)
  uses the supplied container and padding; do not substitute the bare symbol when a rounded tile
  is expected.
- **macOS tray:** [assets/tray/aestra-tray-template.svg](assets/tray/aestra-tray-template.svg) is
  pure black on transparency. Its `aestra-menubar-template-36.png` and `aestra-menu-symbol-72.png`
  exports preserve alpha for automatic light/dark recoloring, but macOS applies that recoloring only
  when the runtime marks the `NSImage` as a template (`setTemplate: true` / `isTemplate = true`) or
  uses a `Template` filename suffix. Future native derivatives must mark the images as templates at
  runtime (or adopt `Template`-suffixed names); do not tint or flatten the alpha channel.

## Runtime derivatives and provenance

The SVG masters here are the single source of truth; PNG and ICO exports are derived artifacts.
Most canonical PNG exports and the ICO were rendered directly from these outlined SVG masters at
their exact pixel dimensions (correcting blank small-size and 1×-scaled exports in the upstream
handoff zip without changing any geometry or color). Seven upstream PNG exports that were already valid at their
exact dimensions—`aestra-app-icon-512.png`, `aestra-favicon-32.png`,
`aestra-github-social-1280.png`, `aestra-symbol-black-512.png`, `aestra-symbol-dark-512.png`,
`aestra-symbol-light-512.png`, and `aestra-symbol-white-512.png`—were retained byte-identical, as
recorded per file in [manifest.json](manifest.json).

To reproduce the derived exports without adding a runtime dependency, use the repository's
already-pinned Playwright Chromium (`@playwright/test` in `crates/sls-ui/web`): for each target
`(width, height)`, inline the SVG master into a blank page with its root `width` and `height`
attributes replaced by the target pixel values and `margin: 0` on `<body>`, then capture a
transparent screenshot (`omitBackground: true`) at `deviceScaleFactor: 1`. Repack the `16×16`,
`32×32`, and `48×48` favicon PNG frames into `aestra-favicon.ico` (multi-resolution ICO).

Runtime assets embedded in the application are downstream copies of these masters, never
independent redraws:

- Browser favicon and header assets in `crates/sls-ui/web/public/` are byte-for-byte copies of
  [assets/icons/aestra-favicon.svg](assets/icons/aestra-favicon.svg),
  [assets/icons/aestra-favicon.ico](assets/icons/aestra-favicon.ico), and
  [assets/lockups/aestra-logo-dark.svg](assets/lockups/aestra-logo-dark.svg), embedded into the
  executable through the committed `crates/sls-ui/dist/` bundle.
- Native tray assets in `crates/sls-tray/assets/` are the Cell Mesh template master
  [assets/tray/aestra-tray-template.svg](assets/tray/aestra-tray-template.svg) and the 36 px / 72 px
  black-with-alpha rasters produced from it by `crates/sls-tray/assets/rasterize.py`
  (`python3 -B crates/sls-tray/assets/rasterize.py`). Those crate rasters are stdlib-supersampled
  derivatives of the same SVG master, not byte-identical copies of the Playwright-rendered canonical
  exports in [assets/tray/](assets/tray/) tracked in [manifest.json](manifest.json); both share the
  exact master geometry. The superseded C3 pinwheel artwork and constants have been removed.
- Installed executables must embed their copies of these assets so they run outside a source
  checkout, with no lookup of fonts, logos, or icons in the repository or a home directory.
- Keep the social preview at `1280×640` px; regenerate it only from
  [assets/social/aestra-github-social.svg](assets/social/aestra-github-social.svg).

The approved PNG exports and SVG masters in this collection were visually checked on Paper
(`#F6F7F9`), on Graphite Ink (`#1D2329`), in black and white monochrome, and at the `16` px,
`24` px, `36` px, and `48` px small-icon sizes.
