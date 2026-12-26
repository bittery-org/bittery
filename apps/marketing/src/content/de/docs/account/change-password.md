---
title: Master-Passwort ändern
description: Wähle ein neues Master-Passwort, sichere das neue Notfall-Kit und melde deine anderen Geräte wieder an.
order: 1
---

Deine Einträge und dein Secret Key bleiben beim Wechsel erhalten. Du bekommst ein neues Notfall-Kit. Der bisherige Recovery Key verliert seine Gültigkeit.

## Vor dem Wechsel

Du brauchst eine Verbindung zum Server, dein jetziges Master-Passwort und deinen Secret Key. Bittery verwendet den Secret Key, der auf dem angemeldeten Gerät liegt. Halte dein Notfall-Kit für die Anmeldung auf anderen Geräten bereit.

Ist der Reisemodus aktiv, beende ihn zuerst. Für den Wechsel braucht Bittery Zugriff auf alle deine Tresorschlüssel.

## Neues Master-Passwort festlegen

1. **Öffne die Einstellungen** in der Web-App oder der Desktop-App. Wähle unter **Zugang** den Punkt **Master-Passwort**.
2. **Gib dein jetziges Master-Passwort ein.** Trage es im Feld **Jetziges** ein.
3. **Gib das neue Master-Passwort zweimal ein.** Verwende es nur für Bittery. Die App verlangt mindestens acht Zeichen. Wir empfehlen mindestens 14 Zeichen mit Buchstaben, Zahlen und Sonderzeichen. Ein langer Satz lässt sich gut merken.
4. **Wähle Master-Passwort ändern.** Bittery schützt deine Schlüssel auf diesem Gerät mit dem neuen Master-Passwort. Der Server beendet alle bisherigen Sitzungen. Auf diesem Gerät meldet Bittery dich mit dem neuen Passwort wieder an.
5. **Sichere dein neues Notfall-Kit.** Lade das neue Blatt herunter und verwahre es sicher. Erscheint es nicht, erstelle eins unter **Einstellungen → Notfall-Kit**. Bis dahin hast du keinen gültigen Recovery Key. Wenn du das alte Master-Passwort irgendwo notiert hast, ersetze es dort.

> **Wichtig:** Verwende für die Wiederherstellung nur noch das neue Notfall-Kit. Der Secret Key darauf bleibt gleich. Der Recovery Key ist neu.

## Auf anderen Geräten weiterarbeiten

Gib dort das neue Master-Passwort ein. Wenn Bittery nach allen Anmeldedaten fragt, gib außerdem deine E-Mail-Adresse und den bisherigen Secret Key ein. Ein Gerät, das seit dem Wechsel offline geblieben ist, kann seine alte Kopie noch mit dem bisherigen Master-Passwort öffnen. Unter [Geräte verwalten](/de/docs/account/manage-devices) kannst du nachsehen, wo du angemeldet bist.

## Was sich an der Verschlüsselung ändert

Aus dem neuen Master-Passwort, deinem Secret Key und deiner E-Mail-Adresse berechnet Bittery auf deinem Gerät einen neuen **Master Unlock Key**.

Dein Gerät öffnet deine eigenen Tresorschlüssel mit dem bisherigen Master Unlock Key und verschlüsselt sie mit dem neuen. Dasselbe geschieht mit deinem privaten RSA-Schlüssel. Für die Anmeldung erzeugt Bittery neue SRP-Prüfdaten und sendet sie an den Server.

Die Passwörter, Notizen und anderen Einträge bleiben mit denselben Tresorschlüsseln verschlüsselt. Bittery muss dadurch auch bei großen Tresoren keinen einzigen Eintrag neu verschlüsseln.
