## Summary

<!-- What does this change do, and why? -->

## Changes

<!-- Bullet the notable code, UI, docs or workflow changes. -->

## Verification

<!-- Paste commands run and their result. Report anything you could not run. -->

- [ ] Desktop checks:
      `cargo fmt --all -- --check`,
      `cargo clippy --all-targets --locked -- -D warnings`,
      `cargo test --locked`
- [ ] Fleet crate checks (when `fleet/` changes):
      `cargo fmt --all -- --check`,
      `cargo clippy --workspace --exclude lumon-desktop --all-targets --locked -- -D warnings`,
      `cargo test --locked --workspace --exclude lumon-desktop`
- [ ] UI changes: headless snapshots reviewed and
      `cargo run -- --script scripts/perf-scroll.json` reports `over budget 0`
- [ ] Docs or release workflow changes: relevant checks from `ci.yml` pass

## Checklist

- [ ] The change is limited to the described scope and follows `AGENTS.md`
      and `DESIGN.md`.
- [ ] No secrets, tokens, signing keys, invite codes, personal data, internal
      hostnames or private system references are included.
- [ ] No fabricated metrics, couriers, orders or testimonials were added.
- [ ] New binary assets record their source and licence/provenance, or stay
      under the exclusion note in `assets/README.md`.
- [ ] I agree that this contribution is provided under the MIT License
      (`LICENSE`) together with the usage restriction in `NOTICE.md`.
