---
title: Use your laptop as the server
description: Pair your phone or another computer over home Wi-Fi, add a private route and work while the laptop sleeps.
order: 8
---

When you choose **On this computer**, the server starts inside Desktop. Your first login needs an email address, a master password and the Secret Key Bittery makes for you. No mail is sent. Save your Emergency Kit somewhere safe. At first only Desktop on this computer can reach the server.

## Connect another device

1. Connect the laptop and the other device to the same trusted Wi-Fi. Internet access, a domain and a VPN are all optional.
2. On your laptop open **Settings → Access for other devices** and choose **Find private networks**. Your system may ask for location permission to identify your Wi-Fi access point. Bittery does not ask for your location. Choose the trusted adapter by its name and IPv4 address. Leave access off in cafés and on guest networks.
3. Turn on the switch. If the firewall asks about incoming connections, allow Bittery only on your private network. Keep TCP port 48220 closed to the internet. Never forward it on your router.
4. Scan the code in the Bittery app on your phone. On another computer choose **I have an address** in Desktop and paste the whole link. Keep it private. It contains the secret part of the address and identifies your server by its key. Only use a code from a laptop you trust.
5. Enter your login email, the **Secret Key** printed on your Emergency Kit and your master password. Use the address on the laptop for this step even if your kit shows a local address. You never need to send your kit to another person.

Approve the browser extension in Desktop on the computer where you use that browser. The extension uses that copy of your vaults. Web still needs HTTPS trusted by the browser.

While Desktop is running, access resumes after sleep or a change of address only on the approved Wi-Fi access point. Paired devices look for the laptop using local multicast DNS. Nearby devices can see this lookup. Switching access off cancels automatic reconnection. After quitting Desktop, choose the network again.

Switching to a different access point, even on a mesh with the same Wi-Fi name, suspends access. Check **Access for other devices**. If the access point cannot be identified, Bittery keeps access off. Some Wi-Fi drivers do not supply this information. On Windows a network configured to accept packets addressed to a different adapter is also unavailable.

If your firewall, router or system blocks local discovery, open **Settings → Server addresses** on each paired device. Scan the current code from Desktop or paste the new address. Select **Verify and add**. Keep the existing account and its unsent changes. Desktop certificates cover only the IP address shown. You can save four additional addresses and remove one to make room.

After restarting Desktop, waking from sleep or changing networks, check **Access for other devices**. Select the network again if access stopped. If the address changed, open **Settings → Server addresses** on each paired device. Scan the new code or paste the new address and choose **Verify and add**. Keep the existing account so unsent changes stay with it. You can remove an extra address at any time.

If the saved server key does not match, stop. Check that you have the right laptop and network. A different key needs separate verification and a new sign-in. Never switch to HTTP to get past a warning.

## Use your own VPN away from home

For example, run a WireGuard VPN on your home router. Give each device its own VPN configuration and an address on a private subnet. Allow only your devices to reach each other through the tunnel. Keep the VPN endpoint separate from Bittery.

The laptop must show the VPN as a separate tunnel. Some adapters do not report a verifiable connection and cannot be selected. After a disconnect or sleep, choose the tunnel again. Private access alone cannot publish invitations or share links. Never forward the private port.

Connect the laptop to the VPN. In Desktop allow its VPN interface as a second network. On your phone, connect to the same VPN and add the laptop’s VPN address, such as `https://10.12.0.2:48220`, under **Server addresses**. Test it while both devices are connected. Bittery checks the same server key on each route and tries the available routes automatically. The VPN must carry HTTPS all the way to the laptop.

## When the laptop is asleep

You can unlock a device that already has your vaults. Bittery shows when it last finished syncing. Changes wait on that device and catch up when the server is reachable. If both devices changed one item, choose which version to keep. Avoid signing out of a device with unsent changes.

**Settings → Devices** shows where your account is signed in. Sign out a lost device there. An offline device still has its copy until it hears from the server. Turning off network access stops all private connections immediately and keeps local changes. Locking the laptop’s vaults leaves access running. Quitting Desktop stops the server.

For access around the clock, plan a move to [one container](/docs/self-hosting/one-container) on an always-on computer. Keep a safe backup of the server and its TLS key. Starting an empty container creates a separate server.
