#[allow(
    non_snake_case,
    non_upper_case_globals,
    non_camel_case_types,
    dead_code,
    clippy::all
)]
pub mod Microsoft {
    pub mod Web {
        pub mod WebView2 {
            pub mod Win32 {
                mod windows_core {
                    // JARVIS: на MSVC - статическая линковка; на GNU WebView2Loader.dll
                    // встроена в exe и подгружается сама при первом вызове (один exe без DLL рядом).
                    #[cfg(target_env = "msvc")]
                    macro_rules! link_webview2 {
                        ($library:literal $abi:literal fn $($function:tt)*) => (
                            #[link(name = "WebView2LoaderStatic", kind = "static")]
                            extern $abi {
                                pub fn $($function)*;
                            }
                        )
                    }
                    #[cfg(not(target_env = "msvc"))]
                    macro_rules! link_webview2 {
                        ($library:literal $abi:literal fn $name:ident ($($arg:ident : $argty:ty),* $(,)?) -> $ret:ty) => (
                            #[allow(non_snake_case)]
                            pub unsafe fn $name($($arg : $argty),*) -> $ret {
                                type F = unsafe extern "system" fn($($argty),*) -> $ret;
                                let p = crate::embedded_loader::proc_addr(concat!(stringify!($name), "\0"));
                                if p.is_null() {
                                    // HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND)
                                    return core::mem::transmute::<i32, $ret>(0x80070002u32 as i32);
                                }
                                let f: F = core::mem::transmute(p);
                                f($($arg),*)
                            }
                        )
                    }

                    pub(crate) use ::windows_core::*;
                    pub(crate) use link_webview2 as link;
                }

                include!("bindings.rs");
            }
        }
    }
}

pub mod declared_interfaces;

#[cfg(not(target_env = "msvc"))]
mod embedded_loader {
    use std::sync::OnceLock;

    #[cfg(target_arch = "x86_64")]
    static DLL: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/x64/WebView2Loader.dll"));
    #[cfg(target_arch = "x86")]
    static DLL: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/x86/WebView2Loader.dll"));
    #[cfg(target_arch = "aarch64")]
    static DLL: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/arm64/WebView2Loader.dll"));

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut core::ffi::c_void;
        fn GetProcAddress(m: *mut core::ffi::c_void, name: *const u8) -> *mut core::ffi::c_void;
    }

    static MODULE: OnceLock<usize> = OnceLock::new();

    fn load() -> usize {
        *MODULE.get_or_init(|| {
            let mut dirs = Vec::new();
            if let Ok(l) = std::env::var("LOCALAPPDATA") {
                dirs.push(std::path::PathBuf::from(l).join("JARVIS"));
            }
            dirs.push(std::env::temp_dir().join("JARVIS"));
            for dir in dirs {
                let path = dir.join("WebView2Loader.dll");
                let ok = match std::fs::metadata(&path) {
                    Ok(m) if m.len() == DLL.len() as u64 => true,
                    _ => std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&path, DLL).is_ok(),
                };
                if !ok {
                    continue;
                }
                use std::os::windows::ffi::OsStrExt;
                let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
                let h = unsafe { LoadLibraryW(wide.as_ptr()) };
                if !h.is_null() {
                    return h as usize;
                }
            }
            0
        })
    }

    pub(crate) fn proc_addr(name: &str) -> *mut core::ffi::c_void {
        let m = load();
        if m == 0 {
            return core::ptr::null_mut();
        }
        unsafe { GetProcAddress(m as *mut _, name.as_ptr()) }
    }
}

#[cfg(test)]
mod test {
    use windows_core::w;

    use crate::Microsoft::Web::WebView2::Win32::*;

    #[test]
    fn compare_eq() {
        let mut result = 1;
        unsafe { CompareBrowserVersions(w!("1.0.0"), w!("1.0.0"), &mut result) }.unwrap();
        assert_eq!(0, result);
    }

    #[test]
    fn compare_lt() {
        let mut result = 0;
        unsafe { CompareBrowserVersions(w!("1.0.0"), w!("1.0.1"), &mut result) }.unwrap();
        assert_eq!(-1, result);
    }

    #[test]
    fn compare_gt() {
        let mut result = 0;
        unsafe { CompareBrowserVersions(w!("2.0.0"), w!("1.0.1"), &mut result) }.unwrap();
        assert_eq!(1, result);
    }
}
