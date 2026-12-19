# Web · Der Textbrowser in LumaOS 0.8

**F9** oder **Web** im Dock öffnet das Browserfenster. Im Luma-Fenster funktioniert auch `oeffne Web`. Beim ersten Öffnen erscheint die interne Startseite. Sie und lokale HTML-Dateien sind ohne Netzwerk verfügbar.

## Seiten öffnen

| Ziel | So geht es |
|---|---|
| Interne Seite | **Start** anklicken oder `luma://start`, `luma://agent`, `luma://modelle` oder `luma://hilfe` eingeben und Enter drücken. |
| Lokale HTML-Datei | Mit **F4** die Dateien öffnen, eine Datei mit der Endung `.html` oder `.htm` auswählen und Enter drücken. `luma://dokument` kennzeichnet die lokale Ansicht. Über die Adresszeile lässt sich keine Datei öffnen. |
| HTTP | Den Desktop im Verzeichnis `Kernel` mit `python3 desktop.py --network` oder mit einem [ESP-AT-Modul](wifi/README.md) starten. Eine vollständige Adresse mit `http://` eingeben. HTTP überträgt den Inhalt im Klartext. |
| HTTPS | Beim Start mit `--network` zusätzlich **ein** Ziel und sein vorab geprüftes Serverzertifikat angeben. Die Adresse mit `https://` muss zu Host und Port passen. Die [HTTPS-Anleitung](HTTPS.md) beschreibt das unterstützte TLS-1.3-Profil. |

**Enter** oder **Los** bestätigt den Abruf. Ein Klick in die Adresszeile verwirft die aktuelle Eingabe oder Linkvorschau und zeigt wieder die geladene Adresse. Das nächste eingegebene Zeichen ersetzt die bisherige Adresse. Mit Pfeil nach oben und unten scrollen. Beim Vergrößern des Fensters bricht Web die Zeilen neu um.

Unter [Netzwerk](Netzwerk.md) stehen die Startbefehle und ein Beispielserver für einen lokalen Test. Der Browser wartet auf die Antwort oder das Zeitlimit. Währenddessen kann die Oberfläche kurz stehen bleiben.

## Links, Verlauf und Verbindungsstatus

Ein Klick auf einen internen Link öffnet die Anleitung sofort. Ein externes Ziel erscheint zunächst zur Prüfung. Lange Ziele zeigt Web über dem Dokument an. Falls das Ziel nicht vollständig in die Vorschau passt, vor dem Bestätigen das Fenster vergrößern. Auch ein Link in einer lokalen Datei löst erst mit **Enter** oder **Los** einen Netzabruf aus.

- Einfache relative Weblinks behalten Protokoll, Host und Port der geladenen Seite bei. Unterstützt sind Pfade ab dem aktuellen Verzeichnis und ab dem Serverstamm. Ein Link aus einer lokalen Datei ins Netz braucht eine vollständige Adresse.
- Bei einer absoluten Adresse vor dem Bestätigen das Protokoll prüfen. Ein ausdrücklich gewählter `http://`-Link bleibt auch nach einer HTTPS-Seite unverschlüsselt. Bei einem TLS-Fehler gibt es keinen automatischen Wechsel auf HTTP. Weiterleitungen folgt Web ebenfalls nicht automatisch.
- **Pfeil links** oder **<** wählt die vorige Adresse. Für HTTP und HTTPS ist wieder eine Bestätigung erforderlich. Bis zu fünf Adressen bleiben im Arbeitsspeicher. Lokale Dateien erneut über **F4** öffnen.

Die Anzeige **Ethernet**, **WLAN** oder **Offline** in der Fußzeile beschreibt den Anschluss. Die Zeile unter der Adresse kennzeichnet die angezeigte Seite. Erst **TLS 1.3 geprueft** bestätigt eine vom Kernel für das vorgegebene Zertifikat geprüfte Verbindung. Eine eingetippte HTTPS-Adresse allein bestätigt noch keine Verbindung. Die Prüfung gilt für den Transport. Der Inhalt kann trotzdem irreführend sein.

