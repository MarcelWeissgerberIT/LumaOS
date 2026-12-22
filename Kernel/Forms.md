# Formulare in Zunder 0.10.13

[Zunder](Browser.md) unterstützt einfache Suchformulare und Anmeldungen. Bei **GET** stehen die Eingaben in der Adresse und können im Tabverlauf und im Serverprotokoll auftauchen. Gib hier keine vertraulichen Daten ein. Für **POST** prüft Zunder die HTTPS-Verbindung und zeigt vor dem Senden das Ziel an. Prüfe auch selbst, ob du der Website vertraust.

## Anmeldung mit POST

1. Prüfe die Adresse der Seite und die HTTPS-Anzeige. Klicke ins erste Feld. Mit **Tab** wechselst du zur nächsten Eingabe oder zum Absenden, mit **Umschalt+Tab** gehst du zurück. Der Fokus bleibt innerhalb des Formulars. Passwortfelder und Felder mit `autocomplete="one-time-code"` zeigen Sternchen an.
2. Drücke im Feld **Enter** oder klicke auf eine Schaltfläche zum Absenden. **Enter** im Textfeld wählt die erste aktive Sendetaste des Formulars. Zunder hebt fehlende Pflichtangaben und zu kurze Eingaben hervor.
3. Der [Bestätigungsbildschirm](apps/browser/forms/dialog.rs) zeigt **POST** und die Zieladresse. Die Eingaben bleiben ausgeblendet. Wenn das Ziel zu lang ist, vergrößere das Fenster.
4. **Senden** oder **Enter** überträgt das Formular. Mit **Abbrechen** oder der **Rücktaste** verwirfst du die Eingaben.

Bei einer mehrstufigen Anmeldung bestätigst du jeden POST einzeln. Eine Antwort kann den Kontonamen in einem schreibgeschützten Text- oder E-Mail-Feld vorgeben. Mit der Tastatur überspringst du dieses Feld. Prüfe den Kontonamen, bevor du fortfährst.

Auch beim Wechseln oder Schließen des Tabs, beim Trennen der Verbindung und beim Absenden löscht Zunder die POST-Eingaben. Ein Passwortfeld beginnt immer leer. Ein bereits an den Server gesendetes Formular lässt sich durch Schließen des Tabs nicht zurückholen. **Strg+K** löscht die Cookies im Browser. Falls die Website eine Abmeldefunktion bietet, kannst du darüber auch die Sitzung auf dem Server beenden.

```html
<form method="post" action="/session">
  <input type="hidden" name="csrf" value="vom-Server-erzeugt">
  <label>E-Mail <input type="email" name="user" required></label>
  <label>Passwort <input type="password" name="password" required></label>
  <button type="submit">Anmelden</button>
</form>
```

Der Server muss das Ziel bereitstellen und den CSRF-Wert selbst erzeugen und prüfen. Zunder übernimmt versteckte Felder aus dem geladenen HTML. Die ursprünglichen Werte bleiben Teil des Dokuments, solange der Tab es enthält. Erst nach Bestätigung schreibt der Browser die Formulardaten in den POST-Anfragekörper. Eine bereits im Ziel angegebene Abfrage bleibt dabei erhalten.

### Mehrere Aktionen

Eine Schaltfläche kann mit `formaction` für einen HTTPS-POST einen eigenen Pfad oder eine eigene Abfrage angeben. Zunder prüft das normale Formularziel und das Ziel der Schaltfläche. Beide müssen dasselbe Protokoll, denselben Host und denselben effektiven Port wie das Dokument verwenden. Die Vorschau zeigt das ausgewählte Ziel. Vor dem Senden löst Zunder es erneut auf und vergleicht es mit der Vorschau. Nur die gewählte Sendetaste steuert ihren Namen und Wert bei.

```html
<form method="post" action="/challenge">
  <input type="tel" name="otp" autocomplete="one-time-code" minlength="6" required>
  <button type="submit" name="flow" value="login" formaction="/verify">Weiter</button>
  <button type="submit" name="flow" value="link" formaction="/link">Verknüpfen</button>
</form>
```

Der lokale [Test](test_zunder_login.py) prüft eine zu kurze Eingabe, die Vorauswahl per Enter und die zweite Aktion per Klick. Die Anwendung auf dem Server muss die Eingaben und Berechtigungen selbst prüfen.

## Suche mit GET

