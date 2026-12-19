# LumaOS 0.5

LumaOS ist ein experimentelles ARM64-Betriebssystem für Entwickler und Nutzer lokaler KI-Agenten. Auf dem Desktop beantwortet ein selbst trainierter Transformer kurze Fragen zu LumaOS. Alle fünf Apps haben eigene Adressräume. Der Kernel, die Apps und der Decoder laufen ohne externe Bibliotheken.

![Aufnahme aus dem ARM64-Gast. Links beantwortet Luma eine Frage zum Kernel. Rechts zeigt die Datei-App zwei Ordner und eine Textdatei.](Desktop/LumaOS-0.5.png)

[Desktop bedienen](Desktop/README.md) · [Sprachmodell und Training](Kernel/llm/README.md) · [LumaFS](Kernel/LumaFS.md) · [Kernel](Kernel/README.md) · [Prüfprotokoll](Kernel/Pruefprotokoll.txt)

## Ausprobieren

Auf dem Entwicklungsrechner werden eine POSIX-Shell, Rust Nightly vom 1. März 2025 mit rust-lld, der Clang-Assembler, Python 3.9 oder neuer und QEMU mit AArch64-Systememulation benötigt. Für das Grafikfenster benötigt QEMU ein grafisches Ausgabeprogramm. Mit vorhandenem rustup und den übrigen Werkzeugen im Suchpfad genügen folgende Schritte aus dem Projektordner.

```sh
rustup toolchain install nightly-2025-03-01 --profile minimal
cd Kernel
sh build.sh
python3 desktop.py
```

1. Im QEMU-Fenster **Was ist ein Kernel?** eingeben und **Enter** drücken. Luma erzeugt die Antwort Wort für Wort. **F7** sucht zur aktuellen Eingabe eine passende App.
2. **F4** öffnet die Dateiverwaltung. Mit **O** den Ordner `Projekte` anlegen, auswählen und öffnen. Mit **N** eine Datei erstellen und mit Enter öffnen. **Strg+S** speichert den Text.
3. Am Griff unten rechts das Fenster vergrößern. Mit **F11** maximieren und zur vorherigen Größe zurückkehren. Die Pfeile in der Titelleiste ordnen zwei Fenster nebeneinander an.

**Eigene Dateien liegen im Klartext** in `Kernel/data/LumaFS-0.5.img`. Vor dem ersten Start eine laufende 0.4-VM beenden. Ist nur das alte Abbild vorhanden, legt der Starter eine private Kopie für 0.5 an. Das Original bleibt erhalten. Diese Laufwerke gehören weder ins Repository noch in Fehlerberichte.

Für die serielle Konsole im Verzeichnis `Kernel` den Befehl `sh Start.command` ausführen. Nach `READY` öffnet die Taste `e` die Texteingabe für das Sprachmodell. `c` startet die lokale App-Suche und `h` zeigt alle Befehle. Strg+C beendet QEMU.

## Was heute läuft

| Bereich | Geprüft in 0.5 |
|---|---|
| Desktop | Fünf isolierte Apps mit dynamischen Fenstergrößen auf drei Arbeitsflächen. Eigene Maus- und Tastaturtreiber für VirtIO. |
| Lokale Inferenz | Ein [Rust-Decoder](Kernel/llm/main.rs) erzeugt Text mit Attention, KV-Cache und FP32. Bei jeder Anfrage startet ein frischer EL0-Prozess. Der [Klassifikator](Kernel/Intent.md) schlägt separat Apps vor. |
| Schutzräume | Jede App hat eigene Seitentabellen, private Daten und einen eigenen Stack. Der [Fenstermanager](Kernel/desktop/service.rs) prüft Zeichenaufträge und vermittelt Datei- und Modellzugriffe nach Absender. |
| LumaFS | Über den VirtIO-Blocktreiber lassen sich Ordner und Textdateien dauerhaft anlegen, öffnen, suchen, umbenennen, kopieren, verschieben und löschen. macOS und Linux konnten den Dateibaum schreibgeschützt lesen. |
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
python3 -B llm/check.py --guest
python3 -B llm/check.py --shape-guest
```

## Entwicklungsstand

Das mitgelieferte Modell hat **65.760 Parameter**. Es ist auf kurze Fragen zu Betriebssystemen und LumaOS beschränkt. Es traf in einem Entwicklungstest bei 30 von 32 neuen Formulierungen die Zielantwort. [Die beiden Fehler](Kernel/llm/README.md) zeigen, wie schnell die Aussagekraft außerhalb der Trainingsbeispiele abnimmt. Der Decoder unterstützt das eigene Format `LUMALM01`. Größere kompatible Gewichte müssen beim Build eingebettet werden. GGUF und ein Modellwechsel im laufenden System stehen aus.

LumaFS verwaltet bis zu 255 eigene Einträge, 42 je Ordner und 4.096 Bytes je Textdatei. Namen umfassen bis zu 15 ASCII-Zeichen. Die Speicherung hat noch keine Wiederherstellung nach Schreibabbrüchen. Ein Lesetest unter Windows steht aus.

Ziel ist ein virtuelles ARM64-Board mit vier CPUs und 8 GiB Gast-RAM. QEMU startet ohne Netzwerkkarte. Die mitgelieferten Anwendungen werden beim Build eingebettet. Eine freie App-Installation, der direkte Start auf physischer Hardware und eine unabhängige Sicherheitsprüfung stehen aus.

Der [Systementwurf](Systementwurf.md) beschreibt den weiteren Ausbau. Die [Agentenkonsole im Browser](Agentenkonsole.html) ist eine getrennte Offline-Demo.

Weitere Entwürfe behandeln [Speicher und Threading](Speicher-und-Threading.md), [isolierte Modelle](LLM-Sandbox.md), [Agentenrechte](Schutzraeume-und-Agentenkonsole.md), [Datenschutz](Systemagent-und-Datenschutz.md), [Desktop und Geräte](Desktop-und-Modelle.md), [Systemanwendungen](Browser-und-Systemapps.md) und die [App-Werkstatt](App-Werkstatt.md).

## Mitwirken

Der aktuelle eigene Programmcode steht unter [GNU GPL Version 3](LICENSE) (`GPL-3.0-only`). Für Beiträge, künftige Netzwerkdienste und den offiziellen App-Katalog gelten die [Projektrichtlinien](CONTRIBUTING.md). Die Herkunft der Desktopgrafik ist [separat dokumentiert](Desktop/README.md).
