---
title: Was der Server lesen kann
description: Erfahre, was eine Kopie der Datenbank enthält und wie du vor dem Teilen eines Tresors acht Wörter vergleichst.
order: 1
---

Wer die Datenbank deines Servers kopiert, kann damit deine Einträge nicht lesen. Dein Gerät verschlüsselt sie, bevor es sie an den Server schickt. Beim Teilen eines Tresors vertraust du dem laufenden Server an einer Stelle. Er nennt deiner App den öffentlichen Schlüssel der anderen Person.

## Was Zero-Knowledge hier bedeutet

Bittery verschlüsselt und öffnet Passwörter, Notizen und andere Einträge auf deinem Gerät. Das Master-Passwort, der vollständige Secret Key und der Schlüssel zum Entsperren bleiben auf deinem Gerät. Auch für die Anmeldung mit SRP-6a sendet Bittery dein Master-Passwort nicht an den Server.

Wer den Server betreibt, kann dein Master-Passwort nicht für dich zurücksetzen. Hast du es vergessen, brauchst du zur Wiederherstellung deinen Recovery Key aus dem Notfall-Kit. Versendet dein Server E-Mails, brauchst du zusätzlich einen Code aus deinem Postfach.

## Wie dein Gerät den Tresor öffnet

1. **Dein Gerät berechnet einen Schlüssel.** Es verbindet dein Master-Passwort mit deinem Secret Key. Deine E-Mail-Adresse dient als zusätzlicher Wert, das sogenannte Salt. Dafür verwendet es Argon2id, das für jeden Versuch 48 MiB Speicher braucht.
2. **Daraus entstehen zwei getrennte Schlüssel.** HKDF mit SHA-256 erzeugt den **Auth Key** für die Anmeldung und den **Master Unlock Key** zum Öffnen deiner Tresorschlüssel und deines privaten Schlüssels.
3. **Dein Gerät öffnet den passenden Tresorschlüssel.** Jeder Tresor hat einen eigenen zufälligen AES-Schlüssel mit 256 Bit. Für jede berechtigte Person liegt er verschlüsselt auf dem Server. Deinen eigenen öffnest du mit dem Master Unlock Key. Für einen mit dir geteilten Tresor verwendet dein Gerät deinen privaten Schlüssel.
4. **Der Tresorschlüssel öffnet die Einträge.** Beim Speichern verschlüsselt dein Gerät jeden Eintrag erneut mit einem frischen Zufallswert. Bei Einträgen und Anhängen prüft es außerdem, ob die Daten zu Tresor, Objekt, Typ, Version und Person gehören. Werden verschlüsselte Daten zwischen Einträgen vertauscht, schlägt diese Prüfung fehl.

Bei der Anmeldung prüft Bittery die Version (`schemaVersion`), das Verfahren (`algorithm`) und die Zahl der Durchläufe (`iterations`). Das Gerät merkt sich diese Angaben nach der ersten erfolgreichen Anmeldung. Es lehnt zum Beispiel eine spätere Aufforderung ab, weniger Durchläufe zu verwenden. Das Salt für SRP prüft es getrennt. Mehr dazu unter [Wie die Verschlüsselung funktioniert](/de/docs/security/encryption-overview).

## Was in der Datenbank steht

| Angabe | Was der Server sieht |
|---|---|
| Name und E-Mail-Adresse | Beides im Klartext |
| Namen von Teams und Tresoren | Im Klartext |
| Secret Key und Recovery Key | Jeweils den Anfang als Hinweis, etwa `A3-XXXXXX` und `R1-XXXXXX` |
| Kontowiederherstellung | Einen Hash als Prüfwert und eine verschlüsselte Kopie des Hauptschlüssels |
| Geräte | Name, Browser, Betriebssystem, IP-Adresse und letzte Aktivität |
| Dateien | Größe und wer sie hochgeladen hat. Name, Art und Inhalt sind verschlüsselt. |
| Geteilte Links | Für welche E-Mail-Adressen ein Link gilt und wann er geöffnet wurde |
| Angaben zur Anmeldung | Das SRP-Salt und einen Prüfwert, aus dem sich das Master-Passwort nicht ablesen lässt |
| Einträge | Tresor, Art, Favoriten, letzte Änderung mit Person und Zeitpunkt. Der Inhalt ist mit `AES-GCM-AAD-V1` verschlüsselt. |
| Tresorschlüssel | Verschlüsselt mit `AES-GCM-AAD-V1` oder für andere Mitglieder mit X25519 und ML-KEM-768 |
| Privater Schlüssel | Verschlüsselt mit `AES-GCM-AAD-V1` |
| Öffentlicher Schlüssel | Im Klartext, damit andere einen Tresor mit dir teilen können |

