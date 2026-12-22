# Zunder · Der Browser in LumaOS 0.10.13

[Deutsch](#deutsch) · [English](#english) · [CSS](CSS.md) · [Bilder](Image.md) · [Formulare](Forms.md) · [Sitzungen](Sessions.md) · [OAuth](OAuth.md) · [WebAuthn](WebAuthn.md) · [JavaScript](JavaScript.md)

## Deutsch

Drücke **F9** oder wähle **Zunder** in der unteren App-Leiste. Über die App-Suche geht es mit **Strg+Leertaste**, `zu` und **Enter**. In Luma kannst du auch `oeffne Zunder` eingeben.

In der **Mac-App 0.10.13** wählst du unten rechts **Internet aktivieren**. Gib etwa `example.org` ein und bestätige mit **Enter**. Eine vorher eingegebene Adresse musst du danach noch einmal bestätigen. **Internet trennen** bricht alle laufenden Abrufe ab. Die Freigabe endet beim Ausschalten der VM. Die Prüfung auf Systemupdates im Mac-Starter hat eine eigene Einstellung.

![Zunder vor der Freigabe des Gastnetzes](../Desktop/Zunder-start.png)

Zunder lädt zunächst das Dokument und verwendet dessen eingebettete Stile. **Strg+S** holt bei Bedarf die externen Stylesheets. Bilder und Skripte gibst du getrennt frei. Bei HTTPS kann die Seite bereits beim Öffnen [Cookies](Sessions.md) setzen. Verwende für die experimentelle Anmeldung nur Testdaten.

| Auf der Webseite | Bedienung |
|---|---|
| Gestaltung | **Strg+S** oder die CSS-Schaltfläche unten lädt die Stylesheets der aktuellen Seite. |
| Bilder | **F8** oder ein Klick auf einen aktiven Bildplatzhalter lädt bis zu vier Bilder der Seite. |
| Suchformular | Klicke ins Feld, gib einen Suchbegriff ein und drücke **Enter**. Prüfe die Zieladresse. Erst ein weiteres **Enter** oder **Los** sendet die Anfrage. |
| Anmeldung | Klicke ins erste Feld. Mit **Tab** und **Umschalt+Tab** wechselst du innerhalb des Formulars. **Enter** öffnet die Vorschau. Prüfe das HTTPS-Ziel und bestätige mit **Senden** oder **Enter**. |
| Cookies löschen | **Strg+K** löscht die Cookies aller Tabs und stoppt laufende Anfragen. |
| Skripte | **F7** erlaubt eingebettete Skripte und lädt unterstützte externe Skriptdateien. Erneutes **F7** setzt die ausgeführten Skripte zurück. |
| Laufenden Abruf abbrechen | **Esc** oder **Stopp**. Schon gesendete Anfragen bleiben beim Server. |

Ab der Mac-App 0.10.2 genügt das [Kernelupdate](update/README.md#deutsch). Bei älteren Versionen die [vollständige App](macos/README.md#deutsch) installieren. Ein Gastkernel allein kann weder den Adapter noch die Stammzertifikate nachrüsten. Beim Start aus dem Quellcode stellt `python3 -B desktop.py --zunder` dieselbe Freigabe bereit. Ohne Option bleibt der Gast ohne Netzgerät. `--network` aktiviert das Netz beim Start.

Beim ersten Öffnen erscheint die [Startseite](apps/browser/start.rs). Die Karten **Mit Luma starten**, **Lokale Modelle** und **Im Web lesen** öffnen kurze Anleitungen. In schmalen Fenstern heißt die erste Karte **Luma**. Alle drei Anleitungen und lokale HTML-Dateien kannst du offline lesen.

Auch die Tastenkürzel unter den Karten lassen sich anklicken. Mit **Strg+L** markierst du die Adresse, mit **Strg+T** öffnest du einen Tab. Sind alle drei Tabs belegt, wechselt die mittlere Taste zu **Strg+W** und schließt beim Anklicken den aktiven Tab. **Strg+F** zeigt die Startseite für die Suche als Text an.

## Seiten öffnen

| Ziel | So geht es |
|---|---|
| Interne Seite | **Start** anklicken oder `luma://start`, `luma://agent`, `luma://modelle` oder `luma://hilfe` eingeben und Enter drücken. |
| Lokale HTML-Datei | Mit **F4** die Dateien öffnen, eine Datei mit der Endung `.html` oder `.htm` auswählen und Enter drücken. `luma://document` kennzeichnet die lokale Ansicht. Über die Adresszeile lässt sich keine Datei öffnen. |
| HTTP | Nach der Freigabe ausdrücklich `http://` voranstellen. HTTP überträgt den Inhalt im Klartext. Das externe [ESP-AT-Modul](wifi/README.md) unterstützt ausschließlich HTTP. |
| HTTPS | Eine Domain mit Punkt oder eine vollständige Adresse eingeben. Die [HTTPS-Anleitung](HTTPS.md) beschreibt das TLS-1.3-Profil, die [Stammzertifikate](net/Roots.md) und die alternative Bindung an einzelne Server. |

## Vollbild und Lesebereich

**Vollbild** in der Titelleiste oder **F11** blendet Leiste und Dock aus. Die Seite erhält die gesamte in QEMU verfügbare Fläche bis zum Bildrand. Die Adresszeile, der Verbindungsstatus und die Systemdialoge bleiben erreichbar. Mit **Fenster** oder nochmals **F11** erhältst du Größe und Position von vorher zurück. Ein App- oder Arbeitsflächenwechsel beendet das Vollbild. Bei einer Sperre blendet LumaOS den Browser aus und zeigt ihn nach dem Entsperren wieder an. Die Vergrößern-Schaltfläche daneben lässt Leiste und Dock sichtbar.

Für den Desktop im Vollbild muss QEMU die Größe beim Start kennen. Die [Mac-App](macos/README.md#deutsch) ermittelt sie automatisch. Starte LumaOS nach dem Wechsel auf einen anderen Bildschirm neu.

## Tabs, Eingabe und Suche

Bis zu **drei Tabs** können gleichzeitig offen sein. Ein Klick auf den Titel wechselt zwischen ihnen. Jeder Tab behält sein Dokument, Stylesheets, Bilder, GET-Eingaben, Skriptzustand, Scrollposition und Verlauf. Beim Tabwechsel löscht Zunder die POST-Eingaben. Alle Tabs teilen sich den Cookie-Speicher. Beim Wechsel wird keine Seite erneut abgerufen.

| Aufgabe | Bedienung |
|---|---|
| Neuer Tab | **+** neben den Tabs oder **Strg+T**. Ein neuer Tab zeigt die drei Karten, ohne eine Seite abzurufen. |
| Tab schließen | **x** am Tab oder **Strg+W** für die aktive Seite. Nach dem Schließen des letzten Tabs erscheint wieder ein neuer Tab. |
| Neue Adresse | Direkt tippen oder **Strg+L** drücken, um die bisherige Adresse zu markieren. |
| Adresse bearbeiten | In die Adresszeile klicken. Mit den Pfeiltasten nach links und rechts den Cursor bewegen. Rücktaste löscht links, Entf rechts vom Cursor. |
| Öffnen oder neu laden | **Enter** oder **Los** bestätigt das Ziel. Bei einer bereits geöffneten Webadresse löst Enter einen erneuten Abruf aus. |
| Scrollen | Mausrad über der Seite, Pfeiltasten oder Klick auf die gewünschte Stelle am rechten Scrollbalken. Ein Radschritt bewegt drei Zeilen. Trackpads funktionieren, wenn QEMU vertikale Radimpulse überträgt. |
| Im Dokument suchen | **Suche** oder **Strg+F**. Enter und Pfeil nach unten zeigen die nächste passende Zeile, Pfeil nach oben die vorherige. Mit **x** oder erneutem **Strg+F** die Suche schließen. |

Die [Textsuche](apps/browser/find.rs) vergleicht bis zu 48 ASCII-Zeichen ohne Beachtung der Großschreibung. Sie durchsucht auch dynamisch eingefügten Text und findet Wörter über einen Wechsel der Textformatierung hinweg. Sie zählt treffende Zeilen und hebt jeweils das erste Vorkommen pro Zeile hervor. Über Zeilenumbrüche hinweg findet sie keine Treffer. Beim Vergrößern des Fensters berechnet Zunder den Umbruch neu.

Auf einem Mac kann `python3 desktop.py --mac-wifi` vor dem Start prüfen, ob die IPv4-Route über das aktive WLAN führt. Der Gast nutzt anschließend das virtuelle Ethernet von QEMU und folgt späteren Routenwechseln des Macs. Davon unabhängig bietet `--wifi-serial` HTTP über ein externes ESP-AT-Modul. Dieser Anschluss unterstützt kein HTTPS.

## Während des Ladens

Ein Tab kann jeweils einen Abruf anfordern. Die anderen Tabs und Desktop-Apps bleiben bedienbar. **Stopp** oder **Esc** verwirft den Abruf im aktuellen Tab. Schließen eines Tabs verwirft dessen Auftrag, das Schließen des Fensters alle Aufträge. Bereits versandte Daten lassen sich dadurch nicht zurückholen. Ein Tabwechsel behält den Auftrag. Sobald der Tab wieder aktiv ist, übernimmt er seine fertige Antwort.

Der [Ladedienst](browser/loader.rs) kopiert jede bestätigte Adresse und ordnet sie einem Auftrag zu. Von den drei Aufträgen nutzt jeweils einer die Netzwerkverbindung. CPU 0 wechselt während Netzwerkwartezeiten und längerer TLS-Berechnungen nach ungefähr zwei Millisekunden zum Desktop zurück. Das ist eine kooperative Zeitscheibe ohne garantierte Reaktionszeit. Die [Textkonsole](#textkonsole-und-grenzen) wartet weiterhin auf die Antwort.

![Im ARM64-Gast über TLS geladene Beispielseite](../Desktop/Zunder-https.png)

Unter [Netzwerk](Netzwerk.md) stehen die Startbefehle und ein Beispielserver für einen lokalen Test.

## Links, Verlauf und Verbindungsstatus

Ein Klick auf einen internen Link öffnet die Anleitung sofort. Ein externes Ziel erscheint zunächst zur Prüfung. Ein Klick in die Adresszeile oder die Rücktaste verwirft die Vorschau. Lange Ziele zeigt Zunder über dem Dokument an. Falls das Ziel nicht vollständig in die Vorschau passt, vor dem Bestätigen das Fenster vergrößern. Auch ein Link in einer lokalen Datei löst erst mit **Enter** oder **Los** einen Netzabruf aus.

- Einfache relative Weblinks behalten Protokoll, Host und Port der geladenen Seite bei. Unterstützt sind Pfade ab dem aktuellen Verzeichnis und ab dem Serverstamm. Ein Link aus einer lokalen Datei ins Netz braucht eine vollständige Adresse.
- Bei einer absoluten Adresse vor dem Bestätigen das Protokoll prüfen. Ein ausdrücklich gewählter `http://`-Link bleibt auch nach einer HTTPS-Seite unverschlüsselt. Bei einem TLS-Fehler gibt es keinen automatischen Wechsel auf HTTP. Bei einem **HTTPS-GET für ein Dokument** folgt Zunder bis zu fünf Weiterleitungen mit Status 301, 302, 303, 307 oder 308. Er prüft das Zertifikat für jede neue Verbindung und zeigt am Ende die Zieladresse. Schleifen, unzulässige Ziele und ein Wechsel von HTTPS auf HTTP brechen den Abruf ab.
- Führt eine Weiterleitung zu einer anderen Herkunft mit Abfrageparametern, muss sie die gesonderte [OAuth-Prüfung](OAuth.md) bestehen. Für [POST-Formulare](#anmeldung-und-sitzungen) gilt eine eigene Regel. Bei Fetch, Bildern, Skripten und Stylesheets folgt Zunder keiner Weiterleitung.
- **<** und **>** führen zurück und vor. Außerhalb der Adresseingabe und der Suche funktionieren dafür auch die Pfeiltasten nach links und rechts. Für HTTP und HTTPS ist wieder eine Bestätigung erforderlich. Der [Verlauf](apps/browser/controls.rs) speichert im Arbeitsspeicher bis zu fünf Adressen pro Richtung und Tab. Lokale Dateien erneut über **F4** öffnen.

Die Fußzeile zeigt die Herkunft der geöffneten Seite. Erst **HTTPS / Zertifikat geprüft** bestätigt eine vom Kernel über eine unterstützte Zertifikatskette oder ein vorgegebenes Serverzertifikat geprüfte Verbindung. Eine eingetippte HTTPS-Adresse allein bestätigt noch keine Verbindung. Die Prüfung gilt für den Transport. Der Inhalt kann trotzdem irreführend sein.

## HTML und CSS

Der [Solarbericht](test_zunder_energy.py) nutzt in 0.10.13 `clamp()` für die Breite der Seite. Bei einem Klick liest JavaScript die Messwerte aus den `data-*`-Attributen der Elemente und ändert Texte und Klassen. Zunder berechnet die Breiten der drei Balken neu. Die Werte sind Beispieldaten.

![Wochenertrag auf der lokalen Testseite](../Desktop/Zunder-0.10.13.png)

Die [Projektübersicht](test_zunder_workspace.py) zeigt den Stand von 0.10.12. JavaScript verschiebt die Klasse `active` auf den gewählten Filter und ändert den Text in allen Karten. Das Grid steht in einer zentrierten Spalte mit einer Höchstbreite von 708 Pixeln. Zunder ordnet die Karten mit `:first-child` und `:nth-child()` farblich zu. Die Zuordnung bleibt beim Umbruch erhalten.

![Lokale Aufgabenübersicht im laufenden Gast](../Desktop/Zunder-0.10.12.png)

Im [Wochenplan](test_zunder_portal.py) steuert ein JavaScript-Ereignis alle drei Karten. Beim Wechsel zur nächsten Woche bleibt der Netzwerkzähler unverändert. Im schmaleren Browserfenster rutscht der letzte Termin unter die ersten beiden. Über `:enabled` und `:disabled` erhält die Exporttaste eine eigene Farbe. Auch mit zugewiesenem Klickhandler bleibt sie inaktiv.

![Lokale Wochenplanung in Zunder nach dem Umschalten](../Desktop/Zunder-0.10.11.png)

[Schaltflächen mit Skript](apps/javascript.rs) verwenden bei gesetztem Hintergrund die Farben, Innenabstände und Eckenradien des Seitenstils. Bei `display: inline-block` können mehrere Tasten nebeneinanderstehen. Ein Klick in den Innenabstand aktiviert die Taste. Der Außenabstand zwischen den Tasten bleibt frei.

Die [Zeilenberechnung](apps/browser/inline.rs) hält bis zu zehn Textabschnitte mit eigener Formatierung oder Linkadresse in einer Zeile. Bei Platzmangel oder einem elften Abschnitt beginnt eine neue Zeile. So stehen Links in Kopf- und Fußzeilen nebeneinander und der Zwischenraum bleibt inaktiv. Eine Flex- oder Grid-Karte mit eigenem Link reagiert auch im Innenabstand. Neben den primären Zeilenzielen gibt es bis zu 96 zusätzliche Klickflächen pro Ansicht.

![Lokale Beispielseite Seewind in Zunder](../Desktop/Zunder-0.10.10.png)

Der [HTML-Parser](apps/browser.rs) unterstützt Überschriften, Absätze, einfache Listen, Zitate, vorformatierten Text, Trennlinien, ausgewählte HTML-Zeichenreferenzen und Links. Zunder liest UTF-8 und wandelt als ISO-8859-1 oder Latin1 ausgewiesenes HTML vor dem Anzeigen in UTF-8 um. Das Ergebnis muss in den 1-MiB-Dokumentpuffer passen. Die Schrift zeigt die im Desktop enthaltenen lateinischen und [chinesischen Zeichen](../Desktop/fonts/README.md) an. Bei fehlenden Zeichen erscheint ein Fragezeichen. Gibt die Verbindung einen HTTP-Status ohne darstellbaren Inhalt zurück, unterscheidet Zunder unter anderem leere Antworten, erforderliche Anmeldung, verweigerten Zugriff, zu viele Anfragen und Serverfehler.

Zunder setzt Fließtext in einer Proportionalschrift. Zeilenumbruch, anklickbare Links und markierte Suchtreffer verwenden dieselben [Zeichenbreiten](apps/widths.rs). In `<pre>` bleibt die Breite jedes Zeichens gleich, damit Spalten ausgerichtet bleiben.

Die [CSS-Auswertung](CSS.md) berücksichtigt bis zu **96 Selektoren** aus eingebetteten und nachgeladenen Stylesheets. Unterstützt sind unter anderem Kombinationen aus Elementen, Klassen, IDs und einfachen Attributen, direkte Kinder mit `>` sowie Nachfahren mit Leerzeichen. Zunder berücksichtigt die Spezifität, die Reihenfolge im Dokument und `!important`. Zusätzlich lassen sich Farben über `:root` und `var()` wiederverwenden. Bei einer Größenänderung wertet Zunder Medienabfragen erneut aus. Bereits heruntergeladene Stile bleiben dabei im Tab.

```html
<style>
  :root { --akzent: #116c5c; }
  main > p.hinweis { color: var(--akzent); font-weight: 700; }
  @media screen and (min-width: 700px) {
    .hinweis { text-align: center; background: #e6efeb; }
  }
</style>
<main><p class="hinweis">Für Samstag</p></main>
```

**Strg+S** lädt die ersten vier zulässigen `<link rel="stylesheet">`-Quellen mit zusammen höchstens 32 KiB nach dem Entpacken. Bei breitem Fenster erscheint dafür eine Schaltfläche in der Fußzeile. Die Dateien müssen als `text/css` ankommen. Bei einem Tabwechsel bleiben die geladenen Stile erhalten. Zunder ruft weder `@import` noch in CSS verlinkte Bilder oder Schriften ab.

Flexbox richtet beispielsweise eine Navigationsleiste aus. Grid verteilt Textkarten auf mehrere Spalten. Die [Layoutberechnung](apps/browser/layout.rs) misst den Text, ermittelt die verfügbare Breite und ordnet jedem Link seine Klickfläche zu. Bei komplexen Elementen wie verschachtelten Layouts, Bildern oder Formularen kann Zunder zum normalen Zeilenfluss zurückkehren. Die Verschachtelung ist auf 24 Ebenen begrenzt.

![Flexbox-Leiste und Karten auf drei Spalten](../Desktop/Zunder-0.10.5.png)

## Bilder und Formulare

Auf einer erfolgreich geladenen Webseite müssen Stylesheets, Bildquellen, externe Skripte und Formularziele dieselbe Herkunft wie das Dokument haben. Das bedeutet gleiches Protokoll, gleicher Host und gleicher effektiver Port. So darf eine Seite unter `https://example.org` Daten von `https://example.org:443` laden. Eine andere Subdomain oder ein Wechsel zu HTTP ist dafür gesperrt. Externe Stylesheets, Bilder und Skriptdateien erfordern VirtIO. Während eines Abrufs, der Suche, einer Adresseingabe oder einer Linkvorschau sind **Strg+S**, **F8** und **F7** gesperrt.

**Bilder.** Ein Platzhalter zeigt den Alternativtext des Bildes, sofern vorhanden. **F8** oder ein Klick auf einen aktiven Platzhalter lädt die ersten vier zulässigen `img`-Quellen des Dokuments gemeinsam. Erneutes **F8** lädt sie neu. Bei einem Fehler bleibt ein Platzhalter stehen. Der [Bilddecoder](Image.md) verarbeitet PNG, Baseline-JPEG, ein Einzelbild im GIF-Format und unkomprimierte BMP-Dateien. Die Quelle darf höchstens 256 KiB und 65.536 Pixel bei maximal 1.024 Pixeln pro Achse umfassen. Für die Anzeige stehen pro Tab insgesamt 65.536 Pixel zur Verfügung. Zunder skaliert auf höchstens 420 × 192 Pixel je Bild.

**Suche per GET.** Die [Formularansicht](Forms.md) bietet Text- und Suchfelder, Kontrollkästchen, Optionsgruppen und Schaltflächen zum Absenden oder Zurücksetzen. Die Rücktaste verwirft die Vorschau und erhält die Suchbegriffe. **Gib bei GET keine vertraulichen Daten ein.** Die Angaben stehen auch bei HTTPS in der Adresse und können im Verlauf sowie in Serverprotokollen auftauchen.

## Anmeldung und Sitzungen

**Passkeys** oder **Strg+Umschalt+P** öffnet die [lokale Verwaltung](WebAuthn.md#passkeys-verwalten) mit Liste, PIN-Wechsel und Einzelentfernung. Das funktioniert auch ohne Internet.

Bei [WebAuthn](WebAuthn.md) zeigt der Browser die Website, die einen lokalen Schlüssel anlegen oder verwenden möchte. Prüfe den Host und gegebenenfalls den Port. **Leertaste** oder der grüne Knopf bestätigt den Vorgang. **Esc** bricht ab. Für einen Passkey wechselt LumaOS in einen eigenen PIN-Dialog. Bei der ersten Einrichtung gibst du die PIN mit 6 bis 12 Ziffern zweimal ein. Die danach angeforderte Übertragung der Antwort per Fetch braucht eine eigene Freigabe.

Für die [Anmeldung über einen zweiten HTTPS-Dienst](OAuth.md) öffnest du die Startadresse der Web-App und prüfst den angezeigten Anbieter und die Rücksprungadresse. **Enter** öffnet die Anmeldeseite. **Esc** bricht ab. Die Web-App muss den Autorisierungscode mit PKCE auf ihrem eigenen Server einlösen. Zunder erkennt die Autorisierungsadressen von Google und GitHub. Die Anmeldung mit echten Konten bei diesen Anbietern bleibt ungeprüft. Alle Schritte laufen im Gast.

1. Öffne eine Testseite mit [geprüftem HTTPS](HTTPS.md). Fülle die Felder des [POST-Formulars](Forms.md) aus. Das Passwortfeld zeigt Sternchen.
2. Drücke **Enter** oder klicke auf die Schaltfläche im Formular. Prüfe in der Vorschau das Ziel. Die eingegebenen Werte bleiben ausgeblendet. **Abbrechen** oder die **Rücktaste** verwirft die Eingaben.
3. **Senden** oder **Enter** überträgt die Daten im Anfragekörper. Ein Server kann anschließend mit Status 302 oder 303 einmal zu einem GET derselben Herkunft führen. Zunder sendet dabei die Formulardaten kein zweites Mal.
4. Zum Abmelden verwende zuerst die Abmeldefunktion der Website. Anschließend löscht **Strg+K** sämtliche lokalen Cookies und stoppt laufende Anfragen. Bereits angezeigte Seiten können weiterhin sichtbar sein. Schließe diese Tabs einzeln.

Zunder hält bis zu 24 [Cookies](Sessions.md) für alle Tabs im Arbeitsspeicher. Er sendet passende Cookies nur über HTTPS an denselben Host und Port und berücksichtigt den Pfad. Auch nachgeladene Stylesheets, Bilder und Skriptdateien können sie bei HTTPS-Anfragen mitführen. Das Trennen des Gastnetzes oder Schließen des Browserfensters löscht die Cookies ebenfalls. Eine serverseitige Sitzung kann dabei bestehen bleiben.

Über alle Formulare eines Dokuments hinweg sind bis zu 16 Bedienelemente einschließlich versteckter POST-Felder möglich. Der kodierte POST-Inhalt ist auf 4.096 Byte begrenzt. Datei-Uploads und mehrzeilige Eingaben fehlen.

## JavaScript pro Dokument

**F7** aktiviert die [JavaScript-Teilmenge](JavaScript.md) für das aktuell geladene Dokument. Das funktioniert bei einer nicht leeren lokalen HTML-Datei und bei nicht leeren Webantworten mit Status 200. HTTPS setzt zusätzlich die bestätigte TLS-Verbindung voraus. Während der Adresseingabe oder einer Linkvorschau sind Skriptaktionen gesperrt.

Auf Webseiten lädt Zunder nach **F7** bis zu vier klassische externe Skriptdateien mit insgesamt höchstens 64 KiB nach dem Entpacken. Eine fünfte zulässige Quelle sperrt den gesamten Skriptabruf. Eingebettete und externe Skripte laufen in Dokumentreihenfolge, externe Skripte mit `defer` anschließend. Bei lokalen Dateien bleiben nur eingebettete Skripte verfügbar.

Seiten können mit Funktionen, Pfeilfunktionen und Textvorlagen ihren Text ändern. Für API-Aufrufe gibt es schreibgeschützte Objekte und Arrays, `JSON.parse`, `JSON.stringify`, `?.`, `??` und einen begrenzten [Ablauf mit `async` und `await`](JavaScript.md#daten-mit-post-senden). Der Interpreter unterstützt `DOMContentLoaded` und bis zu zwei Klickhandler je Schaltfläche. Skripte können keine Formularwerte oder Cookies auslesen und keine Dateizugriffe oder Agentenbefehle auslösen.

Mit `fetch` kann die Seite GET und POST an ihre eigene HTTPS-Herkunft vorschlagen. Prüfe die **gesamte Adresse** einschließlich der Suchparameter. Der Server erhält auch passende Sitzungscookies. **Enter** erlaubt genau diese Anfrage, **Esc** verwirft sie. Der Browser stellt bis zu 1.024 Byte Text oder 4 KiB JSON für die Weiterverarbeitung bereit. Erneutes **F7** zeigt die ursprüngliche Seite. Beim Aktualisieren oder Laden eines anderen Dokuments werden Variablen und Schaltflächenbindungen gelöscht. Auch auf demselben Server muss die nächste Seite neu freigegeben werden. Interne Seiten und die Textkonsole bleiben ohne Skriptausführung.

### Mit Fetch Daten speichern

Die [Testanwendung](test_fetch_post.py) legt eine Aufgabe für eine Magazinredaktion an. Nach **F7** zeigt Zunder, was die Seite senden möchte. Die Adresse bleibt auf derselben HTTPS-Herkunft. Bei POST stehen darunter das Format, die Bytezahl und die vollständigen Nutzdaten. Verwende nur Testdaten. Die Vorschau zeigt auch vertrauliche Angaben im Klartext.

![Freigabe einer JSON-Anfrage mit Zieladresse und Daten](../Desktop/Zunder-Fetch-POST.png)

Mit den Pfeiltasten blätterst du durch längere Inhalte. Erst auf der letzten Seite kannst du mit **Senden** oder **Enter** bestätigen. **Esc** oder die Rücktaste bricht ab. Zunder überträgt maximal 1.024 Byte und unterstützt JSON, einfachen Text und URL-kodierte Formulardaten. Eine Weiterleitung verwirft der Browser bei Fetch. Wenn nach dem Senden die Verbindung abbricht, kann der Server die Änderung schon gespeichert haben.

Die App übernimmt die vom Server vergebene Aufgabennummer und den Termin. Der Test vergleicht die aktualisierten Felder mit der erneut vom Server geladenen Seite.

![Der gespeicherte Termin im Redaktionsplan](../Desktop/Zunder-0.10.6.png)

## Textkonsole und Grenzen

Im Agenten `ende` eingeben oder den [Kernelmonitor](Netzwerk.md) direkt starten. Im Monitor **f** drücken und bei `URL>` eine Adresse mit Enter bestätigen. Die Konsole zeigt den Status und den ersten Bildschirmausschnitt als Text. Im Verlauf des Host-Terminals können auch bei HTTPS die eingegebene Adresse und der angezeigte Inhalt sichtbar bleiben. Keine Zugangsdaten oder vertraulichen URLs eingeben.

Die Adresse fasst bis zu 512 Byte. Für lokale HTML-Dateien und den Empfang einer Antwort über VirtIO gelten **256 KiB**. Auf dem Desktop darf ein einzelnes gzip-Element nach dem Entpacken als Dokument einschließlich eingebetteter Stile und Skripte bis zu **1 MiB** groß sein. Zunder prüft die vollständige Ausgabe und ihre CRC vor der Anzeige. Ein Fehler oder eine Überschreitung verwirft die ganze Seite. Für Bilder und andere externe Ressourcen bleiben es auch entpackt höchstens 256 KiB. Die Textkonsole fordert unkomprimierte Antworten an. Sie bietet keine interaktiven Formulare und lädt keine externen Stylesheets, Bilder oder Skripte. Beim ESP-AT-Modul ist der Empfang auf 64 KiB begrenzt.

Zunder unterstützt keine Audio- oder Videowiedergabe. Die JavaScript- und CSS-Teilmenge reicht für einfache interaktive Seiten. Große Webanwendungen und Anmeldungen über Drittanbieter können scheitern.

## Ausführung und Tests

Zunder läuft als eigene EL0-Instanz mit ASID 137, Fenster-ID 6 und Programm-ID 10. Die [Speicheraufteilung](app_abi.rs) umfasst 1.568 private Datenseiten zu je 4 KiB. Mit Stack und Verwaltungsseiten belegt der Prozess 1.591 Seitenrahmen. Auf den ersten 32 Seiten liegen unter anderem Adressen, Verlauf, Formular- und Skriptzustand. Das aktive Dokument belegt die Seiten 32 bis 287. Die [Tabverwaltung](apps/browser/tabs.rs) hält hinter dem Stack drei separate Speicherplätze zu je 256 Seiten. Der Platz des aktiven Tabs dient beim Entpacken als temporärer Speicher. Beim Wechsel liest sie die CSS-Regeln neu ein. Der [Ressourcendienst](apps/browser/assets.rs) verwaltet zusätzlich je Tab 93 Seiten für Metadaten, JavaScript-Objekte, Skriptquellen, Bildpixel und Stylesheets sowie acht gemeinsam genutzte Layoutseiten, eine Seite für CSS-Breitenberechnungen und drei temporäre Puffer mit zusammen 224 Seiten. Die [Wiederherstellung](desktop/recovery.rs) reserviert 1.344 Seiten und kopiert bis zu 1.341 davon. Drei Seiten für Zeichenbefehle und die temporären Decoderpuffer werden ausgelassen. Beim Zeichnen nutzt Zunder 13 gerade freie Seiten des Bilddecoders für bis zu 416 weitere Zeichenbefehle. Zusammen mit den 96 ursprünglichen Befehlen passen damit auch lange Absätze und Links in ein hohes Browserfenster. Andere Apps behalten ihre bisherige Grenze.

Der [Fensterdienst](desktop/service.rs) prüft Absender und Eingabeereignis. Der [Browserdienst](browser.rs) prüft die Adresse und kopiert das Dokument seitenweise. Bei POST, `fetch` und beim Nachladen von CSS, Bildern und Skripten vergleicht der Kernel die Herkunft mit der gespeicherten Dokumentadresse. Für nachgeladene Dateien prüft er zusätzlich den Medientyp. Nur die Dateien-App kann ein lokales Dokument zum Lesen auswählen. Alle Seiten derselben Browsersitzung teilen sich eine Browserinstanz. Eine eigene Isolation je Website und eine unabhängige Sicherheitsprüfung stehen aus.

Nach dem [Build](README.md) können im Verzeichnis `Kernel` die folgenden Prüfungen ausgeführt werden.

| Befehl | Gegenstand |
|---|---|
| [`python3 test_zunder_energy.py --screen solar.ppm`](test_zunder_energy.py) | Zeiträume wechseln, Balken und Klickflächen prüfen, Fenster verkleinern und Wochenansicht speichern. |
| [`python3 test_layout.py`](test_layout.py) | Flexbox, Grid, Abstände und Klickflächen im Gastfenster. |
| [`python3 test_fetch.py`](test_fetch.py) | Bestätigte HTTPS-Abrufe, JSON, Text, abgelehnte Ziele und Fehler. |
| [`python3 test_fetch_post.py`](test_fetch_post.py) | Bestätigtes Speichern, Sitzungscookie, sichtbare Antwort, Seitenwechsel, Abbruch, abgelehnte Ziele. |
| [`python3 test_aspect.py`](test_aspect.py) | Bildschirmgeometrie, Vollbild, Wiederherstellen, Leisten, Sperre und Speichernutzung. |
| [`python3 test_zunder_portrait.py`](test_zunder_portrait.py) | 112 sichtbare Zeilen im Hochformat, Link am Ende des Dokuments und Rückkehr aus der Passkey-Verwaltung. |
| [`python3 test_zunder_scroll.py`](test_zunder_scroll.py) | Radimpulse über relative Maus und Tablet, Fokus und Formulare. |
| [`python3 test_zunder_redirects.py`](test_zunder_redirects.py) | Lokale HTTPS-Weiterleitungen, Zielwechsel, Cookie-Grenzen, Latin-1, Fehlerfälle und Abbruch. |
| [`python3 test_zunder_documents.py`](test_zunder_documents.py) | Drei gleichzeitig geöffnete gzip-Dokumente bis genau 1 MiB. Prüft den letzten Absatz und die Adresse nach Tabwechsel und Schließen sowie die Ablehnung fehlerhafter oder übergroßer Antworten. |
| [`python3 test_zunder_endurance.py`](test_zunder_endurance.py) | Lokaler Dauerlauf mit großen und kleinen Antworten, Tabwechsel, Abbruch, Vollbild und Netzfreigabe. Mit `--cycles 64` lädt Zunder 128 Dokumente ohne Lesepausen. Mit `--accel auto --seconds 5100` läuft dieselbe Sitzung mindestens 85 Minuten. `--viewport 1736 1093` prüft zusätzlich die Ränder eines Mac-Displays und den Speicherverbrauch bei Vollbildwechseln. |
| [`python3 test_passkeys.py --manage`](test_passkeys.py) | PIN ändern und Schlüssel entfernen. Mit `--capacity` werden alle 16 Plätze getestet. Die separaten Läufe `--idle`, `--pages` und `--languages` prüfen Zeitlimit, Blättern und alle Sprachpakete. |
| [`python3 test_passkeys.py`](test_passkeys.py) | PIN-Einrichtung, auffindbare Passkeys, Sperre über Neustart, erneute Freigabe und beschädigter Speicher. Mit `--multi` zwei Konten beim selben Dienst. |
| [`python3 test_zunder_providers.py`](test_zunder_providers.py) | Beide OAuth-Anbieterprofile im isolierten Testnetz mit simulierten Konten, Profilprüfung und Abmeldung. |
| [`python3 test_webauthn.py`](test_webauthn.py) | Registrierung, Anmeldung nach Neustart, Signaturprüfung, anderer Host, abgelaufene Anfrage und zweites Laufwerk. |
| [`python3 test_zunder_oauth.py`](test_zunder_oauth.py) | Zwei HTTPS-Dienste, Anmeldung, Rücksprung, PKCE und geschützter Bereich. |
| [`python3 test_zunder_login.py`](test_zunder_login.py) | Lokales HTTPS-Testkonto, maskierte Eingabe, abgelehnte und erfolgreiche Anmeldung, Cookies, 303, CSS und JavaScript der angemeldeten Sitzung, Abmeldung und Zurückweisen einer fremden Weiterleitung. Node.js und OpenSSL laufen auf dem Host. |
| [`python3 test_zunder_workspace.py`](test_zunder_workspace.py) | Projektfilter mit `classList`, `className`, Positionsselektoren, Neuberechnung ohne Netzabruf und Rückkehr zum Ausgangszustand mit F7. `--screen projekte.ppm` speichert den Zustand nach dem ersten Klick. |
| [`python3 test_zunder_portal.py`](test_zunder_portal.py) | Wochenplan mit `querySelectorAll()`, `for…of`, gemeinsamem Klickhandler, drei aktualisierten Textknoten, deaktivierter Taste und Spaltenumbruch. `--screen plan.ppm` speichert den Zustand nach dem ersten Klick. |
| [`python3 test_zunder_inline.py`](test_zunder_inline.py) | Lokale Navigation, Textsuche über mehrere Formatierungen, getrennte Linkziele, Formularbreiten, Umbruch und Klicks nach dem Verkleinern. Mit `--screen seewind.ppm` wird der Gastbildschirm gespeichert. |
| [`python3 test_css.py`](test_css.py) | Vergleich der Gastpixel vor und nach **Strg+S**, Kaskade, Schriftgewicht, Breitenabfragen, gzip, Medientyp, 96 Regeln und Tabwechsel. |
| [`python3 test_browser.py`](test_browser.py) | Textausgabe, Dokumentgrenzen, Klick auf die erste Anleitung der Startseite, Linkvorschau, drei Tabs, Adresskorrektur, Vor- und Zurückblättern, CSS-Farben im Gastbild, Suche und lokale Dateien |
| [`python3 test_javascript.py`](test_javascript.py) | JSON-Listen, Funktionen, Vorlagen, Klicks, eingebettete und externe Skripte, gzip, Tabwechsel und Ausführungsgrenzen |
| [`python3 test_zunder.py`](test_zunder.py) | Lokaler Server mit verzögerter Antwort, weitere App, Tabwechsel, 256 KiB, Abbruch und Freigabe. Mit `--provider-pages` prüft der Gast die öffentlichen Google- und GitHub-Seiten ohne Anmeldung. Mit `--public` öffnet Zunder außerdem `example.org`, `www.rfc-editor.org` und `google.de` und prüft, ob die Google-Suche sichtbar ist. |
| [`python3 test_zunder_assets.py`](test_zunder_assets.py) | Lokale Wetterseite mit gzip, PNG, externem JavaScript und GET-Formular. Prüft auch JPEG, statisches GIF, BMP, Transparenz, späte CSS-Regeln und Links, Herkunft, Medientyp, Abbruch, erneute Freigabe nach Netztrennung und ungültige gzip-Daten. |
| [`python3 test_forms.py`](test_forms.py) | Eingaben, Auswahl, Vorschau, Bestätigung und beim Server eingegangene Adressen im ARM64-Gast. |
| [`python3 test_image.py`](test_image.py) | Decoder und Größenlimits auf dem Entwicklungsrechner. |
| [`python3 test_zunder_tls.py`](test_zunder_tls.py) | Lokale Gegenstellen mit gültigen und abgelehnten Zertifikatsketten. |
| [`python3 test_https.py`](test_https.py) | Zwei lokale TLS-Server, Tabwechsel, Zertifikatsprüfung sowie eingebettetes und externes JavaScript über HTTPS. Auf dem Host werden zusätzlich Node.js und OpenSSL benötigt. |

## English

Run `python3 -B test_zunder_energy.py --screen solar.ppm` to try the [solar dashboard](test_zunder_energy.py) in a disposable guest. Switching from today to seven days reads `dataset` properties and updates the bars, labels and scale with no additional request. The test saves the weekly view, restores the initial state and checks a smaller window.

The [project board](test_zunder_workspace.py) changes three cards and the active button with `classList.toggle()` and `className`. Try `python3 -B test_zunder_workspace.py --screen projects.ppm`. It checks the rendered pixels, restores classes and text on script shutdown and verifies the grid at a narrower width. Native single-choice controls in simple forms respond to the arrow keys. Review the URL for GET and the destination for POST before confirming.

The [weekly planner](test_zunder_portal.py) uses a shared event handler to change three appointments and the heading. Try `python3 -B test_zunder_portal.py --screen plan.ppm` after building the guest. The test clicks inside a button’s padding, checks that a disabled button and the gap are inert, restores the first week, then resizes the window. All changes happen locally. See [responsive CSS](CSS.md) and [JavaScript](JavaScript.md#english).

Click into a sign-in form and use **Tab** and **Shift+Tab** to move between controls. Confirm each HTTPS POST separately. The [public-page check](test_zunder.py) examines blank fields and cancels any review. [Full sign-in tests](OAuth.md#english) use local services. Real Google and GitHub sign-in is unverified.

**Full screen** or **F11** lets Zunder use the complete guest framebuffer. **Window** or **F11** restores the previous size and position. Scroll the active page with the wheel or arrow keys. Trackpad scrolling requires QEMU to pass through vertical wheel events. **Passkeys** or **Ctrl+Shift+P** opens [local key management](WebAuthn.md#english) even when offline.

Ordinary HTTPS page requests follow at most five redirects, with a new certificate check on every connection. A cross-origin redirect with a query requires the separate OAuth flow. HTTP downgrade, loops and redirects for fetch or subresources are blocked. HTML labelled ISO-8859-1 is converted to UTF-8 within the document size limit.

Open Zunder with **F9**. In the Mac app, choose **Enable internet**, enter a domain such as `example.org` and press **Enter**. From the `Kernel` directory, `python3 -B desktop.py --zunder` offers the same switch. **Ctrl+L** selects the address, **Ctrl+T** opens a tab, **Ctrl+W** closes one and **Ctrl+F** searches the page. **Esc** stops a pending request.

Each of the three tabs retains its own document, stylesheets, images, GET entries and script state. Switching tabs clears POST input. Local HTML files and network responses over VirtIO are capped at **256 KiB**. A single gzip member can expand to **1 MiB** for a desktop document. Other resources retain the 256 KiB output limit. A size or checksum mismatch discards the entire response.

- **Ctrl+S** loads up to four external [stylesheets](CSS.md) totaling 32 KiB after decompression. Zunder supports up to 96 selectors, including compound selectors. Simple media queries can adapt styles to the window width.
- **F8** or a click on an active placeholder requests the first four eligible [images](Image.md) together. Supported formats include PNG, baseline JPEG, single-frame GIF and uncompressed BMP.
- **F7** enables [JavaScript](JavaScript.md) for this document. It can load up to four classic scripts totaling 64 KiB after decompression. Array methods including `map`, `filter` and `find`, named and arrow functions, template literals, `DOMContentLoaded` and click handlers are available. Fetch supports a limited form of async functions with await, JSON conversion and optional chaining. Scripts cannot read cookies or form values. Local files support inline scripts only.
- Flexbox and Grid support navigation rows and text cards. See the [layout tests](test_layout.py) for working examples.
- Each `fetch` requires approval for a same-origin HTTPS GET or POST. Review the full POST body (up to 1,024 bytes) before confirming. Redirects are blocked. The response can contain up to 1,024 bytes of plain text or 4 KiB of JSON. Matching cookies are sent.
- For [WebAuthn](WebAuthn.md#english), check the site and press **Space** to create or use a key. Compatible sites can request Ed25519 passkeys. Enter the local PIN only in the system prompt. A separate POST review follows when the site sends the response.
- For [OAuth](OAuth.md#english), check the provider and callback before pressing **Enter**. The app server redeems the code with PKCE. The Google and GitHub profiles were tested without signing in to a public account.
- For a [GET form](Forms.md), **Enter** previews the URL. **Enter** or **Go** confirms it. Keep private information out of query strings.
- For a POST form over verified HTTPS, check the destination and press **Enter** to confirm. **Backspace** cancels the preview and discards input. Ordinary POST requests permit one same-origin GET after a 302 or 303.

External resources require VirtIO. Their URLs and form targets must match the page's scheme, host and effective port. Up to 24 [cookies](Sessions.md) are shared across tabs in memory and scoped to HTTPS host, port and path. Use the site's logout first. **Ctrl+K** clears all local cookies and stops pending requests. Loaded pages may remain visible. Close their tabs separately.

Use test data only. This experimental browser shares one process across tabs and lacks file uploads, module scripts and full layout support. Run `python3 -B test_zunder_login.py`, `python3 -B test_css.py` and `python3 -B test_zunder_assets.py` after building to exercise the ARM64 desktop against local servers.
