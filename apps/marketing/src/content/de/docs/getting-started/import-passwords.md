---
title: Passwörter importieren
description: Übernimm deine Einträge aus 1Password, Bitwarden, KeePassXC, Chrome oder Firefox in neue oder bestehende Tresore.
order: 3
---

Du entscheidest vor dem Import, in welchen Tresor deine Einträge kommen. Bittery liest die Datei und verschlüsselt die Einträge auf deinem Gerät. Erst danach sendet es sie an deinen Server.

> **Wichtig:** In der Exportdatei stehen deine Passwörter im Klartext. Bewahre sie nur auf deinem Gerät auf. Lösche sie, sobald du alles übernommen hast, und leere auch den Papierkorb.

Einzelne Einträge kannst du beim Import nicht auslassen. Lösche sie vor dem Export im bisherigen Programm. Anhänge sicherst du selbst. Kein Import bringt sie mit, auch nicht der aus einem Export von Bittery.

## Das passende Dateiformat

| Wo liegen deine Passwörter? | Was du exportierst |
|---|---|
| 1Password | `.1pux` |
| Bitwarden | `.json` oder `.csv` aus deinem persönlichen Tresor oder dem einer Organisation |
| KeePassXC ab 2.0 | `.csv` |
| Chrome oder Chromium | `.csv` |
| Firefox | `.csv` |

Bittery kann keine KDBX-Datenbanken aus KeePassXC oder KeePass einlesen. CSV-Dateien aus KeePass 1.x, KeePass 2, LastPass, Dashlane, Safari oder dem Apple-Schlüsselbund unterstützt Bittery ebenfalls nicht.

## Aus dem bisherigen Programm exportieren

### 1Password

Wähle beim Export **1PUX**. Damit übernimmst du auch eigene Felder und die geheimen Schlüssel für Einmalcodes. Dokumente und Anhänge überspringt Bittery. Sichere sie getrennt.

### Bitwarden

Exportiere deinen **persönlichen Tresor** oder den **Tresor einer Organisation** als JSON oder CSV. Wir empfehlen JSON, weil du damit auch Karten, Identitäten und den Passwortverlauf übernimmst. Schalte den Passwortschutz und die Verschlüsselung für diesen Export aus. Lass Anhänge weg. Bittery kann verschlüsselte Exporte und ZIP-Dateien mit Anhängen nicht einlesen.

### KeePassXC

1. **Öffne die Datenbank.** Sieh den Papierkorb durch. Wenn du die gelöschten Einträge nicht mehr brauchst, leere ihn vor dem Export. Sonst stehen sie ohne Kennzeichnung mit in der Datei und kommen als gewöhnliche Gruppe an.
2. **Wähle Datenbank → Exportieren → Als CSV exportieren.** Im Terminal erzeugt `keepassxc-cli export --format csv` mit dem Pfad zu deiner Datenbank denselben Export. Verwende dafür KeePassXC ab Version 2.0.
3. **Prüfe deine Einmalcodes.** Erst ab Version 2.6.3 schreibt KeePassXC die Schlüssel dafür in die CSV-Datei. Bei Steam übernimmt Bittery den Schlüssel, aber nicht das besondere Alphabet. Die Codes weichen dadurch ab. Die Vorschau weist auf jeden betroffenen Eintrag hin.

Die Datei enthält Gruppe, Titel, Benutzername, Passwort, Adresse und Notizen. Bittery lässt das Symbol sowie Erstellungs- und Änderungszeit weg.

Eigene Felder, Anhänge, Schlagwörter, Ablaufdaten und der Passwortverlauf fehlen bereits in der Datei. Wenn du die Daten auch in 1Password oder Bitwarden hast, kannst du eigene Felder von dort übernehmen. Anhänge musst du gesondert sichern.

> **Hinweis:** Auch wenn die Dateiendung gleich aussieht, erkennt Bittery nur die Spalten des CSV-Exports von KeePassXC. Dateien aus KeePass 1.x oder KeePass 2 lehnt es ab.

### Chrome und Chromium

