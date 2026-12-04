use std::os::raw::*;

use jni::{objects::JString, sys::*};

#[cfg(unix)]
pub use libc::{dev_t, ino_t};
#[cfg(not(unix))]
#[allow(non_camel_case_types)]
pub type dev_t = u64;
#[cfg(not(unix))]
#[allow(non_camel_case_types)]
pub type ino_t = u64;

#[allow(non_camel_case_types)]
type c_bool = bool;
type Module = crate::module::RawModule;

pub const API_VERSION: c_long = 5;

#[repr(C)]
pub(crate) struct ModuleAbi {
    pub api_version: c_long,
    pub this: *mut Module,
    pub pre_app_specialize: extern "C" fn(*mut Module, &mut AppSpecializeArgs),
    pub post_app_specialize: extern "C" fn(*mut Module, &AppSpecializeArgs),
    pub pre_server_specialize: extern "C" fn(*mut Module, &mut ServerSpecializeArgs),
    pub post_server_specialize: extern "C" fn(*mut Module, &ServerSpecializeArgs),
}

#[repr(C)]
pub(crate) struct RawApiTable {
    // These first 2 entries are permanent, shall never change across API versions
    pub this: *const (),
    pub register_module: Option<extern "C" fn(*const RawApiTable, *mut ModuleAbi) -> c_bool>,

    // Utility functions
    pub hook_jni_native_methods:
        Option<extern "C" fn(*mut JNIEnv, *const c_char, *mut JNINativeMethod, c_int)>,
    pub plt_hook_register:
        Option<extern "C" fn(dev_t, ino_t, *const c_char, *mut (), *mut *mut ())>,
    pub exempt_fd: Option<extern "C" fn(c_int) -> c_bool>,
    pub plt_hook_commit: Option<extern "C" fn() -> c_bool>,

    // Zygisk functions
    pub connect_companion: Option<extern "C" fn(*const ()) -> c_int>,
    pub set_option: Option<extern "C" fn(*const (), ZygiskOption)>,
    pub get_module_dir: Option<extern "C" fn(*const ()) -> c_int>,
    pub get_flags: Option<extern "C" fn(*const ()) -> u32>,
}

#[repr(C)]
pub struct AppSpecializeArgs<'a> {
    // Required arguments. These arguments are guaranteed to exist on all Android versions.
    pub uid: &'a mut jint,
    pub gid: &'a mut jint,
    pub gids: &'a mut jintArray,
    pub runtime_flags: &'a mut jint,
    pub rlimits: &'a mut jobjectArray,
    pub mount_external: &'a mut jint,
    pub se_info: &'a mut JString<'a>,
    pub nice_name: &'a mut JString<'a>,
    pub instruction_set: &'a mut JString<'a>,
    pub app_data_dir: &'a mut JString<'a>,

    // Optional arguments. Please check whether the option is `Some` before de-referencing
    pub fds_to_ignore: Option<&'a mut jintArray>,
    pub is_child_zygote: Option<&'a mut jboolean>,
    pub is_top_app: Option<&'a mut jboolean>,
    pub pkg_data_info_list: Option<&'a mut jobjectArray>,
    pub whitelisted_data_info_list: Option<&'a mut jobjectArray>,
    pub mount_data_dirs: Option<&'a mut jboolean>,
    pub mount_storage_dirs: Option<&'a mut jboolean>,
    pub mount_sysprop_overrides: Option<&'a mut jboolean>,
}

fn jstring_to_string(env: &mut jni::JNIEnv, value: &JString) -> Option<String> {
    if value.is_null() {
        None
    } else {
        env.get_string(value).ok().map(Into::into)
    }
}

impl<'a> AppSpecializeArgs<'a> {
    /// Safely read `nice_name` as a Rust `String`, returning `None` if null or unreadable.
    pub fn nice_name_str(&self, env: &mut jni::JNIEnv) -> Option<String> {
        jstring_to_string(env, self.nice_name)
    }

    /// Safely read `app_data_dir` as a Rust `String`, returning `None` if null or unreadable.
    pub fn app_data_dir_str(&self, env: &mut jni::JNIEnv) -> Option<String> {
        jstring_to_string(env, self.app_data_dir)
    }

