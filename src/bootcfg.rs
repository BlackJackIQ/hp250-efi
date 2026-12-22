#![cfg_attr(not(test), no_std)]

pub const MAX_PATH_LEN: usize = 256;
pub const MAX_OPTS_LEN: usize = 1024;

pub const DEFAULT_CFG_PATH: &str = "\\hp250g6-efi.cfg";
pub const DEFAULT_KERNEL: &str = "\\vmlinuz-linux-hp250g6-2xz15es";
pub const DEFAULT_FALLBACK: &str = "\\EFI\\systemd\\systemd-bootx64.efi";
pub const FALLBACK_BAK: &str = "\\EFI\\BOOT\\BOOTX64.SDBOOT.bak";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedStr<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> Default for FixedStr<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> FixedStr<N> {
    pub const fn new() -> Self {
        Self { buf: [0; N], len: 0 }
    }

    pub fn from_str_trunc(s: &str) -> Self {
        let mut out = Self::new();
        out.set(s);
        out
    }

    pub fn set(&mut self, s: &str) {
        let bytes = s.as_bytes();
        let n = bytes.len().min(N);
        self.buf[..n].copy_from_slice(&bytes[..n]);
        self.len = n;
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BootConfig {
    pub kernel: FixedStr<MAX_PATH_LEN>,
    pub fallback: FixedStr<MAX_PATH_LEN>,
    pub options: FixedStr<MAX_OPTS_LEN>,
}

impl BootConfig {
    pub fn defaults(default_options: &str) -> Self {
        Self {
            kernel: FixedStr::from_str_trunc(DEFAULT_KERNEL),
            fallback: FixedStr::from_str_trunc(DEFAULT_FALLBACK),
            options: FixedStr::from_str_trunc(default_options.trim()),
        }
    }

    /// Parse UTF-8 `hp250g6-efi.cfg` (`kernel=...`, `fallback=...`, `options=...`).
    /// Forward slashes in paths are normalized to UEFI backslashes.
    pub fn parse_with_defaults(text: &str, default_options: &str) -> Self {
        let mut cfg = Self::defaults(default_options);
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            match key {
                "kernel" | "linux" if !val.is_empty() => {
                    cfg.kernel = normalize_uefi_path(val);
                }
                "fallback" if !val.is_empty() => {
                    cfg.fallback = normalize_uefi_path(val);
                }
                "options" if !val.is_empty() => {
                    cfg.options = FixedStr::from_str_trunc(val);
                }
                _ => {}
            }
        }
        cfg
    }
}

pub fn normalize_uefi_path(s: &str) -> FixedStr<MAX_PATH_LEN> {
    let mut out = FixedStr::<MAX_PATH_LEN>::new();
    let bytes = s.as_bytes();
    let mut i = 0usize;
    if !bytes.is_empty() && bytes[0] != b'\\' && bytes[0] != b'/' && out.len < MAX_PATH_LEN {
        out.buf[out.len] = b'\\';
        out.len += 1;
    }
    while i < bytes.len() && out.len < MAX_PATH_LEN {
        out.buf[out.len] = if bytes[i] == b'/' { b'\\' } else { bytes[i] };
        out.len += 1;
        i += 1;
    }
    out
}

/// Encode ASCII/UTF-8 text into NUL-terminated UTF-16LE buffer.
/// Returns the number of `u16` code units written INCLUDING the trailing NUL.
pub fn encode_utf16_nul(s: &str, out: &mut [u16]) -> usize {
    if out.is_empty() {
        return 0;
    }
    let max_chars = out.len() - 1;
    let mut n = 0usize;
    for b in s.bytes() {
        if n >= max_chars {
            break;
        }
        out[n] = if b < 0x80 { b as u16 } else { b'?' as u16 };
        n += 1;
    }
    out[n] = 0;
    n + 1
}

fn has_valid_partuuid_token(s: &str) -> bool {
    const PFX: &[u8] = b"root=PARTUUID=";
    for tok in s.split_ascii_whitespace() {
        let b = tok.as_bytes();
        if b.len() != PFX.len() + 36 || !b.starts_with(PFX) {
            continue;
        }
        let id = &b[PFX.len()..];
        let ok = id.iter().enumerate().all(|(i, &c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        });
        if ok {
            return true;
        }
    }
    false
}

/// Enforce HP 250 G6 Insyde F.72 and Synaptics TM3320-003 RMI4 invariants on cmdline.
pub fn validate_cmdline(opts: &str) -> Result<(), &'static str> {
    if opts.is_empty() || opts.len() > MAX_OPTS_LEN {
        return Err("invalid cmdline length");
    }
    if !opts.bytes().all(|b| (0x20..=0x7E).contains(&b)) {
        return Err("non-ASCII byte in cmdline");
    }
    if !has_valid_partuuid_token(opts) {
        return Err("missing valid root=PARTUUID=");
    }
    let mut has_rw = false;
    let mut has_noruntime = false;
    let mut has_rmi4 = false;
    for tok in opts.split_ascii_whitespace() {
        match tok {
            "ro" | "rw" => has_rw = true,
            "efi=noruntime" => has_noruntime = true,
            "psmouse.synaptics_intertouch=1" => has_rmi4 = true,
            "i8042.noaux" => return Err("forbidden i8042.noaux"),
            _ if tok.starts_with("i8042.noaux=") => return Err("forbidden i8042.noaux"),
            _ if tok.starts_with("initrd=") => return Err("forbidden initrd="),
            _ => {}
        }
    }
    if !has_rw {
        return Err("missing ro/rw");
    }
    if !has_noruntime {
        return Err("missing efi=noruntime");
    }
    if !has_rmi4 {
        return Err("missing psmouse.synaptics_intertouch=1");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK_OPTS: &str = "root=PARTUUID=00000000-0000-0000-0000-000000000000 ro efi=noruntime psmouse.synaptics_intertouch=1 quiet";

    #[test]
    fn parses_config_and_normalizes_paths() {
        let cfg = BootConfig::parse_with_defaults(
            "# comment\n\
             kernel=/vmlinuz-linux-hp250g6-2xz15es\n\
             fallback=EFI/systemd/systemd-bootx64.efi\n\
             options=root=PARTUUID=00000000-0000-0000-0000-000000000000 rw efi=noruntime psmouse.synaptics_intertouch=1\n",
            "",
        );
        assert_eq!(cfg.kernel.as_str(), "\\vmlinuz-linux-hp250g6-2xz15es");
        assert_eq!(cfg.fallback.as_str(), "\\EFI\\systemd\\systemd-bootx64.efi");
        assert!(validate_cmdline(cfg.options.as_str()).is_ok());
    }

    #[test]
    fn encodes_utf16_with_nul_and_truncates_safely() {
        let mut buf = [0u16; 8];
        let n = encode_utf16_nul("ro quiet", &mut buf);
        assert_eq!(n, 8);
        assert_eq!(buf[7], 0);
        assert_eq!(buf[0], b'r' as u16);

        let mut exact = [0u16; 4];
        assert_eq!(encode_utf16_nul("abc", &mut exact), 4);
        assert_eq!(exact, [b'a' as u16, b'b' as u16, b'c' as u16, 0]);
    }

    #[test]
    fn validates_insyde_f72_and_rmi4_cmdline_invariants() {
        assert!(validate_cmdline(OK_OPTS).is_ok());
        assert!(validate_cmdline("root=PARTUUID=bad ro efi=noruntime psmouse.synaptics_intertouch=1").is_err());
        assert!(validate_cmdline("root=PARTUUID=00000000-0000-0000-0000-000000000000 ro psmouse.synaptics_intertouch=1").is_err());
        assert!(validate_cmdline("root=PARTUUID=00000000-0000-0000-0000-000000000000 ro efi=noruntime i8042.noaux psmouse.synaptics_intertouch=1").is_err());
        assert!(validate_cmdline("root=PARTUUID=00000000-0000-0000-0000-000000000000 ro efi=noruntime psmouse.synaptics_intertouch=1 initrd=\\init.img").is_err());
    }
}
