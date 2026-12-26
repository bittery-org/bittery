# Issue tracker: repository Markdown

Planning is version-controlled Markdown under `planning/`, not GitHub Issues. The repository is
public, so keep secrets and unpublished vulnerability detail out of it.

- `planning/<effort>/map.md`: goal, decisions and order of work.
- `planning/<effort>/issues/<NN>-<slug>.md`: one ticket with `Status:` and `Blocked by:`.
- `Status:` is `needs-info` (a decision is missing), `ready-for-agent`, `ready-for-human`, `claimed`,
  `resolved` or `wontfix`.

## Working with tickets

- A ticket names the goal, the work and how to tell that it is done, in about 40 lines. Test logs,
  progress notes and history belong in commits.
- Start a ticket once it is `ready-for-agent` and its blockers are resolved. Get the smallest
  end-to-end path passing before widening it.
- Put a decision that outlives its ticket in the map, or in an ADR if it is hard to reverse.
- When a ticket is resolved, delete it and remove it from the map. Git keeps it.
