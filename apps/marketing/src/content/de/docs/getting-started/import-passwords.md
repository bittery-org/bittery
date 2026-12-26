---
title: Passwörter importieren
description: Zieh mit deinen Passwörtern, Einmalcodes und Anhängen zu Bittery um. Wähle das passende Format und prüfe die Vorschau.
order: 3
---

Öffne in der Web-App oder Desktop-App **Einstellungen → Daten → Importieren**. Wähle das Programm, aus dem deine Daten stammen. Bittery liest die Datei auf deinem Gerät. Erst wenn du die Vorschau bestätigst, verschlüsselt Bittery die Einträge und schickt sie an deinen Server.

## Welche Datei brauche ich?

| Programm | Datei | Was mitkommt |
|---|---|---|
| KeePass oder KeePassXC | **.kdbx** | Gruppen, Anmeldungen, Notizen, eigene Felder, Tags, Einmalcodes und Anhänge |
| Bitwarden | **Passwortgeschützte JSON-Datei**, unverschlüsselte JSON-Datei oder CSV | Ordner und Sammlungen, Anmeldungen und Notizen. JSON enthält auch Karten, Identitäten und frühere Passwörter. |
| 1Password | **.1pux** oder CSV aus 1Password 8 | 1PUX enthält auch Tresore, eigene Felder und Dateien. CSV ist auf Anmeldungen und Passwörter beschränkt. |
| Apple Passwörter oder Safari | CSV | Titel, Website, Benutzername, Passwort und je nach Export Notizen und Einmalcodes |
| Chrome oder Chromium | CSV | Anmeldungen und gegebenenfalls Notizen |
| Firefox | CSV | Anmeldungen und HTTP-Authentifizierungsbereiche |
| LastPass | CSV | Gruppen, Favoriten, Anmeldungen, sichere Notizen und gegebenenfalls Einmalcodes |
| Dashlane | ZIP, Ordner oder mehrere CSV-Dateien | Anmeldungen, sichere Notizen, Zahlungsdaten, Ausweise und persönliche Daten |
| NordPass | CSV | Ordner, Anmeldungen, zusätzliche URLs, eigene Felder, Karten, Identitäten und Notizen |
| KeePassXC | CSV | Gruppen, Anmeldungen, Notizen und gegebenenfalls Einmalcodes |
| KeePass 1.x | CSV mit den fünf Standardspalten | Titel, Benutzername, Passwort, Website und Notizen |
| Bittery | .bttrx | Tresore und Einträge mit Favoriten, Passkeys und enthaltenen Anhängen |

**Schütze deine Dateien.** CSV, 1PUX, BTTRX und die ZIP-Datei von Dashlane enthalten lesbare Passwörter. Speichere sie nur vorübergehend auf deinem Gerät. Lass die Spalten und Dateinamen unverändert. Tabellenprogramme können führende Nullen und Sonderzeichen verändern.

## Verschlüsselte Dateien öffnen

**KeePass und KeePassXC.** Wähle die Datenbank selbst. Bittery öffnet KDBX 3 und 4 mit dem Datenbankpasswort und bei Bedarf einer Schlüsseldatei. Benutzt du ausschließlich eine Schlüsseldatei, lass das Passwortfeld leer. Hardware-Schlüssel wie YubiKey und alte KDB-Dateien werden nicht unterstützt. Einträge im Papierkorb und frühere Versionen bleiben in der Datenbank. Die Vorschau nennt ihre Anzahl. Bei AES-KDF unterstützt die Web-App bis zu 20 Millionen Runden und die Desktop-App bis zu 100 Millionen. Liegt deine Datenbank über der Grenze für die Web-App, nutze den Desktop-Import.

**Bitwarden.** Wähle beim Export das passwortgeschützte JSON-Format. Gib in Bittery das Passwort ein, das du für diesen Export festgelegt hast. Kontogebundene Exporte kann nur das ursprüngliche Bitwarden-Konto öffnen. Wähle für den Import einen Export ohne ZIP-Anhänge. Passkeys, SSH-Schlüssel, archivierte und gelöschte Einträge bleiben in Bitwarden.

Pro Auswahl sind bis zu 32 MiB möglich. BTTRX- und 1PUX-Archive dürfen bis zu 256 MiB groß sein. Entpackt dürfen sie 32 MiB Eintragsdaten und insgesamt 512 MiB Anhänge enthalten. Pro Anhang sind bis zu 100 MiB möglich, für eine KeePass-Schlüsseldatei bis zu 64 KiB. Zu große Anhänge in BTTRX- und 1PUX-Archiven überspringt Bittery mit einem Hinweis. Bittery begrenzt zusätzlich den Speicherbedarf und den Rechenaufwand beim Entsperren. Ist die Datei zu groß, exportiere wenn möglich einzelne Tresore.

## Besonderheiten der Exporte

