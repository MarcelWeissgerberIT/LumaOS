# LumaOS 0.7 · VirtIO-Netz und HTTP

Der Desktop startet standardmäßig ohne virtuelles Netzwerkgerät. Lokale Browserseiten und HTML-Dateien aus LumaFS bleiben offline verfügbar. Für einen Abruf im virtuellen Ethernet den Desktop im Verzeichnis `Kernel` mit der Netzwerkoption starten.

```sh
python3 desktop.py --network
```

**F9** öffnet den Textbrowser. Eine vollständige Adresse der Form `http://hostname:port/pfad` eingeben und mit **Enter** oder **Los** bestätigen. Ohne Portangabe verwendet der Client Port 80. Eine Zahl wie `10.0.2.2` ist ebenfalls als Ziel möglich. Der Browser überträgt den Pfad und die Suchparameter. Der Teil ab `#` bleibt lokal.

**HTTP ist unverschlüsselt.** Keine Zugangsdaten, privaten Inhalte oder geheimen Links eingeben. Der Gast prüft keine Serveridentität. QEMUs virtuelles Netzwerk kann auch Dienste auf dem Host und im lokalen Netz erreichen. Die Netzwerkoption beim nächsten Start weglassen, um wieder offline zu arbeiten.

## Lokalen Abruf ausprobieren

Für einen reproduzierbaren Test reicht ein Rechner mit QEMU und Python 3. Nach dem Build im Verzeichnis `Kernel` ausführen.

```sh
python3 test_network.py
```

Der [Test](test_network.py) startet selbst einen kleinen HTTP-Server mit fest vorgegebenen Testantworten. Er lauscht nur auf `127.0.0.1` an einem freien Port und gibt keine Dateien des Rechners frei. Der Gast erreicht ihn über `10.0.2.2`. Der Test benötigt keine persönlichen Dateien oder Passphrasen. Er beendet die Testgäste und den Server automatisch.

Für einen manuellen Test kann der folgende Befehl eine einzelne Beispielseite im ersten Terminal bereitstellen. Mit **Strg+C** den Server nach dem Test beenden.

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

Im zweiten Terminal den Desktop wie oben starten und in **Web** die Adresse `http://10.0.2.2:8080/` aufrufen. Für die Textkonsole stattdessen `python3 launch.py --network --monitor` verwenden. Im Monitor die Taste `f` drücken und nach `URL>` die Adresse mit Enter bestätigen. Der Monitor gibt Status und Nutzlänge hexadezimal aus. `0xc8` entspricht HTTP 200.

## Wie der Gast eine Seite abruft

Die [Browser-App](apps/browser.rs) läuft im eigenen EL0-Adressraum. Der [Browserdienst](browser.rs) vermittelt den Abruf. Der [Netzwerkclient](net.rs) läuft auf CPU 0 im Kernel. QEMU stellt das virtuelle Gerät und die Weiterleitung bereit. Das Erstellen und Verarbeiten der Pakete bis einschließlich HTTP übernimmt der Gast.

