#!/usr/bin/env python3
"""Build a debug-signed Jetfin Android TV APK using the SDK and NDK."""

import argparse
import hashlib
import os
from pathlib import Path
import platform
import subprocess
import tarfile
import tempfile
import tomllib
import urllib.request
import xml.etree.ElementTree as ET
import zipfile

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parents[2]
PACKAGE = Path(__file__).resolve().parent
MIN_API = ET.parse(PACKAGE / "AndroidManifest.xml").find("uses-sdk").attrib[
    "{http://schemas.android.com/apk/res/android}minSdkVersion"
]
CACHE = ROOT / "target" / "android-tv"
VERIFIER_VERSION = "0.2.0"
VERIFIER = f"rustls-platform-verifier-{VERIFIER_VERSION}.aar"
MAVEN = (
    "https://raw.githubusercontent.com/rustls/rustls-platform-verifier/"
    "maven-archive/android-release-support/maven/org/rustls/rustls-platform-verifier"
)
KOTLIN = "kotlin-stdlib-2.2.20.jar"
MPV = "libmpv-0.41.0-android-arm64-lgpl-20260906162952.tar.gz"
MPV_RELEASE = "https://github.com/jason-yau/mpv-prebuilt/releases/tag/20260906162952"


MAX_DOWNLOAD_BYTES = 512 * 1024 * 1024


def sha256_file(path):
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while chunk := handle.read(1024 * 1024):
            digest.update(chunk)
    return digest.hexdigest()


def fetch(name, url, digest):
    target = CACHE / name
    if target.is_file() and sha256_file(target) == digest:
        return target
    hasher = hashlib.sha256()
    total = 0
    with tempfile.NamedTemporaryFile(dir=CACHE, delete=False) as part:
        temporary = Path(part.name)
        try:
            with urllib.request.urlopen(url, timeout=60) as response:
                while chunk := response.read(1024 * 1024):
                    total += len(chunk)
                    if total > MAX_DOWNLOAD_BYTES:
                        raise ValueError(f"{name} exceeds {MAX_DOWNLOAD_BYTES} byte limit")
                    hasher.update(chunk)
                    part.write(chunk)
        except Exception:
            part.close()
            temporary.unlink(missing_ok=True)
            raise
    try:
        if hasher.hexdigest() != digest:
            raise ValueError(f"SHA-256 mismatch for {name}")
        temporary.replace(target)
    finally:
        temporary.unlink(missing_ok=True)
    return target


def make_resources(res):
    drawables = res / "drawable-xhdpi"
    drawables.mkdir(parents=True)
    icon = Image.frombytes("RGBA", (128, 128), (ROOT / "packaging/icons/kattri-128.rgba").read_bytes())
    icon.save(drawables / "icon.png")
    banner = Image.new("RGB", (320, 180), "#101117")
    logo = icon.resize((76, 76), Image.Resampling.LANCZOS)
    banner.paste(logo, (32, 52), logo)
    font = ImageFont.truetype(str(ROOT / "assets/fonts/Inter.ttf"), 46)
    ImageDraw.Draw(banner).text((124, 90), "Jetfin", font=font, fill="white", anchor="lm")
    banner.save(drawables / "banner.png")


