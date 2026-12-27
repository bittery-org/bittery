---
title: Browser-Erweiterung installieren
description: Richte Bittery in Chrome, Edge oder Brave ein, um Passwörter direkt auf Websites einzutragen und zu speichern.
order: 2
---

Mit der Erweiterung füllst du Anmeldungen aus und speicherst neue Passwörter direkt auf der Website. Du brauchst ein [Bittery-Konto](/de/docs/getting-started/create-account), die [Desktop-App](https://github.com/bittery-org/bittery/releases/latest) auf diesem Computer und Chrome, Edge oder Brave mit Chromium ab Version 127.

## Die Erweiterung installieren

1. **Lade die [ZIP-Datei](https://github.com/bittery-org/bittery/releases/latest/download/bittery-extension.zip) herunter.** Entpacke sie in einen Ordner, den du an dieser Stelle behältst.
2. **Öffne die Erweiterungen des Browsers.** In Chrome erreichst du sie unter `chrome://extensions`. Schalte den **Entwicklermodus** ein und wähle **Entpackte Erweiterung laden**. Öffne den Ordner der Erweiterung.
3. **Aktualisiere diese Fassung von Hand.** Ersetze bei einer neuen Version die Dateien im Ordner. Klicke dann auf der Seite der Erweiterungen bei Bittery auf den Pfeil zum Neuladen.

## Diesen Browser verbinden

1. Öffne die Desktop-App. Melde dich dort mit der [ganzen Adresse des Servers](/de/docs/self-hosting/address) an und entsperre die Konten, die du nutzen möchtest. Auf einem zweiten Computer installierst du die Desktop-App und verbindest sie mit demselben Server. Der Server läuft nur auf dem dafür gewählten Computer.
2. Hefte Bittery an die Symbolleiste des Browsers. Klicke auf das Symbol und wähle **Mit der Desktop-App verbinden**.
3. Prüfe den Browser und die Konten im Fenster der Desktop-App. Bestätige mit Biometrie oder deinem Master-Passwort. Lehne Anfragen ab, die du nicht selbst gestellt hast. Öffne nach einer Ablehnung die Einstellungen der Desktop-App, bevor du es erneut versuchst.

Du bestätigst jedes Browserprofil einmal. Die Erweiterung fragt dich nie nach der Serveradresse, dem Secret Key oder dem Master-Passwort. Kannst du die Desktop-App nicht installieren, nutze die Web-App über HTTPS mit einem Zertifikat, dem dein Browser vertraut.

## Bittery auf einer Website nutzen

Klicke in der Symbolleiste auf Bittery oder drücke **Strg+Umschalt+L** (auf dem Mac **⌘⇧L**). Prüfe die angezeigte Adresse und wähle eine passende Anmeldung. Geht die Anmeldung im selben Tab auf derselben Website weiter, kann Bittery bis zu drei Minuten lang das Passwort oder den Einmalcode im nächsten Schritt ausfüllen. Ändert sich der Hostname, das Protokoll oder der Port, wählst du die Anmeldung erneut.

Wenn du dich mit einem neuen Passwort anmeldest, prüfe die Website und wähle einen Tresor für die neue Anmeldung oder die Anmeldung, die du ändern möchtest. In einem geteilten Tresor können auch andere die Anmeldung sehen. Deine Änderungen erscheinen sofort in der Desktop-App, auch offline. Sobald der Server wieder erreichbar ist, werden sie synchronisiert.

Fragt die Website nach einem Passkey, wähle aus, wo du ihn speichern oder welchen du verwenden möchtest. Verlangt die Website eine Bestätigung, gib dein Master-Passwort in der Desktop-App ein. Du kannst auch abbrechen oder ein anderes Gerät wählen.

## Sperren oder trennen

Lass die Desktop-App laufen. Sperrst du eine der beiden Apps, sind beide gesperrt. Beendest du die Desktop-App, endet die Verbindung. Schalte die Verbindung zum Browser in den Einstellungen der Desktop-App aus, um alle Freigaben zu löschen. Falls die Erweiterung keine Verbindung findet, öffne die installierte Desktop-App, aktiviere die Verbindung und versuche es erneut. Verwende unter Linux das installierte Paket statt eines AppImage.
