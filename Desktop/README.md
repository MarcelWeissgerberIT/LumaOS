# LumaOS 0.10.13 · Desktop

![Luma und die untere App-Leiste auf der Arbeitsfläche Studio](LumaOS-0.9.5.png)

Die Bilder zeigen den Bildspeicher des laufenden ARM64-Gasts. Öffne [Vergleich.html](Vergleich.html) im heruntergeladenen Desktop-Ordner auf dem Entwicklungsrechner. Dort kannst du für den Startbildschirm, ein Projekt und den Browser die Trennlinie zwischen den Versionen 0.9 und 0.9.5 verschieben. Die weiteren Ansichten zeigen die App-Suche, das Dateiraster und die Darstellung.

## Deinen Arbeitsplatz einrichten

Öffne mit **F3** die Einstellungen und wähle den dritten Reiter **[Sprache](LumaOS-0.9.5-Sprache.png)**. Du kannst [English](LumaOS-0.9.5-Language.png) (**E**), Deutsch (**D**), [简体中文](LumaOS-0.9.5-ZH.png) (**Z**), Français (**F**), Italiano (**I**) oder Suomi (**S**) wählen. Die Sprache wechselt sofort. Geöffnete Webseiten behalten ihren Inhalt bis zum Neuladen. Für diese Anleitung wähle Deutsch. Auch englische App-Namen funktionieren bei der Suche.

