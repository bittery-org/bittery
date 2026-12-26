---
title: Wie die Verschlüsselung funktioniert
description: Verfolge, wie Bittery Schlüssel ableitet, die Anmeldung prüft und einen Tresor für eine andere Person verschlüsselt.
order: 2
---

Dein Gerät verwendet für die Anmeldung einen anderen Schlüssel als zum Öffnen deiner Tresore. Jeder Tresor hat wiederum seinen eigenen Schlüssel. Beim Teilen verschlüsselt Bittery nur diesen Tresorschlüssel für die andere Person.

## Verfahren im Überblick

| Aufgabe | Verfahren | Wofür Bittery es verwendet |
|---|---|---|
| Verschlüsseln und Prüfen | AES-256-GCM | Einträge, Anhänge, eigene Tresorschlüssel und private Schlüssel |
| Schlüssel ableiten | PBKDF2-SHA256 | 600.000 Durchläufe mit Master-Passwort, Secret Key und der E-Mail-Adresse als Salt |
| Schlüssel trennen | HKDF-SHA256 | Auth Key für die Anmeldung und Master Unlock Key zum Entsperren |
| Tresor freigeben | HPKE mit X25519 und ML-KEM-768 | Verschlüsselt den Tresorschlüssel für die andere Person |
| Anmelden | SRP-6a | Gerät und Server prüfen ihre gegenseitigen Nachweise |
| Vorgaben prüfen | Regeln für die Schlüsselableitung und lokaler Vergleich | Das Gerät erkennt unzulässige Änderungen der Anmeldeparameter. |

## Einträge und Anhänge

Bittery verschlüsselt mit AES-256-GCM. GCM steht für Galois/Counter Mode. Das gespeicherte Format trägt die Kennung `AES-GCM-AAD-V1`.

Für jede Verschlüsselung erzeugt ein kryptografisch sicherer Zufallsgenerator einen neuen Initialisierungsvektor (IV) mit 96 Bit. Ein Prüfwert, das Authentifizierungs-Tag, macht Änderungen beim Entschlüsseln erkennbar.

Bei Einträgen und den Angaben zu Anhängen gehören fünf Werte in einer festen Reihenfolge zur Prüfung.

| Feld | Bedeutung |
|---|---|
| `vaultId` | Zu welchem Tresor gehören die Daten? |
| `entityId` | Zu welchem Objekt gehören sie? |
| `entityType` | Um welche Art von Objekt handelt es sich? |
| `version` | Für welche Version wurden die Daten verschlüsselt? |
| `userId` | Welcher Person sind sie zugeordnet? |

So erkennt Bittery zum Beispiel, wenn der verschlüsselte Inhalt eines Eintrags bei einem anderen Eintrag landet. Selbst wenn beide im selben Tresor liegen, stimmt der Prüfwert dort nicht.

Jede Datei hat einen eigenen Schlüssel. Beim Verschlüsseln von Dateischlüssel, Name und Dateityp bezeichnet `entityId` die Datei selbst. Ihre Zuordnung zu einem bestimmten Eintrag innerhalb des Tresors prüft Bittery damit nicht.

## Anmeldung mit SRP-6a

Das **Secure Remote Password**-Verfahren prüft die Anmeldung, ohne dass dein Gerät dein Master-Passwort oder dessen Hash an den Server sendet.

1. **Beim Anlegen des Kontos** berechnet dein Gerät aus dem Auth Key und einem zufälligen Salt einen Prüfwert, den SRP-Verifier. Der Server speichert das Salt und den Prüfwert.
2. **Bei der Anmeldung** tauschen Gerät und Server kurzlebige öffentliche Werte aus. Beide berechnen unabhängig voneinander denselben Sitzungsschlüssel.
3. **Beide Seiten prüfen den Nachweis der Gegenseite.** Nach erfolgreicher Prüfung stellt der Server ein zufälliges Sitzungstoken aus. Er speichert nur dessen SHA-256-Hash.

Der SRP-Prüfwert allein öffnet keinen Tresor. Die Nachweise schützen den Austausch bei der Anmeldung. Sie setzen voraus, dass dein Gerät die unveränderte App ausführt.

## Kein zweiter Faktor beim Anmelden

Bittery hat keine Zwei-Faktor-Anmeldung (2FA). Beim Anmelden fragt es weder nach einem Einmalcode noch nach einem Passkey oder einem Sicherheitsschlüssel. Die Einmalcodes und Passkeys, die du in Bittery speicherst, sind für andere Websites. Bei Bittery selbst kannst du dich damit nicht anmelden.

Auf einem neuen Gerät brauchst du dein Master-Passwort und deinen Secret Key. Der Secret Key ist zufällig und praktisch nicht zu erraten. Ein gestohlenes oder erratenes Master-Passwort allein reicht dort also nicht.

Um die Anmeldung zu erreichen, braucht man außerdem die [ganze Serveradresse](/de/docs/self-hosting/address) mit dem geheimen Teil hinter dem `#`. Das hält Fremde fern, ist aber kein zweiter Faktor. Alle auf deinem Server verwenden dieselbe Adresse, und der Browser speichert sie im Verlauf.

