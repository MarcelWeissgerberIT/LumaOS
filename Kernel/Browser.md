# Web · Der Browser in LumaOS 0.10.1

Drücke **F9** oder wähle **Web** in der unteren App-Leiste. Über die App-Suche geht es mit **Strg+Leertaste**, `we` und **Enter**. In Luma kannst du auch `oeffne Web` eingeben.

![Web mit den drei Anleitungen der lokalen Startseite](../Desktop/LumaOS-0.9.5-Web.png)

Beim ersten Öffnen erscheint die [Startseite](apps/browser/start.rs). Die Karten **Mit Luma starten**, **Lokale Modelle** und **Im Web lesen** öffnen kurze Anleitungen. In schmalen Fenstern heißt die erste Karte **Luma**. Alle drei Anleitungen und lokale HTML-Dateien kannst du offline lesen.

Auch die Tastenkürzel unter den Karten lassen sich anklicken. Mit **Strg+L** markierst du die Adresse, mit **Strg+T** öffnest du einen Tab. Sind alle drei Tabs belegt, wechselt die mittlere Taste zu **Strg+W** und schließt beim Anklicken den aktiven Tab. **Strg+F** zeigt die Startseite für die Suche als Text an.

## Seiten öffnen

| Ziel | So geht es |
|---|---|
| Interne Seite | **Start** anklicken oder `luma://start`, `luma://agent`, `luma://modelle` oder `luma://hilfe` eingeben und Enter drücken. |
| Lokale HTML-Datei | Mit **F4** die Dateien öffnen, eine Datei mit der Endung `.html` oder `.htm` auswählen und Enter drücken. `luma://dokument` kennzeichnet die lokale Ansicht. Über die Adresszeile lässt sich keine Datei öffnen. |
| HTTP | Den Desktop im Verzeichnis `Kernel` mit `python3 desktop.py --network` oder mit einem [ESP-AT-Modul](wifi/README.md) starten. Eine vollständige Adresse mit `http://` eingeben. HTTP überträgt den Inhalt im Klartext. |
| HTTPS | Beim Start mit `--network` oder `--mac-wifi` bis zu acht Ziele mit ihren vorab geprüften Serverzertifikaten angeben. Die Adresse mit `https://` muss zu Host und Port passen. Die [HTTPS-Anleitung](HTTPS.md) beschreibt das unterstützte TLS-1.3-Profil. |

## Tabs, Eingabe und Suche

Bis zu **drei Tabs** können gleichzeitig offen sein. Ein Klick auf den Titel wechselt zwischen ihnen. Jeder Tab behält sein Dokument einschließlich Skriptzustand, die Scrollposition und seinen eigenen Verlauf. Beim Wechsel wird keine Seite erneut abgerufen.

| Aufgabe | Bedienung |
|---|---|
| Neuer Tab | **+** neben den Tabs oder **Strg+T**. Ein neuer Tab zeigt die drei Karten, ohne eine Seite abzurufen. |
| Tab schließen | **x** am Tab oder **Strg+W** für die aktive Seite. Nach dem Schließen des letzten Tabs erscheint wieder ein neuer Tab. |
| Neue Adresse | Direkt tippen oder **Strg+L** drücken, um die bisherige Adresse zu markieren. |
| Adresse bearbeiten | In die Adresszeile klicken. Mit den Pfeiltasten nach links und rechts den Cursor bewegen. Rücktaste löscht links, Entf rechts vom Cursor. |
| Öffnen oder neu laden | **Enter** oder **Los** bestätigt das Ziel. Bei einer bereits geöffneten Webadresse löst Enter einen erneuten Abruf aus. |
| Scrollen | Pfeil nach oben oder unten drücken oder die gewünschte Stelle am rechten Scrollbalken anklicken. |
| Im Dokument suchen | **Suche** oder **Strg+F**. Enter und Pfeil nach unten zeigen die nächste passende Zeile, Pfeil nach oben die vorherige. Mit **x** oder erneutem **Strg+F** die Suche schließen. |

