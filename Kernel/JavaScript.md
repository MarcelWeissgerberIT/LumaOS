# JavaScript in Zunder · LumaOS 0.10.4

**F7** erlaubt für das aktuelle Dokument eingebettete Skripte und den Abruf unterstützter externer Skriptdateien derselben Herkunft. Beim Öffnen der Seite bleibt JavaScript aus. Ein zweiter Druck nach der Ausführung löscht ihren Zustand und zeigt wieder den ursprünglichen Inhalt. Beim Neuladen oder Öffnen einer anderen Seite im selben Tab ist JavaScript wieder aus. Ein Wechsel zu einem bereits geöffneten Tab stellt dessen eigenen Zustand wieder her. Inaktive Tabs führen keine Skripte aus. Die Freigabe gilt auch dann nur einmal, wenn zwei Seiten vom selben Server stammen.

F7 funktioniert im Browserfenster bei lokalen HTML-Dateien und bei erfolgreichen HTTP- und HTTPS-Abrufen mit Status 200. Während einer Adresseingabe, Suche oder Linkvorschau ist F7 gesperrt. Ein Klick in die Adresszeile verwirft eine Linkvorschau. Über HTTP kann der Seiteninhalt unterwegs verändert werden. Die Anzeige für eine gesicherte Verbindung setzt ein vom Kernel geprüftes TLS-Ziel voraus. Im Terminal und auf internen Hilfeseiten bleiben Skripte aus.

## Einen Zähler ausprobieren

Diese Datei als `Test.HTML` speichern. Für das Beispiel ist kein Netzwerk nötig.

```html
<h1>Zaehler</h1>
<p id="zahl">Noch nicht gestartet</p>
<button id="plus">Eins mehr</button>
<script>
  const ausgabe = document.querySelector("#zahl");
  const knopf = document.querySelector("#plus");
  const beschriftung = n => `Wert ${n}`;
  let wert = 42;

  function anzeigen() {
    ausgabe.innerText = beschriftung(wert);
  }
  document.addEventListener("DOMContentLoaded", anzeigen);
  knopf.addEventListener("click", event => {
    wert++;
    anzeigen();
    event.currentTarget.textContent = wert < 45 ? "Eins mehr" : "Weiter";
  });
</script>
```

Die laufende VM vor dem Import beenden. Im Verzeichnis `Kernel` die folgenden Befehle mit dem passenden Pfad ausführen.

```sh
python3 launch.py --import-file ./Test.HTML
python3 desktop.py
```

Mit **F4** die Dateien öffnen, `Test.HTML` auswählen und Enter drücken. Nach **F7** erscheint **Wert 42**. Jeder Klick auf **[ Eins mehr ]** erhöht den Wert um eins. Bei **Wert 45** wechselt die Beschriftung zu **[ Weiter ]**. Die Datei in [LumaFS](LumaFS.md) bleibt unverändert. Ein erneuter Import überschreibt keine bestehende Datei.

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
- **Reihenfolge** · Die Ausführung beginnt erst nach dem Einlesen des Dokuments und dem Abruf der freigegebenen Dateien. Zunächst laufen eingebettete und externe klassische Skripte in Dokumentreihenfolge. Danach folgen externe Skripte mit `defer` in ihrer Reihenfolge. Zum Schluss löst Zunder einmal `DOMContentLoaded` aus. Alle Blöcke des Dokuments teilen sich den Variablenspeicher und das Ausführungsbudget.

## Was der Interpreter versteht

Der [Interpreter](apps/javascript.rs) läuft im EL0-Prozess von [Zunder](Browser.md). Er unterstützt einen begrenzten Teil von JavaScript. Auch ein Skript im Kopf kann auf spätere Absätze zugreifen. Für eingebettete Blöcke werden `<script>` oder ein klassischer JavaScript-Medientyp in `type` unterstützt. Module und Ereignisattribute wie `onclick="..."` bleiben unberücksichtigt.

