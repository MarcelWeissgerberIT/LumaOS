# LumaOS 0.8 auf Apple Silicon

## Stand des Ports

Ein eigener ARM64-Kernel für das Apple-Startprotokoll prüft die Übergabe, aktiviert seine Speicherverwaltung, testet einen LumaOS-Nachrichtenkanal und zeichnet einen Statusbildschirm. Danach wartet der Startkern mit maskierten Interrupts. Der Test läuft in QEMU mit synthetischen Firmwaredaten. **Der Start auf einem physischen M5 Max ist unbestätigt. Das Abbild ist kein freigegebenes Installationsmedium.**

Ziel ist ein [MacBook Pro mit der Modellkennung Mac17,10](https://support.apple.com/en-us/108052). Die am Entwicklungsgerät lesbaren Gerätefelder nennen `K116c`, `t6050` und einen DRAM-Bereich ab `0x10000000000`. Dieses Profil bestimmt die Prüfung des Gerätebaums. Der Test enthält keine Kopie eines realen Boot-Datensatzes. Die [Asahi-Matrix für M5](https://asahilinux.org/docs/platform/feature-support/m5/) führt T6050 getrennt vom M5-Grundmodell. Für das MacBook Pro mit M5 Pro/Max sind dort bei der Prüfung der Installer mit „no“ und zahlreiche Gerätefunktionen mit „TBA“ verzeichnet.

![Statusbild des simulierten EL2-Starts ohne Apple-CPU. Das Funkgerät bleibt offline.](Start-QEMU.png)

## Lokal nachprüfen

Im Verzeichnis `Kernel/apple` mit der [Werkzeugkette des Kernels](../README.md) ausführen. QEMU benötigt das CPU-Profil `max`, TCG und Unterstützung für das virtuelle ARM-Board mit Speichermodulen. Geprüft wurde mit QEMU 11.2.0.

```sh
sh build.sh
python3 -B test.py
python3 -B wlan/check.py
```

Der [Build](build.sh) schreibt nach `Kernel/build/apple`. `LumaOS.macho` ist das eigenständige Abbild. `apple.elf` dient der Linkprüfung. `Start.png` entsteht aus den unveränderten RGB-Werten des im Gast beschriebenen 32-Bit-Bildspeichers. Die Tests laufen ohne Netzwerkkarte, Laufwerke, fremde Firmware oder Änderungen der Startkonfiguration des Hosts.

## Was zur Laufzeit geschieht

1. Der [Packer](pack.py) prüft die Verweise im ELF und erstellt ein ARM64-Mach-O mit 16-KiB-Segmentgrenzen und `LC_UNIXTHREAD`. Die Zieladresse ergibt sich aus dem PC im Threadzustand und der Verschiebung des Abbilds. Der [Assembler-Einstieg](entry.S) benötigt weder Laufzeitbibliothek noch dynamische Relokationen. Er erwartet die MMU ausgeschaltet, EL1 oder EL2 und den physischen Zeiger auf `boot_args` in `x0`. Eigene Ausnahmevektoren protokollieren einen unerwarteten Abbruch im privaten Statusbereich.
2. [Der frühe Kernel](main.rs) liest nur den 108-Byte-Präfix von `boot_args`. Unterstützt sind Revision 1 bis 3 und Version 1 oder 2. Die Wertegrenzen für RAM, Abbild und Baum werden vor dem jeweiligen Zugriff geprüft. Den ADT-Zeiger berechnet der Kernel als `physBase + (deviceTreeP − virtBase)`. Die Lesbarkeit der ursprünglichen Übergabe und die Richtigkeit der Firmwareangaben sind notwendige Voraussetzungen.
3. Der [ADT-Leser](adt.rs) prüft den vollständigen Apple Device Tree mit höchstens 16 MiB, 65.536 Knoten, 4.096 Eigenschaften pro Knoten und Tiefe 40. Er prüft Schlüssel, Längen, Kindzahlen und das Zielprofil. Erst danach folgt der [WLAN-Abgleich](wlan/README.md) mit einem eindeutigen Mapper-Verweis. Das Funkgerät bleibt offline. Der Kernel kontrolliert außerdem die Zuordnungen für `DeviceTree` sowie `BootArgs` im Knoten `/chosen/memory-map` vor dem Speichertest.
4. Eine reservierte 16-KiB-Seite innerhalb des Abbilds wird mit adressabhängigen Werten beschrieben, vollständig gelesen, gelöscht und nochmals kontrolliert. Der Test beschränkt sich auf diese Seite. Die [MMU](mmu.rs) bildet anschließend nur das eigene Abbild und den geprüften Bildschirmbereich ab. Sie benötigt 16-KiB-Seiten und mindestens 42 physische Adressbits. Code ist lesbar und ausführbar, Konstanten sind nur lesbar, Daten und der 128-KiB-Stack sind beschreibbar und nicht ausführbar. Eine unzugeordnete Seite trennt den Stack vom übrigen Speicher. Der Prozessor prüft Übersetzungen und Schreibrechte über `AT` und `PAR_EL1`.
5. Derselbe [IPC-Code](../ipc.rs) wie im Vierkern-Kernel prüft fehlende Rechte, eine volle Warteschlange und widerrufene Endpunkte. Danach laufen 1.024 Nachrichten in Reihenfolge über den Kanal. Beide Endpunkte werden hier auf dem Bootkern ausgeführt. Auch [Speicherzugriffe](../phys.rs), [Rust-Sprachdefinitionen](../lang.rs), [Schrift](../font.rs) und [Marke](../mark.rs) stammen aus dem gemeinsamen Kern.
6. [Die Anzeige](screen.rs) schreibt eine Statusfläche in den von der Firmware übergebenen Framebuffer mit 30 oder 32 Farbbits in einem 32-Bit-Wort. Sie berücksichtigt die Zeilenlänge und begrenzt Schreibzugriffe auf den sichtbaren Bereich. Für dieses Profil muss der Bildspeicher hinter dem nutzbaren RAM, innerhalb der gemeldeten DRAM-Grenzen und auf einer 16-KiB-Grenze liegen.

## Nachweise und Grenzen

[Das Prüfprogramm](test.py) liest die Segmentadressen und den Einstieg aus dem erzeugten Mach-O. Das Abbild selbst bleibt unverändert. Ein kurzer ARM64-Testcode setzt das Argumentregister und springt in den Kernel. Über den QEMU-Monitor prüft der Test Status, IPC-Protokoll, freigegebenen Kanal, unveränderte Eingabebereiche und alle 1.597.440 Bytes des Bildspeichers einschließlich Zeilenfüllung gegen eine getrennte Referenzrechnung.

| Physische Ladeadresse | Eintritt | Anzeige | Ergebnis |
| --- | --- | --- | --- |
| `0x40400000` | EL1 | 30 Bit | MMU, Schutzseite, IPC und Bildinhalt bestätigt |
| `0x41ffc000` | EL2 | 30 Bit | Überquerung einer 32-MiB-Tabellengrenze bestätigt |
| `0x10000800000` | EL2 | 32 Bit | Hohe RAM- und Bildschirmadressen bestätigt |

Beim dritten Lauf beschreibt der Testbaum ein 128-GiB-Fenster ab 1 TiB. QEMU hinterlegt nur zwei 128-MiB-Bereiche an dessen Rändern zusätzlich zum Basis-RAM des virtuellen Boards. Vier Nullbytes im virtuellen Flash ermöglichen QEMUs Speichermodulkonfiguration und werden nie ausgeführt. Dieser Lauf prüft die Adressbreite. Er belegt keinen vollständigen Test von 128 GiB RAM.

25 fehlerhafte Übergaben sowie die zwei für dieses Speicherprofil ungeeigneten virtuellen CPUs Cortex-A53 und Cortex-A72 wurden ohne Bildschirmschreibzugriff abgewiesen. Zwei mehrdeutige WLAN-Zuordnungen wurden gesondert erkannt. Der WLAN-Test prüft weitere 19 Fälle. Die zusätzliche Anzeige „Test ohne Apple-CPU“ bestimmt der Gast aus der Herstellerkennung in `MIDR_EL1`.

Der Apple-Pfad umfasst noch keine bestätigte iBoot-Annahme, Apple-spezifische CPU-Initialisierung, Interruptsteuerung über AIC, Mehrkernaktivierung, Benutzerprozesse, Tastatur, Grafiktreiber, Laufwerke oder Funkdatenübertragung. Der vollständige [virtuelle Kernel](../README.md) bleibt ein eigenes Ziel. Die Existenz des Mach-O und die QEMU-Prüfungen belegen keine Freigabe für eine Änderung der Startpolitik oder einen Neustart dieses Macs.

## Schnittstellenquellen

Das [Apple-Headerformat für ARM64](https://github.com/apple-oss-distributions/xnu/blob/main/pexpert/pexpert/arm64/boot.h) beschreibt die Felder für Video und Speicher. [Apple Device Tree](https://github.com/apple-oss-distributions/xnu/blob/main/pexpert/pexpert/device_tree.h) und die [Asahi-Beschreibung der Eigenschaften](https://github.com/AsahiLinux/m1n1/blob/main/proxyclient/m1n1/adt.py) dokumentieren Knotenaufbau und Längenfeld. Für den Bildeinstieg wurden [Apples Mach-O-Definitionen](https://github.com/apple-oss-distributions/xnu/blob/main/EXTERNAL_HEADERS/mach-o/loader.h), das [Startprotokoll von Asahi](https://asahilinux.org/docs/fw/macho-boot-protocol/) und die [Beschreibung des Linklayouts](https://github.com/AsahiLinux/m1n1/blob/main/m1n1.ld) herangezogen. Die Seitentabellen folgen dem [ARM64-Übersetzungsmodell](https://support.arm.com/documentation/101811/0104/Translation-granule). Die Implementierung ist eigenständig. Kein Fremdprojekt wird eingebunden.