Die [Textsuche](apps/browser/find.rs) vergleicht bis zu 48 ASCII-Zeichen ohne Beachtung der Großschreibung. Sie durchsucht auch dynamisch eingefügten Text. Sie zählt treffende Zeilen und hebt jeweils das erste Vorkommen pro Zeile hervor. Über Zeilenumbrüche hinweg findet sie keine Treffer. Beim Vergrößern des Fensters berechnet Web den Umbruch neu.

Auf einem Mac kann `python3 desktop.py --mac-wifi` vor dem Start prüfen, ob die IPv4-Route über das aktive WLAN führt. Der Gast nutzt anschließend das virtuelle Ethernet von QEMU und folgt späteren Routenwechseln des Macs. Davon unabhängig bietet `--wifi-serial` HTTP über ein externes ESP-AT-Modul. Dieser Anschluss unterstützt kein HTTPS.

Unter [Netzwerk](Netzwerk.md) stehen die Startbefehle und ein Beispielserver für einen lokalen Test. Der Browser wartet auf die Antwort oder das Zeitlimit. Währenddessen kann die Oberfläche kurz stehen bleiben.

## Links, Verlauf und Verbindungsstatus

Ein Klick auf einen internen Link öffnet die Anleitung sofort. Ein externes Ziel erscheint zunächst zur Prüfung. Ein Klick in die Adresszeile oder die Rücktaste verwirft die Vorschau. Lange Ziele zeigt Web über dem Dokument an. Falls das Ziel nicht vollständig in die Vorschau passt, vor dem Bestätigen das Fenster vergrößern. Auch ein Link in einer lokalen Datei löst erst mit **Enter** oder **Los** einen Netzabruf aus.

- Einfache relative Weblinks behalten Protokoll, Host und Port der geladenen Seite bei. Unterstützt sind Pfade ab dem aktuellen Verzeichnis und ab dem Serverstamm. Ein Link aus einer lokalen Datei ins Netz braucht eine vollständige Adresse.
- Bei einer absoluten Adresse vor dem Bestätigen das Protokoll prüfen. Ein ausdrücklich gewählter `http://`-Link bleibt auch nach einer HTTPS-Seite unverschlüsselt. Bei einem TLS-Fehler gibt es keinen automatischen Wechsel auf HTTP. Weiterleitungen folgt Web ebenfalls nicht automatisch.
- **<** und **>** führen zurück und vor. Außerhalb der Adresseingabe und der Suche funktionieren dafür auch die Pfeiltasten nach links und rechts. Für HTTP und HTTPS ist wieder eine Bestätigung erforderlich. Der [Verlauf](apps/browser/controls.rs) speichert im Arbeitsspeicher bis zu fünf Adressen pro Richtung und Tab. Lokale Dateien erneut über **F4** öffnen.

Die Fußzeile zeigt die Herkunft der geöffneten Seite. Erst **HTTPS / Zertifikat geprüft** bestätigt eine vom Kernel für das vorgegebene Zertifikat geprüfte Verbindung. Eine eingetippte HTTPS-Adresse allein bestätigt noch keine Verbindung. Die Prüfung gilt für den Transport. Der Inhalt kann trotzdem irreführend sein.

## HTML und CSS

Der [HTML-Parser](apps/browser.rs) unterstützt Überschriften, Absätze, einfache Listen, Zitate, vorformatierten Text, Trennlinien, ausgewählte HTML-Zeichenreferenzen und Links. Web liest UTF-8 und zeigt die im Desktop enthaltenen lateinischen und [chinesischen Zeichen](../Desktop/fonts/README.md) an. Bei fehlenden Zeichen erscheint ein Fragezeichen.

Web setzt Fließtext in einer Proportionalschrift. Zeilenumbruch, anklickbare Links und markierte Suchtreffer verwenden dieselben [Zeichenbreiten](apps/widths.rs). In `<pre>` bleibt die Breite jedes Zeichens gleich, damit Spalten ausgerichtet bleiben.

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

