use std::{ffi::CStr, os::raw::c_int};
#[cfg(unix)]
use std::os::unix::{
    io::{FromRawFd, OwnedFd},
    net::UnixStream,
};

use jni::{
    strings::JNIStr,
    sys::{self, jint, JNINativeMethod},
    JNIEnv,
};

use crate::binding::{dev_t, ino_t, RawApiTable, StateFlags, ZygiskOption};

/// A handle to API functions provided by the Zygisk runtime. Use this to call utility functions
/// or to interface with Zygisk.
///
/// ## Safety
///
/// All API functions will stop working after `post[XXX]Specialize` as Zygisk will be unloaded
/// from the specialized process afterwards. Therefore, it is required that you stop using any
/// instances of this object after that point.
///
/// In order to prevent the handle from unexpected use, the handle has a lifetime parameter `'a`
/// that defaults to the lifetime of each function call in [ZygiskModule](crate::ZygiskModule).
/// To retain this handle across function calls in some rare cases, call the unsafe function
/// [Self::retain()].
pub struct ZygiskApi<'a> {
    inner: &'a RawApiTable,
    env: *mut sys::JNIEnv,
}

impl<'a> ZygiskApi<'a> {
    /// Get a scoped [JNIEnv] handle valid for the duration of the current callback.
    ///
    /// Returns `None` if no valid `JNIEnv` pointer is available.
    pub fn jni_env(&self) -> Option<JNIEnv<'_>> {
        if self.env.is_null() {
            None
        } else {
            unsafe { JNIEnv::from_raw(self.env).ok() }
        }
    }

    /// Connect to a root companion process and get a raw Unix domain socket fd for IPC.
    ///
    /// This API only works in the `pre[XXX]Specialize` functions due to SELinux restrictions.
    ///
    /// Returns -1 if the connection attempt failed. Prefer [Self::connect_companion_stream()]
    /// on Unix/Android targets for automatic file descriptor cleanup.
    pub fn connect_companion(&self) -> i32 {
        self.inner
            .connect_companion
            .map(|func| func(self.inner.this))
            .unwrap_or(-1)
    }

    /// Connect to a root companion process and get an owned [UnixStream] for IPC.
    ///
    /// This API only works in the `pre[XXX]Specialize` functions due to SELinux restrictions.
    #[cfg(unix)]
    pub fn connect_companion_stream(&self) -> std::io::Result<UnixStream> {
        let fd = self.connect_companion();
        if fd < 0 {
            Err(std::io::Error::new(
                std::io::ErrorKind::ConnectionRefused,
                "failed to connect to Zygisk companion",
            ))
        } else {
            Ok(unsafe { UnixStream::from_raw_fd(fd) })
        }
    }

    /// Get the raw file descriptor of the root folder of the current module.
    ///
    /// This API only works in the `pre[XXX]Specialize` functions.
    ///
    /// Returns -1 if errors occurred. Prefer [Self::get_module_dir_fd()] on Unix/Android
    /// targets for automatic file descriptor cleanup.
    pub fn get_module_dir(&self) -> i32 {
        self.inner
            .get_module_dir
            .map(|func| func(self.inner.this))
            .unwrap_or(-1)
    }

    /// Get an owned directory [OwnedFd] of the root folder of the current module.
    ///
    /// This API only works in the `pre[XXX]Specialize` functions.
    #[cfg(unix)]
    pub fn get_module_dir_fd(&self) -> std::io::Result<OwnedFd> {
        let fd = self.get_module_dir();
        if fd < 0 {
            Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "failed to get module directory fd",
            ))
        } else {
            Ok(unsafe { OwnedFd::from_raw_fd(fd) })
        }
    }

    /// Set various options for your module.
    /// Please note that this function accepts one single option at a time.
    /// Check [ZygiskOption] for the full list of options available.
    pub fn set_option(&self, option: ZygiskOption) {
        if let Some(func) = self.inner.set_option {
            func(self.inner.this, option);
        }
    }

    /// Get information about the current process.
    /// Returns bitwise-or'd [StateFlags] values.
    pub fn get_flags(&self) -> StateFlags {
        self.inner
            .get_flags
            .map(|func| func(self.inner.this))
            .map(StateFlags::from_bits_retain)
            .unwrap_or(StateFlags::empty())
    }

    /// Exempt the provided file descriptor from being automatically closed.
    ///
    /// This API only makes sense in `pre_app_specialize`; calling this method in any other situation
    /// is either a no-op (returns `true`) or an error (returns `false`).
    ///
    /// When `false` is returned, the provided file descriptor will eventually be closed by zygote.
    pub fn exempt_fd(&self, fd: c_int) -> bool {
        self.inner
            .exempt_fd
            .map(|func| func(fd))
            .unwrap_or(false)
    }

    /// Hook JNI native methods for a Java class.
    ///
    /// This looks up all registered JNI native methods and replaces them with your own functions.
    /// The original function pointer will be saved in each `JNINativeMethod`'s `fnPtr` (thus the
    /// `&mut` requirement in the function signature).
    ///
    /// If no matching class, method name, or signature is found, that specific `JNINativeMethod.fnPtr`
    /// will be set to [std::ptr::null_mut()].
    ///
    /// ## Safety
    ///
    /// This function is unsafe, since a badly designed hook or misuse of raw pointers may lead to
    /// memory unsafety.
    pub unsafe fn hook_jni_native_methods(
        &self,
        env: &JNIEnv,
        class_name: &JNIStr,
        methods: &mut [JNINativeMethod],
    ) {
        if let Some(func) = self.inner.hook_jni_native_methods {
            func(
                env.get_native_interface(),
                class_name.as_ptr(),
                methods.as_mut_ptr(),
                methods.len() as jint,
            );
        }
    }

    /// Hook functions in the PLT (Procedure Linkage Table) of ELFs loaded in memory.
    ///
    /// The `dev` and `inode` pair from `/proc/[PID]/maps` uniquely identifies a file mapped into
    /// memory. For matching ELFs loaded in memory, replace function `symbol` with `new_func`.
    ///
    /// The type `*mut ()` is used in place of Rust function pointer types.
    ///
    /// If `old_func` is not `None`, the original function pointer will be saved to `old_func`.
    ///
    /// ## Safety
    ///
    /// This function is unsafe, since a badly designed hook or misuse of raw pointers may lead to
    /// memory unsafety.
    pub unsafe fn plt_hook_register(
        &self,
        dev: dev_t,
        inode: ino_t,
        symbol: &CStr,
        new_func: *mut (),
        old_func: Option<&mut *mut ()>,
    ) {
        if let Some(func) = self.inner.plt_hook_register {
            func(
                dev,
                inode,
                symbol.as_ptr(),
                new_func,
                old_func
                    .map(|r| r as *mut *mut ())
                    .unwrap_or(std::ptr::null_mut()),
            );
        }
    }

    /// Commit all the hooks that was previously registered.
    ///
    /// Returns `false` if any error occurs.
    pub fn plt_hook_commit(&self) -> bool {
        self.inner
            .plt_hook_commit
            .map(|func| func())
            .unwrap_or(false)
    }
}

