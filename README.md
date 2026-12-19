# horizon-malilib

MaLiLib (masa's shared client library: config, hotkeys, GUI) ported to [Horizon](https://github.com/horizon-rust/horizon) as a **native mod**.

## Status

`0.1.7` (2026-12-19): client-side MaLiLib config core with an editable native screen. The six tabs filter by category and search; 49 built-in options across Generic, Debug, TestOptions, TestHotkeys and Experimental cover booleans, hotkeys, numbers, option lists/values, strings, colours and string/colour lists. Java `malilib.json` remains the storage format and unknown members are preserved. In-game validation of this version is pending.

## Upstream

- Repository: https://github.com/sakura-ryoko/malilib
- Branch: `LTS/26.3`
- Commit: `0ede174e94153fcefdb247e2c1d7733643562954`

## Target

- Minecraft Java Edition 26.3 on Horizon
- Native mod SDK pinned to build `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`

## License

LGPL-3.0-only (same as upstream).
