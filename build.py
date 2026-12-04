import argparse
import os
import re
import shutil
import subprocess
import zipfile

try:
    import tomllib
except ModuleNotFoundError:
    tomllib = None

DEFAULT_ABIS = ["armeabi-v7a", "arm64-v8a", "x86", "x86_64"]
OUT_DIR = "./out"


def load_module_config(cargo_toml_path: str = "Cargo.toml") -> dict:
    if tomllib is not None:
        with open(cargo_toml_path, "rb") as f:
            data = tomllib.load(f)
        return data["package"]["metadata"]["zygisk"]

    # Fallback parser for Python < 3.11
    config = {}
    in_section = False
    with open(cargo_toml_path, "r", encoding="utf-8") as f:
        for raw_line in f:
            line = raw_line.strip()
            if not line or line.startswith("#"):
                continue
            if line.startswith("["):
                in_section = line == "[package.metadata.zygisk]"
                continue
            if in_section and "=" in line:
                key, val = line.split("=", 1)
                key = key.strip()
                val = val.strip()
                if (val.startswith('"') and val.endswith('"')) or (
                    val.startswith("'") and val.endswith("'")
                ):
                    config[key] = val[1:-1]
                elif re.fullmatch(r"-?\d+", val):
                    config[key] = int(val)
                else:
                    config[key] = val
    return config


def clean_out():
    if os.path.exists(OUT_DIR):
        shutil.rmtree(OUT_DIR)
    os.makedirs(OUT_DIR, exist_ok=True)


def build(abis: list[str], profile: str):
    cmd = ["cargo", "ndk"]
    for abi in abis:
        cmd.extend(["-t", abi])
    cmd.extend(["-o", OUT_DIR, "build"])
    if profile == "release":
        cmd.append("--release")
    elif profile != "debug":
        cmd.extend(["--profile", profile])
    subprocess.run(cmd, check=True)


def pack_module(abis: list[str], profile: str, module_config: dict):
    zygisk_dir = os.path.join(OUT_DIR, "zygisk")
    os.makedirs(zygisk_dir, exist_ok=True)

    for abi in abis:
        abi_dir = os.path.join(OUT_DIR, abi)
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
    zip_path = os.path.join(OUT_DIR, zip_name)
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as zipf:
        for root, _, files in os.walk(OUT_DIR):
            for file in files:
                file_path = os.path.join(root, file)
                if os.path.abspath(file_path) == os.path.abspath(zip_path):
                    continue
                zipf.write(file_path, os.path.relpath(file_path, OUT_DIR))


def write_module_info(module_config: dict):
    prop_path = os.path.join(OUT_DIR, "module.prop")
    with open(prop_path, "r+", encoding="utf-8") as file:
        file_content = file.read()
        for key, value in module_config.items():
            file_content = file_content.replace(f"${{{key}}}", str(value))
        file.seek(0)
        file.truncate()
        file.write(file_content)


def copy_folder_contents(source_folder: str, destination_folder: str):
    for root, _, files in os.walk(source_folder):
        dest_root = root.replace(source_folder, destination_folder, 1)
        os.makedirs(dest_root, exist_ok=True)

        for file in files:
            source_file = os.path.join(root, file)
            dest_file = os.path.join(dest_root, file)
            shutil.copy2(source_file, dest_file)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Build Zygisk Rust module")
    parser.add_argument(
        "--profile",
        default="release",
        help="Cargo build profile (default: release)",
    )
    parser.add_argument(
        "--abi",
        nargs="+",
        choices=DEFAULT_ABIS,
        default=DEFAULT_ABIS,
        help="Target Android ABIs to build (default: all)",
    )
    args = parser.parse_args()

    module_config = load_module_config()
    clean_out()
    build(args.abi, args.profile)
    copy_folder_contents("./template", OUT_DIR)
    write_module_info(module_config)
    pack_module(args.abi, args.profile, module_config)
