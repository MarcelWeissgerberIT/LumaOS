# Zunder · Der Browser in LumaOS 0.10.3

[Deutsch](#deutsch) · [English](#english) · [Bilder](Image.md) · [Formulare](Forms.md) · [JavaScript](JavaScript.md)

## Deutsch

Drücke **F9** oder wähle **Zunder** in der unteren App-Leiste. Über die App-Suche geht es mit **Strg+Leertaste**, `zu` und **Enter**. In Luma kannst du auch `oeffne Zunder` eingeben.

In der **Mac-App 0.10.3** wählst du unten rechts **Internet aktivieren**. Gib etwa `example.org` ein und bestätige mit **Enter**. Eine vorher eingegebene Adresse musst du danach noch einmal bestätigen. **Internet trennen** bricht alle laufenden Abrufe ab. Die Freigabe endet beim Ausschalten der VM. Die Prüfung auf Systemupdates im Mac-Starter hat eine eigene Einstellung.

![Zunder vor der Freigabe des Gastnetzes](../Desktop/Zunder-start.png)

Zunder öffnet zunächst nur die angeforderte Seite. Für weitere Inhalte entscheidest du bei jedem neuen Dokument selbst.

| Auf der Webseite | Bedienung |
|---|---|
| Bilder | **F8** oder ein Klick auf einen aktiven Bildplatzhalter lädt bis zu vier Bilder der Seite. |
| Suchformular | Klicke ins Feld, gib einen Suchbegriff ein und drücke **Enter**. Prüfe die Zieladresse. Erst ein weiteres **Enter** oder **Los** sendet die Anfrage. |
| Skripte | **F7** erlaubt eingebettete Skripte und lädt unterstützte externe Skriptdateien. Erneutes **F7** setzt die ausgeführten Skripte zurück. |
| Laufenden Abruf abbrechen | **Esc** oder **Stopp**. Schon gesendete Anfragen bleiben beim Server. |

In der Mac-App 0.10.2 genügt das [Kernelupdate](update/README.md#deutsch). Bei älteren Versionen die [vollständige App](macos/README.md#deutsch) installieren. Ein Gastkernel allein kann weder den Adapter noch die Stammzertifikate nachrüsten. Beim Start aus dem Quellcode stellt `python3 -B desktop.py --zunder` dieselbe Freigabe bereit. Ohne Option bleibt der Gast ohne Netzgerät. `--network` aktiviert das Netz beim Start.

Beim ersten Öffnen erscheint die [Startseite](apps/browser/start.rs). Die Karten **Mit Luma starten**, **Lokale Modelle** und **Im Web lesen** öffnen kurze Anleitungen. In schmalen Fenstern heißt die erste Karte **Luma**. Alle drei Anleitungen und lokale HTML-Dateien kannst du offline lesen.

Auch die Tastenkürzel unter den Karten lassen sich anklicken. Mit **Strg+L** markierst du die Adresse, mit **Strg+T** öffnest du einen Tab. Sind alle drei Tabs belegt, wechselt die mittlere Taste zu **Strg+W** und schließt beim Anklicken den aktiven Tab. **Strg+F** zeigt die Startseite für die Suche als Text an.

## Seiten öffnen

| Ziel | So geht es |
|---|---|
| Interne Seite | **Start** anklicken oder `luma://start`, `luma://agent`, `luma://modelle` oder `luma://hilfe` eingeben und Enter drücken. |
| Lokale HTML-Datei | Mit **F4** die Dateien öffnen, eine Datei mit der Endung `.html` oder `.htm` auswählen und Enter drücken. `luma://document` kennzeichnet die lokale Ansicht. Über die Adresszeile lässt sich keine Datei öffnen. |
| HTTP | Nach der Freigabe ausdrücklich `http://` voranstellen. HTTP überträgt den Inhalt im Klartext. Das externe [ESP-AT-Modul](wifi/README.md) unterstützt ausschließlich HTTP. |
| HTTPS | Eine Domain mit Punkt oder eine vollständige Adresse eingeben. Die [HTTPS-Anleitung](HTTPS.md) beschreibt das TLS-1.3-Profil, die [Stammzertifikate](net/Roots.md) und die alternative Bindung an einzelne Server. |

## Tabs, Eingabe und Suche

Bis zu **drei Tabs** können gleichzeitig offen sein. Ein Klick auf den Titel wechselt zwischen ihnen. Jeder Tab behält sein Dokument, geladene Bilder, Formulareingaben, Skriptzustand, Scrollposition und Verlauf. Beim Wechsel wird keine Seite erneut abgerufen.

| Aufgabe | Bedienung |
|---|---|
| Neuer Tab | **+** neben den Tabs oder **Strg+T**. Ein neuer Tab zeigt die drei Karten, ohne eine Seite abzurufen. |
| Tab schließen | **x** am Tab oder **Strg+W** für die aktive Seite. Nach dem Schließen des letzten Tabs erscheint wieder ein neuer Tab. |
| Neue Adresse | Direkt tippen oder **Strg+L** drücken, um die bisherige Adresse zu markieren. |
| Adresse bearbeiten | In die Adresszeile klicken. Mit den Pfeiltasten nach links und rechts den Cursor bewegen. Rücktaste löscht links, Entf rechts vom Cursor. |
| Öffnen oder neu laden | **Enter** oder **Los** bestätigt das Ziel. Bei einer bereits geöffneten Webadresse löst Enter einen erneuten Abruf aus. |
| Scrollen | Pfeil nach oben oder unten drücken oder die gewünschte Stelle am rechten Scrollbalken anklicken. |
| Im Dokument suchen | **Suche** oder **Strg+F**. Enter und Pfeil nach unten zeigen die nächste passende Zeile, Pfeil nach oben die vorherige. Mit **x** oder erneutem **Strg+F** die Suche schließen. |

Die [Textsuche](apps/browser/find.rs) vergleicht bis zu 48 ASCII-Zeichen ohne Beachtung der Großschreibung. Sie durchsucht auch dynamisch eingefügten Text. Sie zählt treffende Zeilen und hebt jeweils das erste Vorkommen pro Zeile hervor. Über Zeilenumbrüche hinweg findet sie keine Treffer. Beim Vergrößern des Fensters berechnet Zunder den Umbruch neu.

Auf einem Mac kann `python3 desktop.py --mac-wifi` vor dem Start prüfen, ob die IPv4-Route über das aktive WLAN führt. Der Gast nutzt anschließend das virtuelle Ethernet von QEMU und folgt späteren Routenwechseln des Macs. Davon unabhängig bietet `--wifi-serial` HTTP über ein externes ESP-AT-Modul. Dieser Anschluss unterstützt kein HTTPS.

## Während des Ladens

Ein Tab kann jeweils einen Abruf anfordern. Die anderen Tabs und Desktop-Apps bleiben bedienbar. **Stopp** oder **Esc** verwirft den Abruf im aktuellen Tab. Schließen eines Tabs verwirft dessen Auftrag, das Schließen des Fensters alle Aufträge. Bereits versandte Daten lassen sich dadurch nicht zurückholen. Ein Tabwechsel behält den Auftrag. Sobald der Tab wieder aktiv ist, übernimmt er seine fertige Antwort.

Der [Ladedienst](browser/loader.rs) kopiert jede bestätigte Adresse und ordnet sie einem Auftrag zu. Von den drei Aufträgen nutzt jeweils einer die Netzwerkverbindung. CPU 0 wechselt während Netzwerkwartezeiten und längerer TLS-Berechnungen nach ungefähr zwei Millisekunden zum Desktop zurück. Das ist eine kooperative Zeitscheibe ohne garantierte Reaktionszeit. Die [Textkonsole](#textkonsole-und-grenzen) wartet weiterhin auf die Antwort.

![Im ARM64-Gast über TLS geladene Beispielseite](../Desktop/Zunder-https.png)

Unter [Netzwerk](Netzwerk.md) stehen die Startbefehle und ein Beispielserver für einen lokalen Test.

## Links, Verlauf und Verbindungsstatus

Ein Klick auf einen internen Link öffnet die Anleitung sofort. Ein externes Ziel erscheint zunächst zur Prüfung. Ein Klick in die Adresszeile oder die Rücktaste verwirft die Vorschau. Lange Ziele zeigt Zunder über dem Dokument an. Falls das Ziel nicht vollständig in die Vorschau passt, vor dem Bestätigen das Fenster vergrößern. Auch ein Link in einer lokalen Datei löst erst mit **Enter** oder **Los** einen Netzabruf aus.

- Einfache relative Weblinks behalten Protokoll, Host und Port der geladenen Seite bei. Unterstützt sind Pfade ab dem aktuellen Verzeichnis und ab dem Serverstamm. Ein Link aus einer lokalen Datei ins Netz braucht eine vollständige Adresse.
- Bei einer absoluten Adresse vor dem Bestätigen das Protokoll prüfen. Ein ausdrücklich gewählter `http://`-Link bleibt auch nach einer HTTPS-Seite unverschlüsselt. Bei einem TLS-Fehler gibt es keinen automatischen Wechsel auf HTTP. Zunder folgt Weiterleitungen ebenfalls nicht automatisch.
- **<** und **>** führen zurück und vor. Außerhalb der Adresseingabe und der Suche funktionieren dafür auch die Pfeiltasten nach links und rechts. Für HTTP und HTTPS ist wieder eine Bestätigung erforderlich. Der [Verlauf](apps/browser/controls.rs) speichert im Arbeitsspeicher bis zu fünf Adressen pro Richtung und Tab. Lokale Dateien erneut über **F4** öffnen.

Die Fußzeile zeigt die Herkunft der geöffneten Seite. Erst **HTTPS / Zertifikat geprüft** bestätigt eine vom Kernel über eine unterstützte Zertifikatskette oder ein vorgegebenes Serverzertifikat geprüfte Verbindung. Eine eingetippte HTTPS-Adresse allein bestätigt noch keine Verbindung. Die Prüfung gilt für den Transport. Der Inhalt kann trotzdem irreführend sein.

## HTML und CSS

Der [HTML-Parser](apps/browser.rs) unterstützt Überschriften, Absätze, einfache Listen, Zitate, vorformatierten Text, Trennlinien, ausgewählte HTML-Zeichenreferenzen und Links. Zunder liest UTF-8 und zeigt die im Desktop enthaltenen lateinischen und [chinesischen Zeichen](../Desktop/fonts/README.md) an. Bei fehlenden Zeichen erscheint ein Fragezeichen.

Zunder setzt Fließtext in einer Proportionalschrift. Zeilenumbruch, anklickbare Links und markierte Suchtreffer verwenden dieselben [Zeichenbreiten](apps/widths.rs). In `<pre>` bleibt die Breite jedes Zeichens gleich, damit Spalten ausgerichtet bleiben.

Die [CSS-Auswertung](apps/browser/css.rs) berücksichtigt bis zu 32 einfache Selektoren aus eingebetteten `<style>`-Blöcken. Regeln für Elemente, Klassen und IDs werden in dieser Reihenfolge angewendet. Angaben direkt am Element haben Vorrang. Unterstützt sind `color`, einfarbiges `background` oder `background-color`, `text-align` mit linksbündiger, zentrierter oder rechtsbündiger Ausrichtung, `text-decoration: underline` und `display: none`. Farben lassen sich etwa als `#164` oder `#116c5c` angeben.

```html
<title>Meine Liste</title>
<style>
  .hinweis { background: #e6efeb; color: #116c5c; text-align: center; }
</style>
<h1>Einkauf</h1>
<p class="hinweis">Für Samstag</p>
<ul><li>Äpfel</li><li>Brötchen</li></ul>
```

Die Darstellung ist zeilenorientiert. Stilwechsel können eine neue Zeile beginnen. Die Verschachtelung ist auf 24 Ebenen begrenzt. Komplexe Selektoren, freie Positionierung und externe Stylesheets sind nicht verfügbar.

## Bilder und Formulare

Auf einer erfolgreich geladenen Webseite müssen Bildquellen, externe Skripte und Formularziele dieselbe Herkunft wie das Dokument haben. Das bedeutet gleiches Protokoll, gleicher Host und gleicher effektiver Port. So darf eine Seite unter `https://example.org` Daten von `https://example.org:443` laden. Eine andere Subdomain oder ein Wechsel zu HTTP ist dafür gesperrt. Externe Bilder und Skriptdateien erfordern VirtIO. Während eines Abrufs, der Suche, einer Adresseingabe oder einer Linkvorschau sind **F8** und **F7** gesperrt.

**Bilder.** Ein Platzhalter zeigt den Alternativtext des Bildes, sofern vorhanden. **F8** oder ein Klick auf einen aktiven Platzhalter lädt die ersten vier zulässigen `img`-Quellen des Dokuments gemeinsam. Erneutes **F8** lädt sie neu. Bei einem Fehler bleibt ein Platzhalter stehen. Der [Bilddecoder](Image.md) verarbeitet PNG, Baseline-JPEG, ein Einzelbild im GIF-Format und unkomprimierte BMP-Dateien. Die Quelle darf höchstens 256 KiB und 65.536 Pixel bei maximal 1.024 Pixeln pro Achse umfassen. Für die Anzeige stehen pro Tab insgesamt 65.536 Pixel zur Verfügung. Zunder skaliert auf höchstens 420 × 192 Pixel je Bild.

**Formulare.** Zunder unterstützt [GET-Formulare](Forms.md) mit Text- und Suchfeldern, Kontrollkästchen, Optionsgruppen und Schaltflächen zum Absenden oder Zurücksetzen. Die Vorschau lässt sich mit der **Rücktaste** verwerfen. Deine Eingaben bleiben dabei erhalten. Pro Dokument stehen bis zu 16 sichtbare Bedienelemente zur Verfügung. POST, Passwortfelder und Datei-Uploads fehlen. **Gib keine vertraulichen Daten ein.** Bei GET stehen die Angaben auch bei HTTPS in der Adresse und können im Verlauf sowie in Serverprotokollen auftauchen.

## JavaScript pro Dokument

**F7** aktiviert die [JavaScript-Teilmenge](JavaScript.md) für das aktuell geladene Dokument. Das funktioniert bei einer nicht leeren lokalen HTML-Datei und bei nicht leeren Webantworten mit Status 200. HTTPS setzt zusätzlich die bestätigte TLS-Verbindung voraus. Während der Adresseingabe oder einer Linkvorschau sind Skriptaktionen gesperrt.

Auf Webseiten lädt Zunder nach **F7** bis zu vier klassische externe Skriptdateien mit insgesamt höchstens 64 KiB nach dem Entpacken. Eine fünfte zulässige Quelle sperrt den gesamten Skriptabruf. Eingebettete und externe Skripte laufen in Dokumentreihenfolge, externe Skripte mit `defer` anschließend. Bei lokalen Dateien bleiben nur eingebettete Skripte verfügbar.

Der Interpreter kann Text ändern und Klicks auf Schaltflächen verarbeiten. Er kann keine Formularwerte lesen und keine Netzabrufe, Dateizugriffe oder Agentenbefehle auslösen. Erneutes **F7** zeigt die ursprüngliche Seite. Beim Aktualisieren oder Laden eines anderen Dokuments werden Variablen und Schaltflächenbindungen gelöscht. Auch auf demselben Server muss die nächste Seite neu freigegeben werden. Interne Seiten und die Textkonsole bleiben ohne Skriptausführung.

## Textkonsole und Grenzen

Im Agenten `ende` eingeben oder den [Kernelmonitor](Netzwerk.md) direkt starten. Im Monitor **f** drücken und bei `URL>` eine Adresse mit Enter bestätigen. Die Konsole zeigt den Status und den ersten Bildschirmausschnitt als Text. Im Verlauf des Host-Terminals können auch bei HTTPS die eingegebene Adresse und der angezeigte Inhalt sichtbar bleiben. Keine Zugangsdaten oder vertraulichen URLs eingeben.

Die Adresse fasst bis zu 512 Byte. Lokale HTML-Dateien und Dokumente über VirtIO dürfen einschließlich eingebetteter Stile und Skripte **256 KiB** umfassen. Im Desktop unterstützt Zunder über VirtIO auch ein einzelnes gzip-Element mit höchstens 256 KiB vor und nach dem Entpacken. Die Textkonsole fordert unkomprimierte Antworten an und bietet keine interaktiven Formulare oder Abrufe von Bildern und Skripten. Beim ESP-AT-Modul ist der Empfang auf 64 KiB begrenzt.

Zunder unterstützt weder Cookies noch Video, Audio oder eine vollständige JavaScript- und CSS-Umgebung. Komplexe Seiten können unvollständig erscheinen. Anwendungen mit Login oder großen JavaScript-Paketen funktionieren häufig nicht.

## Ausführung und Tests

Zunder läuft als eigene EL0-Instanz mit ASID 137, Fenster-ID 6 und Programm-ID 10. Die [Speicheraufteilung](app_abi.rs) umfasst 764 private Datenseiten zu je 4 KiB. Auf den ersten 32 Seiten liegen unter anderem Adressen, Verlauf, Formular- und Skriptzustand. Ab Seite 32 verwendet die [Tabverwaltung](apps/browser/tabs.rs) vier Bereiche zu je 64 Seiten für das aktive Dokument und die drei Tab-Speicherplätze. Beim Wechsel liest sie die CSS-Regeln neu ein. Der [Ressourcendienst](apps/browser/assets.rs) verwaltet zusätzlich je Tab 84 Seiten für Metadaten, Skriptquellen und Bildpixel sowie drei temporäre Puffer mit zusammen 224 Seiten. Diese Puffer werden nach jedem Abruf wiederverwendet.

Der [Fensterdienst](desktop/service.rs) prüft Absender und Eingabeereignis. Der [Browserdienst](browser.rs) prüft die Adresse und kopiert das Dokument seitenweise. Bei Bild- und Skriptabrufen vergleicht der Kernel die Herkunft mit der gespeicherten Adresse des bestätigten Dokuments und prüft die Gruppe des Medientyps. Nur die Dateien-App kann ein lokales Dokument zum Lesen auswählen. Alle Seiten derselben Browsersitzung teilen sich eine Browserinstanz. Eine eigene Isolation je Website und eine unabhängige Sicherheitsprüfung stehen aus.

Nach dem [Build](README.md) können im Verzeichnis `Kernel` die folgenden Prüfungen ausgeführt werden.

| Befehl | Gegenstand |
|---|---|
| [`python3 test_browser.py`](test_browser.py) | Textausgabe, Dokumentgrenzen, Klick auf die erste Anleitung der Startseite, Linkvorschau, drei Tabs, Adresskorrektur, Vor- und Zurückblättern, CSS-Farben im Gastbild, Suche und lokale Dateien |
| [`python3 test_javascript.py`](test_javascript.py) | F7, eingebettete und externe Skripte, Reihenfolge, gzip, Wiederholen nach Fehlern, Tabwechsel und Ausführungsgrenzen |
| [`python3 test_zunder.py`](test_zunder.py) | Lokaler Server mit verzögerter Antwort, weitere App, Tabwechsel, 256 KiB, Abbruch und Freigabe. Mit `--public` zusätzlich zwei echte HTTPS-Abrufe an `example.org` und `www.rfc-editor.org`. |
| [`python3 test_zunder_assets.py`](test_zunder_assets.py) | Lokale Wetterseite mit gzip, PNG, externem JavaScript und GET-Formular. Prüft auch JPEG, statisches GIF, BMP, Transparenz, späte CSS-Regeln und Links, Herkunft, Medientyp, Abbruch, erneute Freigabe nach Netztrennung und ungültige gzip-Daten. |
| [`python3 test_forms.py`](test_forms.py) | Eingaben, Auswahl, Vorschau, Bestätigung und beim Server eingegangene Adressen im ARM64-Gast. |
| [`python3 test_image.py`](test_image.py) | Decoder und Größenlimits auf dem Entwicklungsrechner. |
| [`python3 test_zunder_tls.py`](test_zunder_tls.py) | Lokale Gegenstellen mit gültigen und abgelehnten Zertifikatsketten. |
| [`python3 test_https.py`](test_https.py) | Zwei lokale TLS-Server, Tabwechsel, Zertifikatsprüfung sowie eingebettetes und externes JavaScript über HTTPS. Auf dem Host werden zusätzlich Node.js und OpenSSL benötigt. |

## English

Open Zunder with **F9**. In the Mac app, choose **Enable internet**, enter a domain such as `example.org` and press **Enter**. From the `Kernel` directory, `python3 -B desktop.py --zunder` offers the same switch. **Ctrl+L** selects the address, **Ctrl+T** opens a tab, **Ctrl+W** closes one and **Ctrl+F** searches the page. **Esc** stops a pending request.

Each of the three tabs retains its own document, images, form entries and script state. Local HTML files and web documents over VirtIO can be up to **256 KiB**. The desktop accepts a single gzip member with that limit on both input and output. A page does not trigger image or script downloads on its own.

- **F8** or a click on an active placeholder requests the first four eligible [images](Image.md) together. Supported formats include PNG, baseline JPEG, single-frame GIF and uncompressed BMP.
- Fill in a [GET form](Forms.md) and press **Enter** to preview the URL. **Backspace** cancels the preview. **Enter** or **Go** confirms it. Keep private information out of forms. The query can appear in history and server logs even with HTTPS.
- **F7** enables the [JavaScript subset](JavaScript.md) for this document. It can load up to four external classic scripts totaling 64 KiB after decompression. A second press after execution resets script changes. Local files support inline scripts only.

Image and script downloads require VirtIO. Their URLs and GET form targets must match the page's scheme, host and effective port. Zunder has no cookies, POST, uploads, module scripts or full web application runtime. All tabs share one browser process. The implementation is experimental. Run `python3 -B test_zunder_assets.py` after building to exercise the combined features on a loopback server in the ARM64 guest.
