#!/usr/bin/env python3
"""Stage the offline document readers for a release or a local development build."""

import argparse
import hashlib
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tarfile
import tempfile
import urllib.request

PDFIUM_RELEASE = "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/7881"
PDFIUM_ARCHIVES = {
    "mac-arm64": "52e94ca5aa8847934330daf3f8150c190682c5ca93831468794f8b90d4392e40",
    "mac-x64": "6dedf83990e0e3d6b7c93c9e7589c5a126b0ae14b7464d76120cff7a26afb18b",
    "win-x64": "73cc0de638ac2095e7445bf56a38200a5b7c7ca0e9f4ba144598f2457377ac08",
}
TESSDATA_RELEASE = "https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/4.1.0"
TESSDATA_FILES = {
    "vie.traineddata": "79df64caf7bcfb2a27df5042ecb6121e196eada34da774956995747636d5bfa1",
    "osd.traineddata": "9cf5d576fcc47564f11265841e5ca839001e7e6f38ff7f7aacf46d15a96b00ff",
    "LICENSE": "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30",
}


def download(url, destination, digest):
    for attempt in range(3):
        try:
            with urllib.request.urlopen(url, timeout=40) as response, destination.open("wb") as file:
                shutil.copyfileobj(response, file)
            break
        except OSError:
            if attempt == 2:
                raise
    with destination.open("rb") as file:
        actual = hashlib.file_digest(file, "sha256").hexdigest() if hasattr(hashlib, "file_digest") else hashlib.sha256(file.read()).hexdigest()
    if actual != digest:
        raise SystemExit(f"Checksum mismatch: {url}")


def stage_pdfium(output, target, temporary):
    archive_name = f"pdfium-{target}.tgz"
    archive = temporary / archive_name
    download(f"{PDFIUM_RELEASE}/{archive_name}", archive, PDFIUM_ARCHIVES[target])
    library_name = "pdfium.dll" if target.startswith("win") else "libpdfium.dylib"
    license_dir = output / "licenses" / "pdfium"
    license_dir.mkdir(parents=True, exist_ok=True)
    with tarfile.open(archive, "r:gz") as bundle:
        library_found = False
        for member in bundle.getmembers():
            name = member.name.removeprefix("./")
            parts = name.split("/")
            if not member.isfile():
                continue
            if name in (f"lib/{library_name}", f"bin/{library_name}"):
                target_path = output / library_name
                library_found = True
            elif name == "LICENSE" or len(parts) == 2 and parts[0] == "licenses" and parts[1] not in ("", ".", ".."):
                target_path = license_dir / parts[-1]
            else:
                continue
            with bundle.extractfile(member) as source, target_path.open("wb") as destination:
                shutil.copyfileobj(source, destination)
        if not library_found:
            raise SystemExit(f"{library_name} is missing from {archive_name}")


def mac_libraries(executable, output):
    copied = {}
    included_formulas = set()

    def stage(source, aliases=()):
        source = source.resolve()
        if source.name in copied:
            if copied[source.name] != source:
                raise SystemExit(f"Duplicate library name: {source}")
            return output / source.name
        destination = output / source.name
        shutil.copyfile(source, destination)
        destination.chmod(0o755)
        copied[source.name] = source
        if source.suffix == ".dylib":
            subprocess.run(["install_name_tool", "-id", f"@loader_path/{source.name}", destination], check=True)
        for line in subprocess.check_output(["otool", "-L", source], text=True).splitlines()[1:]:
            dependency = re.split(r"\s+\(compatibility version", line.strip(), maxsplit=1)[0]
            if dependency.startswith(("/usr/lib/", "/System/Library/")):
                continue
            if dependency in aliases or Path(dependency).resolve() == source:
                continue
            if dependency.startswith("@loader_path/"):
                path = source.parent / dependency.removeprefix("@loader_path/")
            elif dependency.startswith("@rpath/"):
                path = source.parent / dependency.removeprefix("@rpath/")
            elif dependency.startswith("/"):
                path = Path(dependency)
            else:
                raise SystemExit(f"Cannot locate dependency {dependency} of {source}")
            bundled = stage(path, (dependency,))
            subprocess.run(["install_name_tool", "-change", dependency, f"@loader_path/{bundled.name}", destination], check=True)

        for parent in source.parents:
            if parent.parent.parent.name != "Cellar" or parent in included_formulas:
                continue
            included_formulas.add(parent)
            licenses = output / "licenses" / parent.parent.name
            for notice in parent.iterdir():
                if notice.is_file() and notice.name.upper().startswith(("LICENSE", "COPYING", "COPYRIGHT", "NOTICE")):
                    licenses.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(notice, licenses / notice.name)
        subprocess.run(["codesign", "--force", "--sign", "-", destination], check=True)
        return destination

    return stage(executable)


def stage_tesseract(output, target):
    if target.startswith("mac"):
        executable = shutil.which("tesseract")
        if not executable:
            raise SystemExit("Install the Homebrew tesseract formula on the build machine.")
        executable = mac_libraries(Path(executable), output)
        if executable.name != "tesseract":
            executable.rename(output / "tesseract")
        subprocess.run(["codesign", "--force", "--sign", "-", output / "libpdfium.dylib"], check=True)
        return output / "tesseract"

    installed = os.environ.get("VCPKG_OCR_ROOT")
    if not installed:
        raise SystemExit("Set VCPKG_OCR_ROOT to the vcpkg installed directory containing x64-windows-static.")
    triplet = Path(installed) / "x64-windows-static"
    executable = output / "tesseract.exe"
    shutil.copyfile(triplet / "tools" / "tesseract" / executable.name, executable)
    for notice in (triplet / "share").glob("*/copyright"):
        destination = output / "licenses" / notice.parent.name
        destination.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(notice, destination / notice.name)
    return executable


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    system = platform.system()
    machine = platform.machine().lower()
    if system == "Darwin" and machine in ("arm64", "x86_64"):
        target = "mac-arm64" if machine == "arm64" else "mac-x64"
    elif system == "Windows" and machine in ("amd64", "x86_64"):
        target = "win-x64"
    else:
        raise SystemExit(f"Unsupported release platform: {system} {machine}")
    with tempfile.TemporaryDirectory() as directory:
        temporary = Path(directory)
        output = temporary / "ocr"
        tessdata = output / "tessdata"
        tessdata.mkdir(parents=True)
        stage_pdfium(output, target, temporary)
        for name, digest in TESSDATA_FILES.items():
            download(f"{TESSDATA_RELEASE}/{name}", tessdata / name, digest)
        executable = stage_tesseract(output, target)
        langs = subprocess.check_output([executable, "--tessdata-dir", tessdata, "--list-langs"], text=True)
        if "vie" not in langs.splitlines():
            raise SystemExit("The packaged Tesseract cannot read Vietnamese language data.")
        shutil.copytree(output, args.output, dirs_exist_ok=True)


if __name__ == "__main__":
    main()