impl<'a> ZygiskApi<'a> {
    pub(crate) fn from_raw(inner: &'a RawApiTable, env: *mut sys::JNIEnv) -> ZygiskApi<'a> {
        ZygiskApi { inner, env }
    }

    /// Retain the API handle to be used across function calls to [ZygiskModule](crate::ZygiskModule)
    /// by giving it a `'static` lifetime.
    ///
    /// ## Safety
    ///
    /// This is an unsafe function, since the API functions will be unloaded after `post[XXX]Specialize`,
    /// and calling any of the API functions after that point will result in undefined behavior.
    /// This function merely exists for working around Rust's limitations.
    ///
    /// This function should rarely be necessary, since an API handle will be passed to
    /// every function in [ZygiskModule](crate::ZygiskModule) as an argument.
    pub unsafe fn retain(self) -> ZygiskApi<'static> {
        // We only need to extend the lifetime, so a simple transmute is sufficient for this case.
        std::mem::transmute(self)
    }
}

fn make_dev(major: u32, minor: u32) -> dev_t {
    #[cfg(unix)]
    {
        #[allow(unused_unsafe)]
        unsafe {
            libc::makedev(major, minor)
        }
    }
    #[cfg(not(unix))]
    {
        ((major as u64 & 0xfff) << 8)
            | (minor as u64 & 0xff)
            | ((major as u64 & !0xfff) << 32)
            | ((minor as u64 & !0xff) << 12)
    }
}

