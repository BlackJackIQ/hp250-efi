# hp250g6-efi

[![CI](https://github.com/BlackJackIQ/hp250g6-efi/actions/workflows/ci.yml/badge.svg)](https://github.com/BlackJackIQ/hp250g6-efi/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Minimal, zero-dependency `#![no_std]` Rust PE32+ UEFI bootloader (`10.5 KiB` / `6.7 KiB .text`, `-C target-cpu=goldmont` soft-float) for **HP 250 G6** (`2XZ15ES` / board `832E`, Intel Pentium N4200 Apollo Lake, Insyde BIOS `F.72`). Mirrors [`ux581-efi`](https://github.com/BlackJackIQ/ux581-efi). See [CHANGELOG.md](CHANGELOG.md).

## Architecture
- **`src/bootcfg.rs`** — Parses `\hp250g6-efi.cfg` (`kernel=`, `fallback=`, `options=`), normalizes paths, encodes UTF-16LE, and enforces Insyde F.72 / TM3320-003 invariants (valid 36-char `root=PARTUUID=`, `efi=noruntime`, `psmouse.synaptics_intertouch=1`, forbids `i8042.noaux` and `initrd=`).
- **`src/uefi_abi.rs`** — Minimal UEFI 2.10 x86_64 ABI structs with compile-time `offset_of!` assertions; `RuntimeServices` slot is never read.
- **`src/main.rs`** — Disables the 5-minute BDS watchdog, loads `\hp250g6-efi.cfg` (freeing the pool buffer immediately), chainloads the Linux EFISTUB via `DevicePath` `LoadImage`/`StartImage` without initramfs, and falls back to `systemd-boot` on `Space`/`s`/`F8` or load error.

## Testing & Building
~~~bash
unset RUSTFLAGS
cargo test --lib
CARGO_TARGET_DIR=/tmp/hp250g6-efi-target \
HP250G6_CMDLINE="root=PARTUUID=00000000-0000-0000-0000-000000000000 ro rootwait rootfstype=ext4 iommu=pt quiet loglevel=2 nowatchdog zswap.enabled=0 cpuidle.governor=teo efi=noruntime psmouse.synaptics_intertouch=1" \
cargo +nightly build --release --target x86_64-unknown-uefi \
  -Z build-std=core,compiler_builtins -Z build-std-features=compiler-builtins-mem
~~~

## License
MIT — see [LICENSE](LICENSE).
