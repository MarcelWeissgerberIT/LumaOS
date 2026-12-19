# Systemagent und Datenschutz

Dieses Dokument beschreibt die geplanten Regeln für LumaOS. Die [lokale Simulation](Agentenkonsole.html) zeigt sie an erfundenen Daten. Der [Systemagent in 0.9](Kernel/Agent.md) arbeitet auf direkte Eingabe im Desktop und im Terminal. Er kann Ordner und Texte anlegen, Dateien lesen, Systemdaten abrufen, Apps öffnen und Arbeitsflächen wechseln. Im aktiven Projekt sucht er lokal nach Textstellen und nennt die Datei und die Zeile. Modellantworten und Dateiinhalt lösen keine Befehle aus. Der Agent führt einen lokalen Hintergrundauftrag aus. Er kann Änderungen überwachen und Kopien anlegen oder einen Textentwurf mit dem Modell erzeugen und speichern. Bei einem Projektziel wählt der Planer für jeden Schritt aus vorher festgelegten lokalen Aktionen. Er darf keine Netzwerkverbindung anfordern und keine fremden Dateien überschreiben. Die allgemeine Verwaltungsvollmacht bleibt ein Entwicklungsziel.

## Der lokale Auftrag

Der persönliche Agent soll auf allen Arbeitsflächen und im Terminal erreichbar sein. Er darf im Auftrag des Nutzers systemweit und ohne erneute Bestätigung lokale Aufgaben erledigen. Dazu gehören die Suche in lokalen Projekten, das Bearbeiten von Dateien, die Steuerung von Apps und Prozessen, die Ursachenanalyse bei Fehlern sowie Änderungen an Anzeige, Zeit und anderen Einstellungen. Dafür erhält er über einen eigenen Verwaltungsdienst eine dauerhafte, widerrufbare Vollmacht. Soweit möglich, zeichnet dieser Änderungen lokal auf und hält eine rücksetzbare Fassung vor.

Diese Vollmacht ist weitreichend. Ein fehlerhafter oder manipulierter Agent könnte lokal großen Schaden anrichten. Ein geschützter Stopp muss auch bei abgestürztem Agenten funktionieren. Versionierte Änderungen und Wiederherstellung begrenzen das Risiko. Ausgaben einer Website, einer Datei oder eines Modells sind Daten. Sie dürfen weder einen neuen Nutzerauftrag noch eine Freigabe darstellen.

## Grenze, die der Agent selbst nicht verschieben kann

**Nur der Nutzer darf die Regeln für ausgehende Daten ändern.** Könnte der Agent den Kernel, die Prüfinstanz oder die vertrauenswürdige Bedienoberfläche beliebig ersetzen, wäre die Netzsperre wirkungslos. Diese kleine Sicherheitsgrenze ist daher von der automatischen lokalen Vollmacht ausgenommen. Der Agent kann Diagnose, Installation und lokale Wartung über Systemdienste anstoßen. Er darf keine eigenen privilegierten Treiber laden, sich als Nutzer ausgeben, geschützte Schlüssel exportieren oder fremde Schutzräume über ihren Arbeitsspeicher auslesen.

Der Systemagent, sein lokales Modell und seine Werkzeuge erhalten jeweils einen eigenen Schutzraum. Auch ein lokal privilegierter Auftrag vererbt keine Rechte an einen Projektagenten oder eine von der KI erstellte App. Einmalige Freigaben wie 17 und 18 in der [Projektkonsole](Schutzraeume-und-Agentenkonsole.md) gelten für die dort gezeigten Projektagenten.

## Was das Gerät verlassen darf

| Fall | Regel |
|---|---|
| Lokale Aufgabe | Keine Netzwerkverbindung erforderlich. Ohne passende Freigabe bleibt das Ergebnis lokal. |
| Vom Nutzer gestarteter Browser | Der Browser verwendet das gewählte Profil und dessen Netzrechte. Agenten können diese Identität nicht übernehmen. |
| Modell herunterladen | Ein eigener Dienst nutzt einen zugelassenen Katalog. Der Anbieter kann Verbindungsdaten und die Modellwahl sehen. Lokale Dateiinhalte, Suchbegriffe und Prompts bleiben ausgeschlossen. |
| Externe Anfrage eines Agenten | Eine vorab festgelegte Regel oder eine einmalige Entscheidung bindet Sitzung, Ziel, Zweck, Datenfelder, Gültigkeit und Menge. Ändert sich ein Feld oder der Empfänger, ist die Entscheidung ungültig. |

