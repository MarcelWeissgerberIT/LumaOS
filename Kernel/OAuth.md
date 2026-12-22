# OAuth-Anmeldung in Zunder 0.10.13

[English](#english) · [Browser bedienen](Browser.md) · [Sitzungen](Sessions.md)

Zunder unterstützt einen OAuth-2.0-Ablauf für Web-Apps mit eigenem Server. Der Browser öffnet die Anmeldeseite eines zweiten HTTPS-Dienstes. Der Server der Web-App tauscht den Autorisierungscode mit PKCE ein, liest das freigegebene Profil und richtet eine lokale Sitzung ein. OAuth regelt die Freigabe. Die Zuordnung zu einem Benutzerkonto ist Aufgabe der Web-App. Zunder prüft keine OpenID-Connect-ID-Tokens.

**Neu in 0.10.13** kann der Anbieter zwischen Anmeldung, Kontoauswahl und Zustimmung auch relative Ziele verwenden. Zunder löst Pfade und reine Abfragen innerhalb derselben HTTPS-Herkunft auf. Bei einem GET folgt er dort auch HTTP 301, 307 und 308. Ein bestätigtes Formular sendet er nur einmal. Die Anmeldung bei den öffentlichen Diensten bleibt offen. Verwende für Tests nur Wegwerfkonten. Eine unabhängige Sicherheitsprüfung steht aus.

## Anmeldung im Desktop

1. Öffne mit **F9** den Browser und aktiviere das Internet. Lade die HTTPS-Startadresse einer kompatiblen Web-App. Bei einem Anmeldeformular prüfst und bestätigst du zuerst die Anfrage an die App selbst.
2. Prüfe im Browserdialog **beide Adressen**. Der obere Dienst erhält deine Anmeldung. Zur unteren Adresse kehrt der Browser mit dem Ergebnis zurück. **Esc** bricht ab. Mit **Weiter** oder **Enter** öffnest du den Anbieter.
3. Wähle auf der Anbieterseite ein Konto oder melde dich an. Prüfe bei jedem [HTTPS-Formular](Forms.md) das Ziel und lies auf der Seite nach, welche Berechtigungen angefordert werden. Der Anbieter kann bei bestehender Sitzung direkt zur App zurückführen.
4. Nach erfolgreicher Anmeldung können bestätigte [Fetch-Aufrufe](JavaScript.md#daten-mit-fetch-laden) auf geschützte Inhalte derselben Web-App zugreifen. Zunder zeigt vor jedem Fetch die Adresse und bei [POST](JavaScript.md#daten-mit-post-senden) auch den Inhalt. **F7** allein sendet noch keine Fetch-Anfrage.
5. Melde dich bei der App und gegebenenfalls beim Anbieter ab. **Strg+K** löscht die lokalen Cookies aller Tabs und verwirft laufende Anmeldungen. Auf dem Server können Sitzungen bestehen bleiben.

![Freigabe mit Anbieter und Rücksprungadresse](../Desktop/Zunder-OAuth-Review.png)

## Google und GitHub

Die Profile in [providers.rs](browser/providers.rs) wählen anhand der exakten Autorisierungsadresse aus, welche Parameter Zunder zulässt. Der Name im Dialog bezeichnet den Zielserver. Er bestätigt weder die Identität des App-Betreibers noch die angeforderten Berechtigungen. Die folgenden Bilder zeigen den Freigabedialog mit Anfragen einer lokalen Test-App. Der Test bricht jeweils vor dem Aufruf des Anbieters ab.

| Google | GitHub |
| --- | --- |
| ![Google als Ziel im nativen Zunder-Dialog](../Desktop/Zunder-Google.png) | ![GitHub als Ziel im nativen Zunder-Dialog](../Desktop/Zunder-GitHub.png) |

- Für [Google OAuth für Webanwendungen](https://developers.google.com/identity/protocols/oauth2/web-server) erkennt Zunder `https://accounts.google.com/o/oauth2/v2/auth`. Zusätzlich zum Grundprofil prüft Zunder `access_type`, `include_granted_scopes`, `prompt`, `login_hint`, `hd` und die [Sprachauswahl](https://developers.google.com/identity/openid-connect/openid-connect) über `hl`, etwa `de-DE`. Die Kontovorauswahl erlaubt `hd=*`. Die Option `enable_granular_consent` akzeptiert `true` oder `false`. Für den Darstellungshinweis `display` sind `page`, `popup`, `touch` und `wap` möglich. Auch bei `popup` bleibt der Ablauf im selben Tab. Bei der Rückkehr dürfen auch `scope`, `authuser`, `prompt` und eine konkrete Domain in `hd` vorkommen. Falls `iss` vorliegt, muss der Wert `https://accounts.google.com` sein.
- Für die [Autorisierung von GitHub OAuth Apps](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps) erkennt Zunder `https://github.com/login/oauth/authorize`. Er erlaubt zusätzlich `allow_signup`, `login` und `prompt=select_account`. Nur bei GitHub darf `response_type` fehlen. Ein angegebener Wert muss `code` sein.
- Beide Profile erkennen auch den ausdrücklich angegebenen HTTPS-Standardport `:443`. Eine andere Portnummer wählt keines dieser Profile aus. Bei Google ist die [Rückgabe per URL-Abfrage](https://openid.net/specs/oauth-v2-multiple-response-types-1_0.html#ResponseModes) im Code-Ablauf bereits der Standard. Zunder akzeptiert auch Clients, die diesen Standard ausdrücklich als `response_mode=query` angeben. `fragment` und `form_post` bleiben ausgeschlossen.
- Für den Test bei den öffentlichen Diensten braucht die jeweilige Web-App eine eigene Registrierung mit passender HTTPS-Rücksprungadresse. Client-Geheimnisse und PKCE-Verifier bleiben beim Server der Web-App. Im Repository liegen keine Zugangsdaten für diesen Test. Es gibt keinen Umweg über den macOS-Browser.
- Noch zu prüfen sind Kontoauswahl, Anmeldung einschließlich möglicher weiterer Faktoren, Zustimmung oder Ablehnung, Code-Austausch, Profilanzeige und Abmeldung je Anbieter. Eine Seite kann an komplexen Skripten, zusätzlichen Diensten oder einem von Zunder nicht unterstützten Authentifizierungsverfahren scheitern. Die [WebAuthn-Unterstützung](WebAuthn.md) allein ermöglicht keine Anmeldung bei einem bestimmten Anbieter.

### Wann gilt eine öffentliche Anmeldung als geprüft?

Führe für jeden Anbieter einen eigenen Versuch mit einer registrierten Test-Web-App und einem Wegwerfkonto durch. Eine Freigabe lässt sich an diesen Schritten nachvollziehen.

1. Richte auf dem App-Server den passenden OAuth-Client und die exakt registrierte HTTPS-Rücksprungadresse ein. Nur der App-Server hält das Client-Geheimnis und den PKCE-Verifier.
2. Öffne in Zunder die Startseite der App, wähle den Anbieter und kontrolliere beide Ziele im Browserdialog. Lehne den ersten Versuch beim Anbieter ab und prüfe, dass die App keine Sitzung eröffnet.
3. Starte einen neuen Versuch und stimme zu. Prüfe, dass der Server den Code nur einmal einlöst und das erwartete Profil zuordnet. Halte nur den Erfolg oder Fehler pro Schritt fest. Codes, Cookies, Token und Kontodaten gehören in kein Testprotokoll.
4. Öffne eine geschützte Seite erneut. Melde dich anschließend bei der App ab und vergewissere dich, dass der Zugriff ohne neue Anmeldung nicht mehr möglich ist.

## Was die Web-App bereitstellen muss

Der [Browserdienst](browser/loader.rs) reserviert im Kernel einen zeitlich begrenzten Anmeldevorgang für das jeweilige Dokument. Der [Dialog](apps/browser/review.rs) erhält die beiden HTTPS-Endpunkte ohne Parameter. Der Dienst verarbeitet die Adressen aus den Weiterleitungsheadern getrennt von der sichtbaren Adressleiste. Die [Prüfung](browser/oauth.rs) umfasst folgende Schritte.

| Schritt | Unterstützter Ablauf |
| --- | --- |
| Start | GET oder bestätigter Formular-POST zur Web-App, danach Status 302 oder 303 mit vollständigem HTTPS-Ziel auf einer anderen Herkunft. Der Browser wartet vor dem Anbieter-GET auf eine separate Freigabe. Für sichtbare Adressen gelten 512 Byte. Private Weiterleitungsziele dürfen mit Abfrage bis zu 2.048 Byte lang sein. |
| Autorisierung | Je einmal `response_type=code`, `client_id`, `redirect_uri`, `state`, `code_challenge` und `code_challenge_method=S256`. Optional sind `scope` und `nonce`. Für Google darf `nonce` zusätzlich Standard-Base64 mit kodiertem Pluszeichen und abschließendem Padding verwenden. Für diese Form gelten 16 bis 512 Zeichen. Der App-Server prüft den Wert im [ID-Token](https://openid.net/specs/openid-connect-core-1_0.html#IDTokenValidation), sofern er OpenID Connect nutzt. |
| Adressen | Die Rücksprungadresse gehört zur ursprünglichen HTTPS-Herkunft einschließlich Port. Beide Endpunkte benötigen absolute Pfade ohne Fragment, kodierte Pfadzeichen oder Punktsegmente. Bei der Rücksprungadresse sind feste Parameter für die Zuordnung innerhalb der Web-App möglich. |
| Werte | `state` umfasst nach dem Dekodieren 16 bis 1.024 ASCII-Zeichen. Für Code, Client-ID und Zustandswert sind Buchstaben, Ziffern und `-._~` zulässig. Google-Codes dürfen auch `/` enthalten. Für `state` akzeptiert Zunder zusätzlich `/` und `%2B` sowie bis zu zwei abschließende `=`. Der dekodierte Wert muss beim Rücksprung bytegenau übereinstimmen. Die S256-Challenge besteht aus 43 Base64url-Zeichen. Die Anwendung erzeugt den Zufallswert und verwahrt den PKCE-Verifier. |
| Anbieter | Ein Link, ein GET-Formular oder ein bestätigter POST innerhalb derselben HTTPS-Herkunft kann die Anmeldung fortsetzen. Auf GET dürfen 301, 302, 303, 307 und 308 folgen, auf POST nur 302 und 303. Jeder automatische Schritt startet einen GET. Höchstens vier Schritte je Aktion und 16 insgesamt sind zulässig. Die Freigabe wechselt mit dem Dokument und läuft nach zehn Minuten ab. |
| Rücksprung | Status 302 oder 303 mit der exakt vereinbarten Rücksprungadresse, passendem `state` und entweder `code` oder einem unterstützten `error`. Zunder verbraucht die Freigabe vor dem einmaligen GET. Es folgt kein erneutes Senden der Formularwerte. |
| Abschluss | Die Web-App prüft den Vorgang selbst, löst den Code beim Anbieter ein und kann ein HTTPS-Sitzungscookie setzen. Erlaubt ist eine direkte Antwort oder eine Kette von höchstens vier Weiterleitungen mit Status 301, 302, 303, 307 oder 308 innerhalb der ursprünglichen HTTPS-Herkunft der Web-App. Jeder Folgeschritt sendet einen GET. Anmeldedaten aus dem Formular werden dabei nicht erneut gesendet. |

### Vom Anmelden zur Zustimmung

Bei [relativen Zielen](https://www.rfc-editor.org/rfc/rfc3986.html#section-5.4.1) ist die letzte Anfrage an den Anbieter die Basis. Ein Pfad ohne führenden Schrägstrich beginnt im selben Verzeichnis. Ein Ziel mit `?` ersetzt die Abfrage auf demselben Pfad. Die lokalen Google- und GitHub-Tests verwenden diese Folge.

| Anfrage beim Anbieter | Antwort | Ziel im Location-Header | Nächster GET |
| --- | --- | --- | --- |
| POST `/login` | 303 | `accounts?step=signed-in` | `/accounts?step=signed-in` |
| GET `/accounts?step=signed-in` | 301 | `accounts` | `/accounts` |
| GET `/accounts/select?account=studio` nach bestätigter Kontowahl | 307 | `approval?step=selected` | `/accounts/approval?step=selected` |
| GET `/accounts/approval?step=selected` | 308 | `?continue=…` | `/accounts/approval?continue=…` |

Die Testdienste erwarten beim letzten Schritt eine aufgelöste Adresse von genau 2.048 Byte. In Adressleiste und Verlauf erscheint bei der automatischen Weiterleitung nur das Ziel bis zum Fragezeichen. Punktsegmente, Fragmente und Adressen mit `//` am Anfang sind ausgeschlossen. Als einziger Wechsel zur Web-App ist der geprüfte Rücksprung mit 302 oder 303 zulässig.

Bei [307 und 308](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.4.8) muss die HTTP-Methode erhalten bleiben. Zunder beendet den Vorgang, wenn der Anbieter damit auf einen POST antwortet. Die lokalen Tests prüfen für beide Antworten, dass nach dem bestätigten POST keine weitere Anfrage eintrifft. Sie prüfen außerdem, dass ein Rücksprung mit 308 und ein auf 2.049 Byte aufgelöstes Ziel blockiert werden.

### Rücksprung mit festen Parametern

Eine Web-App kann etwa `https://studio.example/callback?provider=github&tenant=studio` als Rücksprungadresse angeben. Der Client muss die vollständige Adresse beim Anbieter registrieren und im Parameter `redirect_uri` korrekt kodieren. Die App muss zuvor die jeweiligen [Google-Regeln für Rücksprungadressen](https://developers.google.com/identity/protocols/oauth2/web-server#uri-validation) oder [GitHub-Regeln für Callback-URLs](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps#redirect-urls) prüfen.

- Wie in [RFC 6749 Abschnitt 3.1.2](https://www.rfc-editor.org/rfc/rfc6749.html#section-3.1.2) vorgesehen, bleiben die festen Parameter der Rücksprungadresse erhalten. Zunder verlangt den vollständigen ursprünglichen Wert in derselben Reihenfolge. Im Beispiel folgen die Antwortfelder wie `&code=…&state=…`. Eine Änderung von `tenant` oder ein zweites `provider` verhindert die Rückkehr.
- Zunder unterstützt `provider`, `tenant`, `connection` und `locale` je einmal mit einem nicht leeren Wert aus ASCII-Buchstaben, Ziffern und `-._~`. Die dekodierte Rücksprungadresse ist auf 512 Byte begrenzt. Die Parameter erscheinen weder in der Adressleiste noch im Freigabedialog oder im Verlauf.
- Für die Registrierung akzeptiert Zunder auch `loginSocial` oder `authclient` mit dem passenden Anbieterwert `google` oder `github`. Beispiele sind [Nextends Google-Adresse](https://social-login.nextendweb.com/documentation/providers/google/) mit `/wp-login.php?loginSocial=google` und [Yii mit GitHub](https://www.yiiframework.com/extension/yiisoft/yii2-authclient/doc/api/2.2/yii-authclient-clients-github) mit `/site/auth?authclient=github`. Die Web-App darf `tenant` und `locale` ergänzen. Ein anderer Anbieter, zwei Anbieterfelder oder die Kombination mit `provider` oder `connection` stoppen die Anfrage bereits vor dem Anbieterkontakt. Die Unterstützung dieser Adressformen sagt nichts über die Funktionsfähigkeit eines gesamten Plugins aus.
- Nach dem einmaligen Rücksprung ist die Freigabe verbraucht. Die Web-App darf den Gast etwa über `/finish?tenant=studio` zum Ziel `/dashboard?locale=de` führen. Diese Schritte dürfen nur `provider`, `tenant`, `connection` oder `locale` enthalten. Zunder folgt hier keinem fremden Ziel und keiner weiteren Weiterleitung mit einem OAuth-Code.

### Weiter zum Dashboard

Beim GET der Web-App ist die Freigabe für den Anbieter bereits verbraucht. Die Web-App kann nun ihrerseits [307 und 308](https://nextjs.org/docs/app/api-reference/functions/redirect#why-does-redirect-use-307-and-308) verwenden, um zu ihrem Dashboard weiterzuleiten.

Nach dem einmaligen GET auf `https://studio.example/site/auth` mit dem Ergebnis der Anmeldung kann die App beispielsweise so weiterleiten.

| Antwort der App | Ziel im Location-Header | Nächster GET auf studio.example |
| --- | --- | --- |
| 307 | `finish?tenant=studio` | `/site/finish?tenant=studio` |
| 308 | `?locale=de` | `/site/finish?locale=de` |
| 301 | `/dashboard` | `/dashboard` |

Jedes Ziel bezieht sich auf den letzten GET. Eine neue Abfrage ersetzt alle bisherigen Parameter. Zunder prüft Protokoll, Host und Port bei jedem Schritt. Die aufgelöste Adresse darf höchstens 512 Byte umfassen. Punktsegmente, Fragmente und unbekannte Parameter beenden den Vorgang. Ein weiterer Anbieterwechsel ist in diesem Schritt ausgeschlossen.

Die appseitige Prüfung der Sitzung, des Anbieters und des Rücksprungs bleibt erforderlich. Die App muss ihren Code beim richtigen Token-Endpunkt einlösen und die zurückgegebenen Daten prüfen. Auf dem Wechsel zwischen den Diensten bleiben Cookies mit `SameSite=Strict` zurück. Die Web-App kann den Vorgang über ein passendes `Secure`-Cookie mit `SameSite=Lax` zuordnen. Die Tabs teilen sich den [flüchtigen Cookie-Speicher](Sessions.md). Die Auswahl der freigegebenen Berechtigungen erfolgt auf der Anbieterseite.

Zunder leitet die [Fehler aus RFC 6749 Abschnitt 4.1.2.1](https://www.rfc-editor.org/rfc/rfc6749.html#section-4.1.2.1) an die geprüfte Rücksprungadresse der App. Dazu gehören `access_denied`, `invalid_request`, `unauthorized_client`, `unsupported_response_type`, `invalid_scope`, `server_error` und `temporarily_unavailable`. Ein neuer Versuch benötigt eine neue Freigabe. Die App muss den Fehler auswerten und darf daraus keine Sitzung ableiten.

Bei Ablehnung akzeptiert Zunder zusätzlich `error_description` und für [GitHub](https://docs.github.com/en/apps/oauth-apps/maintaining-oauth-apps/troubleshooting-authorization-request-errors) eine Hilfeadresse in `error_uri`. Zunder öffnet diese Adresse nie. GitHub darf auch `application_suspended` oder `redirect_uri_mismatch` melden, sofern die Zieladresse weiterhin exakt übereinstimmt. Google darf auch `login_required`, `interaction_required`, `account_selection_required` oder `consent_required` melden. Für jede Antwort ist der ursprüngliche `state` erforderlich. Wenn Fehlerdetails und Erfolgscode zusammen vorliegen, bricht der Browser vor dem Rücksprung ab.

Die Protokollgrundlagen sind der [Authorization Code Grant in RFC 6749](https://www.rfc-editor.org/rfc/rfc6749.html#section-4.1), [PKCE mit S256 in RFC 7636](https://www.rfc-editor.org/rfc/rfc7636.html#section-4.6) und die [OAuth-Sicherheitsempfehlungen in RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html#section-2). Diese Vorschau unterstützt einen begrenzten Ausschnitt. Beliebige Weiterleitungsketten, unbekannte Anmeldeparameter, fragmentbasierte Token, Pop-ups und JavaScript-basierte Token-Endpunkte fehlen.

## Test im ARM64-Gast

Nach dem [Build](README.md) im Verzeichnis `Kernel` ausführen.

```sh
python3 -B test_zunder_oauth.py
python3 -B test_zunder_providers.py
python3 -B test_fetch.py
python3 -B test_fetch_post.py
python3 -B test_zunder_login.py
```

Die [Rust-Tests](browser/test_providers.rs) prüfen die Parameterprofile und den Code aus dem Gast für den Ablauf vom Anmeldedialog bis zum Rücksprung. Sie ersetzen den Transport durch ein lokales Modell und verwenden fest vorgegebene Google- und GitHub-Adressen sowie synthetische Antworten.

```sh
rustc --edition=2021 --test browser/test_providers.rs -o build/providers
build/providers
```

Der optionale [Netzwerktest](test_zunder.py) `python3 -B test_zunder.py --provider-pages` lädt die öffentlichen Seiten `https://accounts.google.com/` und `https://github.com/login` per GET. Er prüft TLS bei jedem Abruf, folgt bis zu fünf zulässigen HTTPS-Weiterleitungen und löscht die Cookies nach jeder Seite. Der Test erwartet HTTP 200 am Ziel und prüft zusätzlich im Gastbild, ob ein Eingabefeld und eine Schaltfläche erscheinen. Der Test lässt die Felder leer. Bei Google bricht er die lokale POST-Vorschau mit Esc ab, bei GitHub prüft er die Pflichtfeldmarkierung. Er kontrolliert, dass dabei keine weitere Anfrage startet. Er übermittelt keine Anmeldung und prüft keine Kontofunktionen.

Der [OAuth-Test](test_zunder_oauth.py) erzeugt temporäre Zugangsdaten, zwei HTTPS-Server mit getrennten Zertifikaten und ein verschlüsseltes Testlaufwerk. Er bedient Zunder über die Gastoberfläche. Die Web-App tauscht den Code beim Anbieter über eine eigene TLS-Verbindung ein. Eine falsche Zuordnung beim Rücksprung und ein ungültiger Verifier müssen an unterschiedlichen Stellen scheitern. Die Prüfung kontrolliert die Serverereignisse, die Darstellung und das serielle Protokoll auf ausgewählte Testwerte. Die Server laufen auf dem Loopback-Interface des Hosts. QEMU vermittelt die Verbindung. Python, Node.js und OpenSSL dienen nur dem Test und werden nicht in den Gast eingebunden.

Der [isolierte Anbietertest](test_zunder_providers.py) startet je einen Gast pro Profil mit dem regulären Kernel. Die einzige Netzwerkkarte hängt über einen privaten Unix-Socket am [Testnetz](test_network.py). Dort existieren nur die Test-App `studio.test:8443` und das jeweilige Anbieterprofil. Der Test beantwortet nur die beiden erwarteten DNS-Anfragen und verbindet TLS ausschließlich mit den zwei lokalen HTTPS-Diensten. Beide Zertifikate sind einmalige, für diesen Gast ausgewählte Testzertifikate. Weder der DNS-Resolver des Hosts noch öffentliche Stammzertifikate kommen zum Einsatz.

Der Browser verwendet die oben aufgeführten Autorisierungsadressen im privaten Testnetz. Zunächst muss eine Rücksprungadresse mit falschem Anbieter abgewiesen werden, bevor der Browser den Anbieterdienst aufruft. Der erste bestätigte Versuch endet nach einem bestätigten Abbruch beim Anbieter. Google sendet im Test `access_denied` und die Ausstelleradresse `iss`. GitHub liefert `access_denied` mit Beschreibung und Hilfelink. Die App darf keinen Code einlösen und muss den geschützten Zugriff mit HTTP 401 ablehnen.

Beim zweiten Versuch verwenden die Dienste ein zufälliges Testkonto. Der Gast folgt einer längeren Weiterleitung mit `continue` oder `return_to`, füllt das Testformular aus und wartet vor dem POST auf Bestätigung. Danach folgen Kontoauswahl und Zustimmung. Die feste Rücksprungadresse enthält `loginSocial=google` oder `authclient=github` und jeweils `tenant=studio`. Die Test-App prüft den zurückgegebenen 1.024 Zeichen langen Base64-Zustandswert und löst den Code mit einem temporären Client-Geheimnis und dem PKCE-Verifier ein. Vor dem Anlegen der App-Sitzung prüft sie die erwartete Profilkennung (`sub` oder `id`) über einen eigenen HTTPS-Aufruf. Der Gast muss nach der [Weiterleitungskette mit 307, 308 und 301](#weiter-zum-dashboard) das Dashboard öffnen und erneut laden können. Nach der bestätigten Abmeldung per POST löscht die Test-App die Sitzung und gibt für das Dashboard HTTP 401 zurück.

Für eine weitere Anmeldung bleibt die getrennte Sitzung beim lokalen Anbieterdienst zunächst bestehen. Die App startet mit neuem `state` und neuer S256-Challenge über `:443`. Erst nach erneuter Bestätigung in Zunder erhält der Anbieter die Anfrage. Der Dienst prüft die bestehende Zustimmung und darf dann mit einem frischen Code direkt zur App zurückkehren. Die App verwendet in diesem Versuch 303 und 302 zum Abschluss. Die App tauscht ihn erneut ein, prüft das Profil, erstellt eine neue Sitzung und meldet das Testkonto nochmals ab. Der abschließende Dashboard-Abruf muss wieder HTTP 401 liefern. Anschließend löscht der Test die Cookies mit **Strg+K**.

Der letzte Versuch prüft, dass die App danach keine Sitzung erhält. Beim lokalen Google-Profil fordert die App mit [`prompt=none`](https://openid.net/specs/openid-connect-core-1_0.html#AuthRequest) eine Antwort ohne interaktive Anbieteranmeldung an. Der Anbieterdienst antwortet mit `login_required`. Beim lokalen GitHub-Profil erscheint erneut das Anmeldeformular. Der Test sendet keine weiteren Anmeldedaten. Das Dashboard bleibt in beiden Fällen gesperrt.

Die Testseiten sind vereinfachte Formulare. Die Originalseiten, echte Passkeys bei diesen Anbietern und die Validierung von ID-Tokens sind von diesem Nachweis ausgenommen.

![Angemeldete Testanwendung in Zunder](../Desktop/Zunder-OAuth.png)

## English

This preview supports a server-backed OAuth 2.0 authorization code flow with PKCE S256. Open the app's HTTPS start URL, check both endpoints in the browser dialog, then press **Enter** to visit the provider or **Esc** to cancel. The provider may show an ordinary same-origin HTTPS login form. Zunder checks the exact callback and matching state before a single return GET. The application server redeems the code and identifies the account from the authorized profile. The browser does not implement an OpenID Connect relying party.

Zunder recognizes the Google and GitHub endpoints above with the default HTTPS port omitted or explicitly written as `:443`. For Google, Zunder also accepts clients that explicitly request the default code response format [`response_mode=query`](https://openid.net/specs/oauth-v2-multiple-response-types-1_0.html#ResponseModes). Fragment and form-post responses are unsupported. A confirmed form POST to the app can open a separate OAuth review. Same-origin account selection via GET and consent via POST retain the original one-time return permission. Zunder permits four automatic HTTPS steps per action and sixteen in total before returning to the app. Each step uses a fresh GET. The address bar accepts 512 bytes. Private redirect URLs can contain up to 2,048 bytes including the query. A flow expires after ten minutes. Each same-origin HTTPS Fetch GET or POST needs separate approval.

In **0.10.13**, Zunder resolves [relative references](https://www.rfc-editor.org/rfc/rfc3986.html#section-5.4.1) on the provider's original HTTPS origin. A GET can follow 301, 302, 303, 307 or 308. After a confirmed POST only 302 and 303 can start a fresh GET. In the two local provider tests, the login POST leads to `accounts?step=signed-in` and then `accounts`. After the user confirms an account choice, a 307 to `approval?step=selected` changes the path. A 308 to `?continue=…` replaces its query. The resulting URL is exactly 2,048 bytes. Only the path and origin are shown. Dot segments, fragments and network-path references starting with `//` are rejected. The callback still requires 302 or 303. Separate guest tests reject a 308 callback and a 2,049-byte target and verify that neither 307 nor 308 triggers another request after a provider POST.

Zunder checks all 16 to 1,024 decoded ASCII characters of `state` on both success and failure. Escaped Base64 values can include `%2B`, `/` and up to two trailing padding characters. The 2,048-byte limit applies to the complete encoded URL, including nested redirects. Google requests can also carry a standard Base64 `nonce` of 16 to 512 characters. The app server remains responsible for validating ID tokens and nonces. All seven [standard authorization errors](https://www.rfc-editor.org/rfc/rfc6749.html#section-4.1.2.1) require the original callback and state. Zunder never retries automatically.

**End-to-end Google and GitHub sign-in is still open.** The provider screenshots show cancelled requests from a local web app. The optional `--provider-pages` test follows permitted HTTPS redirects and checks for HTTP 200 and a visible field and submit button in both guest frames without signing in. The test leaves the fields empty, cancels the local POST review for Google and checks required-field feedback for GitHub. It checks that neither click queues another request. The [isolated guest tests](test_zunder_providers.py) use each exact authorization URL in an independent QEMU network. A private Unix socket connects the guest to two local TLS fixtures. Neither public service is contacted. The tests cancel a first authorization and verify that the protected page returns HTTP 401 without a token exchange. On a new attempt they submit a local test form with randomly generated data, select an account and confirm consent. They verify the callback with fixed routing parameters and a 1,024-character Base64 state, the server-side S256 exchange, profile identification, three further redirects within the app, a second authenticated request and a confirmed sign-out. The app must return HTTP 401 after sign-out.

The local issuer still has an approved session. A new review in Zunder precedes a request with fresh state and a new PKCE challenge. Only after confirmation may the issuer check its own session and return a fresh code directly. The app must exchange that code, verify the profile and again deny access after sign-out. After **Ctrl+K** clears cookies, the local Google profile returns `login_required` for [`prompt=none`](https://openid.net/specs/openid-connect-core-1_0.html#AuthRequest). The GitHub fixture displays a fresh login form. Both dashboards must remain inaccessible.

Zunder accepts each of `provider`, `tenant`, `locale` and `connection` once as a fixed callback parameter. Registered callbacks may also use one of `loginSocial` and `authclient`, as in `/wp-login.php?loginSocial=google` or `/site/auth?authclient=github`. Its value must match the reviewed provider. The tests cover these URL formats with synthetic pages. They do not run the WordPress or Yii integrations. Neither key can be combined with `provider` or `connection`. The original query must be preserved byte for byte ahead of the OAuth response. After returning, Zunder can follow up to four additional same-origin application redirects with only `provider`, `tenant`, `locale` or `connection` as query parameters. Query values stay out of the address bar and history.

After consuming the one-time authorization, Zunder starts a fresh application GET. Within the four-step limit it accepts HTTP 301, 302, 303, 307 and 308 for this GET. The first local login follows [framework-style redirects](https://nextjs.org/docs/app/api-reference/functions/redirect) through a path-relative `finish?tenant=studio`, a replacement query `?locale=de` and a root-relative `/dashboard`. The repeat login checks 303 and 302. Each resolved target must be on the original HTTPS origin, at most 512 bytes, with no dot segments, fragments or grant parameters. Zunder never replays a login or consent POST.

Real provider tests require registered clients on the app server, interactive sign-in, consent and verified profile retrieval. Complex scripts, unsupported WebAuthn options and additional origins may prevent completion. No system browser or macOS login service is involved. Sign out on the sites before clearing the shared cookie store with **Ctrl+K**.
