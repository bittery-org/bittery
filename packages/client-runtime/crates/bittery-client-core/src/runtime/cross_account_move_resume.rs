//! Read-only preparation and explicit, stateless destination reauthorization.
use super::*;
use crate::protocol::CrossAccountMoveResumeGuard;
use crate::replica::AuthorityAttachmentRecord;

impl Runtime {
    pub(in crate::runtime) async fn request_cross_account_move_resume(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
        accepted: impl FnOnce(),
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let (account_id, operation_id, target_account_id, expected_revision, confirmation) =
            match request {
                RuntimeRequest::PrepareCrossAccountMoveResume {
                    account_id,
                    operation_id,
                    target_account_id,
                    expected_binding_revision,
                } => (
                    account_id,
                    operation_id,
                    target_account_id,
                    expected_binding_revision,
                    None,
                ),
                RuntimeRequest::ResumeCrossAccountMove { guard } => (
                    guard.account_id.clone(),
                    guard.operation_id.clone(),
                    guard.target_account_id.clone(),
                    guard.binding_revision,
                    Some(guard),
                ),
                _ => return Err(move_error("Expected cross-Account Move Resume intent")),
            };
        if account_id == target_account_id || cancellation.is_cancelled() {
            return Err(move_error("Move Resume requires two current Accounts"));
        }
        let captured = self.require_snapshot(&account_id)?;
        let captured_record = captured
            .cross_account_moves
            .iter()
            .find(|record| record.operation_id == operation_id)
            .ok_or_else(|| move_error("The source Move is unavailable"))?;
        let attachment_access = tokio::select! {
            biased;
            () = cancellation.cancelled() => return Err(RuntimeError::new(RuntimeErrorCode::Cancelled, "Move Resume cancelled")),
            result = attachments::AttachmentAccess::acquire(self, &captured, captured_record) => result?,
        };
        let mut accounts = [account_id.clone(), target_account_id.clone()];
        accounts.sort();
        let first = self.account_execution_lock(&accounts[0])?;
        let second = self.account_execution_lock(&accounts[1])?;
        let (_first, _second) = tokio::select! {
            biased;
            () = cancellation.cancelled() => return Err(RuntimeError::new(RuntimeErrorCode::Cancelled, "Move Resume cancelled")),
            () = attachments::lease_lost(attachment_access.as_ref()) => return Err(RuntimeError::new(RuntimeErrorCode::RetryableTransport, "Attachment Account lease was lost")),
            guards = async { (first.lock().await, second.lock().await) } => guards,
        };
        let source = self.require_snapshot(&account_id)?;
        let target = self.require_snapshot(&target_account_id)?;
        let record = source
            .cross_account_moves
            .iter()
            .find(|record| record.operation_id == operation_id)
            .ok_or_else(|| move_error("The source Move is unavailable"))?;
        if source.incarnation != captured.incarnation
            || record.attachments != captured_record.attachments
        {
            return Err(move_error("Move changed before Attachment validation"));
        }
        if record.destination_binding.binding_revision != expected_revision
            || record.destination_binding.status != CrossAccountMoveBindingStatus::Retired
            || matches!(
                record.stage,
                CrossAccountMoveStage::Completed | CrossAccountMoveStage::Rejected
            )
        {
            return Err(move_error(
                "Move Resume requires the exact retired destination binding",
            ));
        }
        let guard = CrossAccountMoveResumeGuard {
            account_id: account_id.clone(),
            source_incarnation: source.incarnation.clone(),
            source_lock_epoch: source.lock_epoch,
            target_account_id: target_account_id.clone(),
            target_incarnation: target.incarnation.clone(),
            target_lock_epoch: target.lock_epoch,
            operation_id: operation_id.clone(),
            binding_revision: expected_revision,
            source_replica_revision: source.revision,
            owner_incarnation: self.native_authority.owner_incarnation().into(),
        };
        if confirmation
            .as_ref()
            .is_some_and(|confirmation| confirmation != &guard)
        {
            return Err(move_error("Move Resume confirmation is stale"));
        }
        let attempt = Attempt {
            runtime: self,
            purpose: AttemptPurpose::DestinationReauthorization,
            source: &source,
            target: &target,
            record,
            cancellation: cancellation.clone(),
            attachment_access: attachment_access.as_ref(),
        };
        attempt.check().map_err(resume_failure)?;
        let _source_guard = self.foreground_attachments.register_target(
            &source.account_id,
            &source.incarnation,
            ForegroundAttachmentTarget::Item {
                vault_id: record.source.vault_id.clone(),
                item_id: record.source.id.clone(),
            },
            cancellation.clone(),
        )?;
        let _target_guard = self.foreground_attachments.register_target(
            &target.account_id,
            &target.incarnation,
            ForegroundAttachmentTarget::Item {
                vault_id: record.target.vault_id.clone(),
                item_id: record.target.id.clone(),
            },
            cancellation.clone(),
        )?;
        let verified_attachments = tokio::select! {
            biased;
            () = cancellation.cancelled() => return Err(RuntimeError::new(RuntimeErrorCode::Cancelled, "Move Resume authority was retired")),
            () = attachments::lease_lost(attachment_access.as_ref()) => { cancellation.cancel(); return Err(RuntimeError::new(RuntimeErrorCode::RetryableTransport, "Attachment Account lease was lost")); },
            result = attempt.verify_resume(confirmation.is_some()) => result.map_err(resume_failure)?,
        };
        attempt.check().map_err(resume_failure)?;
        if confirmation.is_none() {
            return Ok(RuntimeResponse::CrossAccountMoveResumePrepared { guard });
        }
        let mutation = PlanMutation::ReauthorizeCrossAccountMoveDestination {
            operation_id: operation_id.clone(),
            expected_binding_revision: expected_revision,
            destination_account_id: target_account_id,
            destination_incarnation: target.incarnation.clone(),
            verified_attachments,
        };
        let result = self
            .replica
            .execute_exact_while_current(
                GuardedCommitPlan::new(
                    account_id,
                    source.incarnation.clone(),
                    source.revision,
                    source.lock_epoch,
                    vec![mutation],
                ),
                || attempt.check().map_err(resume_failure),
            )
            .await?;
        let PlanResult::Applied { replica_revision } = result else {
            return Err(move_error(
                "Move Resume authority changed before acceptance",
            ));
        };
        attempt
            .check_after_commit(Some(replica_revision))
            .map_err(resume_failure)?;
        accepted();
        self.device_revision.fetch_add(1, Ordering::SeqCst);
        self.wake_dispatch();
        self.publish_all_unless_closed();
        if cancellation.is_cancelled() {
            return Err(RuntimeError::new(
                RuntimeErrorCode::Cancelled,
                "Move Resume cancelled after acceptance",
            ));
        }
        attempt
            .check_after_commit(Some(replica_revision))
            .map_err(resume_failure)?;
        Ok(RuntimeResponse::Accepted {
            operation_id,
            item_id: record.source.id.clone(),
            replica_revision,
        })
    }
}

