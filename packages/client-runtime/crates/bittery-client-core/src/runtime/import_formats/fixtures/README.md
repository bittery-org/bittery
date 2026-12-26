# Import fixtures

The Rust tests and the Web import dialog use the same files. No personal accounts are needed.
The directories for Bitwarden, Chrome, Firefox and KeePassXC document the older fixtures separately.
The following files were assembled or retrieved on 2026-12-26. Values are test data.

## Encrypted exports

- `xc.kdbx` was produced on macOS with KeePassXC 2.7.8. The CLI imported
  [the synthetic XML](keepassxc/source-database.xml) using `import --set-password`.
  `attachment-import` added `test.txt` containing `Synthetic attachment` and a newline to Router Admin.
  Password `fixture`. The current entries, tags and attached bytes come over. The recycle bin
  and previous versions are counted and skipped.
- `v3.kdbx` is `test_db_with_password.kdbx` and `v2.kdbx` with `v2.keyx` is the pair
  `test_db_kdbx4_with_keyfile_v2.*` from [keepass-rs test resources](https://github.com/sseemayer/keepass-rs/tree/e0a0a98de4474876f4956fb2d69782c3e2e0b21e/tests/resources).
  The second pair tests **KDBX 4** with an XML **v2 key file**. Password `demopass`.
  Original OS and export date unknown. See the [MIT license](keepass-rs-LICENSE.txt).
- `pbkdf2.json` and `argon2id.json` are synthetic Bitwarden password-protected exports
  generated independently with Node crypto on macOS. Password `fixture`. Each contains a login
  titled `Example account`. The JSON headers record the KDF settings. Compare the
  [Bitwarden exporter](https://github.com/bitwarden/sdk-internal/blob/1de9a6a8fa3a2839601cf5b0789cde2611406f2b/crates/bitwarden-exporters/src/encrypted_json.rs).
  Account-restricted JSON and Bitwarden attachment ZIPs have separate refusal paths.

## Other providers

The files under `providers/` are synthetic. Vendor application versions, export dates and
operating systems are unavailable. These fixtures exercise explicitly supported schemas.
Do not infer compatibility with every current application version from these samples.

| File | Layout and expected behavior |
| --- | --- |
| `safari.csv` | `Title,URL,Username,Password,Notes,OTPAuth`. Passwords CSV, not a browsing-data archive. The optional key is used only when present and readable. |
| `1password-csv.csv` | `Title,Url,Username,Password,OTPAuth,Favorite,Archived,Tags,Notes`. Login and Password only. Archived rows are counted in warnings. |
| `1pux.json` | The existing multi-vault test payload. The test packs it into `export.data` with a real ZIP checksum. Missing files and unsupported categories produce warnings. |
| `keepass1.csv` | `"Account","Login Name","Password","Web Site","Comments"`. Quoted UTF-8 fields with backslash escapes. No groups, codes or attachments. |
| `lastpass.csv` | `url,username,password,totp,extra,name,grouping,fav`. Structured notes retain their text. |
| `dashlane.zip` | `credentials.csv`, `securenotes.csv`, `payments.csv`, `ids.csv`, `personalInfo.csv`. Bank details become protected fields on notes. Wi-Fi, attachments and passkeys are excluded. |
| `nordpass.csv` | Current layout with `additional_urls`, `pin` and `custom_fields`. Four item types. Empty folder rows do not create items. |

The CSV tests include quotes, embedded line breaks, leading and trailing spaces and the RFC 6238
test key at 59 seconds. During migration, we also checked public examples from
[Proton Pass](https://github.com/ProtonMail/WebClients/tree/321ec53056fdbc409cdcb03358eb3f0ecf9df04e/packages/pass/lib/import/providers)
for Safari (5 items), LastPass (14), Dashlane (15), NordPass (4) and legacy NordPass (9).
Those third-party examples are not redistributed. The
[Bitwarden importer tests](https://github.com/bitwarden/clients/tree/6fdd01bf2bdcee11012e77942ebdff66062b3296/libs/importer/src/importers)
also document header variants. See the [format notes](../../../../../../../../docs/research/password-manager-import-formats.md)
for the vendor documentation.

## SHA-256

| File | SHA-256 |
| --- | --- |
| `argon2id.json` | `f61dc65420a0cd7299b0161e13a7217285a4cbad737f665259f4bb98ce8d4594` |
| `pbkdf2.json` | `caecc5e0349bc433180d1dad166b555f9bf21d47180eb8b2fb5ab9a398addbf0` |
| `providers/1password-csv.csv` | `30404ad5310079335b3549b0892508059dc4e212bfd765f010b21d37366e0c54` |
| `providers/1pux.json` | `dabf0ccc62c3438bfbb49ba2b84d309537ae4afaf2920d889f96dce7debb7aeb` |
| `providers/dashlane.zip` | `1bb3338087edccaa79f2a92d158a8796cac42a1e3a04e15af952f58b38d21823` |
| `providers/keepass1.csv` | `3c32877a65b0fd1278353e710bdabfc940a5c6de3546060da51dd387bd8cc526` |
| `providers/lastpass.csv` | `a65b33a9e102d9c709466c56a8b35ce7e9ddd3da5d29414decfbd4dc7f56f5eb` |
| `providers/nordpass.csv` | `644d6f097d6e181f22625687d7574ada2729bb3c14ef7f0f8da11f665a8ccd24` |
| `providers/safari.csv` | `c942fdee084ec14dae06ebe25c381fbea40ecaa36ecdf7f604a4e8a7c2dfd7fb` |
| `v2.kdbx` | `b2c36cb02ac0c785ce20d24cafc7d28b14e62d83d82b07f57627779e3b46581a` |
| `v2.keyx` | `1f03ba4f0f36aea54774240844cbc7f74f23e145220054aa65e6ef8a6c928bb1` |
| `v3.kdbx` | `0909889e838988f57bea9ed33ecf244c1fb40c6efb2ba2224592659c749b884a` |
| `xc.kdbx` | `8e628d230ddd11e0ca513080966216e376e127002e8f4ea047048c5704fe3492` |
