# LUMON — logo and icon assets

**Selected direction:** B3 Beacon. Rebuilt as two symmetric vector panels from
the user-approved white-on-dark reference. The shapes are solid fills, not
image tracings or gradients. No letters are part of the mark.

> **Unverified asset — excluded from public credits.** The B3 Beacon mark, its
> geometry reconstruction and every generated icon, favicon and platform layer
> in this directory have **not** had provenance, ownership or trademark
> clearance verified. They are excluded from public credits and
> acknowledgements (including `ACKNOWLEDGEMENTS.md` and
> `THIRD_PARTY_NOTICES.md`) and must not be redistributed or reused as public
> assets until provenance and trademark status are confirmed. No trademark or
> other rights are claimed. See [`../README.md`](../README.md).

## Identity
- Primary color: White `#FFFFFF`
- Primary background: Near black `#0A0A0B`
- Single-color alternatives: Dark `#0A0A0B` (for light backgrounds) and optional heritage purple `#32103F`
- Construction canvas: `512 × 512` SVG units
- Geometry: two mirror-symmetric filled paths with a 36-unit center gap at the top (x=238 to x=274)
- Panel outer bounds: x=74 and x=438; apex y=107, base y=404
- Inner notch: cubic curves (only at the lower inner corners), all other edges are straight
- Clear space: at least 10% of symbol's overall width on each side when placed in a layout
- Do not rotate, outline, apply gradients, compress horizontally or vertically, or place words inside the symbol

## File map

### Vector marks
- `lumon-white.svg`: white (`#FFFFFF`) solid-fill mark, transparent canvas, 512×512.
- `lumon-dark.svg`: dark (`#0A0A0B`) solid-fill mark, transparent canvas.
- `lumon-purple.svg`: optional heritage purple (`#32103F`) solid-fill mark, transparent canvas.
- `lumon-favicon.svg`: white mark on a near-black (`#0A0A0B`) square canvas.
- `lumon-app-icon.svg`: app-icon SVG with the white mark on a `#0A0A0B` square background.

### Transparent PNG marks
- `lumon-white-transparent-2048.png` (2048×2048): largest white transparent PNG.
- `lumon-white-transparent-1024.png` (1024×1024): standard white transparent PNG.
- `lumon-white-transparent-512.png` (512×512).
- `lumon-white-transparent-256.png` (256×256).
- `lumon-white-tight-transparent.png` (1746×1478): tighter, proportional PNG with transparent padding.
- `lumon-dark-transparent-1024.png` (1024×1024).
- `lumon-dark-transparent-512.png` (512×512).
- `lumon-purple-transparent-1024.png` (1024×1024).

### Previews, favicons and platform icons
- `lumon-dark-preview.png` (1600×1000): centered white mark on a near-black background.
- `favicon.ico`: multi-size favicon (16, 32, 48, 64, 128, 256 px), white symbol on near-black.
- `icon.ico`: multi-size Windows icon (16, 24, 32, 48, 64, 128, 256 px), embedded through `resources/windows/lumon.rc` by `build.rs`.
- `lumon-app-icon-1024.png` (1024×1024), `lumon-app-icon-512.png`, `lumon-app-icon-192.png`, `lumon-app-icon-180.png`, `lumon-app-icon-128.png`, `lumon-app-icon-64.png`, `lumon-app-icon-48.png`, `lumon-app-icon-32.png`, `lumon-app-icon-16.png`: app icon raster sizes.
- `apple-touch-icon.png` (180×180): iOS / browser touch icon.
- `android-adaptive-foreground.png` and `android-adaptive-background.png` (432×432 each): foreground and background layers for Android adaptive icons.

## Integration
- `rune.toml` (`[bundle].icon`): `assets/icons/lumon-app-icon-1024.png`.
- `build.rs` / `resources/windows/lumon.rc`: embeds `assets/icons/icon.ico` as the Windows executable resource.
- `src/main.rs`: sets the runtime app icon from `assets/icons/lumon-app-icon-512.png`.

```html
<link rel="icon" type="image/svg+xml" href="/lumon-favicon.svg" />
<link rel="icon" href="/favicon.ico" sizes="any" />
<link rel="apple-touch-icon" href="/apple-touch-icon.png" />
```

**Notes:** The selected reference was a raster concept, so this vector is a *precise, reproducible reconstruction* of its geometry, not an export of an original design source. Shape similarity and trademark clearance are **not** verified. No claim is made that Fibonacci ratios exactly govern the selected B3 geometry. These assets are not covered by any public credit and are not redistributed until provenance and trademark status are confirmed.
