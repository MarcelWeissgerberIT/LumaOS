# LumaOS 0.7

LumaOS ist ein experimentelles ARM64-Betriebssystem für Entwickler und Nutzer lokaler KI-Agenten. Luma überwacht auf Wunsch einen Projektordner und legt bei Änderungen selbstständig neue Versionen an. Ein lokales Sprachmodell kann Entwürfe direkt in LumaFS speichern. Der eigene Textbrowser öffnet HTML-Dateien und kleine HTTP-Seiten. Der Rust-Kernel, seine Treiber, die Apps und der Decoder laufen ohne externe Bibliotheken.

![Aufnahme aus dem laufenden ARM64-Gast. Links überwacht Luma das Projekt Aurora. Rechts ist die interne Startseite im Textbrowser geöffnet.](Desktop/LumaOS-0.7.png)

[Systemagent](Kernel/Agent.md) · [Browser](Kernel/Browser.md) · [VirtIO-Netz](Kernel/Netzwerk.md) · [WLAN](Kernel/wifi/README.md) · [Desktop](Desktop/README.md) · [GGUF und Training](Kernel/llm/README.md) · [LumaFS](Kernel/LumaFS.md) · [Kernel](Kernel/README.md) · [Prüfprotokoll](Kernel/Pruefprotokoll.txt)

## Ausprobieren

Auf dem Entwicklungsrechner werden eine POSIX-Shell, Rust Nightly vom 1. März 2025 mit rust-lld, der Clang-Assembler, Python 3.9 oder neuer und QEMU mit AArch64-Systememulation benötigt. Für das Grafikfenster benötigt QEMU ein grafisches Ausgabeprogramm. Mit vorhandenem rustup und den übrigen Werkzeugen im Suchpfad genügen folgende Schritte aus dem Projektordner.

```sh
rustup toolchain install nightly-2025-03-01 --profile minimal
cd Kernel
sh build.sh
python3 desktop.py
```

1. Im Terminal eine **neue Passphrase** für das verschlüsselte LumaFS-Laufwerk festlegen. Beim nächsten Start wird sie wieder benötigt. Es gibt keine Rücksetzfunktion.
2. Im QEMU-Fenster `projekt Aurora` eingeben und Enter drücken. Luma legt den Ordner an, erstellt darin `Plan.txt` und zeigt den Ordner in der Dateien-App. Die Datei auswählen, öffnen und mit **Strg+S** speichern.
3. **F5** öffnet Luma. **F8** zeigt den aktuellen Systemzustand. Für eine Frage **Leeren** wählen und `Was ist ein Kernel?` eingeben. Die Pfeile in der Titelleiste ordnen zwei Fenster nebeneinander an.
4. QEMU beenden. Im selben Verzeichnis `sh Start.command` starten und das Laufwerk entsperren. Mit `lies Aurora/Plan.txt` die gespeicherte Fassung im Terminal lesen. `hilfe` zeigt die Aufträge, `ende` öffnet den Kernelmonitor und Strg+C beendet QEMU.

### Neue Funktionen ausprobieren

- **Agent** · Nach `projekt Aurora` mit F5 zu Luma wechseln, **Leeren** wählen und `wache Aurora` eingeben. Sobald die erste Kopie fertig ist, `notiz Aurora/Skizze.txt Eine Idee` ausführen. `aufgaben` zeigt die neueste Sicherung an. F10 oder `stopp` beendet den Auftrag. Pro Auftrag legt Luma höchstens vier Versionen auf demselben Laufwerk an.
- **Lokale KI** · `entwurf Antwort.txt Was ist ein Kernel?` plant einen Textentwurf. Nach der Fertigmeldung zeigt `lies Antwort.txt` den gespeicherten Text. Ein bereits belegter Name bleibt geschützt.
- **Web** · F9 öffnet `luma://start`. Über F4 lassen sich eigene `.html`-Dateien mit bis zu 8.192 Bytes öffnen. Der Browser liest einen Teil von HTML und führt keine Skripte aus.
- **Netzwerk** · Für ein Testnetz entweder `python3 desktop.py --network` mit VirtIO-Ethernet oder `--wifi-serial GERÄTEPFAD` mit einem ESP32 und passender ESP-AT-Firmware verwenden. Der WLAN-Treiber wurde an einer simulierten Gegenstelle geprüft. Funkbetrieb und internes Mac-WLAN sind ungetestet bzw. noch nicht implementiert. **HTTP ist unverschlüsselt.** Der Browser unterstützt kein HTTPS. Keine Zugangsdaten oder privaten Inhalte im Browser verwenden.