| Bereich | Unterstützt |
|---|---|
| Werte | Ganze Zahlen von −1.000.000.000 bis 1.000.000.000, `true`, `false`, `null`, `undefined`, UTF-8-Strings sowie Verweise auf Textknoten, Ereignisse und Funktionen |
| Variablen | `let`, `const` und auf oberster Ebene `var`. Mehrere Namen pro Deklaration sind möglich. `const` braucht einen Anfangswert. |
| Ausdrücke | Klammern, `+`, `-`, `*`, ganzzahlig aufgehende Division, Rest mit `%`, numerische Vergleiche, `===`, `!==`, `==` und `!=` bei gleichem Typ, `!`, `&&`, `\|\|` und `Bedingung ? a : b` |
| Texte | Einfache und doppelte Anführungszeichen, Verkettung und Vorlagen mit Backticks und `${ausdruck}`. `.length` zählt UTF-16-Codeeinheiten. `.includes()`, `.startsWith()` und `.endsWith()` akzeptieren je einen String. `.trim()` entfernt ASCII-Leerraum am Rand. `.toLowerCase()` und `.toUpperCase()` akzeptieren ASCII-Text. |
| Anweisungen | Zuweisung, `+=`, `-=`, nachgestelltes `++` und `--` als eigene Anweisung, `if`, `else if`, `else`, `while`, klassisches `for` und `return` in Funktionen. Blöcke mit geschweiften Klammern, aufeinanderfolgende einfache Anweisungen mit Semikolon trennen. |
| Dokument | `document.getElementById("id")` und `document.querySelector("#id")` für einfache ID-Selektoren. Bei fehlendem Element ist das Ergebnis `null`. `.id` ist lesbar. `.innerText` und `.textContent` lesen und ändern denselben direkten Text eines Elements. Unterstützt sind `p`, `div`, `span`, `output`, `strong`, `h1` bis `h6` und `button`. |

### Funktionen und Ereignisse

Lege [Funktionen](apps/javascript/functions.rs) auf oberster Ebene vor ihrem ersten Aufruf an. Neben `function add(a, b) { return a + b; }` akzeptiert der Interpreter `const add = (a, b) => a + b;` und `const add = function(a, b) { return a + b; };`. Eine Pfeilfunktion kann einen einzelnen Ausdruck oder einen Block mit mehreren Anweisungen enthalten. Bei einer einzelnen Zuweisung liefert die Pfeilfunktion den zugewiesenen Wert, bei `n++` den vorherigen Wert.

Jeder Aufruf sieht seine Parameter, lokale Variablen und die globalen Namen des Dokuments. Lokale Namen dürfen globale verdecken. Eine Funktion sieht die lokalen Variablen ihrer Aufrufer nicht. Funktionen werden in der Reihenfolge ihrer Definition verfügbar. Verschachtelte Funktionsdefinitionen und Closures sind nicht implementiert.

Für eine Schaltfläche sind `.onclick` und `.addEventListener("click", handler)` mit zusammen bis zu zwei Bindungen möglich. Sie laufen in der Reihenfolge ihrer Registrierung. Eine erneute Zuweisung an `.onclick` ersetzt die vorherige. Dieselbe Funktion wird mit `addEventListener` nur einmal registriert. Der erste Parameter erhält ein Ereignis mit `.type`, `.target` und `.currentTarget`. Beide Zielverweise zeigen auf die angeklickte Schaltfläche. Auf dem Dokument kann ein Handler auf `DOMContentLoaded` reagieren. Dieses Ereignis bietet nur `.type` an. Innerhalb einer Funktion können bereits definierte Funktionen als Klickhandler registriert werden.

Fließkommazahlen, Arrays, Klassen, allgemeine Objekte, dynamische Imports und asynchrone Programme gehören nicht zum Sprachumfang. Moderne Webanwendungen können daher unvollständig bleiben.

## Isolation und Grenzen

Der [Parser](apps/javascript/parser.rs) liest nur Skriptbereiche des aktuellen Dokuments und der dazu freigegebenen Dateien. Auch nach dem Schließen eines anderen Tabs bleiben Klickbindungen und Variablennamen ihren eigenen Quellen zugeordnet. Neue Ausgaben laufen direkt in den Textumbruch. Beispielsweise erscheint `"<a>Text</a>"` dabei wörtlich. Ein Skript kann weder Links anlegen noch die Adresszeile oder die Sicherheitsanzeige beschreiben. Es gibt keine Bindung für Eingabefelder, `fetch`, Cookies, Dateizugriffe, Modellaufrufe, `eval`, `innerHTML` oder automatische Navigation. Modellantworten gelangen über keine Schnittstelle in den Interpreter. Ein von Hand importiertes Dokument ist wie jede andere HTML-Datei vor der Freigabe zu prüfen.

