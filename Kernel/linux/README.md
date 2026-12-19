# ARM64-Programme in LumaOS 0.9.1

Im virtuellen ARM64-Gast lassen sich kleine, statisch gelinkte Programme für Linux installieren und starten. Die [Beispiele](examples/README.md) verwenden den Linux-Programmeinstieg und Linux-Systemaufrufe. Der LumaOS-Kernel stellt diese Schnittstelle selbst bereit. Er braucht weder einen Linux-Kernel noch eine zusätzliche Laufzeitbibliothek. Die [Prüfergebnisse](Pruefprotokoll.txt) enthalten auch einen unabhängigen Lauf derselben beiden Binärdateien unter ARM64-Linux.

**Codex CLI und Claude Code werden noch nicht unterstützt.** Der [Paketvergleich](#codex-cli-und-claude-code) dokumentiert die Hindernisse. Dieses Profil gilt für die Konsole auf QEMU `virt`. Der separate Apple-Startkern und der grafische App-Starter sind davon unabhängig.

## In einer Minute ausprobieren

Alle Befehle in diesem Dokument beginnen im Ordner `Kernel`. Für einen frischen Git-Klon gelten die [Build-Voraussetzungen](../README.md#start). Bei Änderungen am Kernel zuerst `sh build.sh` ausführen. Die Demo baut fehlende Beispiele selbst und verwendet ein eigenes temporäres Laufwerk.

```sh
python3 -B demo_apps.py
```

Die Demo installiert `echo` und `summe`, startet `summe 17 25` und zeigt `42`. An der Eingabeaufforderung `Apps >` stehen beide Programme bereit.

```text
liste
start echo Hallo LumaOS
start summe 100 23
```

`echo` schreibt die Wörter untereinander. `summe` liefert `123`. Strg+C beendet die VM und räumt das temporäre Laufwerk auf.

## Dauerhaft installieren

Zuerst die VM mit dem regulären LumaFS-Laufwerk beenden. Den vorhandenen Datenträger mit seiner Passphrase öffnen oder beim ersten Installieren eine neue Passphrase setzen. Liegt noch ein altes Laufwerk aus 0.4 oder 0.5 vor, vor der Installation einmal den regulären [Umstieg](../LumaFS.md) durchführen.

```sh
sh build.sh
sh linux/examples/build.sh
python3 -B launch.py --install-app build/linux/summe
python3 -B launch.py --install-app build/linux/echo
python3 -B launch.py --list-apps
python3 -B launch.py --run-app summe 17 25
python3 -B launch.py --apps
```

Jeder einzelne Aufruf öffnet eine neue VM. `--apps` hält sie für mehrere Befehle offen. Im Kernelmonitor öffnet die Großbuchstabentaste `A` die App-Konsole. `entfernen echo` löscht das Paket, `ende` kehrt zum Monitor zurück. Nach dem Beenden der VM funktioniert auch `python3 -B launch.py --remove-app summe`.

- **Eigene Datei** · `python3 -B launch.py --install-app /pfad/zur/anwendung.elf --name werkzeug` prüft die Datei im Gast. Namen haben 1 bis 12 Zeichen und beginnen mit einem Kleinbuchstaben. Danach sind auch Ziffern, `-` und `_` erlaubt. Ein belegter Name wird abgewiesen.
- **Argumente** · Hinter `--run-app` folgen der Name und alle Argumente. Erlaubt sind einzelne druckbare ASCII-Wörter mit insgesamt höchstens 127 Zeichen einschließlich Name und Trennzeichen. `--version` an dieser Stelle wird an die App übergeben. Es gibt weder Shell-Erweiterungen im Gast noch Umgebungsvariablen.
- **Ausgabe** · Der Einzelaufruf reicht den Exitcode und beide Ausgabekanäle weiter. Steuerzeichen außer Tabulator und Zeilenumbruch sowie Bytes über 126 erscheinen als `\xNN`. In der App-Konsole beginnen Ausgabezeilen mit `|`. Dort ersetzt `?` unzulässige Zeichen.

## Was beim Start passiert

1. Der [Starter](../app_launch.py) übergibt eine begrenzte Kopie der Datei an QEMU. Im Gast überprüft [elf.rs](elf.rs) die ELF-Struktur, Segmentgrenzen, Zugriffsrechte und Startadresse.
2. [packages.rs](packages.rs) speichert `Programme/NAME.lx` im verschlüsselten LumaFS. Die Datei enthält acht Bytes `LUMALX01`, die ELF-Länge als 64-Bit-Wert in Little Endian und 16 Bytes für den mit Nullen aufgefüllten Namen. Es folgen die unveränderten Programmbytes. Kopf und Nutzdaten werden als eine Datei geschrieben.
3. Listen und Entfernen prüfen Namen, Paketkopf und Länge. Eine kopierte gültige Paketdatei kann ebenfalls erscheinen. Ein umbenanntes rohes ELF genügt nicht. Vor **jedem** Start prüft der Kernel nochmals das gesamte ELF. Der Paketkopf belegt keine Herkunft und enthält keine Signatur. Nur Programme aus vertrauenswürdiger Quelle verwenden.
4. [runtime.rs](runtime.rs) baut private Seitentabellen, Stack, Argumentliste und Linux-Hilfsvektor auf. Genau ein Programm läuft synchron auf CPU 0 im unprivilegierten Modus EL0 mit ASID 138. Nach Rückkehr, Ausnahme oder Zeitüberschreitung verwirft der Kernel die Übersetzungseinträge und gibt die Seiten frei. Der Kernel kontrolliert die Zahl der freien Seiten vor und nach jedem Aufruf.

Der [Dispatcher](../linux.rs) liest die Systemaufrufnummer aus `x8` und die Parameter ab `x0` bei `svc #0`. Er übersetzt jeden Puffer seitenweise über die privaten Seitentabellen. Das Profil orientiert sich an der [Linux-Aufrufkonvention](https://man7.org/linux/man-pages/man2/syscall.2.html), der [Nummerierung](https://github.com/torvalds/linux/blob/master/include/uapi/asm-generic/unistd.h) und dem [ELF-Format](https://man7.org/linux/man-pages/man5/elf.5.html).

| Aufruf | Verhalten im aktuellen Profil |
|---|---|
| `read` (63) | Kanal 0 liefert sofort Dateiende. |
| `write` (64) | Ausgabe auf Kanal 1 oder 2. |
| `writev` (66) | Bis zu 64 Puffer auf Kanal 1 oder 2. |
| `exit` (93), `exit_group` (94) | Programm beenden und die unteren acht Statusbits zurückgeben. |
| Weitere Nummern | `-ENOSYS`. Ungültige Kanäle liefern `-EBADF`. |

**Grenzen pro Start** · Eine Sekunde auf dem virtuellen Timer, maximal 4.096 Systemaufrufe und insgesamt 16 KiB Ausgabe. Der Prozess hat 64 KiB Stack und einen privaten FP/SIMD-Kontext. Es fehlen interaktive Eingabe, Dateizugriff aus dem Programm, Netzwerk, zusätzliche Threads und Unterprozesse. Der Starter erlaubt die App-Optionen nur im Offline-Modus. Der Monitor einer bereits vernetzten VM kann ebenfalls die App-Konsole öffnen. Auch dort gibt es für diese Prozesse keine Netzwerkschnittstelle.

**ELF-Profil** · ELF64 Little Endian, AArch64, statisches `ET_EXEC`, maximal 16 Programmköpfe ab Byte 64. Je 16 MiB für die Datei und für die auf 4-KiB-Seiten aufgerundete Summe der Ladesegmente. `PT_LOAD` liegt aufsteigend zwischen `0x10000` und `0x08000000` (exklusiv). Die Seiten dürfen sich nicht überschneiden und haben die Rechte R, RX oder RW. Zulässig sind außerdem geprüfte `PT_PHDR`, `PT_NOTE` und ein leerer, nicht ausführbarer `PT_GNU_STACK`. PIE, dynamische Bindung, threadlokaler Speicher und weitere Segmenttypen fehlen. Auch statisch gelinkte Programme können zusätzliche Systemdienste voraussetzen.

## Codex CLI und Claude Code

Der [Prüfer](check_cli.py) liest lokal nur den Anfang einer ELF-Datei. Der zweite Aufruf ruft auf ausdrücklichen Wunsch über das Netz die ersten 512 KiB des festgelegten Codex-Archivs und jeweils 32 KiB der beiden Claude-Archive von `registry.npmjs.org` ab. Er verarbeitet die Ausschnitte im Arbeitsspeicher. Er lädt keine lokalen Dateien hoch und installiert oder startet keines der drei Programme.

```sh
python3 -B linux/check_cli.py build/linux/echo build/linux/summe
python3 -B linux/check_cli.py --reference
```

Die Größen und Segmentmerkmale stammen aus den [untersuchten Paketköpfen](Pruefprotokoll.txt). Die Messung bezieht sich nur auf die angegebenen Linux-ARM64-Versionen. Sie sagt nichts über die Integrität der vollständigen Archive oder alle später benötigten Systemaufrufe aus.

| Ziel | Größe der ausführbaren Datei | Zusätzliche Anforderungen aus den Programmköpfen |
|---|---:|---|
| [Codex CLI](https://github.com/openai/codex) [0.179.0](https://registry.npmjs.org/@openai%2Fcodex/0.179.0-linux-arm64) | 309.405.088 Byte | Kein dynamischer Interpreter angefordert. `PT_TLS`, `GNU_RELRO` und `GNU_EH_FRAME`. |
| [Claude Code](https://code.claude.com/docs/en/setup) [2.1.353 glibc](https://registry.npmjs.org/@anthropic-ai%2Fclaude-code-linux-arm64/2.1.353) | 348.186.184 Byte | 22 Programmköpfe, `PT_TLS`, dynamische Bindung und `/lib/ld-linux-aarch64.so.1`. |
| [Claude Code 2.1.353 musl](https://registry.npmjs.org/@anthropic-ai%2Fclaude-code-linux-arm64-musl/2.1.353) | 339.571.736 Byte | 18 Programmköpfe, `PT_TLS`, dynamische Bindung und `/lib/ld-musl-aarch64.so.1`. |

**Nächstes Prüfziel** ist ein echter Offline-Aufruf von `codex --version` mit dem unveränderten ARM64-Programm. Seine Segmente reichen bis `0x12ba7c10`. Schon bei `0x08000000` beginnt derzeit der Bereich für den Interruptcontroller. Die 120-MiB-Dateigrenze und das 256-MiB-Laufwerk von LumaFS reichen für keines der drei Programme.

1. LumaFS und die Adressaufteilung erweitern, Geräteseiten aus dem Ladebereich verlegen und Programmseiten bei Bedarf einlesen. Nur die 16-MiB-Grenze anzuheben würde weder den Speicherbedarf noch die Adresskonflikte lösen.
2. Threadlokalen Speicher (`PT_TLS`), weitere Segmentrechte und den Programmstart ergänzen. Fehlende Aufrufe im Gast reproduzierbar erfassen. Für die untersuchten Claude-Pakete kommen ein kompatibler dynamischer Lader und die benötigten Laufzeitschnittstellen hinzu.
3. Für interaktives Arbeiten anschließend Terminal, Speicheranforderungen, Threads, Projektdateien und Unterprozesse getrennt testen. Netzwerk und Zugangsdaten brauchen eigene, vom Nutzer kontrollierte Freigaben. Der Versionsaufruf allein belegt keinen funktionierenden Agenten.

## Tests

```sh
sh build.sh
python3 -B linux/test_elf.py
python3 -B test_apps.py
```

Der [Parser-Test](test_elf.py) führt dieselbe Rust-Prüfung mit überwachten Lesezugriffen auf dem Entwicklungsrechner aus. Der [Gasttest](../test_apps.py) verwendet temporäre verschlüsselte Laufwerke, zwei CPU-Modelle und ein [Prüfprogramm](probe.S). Er deckt unter anderem einen beschädigten Paketinhalt, einen ungültigen Puffer beim Seitenwechsel, Zeitüberschreitung und den nächsten erfolgreichen Start ab.

Der [Linux-Referenzlauf](examples/README.md#referenztest) ist ein zusätzlicher Test in einer getrennten ARM64-Linux-Umgebung. Er prüft auch leere Argumente, UTF-8 und geschlossene Ausgabekanäle. Diese Fälle gehören bisher nur zum Referenztest. LumaOS selbst enthält keine der geprüften Drittanbieter-CLIs und benötigt für die Demo weder Linux noch eine Internetverbindung.
