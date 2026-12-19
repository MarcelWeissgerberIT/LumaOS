<img src="Desktop/LumaOS.svg" alt="LumaOS" width="92" height="92">

# LumaOS 0.8

LumaOS ist ein experimentelles ARM64-Betriebssystem für Entwickler und Nutzer lokaler KI-Agenten. Luma plant die Schritte für ein Projekt, befragt das lokale Modell und legt die Ergebnisse auf dem verschlüsselten Laufwerk ab. Der Desktop und die Terminalkonsole laufen auf einem virtuellen Vierkern-Board. Der Rust-Kernel, die Treiber, die Apps, der JavaScript-Interpreter und der Modell-Decoder kommen ohne externe Zielbibliotheken aus.

![Laufender ARM64-Gast mit Lumas Projektbericht und einer lokalen HTTPS-Testseite nach drei Klicks.](Desktop/LumaOS-0.8.png)

[Desktop und Logo](Desktop/README.md) · [Systemagent](Kernel/Agent.md) · [Web](Kernel/Browser.md) · [HTTPS](Kernel/HTTPS.md) · [JavaScript](Kernel/JavaScript.md) · [GGUF](Kernel/llm/README.md) · [LumaFS](Kernel/LumaFS.md) · [Kernel](Kernel/README.md) · [Prüfprotokoll](Kernel/Pruefprotokoll.txt)

**Apple Silicon** hat einen [eigenen frühen Startkern](Kernel/apple/README.md). Das ARM64-Mach-O wurde mit simulierter Firmware-Übergabe in QEMU getestet. Der physische Start auf dem M5 Max ist offen. Die [N1-Erkennung](Kernel/apple/wlan/README.md) ordnet die WLAN-Hardware zu. Funkbetrieb, Netzbeitritt und Desktop auf diesem Startpfad stehen aus. Das Abbild ist ausschließlich für Entwicklungstests vorgesehen.

## Ausprobieren

Auf dem Entwicklungsrechner werden eine POSIX-Shell, Rust Nightly vom 1. März 2025 mit rust-lld, der Clang-Assembler, Python 3.9 oder neuer und QEMU mit AArch64-Systememulation benötigt. Für das Grafikfenster benötigt QEMU ein grafisches Ausgabeprogramm. Mit vorhandenem rustup und den übrigen Werkzeugen im Suchpfad genügen folgende Schritte aus dem Projektordner.

```sh
rustup toolchain install nightly-2025-03-01 --profile minimal
cd Kernel
sh build.sh
python3 desktop.py
```

1. Im Terminal eine **neue Passphrase** für das verschlüsselte LumaFS-Laufwerk festlegen. Beim nächsten Start wird sie wieder benötigt. Es gibt keine Rücksetzfunktion.
2. Im QEMU-Fenster `ziel Aurora Was ist ein Kernel?` eingeben und Enter drücken. Luma legt ein Projekt an, schreibt eine lokale Modellantwort und die nächsten Schritte und sichert das Projekt im selben LumaFS. **F10** bricht einen laufenden Auftrag zwischen zwei Schritten ab.
3. **Leeren** anklicken und `aufgaben` eingeben. **F4** öffnet die Dateien. Zum Lesen `Aurora` und dann `Modell.txt` öffnen. Mit **F5** zurück zu Luma wechseln.
4. QEMU beenden. Im selben Verzeichnis `sh Start.command` starten und das Laufwerk entsperren. Mit `lies Aurora/Modell.txt` die Antwort im Terminal lesen. `hilfe` zeigt die Aufträge, `ende` öffnet den Kernelmonitor und Strg+C beendet QEMU.

### Neu in 0.8

- Der [Planer](Kernel/Agent.md) sucht vor jedem Schritt einen Weg zum Ziel und prüft das Ergebnis. Ist ein vorgesehener Dateiname bereits belegt, kann Luma einen Ausweichnamen wählen. Die erlaubten Aktionen beschränken sich auf lokale Projektaufgaben.
- **F9** öffnet [Web](Kernel/Browser.md). Mit **F7** im Browser lässt sich [eingebettetes JavaScript](Kernel/JavaScript.md) für das aktuelle Dokument freigeben. Ein lokaler Beispielzähler funktioniert auch offline. Für umfangreiche Webanwendungen reichen die unterstützten Sprach- und HTML-Funktionen noch nicht aus.
- [HTTPS](Kernel/HTTPS.md) funktioniert über [VirtIO-Ethernet](Kernel/Netzwerk.md) mit TLS 1.3 und einem vorab festgelegten öffentlichen Serverzertifikat für genau einen Host und Port. Es gibt keinen allgemeinen Zertifikatsspeicher. HTTP bleibt unverschlüsselt, auch über das separat getestete [ESP-AT-Modul](Kernel/wifi/README.md) mit simulierter Gegenstelle. Nur Testdaten verwenden.
- Das einfarbige [Higgsfield-Logo](Desktop/LumaOS.svg) erscheint in der Titelleiste und auf dem [simulierten Apple-Startbildschirm](Kernel/apple/Start-QEMU.png).

