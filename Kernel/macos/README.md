# LumaOS.app

## Deutsch

**[Zunder](../Browser.md)** · Der Finder-Start entspricht `--zunder`. Der Gast kann erst nach **F9 → Internet aktivieren** auf das Netz zugreifen. Gib eine Domain wie `example.org` ein und drücke **Enter**. **Internet trennen** verwirft alle offenen Abrufe. Mit `--offline` entfällt der Gastadapter, mit `--network` ist er sofort aktiv. Der Mac nutzt für Updates und GitHub eigene Freigaben. Der signierte Starter vergleicht die [Stammzertifikate](../net/Roots.md) mit seiner eingebetteten Kopie. Nur die vollständige App liefert dem Gast diese Daten.

Für die [GitHub-Befehle von Luma Code](../Code.md#github) die vollständige App 0.10.5 installieren. Die optionale Übertragung benötigt Git auf dem Mac und für Schreibzugriffe einen passenden GitHub-Zugang im Schlüsselbund.

**Vollbild ab 0.10.0** · Beim Start liest der Rust-Starter die Maße des aktuellen Bildschirms über NSScreen und zieht die geschützten Ränder ab. LumaOS zentriert die 1360 × 768 große Arbeitsfläche, erweitert den Hintergrund und rechnet Mauspositionen um. QEMU benötigt Cocoa und `zoom-to-fit`. Nach Wechsel oder Drehen eines Monitors die Sitzung neu starten. Die zusätzlichen Flächen sind Hintergrund. Sie bieten keinen Platz für weitere Fenster. Im Quellstand unterstützt `LUMA_VIEWPORT=2560x1600 python3 -B desktop.py` eine feste Vorgabe. Mit `--windowed` öffnet sich ein Fenster.

**[Updates](../update/README.md#deutsch)** · Beim Wechsel von 0.9.9 beende die VM, sichere den gesamten LumaOS-Ordner in Application Support und ersetze die App einmal vollständig. Spätere kompatible Gastkernel lassen sich in System → Updates vormerken. [Luma Code](../Code.md#deutsch) öffnet sich mit Strg+E.

Falls sich diese Anleitung beim Start öffnet, prüfe zuerst die Voraussetzungen.

1. Installiere Python ab Version 3.9 und QEMU mit dem ARM64-Systememulator und grafischer Ausgabe. Mit Homebrew geht das mit `brew install python qemu`.
2. Der Finder-Starter sucht `qemu-system-aarch64` und `python3` in `/opt/homebrew/bin` und `/usr/local/bin`. Für Python prüft er zusätzlich `/usr/bin/python3`.
3. Beende eine eventuell noch laufende LumaOS-Sitzung und öffne die vollständige **LumaOS.app** erneut. Falls der Start weiterhin scheitert, führe die unten gezeigte Prüfung aus.

Die App startet den LumaOS-Desktop als virtuelle Maschine im Vollbild. Beim ersten Start legst du einen Benutzernamen und ein Passwort mit mindestens 15 Zeichen an. Bewahre es auf. Es lässt sich nicht zurücksetzen. Mit **Strg+Umschalt+L** sperrst du die Sitzung. Die App ist lokal signiert und hat keine Apple-Notarisierung. Gib das Passwort ausschließlich im LumaOS-Fenster ein. Das Laufwerk liegt unter `~/Library/Application Support/LumaOS/` und bleibt beim Ersetzen der App erhalten. Sichere dieses Verzeichnis bei ausgeschalteter VM. Die App verändert weder das Startvolume noch die Startsicherheit.

## English

**[Zunder](../Browser.md)** · Finder starts in `--zunder` mode. Press **F9 → Enable internet**, type `example.org` and press **Enter**. Disconnecting cancels all pending requests. Use `--offline` to omit the guest adapter or `--network` to activate it on boot. Host updates and GitHub transfers are independent. The signed launcher checks the [CA table](../net/Roots.md) against its embedded copy. Install the entire app to supply those data to the guest.

Install the complete 0.10.5 app for [GitHub transfer](../Code.md#github-transfer). This optional feature requires macOS Git and, for pushes, a matching GitHub credential in Keychain.

**Full screen in 0.10.0** · The Rust launcher reads [NSScreen](https://developer.apple.com/documentation/appkit/nsscreen/frame) and subtracts the [safe area insets](https://developer.apple.com/documentation/appkit/nsscreen/safeareainsets) at launch. The guest centers the 1360 × 768 workspace, extends the wallpaper and maps tablet coordinates. Extra wallpaper is outside the draggable area. Relaunch after changing displays. Use QEMU with Cocoa and `zoom-to-fit`. In a checkout, use `LUMA_VIEWPORT=2560x1600 python3 -B desktop.py` to override detection or `--windowed` for a window. An optional Rust helper detects the Mac screen when built with host std. On Linux a source launch can use an existing `/usr/bin/xrandr` or the explicit hint.

**[Updates](../update/README.md#english)** · Close the VM, back up the LumaOS directory in Application Support and replace the entire app once when upgrading from 0.9.9. Future compatible guest kernels can be staged in System → Updates. Open [Luma Code](../Code.md#english) with Ctrl+E.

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