```html
<form method="get" action="/suche" style="text-align: center">
  <label>Suchbegriff <input type="search" name="q" placeholder="Thema" required></label>
  <label><input type="checkbox" name="archiv"> Archiv einbeziehen</label>
  <label><input type="radio" name="sprache" value="de" checked> Deutsch</label>
  <label><input type="radio" name="sprache" value="en"> Englisch</label>
  <button type="submit">Suchen</button>
  <input type="reset">
</form>
```

Für den Begriff `Rust + Luma`, aktiviertes Archiv und die erste Sprachoption ergibt sich der Pfad `/suche?q=Rust+%2B+Luma&archiv=on&sprache=de`. **Enter** im Feld oder ein Klick auf **Suchen** zeigt die Zieladresse zur Prüfung. **Enter** oder **Los** ruft sie anschließend ab. Die **Rücktaste** verwirft die Vorschau. Die Suchbegriffe bleiben dabei und beim Tabwechsel erhalten. **Zurücksetzen** stellt die Vorgaben des Formulars wieder her.

Zunder übernimmt für Eingabefelder und Schaltflächen `width`, `color`, `background-color` und `border-radius` aus dem [Seitenstil](CSS.md). Die Bedienelemente bleiben 38 Pixel hoch. Explizite Breiten werden auf mindestens 64 Pixel und höchstens den verfügbaren Platz begrenzt. Die Vorschau für POST bleibt ein eigener Systemdialog. Eine kurze Hilfe in einer nachfolgenden, prozentual bemaßten Tabellenzelle kann neben einem zentrierten Feld stehen. Bei wenig Platz folgt sie darunter. Komplexe Tabellen stellt Zunder weiterhin in Dokumentreihenfolge dar.

Das Beispiel zentriert die Eingaben und stellt die beiden Schaltflächen nebeneinander. Ab 508 Pixel Fensterbreite teilt sich ein solches Paar die 448 Pixel breite Zeile des Suchfelds. Ein Abstand von zwölf Pixeln trennt die Klickflächen. Leerzeichen und `span`-Elemente dürfen zwischen den Schaltflächen stehen. Ein Zeilenumbruch mit `<br>` oder ein neues Formular beendet die Gruppe. Beim Ändern der Fenstergröße wandern die Felder und ihre Klickflächen mit.

Die Pfeiltasten nach links und rechts bewegen den Cursor. Rücktaste und Entf löschen jeweils ein Zeichen. Die Leertaste schaltet ein fokussiertes Kontrollkästchen um oder wählt eine Option der aktuellen Gruppe.

## Einen Eintrag auswählen

Klicke in die Mitte der [Auswahlliste](apps/browser/forms/select.rs) oder wechsle mit **Tab** dorthin. Die Pfeile am Rand und die Pfeiltasten blättern in beide Richtungen. Die **Leertaste** wählt den nächsten Eintrag. **Zurücksetzen** stellt die Anfangsauswahl wieder her. Ein leerer Platzhalter in einem Pflichtfeld muss vor der Vorschau durch eine Auswahl ersetzt werden.

```html
<form method="post" action="/choose">
  <select name="team" required>
    <option value="" disabled selected>Choose a team</option>
    <option value="north">North</option>
    <option value="south">South</option>
  </select>
  <button>Continue</button>
</form>
```

Das Formular sendet nach Wahl von **South** und der Bestätigung `team=south`. Ohne `value` liefert der Text des Eintrags den Wert. Dabei wird aufeinanderfolgender Leerraum zusammengefasst. `label` ändert nur die Beschriftung.

## Unterstützter Umfang

