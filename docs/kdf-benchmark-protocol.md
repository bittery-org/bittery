# KDF benchmark protocol

Record Desktop and Android results separately. Do not substitute desktop Node
timings for either environment.

Use this fixed vector for every run:

- Password: `testPassword123!`
- Secret Key: `A3-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX`
- Email: `test@example.com`
- Profile: schema 2, `argon2id`, 49,152 KiB, 6 iterations, parallelism 1

For each target, discard five warm-up runs, record 30 measured runs with a
monotonic clock around the complete `deriveKeys` call, and report both the
median and the maximum latency in milliseconds. Confirm the output against the
cross-platform vector before accepting timings:

- Auth key: `eK72GIhy+AkdpPMl5ecTKlvYSedpJCpWBhj6yWD/AH0=`
- Master unlock key: `gYuoT3pgfPXI+YtaUIS+ZXCZO73ki5M1eezKsRQG9jU=`

## Desktop

Measure the native Runtime in the packaged Desktop app. The Extension delegates to Desktop and does
no key derivation. Record the build revision, operating system, CPU, median and maximum.

## Low-end Android

Run the same vector through its Runtime binding on a
named low-end physical device. Use `SystemClock.elapsedRealtimeNanos()` around the complete call and
keep the device unplugged from thermal throttling or record its thermal state.
Record device model, Android version, ABI, build revision, median, and maximum.

Desktop packaging, native builds, and physical-device execution are manual
gates and must be explicitly authorized. Results belong below once those gates
are run; leaving them blank is preferable to recording desktop proxy evidence.

| Target | Environment | Median (ms) | Maximum (ms) |
| --- | --- | ---: | ---: |
| Desktop | Pending authorized packaged run | — | — |
| Low-end Android | Pending authorized run on a phone | — | — |
