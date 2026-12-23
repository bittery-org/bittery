# 123 — Fix the Server review findings

Status: ready-for-agent
Blocked by: none

The review of the pull request found problems around shared Vaults, Account deletion, Key rotation and
stored images. The repository is public, so the coordinator keeps the details outside it and passes
them on with the task.

The findings come from reading the code: reproduce each one with a failing test first and drop it if
it does not reproduce.

Also make uploads work with common S3 services. The presigned upload of this branch signs the file's
hash as the payload hash; Versity, Garage, RustFS and SeaweedFS refuse that, and the hosted storage is
untested. Sign `UNSIGNED-PAYLOAD` as `main` does and let the signed `x-amz-checksum-sha256` header protect
the content, if a test against at least three services confirms that a wrong file is refused.

## Done when

Every reproduced finding is fixed and covered by its test, before the pull request is merged.