**Bestehende Daten** bleiben beim Umstieg erhalten. Das verschlüsselte Laufwerk aus 0.6 wird unverändert weiterverwendet. Der Starter übernimmt beim ersten regulären Start ein vorhandenes 0.5- oder 0.4-Abbild als Kopie in `Kernel/data/LumaFS-0.6.img`. Das alte Original bleibt im Klartext auf dem Host. Vor dem Umstieg die vorige VM beenden. Die [Hinweise zu Sicherung und Verschlüsselung](Kernel/LumaFS.md) erklären die Grenzen und das Vorgehen bei Fehlern.

## Eigene Gewichte laden

Ohne Modellpfad verwendet LumaOS das selbst trainierte deutsche Modell mit 65.760 Parametern. Mit einer passenden lokalen GGUF-Datei startet die VM ohne erneuten Build. Die Beispiele verwenden den Ordner `Kernel`. Beide Oberflächen nutzen dasselbe Laufwerk und werden nacheinander gestartet.

```sh
python3 -B desktop.py --model /pfad/zum/modell.gguf --tokens 8
python3 -B launch.py --model /pfad/zum/modell.gguf --tokens 8
```

Der [Decoder](Kernel/llm/README.md) unterstützt einzelne GGUF-v3-Dateien für dichte Llama-Modelle mit passendem Tokenizer. Die getesteten TinyLlama-Varianten Q4_0 und Q4_K_M sowie Stories15M Q8_0 sind separat erhältlich. Die externen Modelldateien bleiben außerhalb des Repositorys. Der Gast startet standardmäßig ohne Netzwerkkarte.

Der Decoder verteilt die Matrixzeilen einer GGUF-Anfrage auf vier Kerne. `--cores 1` schaltet auf den seriellen Vergleich um. Das [Prüfprotokoll](Kernel/Pruefprotokoll.txt) enthält den Vergleich der beiden Modi mit Stories15M Q8_0 und acht Ausgabetokens. Modellimport und VM-Start gehören nicht zur Decoderzeit. Die Messung gilt für den simulierten Cortex-A72.

## Was heute läuft

| Bereich | Geprüft in 0.8 |
|---|---|
| Systemagent | Ein eigener EL0-Prozess erkennt lokale Aufträge und plant Projektziele per Breitensuche. Der Kernel führt definierte Aktionen aus. Freie Fragen gehen an einen separaten Modellprozess. |
| Browser | Eigener Parser, Textlayout, Links und Verlauf im sechsten Schutzraum. Interne Seiten, LumaFS, HTTP, HTTPS mit Zertifikatsbindung und ein Teil von JavaScript. |
| Netzwerk | VirtIO-Netz, ARP, IPv4, DNS, TCP und HTTP. Separater PL011-Treiber für ein ESP-AT-WLAN-Modul mit simuliertem Verbindungstest. |
| Desktop | Sechs isolierte Apps mit dynamischen Fenstergrößen auf drei Arbeitsflächen. Eigene Maus- und Tastaturtreiber für VirtIO. |
| Lokale Inferenz | ARM-NEON-Rechenpfade für quantisierte Gewichte. Ein eigener Nur-Lese-Treiber lädt volle GGUF-Sektoren direkt in den reservierten Speicher. Der Test mit synthetischen Gewichten überschreitet die 4-GiB-Grenze. |
| Schutzräume | Jede App hat eigene Seitentabellen, private Daten und einen eigenen Stack. Der [Fenstermanager](Kernel/desktop/service.rs) prüft Zeichenaufträge und vermittelt Datei- und Modellzugriffe nach Absender. |
| LumaFS | XChaCha20-Poly1305 schützt Verzeichnisdaten und Inhalte. Der Test schreibt, kopiert und liest eine Datei mit 120 MiB nach einem Neustart. |
| Mehrkernbetrieb | Vier virtuelle CPUs mit lokalen Timern und Warteschlangen führen im Test 16 Prozesse mit insgesamt 64 Threads aus. |
| Isolation und Nachrichten | Private Seitentabellen, begrenzte Heaps und ein widerrufbarer Kanal. Zwei Prozesse übertragen im Test 1.024 Werte in Reihenfolge. |
| Modellspeicher | Ein eigener 4-GiB-Pool liefert Blöcke von 2 MiB. Zwei Prozesse lesen im Speichertest dieselben 6 MiB synthetischer Gewichte in einem virtuellen 8-GiB-Fenster. |

