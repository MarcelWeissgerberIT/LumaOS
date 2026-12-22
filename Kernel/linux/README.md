# ARM64-Programme in LumaOS 0.10.13

Die folgenden deutschen Konsolenbeispiele verwenden `--language de`. Auf Englisch heißen die interaktiven Befehle `list`, `start NAME`, `remove NAME` und `exit`. Beide Sprachfassungen verwenden dieselben installierten Programme.

**[Interaktive Sitzung, Anmeldung und Projekte](Codex.md)** · Nach der dauerhaften Installation öffnet `python3 -B codex.py` das Terminal. Das Netzwerk bleibt ohne `--online` gesperrt. Die folgenden Beispiele zur gewöhnlichen App-Konsole verwenden das getrennte Offline-Profil ohne Anmeldedaten.

Die originale [Codex CLI](https://github.com/openai/codex) 0.179.0 für Linux ARM64 lässt sich im verschlüsselten LumaFS installieren. Nach einem Neustart geben `codex --version` und `codex --help` im Gast ihre Ausgabe zurück. Getestet wurde der Rust-Kernel für QEMU `virt` auf Cortex-A53 und Cortex-A72. Der separate Apple-Startkern unterstützt diese Schnittstelle bisher nicht.

```text
Apps > codex --version
| codex-cli 0.179.0
OK
```

Die zweite Zeile stammt aus der installierten Datei. Die App-Konsole kennzeichnet Programmausgaben mit `|` und zeigt bei Exitcode 0 anschließend `OK`. [Das Prüfprotokoll](Pruefprotokoll-0.9.2.txt) enthält den Konsolenmitschnitt und den Vergleich der Prüfsummen.

## Demo auf einem temporären Laufwerk

Alle Beispiele beginnen im Verzeichnis `Kernel`. Für einen frischen Git-Klon gelten die [Build-Voraussetzungen](../README.md#start). Bei einem bereits gebauten 0.10.13-Kernel entfällt die erste Zeile. Die Demo benötigt Python und QEMU auf dem Entwicklungsrechner.

```sh
sh build.sh
python3 -B demo_codex.py --fetch --console
```

`--fetch` erlaubt dem Starter, bei fehlender lokaler Datei die festgelegte Version von `registry.npmjs.org` zu laden. Bei späteren Aufrufen genügt `python3 -B demo_codex.py --console`. Die Demo prüft die lokale Datei erneut, installiert sie auf einem temporären LumaFS und bootet für die Versionsabfrage neu. Die Gast-VM bleibt offline. Mit `--console` öffnet sie danach den Prompt `Apps >`. Dort können die beiden Befehle direkt eingegeben werden. Strg+C beendet die VM und räumt das temporäre Laufwerk auf. Die geprüfte Quelldatei bleibt im ignorierten Build-Ordner.

## Dauerhaft installieren

Die VM mit dem regulären Laufwerk zuerst beenden. **Vor dem Umstieg das vorhandene Abbild sichern.** Bei einem 256-MiB-Laufwerk arbeitet der Starter auf einer Kopie und ersetzt das Original nach erfolgreicher Installation durch das 512-MiB-Format. Ältere LumaOS-Versionen können dieses Format nicht öffnen. Der Dateiname `data/LumaFS-0.6.img` bleibt gleich. [Speicherbedarf und Sicherung](../LumaFS.md) sind dort erläutert.

```sh
python3 -B linux/fetch_codex.py
python3 -B launch.py --install-app build/linux/codex
python3 -B launch.py --list-apps
python3 -B launch.py --run-app codex --version
python3 -B launch.py --apps
```

Jeder Aufruf von `launch.py` startet einen eigenen Gast und benötigt die Passphrase. Für ein neues Laufwerk eine neue Passphrase setzen. Liegt noch ein altes Laufwerk aus 0.4 oder 0.5 vor, vor der Installation einmal den regulären [Umstieg](../LumaFS.md) durchführen.

Im Kernelmonitor öffnet die Großbuchstabentaste `A` die App-Konsole. `liste` zeigt die Pakete. `codex --version` und `start codex --version` sind gleichwertig. `ende` kehrt zum Monitor zurück. `entfernen codex` oder bei beendeter VM `python3 -B launch.py --remove-app codex` löscht das Paket. Das Laufwerk behält seine Größe.

### Herkunft des Programms

Der [Downloader](fetch_codex.py) bezieht das [festgelegte npm-Paket von OpenAI](https://registry.npmjs.org/@openai%2Fcodex/0.179.0-linux-arm64) und prüft das vollständige Archiv anhand des fest hinterlegten SHA-512-Werts. Er liest nur den regulären Eintrag `package/vendor/aarch64-unknown-linux-musl/bin/codex` und kontrolliert dessen Länge und SHA-256. Er führt keine Paketskripte aus und benötigt keinen npm-Client. Der Integrationslauf hat die folgenden Werte nach Export aus LumaFS erneut bestätigt.

| Merkmal | Wert |
|---|---|
| Paket | `@openai/codex@0.179.0-linux-arm64` |
| ARM64-ELF | 309.405.088 Byte |
| SHA-256 | `ee3d5dc0b4aa3dd3ad758d580b91dac0e88a464d24e49c4e506d965969bbf6ac` |

Codex ist eine separat bezogene Drittanbieteranwendung mit eigenen eingebetteten Abhängigkeiten. Der LumaOS-Kernel und die Linux-Schnittstelle verwenden weiterhin ausschließlich eigenen Code. Das Repository und das LumaOS-ZIP enthalten weder das Codex-Programm noch das npm-Archiv. Das Installieren beliebiger lokaler Dateien mit `--install-app` setzt eine eigene Herkunftsprüfung voraus.

## Eigene Programme

Die [Beispiele](examples/README.md) laufen auch unter ARM64-Linux. Für die beiden kleinen Programme ohne Download und ohne Änderung des regulären Laufwerks genügt `python3 -B demo_apps.py`. Zur dauerhaften Installation dienen die folgenden Befehle.

```sh
sh linux/examples/build.sh
python3 -B launch.py --install-app build/linux/summe
python3 -B launch.py --install-app build/linux/echo
python3 -B launch.py --run-app summe 17 25
```

- **Eigene Datei** · `python3 -B launch.py --install-app /pfad/zur/anwendung.elf --name werkzeug` prüft die Datei im Gast. Namen haben 1 bis 12 Zeichen und beginnen mit einem Kleinbuchstaben. Danach sind auch Ziffern, `-` und `_` erlaubt. Der Starter überschreibt keine vorhandenen Pakete.
- **Argumente** · Hinter `--run-app` folgen der Name und alle Argumente. Erlaubt sind einzelne druckbare ASCII-Wörter mit insgesamt höchstens 127 Zeichen einschließlich Name und Trennzeichen. Der Gast expandiert keine Shell-Ausdrücke.
- **Ausgabe** · Der Einzelaufruf reicht den Exitcode und beide Ausgabekanäle weiter. Steuerzeichen außer Tabulator und Zeilenumbruch sowie Bytes über 126 erscheinen als `\xNN`. In der App-Konsole ersetzt `?` unzulässige Zeichen.

## Was der Kernel bereitstellt

1. Der [Starter](../app_launch.py) übergibt eine begrenzte Kopie der Datei an QEMU. Im Gast überprüft [elf.rs](elf.rs) ELF-Struktur, Segmentgrenzen, Zugriffsrechte und Startadresse.
2. [packages.rs](packages.rs) speichert `Programme/NAME.lx` im verschlüsselten LumaFS. Die Datei enthält acht Bytes `LUMALX01`, die ELF-Länge als 64-Bit-Wert in Little Endian und 16 Bytes für den mit Nullen aufgefüllten Namen. Es folgen die unveränderten Programmbytes. Kopf und Nutzdaten werden als eine Datei geschrieben.
3. Listen und Entfernen prüfen Namen, Paketkopf und Länge. Eine kopierte gültige Paketdatei kann ebenfalls erscheinen. Ein umbenanntes rohes ELF genügt nicht. Vor **jedem** Start prüft der Kernel nochmals das gesamte ELF. Der Paketkopf enthält keine Signatur.
4. [runtime.rs](runtime.rs) baut private Seitentabellen, Stack, Argumentliste und Linux-Hilfsvektor auf. Die statische Laufzeit der Anwendung richtet ihren threadlokalen Speicher aus der `PT_TLS`-Vorlage ein. Der Kernel schützt `GNU_RELRO` vor dem ersten Start vor Schreibzugriffen. Beim Beenden löscht er die privaten Seiten und kontrolliert die Zahl der freien Frames.

Die Tabelle beschreibt den gewöhnlichen Aufruf. Der [Sitzungsmodus](Codex.md#was-der-kernel-bereitstellt) erweitert Speicher, Terminal und Rechte unter einer gesonderten Freigabe. Der [Dispatcher](../linux.rs) erkennt `svc #0` mit der Aufrufnummer aus `x8` und Parametern ab `x0`. Jeder Gastpuffer wird seitenweise geprüft. Das Profil orientiert sich an der [Linux-Aufrufkonvention](https://man7.org/linux/man-pages/man2/syscall.2.html), der [Nummerierung](https://github.com/torvalds/linux/blob/master/include/uapi/asm-generic/unistd.h) und dem [ELF-Format](https://man7.org/linux/man-pages/man5/elf.5.html).

| Bereich | Implementierter Ausschnitt |
|---|---|
| Programmabbild | Statisches ELF64 Little Endian für AArch64, `ET_EXEC`, maximal 16 Programmköpfe. Datei und aufgerundete Ladesegmente jeweils bis 384 MiB. Ladebereich `0x10000` bis exklusiv `0x20000000`. Getrennte R-, RX- oder RW-Seiten, 2 MiB Hauptstack. Der Kernel lädt die Segmente vollständig vor der Ausführung. |
| [Adressraum](runtime.rs) | `brk`, privates anonymes `mmap`, `mprotect` und `munmap`. Bis zu 32 MiB für den Heap und 224 MiB für reguläre Mappings. Automatische Platzierung wächst vorwärts. Geräte bleiben über privilegierte Adressen erreichbar. |
| [Threads](abi.rs) | Ein EL0-Prozess auf CPU 0 mit bis zu 64 Threads, ASID 138. Eigene Register für Stack, TLS und FP/SIMD. Teile von `clone`, `futex`, `sched_yield`, `exit` und `exit_group`. Das Zeitlimit gilt gemeinsam. |
| [Lokale Ereignisse](events.rs) | `eventfd2`, `epoll` und lokale `AF_UNIX`-Socketpaare mit je 1 KiB Puffer pro Richtung. Volle oder leere Puffer können `EAGAIN` liefern. Negative epoll-Zeitlimits warten kooperativ, andere prüfen nur sofort verfügbare Ereignisse. |
| [Privates Home](home.rs) | `HOME=/home/luma` und `PATH=/bin`. Bis zu 144 Knoten einschließlich Systemverzeichnissen, 13 offene Dateien und 64 KiB je reguläre Datei im Arbeitsspeicher. Links werden gespeichert und ausgelesen, aber beim Öffnen nicht verfolgt. Bei Prozessende gehen die Daten dieses Profils verloren. `/proc/self/exe` bezeichnet den virtuellen Programmpfad. |
| Start und Laufzeit | Monotone Zeit, Thread- und Prozesskennungen, begrenzte Signalverwaltung. Ein einfacher `SIGILL`-Handler kann bei CPU-Funktionstests per `siglongjmp` zurückkehren. Es gibt keine allgemeine Signalrückkehr. Pro VM stehen für `AT_RANDOM` und `getrandom` zusammen 64 KiB separate Zufallsbytes des Starters bereit. |
| Konsole | `read` auf Kanal 0 liefert Dateiende. `write` und `writev` geben höchstens 16 KiB je Lauf aus. Der Kernel meldet unbekannte Aufrufe mit `-ENOSYS`. |

**Zeit und Rechte im regulären Offline-Profil** · Programme mit TLS oder einem Ladesegment über 16 MiB erhalten zehn Sekunden auf dem virtuellen Timer und höchstens 65.536 Systemaufrufe. Sonst gelten eine Sekunde und 4.096 Aufrufe. Die VM für App-Befehle startet offline. Der Monitor einer bereits vernetzten VM kann ebenfalls die App-Konsole öffnen. Auch dort gibt es für diese Prozesse keinen Netzwerkzugriff. Hostverzeichnisse, Projektdateien, LumaFS und Anmeldedaten sind aus der App nicht zugänglich.

## Tests der interaktiven Sitzung

[Die Anleitung](Codex.md#prüfen) beschreibt die Hosttests und den QEMU-Test mit der originalen CLI. Die [Isolationsprobe](session_probe.S) läuft als eigenes, separat installiertes ARM64-Programm auf dem gleichen Testlaufwerk. Sie prüft ausschließlich die Rückgabewerte beim Öffnen geschützter Pfade und beim Anlegen eines Netzwerksockets.

## Grenzen und weitere Programme

Im [Projektmodus](Codex.md#projektshell) führt die CLI über ein festgelegtes Werkzeug Befehle in einem eigenen Offline-Gast aus. Die Aufrufe 1000 und 1001 sind LumaOS-Erweiterungen nur für das geprüfte `lsh run`. Sie übertragen Teile des Projektabbilds und einen Änderungsvorschlag anhand eines Dateiindex. Der [Kernel](tree.rs) kontrolliert Grenzen und Schreibfreigabe. Die [Git-Befehle](shell/git.rs) arbeiten direkt auf der Aufnahme. Die JSON-RPC-Anfragen der CLI laufen auf einem [virtuellen Kanal](mcp.rs).

Die interaktive CLI hat ein eigenes Startprofil. Der eigene Prozess `lsh` und die Befehle `ask`, `edit` und `agent` verwenden [getrennte Sitzungsprofile](Codex.md). Die interaktive CLI kann weder eine Host-Shell noch beliebige Unterprogramme starten. Der reguläre App-Aufruf ist für `--version` und `--help` geprüft. Für eine Anmeldung und deren Status ausschließlich [codex.py](../codex.py) verwenden. Die [reguläre Codex-Dokumentation](https://developers.openai.com/codex/cli/) beschreibt die Funktionen auf unterstützten Systemen.

Die beiden untersuchten [Claude-Code](https://code.claude.com/docs/en/setup)-Pakete 2.1.353 für glibc und musl verlangen jeweils einen dynamischen Interpreter und mehr als 16 Programmköpfe. LumaOS unterstützt weiterhin weder dynamische Bindung noch PIE. Der [Kopfvergleich](check_cli.py) liest lokale Dateien ohne Ausführung. `--reference` fragt zusätzlich begrenzte Ausschnitte von drei festgelegten npm-Archiven ab.

```sh
python3 -B linux/check_cli.py build/linux/codex
python3 -B linux/check_cli.py --reference
```

## Reproduzierbare Tests

Die Tests selbst laufen offline auf temporären Laufwerken. Die beiden letzten Zeilen benötigen das zuvor geprüfte ELF aus `linux/fetch_codex.py`.

```sh
sh build.sh
python3 -B linux/test_elf.py
python3 -B linux/test_memory.py
python3 -B linux/test_threads.py
python3 -B test_apps.py
python3 -B linux/test_elf.py --codex build/linux/codex
python3 -B test_codex.py
```

Der [Codex-Test](../test_codex.py) prüft fehlgeschlagene und erfolgreiche Laufwerkserweiterung, Erhalt einer vorhandenen Datei, Export und Bytevergleich, Neustart, Versions- und Hilfetext, direkte Eingabe im Gast und Entfernung. Der [Speichertest](test_memory.py) prüft neun erwartete Ausnahmen pro CPU-Modell und einen Neustart nach jedem Fehler. Der [Thread-Test](test_threads.py) kontrolliert Kommunikation und Threadende. [Die übrigen App-Tests](../test_apps.py) prüfen unter anderem das Verwerfen des privaten Home-Verzeichnisses und den Aufruf eines eigenen SIGILL-Handlers.

Der [Linux-Referenzlauf](examples/README.md#referenztest) ist ein getrennter Vergleich. Für die Ausführung der installierten Programme unter LumaOS wird kein Linux-Gastsystem verwendet.