- Die [Formularerkennung](apps/browser/forms.rs) arbeitet auf Webantworten mit Status 200. Protokoll, Host und effektiver Port des Ziels müssen mit der geladenen Seite übereinstimmen. Fehlt `action`, bleibt der aktuelle Pfad erhalten. Lokale Dateien können keine Formularanfragen auslösen.
- GET funktioniert über HTTP und HTTPS und ersetzt die Abfrage im Ziel. Ohne Methode gilt GET. Bei HTTP wird die Adresse im Klartext übertragen. Versteckte Felder entfallen bei GET, Passwortfelder sind gesperrt. Ein POST-Formular braucht eine ausdrückliche Bestätigung. Bei unzulässigen Zielen bleibt die Übertragung gesperrt.
- POST erfordert verifiziertes HTTPS und unterstützt `application/x-www-form-urlencoded`. Die [Bedienelemente](apps/browser/forms/fields.rs) unterstützen Text, Suche, Kontrollkästchen, Optionsgruppen, Absenden und Zurücksetzen. Bei POST kommen Passwortfelder sowie einfache E-Mail- und Telefonfelder ohne Formatprüfung hinzu. Die Tastatur liefert druckbare ASCII-Zeichen. Die Bearbeitung vorhandener Werte und die [Kodierung der Anfrage](apps/browser/forms/query.rs) berücksichtigen UTF-8.
- `minlength` akzeptiert ganze Zahlen von 0 bis 160. Bei nicht leeren Text- und Passwortfeldern zählt Zunder UTF-16-Codeeinheiten. Für leere Felder gilt `required`. Das Speicherlimit bleibt bei 160 UTF-8-Bytes pro Eingabe.
- Nur benannte Felder des aktuellen Formulars werden berücksichtigt. Bei Auswahlen zählen die markierten Einträge, bei Schaltflächen die zum Absenden verwendete. Deaktivierte Eingaben werden ausgelassen. Bei den Namen der Optionsgruppen zählt die Groß- und Kleinschreibung.
- Ein `<select>` im Formular unterstützt eine flache Liste mit bis zu 256 Optionen in 32 KiB, einer Beschriftung von höchstens 96 Byte und einem Wert von höchstens 160 Byte. Die letzte gültige Vorauswahl gilt, sonst der erste aktive Eintrag. Die Pfeile überspringen deaktivierte und versteckte Optionen. Eine deaktivierte erste Option mit `selected` und leerem `value` kann als Platzhalter dienen.
- Mehrfachauswahl, Gruppen und andere nicht unterstützte Auswahllisten blockieren das zugehörige Formular. Eine separate Anmeldung auf derselben Seite bleibt bedienbar. Verschachtelte Formulare blockieren den Versand des Dokuments.
- [Schaltflächentexte](apps/browser/forms/button.rs) dürfen `span`, `b`, `strong`, `i`, `em` und `small` enthalten. Zunder prüft bis zu acht Ebenen, 4 KiB Quelltext und 96 Byte Beschriftung. Unvollständige oder verschachtelte Bedienelemente sperren das betroffene Formular.
- Dezimale und hexadezimale HTML-Zeichenreferenzen mit Semikolon werden in Werten und Zieladressen einmal ausgewertet. Für das Ziel gelten anschließend dieselben Protokoll- und Herkunftsprüfungen.
- Datei-Uploads, mehrzeilige Eingaben, formularübergreifende Zuordnungen, `formmethod`, `formenctype` und `formaction` für GET sind nicht unterstützt. Der [Skriptinterpreter](JavaScript.md) hat keine Schnittstelle für Formulardaten oder das Absenden.
- Zunder reserviert pro Tab 8 KiB für Formulare. Pro Dokument passen bis zu 16 Bedienelemente einschließlich versteckter POST-Felder hinein. Die Auswertung begrenzt sich auf 64 Eingabe- und Schaltflächentags mit jeweils bis zu 4 KiB Attributen. Unvollständige Formulare können dadurch gesperrt sein. Ein Feldname fasst 64 Byte, ein bearbeitbarer Wert 160 Byte. Die Zieladresse darf 512 Byte umfassen und muss vollständig in die Vorschau passen. Die kodierten POST-Daten dürfen insgesamt bis zu 4096 Byte umfassen.

## Test im ARM64-Gast

Nach dem [Build](README.md) startet `python3 -B test_forms.py` in `Kernel` einen temporären Gast und einen HTTP-Server auf der Loopback-Adresse. Der [Test](test_forms.py) bedient die Oberfläche mit Maus und Tastatur, prüft den Bildschirminhalt und vergleicht die beim Server angekommenen Pfade. Er prüft unter anderem die Sperren für POST über HTTP und für Passwortfelder bei GET. Der [Ausrichtungstest](test_forms.py) lädt ein kleines Bild per Mausklick, setzt den Cursor vor eine bestehende Eingabe, verkleinert das Fenster und prüft, welche Schaltfläche das Formular ausgelöst hat.

Mit `python3 -B test_zunder_login.py` prüft der [HTTPS-Test](test_zunder_login.py) die Anmeldung mit einem lokalen Testkonto. Dabei vergleicht er die Darstellung zweier unterschiedlich zusammengesetzter Passwörter und kontrolliert das Verwerfen der Eingaben bei Abbruch und Tabwechsel. Die Prüfung umfasst auch Ziele mit abweichendem Port, den Wechsel auf HTTP, zu große POST-Daten und nicht unterstützte Kodierungen. Alle Werte sind Testdaten. Der Test prüft auch den Wechsel vom Kontonamen zum zweiten Formular mit Passwort und Einmalcode, die bytegenaue Übertragung eines versteckten UTF-8-Werts und die Sperre eines kodierten fremden Ziels.
