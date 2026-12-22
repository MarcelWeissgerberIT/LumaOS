# CSS in Zunder 0.10.13

[Deutsch](#deutsch) · [English](#english) · [Zunder](Browser.md) · [JavaScript](JavaScript.md) · [Formulare](Forms.md)

## Deutsch

Mit Flexbox und Grid lassen sich Textkarten und Links nebeneinander anordnen. Zunder misst die Textbreite, bricht den Inhalt in den zugeteilten Spalten um und berechnet daraus die Höhe jeder Reihe. Schon ein lokales HTML-Dokument kann eingebettete Regeln und Inline-Stile verwenden.

### Responsive Karten

~~~html
<style>
  :root { --ink: #143142; --paper: rgb(91% 96% 100%); }
  main {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(195px, 1fr));
    gap: 12px;
  }
  .card { padding: 12px 16px; background: var(--paper); }
  main > .card p[data-state="ok"] {
    color: var(--ink);
    font-weight: 700;
  }
  @media screen and (min-width: 720px) {
    .card .status { text-align: center; }
  }
</style>
<main>
  <section class="card">
    <p class="status" data-state="ok">Alles gespeichert</p>
  </section>
  <section class="card"><p>Zuletzt synchronisiert um 09:30 Uhr</p></section>
  <section class="card"><p>Neue Entwürfe anzeigen</p></section>
</main>
~~~

Bei 802 Pixeln Platz für das Raster stehen drei Karten nebeneinander, bei 550 Pixeln zwei. Die dritte Karte rückt in die nächste Reihe. Zunder berechnet die Anordnung bei einer Größenänderung ohne neuen Netzabruf. Ab einer Fensterbreite von 720 Pixeln steht die Statusmeldung mittig.

### Spalten zentrieren

```css
main { width: 100%; max-width: 708px; margin-inline: auto }
form { margin-inline: 20px 30px }
select { inline-size: 100%; max-inline-size: 60% }
```

Im [Projektbeispiel](test_zunder_workspace.py) bleiben bei 802 Pixeln verfügbarer Breite links und rechts je 47 Pixel frei. Bei 550 Pixeln füllt `main` die vorhandene Breite. Die festen Ränder des Formulars lassen dann 500 Pixel für die Eingabe übrig. Eine Auswahlliste mit 60 Prozent Höchstbreite belegt davon 300 Pixel. Die Klickfläche folgt der berechneten Position.

Für horizontale Blöcke und Flex- oder Grid-Gruppen versteht Zunder `width`, `min-width`, `max-width` und die entsprechenden `inline-size`-Angaben. `margin-inline` akzeptiert ein oder zwei Werte. Freier Platz wird auf die automatischen Seitenränder verteilt. Blöcke unter 240 Pixeln fallen im Zeilenlayout auf die umgebende Breite zurück. Eingabefelder bleiben mindestens 64 Pixel breit, Auswahllisten 128 Pixel. Vertikale Schreibrichtungen sind nicht implementiert.

### Berechnete Breiten

~~~css
main { width: clamp(280px, calc(100% - 32px), 702px); margin-inline: auto }
input { width: min(100%, 24rem) }
~~~

Im [Solarbericht](test_zunder_energy.py) erhält `main` bei 802 Pixeln Platz eine Breite von 702 Pixeln, bei 550 Pixeln sind es 518. Zunder rechnet beim Verkleinern mit der neuen Breite des umgebenden Elements. Flex-Elemente können eine berechnete Basis verwenden. Bei Formularfeldern werden Breite und Höchstbreite ausgewertet.

Der [Parser](apps/browser/css/math.rs) unterstützt `min(a,b)`, `max(a,b)`, `clamp(min,wert,max)` und `calc(a + b)` oder `calc(a - b)` mit Leerraum um den Operator. Bis zu drei verschachtelte Funktionen und 192 Byte pro Ausdruck sind möglich. Zulässig sind ganze Prozentwerte von 0 bis 100 sowie Längen in `px`, `em` und `rem` bis 4096 Pixel. Eine Seite mit 512 Plätzen speichert die berechneten Teilausdrücke des aktuellen Dokuments. Ein ungültiger oder nicht speicherbarer Ausdruck ersetzt keine frühere gültige Breite.

### Anpassung an die Fenstergröße

~~~css
.status { background: var(--surface, var(--default, #eef)); }
:root { --surface: var(--accent); --accent: #dce5ec; }
@media print, only screen and (40rem <= width < 68rem) {
  :root { --accent: #acf; }
}
~~~

Das Beispiel ändert die Hintergrundfarbe bei einer Breite ab 640 und unter 1088 Pixeln. Zunder prüft die Maße des Browserfensters auch nach dem Wechsel in den Vollbildmodus und zurück. Die Angaben für `width` und `height` beziehen sich auf das gesamte Fenster einschließlich der Browserleisten. Der Ausdruck `orientation: landscape` trifft bei größerer Breite als Höhe zu. Sonst gilt `portrait`.

Eine Variable kann später im Dokument, in einem geladenen Stylesheet oder in einer aktiven Medienabfrage definiert sein. Zunder sammelt zuerst die Werte aus eigenständigen `:root`-Regeln. Bei gleichem Vorrang gilt die letzte Definition. Groß- und Kleinschreibung sind wichtig. Unbekannte oder zyklische Verweise können auf den Ersatzwert in `var()` zurückgreifen. Eine Variable kann einen ganzen Eigenschaftswert wie `gap: var(--distance)` liefern. In RGB- und HSL-Funktionen kann sie auch die komplette Kanalliste ersetzen. Einzelne Kanäle und `calc()` sind nicht unterstützt.

### Farben mit Deckkraft

~~~css
:root { --accent: 210deg 50% 40%; }
main { background: #204060; color: rgb(255 255 255 / 90%); }
.notice { background: hsl(var(--accent) / 50%); }
.highlight { background: #f008; }
~~~

Auf dem Hintergrund `#204060` ergibt die halb deckende Hinweisfarbe `#336699` den Farbton `#2a537d`. Zunder mischt die Textfarbe danach mit diesem Ergebnis. Ein Kind mit einem anderen Hintergrund erbt die ursprüngliche Textfarbe samt Deckkraft. Nur die jeweils gewinnende Farbangabe zählt. `background: transparent` lässt die Elternfarbe durchscheinen. Mit `background: inherit` wird die Farbschicht des Elternelements erneut aufgetragen.

* `rgb()` und `rgba()` akzeptieren Zahlen von 0 bis 255 sowie Prozente. Bei getrennten Werten wie `rgb(255 50% 0)` dürfen die Einheiten wechseln. Die Kommaschreibweise benötigt einheitliche Kanäle.
* `hsl()` und `hsla()` verstehen Winkel in Grad ohne Einheit sowie `deg`, `grad`, `rad` und `turn`. Negative und große Winkel werden auf eine Umdrehung zurückgeführt. Sättigung und Helligkeit liegen zwischen 0 und 100. In der Kommaschreibweise sind Prozentzeichen erforderlich.
* Die Deckkraft folgt nach einem Schrägstrich oder als vierter Kommawert. Sie reicht von 0 bis 1 oder von 0 bis 100 Prozent. Auch `#RGBA` und `#RRGGBBAA` enthalten Deckkraft. Zunder begrenzt zu hohe und zu niedrige Kanalwerte auf den gültigen Bereich. Der Festkommaparser akzeptiert bis zu sechs Nachkommastellen und einen ganzzahligen Anteil bis 1.000.000. Wissenschaftliche Schreibweise entfällt.

Die Berechnung verwendet einfarbige sRGB-Flächen. Als Grundfläche dient der weiße Seitenhintergrund. Über Bildern oder beliebigen anderen Zeichenoperationen kann Zunder keine Ebenen mischen. Die CSS-Eigenschaft `opacity` für ganze Elemente ist nicht implementiert. Native Bedienelemente ohne bekannte Hintergrundfarbe verwenden bei durchscheinendem Text ihre eigene Schriftfarbe.

### Flexbox und Grid

~~~html
<style>
  nav { display: flex; flex-wrap: wrap; gap: 8px 12px; }
  nav a { flex: 1 1 220px; padding: 8px; background: #e3f6f1; }
</style>
<nav>
  <a href="/news">Neuigkeiten</a>
  <a href="/team">Team</a>
  <a href="/calendar">Kalender</a>
</nav>
~~~

Für jede Zeile verteilt Zunder den freien Platz auf die Links. Jeder gezeichnete Linktext hat einen eigenen Klickbereich. Ein Klick in die Lücke öffnet keine Vorschau. Die Suche unterscheidet Treffer in benachbarten Spalten.

| Eigenschaft | Umgesetzter Umfang |
| --- | --- |
| `display: flex` | Horizontale Anordnung, umgekehrte Reihenfolge oder Spalte über `flex-direction`. Zeilenumbruch mit `flex-wrap: wrap`. Breiten über `width`, `min-width`, `flex-basis`, ganzzahlige `flex-grow`- und `flex-shrink`-Faktoren sowie die Kurzform `flex`. |
| `display: grid` | Automatische Platzierung in Dokumentreihenfolge. Bis zu acht Spalten mit festen Breiten und ganzzahligen `fr`-Anteilen. Beispiele sind `120px 1fr 2fr`, `repeat(3, 1fr)` und `repeat(auto-fit, minmax(195px, 1fr))`. Auch `auto-fill` und `grid-column: span 2` sind möglich. |
| Abstände | `gap`, `row-gap`, `column-gap` und `padding` mit festen Längen. Bei zwei Werten gilt der erste vertikal und der zweite horizontal. |
| Ausrichtung | `justify-content` verteilt freien Platz am Anfang, in der Mitte, am Ende oder mit `space-between`, `space-around` und `space-evenly`. `align-items` unterstützt Anfang, Mitte, Ende und Strecken. |
| Abmessungen | Feste Breiten oder ganze Prozentsätze, einschließlich Innenabstand. `height` und `min-height` wirken als Mindesthöhe der Karte. Die höchste Karte bestimmt die Höhe der Reihe. |

Für feste Längen unterstützt Zunder nichtnegative Zahlen mit bis zu drei Nachkommastellen in `px`, `em` oder `rem`. Beide relativen Einheiten verwenden derzeit einen festen Bezug von 16 Pixeln. Die Darstellung rundet auf ganze Pixel. Die Kurzformen `padding` und `margin` lassen ein bis vier Angaben zu. Bei Links können `margin-left`, `margin-right`, `padding-left` und `padding-right` die seitlichen Abstände einzeln setzen. `border-radius` versteht einen gemeinsamen Radius. Karten verwenden für beide Seiten jeweils den linken und für beide vertikalen Abstände den oberen Innenabstand.

Die Anordnung gilt für direkte Kindelemente einer Layoutgruppe. Darin kann Text mehrere Absätze, Links und durch JavaScript aktualisierte Inhalte enthalten. Ein weiteres Raster innerhalb einer Karte bleibt im normalen Textfluss. Gruppen mit direktem Text außerhalb der Karten, Bildern, nativen Formularfeldern oder horizontalen Trennlinien wechseln zur bisherigen Zeilendarstellung. Dadurch behalten native Eingaben und Bilder ihre gewohnten Klickbereiche. Bei zu schmalen Spalten reduziert Zunder die Spaltenzahl oder verwendet den Textfluss. Eine Flex-Spalte ordnet ihre Elemente untereinander an, ohne einen vertikalen Restplatz zu verteilen.

### Text und Links in einer Zeile

Text und Links teilen sich eine Zeile, solange die Fragmente hineinpassen. `display: block` beginnt eine eigene Zeile. Mit `display: inline-block` kann auch ein sonst blockweises Element im Textfluss bleiben. Beide Angaben gelten nur für das Element selbst. Für Links begrenzt Zunder jeden seitlichen Außenabstand auf 96 Pixel, den Innenabstand seitlich auf 64 und vertikal auf 12 Pixel sowie den Radius auf 24 Pixel. Für beide vertikalen Richtungen dient der obere Abstand als Vorgabe.

### Externe Stile laden

Auf einer geladenen Webseite fordert **Strg+S** bis zu vier über `<link rel="stylesheet">` referenzierte Stylesheets derselben Herkunft an. Pro Tab sind insgesamt 32 KiB für den entpackten CSS-Text reserviert. Zugelassen sind `text/css` und Link-Medien ohne Einschränkung oder mit `screen` bzw. `all`. Für die Kaskade zählt die Position des Links im Dokument. Beim Zurückwechseln in einen geöffneten Tab verwendet Zunder die geladenen Daten erneut. CSS selbst löst keine weiteren Netzabrufe aus. `@import`, externe Schriften und Hintergrundbilder bleiben unberücksichtigt.

### Ausrichtung von Bildern und Formularen

Im Zeilenlayout gilt `text-align` auch für [Formularfelder und Schaltflächen](Forms.md) sowie für [Bilder](Image.md) und ihre Platzhalter. Für eine mittig angeordnete Suche genügt `<form style="text-align: center">`. Zunder übernimmt außerdem die Ausrichtung aus `<center>` und aus `align="left"`, `align="center"` oder `align="right"` an `div`, `p`, `td` und `th`. CSS-Regeln können diese Vorgaben überschreiben.

Ein Klick auf den Bildplatzhalter oder **F8** fordert die zugelassenen Bilder der Seite an. Die Neuanordnung beim Ändern der Fenstergröße arbeitet mit den bereits geladenen Daten.

### Zeilen nach Position gestalten

~~~html
<style>
  .tasks > p:nth-child(odd) { background: #e3f6f1; }
  .tasks > p:nth-child(even) { background: #f3f5fc; }
  .tasks > p:first-child { font-weight: bold; }
  .tasks > p:nth-child(-n + 2) { color: #143142; }
</style>
<section class="tasks">
  <p>Dokumentation prüfen</p>
  <p>Tests ausführen</p>
  <p>Änderungen zusammenfassen</p>
</section>
~~~

Die erste Zeile ist fett, die ersten beiden verwenden dieselbe Textfarbe. Die Hintergrundfarbe wechselt von Zeile zu Zeile. Jede Liste beginnt wieder bei eins. Ein zusätzliches Element am Anfang, etwa eine Überschrift, verschiebt alle folgenden Positionen. Mit `p:nth-child(2)` wählt man den zweiten Eintrag nur dann aus, wenn er ein Absatz ist.

Zunder zählt die direkten Kindelemente in der Reihenfolge des HTML-Quelltexts. Verborgene Elemente, Bilder, Eingabefelder und Tags wie `wbr` zählen mit. Kommentare, Text und Leerraum ändern die Position nicht. Auch bei einer anderen Spaltenzahl und einem Zeilenumbruch bleibt die Reihenfolge gleich.

Neben `odd`, `even` und einer festen Zahl akzeptiert `:nth-child()` die [Form An+B](https://www.w3.org/TR/css-syntax-3/#anb) mit ganzzahligen Werten. Bei `3n - 1` passen etwa die Positionen 2, 5 und 8. Bei `-2n + 6` passen 2, 4 und 6. Die Beträge beider Zahlen dürfen jeweils höchstens 2.147.483.647 betragen. Eine Filterliste mit `of`, die Zählung nach Elementtyp und die Rückwärtszählung vom letzten Kind fehlen. Für vorhersehbare Ergebnisse verwende explizite Eltern- und End-Tags. Zunder ergänzt keine fehlenden HTML-Strukturen.

Wenn du [JavaScript](JavaScript.md) mit **F7** aktivierst, können Skripte die Darstellung unterstützter Textelemente über `classList` und `className` ändern. Die Position eines Elements bleibt dabei erhalten. Eine Regel wie `p.active:nth-child(odd)` reagiert auf die neue Klasse. Die CSS-Selektoren und die einfachere Selektorsyntax von `document.querySelector()` haben unterschiedliche Grenzen.

### Regeln für mehrere Elemente

~~~css
:where(.card, .notice) { color: #224466; }
main > :is(.card, .notice):not(.muted, [hidden]) { font-weight: bold; }
.card:lang(de, "fr") { text-align: left; }
a:any-link { color: inherit; }
select:required:not(:disabled) { background: #e3f6f1; }
~~~

Mit `:where()` lässt sich eine Vorgabe setzen, die andere Selektoren leicht überschreiben können. Die Funktion selbst hat ein Gewicht von null. Bei `:is()` und `:not()` bestimmt die spezifischste gültige Alternative das Gewicht. So erhält `:is(.card, #notice)` auch für eine Karte ohne ID die Spezifität einer ID. `:not()` trifft zu, wenn keine der Alternativen passt.

In den drei Funktionen können Tag, ID, Klassen, Attribute und unterstützte Pseudoklassen dasselbe Element beschreiben. Kind- und Nachfahrenbeziehungen stehen außerhalb der Klammern. Zunder erlaubt drei ineinander verschachtelte Selektorfunktionen. Bei tieferer Verschachtelung verwirft Zunder den Selektor. `:is()` und `:where()` überspringen ungültige Alternativen. In `:not()` und in der gewöhnlichen, durch Kommas getrennten Selektorliste macht ein ungültiger Eintrag die ganze Liste ungültig.

`:lang(de)` passt beispielsweise auf `lang="de-CH"`. Die nächstgelegene Sprachangabe am Element selbst oder an einem offenen Vorfahren zählt. Eine leere Angabe `lang=""` unterbricht die Vererbung. Zunder unterstützt einzelne Sprachkennungen und Listen ohne Platzhalter.

Die Selektoren `:enabled`, `:disabled`, `:required` und `:optional` prüfen die direkt am jeweiligen Formularelement gesetzten HTML-Attribute. Ein deaktiviertes übergeordnetes `fieldset` wird dabei noch nicht berücksichtigt. `:link` und `:any-link` erkennen `a` und `area` mit einem `href`-Attribut. Beide beachten keine Besuchshistorie. Für diese Prüfungen und allgemeine Attributvergleiche liest Zunder Attributbereiche von höchstens 2048 Byte je Tag.

### Selektoren und Text

| Bereich | Unterstützt |
| --- | --- |
| Selektoren | Tag, Stern, ID, mehrere Klassen, Attributpräsenz, Attributvergleiche, explizite HTML-Wurzel, Nachfahren, direkte Kinder und durch Kommas getrennte Alternativen |
| Position | `:first-child` und `:nth-child()` allein oder in Kombination mit `:is()`, `:where()` und `:not()`. |
| Attributwerte | Exakte Werte, Wörter wie `[class~=tag]`, Sprachgruppen wie `[lang\|=en]`, Präfixe (`^=`), Endungen (`$=`) und Teilzeichenfolgen (`*=`). Der Zusatz `i` ignoriert Großschreibung im ASCII-Bereich, `s` vergleicht exakt. |
| Kaskade | Vorrang je Eigenschaft durch `!important`, danach Inline-Stil, Spezifität und Reihenfolge im Dokument. Eine verborgene Elternzeile verbirgt auch ihren Textinhalt einschließlich untergeordneter Textzeilen. |
| Rücksetzen | `inherit`, `initial` und `unset` für Vorder- und Hintergrundfarbe, Textausrichtung, Schriftgewicht, Unterstreichung und Leerraum. Das Überschreiben mit späteren Werten und `!important` gilt für jede Eigenschaft einzeln. |
| Farben | Text und Hintergrund als Hexwerte mit drei, vier, sechs oder acht Stellen, RGB, HSL oder gebräuchliche Farbnamen. `color: currentColor` übernimmt die Textfarbe des Elternelements. |
| Variablen | Die ersten 16 verschiedenen Namen in aktiven `:root`-Regeln, je bis zu 64 Byte für den Namen und 512 Byte für den Wert. Verkettung, verschachtelte Ersatzwerte und `!important`. |
| Text | Links, mittig oder rechts, Unterstreichung, normale oder fette Schrift ab Gewicht 600, normaler oder vorformatierter Leerraum. `b`, `strong`, `u` und `pre` erhalten passende Vorgaben. Links mit Ziel sind standardmäßig unterstrichen. `text-decoration: none` entfernt die Linie. |
| Medien | `screen`, `all`, `only screen`, Orientierung, Breite und Höhe mit `min-` und `max-`, exakten Werten oder Bereichsvergleichen. Kommas trennen Alternativen, `and` verknüpft Bedingungen. Bis zu drei verschachtelte Medienblöcke. |

Die Auswertung erfolgt im Rust-Code der Browser-App in EL0. Acht zusätzliche Seiten mit insgesamt 32 KiB halten Größenangaben, bis zu 192 Einträge für Layoutgruppen und Karten zusammen sowie die sichtbaren Klickbereiche. Beim Dokument- oder Tabwechsel wird dieser Speicher neu aufgebaut. Zwei getrennte Speicherseiten enthalten den Index, die Regelwerte und bis zu 24 offene Elemente. Ein Vorlauf markiert verwendete Klassen in 16 KiB des vorübergehend freien Layoutspeichers. Weitere 8 KiB darin verweisen während des Einlesens auf bis zu 512 nichtleere Stilblöcke und geladene Stylesheets zusammen. Regeln für eindeutig fehlende Klassen belegen keinen Platz im Index. Bei einer Hash-Kollision prüft Zunder den vollständigen Selektor. Eine Liste enthält höchstens 96 Einträge. Maximal 96 unterstützte Selektoren mit jeweils bis zu 160 Byte und sechs Teilselektoren gelangen in den Index. Zunder sortiert sie beim Einlesen stabil nach Spezifität. Beim Zeichnen vergleicht es Kandidaten mit den noch offenen Elementen. Klassen und IDs unterscheiden Groß- und Kleinschreibung. Tag- und Attributnamen werden im ASCII-Bereich unabhängig davon verglichen.

Zunder implementiert einen Ausschnitt von CSS. Pro Zeile ist Platz für bis zu zehn unterschiedlich gestaltete Textteile. Danach folgt ein Zeilenwechsel. `display: none` blendet Text aus. Ein vollständiges Boxmodell, frei positionierbare Rasterzellen, dynamische Pseudoklassen, die Kombinatoren `+` und `~`, allgemeine Variablenvererbung und Animationen fehlen. Formularfelder, Bilder und große Überschriften haben eigene Zeichenwege. Das Verbergen von Text ist keine Zugriffskontrolle.

### Test

Nach dem Kernel-Build im Verzeichnis `Kernel` starten.

~~~sh
python3 -Bu test_css.py
python3 -Bu test_layout.py
python3 -Bu test_forms.py
~~~

Die drei Tests starten jeweils einen ARM64-Gast mit temporärem Laufwerk und lokalem HTTP-Dienst. Sie prüfen die gezeichneten Pixel für RGB, HSL, durchscheinende Flächen und vererbte Textfarben, die Reihenfolge externer Stile, gzip, abgewiesene MIME-Typen, die Grenzen für Selektoren, Stilblöcke und Variablen, Attributvergleiche, Positionen bis zum 301. Kind, verschachtelte Selektoren und ihre Spezifität, vererbte Sprachen, Formularzustände, das Zurücksetzen von Eigenschaften, zyklische Variablen, Medienabfragen nach einem Wechsel in den Vollbildmodus, die Spaltenbreiten und Zeilenabstände, die Linkziele nach einem Tabwechsel und die Neuanordnung beim Verkleinern des Fensters. Mit `python3 -Bu test_layout.py --screen layout.ppm` lässt sich das Beispiel als unveränderter Gastbildschirm speichern. Die Tests benötigen kein Konto und keine öffentliche Website.

Zur Einordnung dienen die W3C-Spezifikationen zu [Selektoren](https://www.w3.org/TR/selectors-4/), [Kaskade](https://www.w3.org/TR/css-cascade-5/), [Farben](https://www.w3.org/TR/css-color-4/), [Variablen](https://www.w3.org/TR/css-variables-1/) und [Medienabfragen](https://www.w3.org/TR/mediaqueries-4/).

## English

Zunder reads inline styles and embedded `<style>` blocks, including those in local HTML documents. **Ctrl+S** requests up to four same-origin stylesheets with a combined limit of 32 KiB after decompression per tab. Zunder accepts `text/css` and links with no media restriction, `screen` or `all`. Returning to a tab reuses the loaded styles. CSS itself makes no further requests. Zunder ignores `@import`, external fonts and background images.

### Colors and alpha

~~~css
:root { --accent: 210deg 50% 40%; }
main { background: #204060; color: rgb(255 255 255 / 90%); }
.notice { background: hsl(var(--accent) / 50%); }
.highlight { background: #f008; }
~~~

A custom property can supply a complete list of channels, with optional alpha inside the variable or after it. In this example, the notice blends `#336699` at half opacity over `#204060` to produce `#2a537d`. Zunder applies only the winning declaration, then blends the inherited text color over that result. Each child inherits the original text color and alpha. A transparent background shows the parent fill, while `background: inherit` applies the parent's own color layer again.

* `rgb()` and `rgba()` accept numbers from 0 to 255 and percentages. Space-separated syntax may mix units. Comma syntax requires matching units.
* `hsl()` and `hsla()` wrap angles in degrees, `deg`, `grad`, `rad` or `turn`. Saturation and lightness range from 0 to 100. Comma syntax requires percentages.
* Alpha follows a slash or appears as a fourth comma-separated component. It accepts numbers from 0 to 1 or percentages. Hex colors accept three, four, six or eight digits. The parser clamps channel values and accepts up to six fractional digits and an integer part of at most 1,000,000. Scientific notation and individual channel substitutions are unsupported.

Blending uses solid sRGB fills over a white page. There is no general compositing over images or other drawing commands and no element-level `opacity`. Native controls without a known fill use their own text color when the requested text is translucent.

### Selecting rows by position

~~~css
.tasks > p:nth-child(odd) { background: #e3f6f1; }
.tasks > p:nth-child(even) { background: #f3f5fc; }
.tasks > p:first-child { font-weight: bold; }
.tasks > p:nth-child(-n + 2) { color: #143142; }
~~~

These rules alternate row colors, make the first row bold and give the first two rows the same text color. Positions start at one for each parent. Every direct child element counts in source order, including hidden elements, images, controls and void elements such as `wbr`. Text, whitespace and comments do not count. A heading before the first paragraph occupies position one. In that case `p:nth-child(2)` selects the first paragraph.

Zunder supports integers, `odd`, `even` and signed [An+B expressions](https://www.w3.org/TR/css-syntax-3/#anb). For example, `3n - 1` selects positions 2, 5, 8 and so on. The expression `-2n + 6` selects 2, 4 and 6. The maximum absolute value of either term is 2,147,483,647. Counting uses the browser’s open element stack, so use explicit parents and closing tags. Filtered lists with `of`, reverse indexing and indexing by element type are unsupported.

After you enable [JavaScript](JavaScript.md#english) with **F7**, supported text elements can change their classes via `classList` or `className`. Rules such as `p.active:nth-child(odd)` react to a new class while the element keeps its position. JavaScript’s `document.querySelector()` supports a smaller set of selectors.

### Selectors and cascade

* Combine tags, IDs, classes, attributes, descendants and direct children. Attribute tests include presence, exact values, words, language prefixes, prefixes, suffixes and substrings. Use `i` to ignore ASCII case and `s` for exact matching.
* `:is()` and `:not()` take the specificity of the strongest valid branch. `:where()` contributes zero. `:is()` and `:where()` skip unsupported alternatives. Ordinary lists and `:not()` reject the whole list when a branch is invalid. Nest up to three selector functions using alternatives that describe a single element.
* `:lang()` uses the nearest language declaration. An empty `lang` clears inheritance. `:link` and `:any-link` match anchors and areas with `href` regardless of browsing history. `:required`, `:optional`, `:enabled` and `:disabled` inspect attributes on the control itself. A disabled ancestor fieldset does not affect these selectors.
* For each property, `!important`, inline styles, specificity and source order decide which value wins. Use `inherit`, `initial` and `unset` for text and background colors, alignment, weight, underlining and whitespace.
* A standalone `:root` rule can define up to 16 distinct custom properties per document. Names are case-sensitive and limited to 64 bytes. Values can use up to 512 bytes. A whole value can reference a later definition or use a nested fallback such as `var(--paper, var(--default, #eef))`. Unknown references and cycles use the supplied fallback.

### Layout and limits

The [solar report](test_zunder_energy.py) uses `width: clamp(280px, calc(100% - 32px), 702px)`. Widths recalculate on resize. The [parser](apps/browser/css/math.rs) accepts two arguments for `min()` and `max()`, three for `clamp()`, and one addition or subtraction with whitespace on both sides of the operator in `calc()`. Nest up to three functions within 192 bytes. Inputs are fixed lengths up to 4096 pixels or integer percentages between 0 and 100. Invalid expressions leave earlier declarations intact.

Use `main { width: 100%; max-width: 708px; margin-inline: auto }` for a centered column. A fixed margin reduces the space for an auto-width block. The [layout test](test_zunder_workspace.py) checks fixed and automatic margins, minimum grid width, a percentage cap on a select and restoration of the parent after a nested block. Horizontal `inline-size` aliases are supported. Line blocks below 240 pixels fall back to their containing width.

Flexbox and Grid arrange direct children in rows. Grid supports up to eight columns with fixed widths, integer `fr` weights, spans and repeated tracks such as `repeat(auto-fit, minmax(195px, 1fr))`. Complex nested groups, images and native form controls may revert to line layout. Fixed lengths accept non-negative `px`, `em` and `rem` values with up to three fractional digits. Both relative units currently use 16 pixels.

Media queries can test window width, height and orientation. Zunder evaluates active rules again when resizing or switching to full screen. Dimensions include browser controls. Use comma-separated alternatives, `and`, ranges such as `(40rem <= width < 68rem)` and up to three nested media blocks.

The Rust renderer tracks 24 open elements, 512 nonempty style sources and 96 selectors. Each selector can contain up to six compounds and 160 bytes. A line holds up to ten text fragments. This preview lacks a full CSS box model, sibling combinators, dynamic interaction states and animation. Hiding content with CSS provides no access control.

After building the kernel, run [the CSS test](test_css.py), [the layout test](test_layout.py) and [the form test](test_forms.py) from the `Kernel` directory using the [commands above](#test). They use a temporary guest disk and loopback fixtures. No accounts or external websites are needed.