**1Password.** Wähle nach Möglichkeit 1PUX. Bittery ordnet Anhänge ihren Einträgen zu und legt Dokumente als sichere Notizen mit Datei an. Die CSV-Datei von 1Password 8 enthält auch Favoriten, Tags und Einmalcodes, aber keine eigenen Felder, Sicherheitsfragen, verknüpften Einträge, Apps oder Passkeys. Archivierte Einträge werden übersprungen. Bittery lässt SSH-Schlüssel aus und weist in der Vorschau darauf hin. Übertrage sie separat.

**Apple.** Wähle die Passwort-CSV aus der App „Passwörter“ oder aus Safari. Ein Safari-Archiv mit Browserdaten lässt sich hier nicht öffnen. Bittery liest Einmalcodes, sofern die Spalte `OTPAuth` einen unterstützten Schlüssel enthält. Passkeys fehlen in der CSV-Datei.

**Dashlane.** Wähle die ursprüngliche ZIP-Datei oder den ganzen Exportordner. Du kannst die CSV-Dateien auch zusammen auswählen. Die Vorschau meldet fehlende und unbekannte Dateien. Ist eine erkannte Tabelle beschädigt, bricht Bittery die gesamte Auswahl ab. Bankkonten werden zu sicheren Notizen. WLAN-Listen, Passkeys und Anhänge kommen nicht mit.

**LastPass.** Strukturierte Notizen wie Karten bleiben vollständig als Text in einer sicheren Notiz erhalten. Die Vorschau weist darauf hin.

**KeePass-CSV.** In KeePassXC findest du die Datei unter **Datenbank → Exportieren → Als CSV exportieren**. Auch der Papierkorb kann darin als gewöhnliche Gruppe stehen. Die CSV-Datei enthält keine eigenen Felder, Tags, Anhänge oder früheren Passwörter. Bei KeePass 1.x fehlen außerdem Gruppen und Einmalcodes. Eigene Spaltenlayouts und CSV-Dateien aus KeePass 2 unterstützt Bittery nicht. Verwende dafür die KDBX-Datei.

### Chrome und Chromium

1. **Öffne den Passwortmanager.** In Chrome erreichst du ihn direkt unter `chrome://password-manager/settings` oder über **Einstellungen → Passwörter und Autofill → Google Passwortmanager → Einstellungen**. In Chromium ohne Google Passwortmanager findest du ihn unter **Einstellungen → Autofill und Passwörter → Passwortmanager → Einstellungen**.
2. **Lade die Datei herunter.** Wähle unter **Passwörter exportieren** die Option **Datei herunterladen**.

Chrome exportiert nur Anmeldedaten. Passkeys, Schlüssel für Einmalcodes und Gruppen fehlen. Ist eine Anmeldung für mehrere zusammengehörige Websites gespeichert, legt Chrome pro Domain eine Zeile an. Daraus entstehen mehrere Einträge.

### Firefox

1. **Öffne `about:logins`.** Wähle im Menü **⋯** den Punkt **Zugangsdaten exportieren…** oder **Passwörter exportieren…**.
2. **Speichere die CSV-Datei.** Sie heißt zum Beispiel `logins.csv`.

Firefox exportiert die Anmeldedaten für Websites. Bittery übernimmt die Adresse, den Benutzernamen und das Passwort und benennt den Eintrag nach der Website. Bei einer HTTP-Anmeldung bleibt der Anmeldebereich im Feld **HTTP Realm** erhalten.

Die Datei enthält keine eigenen Eintragsnamen, Notizen, Ordner oder Schlüssel für Einmalcodes. Interne Angaben wie die Zieladresse des Formulars, die Kennung (GUID) und die Zeitpunkte für Erstellung, letzte Nutzung und Passwortänderung übernimmt Bittery nicht.

> Wenn du Firefox Sync nutzt, kann ein Eintrag für `chrome://FirefoxAccounts` in der Datei stehen. Er enthält die Schlüssel für die Synchronisierung. Bittery überspringt ihn und zeigt das in der Vorschau an.

## Vorschau und Import

1. **Prüf die Hinweise.** Achte auf fehlende Dateien und Einmalcodes. Bei besonderen Einstellungen wie dem Steam-Alphabet können die Codes abweichen. Nicht lesbare Schlüssel bleiben, soweit möglich, in einem verdeckten Feld.
2. **Wähle die Zieltresore.** Du kannst neue oder vorhandene Tresore wählen. Die Vorschau zeigt, wie viele Titel im gewählten Tresor schon vorkommen. Bittery behält beide Einträge. Untergruppen wie `Arbeit/Server` behalten ihren Pfad. Gehört ein Bitwarden-Eintrag zu mehreren Sammlungen, zeigt die Vorschau die gewählte Sammlung an. Alte Freigaben werden nicht übertragen. Alle mit Zugriff auf den Zieltresor können die importierten Einträge sehen.
3. **Bestätige den Import.** Lass die Seite geöffnet, bis auch die Anhänge gespeichert sind. Nach einer Unterbrechung wählst du dieselben Dateien erneut, um fortzufahren.
4. **Prüf das Ergebnis.** Probier einige Anmeldungen und Einmalcodes aus und öffne die Anhänge. Lösch danach temporäre unverschlüsselte Exportkopien und leer den Papierkorb. Behalte deine ursprüngliche Datenbank und die Schlüsseldatei.
