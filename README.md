# LumaOS 0.4

LumaOS ist ein experimentelles Betriebssystem für Entwickler und Nutzer lokaler KI-Agenten. Auf dem interaktiven Desktop ordnet ein kleines, lokal trainiertes Modell kurze deutsche Anfragen einer von vier Anwendungen zu. Der freistehende ARM64-Kernel besteht aus eigenem Rust-Code und AArch64-Assembler. Das Zielabbild enthält ausschließlich vier eigene Objektdateien.

![Aufnahme aus dem laufenden LumaOS-Gast. Links empfiehlt Luma die Systemansicht, rechts ist die auf LumaFS gespeicherte Notiz geöffnet.](Desktop/LumaOS-0.4.png)

[Desktop bedienen](Desktop/README.md) · [Lokales Modell](Kernel/Intent.md) · [LumaFS](Kernel/LumaFS.md) · [Kernel](Kernel/README.md) · [Prüfprotokoll](Kernel/Pruefprotokoll.txt)

## Ausprobieren

Auf dem Entwicklungsrechner werden eine POSIX-Shell, Rust Nightly vom 1. März 2025 mit rust-lld, der Clang-Assembler, Python 3.9 oder neuer und QEMU mit AArch64-Systememulation benötigt. Für das Grafikfenster benötigt QEMU ein grafisches Ausgabeprogramm. Mit vorhandenem rustup und den übrigen Werkzeugen im Suchpfad genügen folgende Schritte aus dem Projektordner.

```sh
rustup toolchain install nightly-2025-03-01 --profile minimal
cd Kernel
sh build.sh
python3 desktop.py
```

Im QEMU-Fenster **Schreib eine Notiz** eingeben und Enter drücken. Luma schlägt die Notizen vor. Ein zweites Enter öffnet den Editor. **Strg+S** speichert den Text. Nach einem Neustart öffnet **F2** dieselbe Notiz. Das private 32-MiB-Abbild liegt unter `Kernel/data/LumaFS-0.4.img`. **Die Notiz liegt im Klartext vor.** Das Abbild gehört weder ins Repository noch in Fehlerberichte.

Für die serielle Konsole im Verzeichnis `Kernel` stattdessen `sh Start.command` ausführen. Nach `READY` öffnet die Taste `c` die lokale Klassifikation. Eine Frage eingeben und Enter drücken. Mit `h` erscheint die Befehlsübersicht. Strg+C beendet QEMU.

## Was heute läuft

| Bereich | Geprüft in 0.4 |
|---|---|
| Desktop | Eigener Fenstermanager mit drei Arbeitsflächen, fünf integrierten Ansichten, Fokuswechsel, Verschieben und seitlichem Anordnen. Tastatur und Maus laufen über eigene VirtIO-Treiber. |
| Luma | Ein mit 160 Beispielen trainierter Klassifikator schlägt Notizen, System, Hilfe oder Dateien vor. Jede Anfrage läuft in einem neuen EL0-Prozess mit schreibgeschützten Gewichten und einem Rechenzeitbudget. |
| LumaFS | Eigene exFAT-Implementierung mit Modellindex und VirtIO-Blocktreiber. Eine Notiz mit bis zu 4.096 Bytes bleibt nach einem Kaltstart erhalten. macOS und Linux konnten die gespeicherten Dateien schreibgeschützt lesen. |
| Mehrkernbetrieb | Vier virtuelle CPUs mit lokalen Timern und Warteschlangen führen im Test 16 Prozesse mit insgesamt 64 Threads aus. |
| Isolation und Nachrichten | Private Seitentabellen, begrenzte Heaps und ein widerrufbarer Kanal. Zwei Prozesse übertragen im Test 1.024 Werte in Reihenfolge. |
| Modellspeicher | Ein eigener 4-GiB-Pool liefert Blöcke von 2 MiB. Zwei Prozesse lesen im Speichertest dieselben 6 MiB synthetischer Gewichte in einem virtuellen 8-GiB-Fenster. |

## Prüfen

Nach dem Build im Verzeichnis `Kernel` ausführen. Diese Tests nutzen ausschließlich temporäre Abbilder.

```sh
python3 -B verify.py --boot
python3 -B desktop.py --check
python3 -B test_persistence.py
python3 -B test_volume.py
python3 -B intent_train.py
python3 -B intent_check.py
```

## Entwicklungsstand

Die Plattform ist ein virtuelles ARM64-Board mit vier CPUs und 8 GiB Gast-RAM. QEMU startet ohne Netzwerkkarte. Die Fenster und der Editor sind Teil des Kernels. Das Modell klassifiziert Eingaben und erzeugt keine Texte. Ein generatives Sprachmodell, frei installierbare Anwendungen, ein allgemeines Dateisystem mit Verzeichnissen und der direkte Start auf physischer Hardware stehen noch aus. Ein Windows-Lesetest fehlt. Geschwindigkeit und Sicherheit auf realen Geräten sind offen.

Der [Systementwurf](Systementwurf.md) beschreibt den weiteren Ausbau. Die [Agentenkonsole im Browser](Agentenkonsole.html) ist eine getrennte Offline-Demo.

Weitere Entwürfe behandeln [Speicher und Threading](Speicher-und-Threading.md), [isolierte Modelle](LLM-Sandbox.md), [Agentenrechte](Schutzraeume-und-Agentenkonsole.md), [Datenschutz](Systemagent-und-Datenschutz.md), [Desktop und Geräte](Desktop-und-Modelle.md), [Systemanwendungen](Browser-und-Systemapps.md) und die [App-Werkstatt](App-Werkstatt.md).

## Mitwirken

Der aktuelle eigene Programmcode steht unter [GNU GPL Version 3](LICENSE) (`GPL-3.0-only`). Für Beiträge, künftige Netzwerkdienste und den offiziellen App-Katalog gelten die [Projektrichtlinien](CONTRIBUTING.md). Die Herkunft der Desktopgrafik ist [separat dokumentiert](Desktop/README.md).
