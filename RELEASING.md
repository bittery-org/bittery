# Releasing Bittery

Bittery uses one version for the server, web app, desktop app, browser extension and the apps for Android and iOS. Stable Git tags are the record of published versions, while the version files on `main` describe the latest release or the release currently being prepared.

Maintainers normally release entirely through GitHub. Do not edit version files or create release tags by hand.

## Prepare a release

1. Open the repository's **Actions** tab.
2. Select **Prepare release**.
3. Choose **Run workflow** from `main`. The workflow refuses to run from any other branch.
4. Select the version change:
   - `patch` for compatible fixes, such as `0.4.1` to `0.4.2`.
   - `minor` for compatible features, such as `0.4.1` to `0.5.0`.
   - `major` for breaking changes, such as `0.4.1` to `1.0.0`.
5. Run the workflow.

The workflow calculates the next version from whichever is newer, the latest stable `v*` tag or the version already on `main`. Bumping from the tag alone would walk the version backwards whenever a release pull request merged but tagging failed. It then updates every release surface, formats the affected JSON files, verifies the result, pushes `release/vX.Y.Z`, opens a release pull request, and starts CI for that branch.

Running the workflow again for the same version updates the existing release branch and pull request rather than creating another release.

## Review the release pull request

Before merging:

- Fetch the current Public Suffix List with `node packages/client-runtime/scripts/update-public-suffix-list.mjs`. It decides which website may use a passkey.
- Fetch the current list of browsers with `node apps/android/scripts/update-browser-list.mjs`, and read what has changed: Bittery on Android believes these apps when they say which website is open.
- Run `apps/android/scripts/smoke-test.sh` with an emulator in English, and `apps/ios/smoke-test.sh` with a simulator, each with an Account that was made for testing. They sign in, make a Login, lock and find it again, in the app as it would be published. CI does not run them. The scripts say what they need.
- Confirm the proposed version is appropriate.
- Review the comparison link in the pull request description.
- Confirm user-facing changes are ready to publish.
- Wait for all required CI checks to pass. After the merge nothing is tagged as long as CI of the last commit is not green.
- Edit the pull request description if maintainers need additional release context.

The release pull request must keep its generated `release/vX.Y.Z` branch name and hidden release marker. The tagging workflow uses both to distinguish a prepared release from an ordinary pull request.

The browser tests of the web app and the extension run on release pull requests, scheduled verification, and explicit manual CI runs. Ordinary pull requests and pushes to `main` keep the faster static, unit, integration, and server checks. To run only the browser tests for a branch, use `gh workflow run e2e.yml --ref <branch>`. A manual CI run would repeat everything that the pull request has checked already.

Merging the release pull request is the publication decision. Do not merge it until the release should begin.

## What happens after merge

The **Tag release** workflow checks out the exact merge commit and verifies that:

- CI of the release pull request is green, with the browser tests of the web app and the extension.
- Every tracked release surface contains the same version.
- The repository version is not behind release history.
- The release branch, pull request marker, and repository version agree.
- The proposed version is newer than the latest stable release.
- The target tag does not already exist.

It then creates an annotated `vX.Y.Z` tag on the merge commit and dispatches the **Release** workflow for that tag.

The release workflow validates the tag against the repository before building anything. It then builds the server and web container images for Intel, AMD and ARM processors, the desktop installers and the browser extension, all without a cache. The image `bittery` for one container is put together from those two and gets the newest PostgreSQL 18. Only when every file is there do the images get their names. The GitHub Release comes last, with the installer for people who run Bittery themselves, checksums and provenance attestations.

It does not build the apps for Android and iOS. They carry the same version, and CI builds and tests them when they or Core have changed, but nobody publishes them anywhere yet. Who signs them and where they go is not decided.

GitHub keeps a new image private. After the first release with the image `bittery`, open it under **Packages** of the organization and make it public, or nobody can load it.

