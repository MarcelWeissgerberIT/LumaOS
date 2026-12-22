# HTTPS mit Zunder · LumaOS 0.10.3

[Deutsch](#deutsch) · [English](#english) · [Zunder](Browser.md) · [Netzwerk](Netzwerk.md)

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

Für den Kernelmonitor `python3 -B launch.py --monitor --network` aufrufen, **f** drücken und die vollständige Adresse `https://example.org/` eingeben. Die Meldung `BROWSER TLS1.3 CA PASS` bestätigt den TLS-Aufbau über ein Stammzertifikat. Der HTTP-Status folgt separat. Beispielsweise bedeutet `0xc8` HTTP 200. Auch ein Server mit gültigem Zertifikat kann eine Umleitung oder einen Fehler liefern. Zunder folgt Umleitungen nicht automatisch.

**Datenschutz.** DNS-Abfrage, Zieladresse und Servername im TLS-Verbindungsaufbau bleiben sichtbar. Zunder wechselt bei einem TLS-Fehler nicht selbstständig auf HTTP. Eine ausdrücklich eingegebene `http://`-Adresse ist unverschlüsselt.

## Nachgeladene Inhalte und Suchanfragen

Eine geprüfte HTTPS-Seite öffnet zunächst nur das Dokument. Im Desktop entscheidest du getrennt über weitere Anfragen.

- Mit **F8** oder einem Klick auf einen aktiven Bildplatzhalter lädt Zunder bis zu vier [Bilder](Image.md) der Seite.
- **F7** erlaubt [JavaScript](JavaScript.md) für dieses Dokument. Bis zu vier externe klassische Skripte mit insgesamt höchstens 64 KiB nach dem Entpacken können geladen werden. Der Interpreter hat keine Schnittstelle für eigene Netzabrufe.
- Bei [GET-Formularen](Forms.md) zeigt der Browser vor dem Absenden die Zieladresse. Erst nach der Bestätigung über **Enter** oder **Los** geht die Anfrage an den Server. Auch bei HTTPS bleiben Suchbegriffe Teil der URL. Sie können im Verlauf und in Serverprotokollen auftauchen. Keine persönlichen Daten eingeben.

Für diese Anfragen müssen HTTPS, Hostname und effektiver Port mit der Seite übereinstimmen. Ein zweiter freigegebener Dienst mit einem anderen Port zählt als andere Herkunft. Der [Ladedienst](browser/loader.rs) vergleicht Bild- und Skriptziele mit der gespeicherten Dokumentadresse. Jede HTTPS-Anfrage durchläuft einen neuen TLS-Verbindungsaufbau mit derselben Zertifikatsprüfung. Status 200 und ein unterstützter Medientyp sind für Bilder und externe Skripte erforderlich. Die HTTPS-Anzeige sagt nichts über die Vertrauenswürdigkeit des Seiteninhalts aus.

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
```

Diese Tests benötigen keinen Internetzugang. Sie erstellen einen temporären Datenträger und kurzlebige Testzertifikate. Auf dem Entwicklungsrechner müssen `openssl` mit `-addext` und Node.js mit TLS 1.3 verfügbar sein. Die Testserver laufen auf `127.0.0.1` an freien Ports. Beide Werkzeuge dienen nur dem Test und werden nicht in LumaOS eingebunden.

[Der Test für Zertifikatsketten](test_zunder_tls.py) prüft alle drei RSA-Schlüssellängen und alle drei Ausstellersignaturen. Nur die beiden gültigen Ketten dürfen einen GET auslösen. Der Test umfasst einen unbekannten Stamm mit gleichem Namen, fehlende Zwischenzertifikate, falsche Namen oder Berechtigungen, überschrittene Pfadlänge, kritische Erweiterungen und Must-Staple.

[Der Pin-Test](test_https.py) prüft die Einschränkung auf einzeln freigegebene Dienste.

- Im Kernelmonitor lädt der Gast die Ziele an Position eins und acht, lehnt einen unbekannten Port ab und wechselt zurück zum ersten Ziel. Ein weiterer Start vertauscht beide Zertifikate. Die Serverprotokolle dürfen nur die drei freigegebenen GET-Anfragen enthalten.
- Zwei Abrufe mit einem einzelnen Pin prüfen getrennte Sitzungen. Die Antwortteile kommen in mehreren Schreibvorgängen. Die zweite Seite hat kein Längenfeld und erfordert ein authentifiziertes `close_notify`.
- Ein abweichender Port, ein falscher SAN, ein anderes Zertifikat und Testzeiten vor oder nach der Gültigkeit dürfen keinen HTTP-Aufruf beim Server auslösen. Die Hostuhr bleibt unverändert.
- Auf dem Desktop lädt der Browser eine Vergleichsseite, prüft einen zweiten Dienst in einem neuen Tab, lehnt einen unbekannten Port ab und lädt nach dem Tabwechsel die interaktive Seite vom ersten Dienst. Der Test vergleicht nach F7 und einem Mausklick den Bildschirminhalt mit den erwarteten Textzeilen. Anschließend lädt der Gast eine weitere HTTPS-Seite. Erst nach **F7** fordert er die externe Datei `/code.js` über TLS an. Der Test vergleicht die neue Textausgabe und prüft beide Serverprotokolle auf die erwarteten GET-Anfragen.

Der [kombinierte Seitentest](test_zunder_assets.py) prüft Bilder, externe Skripte, gzip, Formularbestätigung und Abbruch getrennt davon über lokales HTTP.

Für einen zusätzlichen [Desktop-Test mit Internetzugriff](test_zunder.py) `python3 -B test_zunder.py --public` ausführen. Er ruft `https://example.org/` und `https://www.rfc-editor.org/robots.txt` ab und erwartet in beiden Fällen die Prüfung per Stammzertifikat und HTTP 200. Die Erreichbarkeit und die Zertifikatsketten der Gegenstellen können sich ändern.

## Unterstütztes Profil

| Bereich | Umfang |
|---|---|
| Transport | [VirtIO-Ethernet und IPv4](Netzwerk.md), eine HTTP/1.1-Anfrage je Verbindung, höchstens 256 KiB Dokumentinhalt. Der Desktop akzeptiert ein einzelnes gzip-Element mit je maximal 256 KiB vor und nach dem Entpacken. Die Textkonsole fordert unkomprimierte Daten an. |
| Protokoll | [TLS 1.3](https://www.rfc-editor.org/rfc/rfc8446.html) mit `TLS_CHACHA20_POLY1305_SHA256`, ohne Sitzungswiederaufnahme, 0-RTT oder Protokollwechsel |
| Schlüssel | [X25519](net/tls/x25519.rs) nach [RFC 7748](https://www.rfc-editor.org/rfc/rfc7748.html), [HMAC und HKDF](net/tls/hash.rs) nach [RFC 5869](https://www.rfc-editor.org/rfc/rfc5869.html), [ChaCha20-Poly1305](crypto.rs) nach [RFC 8439](https://www.rfc-editor.org/rfc/rfc8439.html) |
| Servernachweis | [CertificateVerify](net/tls/rsa.rs) mit [RSA-PSS](https://www.rfc-editor.org/rfc/rfc8017.html) und SHA-256 sowie ein gültiges Finished sind vor dem GET erforderlich. |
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

Every HTTPS request opens a fresh TLS connection, including [images](Image.md) requested with **F8**, external [scripts](JavaScript.md) requested with **F7** and confirmed [GET forms](Forms.md). These targets must use the page's scheme, host and effective port. Documents can be up to 256 KiB before and after gzip decompression on the desktop. URLs can remain in history and on the server. DNS and the TLS server name remain visible. Use test data only. The client lacks revocation checks and independent review.

After building, `python3 -B test_zunder_tls.py` checks certificate chains and `python3 -B test_https.py` checks pins and guest rendering of inline and external JavaScript over TLS. Both run against local test servers. The separate `test_zunder_assets.py` fixture uses HTTP.
