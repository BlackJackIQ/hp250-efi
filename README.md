# hp250-efi

[![CI](https://github.com/BlackJackIQ/hp250-efi/actions/workflows/ci.yml/badge.svg)](https://github.com/BlackJackIQ/hp250-efi/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/BlackJackIQ/hp250-efi)](https://github.com/BlackJackIQ/hp250-efi/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Minimal, zero-dependency `#![no_std]` Rust PE32+ UEFI bootloader (**`10.5 KiB`** / `10752` bytes, `-C target-cpu=goldmont` soft-float) for **HP 250 G6 (`2XZ15ES` / board `832E`, Intel Pentium N4200 Apollo Lake, Insyde BIOS `F.72`)**. Mirrors [`BlackJackIQ/ux581-efi`](https://github.com/BlackJackIQ/ux581-efi). See [CHANGELOG.md](CHANGELOG.md).

## Architecture

- **`src/bootcfg.rs`** — Parses `\hp250-efi.cfg` (`kernel=`, `fallback=`, `options=`), normalizes paths, encodes UTF-16LE, and enforces Insyde `F.72` / `Synaptics TM3320-003` invariants (valid 36-char `root=PARTUUID=`, `efi=noruntime`, `psmouse.synaptics_intertouch=1`, forbids `i8042.noaux` and `initrd=`).
- **`src/uefi_abi.rs`** — Minimal UEFI 2.10 `x86_64` ABI structs with compile-time `offset_of!` assertions; `RuntimeServices` slot (`+0x58`) is never read.
- **`src/main.rs`** — Disables the 5-minute BDS watchdog, loads `\hp250-efi.cfg` (freeing the pool buffer immediately), chainloads `\vmlinuz-linux-hp250g6-2xz15es` EFISTUB directly via `DevicePath` `LoadImage`/`StartImage` without initramfs (**`123 ms`** live loader phase), and falls back to `systemd-boot` on `Space`/`s`/`F8` or load error.

## Testing & Building

```bash
unset RUSTFLAGS
cargo test --locked --lib
cargo +nightly build --locked --release --target x86_64-unknown-uefi \
  -Z build-std=core,compiler_builtins -Z build-std-features=compiler-builtins-mem
```

## Hardware Warning

Strictly forbids UEFI `RuntimeServices` calls and NVRAM variable writes to avoid Insyde `F.72` firmware page faults. Keep `systemd-bootx64.efi` intact as fallback before replacing `\EFI\BOOT\BOOTX64.EFI`.

## Related Repositories

- [`BlackJackIQ/hp250-linux-stack`](https://github.com/BlackJackIQ/hp250-linux-stack) — Installer, `linux-hp250g6-2xz15es` kernel builder, 2-pass PGO `systemd 262.3-3.10`, and `etc-configs/hp250-efi.cfg.example`.
- [`BlackJackIQ/hp250-rs`](https://github.com/BlackJackIQ/hp250-rs) — Native Goldmont Rust runtime (`hp250-rt`, `hp250-ops`, `hp250-rs`).
- [`BlackJackIQ/hp250-gnome-shell-51`](https://github.com/BlackJackIQ/hp250-gnome-shell-51) — Four single-screen GNOME Shell 51 ESM extensions.
- [`BlackJackIQ/ux581-efi`](https://github.com/BlackJackIQ/ux581-efi) — Upstream ASUS UX581GV UEFI bootloader.

## License

MIT — see [LICENSE](LICENSE).
