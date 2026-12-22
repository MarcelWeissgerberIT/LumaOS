<img src="Desktop/LumaOS.svg" alt="LumaOS" width="92" height="92">

# LumaOS 0.10.12

[English](README.md) · Deutsch

LumaOS ist ein experimentelles ARM64-Betriebssystem mit eigenem Rust-Kernel. Auf dem Desktop und im Terminal kannst du mit Luma Projekte anlegen und durchsuchen. [LumaFLY](Kernel/LumaFLY.md#deutsch) erkennt Vorlieben und Routinen mit einem lokalen Sprachmodell. Es kann eine Projektübergabe in Dateien, Notizen und Web vorbereiten und bei offenen Aufgaben daran erinnern. Der Standardstart ist offline. Kernel, Treiber, eingebettete Apps, Browser und Modelllaufzeit kommen ohne externe Zielbibliotheken aus.

**[Desktop für Apple Silicon](https://github.com/MarcelWeissgerberIT/LumaOS/releases/download/v0.10.12/LumaOS-0.10.12-Desktop-Mac.zip)** · Öffne die experimentelle Mac-App im automatisch skalierten Vollbild, lege ein [lokales Konto](Kernel/Accounts.md#deutsch) an und sperre LumaOS mit **Strg+Umschalt+L**. Die App benötigt Python und QEMU auf dem Mac. Sie startet als virtuelle Maschine. [Vorschau der Einrichtung](Desktop/FirstRun.png) · [Sperrbildschirm](Desktop/Lockscreen.png)

**Neu in 0.10.12** · In der [Projektübersicht](Kernel/test_zunder_workspace.py) aktualisiert ein Klick auf **Erledigt** den aktiven Filter, drei Karten und die Zusammenfassung. [Zunder](Kernel/Browser.md) berechnet die Darstellung neu, wenn JavaScript eine CSS-Klasse ändert. Bei viel Platz steht die Übersicht mittig, bei wenig Platz rutschen Karten in die nächste Reihe. Das Bild zeigt die lokale Testseite im ARM64-Gast.

![Abgeschlossene Aufgaben in der lokalen Projektübersicht in Zunder](Desktop/Zunder-0.10.12.png)

**F9** öffnet Zunder, **F11** wechselt ins Vollbild. Mit **Strg+S** holst du externe [Stylesheets](Kernel/CSS.md), mit **F8** Bilder und mit **F7** aktivierst du [JavaScript](Kernel/JavaScript.md) für das aktuelle Dokument. Neu sind unter anderem `classList.toggle()`, `className`, `:first-child` und `:nth-child()`. Komplexe Web-Apps können weiterhin unvollständig erscheinen.

Bei [Formularen](Kernel/Forms.md) kannst du mit den Pfeiltasten durch eine Auswahlliste gehen. Prüfe das Ziel vor jedem POST. Zunder hat die öffentlichen Anmeldeseiten von Google und GitHub ohne Eingaben geladen. Die [OAuth-Tests](Kernel/OAuth.md) mit Zustimmung, Weiterleitung zum Dashboard, Profilabruf, Abmeldung und erneuter Anmeldung liefen mit zwei lokalen Testdiensten. **Echte Anmeldungen mit Google- und GitHub-Konten bleiben offen.**

Öffne [Luma Code](Kernel/Code.md#deutsch) mit **Strg+E** und lege unter **Projekt** einen Ordner mit `main.rs` an. Verteile deinen Code auf mehrere Dateien und starte ihn mit dem [eigenen Compiler für eine Rust-Teilmenge](Kernel/Rust.md). Git erfasst den ganzen Ordner. [GitHub-Transfer](Kernel/Code.md#github) nutzt bei geschlossener VM Git auf dem Mac.

![Rust-Quelltext in Luma Code](Desktop/LumaCode-Rust.png)

Ab der Mac-App 0.10.2 genügt der signierte Gastkernel über [System → Updates](Kernel/update/README.md#deutsch). Bei älteren Versionen brauchst du die vollständige Mac-App für Netzadapter und Stammzertifikate. Sichere vor dem Wechsel bei beendeter VM den gesamten LumaOS-Ordner in Application Support.

![Updates auf einem 16:10-Desktop in QEMU](Desktop/Updates-0.10.png)

**[0.9.9 für das MacBook Air M4](https://github.com/MarcelWeissgerberIT/LumaOS/releases/tag/v0.9.9)** · Der [Starttest](Kernel/apple/RAM-System.md#deutsch) läuft in QEMU vom Einschalten bis zur [LumaOS-Begrüßung](Kernel/apple/PowerOn-QEMU.png). Der Gast benötigt dabei keine macOS-Anmeldung. **Der physische Kaltstart auf dem Air ist offen.** Das Paket enthält keinen Installer. [Offene Gerätetests](Kernel/apple/Hardwaretests-0.9.9.md#deutsch)

Auf dem Air prüft `./LumaCheck --lang de --startup` die interne SSD lesend auf eine separate LumaOS-Volumegruppe. Ein Treffer belegt keine Startfreigabe. Mit `--keyboard` prüfst du den Gerätebaum. Am zweiten Mac zeigt `--usb` nur die Modellkennung. [Anleitung zu LumaCheck](Kernel/apple/check/README.md#deutsch)

Öffne [Luma Pulse](Kernel/LumaPulse.md#deutsch) mit **Strg+P**. Die [Kurven](Desktop/LumaPulse.png) zeigen CPU-Auslastung, Belegung des Gast-RAMs und lokale KI-Aktivität. Unter [Geräte](Desktop/LumaPulse-Devices.png) (**G**) oder mit `pulse hardware` im Terminal siehst du die Speicheraufteilung sowie Netzwerk- und Laufwerksaktivität. Bei fehlenden Hardwarezählern zeigen GPU und NPU „Nicht verfügbar“. Wähle unter **Verlauf** oder **Details** eine Desktop-App aus, um sie zu [beenden oder neu zu starten](Desktop/LumaPulse-Action.png). Unter **Details** findest du die einzelnen Kerne, die Modellgeschwindigkeit und Warnungen von LumaFLY. Im Terminal gibt es `pulse live` und `pulse history`. LumaFLY kann hängende Apps mit dem vorherigen Fensterzustand neu starten. Zeige oben auf eine andere Arbeitsfläche für eine [Vorschau](Desktop/WorkspacePreview.png) ohne Dokumenttexte.

Drücke in Pulse **P** für [privaten RAM und Geräteaktivität pro Prozess](Desktop/LumaPulse-Resources.png). Mit **T** wechselst du zwischen Datenraten und Summen seit dem Prozessstart. Im Terminal zeigt `pulse resources live` die laufenden Werte. Bei anhaltender Last verkleinert LumaFLY die Arbeitsschritte der Datenbank im Hintergrund und zeichnet Pulse seltener neu. `pulse optimize` zeigt den aktuellen Status.

Probiere [LumaDB 1.2](Kernel/LumaDB.md#deutsch) mit `db put Atlas.status Entwurf`, `db get Atlas.status` und `db stats` in Luma aus. Das verschlüsselte Log wächst auf bis zu 2.097.152 Einträge und wird im Hintergrund verdichtet. Während der Kopie und Prüfung kannst du lesen und schreiben. Mit `db maintenance` prüfst du den Fortschritt. Das Log enthält auch LumaFLYs Erinnerungen und [private App-Zustände](Kernel/LumaDB-Apps.md#deutsch). Mit der [lokalen Vektorsuche](Kernel/LumaDB-Search.md) findest du verwandte Einträge. **System → Mein Gerät** zeigt die aktuelle Belegung. Die [Leistungsmessungen](Kernel/LumaDB.md#foreground-latency) zeigen die Antwortzeiten während der Verdichtung von zwei Millionen Einträgen.

[Desktop und Logo](Desktop/README.md) · [Systemagent](Kernel/Agent.md) · [Zunder](Kernel/Browser.md) · [HTTPS](Kernel/HTTPS.md) · [JavaScript](Kernel/JavaScript.md) · [GGUF](Kernel/llm/README.md) · [LumaFS](Kernel/LumaFS.md) · [Kernel](Kernel/README.md) · [ARM64-Apps](Kernel/linux/README.md) · [Prüfprotokoll 0.9.5](Kernel/linux/Pruefprotokoll-0.9.5.txt) · [Prüfprotokoll 0.9.4](Kernel/linux/Pruefprotokoll-0.9.4.txt) · [Prüfprotokoll 0.9.3](Kernel/linux/Pruefprotokoll-0.9.3.txt) · [Prüfprotokoll 0.9.2](Kernel/linux/Pruefprotokoll-0.9.2.txt) · [Prüfprotokoll 0.9.1](Kernel/linux/Pruefprotokoll.txt) · [Prüfprotokoll 0.9](Kernel/Pruefprotokoll.txt)

**Auf dem Mac** laufen Desktop und Terminal im virtuellen Vierkern-Rechner von QEMU. `python3 desktop.py --mac-wifi` nutzt auf Wunsch das [bereits verbundene WLAN](Kernel/Mac-WLAN.md). macOS steuert den Funkchip. Die Prüfung der WLAN-Route beim Start bindet die VM nicht dauerhaft an diesen Adapter.

**Separater Apple-Startkern** · Im [Mach-O für Apple Silicon](Kernel/apple/README.md) tauschen zwei unprivilegierte Dienste Nachrichten über getrennte Adressräume aus. Geprüft wurde die Firmware-Übergabe in QEMU. Der [N1-Abgleich](Kernel/apple/wlan/README.md) erkennt das Geräteprofil des M5 Max. Physischer Start, Funkverbindung in eigener Regie und Desktop auf diesem Startpfad stehen aus. Das Abbild ist ausschließlich für Entwicklungstests vorgesehen.

## Sprache wählen

LumaOS enthält sechs [Sprachpakete](Kernel/locales/README.de.md). Der Desktop übernimmt beim ersten Start die erkannte Sprache des Entwicklungsrechners. Das Terminal schlägt sie zur Auswahl vor. Wähle **Deutsch** für die folgenden Beispiele. Englisch ist die Standardsprache des Kernels und die Rückfallsprache bei fehlenden Übersetzungen.

Unter **F3 → Sprache** stehen **English**, **Deutsch**, **[简体中文](Desktop/LumaOS-0.9.5-ZH.png)**, **Français**, **Italiano** und **Suomi** zur Wahl. In Lumas Terminal funktionieren `lang en`, `lang de`, `lang zh`, `lang fr`, `lang it` und `lang fi`. Die Änderung gilt sofort und bleibt für den nächsten Start gespeichert. Für einen einzelnen Start verwende zum Beispiel `--language fr` oder `--language auto`.

Die Tastaturbelegung bleibt QWERTZ. Die chinesische Oberfläche zeigt vereinfachte Schriftzeichen und erwartet englische Befehle. Eine chinesische Eingabemethode fehlt bisher. Bei der App-Suche funktionieren englische Namen in jeder Sprache.

![Sprachwahl im laufenden Gast](Desktop/LumaOS-0.9.5-Sprache.png)

## Ausprobieren

**Vor dem Umstieg die VM beenden und `Kernel/data/LumaFS-0.6.img` vollständig sichern.** Der erste reguläre Start von Desktop oder Terminal [erweitert ältere Laufwerke mit 256 oder 512 MiB automatisch](Kernel/LumaDB-Volumes.md#deutsch), auch wenn du anschließend nur Daten liest. Bewahre das Original für ältere Kernel auf. Das neue Abbild enthält 4 KiB Kopfdaten, 512 MiB LumaFS und zwei Erweiterungen von je 1 GiB für LumaDB. Auf Dateisystemen mit Unterstützung für Sparse-Dateien belegen ungenutzte Bereiche wenig Platz.

Auf dem Entwicklungsrechner werden eine POSIX-Shell, Rust Nightly vom 1. März 2025 mit rust-lld, der Clang-Assembler, Python 3.9 oder neuer und QEMU mit AArch64-Systememulation benötigt. Für das Grafikfenster benötigt QEMU ein grafisches Ausgabeprogramm. Mit vorhandenem rustup und den übrigen Werkzeugen im Suchpfad genügen folgende Schritte aus dem Projektordner.

```sh
rustup toolchain install nightly-2025-03-01 --profile minimal
cd Kernel
sh build.sh
python3 desktop.py
```

1. Im LumaOS-Fenster einen Namen und ein **Passwort** mit mindestens 15 Zeichen festlegen. Bestehende Laufwerke mit der bisherigen Passphrase öffnen und einmalig einen Namen ergänzen. Es gibt keine Rücksetzfunktion.
2. In Luma **Neues Projekt** wählen. `Aurora` an den vorbereiteten Text anfügen und Enter drücken. Luma legt `Aurora/Plan.md` an und öffnet die Dateien neben seiner Antwort.
3. **Luma** in der App-Leiste wählen. `Was steht zu Fragen?` eingeben, mit Enter bestätigen und mit `lies Treffer 1` nachfragen. **F4** öffnet die Dateien, **F5** bringt Luma nach vorn.
4. Zum Wechsel ins Terminal zuerst QEMU beenden. Im selben Verzeichnis `sh Start.command` starten. Nach dem Entsperren zeigt `zeige das Projekt` wieder Aurora. Bei deaktiviertem Projektverlauf zuerst `arbeite mit Aurora` eingeben. `hilfe` zeigt die Aufträge, `ende` öffnet den Kernelmonitor und Strg+C beendet QEMU.

### Mit Markdown schreiben

Lege in Dateien eine Datei namens `Ideen` an. Öffne `Ideen.md`, schreibe `# Projektstart` in die erste Zeile und `- [ ] Vorschau testen` in die zweite. **Vorschau** zeigt die Überschrift und das Kästchen. Mit **Bearbeiten** kommst du zum Quelltext zurück. **Strg+S** speichert die Datei.

![Markdown-Vorschau in Notizen mit Aufgaben, Code und Zitat](Desktop/Markdown.png)

Luma legt Notizen, Pläne, Checklisten und Entwürfe als Markdown an. Mit `notiere Team - [ ] Entwurf lesen` entsteht im aktiven Projekt die Datei `Team.md`. Bestehende Textdateien behalten ihre Namen und Inhalte. Die [Vorschau in Notizen](Desktop/README.md#markdown-in-notizen) unterstützt bearbeitbare Dokumente bis 4.096 Byte. Größere Dateien kannst du seitenweise lesen.

### LumaFLY ausprobieren

<img src="Desktop/LumaFLY-Icon.png" alt="LumaFLY" width="76" height="76">

Ein Klick auf den Kolibri neben Luma öffnet LumaFLY direkt. Mit dem Stern kehrst du in deinen Chat zurück.

Unter **Aufgaben → + Ablauf** kannst du mit **Projektstart** das Projekt `Aurora` anlegen. Speichere in Notizen eine Zeile wie `- [ ] Vorschau testen`. Wähle **Übergabe**, um eine Notiz, eine lokale Webseite und eine Projektkopie zu erstellen. [Einen Ablauf planen und Ergebnisse prüfen](Kernel/LumaFLY.md#app-übergreifende-abläufe).

Gib in Luma zuerst `Mein Arbeitstag beginnt um 08:30` und danach `Ich pruefe werktags die Tickets` ein. LumaFLY kann dich dann montags bis freitags um 08:30 Uhr erinnern. Mit `fly warum` siehst du, wie es die Uhrzeit gewählt hat. Die Erinnerung erfordert keinen Zugriff auf dein Ticketsystem.

Mit **Strg+T** öffnest du [Aufgaben](Desktop/LumaFLY.png) und [Gedächtnis](Desktop/LumaFLY-Gedaechtnis.png). Verlauf und KI-Lernen sind standardmäßig eingeschaltet. `fly lernen aus` beendet das Lernen und pausiert erkannte Routinen. Die [LumaFLY-Anleitung](Kernel/LumaFLY.md#deutsch) erklärt, wie du Vorlieben verwaltest und lokale Sicherungen planst.

### Mit LumaScript eine App erstellen

Öffne **LumaFLY → Aufgaben → LumaScript → Mit KI erstellen**. Schreibe `Ich will heute 30 Seiten lesen und pro Klick jeweils 5 Seiten erfassen.` Gib der App den Namen `Lesetag` und wähle **Erstellen**. Dein Fortschritt bleibt auf dem verschlüsselten Laufwerk gespeichert.

![Lesetracker und Quelltext nach einem Neustart des Gastes](Desktop/LumaScript-Restore.png)

Mit `fly script make Pause Erinnere mich alle 25 Minuten ans Trinken` erstellst du eine Erinnerung. Prüfe die Vorschau und wähle **Einplanen**. Das eingebettete Sprachmodell funktioniert offline und kann Beschreibungen missverstehen. Die [LumaScript-Anleitung](Kernel/LumaScript.md#deutsch) erklärt die unterstützten Programmarten, optionale GGUF-Modelle und tägliche Zähler.

### Eine bestehende App erweitern

Erstelle mit `fly script make Einkauf Ich brauche eine Einkaufsliste` eine eigene App. Gib einen Artikel ein und drücke **Enter**. Wähle im Studio **App erweitern** für `Einkauf` und schreibe `Ergaenze einen Zaehler`. Prüfe den Vorschlag. **Kopie erstellen** übernimmt den gespeicherten Stand. Beide Apps lassen sich unabhängig bedienen. Die [Anleitung](Kernel/LumaScript.md#fenster-öffnen-und-apps-erweitern) zeigt auch Formulare und die vier möglichen Zustandsvariablen.

![Projektformular und Einkaufsliste in zwei eigenen Fenstern im ARM64-Gast](Desktop/LumaScript-Windows.png)

**Sichere ältere Laufwerke vor dem ersten Speichern eines Fensterzustands.** Beim Speichern oder Bestätigen einer Erweiterung ergänzt LumaFS verschlüsselte Metadaten. Ältere Kernel können das erweiterte Abbild nicht mehr öffnen.

### Desktop in 0.9.5

Drücke **Strg+Leertaste** und tippe `da`, um **Dateien** zu finden. **Enter** öffnet die App und **G** wechselt zwischen Liste und [Raster](Desktop/LumaOS-0.9.5-Raster.png). Ziehe ein Fenster an den linken oder rechten Bildschirmrand, um Platz für ein zweites zu machen. **F3** öffnet die Systemeinstellungen. Unter [Darstellung](Desktop/LumaOS-0.9.5-System.png) kannst du für die laufende Sitzung den Hintergrund und den Glaseffekt ändern.

Die [Desktop-Anleitung](Desktop/README.md) erklärt alle sechs Apps. Öffne [Desktop/Vergleich.html](Desktop/Vergleich.html) nach dem Herunterladen lokal im Browser, um die Bildschirmaufnahmen vor und nach der Überarbeitung zu vergleichen.

### Neu in 0.9.5 · Mit Codex im Projekt arbeiten

Die [Projektshell](Kernel/linux/Codex.md#projektshell) läuft in einem eigenen LumaOS-Gast. Du kannst sie direkt bedienen oder der originalen Codex CLI als Werkzeug anbieten. Nach `sh build.sh` lässt sich das LumaOS-Repository selbst aus dem Verzeichnis `Kernel` offline untersuchen.

```sh
python3 -B codex.py shell --project "$(cd .. && pwd)" --git
```

Projektauswahl prüfen und mit `ja` freigeben. Dann beispielsweise `git status --short`, `find Kernel/linux/shell` oder `cat Kernel/linux/shell/start.S` eingeben. `exit` beendet die Sitzung. Ohne `--git` funktioniert die Shell auch mit einem normalen Ordner. Ohne `--write` bleibt jede Datei schreibgeschützt.

Nach der [Codex-Installation und Anmeldung](Kernel/linux/Codex.md#erster-start) kannst du der CLI einen eigenen Auftrag geben. Wähle dafür ein unkritisches Testprojekt mit vorhandener `README.md`.

```sh
python3 -B codex.py agent --online --project /pfad/zum/projekt --git --write README.md
```

Als Beispiel eignet sich „Prüfe mit lsh den Git-Status, ergänze README.md um eine Zeile zum Projektaufbau und zeige den Unterschied.“ Der Auftrag und die relativen Schreibpfade gehen an OpenAI. Vor jedem Befehl siehst du die genaue Eingabe. Mit `ja` erlaubst du die Ausführung und die Übermittlung der Ausgabe. Erst nach der Sitzung entscheidest du anhand eines Diffs über jede geänderte Datei. Inhalte sind für den Dienst lesbar. Es können Kosten entstehen.

**Umfang** · Bis zu 1.024 UTF-8-Dateien mit insgesamt 16 MiB, höchstens 64 KiB je Datei. Git vergleicht ausschließlich die ausgewählten Texte. Die Git-Funktionen im Gast sind lesend. Der Kernel und `lsh` verwenden keine externen Zielbibliotheken. Der Starter auf dem Entwicklungsrechner prüft die Projektdateien und liest Git-Daten mit der Python-Standardbibliothek.

**[Prüfergebnis](Kernel/linux/Pruefprotokoll-0.9.5.txt)** · Die unveränderte CLI führte über das lokale Werkzeug `cat`, `append` und `git diff` im Gast aus. Ein lokaler TLS-Testserver lieferte die Werkzeuganforderungen und prüfte die Antworten. Die Prüfung erfolgte ohne persönliches Konto und ohne Live-Modell von OpenAI.

### Einzeldateien und Anmeldung seit 0.9.4

Die [Rust-Shell `lsh`](Kernel/linux/shell/main.rs) läuft im ARM64-Gast. Sie bleibt offline und hat keinen Zugang zur Codex-Anmeldung. Zum Ausprobieren im Ordner `Kernel` nach dem Build die VM beenden und ein vorhandenes Laufwerk sichern.

```sh
python3 -B launch.py --install-app build/linux/lsh
python3 -B codex.py shell --share README.md --write Notizen.md
```

`Notizen.md` muss bereits existieren. In der Shell zeigen `ls` und `cat Notizen.md` den aktuellen Stand. Mit `append Notizen.md Erster Versuch` eine Zeile ergänzen und mit `exit` beenden. Erst jetzt erscheint der Vergleich mit dem Original. Jede Änderung braucht ein eigenes `ja`.

Die originale [Codex CLI](https://github.com/openai/codex) 0.179.0 wird separat installiert. Die [Erstinstallation](Kernel/linux/README.md#dauerhaft-installieren) kann das LumaFS von 256 auf 512 MiB vergrößern. Ist der geprüfte Build schon installiert, entfallen die ersten beiden Schritte.

```sh
python3 -B linux/fetch_codex.py
python3 -B launch.py --install-app build/linux/codex
python3 -B codex.py device --online
python3 -B codex.py ask --online
python3 -B codex.py edit --online --write Notizen.md
```

Die [Sitzungsanleitung](Kernel/linux/Codex.md) erläutert Geräteanmeldung, API-Schlüssel, interaktives Terminal und Einzelanfragen. Mit `--online` kann die CLI Fragen und freigegebene Texte über TLS an OpenAI senden. Der Dienst erhält lesbare Inhalte. Anfragen können Kosten verursachen. `edit` gibt dem Modell nur Kopien. Die Übernahme prüft Datei, Rechte und Inhalt vor dem Ersetzen. Verwende unkritische Dateien. Eine unabhängige Sicherheitsprüfung steht aus.

**[Prüfung für 0.9.4](Kernel/linux/Pruefprotokoll-0.9.4.txt)** · Die CLI hat die OpenAI-Anmeldeadresse abgerufen. Für `ask` und `edit` hat ein lokaler TLS-Testserver zwei zufällige Antworten geliefert. Die Bestätigung mit einem persönlichen Konto und eine echte Modellantwort von OpenAI stehen aus.

### Beispielprogramme aus 0.9.1

Für eine Sitzung mit einem temporären Laufwerk im Ordner `Kernel` starten. Die Demo installiert zwei separate Programme, berechnet `17 + 25` und öffnet die App-Konsole. Dort `start echo Hallo LumaOS` oder `start summe 100 23` eingeben. Strg+C beendet die Demo.

```sh
python3 -B demo_apps.py
```

### Neu in 0.9

- **[Desktop](Desktop/README.md)** · Die drei Arbeitsflächen liegen oben und alle sechs Apps unten. Der Gast zeichnet die Glasflächen, Schatten, Schrift und Bedienelemente selbst. Die Dateien zeigen passende Aktionen zur Auswahl.
- **[Systemagent](Kernel/Agent.md)** · Luma sucht lokal nach Textstellen und bezieht Folgefragen auf die Treffer der laufenden Sitzung. Die Projektsuche und die Planung von Projektzielen folgen festen Regeln. Für freie Fragen und für das Erkennen von Routinen nutzt Luma eigene lokale Modelle.
- **[Zunder](Kernel/Browser.md)** · Drei Tabs teilen einen Browserprozess und einen flüchtigen Cookie-Speicher. Jeder Tab behält Seite, Verlauf, Scrollposition, GET-Eingaben und Skriptzustand. Pro Tab zeigt Zunder bis zu 1 MiB entpacktes HTML an. Jede Übertragung bleibt auf 256 KiB begrenzt. Dazu kommen je vier Stylesheets, Bilder und klassische Skriptdateien. Für OAuth braucht die Web-App einen eigenen Server für den Code-Austausch mit PKCE. Der WebAuthn-Teilumfang unterstützt Ed25519 mit lokaler Bestätigung und optionaler PIN-Prüfung. Komplexe Web-Apps können weiterhin scheitern. Verwende nur Testkonten.
- **[HTTPS](Kernel/HTTPS.md)** · Der Gast prüft unterstützte RSA-Ketten gegen [14 ausgewählte Stammzertifikate](Kernel/net/Roots.md). Alternativ lassen sich bis zu acht einzelne Serverzertifikate festlegen. HTTP bleibt unverschlüsselt. Für den experimentellen Netzwerkbetrieb nur Testdaten verwenden.

![Luma und das neue Projekt Aurora im Gast](Desktop/LumaOS-0.9.5-Projekt.png)

**Ältere Laufwerke** · Der Starter ersetzt ein verschlüsseltes Abbild erst, wenn der Gast Dateisystem und Datenbank der Arbeitskopie erfolgreich geprüft hat. Fehlt `Kernel/data/LumaFS-0.6.img`, kann der erste reguläre Start ein vorhandenes 0.5- oder 0.4-Abbild übernehmen. Das alte Original bleibt im Klartext auf dem Host. Die [Hinweise zu Sicherung und Verschlüsselung](Kernel/LumaFS.md) erklären die Grenzen und das Vorgehen bei Fehlern.

## Eigene Gewichte laden

Für freie Fragen verwendet LumaOS ohne Modellpfad bei deutscher Oberfläche das deutsche Modell mit 65.760 Parametern. Für die anderen fünf Sprachen wird bei freien Fragen das englische Modell mit 54.240 Parametern verwendet. Beide sind auf wenige Themen beschränkt. Mit einer passenden lokalen GGUF-Datei startet die VM ohne erneuten Build. Die Beispiele verwenden den Ordner `Kernel`. Beide Oberflächen nutzen dasselbe Laufwerk und werden nacheinander gestartet.

```sh
python3 -B desktop.py --model /pfad/zum/modell.gguf --tokens 8
python3 -B launch.py --model /pfad/zum/modell.gguf --tokens 8
```

Der [Decoder](Kernel/llm/README.md) unterstützt einzelne GGUF-v3-Dateien für dichte Llama-Modelle mit passendem Tokenizer. Die getesteten TinyLlama-Varianten Q4_0 und Q4_K_M sowie Stories15M Q8_0 sind separat erhältlich. Die externen Modelldateien bleiben außerhalb des Repositorys. Der Gast startet standardmäßig ohne Netzwerkkarte.

Der Decoder verteilt die Matrixzeilen einer GGUF-Anfrage auf vier Kerne. `--cores 1` schaltet auf den seriellen Vergleich um. Die [Messungen mit Stories15M Q8_0](Kernel/llm/README.md) vergleichen beide Modi mit acht Ausgabetokens. Modellimport und VM-Start gehören nicht zur Decoderzeit. Die Messung gilt für den simulierten Cortex-A72.

## Was heute läuft

| Bereich | Geprüft in der Reihe 0.9 |
|---|---|
| Konsolenprogramme | 0.9.5 ermöglicht freigegebene Shell-Befehle durch Codex, Projektordner und eine lesende Git-Ansicht. 0.9.4 ergänzt die eigene Shell, Modellanfragen und Änderungen mit Einzelbestätigung. 0.9.3 ergänzt die interaktive [Codex-Sitzung](Kernel/linux/Codex.md). Seit 0.9.2 laufen Versionsabfrage und Hilfetext der originalen Codex CLI. Ab 0.9.1 können `echo` und `summe` separat installiert, nach einem Neustart ausgeführt und entfernt werden. Die identischen Binärdateien liefen auch im ARM64-Linux-Referenztest. |
| Systemagent | Ein eigener EL0-Prozess erkennt lokale Aufträge und plant Projektziele per Breitensuche. Der Kernel führt definierte Aktionen aus. Freie Fragen gehen an einen separaten Modellprozess. |
| Browser | Eigener Parser, Textlayout, Bilder, CSS, GET- und POST-Formulare, Sitzungscookies und JavaScript-Teilmenge im sechsten Schutzraum. Interne Seiten, LumaFS, HTTP und HTTPS mit Kettenprüfung oder Zertifikatsbindung. |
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
python3 -B test_locales.py
python3 -B linux/test_elf.py
python3 -B linux/test_memory.py
python3 -B linux/test_threads.py
python3 -B linux/test_terminal.py
python3 -B linux/test_project.py
python3 -B linux/test_bridge.py
python3 -B test_apps.py
python3 -B test_scheduler.py
python3 -B desktop.py --check
python3 -B test_vault.py --large
python3 -B llm/gguf_check.py --fixture build/test.gguf
python3 -B test_gguf.py build/test.gguf Hi --tokens 2 --expect 'gelb gelb'
python3 -B test_system.py --fixture build/test.gguf
python3 -B test_agent.py --fixture build/test.gguf
python3 -B test_agent_plan.py --desktop --fixture build/test.gguf
python3 -B test_agent_dialog.py --desktop
python3 -B test_languages.py
python3 -B test_packs.py
python3 -B test_agent_languages.py
python3 -B test_fly.py
python3 -B test_fly_learning.py
python3 -B test_fly_storage.py
python3 -B test_fly_desktop.py
python3 -B test_markdown.py
python3 -B test_markdown_desktop.py
python3 -B test_markdown_storage.py
python3 -B test_lumascript.py
python3 -B test_script_desktop.py
python3 -B test_script_ai.py
python3 -B test_script_ai_desktop.py
python3 -B test_script_state.py

python3 -B test_script_forms.py
python3 -B test_script_windows.py
python3 -B test_script_extend_desktop.py
python3 -B test_flow.py
python3 -B test_flow_desktop.py
python3 -B test_flow_ui.py
python3 -B test_javascript.py
python3 -B test_https.py
python3 -B test_network.py
python3 -B test_mac_wifi.py
python3 -B test_browser.py
python3 -B test_zunder.py
python3 -B test_zunder_tls.py
python3 -B test_wlan.py
python3 -B llm/fault_check.py
python3 -B ../Desktop/mark.py --check
python3 -B ../Desktop/symbole.py --check
python3 -B ../Desktop/schrift.py --check
sh apple/build.sh
python3 -B apple/test.py
python3 -B apple/test_air.py
python3 -B apple/test_mtp_tree.py
python3 -B apple/test_mtp.py
python3 -B apple/wlan/check.py
```

## Entwicklungsstand

Die Plattform ist ein virtuelles ARM64-Board mit vier CPUs und standardmäßig 12 GiB virtuellem Gast-RAM. Mit großen GGUF-Modellen steigt dieser Wert auf bis zu 19 GiB. Der GGUF-Lader akzeptiert bis zu 8 GiB. Für den Kontext bleiben maximal 192 Positionen und für die Antwort bis zu 64 neue Tokens. Der Decoder setzt ASCII-Text fort. Chat-Vorlagen und ein Modellwechsel im laufenden Betrieb stehen aus. Die Oberfläche wartet während der Inferenz. Unter QEMU können schon kurze Fortsetzungen einige Zeit benötigen.

LumaFS unterstützt 255 eigene Einträge, 42 je Ordner und 15 ASCII-Zeichen je Name. Der Editor bearbeitet Texte bis 4.096 Bytes. Für größere Dateien bis 120 MiB stehen die schreibgeschützte Vorschau sowie Import und Export bereit. Über den App-Starter lassen sich seit 0.9.2 auch statische ARM64-Programme bis 384 MiB installieren. Das verschlüsselte Laufwerk hat ein eigenes Format. Die Lesetests mit macOS und Linux betreffen das frühere exFAT-Profil.

Die sechs Desktop-Apps werden beim Build eingebettet. Nachinstallierbar sind bisher nur [Konsolenprogramme mit einem eingeschränkten Linux-ABI](Kernel/linux/README.md) im virtuellen ARM64-Gast. Die Installation grafischer Apps, der direkte Start auf physischer Hardware und eine unabhängige Sicherheitsprüfung stehen aus. Für die eigene Kryptografie sind die [Tests und Grenzen](Kernel/crypto/README.md) dokumentiert. Vor dem Einsatz mit sensiblen Daten ist eine unabhängige Prüfung nötig.

Der [Systementwurf](Systementwurf.md) beschreibt den weiteren Ausbau. Die [Agentenkonsole im Browser](Agentenkonsole.html) ist eine getrennte Offline-Demo.

Weitere Entwürfe behandeln [Speicher und Threading](Speicher-und-Threading.md), [isolierte Modelle](LLM-Sandbox.md), [Agentenrechte](Schutzraeume-und-Agentenkonsole.md), [Datenschutz](Systemagent-und-Datenschutz.md), [Desktop und Geräte](Desktop-und-Modelle.md), [Systemanwendungen](Browser-und-Systemapps.md) und die [App-Werkstatt](App-Werkstatt.md).

## Mitwirken

Die Texte der sechs Sprachen für Shell, Desktop, Browser und Agent stehen in [Sprachdateien](Kernel/locales/README.de.md). Über die Namen wie `shell::SEARCH_FAILED` greift der Rust-Code auf die beim Bauen eingebetteten Meldungen zu.

Der aktuelle eigene Programmcode steht unter [GNU GPL Version 3](LICENSE) (`GPL-3.0-only`). Für Beiträge, künftige Netzwerkdienste und den offiziellen App-Katalog gelten die [Projektrichtlinien](CONTRIBUTING.de.md). Die Herkunft der Desktopgrafik ist [separat dokumentiert](Desktop/README.md).
