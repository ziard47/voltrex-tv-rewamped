//! Isolated, documented raw FFI bindings to `libmpv` loaded dynamically at runtime.
//!
//! Dynamic loading via `libloading` avoids compile-time C SDK / bindgen requirements
//! across Windows and Linux distributions while allowing graceful diagnostics if
//! `libmpv` is not present on the user's system.

#![allow(non_camel_case_types)]
#![allow(dead_code)]

use libloading::Library;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::path::PathBuf;
use std::sync::Arc;

pub enum mpv_handle {}
pub enum mpv_render_context {}

pub const MPV_FORMAT_STRING: c_int = 1;
pub const MPV_FORMAT_FLAG: c_int = 3;
pub const MPV_FORMAT_INT64: c_int = 4;
pub const MPV_FORMAT_DOUBLE: c_int = 5;

pub const MPV_EVENT_NONE: c_int = 0;
pub const MPV_EVENT_SHUTDOWN: c_int = 1;
pub const MPV_EVENT_START_FILE: c_int = 6;
pub const MPV_EVENT_END_FILE: c_int = 7;
pub const MPV_EVENT_FILE_LOADED: c_int = 8;
pub const MPV_EVENT_VIDEO_RECONFIG: c_int = 18;
pub const MPV_EVENT_PLAYBACK_RESTART: c_int = 20;

pub const MPV_END_FILE_REASON_EOF: c_int = 0;
pub const MPV_END_FILE_REASON_STOP: c_int = 2;
pub const MPV_END_FILE_REASON_QUIT: c_int = 3;
pub const MPV_END_FILE_REASON_ERROR: c_int = 4;
pub const MPV_END_FILE_REASON_REDIRECT: c_int = 5;

pub const MPV_RENDER_PARAM_INVALID: c_int = 0;
pub const MPV_RENDER_PARAM_API_TYPE: c_int = 1;
pub const MPV_RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
pub const MPV_RENDER_PARAM_OPENGL_FBO: c_int = 3;
pub const MPV_RENDER_PARAM_FLIP_Y: c_int = 4;
pub const MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME: c_int = 17;

pub const MPV_RENDER_UPDATE_FRAME: u64 = 1;

#[repr(C)]
pub struct mpv_event {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct mpv_event_end_file {
    pub reason: c_int,
    pub error: c_int,
}

#[repr(C)]
pub struct mpv_render_param {
    pub param_type: c_int,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct mpv_opengl_init_params {
    pub get_proc_address:
        Option<unsafe extern "C" fn(ctx: *mut c_void, name: *const c_char) -> *mut c_void>,
    pub get_proc_address_ctx: *mut c_void,
}

#[repr(C)]
pub struct mpv_opengl_fbo {
    pub fbo: c_int,
    pub w: c_int,
    pub h: c_int,
    pub internal_format: c_int,
}

pub type MpvCreateFn = unsafe extern "C" fn() -> *mut mpv_handle;
pub type MpvInitializeFn = unsafe extern "C" fn(*mut mpv_handle) -> c_int;
pub type MpvTerminateDestroyFn = unsafe extern "C" fn(*mut mpv_handle);
pub type MpvSetOptionStringFn =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
pub type MpvSetPropertyStringFn =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
pub type MpvGetPropertyStringFn =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> *mut c_char;
pub type MpvGetPropertyFn =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int;
pub type MpvCommandFn = unsafe extern "C" fn(*mut mpv_handle, *const *const c_char) -> c_int;
pub type MpvWaitEventFn = unsafe extern "C" fn(*mut mpv_handle, f64) -> *mut mpv_event;
pub type MpvFreeFn = unsafe extern "C" fn(*mut c_void);
pub type MpvErrorStringFn = unsafe extern "C" fn(c_int) -> *const c_char;

pub type MpvRenderContextCreateFn =
    unsafe extern "C" fn(*mut *mut mpv_render_context, *mut mpv_handle, *mut mpv_render_param) -> c_int;
pub type MpvRenderContextSetUpdateCallbackFn = unsafe extern "C" fn(
    *mut mpv_render_context,
    Option<unsafe extern "C" fn(*mut c_void)>,
    *mut c_void,
);
pub type MpvRenderContextUpdateFn = unsafe extern "C" fn(*mut mpv_render_context) -> u64;
pub type MpvRenderContextRenderFn =
    unsafe extern "C" fn(*mut mpv_render_context, *mut mpv_render_param) -> c_int;
pub type MpvRenderContextFreeFn = unsafe extern "C" fn(*mut mpv_render_context);

/// Dynamically loaded `libmpv` symbol table.
pub struct MpvLibrary {
    _lib: Arc<Library>,
    pub loaded_from: String,
    pub mpv_create: MpvCreateFn,
    pub mpv_initialize: MpvInitializeFn,
    pub mpv_terminate_destroy: MpvTerminateDestroyFn,
    pub mpv_set_option_string: MpvSetOptionStringFn,
    pub mpv_set_property_string: MpvSetPropertyStringFn,
    pub mpv_get_property_string: MpvGetPropertyStringFn,
    pub mpv_get_property: MpvGetPropertyFn,
    pub mpv_command: MpvCommandFn,
    pub mpv_wait_event: MpvWaitEventFn,
    pub mpv_free: MpvFreeFn,
    pub mpv_error_string: MpvErrorStringFn,
    pub mpv_render_context_create: MpvRenderContextCreateFn,
    pub mpv_render_context_set_update_callback: MpvRenderContextSetUpdateCallbackFn,
    pub mpv_render_context_update: MpvRenderContextUpdateFn,
    pub mpv_render_context_render: MpvRenderContextRenderFn,
    pub mpv_render_context_free: MpvRenderContextFreeFn,
}

// SAFETY: All function pointers are valid for the lifetime of `_lib` (stored in `Arc<Library>`).
unsafe impl Send for MpvLibrary {}
unsafe impl Sync for MpvLibrary {}

impl MpvLibrary {
    /// Attempts to locate and load `libmpv` from standard executable-relative and system paths.
    pub fn load() -> Result<Arc<Self>, String> {
        let mut candidates: Vec<PathBuf> = Vec::new();

        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                #[cfg(target_os = "windows")]
                {
                    candidates.push(dir.join("libmpv-2.dll"));
                    candidates.push(dir.join("mpv-2.dll"));
                    candidates.push(dir.join("mpv-1.dll"));
                }
                #[cfg(target_os = "linux")]
                {
                    candidates.push(dir.join("libmpv.so.2"));
                    candidates.push(dir.join("libmpv.so"));
                }
                #[cfg(target_os = "macos")]
                {
                    candidates.push(dir.join("libmpv.2.dylib"));
                    candidates.push(dir.join("libmpv.dylib"));
                }
            }
        }

