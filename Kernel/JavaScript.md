# JavaScript in Zunder · LumaOS 0.10.3

**F7** erlaubt für das aktuelle Dokument eingebettete Skripte und den Abruf unterstützter externer Skriptdateien derselben Herkunft. Beim Öffnen der Seite bleibt JavaScript aus. Ein zweiter Druck nach der Ausführung löscht ihren Zustand und zeigt wieder den ursprünglichen Inhalt. Beim Neuladen oder Öffnen einer anderen Seite im selben Tab ist JavaScript wieder aus. Ein Wechsel zu einem bereits geöffneten Tab stellt dessen eigenen Zustand wieder her. Inaktive Tabs führen keine Skripte aus. Die Freigabe gilt auch dann nur einmal, wenn zwei Seiten vom selben Server stammen.

F7 funktioniert im Browserfenster bei lokalen HTML-Dateien und bei erfolgreichen HTTP- und HTTPS-Abrufen mit Status 200. Während einer Adresseingabe, Suche oder Linkvorschau ist F7 gesperrt. Ein Klick in die Adresszeile verwirft eine Linkvorschau. Über HTTP kann der Seiteninhalt unterwegs verändert werden. Die Anzeige für eine gesicherte Verbindung setzt ein vom Kernel geprüftes TLS-Ziel voraus. Im Terminal und auf internen Hilfeseiten bleiben Skripte aus.

## Einen Zähler ausprobieren

Diese Datei als `Test.HTML` speichern. Für das Beispiel ist kein Netzwerk nötig.

```html
<h1>Zaehler</h1>
<p id="zahl">Noch nicht gestartet</p>
<button id="plus">Eins mehr</button>
<script>
  const ausgabe = document.getElementById("zahl");
  const knopf = document.getElementById("plus");
  let wert = 6 * 7;
  ausgabe.textContent = "Wert " + wert;
  knopf.addEventListener("click", () => {
    wert++;
    ausgabe.textContent = "Wert " + wert;
  });
</script>
```

Die laufende VM vor dem Import beenden. Im Verzeichnis `Kernel` die folgenden Befehle mit dem passenden Pfad ausführen.

```sh
python3 launch.py --import-file ./Test.HTML
python3 desktop.py
```

Mit **F4** die Dateien öffnen, `Test.HTML` auswählen und Enter drücken. Nach **F7** erscheint **Wert 42**. Jeder Klick auf **[ Eins mehr ]** erhöht den Wert um eins. Die Datei in [LumaFS](LumaFS.md) bleibt unverändert. Ein erneuter Import überschreibt keine bestehende Datei.

## Ein Skript aus einer Datei laden

Lege für einen Test zwei Dateien auf demselben Webserver ab. In `index.html` steht das Dokument.

```html
<script src="zaehler.js" defer></script>
<p id="zahl">Noch nicht gestartet</p>
<button id="plus">Eins mehr</button>
```

Speichere den folgenden Inhalt daneben als `zaehler.js` in UTF-8. Der Server muss für die Skriptdatei einen JavaScript-Medientyp angeben, beispielsweise `text/javascript`.

```js
const ausgabe = document.querySelector("#zahl");
let wert = 42;
ausgabe.textContent = "Wert " + wert;
document.querySelector("#plus").addEventListener("click", () => {
    wert++;
    ausgabe.textContent = "Wert " + wert;
});
```

Öffne in [Zunder](Browser.md) die vollständige Adresse der HTML-Datei. Bis zur Freigabe mit **F7** bleibt der ursprüngliche Absatz sichtbar. Nach dem Laden zeigt er **Wert 42**. Der Klick auf die Schaltfläche zählt weiter, auch nach einem Tabwechsel.

- **Herkunft** · Externe Dateien sind nur für HTTP- und HTTPS-Dokumente freigegeben. Protokoll, Host und effektiver Port müssen mit dem Dokument übereinstimmen. Für eine HTML-Datei aus LumaFS bleiben ausschließlich eingebettete Skripte verfügbar.
- **Antwort** · Eine externe Datei braucht Status 200 und den Medientyp `text/javascript` oder `application/javascript`. Auch eine einzelne gzip-kodierte Antwort wird unterstützt. Das Größenlimit gilt nach der Dekomprimierung. Zunder folgt keinen Weiterleitungen.
- **Attribute** · Die [Prüfung der Skript-Tags](apps/javascript/source.rs) akzeptiert `src`, den optionalen klassischen `type`, `charset="UTF-8"` und `defer`. Doppelte und nicht unterstützte Attribute wie `async`, `nomodule`, `integrity` oder `crossorigin` schließen den Block aus. Bei einem `src`-Tag bleibt der Text innerhalb des Tags immer inaktiv.
- **Reihenfolge** · Die Ausführung beginnt erst nach dem Einlesen des Dokuments und dem Abruf der freigegebenen Dateien. Zunächst laufen eingebettete und externe klassische Skripte in Dokumentreihenfolge. Danach folgen externe Skripte mit `defer` in ihrer Reihenfolge. Alle Blöcke des Dokuments teilen sich den Variablenspeicher und das Ausführungsbudget.

## Was der Interpreter versteht

Der [Interpreter](apps/javascript.rs) läuft im EL0-Prozess von [Zunder](Browser.md). Er unterstützt einen begrenzten Teil von JavaScript. Auch ein Skript im Kopf kann auf spätere Absätze zugreifen. Für eingebettete Blöcke werden `<script>` oder ein klassischer JavaScript-Medientyp in `type` unterstützt. Module und Ereignisattribute wie `onclick="..."` bleiben unberücksichtigt.

