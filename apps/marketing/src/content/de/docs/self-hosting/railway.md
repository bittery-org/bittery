---
title: Server auf Railway einrichten
description: Lege die Dienste mit der Railway-Vorlage an, verbinde deine Domain und erstelle das erste Konto.
order: 4
---

Mit der Railway-Vorlage richtest du Bittery in deinem eigenen Projekt ein. Sie startet vier Dienste und legt einen Speicher für Dateien an. Die Web-App und die API haben dieselbe öffentliche HTTPS-Adresse.

> **Wichtig:** Die Vorlage ist noch nicht öffentlich. Bis dahin [richte einen eigenen Server ein](/de/docs/self-hosting/docker-compose).

## Projekt anlegen

1. **Öffne die Bittery-Vorlage bei Railway.** Wähle **Deploy Now**. Die Vorlage trägt alle nötigen Werte für dich ein.
2. **Wähle die Domain.** Du kannst die Adresse von Railway behalten. Für eine eigene Domain öffne **Caddy → Settings → Networking**. Lege sie am besten vor der ersten Anmeldung fest, weil die Adresse auf jedem Notfall-Kit steht. Wähle nach jeder Änderung der Adresse beim neuesten Deployment von **Server** **Redeploy**. Bis dahin scheitern Registrierung und Anmeldung mit „This server is not known under the address that the client uses.“
3. **Erlaube Uploads aus dem Browser.** Öffne **Bucket → Settings → Browser access (CORS)** und füge eine Regel für **Any website** hinzu. Lass die übrigen Werte stehen und übernimm die Änderung mit **Deploy**. Ohne diese Regel kann die Web-App keine Dateien hochladen oder öffnen. Der Bucket bleibt privat.
4. **Öffne die ganze Serveradresse.** Unter **Server → Variables** steht `BITTERY_ADDRESS`. Kopiere den ganzen Wert in den Browser, einschließlich des geheimen Teils hinter dem `#`. Die Domain allein führt nicht zur Anmeldung.
5. **[Lege dein Konto an](/de/docs/getting-started/create-account).** Mit dem ersten Konto bist du **Inhaber** des Teams und verwaltest den Server. Weitere Personen lädst du über **Team** ein.

## Was es kostet

Railway berechnet, was deine Dienste verbrauchen. Sieh dir die [Preise von Railway](https://docs.railway.com/pricing/plans) an und prüfe nach ein paar Tagen **Usage**. Die kostenlose Testphase reicht für einen ersten Blick, aber nicht für deine Passwörter. Ist ihr Guthaben aufgebraucht, bleibt dein Server stehen.

Bittery bekommt einen Anteil von dem, was Railway dir berechnet, bis zu 25 %. Du zahlst dadurch nicht mehr.

## Was die Vorlage einrichtet

| Dienst | Aufgabe |
|---|---|
| **Caddy** | Nimmt als einziger Dienst öffentliche Anfragen an. Leitet `/api/*`, `/cdn/*`, `/favicon/*` und `/healthz` an **Server** weiter, alles andere an **Web**. |
| **Server** | Prüft Anmeldungen, synchronisiert Änderungen und speichert verschlüsselte Einträge. |
| **Web** | Liefert die Web-App aus. |
| **Postgres** | Enthält die Datenbank. |
| **Bucket** | Speichert Anhänge und Bilder. |

Railway nimmt die HTTPS-Verbindung entgegen. Caddy erreicht die beiden Apps über `SERVER` und `WEB` im privaten Netz. Die Vorlage setzt `WEB_APP_URL` und `CORS_ORIGIN` auf die öffentliche Adresse von Caddy und ergänzt für `BITTERY_ADDRESS` den geheimen Teil aus `BITTERY_DOOR_KEY`. Für den Bucket gilt `BITTERY_STORAGE_URL_STYLE=virtual`. Weitere [Einstellungen](/de/docs/self-hosting/configuration) änderst du bei **Server**.

## Wem du vertraust

Eine Kopie der Datenbank öffnet keinen Tresor. Wer den laufenden Server kontrolliert, kann aber die Web-App verändern oder beim ersten Teilen einen falschen Schlüssel nennen. Die Desktop-App kommt aus anderer Quelle. Vor dem Teilen kannst du [acht Wörter vergleichen](/de/docs/security/zero-knowledge#vor-der-freigabe).

## E-Mail

Prüfe, ob Railway [ausgehende SMTP-Verbindungen erlaubt](https://docs.railway.com/networking/outbound-networking#email-delivery). Wenn ja, trage die [SMTP-Einstellungen](/de/docs/self-hosting/configuration#e-mail) bei **Server** ein. Ohne E-Mail [reicht der Recovery Key allein zum Wiederherstellen](/de/docs/self-hosting/configuration#e-mail), und Freigabelinks lassen sich nicht auf bestimmte E-Mail-Adressen beschränken.

## Sicherungen

Öffne **Postgres → Backups**. Dort kannst du die Datenbank sichern, einen Zeitplan einrichten und eine Sicherung wiederherstellen. Die Sicherungen liegen bei Railway. Löschst du das Volume oder das Projekt, gehen auch diese Sicherungen verloren.

Die Dateien im **Bucket** sind darin nicht enthalten. Kopiere sie mit einem S3-Programm und den Zugangsdaten des Buckets an einen anderen Ort.

Nach dem Wiederherstellen sind Personen, die du seitdem entfernt hast, wieder da, ebenso abgemeldete Geräte und beendete Links. Entferne, melde ab und beende sie noch einmal. Auch alte Master-Passwörter gelten wieder.

> **Wichtig:** Ein Export aus den **Einstellungen** ist keine Sicherung des Servers. Er enthält nur die Tresore der Person, die ihn erstellt, und ist nicht verschlüsselt.

## Aktualisieren

1. **Sichere Datenbank und Dateien.** Lies die [Hinweise zur Version](https://github.com/bittery-org/bittery/releases) und prüfe, ob du Einstellungen ändern musst.
2. **Wähle bei Server und Web dieselbe Version.** Ändere unter **Settings → Source** jeweils das Versions-Tag des Images. Verwende nie `latest`.
3. **Starte beide Dienste gemeinsam mit den neuen Images.** Der Server passt die Datenbank beim Start selbst an.
