---
title: Browser-Erweiterung installieren
description: Richte Bittery in Chrome, Edge oder Brave ein, um Passwörter direkt auf Websites einzutragen und zu speichern.
order: 2
---

Mit der Erweiterung füllst du Anmeldungen aus und speicherst neue Passwörter direkt auf der Website. Du brauchst ein [Bittery-Konto](/de/docs/getting-started/create-account) und Chrome, Edge oder Brave mit Chromium ab Version 127.

## Die Erweiterung installieren

1. **Lade die [ZIP-Datei](https://github.com/bittery-org/bittery/releases/latest/download/bittery-extension.zip) herunter.** Entpacke sie in einen Ordner, den du an dieser Stelle behältst.
2. **Öffne die Erweiterungen des Browsers.** In Chrome erreichst du sie unter `chrome://extensions`. Schalte den **Entwicklermodus** ein und wähle **Entpackte Erweiterung laden**. Öffne den Ordner der Erweiterung.
3. **Aktualisiere diese Fassung von Hand.** Ersetze bei einer neuen Version die Dateien im Ordner. Klicke dann auf der Seite der Erweiterungen bei Bittery auf den Pfeil zum Neuladen.

## Zum ersten Mal anmelden

1. **Hefte Bittery an.** Wähle in der Symbolleiste das Puzzleteil und dann die Pinnnadel neben Bittery. Klicke auf das Bittery-Symbol.
2. **Melde dich an.** Gib die [ganze Serveradresse](/de/docs/self-hosting/address) mit dem Teil hinter dem `#` ein. Du brauchst deine E-Mail-Adresse, deinen Secret Key und dein Master-Passwort. Den Secret Key findest du auf dem Notfall-Kit.

Bist du auf demselben Rechner schon in der Desktop-App angemeldet, wähle stattdessen **Mit der Desktop-App verbinden**. Bestätige es dort mit deinem Fingerabdruck oder deinem Master-Passwort. Damit verbindest du alle Konten, die in der Desktop-App offen sind. Solange beide laufen, sperren und entsperren sie sich gemeinsam. Unter **Mit dem Browser verbinden** in den Einstellungen der Desktop-App kannst du die Verbindung ausschalten.

> **Wichtig:** Bestätige nur eine Verbindung, die du gerade selbst im Browser angefordert hast. Wer sich verbindet, bekommt Zugriff auf diese Konten.

## Anmeldungen ausfüllen

Klicke in das Feld für den Benutzernamen oder das Passwort. Bittery zeigt die Anmeldungen, die zur Website passen. Ein Klick füllt sie aus. Passt keine, öffnet sich nichts. Ist Bittery gesperrt, kannst du es in der Liste entsperren.

- **Tippen zum Suchen.** Hast du mehrere Anmeldungen, tippe im Feld für den Benutzernamen einen Teil des Benutzernamens oder des Titels.
- **Mit der Tastatur.** Im leeren Feld nimmt die **Eingabetaste** die markierte Anmeldung. Mit der Pfeiltaste nach unten kommst du in die Liste, mit **Escape** schließt du sie.
- **Eine andere Anmeldung.** Am Ende der Liste führt **Anderer Login** zu allen übrigen.

Eine Anmeldung, die für eine andere Adresse derselben Website gespeichert ist, zeigt diese Adresse. Bittery markiert sie nie, du wählst sie immer selbst.

Auch über das Bittery-Symbol in der Symbolleiste kannst du ausfüllen. Ein **Ausrufezeichen** am Symbol heißt: Es passt keine Anmeldung, aber du hast eine für eine ähnlich aussehende Adresse. Öffne Bittery und vergleiche die beiden Adressen.

Für Karten und Adressen gibt es ebenfalls eine Liste. In jeder Zeile steht, was Bittery einträgt.

Die Erweiterung entschlüsselt das Passwort auf deinem Gerät. Dein Server erfährt nicht, wo du etwas ausfüllst.

### Mit einem Tastenkürzel

Drücke `⌘⇧L` auf dem Mac oder `Ctrl+Shift+L` unter Windows und Linux. Bittery trägt die Anmeldung ein, die du auf dieser Seite zuletzt benutzt hast. Das klappt sofort, wenn sie für genau diese Adresse gespeichert und die Seite verschlüsselt ist. Sonst wählst du aus der Liste. Unter `chrome://extensions/shortcuts` kannst du das Kürzel ändern.

### Mit der rechten Maustaste

Klicke mit der rechten Maustaste in ein Feld und wähle **Bittery**.

- **Login ausfüllen** trägt Benutzername und Passwort ein.
- **Nur Benutzername**, **Nur Passwort** oder **Nur Code** füllt nur dieses eine Feld.
- **Starkes Passwort** erzeugt ein neues.

Die letzten vier gehen auch in Textfeldern, die Bittery nicht erkennt.

### Einmalcodes einrichten

Zeigt eine Website einen QR-Code, klicke in das Feld für den ersten Code und wähle **Einmalcode einrichten**. Bittery liest den QR-Code aus dem sichtbaren Teil der Seite und zeigt, welche Anmeldung ihn bekommt. Nach **Einrichten** trägt es den ersten Code ein. Die Seite muss verschlüsselt sein, und du brauchst eine Anmeldung für genau diese Adresse, die noch keine Codes hat.

## Neues Passwort speichern

Wenn du ein Konto anlegst oder dein Passwort änderst, schlägt Bittery ein starkes vor. Nach dem Anmelden mit etwas Neuem fragt es, ob du es speichern möchtest. Klicke auf den Tresor, um einen anderen zu wählen.

Siehst nur du den Tresor, speichert Bittery eine Anmeldung mit einem selbst erzeugten Passwort ohne Frage und sagt dir, wo sie liegt. Um selbst einen Eintrag anzulegen, öffne Bittery in der Symbolleiste und wähle **Neu**.

## Wenn ein Feld leer bleibt

1. **Prüfe, ob Bittery entsperrt ist.** Lade die Website neu, wenn sie bei der Installation schon offen war.
2. **Öffne die Erweiterung.** Wähle **Felder zeigen**, wenn der Knopf erscheint. Zeige Bittery die Felder auf der Seite.
3. **Kopiere bei Bedarf die Zugangsdaten** aus dem Eintrag und füge sie selbst ein. Ein kopiertes Passwort löscht Bittery nach 30 Sekunden aus der Zwischenablage.
