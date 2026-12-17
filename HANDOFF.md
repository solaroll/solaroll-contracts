# Handoff

The state of this repo for whoever works on it next, human or agent. Rewrite this file at the end of every working session; do not append a diary. Keep it under one screen.

Last updated: 2026-12-10

## Status

Owner accounts: the GitHub organization `solaroll` is owned by **OTimileyin** and **akinyemi07** (both owners). OTimileyin builds this repo and `solaroll-meter-gateway`, committing as `OTimileyin <279148355+OTimileyin@users.noreply.github.com>`; akinyemi07 builds `solaroll-operator-web` under his own account. No AI co-author lines; merges are done locally (`docs/standards/11-wave-launch.md`, Part A).

M0 and M1 are done. Both contracts are implemented to `SPEC.md`, tested (29 tests, including conservation over a full day) and deployed to testnet. Ids: `deployments/testnet.json` (meter `CCSJIBON…TEZJU`, revenue `CA73COPR…OZLS5`, test USDC `CDRJPFWT…IR3DJ`). The gateway identity `solaroll-gateway` is the stored gateway.

## Done in the last session

- `revenue`: `set_meter_contract`, `configure`, `receive`, `claim`, views, admin and timed upgrades, with 11 tests.
- `meter`: `register_meter`, `top_up`, `report_usage` (ed25519, replay check, charge capped at credit, `power_off`), `set_tariff`, `set_gateway`, views, admin and timed upgrades, with 13 tests.
- `scripts/deploy-testnet.sh`; deployed and linked on testnet.
- Size budgets raised to the M1 sizes plus 20%.

## In progress

- Nothing uncommitted.

## Next step

Repo upkeep, spread out so the history grows steadily: security checks (Dependabot, dependency review, ClamAV scan) were added on 2026-12-17. Week of 2026-12-21: add a release workflow and tag `v0.1.0` (branch `chore/release-workflow`). Week of 2026-12-28: add `roadmap.md` (branch `docs/roadmap`). The release branch is prepared locally; before tagging, rename `## [Unreleased]` in CHANGELOG.md to `## [0.1.0] - <date>`, because the release workflow takes its notes from that section. The roadmap is written that week from the open issues.

M4 is done here: `docs/THREAT_MODEL.md` and 11 Wave issues (#1 to #11, 100 to 200 points, labelled `wave`). Next: review and merge akinyemi07's M3 pull request in `solaroll-operator-web` locally with `--no-ff`, then apply to Drips Wave. During a Wave, review within 24 hours (`docs/standards/05-waves-and-issues.md`).

## Open questions

- The signed message has no network or contract id (SPEC.md, "Open questions").

## Things that will bite you

- On Windows, set `RUSTUP_TOOLCHAIN=1.100.0-x86_64-pc-windows-gnu`; otherwise rustup starts downloading the MSVC toolchain. When a test uses another contract's crate as a dev-dependency, the Windows GNU linker can fail with "export ordinal too large"; use the linker wrapper per command, never in repo config.
- `meter` tests load `target/wasm32v1-none/release/solaroll_revenue.wasm`: run `stellar contract build` before `cargo test`.
- Device signatures in tests: generate an ed25519 key with `ed25519-dalek` as a dev-dependency only, sign `usage_message`, never commit a key.

## Do not change without asking

- The repo and organization names, and the guarantees in `SPEC.md` ("What this design guarantees").
