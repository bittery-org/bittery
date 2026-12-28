---
title: Bittery aktualisieren
description: Bringe Server und Web-App gemeinsam auf eine neue Version und prüfe danach, ob beide laufen.
order: 7
---

Lies vorab die [Hinweise zur Version](https://github.com/bittery-org/bittery/releases). Prüfe, ob neue Einstellungen nötig sind. Verwende für Server und Web-App dieselbe Versionsnummer. Die Beispiele verwenden `0.7.0` als neue Version und `0.6.0` als bisherige Version.

> **Wichtig:** Version `0.5.2` und ältere kannst du nicht aktualisieren. Mit `0.6.0` beginnt eine neue Datenbank. Der Server lässt eine alte unverändert und startet damit nicht. Exportiere deine Einträge in der alten Version, [installiere Bittery](/de/docs/self-hosting/docker-compose) mit einer leeren Datenbank neu und importiere sie dort.

## Docker Compose

Installiere vor dem Update Python 3. Damit prüft das Skript bei der Rückkehr zur vorherigen Version das Ziel der Wiederherstellung. Das Skript aus Version 0.6.0 prüft vor dem Update noch nicht, ob Python 3 vorhanden ist.

1. **Starte das Update im Installationsordner.** Passe den Pfad und die Versionsnummer an.

   ```bash
   cd ~/bittery
   ./bittery update 0.7.0
   ```

2. **Prüfe die Ausgabe.** Das Skript lädt zuerst die Dateien und Images der neuen Version. Für die [Sicherung](/de/docs/self-hosting/docker-compose#sicherungen) hält es Bittery an. Erst dann wechselt es die Version und startet die Dienste. Der Server passt die Datenbank beim Start selbst an. Am Ende prüft das Skript die Dienste und den Zugang.
3. **Vergleiche angepasste Dateien.** Hast du `docker-compose.yml` oder `Caddyfile` geändert, bleibt deine Fassung erhalten. Die neue steht mit der Versionsnummer im Namen daneben. Übernimm die Änderungen, die du brauchst.

## Ein Container

Lade das neue Image und starte den Container neu. Bittery sichert die Datenbank selbst, bevor eine neue Version sie ändert. Siehe [Aktualisieren](/de/docs/self-hosting/one-container#aktualisieren).

## Railway

Sichere die Datenbank und die Dateien im Bucket. Stelle **Server** und **Web** auf dieselbe Version um und starte beide gemeinsam. Die Schritte stehen unter [Railway aktualisieren](/de/docs/self-hosting/railway#aktualisieren).

## Zur früheren Version zurückkehren

> **Wichtig:** Eine ältere Version kann eine inzwischen geänderte Datenbank nicht lesen. Das Update-Skript lehnt ältere Versionen ab. Verwende eine Sicherung von vor dem Update. Alles, was danach auf dem Server hinzugekommen ist, geht dort verloren.

Mit einem Container [startest du das ältere Image mit dieser Sicherung](/de/docs/self-hosting/one-container#wieder-mit-der-alten-version-starten).

Bei Docker Compose stellst du die damalige Version und die Daten zusammen wieder her. Prüfe den Dateinamen und ersetze das Beispiel. Lies vorher, [was die Wiederherstellung ändert](/de/docs/self-hosting/docker-compose#sicherung-wiederherstellen).

```bash
ls backups
./bittery restore backups/bittery-0.6.0-2027-01-31-120000.tar
```

## Zustand prüfen

Führe die Prüfung im Installationsordner aus. Sie prüft auch die Datenbank und stoppt Bittery, wenn die Anmeldung ohne den geheimen Teil der Adresse erreichbar ist. Unter `/healthz` siehst du nur, ob der Server selbst antwortet. Mit `Ctrl+C` beendest du die Anzeige der Protokolle.

```bash
./bittery check
docker compose logs -f server
```