## Prüfen

Die Tests im Verzeichnis `Kernel` nutzen temporäre Laufwerke. Für `test_https.py` werden zusätzlich Node.js und `openssl` mit `-addext` als unabhängige Testgegenstelle und zum Erzeugen temporärer Zertifikate benötigt. Die Testdatei für GGUF wird im ignorierten Buildverzeichnis neu angelegt. Der Generator überschreibt keine vorhandene Datei.

```sh
python3 -B verify.py --boot
python3 -B test_scheduler.py
python3 -B desktop.py --check
python3 -B test_vault.py --large
python3 -B llm/gguf_check.py --fixture build/test.gguf
python3 -B test_gguf.py build/test.gguf Hi --tokens 2 --expect 'gelb gelb'
python3 -B test_system.py --fixture build/test.gguf
python3 -B test_agent.py --fixture build/test.gguf
python3 -B test_agent_plan.py --desktop --fixture build/test.gguf
python3 -B test_javascript.py
python3 -B test_https.py
python3 -B test_network.py
python3 -B test_browser.py
python3 -B test_wlan.py
python3 -B llm/fault_check.py
python3 -B ../Desktop/mark.py --check
sh apple/build.sh
python3 -B apple/test.py
python3 -B apple/wlan/check.py
```

## Entwicklungsstand

Die Plattform ist ein virtuelles ARM64-Board mit vier CPUs und 8 bis 15 GiB Gast-RAM je nach Modellgröße. Der GGUF-Lader akzeptiert bis zu 8 GiB. Für den Kontext bleiben maximal 192 Positionen und für die Antwort bis zu 64 neue Tokens. Der Decoder setzt ASCII-Text fort. Chat-Vorlagen und ein Modellwechsel im laufenden Betrieb stehen aus. Die Oberfläche wartet während der Inferenz. Unter QEMU können schon kurze Fortsetzungen einige Zeit benötigen.

LumaFS unterstützt 255 eigene Einträge, 42 je Ordner und 15 ASCII-Zeichen je Name. Der Editor bearbeitet Texte bis 4.096 Bytes. Für größere Dateien bis 120 MiB stehen die schreibgeschützte Vorschau sowie Import und Export bereit. Das verschlüsselte Laufwerk hat ein eigenes Format. Die Lesetests mit macOS und Linux betreffen das frühere exFAT-Profil.

Die mitgelieferten Anwendungen werden beim Build eingebettet. Eine freie App-Installation, der direkte Start auf physischer Hardware und eine unabhängige Sicherheitsprüfung stehen aus. Für die eigene Kryptografie sind die [Tests und Grenzen](Kernel/crypto/README.md) dokumentiert. Vor dem Einsatz mit sensiblen Daten ist eine unabhängige Prüfung nötig.

Der [Systementwurf](Systementwurf.md) beschreibt den weiteren Ausbau. Die [Agentenkonsole im Browser](Agentenkonsole.html) ist eine getrennte Offline-Demo.

Weitere Entwürfe behandeln [Speicher und Threading](Speicher-und-Threading.md), [isolierte Modelle](LLM-Sandbox.md), [Agentenrechte](Schutzraeume-und-Agentenkonsole.md), [Datenschutz](Systemagent-und-Datenschutz.md), [Desktop und Geräte](Desktop-und-Modelle.md), [Systemanwendungen](Browser-und-Systemapps.md) und die [App-Werkstatt](App-Werkstatt.md).

## Mitwirken

Der aktuelle eigene Programmcode steht unter [GNU GPL Version 3](LICENSE) (`GPL-3.0-only`). Für Beiträge, künftige Netzwerkdienste und den offiziellen App-Katalog gelten die [Projektrichtlinien](CONTRIBUTING.md). Die Herkunft der Desktopgrafik ist [separat dokumentiert](Desktop/README.md).
