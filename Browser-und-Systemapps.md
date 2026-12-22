# Datei- und Webbrowser mit eigenen Systemapps

Die folgenden Anforderungen gehören zum [Systementwurf für LumaOS](Systementwurf.md). Die Ansicht „Browser“ in der [separaten Simulation](Agentenkonsole.html) zeigt nur Beispieldaten. Die [Datei-App](Kernel/apps/files.rs) in 0.9 verwaltet eigene Ordner und Textdateien auf [LumaFS](Kernel/LumaFS.md). [Zunder](Kernel/Browser.md) zeigt in drei Tabs interne Seiten, HTML-Dateien und explizit abgerufene HTTP- und [HTTPS-Seiten](Kernel/HTTPS.md). In 0.10.12 unterstützen Webseiten [Bilder](Kernel/Image.md) nach F8, [GET- und POST-Formulare](Kernel/Forms.md) nach Bestätigung, [HTTPS-Anmeldungen](Kernel/Sessions.md), [Stylesheets](Kernel/CSS.md) nach Strg+S und einen begrenzten Umfang von [JavaScript](Kernel/JavaScript.md) nach F7. Zunder verarbeitet Flexbox und Grid, bestätigte `fetch`-Anfragen per GET und POST sowie [OAuth](Kernel/OAuth.md) und [WebAuthn mit PIN-geschützten Passkeys](Kernel/WebAuthn.md). Die folgenden Stufen beschreiben den weiteren Ausbau. Verwende nur Testdaten. Bei aktivierter Netzwerkoption gibt es für HTTP keine Beschränkung auf lokale Zieladressen.

**Der Entwurf setzt eine vollständig selbst entwickelte Softwareplattform voraus.** Kernel, Treiber, Systemdienste, App-Plattform, Browser und mitgelieferte Apps sollen ohne ein anderes Betriebssystem und ohne fremde Laufzeitbibliotheken arbeiten. Das schließt eingebettete Webansichten anderer Systeme, übernommene Browser-Engines und externe Rust-Pakete aus. Öffentliche Standards dienen als Spezifikationen. Die Implementierung entsteht im eigenen Projekt.

## Ein Fenster für die tägliche Arbeit

Im eigenen Browser wechselst du zwischen Dateien, Webseiten und installierten Apps. Auf der Arbeitsfläche „Entwicklung“ öffnest du links deinen Projektordner und rechts die Dokumentation im Web. Über „Terminal hier öffnen“ startest du eine Shell im gewählten lokalen Ordner. Auf einer zweiten Arbeitsfläche bleibt die Vorschau deiner App geöffnet. Tabs lassen sich nebeneinander anordnen, in eigene Fenster ziehen und per Tastatur wechseln.

Eine vom System gezeichnete Leiste zeigt für jeden Bereich dauerhaft dessen Herkunft. Bei **Dateien** zeigt sie den lokalen Pfad, bei **Web** die tatsächliche Adresse mit hervorgehobener Domain, bei **Apps** den Namen und die geprüfte Paketidentität. Webseiten und Apps können diese Angaben weder übermalen noch Eingaben in andere Bereiche umleiten. Ein unbekannter lokaler Pfad löst keine Websuche aus. Der Wechsel der Arbeitsfläche überträgt keine Rechte.

## Von der lokalen Vorschau zum modernen Web

Eine eigene Web-Engine ist ein langfristiges Teilprojekt. Die einzelnen Etappen sollen unabhängig voneinander nutzbar und prüfbar sein.

