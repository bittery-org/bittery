---
title: Konto anlegen
description: Erstelle dein Konto und sichere den Secret Key und den Recovery Key auf deinem Notfall-Kit.
order: 1
---

Nach der Anmeldung kannst du deine ersten Einträge im Tresor speichern. Dein Notfall-Kit hilft dir beim Anmelden auf einem neuen Gerät und wenn du dein Master-Passwort vergisst.

## Was du brauchst

- **Eine Einladung oder einen neuen Server.** Bitte jemanden aus dem Team um einen Einladungslink. Willst du [Bittery selbst betreiben](/de/docs/self-hosting/overview), richte zuerst den Server ein.
- **Eine E-Mail-Adresse**, auf deren Postfach du zugreifen kannst.
- **Einen sicheren Platz für dein Notfall-Kit**, zum Beispiel einen abschließbaren Schrank für den Ausdruck.

## Konto erstellen

1. **Verbinde dich mit dem Server.** Für einen neuen Server mit [integriertem HTTPS](/de/docs/self-hosting/one-container) wähle in der Desktop-App **Ich habe eine Adresse**. Füge den ganzen Link aus dem Terminal des Servers ein, wähle **Weiter** und dann **Los geht’s**. Führe die nächsten Schritte in der Desktop-App aus. Vertraut dein Browser dem Zertifikat des Servers, kannst du auch die [ganze Serveradresse](/de/docs/self-hosting/address) im Browser öffnen. Das erste Konto erhält die Rolle **Inhaber**. Hast du eine Einladung, öffne stattdessen den Einladungslink.
2. **Gib deinen Namen und deine E-Mail-Adresse an.** Bei einer Einladung steht die Adresse schon fest. Du brauchst sie später zum Anmelden und zum Wiederherstellen deines Kontos.
3. **Wähle dein Master-Passwort.** Nimm zum Beispiel einen langen Satz, den nur du kennst und den du nirgendwo sonst verwendest. Bittery verlangt mindestens acht Zeichen. Wir empfehlen mindestens 14. Bittery speichert dein Master-Passwort nicht und sendet es nicht an den Server.
4. **Lade dein Notfall-Kit herunter.** Wähle **Herunterladen**, bevor du das Konto anlegst. Öffne das PDF oder drucke es aus. Oben steht die ganze Adresse deines Servers, darunter dein Secret Key. Er hat das Format `A3-XXXXXX-XXXXXX-XXXXX-XXXXX-XXXXX`. Danach kommt der Recovery Key.
5. **Prüfe das Notfall-Kit.** Gib die letzten fünf Zeichen vom Secret Key ein oder wähle **Später**. Geprüft wird der Secret Key, nicht der Recovery Key. Wähle **Bittery öffnen**. Bittery legt dein Konto an und richtet deinen ersten Tresor ein.

> **Wichtig:** Niemand kann dir verlorene Schlüssel zurückgeben. Bewahre das Blatt sicher auf. Schicke es weder per E-Mail noch im Chat und lege es nicht in einem geteilten Ordner ab. Erstellst du später ein neues Kit, wirf das alte weg. Sein Recovery Key funktioniert nicht mehr.

## Wofür du welche Angabe brauchst

| Angabe | Wozu sie dient | Kannst du sie ändern? |
|---|---|---|
| Master-Passwort | Damit entsperrst du Bittery auf einem bekannten Gerät. | Ja, unter [Master-Passwort ändern](/de/docs/account/change-password). |
| Secret Key | Zusammen mit dem Master-Passwort brauchst du ihn auf jedem neuen Gerät. | Ja, du kannst einen neuen erzeugen. |
| E-Mail-Adresse | Sie bezeichnet dein Konto und fließt in die Berechnung deiner Schlüssel ein. | Ja. |
| Recovery Key | Mit ihm kannst du dein Konto wiederherstellen. Versendet dein Server E-Mails, brauchst du zusätzlich einen Code aus deinem Postfach. | Ja, mit einem neuen Notfall-Kit. |

Aus Master-Passwort, Secret Key und E-Mail-Adresse berechnet dein Gerät mit PBKDF2 in 600.000 Durchläufen einen Schlüssel. Daraus entstehen zwei getrennte Schlüssel. Einer dient der Anmeldung, der andere öffnet die Schlüssel deiner Tresore. Unter [Wie die Verschlüsselung funktioniert](/de/docs/security/encryption-overview) findest du die Einzelheiten.

## Wenn du dein Master-Passwort vergisst

Wer den Server betreibt, kann es nicht für dich zurücksetzen. Du kannst aber selbst ein neues festlegen. Wähle beim Anmelden **Passwort vergessen?**. Du brauchst den Recovery Key vom aktuellen Notfall-Kit. Wenn dein Server [E-Mails versendet](/de/docs/self-hosting/configuration#e-mail), brauchst du zusätzlich einen Code aus deinem Postfach. Lege ein neues Master-Passwort fest und sichere das neue Notfall-Kit. Bittery ersetzt dabei Secret Key und Recovery Key und beendet alle bisherigen Sitzungen. Jeder Recovery Key funktioniert nur einmal.

## Die ersten Einträge

Du kannst jetzt Passwörter und sichere Notizen anlegen, [vorhandene Passwörter importieren](/de/docs/getting-started/import-passwords) oder die [Browser-Erweiterung installieren](/de/docs/getting-started/install-extension), um Anmeldungen direkt auf Websites auszufüllen.