## JavaScript pro Dokument

**F7** aktiviert die [JavaScript-Teilmenge](JavaScript.md) für das aktuell geladene Dokument. Das funktioniert bei einer nicht leeren lokalen HTML-Datei und bei nicht leeren Webantworten mit Status 200. HTTPS setzt zusätzlich die bestätigte TLS-Verbindung voraus. Während der Adresseingabe oder einer Linkvorschau sind Skriptaktionen gesperrt.

Der Interpreter kann Text ändern und Klicks auf Schaltflächen verarbeiten. Er kann keine Netzabrufe, Dateizugriffe oder Agentenbefehle auslösen. Erneutes **F7** zeigt die ursprüngliche Seite. Beim Aktualisieren oder Laden eines anderen Dokuments werden Variablen und Schaltflächenbindungen gelöscht. Auch auf demselben Server muss die nächste Seite neu freigegeben werden. Interne Seiten und die Textkonsole bleiben ohne Skriptausführung.

## Textkonsole und Grenzen

Im Agenten `ende` eingeben oder den [Kernelmonitor](Netzwerk.md) direkt starten. Im Monitor **f** drücken und bei `URL>` eine Adresse mit Enter bestätigen. Die Konsole zeigt den Status und den ersten Bildschirmausschnitt als Text. Im Verlauf des Host-Terminals können auch bei HTTPS die eingegebene Adresse und der angezeigte Inhalt sichtbar bleiben. Keine Zugangsdaten oder vertraulichen URLs eingeben.

Die Adresse ist auf 512 Byte begrenzt, das Dokument einschließlich CSS und Skripten auf 8.192 Byte. Web lädt keine externen Skripte, Bilder oder eingebetteten Medien nach. Formulare und Cookies werden nicht unterstützt. Fehlerhaftes oder komplexes HTML kann unvollständig oder als Text erscheinen.

## Ausführung und Tests

Web läuft als eigene EL0-Instanz mit ASID 137, Fenster-ID 6 und Programm-ID 10. Der Prozess verfügt über 32 private Datenseiten von jeweils 4 KiB. Die ersten fünf enthalten Ereignisse, das aktive Dokument, Adressen und Skriptzustand. Die Seiten 5 bis 7 dienen zum Zeichnen und als temporärer Skriptspeicher. [Die Tabverwaltung](apps/browser/tabs.rs) sichert die Inhalte der inaktiven Tabs getrennt. Beim Wechsel werden der ausgewählte Zustand wiederhergestellt und die CSS-Regeln neu eingelesen.

Der [Fensterdienst](desktop/service.rs) prüft Absender und Eingabeereignis. Der [Browserdienst](browser.rs) prüft die Adresse und kopiert das Dokument seitenweise. Nur die Dateien-App kann ein lokales Dokument zum Lesen auswählen. Alle Seiten derselben Browsersitzung teilen sich eine Browserinstanz. Eine eigene Isolation je Website und eine unabhängige Sicherheitsprüfung stehen aus.

Nach dem [Build](README.md) können im Verzeichnis `Kernel` die folgenden Prüfungen ausgeführt werden.

| Befehl | Gegenstand |
|---|---|
| [`python3 test_browser.py`](test_browser.py) | Textausgabe, Dokumentgrenzen, Klick auf die erste Anleitung der Startseite, Linkvorschau, drei Tabs, Adresskorrektur, Vor- und Zurückblättern, CSS-Farben im Gastbild, Suche und lokale Dateien |
| [`python3 test_javascript.py`](test_javascript.py) | F7, Klicks, geänderte Bildschirmzeilen, Seitenwechsel, gesperrte Zugriffe und Ausführungsgrenzen |
| [`python3 test_https.py`](test_https.py) | Zwei lokale TLS-Server, Tabwechsel, Zertifikatsprüfung und eine HTTPS-Seite mit JavaScript und Schaltfläche. Auf dem Host werden zusätzlich Node.js und OpenSSL benötigt. |