1. **Lokale Dateien und Apps.** Ordner öffnen, Dateien suchen, kopieren und verschieben, Text anzeigen und installierte Apps starten. Navigation, geteilte Ansicht und Terminal funktionieren ohne Netzwerk.
2. **Lokale Dokumente.** Eigene Parser, Layoutberechnung und Grafikfunktionen stellen einen dokumentierten Teil von [HTML](https://html.spec.whatwg.org/multipage/) und CSS dar. Testseiten prüfen Textumbruch, Tabellen, Bilder, Links und fehlerhafte Eingaben. Skripte und Netzabrufe bleiben gesperrt.
3. **Web im Testnetz.** Eigene Treiber, Netzwerkprotokolle, Namensauflösung, HTTP und TLS werden mit bekannten Testdaten und unabhängigen Gegenstellen geprüft. In dieser Phase gibt es keine produktiven Anmeldungen, privaten Nutzerdaten oder öffentlichen Webzugriffe.
4. **Sicherer Webzugang.** Erst nach der unten beschriebenen Sicherheitsprüfung folgen öffentliches Browsen, Verlauf, Lesezeichen, getrennte Profile, private Fenster, Seitensuche und Downloads. Bei einer vom Menschen gestarteten Navigation lädt der Netzwerkdienst die erforderlichen Ressourcen ohne Rückfrage pro Verbindung.
5. **Interaktive Webanwendungen.** Eine eigene JavaScript-Laufzeit, DOM, Web-APIs, Medienwiedergabe, WebAssembly und Entwicklerwerkzeuge kommen schrittweise hinzu. Anmeldungen und komplexe Anwendungen werden je Funktionsumfang getestet. Die [Web Platform Tests](https://web-platform-tests.org/) dienen als externer Vergleich für die Kompatibilität. Jede Version weist aus, welche Funktionen sie unterstützt.

## Voraussetzungen für öffentliches Browsen

Der eigene Browserprozess prüft Navigation und Rechte für jede Webherkunft. Einzelne Sites laufen in getrennten Schutzräumen. Das gilt auch für eingebettete Seiten anderer Sites. [Chromiums Dokumentation zur Site-Isolation](https://www.chromium.org/developers/design-documents/site-isolation/) veranschaulicht dieses Architekturprinzip. Der gesamte Code für die Trennung entsteht im eigenen System.

**Ungeprüftes TLS bleibt auf das Testnetz beschränkt.** Die eigene Implementierung folgt [TLS 1.3](https://www.rfc-editor.org/rfc/rfc8446.html), der [Zertifikatsprüfung](https://www.rfc-editor.org/rfc/rfc5280.html) und der [Prüfung der Serveridentität](https://www.rfc-editor.org/rfc/rfc9525.html). Die Freigabe verlangt dokumentierte Interoperabilitätstests, unabhängige Sicherheitsprüfungen, gepflegte Vertrauensanker und einen getesteten Weg für Sicherheitsupdates. Zertifikatsfehler führen zum Abbruch. Ein automatischer Wechsel auf unverschlüsselte Verbindungen ist ausgeschlossen.

Das Projekt muss Sicherheitskorrekturen für die eigene Engine und den Netzwerkdienst selbst entwickeln und unabhängig vom Kernel ausliefern. Der eigene Aktualisierungsdienst prüft Signatur, Vollständigkeit und Versionsstand und weist veraltete Pakete zurück. Die [Sicherheitsziele von TUF](https://theupdateframework.io/docs/security/) dienen als Prüfkriterien.

## Übergänge zwischen Web und Gerät

- **Dateien.** Für einen Upload wählst du über den eigenen Systemdialog die Datei für die angezeigte Website aus. Ein Download landet mit Herkunftsangabe im Downloadordner. Er wird weder ausgeführt noch installiert. Lokale HTML-Vorschauen laufen isoliert und standardmäßig offline.
- **Lokale KI.** Mit „Auswahl lokal zusammenfassen“ übergibst du den markierten Text an eine gewählte Modellsitzung. Die Antwort erscheint im lokalen Bereich. Die Website erhält keinen Modellzugriff und keine automatische Rückmeldung. Anweisungen im Text gelten als Daten.
- **Systemzugriffe.** Webseiten erhalten keine allgemeine Schnittstelle zu Dateipfaden, Terminal, lokalen Modelldiensten oder Apps. Auch Aufrufe über `file:`, benutzerdefinierte Links und lokale Netzwerkadressen müssen diese Grenze einhalten. Externe App-Aufrufe vermittelt ein Systemdienst mit sichtbarem Ziel und begrenzten Parametern.

## Eigene App-Plattform und mitgelieferte Apps

Die eigene App-Plattform umfasst Fenster, Bedienelemente, Eingabe, Darstellung, Paketformat, Installation und Rechteverwaltung. Die native App-Schnittstelle soll unabhängig von der Web-Engine funktionieren. Die Ansicht **Apps** zeigt die mitgelieferten Systemapps und lokal installierte Anwendungen aus der [App-Werkstatt](App-Werkstatt.md). Für jede gibt es eine Detailansicht mit Version, Herkunft, Rechten und Speicherbedarf. Gestartete Apps laufen im eigenen Schutzraum und können als Tab oder Fenster auf dem Desktop erscheinen.

| App | Aufgaben |
| --- | --- |
| Anzeige | Monitore anordnen, Auflösung, Skalierung und Bildfrequenz einstellen |
| Darstellung | Farben, Schriftgröße, Kontrast, Hintergrund und Animationen anpassen |
| Zeit | Uhrzeit, Zeitzone, Datumsformat und automatische Synchronisierung verwalten |
| WLAN | Netze anzeigen, Verbindungen herstellen, gespeicherte Netze entfernen |
| Appverwaltung | Pakete prüfen, installieren, aktualisieren, Berechtigungen entziehen und Apps entfernen |
| Terminal und Agentenkonsole | Projekte öffnen, Sitzungen beobachten, lokale Aufträge stoppen und Entscheidungen prüfen |

Der **Systemagent** darf lokale Verwaltungsaufgaben innerhalb seiner Vollmacht ohne Einzelabfragen erledigen. Er kann etwa die Monitore anordnen und ein vorhandenes WLAN-Profil auswählen. Er erhält niemals direkte Netzrechte. Browser, WLAN-, Zeit- und Aktualisierungsdienst besitzen jeweils eigene, begrenzte Rechte. Der Agent darf weder beliebige Daten über diese Dienste versenden noch Browseraktionen als menschliche Eingabe ausgeben oder seine Netzsperre ändern.

## Abnahmetests

1. Anmeldung, Navigation und Download funktionieren in einem menschlich geöffneten Webtab. Ein Absturz des Seitenprozesses lässt Projektordner und Terminal bedienbar.
2. Eine fremde eingebettete Site läuft in einem getrennten Prozess. Sie kann weder das Nachbarprojekt noch dessen Modellantwort lesen. Eine lokale HTML-Datei erhält keinen Zugriff auf benachbarte Dateien.
3. Ein heruntergeladenes App-Paket bleibt inaktiv. Erst die geprüfte lokale Installation erzeugt den Eintrag unter „Apps“. Ein manipuliertes Browserupdate wird abgewiesen.
4. Der Systemagent ändert ohne Rückfrage die Skalierung. Ein direkter Verbindungsversuch und ein verdeckter Upload über den Browser scheitern. Die vom Menschen geöffnete Website bleibt erreichbar.
5. Die Prüfung des Systemabbilds und seiner Abhängigkeiten erfasst auch statisch eingebundenen Code. Fremde Laufzeitbibliotheken, übernommene Engine-Komponenten und Aufrufe an ein anderes Betriebssystem schließen die Freigabe aus.
6. Im Testnetz scheitern Verbindungen bei falschem Servernamen, abgelaufenem Zertifikat und unbekanntem Vertrauensanker. Bis zur unabhängigen Freigabe bleibt der Zugriff auf das öffentliche Web gesperrt.
