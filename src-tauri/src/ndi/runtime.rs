//! NDI® runtime, loaded at run time from where the user installed it.
//!
//! Voxlumeo does not bundle the NDI runtime (proprietary; see ADR-0010).
//! It looks only in fixed locations: the installer's environment variable
//! on Windows (`NDI_RUNTIME_DIR_V6`/`_V5`, which must be an absolute path,
//! with a fixed file name), and the standard install paths on macOS and
//! Linux. Declarations follow the NDI SDK headers (`Processing.NDI.Lib.h`,
//! `Processing.NDI.Send.h`, `Processing.NDI.structs.h`). NDI® is a
//! registered trademark of Vizrt NDI AB.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use libloading::Library;

use super::{FrameSink, NdiBackend, RuntimeInfo};
use crate::errors::{AppError, AppResult};
use crate::presentation::frame::Frame;

#[cfg(target_os = "windows")]
pub const DOWNLOAD_URL: &str = "http://ndi.link/NDIRedistV6";
#[cfg(target_os = "macos")]
pub const DOWNLOAD_URL: &str = "http://ndi.link/NDIRedistV6Apple";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub const DOWNLOAD_URL: &str = "https://ndi.video/tools/";

/// `NDI_LIB_FOURCC('B','G','R','A')`: 8-bit BGRA, not premultiplied.
const FOURCC_BGRA: u32 =
    (b'B' as u32) | ((b'G' as u32) << 8) | ((b'R' as u32) << 16) | ((b'A' as u32) << 24);
const FRAME_FORMAT_PROGRESSIVE: c_int = 1;
const TIMECODE_SYNTHESIZE: i64 = i64::MAX;

#[repr(C)]
struct SendCreate {
    p_ndi_name: *const c_char,
    p_groups: *const c_char,
    clock_video: bool,
    clock_audio: bool,
}

#[repr(C)]
struct VideoFrameV2 {
    xres: c_int,
    yres: c_int,
    fourcc: u32,
    frame_rate_n: c_int,
    frame_rate_d: c_int,
    picture_aspect_ratio: f32,
    frame_format_type: c_int,
    timecode: i64,
    p_data: *const u8,
    line_stride_in_bytes: c_int,
    p_metadata: *const c_char,
    timestamp: i64,
}

type FnInitialize = unsafe extern "C" fn() -> bool;
type FnVersion = unsafe extern "C" fn() -> *const c_char;
type FnSendCreate = unsafe extern "C" fn(*const SendCreate) -> *mut c_void;
type FnSendDestroy = unsafe extern "C" fn(*mut c_void);
type FnSendVideo = unsafe extern "C" fn(*mut c_void, *const VideoFrameV2);
type FnConnections = unsafe extern "C" fn(*mut c_void, u32) -> c_int;

#[repr(C)]
struct SourceT {
    p_ndi_name: *const c_char,
    p_url_address: *const c_char,
}
type FnSourceName = unsafe extern "C" fn(*mut c_void) -> *const SourceT;

struct Api {
    // Keeps the library mapped for as long as the function pointers live.
    _lib: Library,
    version: FnVersion,
    send_create: FnSendCreate,
    send_destroy: FnSendDestroy,
    send_video: FnSendVideo,
    connections: FnConnections,
    /// The full name receivers list ("COMPUTER (Voxlumeo Program)"); optional
    /// so older runtimes still load.
    source_name: Option<FnSourceName>,
}