impl Attempt<'_> {
    /// A lookup is only a candidate hint. Explicit Resume may prove an already-decided child
    /// using its exact request; it never executes an undecided child or advances a workflow stage.
    async fn verify_resume(
        &self,
        prove_hints: bool,
    ) -> Result<Vec<AuthorityAttachmentRecord>, MoveFailure> {
        self.verify_artifacts().await?;
        let mut source = self
            .endpoint(self.source, &self.record.source_identity)
            .await?;
        let mut target = self
            .endpoint(self.target, &self.record.destination_identity)
            .await?;
        let target_item = self
            .current(self.target, &self.record.target.id, &mut target)
            .await?;
        let source_item = self
            .current(self.source, &self.record.source.id, &mut source)
            .await?;
        let children: Vec<_> = self
            .record
            .children
            .iter()
            .filter_map(CrossAccountMoveChild::item)
            .collect();
        let mut evidence = Vec::with_capacity(children.len());
        for child in &children {
            let outcome = match &child.result {
                Some(result) => Some(result.clone()),
                None => match child.endpoint {
                    CrossAccountMoveEndpoint::Source => {
                        self.lookup(self.source, child, &mut source).await?
                    }
                    CrossAccountMoveEndpoint::Destination => {
                        self.lookup(self.target, child, &mut target).await?
                    }
                },
            };
            if outcome.as_ref().is_some_and(|outcome| !applied(outcome)) {
                return Err(MoveFailure::Blocked(
                    CrossAccountMoveBlockedReason::MissingProof,
                ));
            }
            evidence.push(outcome);
        }
        let mut verified = self.verify_resume_authority(
            target_item.as_ref(),
            source_item.as_ref(),
            &children,
            &evidence,
        )?;
        if prove_hints {
            for (child, outcome) in children.iter().zip(&evidence) {
                // Never use a GET hint as proof, and never send an undecided request here.
                if let (None, Some(hint)) = (&child.result, outcome) {
                    match child.endpoint {
                        CrossAccountMoveEndpoint::Source => {
                            self.send(self.source, child, Some(hint), &mut source)
                                .await?;
                        }
                        CrossAccountMoveEndpoint::Destination => {
                            self.send(self.target, child, Some(hint), &mut target)
                                .await?;
                        }
                    }
                }
            }
            let target_item = self
                .current(self.target, &self.record.target.id, &mut target)
                .await?;
            let source_item = self
                .current(self.source, &self.record.source.id, &mut source)
                .await?;
            verified = self.verify_resume_authority(
                target_item.as_ref(),
                source_item.as_ref(),
                &children,
                &evidence,
            )?;
        }
        self.check()?;
        Ok(verified)
    }

    fn verify_resume_authority(
        &self,
        target: Option<&AuthorityItemRecord>,
        source: Option<&AuthorityItemRecord>,
        children: &[&CrossAccountMoveItemOperation],
        evidence: &[Option<ObservedOutcome>],
    ) -> Result<Vec<AuthorityAttachmentRecord>, MoveFailure> {
        let decided = |step: CrossAccountMoveStep| {
            children
                .iter()
                .zip(evidence)
                .any(|(child, outcome)| child.step == step && outcome.as_ref().is_some_and(applied))
        };
        let created = decided(CrossAccountMoveStep::TargetCreate);
        let trashed = decided(CrossAccountMoveStep::SourceTrash);
        let deleted = decided(CrossAccountMoveStep::SourceDelete);
        let target_matches = match target {
            Some(item) => created && same_item_metadata(item, &self.record.target, false),
            None => !created && self.record.stage == CrossAccountMoveStage::TargetCreate,
        };
        if !target_matches {
            return Err(MoveFailure::Blocked(if target.is_some() && !created {
                CrossAccountMoveBlockedReason::MissingProof
            } else {
                CrossAccountMoveBlockedReason::TargetChanged
            }));
        }
        let additions = match target {
            Some(item) => self.verify_target_attachments(Some(item), false)?,
            None => Vec::new(),
        };
        let source_matches = match source {
            Some(item) => !deleted && same_item(item, &self.record.source, trashed),
            None => deleted,
        };
        if !source_matches {
            return Err(MoveFailure::Blocked(if source.is_none() && !deleted {
                CrossAccountMoveBlockedReason::MissingProof
            } else {
                CrossAccountMoveBlockedReason::SourceChanged
            }));
        }
        Ok(additions)
    }
}

fn resume_failure(failure: MoveFailure) -> RuntimeError {
    match failure {
        MoveFailure::Waiting(_) | MoveFailure::Retry => {
            move_error("Move Resume requires available current Server authority")
        }
        MoveFailure::Parked => move_error("Move Resume requires both current unlocked Accounts"),
        MoveFailure::Blocked(CrossAccountMoveBlockedReason::DestinationRetired) => {
            move_error("Move Resume requires the original Server and User")
        }
        MoveFailure::Blocked(CrossAccountMoveBlockedReason::SourceChanged) => {
            move_error("The source Item changed before Move Resume")
        }
        MoveFailure::Blocked(CrossAccountMoveBlockedReason::TargetChanged) => {
            move_error("The original target Item changed before Move Resume")
        }
        MoveFailure::Blocked(CrossAccountMoveBlockedReason::MissingProof) => {
            move_error("Move Resume has incomplete retained evidence")
        }
        MoveFailure::Blocked(CrossAccountMoveBlockedReason::MissingArtifact) => {
            move_error("Move Resume requires its original encrypted artifacts")
        }
    }
}
