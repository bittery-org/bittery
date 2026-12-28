---
title: Server konfigurieren
description: Finde die Umgebungsvariablen für den Server, die Datenbank, den E-Mail-Versand und den Dateispeicher.
order: 6
---

Die Web-App verbindet sich mit dem Server unter derselben Adresse. Sie braucht keine eigenen Variablen. Die meisten Werte setzt du beim Dienst `server`. Docker Compose liest die Werte aus `.env`. Welche davon an welchen Dienst gehen, steht in `docker-compose.yml`.

## Pflichtangaben

[Ein Container](/de/docs/self-hosting/one-container) braucht keine davon. Er legt sie selbst an. Nur `WEB_APP_URL` ergänzt du, damit andere Geräte Bittery erreichen.

| Variable | Was du einträgst |
|---|---|
| `DOMAIN` | Bei Docker Compose die Domain ohne `https://`. Caddy braucht sie für das TLS-Zertifikat. |
| `BITTERY_RELEASE` | Bei Docker Compose die genaue Version für beide Images, etwa `0.6.0`. |
| `DATABASE_URL` | Verbindung zu PostgreSQL. Für die eingebaute Datenbank setzt Compose `postgresql://bittery:${DB_PASSWORD}@postgres:5432/bittery` ein. Läuft die Datenbank woanders, ergänze `?sslmode=verify-full`. Jeder andere Modus nimmt auch eine unverschlüsselte Verbindung oder ein ungeprüftes Zertifikat an, und der Server warnt dich beim Start davor. Hat der Anbieter eine eigene Zertifizierungsstelle, ergänze zusätzlich `&sslrootcert=/pfad/zu/ca.pem`. |
| `JWT_SECRET` | Geheimer Schlüssel für kurzlebige Tokens und Codes, etwa für die Wiederherstellung und für Uploads. Er braucht mindestens 32 Zeichen. Erzeuge ihn mit `openssl rand -hex 32`. |
| `BITTERY_DOOR_KEY` | [Geheimer Teil der Serveradresse](/de/docs/self-hosting/address). Er besteht aus 20 Zeichen aus `23456789abcdefghjkmnpqrstuvwxyz`. Bindestriche trennen die Gruppen der lesbaren Adresse. |
| `WEB_APP_URL` | Adresse der Web-App. Freigabelinks führen hierhin, solange du keine [eigene Adresse](/de/docs/self-hosting/share-links) einrichtest. Compose setzt `https://${DOMAIN}` ein. Lass den geheimen Teil weg. |
| `BITTERY_HTTPS_URL` | Für [direkte Verbindungen](/de/docs/self-hosting/one-container) die erreichbare HTTPS-Adresse, etwa `https://192.168.1.20:3000`. Ersetzt `WEB_APP_URL`, schaltet TLS auf dem vorhandenen Port ein und braucht dauerhaften Speicher. Lass `TRUST_PROXY_MODE` weg. |
| `BITTERY_TLS_SPKI_SHA256` | Nur wenn HTTPS am Proxy endet. SHA-256 über die DER-kodierte SubjectPublicKeyInfo seines Serverzertifikats in 64 Hexadezimalstellen. Ergänzt den Fingerabdruck im Gerätecode. Der Server selbst spricht weiter HTTP. |

> **Wichtig:** Erzeuge für jeden Server einen eigenen `JWT_SECRET` und lege ihn nie in der Versionsverwaltung ab. Wechselst du ihn, brechen laufende Wiederherstellungen und Uploads ab, und schon verschickte Codes gelten nicht mehr. Bestehende Sitzungen bleiben gültig.

Im Produktivbetrieb ist auch `DATABASE_MAX_CONNECTIONS` erforderlich. Die Compose-Datei und die Railway-Vorlage setzen den Wert auf `5`.

## HTTPS

Öffentliche Adressen für Server und Dateispeicher müssen HTTPS verwenden. Zum Entwickeln auf demselben Rechner kannst du über die Loopback-Adresse, zum Beispiel `127.0.0.1`, HTTP verwenden.

