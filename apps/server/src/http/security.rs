use utoipa::openapi::{
    path::Operation,
    security::{HttpAuthScheme, HttpBuilder, SecurityRequirement, SecurityScheme},
    OpenApi,
};

pub(super) const BEARER_AUTH_SCHEME: &str = "bearerAuth";

/// What answers without a Session. The handlers decide that. This says it to whoever reads the contract, and
/// a test asks every other operation without one.
const PUBLIC_OPERATIONS: [&str; 18] = [
    "getApiMetadata",
    "openDoor",
    "getServerAddress",
    "checkEmail",
    "startLogin",
    "finishLogin",
    "recoveryData",
    "resetPassword",
    "requestRecoveryVerification",
    "verifyRecovery",
    "getRegistrationStatus",
    "signup",
    "getPublicShareInfo",
    "accessPublicShare",
    "verifyShareEmailAndAccess",
    "requestShareEmailVerification",
    "getTeamInvitation",
    "declineTeamInvitation",
];

pub(super) fn operations_mut(openapi: &mut OpenApi) -> impl Iterator<Item = &mut Operation> {
    openapi.paths.paths.values_mut().flat_map(|path_item| {
        [
            &mut path_item.get,
            &mut path_item.put,
            &mut path_item.post,
            &mut path_item.delete,
            &mut path_item.options,
            &mut path_item.head,
            &mut path_item.patch,
            &mut path_item.trace,
        ]
        .into_iter()
        .flatten()
    })
}

pub(super) fn apply_security_contract(openapi: &mut OpenApi) {
    openapi
        .components
        .get_or_insert_default()
        .add_security_scheme(
            BEARER_AUTH_SCHEME,
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("opaque session token")
                    .description(Some(
                        "Device-session bearer token. Client metadata headers are not credentials."
                            .to_string(),
                    ))
                    .build(),
            ),
        );

    for operation in operations_mut(openapi) {
        let is_public = operation
            .operation_id
            .as_deref()
            .is_some_and(|id| PUBLIC_OPERATIONS.contains(&id));
        operation.security = Some(vec![if is_public {
            SecurityRequirement::default()
        } else {
            SecurityRequirement::new(BEARER_AUTH_SCHEME, std::iter::empty::<String>())
        }]);
    }
}