1. Der [VirtIO-Treiber](virtio.rs) richtet zwei getrennte Ringe mit jeweils 32 Deskriptoren ein. Der [Ethernet-Treiber](net/link.rs) nutzt Queue 0 für den Empfang und Queue 1 zum Senden. Alle DMA-Puffer liegen im privilegierten Gast-RAM. Beschrieben ist das Geräteprotokoll in [VirtIO 1.3, Abschnitt 5.1](https://docs.oasis-open.org/virtio/virtio/v1.3/virtio-v1.3.html).
2. Der Gast verwendet die [Standardadressen des QEMU-User-Netzes](https://www.qemu.org/docs/master/system/devices/net.html). Seine IPv4-Adresse ist `10.0.2.15/24`, das Gateway `10.0.2.2` und der DNS-Server `10.0.2.3`. ARP ermittelt die Adresse des nächsten Geräts. Es gibt keinen DHCP-Client.
3. Bei einem Hostnamen stellt der [DNS-Client](net/dns.rs) eine IPv4-Anfrage über UDP. Er prüft Absender, Port, Anfragekennung und Frage. Komprimierte Namen folgen [RFC 1035, Abschnitt 4.1.4](https://www.rfc-editor.org/rfc/rfc1035.html#section-4.1.4). Höchstens 32 Rückverweise je Name und acht Alias-Schritte sind zulässig. Die Zieladresse muss in derselben Antwort enthalten sein.
4. Der [TCP-Client](net/tcp.rs) übernimmt Verbindungsaufbau, Segmentgrenzen, Bestätigungen, begrenzte Wiederholungen und Verbindungsabbau. Er prüft Sequenznummern und Prüfsummen. Eine Lücke bestätigt er bis zum letzten zusammenhängenden Byte. Der Client beschränkt sich auf einen synchronen Abruf und implementiert eine Teilmenge von [RFC 9293](https://www.rfc-editor.org/rfc/rfc9293.html).
5. Der [HTTP-Client](net/http.rs) sendet einen GET mit `Connection: close` und `Accept-Encoding: identity`. Er verarbeitet Antworten mit Längenfeld, begrenzter Chunk-Kodierung oder einem Verbindungsende als Abschluss. Die Regeln für die Nachrichtenlänge stehen in [RFC 9112, Abschnitte 6 und 7](https://www.rfc-editor.org/rfc/rfc9112.html#section-6). Erst nach einer vollständigen Antwort mit Status 200 erhält der Browser den Inhalt.

## Umfang und Grenzen

| Eigenschaft | Unterstützung |
|---|---|
| URL | HTTP, bis 512 druckbare ASCII-Zeichen, ohne Benutzerinformationen |
| Nachrichtenkopf | bis 8192 Bytes |
| Seiteninhalt | bis 8192 Bytes nach Entfernen der Chunk-Kodierung |
| Antwort auf der Leitung | bis 65.535 Bytes einschließlich Kopf und Chunk-Rahmen |
| Netzwerk | Ein VirtIO-Netzgerät, IPv4, Ethernet ohne VLAN, keine IP-Fragmentierung |
| Abrufe | Ein GET zur Zeit, keine Hintergrundabrufe, keine automatischen Weiterleitungen |
| Nicht unterstützt | HTTPS, IPv6, Cookies, HTTP-Authentifizierung, komprimierte Antworten, Skripte und Nachladen von Medien |

Während ein synchroner Abruf läuft, kann die Oberfläche kurz warten. Die Auflösung der Ethernet-Adresse, DNS, Verbindungsaufbau und Empfang haben getrennte Zeitgrenzen. Das virtuelle Ethernet setzt keinen physischen Ethernet- oder WLAN-Adapter direkt in Betrieb.

| Status im Kernel | Bedeutung |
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
| 100 bis 599 | HTTP-Status des Servers |

## Getestete Fälle

Der Loopback-Test prüft den Offline-Start, einen normalen Aufruf, die Trennung von Anfrage und Fragment, Chunk-Kodierung mit Zusatzfeldern, einen Abschluss durch Verbindungsende, eine leere Seite und eine Seite mit genau 8192 Bytes. Zu große, fehlerhafte, unvollständige und komprimierte Antworten werden abgewiesen. Auf eine Weiterleitung folgt keine zweite Anfrage.

Der zweite Test verbindet QEMU über ein lokales Socketpaar mit einer synthetischen Gegenstelle. Dafür gibt es keinen Weg zum öffentlichen Netz. Er prüft eine komprimierte DNS-Antwort mit Alias, eine unzulässige Rückreferenz, das Routing zu einer Adresse außerhalb des Gastsubnetzes, einen abgewiesenen Verbindungsaufbau, ein verlorenes erstes SYN, eine kleine maximale Segmentgröße, eine fehlerhafte Prüfsumme, doppelte, überlappende und vertauschte Segmente sowie den Überlauf einer 32-Bit-Sequenznummer. Der Test umfasst keine öffentlichen Webseiten.
