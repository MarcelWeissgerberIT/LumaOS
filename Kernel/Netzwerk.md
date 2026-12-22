# LumaOS 0.10.11 · VirtIO-Netz, HTTP und HTTPS

[Deutsch](#deutsch) · [English](#english) · [Zunder](Browser.md) · [HTTPS](HTTPS.md) · [Sitzungen](Sessions.md)

## Deutsch

Die Mac-App stellt im Finder ein virtuelles Netzwerkgerät bereit. Erst **F9 → Internet aktivieren** erlaubt Anfragen für die aktuelle Sitzung. Beim Quellstart ohne Optionen fehlt der Adapter. Die internen Seiten von [Zunder](Browser.md) und lokale HTML-Dateien aus [LumaFS](LumaFS.md) bleiben nutzbar. Die folgenden Befehle gelten im Verzeichnis `Kernel`.

| Start | Verfügbare Abrufe |
|---|---|
| `python3 desktop.py` | Nur lokale Inhalte |
| `python3 desktop.py --mac-wifi` | Gastnetz über die beim Start geprüfte [WLAN-Route des Macs](Mac-WLAN.md) |
| `python3 desktop.py --zunder` | HTTP und HTTPS nach Freigabe in Zunder |
| `python3 desktop.py --network` | HTTP und HTTPS über VirtIO-Ethernet ab Start |
| `python3 desktop.py --network --tls-host 10.0.2.2:8443 --tls-cert ./server.pem` | HTTP sowie HTTPS für genau das vorgegebene Ziel über VirtIO-Ethernet |
| `python3 desktop.py --wifi-serial /dev/cu.usbserial-ESP32` | HTTP über ein externes ESP32-Modul mit ESP-AT. Den Gerätepfad anpassen. |

**F9** öffnet Zunder. Die vollständige Adresse eingeben und mit **Enter** oder **Los** bestätigen. Für den Kernelmonitor `python3 launch.py --monitor` mit denselben Netzwerkoptionen starten. Dort **f** drücken und nach `URL>` die Adresse mit Enter bestätigen.

`--zunder`, `--network`, `--mac-wifi` und `--wifi-serial` schließen sich aus. Auch der Dateiimport und -export über den Starter erfordern einen getrennten Start ohne Netzwerk. Um wieder offline zu arbeiten, die Netzwerkoptionen beim nächsten Start weglassen.

## Verbindung wählen

**HTTP** verwendet ohne Portangabe Port 80. Die Verbindung ist unverschlüsselt und prüft keine Serveridentität. Keine Zugangsdaten oder privaten Inhalte übertragen. QEMUs virtuelles Netzwerk kann auch Dienste auf dem Host und im lokalen Netz erreichen.

**HTTPS** verwendet standardmäßig Port 443. Bei VirtIO prüft der Gast unterstützte Zertifikatsketten gegen die [mitgelieferten Wurzeln](net/Roots.md). Wer eigene Serverzertifikate angibt, wechselt für die ganze Sitzung zur ausschließlichen Zertifikatsbindung. Für den Beispielbefehl oben muss auf dem Host bereits ein passender TLS-Server für `https://10.0.2.2:8443/` laufen. Der [Starter](launch.py) akzeptiert mit `--network` oder `--mac-wifi` bis zu acht Zuordnungen über `--tls-pin HOST[:PORT]=DATEI`. Für ein Ziel kann auch das bisherige Paar `--tls-host HOST[:PORT]` und `--tls-cert DATEI` verwendet werden. Als Datei dient das vorab geprüfte öffentliche Serverzertifikat in DER- oder PEM-Form. Der Gast prüft das konfigurierte Ziel und das Zertifikat bereits vor der Namensauflösung. Beim Verbindungsaufbau muss der Server genau dieses Zertifikat vorlegen und den zugehörigen Schlüssel nachweisen. In diesem Modus bleiben die Stammzertifikate ungenutzt. Einzelheiten und Einschränkungen stehen unter [HTTPS mit TLS 1.3](HTTPS.md).

Der Zertifikatseintrag gilt nur für HTTPS. Er beschränkt HTTP-Abrufe nicht auf diesen Host. Ein HTTPS-Fehler führt zum Abbruch. Ein ausdrücklich bestätigter HTTP-Link wird weiterhin im Klartext geladen. Die Namensauflösung über DNS bleibt auch bei HTTPS unverschlüsselt.

**WLAN** nutzt den zweiten seriellen Anschluss und ein [ESP-AT-Modul](wifi/README.md). Der Starter fragt Netzname und Kennwort verdeckt ab. Das Modul übernimmt Funk, WLAN-Anmeldung, DHCP, DNS und TCP. Der [WLAN-Client](wifi/http.rs) sendet HTTP/1.0 und verarbeitet höchstens 64 KiB einschließlich des Antwortkopfs. TLS, POST, Cookies, Chunk-Kodierung, gzip und das Nachladen von Stylesheets, Bildern und Skriptdateien stehen hier nicht zur Verfügung. Ein HTTPS-Ziel wird bei bestehender WLAN-Verbindung mit Status 12 abgelehnt. Mit **F12** im Desktop oder **0** im Monitor die Verbindung vor dem Beenden trennen. Die interne WLAN-Hardware des Hostrechners wird über diesen Anschluss nicht angesteuert.

## Lokalen Abruf ausprobieren

Nach dem [Build](README.md) startet `python3 test_network.py` einen temporären HTTP-Server mit fest vorgegebenen Testantworten. Er lauscht nur auf `127.0.0.1` an einem freien Port und gibt keine Dateien des Rechners frei. Der Gast erreicht ihn über `10.0.2.2`. Der Test benötigt keine persönlichen Dateien oder Passphrasen. Er beendet die Testgäste und den Server automatisch.

Für einen manuellen HTTP-Test im ersten Terminal einen eigenen Server starten. Mit **Strg+C** den Server nach dem Test beenden.

```sh
python3 - <<'PY'
from http.server import BaseHTTPRequestHandler, HTTPServer

class Seite(BaseHTTPRequestHandler):
    def do_GET(self):
        inhalt = b"<h1>Hallo LumaOS</h1><p>Diese Seite kommt vom lokalen Rechner.</p>"
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(inhalt)))
        self.end_headers()
        self.wfile.write(inhalt)

with HTTPServer(("127.0.0.1", 8080), Seite) as server:
    server.serve_forever()
PY
```

Im zweiten Terminal `python3 desktop.py --network` starten und in **Zunder** die Adresse `http://10.0.2.2:8080/` aufrufen. Alternativ `python3 launch.py --network --monitor` verwenden. Der Monitor gibt Status und Nutzlänge hexadezimal aus. `0xc8` entspricht HTTP 200.

## Wie der Gast eine Seite über VirtIO abruft

Die [Browser-App](apps/browser.rs) läuft im eigenen EL0-Adressraum. Der [Browserdienst](browser.rs) vermittelt den Abruf. Der [Netzwerkclient](net.rs) läuft auf CPU 0 im Kernel. QEMU stellt das virtuelle Gerät und die Weiterleitung bereit. Das Erstellen und Verarbeiten der Pakete bis einschließlich TLS und HTTP übernimmt der Gast.

1. Der [VirtIO-Treiber](virtio.rs) richtet zwei getrennte Ringe mit jeweils 32 Deskriptoren ein. Der [Ethernet-Treiber](net/link.rs) nutzt Queue 0 für den Empfang und Queue 1 zum Senden. Alle DMA-Puffer liegen im privilegierten Gast-RAM. Beschrieben ist das Geräteprotokoll in [VirtIO 1.3, Abschnitt 5.1](https://docs.oasis-open.org/virtio/virtio/v1.3/virtio-v1.3.html). Nach einer Unterbrechung für die Desktopanzeige prüft der Treiber zuerst, ob das Gerät den Sendepuffer bereits zurückgegeben hat. Nur bei ausbleibender oder fehlerhafter Bestätigung setzt der Treiber das Gerät zurück.
2. Der Gast verwendet die [Standardadressen des QEMU-User-Netzes](https://www.qemu.org/docs/master/system/devices/net.html). Seine IPv4-Adresse ist `10.0.2.15/24`, das Gateway `10.0.2.2` und der DNS-Server `10.0.2.3`. ARP ermittelt die Adresse des nächsten Geräts. Es gibt keinen DHCP-Client.
3. Bei einem Hostnamen stellt der [DNS-Client](net/dns.rs) eine IPv4-Anfrage über UDP. Er prüft Absender, Port, Anfragekennung und Frage. Komprimierte Namen folgen [RFC 1035, Abschnitt 4.1.4](https://www.rfc-editor.org/rfc/rfc1035.html#section-4.1.4). Höchstens 32 Rückverweise je Name und acht Alias-Schritte sind zulässig. Die Zieladresse muss in derselben Antwort enthalten sein.
4. Der [TCP-Client](net/tcp.rs) übernimmt Verbindungsaufbau, Segmentgrenzen, Bestätigungen, begrenzte Wiederholungen und Verbindungsabbau. Er prüft Sequenznummern und Prüfsummen. Eine Lücke bestätigt er bis zum letzten zusammenhängenden Byte. Der Client beschränkt sich auf einen synchronen Abruf und implementiert eine Teilmenge von [RFC 9293](https://www.rfc-editor.org/rfc/rfc9293.html).
5. Bei HTTPS baut der [TLS-Client](net/tls.rs) für den einzelnen Abruf eine neue TLS-1.3-Verbindung auf. Er prüft die Zertifikatskette oder das vorgegebene Blattzertifikat sowie die Signatur des Servers. Erst nach erfolgreichem Verbindungsaufbau wird der HTTP-Abruf übertragen.
6. Der [HTTP-Client](net/http.rs) sendet pro Verbindung eine HTTP/1.1-Anfrage mit `Connection: close`. Ein bestätigtes HTTPS-Formular kann POST verwenden. Alle übrigen Abrufe nutzen GET. Der Desktop bietet `Accept-Encoding: gzip, identity` an, der Kernelmonitor nur `identity`. Er verarbeitet Antworten mit Längenfeld, begrenzter Chunk-Kodierung oder einem Verbindungsende als Abschluss. Im letzten Fall verlangt TLS eine authentifizierte Abschlussmeldung `close_notify`. Die Regeln für die Nachrichtenlänge stehen in [RFC 9112, Abschnitte 6 und 7](https://www.rfc-editor.org/rfc/rfc9112.html#section-6). Nach einer vollständigen Antwort mit Status 200 übergibt der Client den Inhalt an Zunder. Der Browserprozess entpackt [gzip-Daten](Image.md#komprimierte-daten) im eigenen Adressraum. Fehlerhafte Prüfsummen oder übergroße Ausgaben führen zur Ablehnung des Inhalts, auch wenn der Server Status 200 geliefert hat.

## Umfang und Grenzen

| Eigenschaft | VirtIO-Ethernet |
|---|---|
| URL | `http://` und `https://`, bis 512 Byte (private [OAuth-Weiterleitungen](OAuth.md) bis 2.048 Byte), druckbares ASCII ohne Leerzeichen und Benutzerinformationen |
| Ziel | DNS-Name oder IPv4-Adresse, optionaler Port von 1 bis 65.535. Pfad und Suchparameter werden übertragen. Der Teil ab `#` bleibt lokal. |
| HTTP-Antwortkopf | Bis 16.384 Byte |
| Dokument | Bis 262.144 Byte nach Entfernen der Chunk-Kodierung und höchstens 262.144 Byte nach dem Entpacken von gzip |
| Empfangspuffer | Bis 524.288 Byte für die HTTP-Nachricht einschließlich Kopf und Chunk-Rahmen. Bei HTTPS zählen die entschlüsselten HTTP-Daten. |
| Netzwerk | Ein VirtIO-Netzgerät, IPv4, Ethernet ohne VLAN, keine IP-Fragmentierung |
| Abrufe | Eine aktive Anfrage, drei Auftragsplätze. Stylesheets, Bilder und externe Skripte nur nach Freigabe. |
| Formulare | GET über HTTP oder HTTPS. POST nur im Desktop über geprüftes HTTPS mit bis zu 4.096 Byte kodierten Daten. |
| Sitzung | Höchstens 24 Cookies im Arbeitsspeicher für alle Tabs zusammen. Nur HTTPS auf dem Desktop. |
| Fetch | Bestätigtes GET oder POST an dieselbe HTTPS-Herkunft. POST bis 1.024 Byte mit festgelegtem Inhaltstyp. Keine Weiterleitung. |
| Weiterleitung | [HTTPS-Dokumente](browser/navigation.rs) per GET folgen höchstens fünf HTTPS-Zielen. Bei fremder Herkunft mit Abfrageparametern greift ausschließlich die OAuth-Prüfung. Nach bestätigtem Formular-POST bei Status 302 oder 303 einmal per GET an dieselbe Herkunft. Separater [OAuth-Ablauf](OAuth.md) mit geprüften Zielen. |
| Nicht unterstützt | IPv6, HTTP-Basic-Authentifizierung, Datei-Uploads, Brotli und mehrere verkettete gzip-Elemente |

Der [Ladedienst](browser/loader.rs) gibt die Kontrolle während einer Anfrage immer wieder an den Desktop zurück. Die Textkonsole wartet synchron. Die Auflösung der Ethernet-Adresse, DNS, Verbindungsaufbau und Empfang haben getrennte Zeitgrenzen. Mit **Esc** oder **Stopp** brichst du im Desktop den aktuellen Auftrag ab. Der Server kann bereits gesendete Anfragen trotzdem erhalten haben.

## Welche Anfragen eine Seite auslöst

Beim Öffnen einer Adresse fordert Zunder zunächst nur das Dokument an. Die folgenden Aktionen betreffen das aktuelle Dokument und erlauben nur Ziele mit gleichem Protokoll, Host und effektivem Port. Der [Browser](apps/browser/assets/url.rs) löst relative Pfade gegen die geladene Adresse auf. Der Kernel prüft bei POST und bei externen Stylesheets, Bildern und Skripten zusätzlich die gespeicherte Herkunft.

| Aktion | Zusätzliche Anfragen |
|---|---|
| **Strg+S** oder Klick auf die CSS-Schaltfläche | Bis zu vier externe [Stylesheets](CSS.md) mit zusammen höchstens 32 KiB nach dem Entpacken. |
| **F8** oder Klick auf einen aktiven Bildplatzhalter | Die ersten vier zulässigen [Bildquellen](Image.md) der Seite. Erneutes **F8** startet einen neuen Abruf. |
| **F7** | Bis zu vier externe [JavaScript-Dateien](JavaScript.md) mit insgesamt bis zu 64 KiB nach dem Entpacken. Die Skriptausführung beginnt erst nach erfolgreichem Abruf. Jeder `fetch`-Aufruf benötigt eine eigene Freigabe für GET oder POST an dieselbe HTTPS-Herkunft. |
| [GET-Formular](Forms.md) | Erst **Enter** oder **Los** in der Vorschau löst die Anfrage aus. Die Werte werden Teil der URL. Keine vertraulichen Angaben eingeben. |
| [POST-Formular](Forms.md) | Erst **Senden** oder **Enter** in der Bestätigung übermittelt die Felder im Anfragekörper. Die Vorschau zeigt nur das Ziel. |

Der [HTTP-Parser](net/http.rs) prüft beim Nachladen den Medientyp. Stylesheets erfordern `text/css`. Bilder benötigen `image/png`, `image/jpeg`, `image/gif`, `image/bmp` oder `image/x-ms-bmp`. Für externe Skripte sind `text/javascript` und `application/javascript` vorgesehen. Zunder verarbeitet nur nicht leere Antworten mit Status 200 für diese Abrufe. Beim Neuladen oder Öffnen einer anderen Seite endet die Freigabe.

Die [Passkey-PIN](WebAuthn.md) bleibt im Gastkernel. WebAuthn gibt nach der Bestätigung nur die Antwort für den Dienst an Zunder zurück. Vor einem Fetch-POST zeigt Zunder Ziel und Inhalt zur Prüfung an.

Bei [Fetch](JavaScript.md) übernimmt der Kernel die Bytes des bestätigten POST in den privaten Auftrag. Nur der Kernel erzeugt die Kopfzeilen, einschließlich `Origin`, `Content-Type` und `Content-Length`. Die Antwort kann JSON oder Text enthalten. Der Browser stellt die Statuscodes 200, 201, 202 und 204 sowie 400, 401, 403, 404, 409, 422 und 500 für die Skriptauswertung bereit. Die bis zu 2.048 Byte langen [OAuth-Weiterleitungen](OAuth.md) bleiben im Kernel und sind von der 512-Byte-Adresszeile getrennt.

## Anmeldungen im Desktop

Zunder unterstützt [Sitzungen](Sessions.md) über geprüftes HTTPS. Der Browser kann schon bei der ersten Antwort Cookies erhalten. Der Kernel hält sie im Arbeitsspeicher und sendet passende Cookies nur über HTTPS an denselben Host und Port. Er berücksichtigt den Pfad und die Ablaufzeit. Auch separat freigegebene Abrufe von Stylesheets, Bildern und Skripten können Cookies mitführen. Der JavaScript-Interpreter kann keine Cookies oder Formularwerte lesen.

Der [HTTP-Client](net/http.rs) übermittelt bestätigte POST-Daten als `application/x-www-form-urlencoded`. Bei gewöhnlichen Formularen darf der Gast nach 302 oder 303 einen GET zur gleichen Herkunft ausführen. Er überträgt den Anfragekörper dabei kein zweites Mal und folgt keiner weiteren Weiterleitung. Verwende nur Testkonten. Melde dich auf der Website ab und lösche danach mit **Strg+K** die Cookies aller Tabs. Dieser Befehl bricht auch laufende Anfragen ab. Beim Trennen des Gastnetzes oder Schließen des Browserfensters werden die Cookies gelöscht.

## Status im Kernelmonitor

| Dezimal | Bedeutung |
|---|---|
| 0 | Noch keine Anfrage |
| 1 | Offline |
| 2 | Ungültige Adresse |
| 3 | Namensauflösung fehlgeschlagen |
| 4 | Verbindung fehlgeschlagen oder Zeitlimit erreicht |
| 5 | Ungültige oder unvollständige HTTP-Antwort |
| 6 | Größenlimit überschritten |
| 7 | Nicht unterstütztes Protokoll oder nicht unterstützte Kodierung |
| 8 | Interne Browserseite |
| 9 | Lokales HTML-Dokument aus LumaFS |
| 10 (`0xa`) | HTTPS-Ziel nicht eingerichtet, Host oder Port abweichend oder lokales Zertifikat für das Ziel ungültig |
| 11 (`0xb`) | TLS-Verbindung fehlgeschlagen, etwa bei einem abweichenden Serverzertifikat |
| 12 (`0xc`) | HTTPS über ESP-AT nicht verfügbar |
| 100 bis 599 | HTTP-Status des Servers |

## Prüfungen

Der [Netzwerktest](test_network.py) prüft den Offline-Start, einen normalen Aufruf, die Trennung von Anfrage und Fragment, Chunk-Kodierung mit Zusatzfeldern, einen Abschluss durch Verbindungsende, eine leere Seite und eine Seite mit genau 262.144 Byte. Der Kernelmonitor weist zu große, fehlerhafte, unvollständige und gzip-kodierte Antworten ab. Auf eine Weiterleitung folgt keine zweite Anfrage.

Ein zweiter Teil verbindet QEMU über ein lokales Socketpaar mit einer synthetischen Gegenstelle. Dafür gibt es keinen Weg zum öffentlichen Netz. Er prüft eine komprimierte DNS-Antwort mit Alias, eine unzulässige Rückreferenz, das Routing zu einer Adresse außerhalb des Gastsubnetzes, einen abgewiesenen Verbindungsaufbau, ein verlorenes erstes SYN, eine kleine maximale Segmentgröße, eine fehlerhafte Prüfsumme, doppelte, überlappende und vertauschte Segmente sowie den Überlauf einer 32-Bit-Sequenznummer.

Auf dem Desktop prüft [`test_zunder_assets.py`](test_zunder_assets.py) eine lokale Wetterseite mit gzip-kodiertem HTML, PNG und externem Skript. Der Test vergleicht Pixel im Gast sowie die angeforderten Pfade und prüft Formularbestätigung, JPEG, Transparenz, Herkunft, Medientyp, Abbruch, fehlerhafte gzip-Prüfsummen und Größenlimits. Nach dem Trennen und erneuten Freigeben des Internets prüft er auch den wiederholten Bildabruf. Weitere Tests prüfen [GET-Formulare](test_forms.py), [Skripte](test_javascript.py) und [Tabwechsel mit einem 256-KiB-Dokument](test_zunder.py).

[`test_css.py`](test_css.py) prüft den Abruf per **Strg+S**, die Reihenfolge der Stylesheets, die Kaskade und das Limit von 96 Selektoren. [`test_zunder_login.py`](test_zunder_login.py) prüft den bestätigten POST und die Cookie-Verarbeitung mit zwei lokalen TLS-Diensten. Die Fälle umfassen eine 303-Antwort, geschütztes CSS und JavaScript, den Wechsel des Ports, Abmeldung, eine gesperrte Weiterleitung, das Löschen der Cookies und eine große Anfrage über mehrere Pakete. Für die TLS-Tests dienen Node.js und OpenSSL als Werkzeuge auf dem Host.

Der [HTTPS-Test](test_https.py) verwendet lokale TLS-Server mit temporären Zertifikaten und prüft unter anderem die Bindung an Host, Port, Zertifikat und Gültigkeitszeitraum. Der [WLAN-Test](test_wlan.py) nutzt ein simuliertes ESP-AT-Modul am virtuellen seriellen Anschluss. Diese Tests benötigen weder eine öffentliche Website noch ein physisches Funknetz.

## English

From `Kernel`, use `python3 -B desktop.py --zunder` for a guest network adapter that stays offline until you select **F9 → Enable internet**. The `--network` option enables VirtIO networking at startup. A source launch without network options stays offline. The guest handles IPv4, DNS, TCP, HTTP and [TLS](HTTPS.md). QEMU provides the virtual network. Its host gateway is `10.0.2.2`.

Zunder sends one HTTP/1.1 request per connection. A desktop HTTPS document GET can follow up to five HTTPS redirects. Each target has its own TLS and cookie checks. Cross-origin redirects with queries must pass OAuth review. Three tab slots share one active transfer. The desktop accepts up to 256 KiB per HTTP response body before decompression. A gzip document can expand to 1 MiB. The kernel monitor accepts uncompressed responses only. The separate ESP-AT path uses HTTP/1.0 and allows up to 64 KiB including headers.

**Ctrl+S** requests up to four [stylesheets](CSS.md) totaling 32 KiB after decompression. **F8** requests up to four [images](Image.md). **F7** enables [scripts](JavaScript.md) and can request up to four external files totaling 64 KiB after decompression. The targets of these requests and of [forms](Forms.md) must match the document's scheme, host and effective port. **Esc** stops a pending transfer.

Keep private information out of GET query strings. Confirmed POST forms require verified HTTPS and accept up to 4,096 bytes of URL-encoded data. A 302 or 303 following a confirmed POST can trigger a single same-origin GET. [OAuth](OAuth.md#english) uses a separate, bounded navigation flow. The browser asks before each scripted HTTPS GET or POST. Fetch supports POST bodies up to 1,024 bytes and does not follow redirects. The kernel keeps up to 24 [cookies](Sessions.md) in memory, scoped to HTTPS host, port and path. **Ctrl+K** clears cookies across all tabs and cancels pending requests. Use test accounts only.

After building, run `python3 -B test_network.py` for monitor and transport checks. The desktop fixtures `test_zunder_assets.py`, `test_css.py` and `test_zunder_login.py` cover combined pages, external CSS and a local HTTPS session. These tests use no public websites.
