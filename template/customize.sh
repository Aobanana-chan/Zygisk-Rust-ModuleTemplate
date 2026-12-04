# This script is sourced by Magisk / KernelSU / APatch during installation.
# Available variables: MAGISK_VER, MAGISK_VER_CODE, BOOTMODE, MODPATH, TMPDIR,
# ZIPFILE, ARCH (arm, arm64, x86, x64, riscv64), IS64BIT, API

ui_print "- Installing Zygisk Rust module"
ui_print "- Device architecture: $ARCH (API $API)"

# Example: require Android 8.0+ (API 26)
# if [ "$API" -lt 26 ]; then
#   abort "! Unsupported Android API level: $API"
# fi

# Default permissions are already set by module_installer.sh:
# set_perm_recursive $MODPATH 0 0 0755 0644