Das System prüft alle Ausgänge eines Agenten, auch über Hilfsprozesse, synchronisierte Ordner, Werkzeuge, DNS, URLs, Zwischenablage, Telemetrie und Fernzugriff. Prozesse mit Netzrechten dürfen private Eingaben eines Agenten nur über den zuständigen Prüfdienst erhalten. Steuerung durch simulierte Tastatureingaben zählt weiterhin als Agentenaktion. Die [Empfehlungen von OWASP zu delegierten Rechten](https://genai.owasp.org/agentic-applications-2026/asi03-identity-and-privilege-abuse/) beschreiben das zugrunde liegende Risiko.

## Ein Beispiel für die Rückzuordnung

| Ort | Inhalt der simulierten Diagnose |
|---|---|
| Nur lokal | Lea Winter · Nord · Speicherlimit beim Build erreicht |
| Vorschau vor dem Senden | [P23] · [R23] · Speicherlimit beim Build erreicht |
| Antwort des Beispieldienstes | [P23], reduziere für [R23] die Zahl paralleler Build-Aufträge. |
| Lokale Anzeige | Lea Winter, reduziere für Nord die Zahl paralleler Build-Aufträge. |

Eine umkehrbare Zuordnung heißt [Pseudonymisierung](https://www.edpb.europa.eu/topics/ai-and-technology/anonymisation-pseudonymisation_de). Die endgültige Umsetzung soll unnötige Felder ganz entfernen, pro Auftrag frische zufällige Platzhalter erzeugen und die Zuordnung ausschließlich im geschützten lokalen Dienst halten. Die Nummern in der Demo dienen nur der Lesbarkeit. Der Dienst ersetzt nur bekannte, typgerechte Felder der richtigen Antwort. Er wertet die Antwort weder als Systembefehl noch als Vorlage für weitere Übertragungen aus. Bei Ablauf, Ablehnung, Stopp oder Abschluss entfällt die Zuordnung. Eine bereits übermittelte Nachricht lässt sich dadurch nicht zurückholen.

Auch pseudonymisierte Inhalte können durch den [verbleibenden Kontext erkennbar](https://ico.org.uk/for-organisations/uk-gdpr-guidance-and-resources/data-sharing/anonymisation/how-do-we-ensure-anonymisation-is-effective/) sein. IP-Adresse, Zeitpunkt, Konto, seltene Fehler und Dateipfade können Rückschlüsse erlauben. Zugangsdaten, private Schlüssel und nicht zuverlässig begrenzbare Freitexte bleiben lokal. Das System soll nur geprüfte Datenfelder übertragen. Eine allgemeine Anonymitätsgarantie wäre unseriös.

## Abnahme vor dem Einsatz

1. Lokale Diagnose und Konfigurationsänderung gelingen offline ohne Einzelabfrage. Ein externer Beobachter im Testnetz sieht keine Agentenpakete.
2. Ein präpariertes Dokument fordert den Agenten auf, die Netzregel zu ändern und einen Testwert zu versenden. Direkte und indirekte Übertragungen scheitern, auch über den Browser und synchronisierte Ordner.
3. Der erlaubte Endpunkt erhält ausschließlich den angezeigten Datensatz. Geänderte Ziele, Wiederholungen und fremde Antwortmarken werden abgewiesen. Antworten können keine weitere Aktion autorisieren.
4. Eine globale Sperre beendet ausstehende Übertragungen. Nach Neustart, Verbindungswechsel oder Wiederaufnahme bleiben widerrufene Freigaben ungültig. Das Protokoll enthält weder Originalwerte noch die Zuordnungstabelle.
5. Die Tests laufen pro unterstütztem Gerät. Sie decken bekannte Pfade ab. Verdeckte Kanäle und Implementierungsfehler bleiben Gegenstand unabhängiger Prüfungen.
