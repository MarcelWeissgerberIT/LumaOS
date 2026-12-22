# CSS in Zunder 0.10.9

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
| `display: grid` | Automatische Platzierung in Dokumentreihenfolge. Bis zu acht Spalten mit Pixelbreiten und ganzzahligen `fr`-Anteilen. Beispiele sind `120px 1fr 2fr`, `repeat(3, 1fr)` und `repeat(auto-fit, minmax(195px, 1fr))`. Auch `auto-fill` und `grid-column: span 2` sind möglich. |
| Abstände | `gap`, `row-gap`, `column-gap` und `padding` in ganzen Pixeln. Bei zwei Werten gilt der erste vertikal und der zweite horizontal. |
| Ausrichtung | `justify-content` verteilt freien Platz am Anfang, in der Mitte, am Ende oder mit `space-between`, `space-around` und `space-evenly`. `align-items` unterstützt Anfang, Mitte, Ende und Strecken. |
| Abmessungen | Breiten in ganzen Pixeln oder Prozent, einschließlich Innenabstand. `height` und `min-height` wirken als Mindesthöhe der Karte. Die höchste Karte bestimmt die Höhe der Reihe. |

Die Anordnung gilt für direkte Kindelemente einer Layoutgruppe. Darin kann Text mehrere Absätze, Links und durch JavaScript aktualisierte Inhalte enthalten. Ein weiteres Raster innerhalb einer Karte bleibt im normalen Textfluss. Gruppen mit direktem Text außerhalb der Karten, Bildern, nativen Formularfeldern oder horizontalen Trennlinien wechseln zur bisherigen Zeilendarstellung. Dadurch behalten native Eingaben und Bilder ihre gewohnten Klickbereiche. Bei zu schmalen Spalten reduziert Zunder die Spaltenzahl oder verwendet den Textfluss. Eine Flex-Spalte ordnet ihre Elemente untereinander an, ohne einen vertikalen Restplatz zu verteilen.

## Externe Stile laden

Auf einer geladenen Webseite fordert **Strg+S** bis zu vier über `<link rel="stylesheet">` referenzierte Stylesheets derselben Herkunft an. Pro Tab sind insgesamt 32 KiB für den entpackten CSS-Text reserviert. Zugelassen sind `text/css` und Link-Medien ohne Einschränkung oder mit `screen` bzw. `all`. Für die Kaskade zählt die Position des Links im Dokument. Beim Zurückwechseln in einen geöffneten Tab verwendet Zunder die geladenen Daten erneut. CSS selbst löst keine weiteren Netzabrufe aus. `@import`, externe Schriften und Hintergrundbilder bleiben unberücksichtigt.

## Ausrichtung von Bildern und Formularen

Im Zeilenlayout gilt `text-align` auch für [Formularfelder und Schaltflächen](Forms.md) sowie für [Bilder](Image.md) und ihre Platzhalter. Für eine mittig angeordnete Suche genügt `<form style="text-align: center">`. Zunder übernimmt außerdem die Ausrichtung aus `<center>` und aus `align="left"`, `align="center"` oder `align="right"` an `div`, `p`, `td` und `th`. CSS-Regeln können diese Vorgaben überschreiben.

Ein Klick auf den Bildplatzhalter oder **F8** fordert die zugelassenen Bilder der Seite an. Die Neuanordnung beim Ändern der Fenstergröße arbeitet mit den bereits geladenen Daten.

## Selektoren und Text

