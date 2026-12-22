#![allow(dead_code, non_camel_case_types, clippy::upper_case_acronyms)]

use core::ffi::c_void;

pub type EfiHandle = *mut c_void;
pub type EfiStatus = usize;

pub const EFI_SUCCESS: EfiStatus = 0;
pub const EFI_ERR_BIT: EfiStatus = 1usize << (usize::BITS - 1);
pub const EFI_LOAD_ERROR: EfiStatus = EFI_ERR_BIT | 1;
pub const EFI_FILE_MODE_READ: u64 = 0x0000_0000_0000_0001;
pub const EFI_LOADER_DATA: u32 = 2;
pub const SCAN_F8: u16 = 0x0012;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EfiGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

pub const EFI_LOADED_IMAGE_PROTOCOL_GUID: EfiGuid = EfiGuid {
    data1: 0x5b1b_31a1,
    data2: 0x9562,
    data3: 0x11d2,
    data4: [0x8e, 0x3f, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
};

pub const EFI_SIMPLE_FILE_SYSTEM_PROTOCOL_GUID: EfiGuid = EfiGuid {
    data1: 0x964e_5b22,
    data2: 0x6459,
    data3: 0x11d2,
    data4: [0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
};

pub const EFI_FILE_INFO_GUID: EfiGuid = EfiGuid {
    data1: 0x0957_6e92,
    data2: 0x6d3f,
    data3: 0x11d2,
    data4: [0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
};

pub const EFI_DEVICE_PATH_PROTOCOL_GUID: EfiGuid = EfiGuid {
    data1: 0x0957_6e91,
    data2: 0x6d3f,
    data3: 0x11d2,
    data4: [0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
};

#[repr(C)]
pub struct EfiTableHeader {
    pub signature: u64,
    pub revision: u32,
    pub header_size: u32,
    pub crc32: u32,
    pub reserved: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct EfiInputKey {
    pub scan_code: u16,
    pub unicode_char: u16,
}

#[repr(C)]
pub struct EfiSimpleTextInputProtocol {
    pub _reset: usize,
    pub read_key_stroke: unsafe extern "efiapi" fn(*mut Self, *mut EfiInputKey) -> EfiStatus,
}

#[repr(C)]
pub struct EfiSimpleTextOutputProtocol {
    pub _reset: usize,
    pub output_string: unsafe extern "efiapi" fn(*mut Self, *const u16) -> EfiStatus,
}

#[repr(C)]
pub struct EfiSystemTable {
    pub hdr: EfiTableHeader,
    pub firmware_vendor: *const u16,
    pub firmware_revision: u32,
    pub console_in_handle: EfiHandle,
    pub con_in: *mut EfiSimpleTextInputProtocol,
    pub console_out_handle: EfiHandle,
    pub con_out: *mut EfiSimpleTextOutputProtocol,
    pub standard_error_handle: EfiHandle,
    pub std_err: *mut EfiSimpleTextOutputProtocol,
    // Insyde F.72 guard: RuntimeServices is never read or called.
    _runtime_services_forbidden: usize,
    pub boot_services: *mut EfiBootServices,
}

#[repr(C)]
pub struct EfiBootServices {
    pub hdr: EfiTableHeader,
    pub _tpl: [usize; 2],
    pub _alloc_pages: usize,
    pub _free_pages: usize,
    pub _get_memory_map: usize,
    pub allocate_pool: unsafe extern "efiapi" fn(u32, usize, *mut *mut u8) -> EfiStatus,
    pub free_pool: unsafe extern "efiapi" fn(*mut u8) -> EfiStatus,
    pub _events: [usize; 6],
    pub _proto_head: [usize; 3],
    pub handle_protocol:
        unsafe extern "efiapi" fn(EfiHandle, *const EfiGuid, *mut *mut c_void) -> EfiStatus,
    pub _proto_tail: [usize; 5],
    pub load_image: unsafe extern "efiapi" fn(
        bool,
        EfiHandle,
        *const u8,
        *const c_void,
        usize,
        *mut EfiHandle,
    ) -> EfiStatus,
    pub start_image: unsafe extern "efiapi" fn(EfiHandle, *mut usize, *mut *mut u16) -> EfiStatus,
    pub _exit: usize,
    pub unload_image: unsafe extern "efiapi" fn(EfiHandle) -> EfiStatus,
    pub _exit_boot_services: usize,
    pub _get_next_monotonic_count: usize,
    pub stall: unsafe extern "efiapi" fn(usize) -> EfiStatus,
    pub set_watchdog_timer:
        unsafe extern "efiapi" fn(usize, u64, usize, *const u16) -> EfiStatus,
}

#[repr(C)]
pub struct EfiLoadedImageProtocol {
    pub revision: u32,
    pub parent_handle: EfiHandle,
    pub system_table: *mut EfiSystemTable,
    pub device_handle: EfiHandle,
    pub file_path: *const c_void,
    pub reserved: *mut c_void,
    pub load_options_size: u32,
    pub load_options: *const c_void,
    pub image_base: *mut c_void,
    pub image_size: u64,
    pub image_code_type: u32,
    pub image_data_type: u32,
    pub unload: usize,
}

#[repr(C)]
pub struct EfiSimpleFileSystemProtocol {
    pub revision: u64,
    pub open_volume: unsafe extern "efiapi" fn(*mut Self, *mut *mut EfiFileProtocol) -> EfiStatus,
}

#[repr(C)]
pub struct EfiFileProtocol {
    pub revision: u64,
    pub open: unsafe extern "efiapi" fn(*mut Self, *mut *mut Self, *const u16, u64, u64) -> EfiStatus,
    pub close: unsafe extern "efiapi" fn(*mut Self) -> EfiStatus,
    pub _delete: usize,
    pub read: unsafe extern "efiapi" fn(*mut Self, *mut usize, *mut c_void) -> EfiStatus,
    pub _write: usize,
    pub _get_position: usize,
    pub _set_position: usize,
    pub get_info:
        unsafe extern "efiapi" fn(*mut Self, *const EfiGuid, *mut usize, *mut c_void) -> EfiStatus,
}

#[repr(C)]
pub struct EfiFileInfoHeader {
    pub size: u64,
    pub file_size: u64,
    pub physical_size: u64,
    pub create_time: [u8; 16],
    pub last_access_time: [u8; 16],
    pub modification_time: [u8; 16],
    pub attribute: u64,
}

// Compile-time UEFI 2.10 x86_64 ABI layout verification
const _: () = {
    use core::mem::{offset_of, size_of};
    assert!(offset_of!(EfiSystemTable, con_in) == 0x30);
    assert!(offset_of!(EfiSystemTable, con_out) == 0x40);
    assert!(offset_of!(EfiSystemTable, _runtime_services_forbidden) == 0x58);
    assert!(offset_of!(EfiSystemTable, boot_services) == 0x60);
    assert!(offset_of!(EfiBootServices, allocate_pool) == 0x40);
    assert!(offset_of!(EfiBootServices, free_pool) == 0x48);
    assert!(offset_of!(EfiBootServices, handle_protocol) == 0x98);
    assert!(offset_of!(EfiBootServices, load_image) == 0xC8);
    assert!(offset_of!(EfiBootServices, start_image) == 0xD0);
    assert!(offset_of!(EfiBootServices, unload_image) == 0xE0);
    assert!(offset_of!(EfiBootServices, stall) == 0xF8);
    assert!(offset_of!(EfiBootServices, set_watchdog_timer) == 0x100);
    assert!(offset_of!(EfiLoadedImageProtocol, device_handle) == 0x18);
    assert!(offset_of!(EfiLoadedImageProtocol, load_options_size) == 0x30);
    assert!(offset_of!(EfiLoadedImageProtocol, load_options) == 0x38);
    assert!(size_of::<EfiLoadedImageProtocol>() == 0x60);
    assert!(offset_of!(EfiFileProtocol, get_info) == 8 * 8);
    assert!(offset_of!(EfiFileInfoHeader, file_size) == 8);
    assert!(offset_of!(EfiFileInfoHeader, attribute) == 72);
};
