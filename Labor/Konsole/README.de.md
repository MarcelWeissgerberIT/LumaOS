# LumaOS · Agentenkonsole auf dem Entwicklungsrechner

[English](README.md) · Deutsch

Diese eigenständige Simulation ist vom Kernel getrennt. Sie enthält eine gemeinsame, in Rust geschriebene Entscheidungslogik, einen nativen Terminalzugang und eine Offline-Oberfläche mit eingebettetem WebAssembly. Für den Host verwendet sie die Rust-Standardbibliothek. Die grafische Demo verwendet den Browser des Entwicklungsrechners. Keine dieser Komponenten wird in das Kernelabbild gelinkt.

## Ausprobieren

Die Datei [Agentenkonsole.html](../../Agentenkonsole.html) aus dem Projektverzeichnis lokal in einem Browser öffnen. Die grafischen Ansichten und das integrierte Terminal teilen sich den Sitzungszustand. Für die eigenständige Terminalanwendung den Quelltext wie unten beschrieben kompilieren. Jeder Start beginnt mit einer neuen Sitzung auf Englisch.

Im Browser wechselt die Sprachauswahl im Kopfbereich zwischen **English** und **Deutsch**. Beide Terminalfassungen verstehen `lang de` und `lang en`. Die Sitzung, Zählerstände und offenen Freigaben bleiben beim Wechsel erhalten. Bereits angezeigte Terminalausgaben und Protokolleinträge behalten ihre ursprüngliche Sprache. Mit „Neu starten“ im Browser wird die Sitzung zurückgesetzt, die ausgewählte Sprache bleibt dabei erhalten.

| Ansicht | Befehle der Demo |
|---|---|
| Systemagent | `diagnose`, `preview`, dann `send 23` oder `deny 23`. Mit `stop system` stoppen |
| Projekt | `inspect 17`, `allow 17`, `inspect 18`, dann `allow 18` oder `deny 18`. Mit `stop atlas` abbrechen |
| Browser | Lokale Beispieldatei, Handbuchseite als statisches Beispiel und App-Werkstatt. Die simulierte Dateiversion folgt der Projektentscheidung |
| App-Werkstatt | `app new Tests`, `app preview`, `app add`, `app install`, `app open`, `app add`, `app close`, `app open`, `app remove` |
| Protokoll | `status`, `audit`, `help`. Der native Prozess unterstützt zusätzlich `exit` |

Es gibt keine echte Inferenz, keine Steuerung des Hosts, keine Webabrufe und keine automatische Erkennung personenbezogener Daten. Die Rollen, Platzhalter und Dialoge sind für fest vorgegebene erfundene Beispieldaten definiert. Das Protokoll hält höchstens 64 Ereignisse im Arbeitsspeicher. Es ist kein manipulationssicheres Auditprotokoll. Die Demo ist keine Sicherheitsgrenze.

## Texte bearbeiten

Die Rust-Texte für Terminal und WebAssembly stehen in [locales/en.inc](locales/en.inc) und [locales/de.inc](locales/de.inc). Der Compiler prüft die benannten Platzhalter beider Sprachen. In der Hilfe die Schreibweise der Befehle beibehalten.

Die grafische Oberfläche nutzt [locales/web.en.json](locales/web.en.json) und [locales/web.de.json](locales/web.de.json). Bei einem fehlenden deutschen Eintrag ersetzt der Packschritt diesen durch die englische Fassung. Die Ansichten werten die Ausgaben von `system` und `app status` zeilenweise aus. Überschriften und Meldungen des Systemagenten deshalb einzeilig lassen. Nach Änderungen an den Rust-Texten beide Fassungen neu bauen. Für Änderungen an den JSON-Dateien genügt der letzte Packschritt.

## Bauen

Im Quellverzeichnis mit einem aktuellen Rust-Compiler ausführen. Getestet mit rustc 1.100.1 auf ARM64 unter macOS. Für den Neubau der Browserfassung werden zusätzlich das Ziel `wasm32-unknown-unknown` des Host-Compilers und Python 3 benötigt. Der letzte Schritt ersetzt die HTML-Datei im Projektverzeichnis. Die Browserfassung lässt sich ohne Server nutzen.

```sh
rustc --edition 2021 --test main.rs -o tests
./tests
rustc --edition 2021 -O main.rs -o Agentenkonsole
./Agentenkonsole
rustc --edition 2021 --target wasm32-unknown-unknown --crate-type cdylib \
  -C opt-level=z -C panic=abort -C strip=symbols web.rs -o console.wasm
python3 pack.py console.wasm ../../Agentenkonsole.html
```

Die Browserfassung verwendet das WebAssembly-Modul ohne importierte Hostfunktionen. Die Oberfläche besteht aus Text und Bedienelementen. Icons und andere spätere grafische Assets sind Higgsfield vorbehalten.