        #[cfg(target_os = "windows")]
        let system_names = ["libmpv-2.dll", "mpv-2.dll", "mpv-1.dll"];
        #[cfg(target_os = "linux")]
        let system_names = ["libmpv.so.2", "libmpv.so"];
        #[cfg(target_os = "macos")]
        let system_names = ["libmpv.2.dylib", "libmpv.dylib"];
        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
        let system_names = ["libmpv.so"];

        for name in system_names {
            candidates.push(PathBuf::from(name));
        }

        let mut last_err = String::new();
        for cand in candidates {
            // SAFETY: Loading a shared library from candidate paths; symbols are verified below.
            match unsafe { Library::new(&cand) } {
                Ok(lib) => {
                    let loaded_from = cand.display().to_string();
                    let lib = Arc::new(lib);
                    match Self::resolve_symbols(lib, loaded_from) {
                        Ok(resolved) => return Ok(Arc::new(resolved)),
                        Err(e) => last_err = e,
                    }
                }
                Err(e) => {
                    last_err = e.to_string();
                }
            }
        }

        Err(format!(
            "Could not load libmpv shared library ({last_err}). Place libmpv-2.dll next to the executable on Windows or install libmpv2 on Linux."
        ))
    }

    fn resolve_symbols(lib: Arc<Library>, loaded_from: String) -> Result<Self, String> {
        unsafe {
            macro_rules! sym {
                ($name:literal, $ty:ty) => {
                    *lib.get::<$ty>($name)
                        .map_err(|e| format!("missing symbol {:?}: {e}", $name))?
                };
            }

            Ok(Self {
                loaded_from,
                mpv_create: sym!(b"mpv_create\0", MpvCreateFn),
                mpv_initialize: sym!(b"mpv_initialize\0", MpvInitializeFn),
                mpv_terminate_destroy: sym!(b"mpv_terminate_destroy\0", MpvTerminateDestroyFn),
                mpv_set_option_string: sym!(b"mpv_set_option_string\0", MpvSetOptionStringFn),
                mpv_set_property_string: sym!(b"mpv_set_property_string\0", MpvSetPropertyStringFn),
                mpv_get_property_string: sym!(b"mpv_get_property_string\0", MpvGetPropertyStringFn),
                mpv_get_property: sym!(b"mpv_get_property\0", MpvGetPropertyFn),
                mpv_command: sym!(b"mpv_command\0", MpvCommandFn),
                mpv_wait_event: sym!(b"mpv_wait_event\0", MpvWaitEventFn),
                mpv_free: sym!(b"mpv_free\0", MpvFreeFn),
                mpv_error_string: sym!(b"mpv_error_string\0", MpvErrorStringFn),
                mpv_render_context_create: sym!(
                    b"mpv_render_context_create\0",
                    MpvRenderContextCreateFn
                ),
                mpv_render_context_set_update_callback: sym!(
                    b"mpv_render_context_set_update_callback\0",
                    MpvRenderContextSetUpdateCallbackFn
                ),
                mpv_render_context_update: sym!(
                    b"mpv_render_context_update\0",
                    MpvRenderContextUpdateFn
                ),
                mpv_render_context_render: sym!(
                    b"mpv_render_context_render\0",
                    MpvRenderContextRenderFn
                ),
                mpv_render_context_free: sym!(b"mpv_render_context_free\0", MpvRenderContextFreeFn),
                _lib: lib,
            })
        }
    }

