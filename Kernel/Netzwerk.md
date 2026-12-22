# LumaOS 0.10.2 · VirtIO-Netz, HTTP und HTTPS

Die Mac-App stellt im Finder ein virtuelles Netzwerkgerät bereit. Erst **F9 → Internet aktivieren** erlaubt Anfragen für die aktuelle Sitzung. Beim Quellstart ohne Optionen fehlt der Adapter. Die internen Seiten von [Zunder](Browser.md) und lokale HTML-Dateien aus [LumaFS](LumaFS.md) bleiben nutzbar. Die folgenden Befehle gelten im Verzeichnis `Kernel`.

| Start | Verfügbare Abrufe |
|---|---|
| `python3 desktop.py` | Nur lokale Inhalte |
| `python3 desktop.py --mac-wifi` | Gastnetz über die beim Start geprüfte [WLAN-Route des Macs](Mac-WLAN.md) |
| `python3 desktop.py --zunder` | HTTP und HTTPS nach Freigabe in Zunder |
| `python3 desktop.py --network` | HTTP und HTTPS über VirtIO-Ethernet ab Start |
| `python3 desktop.py --network --tls-host 10.0.2.2:8443 --tls-cert ./server.pem` | HTTP sowie HTTPS für genau das vorgegebene Ziel über VirtIO-Ethernet |
| `python3 desktop.py --wifi-serial /dev/cu.usbserial-ESP32` | HTTP über ein externes ESP32-Modul mit ESP-AT. Den Gerätepfad anpassen. |

**F9** öffnet Web. Die vollständige Adresse eingeben und mit **Enter** oder **Los** bestätigen. Für den Kernelmonitor `python3 launch.py --monitor` mit denselben Netzwerkoptionen starten. Dort **f** drücken und nach `URL>` die Adresse mit Enter bestätigen.

`--zunder`, `--network`, `--mac-wifi` und `--wifi-serial` schließen sich aus. Auch der Dateiimport und -export über den Starter erfordern einen getrennten Start ohne Netzwerk. Um wieder offline zu arbeiten, die Netzwerkoptionen beim nächsten Start weglassen.

## Verbindung wählen

**HTTP** verwendet ohne Portangabe Port 80. Die Verbindung ist unverschlüsselt und prüft keine Serveridentität. Keine Zugangsdaten oder privaten Inhalte übertragen. QEMUs virtuelles Netzwerk kann auch Dienste auf dem Host und im lokalen Netz erreichen.

**HTTPS** verwendet standardmäßig Port 443. Bei VirtIO prüft der Gast unterstützte Zertifikatsketten gegen die [mitgelieferten Wurzeln](net/Roots.md). Wer eigene Serverzertifikate angibt, wechselt für die ganze Sitzung zur ausschließlichen Zertifikatsbindung. Für den Beispielbefehl oben muss auf dem Host bereits ein passender TLS-Server für `https://10.0.2.2:8443/` laufen. Der [Starter](launch.py) akzeptiert mit `--network` oder `--mac-wifi` bis zu acht Zuordnungen über `--tls-pin HOST[:PORT]=DATEI`. Für ein Ziel kann auch das bisherige Paar `--tls-host HOST[:PORT]` und `--tls-cert DATEI` verwendet werden. Als Datei dient das vorab geprüfte öffentliche Serverzertifikat in DER- oder PEM-Form. Der Gast prüft das konfigurierte Ziel und das Zertifikat bereits vor der Namensauflösung. Beim Verbindungsaufbau muss der Server genau dieses Zertifikat vorlegen und den zugehörigen Schlüssel nachweisen. In diesem Modus bleiben die Stammzertifikate ungenutzt. Einzelheiten und Einschränkungen stehen unter [HTTPS mit TLS 1.3](HTTPS.md).

Der Zertifikatseintrag gilt nur für HTTPS. Er beschränkt HTTP-Abrufe nicht auf diesen Host. Ein HTTPS-Fehler führt zum Abbruch. Ein ausdrücklich bestätigter HTTP-Link wird weiterhin im Klartext geladen. Die Namensauflösung über DNS bleibt auch bei HTTPS unverschlüsselt.

