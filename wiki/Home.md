# SigmaOS-update-alternatives

update-alternatives-compatible symlink group manager (/etc/alternatives)

**Status:** Implemented · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `update-alternatives`, `sigmaos-update-alternatives`
- **Depends on:** none declared
- **Test evidence:** `cargo test`
- **Next milestone:** KnownFacts dep simplification, build profiles (DEB_BUILD_PROFILES), get_control custom fields

## Overview

update-alternatives-compatible symlink group manager (/etc/alternatives)

- **Category:** system
- **Engine:** component
- **Language:** rust
- **Provides:** `update-alternatives`, `sigmaos-update-alternatives`

Part of the SigmaOS multi-repository component ecosystem.

## Build & Test

```sh
cargo build
cargo test
```

## Contract

This component declares its interface in `COMPONENT.toml`:

- `provides` — capabilities other components may depend on
- `depends_on` — component names this component requires

## License

GPL-3.0-or-later — see [LICENSE](../LICENSE).

## What's next

- Declared next milestone: KnownFacts dep simplification, build profiles (DEB_BUILD_PROFILES), get_control custom fields
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-update-alternatives)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
