---
title: Bittery selbst betreiben
description: Vergleiche die Einrichtung mit einem Container, mit Docker Compose und direkt auf deinem Computer.
order: 1
---

Du entscheidest, wo deine Tresore liegen und welche Geräte sich mit deinem Server verbinden. Bittery ist Open Source. Alle Funktionen sind ohne Abo verfügbar.

## Wie möchtest du Bittery betreiben?

- **Auf einem Heimserver oder NAS.** [Ein Container](/de/docs/self-hosting/one-container) hält deine Geräte auch dann auf dem gleichen Stand, wenn dein Laptop schläft. Die Daten liegen in einem Volume.
- **Unter deiner eigenen Domain.** [Docker Compose](/de/docs/self-hosting/docker-compose) richtet auf einem Linux-Server die Web-App und HTTPS ein. Du kannst dein Team über Einladungslinks hinzufügen.
- **Auf deinem Computer.** Wähle in der Desktop-App **Auf diesem Computer**. Bittery startet einen [privaten Server](/de/docs/self-hosting/desktop) samt Datenbank. Das geht offline und ohne Docker. Weitere Geräte kannst du später im WLAN verbinden. Beendest du die App, stoppt auch der Server.

Hast du schon einen Server? Wähle in der Desktop-App **Ich habe eine Adresse** und füge den ganzen Link ein, einschließlich des geheimen Teils hinter dem `#`.

## Was du für einen separaten Server brauchst

- Mindestens 1 vCPU und 1 GB Arbeitsspeicher. Wir empfehlen 2 vCPUs und 2 GB.
- Für Desktop und Telefon im privaten Netz reicht eine erreichbare IP-Adresse. Für eine öffentliche Website brauchst du eine Domain, die auf den Server zeigt.
- PostgreSQL ab Version 15, mitgeliefert oder extern. Der eine Container bringt es mit.
- Für einen Container brauchst du Docker. Nur für mehrere Container brauchst du zusätzlich Docker Compose v2.

Für eigene Container findest du alle Umgebungsvariablen unter [Server konfigurieren](/de/docs/self-hosting/configuration). Die [Railway-Vorlage](/de/docs/self-hosting/railway) ist in Vorbereitung.

## Was Docker Compose startet

| Dienst | Aufgabe |
|---|---|
| Server | Die API in Rust prüft Anmeldungen, synchronisiert Änderungen und speichert verschlüsselte Einträge. |
| Web | nginx liefert die Web-App aus, mit der du deine Tresore im Browser öffnest. |
| Caddy | Der Reverse Proxy verteilt Anfragen an Web-App und Server. Bei Docker Compose richtet er HTTPS mit Let's Encrypt ein. |

Mit Docker Compose kannst du zwei weitere Dienste direkt auf deinem Server starten. Du wählst sie über `COMPOSE_PROFILES` in `.env` aus. Für jeden kannst du auch einen externen Dienst verwenden.

| Dienst | Profil | Aufgabe |
|---|---|---|
| PostgreSQL | `builtin-db` | Speichert zum Beispiel Konten, Tresore und verschlüsselte Einträge. |
| Silo | `storage` | Speichert Anhänge und Bilder in einem S3-kompatiblen Speicher. |

## Das erste Konto anlegen

[Lege dein Konto an](/de/docs/getting-started/create-account) und sichere dein Notfall-Kit. Das erste Konto erhält die Rolle **Inhaber**. Nutzt du die Web-App, öffne die [ganze Serveradresse](/de/docs/self-hosting/address). Über **Team** kannst du weitere Personen einladen.

## Was du schützen musst

Bittery verschlüsselt die Einträge auf deinem Gerät. Wer nur eine Kopie der Datenbank hat, kann damit keinen Tresor öffnen. Um deine Schlüssel aus deinen Anmeldedaten abzuleiten, braucht Bittery dein Master-Passwort und deinen Secret Key.

Beim Teilen nennt der laufende Server deiner App den öffentlichen Schlüssel der anderen Person. Wer den Server kontrolliert, kann beim ersten Teilen einen falschen Schlüssel nennen und so diesen Tresor lesen. Du kannst vorher [acht Wörter vergleichen](/de/docs/security/zero-knowledge#vor-der-freigabe).

> **Wichtig:** Verwende für öffentliche Adressen immer HTTPS. In einem geschützten privaten Netz kannst du HTTP außerhalb des eigenen Rechners ausnahmsweise erlauben. Das ist zunächst ausgeschaltet und erfordert zusätzlich für jedes betroffene Konto eine Bestätigung in der App. Die Web-App braucht dort weiterhin HTTPS.

Verwende für Server und Web-App immer dieselbe feste Version. [Aktualisiere beide zusammen](/de/docs/self-hosting/updating).
