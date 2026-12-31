# GitHub Actions

## Dependency review

The [pre-submit workflow](workflows/presubmit.yaml) runs **Dependency review**
on every PR to `main`, including Dependabot updates. It blocks newly introduced
moderate, high and critical vulnerabilities across all dependency scopes,
including transitive crates in `Cargo.lock`. Unchanged dependencies with
existing advisories do not block the PR.

Open the failed check's **Vulnerabilities** log group or the workflow summary
for the package, version, severity and advisory link. For a transitive crate,
run `cargo tree --locked --workspace --target all -i name@version` with the
reported crate and version to find what pulls it in. Update the crate or its
parent to a patched version, or revert the change. Push the updated lockfile
to rerun the check.

Require **Dependency review** from GitHub Actions in the `main` branch ruleset
after the check first passes. Keep the job name stable and avoid path or
label filters so every PR can satisfy the rule.

## Updating actions

Use full release tags in workflow steps so Dependabot can propose patch and
minor updates. Review the upstream release and the changes from the previous
commit, including any actions called by composite actions. Check that the
[lockfile](workflows/actions.lock) changes in the same PR as the workflow.

### Version rules

The [version check](scripts/check_action_versions.py) reads workflow and
local composite YAML. For external steps, use a stable three-part release
tag like `v7.0.1` or `1.2.3`. The lockfile verifier uses its own release
prefix, as in `github/gh-actions-lock@verify/v0.5.1`. Branch names, partial
versions, prereleases and inline SHAs fail this check. The lockfile holds
the reviewed action SHAs.

Pin external reusable workflows at the job level to full 40-character
commit SHAs because `actions.lock` does not pin those calls. Local paths
need no version.

Run `python3 .github/scripts/check_action_versions.py` locally with PyYAML
installed. CI uses the Ubuntu runner's system Python.

### Regenerate and verify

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

### Local actions

The four [local composites](actions/) use only `run:` steps. Keep their
`./` paths so the toolchain, Cargo metadata and packaging scripts come from
the same checkout, including when building a release tag. The CLI warns
that it cannot follow these paths. Before adding a nested `uses:`, review
`gh actions-lock --migrate-local-actions` and test the affected runners.
The `$/` form loads the action from the workflow commit and is rejected by
Actionlint 1.7.12. Keep reusable workflow calls under `./.github/workflows/`.

### Repository policy

Track rollout in [#333](https://github.com/mrkjdy/sudoku_machine/issues/333).
Once all workflows pass on `main`, require the **Checks / GitHub** status
check in the branch ruleset and enable both repository protections where
available.

- Under **Settings → Actions → Policies**, apply
  [Require lockfile](https://docs.github.com/en/actions/how-tos/administer/enforce-workflow-lockfiles)
  to every workflow. Confirm it blocks an unlisted workflow on a test branch.
- Under **Settings → Actions → General**, enable **Require actions to be
  pinned to a full-length commit SHA**. GitHub accepts locked actions with
  readable release tags under this policy.

Record any unavailable controls in the issue. CI checks version syntax and
lockfile coverage before merge. Only the repository policies can block a
workflow before it starts.
