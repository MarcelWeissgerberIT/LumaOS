# LumaOS 0.9.9 auf Apple Silicon

[Offene Hardwaretests für das MacBook Air M4](Hardwaretests-0.9.9.md#deutsch) · [On-device test checklist](Hardwaretests-0.9.9.md#english)

**[Eigenständiges RAM-Startsystem](RAM-System.md#deutsch)** · Mit `sh apple/build.sh --system` entsteht zusätzlich `LumaSystem.macho`. Mit `sh apple/reset/build.sh` und `python3 -Bu apple/test_reset.py` prüfst du den automatischen Start von INIT und HOME ab dem QEMU-Reset. Die Startansicht ist von der Desktop-VM getrennt. Die folgenden Beschreibungen und Größenangaben beziehen sich auf das Diagnoseabbild `LumaOS.macho`.

## Den Test-Mac ohne USB-Stick prüfen

[LumaCheck](check/README.md#deutsch) läuft unter macOS direkt auf dem Zielgerät. `--brief` liefert die kurze Modellübersicht, `--luma-only` bewertet den eigenständigen Betrieb und die vorhandenen APFS-Rollen. Der [Startkern und der Prüfer](profile.rs) teilen die Kennungen und die Grenzwerte für den Arbeitsspeicher. Zusätzlich zu Modell, Zieltyp und Plattform müssen Chip-ID und Board-ID im Knoten `chosen` als zwei exakt vier Byte lange Werte vorliegen. Diese Bedingung gilt auch ohne WLAN-Knoten. Die Prüfung im Startkern erfolgt vor dem Zugriff auf den Bildspeicher.

## Stand des Ports

Ein eigener ARM64-Kernel für das Apple-Startprotokoll prüft die Übergabe, aktiviert seine Speicherverwaltung, testet einen LumaOS-Nachrichtenkanal und zeichnet einen Statusbildschirm. Zwei getrennte EL0-Dienste liefern fortlaufend die seit dem Start verstrichene Zeit. **Beide Startprofile sind ausschließlich in QEMU mit synthetischen Firmwaredaten geprüft. Ein physischer Start ist auf beiden Macs unbestätigt. LumaOS 0.9.9 enthält keinen Installer für Apple Silicon.**

### MacBook Air mit M4

Das neue Profil gilt für das [MacBook Air mit 13-Zoll-Display von 2025](https://support.apple.com/en-us/122209). [Apple](https://support.apple.com/en-us/102869) nennt die Modellkennung `Mac16,12`. Der [Gerätebaum von Asahi](https://github.com/AsahiLinux/linux/blob/asahi/arch/arm64/boot/dts/apple/t8132-j713.dts) ordnet diesem Modell den Zieltyp `J713` und die Plattform `t8132` zu. Die [Firmwaredaten](https://ipsw.me/Mac16,12/info/) führen die Chip-ID `0x8132` und die Board-ID `0x2c`. Das Feld `target-type` muss exakt `J713` enthalten. Die Firmwarebezeichnung `J713AP` und der Zieltyp [`J715` des 15-Zoll-Modells](https://github.com/AsahiLinux/linux/blob/asahi/arch/arm64/boot/dts/apple/t8132-j715.dts) scheiden aus.

Die [Initialisierung der Start-CPU](cpu.rs) prüft den [Prozessortyp des T8132](https://github.com/AsahiLinux/m1n1/blob/main/src/midr.h) und die [Kernzuordnung](https://github.com/torvalds/linux/blob/master/arch/arm64/boot/dts/apple/t8132.dtsi). Die sechs Effizienzkerne und die vier Leistungskerne haben unterschiedliche Kennungen. Das Programm startet ausschließlich den übergebenen Kern. Für QEMU TCG gibt es eine eigene Kennung. Keine dieser Prüfungen beweist die Echtheit des Geräts.

In EL1 prüft der Code Seitenformat, Adressbreite, Timerfrequenz, Byte-Reihenfolge und gesperrte Interrupts. Er setzt beide EL0-Threadzeiger zurück, deaktiviert die lokalen Timer-Ausgänge und aktiviert die [Stackausrichtungsprüfungen und WXN](https://developer.arm.com/documentation/ddi0601/2025-03/AArch64-Registers/SCTLR-EL1--System-Control-Register--EL1-) gegen ausführbare beschreibbare Seiten. Er liest die Einstellungen zurück und verlangt einen fortschreitenden Systemzähler. Die [privaten M4-Register konfiguriert die Firmware](https://asahilinux.org/2026/08/progress-report-7-2/). Der Startkern schreibt keine herstellerspezifischen Register. Ein inkompatibler Kern endet vor dem ersten Bild mit Fehlercode 10.

Das [erste Bild](air.rs) erscheint noch vor dem Einschalten der MMU. Zuvor prüft der Kernel die übergebenen Zeiger, das Geräteprofil, die Speichergrenzen, den Bildspeicher und die erforderlichen CPU-Funktionen. Vier Segmente zeigen nacheinander den ersten Bildaufbau mit physischen Adressen, die aktive MMU, den bestandenen IPC-Test und den ersten erfolgreichen Durchlauf beider EL0-Dienste. Anschließend läuft die Zeitanzeige weiter.

![Simulierter Start des MacBook Air in QEMU mit vier abgeschlossenen Schritten und laufender Zeitanzeige](Air-QEMU.png)

Die [Asahi-Übersicht für M4](https://asahilinux.org/docs/platform/feature-support/m4/) unterscheidet den beim Start verfügbaren Bildspeicher von der vollständigen Displayansteuerung. LumaOS nutzt ausschließlich den übergebenen Bildspeicher. Die tatsächliche Auflösung, Zeilenlänge und Farbtiefe beim Start auf dem Gerät sind noch offen.

### Interne Tastatur

Auf dem Ziel-Mac prüft `./LumaCheck --lang de --keyboard` nur die Identität und den Pfad im Gerätebaum. Der [Rust-Treiber](keyboard/README.md) hat zusätzliche Voraussetzungen. Er kann Pakete nur bei vorbereitetem MTP-Coprozessor, freigegebenem Empfangskanal und vollständiger Anmeldung auswerten. LumaOS hat noch keine eigene Kaltstartsequenz für MTP. Mit unveränderter Apple-Übergabe bleibt der Zugriff auf die Tastaturregister aus.

![Simulierter Empfang der Tastaturanmeldung in QEMU](Keyboard-QEMU.png)

Im Test schaltet **Enter** vom Gerätenamen zu Kernelinformationen. **Esc** kehrt zum Gerätenamen zurück. Die Anzeige nennt nur den aktuellen Zustand. Es gibt keinen Texteingabeverlauf.

### MacBook Pro mit M5 Max

Ziel ist ein [MacBook Pro mit der Modellkennung Mac17,10](https://support.apple.com/en-us/108052). Die am Entwicklungsgerät lesbaren Gerätefelder nennen `K116c`, `t6050` und einen DRAM-Bereich ab `0x10000000000`. Dieses Profil bestimmt die Prüfung des Gerätebaums. Der Test enthält keine Kopie eines realen Boot-Datensatzes. Die [Asahi-Matrix für M5](https://asahilinux.org/docs/platform/feature-support/m5/) führt T6050 getrennt vom M5-Grundmodell. Für die [K116c-Platine](https://github.com/aurora-silicon/linux/blob/integration/aurora/arch/arm64/boot/dts/apple/t6050-k116c.dts) liegt eine vorläufige Beschreibung auf Basis des Apple Device Tree vor. Die [Hardwareübersicht von Aurora](https://github.com/aurora-silicon/linux/discussions/142) unterscheidet den K116c von Gerätevarianten mit bereits gemeldeten Linux-Starts.

![Statusbild des simulierten EL2-Starts ohne Apple-CPU. Das Funkgerät bleibt offline.](Start-QEMU.png)

## Lokal nachprüfen

Im Verzeichnis `Kernel` mit der [Werkzeugkette des Kernels](../README.md) ausführen. QEMU benötigt das CPU-Profil `max`, TCG und Unterstützung für das virtuelle ARM-Board mit Speichermodulen. Geprüft wurde mit QEMU 11.2.0.

```sh
sh apple/build.sh
python3 -Bu apple/test.py
python3 -Bu apple/test_air.py
python3 -Bu apple/test_mtp_tree.py
python3 -Bu apple/test_mtp.py
python3 -Bu apple/wlan/check.py
```

Der [CPU-Vertrag](cpu/contract.rs) lässt sich zusätzlich mit einem stabilen Rust-Compiler testen.

```sh
rustc --edition=2021 -Dwarnings --test apple/cpu/contract.rs -o build/apple/test-cpu
build/apple/test-cpu
rustc --edition=2021 -Dwarnings --test apple/keyboard.rs -o build/apple/test-keys
build/apple/test-keys
```

Der Statusbildschirm verwendet beim Build eine der [sechs Sprachen](../locales/README.de.md). Englisch ist voreingestellt. Für vereinfachtes Chinesisch verwende `LUMA_LANG=zh sh apple/build.sh` und prüfe das Abbild mit `LUMA_LANG=zh python3 -Bu apple/test.py`.

Der [Build](build.sh) benötigt für LumaPack einen Rust-Compiler mit Host-Standardbibliothek (`HOST_RUSTC`). Er schreibt nach `Kernel/build/apple`. `LumaOS.macho` ist das eigenständige Abbild. `apple.elf` dient der Linkprüfung. Die Tests erzeugen `Air.png` und `Start.png` direkt aus den RGB-Werten des jeweiligen 32-Bit-Bildspeichers. Sie laufen ohne Netzwerkkarte, Laufwerke, fremde Firmware oder Änderungen der Startkonfiguration des Hosts.

## Was zur Laufzeit geschieht

1. Der [Packer](pack.rs) prüft die Verweise im ELF und erstellt ein ARM64-Mach-O mit 16-KiB-Segmentgrenzen und `LC_UNIXTHREAD`. Die Zieladresse ergibt sich aus dem PC im Threadzustand und der Verschiebung des Abbilds. Der [Assembler-Einstieg](entry.S) benötigt weder Laufzeitbibliothek noch dynamische Relokationen. Er erwartet die MMU ausgeschaltet, EL1 oder EL2 und den physischen Zeiger auf `boot_args` in `x0`. Bei einer Übergabe aus EL2 wechselt der Einstieg per `ERET` nach EL1. Separate Ausnahmevektoren halten unerwartete Abbrüche im privaten Statusbereich fest.
2. [Der frühe Kernel](main.rs) liest zuerst den 108-Byte-Präfix von `boot_args`. Fehlt `dram-size`, liest er bei Revision 2 oder 3 die physische Speichergröße nur aus einer vollständig abgedeckten Struktur. Unterstützt sind Revision 1 bis 3 und Version 1 oder 2. Die Wertegrenzen für RAM, Abbild und Baum werden vor dem jeweiligen Zugriff geprüft. Den ADT-Zeiger berechnet der Kernel als `physBase + (deviceTreeP − virtBase)`. Die Lesbarkeit der ursprünglichen Übergabe und die Richtigkeit der Firmwareangaben sind notwendige Voraussetzungen.
3. Der [ADT-Leser](adt.rs) prüft den vollständigen Apple Device Tree mit höchstens 16 MiB, 65.536 Knoten, 4.096 Eigenschaften pro Knoten und Tiefe 40. Er prüft Schlüssel, Längen, Kindzahlen und das Zielprofil. Nur beim K116c folgt der [WLAN-Abgleich](wlan/README.md) mit einem eindeutigen Mapper-Verweis. Beim J713 überspringt der Kernel die N1-Erkennung. Beide Profile bleiben offline. Der Kernel kontrolliert außerdem die Zuordnungen für `DeviceTree` sowie `BootArgs` im Knoten `/chosen/memory-map` vor dem Speichertest.
4. Eine reservierte 16-KiB-Seite innerhalb des Abbilds wird mit adressabhängigen Werten beschrieben, vollständig gelesen, gelöscht und nochmals kontrolliert. Der Test beschränkt sich auf diese Seite. Die [MMU](mmu.rs) bildet das eigene Abbild und den geprüften Bildschirmbereich ab. Nur bei vollständiger Übergabe des MTP-Kanals kommt eine privilegierte, ausschließlich lesbare Geräteseite hinzu. Sie benötigt 16-KiB-Seiten und mindestens 42 physische Adressbits. Code ist lesbar und ausführbar, Konstanten sind nur lesbar, Daten und der 128-KiB-Stack sind beschreibbar und nicht ausführbar. Eine unzugeordnete Seite trennt den Stack vom übrigen Speicher. Der Prozessor prüft Übersetzungen und Schreibrechte über `AT` und `PAR_EL1`.
5. Derselbe [IPC-Code](../ipc.rs) wie im Vierkern-Kernel prüft fehlende Rechte, eine volle Warteschlange und widerrufene Endpunkte. Danach laufen 1.024 Nachrichten in Reihenfolge über den Kanal. Beide Endpunkte werden hier auf dem Bootkern ausgeführt. Auch [Speicherzugriffe](../phys.rs), [Rust-Sprachdefinitionen](../lang.rs), [Schrift](../font.rs) und [Marke](../mark.rs) stammen aus dem gemeinsamen Kern.
6. [Die Anzeige](screen.rs) schreibt eine Statusfläche in den von der Firmware übergebenen Framebuffer mit 30 oder 32 Bit pro Pixel in einem 32-Bit-Wort. Sie berücksichtigt die Zeilenlänge und begrenzt Schreibzugriffe auf den sichtbaren Bereich. Für beide Profile muss der Bildspeicher hinter dem nutzbaren RAM, innerhalb der gemeldeten DRAM-Grenzen und auf einer 16-KiB-Grenze liegen.

## Laufende Dienste im Benutzermodus

Der [Dienstkern](service.rs) wechselt im Diagnoseabbild zwischen zwei festen Adressräumen. Beide verwenden denselben nur lesbaren EL0-Code und eine jeweils eigene beschreibbare, nicht ausführbare 16-KiB-Seite für Stack und Daten. Unterschiedliche Tabellenwurzeln und Adressraumkennungen trennen die Seiten trotz gleicher virtueller Adresse. Beim Wechsel sichert der [Assembler](entry.S) die 31 allgemeinen Register, Stackzeiger, Rücksprungadresse, Status und den lokalen Threadzeiger. Die Prozesse erhalten keinen FP- oder SIMD-Zugriff.

Der Zeitdienst berechnet aus dem von EL1 gelieferten Zählerstand und der Frequenz die abgelaufenen Sekunden. Nach `SVC #6` vermittelt der Kernel den Wert über einen eigenen IPC-Kanal an einen zweiten EL0-Prozess. Dieser formatiert acht Zeichen als `HH:MM:SS` und meldet das Ergebnis über `SVC #7` zurück. EL1 prüft die Aufrufstelle und die Rückgabewerte und aktualisiert im Bildspeicher nur das Zeitfeld. Die Stunden beginnen nach 100 Stunden wieder bei null.

Der Takt stammt vom [ARM-Systemzähler](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/Generic%20Timer.pdf). Auf dem K116c kann der Kern bei verfügbarer WFxT-Erweiterung mit `WFET` bis zum nächsten Termin warten. Sonst prüft er den Zähler mit `YIELD` aktiv. Das Air-Profil verwendet in dieser Schleife immer `YIELD` und verzichtet auf `WFI` und `WFET`. [Asahi dokumentiert für den M4](https://asahilinux.org/2026/08/progress-report-7-2/) einen möglichen Verlust des CPU-Zustands bei `WFI`. LumaOS kann diesen Zustand auf dem Air noch nicht wiederherstellen.

Die beiden fest eingebauten Dienste geben die CPU kooperativ zurück. Externe Programme und präemptive Zeitbegrenzung sind in diesem Port noch nicht eingerichtet. Die Hardware-Interrupts bleiben maskiert.

## Nachweise und Grenzen

Der [Air-Test](test_air.py) übergibt dem Kernel einen synthetischen J713-Gerätebaum mit 16 GiB gemeldetem DRAM. QEMU stellt nur die benötigten Speicherbereiche bereit. Der Kernel liest nach jedem der vier Anzeigeschritte das MMU-Bit in `SCTLR_EL1`. Das Prüfprogramm erwartet die Phasenfolge `01 82 83 84`, also erst physische Adressen und dann dreimal aktive Übersetzung.

Der Vergleich prüft alle 4.259.840 sichtbaren Pixel bei 2560 × 1664 in 30 und 32 Bit sowie die 128 ungenutzten Bytes jeder Zeile. Schutzbereiche von je 16 KiB vor und hinter dem Bild bleiben unverändert. Drei weitere Tests verwenden andere Geometrien und 24 GiB gemeldeten DRAM. Die 16 Gegenproben umfassen ungültige Ausrichtungen, vermischte Gerätekennungen, falsche Speicherbereiche, einen fehlerhaften Verweis auf den Gerätebaum und unzulässige Videodaten. In jedem Fehlerfall müssen Bildspeicher und WLAN-Übergabeblock unangetastet bleiben.

### Prüfungen des K116c

[Das Prüfprogramm](test.py) liest die Segmentadressen und den Einstieg aus dem erzeugten Mach-O. Das Abbild selbst bleibt unverändert. Ein kurzer ARM64-Testcode setzt das Argumentregister und springt in den Kernel. Über den QEMU-Monitor prüft der Test Status, IPC-Protokoll, freigegebenen Kanal, unveränderte Eingabebereiche und alle 1.597.440 Bytes des Bildspeichers einschließlich Zeilenfüllung gegen eine getrennte Referenzrechnung.

| Physische Ladeadresse | Eintritt | Anzeige | Ergebnis |
| --- | --- | --- | --- |
| `0x40400000` | EL1 | 30 Bit | MMU, Schutzseite, IPC und Bildinhalt bestätigt |
| `0x41ffc000` | EL2 | 30 Bit | Überquerung einer 32-MiB-Tabellengrenze bestätigt |
| `0x10000800000` | EL2 | 32 Bit | Hohe RAM- und Bildschirmadressen bestätigt |

Beim dritten Lauf beschreibt der Testbaum ein 128-GiB-Fenster ab 1 TiB. QEMU hinterlegt nur zwei 128-MiB-Bereiche an dessen Rändern zusätzlich zum Basis-RAM des virtuellen Boards. Vier Nullbytes im virtuellen Flash ermöglichen QEMUs Speichermodulkonfiguration und werden nie ausgeführt. Dieser Lauf prüft die Adressbreite. Er belegt keinen vollständigen Test von 128 GiB RAM.

Beim Start werden acht erwartete Ausnahmefälle geprüft. Sie betreffen den Kernelstatus, Schreibschutz des Codes, Stackgrenze, Ausführen von Daten, unzulässigen Systemaufruf, FP-Zugriff, fremde Daten und direkten Zugriff auf den Bildspeicher. Die Prüfung kontrolliert Fehlerklasse und bei Speicherfehlern zusätzlich Adresse und Fehlergrund. Während der Laufzeit müssen Register, Stackwert, lokaler Threadzeiger und IPC-Zähler nach jedem Wechsel zum jeweiligen Dienst passen. Die hohe Ladeadresse wurde über mindestens drei Aktualisierungen einschließlich des vollständigen Zeitfelds geprüft. In einem zusätzlichen Lauf mit `run(fixture(high=True, depth=32, slide=0x800000), el=2, seconds=61)` stimmten alle 62 aufgenommenen Bildspeicher mit `expected_frame` überein, einschließlich des Übergangs von `00:00:59` auf `00:01:00`.

49 fehlerhafte Übergaben sowie die zwei für dieses Speicherprofil ungeeigneten virtuellen CPUs Cortex-A53 und Cortex-A72 wurden ohne Bildschirmschreibzugriff abgewiesen. 22 dieser Gegenproben betreffen Chip und Platine mit und ohne WLAN. Zwei mehrdeutige WLAN-Zuordnungen wurden gesondert erkannt. Der WLAN-Test prüft weitere 33 Fälle. Die zusätzliche Anzeige „Test ohne Apple-CPU“ bestimmt der Gast aus der Herstellerkennung in `MIDR_EL1`.

### Grenzen beider Profile

Für beide Geräte fehlt die Bestätigung, dass die Apple-Firmware das Abbild annimmt. Im Apple-Pfad fehlen außerdem die vollständige Energieverwaltung der Kerne, Interruptsteuerung über AIC, Mehrkernaktivierung, frei ladbare Anwendungen, Kaltstart der internen Tastatur, Grafiktreiber, Laufwerke und Funkdatenübertragung. Der vollständige [virtuelle Kernel](../README.md) bleibt ein eigenes Ziel. Ein nativer Test braucht einen auf dem Air freigegebenen Startpfad gemäß [Apple-Startverfahren](https://support.apple.com/de-de/guide/security/secac71d5623/web). Eine USB-Verbindung zum anderen Mac reicht dafür nicht aus. Die QEMU-Prüfungen ändern weder die Startpolitik noch das Startvolume des Macs.

## Schnittstellenquellen

Das [Apple-Headerformat für ARM64](https://github.com/apple-oss-distributions/xnu/blob/main/pexpert/pexpert/arm64/boot.h) beschreibt die Felder für Video und Speicher. [Apple Device Tree](https://github.com/apple-oss-distributions/xnu/blob/main/pexpert/pexpert/device_tree.h) und die [Asahi-Beschreibung der Eigenschaften](https://github.com/AsahiLinux/m1n1/blob/main/proxyclient/m1n1/adt.py) dokumentieren Knotenaufbau und Längenfeld. Für den Bildeinstieg wurden [Apples Mach-O-Definitionen](https://github.com/apple-oss-distributions/xnu/blob/main/EXTERNAL_HEADERS/mach-o/loader.h), das [Startprotokoll von Asahi](https://asahilinux.org/docs/fw/macho-boot-protocol/) und die [Beschreibung des Linklayouts](https://github.com/AsahiLinux/m1n1/blob/main/m1n1.ld) herangezogen. Die Seitentabellen folgen dem [ARM64-Übersetzungsmodell](https://support.arm.com/documentation/101811/0104/Translation-granule). Die Implementierung ist eigenständig. Kein Fremdprojekt wird eingebunden.
