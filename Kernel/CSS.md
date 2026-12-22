# CSS in Zunder 0.10.11

Mit Flexbox und Grid lassen sich Textkarten und Links nebeneinander anordnen. Zunder misst die Textbreite, bricht den Inhalt in den zugeteilten Spalten um und berechnet daraus die Höhe jeder Reihe. Schon ein lokales HTML-Dokument kann eingebettete Regeln und Inline-Stile verwenden.

## Responsive Karten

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

## Anpassung an die Fenstergröße

~~~css
.status { background: var(--surface, var(--default, #eef)); }
:root { --surface: var(--accent); --accent: #dce5ec; }
@media print, only screen and (40rem <= width < 68rem) {
  :root { --accent: #acf; }
}
~~~

Das Beispiel ändert die Hintergrundfarbe bei einer Breite ab 640 und unter 1088 Pixeln. Zunder prüft die Maße des Browserfensters auch nach dem Wechsel in den Vollbildmodus und zurück. Die Angaben für `width` und `height` beziehen sich auf das gesamte Fenster einschließlich der Browserleisten. Der Ausdruck `orientation: landscape` trifft bei größerer Breite als Höhe zu. Sonst gilt `portrait`.

Eine Variable kann später im Dokument, in einem geladenen Stylesheet oder in einer aktiven Medienabfrage definiert sein. Zunder sammelt zuerst die Werte aus eigenständigen `:root`-Regeln. Bei gleichem Vorrang gilt die letzte Definition. Groß- und Kleinschreibung sind wichtig. Unbekannte oder zyklische Verweise können auf den Ersatzwert in `var()` zurückgreifen. Die Ersetzung muss den gesamten Eigenschaftswert umfassen. So funktioniert `gap: var(--distance)` auch für eine Variable mit zwei Abständen. Eine Ersetzung innerhalb von `calc()` oder `rgb()` ist nicht möglich.

## Flexbox und Grid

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

## Text und Links in einer Zeile

Text und Links teilen sich eine Zeile, solange die Fragmente hineinpassen. `display: block` beginnt eine eigene Zeile. Mit `display: inline-block` kann auch ein sonst blockweises Element im Textfluss bleiben. Beide Angaben gelten nur für das Element selbst. Für Links begrenzt Zunder jeden seitlichen Außenabstand auf 96 Pixel, den Innenabstand seitlich auf 64 und vertikal auf 12 Pixel sowie den Radius auf 24 Pixel. Für beide vertikalen Richtungen dient der obere Abstand als Vorgabe.

## Externe Stile laden

Auf einer geladenen Webseite fordert **Strg+S** bis zu vier über `<link rel="stylesheet">` referenzierte Stylesheets derselben Herkunft an. Pro Tab sind insgesamt 32 KiB für den entpackten CSS-Text reserviert. Zugelassen sind `text/css` und Link-Medien ohne Einschränkung oder mit `screen` bzw. `all`. Für die Kaskade zählt die Position des Links im Dokument. Beim Zurückwechseln in einen geöffneten Tab verwendet Zunder die geladenen Daten erneut. CSS selbst löst keine weiteren Netzabrufe aus. `@import`, externe Schriften und Hintergrundbilder bleiben unberücksichtigt.

## Ausrichtung von Bildern und Formularen

Im Zeilenlayout gilt `text-align` auch für [Formularfelder und Schaltflächen](Forms.md) sowie für [Bilder](Image.md) und ihre Platzhalter. Für eine mittig angeordnete Suche genügt `<form style="text-align: center">`. Zunder übernimmt außerdem die Ausrichtung aus `<center>` und aus `align="left"`, `align="center"` oder `align="right"` an `div`, `p`, `td` und `th`. CSS-Regeln können diese Vorgaben überschreiben.

Ein Klick auf den Bildplatzhalter oder **F8** fordert die zugelassenen Bilder der Seite an. Die Neuanordnung beim Ändern der Fenstergröße arbeitet mit den bereits geladenen Daten.

## Regeln für mehrere Elemente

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

## Selektoren und Text

| Bereich | Unterstützt |
| --- | --- |
| Selektoren | Tag, Stern, ID, mehrere Klassen, Attributpräsenz, Attributvergleiche, explizite HTML-Wurzel, Nachfahren, direkte Kinder und durch Kommas getrennte Alternativen |
| Attributwerte | Exakte Werte, Wörter wie `[class~=tag]`, Sprachgruppen wie `[lang\|=en]`, Präfixe (`^=`), Endungen (`$=`) und Teilzeichenfolgen (`*=`). Der Zusatz `i` ignoriert Großschreibung im ASCII-Bereich, `s` vergleicht exakt. |
| Kaskade | Vorrang je Eigenschaft durch `!important`, danach Inline-Stil, Spezifität und Reihenfolge im Dokument. Eine verborgene Elternzeile verbirgt auch ihren Textinhalt einschließlich untergeordneter Textzeilen. |
| Rücksetzen | `inherit`, `initial` und `unset` für Vorder- und Hintergrundfarbe, Textausrichtung, Schriftgewicht, Unterstreichung und Leerraum. Das Überschreiben mit späteren Werten und `!important` gilt für jede Eigenschaft einzeln. |
| Farben | Vorder- und Hintergrund als drei oder sechs Hexziffern, ganzzahlige RGB-Kanäle oder Prozente, Komma- und Leerzeichensyntax, gebräuchliche Farbnamen. `color: currentColor` übernimmt die Textfarbe des Elternelements. Bei `background: transparent` bleibt der Hintergrund der Elternzeile sichtbar. Zusätzliche Alpha-Werte nur bei voller Deckkraft. |
| Variablen | Die ersten 16 verschiedenen Namen in aktiven `:root`-Regeln, je bis zu 64 Byte für den Namen und 512 Byte für den Wert. Verkettung, verschachtelte Ersatzwerte und `!important`. |
| Text | Links, mittig oder rechts, Unterstreichung, normale oder fette Schrift ab Gewicht 600, normaler oder vorformatierter Leerraum. `b`, `strong`, `u` und `pre` erhalten passende Vorgaben. Links mit Ziel sind standardmäßig unterstrichen. `text-decoration: none` entfernt die Linie. |
| Medien | `screen`, `all`, `only screen`, Orientierung, Breite und Höhe mit `min-` und `max-`, exakten Werten oder Bereichsvergleichen. Kommas trennen Alternativen, `and` verknüpft Bedingungen. Bis zu drei verschachtelte Medienblöcke. |

Die Auswertung erfolgt im Rust-Code der Browser-App in EL0. Acht zusätzliche Seiten mit insgesamt 32 KiB halten Größenangaben, bis zu 192 Einträge für Layoutgruppen und Karten zusammen sowie die sichtbaren Klickbereiche. Beim Dokument- oder Tabwechsel wird dieser Speicher neu aufgebaut. Zwei getrennte Speicherseiten enthalten den Index, die Regelwerte und bis zu 24 offene Elemente. Ein Vorlauf markiert verwendete Klassen in 16 KiB des vorübergehend freien Layoutspeichers. Weitere 8 KiB darin verweisen während des Einlesens auf bis zu 512 nichtleere Stilblöcke und geladene Stylesheets zusammen. Regeln für eindeutig fehlende Klassen belegen keinen Platz im Index. Bei einer Hash-Kollision prüft Zunder den vollständigen Selektor. Eine Liste enthält höchstens 96 Einträge. Maximal 96 unterstützte Selektoren mit jeweils bis zu 160 Byte und sechs Teilselektoren gelangen in den Index. Zunder sortiert sie beim Einlesen stabil nach Spezifität. Beim Zeichnen vergleicht es Kandidaten mit den noch offenen Elementen. Klassen und IDs unterscheiden Groß- und Kleinschreibung. Tag- und Attributnamen werden im ASCII-Bereich unabhängig davon verglichen.

Zunder implementiert einen Ausschnitt von CSS. Pro Zeile ist Platz für bis zu zehn unterschiedlich gestaltete Textteile. Danach folgt ein Zeilenwechsel. `display: none` blendet Text aus. Ein vollständiges Boxmodell, frei positionierbare Rasterzellen, dynamische Pseudoklassen, Geschwisterselektoren, allgemeine Variablenvererbung, halbtransparente Farben und Animationen fehlen. Formularfelder, Bilder und große Überschriften haben eigene Zeichenwege. Das Verbergen von Text ist keine Zugriffskontrolle.

## Test

Nach dem Kernel-Build im Verzeichnis `Kernel` starten.

~~~sh
python3 -Bu test_css.py
python3 -Bu test_layout.py
python3 -Bu test_forms.py
~~~

Die drei Tests starten jeweils einen ARM64-Gast mit temporärem Laufwerk und lokalem HTTP-Dienst. Sie prüfen die gezeichneten Pixel, die Reihenfolge externer Stile, gzip, abgewiesene MIME-Typen, die Grenzen für Selektoren, Stilblöcke und Variablen, Attributvergleiche, verschachtelte Selektoren und ihre Spezifität, vererbte Sprachen, Formularzustände, das Zurücksetzen von Eigenschaften, zyklische Variablen, Medienabfragen nach einem Wechsel in den Vollbildmodus, die Spaltenbreiten und Zeilenabstände, die Linkziele nach einem Tabwechsel und die Neuanordnung beim Verkleinern des Fensters. Mit `python3 -Bu test_layout.py --screen layout.ppm` lässt sich das Beispiel als unveränderter Gastbildschirm speichern. Die Tests benötigen kein Konto und keine öffentliche Website.

Zur Einordnung dienen die W3C-Spezifikationen zu [Selektoren](https://www.w3.org/TR/selectors-4/), [Kaskade](https://www.w3.org/TR/css-cascade-5/), [Farben](https://www.w3.org/TR/css-color-4/), [Variablen](https://www.w3.org/TR/css-variables-1/) und [Medienabfragen](https://www.w3.org/TR/mediaqueries-4/).
