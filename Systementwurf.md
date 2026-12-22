# LumaOS 0.9 · Systementwurf

LumaOS ist ein eigenständig entwickeltes Betriebssystem für Entwickler und Nutzer lokaler KI-Agenten. Die Version 0.9 ist ein bootfähiger ARM64-Kernel für QEMU. Ein separater [Startkern für Apple Silicon](Kernel/apple/README.md) erreicht in der Simulation zwei getrennte EL0-Dienste mit IPC und Bildausgabe. Der reale Start bleibt offen. Die grafische [Agentenkonsole](Agentenkonsole.html) läuft als separates Experiment im Browser des Entwicklungsrechners.

## Was der Kernel heute kann

Der [Kernel](Kernel/README.md) startet mit eigener Startroutine in der virtuellen Maschine. Er besteht aus eigenem Rust-Code und ARM64-Assembler. Zielbibliotheken, ein dynamischer Lader und Dienste des Entwicklungsrechners sind für das Kernelabbild nicht erforderlich. Compiler und Emulator bleiben externe Entwicklungswerkzeuge.

| Bereich | Geprüfter Umfang in 0.9 |
|---|---|
| Prozessisolation | Die Speicherverwaltung trennt private virtuelle Adressräume mit 4-KiB-Seiten. Bei einem verbotenen Zugriff stoppt der betroffene Testprozess samt Threads. Andere Prozesse laufen weiter. |
| Mehrkernbetrieb | Vier virtuelle CPUs haben jeweils einen eigenen Scheduler, eine eigene Warteschlange und einen lokalen Timer. Der Test verteilt 16 Prozesse mit insgesamt 64 Threads auf die vier CPUs. |
| Kommunikation zwischen Prozessen (IPC) | Ein begrenzter Kanal überträgt 1.024 Testnachrichten in der Reihenfolge des Eingangs. Der Test prüft auch den Zugriff ohne Recht und den Entzug eines Rechts. |
| Desktop | Der [Fenstermanager](Desktop/README.md) verwaltet sechs Apps in eigenen EL0-Adressräumen. Fenster lassen sich auf drei Arbeitsflächen verschieben, anordnen und in der Größe ändern. Maus und Tastatur liefern VirtIO-Ereignisse. |
| Web | [Zunder](Kernel/Browser.md) zeigt interne Seiten, lokale HTML-Dokumente und bis zu 256 KiB große HTTP- und [HTTPS](Kernel/HTTPS.md)-Antworten in drei Tabs einer gemeinsamen EL0-Instanz. Komprimierte HTML-Dokumente dürfen entpackt bis zu 1 MiB umfassen. **F8** lädt [Bilder](Kernel/Image.md), **F7** aktiviert [JavaScript](Kernel/JavaScript.md). [GET- und POST-Formulare](Kernel/Forms.md) verlangen eine Bestätigung. HTTPS-Anmeldungen nutzen [Sitzungscookies](Kernel/Sessions.md), **Strg+S** lädt [CSS](Kernel/CSS.md). |
| Netz | [VirtIO-Netzwerk](Kernel/Netzwerk.md) für QEMU, optional über [Mac-WLAN](Kernel/Mac-WLAN.md), und ein [serieller ESP-AT-Treiber](Kernel/wifi/README.md) mit simulierter Gegenstelle. Der Standardstart ist offline. Im Apple-Startkern bleibt die [N1-Unterstützung](Kernel/apple/wlan/README.md) auf Geräteerkennung beschränkt. |
| Lokales Modell | Ein [Rust-Decoder](Kernel/llm/README.md) verarbeitet das eingebettete Modell oder eine externe GGUF-v3-Datei für dichte Llama-Modelle. Ein separater [Klassifikator](Kernel/Intent.md) schlägt passende Apps vor. Beide Modelle arbeiten lokal in eigenen Prozessen. Der Decoder verteilt Matrixzeilen auf bis zu vier CPUs. |
| Systemagent | Der [Agent](Kernel/Agent.md) beantwortet Projektfragen mit Datei und Zeile, versteht Folgeaufträge über Desktop und Terminal und plant lokale Projektaufgaben mit Modellantwort, Checkliste und Sicherung. |
| LumaFS | Auf dem [verschlüsselten VirtIO-Laufwerk](Kernel/LumaFS.md) bleiben Verzeichnisbäume und Dateien bis 120 MiB nach einem Neustart erhalten. |
| Modellspeicher | Der Kernel reserviert 8 GiB virtuellen Adressraum. Ein physischer Pool von 4 GiB liefert Blöcke von 2 MiB. Zwei Leser teilen sich im Test bis zu 6 MiB synthetische Gewichte. |

