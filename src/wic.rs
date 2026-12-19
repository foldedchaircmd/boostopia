//! Local JPEG/PNG decoder using the Windows Imaging Component COM interfaces.
//! Returns premultiplied BGRA pixels for AlphaBlend into a cached GDI DIB.
use std::ffi::c_void;
use std::mem;
use std::ptr;

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid { data1: u32, data2: u16, data3: u16, data4: [u8; 8] }

const CLSID_WIC: Guid = Guid { data1: 0xcacaf262, data2: 0x9370, data3: 0x4615, data4: [0xa1,0x3b,0x9f,0x55,0x39,0xda,0x4c,0x0a] };
const IID_WIC_FACTORY: Guid = Guid { data1: 0xec5ec8a9, data2: 0xc395, data3: 0x4314, data4: [0x9c,0x77,0x54,0xd7,0xa9,0x35,0xff,0x70] };
const PIXEL_PBGRA: Guid = Guid { data1: 0x6fddc324, data2: 0x4e03, data3: 0x4bfe, data4: [0xb1,0x85,0x3d,0x77,0x76,0x8d,0xc9,0x10] };
const CLSCTX_INPROC_SERVER: u32 = 1;
const COINIT_APARTMENTTHREADED: u32 = 2;
const RPC_E_CHANGED_MODE: i32 = 0x80010106u32 as i32;
const WIC_CACHE_ON_LOAD: u32 = 1;
const GENERIC_READ: u32 = 0x80000000;

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *const c_void, coinit: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(clsid: *const Guid, outer: *mut c_void, context: u32, iid: *const Guid, out: *mut *mut c_void) -> i32;
}

pub struct DecodedImage {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

struct ComPtr(*mut c_void);
impl ComPtr {
    fn new(p: *mut c_void) -> Option<Self> { if p.is_null() { None } else { Some(Self(p)) } }
    fn as_ptr(&self) -> *mut c_void { self.0 }
}
impl Drop for ComPtr {
    fn drop(&mut self) {
        unsafe {
            let table = *(self.0 as *mut *const *const c_void);
            let release: unsafe extern "system" fn(*mut c_void) -> u32 = mem::transmute(*table.add(2));
            release(self.0);
        }
    }
}

unsafe fn vfunc<T: Copy>(object: *mut c_void, slot: usize) -> T {
    let table = *(object as *mut *const *const c_void);
    mem::transmute_copy(&*table.add(slot))
}

/// Uses only the OS WIC codecs. File size, dimensions and decoded allocation are bounded.
pub fn decode_file(path: &str) -> Option<DecodedImage> {
    if path.is_empty() { return None; }
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > 64 * 1024 * 1024 { return None; }
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let init_hr = CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED);
        let must_uninitialize = init_hr >= 0;
        // RPC_E_CHANGED_MODE means COM is already initialized on this thread in another mode.
        if init_hr < 0 && init_hr != RPC_E_CHANGED_MODE { return None; }

        let decoded = (|| {
            let mut raw = ptr::null_mut();
            if CoCreateInstance(&CLSID_WIC, ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_WIC_FACTORY, &mut raw) < 0 {
                return None;
            }
            let factory = ComPtr::new(raw)?;

            type CreateDecoder = unsafe extern "system" fn(*mut c_void, *const u16, *const Guid, u32, u32, *mut *mut c_void) -> i32;
            let create_decoder: CreateDecoder = vfunc(factory.as_ptr(), 3);
            let mut decoder_raw = ptr::null_mut();
            if create_decoder(factory.as_ptr(), wide.as_ptr(), ptr::null(), GENERIC_READ, WIC_CACHE_ON_LOAD, &mut decoder_raw) < 0 {
                return None;
            }
            let decoder = ComPtr::new(decoder_raw)?;

            type GetFrame = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
            let get_frame: GetFrame = vfunc(decoder.as_ptr(), 13);
            let mut frame_raw = ptr::null_mut();
            if get_frame(decoder.as_ptr(), 0, &mut frame_raw) < 0 { return None; }
            let frame = ComPtr::new(frame_raw)?;

            type GetSize = unsafe extern "system" fn(*mut c_void, *mut u32, *mut u32) -> i32;
            let get_size: GetSize = vfunc(frame.as_ptr(), 3);
            let (mut width, mut height) = (0u32, 0u32);
            if get_size(frame.as_ptr(), &mut width, &mut height) < 0 { return None; }
            if width == 0 || height == 0 || width > 8192 || height > 8192 { return None; }
            let stride = width.checked_mul(4)?;
            let byte_len = (stride as usize).checked_mul(height as usize)?;
            if byte_len == 0 || byte_len > 128 * 1024 * 1024 || byte_len > u32::MAX as usize { return None; }

            type CreateConverter = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
            let create_converter: CreateConverter = vfunc(factory.as_ptr(), 10);
            let mut converter_raw = ptr::null_mut();
            if create_converter(factory.as_ptr(), &mut converter_raw) < 0 { return None; }
            let converter = ComPtr::new(converter_raw)?;

            type InitializeConverter = unsafe extern "system" fn(*mut c_void, *mut c_void, *const Guid, u32, *mut c_void, f64, u32) -> i32;
            let initialize: InitializeConverter = vfunc(converter.as_ptr(), 8);
            if initialize(converter.as_ptr(), frame.as_ptr(), &PIXEL_PBGRA, 0, ptr::null_mut(), 0.0, 0) < 0 { return None; }

            type CopyPixels = unsafe extern "system" fn(*mut c_void, *const c_void, u32, u32, *mut u8) -> i32;
            let copy_pixels: CopyPixels = vfunc(converter.as_ptr(), 7);
            let mut pixels = vec![0u8; byte_len];
            if copy_pixels(converter.as_ptr(), ptr::null(), stride, byte_len as u32, pixels.as_mut_ptr()) < 0 {
                return None;
            }
            Some(DecodedImage { width: width as i32, height: height as i32, pixels })
        })();

        if must_uninitialize { CoUninitialize(); }
        decoded
    }
}