Then change the release in the template for Railway, see [its README](deploy/railway/README.md#with-every-release).

## PostgreSQL in Desktop

The installers carry PostgreSQL 18. Desktop never downloads it at first start. The build uses the
[Theseus archives](https://github.com/theseus-rs/postgresql-binaries/releases) for Apple silicon
(macOS 15 or later), Windows x64 and Linux x64. Windows includes the Visual C++ runtime from the
build tools. Linux uses the system C++ runtime, as on an up-to-date Ubuntu 22.04.

Before a release, check for PostgreSQL updates. Pin the version and each archive's SHA-256 in
[`prepare-postgres.mjs`](apps/desktop/scripts/prepare-postgres.mjs) and check the list of libraries
against the new programs. The release workflow verifies the signed provenance of each archive and
tests saving a first password and reopening it on each system. It also checks crash recovery and a
real upgrade from PostgreSQL 17 in a temporary directory with `test-postgres.mjs`. CI does that too,
on Linux and Windows. When the major
version changes, update the test archive pins and bundle the previous version under
`postgresql/previous` for `pg_upgrade` (ADR 0020). The signing step covers both versions.

## Signing the desktop app

On macOS and Windows the signing step covers the native messaging host and the PostgreSQL programs
and libraries before the installer is built. Microsoft's runtime DLLs keep their own signatures.
For Linux, verify the signed provenance of the whole installer, including PostgreSQL, with
`gh attestation verify Bittery.AppImage --repo bittery-org/bittery` or the same command for `Bittery.deb`.

Without a certificate the workflow still builds the desktop app, and the GitHub Release says for each system that it is not signed. macOS then refuses to open the app at first, and Windows warns before the installer starts. As soon as the secrets below exist, the next release is signed. If only some of a system's secrets and variables exist, or a signature is not valid, the release stops.

Enter them in the repository under **Settings, Secrets and variables, Actions**. Never put a certificate or a key into the repository.

### macOS

You need a membership in the [Apple Developer Program](https://developer.apple.com/programs/), which costs a yearly fee.

1. Create a certificate of the type **Developer ID Application** at [Certificates](https://developer.apple.com/account/resources/certificates/list). Only the Account Holder can do that. The signing request it asks for comes from Keychain Access on a Mac: **Certificate Assistant, Request a Certificate From a Certificate Authority**, saved to disk.
2. Open the downloaded certificate, so that it lands in your keychain. In Keychain Access, under **My Certificates**, export it with its key as a `.p12` file and choose a password for it.
3. Turn it into text: `openssl base64 -A -in certificate.p12 -out certificate.txt`
4. In [App Store Connect](https://appstoreconnect.apple.com/access/integrations/api), under **Users and Access, Integrations**, create a team key with the role **Developer**. Apple notarizes with it. The `.p8` file can be downloaded only once.
5. Enter five secrets:

| Secret | Content |
|---|---|
| `APPLE_CERTIFICATE` | the content of `certificate.txt` |
| `APPLE_CERTIFICATE_PASSWORD` | the password from step 2 |
| `APPLE_API_ISSUER` | the Issuer ID above the list of keys |
| `APPLE_API_KEY_ID` | the Key ID beside the key |
| `APPLE_API_KEY` | the content of the `.p8` file |

6. Keep the `.p12` and `.p8` files in a safe place and delete the other copies.

### Windows

Certificates for Windows no longer come as a file, so the workflow signs with [Azure Artifact Signing](https://learn.microsoft.com/azure/artifact-signing/), formerly Trusted Signing. It has a monthly fee. Look first [who can use it](https://learn.microsoft.com/azure/artifact-signing/quickstart): companies in the European Union can, and people without a company, at the time of writing, only in the United States and Canada. Whoever cannot use it needs a certificate from another provider with a signing service of its own, and its command in `apps/desktop/scripts/signing.mjs`.

1. In the Azure portal, create an **Artifact Signing account**, let Microsoft check your identity and create a **certificate profile** of the type **Public Trust**.
2. In Microsoft Entra ID, create an **app registration** and a **client secret** for it. Write down when the secret ends.
3. In the Artifact Signing account, under **Access control (IAM)**, give this app the role **Artifact Signing Certificate Profile Signer**.
4. Enter three secrets:

| Secret | Content |
|---|---|
| `AZURE_TENANT_ID` | the Directory (tenant) ID of the app registration |
| `AZURE_CLIENT_ID` | its Application (client) ID |
| `AZURE_CLIENT_SECRET` | the value of the client secret |

5. Enter three variables, in the tab **Variables**:

| Variable | Content |
|---|---|
| `WINDOWS_SIGNING_ENDPOINT` | the address of the account's region, such as `https://weu.codesigning.azure.net` |
| `WINDOWS_SIGNING_ACCOUNT` | the name of the account |
| `WINDOWS_SIGNING_PROFILE` | the name of the certificate profile |

Windows may still warn about a signed app until enough people have installed it.

### Try it

Run the **Release** workflow by hand from a branch. It builds everything and publishes nothing. The steps **Check the signature** show the result, and the artifact `release` holds the files and the text of the GitHub Release.

## Release notes and changelog

GitHub generates release notes from pull requests merged since the previous release. `.github/release.yml` groups those changes into Security, Features, Fixes, Maintenance, and Other changes.

Apply accurate labels to pull requests so the generated notes stay useful. Add the `skip-changelog` label to work that should not appear in release notes.

The GitHub Release is currently the project changelog. If Bittery later adds a tracked `CHANGELOG.md`, generate and review its new section in the release pull request. The tag-triggered build must remain read-only with respect to repository version and changelog files.

## Version safeguards

`pnpm run version:check` verifies both internal consistency and release history. It checks:

- Root `package.json`
- Desktop and extension `package.json`
- Desktop `tauri.conf.json`
- Server and desktop `Cargo.toml`
- The Bittery package entries in the server and desktop Cargo lockfiles
- Android `build.gradle.kts` and iOS `Project.xcconfig`. The number that the stores would ask for follows from the version: 1.2.3 is 1002003. So a second upload would need a new version

The browser extension manifest is not on that list because `apps/extension/manifest.config.js` derives its version from `apps/extension/package.json`, so it cannot drift.

The repository version may equal the latest tag immediately after publication, but it may never be lower. Release preparation additionally requires a strictly newer version.

The history check needs the release tags, so every job that runs it must check out with `fetch-depth: 0`. Missing tags fail the check rather than skipping it silently; a repository that has genuinely never released can pass `--allow-no-releases` for its first release.

For local diagnosis, these commands do not publish anything:

```bash
pnpm run version:check
node --test "scripts/**/*.test.mjs"
```

`pnpm run version:sync -- X.Y.Z` remains available for repairing version drift on a development branch. Run Biome over the changed JSON files afterward and submit the repair through a normal pull request. It must not be used as a substitute for the **Prepare release** workflow.

## Failures and recovery

### Preparation fails

Fix the reported problem on `main`, then run **Prepare release** again. No tag or published artifact exists at this stage.

### CI fails on the release pull request

Fix the failure before merging. For a release-only correction, update the generated release branch through a reviewed commit. Re-running **Prepare release** resets that branch from current `main`, reapplies the version, and updates the pull request.

### Tagging fails after merge

If CI of the release pull request was not green yet, wait for it or repair it, then run the failed job again.

Do not create a different tag or increment the version to work around the failure. Inspect the **Tag release** run and repair the automation or inconsistent repository state. Re-run the failed job only when its validations are satisfied and `vX.Y.Z` still does not exist.

### Publication fails after the tag exists

The tag is immutable release identity and must not be moved or reused. Re-run the failed **Release** jobs after correcting transient infrastructure or credentials. If the tagged source itself is defective, prepare a new patch release instead of replacing the tag.

### A release must be cancelled

Close an unmerged release pull request and delete its generated release branch. Once the release pull request has been merged and the tag exists, do not delete or rewrite the tag; follow up with a patch release when necessary.
