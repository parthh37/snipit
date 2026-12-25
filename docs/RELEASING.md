# Releasing

Releases are built and published by [`.github/workflows/release.yml`](../.github/workflows/release.yml).
Installed copies of Snipit find new releases through the in-app updater.

## Cut a release

Either:

- **From GitHub** — Actions → **Release** → **Run workflow** on `main`. The version box
  defaults to `patch`, which releases the next patch version (1.1.0 → 1.1.1). Enter `minor`
  (→ 1.2.0), `major` (→ 2.0.0) or an exact version (`0.2.0`, `1.2.0-beta.1`) instead. The
  workflow bumps the version, commits `Release v1.1.1` to `main`, tags it and publishes the
  release.
- **From your machine** — on an up-to-date `main`:

  ```bash
  npm run release
  git push --follow-tags
  ```

  `npm run release` bumps to the next patch version; pass `-- minor`, `-- major` or
  `-- 0.2.0` for something else. It updates the version in `package.json`,
  `package-lock.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and
  `src-tauri/Cargo.lock`, commits and creates an annotated tag. Pushing the tag starts the
  workflow.

The workflow then:

1. Checks the tag matches the version in every file above.
2. Creates a **draft** GitHub release: install instructions from
   [`.github/release-notes.md`](../.github/release-notes.md), then notes generated from
   merged PRs.
3. Builds the NSIS (`.exe`) and MSI installers, signs them for the updater and uploads them
   with `latest.json`.
4. Then builds the macOS app (universal: Apple silicon and Intel), uploads its disk image and
   its signed updater archive, and adds the two Mac platforms to the same `latest.json`. This
   waits for the Windows job because both rewrite that file.
5. Both jobs also upload their downloads under fixed names: `Snipit-Setup.exe`,
   `Snipit-Setup.msi` and `Snipit.dmg`. So
   `https://github.com/parthh37/snipit/releases/latest/download/Snipit-Setup.exe` always
   downloads the newest installer (the README links to it).
6. Checks that the release is complete for both platforms
   ([`scripts/check-release-assets.mjs`](../scripts/check-release-assets.mjs)), adds
   `SHA256SUMS.txt` for all of it and publishes the release. Only now do installed apps see it.

If either platform fails to build, or something is missing, the release stays a draft that
nobody sees. Use **Re-run failed jobs** on the workflow run to finish it, or delete the draft
and the tag.

If the `TAURI_SIGNING_PRIVATE_KEY` or `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` secret is
missing, the run fails before it bumps, tags or publishes anything. A release without
`latest.json` would make every installed copy's update check fail with "Could not fetch a
valid release JSON from the remote" (v0.2.0 through v1.1.0 shipped that way). Add the key
(below) first.

## Which installer

| File               | Installs for              | Admin? | Use it for                                     |
| ------------------ | ------------------------- | ------ | ---------------------------------------------- |
| `Snipit-Setup.exe` | The current Windows user  | No     | Everyone on Windows (the default download)     |
| `Snipit-Setup.msi` | All users on the computer | Yes    | Shared PCs, IT deployment (`msiexec /i … /qn`) |
| `Snipit.dmg`       | Drag into Applications    | No     | Macs with macOS 13.3 or later                  |

The two Windows ones bundle the WebView2 bootstrapper, add a Start menu entry and update themselves.
The `.exe` stays per-user on purpose: Tauri's "per-user or per-machine" NSIS mode asks
administrators for UAC elevation on every install and every silent update.

A version with a suffix (`0.2.0-beta.1`) is published as a pre-release. The updater only
follows the latest full release, so pre-releases reach testers who download them, not
everyone.

If `main` is branch-protected, the "Run workflow" path needs `github-actions[bot]` allowed
to push to it; otherwise release from your machine.

## How auto-update works

- `plugins.updater` in `src-tauri/tauri.conf.json` points at
  `https://github.com/parthh37/snipit/releases/latest/download/latest.json` and holds the
  **public** key.
- The checks run in the Rust core (`src-tauri/src/updater.rs`), not the main window, so they
  keep working while Snipit sits in the tray. Release builds check 5 s after start and then
  every 6 hours (30 minutes after a failed check, e.g. no network yet after a launch at
  login). Settings → **Updates** turns automatic checks off. Dev builds only check on request.
- Checking by hand: the footer link or the tray menu's **Check for updates…**.
- When a newer version exists, the main window shows a banner, the tray tooltip says so, and
  the tray item becomes **Update to Snipit x.y.z…**. If the window is hidden, a notification
  appears once per version. **Update & restart** (or the tray item) downloads it, verifies
  its signature and runs the installer in passive mode (progress bar, no prompts). On macOS it
  replaces the app in place and starts it again.
- Updater artifacts (`.sig` files) are only produced when building with
  `--config src-tauri/tauri.release.conf.json`, so local and CI builds don't need the key.

## Updater signing key (one-time setup)

The updater refuses any download not signed by the private key matching the public key in
`tauri.conf.json`. The key pair lives outside the repo:

| File                           | What                                      |
| ------------------------------ | ----------------------------------------- |
| `~/.tauri/snipit.key`          | Private key — **never commit or share**   |
| `~/.tauri/snipit.key.password` | Its password                              |
| `~/.tauri/snipit.key.pub`      | Public key (already in `tauri.conf.json`) |

Add the private key and password as repository secrets:

```bash
gh secret set TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/snipit.key
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD < ~/.tauri/snipit.key.password
```

Back both files up somewhere safe (a password manager). **If the private key is lost,
existing installs can never auto-update again** — users would have to reinstall manually.

To rotate the key: `npx tauri signer generate -w ~/.tauri/snipit.key`, put the new public
key in `tauri.conf.json`, update both secrets, and ship one release signed with the _old_
key that contains the _new_ public key before switching.

## Test a signed build locally

```bash
TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.tauri/snipit.key)" \
TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat ~/.tauri/snipit.key.password)" \
npm run tauri build -- --config src-tauri/tauri.release.conf.json
```

## macOS signing (ad hoc only)

There is no Apple Developer certificate, so `src-tauri/tauri.macos.conf.json` signs the app ad
hoc (`signingIdentity: "-"`) and it isn't notarised:

- The first launch has to be allowed with **Open Anyway** in System Settings → Privacy &
  Security (see the README).
- macOS ties the Screen Recording and Accessibility permissions to the exact build, so it may
  ask for them again after every update.

With an [Apple Developer Program](https://developer.apple.com/programs/) membership, replace the
identity with a **Developer ID Application** certificate and give the `build-macos` job the
`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_ID`, `APPLE_PASSWORD` and
`APPLE_TEAM_ID` secrets; Tauri then signs and notarises by itself. Both problems go away.

macOS 13.3 is the oldest version supported: its web view is the first that runs the interface
(Tailwind CSS 4 and Vite's default target need Safari 16.4).

## The macOS smoke test

CI installs the disk image on its Mac and runs
[`scripts/macos-smoke/run.sh`](../scripts/macos-smoke/run.sh): it adds a virtual Retina monitor,
grants the permissions, takes real captures with the mouse and compares their pixels with a test
window of known contents. The screenshots are kept as the `macos-smoke-screenshots` artifact.
It takes over the machine it runs on, so never run it on your own.

## Windows code signing (not set up yet)

Installers are not Authenticode-signed, so Windows SmartScreen shows "Windows protected
your PC" on first run (users click **More info → Run anyway**). This is separate from the
updater key above. Options: [SignPath Foundation](https://signpath.org) (free for open
source) or Azure Trusted Signing; both plug into `bundle.windows.signCommand`.
