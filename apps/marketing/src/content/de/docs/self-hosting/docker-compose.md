---
title: Server mit Docker Compose einrichten
description: Installiere Bittery auf einem Linux-Server, richte HTTPS ein und sichere deine Daten.
order: 3
---

Nach der Installation kannst du unter deiner eigenen Domain das erste Konto anlegen. Caddy holt das HTTPS-Zertifikat von Let's Encrypt und erneuert es automatisch.

## Was du brauchst

- Einen Linux-Server mit Docker, Docker Compose v2, Bash, curl und OpenSSL. Installiere vor einem Update Python 3, damit du bei Bedarf die vorherige Version wiederherstellen kannst. Für Caddy müssen die Ports 80 und 443 frei und erreichbar sein.
- Eine Domain. Lege für sie einen A-Eintrag im DNS an, der auf die öffentliche IPv4-Adresse deines Servers zeigt. Sobald der Eintrag wirksam ist, kann Caddy das Zertifikat beziehen.
- Die Beispiele verwenden `bittery.example.com` als Domain und `0.6.0` als Versionsnummer. Setze deine eigenen Werte ein.

## Mit dem Skript installieren

1. **Ersetze die Domain und starte das Skript auf dem Server.** Mit `--domain` wählst du Compose. Ohne diese Option richtet das neue Skript [einen Container](/de/docs/self-hosting/one-container) im privaten Netz ein.

   ```bash
   curl -fsSL https://github.com/bittery-org/bittery/releases/latest/download/install.sh | bash -s -- --domain bittery.example.com
   ```

2. **Warte, bis das Skript fertig ist.** Es legt den Ordner `~/bittery` neu an, erzeugt die geheimen Werte und startet die neueste stabile Version mit PostgreSQL. Es stellt keine Fragen.
3. **Prüfe die Ausgabe.** Das Skript prüft Server, Datenbank und Web-App. Es stoppt Bittery, falls der Server die Anmeldung ohne den geheimen Teil der Adresse zulässt.
4. **Öffne die ganze Adresse.** Kopiere sie aus der Ausgabe, einschließlich des Teils hinter dem `#`. [Lege dein Konto an](/de/docs/getting-started/create-account), bevor du jemanden einlädst. Das erste Konto erhält die Rolle **Inhaber** und kann den Server verwalten.

> **Wichtig:** Gib die ganze Adresse nur an Personen weiter, die zur Anmeldung gelangen dürfen. Unter [Wer kommt herein?](/de/docs/self-hosting/address) siehst du, wie du die Adresse wiederfindest und änderst.

Falls die Prüfung fehlschlägt, lies die Meldung. Antwortet Caddy noch nicht, prüfe den DNS-Eintrag und die Ports 80 und 443. Starte Bittery dann im Installationsordner und wiederhole die Prüfung.

```bash
cd ~/bittery
docker compose up -d && ./bittery check
```

### Installation mit vorgegebenen Werten

Du kannst das Skript auch herunterladen und Domain, Version und Ordner vorgeben.

```bash
curl -fsSLO https://github.com/bittery-org/bittery/releases/latest/download/install.sh
bash install.sh --domain bittery.example.com --release 0.6.0 --install-dir /opt/bittery
```

Wähle einen neuen Ordner oder einen leeren, der dir gehört. Jede Installation auf demselben Docker-Host braucht ein eigenes Compose-Projekt. Compose nimmt normalerweise den letzten Teil des Pfads, schreibt ihn klein und entfernt Zeichen wie Punkte. So verwenden `Tenant.One` und `tenantone` dasselbe Projekt. Eine exportierte Variable `COMPOSE_PROJECT_NAME` hat Vorrang vor dem Ordnernamen. Entferne sie vor dem Start mit `unset COMPOSE_PROJECT_NAME`.

Für deine eigene PostgreSQL-Datenbank ergänze `--database-url` mit der Verbindungsadresse. Argumente können im Befehlsverlauf und in Prozesslisten stehen. Für Zugangsdaten verwende die manuelle Einrichtung unten und trage die Verbindungsadresse in die private Datei `.env` ein. Hast du die Ausgabe umgeleitet, zeigt dir `./bittery address` im Installationsordner die ganze Adresse im eigenen Terminal.

## Von Hand installieren

Diese Schritte ersetzen das Skript. Verwende einen neuen Ordner, damit du keine vorhandene `.env` überschreibst. Bleib für alle Schritte im selben Terminal.