| Bereich | Unterstützt |
| --- | --- |
| Selektoren | Tag, Stern, ID, mehrere Klassen, Attributpräsenz, exakte Attributwerte, explizite HTML-Wurzel, Nachfahren, direkte Kinder und durch Kommas getrennte Alternativen |
| Kaskade | Vorrang je Eigenschaft durch `!important`, danach Inline-Stil, Spezifität und Reihenfolge im Dokument. Eine verborgene Elternzeile verbirgt auch ihren Textinhalt einschließlich untergeordneter Textzeilen. |
| Farben | Vorder- und Hintergrund als drei oder sechs Hexziffern, ganzzahlige RGB-Kanäle oder Prozente, Komma- und Leerzeichensyntax, gebräuchliche Farbnamen. Zusätzliche Alpha-Werte nur bei voller Deckkraft. |
| Farbvariablen | Bis zu 16 direkt gesetzte Farben in einem eigenständigen `:root`-Block auf oberster Ebene. Eine Regel sieht die zuvor definierten Werte. `var(--name, #abc)` kann auf eine feste Farbe zurückfallen. |
| Text | Links, mittig oder rechts, Unterstreichung, normale oder fette Schrift ab Gewicht 600, normaler oder vorformatierter Leerraum. `b`, `strong`, `u` und `pre` erhalten passende Vorgaben. |
| Medien | `screen`, `all`, `min-width` und `max-width` mit ganzen Pixelzahlen, verknüpft durch `and`. Bis zu drei verschachtelte Medienblöcke. |

Die Auswertung erfolgt im Rust-Code der Browser-App in EL0. Acht zusätzliche Seiten mit insgesamt 32 KiB halten Größenangaben, bis zu 192 Einträge für Layoutgruppen und Karten zusammen sowie die sichtbaren Klickbereiche. Beim Dokument- oder Tabwechsel wird dieser Speicher neu aufgebaut. Zwei getrennte Speicherseiten enthalten den Index, die Regelwerte und bis zu 24 offene Elemente. Ein Vorlauf markiert verwendete Klassen in 16 KiB des vorübergehend freien Layoutspeichers. Regeln für eindeutig fehlende Klassen belegen keinen Platz im Index. Bei einer Hash-Kollision prüft Zunder den vollständigen Selektor. Maximal 96 unterstützte Selektoren mit jeweils bis zu 160 Byte und sechs Teilselektoren gelangen in den Index. Zunder sortiert sie beim Einlesen stabil nach Spezifität. Beim Zeichnen vergleicht es Kandidaten mit den noch offenen Elementen. Klassen und IDs unterscheiden Groß- und Kleinschreibung. Tag- und Attributnamen werden im ASCII-Bereich unabhängig davon verglichen.

Zunder implementiert einen Ausschnitt von CSS. Unterschiedlich gestaltete Textteile können einen Zeilenwechsel auslösen. `display: none` blendet Text aus. Ein vollständiges Boxmodell, frei positionierbare Rasterzellen, dynamische Pseudoklassen, Geschwisterselektoren, allgemeine Variablenvererbung, Transparenz und Animationen fehlen. Formularfelder, Bilder und große Überschriften haben eigene Zeichenwege. Das Verbergen von Text ist keine Zugriffskontrolle.

## Test

Nach dem Kernel-Build im Verzeichnis `Kernel` starten.

~~~sh
python3 -Bu test_css.py
python3 -Bu test_layout.py
python3 -Bu test_forms.py
~~~

Die drei Tests starten jeweils einen ARM64-Gast mit temporärem Laufwerk und lokalem HTTP-Dienst. Sie prüfen die gezeichneten Pixel, die Reihenfolge externer Stile, gzip, abgewiesene MIME-Typen, das Regellimit, die Spaltenbreiten und Zeilenabstände, die Linkziele nach einem Tabwechsel und die Neuanordnung beim Verkleinern des Fensters. Mit `python3 -Bu test_layout.py --screen layout.ppm` lässt sich das Beispiel als unveränderter Gastbildschirm speichern. Die Tests benötigen kein Konto und keine öffentliche Website.

Zur Einordnung dienen die W3C-Spezifikationen zu [Selektoren](https://www.w3.org/TR/selectors-4/), [Kaskade](https://www.w3.org/TR/css-cascade-5/), [Farben](https://www.w3.org/TR/css-color-4/) und [Medienabfragen](https://www.w3.org/TR/mediaqueries-4/).
