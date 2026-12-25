use sqlx::{query, query_scalar};
use std::sync::Arc;
use time::OffsetDateTime;

use super::*;
use crate::domains::auth::email::emailed_code_capture;
use crate::test_support::{
    seed_item, seed_user, seed_vault, with_api_test_app, with_api_test_app_state, with_test_config,
};

const EMAIL: &str = "verification-codes@example.com";
const USER_ID: &str = "verification_code_user";
const SHARE_LINK_ID: &str = "verification_code_share_link";

#[test]
fn generated_codes_are_six_ascii_digits() {
    for _ in 0..100 {
        let code = generate_code();
        assert!(VerificationCodeService::is_valid_code(&code));
        assert_eq!(code.len(), 6);
    }
}

#[tokio::test]
async fn codes_expire_exhaust_and_consume_once_for_each_purpose() {
    with_api_test_app("verification_code_lifecycle", |app| async move {
        seed_share_link(&app.pool).await;
        let codes = VerificationCodeService::new(&app.pool, &app.state.config);

        let recovery = VerificationPurpose::Recovery;
        let share_email = VerificationPurpose::ShareEmail {
            share_link_id: SHARE_LINK_ID,
        };
        let email_change = VerificationPurpose::EmailChange { user_id: USER_ID };

        for purpose in [recovery, share_email, email_change] {
            assert_exhausts_after_five_wrong_attempts(&codes, purpose).await;
            assert_consumes_once(&codes, purpose).await;
        }

        let (_, code) = codes
            .issue_now(share_email, EMAIL)
            .await
            .expect("code should issue");
        query("UPDATE verification_code SET expires_at = $1 WHERE email = $2")
            .bind(OffsetDateTime::now_utc() - time::Duration::seconds(1))
            .bind(EMAIL)
            .execute(&app.pool)
            .await
            .expect("share code should expire");
        assert_eq!(
            codes
                .verify(share_email, EMAIL, &code)
                .await
                .expect("expired verification should resolve"),
            VerificationCodeOutcome::Invalid
        );
    })
    .await;
}

#[tokio::test]
async fn a_lockout_burns_pending_codes() {
    with_api_test_app_state(
        "verification_code_lockout",
        |state| {
            with_test_config(
                state,
                &[
                    ("RATE_LIMIT_RECOVERY_VERIFY_MAX", "2"),
                    ("RATE_LIMIT_RECOVERY_LOCK_MINUTES", "15"),
                ],
            )
        },
        |app| async move {
            let codes = VerificationCodeService::new(&app.pool, &app.state.config);
            let purpose = VerificationPurpose::Recovery;
            let (_, code) = codes
                .issue_now(purpose, EMAIL)
                .await
                .expect("code should issue");

            assert_eq!(
                codes
                    .verify_with_lockout(purpose, EMAIL, "000000", app.state.rate_limiter.as_ref())
                    .await
                    .expect("first failure should resolve"),
                LockoutVerificationCodeOutcome::Invalid
            );
            assert!(matches!(
                codes
                    .verify_with_lockout(purpose, EMAIL, "000000", app.state.rate_limiter.as_ref())
                    .await
                    .expect("second failure should resolve"),
                LockoutVerificationCodeOutcome::LockoutTriggered { .. }
            ));
            assert!(matches!(
                codes
                    .verify_with_lockout(purpose, EMAIL, &code, app.state.rate_limiter.as_ref())
                    .await
                    .expect("locked verification should resolve"),
                LockoutVerificationCodeOutcome::Locked { .. }
            ));
        },
    )
    .await;
}

#[tokio::test]
async fn a_code_that_could_not_be_delivered_is_not_left_active() {
    with_api_test_app_state(
        "verification_code_undelivered",
        |state| with_test_config(state, &[("BITTERY_ENABLE_DEV_AUTH_STUBS", "false")]),
        |app| async move {
            seed_share_link(&app.pool).await;
            let codes = VerificationCodeService::new(&app.pool, &app.state.config);

            for purpose in [
                VerificationPurpose::Recovery,
                VerificationPurpose::ShareEmail {
                    share_link_id: SHARE_LINK_ID,
                },
                VerificationPurpose::EmailChange { user_id: USER_ID },
            ] {
                codes
                    .issue_and_deliver(purpose, EMAIL, Language::En)
                    .await
                    .expect_err("delivery should fail without the dev stub");

                assert!(
                    newest_active_code(&app.pool, purpose, EMAIL, None)
                        .await
                        .expect("active code check should resolve")
                        .is_none(),
                    "{} kept an undelivered code active",
                    purpose.slug()
                );
            }
        },
    )
    .await;
}