**Bestehende Daten** bleiben beim Umstieg erhalten. Das verschlüsselte Laufwerk aus 0.6 wird unverändert weiterverwendet. Der Starter übernimmt beim ersten regulären Start ein vorhandenes 0.5- oder 0.4-Abbild als Kopie in `Kernel/data/LumaFS-0.6.img`. Das alte Original bleibt im Klartext auf dem Host. Vor dem Umstieg die vorige VM beenden. Die [Hinweise zu Sicherung und Verschlüsselung](Kernel/LumaFS.md) erklären die Grenzen und das Vorgehen bei Fehlern.

## Eigene Gewichte laden

Ohne Modellpfad verwendet LumaOS das selbst trainierte deutsche Modell mit 65.760 Parametern. Mit einer passenden lokalen GGUF-Datei startet die VM ohne erneuten Build. Die Beispiele verwenden den Ordner `Kernel`. Beide Oberflächen nutzen dasselbe Laufwerk und werden nacheinander gestartet.

```sh
python3 -B desktop.py --model /pfad/zum/modell.gguf --tokens 8
python3 -B launch.py --model /pfad/zum/modell.gguf --tokens 8
```

Der [Decoder](Kernel/llm/README.md) unterstützt einzelne GGUF-v3-Dateien für dichte Llama-Modelle mit passendem Tokenizer. Die getesteten TinyLlama-Varianten Q4_0 und Q4_K_M sowie Stories15M Q8_0 sind separat erhältlich. Die externen Modelldateien bleiben außerhalb des Repositorys. Der Gast startet standardmäßig ohne Netzwerkkarte.

Der Decoder verteilt die Matrixzeilen einer GGUF-Anfrage auf vier Kerne. `--cores 1` schaltet auf den seriellen Vergleich um. Mit Stories15M Q8_0 und acht Ausgabetokens sank der Median der Decoderzeit im [Prüflauf](Kernel/Pruefprotokoll.txt) von 742 auf 221 ms. Die Texte waren identisch. Jede Variante lief nach dem Aufwärmen sechsmal unter QEMU auf dem simulierten Cortex-A72. Modellimport und VM-Start sind darin nicht enthalten. Die Messung gilt für diesen Versuchsaufbau.

## Was heute läuft

| Bereich | Geprüft in 0.7 |
|---|---|
| Systemagent | Ein eigener EL0-Prozess erkennt lokale Aufträge. Der Kernel führt definierte Aktionen aus. Freie Fragen gehen an einen separaten Modellprozess. |
| Browser | Eigener Parser, Textlayout, Links und Verlauf im sechsten Schutzraum. Interne Seiten, LumaFS und HTTP mit ausdrücklicher Bestätigung. |
| Netzwerk | VirtIO-Netz, ARP, IPv4, DNS, TCP und HTTP. Separater PL011-Treiber für ein ESP-AT-WLAN-Modul mit simuliertem Verbindungstest. |
| Desktop | Sechs isolierte Apps mit dynamischen Fenstergrößen auf drei Arbeitsflächen. Eigene Maus- und Tastaturtreiber für VirtIO. |
| Lokale Inferenz | ARM-NEON-Rechenpfade für quantisierte Gewichte. Ein eigener Nur-Lese-Treiber lädt volle GGUF-Sektoren direkt in den reservierten Speicher. Der Test mit synthetischen Gewichten überschreitet die 4-GiB-Grenze. |
| Schutzräume | Jede App hat eigene Seitentabellen, private Daten und einen eigenen Stack. Der [Fenstermanager](Kernel/desktop/service.rs) prüft Zeichenaufträge und vermittelt Datei- und Modellzugriffe nach Absender. |
| LumaFS | XChaCha20-Poly1305 schützt Verzeichnisdaten und Inhalte. Der Test schreibt, kopiert und liest eine Datei mit 120 MiB nach einem Neustart. |
| Mehrkernbetrieb | Vier virtuelle CPUs mit lokalen Timern und Warteschlangen führen im Test 16 Prozesse mit insgesamt 64 Threads aus. |
| Isolation und Nachrichten | Private Seitentabellen, begrenzte Heaps und ein widerrufbarer Kanal. Zwei Prozesse übertragen im Test 1.024 Werte in Reihenfolge. |
| Modellspeicher | Ein eigener 4-GiB-Pool liefert Blöcke von 2 MiB. Zwei Prozesse lesen im Speichertest dieselben 6 MiB synthetischer Gewichte in einem virtuellen 8-GiB-Fenster. |