## JavaScript pro Dokument

**F7** aktiviert die [JavaScript-Teilmenge](JavaScript.md) für das aktuell geladene Dokument. Das funktioniert bei einer nicht leeren lokalen HTML-Datei und bei nicht leeren Webantworten mit Status 200. HTTPS setzt zusätzlich die bestätigte TLS-Verbindung voraus. Während der Adresseingabe oder einer Linkvorschau sind Skriptaktionen gesperrt.

Der Interpreter kann Text ändern und Klicks auf Schaltflächen verarbeiten. Er kann keine Netzabrufe, Dateizugriffe oder Agentenbefehle auslösen. Erneutes **F7** zeigt die ursprüngliche Seite. Beim Aktualisieren oder Laden eines anderen Dokuments werden Variablen und Schaltflächenbindungen gelöscht. Auch auf demselben Server muss die nächste Seite neu freigegeben werden. Interne Seiten und die Textkonsole bleiben ohne Skriptausführung.

## Textkonsole und Grenzen

Im Agenten `ende` eingeben oder den [Kernelmonitor](Netzwerk.md) direkt starten. Im Monitor **f** drücken und bei `URL>` eine Adresse mit Enter bestätigen. Die Konsole zeigt den Status und den ersten Bildschirmausschnitt als Text. Im Verlauf des Host-Terminals können auch bei HTTPS die eingegebene Adresse und der angezeigte Inhalt sichtbar bleiben. Keine Zugangsdaten oder vertraulichen URLs eingeben.

Der [HTML-Parser](apps/browser.rs) unterstützt Überschriften, Absätze, einfache Listen, Zeilenumbrüche, ausgewählte HTML-Zeichenreferenzen und Links. Die Ausgabe ist auf druckbares ASCII ausgelegt. Die Adresse ist auf 512 Byte begrenzt, das Dokument einschließlich Skripten auf 8.192 Byte. Web lädt keine Stylesheets, externen Skripte, Bilder oder eingebetteten Medien nach. Formulare und Cookies werden nicht unterstützt. Fehlerhaftes oder komplexes HTML kann unvollständig oder als Text erscheinen.

## Ausführung und Tests

Web läuft als eigene EL0-Instanz mit ASID 137, Fenster-ID 6 und Programm-ID 10. Die ersten beiden privaten Speicherseiten enthalten Ereignisse, Layout, Linkpositionen und den begrenzten Skriptzustand. Seite 2 enthält Adresse und Verlauf. Die Seiten 3 und 4 bilden das Dokument. Die letzten drei Seiten nehmen beim Zeichnen höchstens 96 Zeichenaufträge auf und dienen während der Skriptausführung als temporärer Speicher.

Der [Fensterdienst](desktop/service.rs) prüft Absender und Eingabeereignis. Der [Browserdienst](browser.rs) prüft die Adresse und kopiert das Dokument seitenweise. Nur die Dateien-App kann ein lokales Dokument zum Lesen auswählen. Alle Seiten derselben Browsersitzung teilen sich eine Browserinstanz. Eine eigene Isolation je Website und eine unabhängige Sicherheitsprüfung stehen aus.

Nach dem [Build](README.md) können im Verzeichnis `Kernel` die folgenden Prüfungen ausgeführt werden.

| Befehl | Gegenstand |
|---|---|
| [`python3 test_browser.py`](test_browser.py) | Textausgabe, Dokumentgrenzen, ungültiges HTML, Linkvorschau, Verlauf, Scrollen und Öffnen einer lokalen Datei |
| [`python3 test_javascript.py`](test_javascript.py) | F7, Klicks, geänderte Bildschirmzeilen, Seitenwechsel, gesperrte Zugriffe und Ausführungsgrenzen |
| [`python3 test_https.py`](test_https.py) | Lokaler TLS-Server, Zertifikatsprüfung und eine HTTPS-Seite mit JavaScript und Schaltfläche. Auf dem Host werden zusätzlich Node.js und OpenSSL benötigt. |
