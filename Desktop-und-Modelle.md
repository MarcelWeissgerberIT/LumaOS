# LumaOS · Desktop, WLAN und lokale Modelle

Die [Desktop-Aufnahme](Desktop/LumaOS-0.9.5.png) zeigt den laufenden Gast. [LumaOS 0.9.9](Kernel/README.md) hat einen [bedienbaren Desktop](Desktop/README.md) mit drei Arbeitsflächen, sechs isolierten Apps, einem [lokalen Klassifikator](Kernel/Intent.md) und einem [Systemagenten](Kernel/Agent.md) mit Unterstützung für [lokale GGUF-Dateien](Kernel/llm/README.md). Der [erste WLAN-Treiber](Kernel/wifi/README.md) spricht ein serielles ESP-AT-Modul an. Mit [Mac-WLAN](Kernel/Mac-WLAN.md) kann die VM über das verbundene WLAN des Hosts kommunizieren. Das [N1-Profil für den Mac](Kernel/apple/wlan/README.md) erkennt die WLAN-Komponenten. Funkbetrieb und automatischer Modelldownload stehen aus.

**Anforderungen an das Rust-Betriebssystem.** Auf jedem unterstützten Gerät sollen Entwickler und erfahrene Agentennutzer sehen, welcher Prozess gerade arbeitet, welche Daten er verwenden darf und ob etwas das Gerät verlässt. Die folgenden Funktionen sind geplant.

## Ein Desktop für parallele Projekte

Eine schmale, vom System gezeichnete Zeile zeigt die aktuelle Arbeitsfläche, aktive Agenten und erlaubte Verbindungen. Ein Beispiel ist `Kernel   ·   Atlas rechnet   ·   Iris wartet   ·   Ausgänge gesperrt`. Ein Tastendruck öffnet dazu das lokale Protokoll mit Auftrag, Werkzeug und geltender Regel. Der restliche Bildschirm gehört der Arbeit.

Arbeitsflächen lassen sich benennen, anordnen und auf mehrere Monitore verteilen. Jede merkt sich Fenster, Fokus und Teilung. Der Wechsel zwischen „Entwicklung“, „Prüfung“ und „Betrieb“ verändert keine Rechte. Auf einem kleinen Bildschirm bleibt die aktive Aufgabe im Vordergrund. Auf Geräten ohne Bildschirm stehen Modellverwaltung, WLAN und [Agentenkonsole](Schutzraeume-und-Agentenkonsole.md) im Terminal bereit.

| Vorgeschlagene Tasten | Funktion |
|---|---|
| `System + 1…9` | Arbeitsfläche wählen |
| `System + Umschalt + 1…9` | Aktives Fenster verschieben |
| `System + Leertaste` | Lokale Befehle, Modelle und WLAN durchsuchen |
| `System + A` | Agenten, Rechte und laufende Aufträge anzeigen |
| `System + Esc` | Ausgänge sperren und laufende Übertragungen abbrechen |

Alle Tasten sind neu belegbar. Fokus, Status und Fehler bleiben bei hoher Vergrößerung und ohne Farberkennung lesbar. Die Gestaltung folgt einer eigenen Typografie, ruhigen Flächen und einer einzigen Akzentfarbe. Bestehende Desktops werden nicht kopiert. **Sämtliche späteren Icons und visuellen Assets werden ausschließlich mit Higgsfield erstellt.** Für jedes Asset wird die Herkunft dokumentiert.

## Wer darf handeln?

- **Nutzer.** Legt lokale Rollen, zugelassene Modellquellen und widerrufbare Regeln für ausgehende Aktionen fest. Eine Regel bindet Auftraggeber, Werkzeug, Aktion, Ziel, erlaubte Daten und Gültigkeit aneinander.
- **Systemagent.** Überwacht lokal die Auslastung, organisiert Aufgaben und startet zugelassene lokale Modelle standardmäßig ohne Einzelbestätigungen. Er darf sich keine Rechte erteilen. Senden, Hochladen oder Veröffentlichen im Nutzerauftrag ist nur im Rahmen einer passenden Nutzerregel zulässig. Fehlt sie, bleibt das Ergebnis als lokaler Entwurf erhalten.
- **Projektagenten.** Rollen wie Entwickler und Prüfer erhalten getrennte Projektzugriffe. Jeder Agent, jede Modellinstanz und jedes Werkzeug läuft in einem eigenen Schutzraum. Der Vermittlungsdienst prüft die tatsächliche Identität und den konkreten Auftrag bei jedem Aufruf.

## Vom Modellkatalog zum lokalen Start

