//! One function decides what follows from a failure, and there are only a few answers.
use crate::{
    auth_http::Failure, replica::RejectionCode, server_contract::ErrorCode, AccountWaitingReason,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reaction {
    /// Nothing changes. The same thing is tried again later.
    Retry,
    /// What is here does not fit the Server any more, so it is fetched again.
    Refetch,
    /// The Server's last word about this one change. Its content stays here as not saved.
    Reject(RejectionCode),
    /// The Server work of this Account rests until somebody signs in. Everything local goes on.
    SignIn,
    /// The same until somebody signs in with the whole address. Nothing of the Account is given up.
    NeedsAddress(AccountWaitingReason),
    /// This Device must not keep anything of the Account.
    GiveUp(AccountWaitingReason),
}

/// What a failed request was about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum About {
    Operation,
    Item,
    Changes,
    /// A refresh and everything it needs. It never asks for another refresh.
    Everything,
}

/// What is wrong with the Session, if that is the reason. Every other end of one keeps what is here.
pub(super) fn end_of_session(failure: &Failure) -> Option<AccountWaitingReason> {
    match react(failure, About::Everything) {
        Reaction::SignIn => Some(AccountWaitingReason::ReauthenticationRequired),
        Reaction::NeedsAddress(reason) => Some(reason),
        Reaction::GiveUp(reason) => Some(reason),
        _ => None,
    }
}

/// Whether the Device has to delete what it has of the Account. Named one by one, so that a new reason
/// cannot delete anything by accident.
pub(super) fn leaves_nothing_here(reason: AccountWaitingReason) -> bool {
    match reason {
        AccountWaitingReason::ReauthenticationRequired
        | AccountWaitingReason::ServerClosed
        | AccountWaitingReason::ServerKeyMismatch => false,
        AccountWaitingReason::DeviceSignedOut
        | AccountWaitingReason::RemovedFromTeam
        | AccountWaitingReason::AccountDeleted => true,
    }
}

pub(super) fn react(failure: &Failure, about: About) -> Reaction {
    let (status, code) = match failure {
        Failure::Local(error) if error.code == crate::RuntimeErrorCode::ServerKeyMismatch => {
            return Reaction::NeedsAddress(AccountWaitingReason::ServerKeyMismatch);
        }
        Failure::Refused { status, code } => (*status, code),
        Failure::TooLarge if matches!(about, About::Item | About::Changes) => {
            return Reaction::Refetch
        }
        Failure::NoAnswer | Failure::TooLarge | Failure::Cancelled | Failure::Local(_) => {
            return Reaction::Retry
        }
    };
    if *code == ErrorCode::ServerClosed {
        return Reaction::NeedsAddress(AccountWaitingReason::ServerClosed);
    }
    match (status, about) {
        (401, _) => match code {
            ErrorCode::DeviceSignedOut => Reaction::GiveUp(AccountWaitingReason::DeviceSignedOut),
            ErrorCode::RemovedFromTeam => Reaction::GiveUp(AccountWaitingReason::RemovedFromTeam),
            ErrorCode::AccountDeleted => Reaction::GiveUp(AccountWaitingReason::AccountDeleted),
            _ => Reaction::SignIn,
        },
        (408 | 425 | 429 | 500..=599, _) | (_, About::Everything) => Reaction::Retry,
        // An older Server does not know this request yet, which says nothing about its content.
        _ if matches!(
            code,
            ErrorCode::ApiRouteNotFound | ErrorCode::MethodNotAllowed
        ) =>
        {
            Reaction::Retry
        }
        (_, About::Item | About::Changes) => Reaction::Refetch,
        (403, About::Operation) => Reaction::Reject(RejectionCode::VaultAccessDenied),
        (404, About::Operation) => Reaction::Reject(RejectionCode::ItemNotFound),
        (_, About::Operation) => Reaction::Reject(RejectionCode::Refused),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERYTHING: [About; 4] = [
        About::Operation,
        About::Item,
        About::Changes,
        About::Everything,
    ];

    fn refused(status: u16, code: ErrorCode) -> Failure {
        Failure::Refused { status, code }
    }

    #[test]
    fn silence_and_trouble_at_the_server_decide_nothing() {
        for about in EVERYTHING {
            assert_eq!(react(&Failure::NoAnswer, about), Reaction::Retry);
            for (status, code) in [
                (408, ErrorCode::BadRequest),
                (429, ErrorCode::RateLimited),
                (500, ErrorCode::InternalError),
                (503, ErrorCode::InternalError),
                (404, ErrorCode::ApiRouteNotFound),
            ] {
                assert_eq!(react(&refused(status, code), about), Reaction::Retry);
            }
        }
    }

    #[test]
    fn a_refusal_ends_only_the_change_it_is_about() {
        let reaction = |status, code| react(&refused(status, code), About::Operation);
        for (status, code) in [
            (400, ErrorCode::BadRequest),
            (413, ErrorCode::PayloadTooLarge),
            (422, ErrorCode::OperationIdReused),
        ] {
            assert_eq!(
                reaction(status, code),
                Reaction::Reject(RejectionCode::Refused)
            );
        }
        assert_eq!(
            reaction(403, ErrorCode::Forbidden),
            Reaction::Reject(RejectionCode::VaultAccessDenied)
        );
        assert_eq!(
            reaction(404, ErrorCode::NotFound),
            Reaction::Reject(RejectionCode::ItemNotFound)
        );
    }

    /// Whoever runs the Server may have a new secret, and nobody loses anything because of that.
    #[test]
    fn a_closed_server_rejects_no_change_and_gives_nothing_up() {
        for about in EVERYTHING {
            let closed = refused(403, ErrorCode::ServerClosed);
            assert_eq!(
                react(&closed, about),
                Reaction::NeedsAddress(AccountWaitingReason::ServerClosed)
            );
        }
        for (reason, gives_up) in [
            (AccountWaitingReason::ReauthenticationRequired, false),
            (AccountWaitingReason::ServerClosed, false),
            (AccountWaitingReason::DeviceSignedOut, true),
            (AccountWaitingReason::RemovedFromTeam, true),
            (AccountWaitingReason::AccountDeleted, true),
        ] {
            assert_eq!(leaves_nothing_here(reason), gives_up, "{reason:?}");
        }
    }

    #[test]
    fn only_a_refresh_never_asks_for_a_refresh() {
        let unusable_cursor = refused(400, ErrorCode::BadRequest);
        assert_eq!(react(&unusable_cursor, About::Changes), Reaction::Refetch);
        assert_eq!(react(&unusable_cursor, About::Everything), Reaction::Retry);
        assert_eq!(react(&Failure::TooLarge, About::Item), Reaction::Refetch);
        assert_eq!(
            react(&Failure::TooLarge, About::Everything),
            Reaction::Retry
        );
    }

    #[test]
    fn an_ended_session_asks_for_a_sign_in_whatever_was_asked() {
        for about in EVERYTHING {
            let ended = refused(401, ErrorCode::Unauthorized);
            assert_eq!(react(&ended, about), Reaction::SignIn);
        }
    }
}