def package(sdk, java, abi, profile):
    version = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["workspace"]["package"]["version"]
    packages = tomllib.loads((ROOT / "Cargo.lock").read_text("utf-8"))["package"]
    if not any(p["name"] == "rustls-platform-verifier-android" and p["version"] == VERIFIER_VERSION
               for p in packages):
        raise ValueError("Update the pinned Android TLS verifier to match Cargo.lock")

    verifier = fetch(VERIFIER, f"{MAVEN}/{VERIFIER_VERSION}/{VERIFIER}",
                     "aa021794230fbc2f0be355999e2cf67398dd563de066a2e17001ffbd0b69101b")
    kotlin = fetch(KOTLIN, f"https://repo.maven.apache.org/maven2/org/jetbrains/kotlin/"
                           f"kotlin-stdlib/2.2.20/{KOTLIN}",
                   "8836ccffd3585fadda9901244b20d42901d2f3cd581058d8434e2ffabcf3a3e7")
    mpv = None
    if abi == "arm64-v8a":
        mpv = fetch(MPV, MPV_RELEASE.replace("/tag/", "/download/") + "/" + MPV,
                    "6a3bbe267fce5893babaf39a03346cabd4e3bc2a57c5c1a402f879bf774b6993")

    windows = os.name == "nt"
    tools = sdk / "build-tools" / "36.1.0"
    platform_jar = sdk / "platforms" / "android-34" / "android.jar"

    def sdk_tool(name, jvm=False):
        suffix = (".bat" if jvm else ".exe") if windows else ""
        return tools / (name + suffix)

    env = os.environ.copy()
    env["JAVA_HOME"] = str(java)
    env["PATH"] = str(java / "bin") + os.pathsep + env.get("PATH", "")

    def run(*args):
        subprocess.run([str(x) for x in args], cwd=ROOT, env=env, check=True)

    target = {"arm64-v8a": "aarch64-linux-android", "x86_64": "x86_64-linux-android"}[abi]
    host = {"Windows": "windows-x86_64", "Linux": "linux-x86_64", "Darwin": "darwin-x86_64"}[
        platform.system()
    ]
    ndk = sdk / "ndk" / "27.0.12077973" / "toolchains" / "llvm" / "prebuilt" / host / "bin"
    clang = ndk / (target + MIN_API + "-clang" + (".cmd" if windows else ""))
    env[f"CARGO_TARGET_{target.replace('-', '_').upper()}_LINKER"] = str(clang)
    env[f"CC_{target.replace('-', '_')}"] = str(clang)
    env[f"AR_{target.replace('-', '_')}"] = str(ndk / ("llvm-ar.exe" if windows else "llvm-ar"))
    env["CARGO_TARGET_DIR"] = str(ROOT / "target")
    # NDK r27 needs these flags to load the APK on devices with 16 KiB pages.
    run("cargo", "rustc", "--locked", "-p", "egui-gl-host-proof", "--lib", "--target", target,
        "--profile", profile, "-j", "2", "--",
        "-C", "link-arg=-Wl,-z,max-page-size=16384",
        "-C", "link-arg=-Wl,-z,common-page-size=16384")
    shared = ROOT / "target" / target / ("debug" if profile == "dev" else profile) / "libjetfin_tv.so"
    apk_path = CACHE / f"Jetfin-TV-{version}-{abi}-debug.apk"

    with tempfile.TemporaryDirectory(dir=CACHE) as temporary:
        work = Path(temporary)
        res = work / "res"
        make_resources(res)
        with zipfile.ZipFile(verifier) as aar:
            (res / "xml").mkdir()
            (res / "xml/network_security_config.xml").write_bytes(
                aar.read("res/xml/network_security_config.xml"))
            verifier_jar = work / "verifier.jar"
            verifier_jar.write_bytes(aar.read("classes.jar"))
        dex = work / "dex"
        dex.mkdir()
        classes = work / "classes"
        classes.mkdir()
        run(java / "bin" / ("javac.exe" if windows else "javac"), "--release", "8",
            "-classpath", platform_jar, "-d", classes, PACKAGE / "JetfinActivity.java")
        run(sdk_tool("d8", jvm=True), "--min-api", MIN_API, "--lib", platform_jar,
            "--output", dex, verifier_jar, kotlin, classes / "org/jetfin/tv/JetfinActivity.class")
        compiled = work / "res.zip"
        run(sdk_tool("aapt2"), "compile", "--dir", res, "-o", compiled)
        unsigned = work / "unsigned.apk"
        major, minor, patch = map(int, version.split("."))
        run(sdk_tool("aapt2"), "link", "-I", platform_jar, "--manifest", PACKAGE / "AndroidManifest.xml",
            "--version-name", version, "--version-code", major * 10000 + minor * 100 + patch,
            "-o", unsigned, compiled)
        stripped = work / shared.name
        run(ndk / ("llvm-strip.exe" if windows else "llvm-strip"),
            "--strip-debug", "-o", stripped, shared)
        with zipfile.ZipFile(unsigned, "a", zipfile.ZIP_DEFLATED) as apk:
            for entry in sorted(dex.glob("classes*.dex")):
                apk.write(entry, entry.name)
            apk.write(stripped, f"lib/{abi}/libjetfin_tv.so")
            apk.write(ROOT / "LICENSE", "assets/licenses/jetfin.txt")
            apk.write(ROOT / "NOTICE", "assets/licenses/rust-crates.txt")
            if mpv is not None:
                with tarfile.open(mpv) as archive:
                    libmpv_found = False
                    for member in archive.getmembers():
                        name = Path(member.name)
                        if not member.isfile():
                            continue
                        if name.parts[1:] == ("lib", "libmpv.so"):
                            apk.writestr(f"lib/{abi}/libmpv.so", archive.extractfile(member).read())
                            libmpv_found = True
                        elif len(name.parts) == 3 and name.parts[1] == "licenses":
                            apk.writestr(f"assets/licenses/libmpv/{name.name}", archive.extractfile(member).read())
                    if not libmpv_found:
                        raise ValueError("The pinned ARM64 archive does not contain libmpv.so")
                apk.writestr("assets/licenses/libmpv/source.txt", MPV_RELEASE + "\n")
        aligned = work / "aligned.apk"
        run(sdk_tool("zipalign"), "-f", "4", unsigned, aligned)
        keystore = CACHE / "android-tv-debug.keystore"
        if not keystore.exists():
            run(java / "bin" / ("keytool.exe" if windows else "keytool"), "-genkeypair",
                "-keystore", keystore, "-storepass", "android", "-keypass", "android",
                "-alias", "androiddebugkey", "-keyalg", "RSA", "-keysize", "2048",
                "-validity", "10000", "-dname", "CN=Jetfin TV Debug")
        signed = work / "signed.apk"
        run(sdk_tool("apksigner", jvm=True), "sign", "--ks", keystore, "--ks-pass", "pass:android",
            "--out", signed, aligned)
        run(sdk_tool("apksigner", jvm=True), "verify", "--verbose", signed)
        signed.replace(apk_path)
    print(apk_path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", type=Path, default=os.environ.get("ANDROID_HOME"), required=not os.environ.get("ANDROID_HOME"))
    parser.add_argument("--java-home", type=Path, default=os.environ.get("JAVA_HOME"), required=not os.environ.get("JAVA_HOME"))
    parser.add_argument("--abi", choices=("arm64-v8a", "x86_64"), default="arm64-v8a")
    parser.add_argument("--profile", choices=("dev", "release"), default="release")
    args = parser.parse_args()
    CACHE.mkdir(parents=True, exist_ok=True)
    package(args.sdk.resolve(), args.java_home.resolve(), args.abi, args.profile)


if __name__ == "__main__":
    main()
