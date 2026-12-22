#![no_std]
#![no_main]

mod uefi_abi;

use core::ffi::c_void;
use core::panic::PanicInfo;
use core::ptr;
use hp250g6_efi_core::{
    BootConfig, DEFAULT_CFG_PATH, FALLBACK_BAK, encode_utf16_nul, validate_cmdline,
};
use uefi_abi::*;

const POLL_TICKS: usize = 5;
const POLL_TICK_US: usize = 10_000;
const DP_BUF_SIZE: usize = 1024;
const MAX_CFG_BYTES: usize = 4096;

// Optional build-time backup cmdline (empty in generic CI builds; ESP cfg takes precedence).
const BAKED_CMDLINE: &str = match option_env!("HP250G6_CMDLINE") {
    Some(s) => s,
    None => "",
};

#[repr(align(8))]
struct AlignedBuf<const N: usize>([u8; N]);

fn con_print(st: *mut EfiSystemTable, msg: &str) {
    let con = unsafe { (*st).con_out };
    if con.is_null() {
        return;
    }
    let mut buf = [0u16; 256];
    let _ = encode_utf16_nul(msg, &mut buf);
    unsafe {
        let _ = ((*con).output_string)(con, buf.as_ptr());
    }
}

fn con_print_hex(st: *mut EfiSystemTable, val: usize) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = [0u8; 20];
    out[0] = b'0';
    out[1] = b'x';
    let mut i = 0usize;
    while i < 16 {
        out[2 + i] = HEX[(val >> ((15 - i) * 4)) & 0xF];
        i += 1;
    }
    out[18] = b'\r';
    out[19] = b'\n';
    if let Ok(s) = core::str::from_utf8(&out) {
        con_print(st, s);
    }
}

fn handle_protocol(bs: *mut EfiBootServices, h: EfiHandle, guid: &EfiGuid) -> Result<*mut c_void, EfiStatus> {
    let mut iface: *mut c_void = ptr::null_mut();
    let rc = unsafe { ((*bs).handle_protocol)(h, guid, &mut iface) };
    if rc != EFI_SUCCESS || iface.is_null() {
        Err(if rc != EFI_SUCCESS { rc } else { EFI_LOAD_ERROR })
    } else {
        Ok(iface)
    }
}

fn fallback_key_hit(con_in: *mut EfiSimpleTextInputProtocol) -> bool {
    if con_in.is_null() {
        return false;
    }
    let mut hit = false;
    let mut n = 0u8;
    while n < 64 {
        let mut key = EfiInputKey::default();
        let rc = unsafe { ((*con_in).read_key_stroke)(con_in, &mut key) };
        if rc != EFI_SUCCESS {
            break;
        }
        if key.unicode_char == b' ' as u16
            || key.unicode_char == b's' as u16
            || key.unicode_char == b'S' as u16
            || key.scan_code == SCAN_F8
        {
            hit = true;
        }
        n += 1;
    }
    hit
}

unsafe fn read_esp_cfg(
    bs: *mut EfiBootServices,
    dev_handle: EfiHandle,
    path_utf8: &str,
) -> Option<BootConfig> {
    let sfs_ptr = handle_protocol(bs, dev_handle, &EFI_SIMPLE_FILE_SYSTEM_PROTOCOL_GUID).ok()?;
    let sfs = sfs_ptr as *mut EfiSimpleFileSystemProtocol;
    let mut root: *mut EfiFileProtocol = ptr::null_mut();
    if unsafe { ((*sfs).open_volume)(sfs, &mut root) } != EFI_SUCCESS || root.is_null() {
        return None;
    }

    let mut path_u16 = [0u16; 260];
    let _ = encode_utf16_nul(path_utf8, &mut path_u16);
    let mut file: *mut EfiFileProtocol = ptr::null_mut();
    if unsafe { ((*root).open)(root, &mut file, path_u16.as_ptr(), EFI_FILE_MODE_READ, 0) }
        != EFI_SUCCESS
        || file.is_null()
    {
        unsafe { let _ = ((*root).close)(root); }
        return None;
    }

    let mut info_buf = AlignedBuf([0u8; 512]);
    let mut info_sz = info_buf.0.len();
    let st_info = unsafe {
        ((*file).get_info)(
            file,
            &EFI_FILE_INFO_GUID,
            &mut info_sz,
            info_buf.0.as_mut_ptr() as *mut c_void,
        )
    };
    if st_info != EFI_SUCCESS {
        unsafe {
            let _ = ((*file).close)(file);
            let _ = ((*root).close)(root);
        }
        return None;
    }
    let file_size = unsafe { (*(info_buf.0.as_ptr() as *const EfiFileInfoHeader)).file_size as usize };
    if file_size == 0 || file_size > MAX_CFG_BYTES {
        unsafe {
            let _ = ((*file).close)(file);
            let _ = ((*root).close)(root);
        }
        return None;
    }

    let mut pool: *mut u8 = ptr::null_mut();
    if unsafe { ((*bs).allocate_pool)(EFI_LOADER_DATA, file_size, &mut pool) } != EFI_SUCCESS
        || pool.is_null()
    {
        unsafe {
            let _ = ((*file).close)(file);
            let _ = ((*root).close)(root);
        }
        return None;
    }

    let mut done = 0usize;
    let mut ok = true;
    while done < file_size {
        let mut chunk = file_size - done;
        let rc = unsafe { ((*file).read)(file, &mut chunk, pool.add(done) as *mut c_void) };
        if rc != EFI_SUCCESS || chunk == 0 {
            ok = false;
            break;
        }
        done += chunk;
    }

    let parsed = if ok {
        let slice = unsafe { core::slice::from_raw_parts(pool, done) };
        core::str::from_utf8(slice)
            .ok()
            .map(|txt| BootConfig::parse_with_defaults(txt, BAKED_CMDLINE))
    } else {
        None
    };

    unsafe {
        let _ = ((*bs).free_pool)(pool);
        let _ = ((*file).close)(file);
        let _ = ((*root).close)(root);
    }
    parsed
}