#[tokio::test]
async fn emailed_codes_for_the_same_recipient_are_isolated_by_test_database() {
    let issued = Arc::new(tokio::sync::Barrier::new(2));

    let verify_in_database = |test_name: &'static str, issued: Arc<tokio::sync::Barrier>| async move {
        with_api_test_app(test_name, |app| async move {
            let codes = VerificationCodeService::new(&app.pool, &app.state.config);
            codes
                .issue_and_deliver(VerificationPurpose::Recovery, EMAIL, Language::En)
                .await
                .expect("recovery code should be delivered");
            let verification_id = query_scalar::<_, String>(
                "SELECT id FROM verification_code WHERE email = $1 AND used_at IS NULL ORDER BY created_at DESC LIMIT 1",
            )
            .bind(EMAIL)
            .fetch_one(&app.pool)
            .await
            .expect("this test database should contain its verification row");

            // Force both deliveries to exist before either test reads its plaintext code.
            // An email-keyed global map deterministically returned the same last write here.
            issued.wait().await;
            let code = emailed_code_capture::latest(&verification_id)
                .expect("this verification delivery should retain its own code");
            assert!(matches!(
                codes
                    .verify(VerificationPurpose::Recovery, EMAIL, &code)
                    .await
                    .expect("verification should resolve"),
                VerificationCodeOutcome::Valid { .. }
            ));
        })
        .await;
    };

    tokio::join!(
        verify_in_database("verification_capture_database_a", issued.clone()),
        verify_in_database("verification_capture_database_b", issued),
    );
}

impl VerificationCodeService<'_> {
    /// The ID and the code, as they go into the mail.
    async fn issue_now(
        &self,
        purpose: VerificationPurpose<'_>,
        email: &str,
    ) -> Result<(String, String), AppError> {
        let mut transaction = self.begin(purpose, email).await?;
        let issued = self.issue(&mut transaction, purpose, email).await?;
        commit(transaction).await?;
        Ok(issued)
    }
}

#[tokio::test]
async fn a_right_code_after_four_wrong_ones_counts_and_a_sixth_try_does_not() {
    with_api_test_app("verification_code_tries", |app| async move {
        let codes = VerificationCodeService::new(&app.pool, &app.state.config);
        let purpose = VerificationPurpose::Recovery;
        let (_, code) = codes.issue_now(purpose, EMAIL).await.unwrap();
        for _ in 0..4 {
            codes.verify(purpose, EMAIL, "000000").await.unwrap();
        }
        // Whoever knows the code may ask again, for example when what it allows did not work out.
        for _ in 0..3 {
            let right = codes.verify(purpose, EMAIL, &code).await.unwrap();
            assert!(matches!(right, VerificationCodeOutcome::Valid { .. }));
        }
        codes.verify(purpose, EMAIL, "000000").await.unwrap();
        let late = codes.verify(purpose, EMAIL, &code).await.unwrap();
        assert_eq!(late, VerificationCodeOutcome::Invalid);
    })
    .await;
}

/// Forty at once, and the database says how many of them were compared.
#[tokio::test]
async fn many_tries_at_once_are_no_more_than_five() {
    with_api_test_app("verification_code_at_once", |app| async move {
        let codes = VerificationCodeService::new(&app.pool, &app.state.config);
        let purpose = VerificationPurpose::Recovery;
        codes.issue_now(purpose, EMAIL).await.unwrap();
        let tries = (0..40).map(|_| codes.verify(purpose, EMAIL, "000000"));
        for outcome in futures_util::future::join_all(tries).await {
            assert_eq!(outcome.unwrap(), VerificationCodeOutcome::Invalid);
        }
        let attempts: i32 = query_scalar("SELECT attempts FROM verification_code")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(attempts, 5);
    })
    .await;
}

#[tokio::test]
async fn a_share_link_gets_one_code_when_many_ask_at_once() {
    with_api_test_app("verification_code_link_at_once", |app| async move {
        seed_share_link(&app.pool).await;
        let codes = VerificationCodeService::new(&app.pool, &app.state.config);
        let ask = || codes.issue_for_share_link(SHARE_LINK_ID, EMAIL, Language::En);
        let asked = futures_util::future::join_all((0..8).map(|_| ask())).await;
        assert_eq!(asked.iter().filter(|it| it.is_ok()).count(), 1);
        for sent in 2..=5 {
            query("UPDATE verification_code SET created_at = created_at - interval '2 minutes'")
                .execute(&app.pool)
                .await
                .unwrap();
            ask().await.unwrap_or_else(|_| panic!("code {sent}"));
        }
        query("UPDATE verification_code SET created_at = created_at - interval '2 minutes'")
            .execute(&app.pool)
            .await
            .unwrap();
        ask().await.expect_err("a sixth code");
    })
    .await;
}