    /// Safely read `se_info` as a Rust `String`, returning `None` if null or unreadable.
    pub fn se_info_str(&self, env: &mut jni::JNIEnv) -> Option<String> {
        jstring_to_string(env, self.se_info)
    }

    /// Safely read `instruction_set` as a Rust `String`, returning `None` if null or unreadable.
    pub fn instruction_set_str(&self, env: &mut jni::JNIEnv) -> Option<String> {
        jstring_to_string(env, self.instruction_set)
    }
}

#[repr(C)]
pub struct ServerSpecializeArgs<'a> {
    pub uid: &'a mut jint,
    pub gid: &'a mut jint,
    pub gids: &'a mut jintArray,
    pub runtime_flags: &'a mut jint,
    pub permitted_capabilities: &'a mut jlong,
    pub effective_capabilities: &'a mut jlong,
}

/// Zygisk module options, used in [ZygiskApi::set_option()](crate::ZygiskApi::set_option).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZygiskOption {
    /// Force Magisk's denylist unmount routines to run on this process.
    ///
    /// Setting this option only makes sense in `pre_app_specialize`.
    /// The actual unmounting happens during app process specialization.
    ///
    /// Set this option to force all Magisk and modules' files to be unmounted from the
    /// mount namespace of the process, regardless of the denylist enforcement status.
    ForceDenylistUnmount = 0,

    /// When this option is set, your module's library will be `dlclose`-ed after `post[XXX]Specialize`.
    /// Be aware that after `dlclose`-ing your module, all of your code will be unmapped from memory.
    ///
    /// YOU MUST NOT ENABLE THIS OPTION AFTER HOOKING ANY FUNCTIONS IN THE PROCESS.
    DlcloseModuleLibrary = 1,
}

bitflags::bitflags! {
    /// Bit masks of the return value of [ZygiskApi::get_flags()](crate::ZygiskApi::get_flags).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct StateFlags: u32 {
        /// The user has granted root access to the current process.
        const PROCESS_GRANTED_ROOT = (1 << 0);

        /// The current process was added on the denylist.
        const PROCESS_ON_DENYLIST = (1 << 1);
    }
}

#[cfg(test)]
mod tests {
    use std::mem::{offset_of, size_of};

    use super::*;

    #[test]
    fn abi_struct_layouts_match_zygisk_v5() {
        let ptr_size = size_of::<*const ()>();

        // AppSpecializeArgs_v5 has 10 required + 8 optional pointer-sized fields
        assert_eq!(size_of::<AppSpecializeArgs>(), 18 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, uid), 0 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, gid), 1 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, gids), 2 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, runtime_flags), 3 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, rlimits), 4 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, mount_external), 5 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, se_info), 6 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, nice_name), 7 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, instruction_set), 8 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, app_data_dir), 9 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, fds_to_ignore), 10 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, is_child_zygote), 11 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, is_top_app), 12 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, pkg_data_info_list), 13 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, whitelisted_data_info_list), 14 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, mount_data_dirs), 15 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, mount_storage_dirs), 16 * ptr_size);
        assert_eq!(offset_of!(AppSpecializeArgs, mount_sysprop_overrides), 17 * ptr_size);

        // ServerSpecializeArgs_v1 has 6 pointer-sized fields
        assert_eq!(size_of::<ServerSpecializeArgs>(), 6 * ptr_size);

        // RawApiTable v5 (= v4) has 10 pointer-sized fields
        assert_eq!(size_of::<RawApiTable>(), 10 * ptr_size);

        // ModuleAbi v5 has api_version (c_long, pointer-aligned) + 5 pointers
        assert_eq!(
            size_of::<ModuleAbi>(),
            size_of::<c_long>().max(ptr_size) + 5 * ptr_size
        );
    }

    #[test]
    fn unknown_state_flags_do_not_panic() {
        let flags = StateFlags::from_bits_retain(0b1111_0011);
        assert!(flags.contains(StateFlags::PROCESS_GRANTED_ROOT));
        assert!(flags.contains(StateFlags::PROCESS_ON_DENYLIST));
        assert_eq!(flags.bits(), 0b1111_0011);
    }
}
