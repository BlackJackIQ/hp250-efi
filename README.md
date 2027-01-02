# hp250-efi

A bootloader finds the Linux kernel on disk and starts it. This one does that for the HP 250 G6 in 123 milliseconds and 10.5 KB. Hold Space during start-up and it opens the regular boot menu instead.

## How it works

1. It reads `\hp250-efi.cfg` from the boot partition: which kernel to start and with which options.
2. It loads the kernel through the firmware and starts it. There is no initramfs.
3. If you hold Space, S or F8, or if the kernel does not load, it starts `systemd-boot`.

It is written in Rust without any libraries. It never writes firmware settings and never calls the firmware's runtime services, because on this BIOS (Insyde F.72) those calls crash.

## Build and test

```bash
cargo test --locked --lib
cargo +nightly build --locked --release --target x86_64-unknown-uefi \
  -Z build-std=core,compiler_builtins -Z build-std-features=compiler-builtins-mem
```

The second command needs the nightly toolchain with its source: `rustup component add rust-src --toolchain nightly`.

## Install

Keep `systemd-boot` installed. It is the way back if something goes wrong.

1. Write the config and save it as `/boot/hp250-efi.cfg`. There is a [full example](https://github.com/BlackJackIQ/hp250-linux-stack/blob/main/etc-configs/hp250-efi.cfg.example).

   ```ini
   kernel=\vmlinuz-linux-hp250g6-2xz15es
   fallback=\EFI\systemd\systemd-bootx64.efi
   options=root=PARTUUID=<your root partition> ro rootwait rootfstype=ext4 efi=noruntime psmouse.synaptics_intertouch=1
   ```

   The kernel needs the drivers for your disk and file system built in, because there is no initramfs to load them from.

2. Put the loader where the firmware looks first:

   ```bash
   sudo cp target/x86_64-unknown-uefi/release/hp250-bootx64.efi /boot/EFI/BOOT/BOOTX64.EFI
   ```

To go back, put `systemd-boot` in the same place:

```bash
sudo cp /boot/EFI/systemd/systemd-bootx64.efi /boot/EFI/BOOT/BOOTX64.EFI
```

The config is checked for what this model needs, so the loader is not meant for other laptops. Version history is in [CHANGELOG.md](CHANGELOG.md).

## Related

- [hp250-linux-stack](https://github.com/BlackJackIQ/hp250-linux-stack), the installer, kernel and settings
- [ux581-efi](https://github.com/BlackJackIQ/ux581-efi), a loader without these model checks

## License

[MIT](LICENSE)

Written together with Claude and tested on the laptop itself.
