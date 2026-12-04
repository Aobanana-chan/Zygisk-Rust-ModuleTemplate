use std::{cell::UnsafeCell, os::raw::c_int};

use jni::JNIEnv;
use log::info;
use zygisk::{AppSpecializeArgs, ZygiskApi, ZygiskModule, ZygiskOption};

fn init_logger() {
    #[cfg(target_os = "android")]
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Trace)
            .with_tag("zygisk_template"),
    );
}

struct ModuleCell(UnsafeCell<MyModule>);
unsafe impl Sync for ModuleCell {}

static MODULE: ModuleCell = ModuleCell(UnsafeCell::new(MyModule));
zygisk::zygisk_module!(MODULE.0.get());

fn companion(_socket: c_int) {
    // Handle root companion IPC requests here.
    // Note: `_socket` is owned and closed by the Zygisk companion daemon when this returns.
}
zygisk::zygisk_companion!(companion);

struct MyModule;

impl ZygiskModule for MyModule {
    fn on_load(&mut self, _api: ZygiskApi, _env: &mut JNIEnv) {
        init_logger();
        info!(target: "zygisk_template", "HelloWorld!");
    }

    fn pre_app_specialize(&mut self, api: ZygiskApi, args: &mut AppSpecializeArgs) {
        if let Some(mut env) = api.jni_env() {
            if let Some(app_name) = args.nice_name_str(&mut env) {
                info!(target: "zygisk_template", "Run on {}", app_name);
            }
        }

        // Since this template module installs no hooks, ask Zygisk to dlclose it after
        // post_app_specialize. Remove this call if you hook any functions!
        api.set_option(ZygiskOption::DlcloseModuleLibrary);
    }
}
