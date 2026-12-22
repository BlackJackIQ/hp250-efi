# Changelog

## v0.2.0 (2026-12-22)
- Refactored to mirror `ux581-efi`: `src/bootcfg.rs` (ESP `\hp250g6-efi.cfg` parser, `FixedStr`, `encode_utf16_nul`, Insyde F.72 / TM3320-003 cmdline validator, 3 host unit tests), `src/uefi_abi.rs` (UEFI 2.10 x86_64 layout assertions), and `src/main.rs`.
- Keeps direct `DevicePath` `LoadImage` without initramfs, zero `RuntimeServices` reads, `SetWatchdogTimer(0)`, and `Space`/`s`/`F8` fallback to `systemd-boot` (`10.5 KiB` / `6.7 KiB .text`).

## v0.1.0 (2026-12-22)
- Initial single-file `#![no_std]` Rust PE32+ bootloader (`5.5 KiB`, `3.5s -> 119ms` loader phase).
