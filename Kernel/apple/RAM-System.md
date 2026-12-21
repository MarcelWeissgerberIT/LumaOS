# LumaSystem · MacBook Air M4

[Deutsch](#deutsch) · [English](#english) · [Hardwaretests](Hardwaretests-0.9.8.md#deutsch)

## Deutsch

**Dieses experimentelle ARM64-Startabbild läuft in QEMU bis zum ersten Benutzerprogramm und zwei Systemdiensten. Auf dem MacBook Air ist es noch kein auswählbares Startsystem.** macOS, Startsicherheit und Wiederherstellung bleiben erhalten. Es gibt keinen Installer und keinen Zugriff auf die interne SSD.

![Simulierter Start mit aktivem LumaFS im RAM](System-QEMU.png)

### Auf dem Air ohne USB-Stick testen

Entpacke das [Testpaket](https://github.com/MarcelWeissgerberIT/LumaOS/releases/tag/v0.9.8-air.1) in „Downloads“. Du brauchst Python 3 und QEMU mit `qemu-system-aarch64` und TCG. Öffne das Terminal und führe diese Befehle aus.

```sh
cd "$HOME/Downloads/LumaOS-0.9.8-Air-RAM/Kernel"
python3 -Bu apple/test_system.py
open build/apple/System.png build/apple/BOOT.MD
```

Der Test startet und beendet mehrere virtuelle Maschinen. Er liest den Bildspeicher und die erzeugten Markdown-Dateien aus dem simulierten RAM. Nur die Testausgabe unter `build/apple/` bleibt erhalten. Das Bild zeigt eine Momentaufnahme. Für den interaktiven Desktop gibt es das [separate VM-Paket](https://github.com/MarcelWeissgerberIT/LumaOS/releases/tag/v0.9.8).

### Was beim Start passiert

1. Die Firmware muss das vollständige [Mach-O](pack.py) laden. Der Kernel prüft das Profil J713 und die vollständige Zuordnung von `Kernel-DATA` im Gerätebaum, bevor er das RAM-Laufwerk beschreibt. Der [Speicherabgleich](firmware.rs) nutzt bei fehlender Eigenschaft `dram-size` die physische Speichergröße aus einer vollständig abgedeckten Startstruktur der Revision 2 oder 3. Ein vorhandener ungültiger Wert bleibt ein Fehler.
2. Der Kernel erstellt ein [32-MiB-LumaFS](ramdisk.rs) mit dem [eigenen exFAT-Code](../exfat.rs). Das Laufwerk liegt im geladenen Abbild. Es erhält das eingebettete Rust-Programm `INIT.BIN` und die lokalisierte Überschrift in `SYSTEM.MD`.
3. Der [Lader](system.rs) öffnet die Datei erneut und kopiert sie auf eine eigene 16-KiB-Seite. Die CRC-32-Prüfung erkennt Übertragungsfehler. Für die Freigabe des gesamten Abbilds ist die Startumgebung zuständig. Das [erste Benutzerprogramm](init.rs) hat einen eigenen Adressraum, schreibgeschützten ausführbaren Code und einen privaten Stack. Direkte Zugriffe auf Laufwerk und Kernel sind gesperrt.
4. Über drei Systemaufrufe fordert das Programm die Überschrift, den Startbericht und die beiden Dienste an. Der Kernel liest die Überschrift, gibt die Länge zurück, schreibt `BOOT.MD` mit der erkannten Speicherausstattung und zeigt die Überschrift an. Die getrennten Dienste für Zeit und Anzeige laufen anschließend weiter.

### Grenzen und nächste Geräteprüfung

Das Abbild enthält den frühen Apple-Kernel mit einem kleinen Startsystem. Der Desktop-Kernel für das virtuelle ARM-Board bleibt separat. QEMU erzeugt die Firmwaredaten, die genaue Speicherreservierung und die Tastaturereignisse. Ob die Firmware des Air das Abbild annimmt und diese Reservierung übergibt, ist offen.

Für den ersten Kaltstart fehlen ein getrenntes, auf dem Air durch den Eigentümer freigegebenes Startsystem und die Prüfung am Gerät. Für die interne Tastatur fehlt zusätzlich der Start des MTP-Coprozessors. Der [Gerätetest unter macOS](check/README.md#deutsch) prüft sichtbare Hardwaremerkmale und kann die Startdaten der Firmware nicht vorwegnehmen. Die [Testliste](Hardwaretests-0.9.8.md#deutsch) bleibt offen. [Apple beschreibt das Startverfahren](https://support.apple.com/de-de/guide/security/secac71d5623/web).

## English

**The image boots into a small RAM-based system under QEMU. Physical boot on the 13-inch M4 Air remains unverified.** It does not register a startup disk, install software on the internal SSD or change the Mac's boot policy. Keep macOS and recovery available.

Download the [experiment](https://github.com/MarcelWeissgerberIT/LumaOS/releases/tag/v0.9.8-air.1) and extract it in Downloads. The commands above use Python 3 and QEMU with AArch64 TCG to run the prebuilt Mach-O. The tests close the virtual machines after capturing the frame and two Markdown files. The [interactive desktop VM](https://github.com/MarcelWeissgerberIT/LumaOS/releases/tag/v0.9.8) is a different target.

The self-contained image reserves 32 MiB inside its DATA segment. The J713 kernel verifies that reservation, formats a volatile LumaFS volume and creates INIT.BIN and SYSTEM.MD. The kernel reopens INIT.BIN, copies it to a dedicated page and starts it in a private EL0 address space. The Rust init requests the heading length, a boot report and the time and display services. EL1 writes BOOT.MD and displays the heading from the volume. The CRC protects against accidental corruption. Platform authorization remains separate.

The [tests](test_system.py) inspect the EL0 context, independently decode the three exFAT files, compare RGB30 and RGB32 output and simulate keyboard input. Six invalid memory maps and a damaged program must leave the volume and the display untouched. These checks cover a synthetic handoff only. The actual firmware memory map, physical cold boot, display and keyboard still need [on-device verification](Hardwaretests-0.9.8.md#english).

### Build from source

From `Kernel`, use the [kernel toolchain](../README.md) to build the diagnostic and RAM images separately.

```sh
sh apple/build.sh
python3 -Bu apple/test_firmware.py
sh apple/build.sh --system
python3 -Bu apple/test_system.py
```

The diagnostic build writes `build/apple/LumaOS.macho`. The RAM build writes `build/apple/LumaSystem.macho` and the reference `init.bin`. The Mach-O contains the program. Only the test harness reads the separate copy for comparison. Set `LUMA_LANG` to the same value for both the build and its test to select `en`, `de`, `zh`, `fr`, `it` or `fi`. English is the default.

The memory layout follows the [Mach-O boot protocol](https://asahilinux.org/docs/fw/macho-boot-protocol/), [Apple's ARM64 boot header](https://github.com/apple-oss-distributions/xnu/blob/main/pexpert/pexpert/arm64/boot.h) and [the documented revision layouts](https://github.com/AsahiLinux/m1n1/blob/main/src/xnuboot.h). The kernel links no external libraries.
