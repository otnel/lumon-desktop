# Assets

Binary assets bundled with or used to document LUMON Desktop. This directory
is not a licence grant: the repository's MIT License (`LICENSE`) and the usage
restriction in `NOTICE.md` do not establish provenance, ownership or trademark
clearance for unverified imagery or marks.

## Layout

- `icons/` — B3 Beacon mark, app icons, favicons and platform icon layers.
  See [`icons/README.md`](icons/README.md).
- `photos/` — bundled imagery:
  - `landing-hero.webp` — original procedural hero artwork authored for this
    repository (`src/photos.rs`); no third-party photography or marks.
  - `map-limon.webp` — static OpenStreetMap raster map of Limón used by the
    location picker and delivery step (`src/location.rs`, `src/photos.rs`).
    The UI keeps the required "© OpenStreetMap contributors" attribution.

Marketplace product, business, and category photos, the legacy `media/`
captures, and the old catalog generator are no longer bundled: the app
downloads and caches marketplace assets from the LUMON API at runtime.

## Provenance and public-credit exclusion

The following assets have **not** had provenance, ownership, property/model
releases or trademark status verified:

- the B3 Beacon symbol and every app icon, favicon and Android/iOS icon layer
  in `assets/icons/*` (see [`icons/README.md`](icons/README.md))

These files are **excluded from public credits and acknowledgements**
(including `ACKNOWLEDGEMENTS.md` and `THIRD_PARTY_NOTICES.md`) and are **not
redistributed as public assets**. They must not be reused, reproduced,
republished, sublicensed or redistributed until their provenance and
trademark status are confirmed. No rights are granted or implied by their
presence in this repository, by `LICENSE`, or by any public credit file, and
no rights are invented here.

`assets/photos/map-limon.webp` is rendered from OpenStreetMap map tiles. Its
use remains subject to OpenStreetMap's attribution and licence terms; do not
remove or alter the "© OpenStreetMap contributors" credit in the UI.

## Adding assets

Do not add photos, media, logos, icons or generated artwork without recording
their source, author, licence/permission and trademark status. If provenance
is not documented, keep the file out of the public repository.