Das [Prüfprotokoll](Kernel/Pruefprotokoll.txt) dokumentiert die Ergebnisse für die emulierten CPU-Modelle Cortex-A53 und Cortex-A72. Die Tests belegen Funktion auf dem virtuellen Board. Native Hardwareunterstützung, Leistung im Alltag und die Sicherheit eines Gesamtsystems müssen gesondert geprüft werden.

## Was sich separat ausprobieren lässt

- **[Agentenkonsole im Browser](Agentenkonsole.html).** Die Datei lokal öffnen. An erfundenen Daten lassen sich eine Diagnose, zwei Projektfreigaben und die Vorschau einer Zähler-App durchspielen. Grafik und eingebettetes Terminal teilen sich eine Sitzung. Die [Bauanleitung](Labor/Konsole/README.md) erklärt auch die separate Terminalfassung.
- **[Speicher und Threading](Labor/Messung/README.md).** 3.888 Messungen eines Matrix-Vektor-Produkts unter macOS zeigen, wie sich die Threadzahl auf unterschiedliche Aufgaben auswirkt. Sie liefern einen Vergleichspunkt für die spätere Optimierung.
- Die [aktuelle Oberfläche](Desktop/LumaOS-0.9.5.png) verwendet [farbige App-Symbole](Desktop/App-Symbole.png), die [Luma-Illustration](Desktop/Luma-Licht.png) und zwei Hintergründe aus Higgsfield. Die [Anleitung](Desktop/README.md) zeigt den Desktop im laufenden Gast.

## Ziele der weiteren Entwicklung

| Bereich | Nächster Schritt |
|---|---|
| [Speicher und Threading](Speicher-und-Threading.md) | Last auf unterschiedliche Kerntypen verteilen und die Reaktionszeit unter konkurrierender Arbeit messen. |
| [Schutzräume und Konsole](Schutzraeume-und-Agentenkonsole.md) | Den IPC-Test zu einem Dienst für überprüfbare, widerrufbare Zugriffsrechte ausbauen. Agenten, Modellinstanzen, Werkzeuge und Apps jeweils getrennt ausführen. |
| LumaFS | Das [persistente Profil](Kernel/LumaFS.md) um größere Volumes und eine Wiederherstellung bei beschädigtem Kopf erweitern. |
| [Lokale Modelle](LLM-Sandbox.md) | Modellwechsel ohne Neustart ermöglichen und längere Generierungen im Hintergrund ausführen. |
| [Systemagent](Systemagent-und-Datenschutz.md) | Den Umfang der lokalen Verwaltungsaufträge erweitern. Der Nutzer behält die Kontrolle über ausgehende Daten. |
| [Desktop und WLAN](Desktop-und-Modelle.md) | Die App-Schnittstelle für installierbare Anwendungen erweitern und Gerätetreiber für physische Zielgeräte ergänzen. |
| [Browser und Systemapps](Browser-und-Systemapps.md) | Dateien, Websites und installierte Apps mit getrennten Rechten zugänglich machen. |
| [App-Werkstatt](App-Werkstatt.md) | Ein lokales Modell soll aus einer Beschreibung eine prüfbare App erzeugen, die sich nach einer Vorschau eigenständig starten lässt. |

Für jeden Hardwareport sind Funktions-, Isolations- und Leistungstests auf dem jeweiligen Gerät vorgesehen. Ein Geschwindigkeitsvorteil gegenüber anderen Betriebssystemen ist offen.
