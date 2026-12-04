use std::ffi::CStr;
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

use crate::binding::{RawApiTable, StateFlags, ZygiskOption};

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

    /// For ELFs loaded in memory matching `regex`, replace function `symbol` with `new_func`.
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
        regex: &CStr,
        symbol: &CStr,
        new_func: *mut (),
        old_func: Option<&mut *mut ()>,
    ) {
        if let Some(func) = self.inner.plt_hook_register {
            func(
                regex.as_ptr(),
                symbol.as_ptr(),
                new_func,
                old_func
                    .map(|r| r as *mut *mut ())
                    .unwrap_or(std::ptr::null_mut()),
            );
        }
    }

    /// For ELFs loaded in memory matching `regex`, exclude hooks registered for `symbol`.
    ///
    /// If `symbol` is `None`, then all symbols will be excluded.
    pub fn plt_hook_exclude(&self, regex: &CStr, symbol: Option<&CStr>) {
        if let Some(func) = self.inner.plt_hook_exclude {
            func(
                regex.as_ptr(),
                symbol.map(CStr::as_ptr).unwrap_or(std::ptr::null()),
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
