import argparse
import os
import shutil
import subprocess
import zipfile

target_abi = ["armeabi-v7a", "arm64-v8a", "x86", "x86_64"]
out_dir = "./out"

module_config = {
    "id": "rust_zygisk",
    "name": "RustZygisk",
    "version": "v1.0.0",
    "versionCode": 1,
    "author": "Aobanana",
    "description": "A Rust Zygisk Module Template"
}


def clean_out():
    if os.path.exists(out_dir):
        shutil.rmtree(out_dir)
    os.makedirs(out_dir, exist_ok=True)


def build(profile: str):
    cmd = ["cargo", "ndk"]
    for abi in target_abi:
        cmd.extend(["-t", abi])
    cmd.extend(["-o", out_dir, "build"])
    if profile == "release":
        cmd.append("--release")
    elif profile != "debug":
        cmd.extend(["--profile", profile])
    subprocess.run(cmd, check=True)


def pack_module(profile: str):
    zygisk_dir = os.path.join(out_dir, "zygisk")
    os.makedirs(zygisk_dir, exist_ok=True)

    for abi in target_abi:
        abi_dir = os.path.join(out_dir, abi)
        if not os.path.isdir(abi_dir):
            raise FileNotFoundError(f"Expected ABI output directory not found: {abi_dir}")

        so_files = [f for f in os.listdir(abi_dir) if f.endswith(".so")]
        if len(so_files) != 1:
            raise RuntimeError(
                f"Expected exactly 1 .so file in {abi_dir}, found {so_files}"
            )

        src = os.path.join(abi_dir, so_files[0])
        dst = os.path.join(zygisk_dir, f"{abi}.so")
        if os.path.exists(dst):
            os.remove(dst)
        shutil.move(src, dst)
        shutil.rmtree(abi_dir)

    zip_name = f"{module_config['id']}-{module_config['version']}-{profile}.zip"
    zip_path = os.path.join(out_dir, zip_name)
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as zipf:
        for root, _, files in os.walk(out_dir):
            for file in files:
                file_path = os.path.join(root, file)
                if os.path.abspath(file_path) == os.path.abspath(zip_path):
                    continue
                zipf.write(file_path, os.path.relpath(file_path, out_dir))


def write_module_info():
    prop_path = os.path.join(out_dir, "module.prop")
    with open(prop_path, "r+", encoding="utf-8") as file:
        file_content = file.read()
        for key, value in module_config.items():
            file_content = file_content.replace(f"${{{key}}}", str(value))
        file.seek(0)
        file.truncate()
        file.write(file_content)


def copy_folder_contents(source_folder, destination_folder):
    for root, _, files in os.walk(source_folder):
        dest_root = root.replace(source_folder, destination_folder, 1)
        os.makedirs(dest_root, exist_ok=True)

        for file in files:
            source_file = os.path.join(root, file)
            dest_file = os.path.join(dest_root, file)
            shutil.copy2(source_file, dest_file)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Build Zygisk Rust module")
    parser.add_argument("--profile", default="release", help="Cargo build profile (default: release)")
    args = parser.parse_args()

    clean_out()
    build(args.profile)
    copy_folder_contents("./template", out_dir)
    write_module_info()
    pack_module(args.profile)