---
title: Wer kommt herein?
description: Finde die ganze Serveradresse, prüfe den Zugang und ändere den geheimen Teil bei Bedarf.
order: 5
---

Wer nur deine Domain kennt, kommt nicht bis zur Anmeldung. Dazu braucht man die ganze Adresse mit dem geheimen Teil hinter dem `#`. So sieht sie zum Beispiel aus.

```text
https://bittery.example.com/open#k7qm-x2pd-9rtw-h4vz-c3nb
```

Vertraut dein Browser dem Server, öffne die ganze Adresse einmal. Er merkt sich den Zugang in einem Cookie. Für [direkte Verbindungen](/de/docs/self-hosting/one-container) beginnst du in der Desktop-App oder auf dem Telefon. Der QR-Code enthält hinter `?pin=` den Fingerabdruck des öffentlichen Schlüssels. Hol ihn aus dem Serverterminal oder blende in einem vertrauenswürdigen Browser unter **Verwaltung → Wer kommt herein?** die Adresse ein. Ein fremder Code könnte dich zu einem fremden Server führen. Der Code enthält weder den Secret Key deines Kontos noch eine Sitzung oder einen privaten Schlüssel.

Verbinde die Browser-Erweiterung mit der Desktop-App auf demselben Computer und bestätige die Verbindung dort. Die Desktop-App prüft den Serverschlüssel. Die Erweiterung funktioniert auch dann, wenn dein Browser dem Zertifikat des Servers nicht vertraut.

## Adresse finden und weitergeben

Läuft der Server in der Desktop-App, öffne dort **Einstellungen → Zugriff für andere Geräte**. [Wähle dein privates Netzwerk](/de/docs/self-hosting/desktop) und verwende den Link oder QR-Code, der dort erscheint. Die lokale Adresse auf deinem Notfall-Kit funktioniert nur auf dem ersten Computer.

Bei einem separaten Server enthält jede Einladung aus **Team** die ganze Adresse. Du findest sie auch an diesen Stellen.

- Auf deinem **Notfall-Kit**.
- Unter **Einstellungen → Zugang → Geräte → Noch ein Gerät**, auch als Code zum Scannen mit dem Telefon.
- Als Inhaber oder Admin unter **Verwaltung → Wer kommt herein?**.
- Mit einem Container mit `docker exec bittery bittery address`.
- Bei Docker Compose im Installationsordner mit `./bittery address`.
- Bei Railway unter **Server → Variables** in `BITTERY_ADDRESS`.

> **Hinweis:** Manche Programme schneiden den Link beim `#` ab. Dann zeigt Bittery eine geschlossene Seite. Kopiere die ganze Adresse und füge sie dort ein.

## Was die Adresse schützt

Ohne den geheimen Teil kann man keine Passwörter bei der Anmeldung ausprobieren. Der Server lässt nur die Statusprüfung, einige Angaben zum Server und die Anfragen für Freigabelinks zu. Zu den sichtbaren Angaben gehören die Version und die Information, ob der Server E-Mails verschickt.

**Freigabelinks** enthalten den geheimen Teil der Serveradresse nicht. So kannst du einen Eintrag mit jemandem teilen, ohne den Zugang zur Anmeldung weiterzugeben. Schalte unter **Verwaltung → Wer kommt herein?** die Option **Links nach draußen** aus, um Links für alle zu schließen, auch für Personen mit der ganzen Serveradresse.

### Was die Adresse nicht schützt

- Wer die ganze Adresse kennt, erreicht die Anmeldung. Für ein Konto braucht man weiterhin die eigenen Zugangsdaten.
- Alle auf dem Server verwenden dieselbe Adresse. Entfernst du jemanden aus dem Team, enden die Sitzungen und der Zugriff auf geteilte Tresore. Die Person kennt die Adresse weiterhin.
- Der Browser speichert die ganze Adresse im Verlauf.
- Fremde können erkennen, dass auf dem Rechner Bittery läuft. Die Adresse schützt weder vor Überlastung noch davor, dass jemand den Rechner übernimmt.

## Zugang prüfen

Als Inhaber oder Admin siehst du unter **Verwaltung → Wer kommt herein?**, was der Server von diesem Gerät aus ohne den geheimen Teil der Adresse preisgibt.