- Mit **Strg+Leertaste** oder einem Klick oben links auf **LumaOS** öffnest du die [App-Suche](LumaOS-0.9.5-Suche.png). Tippe den Anfang eines App-Namens. Mit **↑**, **↓** oder **Tab** wechselst du den Treffer. **Enter** öffnet die App, **Esc** schließt die Suche. Die App darunter bekommt die Suchanfrage nicht.
- Zeige unten auf ein App-Symbol, um den Namen und das Tastenkürzel zu sehen. Die helle Umrandung und der mintfarbene Strich markieren die aktive App. Ein Punkt kennzeichnet weitere offene Fenster auf der aktuellen Arbeitsfläche. Oben wechselst du zwischen **Studio**, **Code** und **Modelle**.
- Zeige oben auf eine andere Arbeitsfläche. Die [Vorschau](WorkspacePreview.png) zeigt geöffnete Fenster an ihren Positionen mit dem jeweiligen App-Symbol. Dateinamen und Dokumenttexte bleiben verborgen. Ein Punkt markiert belegte Arbeitsflächen.
- **Strg+P** öffnet [Luma Pulse](../Kernel/LumaPulse.md#deutsch). **H** zeigt den [Verlauf](LumaPulse.png) von CPU, Gast-RAM und lokaler KI, **D** die vier Kerne, Modellwerte und Warnungen. **G** öffnet [Geräte](LumaPulse-Devices.png) mit der RAM-Aufteilung, dem Status von GPU und NPU und den Datenraten für Netzwerk und Laufwerk. Mit **↑ / ↓** blätterst du durch die Liste, mit **F11** vergrößerst du das Fenster.
- **P** öffnet in Pulse die [Ressourcen pro Prozess](LumaPulse-Resources.png). **T** wechselt für Netzwerk und Laufwerk zwischen Raten und Summen seit dem Start der Instanz. Oben siehst du den Status der [Ressourcenoptimierung durch LumaFLY](../Kernel/LumaPulse.md#lumafly-und-die-systemlast).
- Klicke auf eine App oder drücke **1–8** für die Zeile auf der aktuellen Seite. **S** beendet die App, **R** startet sie neu. Prüfe App und Instanz im [Dialog](LumaPulse-Action.png). Bestätige mit **Enter** oder brich mit **C** ab. **+N** zählt erfolgreiche Neustarts.
- **F3** öffnet **System**. Wähle **Darstellung** für den Hintergrund und den Glaseffekt der Fenster. Beides gilt bis zum Neustart. Ein Klick auf Netzwerk oder Uhr führt zu **Mein Gerät**. Beim regulären Start übernimmt die Uhr die Ortszeit des Hosts und zählt danach die Gastzeit weiter.

![Darstellung mit zwei Hintergrundbildern und Glaseffekt](LumaOS-0.9.5-System.png)

## Grafik und Schrift

Der [Renderer](../Kernel/paint.rs) filtert beim Start und beim Wechsel die Landschaft auf einem Raster und interpoliert sie auf Bildschirmgröße. Die Fenster beziehen ihren Glaseffekt ausschließlich aus dem Hintergrund. So kann der Inhalt anderer Fenster nicht durch eine Glasfläche sichtbar werden. Leseflächen für Dateien, Webseiten und Eingaben bleiben deckend.

Die beiden Hintergründe [Abendblau](Abendblau.png) und [Morgenlicht](Morgenlicht.png), die [Luma-Illustration](Luma-Licht.png), die [sechs App-Symbole](App-Symbole.png) und der [Kolibri für LumaFLY](LumaFLY-Icon.png) stammen aus Higgsfield. [appfarben.py](appfarben.py) erzeugt aus dem Symbolblatt und der einzelnen Kolibri-Grafik die 56 × 56 Pixel großen Texturen. Für kleine einfarbige Zeichen gibt es weiterhin [Masken](symbole.py) aus dem [ursprünglichen Entwurf](LumaOS-Desktop.png). Die Code-Lizenz im Hauptverzeichnis bezieht sich auf Programmcode. Die Higgsfield-Grafiken sind gesonderte Entwürfe.

Die [eigene Schrift](schrift.py) hat 139 Zeichen in vier Varianten für Titel, Fließtext, Hervorhebungen und Details. Für die chinesische Oberfläche sind die benötigten Zeichen als [Schriftdaten](fonts/README.md) eingebettet. Der Editor nutzt die tatsächlichen Zeichenbreiten auch für Umbrüche, Mausklicks und die Einfügemarke. Aus dem Projektordner kannst du die eingebetteten Daten prüfen.

```sh
python3 -B Desktop/schrift.py --check
python3 -B Desktop/cjk.py --check
python3 -B Desktop/appfarben.py --check
python3 -B Desktop/symbole.py --check
```

## Das Zeichen von LumaOS

<img src="LumaOS.svg" alt="Runde, oben rechts geöffnete Silhouette in dunklem Petrol" width="160" height="160">

Die [Vektorgrafik](LumaOS.svg) stammt aus Higgsfield, erstellt mit Recraft V4.1 Vector. Eine einzige petrolfarbene Fläche (`#112D35`) bildet die Silhouette. Der Einschnitt lässt ein L erkennen. Die SVG enthält den ursprünglichen weißen Hintergrund. Für die helle Marke im Desktop und beim [Apple-Starttest](../Kernel/apple/Start-QEMU.png) verwendet der Renderer allein die Kontur. Das [Werkzeug](mark.py) erzeugt daraus die [24-Pixel-Maske](../Kernel/mark.rs). `python3 -B Desktop/mark.py --check` vergleicht sie im Projektordner mit dem SVG-Pfad.

## Erster Start

Im Verzeichnis `Kernel` erst `sh build.sh`, dann `python3 desktop.py` ausführen. Im LumaOS-Fenster ein [lokales Konto](../Kernel/Accounts.md#deutsch) mit Passwort für [LumaFS](../Kernel/LumaFS.md) anlegen oder das vorhandene Laufwerk entsperren. **Strg+Umschalt+L** öffnet den [Sperrbildschirm](Lockscreen.png). Die Passphrase lässt sich nicht zurücksetzen.

1. **Was ist ein Kernel?** eintippen und Enter drücken. Das [Sprachmodell](../Kernel/llm/README.md) erzeugt die Antwort im Gast. Für die nächste Frage direkt weiterschreiben. **Neue Frage** zeigt wieder den Schnellstart.
2. **Schreib eine Notiz** eingeben. **F7** oder **App finden** fragt den [Klassifikator](../Kernel/Intent.md) nach einer passenden App. Noch einmal F7 oder **App öffnen** öffnet die vorgeschlagene Anwendung.
3. Text eingeben und **Strg+S** oder **Speichern** wählen. Warten, bis **Gespeichert** erscheint. Nach einem Neustart öffnet **F2** die feste Notiz.
4. Über **F4** eigene Ordner und Dateien auf dem [LumaFS-Laufwerk](../Kernel/LumaFS.md) verwalten. Das verschlüsselte Laufwerk übernimmt beim ersten Start ein vorhandenes 0.5- oder 0.4-Abbild als Kopie. Das Original bleibt im Klartext auf dem Host.

Der Desktop verwendet die deutsche QWERTZ-Belegung. Die Oberfläche zeigt deutsche Umlaute an. Bei der Texteingabe erscheinen sie als `ae`, `oe` und `ue`, das scharfe S als `ss`. Der Editor liest UTF-8 und bewegt die Einfügemarke über ganze Unicode-Zeichen. Die Tastatureingabe bleibt auf ASCII begrenzt. Es gibt keine chinesische Eingabemethode. Eine Textdatei umfasst bis zu 4.096 Bytes einschließlich Zeilenumbrüchen. Pfeiltasten und Mausklick positionieren die Einfügemarke. Luma akzeptiert für Fragen bis zu 128 Zeichen und für App-Vorschläge bis zu 64.

## Systemagent und eigene Modelle

**Neues Projekt** bereitet den Auftrag vor. Den Namen `Aurora` ergänzen und Enter drücken. In der Standardanordnung sind danach Lumas Antwort und der Projektordner nebeneinander zu sehen. Davor verschobene oder vergrößerte Fenster behalten ihre Anordnung.

![Das neue Projekt neben Luma](LumaOS-0.9.5-Projekt.png)

Mit `Was steht zu Fragen?` sucht Luma im aktiven Projekt. `lies Treffer 1` öffnet die Fundstelle. Im Luma-Fenster zeigt **F8** die freien Seiten, das Modell und den Laufwerkszustand. Der [Systemagent](../Kernel/Agent.md) ist auch über `sh Start.command` im Terminal erreichbar. Beim Wechsel die bisherige VM schließen.

`python3 desktop.py --model tinyllama.Q4_0.gguf --tokens 2` verwendet eine lokale Modelldatei. Große Modelle können das Fenster während der Berechnung für längere Zeit blockieren. Luma zeigt in dieser Zeit eine Meldung an.

![Textfortsetzung mit TinyLlama Q4_0 im ARM64-Gast. Die Dateiansicht zeigt eine importierte Datei mit 12 MiB.](LumaOS-0.6-GGUF.png)

## LumaFLY

<img src="LumaFLY-Icon.png" alt="Silberner Kolibri mit türkisfarbenen Flügeln" width="104" height="104">

Der Kolibri ist mit Recraft V4.1 in Higgsfield entstanden. Ein Klick auf das zweite Symbol der App-Leiste öffnet LumaFLY direkt. Ein weiterer Klick lässt den gewählten Reiter und laufende Eingaben unverändert. Mit dem Stern links daneben kehrst du in den Luma-Chat zurück. Beide Ansichten laufen im selben Schutzraum. Die rote Zahl am Kolibri zeigt an, wie viele Aufgaben Aufmerksamkeit brauchen.

Alternativ öffnest du Luma mit **F5** und drückst **Strg+T**. Unter **Aufgaben** kannst du mit **+ Erinnerung** eine einmalige Erinnerung anlegen. Für eine tägliche Erinnerung von Montag bis Freitag wähle **+ Routine**, gib `Plan.md lesen` ein und stelle **Mo-Fr** und `09:00` ein. Klicke auf **Speichern**. Sobald die Erinnerung fällig ist, öffne sie und wähle **Erledigt**.

![Zeitplan von LumaFLY im LumaOS-Desktop](LumaFLY.png)

Unter **Aufgaben → + Ablauf** kannst du ein Projekt einrichten, einen Projektstand aus gespeicherten Dateien erstellen oder eine Übergabe vorbereiten. Bei **Jetzt** zeigt **Vorschau** die geplanten Ausgaben. Für geplante Abläufe kannst du das letzte Ergebnis später öffnen. Die [Anleitung](../Kernel/LumaFLY.md#app-übergreifende-abläufe) erklärt auch, wie du Erinnerungen von offenen Aufgaben abhängig machst.

![LumaFLY mit einem geplanten Projektstand](LumaFLY-Ablauf.png)

Unter **Gedächtnis → + Merken** kannst du etwa `Editor` und `Notizen` speichern. Mit **Verlauf** steuerst du, ob LumaFLY sich deinen Namen bei einer direkten Vorstellung und die vier zuletzt gewählten Projekte merkt. Beim Ausschalten bestätigst du das Löschen des Projektverlaufs. Gespeicherte Einträge bleiben erhalten.

**KI-Lernen** steuert die Erkennung von Vorlieben und Routinen durch die lokalen Sprachmodelle. Automatisch erkannte Einträge tragen den Hinweis **Lokal erkannt**. Wenn du das Lernen oder den Verlauf ausschaltest, pausiert LumaFLY die erkannten Routinen. Unter **Aufgaben** kannst du sie einzeln fortsetzen.

![Gespeicherte Informationen und Einstellungen für das Gedächtnis](LumaFLY-Gedaechtnis.png)

Mit **Strg+T** kehrst du zu Luma zurück. Der [LumaFLY-Leitfaden](../Kernel/LumaFLY.md#deutsch) erklärt auch wiederkehrende Sicherungen und die Befehle im Terminal.

## Kleine Apps mit LumaScript

Öffne beim Kolibri **Aufgaben → LumaScript** oder drücke in der Aufgabenliste **S**. Wähle **Mit KI erstellen** oder drücke im Studio **F7**. Beschreibe deine Idee. Mit Enter gelangst du zum Dateinamen. Nutze einen freien Namen ohne Endung. **Erstellen** legt einen geprüften Markdown-Entwurf an.

![Eine App aus einer Beschreibung erstellen](LumaScript-AI.png)

LumaFLY öffnet Zähler und Statusanzeigen direkt. Der Stand wird auf dem entsperrten Laufwerk gespeichert. **Stand zurücksetzen** fragt vor dem Löschen nach. Die [Vorlagen](LumaScript-Studio.png) bleiben verfügbar.

**Quelltext** öffnet die Markdown-Datei in Notizen. Speichere mit **Strg+S** und öffne die App erneut unter **Meine Skripte**. Für eine Erinnerung, einen Projektstand oder eine Übergabe zeigt LumaFLY eine [Vorschau](LumaScript-Zeitplan.png) an. Erst **Einplanen** legt die Aufgabe an. Die [Anleitung](../Kernel/LumaScript.md#deutsch) führt dich durch einen Lesetracker mit Tagesziel.

Mit `fly script new Karte form` öffnest du ein Formular in einem eigenen Fenster. Mit **↑ / ↓** wechselst du zwischen Name und Notiz, mit **Strg+S** speicherst du beide. Öffne daneben mit `fly script new Einkauf list` eine Liste und füge per Enter Einträge hinzu. Insgesamt sind zwei eigenständige App-Fenster möglich. Die Schaltfläche **Fenster öffnen** löst auch eine einfache App aus dem Studio.

![Ein Projekt und die Einkaufsliste in zwei Fenstern](LumaScript-Windows.png)

Über **App erweitern** erstellst du nach einer [Vorschau](LumaScript-Extend.png) eine Kopie mit den zuletzt gespeicherten Daten. Das Beispiel [Atlas](../Kernel/scripts/Atlas.md) lässt sich mit `Ergaenze eine Liste` um Projektschritte erweitern. [Hinweise zur Laufwerkskompatibilität](../Kernel/LumaFS.md#app-zustände-von-lumascript).

## Aufgaben und Zunder

`ziel Aurora Was ist ein Kernel?` lässt Luma einen Projektordner einrichten, die Frage beantworten und eine Kopie anlegen. `aufgaben` zeigt die erreichten Schritte. F10 hält den Auftrag zwischen zwei Aktionen an.

Mit `wache Aurora` erstellt Luma selbstständig bis zu vier Versionen. Das Fenster darf ausgeblendet sein. Über **Meine Aufgaben** in der Startansicht oder `aufgaben` erfährt man den letzten Stand. Der separate Auftrag `entwurf Text.md Was ist ein Kernel?` speichert eine Modellantwort. Die [Anleitung](../Kernel/Agent.md) beschreibt Grenzen und Abbruch.

**F9** öffnet [Zunder](../Kernel/Browser.md). Mit **Vollbild** oder **F11** nutzt der Browser auch die Flächen von Dock, Leiste und Hintergrund. **Fenster** oder **F11** stellt die ursprüngliche Größe wieder her. Die Anleitungen und lokale HTML-Dateien bis 256 KiB kannst du offline lesen. Wähle **Internet aktivieren**, gib eine Domain ein und bestätige mit **Enter**. Zunder ergänzt [HTTPS](../Kernel/HTTPS.md) und lädt die Seite im Hintergrund. Mit **Strg+T** öffnest du einen weiteren Tab und mit **Strg+F** die Seitensuche. **Esc** stoppt einen laufenden Abruf. **F7** schaltet die [JavaScript-Teilmenge](../Kernel/JavaScript.md) für das aktuelle Dokument ein oder aus. Die virtuelle Netzwerkkarte nutzt die Verbindung des Macs, einschließlich [WLAN](../Kernel/Mac-WLAN.md).

Auf einer Webseite lädt **F8** bis zu vier [Bilder](../Kernel/Image.md). **F7** kann auch externe klassische Skripte abrufen. Zunder beschränkt beide Abrufe auf dasselbe Protokoll, denselben Host und denselben Port wie die Seite. Bei einem [Suchformular](../Kernel/Forms.md) zeigt der erste Druck auf **Enter** die Adresse. Erst der zweite sendet die Suche. Verwende nur Testdaten.

Bei [Anmeldungen](../Kernel/Sessions.md) gibt Zunder das Passwort erst nach der Bestätigung an den HTTPS-Dienst weiter. In der Vorschau siehst du Methode und Zieladresse. **Strg+S** ruft [Stylesheets](../Kernel/CSS.md) der Seite ab. Über **Strg+K** löschst du alle lokalen Cookies und brichst laufende Anfragen ab. Melde dich vorher auch auf der Website ab. Nutze ausschließlich Testkonten.

Im [Solarbericht](../Kernel/test_zunder_energy.py) wechselt **7 Tage** die Skala und die Werte der drei Balken. Im Ordner `Kernel` startet `python3 -B test_zunder_energy.py --screen solar.ppm` nach dem Build einen temporären Gast und speichert dessen Wochenansicht. Die Messwerte stammen aus der lokalen Testseite.

![Solaranlage in der Wochenansicht](Zunder-0.10.13.png)

Im [Projektbeispiel](../Kernel/test_zunder_workspace.py) ändert ein Klick auf **Erledigt** die hervorgehobene Taste und die Aufgaben. **F7** setzt beim Abschalten des Skripts Texte und Klassen zurück. Ein kleineres Fenster zeigt zwei Karten pro Reihe. Den Bildschirminhalt des Gasts kannst du nach dem Build im Ordner `Kernel` mit `python3 -B test_zunder_workspace.py --screen projekte.ppm` aufzeichnen.

![Lokale Projektübersicht nach dem Umschalten des Filters](Zunder-0.10.12.png)

Im [Wochenplan](../Kernel/test_zunder_portal.py) ändert ein Klick die Überschrift und alle drei Termine. Der Gast ordnet die Karten bei schmalerem Fenster neu an. Zum Nachstellen im Ordner `Kernel` nach dem Build `python3 -B test_zunder_portal.py --screen plan.ppm` ausführen.

![Lokaler Wochenplan nach dem Wechsel zur nächsten Woche](Zunder-0.10.11.png)

Bei einer schmalen Seite brechen die Links in der Navigation um. **Strg+F** findet auch einen Suchbegriff, dessen Formatierung innerhalb der Zeile wechselt. [Seewind](../Kernel/test_zunder_inline.py) ist die lokale Testseite für diese Funktionen.

![Seewind mit Links, Suchfeld und Karten in Zunder](Zunder-0.10.10.png)

[Flexbox und Grid](../Kernel/CSS.md) richten Karten und Navigation am verfügbaren Platz aus. Bei `fetch` prüfst du vor dem Abruf die HTTPS-Adresse. Bei POST siehst du zusätzlich den Inhaltstyp und die Daten. Lies längere Angaben mit den Pfeiltasten bis zum Ende, um **Senden** freizuschalten. Bei [OAuth](../Kernel/OAuth.md) zeigt Zunder den Anmeldeanbieter und den Rückweg zur Web-App. Bestätige mit **Enter** oder brich mit **Esc** ab.

Für [WebAuthn](../Kernel/WebAuthn.md) prüfst du zuerst die angezeigte Website. **Leertaste** bestätigt die Anfrage, **Esc** bricht ab. Für einen Passkey wechselt LumaOS in einen eigenen Systemdialog. Lege dort beim ersten Mal eine PIN mit 6 bis 12 Ziffern fest. Gib diese PIN nie in ein Webformular ein. Der private Schlüssel ist an das verschlüsselte LumaOS-Laufwerk gebunden. Die folgende Aufnahme stammt von einem lokalen HTTPS-Testdienst.

![Passkey-PIN im Systemdialog](Zunder-0.10.8.png)

Mit **Passkeys** in der Titelleiste oder **Strg+Umschalt+P** öffnest du die lokale Liste. Nach Eingabe der PIN kannst du einzelne Einträge löschen und mit **P** die PIN ändern. Bei der Website bleibt der öffentliche Schlüssel registriert.

![Lokale Passkey-Verwaltung im Gast](Zunder-0.10.9.png)

![Aufgabe nach einem Fetch-POST in Zunder](Zunder-0.10.6.png)

![Flexbox und Grid im Zunder-Fenster](Zunder-0.10.5.png)

![Geschützter Bereich nach der Anmeldung beim lokalen Testdienst](Zunder-0.10.4.png)

![Testseite mit Diagramm, Wetterbericht und Suchfeld in Zunder](Zunder-0.10.3.png)

[Beispiel einer geprüften HTTPS-Verbindung](Zunder-https.png)

## Fenster

| Aktion | Wirkung |
|---|---|
| Titelleiste ziehen | Fenster bewegen |
| Gepunkteten Griff unten rechts ziehen | Breite und Höhe ändern. Text und Dateiliste passen sich an. |
| Fenster zum linken oder rechten Bildschirmrand ziehen oder ein Teilungssymbol wählen | Fenster auf der jeweiligen Hälfte anordnen |
| Quadratsymbol oder F11 | Maximieren oder die vorherige Größe und Position wiederherstellen |
| Klick auf ein Fenster oder Tab | Fokus wechseln und Fenster nach vorn holen |
| `x` oder Esc | Fenster ausblenden. Bei aktivem Dateidialog bricht Esc zuerst den Dialog ab. |
| F9 | Zunder öffnen |
| F10 | Die aktuelle Agentenaufgabe beenden |
| F12 | Das serielle WLAN-Modul abmelden |
| F1 bis F5 | Hilfe, Notizen, System, Dateien oder Luma öffnen |
| Strg+T in Luma | Zwischen Gespräch und LumaFLY wechseln |
| F6 oder Klick auf eine Arbeitsfläche | Zwischen Studio, Code und Modelle wechseln |

Jede App hat ein Fenster. Das Öffnen auf einer anderen Arbeitsfläche holt es dorthin. Fensterpositionen, Stapelreihenfolge und ungespeicherte Eingaben bleiben bis zum Ende der Sitzung im RAM.

## Dateien

![Dateien mit neun Einträgen in der Rasteransicht](LumaOS-0.9.5-Raster.png)

| Taste | Aktion |
|---|---|
| G oder **Liste** und **Raster** | Ansicht wechseln und die Auswahl behalten |
| Pfeiltasten, Enter | Auswählen und öffnen. Im Raster bewegen die seitlichen Pfeiltasten die Auswahl um ein Feld. |
| Rücktaste oder **Zurück** | Zum übergeordneten Ordner wechseln |
| F oder **Ordner durchsuchen** | Einen Teil des Namens eingeben und mit Enter suchen. F und Enter wählen den nächsten Treffer im aktuellen Ordner. |
| N oder O | Datei oder Ordner anlegen |
| R | Umbenennen |
| C oder X | Kopieren oder Ausschneiden vormerken |
| V | Ins aktuelle Verzeichnis einfügen. Beim Kopieren den Namen bestätigen oder ändern. |
| Entf | Datei oder leeren Ordner löschen. Enter bestätigt, Esc bricht ab. |

Dateien über 4.096 Bytes öffnen eine schreibgeschützte Vorschau. **N** und **P** wechseln zwischen Abschnitten von 4 KiB. Für das Übertragen ganzer Dateien sind [Import und Export](../Kernel/LumaFS.md) vorgesehen.

Nach Auswahl einer eigenen Datei oder eines Ordners erscheinen die zugehörigen Bearbeitungsaktionen. **Einfügen** erscheint nach dem Kopieren oder Ausschneiden. Ordner werden samt Inhalt kopiert. Ein belegter Name verhindert das Einfügen. Beim Wechsel der Datei schützt der Editor ungespeicherte Änderungen. Die feste Notiz `NOTE.MD` (auf älteren Laufwerken `NOTE.TXT`) lässt sich bearbeiten und behält ihren Platz. Bei abgewiesenem Datenträger warnt die Anzeige **Temporäre Dateien** vor Datenverlust beim Ausschalten.

## Markdown in Notizen

Bei **+ Datei** genügt ein Name wie `Ideen`. Die App zeigt den endgültigen Dateinamen `Ideen.md` an. Auch die alte Eingabe `Ideen.txt` ergibt bei der Neuanlage `Ideen.md`. Andere ausdrücklich gewählte Endungen, vorhandene Dateien, Importe, Kopien und Umbenennungen behalten ihren Namen.

![Markdown-Vorschau im ARM64-Gast](Markdown.png)

**Vorschau** liest den aktuellen Entwurf einschließlich ungespeicherter Änderungen. **Bearbeiten** führt zum Quelltext zurück. **Strg+S** speichert den Quelltext. Für eine erledigte Aufgabe ersetzt du im Editor `[ ]` durch `[x]`. Im deutschen Tastaturlayout liegen die eckigen Klammern auf **AltGr+8** und **AltGr+9**.

```markdown
# Projekt Aurora

## Aufgaben

- [x] Entwurf besprechen
- [ ] Vorschau testen

> Am Freitag zeigen wir den neuen Stand.
```

Die [Darstellung](../Kernel/apps/markdown.rs) unterstützt Überschriften, Aufzählungen, Aufgaben, Zitate und abgegrenzte Codeblöcke in Markdown-Dateien bis 4.096 Byte. Die Pfeiltasten nach oben und unten scrollen, links und rechts blättern. Links, HTML und Code bleiben passiver Text. Die Vorschau bildet eine Teilmenge von Markdown ab.

## Wie die Eingabe zum Bild kommt

- [VirtIO-MMIO](../Kernel/virtio.rs) sucht die Geräte auf dem [virtuellen ARM64-Board](https://www.qemu.org/docs/master/system/arm/virt.html). Der [Eingabetreiber](../Kernel/input.rs) nimmt Tastencodes und Zeigerdaten über getrennte Warteschlangen mit je 64 Puffern entgegen. Die Implementierung folgt den Abschnitten 2.7, 4.2 und 5.8 der [VirtIO-Spezifikation](https://docs.oasis-open.org/virtio/virtio/v1.2/virtio-v1.2.html).
- Die Standardkonfiguration verwendet die absolute Mausposition eines virtuellen Tablets. Für relative Bewegungen unterstützt der Treiber auch eine VirtIO-Maus. CPU 0 bearbeitet in einer Runde bis zu 32 Eingaben. Im Leerlauf wartet sie über `WFI` auf den lokalen Timer.
- Der [Fenstermanager](../Kernel/desktop.rs) verarbeitet die Ereignisse. Solange der Zeiger im selben Bedienbereich bleibt und kein Fenster gezogen wird, genügt es, den Bereich des Zeigers zu aktualisieren. Andere Veränderungen werden zunächst in einen zweiten Bildpuffer gezeichnet und danach in den sichtbaren Speicher kopiert.
- Das [Startprogramm](../Kernel/launch.py) dekodiert auf dem Entwicklungsrechner die PNG-Bilder. Im Gast liegen Morgenlicht bei `0xc4000000`, Abendblau bei `0xc5000000` und die Luma-Illustration bei `0xc7900000`. Der [Treiber](../Kernel/display.rs) konfiguriert über [fw_cfg](https://www.qemu.org/docs/master/specs/fw_cfg.html) das Bild mit 1.360 × 768 Pixeln bei `0xc6000000`. Der Zeichenpuffer liegt bei `0xc6800000`, der Hintergrund bei `0xc7000000`, das gefilterte Bild bei `0xc7400000` und das Farbraster bei `0xc7800000`. Diese Adressen sind für EL0 gesperrt.

Die sechs [Desktop-Apps](../Kernel/apps/main.rs) verarbeiten Eingaben und entwerfen ihren Fensterinhalt in eigenen EL0-Adressräumen. Der [Fenstermanager](../Kernel/desktop/service.rs) in EL1 prüft die Zeichenbefehle und die angeforderten Aktionen. Die [grafische HTML-Demo](../Agentenkonsole.html) ist ein separates Hostexperiment.

## Automatischer Test

`python3 -B desktop.py --check` startet drei QEMU-Prozesse ohne sichtbares Fenster. Der [Prüfstand](../Kernel/guest.py) sendet über QMP Eingaben an virtuelle Geräte und vergleicht Bildausschnitte. Er prüft Textgenerierung, App-Auswahl, Fenstergrößen, Arbeitsflächen, Dateioperationen, das Wiederöffnen gespeicherter Texte nach einem Neustart und das Verhalten bei einem beschädigten Abbild. `python3 -B test_agent_dialog.py --desktop` prüft zusätzlich den Schnellstart, alle sechs App-Symbole, die App-Suche, den Bildwechsel, den Glaseffekt, das Teilen am Bildschirmrand, die Geräteansicht, das Projekt neben Luma und Folgefragen. Alle Testdaten liegen in einem temporären Verzeichnis.
