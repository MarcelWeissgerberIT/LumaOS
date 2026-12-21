#!/bin/sh
# Local Finder bundle. The freestanding ARM64 kernel has its own build.
set -eu
cd "$(dirname "$0")/../.."
out=Kernel/build/macos
if [ ! -f Kernel/build/kernel.elf ]; then
    echo "Build the kernel first with sh Kernel/build.sh" >&2
    exit 1
fi
if [ -L Kernel/build ] || [ -L "$out" ] || [ -L "$out/LumaOS.app" ]; then
    echo "Refusing a symbolic link in the bundle output path" >&2
    exit 1
fi
mkdir -p "$out"
stage=$(mktemp -d "$out/.stage.XXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/LumaOS.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources"
"/usr/bin/plutil" -lint Kernel/macos/Info.plist
cp -X Kernel/macos/Info.plist "$contents/Info.plist"
set --
if [ "${LUMA_SIGNED_BUILD:-0}" = 1 ]; then
    set -- --cfg signed_desktop
fi
"${HOST_RUSTC:-rustc}" "$@" --edition=2021 -Dwarnings -C opt-level=s -C panic=abort \
    -C link-arg=-Wl,-S --crate-name luma_desktop Kernel/macos/main.rs \
    -o "$contents/MacOS/LumaOS"

# Include current source contents, including local edits to tracked files.
# Never copy a directory recursively, macOS attributes or a user's disk.
"${LUMA_PYTHON:-python3}" -I -B - "$contents/Resources" <<'PY'
import os
from pathlib import Path
import shutil
import subprocess
import sys

root = Path.cwd()
resources = Path(sys.argv[1])
tracked = subprocess.check_output(['git', 'ls-files', '-z']).split(b'\0')
paths = [Path(os.fsdecode(item)) for item in tracked if item]
if Path('Kernel/macos/README.md') not in paths:
    raise SystemExit('Build in the LumaOS repository with Kernel/macos tracked by Git.')
for path in paths:
    if (path.parts[:2] in (('Kernel', 'data'), ('Kernel', 'build'))
            or '__pycache__' in path.parts or path.suffix.lower() in ('.img', '.gguf', '.raw', '.elf')):
        raise SystemExit(f'Unexpected data in the tracked resource list: {path}')
for path in [*paths, Path('Kernel/build/kernel.elf')]:
    if path.is_absolute() or '..' in path.parts or path.resolve(strict=True) != root / path or not path.is_file():
        raise SystemExit(f'Expected a regular file in the source tree: {path}')
    target = resources / path
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(path, target)
    target.chmod(0o755 if path.stat().st_mode & 0o100 else 0o644)

# Decode wallpapers once at packaging time, outside the user's login path.
sys.path.insert(0, str((resources / 'Kernel').resolve()))
from launch import render_graphics
frames = resources / 'Kernel/build/frames'
frames.mkdir()
render_graphics(frames)
PY

# Package the existing LumaOS mark as the Finder icon.
icons="$stage/LumaOS.iconset"
mkdir "$icons"
for size in 16 32 128 256 512; do
    for scale in 1 2; do
        suffix=""
        if [ "$scale" = 2 ]; then suffix="@2x"; fi
        /usr/bin/sips -s format png -Z "$((size * scale))" Desktop/LumaOS.svg \
            --out "$icons/icon_${size}x${size}${suffix}.png" >/dev/null
    done
done
/usr/bin/iconutil -c icns "$icons" -o "$contents/Resources/LumaOS.icns"

/usr/bin/codesign --force --sign - --timestamp=none "$app"
/usr/bin/codesign --verify --strict --all-architectures "$app"
"$contents/MacOS/LumaOS" --help
target="$out/LumaOS.app"
if [ -e "$target" ]; then
    if [ ! -f "$target/Contents/MacOS/LumaOS" ] || [ -e "$target/Contents/Resources/Kernel/data" ]; then
        echo "Unexpected bundle contents at $target. Preserving the existing files." >&2
        exit 1
    fi
    mv "$target" "$stage/previous.app"
fi
if ! mv "$app" "$target"; then
    if [ -d "$stage/previous.app" ]; then mv "$stage/previous.app" "$target"; fi
    exit 1
fi
echo "$target"