async fn assert_exhausts_after_five_wrong_attempts(
    codes: &VerificationCodeService<'_>,
    purpose: VerificationPurpose<'_>,
) {
    let (_, code) = codes
        .issue_now(purpose, EMAIL)
        .await
        .expect("code should issue");
    assert_ne!(code, "000000");

    for _ in 0..5 {
        assert_eq!(
            codes
                .verify(purpose, EMAIL, "000000")
                .await
                .expect("wrong verification should resolve"),
            VerificationCodeOutcome::Invalid
        );
    }

    let used = query_scalar::<_, bool>(
        "SELECT used_at IS NOT NULL FROM verification_code WHERE email = $1 AND purpose = $2 ORDER BY created_at DESC LIMIT 1",
    )
    .bind(EMAIL)
    .bind(purpose.slug())
    .fetch_one(codes.pool)
    .await
    .expect("verification row should load");
    assert!(used);
}

async fn assert_consumes_once(
    codes: &VerificationCodeService<'_>,
    purpose: VerificationPurpose<'_>,
) {
    let (_, code) = codes
        .issue_now(purpose, EMAIL)
        .await
        .expect("code should issue");
    let VerificationCodeOutcome::Valid { verification_id } = codes
        .verify(purpose, EMAIL, &code)
        .await
        .expect("correct verification should resolve")
    else {
        panic!("correct code should verify");
    };

    assert!(codes
        .consume(codes.pool, &verification_id)
        .await
        .expect("first consume should resolve"));
    assert!(!codes
        .consume(codes.pool, &verification_id)
        .await
        .expect("second consume should resolve"));
}

async fn seed_share_link(pool: &sqlx::PgPool) {
    seed_user(pool, "verification_code_user", "Verification User", EMAIL).await;
    seed_vault(
        pool,
        "verification_code_vault",
        "Verification Vault",
        "personal",
        "verification_code_user",
        None,
    )
    .await;
    seed_item(
        pool,
        "verification_code_item",
        "verification_code_vault",
        "login",
        "encrypted-data",
        "encryption-iv",
        "verification_code_user",
    )
    .await;
    query(
        "INSERT INTO share_link (id, item_id, created_by_id, token_hash, access_mode, encrypted_item_data, encryption_iv, expires_at, allowed_email) VALUES ($1, $2, $3, $4, 'email-restricted', $5, $6, $7, 'reader@example.com')",
    )
    .bind(SHARE_LINK_ID)
    .bind("verification_code_item")
    .bind("verification_code_user")
    .bind("verification-code-token-hash")
    .bind("encrypted-data")
    .bind("encryption-iv")
    .bind(OffsetDateTime::now_utc() + time::Duration::days(1))
    .execute(pool)
    .await
    .expect("share link should seed");
}

/// Each code works only where it was made for: this purpose, this User, this address.
#[tokio::test]
async fn a_code_is_worth_nothing_anywhere_else() {
    with_api_test_app("verification_code_scope", |app| async move {
        seed_share_link(&app.pool).await;
        seed_user(&app.pool, "somebody_else", "Else", "else@example.com").await;
        let codes = VerificationCodeService::new(&app.pool, &app.state.config);
        let purpose = VerificationPurpose::EmailChange { user_id: USER_ID };
        let (_, code) = codes.issue_now(purpose, EMAIL).await.unwrap();

        for (purpose, email) in [
            (VerificationPurpose::Recovery, EMAIL),
            (
                VerificationPurpose::ShareEmail {
                    share_link_id: SHARE_LINK_ID,
                },
                EMAIL,
            ),
            (
                VerificationPurpose::EmailChange {
                    user_id: "somebody_else",
                },
                EMAIL,
            ),
            (purpose, "another@example.com"),
        ] {
            assert_eq!(
                codes.verify(purpose, email, &code).await.unwrap(),
                VerificationCodeOutcome::Invalid,
                "{} {email}",
                purpose.slug()
            );
        }
        assert!(matches!(
            codes.verify(purpose, EMAIL, &code).await.unwrap(),
            VerificationCodeOutcome::Valid { .. }
        ));
    })
    .await;
}
