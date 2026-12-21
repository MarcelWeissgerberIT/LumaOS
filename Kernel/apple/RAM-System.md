# LumaOS 0.9.9 · J713

[Deutsch](#deutsch) · [English](#english) · [Hardwaretests](Hardwaretests-0.9.9.md) · [Build](#build)

## Deutsch

**Das eigenständige Startabbild erreicht die LumaOS-Startansicht in QEMU ohne Eingabe.** Die virtuelle Maschine startet mit dem ersten Befehl eines eigenen Rust-Test-ROMs und benötigt im Gast weder macOS noch Linux. Das Air selbst kann 0.9.9 noch nicht als Startvolume auswählen. Die echte Firmwarefreigabe und der Gerätetest fehlen.

![Deutsche Startansicht nach einem simulierten Einschalten](PowerOn-QEMU.png)

### Das veröffentlichte Abbild testen

Lade [LumaOS-0.9.9-Air.zip](https://github.com/MarcelWeissgerberIT/LumaOS/releases/download/v0.9.9/LumaOS-0.9.9-Air.zip) und entpacke es in Downloads. Für die virtuelle Prüfung brauchst du Python ab 3.9 und [QEMU](https://www.qemu.org/download/#macos) mit `qemu-system-aarch64` und TCG. Die mitgelieferten Abbilder sind bereits gebaut. Der Test benötigt keine Administratorrechte, keine Tastatureingabe im Gast und keinen USB-Stick.

```sh
cd "$HOME/Downloads/LumaOS-0.9.9-Air/Kernel"
python3 -Bu apple/test_reset.py
open build/apple/PowerOn.png build/apple/BOOT.MD
```

Der Test läuft ohne Fenster und beendet QEMU nach der Prüfung. Die Abbildung oben zeigt den deutschen Build. Das ZIP enthält den englischen Build. Mit `LUMA_LANG=de` vor dem Bauen und Prüfen erhältst du die deutsche Version. Die [lokale Startvolumeprüfung](Hardwaretests-0.9.9.md#deutsch) läuft separat auf dem Air.

### Vom Einschalten bis zur Startansicht

1. **Nur im Test** startet QEMU an Adresse 0 im [Rust-ROM](reset/rom.rs). Im virtuellen Flash liegt ab Offset 0x8000 eine unveränderte Kopie von `LumaSystem.macho`. Das ROM prüft den ARM64-Header, die vier Segmente, Rechte, Längen und den Einstieg aus `LC_UNIXTHREAD`. Es kopiert das Abbild in den virtuellen RAM und erzeugt einen synthetischen J713-Gerätebaum sowie `boot_args` der Revision 3. Der Host setzt weder den Programmzähler noch Register des Prozessors. Die 16 GiB sind eine Profilangabe. QEMU stellt nur die benötigten Speicherfenster bereit.
2. **Ab dem Mach-O-Einstieg** erwartet der [Apple-Kernel](main.rs) den physischen Zeiger auf die Startdaten in `x0`. Bei einem physischen Start müsste die Apple-Firmware diese Übergabe übernehmen. Der Kernel gleicht die gemeldeten Segmente und eine vorhandene VRAM-Reservierung mit den benötigten Speicherbereichen ab. Das [RAM-System](system.rs) erfordert eine vollständige eigene Zuordnung von `Kernel-DATA`.
3. LumaOS erzeugt ein [32-MiB-LumaFS](ramdisk.rs) im geladenen Abbild. Es speichert `INIT.BIN`, `HOME.BIN` und die Begrüßung aus dem Sprachpaket in `SYSTEM.MD`. Der Lader öffnet die Programme erneut und kopiert jedes in eine eigene 16-KiB-Seite. Prüfsummen erkennen versehentliche Beschädigungen. Die Vertrauensentscheidung für das gesamte Abbild liegt bei der Startumgebung.
4. [INIT.BIN](init.rs) fordert die Begrüßung und den Startbericht `BOOT.MD` an. Über die Systemaufrufe 10 und 11 fordert es die Zeit- und Anzeigedienste und den Start von [HOME.BIN](home.rs) an. HOME läuft im eigenen EL0-Adressraum, meldet RAM und Laufwerkskapazität zurück und reicht die laufende Zeitanzeige mit einer Bildnummer an den Kernel. Der Kernel prüft den Prozess, die Systemaufrufe, die Rücksprungadresse und jede Bildnummer. Erst dann verschwindet die Fortschrittsanzeige.

Das RAM-Laufwerk ist flüchtig. Die [Mac-App mit Desktop und Konten](../Accounts.md#deutsch) nutzt ein anderes Hardwareziel. Das Startabbild liest keine SSD, öffnet kein Benutzerkonto und umgeht keine Anmeldung. Es enthält keine Apple-Startsoftware, keinen Installer und kein Test-ROM. Die Dateien `init.bin` und `home.bin` im Paket sind Vergleichskopien für den Test.

## English

The standalone J713 ARM64 Mach-O automatically launches the first foreground application in QEMU. It has no host OS inside the VM. **Physical power-on, firmware acceptance, boot selection and hardware input on the M4 Air remain unverified.** Keep macOS and recovery intact. See [on-device checks](Hardwaretests-0.9.9.md#english).

The commands above run the prebuilt English image using Python 3.9+ and QEMU AArch64 TCG on the host. The [test](test_reset.py) places a separate Rust reset fixture and the unchanged Mach-O in virtual flash. QEMU starts at reset without a kernel loader, injected PC, keyboard, disk or network. The ROM parses the Mach-O, creates a synthetic Apple device tree and hands over at the relocated entry point. The physical board would need to perform its own authenticated firmware handoff. The fixture never ships inside the Mach-O.

The boot CPU verifies its memory reservations, builds a 32 MiB exFAT-based LumaFS in RAM, reopens two embedded Rust programs and protects their code and stacks separately. INIT reads the welcome heading, requests the Markdown log and starts HOME. The kernel checks each EL0 presentation request against the live clock and sequence number. The displayed clock is uptime. This is a volatile welcome screen with no SSD access. The [interactive desktop and account login](../Accounts.md#english) run on a different board.

## Build

Run from `Kernel/` with the [kernel toolchain](../README.md), a host Rust compiler with its standard library, Python 3.9+ and QEMU. Set `HOST_RUSTC` if the host compiler differs from `RUSTC`. The Rust guest links no third-party libraries. Clang assembles the existing ARM64 entry code. Python creates language and logo data and drives the test harness.

```sh
sh apple/build.sh
python3 -Bu apple/test_firmware.py
sh apple/build.sh --system
build/apple/LumaPack --inspect build/apple/LumaSystem.macho
sh apple/reset/build.sh
python3 -Bu apple/test_reset.py
python3 -Bu apple/test_firmware.py --system
python3 -Bu apple/test_system.py
```

The [Rust packer](pack.rs) checks the relocations and writes the Mach-O. Inspection only checks the format. The [reset ROM](reset/rom.rs) is a QEMU fixture only. Never write it to hardware. The separate [handoff tests](test_system.py) inspect the contents of LumaFS, compare RGB30 and RGB32 output, check EL0 execution and simulate prepared keyboard input. [Reservation tests](test_firmware.py) check segment placement, VRAM and revision-specific DRAM fields.

References include the [Mach-O boot protocol](https://asahilinux.org/docs/fw/macho-boot-protocol/), [Apple ARM64 boot header](https://github.com/apple-oss-distributions/xnu/blob/main/pexpert/pexpert/arm64/boot.h), [revision layouts](https://github.com/AsahiLinux/m1n1/blob/main/src/xnuboot.h) and the [J713 VRAM node](https://github.com/aurora-silicon/adt-collection/blob/main/live/27.2/t8132-j713.txt#L1045-L1049).
