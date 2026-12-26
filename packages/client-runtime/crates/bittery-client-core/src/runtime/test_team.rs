//! The Team of the test Server: who is in it, what waits for whom, and open Invitations.
use super::test_server::*;
use crate::{account_keys::open_owner_vault_key, test_fixtures::other_key_pair};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const TEAM: &str = "/api/v1/teams/team-1";

#[derive(Default)]
pub(super) struct Team {
    pub(super) people: Vec<Person>,
    /// The wishes of each open Invitation, by its address.
    pub(super) invitations: BTreeMap<String, Vec<Value>>,
    /// The wrapped key that somebody was given, by Vault and person.
    pub(super) given: BTreeMap<(String, String), String>,
    /// Nobody gets this Vault.
    pub(super) refuses: Option<String>,
    /// So many times two requests get in each other's way.
    pub(super) conflicts: usize,
    /// Whose Accounts are locked.
    pub(super) locked: Vec<String>,
    /// The new wrapped keys of a Vault that is getting another one, by person.
    staged: BTreeMap<String, BTreeMap<String, String>>,
}

pub(super) struct Person {
    pub(super) id: String,
    pub(super) public_key: String,
    role: String,
    pub(super) waits_for: Vec<Value>,
}

impl TestServer {
    /// Somebody who is in the Team, with a key pair of their own.
    pub(super) fn add_person(&self, user_id: &str) {
        self.state().team.people.push(Person {
            id: user_id.into(),
            public_key: other_key_pair().public_key.clone(),
            role: "member".into(),
            waits_for: Vec::new(),
        });
    }

    /// Somebody is in the Vault, and no Device has heard of it.
    pub(super) fn slip_in(&self, vault_id: &str, user_id: &str) {
        let mut state = self.state();
        state.vault_mut(vault_id).others.push(ServerMember {
            id: user_id.into(),
            name: user_id.to_uppercase(),
            role: "member",
        });
    }

    pub(super) fn set_public_key(&self, user_id: &str, public_key: &str) {
        let mut state = self.state();
        let person = state.team.people.iter_mut().find(|it| it.id == user_id);
        person.unwrap().public_key = public_key.into();
    }

    /// Somebody accepts the Invitation for `<user_id>@example.com`.
    pub(super) fn join(&self, user_id: &str) {
        self.add_person(user_id);
        let mut state = self.state();
        let wishes = state.team.invitations.remove(&address(user_id));
        state.team.people.last_mut().unwrap().waits_for = wishes.unwrap();
    }
}

fn address(user_id: &str) -> String {
    format!("{user_id}@example.com")
}

fn page(items: Vec<Value>) -> Value {
    json!({ "items": items, "hasMore": false, "nextCursor": null })
}

fn done() -> Value {
    completed(200, &json!({ "success": true }))
}

impl ServerState {
    fn named(&self, wishes: &[Value]) -> Vec<Value> {
        let named = wishes.iter().filter_map(|wish| {
            let vault = self.vaults.iter().find(|it| wish["vaultId"] == it.id)?;
            // Whoever controls a Server may call a Vault what they like.
            Some(json!({ "vaultId": vault.id, "name": "Newsletter", "role": wish["role"] }))
        });
        named.collect()
    }

