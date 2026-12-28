---
title: Bittery auf dem eigenen Computer starten
description: Starte den Server direkt in der Desktop-App und verbinde bei Bedarf weitere Geräte im WLAN.
order: 1.5
---

[Lade die Desktop-App herunter](/de/apps) und wähle **Auf diesem Computer**. Bittery startet den Server und die Datenbank direkt in der App. Du brauchst weder Docker noch eine Domain oder eine Internetverbindung. Anfangs hat nur die App auf diesem Computer Zugriff.

[Lege dein Konto an](/de/docs/getting-started/create-account) und bewahre dein Notfall-Kit sicher auf. Deine E-Mail-Adresse dient zur Anmeldung. Die Desktop-App verschickt keine E-Mails.

Läuft Bittery schon auf einem anderen Gerät? Wähle **Ich habe eine Adresse** und füge den ganzen Link von dort ein. So verbindest du dich mit deinen bestehenden Tresoren.

## Ein weiteres Gerät verbinden

1. Verbinde den Laptop und das andere Gerät mit deinem vertrauten WLAN. Das geht auch ohne Internet, Domain oder VPN.
2. Öffne auf dem Laptop **Einstellungen → Zugriff für andere Geräte** und wähle **Private Netzwerke suchen**. Dein System fragt eventuell nach der Standortberechtigung, um den WLAN-Zugangspunkt zu erkennen. Bittery ruft deinen Standort nicht ab. Wähle den vertrauten Adapter anhand seines Namens und seiner IPv4-Adresse. Lass den Zugriff in Cafés und Gastnetzen ausgeschaltet.
3. Schalte den Zugriff ein. Fragt die Firewall nach eingehenden Verbindungen, erlaube Bittery nur in deinem privaten Netzwerk. Halte den TCP-Port 48220 zum Internet hin geschlossen. Leite ihn nie am Router weiter.
4. Scanne den Code auf deinem Handy in der Bittery-App. Auf einem weiteren Computer wählst du in der Desktop-App **Ich habe eine Adresse** und fügst den ganzen Link ein. Halte ihn geheim. Er enthält den geheimen Teil der Adresse und kennzeichnet deinen Server durch seinen Schlüssel. Verwende nur einen Code von einem Laptop, dem du vertraust.
5. Gib deine E-Mail-Adresse, den **Secret Key** aus deinem Notfall-Kit und dein Master-Passwort ein. Nimm die Adresse vom Laptop, auch wenn auf deinem Kit eine lokale Adresse steht. Du musst dein Kit niemandem schicken.

Erlaube die Browser-Erweiterung in der Desktop-App auf dem Computer, auf dem du den Browser verwendest. Sie nutzt die dort gespeicherten Tresore. Für die Web-App brauchst du weiterhin HTTPS mit einem Zertifikat, dem dein Browser vertraut.

Solange Desktop läuft, setzt Bittery den Zugriff nach dem Ruhezustand oder einem Adresswechsel nur am freigegebenen WLAN-Zugangspunkt fort. Verbundene Geräte suchen den Laptop über lokales Multicast-DNS. Andere Geräte in der Nähe können die Suche sehen. Schaltest du den Zugriff aus, endet auch die automatische Verbindung. Nach dem Beenden von Desktop musst du das Netzwerk erneut auswählen.

Gib jeden vertrauten WLAN-Zugangspunkt einzeln frei. Ein Mesh oder die Frequenzbänder eines Routers mit 2,4 und 5 GHz können verschiedene Zugangspunkte verwenden. Ein Wechsel zu einem unbekannten Zugangspunkt unterbricht den Zugriff. Prüfe **Zugriff für andere Geräte** und wähle ihn nur aus, wenn du ihm vertraust. Kabelnetzwerke und WLAN-Adapter ohne erkennbaren Zugangspunkt werden nicht unterstützt. Unter Windows ist auch ein Netzwerk nicht verfügbar, das Pakete für einen anderen Adapter akzeptiert.

Blockieren Firewall, Router oder System die lokale Suche, öffne auf jedem verbundenen Gerät **Einstellungen → Serveradressen**. Scanne den aktuellen Code aus Desktop oder füge die neue Adresse ein. Wähle **Prüfen und hinzufügen**. Behalte das bestehende Konto mit seinen ungesendeten Änderungen. Das Zertifikat gilt nur für die angezeigte IP-Adresse. Du kannst vier zusätzliche Adressen speichern. Entferne bei Bedarf eine davon.

Stimmt der gespeicherte Serverschlüssel nicht überein, brich ab. Prüfe Laptop und Netzwerk. Vielleicht hat ein anderes Gerät die alte Adresse bekommen. Wurde der Schlüssel ersetzt, bestätige den Wechsel direkt mit dem Admin. Wähle **Neuen Schlüssel prüfen**, scanne den neuen Code aus vertrauenswürdiger Quelle und melde dich erneut an. Wechsle bei einer Warnung nie zu HTTP.