### Was das nicht abdeckt

- **Jemand hat dein Master-Passwort und deinen Secret Key**, zum Beispiel weil du beides auf einer gefälschten Seite eingegeben hast. Eine weitere Abfrage, die dann noch schützt, gibt es nicht.
- **Jemand hat ein Gerät, auf dem du angemeldet bist.** Der Secret Key ist dort gespeichert. Es fehlt nur noch dein Master-Passwort oder, wenn du es eingeschaltet hast, zum Beispiel deine PIN bei Windows Hello. Ist Bittery gerade entsperrt, fehlt gar nichts mehr.
- **Jemand kontrolliert dein Gerät**, etwa mit Schadsoftware. Dann kann die Person dein Master-Passwort beim Tippen mitlesen und sehen, was du in Bittery öffnest.
- **Jemand hat dein Notfall-Kit und kann deine E-Mails lesen.** Mit dem Recovery Key und einem Code per E-Mail lässt sich ein neues Master-Passwort festlegen. Dein bisheriges braucht man dafür nicht.

## Vorgaben für die Schlüsselableitung

Zu Beginn der Anmeldung liefert der Server mit `startLogin` ein Profil für die Schlüsselableitung (KDF). Das Gerät prüft die Werte, bevor es die Schlüssel berechnet.

| Feld | Zulässiger Wert |
|---|---|
| `schemaVersion` | `1` |
| `algorithm` | `pbkdf2-sha256` |
| `iterations` | 600.000 bis 1.200.000 Durchläufe |

Nach der ersten erfolgreichen Anmeldung speichert das Gerät das Profil. Danach lehnt es ein anderes Schema, ein anderes Verfahren und eine niedrigere Zahl von Durchläufen ab. Das SRP-Salt (`salt`) prüft Bittery getrennt. Es muss aus einer geraden Zahl von Hexadezimalzeichen bestehen und mindestens 16 Byte lang sein. Bei einem Passwortwechsel ändert es sich. Darum gehört es nicht zum gespeicherten KDF-Profil.

## Einen Tresor teilen

1. **Du wählst Person und Tresor.** Dein Gerät bezieht den öffentlichen Schlüssel der Person vom Server. Kennt das Gerät den Schlüssel schon, muss er mit dem gespeicherten übereinstimmen.
2. **Du bestätigst die Freigabe.** Dein Gerät verschlüsselt den Tresorschlüssel mit dem öffentlichen Schlüssel der Person. Dafür verwendet es HPKE mit X25519 und ML-KEM-768 zusammen.
3. **Die andere Person öffnet den Tresor.** Ihr Master Unlock Key öffnet auf ihrem Gerät den privaten Schlüssel. Mit diesem kann sie den für sie verschlüsselten Tresorschlüssel entschlüsseln. Dein Gerät braucht dazu weder ihr Master-Passwort noch ihren privaten Schlüssel.

> **Wichtig:** Beim ersten Schlüssel für ein Konto vertraut deine App der Auskunft des Servers. Wer den Server kontrolliert, könnte einen eigenen Schlüssel nennen und dadurch den geteilten Tresor lesen. So könnt ihr [vor der Freigabe acht Wörter vergleichen](/de/docs/security/zero-knowledge#vor-der-freigabe).

### Warum Bittery zwei Verfahren verwendet

Jemand könnte heute eine Datenbank kopieren und auf einen Quantencomputer warten. ML-KEM ist dafür gemacht, auch einem Quantencomputer standzuhalten, aber noch jung. Deshalb arbeitet X25519 mit. Der Tresorschlüssel bleibt geheim, solange eines der beiden Verfahren hält.

Das schützt die Schlüssel geteilter Tresore. Es macht nicht alles in Bittery sicher vor einem Quantencomputer. Die Anmeldung, Passkeys und die Verbindung zwischen Desktop-App und Browser-Erweiterung verwenden ältere Verfahren.

## Wenn jemand den Zugriff verliert

Wer einen Tresor verlässt, kann noch eine Kopie des bisherigen Schlüssels haben. Deshalb braucht der Tresor einen neuen Schlüssel. Wenn du den Zugriff entziehst und den Tresor verwaltest, erledigt deine App das sofort. Sonst bittet Bittery einen Inhaber oder Admin des Tresors darum.

Die App verschlüsselt die Einträge mit dem neuen Schlüssel. Bei Dateien verschlüsselt sie nur die Dateischlüssel neu. Bevor du mit einem geänderten Schlüssel etwas speicherst oder teilst, prüft die App den Wechsel. Fragt sie dich nach einer Bestätigung, sprich zuerst mit der Person, die den Tresor verwaltet.

## Quelltext

Die kryptografischen Verfahren stehen im gemeinsamen Rust-Code unter `packages/crypto/core/`. Web-App und Browser-Erweiterung verwenden ihn als WebAssembly (WASM). Auf dem Desktop, unter Android und iOS sowie auf dem Server läuft der Rust-Code nativ. Für diese Verfahren braucht Bittery keine eigene JavaScript-Implementierung.

Du kannst den [Quelltext auf GitHub](https://github.com/bittery-org/bittery) einsehen.