    pub(super) fn team_request(&mut self, request: &Received) -> Option<Value> {
        if let Some(path) = request.path.strip_suffix("/image") {
            let vault_id = path.strip_prefix("/api/v1/vaults/")?;
            if !self.vaults.iter().any(|vault| vault.id == vault_id) {
                return Some(problem(404, "NOT_FOUND"));
            }
            self.event("vault_updated", "vault", vault_id, Some(vault_id));
            return Some(done());
        }
        let body = request.json();
        let method = request.method.as_str();
        if let Some(path) = request.path.strip_prefix(TEAM) {
            let steps: Vec<&str> = path.split('/').skip(1).collect();
            return Some(match (method, &steps[..]) {
                ("GET", []) => completed(
                    200,
                    &json!({
                        "id": "team-1", "name": "Team", "teamType": "organization", "ownerId": USER,
                        "waitingVaultCount": 0, "ownerName": "User One", "userRole": "owner", "memberCount": "2",
                        "createdAt": CREATED_AT, "updatedAt": CREATED_AT
                    }),
                ),
                ("GET", ["members"]) => {
                    let people = self.team.people.iter().map(|person| {
                        json!({
                            "userId": person.id, "name": person.id.to_uppercase(),
                            "email": address(&person.id), "role": person.role, "joinedAt": CREATED_AT,
                            "publicKey": person.public_key,
                            "waitingVaults": self.named(&person.waits_for),
                            "canBeLocked": true
                        })
                    });
                    completed(200, &page(people.collect()))
                }
                ("GET", ["invitations"]) => {
                    let open = self.team.invitations.iter().map(|(email, wishes)| {
                        json!({
                            "id": email.split('@').next(), "email": email, "role": "member",
                            "status": "pending", "invitedBy": "User One", "createdAt": CREATED_AT,
                            "expiresAt": "2099-01-01T00:00:00Z", "requestedVaults": self.named(wishes)
                        })
                    });
                    completed(200, &page(open.collect()))
                }
                ("POST", ["invitations"]) => {
                    let email = body["email"].as_str().unwrap().to_owned();
                    let id = email.split('@').next().unwrap().to_owned();
                    let wishes = body["requestedVaults"].as_array().unwrap().clone();
                    self.team.invitations.insert(email, wishes);
                    completed(
                        200,
                        &json!({ "invitationId": id, "link": "link-of-the-invitation" }),
                    )
                }
                ("PUT", ["invitations", id, "vaults"]) => {
                    let wishes = body["vaults"].as_array().unwrap().clone();
                    self.team.invitations.insert(address(id), wishes);
                    done()
                }
                ("PATCH", ["members", user_id]) => {
                    let mut people = self.team.people.iter_mut();
                    let person = people.find(|it| it.id == *user_id).unwrap();
                    person.role = body["role"].as_str().unwrap().to_owned();
                    done()
                }
                ("GET", ["locked-accounts"]) => {
                    let locked = self.team.locked.iter().map(|user_id| {
                        json!({
                            "userId": user_id, "name": user_id.to_uppercase(),
                            "email": address(user_id), "lockedBy": "User One", "lockedAt": CREATED_AT
                        })
                    });
                    completed(200, &page(locked.collect()))
                }
                ("DELETE", ["locked-accounts", user_id]) => {
                    self.team.locked.retain(|locked| locked != user_id);
                    done()
                }
                ("DELETE", ["members", user_id]) => {
                    if request.query == "lockAccount=true" {
                        self.team.locked.push(user_id.to_string());
                    }
                    self.team.people.retain(|person| person.id != *user_id);
                    let is_in = |vault: &&ServerVault| {
                        vault.others.iter().any(|other| other.id == *user_id)
                    };
                    let shared = self.vaults.iter().filter(is_in);
                    let shared: Vec<_> = shared.map(|vault| vault.id.clone()).collect();
                    for vault_id in &shared {
                        self.end_access(vault_id, user_id);
                    }
                    completed(200, &json!({ "sharedVaultIds": shared }))
                }
                _ => return None,
            });
        }
        let path = request.path.strip_prefix("/api/v1/")?;
        let steps: Vec<&str> = path.split('/').collect();
        Some(match (method, &steps[..]) {
            ("GET", ["teams", "current"]) => completed(
                200,
                &json!({
                    "id": "team-1", "name": "Team", "teamType": "organization", "ownerId": USER,
                    "role": "owner", "memberCount": "2", "createdAt": CREATED_AT
                }),
            ),
            ("POST", ["vaults", vault_id, "type-conversions"]) => {
                self.vault_mut(vault_id).shared = body["targetType"] == "team";
                self.event("vault_updated", "vault", vault_id, Some(vault_id));
                done()
            }
            ("PUT", ["vaults", vault_id, "members", user_id]) => {
                let (vault_id, user_id) = (vault_id.to_string(), user_id.to_string());
                if self.team.refuses.as_ref() == Some(&vault_id) {
                    return Some(problem(403, "FORBIDDEN"));
                }
                if self.team.conflicts > 0 {
                    self.team.conflicts -= 1;
                    return Some(problem(409, "CONFLICT"));
                }
                let given = (vault_id.clone(), user_id.clone());
                let vault = self.vault_mut(&vault_id);
                assert!(vault.shared, "nobody else gets a personal Vault");
                if body["vaultKeyVersion"] != vault.key_version {
                    return Some(problem(409, "VAULT_KEY_SUPERSEDED"));
                }
                if vault.others.iter().any(|other| other.id == user_id) {
                    return Some(problem(409, "ALREADY_VAULT_MEMBER"));
                }
                vault.others.push(ServerMember {
                    id: user_id.clone(),
                    name: user_id.to_uppercase(),
                    role: "member",
                });
                let key = body["encryptedVaultKey"].as_str().unwrap().to_owned();
                self.team.given.insert(given, key);
                self.waits_no_longer(&vault_id, &user_id);
                self.event(
                    "vault_member_added",
                    "vault_member",
                    &user_id,
                    Some(&vault_id),
                );
                done()
            }
            ("POST", ["vaults", vault_id, "key-rotation-plans"]) => {
                self.team
                    .staged
                    .insert(vault_id.to_string(), BTreeMap::new());
                let vault = self.vault_mut(vault_id);
                completed(
                    200,
                    &json!({
                        "id": vault_id, "expectedKeyVersion": vault.key_version,
                        "encryptedVaultKey": vault.wrapped_key
                    }),
                )
            }
            ("GET", ["vault-key-rotation-plans", vault_id, "preparation", kind]) => {
                let mut records = Vec::new();
                if *kind == "member" {
                    let others = self.vault_mut(vault_id).others.clone();
                    let ids = others.iter().map(|other| other.id.as_str());
                    let mut ids: Vec<&str> = ids.chain([USER]).collect();
                    ids.sort_unstable();
                    for id in ids {
                        let person = self.team.people.iter().find(|person| person.id == id);
                        let key = person.map(|person| person.public_key.as_str());
                        let payload = json!({ "userId": id, "publicKey": key.unwrap_or("own") });
                        records.push(json!({
                            "id": id, "expectedVersion": 1, "payload": payload.to_string()
                        }));
                    }
                }
                completed(200, &json!({ "records": records, "nextCursor": null }))
            }
            ("PUT", ["vault-key-rotation-plans", vault_id, "staged", "member"]) => {
                let staged = self.team.staged.get_mut(*vault_id).unwrap();
                for output in body["outputs"].as_array().unwrap() {
                    let payload: Value =
                        serde_json::from_str(output["payload"].as_str().unwrap()).unwrap();
                    let key = payload["encryptedVaultKey"].as_str().unwrap().to_owned();
                    staged.insert(output["id"].as_str().unwrap().to_owned(), key);
                }
                completed(204, &Value::Null)
            }
            ("POST", ["vault-key-rotation-plans", vault_id, "finalize"]) => {
                let mut staged = self.team.staged.remove(*vault_id).unwrap();
                let own = staged.remove(USER).unwrap();
                let muk = &Credentials::first().master_unlock_key;
                let (key, _) = open_owner_vault_key(&own, vault_id, USER, muk).unwrap();
                self.hand_out_key(vault_id, key.as_slice().try_into().unwrap());
                let vault = self.vault_mut(vault_id);
                vault.wrapped_key = own;
                let version = vault.key_version;
                for (user_id, key) in staged {
                    self.team.given.insert((vault_id.to_string(), user_id), key);
                }
                completed(200, &json!({ "vaultId": vault_id, "keyVersion": version }))
            }
            ("DELETE", ["vaults", vault_id, "former-members", user_id]) => {
                let vault = self.vault_mut(vault_id);
                vault.former.retain(|person| person["userId"] != *user_id);
                self.event("vault_updated", "vault", vault_id, Some(vault_id));
                done()
            }
            ("DELETE", ["vaults", vault_id, "waiting-members", user_id]) => {
                self.waits_no_longer(vault_id, user_id);
                done()
            }
            _ => return None,
        })
    }

    fn waits_no_longer(&mut self, vault_id: &str, user_id: &str) {
        for person in self.team.people.iter_mut().filter(|it| it.id == user_id) {
            person.waits_for.retain(|wish| wish["vaultId"] != vault_id);
        }
    }
}