## Unterwegs mit deinem eigenen VPN

Du kannst zum Beispiel ein eigenes WireGuard-VPN auf deinem Router zu Hause betreiben. Gib jedem Gerät eine eigene VPN-Konfiguration und eine Adresse in einem privaten Teilnetz. Erlaube im Tunnel nur deinen Geräten, einander zu erreichen. Halte den VPN-Zugang von Bittery getrennt.

Der Laptop muss selbst mit dem VPN verbunden sein und einen eigenen Tunnel anzeigen. Eine Weiterleitung vom Router aus einem anderen Teilnetz an die WLAN-Adresse des Laptops reicht nicht. Manche Adapter melden keine überprüfbare Verbindung und lassen sich deshalb nicht auswählen. Nach einer Unterbrechung oder dem Ruhezustand musst du den Tunnel erneut auswählen. Privater Zugriff allein ermöglicht keine Einladungs- oder Freigabelinks. Leite den privaten Port nie weiter.

Verbinde den Laptop mit dem VPN. Erlaube in der Desktop-App zusätzlich die VPN-Verbindung. Verbinde dein Handy mit demselben VPN und füge unter **Serveradressen** die VPN-Adresse des Laptops hinzu, zum Beispiel `https://10.12.0.2:48220`. Teste die Verbindung, während beide Geräte im VPN sind. Bittery prüft auf jedem Weg denselben Serverschlüssel und probiert die Adressen automatisch. HTTPS muss durch den Tunnel bis zum Laptop reichen.

## Wenn der Laptop schläft

Ein Gerät, auf dem deine Tresore schon liegen, kannst du weiter entsperren. Bittery zeigt den Stand der letzten vollständigen Synchronisierung. Änderungen warten auf dem Gerät, bis der Server wieder erreichbar ist. Haben beide Geräte denselben Eintrag geändert, wählst du die gewünschte Version. Melde dich auf einem Gerät mit ungesendeten Änderungen möglichst nicht ab.

Unter **Einstellungen → Geräte** siehst du, wo dein Konto angemeldet ist. Melde dort ein verlorenes Gerät ab. Solange es offline ist, behält es seine Kopie. Schaltest du den Netzwerkzugriff aus, enden alle privaten Verbindungen sofort. Lokale Änderungen bleiben erhalten. Sperrst du die Tresore auf dem Laptop, bleibt der Zugriff aktiv. Um den Zugriff bei gesperrten Tresoren zu beenden, wähle im Menü des Bittery-Symbols **Zugriff in allen Netzwerken beenden** oder beende die Desktop-App. Beim Beenden stoppt der Server.

## Selbst nach neuen Versionen schauen

Die Desktop-App aktualisiert sich nicht selbst und fragt nie im Internet nach einer neueren Version. Verbundene Geräte vergleichen sich nur mit deinem Server. Auf dem Laptop haben App und Server immer dieselbe Version. **Dort bekommst du keinen Hinweis, auch wenn eine neue Version eine Sicherheitslücke schließt.**

1. Schau regelmäßig bei den [Versionen auf GitHub](https://github.com/bittery-org/bittery/releases) nach. Mit einem GitHub-Konto kannst du dort **Watch → Custom → Releases** wählen und bekommst zu jeder eine Nachricht.
2. Lade das Installationsprogramm für dein System herunter: `Bittery.dmg`, `Bittery-setup.exe`, `Bittery.AppImage` oder `Bittery.deb`.
3. Prüfe vor dem Öffnen, woher es kommt. Installiere die [GitHub CLI](https://cli.github.com) und führe im Download-Ordner diesen Befehl mit dem Namen deiner Datei aus:

   ```bash
   gh attestation verify Bittery.dmg --repo bittery-org/bittery
   ```

   Schlägt die Prüfung fehl, lösche die Datei und installiere sie nicht.
4. Beende Bittery und installiere die neue Version. Dein Server und deine Tresore bleiben erhalten.

## Rund um die Uhr

Soll dein Server rund um die Uhr erreichbar sein, plane einen Umzug in [einen Container](/de/docs/self-hosting/one-container) auf einem Rechner, der immer läuft. Übertrage die geprüfte Identität mit [Server umziehen](/de/docs/self-hosting/one-container#mit-einem-vertrauenswuerdigen-server-umziehen). Öffne auf jedem gekoppelten Gerät **Einstellungen → Serveradressen** und prüfe den Link vom neuen Server. Ein leerer Container startet einen eigenen Server.
