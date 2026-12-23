# 123 — Try uploads against the hosted storage

Status: ready-for-human
Blocked by: none

The review findings on the Server are fixed. What is left needs credentials that only the maintainer has:
run the ignored test in `apps/server/src/integrations/storage_service_tests.rs` against the hosted storage. It
uploads an Attachment and a picture, and it checks that a wrong size is refused. Five other S3 services pass.

## Done when

The test passes against the hosted storage before the pull request is merged.