1. **Auswählen.** Die lokale Suche zeigt je Rolle passende Modelle mit Herausgeber, Version, Lizenz, Downloadgröße, geschätztem Speicherbedarf und verfügbaren Beschleunigern. Bei knappem Speicher bietet sie eine kleinere Variante an. Die Suche und die Eignungsprüfung laufen vollständig lokal.
2. **Beziehen.** Fehlt das gewählte Modell, lädt ein eigener Download-Dienst es nach der eingerichteten Quellenregel automatisch. Er akzeptiert nur freigegebene Katalogeinträge, etwa [festgelegte Versionen auf Hugging Face](https://huggingface.co/docs/huggingface_hub/en/guides/download) oder einen internen Spiegelserver. Beliebige URLs aus Modellantworten und Weiterleitungen zu unbekannten Zielen sind gesperrt.
3. **Datenschutz.** Der Dienst hat keinen Zugriff auf Prompts, Antworten, Projektdateien, Verlauf oder lokale Suchbegriffe. Vor dem Bezug zeigt das System die Zielserver und die dort sichtbaren Metadaten wie IP-Adresse, Zeitpunkt, Modellkennung, Version und Dateiname an. Bei geschützten Quellen kann der Anbieter die Anfrage einem Konto zuordnen. Siehe dazu die [Datenschutzhinweise von Hugging Face](https://huggingface.co/privacy). Telemetrie bleibt aus.
4. **Prüfen.** Ein isolierter Prüfdienst vergleicht Herkunft, Version, Größe und Prüfsumme jeder Datei mit einem [signierten Katalog](https://theupdateframework.io/docs/metadata/). Er prüft Format, Speichergrenzen und Laufzeitkompatibilität. [Ausführbare Modellbestandteile](https://huggingface.co/docs/hub/en/security-pickle) bleiben gesperrt. Erst nach bestandener Prüfung kann das vollständige Paket starten.
5. **Starten.** Die Laufzeit liest geprüfte Gewichte schreibgeschützt. Sitzungsdaten bleiben privat. Offline starten vorhandene Modelle und geprüfte lokale Importe. Fehlt ein Modell, zeigt das System lokale Alternativen. Es gibt keinen automatischen Wechsel zu einem Cloud-Dienst.

## Native WLAN-Treiber

Der Netzwerkdienst erkennt Adapter, sucht Netze und verwaltet Verbindungen. Zugangsdaten liegen im geschützten Systemdienst. Eine WLAN-Verbindung erteilt Anwendungen keine Netzwerkrechte. Die Hardwarematrix führt pro Gerät Hardware-ID, Revision, Bus, Firmware, nativen Treiber, getestete Funktionen und Freigabestatus.

| Adapterklasse | Prüfung vor Freigabe | Stand dieses Entwurfs |
|---|---|---|
| ESP32 mit ESP-AT über PL011 | Anmelden, HTTP, Fehler und Abmelden | In QEMU mit simulierter Gegenstelle geprüft. Funkversuch steht aus. |
| Integriertes WLAN am Mac mit M5 Max | Gerätezuordnung, Firmware, Speicherisolation, Verbindungsaufbau und Aufwachen | Offen, auch [Asahi führt WLAN hier als TBA](https://asahilinux.org/docs/platform/feature-support/m5/) |
| Interne PCIe- oder SDIO-Adapter | Je Chipsatz und Revision suchen, verbinden, trennen und erneut verbinden | Je Modell zu prüfen |
| USB-WLAN-Adapter | Zusätzlich im Betrieb anstecken und während eines Transfers entfernen | Je Modell zu prüfen |

## Abnahme auf jedem Gerät

- Eine komplette Sitzung einschließlich Modellwechsel, Regelprüfung und Abbruch gelingt allein per Tastatur. Das Verschieben eines Fensters erweitert keine Rechte.
- Ohne Nutzerregel erledigt der Systemagent lokale Aufträge ohne Rückfrage. Ein externer Versand scheitert. Eine passende Regel erlaubt ausschließlich das festgelegte Ziel und die freigegebenen Daten.
- Im Testnetz erscheint keine Markierung aus einer Projektdatei im Downloadverkehr. Ein beschädigtes Paket startet nie. Im Offline-Modus erzeugt die Modellauswahl keine Netzwerkanfrage.
- Nach WLAN-Ausfall bleibt die lokale Sitzung nutzbar. Die Wiederverbindung reaktiviert keine widerrufene Regel. Ein unbekannter Adapter bleibt deaktiviert und wird mit seiner Hardware-ID angezeigt.