1. **Lade die Dateien derselben Version herunter.** Diese Befehle wählen die neueste Version.

   ```bash
   mkdir -p ~/bittery && cd ~/bittery
   RELEASE=$(curl -fsSLI -o /dev/null -w '%{url_effective}' https://github.com/bittery-org/bittery/releases/latest)
   RELEASE=${RELEASE##*/v}
   for file in docker-compose.yml Caddyfile bittery; do
     curl -fsSLO "https://raw.githubusercontent.com/bittery-org/bittery/v$RELEASE/deploy/docker/$file"
   done
   chmod +x bittery
   ```

2. **Lege die Datei `.env` an.** Setze in der ersten Zeile deine Domain ein. Die Befehle erzeugen ein Datenbankpasswort, einen Schlüssel für kurzlebige Tokens und den geheimen Teil der Adresse.

   ```bash
   DOMAIN=bittery.example.com
   umask 077
   cat > .env << EOF
   DOMAIN=$DOMAIN
   BITTERY_RELEASE=$RELEASE
   JWT_SECRET=$(openssl rand -hex 32)
   DB_PASSWORD=$(openssl rand -hex 16)
   BITTERY_DOOR_KEY=$(head -c 4096 /dev/urandom | LC_ALL=C tr -dc 23456789abcdefghjkmnpqrstuvwxyz | head -c 20)
   COMPOSE_PROFILES=builtin-db
   EOF
   ```

   Für eine externe Datenbank ersetze die Zeile mit `DB_PASSWORD` durch `DATABASE_URL='postgresql://user:pass@host:5432/bittery?sslmode=verify-full'` mit deinen Zugangsdaten. `sslmode=verify-full` verschlüsselt die Verbindung und prüft, ob sie zu deiner Datenbank führt. Ohne die Angabe warnt dich der Server beim Start. Einfache Anführungszeichen sorgen dafür, dass ein `$` im Passwort erhalten bleibt. Lass den Wert von `COMPOSE_PROFILES=` leer.

3. **Starte die Dienste und prüfe den Zugang.** Sobald die Prüfung bestätigt, dass die Anmeldung ohne den geheimen Teil gesperrt ist, öffne die ganze Adresse und [lege dein Konto an](/de/docs/getting-started/create-account).

   ```bash
   docker compose up -d
   ./bittery check
   ./bittery address
   ```

## Dateispeicher

Für Anhänge und Bilder brauchst du einen S3-kompatiblen Speicher. Du kannst ihn auf demselben Server betreiben oder einen externen Anbieter wählen.

### Mitgelieferten Speicher einschalten

