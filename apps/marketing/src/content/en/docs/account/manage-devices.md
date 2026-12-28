---
title: Manage devices
description: See where you’re signed in, rename devices, and sign out a lost device remotely.
order: 2
---

In the web or desktop app, go to **Settings → Access → Devices** to see where you’re signed in. You can sign out a device from here even if you no longer have it.

## Identify and rename devices

The list shows each device’s name, app, browser, operating system, IP address, and last activity. **This device** marks the one you’re using.

1. **Select the name or pencil icon** next to the device.
2. **Give it a name you’ll recognize.** For example, you might want to tell your work laptop apart from your home laptop.

## Add a device

**Running the server in Desktop?** Open **Settings → Access for other devices** on that computer and [allow access over your Wi-Fi](/docs/self-hosting/desktop). Use the link or QR code shown there. The local address on your Emergency Kit works only on the first computer.

**Running a separate server?** Find the whole address and QR code below the device list.

On another computer, choose **I have an address** and paste the whole link. Sign in with your email address, Secret Key and master password.

Bittery then loads your items. If it says nothing is here yet, the server hasn’t sent them. Bittery tries again on its own. Your items aren’t gone.

## Sign out a lost device

1. **Find the device in the list.** Check its name and last activity. To sign out the device you’re using, open the menu in the upper right.
2. **Select Sign out and confirm.** The server ends the session immediately and sends the device nothing new. For a browser, this ends the sessions for all tabs in that browser profile.
3. **Sign back in if you get the device back.** You’ll need the [full server address](/docs/self-hosting/address), your email address, master password, and Secret Key.

## When Bittery deletes local data

Once the device reconnects and learns that you signed it out, Bittery deletes the keys and the local copy of your account on that device. This works even when the app is locked. Any changes the device hasn’t sent yet are lost.

A device that stays offline keeps its encrypted copy. So can a browser you’ve already closed. The server can tell the device about the sign-out only until the session’s original expiration date.

> **Important:** If you also plan to [change the secret part of the server address](/docs/self-hosting/address), sign out the device first. Wait until it’s been online again. After the change, the device can’t reach the server at its old address.

## If someone may have used your account

Sign out any device someone else might have access to. [Change your master password immediately](/docs/account/change-password). This ends all existing sessions. If Bittery was unlocked when you lost the device, change the most important passwords stored there next. Someone may already have seen them.

## Sessions and unlocking

Sessions last 24 hours on the web and 30 days in desktop and mobile apps. An active app renews the session halfway through. Each Web tab has its own session. The browser extension uses the desktop app on this computer. The server stores only a hash of the session token. When a session expires, you can sign back in with your master password on a device you’ve used before.

Your **master unlock key** exists in plain text only in memory. Depending on your device, you can unlock Bittery with a fingerprint or a Windows Hello PIN.

While this option is on, Bittery stores an encrypted copy of the master unlock key and a separate device key to open it. Your system releases that device key only after you answer its prompt. Bittery doesn’t store your master password. The web app doesn’t store a copy of the master unlock key.
