---
title: Links für Außenstehende
description: Lass andere einen Freigabelink im Browser öffnen, während Anmeldung, Tresore und Synchronisierung im privaten Netz bleiben.
order: 8
---

Standardmäßig verwendet der [einzelne Container](/de/docs/self-hosting/one-container) die private Webadresse für Freigabelinks. Er öffnet keinen weiteren Port. Damit jemand außerhalb deines Netzes einen Link öffnen kann, gib den Links eine eigene HTTPS-Adresse, etwa `https://share.example.com`. Wer den Link bekommt, braucht nur einen Browser.

**Gib nur den Port für Freigabelinks frei.** Der Server selbst, meist auf Port 3000, bleibt privat. Leite keine öffentliche Adresse dorthin, auch mit einem Filter für einzelne Pfade. Auf dem Freigabeport gibt es nur die Seite für Empfänger, ihre Dateien und vier Anfragen, um einen Link zu prüfen, ihn zu öffnen, einen Code zu schicken oder mit einem Code zu öffnen. Auch mit einem anderen Host-Header kommt man dort nicht zur Anmeldung.

**Prüfe vor der Freigabe alle aktiven Links.** Auch früher erstellte Links funktionieren dann unter beiden Adressen. Widerrufe vor dem Einschalten alle Links, die privat bleiben sollen.

## Ein Container

1. Wähle einen eigenen Hostnamen, den du kontrollierst. Lass ihn auf deinen Reverse-Proxy zeigen. Richte HTTPS mit einem Zertifikat ein, dem der Browser des Empfängers vertraut. Der QR-Code zum Verbinden funktioniert nur mit den Bittery-Apps. Bitte niemanden, eine Zertifikatswarnung zu übergehen.
2. Behalte das Volume, die private Adresse, die bisherige Portfreigabe und alle anderen Einstellungen bei. Ergänze deinen Befehl für `docker run` vor dem Namen des Images um die folgenden Zeilen und erstelle den Container neu. Im Beispiel läuft der Proxy auf demselben Rechner. Ersetze die IP-Adresse durch die Absenderadresse des Proxys **aus Sicht des Containers**. Bei einer Docker-Bridge kann das die Adresse des Gateways sein. Prüfe das in deinem Netz.

   ```bash
   -e SHARE_LINK_URL=https://share.example.com \
   -e SHARE_LINK_PROXY_IP=172.17.0.1 \
   -p 127.0.0.1:3031:3031 \
   ```

3. Leite alle Anfragen für diesen Host unverändert an `http://127.0.0.1:3031` weiter. Dort läuft unverschlüsseltes HTTP. Nur dein vertrauenswürdiger Proxy darf diesen Port erreichen. Überschreibe `X-Forwarded-For` mit der IP-Adresse des Besuchers. Schalte die Komprimierung der Seitendateien ein, um beim Hochladen Bandbreite zu sparen. Protokolliere weder Pfade noch Header oder Inhalte der Anfragen. Schalte den Cache aus. Wer den Proxy kontrolliert, kann den Code ändern, den der Browser lädt.

   Für Caddy auf demselben Rechner genügt zum Beispiel dieser Eintrag im Caddyfile. Caddy setzt die Besucheradresse standardmäßig selbst. Lass das Zugriffsprotokoll ausgeschaltet.

   ```caddyfile
   share.example.com {
       encode gzip
       reverse_proxy 127.0.0.1:3031
   }
   ```

4. Öffne außerhalb deines Netzes einen Link zu einem harmlosen Testeintrag. Prüfe, dass `https://share.example.com/open` und `/api/meta` den Status 404 liefern. Siehst du die App, entferne die öffentliche Weiterleitung und prüfe den Zielport.

| Einstellung | Standard | Wirkung |
| --- | --- | --- |
| `SHARE_LINK_URL` | leer | HTTPS-Adresse für neue Links. Verwende einen anderen Host als beim privaten Server, ohne Pfad, Zugangsdaten, Abfrage oder Fragment. |
| `SHARE_LINK_PORT` | `3031` | HTTP-Port im Container. Er muss sich vom Hauptport unterscheiden und öffnet sich erst mit einer Freigabeadresse. |
| `SHARE_LINK_PROXY_IP` | leer | Nur von diesem Absender zählt die letzte weitergeleitete Adresse für die Anfragelimits. Sonst zählt der Server den direkten Absender und alle hinter einem Proxy teilen sich sein Limit. Diese Einstellung ist unabhängig von `TRUST_PROXY_MODE`. |

## Auf diesem Computer in der Desktop-App

Richte denselben HTTPS-Proxy auf dem Laptop ein und leite nur an `127.0.0.1:3031` weiter. Erst wenn du unter **Einstellungen → Links für Außenstehende** die HTTPS-Adresse einträgst und mit dem Masterpasswort eines entsperrten lokalen Kontos bestätigst, öffnet Bittery diesen Port. Der Proxy muss die Header zur Weiterleitung überschreiben. Führe auf dem Computer nur vertrauenswürdige Programme aus. Der Schalter zeigt, ob der lokale Port offen ist. Prüfe selbst, ob die Adresse von außen erreichbar ist.

Bis dahin kannst du keine Links erstellen. Der Computer muss wach und verbunden sein und Bittery muss laufen. Wenn du die Tresore sperrst oder dich abmeldest, bleiben die Links erreichbar. Wenn du Bittery beendest, schließt sich der Port bis zum nächsten Start. Entfernst oder löschst du das Konto, mit dem du Links eingeschaltet hast, oder löschst du alle Daten des Geräts in Bittery, erlischt die Freigabe. Um Links danach wieder einzuschalten, bestätige die Freigabe erneut mit deinem Masterpasswort. Bittery betreibt keinen Vermittlungsdienst und speichert keine Kopie für dich. Links für bestimmte E-Mail-Adressen brauchen einen Mailserver. Der lokale Server in der Desktop-App versendet keine E-Mails.

## Zugang abschalten

Entferne die öffentliche Weiterleitung, die Freigabeeinstellungen und die Portfreigabe des Containers oder schalte die Option in der Desktop-App aus. Beim Container funktionieren bisherige Links weiterhin unter der privaten Webadresse. Die Desktop-App allein hat keine private Webseite für Empfänger. Kann die Desktop-App die Änderung nicht speichern, schließt sie den Port trotzdem sofort. Entferne die gespeicherte Adresse vor dem Neustart.

Beim Betrieb im Container kannst du unter **Verwaltung → Wer kommt herein? → Links nach draußen** alle Links auf beiden Adressen abschalten, auch für Personen mit der ganzen Serveradresse. Für den lokalen Server in der Desktop-App gibt es diese Verwaltungsseite nicht. Schalte dort **Links für Außenstehende** aus oder widerrufe einzelne Links.

Ablaufzeit, einmalige Nutzung, Widerruf und Anfragelimits gelten für beide gemeinsam. Der Schlüssel hinter dem `#` bleibt im Browser. Gib den vollständigen Link immer vertraulich weiter.