    pub fn error_str(&self, code: c_int) -> String {
        // SAFETY: `mpv_error_string` returns a static NUL-terminated C string.
        unsafe {
            let ptr = (self.mpv_error_string)(code);
            if ptr.is_null() {
                format!("mpv error {code}")
            } else {
                CStr::from_ptr(ptr).to_string_lossy().into_owned()
            }
        }
    }
}

/// Cross-platform OpenGL function loader passed to `mpv_opengl_init_params`.
pub struct GlProcResolver {
    #[cfg(target_os = "windows")]
    opengl32: Option<Library>,
    #[cfg(target_os = "windows")]
    wgl_get_proc_address: Option<unsafe extern "system" fn(*const c_char) -> *mut c_void>,
    #[cfg(target_os = "linux")]
    gl_libs: Vec<Library>,
}

impl GlProcResolver {
    pub fn new() -> Self {
        #[cfg(target_os = "windows")]
        {
            // SAFETY: Loading standard Windows system OpenGL32 DLL.
            let opengl32 = unsafe { Library::new("opengl32.dll").ok() };
            let wgl_get_proc_address = opengl32.as_ref().and_then(|lib| unsafe {
                lib.get::<unsafe extern "system" fn(*const c_char) -> *mut c_void>(
                    b"wglGetProcAddress\0",
                )
                .ok()
                .map(|s| *s)
            });
            Self {
                opengl32,
                wgl_get_proc_address,
            }
        }
        #[cfg(target_os = "linux")]
        {
            let mut gl_libs = Vec::new();
            for name in ["libEGL.so.1", "libGL.so.1"] {
                if let Ok(lib) = unsafe { Library::new(name) } {
                    gl_libs.push(lib);
                }
            }
            Self { gl_libs }
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            Self {}
        }
    }

    /// Resolves an OpenGL symbol by name for libmpv's OpenGL render context.
    ///
    /// # Safety
    /// `name` must be a valid NUL-terminated C string.
    pub unsafe fn resolve(&self, name: *const c_char) -> *mut c_void {
        if name.is_null() {
            return std::ptr::null_mut();
        }
        #[cfg(target_os = "windows")]
        {
            if let Some(wgl) = self.wgl_get_proc_address {
                let ptr = unsafe { wgl(name) };
                let addr = ptr as usize;
                // Per MSDN, wglGetProcAddress returns 0, 1, 2, 3, or -1 on failure.
                if addr != 0 && addr != 1 && addr != 2 && addr != 3 && addr != usize::MAX {
                    return ptr;
                }
            }
            if let Some(lib) = &self.opengl32 {
                let cname = unsafe { CStr::from_ptr(name) };
                if let Ok(sym) = unsafe { lib.get::<*mut c_void>(cname.to_bytes_with_nul()) } {
                    return *sym;
                }
            }
            std::ptr::null_mut()
        }
        #[cfg(target_os = "linux")]
        {
            for lib in &self.gl_libs {
                for proc_getter in [b"eglGetProcAddress\0".as_slice(), b"glXGetProcAddressARB\0"] {
                    if let Ok(getter) =
                        unsafe { lib.get::<unsafe extern "C" fn(*const c_char) -> *mut c_void>(proc_getter) }
                    {
                        let ptr = unsafe { getter(name) };
                        if !ptr.is_null() {
                            return ptr;
                        }
                    }
                }
            }
            std::ptr::null_mut()
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            let _ = name;
            std::ptr::null_mut()
        }
    }
}

pub unsafe extern "C" fn mpv_gl_get_proc_address(
    ctx: *mut c_void,
    name: *const c_char,
) -> *mut c_void {
    if ctx.is_null() {
        return std::ptr::null_mut();
    }
    let resolver = unsafe { &*(ctx as *const GlProcResolver) };
    unsafe { resolver.resolve(name) }
}