## Prüfen

Die Tests im Verzeichnis `Kernel` nutzen temporäre Laufwerke. Die Testdatei für GGUF wird im ignorierten Buildverzeichnis neu angelegt. Der Generator überschreibt keine vorhandene Datei.

```sh
python3 -B verify.py --boot
python3 -B desktop.py --check
python3 -B test_vault.py --large
python3 -B llm/gguf_check.py --fixture build/test.gguf
python3 -B test_gguf.py build/test.gguf Hi --tokens 2 --expect 'gelb gelb'
python3 -B test_system.py --fixture build/test.gguf
python3 -B test_agent.py --fixture build/test.gguf
python3 -B test_network.py
python3 -B test_browser.py
python3 -B test_wlan.py
python3 -B llm/fault_check.py
```

## Entwicklungsstand

Die Plattform ist ein virtuelles ARM64-Board mit vier CPUs und 8 bis 15 GiB Gast-RAM je nach Modellgröße. Der GGUF-Lader akzeptiert bis zu 8 GiB. Für den Kontext bleiben maximal 192 Positionen und für die Antwort bis zu 64 neue Tokens. Der Decoder setzt ASCII-Text fort. Chat-Vorlagen und ein Modellwechsel im laufenden Betrieb stehen aus. Die Oberfläche wartet während der Inferenz. Unter QEMU können schon kurze Fortsetzungen einige Zeit benötigen.

LumaFS unterstützt 255 eigene Einträge, 42 je Ordner und 15 ASCII-Zeichen je Name. Der Editor bearbeitet Texte bis 4.096 Bytes. Für größere Dateien bis 120 MiB stehen die schreibgeschützte Vorschau sowie Import und Export bereit. Das verschlüsselte Laufwerk hat ein eigenes Format. Die Lesetests mit macOS und Linux betreffen das frühere exFAT-Profil.

Die mitgelieferten Anwendungen werden beim Build eingebettet. Eine freie App-Installation, der direkte Start auf physischer Hardware und eine unabhängige Sicherheitsprüfung stehen aus. Für die eigene Kryptografie sind die [Tests und Grenzen](Kernel/crypto/README.md) dokumentiert. Vor dem Einsatz mit sensiblen Daten ist eine unabhängige Prüfung nötig.

Der [Systementwurf](Systementwurf.md) beschreibt den weiteren Ausbau. Die [Agentenkonsole im Browser](Agentenkonsole.html) ist eine getrennte Offline-Demo.

Weitere Entwürfe behandeln [Speicher und Threading](Speicher-und-Threading.md), [isolierte Modelle](LLM-Sandbox.md), [Agentenrechte](Schutzraeume-und-Agentenkonsole.md), [Datenschutz](Systemagent-und-Datenschutz.md), [Desktop und Geräte](Desktop-und-Modelle.md), [Systemanwendungen](Browser-und-Systemapps.md) und die [App-Werkstatt](App-Werkstatt.md).

## Mitwirken

Der aktuelle eigene Programmcode steht unter [GNU GPL Version 3](LICENSE) (`GPL-3.0-only`). Für Beiträge, künftige Netzwerkdienste und den offiziellen App-Katalog gelten die [Projektrichtlinien](CONTRIBUTING.md). Die Herkunft der Desktopgrafik ist [separat dokumentiert](Desktop/README.md).
