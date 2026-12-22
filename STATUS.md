# SigmaOS-update-alternatives — Current Working & Connection Status

## Component

- **Name:** SigmaOS-update-alternatives
- **Description:** update-alternatives-compatible symlink group manager (/etc/alternatives)
- **Manifest:** `COMPONENT.toml`
- **Agent rules:** `AGENTS.md`

## Working status

- Implementation: Rust crate (`src/lib.rs` + `src/main.rs`), real working code — no stubs.
- Verification gates: `cargo build`, `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check`.
- Tests: AAA-pattern integration tests under `tests/`; where the component mirrors a standard Unix tool, output is verified byte-identical against the reference implementation.

## Contract

- Provides:  `update-alternatives`, `sigmaos-update-alternatives`
- Depends on:  
- Interconnect hook: `tools-sigmaos.sh`

## Connection status

- Part of the SigmaOS multi-repository component ecosystem; single `main` branch per repository.
- Cross-component wiring is declared in `COMPONENT.toml` ([contract] provides/depends_on) and exercised through `tools-sigmaos.sh`.
- Gaps and next milestones are tracked in `COMPONENT.toml` ([maturity]) and the project wiki.

## AI agent rules for future development

See `AGENTS.md` — it is the authoritative rule set (build/test gates, no-unsafe, AAA tests,
GPL-3.0-or-later, SigmaOS identity, no upstream references, fail-fast, secure defaults).

## Debian-Edition Readiness

SigmaOS ships two base tracks (Arch pacman / Debian trixie apt). This component's Debian-track obligations:

- [ ] This component IS Debian's `update-alternatives` domain: on the
      Debian track it must interoperate with `/var/lib/dpkg/alternatives`
      and dpkg triggers, not a parallel SigmaOS-only store.
- [ ] Verify byte/behavior parity against Debian `dpkg --update-alternatives`
      semantics (priority, slave links, `--display`, auto mode).

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Implemented`
- **Next milestone:** KnownFacts dep simplification, build profiles (DEB_BUILD_PROFILES), get_control custom fields
- **Test evidence:** cargo test
- Declared next milestone: KnownFacts dep simplification, build profiles (DEB_BUILD_PROFILES), get_control custom fields
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
