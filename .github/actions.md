# Updating GitHub Actions

Use full release tags in workflow steps so Dependabot can propose patch and
minor updates. Review the upstream release and the changes from the previous
commit, including any actions called by composite actions. Check that the
[lockfile](workflows/actions.lock) changes in the same PR as the workflow.

## Regenerate and verify

Install the [GitHub CLI extension](https://github.com/github/gh-actions-lock)
once with `gh extension install github/gh-actions-lock`. From the repository
root, after adding, renaming or removing a workflow or changing a `uses:`
reference, run

```sh
gh actions-lock
git diff -- .github/workflows
gh actions-lock --verify
```

Commit the generated file alongside the workflows. Include workflows that
only call other workflows, even if their entries are empty. The GitHub CI
job runs the same verification on PRs and pushes to `main`. For a quick
offline coverage check, run `gh actions-lock --verify-local`.

If a tag moves, compare the locked commit with the new commit in the original
repository. Check the maintainer's explanation, the release, and the diff
of the action manifest and executable code. Prefer a new, reviewed release
if the move is unexplained. For an intentional move, run
`gh actions-lock --relock`, review every changed pin and verify again.
Never automate acceptance of moved tags or edit pins by hand.

## Local actions

The four [local composites](actions/) use only `run:` steps. Keep their
`./` paths so the toolchain, Cargo metadata and packaging scripts come from
the same checkout, including when building a release tag. The CLI warns
that it cannot follow these paths. Before adding a nested `uses:`, review
`gh actions-lock --migrate-local-actions` and test the affected runners.
The `$/` form loads the action from the workflow commit and is rejected by
Actionlint 1.7.12. Keep reusable workflow calls under `./.github/workflows/`.

## Repository policy

Track rollout in [#333](https://github.com/mrkjdy/sudoku_machine/issues/333).
After all workflows pass on `main`, check whether GitHub offers
[Require lockfile](https://docs.github.com/en/actions/how-tos/administer/enforce-workflow-lockfiles)
for this repository. If available, enable it for every workflow and confirm
it blocks a new, unlisted workflow on a test branch. CI verification alone
cannot prevent an unlisted workflow from starting.