fn candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(target_os = "windows")]
    for var in ["NDI_RUNTIME_DIR_V6", "NDI_RUNTIME_DIR_V5"] {
        if let Some(dir) = std::env::var_os(var).map(PathBuf::from)
            && dir.is_absolute()
        {
            out.push(dir.join("Processing.NDI.Lib.x64.dll"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        out.push(PathBuf::from("/usr/local/lib/libndi.dylib"));
        out.push(PathBuf::from(
            "/Library/NDI SDK for Apple/lib/macOS/libndi.dylib",
        ));
    }
    #[cfg(target_os = "linux")]
    for dir in ["/usr/lib", "/usr/local/lib", "/usr/lib/x86_64-linux-gnu"] {
        out.push(PathBuf::from(dir).join("libndi.so.6"));
    }
    out
}

/// # Safety
/// `lib` must be an NDI runtime, so the symbols have the SDK's signatures.
unsafe fn symbol<T: Copy>(lib: &Library, name: &[u8]) -> Result<T, String> {
    // SAFETY: the caller guarantees the library; the types match the headers.
    unsafe { lib.get::<T>(name) }
        .map(|s| *s)
        .map_err(|_| "This NDI runtime is missing functions Voxlumeo needs. Update NDI Tools or the NDI Runtime.".to_owned())
}

fn load() -> Result<Api, String> {
    let path = candidates()
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| "The NDI runtime is not installed.".to_owned())?;
    // SAFETY: loading runs the library's initialisers. Only the NDI runtime
    // from its fixed install location is loaded (see the module notes).
    let lib = unsafe { Library::new(&path) }
        .map_err(|_| "The NDI runtime is installed but could not be loaded.".to_owned())?;
    // SAFETY: `lib` is the NDI runtime; signatures follow the SDK headers.
    unsafe {
        let initialize: FnInitialize = symbol(&lib, b"NDIlib_initialize\0")?;
        let api = Api {
            version: symbol(&lib, b"NDIlib_version\0")?,
            send_create: symbol(&lib, b"NDIlib_send_create\0")?,
            send_destroy: symbol(&lib, b"NDIlib_send_destroy\0")?,
            send_video: symbol(&lib, b"NDIlib_send_send_video_v2\0")?,
            connections: symbol(&lib, b"NDIlib_send_get_no_connections\0")?,
            source_name: symbol(&lib, b"NDIlib_send_get_source_name\0").ok(),
            _lib: lib,
        };
        if !initialize() {
            return Err("NDI is not supported on this computer's processor.".to_owned());
        }
        Ok(api)
    }
}

/// The real backend. Loads (and initialises) the runtime once per process;
/// the library then stays loaded until the app exits.
pub struct NdiRuntime {
    api: OnceLock<Result<Arc<Api>, String>>,
}

impl NdiRuntime {
    pub fn new() -> Self {
        Self {
            api: OnceLock::new(),
        }
    }

    fn api(&self) -> Result<Arc<Api>, String> {
        self.api.get_or_init(|| load().map(Arc::new)).clone()
    }
}

impl Default for NdiRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl NdiBackend for NdiRuntime {
    fn probe(&self) -> Result<RuntimeInfo, String> {
        let api = self.api()?;
        // SAFETY: `NDIlib_version` returns a static NUL-terminated string.
        let version = unsafe {
            let raw = (api.version)();
            (!raw.is_null()).then(|| CStr::from_ptr(raw).to_string_lossy().into_owned())
        };
        Ok(RuntimeInfo { version })
    }

    fn open(&self, source_name: &str) -> AppResult<Box<dyn FrameSink>> {
        let api = self
            .api()
            .map_err(|_| AppError::Missing("the NDI runtime (install NDI Tools)"))?;
        let name =
            CString::new(source_name).map_err(|_| AppError::InvalidInput("NDI source name"))?;
        let settings = SendCreate {
            p_ndi_name: name.as_ptr(),
            p_groups: std::ptr::null(),
            // Frames are sent only when the program changes (plus a slow
            // keep-alive), so NDI must not pace or hold them.
            clock_video: false,
            clock_audio: false,
        };
        // SAFETY: `settings` and `name` outlive the call (NDI copies them).
        let instance = unsafe { (api.send_create)(&settings) };
        if instance.is_null() {
            return Err(AppError::Provider(
                "NDI could not create the source. Check the name, or restart NDI",
            ));
        }
        Ok(Box::new(NdiSender { api, instance }))
    }
}

struct NdiSender {
    api: Arc<Api>,
    instance: *mut c_void,
}

// SAFETY: the sender is used by one thread at a time (the NDI worker owns
// it); NDI send instances may be used from any single thread.
unsafe impl Send for NdiSender {}

impl FrameSink for NdiSender {
    fn network_name(&self) -> Option<String> {
        let get = self.api.source_name?;
        // SAFETY: the returned source belongs to the live sender instance.
        let source = unsafe { get(self.instance) };
        if source.is_null() || unsafe { (*source).p_ndi_name }.is_null() {
            return None;
        }
        let name = unsafe { std::ffi::CStr::from_ptr((*source).p_ndi_name) };
        Some(name.to_string_lossy().into_owned())
    }

    fn send(&mut self, frame: &Frame) {
        let video = VideoFrameV2 {
            xres: frame.width as c_int,
            yres: frame.height as c_int,
            fourcc: FOURCC_BGRA,
            frame_rate_n: 30_000,
            frame_rate_d: 1001,
            picture_aspect_ratio: frame.width as f32 / frame.height as f32,
            frame_format_type: FRAME_FORMAT_PROGRESSIVE,
            timecode: TIMECODE_SYNTHESIZE,
            p_data: frame.bgra.as_ptr(),
            line_stride_in_bytes: (frame.width * 4) as c_int,
            p_metadata: std::ptr::null(),
            timestamp: 0,
        };
        // SAFETY: the synchronous send returns once NDI no longer needs
        // `frame.bgra`, which outlives the call.
        unsafe { (self.api.send_video)(self.instance, &video) };
    }

    fn connections(&mut self) -> u32 {
        // SAFETY: valid instance; a zero timeout returns immediately.
        unsafe { (self.api.connections)(self.instance, 0) }.max(0) as u32
    }
}

impl Drop for NdiSender {
    fn drop(&mut self) {
        // SAFETY: created by `send_create` and destroyed exactly once.
        unsafe { (self.api.send_destroy)(self.instance) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struct_layouts_match_the_sdk_headers() {
        // 64-bit layout of NDIlib_video_frame_v2_t: 4×int, float, int,
        // int64 timecode (8-aligned at 32), pointer, int (+pad), pointer, int64.
        assert_eq!(std::mem::offset_of!(VideoFrameV2, timecode), 32);
        assert_eq!(std::mem::offset_of!(VideoFrameV2, p_data), 40);
        assert_eq!(std::mem::offset_of!(VideoFrameV2, line_stride_in_bytes), 48);
        assert_eq!(std::mem::offset_of!(VideoFrameV2, p_metadata), 56);
        assert_eq!(std::mem::size_of::<VideoFrameV2>(), 72);
        assert_eq!(FOURCC_BGRA, 0x4152_4742);
    }

    /// End-to-end discovery check: while a test source sends frames, the
    /// runtime's own finder (what receivers such as OBS + DistroAV use) must
    /// list it. `cargo test real_ndi_discoverable -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs the NDI runtime installed"]
    fn real_ndi_discoverable() {
        use std::ffi::CStr;

        use crate::presentation::program::{OutputStyle, RenderPayload};

        #[repr(C)]
        struct Source {
            name: *const c_char,
            url: *const c_char,
        }
        type FindCreate = unsafe extern "C" fn(*const c_void) -> *mut c_void;
        type FindWait = unsafe extern "C" fn(*mut c_void, u32) -> bool;
        type FindSources = unsafe extern "C" fn(*mut c_void, *mut u32) -> *const Source;
        type FindDestroy = unsafe extern "C" fn(*mut c_void);

        let runtime = NdiRuntime::new();
        let info = runtime.probe().expect("NDI runtime");
        println!("NDI runtime {:?}", info.version);
        let mut sink = runtime.open("Voxlumeo Test").unwrap();
        let payload = RenderPayload {
            epoch: "e".into(),
            revision: 1,
            visible: true,
            kind: None,
            lines: vec!["Voxlumeo NDI test".into()],
            meta: None,
            style: OutputStyle::OVERLAY_DEFAULT,
        };
        let frame = crate::presentation::frame::render(&payload, 1280, 720);
        sink.send(&frame);
        let network_name = sink.network_name();
        println!(
            "network name: {network_name:?}, addresses: {:?}",
            crate::ndi::local_addresses()
        );
        assert!(network_name.is_some_and(|n| n.ends_with("(Voxlumeo Test)")));

        let path = candidates()
            .into_iter()
            .find(|p| p.exists())
            .expect("runtime path");
        let lib = unsafe { Library::new(&path) }.unwrap();
        let (create, wait, sources, destroy) = unsafe {
            (
                symbol::<FindCreate>(&lib, b"NDIlib_find_create_v2\0").unwrap(),
                symbol::<FindWait>(&lib, b"NDIlib_find_wait_for_sources\0").unwrap(),
                symbol::<FindSources>(&lib, b"NDIlib_find_get_current_sources\0").unwrap(),
                symbol::<FindDestroy>(&lib, b"NDIlib_find_destroy\0").unwrap(),
            )
        };
        // Null settings: defaults, which include sources on this computer.
        let finder = unsafe { create(std::ptr::null()) };
        assert!(!finder.is_null());
        let mut names = Vec::new();
        for _ in 0..10 {
            sink.send(&frame);
            unsafe { wait(finder, 1_000) };
            let mut count = 0u32;
            let list = unsafe { sources(finder, &mut count) };
            names = (0..count as usize)
                .map(|i| {
                    unsafe { CStr::from_ptr((*list.add(i)).name) }
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            if names.iter().any(|n| n.contains("(Voxlumeo Test)")) {
                break;
            }
        }
        unsafe { destroy(finder) };
        println!("NDI sources seen: {names:?}");
        assert!(
            names.iter().any(|n| n.contains("(Voxlumeo Test)")),
            "{names:?}"
        );
    }

    /// Sends a test frame through a real NDI runtime, if one is installed.
    /// Watch it in NDI Studio Monitor:
    /// `cargo test real_ndi_send -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs the NDI runtime installed"]
    fn real_ndi_send() {
        use crate::presentation::program::{OutputStyle, RenderPayload};
        let runtime = NdiRuntime::new();
        let info = runtime.probe().expect("NDI runtime");
        println!("NDI runtime {:?}", info.version);
        let mut sink = runtime.open("Voxlumeo Test").unwrap();
        let payload = RenderPayload {
            epoch: "e".into(),
            revision: 1,
            visible: true,
            kind: None,
            lines: vec!["Voxlumeo NDI test".into()],
            meta: Some("Transparent lower third".into()),
            style: OutputStyle::OVERLAY_DEFAULT,
        };
        let frame = crate::presentation::frame::render(&payload, 1920, 1080);
        for _ in 0..20 {
            sink.send(&frame);
            println!("receivers: {}", sink.connections());
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }
}
