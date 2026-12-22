# HTTPS mit Zunder · LumaOS 0.10.10

[Deutsch](#deutsch) · [English](#english) · [Zunder](Browser.md) · [Netzwerk](Netzwerk.md) · [Sitzungen](Sessions.md)

## Deutsch

Zunder prüft Zertifikatsketten im ARM64-Gast. Für unterstützte Webseiten genügen ein Netzwerkzugang und die [14 mitgelieferten Stammzertifikate](net/Roots.md). Der [TCP-Treiber](net/tcp.rs), der [TLS-Client](net/tls.rs) und der [HTTP-Parser](net/http.rs) laufen in LumaOS. Der Host stellt die Netzwerkverbindung bereit. Er terminiert die TLS-Verbindung nicht.

**Experimenteller Stand.** Verwende nur Testdaten. Die Implementierung hat keine unabhängige Sicherheitsprüfung durchlaufen. Sie prüft weder Widerrufe über CRL oder OCSP noch Certificate Transparency. Die begrenzte Auswahl an Stammzertifikaten, Signaturverfahren und Verschlüsselungsverfahren schließt einen Teil der Webseiten aus.

## Eine öffentliche Seite öffnen

Im Verzeichnis `Kernel` den Gast mit Netzwerk starten.

```sh
sh build.sh
python3 -B desktop.py --network
```

1. **F9** öffnet Zunder. Bei einem Start mit vorbereitetem, aber deaktiviertem Netzwerk in Zunder zuerst die Verbindung aktivieren.
2. **Strg+L** wählt die Adresszeile aus. `example.org` eingeben und **Enter** drücken. Zunder ergänzt auf dem Desktop `https://`.
3. Nach erfolgreicher Prüfung erscheint **HTTPS geprüft** oder **HTTPS / Zertifikat geprüft**. Während des Ladens bleiben die übrigen Fenster bedienbar. **Esc** bricht den Abruf ab.

Für den Kernelmonitor `python3 -B launch.py --monitor --network` aufrufen, **f** drücken und die vollständige Adresse `https://example.org/` eingeben. Die Meldung `BROWSER TLS1.3 CA PASS` bestätigt den TLS-Aufbau über ein Stammzertifikat. Der HTTP-Status folgt separat. Beispielsweise bedeutet `0xc8` HTTP 200. Auch ein Server mit gültigem Zertifikat kann eine Umleitung oder einen Fehler liefern. Bei GET folgt Zunder keiner Umleitung.

**Datenschutz.** DNS-Abfrage, Zieladresse und Servername im TLS-Verbindungsaufbau bleiben sichtbar. Zunder wechselt bei einem TLS-Fehler nicht selbstständig auf HTTP. Eine ausdrücklich eingegebene `http://`-Adresse ist unverschlüsselt.

## Nachgeladene Inhalte und Formulare

Beim Öffnen einer Adresse fordert Zunder zunächst nur das Dokument an. Die HTTPS-Antwort kann schon [Cookies](Sessions.md) setzen. Im Desktop entscheidest du über weitere Abrufe.

- **Strg+S** lädt bis zu vier [Stylesheets](CSS.md) mit zusammen höchstens 32 KiB nach dem Entpacken.
- Mit **F8** oder einem Klick auf einen aktiven Bildplatzhalter lädt Zunder bis zu vier [Bilder](Image.md) der Seite.
- **F7** erlaubt [JavaScript](JavaScript.md) für dieses Dokument. Bis zu vier externe klassische Skripte mit insgesamt höchstens 64 KiB nach dem Entpacken können geladen werden. Jeder `fetch` erfordert einen bestätigten HTTPS-GET oder -POST an dieselbe Herkunft.
- Bei [GET-Formularen](Forms.md) zeigt der Browser vor dem Absenden die Zieladresse. Erst nach der Bestätigung über **Enter** oder **Los** geht die Anfrage an den Server. Auch bei HTTPS bleiben Suchbegriffe Teil der URL. Sie können im Verlauf und in Serverprotokollen auftauchen. Keine persönlichen Daten eingeben.
- Bei [POST-Formularen](Forms.md) zeigt der Browser das Ziel ohne die eingegebenen Werte an. **Senden** oder **Enter** bestätigt den POST. Mit der **Rücktaste** verwirfst du die Eingaben.

Für diese Anfragen müssen HTTPS, Hostname und effektiver Port mit der Seite übereinstimmen. Ein zweiter freigegebener Dienst mit einem anderen Port zählt als andere Herkunft. Der [Ladedienst](browser/loader.rs) vergleicht die Ziele für POST, Stylesheets, Bilder und Skripte mit der gespeicherten Dokumentadresse. Jede HTTPS-Anfrage durchläuft einen neuen TLS-Verbindungsaufbau mit derselben Zertifikatsprüfung. Status 200 und ein unterstützter Medientyp sind für Stylesheets, Bilder und externe Skripte erforderlich. Die HTTPS-Anzeige sagt nichts über die Vertrauenswürdigkeit des Seiteninhalts aus.

## Weiterleitungen bei Dokumenten

Beim Aufruf einer HTTPS-Seite akzeptiert die [Navigation](browser/navigation.rs) die Statuscodes 301, 302, 303, 307 und 308. Der Gast löst relative Ziele auf, prüft jede Verbindung erneut und wählt die Cookies für das jeweilige Ziel aus. Das endgültige Dokument erhält die zuletzt geprüfte Adresse als Grundlage für Ressourcen und Formulare. Der Auftrag bleibt über **Esc** abbrechbar. Nach fünf Weiterleitungen, bei wiederholten Zielen oder beim Wechsel auf HTTP endet er mit einer Fehlermeldung. Führt der Wechsel zu einer fremden Herkunft mit URL-Parametern, kommt bei 302 oder 303 nur der getrennte [OAuth-Dialog](OAuth.md) infrage.

Das betrifft GET-Aufrufe von Dokumenten im Desktop. `fetch`, Bilder, Stylesheets und externe Skripte folgen weiterhin keinen Weiterleitungen. [Lokale Tests](test_zunder_redirects.py) prüfen sowohl zulässige Wege als auch abgelehnte Ziele.

## Anmeldung mit einem Testkonto

Ein POST über [Fetch](JavaScript.md) benötigt eine eigene Bestätigung, ist auf 1.024 Byte begrenzt und folgt keiner Weiterleitung. Bei einem klassischen Formular über geprüftes HTTPS kodiert der Gast bis zu 4.096 Byte als `application/x-www-form-urlencoded`. Auf eine Antwort mit **302** oder **303** darf genau ein GET derselben Herkunft folgen. Zulässig sind ein Pfad ab dem Serverstamm oder eine vollständige HTTPS-Adresse. Der Gast sendet den POST-Inhalt dabei kein zweites Mal. Andere Hosts und Ports bleiben bei gewöhnlichen Formularen gesperrt. Für [OAuth](OAuth.md) gelten zusätzliche Zielprüfungen. HTTP bleibt gesperrt.

Der [Sitzungsspeicher](net/session.rs) hält bis zu 24 Cookies im Kernel-RAM. Er prüft für jede Anfrage HTTPS, Host, Port und Pfad. Auch die vom Benutzer freigegebenen CSS-, Bild- und Skriptanfragen können passende Cookies enthalten. Die JavaScript-Teilmenge kann weder die Cookies noch Formularwerte lesen. Der Kernelmonitor und der HTTP-Pfad verwenden keine Cookies.

Zum Beenden einer Sitzung zuerst die Abmeldefunktion der Website nutzen. **Strg+K** löscht die Cookies für alle Tabs und bricht laufende Anfragen ab. Beim Trennen des Gastnetzes oder Schließen des Browserfensters leert Zunder den Cookie-Speicher ebenfalls. Bereits geladene Inhalte können sichtbar bleiben. Eine serverseitige Sitzung endet durch das lokale Löschen nicht zwangsläufig.

## Einen Dienst festlegen

Für eigene Testdienste lässt sich beim Start das öffentliche Serverzertifikat hinterlegen. Prüfe die Herkunft, den Namen und das Zertifikat vorher auf einem vertrauenswürdigen Weg. Nach einem Zertifikatswechsel ist eine neue Zuordnung erforderlich.

Mit dem ersten Pin gilt für HTTPS ausschließlich die Liste zugeordneter Server. Es gibt keinen Rückfall auf die öffentliche Liste der Stammzertifikate. Die Liste schränkt separate HTTP-Abrufe nicht ein.

Im Verzeichnis `Kernel` ein einzelnes **öffentliches Serverzertifikat** im Format PEM oder DER übergeben. Aus dem Gast ist ein lokaler Testdienst am Loopback des QEMU-Hosts über `10.0.2.2` erreichbar. In diesem Beispiel muss das Zertifikat diese IP-Adresse als IP-Eintrag im Subject Alternative Name (SAN) enthalten. Der angegebene Port ist Teil der Freigabe. Der private Schlüssel verbleibt auf dem Server.

```sh
python3 -B desktop.py --network --tls-host 10.0.2.2:8443 --tls-cert /pfad/zum/server.pem
```

Mit **F9** Zunder öffnen, `https://10.0.2.2:8443/` eingeben und Enter drücken. Im Kernelmonitor bestätigt `BROWSER TLS1.3 PIN PASS` die Prüfung per Pin.

## Mehrere Dienste in Tabs verwenden

Mit `--tls-pin HOST[:PORT]=DATEI` je Dienst ein öffentliches Zertifikat zuordnen. Das folgende Beispiel setzt zwei getrennte lokale Testdienste mit eigenen Zertifikaten für die IP-Adresse `10.0.2.2` voraus.

```sh
python3 -B desktop.py --network \
  --tls-pin 10.0.2.2:8443=/pfad/zum/ersten.pem \
  --tls-pin 10.0.2.2:9443=/pfad/zum/zweiten.der
```

Mit **F9** die Seite `https://10.0.2.2:8443/` laden, dann **Strg+T** drücken und `https://10.0.2.2:9443/` öffnen. Durch Anklicken des ersten Tabs zur ersten Seite zurückkehren. Die Freigaben gelten für alle Tabs bis zum Ende dieser VM. Vor jedem neuen HTTPS-Abruf wählt der Gast anhand von Host und Port genau einen Eintrag. Ein unbekanntes Ziel wird vor der DNS-Abfrage abgelehnt. Ein falsches Serverzertifikat führt zum Abbruch, auch wenn es bei einem anderen Ziel hinterlegt ist.

Ohne Port gilt 443. Groß- und Kleinschreibung im Hostnamen unterscheiden keine Ziele. Doppelte Zuordnungen oder ein neuntes Ziel verhindern den Start. Die bisherige Kombination `--tls-host` und `--tls-cert` kann gemeinsam mit `--tls-pin` verwendet werden und zählt als ein Ziel. Zum Freischalten des Netzwerks ist `--network` oder [`--mac-wifi`](Mac-WLAN.md) erforderlich.

## Automatische Tests

```sh
sh build.sh
python3 -B test_zunder_tls.py
python3 -B test_https.py
python3 -B test_zunder_login.py
```

Diese Tests benötigen keinen Internetzugang. Sie erstellen einen temporären Datenträger und kurzlebige Testzertifikate. Auf dem Entwicklungsrechner müssen `openssl` mit `-addext` und Node.js mit TLS 1.3 verfügbar sein. Die Testserver laufen auf `127.0.0.1` an freien Ports. Beide Werkzeuge dienen nur dem Test und werden nicht in LumaOS eingebunden.

[Der Test für Zertifikatsketten](test_zunder_tls.py) prüft alle drei RSA-Schlüssellängen und alle drei Ausstellersignaturen. Nur die beiden gültigen Ketten dürfen einen GET auslösen. Der Test umfasst einen unbekannten Stamm mit gleichem Namen, fehlende Zwischenzertifikate, falsche Namen oder Berechtigungen, überschrittene Pfadlänge, kritische Erweiterungen und Must-Staple.

[Der Pin-Test](test_https.py) prüft die Einschränkung auf einzeln freigegebene Dienste.

- Im Kernelmonitor lädt der Gast die Ziele an Position eins und acht, lehnt einen unbekannten Port ab und wechselt zurück zum ersten Ziel. Ein weiterer Start vertauscht beide Zertifikate. Die Serverprotokolle dürfen nur die drei freigegebenen GET-Anfragen enthalten.
- Zwei Abrufe mit einem einzelnen Pin prüfen getrennte Sitzungen. Die Antwortteile kommen in mehreren Schreibvorgängen. Die zweite Seite hat kein Längenfeld und erfordert ein authentifiziertes `close_notify`.
- Ein abweichender Port, ein falscher SAN, ein anderes Zertifikat und Testzeiten vor oder nach der Gültigkeit dürfen keinen HTTP-Aufruf beim Server auslösen. Die Hostuhr bleibt unverändert.
- Auf dem Desktop lädt der Browser eine Vergleichsseite, prüft einen zweiten Dienst in einem neuen Tab, lehnt einen unbekannten Port ab und lädt nach dem Tabwechsel die interaktive Seite vom ersten Dienst. Der Test vergleicht nach F7 und einem Mausklick den Bildschirminhalt mit den erwarteten Textzeilen. Anschließend lädt der Gast eine weitere HTTPS-Seite. Erst nach **F7** fordert er die externe Datei `/code.js` über TLS an. Der Test vergleicht die neue Textausgabe und prüft beide Serverprotokolle auf die erwarteten GET-Anfragen.

Der [Anmeldetest](test_zunder_login.py) verwendet ein lokales Testkonto und zwei TLS-Dienste. Er prüft maskierte Eingaben, eine abgelehnte Anmeldung, den bestätigten POST mit verstecktem Feld, ein Sitzungscookie, den folgenden GET nach 303 sowie authentifizierte CSS- und JavaScript-Abrufe. Weitere Fälle decken Port- und Pfadgrenzen, die Einschränkung durch `SameSite=Strict`, Abmeldung, eine abgelehnte 302-Weiterleitung zu einer anderen Herkunft, **Strg+K**, Netztrennung und eine auf mehrere Pakete verteilte Anfrage ab. Das Testprogramm prüft das serielle Protokoll auf ausgewählte Testwerte.

Der [kombinierte Seitentest](test_zunder_assets.py) prüft Bilder, externe Skripte, gzip, Formularbestätigung und Abbruch getrennt davon über lokales HTTP.

Für einen zusätzlichen [Desktop-Test mit Internetzugriff](test_zunder.py) `python3 -B test_zunder.py --public` ausführen. Er ruft `https://example.org/` und `https://www.rfc-editor.org/robots.txt` ab und erwartet in beiden Fällen die Prüfung per Stammzertifikat und HTTP 200. Die Erreichbarkeit und die Zertifikatsketten der Gegenstellen können sich ändern.

## Unterstütztes Profil

| Bereich | Umfang |
|---|---|
| Transport | [VirtIO-Ethernet und IPv4](Netzwerk.md), eine HTTP/1.1-Anfrage je Verbindung, höchstens 256 KiB pro HTTP-Antwortkörper vor dem Entpacken. Beim Entpacken eines einzelnen gzip-Elements darf ein Dokument auf dem Desktop bis zu 1 MiB erreichen. Die Textkonsole fordert unkomprimierte Daten an. |
| Protokoll | [TLS 1.3](https://www.rfc-editor.org/rfc/rfc8446.html) mit `TLS_CHACHA20_POLY1305_SHA256`, ohne Sitzungswiederaufnahme, 0-RTT oder Protokollwechsel |
| Schlüssel | [X25519](net/tls/x25519.rs) nach [RFC 7748](https://www.rfc-editor.org/rfc/rfc7748.html), [HMAC und HKDF](net/tls/hash.rs) nach [RFC 5869](https://www.rfc-editor.org/rfc/rfc5869.html), [ChaCha20-Poly1305](crypto.rs) nach [RFC 8439](https://www.rfc-editor.org/rfc/rfc8439.html) |
| Servernachweis | [CertificateVerify](net/tls/rsa.rs) mit [RSA-PSS](https://www.rfc-editor.org/rfc/rfc8017.html) und SHA-256 sowie ein gültiges Finished sind vor der HTTP-Anfrage erforderlich. |
| Öffentliche Zertifikatskette | Blatt und bis zu drei geordnete Zwischenzertifikate. Die Prüfung endet an einem lokalen Stammzertifikat. Jedes DER-Zertifikat darf bis zu 8.192 Byte belegen. RSA mit 2.048, 3.072 oder 4.096 Bit und Exponent 65.537. Ausstellersignaturen mit PKCS#1 v1.5 und SHA-256, SHA-384 oder SHA-512. Kein ECDSA und kein Nachladen fehlender Zertifikate. |
| Zertifikatsprüfung | [Teilmenge von X.509](net/tls/cert.rs) nach [RFC 5280](https://www.rfc-editor.org/rfc/rfc5280.html). Prüfung von Gültigkeit, Ausstellername, Signatur, CA-Berechtigung, Pfadlänge und Schlüsselverwendung. Nicht unterstützte kritische Erweiterungen, Namens- und Richtlinienbeschränkungen und [TLS Feature](https://www.rfc-editor.org/rfc/rfc7633.html) führen zum Abbruch. |
| [Namensprüfung](https://www.rfc-editor.org/rfc/rfc9525.html) | DNS- oder IPv4-SAN für den ursprünglich eingegebenen Host. Im öffentlichen Modus darf `*` genau ein vollständiges linkes DNS-Label vor einem mindestens zweiteiligen Suffix ersetzen. Kein Rückgriff auf den Common Name. |
| Pin | Exaktes, lokal festgelegtes Blatt mit 2.048-Bit-RSA und exaktem SAN. Die Prüfung von Zeitraum, Schlüsselverwendung und Servernachweis bleibt aktiv. Das hinterlegte Blatt selbst begründet das Vertrauen. Seine Ausstellersignatur wird nicht geprüft. |

Der [Starter](launch.py) liefert die UTC-Startzeit und 32 Zufallsbytes aus dem Host. Der Gast zählt die Zeit mit dem ARM-Timer weiter. Die Startumgebung einschließlich des Emulators und die Uhrzeit müssen vertrauenswürdig sein. Der Startwert kommt über eine Pipe und bleibt getrennt vom öffentlichen Zertifikatsabbild. Vor dem ersten Abruf laufen Selbsttests für SHA-256, SHA-384, SHA-512 und X25519. Der Gast leitet für jeden Aufbau getrennte Werte für Zufallsfeld, privaten Schlüssel und nächsten Startwert ab. Nach dem Aufruf leert er den TLS-Arbeitsbereich.

Die TLS-Daten beginnen im privaten Kernelbereich bei `0xc9000000`. Die Pin-Tabelle belegt ab `0xc9020000` einen Kopf von 16 Byte und höchstens acht Einträge zu je 12.288 Byte. Alternativ liest der Gast ab `0xc9040000` die Stammzertifikate in einem Bereich von höchstens 2 MiB. Das Format `LUMA_CA1` enthält den UTC-Zeitstempel und die Anzahl der Zertifikate. Jedem DER-Eintrag geht die Länge voraus, danach folgt eine Auffüllung auf acht Byte. Alle Zahlen sind 64 Bit breit und in Little Endian gespeichert. Ab `0xc9240000` verwendet die lokale SHA-256-Prüfung einen separaten Arbeitsbereich, damit sie pausierte Browser-Verbindungen nicht verändert.

| Status im Kernelmonitor | Bedeutung |
|---|---|
| `0xa` | TLS ist nicht aktiv oder Ziel, Port, Zertifikatsprofil oder Zeit passen nicht zum Pin. |
| `0xb` | Der TLS-Aufbau, die Zertifikatskette oder die Prüfung der Datensätze ist fehlgeschlagen. |
| `0xc` | Der serielle WLAN-Pfad unterstützt in diesem Stand nur HTTP. |

## English

Start the desktop with `python3 -B desktop.py --network` in `Kernel`. Press **F9**, enter `example.org` and press **Enter**. The guest verifies TLS 1.3 using the [bundled roots](net/Roots.md) and a limited RSA certificate profile. A configured `--tls-pin HOST[:PORT]=FILE` switches the entire session to an exclusive list of up to eight pinned HTTPS targets. Pins do not restrict plain HTTP. Failed HTTPS requests never fall back to HTTP automatically.

The [OAuth flow](OAuth.md#english) verifies both the provider and the original application. Each `fetch` requires approval for a same-origin HTTPS GET or POST. The preview shows the entire POST payload before sending. Every HTTPS request opens a fresh TLS connection, including [stylesheets](CSS.md) requested with **Ctrl+S**, [images](Image.md) requested with **F8**, external [scripts](JavaScript.md) requested with **F7** and confirmed [forms](Forms.md). These targets must match the page's scheme, host and effective port. A response body can be up to 256 KiB before decompression. A desktop document can expand to 1 MiB with gzip.

Use test accounts only. GET fields are part of the URL and can appear in history and server logs. POST requires verified HTTPS and a separate confirmation. It accepts up to 4,096 bytes of URL-encoded fields. For forms, only a 302 or 303 following that confirmed POST can trigger a single same-origin GET. Ordinary HTTPS document GETs follow up to five HTTPS redirects with separate certificate checks. Cross-origin queries are restricted to the OAuth flow. The browser never resends the form body on that GET.

Up to 24 [cookies](Sessions.md) are shared across tabs in memory. Matching HTTPS requests may carry cookies, including requests for stylesheets, images and scripts. JavaScript has no access to cookies or form values. Use the website's logout first. **Ctrl+K** clears all local cookies and cancels pending requests. Loaded pages may remain visible. DNS and the TLS server name remain visible on the network. The client lacks revocation checks and independent review.

After building, `python3 -B test_zunder_tls.py` checks certificate chains and `python3 -B test_https.py` checks pins and guest rendering of inline and external JavaScript over TLS. Run `python3 -B test_zunder_login.py` for the confirmed form, session cookie, 303, authenticated CSS and script, logout and isolation checks. All three use local test servers.
