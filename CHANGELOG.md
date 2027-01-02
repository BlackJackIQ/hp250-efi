# Changelog

## Unreleased — 2027-01-02
- README: plain words, how to install the loader and how to go back.

## v0.3.0 — 2026-12-22
- Renamed crate, binary (`hp250-bootx64.efi`), ESP directory (`/EFI/hp250/`), and config path (`\hp250-efi.cfg`) from `hp250g6-*` to `hp250-*`.
- Deployed to HP 250 G6 ESP (`10752` B, `BAD_SIMD=0`, `RT_OFF58=0`, `0` NVRAM writes); live post-reboot loader phase verified at **`123 ms`**.
- Updated CI workflow binary path and `--locked` flags.

## v0.2.0 — 2026-12-22
- Refactored to mirror `ux581-efi`: `src/bootcfg.rs` (3 unit tests), `src/uefi_abi.rs` (compile-time UEFI 2.10 layout checks), and `src/main.rs`.
