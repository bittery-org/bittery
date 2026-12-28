---
title: Bittery selbst betreiben
description: Wähle zwischen einem Container, Docker Compose und Railway und prüfe, was dein Server braucht.
order: 1
---

Auf deinem Server legst du das erste Konto an und lädst dein Team ein. Ihr könnt Tresore teilen, Freigabelinks verschicken und Anhänge speichern. Bittery ist Open Source. Alle Funktionen stehen allen zur Verfügung. Du brauchst weder eine Lizenzdatei noch ein Abo.

## Wie möchtest du Bittery betreiben?

- **Auf deinem Laptop.** [Nutze die Desktop-App als Server](/de/docs/self-hosting/desktop) und verbinde weitere Geräte in deinem WLAN.
- **Du hast ein NAS oder einen kleinen Server zu Hause.** [Mit einem Container](/de/docs/self-hosting/one-container) startest du alles mit einem Befehl. Deine Daten liegen in einem Volume.
- **Du hast einen Linux-Server mit Domain.** [Server mit Docker Compose einrichten](/de/docs/self-hosting/docker-compose) führt dich von einem Installationsbefehl bis zum ersten Konto.
- **Bei einem Anbieter.** Die [Railway-Vorlage](/de/docs/self-hosting/railway) ist in Vorbereitung. Findest du bei einem Dienst wie PikaPods ein Angebot zur Installation mit einem Klick, prüfe, wer es pflegt, welches Image und welche Version es nutzt und wie du deine Daten exportierst. Für einen Container brauchst du dauerhaften lokalen Speicher unter `/data`, HTTPS und einen privaten Zugang für `bittery address`. Du wählst und bezahlst den Anbieter selbst. Bittery stellt kein Hosting bereit und verwaltet kein DNS.
- **Du verwaltest die Container selbst.** Binde die Images zum Beispiel in Kubernetes oder Nomad ein. Unter [Server konfigurieren](/de/docs/self-hosting/configuration) findest du die Umgebungsvariablen.

## Was du brauchst

- Mindestens 1 vCPU und 1 GB Arbeitsspeicher. Wir empfehlen 2 vCPUs und 2 GB.
- Für Desktop und Telefon im privaten Netz reicht eine erreichbare IP-Adresse. Für eine öffentliche Website brauchst du eine Domain, die auf den Server zeigt.
- PostgreSQL ab Version 15, mitgeliefert oder extern. Der eine Container bringt es mit.
- Für einen Container brauchst du Docker. Nur für mehrere Container brauchst du zusätzlich Docker Compose v2.

## Was auf dem Server läuft

Ein Container kann Desktop und Telefon direkt über HTTPS verbinden. Für die Web-App kannst du deinen Reverse Proxy davorschalten. Bei Docker Compose hat jeder Teil einen eigenen Container.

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

1. **Öffne die ganze Serveradresse.** Du brauchst auch den geheimen Teil hinter dem `#`. Ohne ihn gelangen Fremde nicht zur Anmeldung. Freigabelinks können sie trotzdem öffnen, solange du das erlaubst.
2. **[Lege dein Konto an](/de/docs/getting-started/create-account).** Das erste Konto erhält die Rolle **Inhaber** und damit auch die Rechte eines Admins.
3. **Öffne die Seite Team.** Alle weiteren Personen brauchen einen Einladungslink. Er enthält die ganze Serveradresse. Unter [Wer kommt herein?](/de/docs/self-hosting/address) erfährst du, wie du den Zugang prüfst.

## Was du schützen musst

Bittery verschlüsselt die Einträge auf deinem Gerät. Wer nur eine Kopie der Datenbank hat, kann damit keinen Tresor öffnen. Um deine Schlüssel aus deinen Anmeldedaten abzuleiten, braucht Bittery dein Master-Passwort und deinen Secret Key.

Beim Teilen nennt der laufende Server deiner App den öffentlichen Schlüssel der anderen Person. Wer den Server kontrolliert, kann beim ersten Teilen einen falschen Schlüssel nennen und so diesen Tresor lesen. Du kannst vorher [acht Wörter vergleichen](/de/docs/security/zero-knowledge#vor-der-freigabe).

> **Wichtig:** Verwende für öffentliche Adressen immer HTTPS. In einem geschützten privaten Netz kannst du HTTP außerhalb des eigenen Rechners ausnahmsweise erlauben. Das ist zunächst ausgeschaltet und erfordert zusätzlich für jedes betroffene Konto eine Bestätigung in der App. Die Web-App braucht dort weiterhin HTTPS.

Verwende für Server und Web-App immer dieselbe feste Version. [Aktualisiere beide zusammen](/de/docs/self-hosting/updating).