| Ergebnis | Bedeutung |
|---|---|
| **Von hier aus zu** | Der Server hat die Anfrage abgelehnt. |
| **Offen** | Der Server hat den Zugang zugelassen. Prüfe, ob ein vorgeschalteter Proxy den geheimen Teil einsetzt. Entferne die entsprechende Regel. |
| **Unklar** | Ein anderer Dienst oder gar niemand hat geantwortet. Prüfe die Verbindung und deinen Proxy. |

Bei Docker Compose kannst du im Installationsordner `./bittery check` ausführen. Der Befehl stoppt Bittery, wenn die Anmeldung ohne den geheimen Teil erreichbar ist.

## Geheimen Teil ändern

Ändere die Adresse, wenn sie in falsche Hände geraten ist. Danach müssen alle die neue Adresse einmal im Browser öffnen und sich damit in den Apps neu anmelden. Auf den Geräten bleiben Konten, Tresore und noch nicht gesendete Änderungen erhalten.

> **Wichtig:** Ist ein Gerät verloren gegangen oder jemand aus dem Team ausgeschieden? Melde zuerst das [Gerät ab](/de/docs/account/manage-devices) oder entferne die Person aus dem Team. Warte, bis das Gerät erneut online war. Erst dann kann es vom Server erfahren, dass es die Daten löschen soll. Nach einem Adresswechsel erreicht es ihn unter der alten Adresse nicht mehr. Ob es inzwischen online war, zeigt Bittery nicht an. Bleibt es offline, behält es seine verschlüsselte Kopie.

### Adresse bei Docker Compose wechseln

1. **Erzeuge einen neuen geheimen Teil.** Wechsle dazu in deinen Installationsordner. Im Beispiel ist das `~/bittery`.

   ```bash
   cd ~/bittery
   head -c 4096 /dev/urandom | LC_ALL=C tr -dc 23456789abcdefghjkmnpqrstuvwxyz | head -c 20; echo
   ```

2. **Ersetze in `.env` den Wert von `BITTERY_DOOR_KEY`.** Setze die 20 Zeichen aus der Ausgabe ein. Starte die Dienste mit der neuen Einstellung und prüfe den Zugang.

   ```bash
   docker compose up -d
   ./bittery check
   ```

3. **Gib die neue Adresse an alle weiter, die sie brauchen.** Lass sie dir mit diesem Befehl anzeigen.

   ```bash
   ./bittery address
   ```

### Adresse bei einem Container wechseln

Erzeuge 20 Zeichen wie im ersten Schritt oben. Entferne den Container und starte ihn mit deinem gewohnten Befehl neu, ergänzt um `-e BITTERY_DOOR_KEY=` und die neuen Zeichen. Behalte diese Einstellung von da an bei.

Auf vorhandenen Notfall-Kits steht noch die alte Adresse. Die Schlüssel darauf bleiben gültig.

## Eigener Proxy

- Reiche den Header `Bittery-Door` und die Cookies unverändert weiter. Der Proxy darf den Header nie selbst hinzufügen.
- Schreibe keine Anfrageheader oder Cookies ins Protokoll. Der mitgelieferte Caddy filtert den geheimen Header und den Schlüssel aus Bildadressen. Cookies lässt Caddy standardmäßig weg.
- Bei `TRUST_PROXY_MODE=forwarded` muss der Proxy bei jeder Anfrage die Adresse des Besuchers in `X-Forwarded-For` schreiben, allein oder am Ende. Stehen dort mehrere, zählt die letzte. Nur der Proxy darf den Server direkt erreichen. Siehe [Anfragelimits](/de/docs/self-hosting/configuration#anfragelimits).

Du brauchst keine Regeln, die einzelne Pfade öffnen oder sperren. Der Server entscheidet selbst, welche Anfragen er zulässt. Ein Proxy kann denselben Pfad anders verstehen.

## Zugang auf ein privates Netz beschränken

In einem privaten Netz mit [Tailscale](https://tailscale.com) oder WireGuard können Außenstehende den Server gar nicht erst erreichen. Dafür müssen alle eine weitere App auf jedem Gerät einrichten. Der geheime Teil der Adresse bleibt auch im privaten Netz nötig. Freigabelinks funktionieren innerhalb des Netzes. Du kannst zusätzlich [Links für Außenstehende](/de/docs/self-hosting/share-links) einrichten.
