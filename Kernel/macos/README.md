# LumaOS.app

## Deutsch

**Vollbild ab 0.9.9** · Der Starter aktiviert im Cocoa-Fenster sowohl den Vollbildmodus als auch die automatische Skalierung. Verwende eine aktuelle QEMU-Version mit Cocoa und `zoom-to-fit`. Wenn die App schon läuft, sichere deine Arbeit, beende sie und ersetze die bisherige App. Das verschlüsselte Laufwerk bleibt erhalten. Bei einem abweichenden Seitenverhältnis können sich die Proportionen leicht verändern. In einem Quellstand startet `python3 -B desktop.py --windowed` in einem skalierbaren Fenster.

Falls sich diese Anleitung beim Start öffnet, prüfe zuerst die Voraussetzungen.

1. Installiere Python ab Version 3.9 und QEMU mit dem ARM64-Systememulator und grafischer Ausgabe. Mit Homebrew geht das mit `brew install python qemu`.
2. Der Finder-Starter sucht `qemu-system-aarch64` und `python3` in `/opt/homebrew/bin` und `/usr/local/bin`. Für Python prüft er zusätzlich `/usr/bin/python3`.
3. Beende eine eventuell noch laufende LumaOS-Sitzung und öffne die vollständige **LumaOS.app** erneut. Falls der Start weiterhin scheitert, führe die unten gezeigte Prüfung aus.

Die App startet den LumaOS-Desktop als virtuelle Maschine im Vollbild. Beim ersten Start legst du einen Benutzernamen und ein Passwort mit mindestens 15 Zeichen an. Bewahre es auf. Es lässt sich nicht zurücksetzen. Mit **Strg+Umschalt+L** sperrst du die Sitzung. Die App ist lokal signiert und hat keine Apple-Notarisierung. Gib das Passwort ausschließlich im LumaOS-Fenster ein. Das Laufwerk liegt unter `~/Library/Application Support/LumaOS/` und bleibt beim Ersetzen der App erhalten. Sichere dieses Verzeichnis bei ausgeschalteter VM. Die App verändert weder das Startvolume noch die Startsicherheit.

## English

Version 0.9.9 enables both full screen and guest scaling on the macOS Cocoa display. Use a current QEMU with Cocoa and `zoom-to-fit`. Quit the previous app before replacing it. The disk stays in Application Support. Different display aspect ratios can affect proportions. Use `python3 -B desktop.py --windowed` in a checkout for a resizable window.

If this guide opens at launch, check that Python 3.9 or later and QEMU with its ARM64 system emulator and graphical output are available. With Homebrew, run `brew install python qemu`. The app looks for `qemu-system-aarch64` and `python3` in `/opt/homebrew/bin` and `/usr/local/bin`, with `/usr/bin/python3` also supported. Quit any other LumaOS session before reopening the complete app.

Double-click **LumaOS.app** in Finder to start the virtual machine. Enter the password in the LumaOS guest window only. Back up `~/Library/Application Support/LumaOS/` while the VM is off. Replacing the app preserves this directory. The Mac keeps its existing boot volume and security settings.

## Build and check

Use the [kernel toolchain](../../README.md#run-it-locally) and a host Rust compiler with its macOS standard library. Run these commands from `Kernel/` in a Git checkout.

```sh
sh build.sh
sh macos/build.sh
build/macos/LumaOS.app/Contents/MacOS/LumaOS --check
```

The check verifies the host tools, required resources and desktop imports without opening a window, booting a guest or accessing a user disk. For development, set `HOST_RUSTC` to the host compiler. Set `QEMU` or `LUMA_PYTHON` to absolute executable paths for a command-line launch. Finder uses its own environment.

The build copies working-tree contents for paths listed by `git ls-files` plus `Kernel/build/kernel.elf`. It compiles the Finder icon from the existing LumaOS mark and decodes the three desktop images once into the signed resources. Run `python3 -B macos/test_bundle.py` for a headless integration check with a temporary home directory. It includes the source and licenses. No local VM volumes or downloaded model weights are bundled. The resulting app is ad hoc signed for local use. It has no Developer ID signature or Apple notarization.
