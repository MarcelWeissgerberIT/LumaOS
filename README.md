# LumaOS 0.3

LumaOS ist ein experimentelles Betriebssystem für Entwickler und Nutzer lokaler KI-Agenten. Der freistehende ARM64-Kernel besteht aus eigenem Rust-Code und AArch64-Assembler. Er startet direkt in QEMU und benötigt zur Laufzeit weder ein zugrunde liegendes Betriebssystem noch zugelinkte Bibliotheken.

![Entwurf des LumaOS-Desktops mit den Arbeitsflächen Studio, Code und Modelle, links der App-Leiste und unten der lokalen Agentenkonsole](Desktop/LumaOS-Desktop.png)

*Erster Desktopentwurf, mit Higgsfield gestaltet. Der Kernel kann dieses Standbild über den eigenen Framebuffer-Treiber anzeigen. Die Bedienung erfolgt über die serielle Konsole. Die [grafische Agentenkonsole](Agentenkonsole.html) ist ein getrenntes Browserexperiment und lässt sich nach dem Herunterladen offline öffnen.*

## Was heute läuft

| Bereich | Geprüft in 0.3 |
|---|---|
| Vier virtuelle CPU-Kerne | Jeder Kern führt eine eigene Warteschlange und einen lokalen Timer. 16 Prozesse mit insgesamt 64 Threads rechnen in vier getrennten Schedulern. |
| Prozessisolation | Jeder Prozess hat eigene Seitentabellen, private Daten und einen begrenzten Heap. Fehlerhafte Prozesse werden mit allen ihren Threads beendet. |
| Nachrichten | Zwei Benutzerprozesse auf unterschiedlichen Kernen übertragen 1.024 Werte in Reihenfolge. Der Kernel prüft Endpunkt, Richtung und Gültigkeit. |
| Modellspeicher | Zwei Prozesse lesen dieselben geschützten 2-MiB-Blöcke. Die Testdaten belegen 6 MiB eines virtuellen 8-GiB-Fensters. |
| [LumaFS](Kernel/LumaFS.md) | Ein eigener exFAT-Formatierer und ein Blockindex verbinden das RAM-Laufwerk mit dem Modellspeicher. macOS und Linux konnten alle drei exportierten Dateien schreibgeschützt lesen. Ein Windows-Test steht noch aus. |

[Prüfprotokoll für Cortex-A53 und Cortex-A72](Kernel/Pruefprotokoll.txt) · [Kernel und Systemaufrufe](Kernel/README.md) · [Systementwurf](Systementwurf.md)

## Ausprobieren

Zum Bauen werden eine POSIX-Shell, Rust Nightly vom 1. März 2025 mit rust-lld und der Clang-Assembler benötigt. Auf dem Entwicklungsrechner kommen QEMU mit AArch64-Systememulation und für die automatischen Tests Python 3 hinzu. Wenn rustup bereits installiert ist, genügen mit den übrigen Werkzeugen im Suchpfad folgende Schritte.

```sh
rustup toolchain install nightly-2025-03-01 --profile minimal
cd Kernel
sh build.sh
python3 verify.py --boot
sh Start.command
```

Mit `python3 desktop.py` startet die VM stattdessen mit einem Grafikfenster. Das Bild ist statisch. Die Tasten werden im Terminal eingegeben. Der Starttest erzeugt absichtlich Schutzfehler. Nach `READY` startet `j` den Vierkernbetrieb. Zweimal `s` zeigt den Fortschritt aller vier Scheduler an. `x` verlässt den Versuch. Mit `l` startet der Isolationstest. `f` löst in Prozess A einen verbotenen Zugriff aus. `s` zeigt, dass B weiterläuft. Strg+C beendet QEMU.

## Entwicklungsstand

Die unterstützte Plattform ist ein virtuelles ARM64-Board mit vier CPUs und 8 GiB Gast-RAM. Der direkte Start auf einem Mac oder PC, ein nativer Grafiktreiber und echte Modellinferenz sind noch offen. Die Tests verwenden synthetische Gewichte und fest eingebettete Benutzerprogramme. Aussagen zu Geschwindigkeit oder Sicherheit auf realen Geräten erfordern eigene Messungen und Prüfungen.

Weitere Entwürfe behandeln [Speicher und Threading](Speicher-und-Threading.md), [isolierte Modelle](LLM-Sandbox.md), [Agentenrechte](Schutzraeume-und-Agentenkonsole.md), [Datenschutz](Systemagent-und-Datenschutz.md), [Desktop und Geräte](Desktop-und-Modelle.md), [Systemanwendungen](Browser-und-Systemapps.md) und die [App-Werkstatt](App-Werkstatt.md).

## Mitwirken

Der aktuelle eigene Programmcode steht unter [GNU GPL Version 3](LICENSE) (`GPL-3.0-only`). Für Beiträge, künftige Netzwerkdienste und den offiziellen App-Katalog gelten die [Projektrichtlinien](CONTRIBUTING.md). Die Herkunft der Desktopgrafik ist [separat dokumentiert](Desktop/README.md).
