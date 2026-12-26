//! Certificates on Android. Only Java knows which ones the phone trusts, also those that somebody
//! installed for a Server of their own, and Rust has to be given the way to it.

use jni::{
    errors::ThrowRuntimeExAndDefault,
    objects::{JClass, JObject},
    EnvUnowned,
};

/// `CertificateTrust.connect` in the app. It comes before the first request to a Server.
#[no_mangle]
pub extern "system" fn Java_com_bittery_mobile_core_CertificateTrust_connect<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    context: JObject<'caller>,
) {
    env.with_env(|env| rustls_platform_verifier::android::init_with_env(env, context))
        .resolve::<ThrowRuntimeExAndDefault>()
}
