use serde::{Deserialize, Serialize};

/// One signed-in Session of this User, as the Server lists it. Never carries a credential.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceSession {
    pub id: String,
    pub device_name: Option<String>,
    pub platform: String,
    pub browser_name: Option<String>,
    pub browser_version: Option<String>,
    pub os_name: Option<String>,
    pub os_version: Option<String>,
    pub ip_address: Option<String>,
    pub last_active_at: String,
    pub created_at: String,
    /// This Device's own Session: the Server's mark, or the Session Core holds for the Account.
    pub is_current_session: bool,
}