fn build_file_dp(base: *const u8, file_u16: &[u16], buf: &mut AlignedBuf<DP_BUF_SIZE>) -> Option<*const u8> {
    if base.is_null() || file_u16.is_empty() {
        return None;
    }
    let node_len = 4usize.checked_add(file_u16.len().checked_mul(2)?)?;
    if node_len > u16::MAX as usize {
        return None;
    }
    let max_prefix = DP_BUF_SIZE.checked_sub(node_len)?.checked_sub(4)?;
    let mut prefix = 0usize;
    loop {
        if prefix + 4 > max_prefix {
            return None;
        }
        let (ty, len) = unsafe {
            let ty = *base.add(prefix);
            let len = u16::from_le_bytes([*base.add(prefix + 2), *base.add(prefix + 3)]) as usize;
            (ty, len)
        };
        if len < 4 {
            return None;
        }
        if ty == 0x7F {
            break;
        }
        if prefix.checked_add(len)? > max_prefix {
            return None;
        }
        prefix += len;
    }
    if prefix == 0 {
        return None;
    }
    let dst = &mut buf.0;
    unsafe { ptr::copy_nonoverlapping(base, dst.as_mut_ptr(), prefix); }
    let mut p = prefix;
    let nl = (node_len as u16).to_le_bytes();
    dst[p] = 0x04;
    dst[p + 1] = 0x04;
    dst[p + 2] = nl[0];
    dst[p + 3] = nl[1];
    p += 4;
    for &ch in file_u16 {
        let b = ch.to_le_bytes();
        dst[p] = b[0];
        dst[p + 1] = b[1];
        p += 2;
    }
    dst[p] = 0x7F;
    dst[p + 1] = 0xFF;
    dst[p + 2] = 0x04;
    dst[p + 3] = 0x00;
    Some(dst.as_ptr())
}

fn launch_efi(
    bs: *mut EfiBootServices,
    parent: EfiHandle,
    base_dp: *const u8,
    path_utf8: &str,
    opts_u16: Option<&[u16]>,
    late_con_in: *mut EfiSimpleTextInputProtocol,
) -> Result<EfiStatus, ()> {
    let mut path_u16 = [0u16; 260];
    let path_units = encode_utf16_nul(path_utf8, &mut path_u16);
    let mut dp = AlignedBuf([0u8; DP_BUF_SIZE]);
    let Some(full_dp) = build_file_dp(base_dp, &path_u16[..path_units], &mut dp) else {
        return Ok(EFI_LOAD_ERROR);
    };

    let mut child: EfiHandle = ptr::null_mut();
    let rc = unsafe { ((*bs).load_image)(false, parent, full_dp, ptr::null(), 0, &mut child) };
    if rc != EFI_SUCCESS || child.is_null() {
        return Ok(if rc != EFI_SUCCESS { rc } else { EFI_LOAD_ERROR });
    }

    let mut child_li: *mut EfiLoadedImageProtocol = ptr::null_mut();
    if let Some(opts) = opts_u16 {
        match handle_protocol(bs, child, &EFI_LOADED_IMAGE_PROTOCOL_GUID) {
            Ok(p) => {
                child_li = p as *mut EfiLoadedImageProtocol;
                unsafe {
                    (*child_li).load_options = opts.as_ptr() as *const c_void;
                    (*child_li).load_options_size = (opts.len() * 2) as u32;
                }
            }
            Err(err) => {
                unsafe { let _ = ((*bs).unload_image)(child); }
                return Ok(err);
            }
        }
    }

    if !late_con_in.is_null() && fallback_key_hit(late_con_in) {
        unsafe {
            if !child_li.is_null() {
                (*child_li).load_options = ptr::null();
                (*child_li).load_options_size = 0;
            }
            let _ = ((*bs).unload_image)(child);
        }
        return Err(());
    }

    let rc = unsafe { ((*bs).start_image)(child, ptr::null_mut(), ptr::null_mut()) };
    unsafe {
        if !child_li.is_null() {
            (*child_li).load_options = ptr::null();
            (*child_li).load_options_size = 0;
        }
        let _ = ((*bs).unload_image)(child);
    }
    Ok(rc)
}