Außerhalb des eigenen Rechners kommt HTTP nur ausnahmsweise in einem privaten Netz infrage, das die Daten auf dem Übertragungsweg selbst vor Mitlesen und Änderungen schützt. Dafür musst du HTTP am Server erlauben. In jeder App musst du das für jedes betroffene Konto einzeln bestätigen, bevor sie Zugangsdaten sendet. Eine allgemeine Einstellung für alle Konten genügt nicht. Die Web-App braucht dort weiterhin HTTPS.

## Server

| Variable | Standard | Bedeutung |
|---|---|---|
| `BITTERY_ALLOW_INSECURE_HTTP` | `false` | Der Server teilt Apps mit, ob er unverschlüsseltes HTTP außerhalb des eigenen Rechners zulässt. |
| `CORS_ORIGIN` | `https://${DOMAIN}` bei Compose | Erlaubte Ursprünge für API-Anfragen und weitere Adressen dieses Servers. Anmelden kann man sich nur unter `WEB_APP_URL` und den Adressen, die hier stehen. Trenne mehrere Adressen ohne Pfad durch Kommas. |
| `REQUEST_TIMEOUT_SECONDS` | `30` | Sekunden je gewöhnlicher HTTP-Anfrage. Der dauerhafte Datenstrom für die Synchronisierung ist ausgenommen. |
| `DATABASE_MAX_CONNECTIONS` | `5` bei Compose | Höchstzahl der PostgreSQL-Verbindungen je Server. Bei `NODE_ENV=production` ist der Wert Pflicht. |
| `DATABASE_ACQUIRE_TIMEOUT_SECONDS` | `5` | So viele Sekunden wartet eine Anfrage auf eine freie Datenbankverbindung, bevor sie scheitert. |
| `TRUST_PROXY_MODE` | `none`, bei Compose `forwarded` | Woher die IP-Adresse für die [Anfragelimits](/de/docs/self-hosting/configuration#anfragelimits) kommt. Auch `cloudflare` ist möglich. |

Docker Compose setzt `WEB_APP_URL` auf `https://${DOMAIN}`. Für `CORS_ORIGIN` gilt dieselbe Vorgabe. Du kannst sie in `.env` überschreiben. Um `WEB_APP_URL` zu ändern, passe die Umgebung des Dienstes `server` in `docker-compose.yml` an.

### Datenbankverbindungen aufteilen

So berechnest du die Obergrenze je Server, etwa bei Railway Postgres.

`floor((connection limit - reserved/admin connections) / maximum server replicas)`

1. **Prüfe das Limit deines Anbieters.** Ziehe reservierte Verbindungen ab und halte mehrere für die Verwaltung und für Änderungen am Datenbankschema frei.
2. **Teile den Rest durch die größte Zahl gleichzeitig laufender Server.** Runde ab. Das Ergebnis ist die Obergrenze für `DATABASE_MAX_CONNECTIONS` je Server.
3. **Prüfe den Bedarf.** Setze einen kleineren Wert, wenn ein Server weniger Verbindungen gleichzeitig nutzen kann. Alle Server zusammen müssen unter dem Limit des Anbieters bleiben.

## E-Mail

Bittery verschickt Codes zur Wiederherstellung eines Kontos und zum Öffnen eines Freigabelinks, der auf bestimmte E-Mail-Adressen beschränkt ist. Beim Ändern der E-Mail-Adresse geht ein Code an die neue Adresse und ein Hinweis an die alte.

Ohne SMTP-Einstellungen versendet Bittery keine E-Mails. Beim Anlegen eines Kontos gibst du trotzdem eine E-Mail-Adresse an. Du meldest dich damit an, aber Bittery schickt nichts dorthin. Du kannst sie ohne Code ändern. Freigabelinks lassen sich nicht auf bestimmte E-Mail-Adressen beschränken.

> **Wichtig:** Ohne E-Mail reicht der Recovery Key allein, um ein Konto wiederherzustellen. Wer ein Notfall-Kit findet und deinen Server erreicht, kommt in dieses Konto. Mit E-Mail bräuchte er zusätzlich Zugriff auf das Postfach.

Wenn du später SMTP-Einstellungen einträgst, sorge vorher dafür, dass jedes Konto eine Adresse hat, die E-Mails empfangen kann. Ab dann gehört zur Wiederherstellung auch ein Code.

### Versand einrichten und testen

1. **Übernimm die SMTP-Daten deines Anbieters.** Bei Docker Compose trägst du sie in `.env` ein. Enthält das Passwort ein `$`, setze es dort in einfache Anführungszeichen.

   ```bash
   SMTP_HOST=smtp.example.com
   SMTP_PORT=587
   SMTP_USERNAME=bittery@example.com
   SMTP_PASSWORD='your-smtp-password'
   MAIL_FROM="Bittery <bittery@example.com>"
   ```

2. **Starte den Server mit den neuen Werten.** Bei Docker Compose verwendest du `docker compose up -d`. Bei unvollständigen Angaben startet der Server nicht. Zum Abschalten entferne alle `SMTP_`-Einstellungen und `MAIL_FROM`.
3. **Öffne in der Web-App die Verwaltung.** Wähle **Test-Mail senden**. Die Nachricht geht an deine eigene Adresse. Bei einem Fehler zeigt Bittery an, woran es liegt.

| Variable | Standard | Bedeutung |
|---|---|---|
| `SMTP_HOST` | Erforderlich für E-Mail | Name des Mailservers |
| `SMTP_PORT` | `587` | Auf Port `465` beginnt die Verbindung mit TLS. Auf jedem anderen Port muss der Mailserver vor dem Versand auf TLS umschalten (STARTTLS). |
| `SMTP_USERNAME` | Kein Wert | Benutzername. Kennt der Mailserver deinen Server an seiner Adresse, kannst du Benutzername und Passwort zusammen weglassen. |
| `SMTP_PASSWORD` | Kein Wert | Passwort zum Benutzernamen. Viele Anbieter verlangen ein App-Passwort oder einen API-Schlüssel. |
| `MAIL_FROM` | Erforderlich für E-Mail | Absender als E-Mail-Adresse oder `Name <address>`. Dein Anbieter muss diesen Absender erlauben. |
| `SMTP_TLS` | Kein Wert | Lass die Variable für TLS weg. Als ausdrücklicher Wert ist nur `none` zulässig. |

> **Wichtig:** `SMTP_TLS=none` überträgt auch das Passwort und die Codes unverschlüsselt. Verwende diese Einstellung ausschließlich für einen Mailserver im selben privaten Netz.

## Anfragelimits

Für die Limits je IP-Adresse bestimmt `TRUST_PROXY_MODE`, welche Adresse der Server verwendet.

| Wert | Quelle der IP-Adresse |
|---|---|
| `none` | Gegenstelle der TCP-Verbindung. Hinter einem Proxy ist das dessen Adresse. Dann teilen sich alle Personen dasselbe Limit. |
| `forwarded` | Letzte Adresse im Header `X-Forwarded-For`. `X-Real-IP` zählt nur, wenn die Anfrage kein `X-Forwarded-For` hat. Die mitgelieferte Compose-Datei wählt diesen Wert für Caddy. |
| `cloudflare` | Header `CF-Connecting-IP` |

Einen Port hinter der Adresse lässt der Server weg. Steht im Header etwas anderes als eine IP-Adresse, zählt die Gegenstelle der TCP-Verbindung.

> **Wichtig:** Verwende `forwarded` oder `cloudflare` nur, wenn der Server ausschließlich über den Proxy erreichbar ist und dieser bei jeder Anfrage die Adresse des Besuchers in den Header schreibt. In `X-Forwarded-For` kann er ersetzen, was der Besucher geschickt hat, oder die Adresse am Ende ergänzen. Die anderen Header muss er ersetzen. Sonst kann jemand die IP-Adresse selbst vorgeben und so die Limits umgehen.

| Variable | Standard | Bedeutung |
|---|---|---|
| `SHARE_LINK_DAILY_LIMIT` | `50` | Neue Freigabelinks je Person in einem festen Zeitraum von 24 Stunden |

Die Zähler liegen in PostgreSQL. Bei IPv6 zählt das ganze `/64`-Netz als eine Adresse. Für eine E-Mail-Adresse über alle IP-Adressen hinweg gilt zusätzlich eine feste Grenze von 100 abgelehnten Anmeldungen pro Stunde. Für Geräte, die noch angemeldet sind, gilt sie nicht.

### Limits je Vorgang

Du kannst die Anzahl der Versuche und die beiden Sperrzeiten ändern. Die übrigen Zeitfenster sind fest.

| Variable | Standard | Was Bittery zählt |
|---|---|---|
| `RATE_LIMIT_LOGIN_IP` | `20` | Abgelehnte Anmeldungen je IP-Adresse in 15 Minuten. In derselben Zeit dürfen zehnmal so viele Anmeldungen beginnen. |
| `RATE_LIMIT_LOGIN_EMAIL` | `10` | Abgelehnte Anmeldungen mit derselben E-Mail-Adresse von derselben IP-Adresse in 15 Minuten |
| `RATE_LIMIT_SIGNUP_IP` | `10` | Registrierungen je IP-Adresse pro Stunde |
| `RATE_LIMIT_SIGNUP_EMAIL` | `5` | Registrierungen je E-Mail-Adresse pro Stunde |
| `RATE_LIMIT_RECOVERY_REQUEST` | `5` | Anfragen zur Wiederherstellung pro Stunde, getrennt je E-Mail-Adresse und je IP-Adresse |
| `RATE_LIMIT_RECOVERY_VERIFY_MAX` | `5` | Falsche Codes bis zur Sperre bei Wiederherstellung oder Änderung der E-Mail-Adresse. Ohne E-Mail falsche Recovery Keys |
| `RATE_LIMIT_RECOVERY_LOCK_MINUTES` | `15` | Sperrzeit in Minuten für die jeweilige Codeprüfung |
| `RATE_LIMIT_SHARE_EMAIL_VERIFY_MAX` | `5` | Falsche E-Mail-Codes bei einem Freigabelink bis zur Sperre |
| `RATE_LIMIT_SHARE_EMAIL_VERIFY_LOCK_MINUTES` | `15` | Minuten, die die Codeprüfung für den Freigabelink gesperrt bleibt |
| `RATE_LIMIT_AUTH_IP` | `30` | Sonstige Anfragen zur Anmeldung je IP-Adresse in 15 Minuten |
| `RATE_LIMIT_ACCOUNT_MUTATION` | `5` | Versuche je Person und Vorgang pro Stunde. Dazu zählen Änderungen an Name, E-Mail-Adresse, Master-Passwort und Secret Key und das Löschen des Kontos. |
| `RATE_LIMIT_KEY_ROTATION` | `100` | Begonnene Wechsel von Tresorschlüsseln je Person pro Stunde |
| `RATE_LIMIT_DEVICE_REVOKE` | `10` | Abmeldungen je angemeldetem Gerät in 15 Minuten |
| `RATE_LIMIT_DEVICE_RENAME` | `30` | Umbenennungen je angemeldetem Gerät in 15 Minuten |

`RATE_LIMIT_RECOVERY_REQUEST` begrenzt auch die Codes für eine neue E-Mail-Adresse. Hier zählt der Server je Konto und je neuer Adresse getrennt.

Entfernst du ein Mitglied, beginnt für jeden betroffenen Tresor, den du verwaltest, ein eigener Schlüsselwechsel. Jeder zählt für `RATE_LIMIT_KEY_ROTATION`.

> **Hinweis:** Bei Docker Compose trägst du diese Werte in `.env` ein und führst `docker compose up -d` aus.

## Dateispeicher

[Ein Container](/de/docs/self-hosting/one-container) behält Anhänge und Bilder in seinem Volume und braucht nichts davon. Bei Docker Compose und auf Railway brauchst du dafür einen S3-kompatiblen Speicher. Browser und Apps laden Dateien direkt hoch und herunter. Gib deshalb eine für sie erreichbare Adresse an. Eine Adresse im internen Docker-Netz reicht nicht. Die Einrichtung für beide Varianten steht unter [Dateispeicher](/de/docs/self-hosting/docker-compose#dateispeicher).

Setze die ersten vier Variablen gemeinsam oder lass alle vier weg.

| Variable | Bedeutung |
|---|---|
| `BITTERY_STORAGE_ENDPOINT` | Erreichbare S3-Adresse. Für den mitgelieferten Speicher gilt `https://<your domain>`. Setze dort deine Domain ein. |
| `BITTERY_STORAGE_BUCKET` | Name des Buckets. Beim mitgelieferten Speicher ist `bittery-storage` vorgegeben. |
| `BITTERY_STORAGE_ACCESS_KEY_ID` | Kennung des S3-Zugangsschlüssels |
| `BITTERY_STORAGE_SECRET_ACCESS_KEY` | Geheimer Teil des S3-Zugangsschlüssels |
| `BITTERY_STORAGE_REGION` | S3-Region, standardmäßig `auto` |
| `BITTERY_STORAGE_URL_STYLE` | Standard ist `path`. Verwende `virtual`, wenn der Bucket als Subdomain in der Adresse steht, etwa `bucket.s3.example.com`. |
| `BITTERY_STORAGE_CDN_URL` | Öffentliche Basisadresse für die Bilder von Teams und Tresoren. Ohne sie liefert Bittery die Bilder selbst unter `https://<your domain>/cdn` aus. Die Web-App zeigt nur Bilder von deiner eigenen Domain. |
| `FILE_LIMIT_PER_USER_MB` | Platz für alle Dateien einer Person zusammen, in Megabyte. Standard ist `5120`, also 5 GB. |

Eine einzelne Datei darf bis zu 100 MB groß sein. Sie zählt bei der Person, die sie hochgeladen hat, auch in einem geteilten Tresor und solange ihr Eintrag im Papierkorb liegt. Nach dem endgültigen Löschen kann es 15 Minuten dauern, bis der Platz wieder frei ist. Bei Dateien, die vor weniger als zwei Stunden hochgeladen wurden, kann es länger dauern.

Für die Grenze zählt die Größe vor dem Verschlüsseln. Im Speicher belegt eine Datei kaum mehr. Bilder von Tresoren und vom Team zählen mit.

## Feste Grenzen

Diese Grenzen verhindern, dass eine einzelne Person die Festplatte für alle füllt. Sie liegen weit über dem, was jemand braucht, und lassen sich nicht ändern.

| Was | Grenze |
|---|---|
| Einträge in einem Tresor, auch im Papierkorb | 20.000 Einträge und 200 MB |
| Einträge in allen Tresoren, die einer Person gehören | 50.000 Einträge und 1 GB |
| Tresore, die einer Person gehören | 1.000 |
| Änderungen einer Person in der letzten Stunde, nach denen die nächste warten muss. Jeder importierte Eintrag zählt als eine | 20.000 |

Was nicht mehr passt, bleibt unter „Nicht gespeichert“ auf dem Gerät. Nach zu vielen Änderungen in einer Stunde wartet die App und macht dann von selbst weiter.

## Eingebautes PostgreSQL

Beim Profil `builtin-db` gelten diese Werte für den Dienst `postgres`.

| Variable | Bedeutung |
|---|---|
| `DB_PASSWORD` | Passwort aus `.env`, das PostgreSQL beim ersten Start übernimmt. Für eine externe Datenbank brauchst du es nicht. |
