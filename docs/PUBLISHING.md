# Publishing a release

For [kops-1/boiii-server-maker](https://github.com/kops-1/boiii-server-maker). The examples use `1.0.0`; put the new version everywhere.

## Once, in the settings of the repository

- **Settings > Advanced Security > Private vulnerability reporting:** switch it on. [SECURITY.md](../SECURITY.md) and the issue page send people there.
- **Settings > General > Social preview:** `assets/branding/social-preview.png`.

## 1. Rehearse

1. Merge everything for the release into `main`. **Windows CI** and **Dependencies** must be green.
2. **Actions > Release draft > Run workflow**, on `main`. It builds the installer and the portable zip, installs, updates from 0.51.0 and removes them, and checks the dependencies. It creates no release. The files are under **Artifacts** of the run (`packages`, and `gateway-packages` with the gateway for people who run one).
3. Try these files on a real PC, with a real server: see [testing notes](TESTING.md). Write down there what was tried, on which Windows and BOIII, and what was not.

## 2. Raise the version

1. In `Cargo.toml`: `version = "1.0.0"` under `[workspace.package]`. Run `cargo check --workspace`, which updates `Cargo.lock`.
2. In `README.md`: `**Version:** 1.0.0`.
3. In `CHANGELOG.md`: a section `## 1.0.0`, made from "Unreleased".
4. Commit, push to `main`, and wait for **Windows CI**.

## 3. Tag

```powershell
git switch main
git pull
git tag v1.0.0
git push origin v1.0.0
```

The **Release draft** workflow stops if the tag, `Cargo.toml`, `README.md` and `CHANGELOG.md` do not name the same version. Then it runs all checks again, and prepares a draft with exactly the files that passed: the installer, the portable zip, the gateway (`bsm-gateway.zip` and `bsm-gateway-linux-x86_64`) and `SHA256SUMS.txt`. It also records at GitHub where they were built.

If it fails, nothing is public. Repair it on `main`, and move the tag: `git tag -f v1.0.0`, `git push -f origin v1.0.0`. Never move the tag of a release that is public; raise the version instead.

## 4. Look at the draft

1. Download the files from the draft and check them:

   ```powershell
   Get-FileHash .\BoiiiServerMakerSetup.exe, .\BoiiiServerMaker-portable.zip, .\bsm-gateway.zip, .\bsm-gateway-linux-x86_64
   Get-Content .\SHA256SUMS.txt
   gh attestation verify .\BoiiiServerMakerSetup.exe --repo kops-1/boiii-server-maker
   gh attestation verify .\BoiiiServerMaker-portable.zip --repo kops-1/boiii-server-maker
   gh attestation verify .\bsm-gateway.zip --repo kops-1/boiii-server-maker
   gh attestation verify .\bsm-gateway-linux-x86_64 --repo kops-1/boiii-server-maker
   ```

   The two gateway files are for whoever offers a gateway, not for players. CI built and checked them, but the Linux one has not run on a real server until somebody runs it on one: do that once, with `chmod +x bsm-gateway-linux-x86_64` and `./bsm-gateway-linux-x86_64 init-community 203.0.113.10:41000 27017` in an empty folder.

2. Install them once more on a real PC. The build machine has no graphics card, so it does not prove that the main window opens.
3. Write the notes: what is new, the known limits, and what was not tried in a real game. Do not promise what [testing notes](TESTING.md) do not show, such as public play on mobile data.
4. For the first release after 0.51.0, the notes must say: **0.51.0 does not look for new versions. Whoever has it has to download this one by hand.** Tell people where they got 0.51.0, too.

## 5. Publish

Press **Publish release**, with **Set as the latest release** on and **Set as a pre-release** off. The app asks GitHub for `/releases/latest`. That leaves out drafts and pre-releases, and answers "404 Not Found" if there is nothing else.

## 6. Check that people hear of it

```powershell
(Invoke-RestMethod https://api.github.com/repos/kops-1/boiii-server-maker/releases/latest).tag_name
```

It must say `v1.0.0`. The app shows a new version within a day, and `bsm update` at once. Download the files from the public page once more and compare them with `SHA256SUMS.txt`.

If the project moves, change `repository` in `Cargo.toml`: the app looks for new versions there. Versions that are out already go on asking the old address.

## If something is wrong with a release

Do not replace its files: their checksums are known. Publish a version with a higher number. Until it is there, edit the notes, and if the release does harm, mark it as a pre-release. The app then finds the one before it.
