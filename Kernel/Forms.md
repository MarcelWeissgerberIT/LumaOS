# Formulare in Zunder 0.10.3

In [Zunder](Browser.md) kannst du einfache Suchformulare auf HTTP- und HTTPS-Seiten ausfüllen. Verwende dafür **keine Zugangsdaten oder vertraulichen Angaben**. Bei einer GET-Anfrage stehen die Werte in der Adresse. Sie können im Tabverlauf und im Protokoll des angesprochenen Servers auftauchen. HTTP überträgt die Adresse im Klartext.

## Suchen und bestätigen

1. Klicke ins Suchfeld und tippe einen Begriff ein. Mit den Pfeiltasten nach links und rechts bewegst du den Cursor. Rücktaste und Entf löschen jeweils ein Zeichen.
2. Klicke bei Bedarf eine Option an. Die Leertaste schaltet ein fokussiertes Kontrollkästchen um oder wählt eine Option der aktuellen Gruppe.
3. Drücke im Feld **Enter** oder klicke auf die Schaltfläche zum Absenden. Zunder zeigt die Zieladresse mit den Eingaben an. Fehlende Pflichtangaben hebt der Browser hervor.
4. Prüfe die Adresse. **Enter** oder **Los** löst jetzt den Abruf aus. Die **Rücktaste** verwirft die Vorschau und erhält die Eingaben.

Ein Tabwechsel behält die Eingaben. **Zurücksetzen** stellt in dem betreffenden Formular die Vorgaben der Seite wieder her. Beim Laden eines neuen Dokuments und beim Schließen eines Tabs verwirft Zunder den jeweiligen Formularzustand.

## Beispiel für eine Webseite

```html
<form method="get" action="/suche">
  <label>Suchbegriff <input type="search" name="q" placeholder="Thema" required></label>
  <label><input type="checkbox" name="archiv"> Archiv einbeziehen</label>
  <label><input type="radio" name="sprache" value="de" checked> Deutsch</label>
  <label><input type="radio" name="sprache" value="en"> Englisch</label>
  <button type="submit">Suchen</button>
  <input type="reset">
</form>
```

Für den Begriff `Rust + Luma`, aktiviertes Archiv und die erste Sprachoption ergibt sich der Pfad `/suche?q=Rust+%2B+Luma&archiv=on&sprache=de`. Der Server muss diesen Pfad verarbeiten. Eine als Datei geöffnete HTML-Seite kann keine Formularanfrage auslösen.

## Unterstützter Umfang

- Die [Formularerkennung](apps/browser/forms.rs) arbeitet auf Webantworten mit Status 200. Zulässig sind GET oder eine fehlende Methode. Protokoll, Host und effektiver Port des Ziels müssen mit der geladenen Seite übereinstimmen. Fehlt `action`, bleibt der aktuelle Pfad erhalten. Die Formulardaten ersetzen eine vorhandene Abfrage.
- Die [Bedienelemente](apps/browser/forms/fields.rs) unterstützen Text, Suche, Kontrollkästchen, Optionsgruppen und einfache Schaltflächen zum Absenden oder Zurücksetzen. Die Tastatur liefert druckbare ASCII-Zeichen. Die Bearbeitung vorhandener Werte und die [Kodierung der Anfrage](apps/browser/forms/query.rs) berücksichtigen UTF-8.
- Nur benannte Felder des aktuellen Formulars werden berücksichtigt. Bei Auswahlen zählen die markierten Einträge, bei Schaltflächen die zum Absenden verwendete. Deaktivierte und versteckte Eingaben werden ausgelassen. Bei den Namen der Optionsgruppen zählt die Groß- und Kleinschreibung.
- POST, Passwortfelder, Datei-Uploads, mehrzeilige Eingaben, Auswahllisten, formularübergreifende Zuordnungen und abweichende Methoden oder Ziele an Schaltflächen werden nicht unterstützt. Zunder wandelt ein POST-Formular nicht in eine GET-Anfrage um. Der [Skriptinterpreter](JavaScript.md) hat keine Schnittstelle für Formulardaten oder das Absenden.
- Für Formulare reserviert Zunder pro Tab 8 KiB im Arbeitsspeicher. Pro Dokument passen bis zu 16 sichtbare Bedienelemente hinein. Die Auswertung begrenzt sich auf 64 Eingabe- und Schaltflächentags mit jeweils bis zu 4 KiB Attributen. Unvollständige Formulare können dadurch gesperrt sein. Ein Feldname fasst 64 Byte, ein Wert 160 Byte. Die gesamte Zieladresse einschließlich der kodierten Werte muss in 512 Byte und in die Vorschau passen.

## Test im ARM64-Gast

Nach dem [Build](README.md) startet `python3 -B test_forms.py` in `Kernel` einen temporären Gast und einen HTTP-Server auf der Loopback-Adresse. Der [Test](test_forms.py) bedient die Oberfläche mit Maus und Tastatur, prüft den Bildschirminhalt und vergleicht die beim Server angekommenen Pfade. Er benötigt keine Benutzerkonten.