#[unsafe(no_mangle)]
pub extern "efiapi" fn efi_main(image_handle: EfiHandle, st: *mut EfiSystemTable) -> EfiStatus {
    if st.is_null() {
        return EFI_LOAD_ERROR;
    }
    let (bs, con_in) = unsafe { ((*st).boot_services, (*st).con_in) };
    if bs.is_null() {
        return EFI_LOAD_ERROR;
    }
    unsafe {
        let _ = ((*bs).set_watchdog_timer)(0, 0, 0, ptr::null());
    }

    let parent_li = match handle_protocol(bs, image_handle, &EFI_LOADED_IMAGE_PROTOCOL_GUID) {
        Ok(p) => p as *const EfiLoadedImageProtocol,
        Err(rc) => {
            con_print(st, "hp250g6-efi: parent LI err ");
            con_print_hex(st, rc);
            unsafe { let _ = ((*bs).stall)(3_000_000); }
            return rc;
        }
    };
    let dev = unsafe { (*parent_li).device_handle };
    let base_dp = match handle_protocol(bs, dev, &EFI_DEVICE_PATH_PROTOCOL_GUID) {
        Ok(p) => p as *const u8,
        Err(rc) => {
            con_print(st, "hp250g6-efi: parent DP err ");
            con_print_hex(st, rc);
            unsafe { let _ = ((*bs).stall)(3_000_000); }
            return rc;
        }
    };

    let cfg = unsafe { read_esp_cfg(bs, dev, DEFAULT_CFG_PATH) }
        .unwrap_or_else(|| BootConfig::defaults(BAKED_CMDLINE));

    let mut want_fallback = false;
    let mut tick = 0usize;
    while tick < POLL_TICKS && !want_fallback {
        want_fallback = fallback_key_hit(con_in);
        tick += 1;
        if !want_fallback && tick < POLL_TICKS {
            unsafe { let _ = ((*bs).stall)(POLL_TICK_US); }
        }
    }

    if !want_fallback {
        match validate_cmdline(cfg.options.as_str()) {
            Ok(()) => {
                let mut opts_u16 = [0u16; 1028];
                let n = encode_utf16_nul(cfg.options.as_str(), &mut opts_u16);
                match launch_efi(bs, image_handle, base_dp, cfg.kernel.as_str(), Some(&opts_u16[..n]), con_in) {
                    Ok(err) => {
                        con_print(st, "hp250g6-efi: kernel err ");
                        con_print_hex(st, err);
                    }
                    Err(()) => {
                        con_print(st, "hp250g6-efi: fallback -> systemd-boot\r\n");
                    }
                }
            }
            Err(why) => {
                con_print(st, "hp250g6-efi: bad cmdline: ");
                con_print(st, why);
                con_print(st, "\r\n");
            }
        }
    } else {
        con_print(st, "hp250g6-efi: fallback -> systemd-boot\r\n");
    }

    if let Ok(st1) = launch_efi(bs, image_handle, base_dp, cfg.fallback.as_str(), None, ptr::null_mut()) {
        if st1 == EFI_SUCCESS {
            return EFI_SUCCESS;
        }
        con_print(st, "hp250g6-efi: sdboot err ");
        con_print_hex(st, st1);
    }
    let st2 = match launch_efi(bs, image_handle, base_dp, FALLBACK_BAK, None, ptr::null_mut()) {
        Ok(s) => s,
        Err(()) => EFI_LOAD_ERROR,
    };
    if st2 == EFI_SUCCESS {
        return EFI_SUCCESS;
    }
    con_print(st, "hp250g6-efi: bak err ");
    con_print_hex(st, st2);
    unsafe { let _ = ((*bs).stall)(3_000_000); }
    st2
}

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
