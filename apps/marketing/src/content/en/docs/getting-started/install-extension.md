---
title: Install the browser extension
description: Set up Bittery in Chrome, Edge, or Brave to fill in and save passwords on websites.
order: 2
---

Use the extension to fill in logins and save new passwords without leaving the website. You’ll need a [Bittery account](/docs/getting-started/create-account), the [desktop app](https://github.com/bittery-org/bittery/releases/latest) on this computer, and Chrome, Edge, or Brave based on Chromium 127 or later.

## Install the extension

1. **Download the [ZIP file](https://github.com/bittery-org/bittery/releases/latest/download/bittery-extension.zip).** Unzip it into a folder you can leave in place.
2. **Open your browser’s extensions page.** In Chrome, go to `chrome://extensions`. Turn on **Developer mode**, select **Load unpacked**, and choose the folder.
3. **Update this copy manually.** When there’s a new release, replace the files in the folder. On the extensions page, click the reload arrow next to Bittery.

## Connect this browser

1. Open the desktop app. Sign in there using your [whole Server address](/docs/self-hosting/address) and unlock the Accounts you want to use. On a second computer, install Desktop there and connect to the same Server. Run the Server only on the computer you chose to host it.
2. Pin Bittery to the browser toolbar. Click its icon and select **Connect to the desktop app**.
3. Check the browser and the Accounts in the Desktop window. Confirm with biometrics or your master password. Decline any request you didn't start. After declining, open Desktop settings before trying again.

You only need to approve this profile once. You never enter a Server address, Secret Key or master password in the Extension. If you can't install Desktop, use Web over HTTPS with a certificate your browser trusts.

## Use Bittery on a website

Click Bittery in the toolbar or press **Ctrl+Shift+L** (**⌘⇧L** on Mac). Check the displayed origin and choose a matching Login. When sign-in continues in the same tab on the same origin, Bittery can fill the next password or one-time code for up to three minutes. If the host, scheme or port changes, choose the Login again.

After you sign in with a new password, check the website and choose the Vault for a new Login or the existing Login to update. People with access to a shared Vault can also see what you save there. Changes appear in Desktop even offline and Sync resumes when the Server returns.

When a website asks for a Passkey, choose where to save it or which one to use. If the website requires verification, enter your master password in Desktop. You can also cancel or choose another device.

## Lock or disconnect

Keep Desktop running. Locking either app locks both. Quit Desktop to end the connection. To forget approved profiles, turn off **Connect to the browser** in Desktop settings. If the Extension cannot reach Desktop, open the installed app, enable the connection and try again. On Linux, use the installed package instead of an AppImage.