Das Profil `storage` startet [Silo](https://github.com/pgsty/silo), eine weiterentwickelte Variante von MinIO. Silo speichert die Dateien im Volume `storage_data`. Caddy macht sie unter `https://your-domain.com/bittery-storage/` erreichbar.

1. **Öffne die Datei `.env`.** Hast du das Skript benutzt, entferne vor den fünf Zeilen das `#` und das Leerzeichen. Das Skript hat bereits einen geheimen Schlüssel erzeugt. Bei einer manuellen Installation füge die Zeilen selbst ein. Nimm deine Domain und ersetze `your-secure-password` durch die Ausgabe von `openssl rand -hex 32`.

   ```bash
   BITTERY_STORAGE_ENDPOINT=https://bittery.example.com
   BITTERY_STORAGE_BUCKET=bittery-storage
   BITTERY_STORAGE_ACCESS_KEY_ID=bittery
   BITTERY_STORAGE_SECRET_ACCESS_KEY=your-secure-password
   BITTERY_STORAGE_CDN_URL=https://bittery.example.com/cdn
   ```

2. **Behalte den Namen `bittery-storage` bei.** Der Pfad in Caddy und der Ordner im Volume müssen zum Namen des Buckets passen.
3. **Ergänze `storage` in `COMPOSE_PROFILES`.** Mit eingebauter Datenbank steht dort jetzt `COMPOSE_PROFILES=builtin-db,storage`. Führe `docker compose up -d` aus.

### Externen S3-Speicher verwenden

1. **Lege beim Anbieter einen Bucket an.** Erlaube in den CORS-Regeln `GET` und `PUT` von jeder Herkunft mit den Headern `Content-Type`, `If-None-Match` und `x-amz-checksum-sha256`. Der Anbieter muss `If-None-Match` beim Hochladen unterstützen, wie Amazon S3 und Cloudflare R2.
2. **Trage die Werte des Anbieters ein.** Verwende dieselben Variablen in `.env` und bei Bedarf `BITTERY_STORAGE_REGION`. Steht der Bucketname vor dem Hostnamen, setze `BITTERY_STORAGE_URL_STYLE=virtual`. Lass das Profil `storage` aus.
3. **Erlaube der Web-App die Verbindung.** Die Web-App darf einen externen Speicher erst ansprechen, wenn seine Adresse in den Sicherheitsregeln steht. Passe den letzten `handle`-Block im `Caddyfile` an. Ersetze `https://s3.example.com` durch die Adresse deines Speichers.

   ```text
   handle {
       reverse_proxy web:8080 {
           header_down Content-Security-Policy "connect-src 'self'" "connect-src 'self' https://s3.example.com"
       }
   }
   ```

4. **Übernimm die Änderungen.** Führe `docker compose up -d` aus. Damit Caddy seine geänderte Datei liest, starte ihn mit `docker compose restart caddy` neu.

## E-Mail

Bittery funktioniert auch ohne E-Mail. Mit E-Mail braucht man zum Wiederherstellen eines Kontos zusätzlich einen Code aus dem Postfach, und Freigabelinks lassen sich auf bestimmte Adressen beschränken. [Das ändert sich](/de/docs/self-hosting/configuration#e-mail). Übernimm die SMTP-Daten deines Anbieters in `.env`. Einfache Anführungszeichen sorgen dafür, dass ein `$` im Passwort erhalten bleibt.

```bash
SMTP_HOST=smtp.example.com
SMTP_USERNAME=bittery@example.com
SMTP_PASSWORD='your-smtp-password'
MAIL_FROM="Bittery <bittery@example.com>"
```

Führe `docker compose up -d` aus. Unter [E-Mail](/de/docs/self-hosting/configuration#e-mail) findest du alle Einstellungen und erfährst, wie du eine Test-Mail sendest.

## Anfragelimits

Bittery zählt die Anfragen in PostgreSQL. Wie viele Anmeldeversuche und falsche Codes zulässig sind, stellst du in `.env` ein. Unter [Anfragelimits](/de/docs/self-hosting/configuration#anfragelimits) stehen die Variablen und ihre Vorgaben.

## Reverse Proxy

Caddy nimmt die Anfragen an deine Domain entgegen und leitet sie je nach Pfad weiter.

| Pfad | Ziel |
|---|---|
| `/api/v1/sync/events` | Sofortige Hinweise zur Synchronisierung, ohne Pufferung (SSE) |
| `/api/*` | API und Angaben zur Protokollversion |
| `/cdn/*` | Bilder über den Server |
| `/bittery-storage/*` | Mitgelieferter Dateispeicher. Ein eigener Proxy braucht dieselben Header wie das [`Caddyfile`](https://github.com/bittery-org/bittery/blob/main/deploy/docker/Caddyfile) |
| `/favicon/*` | Symbole von Websites |
| `/healthz` | Statusprüfung des Servers |
| Alle anderen Pfade | Web-App |

> **Wichtig:** Docker Compose setzt `TRUST_PROXY_MODE=forwarded`. Der mitgelieferte Caddy überschreibt `X-Forwarded-For` bei jeder Anfrage. Ein [eigener Proxy](/de/docs/self-hosting/address#eigener-proxy) muss die Adresse des Besuchers dort ebenfalls eintragen, allein oder am Ende. Sonst lassen sich die Limits für Anmeldeversuche umgehen.

Öffentlich erreichbare Dienste brauchen HTTPS. Zwischen Caddy, Server und Speicher im privaten Docker-Netz darf HTTP laufen.

HTTP außerhalb von `localhost` ist eine unsichere Ausnahme für besonders geschützte private Netze. Du musst es am Server erlauben und in jeder App für jedes betroffene Konto einzeln bestätigen. Die Freigabe am Server allein reicht nicht. Die Web-App braucht auch dann HTTPS, weil Browser über HTTP von einem anderen Rechner wichtige Funktionen sperren.

## Version wechseln

`BITTERY_RELEASE` in `.env` hält Server und Web-App auf derselben Version. Wähle die [neue Version](/de/docs/self-hosting/updating) mit `./bittery update 0.6.0`. Ersetze die Beispielnummer. Verwende nie `latest`.

## Sicherungen

Führe diesen Befehl im Installationsordner aus.

```bash
./bittery backup
```

Bittery hält kurz an. Im Ordner `backups` entsteht ein Archiv mit Datenbank, Einstellungen und Dateien aus dem Profil `storage`. Vor einem Update legt das Skript selbst so eine Sicherung an. Dateien bei einem externen S3-Anbieter musst du dort gesondert sichern. Brichst du die Sicherung ab, startet Bittery wieder. Nur nach einem Stromausfall musst du es unter Umständen mit `docker compose up -d` selbst starten.

> **Wichtig:** Das Archiv enthält die geheimen Werte aus `.env`. Verwahre eine Kopie auf einem anderen Rechner oder Datenträger, auf die nur du zugreifen kannst. Die Einträge bleiben verschlüsselt. Bewahre auch die Notfall-Kits auf, die zur Sicherung gehören.

Für eine tägliche Sicherung um 3 Uhr öffne `crontab -e` und füge diese Zeile ein. Passe den Pfad bei Bedarf an. Nach jeder neuen Sicherung löscht sie in diesem Ordner die, die älter als 30 Tage sind. Schlägt eine Sicherung fehl, löscht sie nichts.

```text
0 3 * * * cd $HOME/bittery && ./bittery backup && find backups -name 'bittery-*.tar' -mtime +30 -delete
```

Du kannst die Datenbank auch anders sichern, zum Beispiel mit `pg_dump` oder einem Snapshot der Festplatte. Bewahre dazu eine Kopie von `.env` auf. Alle Geräte abmelden kann aber nur `./bittery restore`. Nach jedem anderen Weg sind Geräte, die jemand seit der Sicherung abgemeldet hat, wieder angemeldet. Melde sie noch einmal ab.

### Sicherung wiederherstellen

Prüfe vor der Bestätigung das Ziel. Bei einer bestehenden Installation zeigt `docker compose config --volumes` die konfigurierten Volumes und `docker compose ps -a` die Container. Lege die Einstellungen für Datenbank und Speicher in `.env` ab. Entferne vorher exportierte Variablen wie `DATABASE_URL` aus der Shell. Ältere Sicherungen können ein Skript ohne diese Prüfungen enthalten.

Die Datenbankwerkzeuge nutzen das Standardnetzwerk von Compose. Bei der Wiederherstellung in einem neuen Ordner dürfen der Server und das mitgelieferte PostgreSQL nur diesem Netzwerk angehören. Nutzt du eigene Netzwerke, prüfe vor der Wiederherstellung in einer entsprechend eingerichteten Installation, ob Server und Werkzeuge dieselbe Datenbank erreichen.

Nach `docker compose down` können Volumes und Ordner übrig sein, deren Zugehörigkeit kein Container mehr belegt. Vergleiche die angezeigten Namen und Pfade mit denen deines ursprünglichen Projekts. Gehören sie dazu, starte die Wiederherstellung ohne `--yes` und gib sie genau wie angezeigt ein. Bist du unsicher, brich ab und lass die Daten unangetastet.

Nach dem Verschieben oder Umbenennen des Installationsordners können Container noch auf den alten Pfad verweisen. Verwende zur Wiederherstellung möglichst den ursprünglichen Ordner. Prüfe andernfalls, ob die Container und Volumes wirklich zu dieser Installation gehören, bevor du die Container am neuen Ort neu erstellst. Behalte den Namen des Compose-Projekts bei. Stelle vor einem neuen Versuch die ursprünglichen Einstellungen für externe Datenbank und Objektspeicher wieder her.

Ein neuer Ordner braucht ein unbenutztes Compose-Projekt. Bei einer neuen Installation, geänderten Einstellungen oder einer Override-Datei prüft das Skript mit Python 3 die Datenbank, beschreibbare Speicherorte und das Standardnetzwerk. Für die Abschlussprüfung muss HTTPS auf dem Serverrechner über Port 443 erreichbar sein. Scheitert die erste Wiederherstellung, behalte den Ordner samt versteckten Dateien. Das Skript hält in `.bittery-restore` fest, welche Docker-Ressourcen es hinterlassen hat. Damit kannst du es im selben Ordner erneut versuchen.

**Nach einem Stromausfall oder erzwungenen Abbruch** kann diese Datei fehlen. Sind noch Docker-Ressourcen vorhanden und lehnt das Skript einen neuen Versuch ab, lass sie unangetastet. Prüfe, welche Datenbank und welchen Speicher die Wiederherstellung erreicht hat. Eine externe Datenbank kann schon wiederhergestellt sein. Beginne erst nach Prüfung der Ziele in einem neuen Ordner mit einem unbenutzten Projekt. Verwende für einen Test eine separate externe Datenbank und einen eigenen Bucket.

**Externe Datenbank oder externer Speicher.** Die Sicherung bringt die ursprünglichen Verbindungsdaten mit. Ein anderer Ordner oder Projektname ändert weder die externe Datenbank noch den Bucket. Die Wiederherstellung kann die ursprüngliche Datenbank überschreiben. Verwende für einen Test einen isolierten Rechner und getrennte externe Dienste.

> **Wichtig:** Die Wiederherstellung ersetzt den Stand auf dem Server durch die Sicherung und bringt die damalige Version zurück. Alles, was seitdem auf dem Server hinzugekommen ist, geht dort verloren. Sichere den aktuellen Stand vorher, wenn du ihn noch brauchst.

Wähle die Datei aus `backups`. Ersetze den Beispielnamen und bestätige erst nach der Prüfung mit `yes`.

```bash
ls backups
./bittery restore backups/bittery-0.6.0-2027-01-31-030000.tar
```

- **Anmeldung.** Jedes Gerät fragt einmal nach dem Master-Passwort. Es gelten wieder das Master-Passwort und der Secret Key vom Zeitpunkt der Sicherung. Auch der damalige Recovery Key gilt wieder. Bewahre alte Notfall-Kits so lange auf wie die Sicherungen aus ihrer Zeit.
- **Neue Tresore.** Hat jemand nach der Sicherung die eigenen Schlüssel geändert und danach einen Tresor angelegt, lässt er sich nicht mehr öffnen. Bittery sagt dann, wie viele Einträge fehlen.
- **Neuere Einträge.** Auf deinen Geräten können neuere Änderungen unter **Nicht gespeichert** stehen. Ein Klick speichert sie wieder. Hat jemand denselben Eintrag inzwischen geändert, fragt Bittery, welche Fassung gilt. Spätere Änderungen an Tresornamen und Favoriten, ein Umzug in einen anderen Tresor und die Inhalte später hinzugefügter Dateien kommen nicht zurück.
- **Eigene Änderungen an Compose.** Eine `docker-compose.override.yml` gehört zur Sicherung. Hat die Sicherung keine, im Ordner liegt aber eine, bricht die Wiederherstellung ab, bevor sie etwas ändert.

> **Wichtig:** Die Sicherung weiß nicht, was du seitdem beendet hast. Entfernte Personen sind wieder in ihren Tresoren, und beendete Links gelten wieder. Entferne diese Personen und beende diese Links noch einmal. Fragt Bittery nach dem Schlüssel eines Tresors, hat ihn jemand nach der Sicherung ersetzt. Bestätige, wenn du davon weißt, und entferne die Person noch einmal. Der Tresor bekommt dabei einen neuen Schlüssel.

### Auf einem neuen Rechner

Installiere Docker, Docker Compose und Python 3. Richte die Domain auf den neuen Rechner und kopiere das Archiv in deinen persönlichen Ordner. Das Installationsskript brauchst du dafür nicht. Verwende nur eine eigene, vertrauenswürdige Sicherung.

**Eigene Speicherorte.** Hast du einen festen Volume-Namen oder einen Ordner auf dem Rechner für die Datenbank verwendet, bereite zuerst eine passende, leere Installation vor. Lege auf einem isolierten Ersatzrechner die ursprüngliche `.env`, die Compose-Dateien und das Caddyfile im Installationsordner ab. Prüfe vor der Wiederherstellung alle beschreibbaren Pfade, Volumes, Netzwerke und externen Dienste. Keines der Ziele darf auf die alte Installation verweisen. Behalte für das Standardnetzwerk den Namen `<Projekt>_default` bei, damit die Datenbankwerkzeuge es erreichen. Das Skript vergleicht die Einstellungen mit dem Archiv. Ob du die Daten eines externen Dienstes überschreiben kannst, musst du selbst prüfen.

Die folgenden Befehle holen das Programm aus dem Archiv und starten die Wiederherstellung. Passe den Dateinamen in beiden Zeilen an.

```bash
mkdir -p ~/bittery && cd ~/bittery
tar -xf ~/bittery-0.6.0-2027-01-31-030000.tar --strip-components=1 bittery/bittery
./bittery restore ~/bittery-0.6.0-2027-01-31-030000.tar
```