| Grenze | Maximum |
|---|---:|
| HTML einschließlich eingebetteter Skripte | 262.144 Byte |
| Externe Skriptdateien je Dokument | 4 Dateien mit insgesamt höchstens 65.536 Byte nach Dekomprimierung |
| Skriptblöcke einschließlich externer Quellen und ansprechbare Textknoten | jeweils 16 |
| Gleichzeitige Variablen einschließlich Funktionsnamen, Parameter und lokaler Variablen | 24 |
| Funktionen einschließlich anonymer Handler | 16 pro Dokument, jeweils bis zu 2 Parameter |
| Gleichzeitig aktive Aufrufe einschließlich Ereignishandler | 4 |
| Ereignisbindungen | 2 pro Schaltfläche und 1 für `DOMContentLoaded` |
| Bezeichner und Element-ID | jeweils 64 Byte |
| Einzelner String | 512 Byte |
| [Stringspeicher](apps/javascript/values.rs) je Ausführung | 8.192 Byte |
| Gespeicherte Strings zwischen Klicks | 2.816 Byte einschließlich Kopien |
| Verschachtelung | 12 Anweisungsebenen und bis zu 20 kombinierte Ausdrucksebenen |
| Ausführungsbudget | 65.536 Einheiten für alle Blöcke zusammen und jeweils neu pro Klick |

Ein gelesenes Token kostet drei Einheiten zuzüglich der überlesenen Quellbytes. Die Verarbeitung von String- und Knotentext kostet weitere Einheiten pro Eingabebyte. Auch leere Schleifen verbrauchen Budget. Zusätzlich überwacht der Kernel die Laufzeit des Browserprozesses. Der Interpreter nutzt beim Tastendruck oder Klick die drei temporär freien Zeichenseiten des aktiven Tabs. Zwischen Ereignissen bleiben nur begrenzte Werte und Bindungen in den privaten Datenseiten erhalten. Die Skripte teilen den Adressraum ihres Browsers. Es gibt keine eigene Prozessgrenze je Skript oder Website.

**JS Zeitlimit** meldet verbrauchtes Ausführungsbudget. **JS Grenze** steht für eine Größen- oder Tiefengrenze. **JS blockiert** weist auf fehlerhafte oder nicht unterstützte Anweisungen hin. Bei einem Abbruch verwirft der Interpreter alle Änderungen und Klickbindungen des Dokuments. **JS nicht geladen** meldet einen abgelehnten oder fehlgeschlagenen Abruf. **Kein Skript** bedeutet, dass er keinen passenden Skriptblock gefunden hat.

## Prüfung im Gast

Nach dem [Kernel-Build](README.md) startet `python3 test_javascript.py` einen ARM64-Gast mit temporärem Laufwerk und einem HTTP-Server auf der Loopback-Adresse. Der [Test](test_javascript.py) vergleicht die Schrift im Gastbild mit statischen Referenzzeilen und prüft die Liste der vom Gast angeforderten Adressen. Er deckt lokale Dateien, bestätigte HTTP-Abrufe, klassische und verzögerte externe Dateien, gzip, UTF-8, vier Skriptdateien, das Ablehnen einer fünften Datei, einen erneuten Abruf nach falschem Medientyp, Klicks nach dem Schließen eines anderen Tabs, einen Knoten am Ende eines 256-KiB-Dokuments, blockierte Operationen und den Abbruch von Endlosschleifen ab. Der Test prüft außerdem Funktionsaufrufe und Rückgabewerte, verschachtelte Textvorlagen, Ereignisreihenfolge, doppelte Klickbindungen, Textmethoden und Abbrüche bei zu tiefer Rekursion. Er prüft keine externen Websites.
