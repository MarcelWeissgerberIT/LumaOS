# CSS in Zunder 0.10.4

Zunder stellt Text in Zeilen dar. Die Seite kann Farbe, Ausrichtung, Hervorhebungen, Sichtbarkeit und Leerraum dieser Zeilen beeinflussen. Schon ein lokales HTML-Dokument kann eingebettete Regeln und Inline-Stile verwenden.

## Ein Beispiel

~~~html
<style>
  :root { --ink: #143142; --paper: rgb(91% 96% 100%); }
  main > .card p[data-state="ok"] {
    color: var(--ink);
    background-color: var(--paper);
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
</main>
~~~

Beim Ändern der Fenstergröße prüft Zunder die Breite erneut. Ab 720 Pixeln steht die Meldung mittig. Auch im schmalen Fenster bleiben Farben und Fettschrift erhalten.

## Externe Stile laden

Auf einer geladenen Webseite fordert **Strg+S** bis zu vier über `<link rel="stylesheet">` referenzierte Stylesheets derselben Herkunft an. Pro Tab sind insgesamt 32 KiB für den entpackten CSS-Text reserviert. Zugelassen sind `text/css` und Link-Medien ohne Einschränkung oder mit `screen` bzw. `all`. Für die Kaskade zählt die Position des Links im Dokument. Beim Zurückwechseln in einen geöffneten Tab verwendet Zunder die geladenen Daten erneut. CSS selbst löst keine weiteren Netzabrufe aus. `@import`, externe Schriften und Hintergrundbilder bleiben unberücksichtigt.

## Umfang

| Bereich | Unterstützt |
| --- | --- |
| Selektoren | Tag, Stern, ID, mehrere Klassen, Attributpräsenz, exakte Attributwerte, explizite HTML-Wurzel, Nachfahren, direkte Kinder und durch Kommas getrennte Alternativen |
| Kaskade | Vorrang je Eigenschaft durch `!important`, danach Inline-Stil, Spezifität und Reihenfolge im Dokument. Eine verborgene Elternzeile verbirgt auch ihren Textinhalt einschließlich untergeordneter Textzeilen. |
| Farben | Vorder- und Hintergrund als drei oder sechs Hexziffern, ganzzahlige RGB-Kanäle oder Prozente, Komma- und Leerzeichensyntax, gebräuchliche Farbnamen. Zusätzliche Alpha-Werte nur bei voller Deckkraft. |
| Farbvariablen | Bis zu 16 direkt gesetzte Farben in einem eigenständigen `:root`-Block auf oberster Ebene. Eine Regel sieht die zuvor definierten Werte. `var(--name, #abc)` kann auf eine feste Farbe zurückfallen. |
| Text | Links, mittig oder rechts, Unterstreichung, normale oder fette Schrift ab Gewicht 600, normaler oder vorformatierter Leerraum. `b`, `strong`, `u` und `pre` erhalten passende Vorgaben. |
| Medien | `screen`, `all`, `min-width` und `max-width` mit ganzen Pixelzahlen, verknüpft durch `and`. Bis zu drei verschachtelte Medienblöcke. |

Die Auswertung erfolgt im Rust-Code der Browser-App in EL0. Zwei getrennte Speicherseiten enthalten den Index, die Regelwerte und bis zu 24 offene Elemente. Maximal 96 unterstützte Selektoren mit jeweils bis zu 160 Byte und sechs Teilselektoren gelangen in den Index. Zunder sortiert sie beim Einlesen stabil nach Spezifität. Beim Zeichnen vergleicht es Kandidaten mit den noch offenen Elementen. Klassen und IDs unterscheiden Groß- und Kleinschreibung. Tag- und Attributnamen werden im ASCII-Bereich unabhängig davon verglichen.

Zunder implementiert einen Ausschnitt von CSS. Unterschiedlich gestaltete Textteile können einen Zeilenwechsel auslösen. Hintergrundfarben füllen die Textzeile. `display: none` blendet Text aus. Angaben wie `flex` oder `grid` können den Text wieder einblenden, erzeugen aber kein eigenes Layout. Boxmodell, dynamische Pseudoklassen, Geschwisterselektoren, allgemeine Variablenvererbung, Transparenz und Animationen fehlen. Formularfelder, Bilder und große Überschriften haben eigene Zeichenwege. Das Verbergen von Text ist keine Zugriffskontrolle.

## Test

Nach dem Kernel-Build im Verzeichnis `Kernel` starten.

~~~sh
python3 -Bu test_css.py
~~~

Der Test startet einen ARM64-Gast mit temporärem Laufwerk und einem lokalen HTTP-Dienst. Er prüft die tatsächlich gezeichneten Pixel, die Reihenfolge externer Stile, gzip, abgewiesene MIME-Typen, das Regellimit und den Tab-Wechsel. Er benötigt kein Konto und keine öffentliche Website.

Zur Einordnung dienen die W3C-Spezifikationen zu [Selektoren](https://www.w3.org/TR/selectors-4/), [Kaskade](https://www.w3.org/TR/css-cascade-5/), [Farben](https://www.w3.org/TR/css-color-4/) und [Medienabfragen](https://www.w3.org/TR/mediaqueries-4/).
