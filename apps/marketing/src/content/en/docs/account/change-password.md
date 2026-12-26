---
title: Change master password
description: Choose a new master password, save your new Emergency Kit, and sign back in on your other devices.
order: 1
---

Your items and Secret Key stay the same. You’ll get a new Emergency Kit. Your old Recovery Key will stop working.

## What you need

You’ll need a connection to your server, your current master password, and your Secret Key. If you’re already signed in, Bittery uses the Secret Key saved on this device. Have your Emergency Kit handy when you sign in on other devices.

If travel mode is on, turn it off first. Bittery needs access to all your vault keys to change your password.

## Set a new master password

1. **Open Settings** in the web or desktop app. Under **Access**, select **Master password**.
2. **Enter your current master password** in the **Current** field.
3. **Enter the new master password twice.** Use it only for Bittery. The app requires at least eight characters. We recommend at least 14, including letters, numbers, and symbols. A long sentence can be easy to remember.
4. **Select Change master password.** Bittery protects your keys on this device with the new master password. The server ends all existing sessions. Bittery signs you back in on this device with your new password.
5. **Save your new Emergency Kit.** Download the new sheet and keep it somewhere safe. If it doesn’t appear, create one under **Settings → Emergency Kit**. Until you do, you have no valid Recovery Key. If you wrote down your old master password, update that copy too.

> **Important:** Only the new Emergency Kit works for account recovery. Your Secret Key stays the same, but your Recovery Key changes.

## On your other devices

Enter your new master password. If Bittery asks you to sign in again from scratch, enter your email address and existing Secret Key too. A device that’s been offline since the change can still open its old copy with your old master password. See [Manage devices](/docs/account/manage-devices) to check where you’re signed in.

## What happens to your keys

On your device, Bittery derives a new **master unlock key** from your new master password, Secret Key, and email address.

Your device decrypts your own vault keys with the previous master unlock key and encrypts them with the new one. It does the same for your private RSA key. Bittery also generates new SRP verification data for sign-in and sends it to the server.

Your passwords, notes, and other items stay encrypted with the same vault keys. Even in a large vault, Bittery doesn’t have to re-encrypt a single item.