| Bereich | Unterstützt |
|---|---|
| Werte | Ganze Zahlen von −1.000.000.000 bis 1.000.000.000, `true`, `false`, UTF-8-Strings mit einfachen oder doppelten Anführungszeichen, Verweise auf Textknoten |
| Variablen | `let`, `const` und auf oberster Ebene `var`, jeweils mit Anfangswert. Keine doppelte Belegung eines sichtbaren Namens |
| Ausdrücke | Klammern, `+`, `-`, `*`, ganzzahlig aufgehende Division, Rest mit `%`, numerische Vergleiche, `===`, `!==`, `==` und `!=` bei gleichem Typ, `!`, `&&`, `||`, Verkettung und String-Länge in UTF-16-Codeeinheiten mit `.length` |
| Anweisungen | Zuweisung, `+=`, `-=`, nachgestelltes `++` und `--` als eigene Anweisung, `if` und `else`, `while`, klassisches `for`. Blöcke mit geschweiften Klammern, aufeinanderfolgende einfache Anweisungen mit Semikolon trennen |
| Dokument | `document.getElementById("id")`, `document.querySelector("#id")` für einfache ID-Selektoren und lesbares sowie schreibbares `.textContent` für einfache Elemente mit direktem Text. Unterstützt sind `p`, `div`, `span`, `output`, `strong`, `h1` bis `h6` und `button` |
| Schaltflächen | Pro Button eine Bindung auf oberster Ebene über `.onclick = () => { ... }` oder `.addEventListener("click", function() { ... })`. Beide Schreibweisen akzeptieren parameterlose Pfeilfunktionen und anonyme Funktionen mit Block |

Fließkommazahlen, Arrays, frei definierbare Funktionen, Klassen, allgemeine Objekte, dynamische Imports und asynchrone Programme gehören nicht zum Sprachumfang. Moderne Webanwendungen können daher unvollständig bleiben.

## Isolation und Grenzen

Der [Parser](apps/javascript/parser.rs) liest nur Skriptbereiche des aktuellen Dokuments und der dazu freigegebenen Dateien. Auch nach dem Schließen eines anderen Tabs bleiben Klickbindungen und Variablennamen ihren eigenen Quellen zugeordnet. Neue Ausgaben laufen direkt in den Textumbruch. Beispielsweise erscheint `"<a>Text</a>"` dabei wörtlich. Ein Skript kann weder Links anlegen noch die Adresszeile oder die Sicherheitsanzeige beschreiben. Es gibt keine Bindung für Eingabefelder, `fetch`, Cookies, Dateizugriffe, Modellaufrufe, `eval`, `innerHTML` oder automatische Navigation. Modellantworten gelangen über keine Schnittstelle in den Interpreter. Ein von Hand importiertes Dokument ist wie jede andere HTML-Datei vor der Freigabe zu prüfen.

| Grenze | Maximum |
|---|---:|
| HTML einschließlich eingebetteter Skripte | 262.144 Byte |
| Externe Skriptdateien je Dokument | 4 Dateien mit insgesamt höchstens 65.536 Byte nach Dekomprimierung |
| Skriptblöcke einschließlich externer Quellen und ansprechbare Textknoten | jeweils 16 |
| Gleichzeitige Variablen | 24 |
| Bezeichner und Element-ID | jeweils 64 Byte |
| Einzelner String | 512 Byte |
| [Stringspeicher](apps/javascript/values.rs) je Ausführung | 8.192 Byte |
| Gespeicherte Strings zwischen Klicks | 2.816 Byte einschließlich Kopien |
| Verschachtelung | 12 Anweisungsebenen und bis zu 20 kombinierte Ausdrucksebenen |
| Ausführungsbudget | 65.536 Einheiten für alle Blöcke zusammen und jeweils neu pro Klick |

Ein gelesenes Token kostet drei Einheiten zuzüglich der überlesenen Quellbytes. Die Verarbeitung von String- und Knotentext kostet weitere Einheiten pro Eingabebyte. Auch leere Schleifen verbrauchen Budget. Zusätzlich überwacht der Kernel die Laufzeit des Browserprozesses. Der Interpreter nutzt beim Tastendruck oder Klick die drei temporär freien Zeichenseiten des aktiven Tabs. Zwischen Ereignissen bleiben nur begrenzte Werte und Bindungen in den privaten Datenseiten erhalten. Die Skripte teilen den Adressraum ihres Browsers. Es gibt keine eigene Prozessgrenze je Skript oder Website.

**JS Zeitlimit** meldet verbrauchtes Ausführungsbudget. **JS Grenze** steht für eine Größen- oder Tiefengrenze. **JS blockiert** weist auf fehlerhafte oder nicht unterstützte Anweisungen hin. Bei einem Abbruch verwirft der Interpreter alle Änderungen und Klickbindungen des Dokuments. **JS nicht geladen** meldet einen abgelehnten oder fehlgeschlagenen Abruf. **Kein Skript** bedeutet, dass er keinen passenden Skriptblock gefunden hat.

## Prüfung im Gast

Nach dem [Kernel-Build](README.md) startet `python3 test_javascript.py` einen ARM64-Gast mit temporärem Laufwerk und einem HTTP-Server auf der Loopback-Adresse. Der [Test](test_javascript.py) vergleicht die Schrift im Gastbild mit statischen Referenzzeilen und prüft die Liste der vom Gast angeforderten Adressen. Er deckt lokale Dateien, bestätigte HTTP-Abrufe, klassische und verzögerte externe Dateien, gzip, UTF-8, vier Skriptdateien, das Ablehnen einer fünften Datei, einen erneuten Abruf nach falschem Medientyp, Klicks nach dem Schließen eines anderen Tabs, einen Knoten am Ende eines 256-KiB-Dokuments, blockierte Operationen und den Abbruch von Endlosschleifen ab. Er prüft keine externen Websites.
