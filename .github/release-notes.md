## Install on Windows

**[⬇ Download Snipit-Setup.exe](https://github.com/{{REPO}}/releases/download/{{TAG}}/Snipit-Setup.exe)** (Windows 10/11, 64-bit) and run it.

- Installs in a few seconds for your Windows account, with **no admin rights needed**.
- Adds Snipit to the Start menu, starts it at login and puts it in the system tray (look for
  the Snipit icon by the clock, or under the **^** arrow).
- Installs Microsoft Edge WebView2 if the PC doesn't have it yet.
- Updates itself from then on.

**For everyone on a PC, or IT deployment:** use
[Snipit-Setup.msi](https://github.com/{{REPO}}/releases/download/{{TAG}}/Snipit-Setup.msi)
instead. It installs for all users and needs admin rights
(`msiexec /i Snipit-Setup.msi /qn` installs silently).

> **"Windows protected your PC"?** The installer isn't code-signed yet, so SmartScreen
> warns about it. Click **More info → Run anyway**. `SHA256SUMS.txt` below lists the
> checksum of every file.

## Install on macOS

**[⬇ Download Snipit.dmg](https://github.com/{{REPO}}/releases/download/{{TAG}}/Snipit.dmg)** (macOS 13.3 or later, Apple silicon and Intel), open it and drag Snipit into **Applications**.

- The app isn't notarised yet, so macOS blocks it the first time. Try to open it once, then go
  to **System Settings → Privacy & Security** and click **Open Anyway**.
- Allow it under **Screen & System Audio Recording** there and restart it. Scrolling captures
  also need **Accessibility**. Snipit shows a button to the right page when one is missing.
- If macOS later asks whether Snipit may "bypass the system private window picker", click **Allow**.
- It lives in the menu bar and updates itself from then on. After an update macOS may ask for
  the permissions again.
