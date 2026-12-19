# HTTPS im LumaOS-Testnetz

LumaOS 0.8 kann eine kleine HTML-Seite von einem vorher festgelegten HTTPS-Server laden. Das Netzwerk ist beim normalen Start aus. Für den Test arbeiten der [TLS-Client](net/tls.rs), der [TCP-Treiber](net/tcp.rs) und der [HTTP-Parser](net/http.rs) im ARM64-Gast. Es gibt keinen HTTPS-Proxy auf dem Entwicklungsrechner.

**Experimenteller Stand.** Verwende nur Testdaten. Die Implementierung hat keine unabhängige Sicherheitsprüfung durchlaufen. Sie besitzt keinen öffentlichen Zertifikatsspeicher. Wer ein Serverzertifikat hinterlegt, muss dessen Herkunft und Zuordnung vorab über einen vertrauenswürdigen Weg prüfen. Das gilt auch beim Erneuern eines abgelaufenen Zertifikats.

## Einen Dienst festlegen

Im Verzeichnis `Kernel` ein einzelnes **öffentliches Serverzertifikat** im Format PEM oder DER übergeben. Aus dem Gast ist ein lokaler Testdienst am Loopback des QEMU-Hosts über `10.0.2.2` erreichbar. In diesem Beispiel muss das Zertifikat diese IP-Adresse als IP-Eintrag im Subject Alternative Name (SAN) enthalten. Der angegebene Port ist Teil der Freigabe. Der private Schlüssel verbleibt auf dem Server.

```sh
python3 -B desktop.py --network --tls-host 10.0.2.2:8443 --tls-cert /pfad/zum/server.pem
```

Mit **F9** Web öffnen, `https://10.0.2.2:8443/` eingeben und Enter drücken. Nach einem erfolgreichen Abruf erscheint `HTTPS 200  /  TLS 1.3 geprueft`. [JavaScript](JavaScript.md) bleibt bis zu einer Freigabe mit F7 deaktiviert. Für das Terminal dieselben Optionen an `python3 -B launch.py --monitor` übergeben und mit `f` eine Adresse eingeben.

Der Pin bindet nur HTTPS an das gewählte Ziel. **Ein separat eingegebener HTTP-Aufruf bleibt möglich und ist unverschlüsselt.** Der Netzwerkmodus schaltet keine Firewall für andere Adressen ein. Bei DNS-Namen sind Namensauflösung und der Servername im Verbindungsaufbau sichtbar. Der Browser wechselt bei einem TLS-Fehler nicht selbstständig auf HTTP.

## Automatischer Test ohne eigenen Server

```sh
sh build.sh
python3 -B test_https.py
```

[Der Test](test_https.py) erzeugt kurzlebige Testzertifikate mit `openssl req` und startet mit `node:tls` eine unabhängige Gegenstelle auf `127.0.0.1` an einem freien Port. Dafür müssen `openssl` mit `-addext` und Node.js mit TLS 1.3 auf dem Entwicklungsrechner verfügbar sein. Beide Werkzeuge dienen nur dem Test und werden nicht in LumaOS eingebunden. Der Test verwendet einen eigenen temporären Datenträger.

- Zwei Abrufe prüfen getrennte Sitzungen. Die Antwortteile kommen in mehreren Schreibvorgängen. Die zweite Seite hat kein Längenfeld und erfordert ein authentifiziertes `close_notify`.
- Ein abweichender Port, ein falscher SAN, ein anderes Zertifikat und Testzeiten vor oder nach der Gültigkeit dürfen keinen HTTP-Aufruf beim Server auslösen. Die Hostuhr bleibt unverändert.
- Im Desktop lädt der Browser eine Vergleichsseite und eine interaktive Seite. Der Test vergleicht nach F7 und einem Mausklick den Bildschirminhalt mit den erwarteten Textzeilen. Die Gegenstelle protokolliert ausschließlich die vier erwarteten GET-Anfragen der Tests.

## Unterstütztes Profil

| Bereich | Umfang |
|---|---|
| Transport | [VirtIO-Ethernet und IPv4](Netzwerk.md), eine HTTP/1.1-Anfrage je Verbindung, höchstens 8.192 Byte Dokumentinhalt |
| Protokoll | [TLS 1.3](https://www.rfc-editor.org/rfc/rfc8446.html) mit `TLS_CHACHA20_POLY1305_SHA256`, ohne Sitzungswiederaufnahme, 0-RTT oder Protokollwechsel |
| Schlüssel | [X25519](net/tls/x25519.rs) nach [RFC 7748](https://www.rfc-editor.org/rfc/rfc7748.html), [HMAC und HKDF](net/tls/hash.rs) nach [RFC 5869](https://www.rfc-editor.org/rfc/rfc5869.html), [ChaCha20-Poly1305](crypto.rs) nach [RFC 8439](https://www.rfc-editor.org/rfc/rfc8439.html) |
| Servernachweis | Exaktes DER-Blatt bis 8.192 Byte, RSA-Schlüssel mit 2.048 Bit und Exponent 65.537. [CertificateVerify](net/tls/cert.rs) mit [RSA-PSS](https://www.rfc-editor.org/rfc/rfc8017.html) und SHA-256 sowie ein gültiges Finished sind vor dem GET erforderlich. |
| Zertifikatsprofil | Teilmenge von [X.509](https://www.rfc-editor.org/rfc/rfc5280.html) mit Gültigkeitsintervall und [Namensprüfung](https://www.rfc-editor.org/rfc/rfc9525.html) über exakten DNS- oder IPv4-SAN. Keine Wildcards oder Rückfälle auf den Common Name. Key Usage und Extended Key Usage müssen, soweit vorhanden, Signaturen und Serverauthentifizierung erlauben. |
| Vertrauensgrenze | Der Pin ist die Vertrauensgrundlage. Keine Prüfung einer öffentlichen Zertifikatskette, der Ausstellersignatur oder von Widerrufen. Der [Starter](launch.py) liefert die UTC-Startzeit und 32 Zufallsbytes aus dem Host. Der Gast zählt die Zeit mit dem ARM-Timer weiter. |

Die TLS-Daten beginnen im privaten Kernelbereich bei `0xc9000000`. Der Startwert kommt über eine Pipe und bleibt getrennt vom öffentlichen Zertifikatsabbild. Bei aktivierter Option laufen vor dem ersten Abruf Selbsttests für SHA-256 und X25519. Der Gast leitet für jeden Aufbau getrennte Werte für Zufallsfeld, privaten Schlüssel und nächsten Startwert ab. Nach dem Aufruf leert er den TLS-Arbeitsbereich. Die Startumgebung einschließlich des Emulators bleibt vertrauenswürdig vorausgesetzt.

| Status im Kernelmonitor | Bedeutung |
|---|---|
| `0xa` | Ziel, Port, Zertifikatsprofil oder Zeit passen nicht zur Freigabe. |
| `0xb` | Der TLS-Aufbau oder die Prüfung der Datensätze ist fehlgeschlagen. |
| `0xc` | Der serielle WLAN-Pfad unterstützt in diesem Stand nur HTTP. |
