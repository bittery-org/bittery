---
title: Den Laptop als Server nutzen
description: Verbinde dein Handy oder einen weiteren Computer im WLAN, ergänze eine private Adresse und arbeite weiter, wenn der Laptop schläft.
order: 8
---

Wählst du **Auf diesem Computer**, startet der Server in der Desktop-App. Für die erste Anmeldung brauchst du eine E-Mail-Adresse, dein Master-Passwort und den Secret Key, den Bittery für dich erzeugt. Es wird keine E-Mail verschickt. Bewahre dein Notfall-Kit sicher auf. Anfangs erreicht nur die Desktop-App auf diesem Computer den Server.

## Ein weiteres Gerät verbinden

1. Verbinde den Laptop und das andere Gerät mit deinem vertrauten WLAN. Das geht auch ohne Internet, Domain oder VPN.
2. Entsperre dein Konto auf dem Laptop und öffne **Einstellungen → Zugriff für andere Geräte**. Wähle dein privates Netzwerk anhand des Namens und der IPv4-Adresse. Lass den Zugriff in Gastnetzen und Cafés ausgeschaltet.
3. Schalte den Zugriff ein. Fragt die Firewall nach eingehenden Verbindungen, erlaube Bittery nur in deinem privaten Netzwerk. Halte den TCP-Port 48220 zum Internet hin geschlossen. Leite ihn nie am Router weiter.
4. Scanne den Code auf deinem Handy in der Bittery-App. Auf einem weiteren Computer wählst du in der Desktop-App **Ich habe eine Adresse** und fügst den ganzen Link ein. Halte ihn geheim. Er enthält den geheimen Teil der Adresse und kennzeichnet deinen Server durch seinen Schlüssel. Verwende nur einen Code von einem Laptop, dem du vertraust.
5. Gib deine E-Mail-Adresse, den **Secret Key** aus deinem Notfall-Kit und dein Master-Passwort ein. Nimm die Adresse vom Laptop, auch wenn auf deinem Kit eine lokale Adresse steht. Du musst dein Kit niemandem schicken.

Erlaube die Browser-Erweiterung in der Desktop-App auf dem Computer, auf dem du den Browser verwendest. Sie nutzt die dort gespeicherten Tresore. Für die Web-App brauchst du weiterhin HTTPS mit einem Zertifikat, dem dein Browser vertraut.

## Den Laptop wiederfinden

Prüfe **Zugriff für andere Geräte** nach einem Neustart, nach dem Ruhezustand oder nach einem Netzwerkwechsel. Ist der Zugriff aus, wähle das Netzwerk erneut. Hat sich die Adresse geändert, öffne auf jedem verbundenen Gerät **Einstellungen → Serveradressen**. Scanne den neuen Code oder füge die neue Adresse ein und wähle **Prüfen und hinzufügen**. Behalte das bestehende Konto, damit ungesendete Änderungen erhalten bleiben. Zusätzliche Adressen kannst du jederzeit entfernen.

Stimmt der gespeicherte Serverschlüssel nicht überein, brich ab. Prüfe, ob Laptop und Netzwerk stimmen. Ein anderer Schlüssel muss separat geprüft werden und erfordert eine neue Anmeldung. Wechsle bei einer Warnung nie zu HTTP.

## Unterwegs mit deinem eigenen VPN

Du kannst zum Beispiel ein eigenes WireGuard-VPN auf deinem Router zu Hause betreiben. Gib jedem Gerät eine eigene VPN-Konfiguration und eine Adresse in einem privaten Teilnetz. Erlaube im Tunnel nur deinen Geräten, einander zu erreichen. Halte den VPN-Zugang von Bittery getrennt.

Verbinde den Laptop mit dem VPN. Erlaube in der Desktop-App zusätzlich die VPN-Verbindung. Verbinde dein Handy mit demselben VPN und füge unter **Serveradressen** die VPN-Adresse des Laptops hinzu, zum Beispiel `https://10.12.0.2:48220`. Teste die Verbindung, während beide Geräte im VPN sind. Bittery prüft auf jedem Weg denselben Serverschlüssel und probiert die Adressen automatisch. HTTPS muss durch den Tunnel bis zum Laptop reichen.

## Wenn der Laptop schläft

Ein Gerät, auf dem deine Tresore schon liegen, kannst du weiter entsperren. Bittery zeigt den Stand der letzten vollständigen Synchronisierung. Änderungen warten auf dem Gerät, bis der Server wieder erreichbar ist. Haben beide Geräte denselben Eintrag geändert, wählst du die gewünschte Version. Melde dich auf einem Gerät mit ungesendeten Änderungen möglichst nicht ab.

Unter **Einstellungen → Geräte** siehst du, wo dein Konto angemeldet ist. Melde dort ein verlorenes Gerät ab. Solange es offline ist, behält es seine Kopie. Schaltest du den Netzwerkzugriff aus, enden alle privaten Verbindungen sofort. Lokale Änderungen bleiben erhalten. Sperrst du die Tresore auf dem Laptop, bleibt der Zugriff aktiv. Beendest du die Desktop-App, stoppt der Server.

Soll dein Server rund um die Uhr erreichbar sein, plane einen Umzug in [einen Container](/de/docs/self-hosting/one-container) auf einem Rechner, der immer läuft. Sichere den Server und seinen TLS-Schlüssel. Ein leerer Container startet einen eigenen Server.
