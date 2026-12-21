# LUMON — production logo assets

**Selected direction:** B3 Beacon. Rebuilt as two symmetric vector panels based on the user-approved white-on-dark reference. The shapes are solid fills, not image tracings or gradients. No letters are part of the mark.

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
- `lumon-white.svg`: primary vector mark, transparent canvas
- `lumon-dark.svg`: dark vector mark, transparent canvas
- `lumon-purple.svg`: optional purple solid-fill vector mark
- `lumon-white-transparent-2048.png`: primary white transparent PNG
- `lumon-white-transparent-1024.png`: standard white transparent PNG
- `lumon-white-tight-transparent.png`: tighter, proportional PNG with transparent padding
- `lumon-dark-preview.png`: centered white mark on near-black background
- `lumon-favicon.svg`, `favicon.ico`: white symbol on near-black
- `lumon-app-icon-1024.png`, `...512.png`, `...192.png`, `...180.png`: app icon raster sizes
- `apple-touch-icon.png`: iOS / browser touch icon
- `android-adaptive-foreground.png` and `android-adaptive-background.png`: layers for Android adaptive assets

## Integration
```html
<link rel="icon" type="image/svg+xml" href="/lumon-favicon.svg" />
<link rel="icon" href="/favicon.ico" sizes="any" />
<link rel="apple-touch-icon" href="/apple-touch-icon.png" />
```

**Notes:** The selected reference was a raster concept, so this vector is a *precise, reproducible reconstruction* of its geometry, not an export of an original design source. Shape similarity and trademark clearance are **not** verified. No claim is made that Fibonacci ratios exactly govern the selected B3 geometry.
