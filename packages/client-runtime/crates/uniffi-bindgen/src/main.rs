//! Writes the Kotlin and Swift side of the `mobile` feature of `bittery-client-native`, in the version of
//! UniFFI that it uses. It reads the finished library, so it does not depend on the Runtime.

fn main() {
    uniffi::uniffi_bindgen_main()
}