**WLAN** nutzt den zweiten seriellen Anschluss und ein [ESP-AT-Modul](wifi/README.md). Der Starter fragt Netzname und Kennwort verdeckt ab. Das Modul übernimmt Funk, WLAN-Anmeldung, DHCP, DNS und TCP. Der [WLAN-Client](wifi/http.rs) sendet HTTP/1.0 und unterstützt weder TLS noch Chunk-Kodierung. Ein HTTPS-Ziel wird bei bestehender WLAN-Verbindung mit Status 12 abgelehnt. Mit **F12** im Desktop oder **0** im Monitor die Verbindung vor dem Beenden trennen. Die interne WLAN-Hardware des Hostrechners wird über diesen Anschluss nicht angesteuert.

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

Im zweiten Terminal `python3 desktop.py --network` starten und in **Web** die Adresse `http://10.0.2.2:8080/` aufrufen. Alternativ `python3 launch.py --network --monitor` verwenden. Der Monitor gibt Status und Nutzlänge hexadezimal aus. `0xc8` entspricht HTTP 200.

## Wie der Gast eine Seite über VirtIO abruft

Die [Browser-App](apps/browser.rs) läuft im eigenen EL0-Adressraum. Der [Browserdienst](browser.rs) vermittelt den Abruf. Der [Netzwerkclient](net.rs) läuft auf CPU 0 im Kernel. QEMU stellt das virtuelle Gerät und die Weiterleitung bereit. Das Erstellen und Verarbeiten der Pakete bis einschließlich TLS und HTTP übernimmt der Gast.

