---
title: Mit einem Container einrichten
description: Starte Bittery mit einem Befehl auf deinem Heimserver oder NAS, erreiche es von allen Geräten und sichere deine Daten.
order: 2
---

In einem Container steckt alles: der Server, die Web-App, die Datenbank und deine Dateien. Alles liegt in einem Volume. Das ist der einfachste Weg für einen Heimserver, ein NAS oder einen Raspberry Pi mit 64-Bit-System. Hast du einen öffentlichen Server mit eigener Domain, holt [Docker Compose](/de/docs/self-hosting/docker-compose) dir auch das Zertifikat für HTTPS.

## Was du brauchst

- Einen Rechner, der an bleibt, mit einem Prozessor von Intel, AMD oder ARM (64 Bit).
- [Docker](https://docs.docker.com/engine/install/).
- Die private IP-Adresse des Servers oder einen Namen, den deine Geräte erreichen. Wähle **eine** der beiden Startmöglichkeiten unten.

## Bittery starten

### Desktop und Telefon direkt verbinden

Das Skript für einen Container kommt mit der nächsten Version nach 0.6.0. Version 0.6.0 installiert noch Docker Compose.

Führe diesen Befehl auf einem **neuen Linux-Server** in einem vertrauenswürdigen Terminal aus. Du brauchst Bash, curl, iproute2 und Docker auf diesem Rechner. Gib Port 3000 nur im privaten Netz frei und reserviere die Adresse des Servers im Router. Dein Telefon muss sie über WLAN erreichen können. Die private Adresse eines Cloud-Servers ist oft nur im Netz des Anbieters erreichbar. Verwende für eine öffentliche Domain [Docker Compose mit `--domain`](/de/docs/self-hosting/docker-compose).

```bash
curl -fsSL https://github.com/bittery-org/bittery/releases/latest/download/install.sh | bash
```

Das Skript wählt eine eindeutige private IPv4-Adresse und gibt HTTPS nur auf dieser Adresse frei. Es startet die neueste stabile Version ohne Rückfragen. Der Container und das lokale Volume unter `/data` heißen beide `bittery`. Ist einer der Namen belegt, bricht das Skript ab. Läuft Bittery schon, lies [Aktualisieren](#aktualisieren).

Kann das Skript kein Netz auswählen, schau auf dem Server mit `ip -4 addr` nach. Ersetze die Beispieladresse durch die private Adresse, die deine Geräte erreichen. Für eine bestimmte Version ergänze hinter der Adresse `--release X.Y.Z`.

```bash
curl -fsSL https://github.com/bittery-org/bittery/releases/latest/download/install.sh | bash -s -- --host 192.168.1.20
```

Sobald der Server bereit ist, prüft das Skript seinen HTTPS-Schlüssel und zeigt die ganze Adresse und den QR-Code an. Bei umgeleiteter Ausgabe lässt es beides weg. Der Befehl `docker exec bittery bittery address` zeigt beides erneut an, ohne die Netzwerkverbindung zu prüfen.

Hat Docker das Volume angelegt, aber `docker ps -a` zeigt keinen Container namens `bittery`, behalte das Volume. Verwende unter [Aktualisieren](#aktualisieren) den Befehl, der mit `if marker=` beginnt. Ersetze das Image mit der Endung `:latest` durch das genaue Image aus der Fehlermeldung des Installationsskripts. Überspringe die Schritte zum Stoppen und Entfernen. Verwende das Volume nur, wenn du sicher bist, dass es zu dieser Installation gehört.

Bricht die Einrichtung nach dem Start des Containers ab, kann der Server weiterlaufen. Behalte das Volume. Mit dem folgenden Befehl prüfst du in einem vertrauenswürdigen Terminal erneut, ob der Server bereit ist und sein HTTPS-Schlüssel stimmt. Ergänze bei Bedarf `--host 192.168.1.20` mit deiner ursprünglichen Adresse. Container und Daten bleiben unverändert. Schlägt die Prüfung fehl, prüfe Adresse und Port, bevor du Geräte verbindest.

```bash
curl -fsSL https://github.com/bittery-org/bittery/releases/latest/download/install.sh | bash -s -- --check
```

1. **In der Desktop-App** wählst du **Ich habe eine Adresse** und fügst den ganzen Link aus dem Terminal ein. [Lege dein Konto an](/de/docs/getting-started/create-account) und bewahre dein Notfall-Kit auf. Das erste Konto erhält die Rolle **Inhaber**.
2. **Auf Android oder iOS** scannst du den QR-Code in Bittery oder fügst den Link ein. Melde dich mit deinem Konto, deinem Secret Key und deinem Master-Passwort an.
3. **Halte den Code geheim.** Hol ihn aus deinem eigenen Terminal oder von einer Person, der du die Verwaltung des Servers anvertraust. Er enthält den geheimen Teil der Adresse und den Fingerabdruck des öffentlichen Schlüssels. Bittery prüft den Schlüssel, bevor es vertrauliche Daten sendet. Du brauchst weder eine öffentliche Domain noch ein VPN-Konto oder einen Reverse Proxy und musst kein Zertifikat installieren.

Der Server spricht HTTPS auf dem einen freigegebenen Port. Ein Browser braucht weiterhin ein Zertifikat, dem er vertraut. Für die Web-App und Freigabelinks im Browser nimm die Einrichtung unten. Übergehe keine Zertifikatswarnung.

#### Von Hand mit direktem HTTPS starten

Für die manuelle Installation oder ein wiederhergestelltes Volume auf einem neuen Computer ersetze `192.168.1.20` an beiden Stellen. Statt `latest` kannst du eine genaue Versionsnummer einsetzen. Hast du noch das ursprüngliche Volume des Installationsskripts, folge den Schritten unter [Aktualisieren](#aktualisieren).

```bash
docker run -d --name bittery --restart unless-stopped --log-driver local \
  -p 192.168.1.20:3000:3000 -v bittery:/data \
  -e BITTERY_HTTPS_URL=https://192.168.1.20:3000 \
  ghcr.io/bittery-org/bittery:latest
docker exec bittery bittery address
```

### Für die Web-App oder einen Reverse Proxy starten

Starte nur diesen Container. [Dein Reverse Proxy](#mit-einem-reverse-proxy) oder auf Wunsch [Tailscale](#mit-tailscale) übernimmt HTTPS. Die voreingestellte Adresse funktioniert nur auf dem Server selbst.

1. **Führe diesen Befehl aus.** Docker lädt das Image und startet es. Bittery legt seine Datenbank und seine geheimen Werte selbst an.

   ```bash
   docker run -d --name bittery --restart unless-stopped \
     -p 127.0.0.1:3000:3000 -v bittery:/data \
     ghcr.io/bittery-org/bittery:latest
   ```

2. **Lass dir die ganze Adresse zeigen.** Der erste Start dauert einen Moment, der Befehl wartet darauf. Der Teil hinter dem `#` ist geheim. [Nur wer ihn hat](/de/docs/self-hosting/address), kommt zur Anmeldung.

   ```bash
   docker exec bittery bittery address
   ```

3. **Gib Bittery eine Adresse mit HTTPS.** Folge einem der nächsten beiden Abschnitte. Willst du Bittery nur auf diesem Rechner ausprobieren, kannst du das überspringen: Öffne die Adresse in Chrome oder Firefox. Safari braucht auch hier HTTPS.
4. **[Lege dein Konto an](/de/docs/getting-started/create-account).** Das erste Konto erhält die Rolle **Inhaber** und kann den Server verwalten.

> **Wichtig:** Lass `-v bittery:/data` in jedem Befehl stehen. In diesem Volume liegen deine Passwörter. Ohne einen Platz dafür startet Bittery nicht.

## Mit Tailscale

[Tailscale](https://tailscale.com) verbindet deine Geräte in einem privaten Netz. Fremde erreichen deinen Server dann gar nicht. Alle, die Bittery nutzen, brauchen Tailscale auf ihren Geräten. Freigabelinks bleiben in diesem Netz, bis du [Links für Außenstehende](/de/docs/self-hosting/share-links) einrichtest.

1. **Installiere Tailscale** auf dem Server und auf deinen Geräten und melde dich an.
2. **Schalte HTTPS für Bittery ein.** Der Befehl zeigt dir deine Adresse, zum Beispiel `https://nas.tail1234.ts.net`. Zeigt er zuerst einen Link, öffne ihn, erlaube HTTPS und führe den Befehl noch einmal aus.

   ```bash
   tailscale serve --bg 3000
   ```

3. **Nenne Bittery seine Adresse.** Ersetze das Beispiel durch deine. Die Daten bleiben im Volume, wenn du den Container entfernst.

   ```bash
   docker stop bittery && docker rm bittery
   docker run -d --name bittery --restart unless-stopped \
     -p 127.0.0.1:3000:3000 -v bittery:/data \
     -e WEB_APP_URL=https://nas.tail1234.ts.net \
     -e TRUST_PROXY_MODE=forwarded \
     ghcr.io/bittery-org/bittery:latest
   ```

4. **Öffne die ganze Adresse** auf einem deiner Geräte.

   ```bash
   docker exec bittery bittery address
   ```

## Mit einem Reverse Proxy

### Der Proxy leitet TLS unverändert weiter

Das Installationsskript prüft mit `--check` die ursprüngliche private Adresse an Port 3000. Prüfe eine eigene Adresse für die TLS-Weiterleitung gesondert.

Nimm die direkte Einrichtung oben. Leitet dein Proxy zum Beispiel TCP von `vault.example.com:443` an den Docker-Rechner unter `192.168.1.20:3000` weiter, behalte `-p 192.168.1.20:3000:3000` bei und setze `BITTERY_HTTPS_URL=https://vault.example.com`. Erlaube den Zugriff auf diesen Port nur dem Proxy. Bittery zeigt sein eigenes Zertifikat. Verbinde deine Geräte über den Link oder den QR-Code aus dem Terminal.

### TLS endet am Proxy

Lass `BITTERY_HTTPS_URL` weg und setze `WEB_APP_URL` auf die HTTPS-Adresse, unter der deine Geräte den Proxy erreichen. Bei einem privaten Firmenzertifikat gibst du Bittery den Fingerabdruck des **öffentlichen Schlüssels im Serverzertifikat des Proxys**. Verwende eine vertrauenswürdige Kopie des Zertifikats auf dem Proxy.

```bash
openssl x509 -in proxy.pem -noout -pubkey | openssl pkey -pubin -outform DER | openssl dgst -sha256
```

Setze `BITTERY_TLS_SPKI_SHA256` neben `WEB_APP_URL` im Befehl unten auf die 64 Hexadezimalstellen hinter `=`. Übernimm den Fingerabdruck nie aus einer ungeprüften Verbindung. Hol dir den Code mit `docker exec bittery bittery address`. Ohne Fingerabdruck vertrauen die Apps bei der ersten Einrichtung den Zertifikaten des Systems. Im Browser gelten immer dessen Regeln.

Dein Proxy kümmert sich um HTTPS und leitet alle Anfragen für eine Domain oder Subdomain an Bittery weiter. Regeln für einzelne Pfade brauchst du nicht.

1. **Trage Bittery in deinem Proxy ein.** Bei Caddy genügen diese Zeilen.

   ```text
   bittery.example.com {
       reverse_proxy 127.0.0.1:3000
   }
   ```

   Bei nginx gehört das in den `server`-Block deiner Domain. Die erste Zeile erlaubt große Anhänge.

   ```text
   client_max_body_size 200m;
   location / {
       proxy_pass http://127.0.0.1:3000;
       proxy_set_header X-Forwarded-For $remote_addr;
       proxy_read_timeout 90s;
   }
   ```

   Im Nginx Proxy Manager legst du einen **Proxy Host** mit dem Schema `http`, der IP-Adresse deines Servers und dem Port `3000` an. Fordere danach unter **SSL** ein Zertifikat an.

2. **Nenne Bittery seine Adresse.** Setze deine Domain ein.

   ```bash
   docker stop bittery && docker rm bittery
   docker run -d --name bittery --restart unless-stopped \
     -p 127.0.0.1:3000:3000 -v bittery:/data \
     -e WEB_APP_URL=https://bittery.example.com \
     -e TRUST_PROXY_MODE=forwarded \
     ghcr.io/bittery-org/bittery:latest
   ```

3. **Öffne die ganze Adresse.** `docker exec bittery bittery address` zeigt sie dir.

Läuft dein Proxy auf einem anderen Rechner oder in einem eigenen Container, erreicht er `127.0.0.1` nicht. Verwende dann `-p 3000:3000` und erlaube Port 3000 in deiner Firewall nur für den Proxy. Zwei Container können sich auch ein Docker-Netz teilen. Dann brauchst du kein `-p`, und der Proxy findet Bittery unter `http://bittery:3000`.

> **Wichtig:** Setze `TRUST_PROXY_MODE=forwarded` nur, wenn alle durch den Proxy müssen. Er sagt Bittery dann, wer anfragt, und die [Limits für Anmeldeversuche](/de/docs/self-hosting/configuration#anfragelimits) gelten für jeden Besucher einzeln. Lies auch, worauf es bei einem [eigenen Proxy](/de/docs/self-hosting/address#eigener-proxy) sonst ankommt.

## Weitere Einstellungen

Jede Einstellung hängst du mit `-e` an, zum Beispiel `-e SMTP_HOST=smtp.example.com` für [E-Mails](/de/docs/self-hosting/configuration#e-mail). Bittery funktioniert auch ohne E-Mail, dann reicht aber das Notfall-Kit allein zum Wiederherstellen eines Kontos. Alle [Einstellungen des Servers](/de/docs/self-hosting/configuration) funktionieren auch hier. Keine davon ist Pflicht, denn Datenbank, `JWT_SECRET` und `BITTERY_DOOR_KEY` legt Bittery selbst an.
### Eigene Datenbank oder eigener S3-Speicher

Du kannst dein eigenes PostgreSQL verwenden, deinen eigenen S3-Speicher oder beides. Setze `DATABASE_URL` für die [Datenbank](/de/docs/self-hosting/configuration#pflichtangaben) und die Werte mit `BITTERY_STORAGE_` für die [Dateien](/de/docs/self-hosting/configuration#dateispeicher). Entscheide das vor dem ersten Konto, denn Bittery zieht nichts um, was schon da ist.

| Was du setzt | Datenbank | Dateien | Was `bittery backup` sichert |
|---|---|---|---|
| Nichts | Im Volume | Im Volume | Datenbank und Dateien |
| S3-Speicher | Im Volume | Dein S3-Speicher | Nur die Datenbank. Sichere die Dateien bei deinem Anbieter. |
| `DATABASE_URL` | Deine Datenbank | Im Volume | Nichts. Sichere deine Datenbank und das Volume zusammen. |
| Beides | Deine Datenbank | Dein S3-Speicher | Nichts. Sichere deine Datenbank und deinen S3-Speicher zusammen. |

Mit `DATABASE_URL` legt Bittery auch vor einem Update keine Sicherung an. Mach dann vorher selbst eine. Behalte das Volume, solange etwas darin liegt: die Datenbank, deine Dateien oder die geheimen Werte, die Bittery angelegt hat. Ohne direktes HTTPS kannst du nur dann auf das Volume verzichten, wenn alles zusammenkommt: eigene Datenbank, eigener S3-Speicher und eigene Werte für `JWT_SECRET` und `BITTERY_DOOR_KEY`.

### Ein Ordner statt eines Volumes

Willst du die Daten als normale Dateien sehen, nimm einen Ordner und lass Bittery als dessen Besitzer laufen. `id -u` und `id -g` sind deine eigenen Nummern.

```bash
mkdir -p ~/bittery
docker run -d --name bittery --restart unless-stopped \
  -p 127.0.0.1:3000:3000 -v ~/bittery:/data --user "$(id -u):$(id -g)" \
  ghcr.io/bittery-org/bittery:latest
```

Bist du als `root` angemeldet, wie auf manchen NAS-Systemen, lass `--user` weg und führe für den Ordner stattdessen `chown 10001:10001` aus. Als root läuft die Datenbank nicht.

Verwende dasselbe `-v` und `--user` in jedem anderen Befehl auf dieser Seite, in dem `-v bittery:/data` steht.

Der Ordner muss auf einer Festplatte dieses Rechners liegen. Auf einer Netzwerkfreigabe kann eine Datenbank kaputtgehen.

## Sicherungen

**Auf diesem Computer** öffnest du in der Desktop-App **Einstellungen → Sicherungen des Servers → Ordner wählen**. Wähle einen vorhandenen Ordner auf einem zweiten Laufwerk, einem USB-Stick oder in einem synchronisierten Verzeichnis. Liegt die einzige Kopie auf dem Laptop, geht sie mit ihm verloren.

**Im Container** ergänzt du deinen Startbefehl neben `-v bittery:/data` um ein beschreibbares Volume wie `-v /mnt/usb/bittery:/backup`. Erstelle einen vorhandenen Container mit demselben Datenvolume und denselben Einstellungen neu. Gib dem Benutzer des Containers Schreibrechte im Ordner. Führe diesen Befehl in einem privaten Terminal ohne Aufzeichnung aus.

```bash
docker exec -it bittery bittery backup setup /backup
```

Schreibe den ganzen **Sicherungsschlüssel** auf Papier und gib ihn erneut ein. Bewahre ihn offline und getrennt vom Laufwerk auf. Der Server kann ihn nicht erneut anzeigen. Behalte auch das Notfall-Kit und das Master-Passwort aus der Zeit der jeweiligen Sicherung. Wenn du Ordner oder Schlüssel änderst, beginnt eine neue Reihe. Für ältere Dateien brauchst du weiter den alten Schlüssel.

Bittery prüft die erste Datei sofort. Solange der Server läuft, prüft er täglich, ob sich etwas geändert hat. Dann schreibt er eine verschlüsselte `.bittery`-Datei. Die letzten drei geprüften automatischen Sicherungen bleiben erhalten. Nur die letzte Umzugsdatei enthält die Servergeheimnisse und den direkten HTTPS-Schlüssel. **Jetzt sichern** oder `docker exec bittery bittery backup` erstellt eine zusätzliche Kopie, die du selbst löschst. Die letzte Sicherung und Warnungen siehst du in der Desktop-App und in der Verwaltung. Lass die versteckte Markierung im Ordner. Verbinde ein fehlendes Laufwerk wieder und versuche es erneut. Eine Datei mit der Endung `.part` ist unvollständig.

Lass auf dem Serverlaufwerk Platz für den Datenbankexport, ein temporäres Archiv und dessen verschlüsselte Kopie. Beide enthalten den Export und die lokalen Dateien. Das Ziellaufwerk braucht Platz für die neue Sicherung, bevor eine ältere gelöscht werden kann.

Unter Linux legt Bittery private Dateien an (`0600`). Bei einem Wechsel zwischen Desktop-App und Container überträgst du das Eigentum an der Datei und ihrem separaten Übertragungsordner auf den empfangenden Benutzer. Ohne `--user` läuft der Container mit der Benutzer-ID `10001`. Beschränke den Zugriff auf diesen Benutzer. Bei einem Umzug muss er die Datei umbenennen können. Wirf ein Wechsellaufwerk vor dem Abziehen sicher aus.

Nur was den Server erreicht hat, kommt mit. Sichere externe Datenbanken, S3-Dateien, Proxy-Schlüssel und Umgebungsvariablen separat. Die privaten Update-Ordner unter `/data/backups` sind unverschlüsselt. Synchronisiere niemals das Datenvolume selbst.

### Auf einem neuen Rechner

Stelle die Daten vor dem ersten Start wieder her. Verwende nach einem Verlust eine vertrauenswürdige Sicherung. Bei einem geplanten Umzug bleibt die geprüfte Identität erhalten. Folge dazu den Schritten unter **Mit einem vertrauenswürdigen Server umziehen**.

Hast du das Installationsskript verwendet, folge nach der Wiederherstellung der Anleitung [Von Hand mit direktem HTTPS starten](#von-hand-mit-direktem-https-starten). Verwende dasselbe Volume oder denselben Ordner und Benutzer wie beim Wiederherstellen. Ein neues Volume hat keine Installationskennung. Behalte den manuellen Befehl für Updates. Gib für S3 die bisherigen `BITTERY_STORAGE_`-Einstellungen oder eine private Datei mit `--env-file` für den richtigen Bucket an. Die Sicherung enthält die Dateien im Bucket nicht. Öffne einen Anhang, um den Zugriff zu prüfen.

### Nach Verlust oder bei Verdacht auf Missbrauch wiederherstellen

**Du verwendest die Desktop-App schon?** Die Wiederherstellung erscheint, wenn es keine lokalen Konten gibt. Möchtest du eine ältere Version zurückholen und die aktuellen Daten behalten, beende Bittery und verwende ein separates Benutzerkonto des Betriebssystems oder einen anderen Computer. Lass das ursprüngliche Profil unverändert. Wenn du dem bisherigen Server vertraust, synchronisiere zuerst und kläre ausstehende Änderungen. Entferne nie ein Konto mit unsynchronisierten Änderungen. Bei Verdacht auf Missbrauch bleibt der bisherige Server offline. Verwende dann einen vertrauenswürdigen Computer.

Auf einem neuen Computer wählst du in der Desktop-App **Serversicherung wiederherstellen**. Lass den geplanten Umzug ausgeschaltet, wähle die Datei und gib den Schlüssel vom Papier im Systemdialog ein. Dieselbe Datei funktioniert im Container. Passe Dateinamen und Volume an.

```bash
docker run --rm -it -v recovered:/data -v /mnt/usb/bittery:/backup:ro \
  ghcr.io/bittery-org/bittery:latest restore /backup/FILE.bittery
```

Starte den Container mit `-v recovered:/data`. Um einen laufenden Server zu ersetzen, verwende `docker exec -it bittery bittery restore /backup/FILE.bittery`. Das ersetzt die Daten. Spätere Änderungen auf dem Server gehen verloren. Bei einem falschen Schlüssel oder einer beschädigten oder unvollständigen Datei bricht Bittery ab. Scheitert der Datenbankimport nach der Prüfung, bleibt der Server aus. Behebe die Ursache, etwa zu wenig Speicherplatz. Starte dann den Container neu oder wähle in der Desktop-App erneut die Wiederherstellung. Die geprüfte Sicherung liegt schon bereit. Verwende bei Missbrauch eine vertrauenswürdige Sicherung aus der Zeit davor. Entferne vorher eigene Werte für `JWT_SECRET` und `BITTERY_DOOR_KEY`. Verwende für externen Speicher dieselben Einstellungen wie bei der Sicherung.

Scheitert die Wiederherstellung dauerhaft, lass die betroffene Installation ausgeschaltet und bewahre ihren gesamten Datenordner auf. Verwende eine ältere, intakte Sicherung in einem **neuen, leeren Volume** oder starte die Desktop-App unter einem anderen Benutzerkonto des Betriebssystems. Lösche niemals einen vorbereiteten Umzug und verwende seine Datei kein zweites Mal. Schließe ihn auf dem ursprünglichen Zielcomputer ab.

Bittery ersetzt den direkten HTTPS-Schlüssel und die Servergeheimnisse, meldet alle Geräte ab und beendet Freigabelinks, offene Einladungen und Prüfcodes. Ersetze einen betroffenen Proxy-Schlüssel am Proxy. Prüfe Mitglieder, frühere Anmeldedaten und Wiederherstellungsschlüssel vor der Freigabe. Prüfe den neuen Code von `docker exec bittery bittery address`, kopple jedes Gerät ausdrücklich neu und melde dich wieder an. Verwende die alte Adresse nicht mehr. Richte Sicherungen mit einem neuen Schlüssel ein.

### Mit einem vertrauenswürdigen Server umziehen

**Bevor du den alten Server stoppst**, prüfe, wie sich deine Geräte verbinden. Endet HTTPS am Proxy, behalte die öffentliche Adresse bei. Haben Geräte den Fingerabdruck des Proxy-Schlüssels gespeichert, behalte auch diesen Schlüssel. Leite Anfragen nach dem Umzug an den neuen Server weiter. Konten ohne gespeicherten Fingerabdruck brauchen weiter die bisherige Adresse. Das gilt auch für Geräte, die beim Umzug offline waren.

1. Synchronisiere alle Geräte. Kläre ausstehende und ungespeicherte Änderungen. Schalte den Reisemodus vor dem Umzug für jedes lokale Konto aus. Erstelle vor der Stilllegung eine aktuelle gewöhnliche Sicherung und bewahre sie auf einem anderen Laufwerk als die Umzugsdatei auf. Halte den Sicherungsschlüssel bereit. Wähle in der Desktop-App **Server umziehen** und gib den Schlüssel im Systemdialog ein. Bei einem Container mit eigener Datenbank, eigenen Dateien und eigenen Geheimnissen stoppst du das Original und startest dasselbe Image mit den beiden Volumes.

   ```bash
   docker stop bittery
   docker run --rm -it -v bittery:/data -v /mnt/usb/bittery:/backup \
     ghcr.io/bittery-org/bittery:latest move
   ```

2. Lass den alten Server ausgeschaltet. Übertrage die fertige Datei `bittery-move-….bittery` genau einmal. **Behalte den ursprünglichen Dateinamen bei.** Die Prüfsumme im Namen muss zum Dateiinhalt passen. An ihr erkennt Bittery die zugehörige `.used`-Datei. Wähle auf dem neuen Computer **Geplanter Umzug** oder verwende ein leeres Datenvolume und eine beschreibbare Sicherungsablage. Ersetze `FILE.bittery` unten durch den vollständigen ursprünglichen Dateinamen.

   ```bash
   docker run --rm -it -v new-server:/data -v /mnt/usb/bittery:/backup \
     ghcr.io/bittery-org/bittery:latest restore /backup/FILE.bittery --move
   ```

3. Starte den Container mit dem wiederhergestellten Volume `-v new-server:/data`. Beim Umzug von der Desktop-App folgst du der Anleitung [Von Hand mit direktem HTTPS starten](#von-hand-mit-direktem-https-starten). Ersetze im Beispiel `-v bittery:/data` durch `-v new-server:/data`. Verwende bei der Portfreigabe und in `BITTERY_HTTPS_URL` die erreichbare IP-Adresse des neuen Rechners. Der direkte HTTPS-Schlüssel, der geheime Teil der Adresse, die Sitzungen und der Synchronisierungsverlauf bleiben erhalten. Der alte Server verweigert den Neustart. Seine lokalen Konten bleiben gesperrt, auch in der Browsererweiterung. Behalte die gespeicherten Daten, bis du die neue Adresse geprüft hast. Die Datei erhält die Endung `.used`. Falls ein synchronisierter Ordner die ursprüngliche Datei wiederherstellt, behalte die `.used`-Datei und schließe den Umzug auf dem ersten Zielcomputer ab. Dupliziere die Datei nicht. Eine Offline-Datei kann nicht verhindern, dass jemand eine Kopie anderswo startet. Prüfe den neuen Server und lösche zuerst alle wiederhergestellten Kopien sicher, dann die `.used`-Datei.
4. Bei einem Container führst du auf dem neuen Server in einem vertrauenswürdigen Terminal `docker exec bittery bittery address` aus. Bei der Desktop-App meldest du dich auf dem neuen Computer an und aktivierst in den Einstellungen **Zugriff für andere Geräte**. Halte den Kopplungscode geheim. Richte die Sicherungen auf dem neuen Rechner wieder ein.
5. Entsperre dein bisheriges Konto auf jedem Gerät, auch wenn es beim Umzug offline war. Ist die Adresse gleich geblieben, prüfe nur die Synchronisierung. Hat sie sich geändert und siehst du **Einstellungen → Serveradressen**, scanne dort den neuen Code oder füge den Link ein und wähle **Prüfen und hinzufügen**. Fehlt die Einstellung, verwende weiter die bisherige Adresse. Brich ab, wenn der Serverschlüssel abweicht. Bestätige für einen geplanten Umzug keinen Ersatzschlüssel. Prüfe nach der Synchronisierung, ob deine letzten Änderungen da sind.
6. Behalte auf dem Laptop mit dem alten Server die gesperrte Kopie. Wähle **Anderes Konto → Konto hinzufügen** und füge den geprüften Link ein. Melde dich mit deiner bisherigen E-Mail-Adresse, deinem Secret Key und deinem Master-Passwort an. Gib das Konto erneut für die Browsererweiterung frei.

**Bricht der Export ab**, verbinde das Laufwerk wieder und wiederhole den Umzugsbefehl oder öffne die Desktop-App erneut. Ist der alte Server schon stillgelegt und das Laufwerk nicht verfügbar oder voll, wähle in der Desktop-App einen Ersatzordner oder binde einen anderen Ordner als `/backup` ein und verwende `move --to /backup`. Stelle vorher sicher, dass kein anderer Server die Datei erhalten hat. Bewahre das Original auch dann auf, wenn die Erfolgsmeldung ausblieb. Verwende es, wenn es vollständig ist. Hat der Import schon begonnen, schließe ihn auf diesem Computer ab. Entferne übrige Kopien erst, wenn du den neuen Server geprüft hast.

**Geht die Datei nach erfolgreichem Export vor dem Import verloren**, kann der alte Server sie nicht erneut ausgeben. Lass ihn ausgeschaltet und [stelle eine gewöhnliche Sicherung wieder her](#nach-verlust-oder-bei-verdacht-auf-missbrauch-wiederherstellen), ohne `--move`. Änderungen seit dieser Sicherung können verloren gehen. Prüfe die neue Identität und kopple jedes Gerät erneut.

## Aktualisieren

Halte deinen ursprünglichen Startbefehl und die Einstellungen bereit, bevor du den Container entfernst. Hast du eine eigene Datenbank, S3 oder andere Einstellungen ergänzt, übernimm dieselbe `DATABASE_URL`, die `BITTERY_STORAGE_`-Werte, Geheimnisse, eingebundene Ordner und Netzwerkoptionen. Hast du `--env-file` verwendet, bewahre die Datei sicher auf. Die HTTPS-Prüfung bestätigt den Serverschlüssel und die Erreichbarkeit. Sie kann nicht feststellen, welche Datenbank du geöffnet hast.

Lade das neue Image, bevor du den Container stoppst und entfernst. Behalte das Volume.

```bash
docker pull ghcr.io/bittery-org/bittery:latest &&
  docker stop bittery && docker rm bittery
```

Bei einer manuellen Installation wiederhole deinen ursprünglichen Startbefehl mit dem neuen Image. **Der folgende Bash-Befehl gilt für die Standardeinstellungen des Installationsskripts.** Hast du den Container angepasst, ergänze vor dem Image-Namen alle bisherigen Optionen, zum Beispiel `--env-file "$HOME/bittery.env"`, wenn du diese Datei verwendet hast. Ersetze `192.168.1.20` an allen drei Stellen durch die bisherige Adresse. Das Volume enthält die Kennung der Installation und den Serverschlüssel. Der neue Container übernimmt beides, damit du die Verbindung erneut prüfen kannst.

```bash
if marker=$(docker volume inspect --format '{{index .Labels "org.bittery.install"}}' bittery) &&
  [[ "$marker" =~ ^[0-9a-f]{32}$ ]]; then
  docker run -d --name bittery --restart unless-stopped --log-driver local \
    --label "org.bittery.install=$marker" \
    -p 192.168.1.20:3000:3000 -v bittery:/data \
    -e BITTERY_HTTPS_URL=https://192.168.1.20:3000 \
    ghcr.io/bittery-org/bittery:latest &&
  curl -fsSL https://github.com/bittery-org/bittery/releases/latest/download/install.sh | bash -s -- --check --host 192.168.1.20
else
  echo 'Keine Installationskennung. Prüfe das Volume. Verwende für ein wiederhergestelltes Volume den manuellen Startbefehl.' >&2
fi
```

Ändert die neue Version die Datenbank, legt Bittery vorher eine Sicherung an, außer bei einer [eigenen Datenbank](#eigene-datenbank-oder-eigener-s3-speicher). Die neuesten drei bleiben in `/data/backups`. Jede ist ein Ordner. Der Name beginnt mit `update-` und nennt beide Versionen, zum Beispiel `update-0.7.0-to-0.8.0-2027-01-31-030000`. Auch deine Dateien sind darin, nur die in deinem eigenen S3-Speicher nicht. Auf den meisten Festplatten belegen sie dabei keinen doppelten Platz. Eine Datei, die du endgültig löschst, bleibt in diesen Sicherungen, bis drei neuere sie abgelöst haben.

### Wieder mit der alten Version starten

Eine ältere Version kann eine inzwischen geänderte Datenbank nicht lesen. Sie braucht deshalb die Sicherung von vor dem Update. Alles, was danach auf dem Server hinzugekommen ist, geht dort verloren. Der zweite Befehl zeigt die Sicherungen, auch wenn die neue Version nicht startet. Verwende die Version, die im Namen der Sicherung zuerst steht.

```bash
docker stop bittery && docker rm bittery
docker run --rm -v bittery:/data --entrypoint ls \
  ghcr.io/bittery-org/bittery:0.7.0 /data/backups
docker run --rm -v bittery:/data ghcr.io/bittery-org/bittery:0.7.0 \
  restore /data/backups/update-0.7.0-to-0.8.0-2027-01-31-030000 --yes
```

Starte Bittery mit dem manuellen Befehl. Hast du noch das ursprüngliche Volume des Installationsskripts, nimm unter [Aktualisieren](#aktualisieren) den Befehl, der mit `if marker=` beginnt. Behalte deine eigenen Einstellungen und ersetze `:latest` durch `:0.7.0`. Bei der Rückkehr zur älteren Version behält Bittery die aktuellen Servergeheimnisse, meldet alle Geräte ab und beendet aktive Freigabelinks, offene Einladungen und Prüfcodes.

## Wenn etwas nicht klappt

```bash
docker logs --tail 50 bittery
```

| Was du siehst | Was hilft |
|---|---|
| Der Browser sagt, der Server ist geschlossen | Öffne die ganze Adresse mit dem Teil hinter dem `#`. |
| Die Seite verlangt HTTPS | Richte [Tailscale](#mit-tailscale) oder einen [Reverse Proxy](#mit-einem-reverse-proxy) ein. |
| `Bittery may not write into /data` | Lass Bittery als Besitzer [deines Ordners](#ein-ordner-statt-eines-volumes) laufen oder nimm ein Volume. |
| `Another Bittery already uses /data` | Ein zweiter Container hat dasselbe Volume. Halte einen davon an. |
| Anhänge lassen sich nicht hochladen | `WEB_APP_URL` muss die Adresse sein, die in deinem Browser steht. Prüfe bei nginx auch `client_max_body_size`. |
