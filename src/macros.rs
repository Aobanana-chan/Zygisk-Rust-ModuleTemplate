use std::{
    cell::UnsafeCell,
    mem::MaybeUninit,
    sync::atomic::{AtomicBool, Ordering},
};

pub use jni::JNIEnv;

use crate::{
    binding::{ModuleAbi, RawApiTable},
    module::RawModule,
    ZygiskApi, ZygiskModule,
};

struct SyncCell<T>(UnsafeCell<T>);
unsafe impl<T> Sync for SyncCell<T> {}

static INITIALIZED: AtomicBool = AtomicBool::new(false);
static RAW_MODULE: SyncCell<MaybeUninit<RawModule>> = SyncCell(UnsafeCell::new(MaybeUninit::uninit()));
static MODULE_ABI: SyncCell<MaybeUninit<ModuleAbi>> = SyncCell(UnsafeCell::new(MaybeUninit::uninit()));

/// # Safety
///
/// `module`, `table`, and `env` must be valid pointers provided by Zygisk runtime.
#[inline(always)]
pub unsafe fn module_entry_impl(module: *mut dyn ZygiskModule, table: *const (), env: *mut ()) {
    if module.is_null() || table.is_null() || env.is_null() {
        return;
    }

    // Cast arguments to their concrete types
    let table: &'static RawApiTable = &*table.cast();
    let Ok(env) = JNIEnv::from_raw(env.cast()) else {
        return;
    };
    let Some(register_module) = table.register_module else {
        return;
    };

    let raw_module = RawModule {
        inner: module,
        api_table: table,
    };

    if INITIALIZED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
        let raw_module_ptr = (*RAW_MODULE.0.get()).write(raw_module) as *mut RawModule;
        let module_abi_ptr =
            (*MODULE_ABI.0.get()).write(ModuleAbi::from_module(raw_module_ptr)) as *mut ModuleAbi;

        if register_module(table, module_abi_ptr) {
            let api = ZygiskApi::from_raw(table);
            (*module).on_load(api, env);
        } else {
            INITIALIZED.store(false, Ordering::Release);
        }
    } else {
        // Fallback if called more than once in the same process.
        let raw_module_ptr = Box::into_raw(Box::new(raw_module));
        let module_abi_ptr = Box::into_raw(Box::new(ModuleAbi::from_module(raw_module_ptr)));

        if register_module(table, module_abi_ptr) {
            let api = ZygiskApi::from_raw(table);
            (*module).on_load(api, env);
        } else {
            drop(Box::from_raw(module_abi_ptr));
            drop(Box::from_raw(raw_module_ptr));
        }
    }
}

/// Register a static variable as a Zygisk module.
///
/// ## Example
///
/// ```ignore
/// struct DummyModule;
/// impl ZygiskModule for DummyModule {}
///
/// static mut MODULE: DummyModule = DummyModule;
/// zygisk_module!(core::ptr::addr_of_mut!(MODULE));
/// ```
#[macro_export]
macro_rules! zygisk_module {
    ($module: expr) => {
        #[no_mangle]
        pub extern "C" fn zygisk_module_entry(table: *const (), env: *mut ()) {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
                $crate::macros::module_entry_impl($module, table, env);
            }))
            .is_err()
            {
                // Panic messages should be displayed by the default panic hook.
                std::process::abort();
            }
        }
    };
}

/// Register a root companion request handler function for your module.
///
/// The function runs in a superuser daemon process and handles a root companion request from
/// your module running in a target process. The function has to accept an integer value,
/// which is a socket that is connected to the target process.
/// See [ZygiskApi::connect_companion()] for more info.
///
/// Note: the function may be run concurrently on multiple threads.
#[macro_export]
macro_rules! zygisk_companion {
    ($func:path) => {
        #[no_mangle]
        pub extern "C" fn zygisk_companion_entry(client: ::std::os::raw::c_int) {
            // Type check
            let _type_check: fn(::std::os::raw::c_int) = $func;
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                $func(client);
            }))
            .is_err()
            {
                std::process::abort();
            }
        }
    };
}
