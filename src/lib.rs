use std::{cell::UnsafeCell, os::raw::c_int};

use jni::JNIEnv;
#[macro_use]
extern crate log;

mod api;
mod binding;
#[doc(hidden)]
pub mod macros;
mod module;

pub use api::ZygiskApi;
pub use binding::{
    dev_t, ino_t, AppSpecializeArgs, ServerSpecializeArgs, StateFlags, ZygiskOption, API_VERSION,
};
pub use module::ZygiskModule;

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

static MODULE: ModuleCell = ModuleCell(UnsafeCell::new(MyModule { env: None }));
crate::zygisk_module!(MODULE.0.get());

fn companion(_socket: c_int) {}
crate::zygisk_companion!(companion);

struct MyModule {
    env: Option<JNIEnv<'static>>,
}

impl ZygiskModule for MyModule {
    fn on_load(&mut self, _api: ZygiskApi, env: JNIEnv<'static>) {
        self.env = Some(env);
        init_logger();
        info!(target: "zygisk_template", "HelloWorld!");
    }

    fn pre_app_specialize(&mut self, _api: ZygiskApi, args: &mut AppSpecializeArgs) {
        if let Some(env) = &mut self.env {
            if !args.nice_name.is_null() {
                if let Ok(nice_name) = env.get_string(&args.nice_name) {
                    let app_name: String = nice_name.into();
                    info!(target: "zygisk_template", "Run on {}", app_name);
                }
            }
        }
    }
}