1. **Öffne den Passwortmanager.** In Chrome erreichst du ihn direkt unter `chrome://password-manager/settings` oder über **Einstellungen → Passwörter und Autofill → Google Passwortmanager → Einstellungen**. In Chromium ohne Google Passwortmanager findest du ihn unter **Einstellungen → Autofill und Passwörter → Passwortmanager → Einstellungen**.
2. **Lade die Datei herunter.** Wähle unter **Passwörter exportieren** die Option **Datei herunterladen**.

Chrome exportiert nur Anmeldedaten. Passkeys, Schlüssel für Einmalcodes und Gruppen fehlen. Ist eine Anmeldung für mehrere zusammengehörige Websites gespeichert, legt Chrome pro Domain eine Zeile an. Daraus entstehen mehrere Einträge.

### Firefox

1. **Öffne `about:logins`.** Wähle im Menü **⋯** den Punkt **Zugangsdaten exportieren…** oder **Passwörter exportieren…**.
2. **Speichere die CSV-Datei.** Sie heißt zum Beispiel `logins.csv`.

Firefox exportiert die Anmeldedaten für Websites. Bittery übernimmt die Adresse, den Benutzernamen und das Passwort und benennt den Eintrag nach der Website. Bei einer HTTP-Anmeldung bleibt der Anmeldebereich im Feld **HTTP Realm** erhalten.

Die Datei enthält keine eigenen Eintragsnamen, Notizen, Ordner oder Schlüssel für Einmalcodes. Interne Angaben wie die Zieladresse des Formulars, die Kennung (GUID) und die Zeitpunkte für Erstellung, letzte Nutzung und Passwortänderung übernimmt Bittery nicht.

> **Hinweis:** Wenn du Firefox Sync nutzt, kann ein Eintrag für `chrome://FirefoxAccounts` in der Datei stehen. Er enthält die Schlüssel für die Synchronisierung. Bittery überspringt ihn und zeigt das in der Vorschau an.

## In Bittery importieren

Importiere am Rechner. Die Apps auf dem Telefon können keine Dateien importieren.

1. **Öffne die Einstellungen** in der Web-App oder der Desktop-App. Wähle unter **Daten** den Punkt **Importieren** und dann dein bisheriges Programm.
2. **Öffne die Exportdatei** über **Datei auswählen**. Bittery zeigt dir eine Vorschau, bevor es etwas speichert.
3. **Prüfe die Einträge und Hinweise.** Wähle für jeden Tresor aus der Datei einen neuen oder einen vorhandenen Tresor als Ziel. In einem geteilten Tresor sehen alle mit Zugriff, was du dort hineinlegst.
4. **Bestätige den Import.** Bittery verschlüsselt und speichert die Einträge. Prüfe am Ende, ob etwas fehlt. Übernimm fehlende Einträge von Hand, solange du die Datei noch hast.

## Wie die Gruppen ankommen

| Quelle | Was in der Vorschau steht |
|---|---|
| 1Password | Jeder Tresor erscheint einzeln. |
| Bitwarden | Ordner oder Sammlungen erscheinen als Tresore. Nicht zugeordnete Einträge stehen unter **Ohne Ordner** oder **Ohne Sammlung**. Bei Einträgen in mehreren Sammlungen siehst du, in welche Sammlung Bittery den Eintrag übernimmt. |
| KeePassXC | Jede Gruppe erscheint einzeln. Untergruppen behalten den ganzen Pfad. `Work/Servers` ist ein eigener Tresor neben `Work`. Einträge direkt in der obersten Gruppe stehen unter **Ohne Gruppe**. |
| Chrome und Chromium | Alle Einträge stehen zusammen unter **Chrome-Passwörter**. |
| Firefox | Alle Einträge stehen zusammen unter **Firefox**. |

## Nach dem Import

1. **Lösche die Exportdatei**, sobald die Einträge vollständig sind. Leere danach den Papierkorb.
2. **Probiere einige Anmeldungen aus.** Öffne die Websites und melde dich mit den importierten Daten an.
3. **Ordne die Einträge in deinen Tresoren.** Prüfe, wer Zugriff haben soll. Alte Freigaben stehen nicht in der Datei.
4. **Entferne die alten Kopien bei Bedarf.** Lösche Passwörter im bisherigen Programm erst, wenn du sicher bist, dass du alle wichtigen Daten übernommen hast.
