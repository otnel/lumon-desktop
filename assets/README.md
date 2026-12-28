# Assets

Binary assets bundled with or used to document LUMON Desktop. `LICENSE` and
`NOTICE.md` govern the project's original code and documentation; they do not
grant trademark rights.

## Layout

- `icons/` — project B3 Beacon mark, app icons, favicons and platform icon
  layers. See [`icons/README.md`](icons/README.md).
- `photos/` — bundled fallback imagery:
  - `map-limon.webp` — static OpenStreetMap raster map of Limón used by the
    location picker and delivery step (`src/location.rs`, `src/photos.rs`).
    The UI keeps the required "© OpenStreetMap contributors" attribution.
  - `coconut.webp` — source Limón coconut-world artwork for the landing cover.
  - `landing/coconut-town.webp`, `landing/coconut-base.webp`,
    `landing/coconut-scooter.webp` — alpha-partitioned parallax layers derived
    from `coconut.webp` (town/palms, coconut body + road, delivery scooter).

Marketplace product, business, and category photos, the legacy hero photo,
the `media/` captures, and the old catalog generator are no longer bundled:
the app downloads and caches marketplace media from the LUMON API at runtime
and uses the live product photo in the hero.

## Provenance notes

- **Project brand:** the B3 Beacon mark and icon files in `assets/icons/*` are
  original project brand assets. No registered-trademark claim is made; no
  third-party logo or mark is included.
- **Removed legacy files:** historical catalog photos, hero photo, and media in
  git history are not re-imported without documented rights.
- `assets/photos/map-limon.webp` is rendered from OpenStreetMap map tiles. Its
  use remains subject to OpenStreetMap's attribution and licence terms; do not
  remove or alter the "© OpenStreetMap contributors" credit in the UI.

## Adding assets

Do not add photos, media, logos, icons or generated artwork without recording
their source, author, licence/permission and trademark status. Prefer live API
assets or original project-authored UI over bundled imagery. If provenance is
not documented, keep the file out of the public repository.
