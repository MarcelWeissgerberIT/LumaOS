# JavaScript in Zunder · LumaOS 0.10.13

**F7** erlaubt für das aktuelle Dokument eingebettete Skripte und den Abruf unterstützter externer Skriptdateien derselben Herkunft. Beim Öffnen der Seite bleibt JavaScript aus. Ein zweiter Druck nach der Ausführung löscht ihren Zustand und zeigt wieder den ursprünglichen Inhalt. Beim Neuladen oder Öffnen einer anderen Seite im selben Tab ist JavaScript wieder aus. Ein Wechsel zu einem bereits geöffneten Tab stellt dessen eigenen Zustand wieder her. Inaktive Tabs führen keine Skripte aus. Die Freigabe gilt auch dann nur einmal, wenn zwei Seiten vom selben Server stammen.

F7 funktioniert im Browserfenster bei lokalen HTML-Dateien und bei erfolgreichen HTTP- und HTTPS-Abrufen mit Status 200. Während einer Adresseingabe, Suche oder Linkvorschau ist F7 gesperrt. Ein Klick in die Adresszeile verwirft eine Linkvorschau. Über HTTP kann der Seiteninhalt unterwegs verändert werden. Die Anzeige für eine gesicherte Verbindung setzt ein vom Kernel geprüftes TLS-Ziel voraus. Im Terminal und auf internen Hilfeseiten bleiben Skripte aus.