1. Der [VirtIO-Treiber](virtio.rs) richtet zwei getrennte Ringe mit jeweils 32 Deskriptoren ein. Der [Ethernet-Treiber](net/link.rs) nutzt Queue 0 für den Empfang und Queue 1 zum Senden. Alle DMA-Puffer liegen im privilegierten Gast-RAM. Beschrieben ist das Geräteprotokoll in [VirtIO 1.3, Abschnitt 5.1](https://docs.oasis-open.org/virtio/virtio/v1.3/virtio-v1.3.html).
2. Der Gast verwendet die [Standardadressen des QEMU-User-Netzes](https://www.qemu.org/docs/master/system/devices/net.html). Seine IPv4-Adresse ist `10.0.2.15/24`, das Gateway `10.0.2.2` und der DNS-Server `10.0.2.3`. ARP ermittelt die Adresse des nächsten Geräts. Es gibt keinen DHCP-Client.
3. Bei einem Hostnamen stellt der [DNS-Client](net/dns.rs) eine IPv4-Anfrage über UDP. Er prüft Absender, Port, Anfragekennung und Frage. Komprimierte Namen folgen [RFC 1035, Abschnitt 4.1.4](https://www.rfc-editor.org/rfc/rfc1035.html#section-4.1.4). Höchstens 32 Rückverweise je Name und acht Alias-Schritte sind zulässig. Die Zieladresse muss in derselben Antwort enthalten sein.
4. Der [TCP-Client](net/tcp.rs) übernimmt Verbindungsaufbau, Segmentgrenzen, Bestätigungen, begrenzte Wiederholungen und Verbindungsabbau. Er prüft Sequenznummern und Prüfsummen. Eine Lücke bestätigt er bis zum letzten zusammenhängenden Byte. Der Client beschränkt sich auf einen synchronen Abruf und implementiert eine Teilmenge von [RFC 9293](https://www.rfc-editor.org/rfc/rfc9293.html).
5. Bei HTTPS baut der [TLS-Client](net/tls.rs) für den einzelnen Abruf eine neue TLS-1.3-Verbindung auf. Er gleicht das Blattzertifikat mit der Vorgabe ab und prüft die Signatur des Servers. Erst nach erfolgreichem Verbindungsaufbau wird der HTTP-Abruf übertragen.
6. Der [HTTP-Client](net/http.rs) sendet einen GET mit `Connection: close` und `Accept-Encoding: identity`. Er verarbeitet Antworten mit Längenfeld, begrenzter Chunk-Kodierung oder einem Verbindungsende als Abschluss. Im letzten Fall verlangt TLS eine authentifizierte Abschlussmeldung `close_notify`. Die Regeln für die Nachrichtenlänge stehen in [RFC 9112, Abschnitte 6 und 7](https://www.rfc-editor.org/rfc/rfc9112.html#section-6). Erst nach einer vollständigen Antwort mit Status 200 übergibt dieser Client den Inhalt an Web.

## Umfang und Grenzen

| Eigenschaft | VirtIO-Ethernet |
|---|---|
| URL | `http://` und `https://`, bis 512 Byte, druckbares ASCII ohne Leerzeichen und Benutzerinformationen |
| Ziel | DNS-Name oder IPv4-Adresse, optionaler Port von 1 bis 65.535. Pfad und Suchparameter werden übertragen. Der Teil ab `#` bleibt lokal. |
| HTTP-Kopf | Bis 8.192 Byte |
| Dokument | Bis 65.536 Byte nach Entfernen der Chunk-Kodierung |
| Empfangspuffer | Bis 131.072 Byte für die HTTP-Nachricht einschließlich Kopf und Chunk-Rahmen. Bei HTTPS zählen die entschlüsselten HTTP-Daten. |
| Netzwerk | Ein VirtIO-Netzgerät, IPv4, Ethernet ohne VLAN, keine IP-Fragmentierung |
| Abrufe | Ein aktiver GET, drei Auftragsplätze, keine automatischen Weiterleitungen oder Unteranfragen |
| Nicht unterstützt | IPv6, Cookies, HTTP-Authentifizierung, komprimierte Antworten und Nachladen von Medien |

Der [Ladedienst](browser/loader.rs) gibt die Kontrolle während einer Anfrage immer wieder an den Desktop zurück. Die Textkonsole wartet synchron. Die Auflösung der Ethernet-Adresse, DNS, Verbindungsaufbau und Empfang haben getrennte Zeitgrenzen. Die Anzeige einer Seite aktiviert keine Skripte. **F7** gibt im Desktop den [JavaScript-Interpreter](JavaScript.md) nur für das aktuelle Dokument frei. Skripte haben keinen Netzwerkzugriff. Beim Neuladen und beim Wechsel zu einer anderen Seite ist die Freigabe wieder aus.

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

Der [Netzwerktest](test_network.py) prüft den Offline-Start, einen normalen Aufruf, die Trennung von Anfrage und Fragment, Chunk-Kodierung mit Zusatzfeldern, einen Abschluss durch Verbindungsende, eine leere Seite und eine Seite mit genau 65.536 Byte. Zu große, fehlerhafte, unvollständige und komprimierte Antworten werden abgewiesen. Auf eine Weiterleitung folgt keine zweite Anfrage.

Ein zweiter Teil verbindet QEMU über ein lokales Socketpaar mit einer synthetischen Gegenstelle. Dafür gibt es keinen Weg zum öffentlichen Netz. Er prüft eine komprimierte DNS-Antwort mit Alias, eine unzulässige Rückreferenz, das Routing zu einer Adresse außerhalb des Gastsubnetzes, einen abgewiesenen Verbindungsaufbau, ein verlorenes erstes SYN, eine kleine maximale Segmentgröße, eine fehlerhafte Prüfsumme, doppelte, überlappende und vertauschte Segmente sowie den Überlauf einer 32-Bit-Sequenznummer.

Der [HTTPS-Test](test_https.py) verwendet lokale TLS-Server mit temporären Zertifikaten und prüft unter anderem die Bindung an Host, Port, Zertifikat und Gültigkeitszeitraum. Der [WLAN-Test](test_wlan.py) nutzt ein simuliertes ESP-AT-Modul am virtuellen seriellen Anschluss. Diese Tests benötigen weder eine öffentliche Website noch ein physisches Funknetz.
