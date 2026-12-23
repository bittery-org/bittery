# 133 — Small faults on the Web and the marketing site

Status: ready-for-agent
Blocked by: none

- A revealed password stays revealed when the person opens the next login. The state belongs to the entry.
- The clipboard is often not cleared after 30 seconds: browsers refuse it while another tab has the focus, which is
  the usual case after copying. Clear it when the person comes back, and never claim that it is empty if it is not.
- The buttons for showing and copying a value have no name for screen readers.
- The public share page is in English only, apart from its errors.
- An Invitation link to a self-hosted Server over plain HTTP on another host cannot be read, because the
  page has no place to confirm the insecure connection.
- The download page of the marketing site renders another platform on the server than in the browser.
- `manage-devices.mdx`, `terms.tsx` and `roadmap.tsx` still speak of a mobile app that is gone.
- `docs/openapi-breaking-changes.md` lacks the routes and fields that this branch removes.

## Done when

Each point is fixed, the first three with a browser test.
