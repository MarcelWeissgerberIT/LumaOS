# LumaOS 0.3 · Systementwurf

LumaOS ist ein eigenständig entwickeltes Betriebssystem für Entwickler und Nutzer lokaler KI-Agenten. Die Version 0.3 ist ein bootfähiger ARM64-Kernel für QEMU. Die grafische [Agentenkonsole](Agentenkonsole.html) läuft als separates Experiment im Browser des Entwicklungsrechners.

## Was der Kernel heute kann

Der [Kernel](Kernel/README.md) startet mit eigener Startroutine in der virtuellen Maschine. Er besteht aus eigenem Rust-Code und ARM64-Assembler. Zielbibliotheken, ein dynamischer Lader und Dienste des Entwicklungsrechners sind für das Kernelabbild nicht erforderlich. Compiler und Emulator bleiben externe Entwicklungswerkzeuge.

| Bereich | Geprüfter Umfang in 0.3 |
|---|---|
| Prozessisolation | Die Speicherverwaltung trennt private virtuelle Adressräume mit 4-KiB-Seiten. Bei einem verbotenen Zugriff stoppt der betroffene Testprozess samt Threads. Andere Prozesse laufen weiter. |
| Mehrkernbetrieb | Vier virtuelle CPUs haben jeweils einen eigenen Scheduler, eine eigene Warteschlange und einen lokalen Timer. Der Test verteilt 16 Prozesse mit insgesamt 64 Threads auf die vier CPUs. |
| Kommunikation zwischen Prozessen (IPC) | Ein begrenzter Kanal überträgt 1.024 Testnachrichten in der Reihenfolge des Eingangs. Der Test prüft auch den Zugriff ohne Recht und den Entzug eines Rechts. |
| Modellspeicher | Der Kernel reserviert 8 GiB virtuellen Adressraum. Ein physischer Pool von 4 GiB liefert Blöcke von 2 MiB. Zwei Leser teilen sich im Test bis zu 6 MiB synthetische Gewichte. |

Das [Prüfprotokoll](Kernel/Pruefprotokoll.txt) dokumentiert die Ergebnisse für die emulierten CPU-Modelle Cortex-A53 und Cortex-A72. Die Tests belegen Funktion auf dem virtuellen Board. Native Hardwareunterstützung, Leistung im Alltag und die Sicherheit eines Gesamtsystems müssen gesondert geprüft werden.

## Was sich separat ausprobieren lässt

- **[Agentenkonsole im Browser](Agentenkonsole.html).** Die Datei lokal öffnen. An erfundenen Daten lassen sich eine Diagnose, zwei Projektfreigaben und die Vorschau einer Zähler-App durchspielen. Grafik und eingebettetes Terminal teilen sich eine Sitzung. Die [Bauanleitung](Labor/Konsole/README.md) erklärt auch die separate Terminalfassung.
- **[Speicher und Threading](Labor/Messung/README.md).** 3.888 Messungen eines Matrix-Vektor-Produkts unter macOS zeigen, wie sich die Threadzahl auf unterschiedliche Aufgaben auswirkt. Sie liefern einen Vergleichspunkt für die spätere Optimierung.
- **[Desktop-Entwurf](Desktop/LumaOS-Desktop.png).** Der Kernel zeigt die geplante Arbeitsumgebung optional als statisches Bild über den QEMU-Framebuffer an. Die Bedienung des Kernels erfolgt aktuell über die serielle Konsole.

## Ziele der weiteren Entwicklung

| Bereich | Nächster Schritt |
|---|---|
| [Speicher und Threading](Speicher-und-Threading.md) | Last auf unterschiedliche Kerntypen verteilen und die Reaktionszeit unter konkurrierender Arbeit messen. |
| [Schutzräume und Konsole](Schutzraeume-und-Agentenkonsole.md) | Den IPC-Test zu einem Dienst für überprüfbare, widerrufbare Zugriffsrechte ausbauen. Agenten, Modellinstanzen, Werkzeuge und Apps jeweils getrennt ausführen. |
| LumaFS | Das [RAM-Laufwerk](Kernel/LumaFS.md) kann drei Gewichtsblöcke aus einem exFAT-Abbild anhand des LumaFS-Index laden. Die dauerhafte Speicherung von Dateien und die Wiederherstellung nach einem abgebrochenen Schreibvorgang erfordern eigene Tests. |
| [Lokale Modelle](LLM-Sandbox.md) | Eine eigene Modelllaufzeit im Benutzermodus entwickeln und ein kleines Sprachmodell vollständig offline ausführen. Der bisherige Speichertest führt keine Inferenz aus. |
| [Systemagent](Systemagent-und-Datenschutz.md) | Lokale Verwaltung ohne Einzelabfragen ermöglichen. Der Nutzer behält die Kontrolle über ausgehende Daten. |
| [Desktop und WLAN](Desktop-und-Modelle.md) | Eine native Oberfläche mit mehreren Arbeitsflächen, Tastaturbedienung und eigenen Gerätetreibern entwickeln. |
| [Browser und Systemapps](Browser-und-Systemapps.md) | Dateien, Websites und installierte Apps mit getrennten Rechten zugänglich machen. |
| [App-Werkstatt](App-Werkstatt.md) | Ein lokales Modell soll aus einer Beschreibung eine prüfbare App erzeugen, die sich nach einer Vorschau eigenständig starten lässt. |

Für jeden Hardwareport sind Funktions-, Isolations- und Leistungstests auf dem jeweiligen Gerät vorgesehen. Ein Geschwindigkeitsvorteil gegenüber anderen Betriebssystemen ist offen.
