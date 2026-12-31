"""Check the version syntax of external Actions references before merging."""

import re
from pathlib import Path

import yaml

RELEASE = re.compile(r"v?(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}")
COMMIT = re.compile(r"[0-9a-fA-F]{40}")


def check_steps(steps, location):
    for index, step in enumerate(steps, 1):
        if "uses" not in step:
            continue
        uses = step["uses"]
        if uses.startswith(("./", "$/")):
            continue

        action, _, ref = uses.partition("@")
        # The verifier publishes its action separately from the CLI.
        if action.lower() == "github/gh-actions-lock":
            ref = ref.removeprefix("verify/")
        if action.startswith("docker://"):
            yield f"{location}, step {index}: expected a versioned GitHub action, got {uses!r}"
        elif not RELEASE.fullmatch(ref):
            yield f"{location}, step {index}: expected a full release tag (e.g. v1.2.3), got {uses!r}"


def check_versions(root):
    for suffix in ("yml", "yaml"):
        for path in sorted((root / "workflows").glob(f"*.{suffix}")):
            workflow = yaml.safe_load(path.read_text(encoding="utf-8"))
            for name, job in workflow["jobs"].items():
                location = f"{path}, job {name}"
                if "uses" in job:
                    uses = job["uses"]
                    _, _, ref = uses.partition("@")
                    if not uses.startswith("./") and not COMMIT.fullmatch(ref):
                        yield f"{location}: expected a full commit SHA for reusable workflow {uses!r}"
                yield from check_steps(job.get("steps", []), location)

        for path in sorted((root / "actions").rglob(f"action.{suffix}")):
            action = yaml.safe_load(path.read_text(encoding="utf-8"))
            yield from check_steps(action["runs"].get("steps", []), path)


if __name__ == "__main__":
    errors = list(check_versions(Path(__file__).resolve().parents[1]))
    if errors:
        raise SystemExit("\n".join(errors))