Schreibe keine Geheimnisse in den Namen eines Tresors. Auch das Symbol und die Farbe kann der Server lesen.

## Symbole und Datenlecks

Für ein Website-Symbol fragt die App deinen Server nach dem Domainnamen. Er speichert die Symbole für alle gemeinsam. In der Liste steht nicht, wer welches angefordert hat. Bei der Anfrage kann der Betreiber die IP-Adresse sehen. Wenn du das nicht möchtest, schalte unter **Einstellungen → Dieses Gerät** die Option **Symbole von Webseiten laden** aus. Dann zeigt Bittery stattdessen Buchstaben.

Die Prüfung auf Datenlecks schaltest du auf jedem Gerät einzeln ein. Dann sendet dein Gerät die ersten fünf Zeichen des SHA-1-Hashs eines Passworts direkt an Have I Been Pwned. Der Dienst sieht deine IP-Adresse und im Browser auch die Adresse deines Servers. Dein Gerät vergleicht die Antwort und behält das Ergebnis für sich.

## Wo du dem Server vertraust

Wenn du einen Tresor teilst, verschlüsselt dein Gerät den Tresorschlüssel mit dem öffentlichen Schlüssel der anderen Person. Wer den laufenden Server kontrolliert, könnte beim ersten Austausch einen eigenen Schlüssel angeben und so den geteilten Tresor lesen. Das betrifft auch Einträge, die später dazukommen. Tresore, die du mit niemandem teilst, sind von diesem Vorgang nicht betroffen.

Dein Gerät merkt sich den ersten Schlüssel für jedes Konto und lehnt später einen anderen ab. Das gilt auch nach dem Abmelden und erneuten Anmelden, solange dein Konto auf dem Gerät bleibt.

Auf einem neuen Gerät oder nach dem Entfernen und erneuten Hinzufügen deines Kontos bezieht Bittery den ersten Schlüssel wieder vom Server. Legt die andere Person ein neues Konto an, hat auch dieses einen neuen Schlüssel.

## Vor der Freigabe

Mit acht Wörtern könnt ihr prüfen, ob dein Gerät den richtigen Schlüssel verwendet. Vergleicht sie vor der ersten Freigabe am Telefon oder persönlich.

1. **Öffne die acht Wörter der anderen Person.** Wähle beim Freigeben oder auf der Seite der Person im Team **Acht Wörter**.
2. **Bitte die andere Person, ihre eigenen Wörter vorzulesen.** Sie findet sie unter **Einstellungen → Zugang → Deine acht Wörter**.
3. **Vergleicht alle acht Wörter in derselben Reihenfolge.** Stimmen sie überein, kannst du den Tresor freigeben. In Bittery müsst ihr für den Vergleich nichts eingeben oder bestätigen.

> **Wichtig:** Weicht ein Wort ab, teile den Tresor nicht. Sag der Person Bescheid, die euren Server betreibt. Bittery zeigt die Wörter an, prüft aber nicht, ob ihr sie verglichen habt.

## Was der Server beeinflussen kann

Der Server entscheidet, was er dir schickt. Er kann Einträge auslassen, eine ältere Fassung zeigen oder einer Datei einen anderen Eintrag im selben Tresor zuordnen. Ein Gerät mit einer neueren Fassung kann dich auf einen Unterschied hinweisen. Auf einem neuen Gerät fehlt dieser Vergleich.

## Was du selbst schützen kannst

Halte den [Server aktuell](/de/docs/self-hosting/updating) und beschränke nach Möglichkeit den [Zugang zum Server](/de/docs/self-hosting/address) auf dein Team. Die Verschlüsselung setzt voraus, dass du deinem Gerät und der App vertrauen kannst. Wer die Web-App auf dem Server austauschen kann, kann auch den Code verändern, den dein Browser ausführt.
