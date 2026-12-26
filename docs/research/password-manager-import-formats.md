# Password-manager imports

[Bittery #29](https://github.com/bittery-org/bittery/issues/29) covers CSV imports.
[Direct KeePass import](https://github.com/bittery-org/bittery/issues/218) also supports
passwords and key files. The [user guide](../../apps/marketing/src/content/en/docs/getting-started/import-passwords.md)
lists the supported formats and limitations.

## Add a format

Start in [Core](../../packages/client-runtime/crates/bittery-client-core/src/runtime/import_formats).
The hosting app only selects files, requests a preview and lets the person choose destinations.
A preview does not save anything. The usual Import operation still accepts and seals batches.

1. Add an `ImportFormat` variant in [the protocol](../../packages/client-runtime/crates/bittery-client-core/src/protocol/import_formats.rs)
   and a match arm in `import_formats/mod.rs`. For a single login table, follow `logins::safari`.
   Use `Table::read`, declare the accepted layouts, then call `out.folder`, `out.title`,
   `out.code` and `out.add`. Use a separate module when a source has multiple item categories.
2. Keep passwords and notes byte-for-byte, including spaces. Reject structural errors for the entire
   selection. Report losses on individual items with a typed warning. Reuse `fields.rs` for URLs,
   expiry dates and one-time codes, and `archive::unpack` for bounded in-memory ZIP reading.
   Keep the order stable across reads. Attach files to the next item with `out.attach` before `out.add`.
3. Run `pnpm --filter @bittery/client-runtime generate:runtime-protocol-contract`.
   The exhaustive [file picker](../../packages/app/src/import/formats.ts) now needs the label and extensions.
   Translate new messages in both locales and run `pnpm i18n:generate`.
4. Add a safe input with [provenance and checksum](../../packages/client-runtime/crates/bittery-client-core/src/runtime/import_formats/fixtures/README.md).
   Test the preview, malformed rows, wrong layouts, supported categories and a fixed-time TOTP when applicable.
   Run `cargo test --manifest-path packages/client-runtime/Cargo.toml -p bittery-client-core import_formats`,
   rebuild with `pnpm build:crypto-wasm`, and exercise the picker in `import-export.spec.ts`.
   Update the English and German guides together.

## Boundaries

The file port supplies the combined bytes and an ordered list of names and lengths. Dashlane processes
recognized members in a fixed order. The resume mark uses a digest of file contents, and also the member
names for a Dashlane selection. It contains no file contents, passwords or key files. Attachments are
uploaded separately. Before handover, `PlanImportBatch` reserves all Item IDs and the Operation ID.
A sealed receipt lets Core distinguish pending, absent and ambiguous batches on resume. On a retry it
checks file contents on the exact Item and excludes attachment IDs already confirmed for another file.
Bittery passkeys stay sealed between preview and acceptance.

The input limit is 32 MiB. BTTRX and 1PUX allow 256 MiB archives with 32 MiB of expanded metadata,
100 MiB per file and 512 MiB of expanded files in total. Oversized files are skipped with a warning. Preview checks accepted ZIP members and keeps their
byte ranges. Core expands a compressed attachment again only when it is needed for upload.
Unlock limits live in the Crypto Core's `bitwarden_export.rs` and the KDBX reader in `kdbx.rs`.

For KDBX 3 and 4 we chose [neotales-keepass](https://crates.io/crates/neotales-keepass) for its
configurable limits on key derivation work, decompression, pooled binaries and XML depth. The same
reader builds for native clients and WebAssembly. Fixtures cover both versions, key files, wrong
passwords, groups and attachments. A key file can contain up to 64 KiB. Hardware keys are outside
the current file picker. The AES-KDF limit is 20 million rounds in WebAssembly and 100 million
on native platforms. UUID references occupying a whole title, password, username, URL or notes field
can copy that same field. Unresolved references are kept hidden with a warning.

## Primary sources

- Bitwarden: [custom CSV/JSON format and samples](https://bitwarden.com/help/condition-bitwarden-import/), [export formats and lossiness](https://bitwarden.com/en-gb/help/export-your-data/), and [Authenticator import/export and TOTP behavior](https://bitwarden.com/help/authenticator-import-export/).
- 1Password: [current export instructions and CSV field coverage](https://support.1password.com/export/) and [1PUX specification](https://support.1password.com/1pux-format/).
- Dashlane: [current CSV export behavior](https://support.dashlane.com/hc/en-us/articles/32905278138002-Export-your-Dashlane-data-using-a-CSV-file) and [confirmation of the multi-file ZIP](https://support.dashlane.com/hc/en-us/articles/14632321789586-I-want-to-print-my-passwords-or-other-data).
- Chrome: [Google Password Manager export instructions](https://support.google.com/chrome/answer/13068232) and Chromium’s [CSV writer](https://github.com/chromium/chromium/blob/main/components/password_manager/core/browser/export/password_csv_writer.cc) plus [writer tests](https://github.com/chromium/chromium/blob/main/components/password_manager/core/browser/export/password_csv_writer_unittest.cc).
- Firefox: [Mozilla export instructions](https://support.mozilla.org/en-US/kb/export-login-data-firefox) and Mozilla’s [desktop CSV exporter](https://github.com/mozilla/enterprise-firefox/blob/main/toolkit/components/passwordmgr/LoginExport.sys.mjs).
- Apple: [Passwords app CSV export instructions and exclusions](https://support.apple.com/guide/passwords/export-passwords-mchl35b12625/mac).
- KeePass: [official import/export formats](https://keepass.info/help/base/importexport.html) and [generic CSV examples](https://keepass.info/help/kb/imp_csv.html).
- KeePassXC: [official project/source](https://github.com/keepassxreboot/keepassxc) and a maintainer-produced [CSV example showing the six-column schema](https://github.com/keepassxreboot/keepassxc/issues/4558).
- LastPass schema corroboration: Bitwarden’s maintained [LastPass CSV importer](https://github.com/bitwarden/clients/blob/main/libs/importer/src/importers/lastpass/lastpass-csv-importer.ts) and [tests, including TOTP](https://github.com/bitwarden/clients/blob/main/libs/importer/src/importers/lastpass/lastpass-csv-importer.spec.ts). This is not a LastPass-owned schema, hence the lower confidence rating.
- Bitwarden [encrypted export types](https://bitwarden.com/help/encrypted-export/) and [password-protected JSON writer](https://github.com/bitwarden/sdk-internal/blob/1de9a6a8fa3a2839601cf5b0789cde2611406f2b/crates/bitwarden-exporters/src/encrypted_json.rs).
- Apple [Safari export contents](https://developer.apple.com/documentation/safariservices/importing-data-exported-from-safari).
- NordPass [CSV examples in Proton Pass](https://github.com/ProtonMail/WebClients/tree/321ec53056fdbc409cdcb03358eb3f0ecf9df04e/packages/pass/lib/import/providers/nordpass).
