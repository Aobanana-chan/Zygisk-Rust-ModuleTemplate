# Developing Zygisk Modules in Rust

This repository hosts a Rust template for developing Zygisk modules. Before developing Zygisk modules, you should first check out the official documentation for [Magisk Modules](https://topjohnwu.github.io/Magisk/guides.html). Do not fork this repository for your new module; either manually clone this repository or use it as a template.

## Workspace Structure
- `crates/zygisk`: Safe/FFI Rust bindings for Zygisk API.
- `src/lib.rs`: Your Zygisk module implementation (`MyModule` and `companion` entry).
- `Cargo.toml`: Configure module metadata under `[package.metadata.zygisk]`.
- `zygisk.map` & `build.rs`: Linker version script keeping only `zygisk_module_entry` and `zygisk_companion_entry` exported.
- `template/`: Magisk module installer files (`module.prop`, `customize.sh`, `META-INF/`).

## API
- The canonical URL of the latest public Zygisk API is [module/jni/zygisk.hpp](https://github.com/topjohnwu/zygisk-module-sample/blob/master/module/jni/zygisk.hpp).
- Magisk is committed to maintain backwards compatibility forever. That is, whenever there is an API update for Zygisk in a newer Magisk version, Magisk can always load Zygisk modules built for an older Zygisk API.
- Switch git branches (`v2`, `v3`, `v4`, `v5`) depending on the minimum Magisk version you want to target.

|                                        Zygisk API                                         | Minimal Magisk |                                      Diff                                      |
| :---------------------------------------------------------------------------------------: | :------------: | :----------------------------------------------------------------------------: |
| [v5](https://github.com/topjohnwu/zygisk-module-sample/blob/master/module/jni/zygisk.hpp) |     27000      | [v4..v5](https://github.com/topjohnwu/zygisk-module-sample/compare/v4..master) |
|   [v4](https://github.com/topjohnwu/zygisk-module-sample/blob/v4/module/jni/zygisk.hpp)   |     26000      |   [v3..v4](https://github.com/topjohnwu/zygisk-module-sample/compare/v3..v4)   |
|   [v3](https://github.com/topjohnwu/zygisk-module-sample/blob/v3/module/jni/zygisk.hpp)   |     24300      |   [v2..v3](https://github.com/topjohnwu/zygisk-module-sample/compare/v2..v3)   |
|   [v2](https://github.com/topjohnwu/zygisk-module-sample/blob/v2/module/jni/zygisk.hpp)   |     24000      |                                      N/A                                       |

This branch targets **Zygisk API v5** (Minimal Magisk `27000`), adding `mount_sysprop_overrides` to `AppSpecializeArgs` alongside `exempt_fd` and `find_library_dev_inode` for `dev`/`inode`-based `plt_hook_register`.

## Build Dependencies
1. [Cargo NDK](https://github.com/bbqsrc/cargo-ndk)
2. Android NDK (`ANDROID_NDK_HOME`)
3. [Python 3](https://www.python.org/) (tested on Python 3.11+)

## Building

### 1. Install Cargo NDK
```shell
cargo install cargo-ndk
```

### 2. Install Android targets for Rust
```shell
rustup target add armv7-linux-androideabi   # for armeabi-v7a
rustup target add i686-linux-android        # for x86
rustup target add aarch64-linux-android     # for arm64-v8a
rustup target add x86_64-linux-android      # for x86_64
```

### 3. Build Project with Python
Build all ABIs in release mode:
```shell
python build.py
```

Build a single ABI or debug profile during development:
```shell
python build.py --abi arm64-v8a --profile debug
```

Artifacts are written to `out/`. After flashing and rebooting, check logs via:
```shell
adb logcat -s zygisk_template
```

## Thanks
### [@Kazurin-775](https://github.com/Kazurin-775)
Some codes from [Zygisk-Rust-bindings](https://github.com/Kazurin-775/Zygisk-Rust-bindings)
### [@Gstalker](https://github.com/Gstalker)
Some codes from [Zygisk-Rust-ModuleTemplate](https://github.com/Gstalker/Zygisk-Rust-ModuleTemplate)
