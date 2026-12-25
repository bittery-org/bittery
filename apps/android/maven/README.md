# The Kotlin part of rustls-platform-verifier

It lets the Rust code ask Android whether it trusts a certificate. Its project publishes it only as files on GitHub, in the
branch `maven-archive` of [rustls/rustls-platform-verifier](https://github.com/rustls/rustls-platform-verifier), under the MIT
or the Apache 2.0 license. GitHub often refuses such downloads when it is busy, so the two files lie here, unchanged.

The version is the one of `rustls-platform-verifier-android` in `packages/client-runtime/Cargo.lock`. If that changes, bring the
new `.aar` and `.pom` here, and their checksums into `gradle/verification-metadata.xml`.
