# 123 — Fix the Server review findings

Status: ready-for-agent
Blocked by: none

The review of the pull request found problems around shared Vaults, Account deletion, Key rotation and
stored images. The repository is public, so the coordinator keeps the details outside it and passes
them on with the task.

Everything except Key rotation is fixed; that part is step 2 of 124. The findings come from reading the
code: reproduce each one with a failing test first and drop it if it does not reproduce.

## Done when

Every reproduced finding is fixed and covered by its test, before the pull request is merged. Uploads to the
hosted storage pass the ignored test in `apps/server/src/integrations/storage_service_tests.rs`.
