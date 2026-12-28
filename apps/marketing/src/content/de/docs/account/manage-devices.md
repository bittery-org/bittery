---
title: Geräte verwalten
description: Sieh nach, wo du angemeldet bist, benenne Geräte um und melde ein verlorenes Gerät aus der Ferne ab.
order: 2
---

Unter **Einstellungen → Zugang → Geräte** siehst du in der Web-App und der Desktop-App, wo du angemeldet bist. Dort kannst du auch ein Gerät abmelden, das du nicht mehr hast.

## Geräte erkennen und umbenennen

Die Liste zeigt den Namen, die verwendete App, Browser, Betriebssystem, IP-Adresse und den Zeitpunkt der letzten Aktivität. **Dieses Gerät** kennzeichnet das Gerät, das du gerade benutzt.

1. **Wähle den Namen oder das Stiftsymbol** neben dem Gerät.
2. **Gib einen eindeutigen Namen ein.** So kannst du zum Beispiel den Laptop im Büro vom Laptop zu Hause unterscheiden.

## Gerät hinzufügen

**Läuft dein Server in der Desktop-App?** Öffne dort **Einstellungen → Zugriff für andere Geräte** und [gib dein WLAN frei](/de/docs/self-hosting/desktop). Verwende den Link oder den QR-Code aus diesen Einstellungen. Die lokale Adresse auf deinem Notfall-Kit gilt nur auf dem ersten Computer.

**Betreibst du den Server separat?** Unter der Geräteliste findest du die ganze Serveradresse und einen QR-Code.

Wähle auf einem weiteren Computer **Ich habe eine Adresse** und füge den ganzen Link ein. Melde dich mit E-Mail-Adresse, Secret Key und Master-Passwort an.

Danach lädt Bittery deine Einträge. Steht dort, dass noch nichts da ist, hat der Server sie noch nicht geschickt. Bittery versucht es von selbst noch einmal. Deine Einträge sind nicht weg.

## Verlorenes Gerät abmelden

1. **Suche das Gerät in der Liste.** Prüfe Name und letzte Aktivität. Zum Abmelden des aktuellen Geräts verwendest du das Menü oben rechts.
2. **Wähle Abmelden und bestätige.** Der Server beendet die Sitzung sofort und schickt dem Gerät nichts Neues mehr. Bei einem Browser betrifft das die Sitzungen der Tabs in diesem Browserprofil.
3. **Melde dich bei Bedarf wieder an.** Wenn du das Gerät zurückbekommst, brauchst du die [ganze Serveradresse](/de/docs/self-hosting/address), deine E-Mail-Adresse, dein Master-Passwort und deinen Secret Key.

## Wann die Daten vom Gerät verschwinden

Sobald das Gerät den Server wieder erreicht und von der Abmeldung erfährt, löscht Bittery dort die Schlüssel und die lokale Kopie deines Kontos. Das geschieht auch bei gesperrter App. Noch nicht gesendete Änderungen auf diesem Gerät gehen verloren.

Ein dauerhaft getrenntes Gerät behält seine verschlüsselte Kopie. Das kann auch bei einem bereits geschlossenen Browser passieren. Der Server kann dem Gerät die Abmeldung nur bis zum ursprünglichen Ablauf der Sitzung mitteilen.

> **Wichtig:** Willst du auch den [geheimen Teil der Serveradresse ändern](/de/docs/self-hosting/address), melde zuerst das Gerät ab. Warte, bis es wieder online war. Nach dem Wechsel kann es den Server unter der alten Adresse nicht mehr erreichen.

## Wenn jemand dein Konto benutzt haben könnte

Melde alle Geräte ab, auf die andere Zugriff haben könnten. [Ändere sofort dein Master-Passwort](/de/docs/account/change-password). Damit enden alle bisherigen Sitzungen. War Bittery auf dem verlorenen Gerät entsperrt, ändere danach auch die wichtigsten dort gespeicherten Passwörter. Jemand könnte sie bereits gelesen haben.

## Gültigkeit und Entsperren

Eine Sitzung gilt in der Web-App 24 Stunden und in den Apps für Desktop und Telefon 30 Tage. Bei Nutzung erneuert die App die Sitzung nach der halben Zeit. Jeder Tab der Web-App hat eine eigene Sitzung. Die Browser-Erweiterung verwendet die Desktop-App auf diesem Computer. Auf dem Server liegt nur ein Prüfwert des Sitzungstokens. Läuft eine Sitzung ab, kannst du dich auf einem bekannten Gerät mit dem Master-Passwort erneut anmelden.

Der **Master Unlock Key** liegt im Klartext nur im Arbeitsspeicher. Wenn dein Gerät es unterstützt, kannst du Bittery zum Beispiel mit deinem Fingerabdruck oder über Windows Hello mit deiner PIN entsperren.

Nur solange diese Funktion aktiv ist, speichert Bittery eine verschlüsselte Kopie des Master Unlock Key und einen eigenen Geräteschlüssel zum Öffnen dieser Kopie. Dein System gibt diesen Geräteschlüssel erst frei, wenn du seine Abfrage bestätigst. Dein Master-Passwort wird dabei nicht gespeichert. Die Web-App speichert keine Kopie des Master Unlock Key.