Mit 0.10.13 können Web-Apps [Daten am Element lesen](#daten-am-element-lesen) und Schaltflächen nach Klassen und `data-*` auswählen. Sie können [CSS-Klassen per Klick ändern](#css-klassen-per-klick-ändern) und [auffindbare Passkeys mit PIN](#webauthn-aus-javascript) anfordern. **F7** allein sendet keine Fetch-Anfrage. Zunder zeigt vor jedem GET und POST das Ziel zur Bestätigung an. Bei POST siehst du auch die zu sendenden Daten.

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
| Daten | Objekte und Arrays wie `{titel, tags: ["A", "B"]}`, Zugriff über Namen, Schlüssel oder Index, `.length` bei Arrays und die Umwandlung mit `JSON.parse(text)` und `JSON.stringify(wert)` |
| Objekte | `Object.keys`, `Object.values`, `Object.entries`, `Object.fromEntries`, `Object.hasOwn` und Spread in Datenliteralen |
| Arrays | `Array.isArray(wert)`, `.at(index)` mit ganzzahligem Index, `.includes(wert)` und `.indexOf(wert)` mit einem Argument. `liste.at(-1)` ergibt das letzte Element oder `undefined` bei einer leeren Liste. |
| Variablen | `let`, `const` und auf oberster Ebene `var`. Mehrere Namen pro Deklaration sind möglich. `const` braucht einen Anfangswert. |
| Ausdrücke | Klammern, `+`, `-`, `*`, ganzzahlig aufgehende Division, Rest mit `%`, numerische Vergleiche, `===`, `!==`, `==` und `!=` bei gleichem Typ, `!`, `&&`, `\|\|` und `Bedingung ? a : b` |
| Fehlende Werte | `daten?.projekte?.[0]?.titel ?? "Ohne Titel"` verwendet den Ersatzwert nur bei `null` oder `undefined`. Der Wert `0` bleibt erhalten. |
| Texte | Einfache und doppelte Anführungszeichen, Verkettung und Vorlagen mit Backticks und `${ausdruck}`. `.length` zählt UTF-16-Codeeinheiten. `.includes()`, `.startsWith()` und `.endsWith()` akzeptieren je einen String. `.trim()` entfernt ASCII-Leerraum am Rand. `.toLowerCase()` und `.toUpperCase()` akzeptieren ASCII-Text. |
| Anweisungen | Zuweisung, `+=`, `-=`, `??=`, nachgestelltes `++` und `--` als eigene Anweisung, `if`, `else if`, `else`, `while`, klassisches `for`, `for…of` und `return` in Funktionen. Blöcke mit geschweiften Klammern, aufeinanderfolgende einfache Anweisungen mit Semikolon trennen. |
| Dokument | `document.getElementById`, `document.querySelector`, `document.querySelectorAll` und `element.matches`. Lesbar sind `.id`, `.tagName` und `.dataset`. `getAttribute` und `hasAttribute` unterstützen ausschließlich `data-*`. `.innerText` und `.textContent` lesen und ändern denselben direkten Text. `.className` und `.classList` lesen und ändern CSS-Klassen. |

### Daten am Element lesen

Beide Schaltflächen verwenden dieselbe Funktion. Die Aufgabennummer stammt jeweils aus dem HTML der angeklickten Schaltfläche. Das Beispiel läuft lokal ohne Netzwerk.

```html
<p id="auswahl">Aufgabe wählen</p>
<button class="aufgabe" data-action="show" data-task-id="42">Planung</button>
<button class="aufgabe" data-action="show" data-task-id="57">Entwurf</button>
<script>
  const auswahl = document.querySelector("#auswahl");
  function zeigen(event) {
    auswahl.textContent = "Aufgabe " + event.currentTarget.dataset.taskId;
  }
  document.querySelectorAll("button.aufgabe[data-action=show][data-task-id]").forEach(knopf => {
    knopf.addEventListener("click", zeigen);
  });
</script>
```

- `knopf.dataset.taskId`, `knopf.dataset["taskId"]` und `knopf.getAttribute("data-task-id")` lesen denselben String. Ein fehlender Eintrag ergibt über `dataset` den Wert `undefined`, über `getAttribute` den Wert `null`.
- `knopf.hasAttribute("data-ready")` liefert auch für `data-ready` ohne Wert und für `data-ready=""` den Wert `true`. Beide lassen sich als leerer String lesen. Zunder decodiert HTML-Zeichen wie `&amp;` beim Lesen und Vergleichen.
- Nach `data-` sind ASCII-Buchstaben, Ziffern, Bindestriche und Unterstriche erlaubt. Für `dataset` wird aus einem Bindestrich vor einem Kleinbuchstaben der entsprechende Großbuchstabe. Verwende deshalb auch in eckigen Klammern `"taskId"`.
- Die Daten stammen aus dem ursprünglichen Start-Tag eines zugänglichen Textelements oder einer eigenständigen Schaltfläche im aktuellen Dokument. Schreibversuche und Abfragen anderer Attribute wie `value`, `href` oder `onclick` brechen das Skript ab. Inhalte von `data-*` sind für freigegebene Skripte lesbar. Lege dort keine Geheimnisse ab.

### CSS-Klassen per Klick ändern

Speichere das Beispiel als HTML-Datei und drücke nach dem Öffnen **F7**. Mit **Umschalten** wechselst du zwischen einem gelben und einem grünen Hintergrund. Ein weiterer Druck auf **F7** stellt den ursprünglichen Absatz wieder her.

```html
<style>
  p.aufgabe { background: #ffffcc }
  p.fertig { background: #bbffcc }
</style>
<p id="stand" class="aufgabe">Offen</p>
<button id="wechsel">Umschalten</button>
<script>
  const stand = document.querySelector("#stand");
  const klassen = stand.classList;
  document.querySelector("#wechsel").onclick = () => {
    const fertig = klassen.toggle("fertig");
    stand.textContent = fertig ? "Erledigt" : "Offen";
  };
</script>
```

- `klassen.contains("fertig")` prüft die Mitgliedschaft. `toggle("fertig")` schaltet die Klasse um und meldet, ob sie danach gesetzt ist. Mit `toggle("fertig", true)` kannst du sie gezielt hinzufügen, mit `false` entfernen.
- `add("wichtig", "heute")` und `remove("heute")` verarbeiten jeweils einen oder zwei Klassennamen. Beim Aktualisieren werden doppelte Einträge zusammengeführt. Groß- und Kleinschreibung bleiben unterscheidbar.
- `stand.className = "aufgabe wichtig"` ersetzt den gesamten Klassentext. `stand.className = ""` leert ihn. Die gespeicherte Referenz `klassen` zeigt auch nach einer solchen Zuweisung den aktuellen Stand. Ein zuvor gelesener String bleibt unverändert.
- Neue Abfragen mit `querySelector`, `querySelectorAll` und `matches` berücksichtigen die Änderung sofort. Bereits angelegte Knotenlisten behalten ihre Mitglieder. Nach erfolgreicher Ausführung berechnet Zunder die Darstellung neu. Bei einem Skriptfehler verwirft Zunder auch die geänderten Klassen.
- Es gelten dieselben einfachen Namen wie bei den [Selektoren](#mehrere-elemente-auswählen). Der Klassentext darf bis zu 512 Byte umfassen. Allgemeiner Attributzugriff und direkte Änderungen an CSS-Regeln bleiben gesperrt.

### Mehrere Elemente auswählen

In diesem Beispiel teilen sich zwei Schaltflächen eine Funktion. **Plus** erhöht den Wert, **Minus** senkt ihn. Ein Klick aktualisiert beide Anzeigen.

```html
<p class="stand">Wert 42</p>
<button class="schritt">Plus</button>
<button id="minus" class="schritt">Minus</button>
<output class="stand">Wert 42</output>
<script>
  const anzeigen = document.querySelectorAll(".stand");
  let wert = 42;
  function aendern(event) {
    wert += event.currentTarget.matches("#minus") ? -1 : 1;
    for (const feld of anzeigen) {
      feld.textContent = "Wert " + wert;
    }
  }
  document.querySelectorAll("button.schritt").forEach(knopf => {
    knopf.addEventListener("click", aendern);
  });
</script>
```

Die [DOM-Schnittstelle](apps/javascript/dom.rs) kennt sichtbare Elemente mit direktem Text aus `p`, `div`, `span`, `output`, `strong`, `h1` bis `h6` und eigenständigen `button`. Eingabefelder, Formularschaltflächen und aktive Links sind von dieser Auswahl ausgeschlossen.

- `document.querySelector("p.stand")` liefert den ersten Treffer in Dokumentreihenfolge oder `null`. Du kannst einen optionalen Tag mit Klassen, IDs und Datenattributen am selben Element kombinieren, etwa `button.schritt.aktiv[data-action="weiter"]`. Tag-, Klassen- und ID-Namen verwenden ASCII-Buchstaben, Bindestrich, Unterstrich und nach dem ersten Zeichen auch Ziffern. Tag- und Attributnamen sind unabhängig von der Großschreibung.
- `[data-action]` prüft das Vorhandensein, `[data-action=weiter]` den genauen Wert einschließlich Großschreibung. Setze Zahlen, leere Werte oder Text mit Leerzeichen in einfache oder doppelte Anführungszeichen. CSS-Escapes und weitere Vergleichsoperatoren fehlen.
- `document.querySelectorAll(".stand")` liefert eine statische Knotenliste. Die Reihenfolge bleibt fest, den Text der enthaltenen Elemente kannst du ändern. `anzeigen.length` ist hier `2`. `anzeigen[0]` und `anzeigen.item(0)` verweisen auf den Absatz. Außerhalb der Liste ergibt der Indexzugriff `undefined` und `.item()` liefert `null`.
- `element.matches("button#minus")` prüft einen einzelnen Knoten. `.tagName` liefert den Tag in Großbuchstaben. Verschachtelte Selektoren und Änderungen an der HTML-Struktur fehlen.
- Bei mehr als 16 passenden Textelementen im Dokument bleiben nur Abfragen mit ID verfügbar. Eine Auswahl ohne ID meldet dann **JS Grenze**. Mehr als 16 Textelemente mit ID überschreiten auch diese Grenze.

### Listen und Text durchlaufen

`for (const eintrag of liste) { … }` verarbeitet eine Knotenliste, ein JSON-Array oder einen String. Die Schleife wertet die Quelle einmal aus. Mit `let` kannst du die lokale Laufvariable verändern. Die Quelldaten bleiben erhalten. Allgemeine Iteratoren, `break` und `continue` fehlen.

```js
let gesamt = 0;
for (const wert of [10, 20, 12]) { gesamt += wert; }
let anzahl = 0;
for (const zeichen of "é🙂中") { anzahl++; }
```

`gesamt` ist `42`. Die Schleife über Text zählt Unicode-Codepunkte und ergibt hier `3`. Die Eigenschaft `.length` zählt UTF-16-Codeeinheiten und ergibt für denselben Text `4`.

Bei Arrays und Knotenlisten gibt `liste.forEach((element, index) => { … })` der Funktion das jeweilige Element und den Index ab null. Der Aufruf erfolgt synchron. Für eine spätere Klickbindung innerhalb der Schleife wird wie im Beispiel oben eine zuvor definierte Funktion benötigt.

### Funktionen und Ereignisse

Lege [Funktionen](apps/javascript/functions.rs) auf oberster Ebene vor ihrem ersten Aufruf an. Neben `function add(a, b) { return a + b; }` akzeptiert der Interpreter `const add = (a, b) => a + b;` und `const add = function(a, b) { return a + b; };`. Eine Pfeilfunktion kann einen einzelnen Ausdruck oder einen Block mit mehreren Anweisungen enthalten. Bei einer einzelnen Zuweisung liefert die Pfeilfunktion den zugewiesenen Wert, bei `n++` den vorherigen Wert.

Jeder Aufruf sieht seine Parameter, lokale Variablen und die globalen Namen des Dokuments. Lokale Namen dürfen globale verdecken. Benannte Funktionen sehen die lokalen Variablen ihrer Aufrufer nicht. Direkt in einer Array-Methode definierte Funktionen sehen zusätzlich die lokalen Variablen des umgebenden Codes. Sie bleiben nur für die Dauer des Methodenaufrufs erhalten. Allgemeine Closures fehlen.

Für eine Schaltfläche sind `.onclick` und `.addEventListener("click", handler)` mit zusammen bis zu zwei Bindungen möglich. Sie laufen in der Reihenfolge ihrer Registrierung. Eine erneute Zuweisung an `.onclick` ersetzt die vorherige. Dieselbe Funktion wird mit `addEventListener` nur einmal registriert. Der erste Parameter erhält ein Ereignis mit `.type`, `.target` und `.currentTarget`. Beide Zielverweise zeigen auf die angeklickte Schaltfläche. Auf dem Dokument kann ein Handler auf `DOMContentLoaded` reagieren. Dieses Ereignis bietet nur `.type` an. Innerhalb einer Funktion können bereits definierte Funktionen als Klickhandler registriert werden.

### Optionale Aufrufe und Ersatzwerte

Dieses Beispiel zeigt einen Projektnamen an. Fehlt der Name in der Antwort, setzt `??=` einen Ersatz ein. Fehlt die Schaltfläche, läuft das Skript ohne Klickbindung weiter.

```html
<p id="stand">Projekt</p>
<button id="weiter">Weiter</button>
<script>
  const daten = {projekte: [{titel: "Aurora"}]};
  let titel = daten?.projekte?.[0]?.titel;
  titel ??= "Ohne Titel";
  const zeigen = text => document.querySelector("#stand").textContent = text;
  zeigen?.(titel);
  document.querySelector("#weiter")?.addEventListener("click", () => {
    zeigen?.(daten.projekte[1]?.titel ?? "Kein weiteres Projekt");
  });
</script>
```

- Bei `null` oder `undefined` endet die aktuelle Kette am optionalen Zugriff. In `liste?.[index()].titel` entfällt dann auch der Aufruf von `index()`. Klammern beenden die Kette. `(liste?.[0]).titel` braucht deshalb einen vorhandenen ersten Eintrag.
- `funktion?.(wert)` überspringt bei einer fehlenden Funktion auch deren Argumente. Der Name muss deklariert sein. Ein vorhandener Wert wie `0` ist weiterhin kein gültiger Funktionsaufruf. Optionale Zugriffe sind als Zuweisungsziel unzulässig.
- `??` und `??=` behalten auch `false`, `0` und `""`. Zunder liest den übersprungenen Ausdruck zur Syntaxprüfung, führt ihn aber nicht aus. Beim Kombinieren mit `&&` oder `||` sind Klammern nötig, etwa `titel ?? (aktiv && name)`.

### Texte und Listen zuschneiden

```js
const teile = "Studio/Aurora/Plan.md".split("/");
const datei = teile.at(-1);
const ordner = teile.slice(0, -1).join(" / ");
const titel = datei.slice(0, datei.indexOf("."));
```

`ordner` enthält **Studio / Aurora**, `titel` enthält **Plan**. Die ursprüngliche Liste bleibt erhalten.

- `slice(start, ende)` gibt einen Ausschnitt eines Strings oder eine neue JSON-Liste zurück. Die Endposition gehört nicht dazu. Ohne Start beginnt der Ausschnitt bei null, ohne Ende reicht er bis zum Schluss. Negative Positionen zählen von hinten.
- `split(trenner, limit)` teilt einen String an einem festen Trenntext. Leere Felder bleiben erhalten. Optional begrenzt eine nichtnegative ganze Zahl die Anzahl der Ergebnisse. Ohne Trenntext liefert `split()` eine Liste mit dem gesamten String. Reguläre Ausdrücke fehlen.
- `text.at(index)` zählt auch von hinten. Außerhalb des Textes liefert es `undefined`. `text.indexOf(suche)` liefert den ersten Treffer oder `-1`. Für Strings und Arrays sind `wert[1]` und `wert["1"]` gleichwertig. `wert[-1]` zählt bei diesem Zugriff nicht von hinten.
- Textpositionen zählen UTF-16-Codeeinheiten. Deshalb ergibt `"é🙂中".indexOf("中")` den Wert `3`. Der [UTF-8-Speicher](apps/javascript/values.rs) unterstützt nur vollständige Zeichen. `"🙂".slice(0, 2)` funktioniert. Ein Ergebnis mit nur einer Hälfte des UTF-16-Paares blockiert das Skript. Diese Grenze gilt auch für `at`, den Indexzugriff und `split("")`.

### Lokale Daten

Ein [Objekt- oder Arrayliteral](apps/javascript/serialize.rs) speichert eine schreibgeschützte Kopie seiner Daten. Die Kurzform `{titel}` übernimmt den aktuellen Wert von `titel`. Eine Änderung erfordert einen neuen Wert. Das Beispiel lässt sich in ein Skript mit einem Element `id="stand"` übernehmen.

```js
const titel = "Aurora";
const text = JSON.stringify({titel, schritte: [{offen: 0}]});
const plan = JSON.parse(text);
const anzahl = plan.schritte?.[0]?.offen ?? 1;
document.querySelector("#stand").textContent = plan.titel + " / " + anzahl;
```

Die Ausgabe lautet **Aurora / 0**. Die Literale übernehmen JSON-Datentypen einschließlich verschachtelter Objekte und Arrays. Ein Feld mit `undefined` entfällt, in Arrays wird daraus `null`. Der [JSON-Leser](apps/javascript/json.rs) akzeptiert nur ganze Zahlen im Bereich des Interpreters. Ungültiger Text in einem direkten Aufruf von `JSON.parse` beendet das Skript. Klassen, dynamische Imports, veränderliche Objektfelder und allgemeine Ausnahmebehandlung fehlen.

### Objekte auswerten und zusammenführen

Eine Web-App kann Werte aus einer JSON-Antwort übernehmen und einzelne Angaben lokal ersetzen. In diesem Beispiel bleibt der ursprüngliche Plan unverändert. Die Ausgabe im Element `stand` lautet **Code 5, Test 1**.

```js
const plan = {Code: 3, Test: 1};
const neu = {...plan, Code: 5};
const zeilen = Object.entries(neu).map(paar => paar[0] + " " + paar[1]);
document.querySelector("#stand").textContent = zeilen.join(", ");
```

- [`Object.keys`, `Object.values` und `Object.entries`](apps/javascript/collections.rs) liefern Schlüssel, Werte oder Paare für JSON-Objekte und Arrays. Ganzzahlige Indexschlüssel stehen zuerst in aufsteigender Reihenfolge. Sonstige Schlüssel behalten ihre Reihenfolge. Bei einem mehrfach vorkommenden Schlüssel zählt der letzte Wert. Die Array-Indizes sind in diesen Ergebnissen Strings.
- `Object.hasOwn(neu, "Code")` prüft, ob der Schlüssel vorhanden ist. Auch ein Wert von `null` zählt. Die schreibgeschützten JSON-Werte haben keine Prototypkette. `Object.fromEntries([["Code", 5], ["Test", 1]])` erwartet ein Array aus Paaren mit jeweils genau zwei Werten. Als Schlüssel sind Strings, ganze Zahlen, boolesche Werte und `null` zulässig.
- In einem Objektliteral übernimmt `...quelle` die Felder eines Objekts oder die Indexfelder eines Arrays. `null` und `undefined` tragen keine Felder bei. Im Arrayliteral `[0, ...werte, 9]` muss `werte` selbst ein Array sein. Spread in Aufrufargumenten und beliebige Iteratoren fehlen.

### Listen verarbeiten

Mit `filter`, `map` und `join` kannst du beispielsweise die Namen offener Aufgaben aus einer JSON-Antwort anzeigen. Das folgende Beispiel schreibt **Plan, Test** in das Element mit der ID `stand`.

```js
const aufgaben = [
  {titel: "Plan", fertig: false},
  {titel: "Text", fertig: true},
  {titel: "Test", fertig: false}
];
const offen = aufgaben.filter(eintrag => !eintrag.fertig);
const namen = offen.map(eintrag => eintrag.titel);
document.querySelector("#stand").textContent = namen.join(", ");
```

- `filter` und `map` erzeugen neue, schreibgeschützte JSON-Arrays. Bei `map` muss jeder Rückgabewert in JSON darstellbar sein. Ein fehlender Rückgabewert oder `undefined` beendet die Ausführung.
- `find` liefert den ersten Treffer, `findIndex` dessen Index. Fehlt ein Treffer, erhältst du `undefined` bzw. `-1`. Mit `some` und `every` prüfst du, ob mindestens ein Element bzw. alle Elemente die Bedingung erfüllen. Die Suche endet, sobald das Ergebnis feststeht.
- `flatMap` fügt die Elemente jedes zurückgegebenen Arrays direkt in die Ergebnisliste ein. Es entfernt genau eine Ebene. Andere JSON-Werte werden als einzelnes Element übernommen. So ergibt `[1, 2].flatMap(n => [n, n])` die Liste `[1, 1, 2, 2]`.
- Bei diesen Methoden erhält die Funktion das Element und optional den bei null beginnenden Index. `reduce` übergibt stattdessen den bisherigen Ergebniswert und das aktuelle Element. `[10, 20, 12].reduce((summe, n) => summe + n, 0)` ergibt `42`. Ohne Startwert beginnt die Verarbeitung beim ersten Element als Ergebniswert. Bei einer leeren Liste ist ein Startwert erforderlich.
- Erlaubt sind benannte Funktionen, anonyme Funktionen und Pfeilfunktionen. Die Verarbeitung läuft synchron. Diese Funktionen können keine weiteren Fetch- oder WebAuthn-Anfragen starten.
- `join` verbindet einfache Werte mit einem Trennzeichen. Der Standard ist ein Komma. `null` ergibt ein leeres Feld. Für Objekte und verschachtelte Arrays musst du zuerst per `map` die gewünschten Werte auswählen.

## Daten mit Fetch laden

Auf einer über [HTTPS](HTTPS.md) geladenen Seite kann ein Skript GET und POST an dieselbe Herkunft vorschlagen. Diese Seite fragt nach einem Klick den aktuellen Projektstand ab.

```html
<p id="stand">Noch keine Daten</p>
<button id="laden">Stand laden</button>
<script>
  const stand = document.querySelector("#stand");
  document.querySelector("#laden").onclick = () => {
    stand.textContent = "Warte auf Antwort";
    fetch("/api/projekte")
      .then(antwort => {
        if (!antwort.ok) { throw "HTTP " + antwort.status; }
        return antwort.json();
      })
      .then(daten => {
        stand.textContent = `${daten.projekte[0].name} / ${daten.offen} offen`;
      })
      .catch(() => { stand.textContent = "Keine Daten erhalten"; });
  };
</script>
```

Der Server muss auf `/api/projekte` mit `Content-Type: application/json` antworten. Mit diesem Inhalt zeigt die Seite **Aurora / 2 offen**.

```json
{"projekte":[{"name":"Aurora"}],"offen":2}
```

1. Öffne das Dokument in Zunder, drücke **F7** und klicke auf **Stand laden**.
2. Prüfe im Browserdialog **Fetch / GET** die vollständige Zieladresse einschließlich der Parameter. Vergrößere das Fenster, falls die Adresse nicht vollständig hineinpasst. Passende [Sitzungscookies](Sessions.md) können mitgesendet werden. Verwende nur Testdaten.
3. **Weiter** oder **Enter** bestätigt genau diese Anfrage. Mit **Esc** oder **Abbrechen** lehnst du sie ab. Das Skript kann die Ablehnung mit `.catch()` verarbeiten.
4. Nach der Antwort führt Zunder die registrierten Funktionen aus. Während des Abrufs kannst du in einem anderen Tab weiterarbeiten. Bei der Rückkehr erhält der ursprüngliche Tab die Antwort.

## Daten mit POST senden

Für einen Test braucht der eigene HTTPS-Server einen Endpunkt `/api/aufgaben`. Er soll die Aufgabe aus dem JSON-Text übernehmen und mit Status 201, dem Medientyp `application/json` und dem Inhalt `{"titel":"Titelseite prüfen"}` antworten.

```html
<p id="stand">Noch nicht gespeichert</p>
<button id="senden">Aufgabe speichern</button>
<script>
  const stand = document.querySelector("#stand");
  const titel = "Titelseite prüfen";
  document.querySelector("#senden").onclick = async () => {
    try {
      const antwort = await fetch("/api/aufgaben", {
        method: "POST",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify({titel, prioritaet: 2, tags: ["Studio", "Druck"]})
      });
      if (!antwort.ok) { throw "HTTP " + antwort.status; }
      const daten = await antwort.json();
      stand.textContent = "Gespeichert / " + (daten?.titel ?? titel);
    } catch (fehler) {
      stand.textContent = "Keine Bestätigung / " + fehler;
    }
  };
</script>
```

1. Öffne die Seite, aktiviere die Skripte mit **F7** und klicke **Aufgabe speichern**.
2. Prüfe Zieladresse, Medientyp, Bytezahl und Inhalt unter **Fetch / POST**. Passende Sitzungscookies können mitgesendet werden. Die Vorschau zeigt einen umgekehrten Schrägstrich doppelt und nicht darstellbare Bytes als `\xHH`. Die übertragenen Bytes bleiben unverändert.
3. Blättere bei längeren Inhalten mit den Pfeiltasten durch die Vorschau. Erst auf der letzten Seite kannst du mit **Senden** oder **Enter** bestätigen. **Esc** verwirft die Anfrage. Nach der erwarteten Antwort steht **Gespeichert / Titelseite prüfen** auf der Seite.

Der zweite Parameter von `fetch` ist optional. Ohne `method` gilt GET. GET akzeptiert weder `body` noch `headers`. Für POST ist `body` ein UTF-8-String mit maximal 1.024 Byte. Auch ein leerer POST ist möglich. Der einzige erlaubte Header ist `Content-Type`. Unterstützt sind `text/plain` als Vorgabe (übertragen als `text/plain;charset=UTF-8`), `application/json` und `application/x-www-form-urlencoded`. Für den letzten Typ muss der String bereits kodiert sein, etwa `titel=Teil+1&offen=2`. Zusätzliche Optionen, andere Header und doppelte Optionen blockieren die Ausführung vor der Vorschau. Die [Formularansicht](Forms.md) hat einen eigenen Bestätigungsschritt.

### Wie die Antwort verarbeitet wird

- Der [Interpreter](apps/javascript/fetch.rs) unterstützt eine direkte Kette aus `fetch(url)`, `.then(erfolg)`, `.then(erfolg, fehler)` und `.catch(fehler)`. Funktionen dürfen benannt oder direkt im Aufruf angegeben werden. Ein zurückgegebener Wert geht zur nächsten Erfolgsfunktion. Eine Ablehnung überspringt Erfolgsfunktionen bis zum nächsten Fehlerhandler. Gibt dieser einen Wert zurück, läuft die Erfolgskette weiter.
- Eine parameterlose `async function laden() { … }` oder `async () => { … }` beginnt mit optionalen einzelnen `const`-Deklarationen und dann beispielsweise `const antwort = await fetch(…);`. Ein optionaler äußerer Block `try { … } catch (fehler) { … }` verarbeitet Ablehnungen. Die Antwort kann mit `await antwort.json()` oder `await antwort.text()` gelesen werden.
- Ein weiteres `const ergebnis = await fetch(…);` oder `const schluessel = await navigator.credentials.get(…);` setzt die Funktion nach einer weiteren Freigabe fort. Schreibe solche Deklarationen direkt in den Funktionskörper oder den äußeren `try`-Block. Innerhalb von Schleifen, Bedingungen oder Unterfunktionen lässt sich die Ausführung an dieser Stelle nicht anhalten. Die Funktion behält ihre lokalen Bindungen, bis sie endet oder abgebrochen wird. Allgemeines `await`, selbst erzeugte Promises und eine Microtask-Warteschlange fehlen.
- Die Antwort stellt `.ok` und `.status` bereit. Status 200, 201, 202 und 204 gelten als Erfolg. Bei 400, 401, 403, 404, 409, 422 und 500 erhält das Skript ebenfalls eine Antwort mit `.ok === false`. Im Beispiel weist `throw` mit einem String diese Antwort ausdrücklich zurück. Die übrigen Statuscodes, abgelehnte Ziele und Verbindungsfehler führen zur Ablehnung. Es gibt keine automatische Weiterleitung für Fetch.
- Ein Handler kann `return antwort.text();` oder `return antwort.json();` verwenden. Der nächste Handler erhält den Text bzw. den gelesenen JSON-Wert. Der Antwortkörper lässt sich nur einmal lesen. Als Antwortformate unterstützt der Browser `text/plain` und `application/json`. Ein Fehlerstatus mit anderem Medientyp liefert keinen Inhalt an das Skript.
- Der [JSON-Leser](apps/javascript/json.rs) versteht Objekte, Arrays, Strings, ganze Zahlen im Bereich des Interpreters, `true`, `false` und `null`. Unterstützt sind etwa `daten.name`, `daten["titel"]`, `daten.liste[0]` und `daten.liste.length`. Fehlende Eigenschaften ergeben `undefined`. Objekte und Arrays sind schreibgeschützt. Vor einer weiteren Anfrage kopiert der Interpreter die noch referenzierten JSON-Werte in den lokalen Datenspeicher. Lies den Antwortkörper vor der nächsten Anfrage aus.
- Unlesbares JSON weist die Kette mit dem String `SyntaxError` zurück. Bei abgelehnter Anfrage oder erneutem Lesen des Körpers lautet der Fehlerwert `TypeError`. Ohne passenden Fehlerhandler beendet Zunder die Skriptausführung und verwirft die Änderungen.

Pro Tab darf nur eine Anfrage ausstehen. Das Gesamtlimit von acht Anfragen je Aktivierung umfasst Fetch, WebAuthn und abgelehnte Anfragen. Ein Handler kann mit `return fetch("/weiter");` eine weitere Anfrage an die laufende Kette übergeben. Im nächsten Schritt erhält die Erfolgsfunktion die neue Antwort. Parallel gestartete Anfragen und verschachtelte Ketten sind gesperrt. Die Funktionen der Kette sehen ihre Parameter und globale Namen. Lokale Variablen des auslösenden Klickhandlers und die Antwortheader bleiben für sie unzugänglich.

## WebAuthn aus JavaScript

Die [native Anbindung](apps/javascript/credentials.rs) verarbeitet die JSON-Formate aus [WebAuthn Level 3](https://www.w3.org/TR/webauthn-3/#sctn-parseCreationOptionsFromJSON). Verwende zum Testen eine HTTPS-Web-App mit einem eigenen Testkonto und aktivierter LumaFS-Verschlüsselung. Der Server stellt für jeden Versuch eine neue Challenge bereit. Das folgende Beispiel erwartet am ersten Endpunkt die Anmeldeoptionen als JSON. Der zweite Endpunkt muss die signierte Antwort prüfen und bei Erfolg mit Status 200 antworten.

```html
<button id="anmelden">Anmelden</button>
<p id="stand">Bereit</p>
<script>
  const stand = document.querySelector("#stand");
  document.querySelector("#anmelden").onclick = async () => {
    try {
      const anfrage = await fetch("/anmeldung/optionen");
      if (!anfrage.ok) { throw "Keine Optionen"; }
      const daten = await anfrage.json();
      const publicKey = PublicKeyCredential.parseRequestOptionsFromJSON(daten);
      const antwort = await navigator.credentials.get({publicKey});
      const pruefung = await fetch("/anmeldung/pruefen", {
        method: "POST",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify(antwort.toJSON())
      });
      stand.textContent = pruefung.ok ? "Angemeldet" : "Abgelehnt";
    } catch (fehler) { stand.textContent = "Abgebrochen"; }
  };
</script>
```

Der Ablauf braucht drei Freigaben. Der erste GET holt die Optionen, die zweite Freigabe bestätigt die Verwendung des lokalen Schlüssels und der letzte POST übermittelt die Antwort an die Web-App. Bei der Registrierung lauten die Methoden entsprechend `PublicKeyCredential.parseCreationOptionsFromJSON(daten)` und `navigator.credentials.create({publicKey})`. Die bloße Rückgabe einer signierten Antwort bestätigt keine erfolgreiche Anmeldung am Server.

- Die beiden Parser prüfen die Optionen. Bis zur Übergabe an den Browser bleiben die Binärfelder als Base64url-Strings ohne Füllzeichen gespeichert. Der Interpreter stellt keine allgemeinen `ArrayBuffer`- oder `Uint8Array`-Objekte bereit. `antwort.toJSON()` ist während der zugehörigen Fortsetzung verfügbar. Die Antwort lässt sich auch direkt mit `JSON.stringify(antwort)` kodieren.
- Eine Challenge umfasst 16 bis 128 Byte. Für die Registrierung benötigt die App `rp.name`, `user.name`, `user.displayName`, eine binäre `user.id` von 1 bis 64 Byte und unter `pubKeyCredParams` mindestens einen Eintrag mit `type: "public-key"` und `alg: -8`. Bis zu 16 Algorithmen können angeboten werden. Zunder unterstützt Ed25519 und das Attestierungsformat `none`.
- Bei der Anmeldung kann `allowCredentials` eine lokale Kennung mit 32 Byte enthalten. Fehlt die Liste oder ist sie leer, sucht der Authentifikator nach einem auffindbaren Passkey für die RP-ID. Bei der Registrierung darf `excludeCredentials` leer sein oder eine einzelne solche Kennung enthalten. Sofern gesetzt, muss die RP-ID dem HTTPS-Host entsprechen. Ein positiver `timeout` gilt in Millisekunden. Der Kernel begrenzt die Wartezeit auf 90 Sekunden.
- Zur Registrierung eines auffindbaren Passkeys verwendet die App `authenticatorSelection: {residentKey: "required", userVerification: "required"}`. Auch `residentKey: "preferred"` fordert die lokale Speicherung an. Das ältere `requireResidentKey: true` greift nur bei fehlendem `residentKey`. Die Reihenfolge der Felder spielt dabei keine Rolle. Pro RP-ID kann das System derzeit einen auffindbaren Passkey speichern.
- Bei der Anmeldung steht `userVerification: "required"` direkt in den Anfrageoptionen. Die PIN wird im Systemdialog eingegeben und bleibt für JavaScript unzugänglich. Ein Passkey mit PIN liefert bei der Anmeldung die ursprüngliche `user.id` als Base64url-String unter `antwort.response.userHandle`. Eine ältere Kennung mit reiner Anwesenheitsbestätigung erfüllt die Anforderung `"required"` nicht. Zunder lehnt unbekannte Optionen, ungültige Werte und nichtleere Erweiterungen ab. Bei einer abgelehnten Schlüsselanfrage erhält der Fehlerhandler den String `NotAllowedError`.
- Beachte die Grenze von 1.024 Byte für den gesamten JSON-POST. Insbesondere Registrierungsantworten können bei langen Herkunftsadressen oder Challenges größer ausfallen.

## Isolation und Grenzen

Der [Parser](apps/javascript/parser.rs) liest nur Skriptbereiche des aktuellen Dokuments und der dazu freigegebenen Dateien. Auch nach dem Schließen eines anderen Tabs bleiben Klickbindungen und Variablennamen ihren eigenen Quellen zugeordnet. Neue Ausgaben laufen direkt in den Textumbruch. Beispielsweise erscheint `"<a>Text</a>"` dabei wörtlich. Ein Skript kann weder Links anlegen noch die Adresszeile oder die Sicherheitsanzeige beschreiben. Es gibt keine Bindung für Eingabefelder, Cookies, Dateizugriffe, Modellaufrufe, `eval`, `innerHTML` oder automatische Navigation. Modellantworten gelangen über keine Schnittstelle in den Interpreter. Ein von Hand importiertes Dokument ist wie jede andere HTML-Datei vor der Freigabe zu prüfen.

| Grenze | Maximum |
|---|---:|
| HTML einschließlich eingebetteter Skripte | 262.144 Byte |
| Externe Skriptdateien je Dokument | 4 Dateien mit insgesamt höchstens 65.536 Byte nach Dekomprimierung |
| Skriptblöcke einschließlich externer Quellen und ansprechbare Textknoten | jeweils 16 |
| Gleichzeitige Variablen einschließlich Funktionsnamen, Parameter und lokaler Variablen | 24 |
| Funktionen und anonyme Handler | 16 pro Dokument, jeweils bis zu 2 Parameter. Fetch hat eigene temporäre Handler. |
| Gleichzeitig aktive Aufrufe einschließlich Ereignishandler | 4 |
| Ereignisbindungen | 2 pro Schaltfläche und 1 für `DOMContentLoaded` |
| Fetch und WebAuthn je Aktivierung | 8 einzelne Anfragen mit jeweils bis zu 8 Schritten in der Kette |
| POST-Daten | 1.024 Byte einschließlich der JSON- oder Formularkodierung |
| Fetch-Antwort | 4.096 Byte nach dem Entpacken, für `.text()` höchstens 1.024 Byte |
| JSON | Bis zu 12 Verschachtelungsebenen, bis zu 1.024 UTF-8-Byte je String oder Schlüssel |
| Lokale Objekte und Arrays | 4.088 Byte pro Tab einschließlich temporärer Kopien. Beim Aufbau von Literalen, Objektlisten und Array-Ergebnissen zusammen bis zu 256 gleichzeitig offene Einträge |
| Bezeichner und Element-ID | jeweils 64 Byte |
| Einzelner String | 1.024 Byte |
| [Stringspeicher](apps/javascript/values.rs) je Ausführung | 8.192 Byte |
| Klassen je Element | 512 Byte insgesamt, bis zu 64 Byte pro Name |
| Selektor | 8 Teile am selben Element. Jeder Tag, jede Klasse, jede ID und jeder Attributtest zählt einzeln. |
| Datenattribute | 64 Byte pro Name einschließlich `data-`, 1.024 Byte pro gelesenem Wert vor der Decodierung, 2.048 Byte zwischen Tagname und `>` |
| Gespeicherte Strings zwischen Klicks | 2.816 Byte einschließlich Kopien und geänderter Klassentexte |
| Verschachtelung | 12 Anweisungsebenen und bis zu 20 kombinierte Ausdrucksebenen |
| Ausführungsbudget | 65.536 Einheiten für alle Blöcke zusammen und jeweils neu pro Klick oder Fetch-Antwort |

Ein gelesenes Token kostet drei Einheiten zuzüglich der überlesenen Quellbytes. Die Verarbeitung von String- und Knotentext kostet weitere Einheiten pro Eingabebyte. Auch leere Schleifen verbrauchen Budget. Zusätzlich überwacht der Kernel die Laufzeit des Browserprozesses. Der Interpreter nutzt bei der Ausführung die drei temporär freien Zeichenseiten des aktiven Tabs. Je Tab sind zwei Seiten zu je 4 KiB für Fetch und eine weitere für lokale Daten reserviert. Den Speicher der Vorschau teilen sich Browser und Interpreter für ihre getrennten Kopien der POST-Anfrage. Zunder verwirft den Antwortkörper nach der Verarbeitung, sofern das Skript keine Verweise auf JSON-Objekte oder Arrays behält. Bei Abschluss einer Ausführung verdichtet der Interpreter den Speicher der lokalen Daten. Die Skripte teilen den Adressraum ihres Browsers. Es gibt keine eigene Prozessgrenze je Skript oder Website.

**JS Zeitlimit** meldet verbrauchtes Ausführungsbudget. **JS Grenze** steht für eine Größen- oder Tiefengrenze. **JS blockiert** weist auf fehlerhafte oder nicht unterstützte Anweisungen hin. Bei einem Abbruch verwirft der Interpreter alle Änderungen und Klickbindungen des Dokuments. **JS nicht geladen** meldet einen abgelehnten oder fehlgeschlagenen Abruf. **Kein Skript** bedeutet, dass er keinen passenden Skriptblock gefunden hat.

## Prüfung im Gast

Der Test für `dataset` in [test_javascript.py](test_javascript.py) vergleicht HTML-Zeichenreferenzen in Text und Attributen, kombiniert mehrere Filter und prüft Klicks nach einem Tabwechsel. Er kontrolliert auch, dass Formulare, Links und ausgeblendete Elemente keine Treffer liefern und unzulässige Zugriffe sowie zu große Eingaben das Skript abbrechen.

Der Klassentest in [test_javascript.py](test_javascript.py) vergleicht den sichtbaren Absatz und seine Hintergrundfarbe vor und nach Klicks, einem Tabwechsel und dem Ausschalten der Skripte. Er prüft auch `[class~="active"]`, `[class=""]`, ungültige Namen, die Größenbegrenzung und die Wiederherstellung nach einem Skriptfehler.

Der [Gasttest](test_javascript.py) prüft zwei Schaltflächen mit einem gemeinsamen Handler, Knotenlisten nach einem Tabwechsel und den Ausschluss ausgeblendeter Texte, Links und Formularfelder. Er prüft `for…of` mit leeren und verschachtelten Listen, Unicode-Zeichen, vorzeitiger Rückgabe und dem Ende der lokalen Variablengültigkeit. Ein weiterer Fall prüft den ID-Zugriff auf einer Seite mit mehr als 16 Textknoten.

Übersprungene Funktionen, Indexberechnungen und ein übersprungener Fetch-Aufruf müssen ohne Wirkung bleiben. Weitere Fälle prüfen optionale Klickbindungen, die Klammerpflicht bei `??`, Zeichenpositionen vor und nach einem Emoji, ungültige UTF-16-Ausschnitte und die Grenze von 256 Listeneinträgen.

Nach dem [Kernel-Build](README.md) startet `python3 test_javascript.py` einen ARM64-Gast mit temporärem Laufwerk und einem HTTP-Server auf der Loopback-Adresse. Der [Test](test_javascript.py) vergleicht die Schrift im Gastbild mit statischen Referenzzeilen und prüft die Liste der vom Gast angeforderten Adressen. Er deckt lokale Dateien, bestätigte HTTP-Abrufe, klassische und verzögerte externe Dateien, gzip, UTF-8, vier Skriptdateien, das Ablehnen einer fünften Datei, einen erneuten Abruf nach falschem Medientyp, Klicks nach dem Schließen eines anderen Tabs, einen Knoten am Ende eines 256-KiB-Dokuments, blockierte Operationen und den Abbruch von Endlosschleifen ab. Der Test prüft außerdem Funktionsaufrufe und Rückgabewerte, verschachtelte Textvorlagen, Ereignisreihenfolge, doppelte Klickbindungen, Textmethoden und Abbrüche bei zu tiefer Rekursion. Er prüft keine externen Websites.

Für die lokalen Daten prüft derselbe Test die JSON-Umwandlung einschließlich UTF-8 und Sonderzeichen, den Zugriff auf optionale Werte, Ersatzwerte, gespeicherte Objekte nach mehreren Klicks, Typprüfung und Suche in Arrays, verkettete und verschachtelte Listenoperationen, lokale Variablen in Array-Funktionen, negative Indizes und die Ablehnung ungültiger Daten. Bei den Objektmethoden prüft er zusätzlich die Reihenfolge numerischer Schlüssel, wiederholte Einträge, neue Objekte aus Paaren, Spread bei mehrfacher Verwendung und die Anzeige nach einem Klick. Bei `reduce` prüft er leere Listen, einen verschachtelten Startwert und die Verwendung eines Objekts als Zwischenergebnis.

[`python3 -B test_fetch.py`](test_fetch.py) verwendet zwei lokale TLS-Gegenstellen mit temporärem Zertifikat. Node.js und OpenSSL laufen nur auf dem Entwicklungsrechner. Der Test vergleicht die GET-Pfade und die Textausgabe im Gast. Er prüft die Freigabe, JSON und gzip, einen Tabwechsel, einen Klick mit Textantwort, Abbruch, Herkunftsprüfung, doppelte Anfragen, das Limit von acht Anfragen und den Abbruch einer Endlosschleife im Handler. Für `async`/`await` prüft er auch die Fortsetzung nach einem Klick, die Behandlung ungültiger JSON-Antworten, zweifaches Lesen, Abbruch und HTTP 404. Weitere Fälle prüfen die Übergabe lokaler Variablen zwischen Anfragen, die separate Freigabe für jede Stufe einer Kette, die Verarbeitung von JSON-Listen nach `await` mit `flatMap`, `reduce`, Spread und den fünf Objektmethoden, die Passkey-Optionen und die Ablehnung fehlerhafter Eingaben.

[`python3 -B test_fetch_post.py`](test_fetch_post.py) vergleicht die tatsächlich übertragenen Daten mit der erwarteten Aufgabe und prüft das Ergebnis im Gast. Weitere Fälle decken die drei Medientypen, leere und mehrseitige Anfragen, die Bytegrenze, den Abbruch, fehlende Berechtigungen und die Ablehnung von Weiterleitungen ab. Alle Gegenstellen laufen lokal. Es werden keine echten Benutzerkonten benötigt.

## English

Use **F7** to enable the interpreter for the current document. Web requests still require individual approval. Zunder 0.10.13 lets scripts read custom HTML data attributes. These two buttons share a click handler that reads the task number from the selected button.

```html
<p id="selection">Choose a task</p>
<button class="task" data-action="show" data-task-id="42">Planning</button>
<button class="task" data-action="show" data-task-id="57">Design</button>
<script>
  const selection = document.querySelector("#selection");
  function show(event) {
    selection.textContent = "Task " + event.currentTarget.dataset.taskId;
  }
  document.querySelectorAll("button.task[data-action=show][data-task-id]").forEach(button => {
    button.addEventListener("click", show);
  });
</script>
```

`button.dataset.taskId`, `button.dataset["taskId"]` and `button.getAttribute("data-task-id")` read the same string. An absent entry returns `undefined` through `dataset` and `null` through `getAttribute`. Both a bare attribute and an empty value yield `""`. Use `button.hasAttribute("data-task-id")` to check presence. Reading and matching decode HTML character references.

Only supported text elements and standalone buttons in this document expose their original `data-*` attributes. Scripts cannot change these values. Accessing other attributes through these methods terminates the script. Keep secrets out of `data-*`. Names accept ASCII letters, digits, hyphens and underscores within 64 bytes including the prefix. Reading is limited to 1,024 source bytes per value and 2,048 bytes between the tag name and `>`.

The next example changes both the label and the background using CSS classes.

```html
<style>
  p.task { background: #ffffcc }
  p.done { background: #bbffcc }
</style>
<p id="status" class="task">Open</p>
<button id="switch">Toggle</button>
<script>
  const status = document.querySelector("#status");
  document.querySelector("#switch").onclick = () => {
    const done = status.classList.toggle("done");
    status.textContent = done ? "Done" : "Open";
  };
</script>
```

`classList.add` and `remove` accept one or two tokens. `contains` checks membership and `toggle` returns the new state. Pass a second boolean to force that state. Assign a string to `className` to replace the entire list. An earlier `classList` reference stays live. New queries and `matches` see changes immediately. Existing node lists keep their membership. Names accept ASCII letters, hyphens, underscores and noninitial digits, up to 64 bytes each and 512 bytes for the full attribute. Disabling scripts or hitting a script error restores the original classes.

The following example updates all counters from a shared button handler.

```js
const counters = document.querySelectorAll("p.counter");
let count = 0;
function update(event) {
  count += event.currentTarget.matches("#minus") ? -1 : 1;
  for (const node of counters) { node.textContent = "Count " + count; }
}
document.querySelectorAll("button.step").forEach(button => {
  button.addEventListener("click", update);
});
```

`querySelector` returns the first matching text element or `null`. `querySelectorAll` returns a static list in document order with `.length`, numeric indices, `.item(index)` and `.forEach(callback)`. Both queries and `element.matches` accept up to eight parts on one element, including an optional tag, classes, IDs and data filters. Use `[data-task-id]` for presence or `[data-task-id="42"]` for exact, case-sensitive equality. Quote numbers, empty values and text containing spaces. You can read `.tagName`, `.className` and `.id` and update direct text. The interface excludes active links and form controls. On pages with more than 16 eligible elements, only ID-based lookups remain available, up to 16 elements with IDs.

Use `for…of` with `const` or `let` and a braced body. Strings iterate by Unicode code point. Arrays and node lists also accept `.forEach((value, index) => { … })`. Optional calls such as `show?.(title)` skip their arguments when the function is null or undefined. The right-hand side of `??=` runs only for a null or undefined value.

Strings support `slice`, `at`, `indexOf` and `split` with a literal separator. Text positions count UTF-16 code units. Zunder stores complete Unicode characters in UTF-8, so a slice containing only one half of a surrogate pair is rejected. Slicing a JSON array makes a new list of data values. This remains a subset of JavaScript. The [guest test](test_javascript.py) checks visible text, CSS and click events. [Network tests](test_fetch.py) use local TLS services.
