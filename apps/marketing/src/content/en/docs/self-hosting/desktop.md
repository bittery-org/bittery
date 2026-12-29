---
title: Run Bittery on your computer
description: Start a private server in the desktop app and choose whether to connect other devices over Wi-Fi.
order: 1.5
---

[Download the desktop app](/apps) and choose **On this computer**. Bittery starts the server and database inside the app. You can do this offline, without Docker or a domain. Only the app on this computer has access at first.

[Create your account](/docs/getting-started/create-account) and keep your Emergency Kit somewhere safe. Your email address identifies your account. The built-in server sends no email.

Already running Bittery on another device? Choose **I have an address** and paste the whole link from that device to connect to your existing vaults.

## Connect another device

1. Connect the laptop and the other device to the same trusted Wi-Fi. Internet access, a domain and a VPN are all optional.
2. On your laptop open **Settings → Access for other devices** and choose **Find private networks**. Your system may ask for location permission to identify your Wi-Fi access point. Bittery does not ask for your location. Choose the trusted adapter by its name and IPv4 address. Leave access off in cafés and on guest networks.
3. Turn on the switch. If the firewall asks about incoming connections, allow Bittery only on your private network. Keep TCP port 48220 closed to the internet. Never forward it on your router.
4. Scan the code in the Bittery app on your phone. On another computer choose **I have an address** in Desktop and paste the whole link. Keep it private. It contains the secret part of the address and identifies your server by its key. Only use a code from a laptop you trust.
5. Enter your login email, the **Secret Key** printed on your Emergency Kit and your master password. Use the address on the laptop for this step even if your kit shows a local address. You never need to send your kit to another person.

Approve the browser extension in Desktop on the computer where you use that browser. The extension uses that copy of your vaults. Web still needs HTTPS trusted by the browser.

While Desktop is running, access resumes after sleep or a change of address only on the approved Wi-Fi access point. Paired devices look for the laptop using local multicast DNS. Nearby devices can see this lookup. Switching access off cancels automatic reconnection. After quitting Desktop, choose the network again.

Approve each trusted Wi-Fi access point separately. A mesh or the 2.4 and 5 GHz bands of one router can use different access points. A switch to an unapproved one suspends access. Check **Access for other devices** and select it only if you trust it. Wired connections and Wi-Fi adapters that cannot identify the access point are unsupported. Windows also excludes networks that accept packets addressed to another adapter.

If your firewall, router or system blocks local discovery, open **Settings → Server addresses** on each paired device. Scan the current code from Desktop or paste the new address. Select **Verify and add**. Keep the existing account and its unsent changes. Desktop certificates cover only the IP address shown. You can save four additional addresses and remove one to make room.

If the server key differs, stop and check the laptop and network. A different device may have taken the old address. If you know the key was replaced, confirm the change directly with the administrator, choose **Verify a replacement key**, scan the trusted new code and sign in again. Never switch to HTTP to get past a warning.

## Use your own VPN away from home

For example, run a WireGuard VPN on your home router. Give each device its own VPN configuration and an address on a private subnet. Allow only your devices to reach each other through the tunnel. Keep the VPN endpoint separate from Bittery.

The laptop must join the VPN and show a separate tunnel. A router forwarding traffic from another subnet to the laptop’s Wi-Fi address is insufficient. Some adapters do not report a verifiable connection and cannot be selected. After a disconnect or sleep, choose the tunnel again. Private access alone cannot publish invitations or share links. Never forward the private port.

Connect the laptop to the VPN. In Desktop allow its VPN interface as a second network. On your phone, connect to the same VPN and add the laptop’s VPN address, such as `https://10.12.0.2:48220`, under **Server addresses**. Test it while both devices are connected. Bittery checks the same server key on each route and tries the available routes automatically. The VPN must carry HTTPS all the way to the laptop.

## When the laptop is asleep

You can unlock a device that already has your vaults. Bittery shows when it last finished syncing. Changes wait on that device and catch up when the server is reachable. If both devices changed one item, choose which version to keep. Avoid signing out of a device with unsent changes.

**Settings → Devices** shows where your account is signed in. Sign out a lost device there. An offline device still has its copy until it hears from the server. Turning off network access stops all private connections immediately and keeps local changes. Locking the laptop’s vaults leaves access running. To stop access while locked, choose **Stop access on all networks** in the Bittery tray menu or quit Desktop. Quitting stops the server.

## Look for new versions yourself

Desktop doesn’t update itself and never asks the internet for a newer version. Paired devices only compare themselves with your server. On the laptop, app and server always have the same version. **You won’t get a notice there, even if a new version closes a security hole.**

1. Look at the [releases on GitHub](https://github.com/bittery-org/bittery/releases) regularly. With a GitHub account you can choose **Watch → Custom → Releases** there and get a message for each one.
2. Download the installer for your system: `Bittery.dmg`, `Bittery-setup.exe`, `Bittery.AppImage` or `Bittery.deb`.
3. Check where it comes from before you open it. Install the [GitHub CLI](https://cli.github.com) and run this in the download folder, with the name of your file:

   ```bash
   gh attestation verify Bittery.dmg --repo bittery-org/bittery
   ```

   If the check fails, delete the file and don’t install it.
4. Quit Bittery and install the new version. Your server and your vaults stay in place.

## Around the clock

For access around the clock, plan a move to [one container](/docs/self-hosting/one-container) on an always-on computer. Use [Move Server](/docs/self-hosting/one-container#move-a-trusted-server) to transfer the verified identity. On each paired device, open **Settings → Server addresses** and verify the link from the new server. Starting an empty container creates a separate server.
