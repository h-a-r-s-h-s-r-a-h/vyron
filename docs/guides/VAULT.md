# Your vault: password, backup, moving to another computer

## Set, change or remove the master password

1. Open **Settings**, section **App lock**.
2. **Set a master password**, **Change password** or **Switch off app lock**.

Write the password down somewhere safe. Nobody can recover it.

## Back up or move everything

1. Settings, section **Backup**, **Export**. Choose a password for the file, then where to save it.
2. On the other computer: install VYRON, finish the first start, then Settings, **Import**, and enter that password.

Import replaces everything saved in VYRON on that computer.

## When something is wrong

| Message | What to do |
|---|---|
| "The password is not correct." | Check Caps Lock and the keyboard layout |
| "The vault file was damaged. Its backup was restored." | Nothing; your most recent change may be missing |
| "The vault file and its backup are both damaged." | See below |
| "The system keychain is not available." | Unlock the keychain of your system and choose **Try again** |
| "The system keychain no longer holds the key of this vault." | See below |

To start again from an export: close VYRON, move `vault.bin` and `vault.bak` out of the app data folder
(Linux: `~/.local/share/app.vyron.desktop/`), start VYRON, then import the export.