/// Parse `/proc/self/maps` content and return the `(dev, inode)` pair for the first mapped
/// file whose pathname ends with `path_suffix` (e.g. `"/libc.so"` or `"/system/lib64/libc.so"`).
pub fn parse_maps_dev_inode(maps: &str, path_suffix: &str) -> Option<(dev_t, ino_t)> {
    for line in maps.lines() {
        let mut fields = line.split_whitespace();
        let _addr = fields.next()?;
        let _perms = fields.next()?;
        let _offset = fields.next()?;
        let dev_str = fields.next()?;
        let inode_str = fields.next()?;
        let Some(pathname) = fields.next() else {
            continue;
        };

        if !pathname.ends_with(path_suffix) {
            continue;
        }

        let Ok(inode_u64) = inode_str.parse::<u64>() else {
            continue;
        };
        if inode_u64 == 0 {
            continue;
        }
        #[allow(irrefutable_let_patterns)]
        let Ok(inode) = ino_t::try_from(inode_u64) else {
            continue;
        };

        let Some((major_hex, minor_hex)) = dev_str.split_once(':') else {
            continue;
        };
        let (Ok(major), Ok(minor)) = (
            u32::from_str_radix(major_hex, 16),
            u32::from_str_radix(minor_hex, 16),
        ) else {
            continue;
        };

        return Some((make_dev(major, minor), inode));
    }
    None
}

/// Look up the `(dev, inode)` pair for a mapped ELF in `/proc/self/maps` matching `path_suffix`
/// (e.g. `"/libc.so"`), for use with [ZygiskApi::plt_hook_register()].
pub fn find_library_dev_inode(path_suffix: &str) -> std::io::Result<Option<(dev_t, ino_t)>> {
    let maps = std::fs::read_to_string("/proc/self/maps")?;
    Ok(parse_maps_dev_inode(&maps, path_suffix))
}

#[cfg(test)]
mod tests {
    use std::{ffi::CString, os::raw::c_char};

    use super::*;

    extern "C" fn mock_exempt_fd(fd: c_int) -> bool {
        fd == 42
    }

    extern "C" fn mock_get_flags(_this: *const ()) -> u32 {
        StateFlags::PROCESS_GRANTED_ROOT.bits() | (1 << 10)
    }

    extern "C" fn mock_plt_hook_register(
        dev: dev_t,
        inode: ino_t,
        _symbol: *const c_char,
        new_func: *mut (),
        old_func: *mut *mut (),
    ) {
        assert_eq!(dev, 0xfe00);
        assert_eq!(inode, 235);
        if !old_func.is_null() {
            unsafe {
                *old_func = new_func;
            }
        }
    }

    #[test]
    fn v4_api_table_calls_work() {
        let table = RawApiTable {
            this: std::ptr::null(),
            register_module: None,
            hook_jni_native_methods: None,
            plt_hook_register: Some(mock_plt_hook_register),
            exempt_fd: Some(mock_exempt_fd),
            plt_hook_commit: None,
            connect_companion: None,
            set_option: None,
            get_module_dir: None,
            get_flags: Some(mock_get_flags),
        };
        let api = ZygiskApi::from_raw(&table, std::ptr::null_mut());

        assert!(api.exempt_fd(42));
        assert!(!api.exempt_fd(7));

        let flags = api.get_flags();
        assert!(flags.contains(StateFlags::PROCESS_GRANTED_ROOT));
        assert_eq!(flags.bits(), StateFlags::PROCESS_GRANTED_ROOT.bits() | (1 << 10));

        let sym = CString::new("open").unwrap();
        let dummy = 0x1234usize as *mut ();
        let mut old = std::ptr::null_mut();
        unsafe {
            api.plt_hook_register(0xfe00, 235, &sym, dummy, Some(&mut old));
        }
        assert_eq!(old, dummy);
    }

    #[test]
    fn parse_maps_finds_dev_and_inode() {
        let sample = "\
7000000000-7000001000 rw-p 00000000 00:00 0                              [anon:dalvik-jit]
56b4346000-56b4347000 r-xp 00002000 fe:00 235                            /system/bin/app_process64
7f12340000-7f12350000 r--p 00000000 fd:02 1048576                        /apex/com.android.runtime/lib64/bionic/libc.so
";
        assert_eq!(
            parse_maps_dev_inode(sample, "/app_process64"),
            Some((make_dev(0xfe, 0x00), 235))
        );
        assert_eq!(
            parse_maps_dev_inode(sample, "/libc.so"),
            Some((make_dev(0xfd, 0x02), 1_048_576))
        );
        assert_eq!(parse_maps_dev_inode(sample, "/libmissing.so"), None);
    }
}
