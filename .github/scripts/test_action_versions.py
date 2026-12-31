import tempfile
import unittest
from pathlib import Path

from check_action_versions import check_versions


class ActionVersionTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        (self.root / "workflows").mkdir()
        (self.root / "actions" / "setup").mkdir(parents=True)

    def test_valid_references(self):
        (self.root / "workflows/ci.yaml").write_text("""
jobs:
  build:
    steps:
      - uses: actions/checkout@v7.0.1
      - uses: example/tools/subdir@1.2.3
      - uses: "github/gh-actions-lock@verify/v0.5.1"
      - uses: ./.github/actions/setup
      - run: |
          echo 'uses: example/tool@main'
  local:
    uses: ./.github/workflows/build.yml
  external:
    uses: example/tools/.github/workflows/build.yml@0123456789abcdef0123456789abcdef01234567
""")
        self.assertEqual(list(check_versions(self.root)), [])

    def test_rejects_non_release_steps(self):
        for ref in ("v7", "v7.0", "main", "v7.0.1-rc.1", "a" * 40, "verify/v1.2.3"):
            with self.subTest(ref=ref):
                (self.root / "workflows/ci.yml").write_text(
                    f"jobs:\n  build:\n    steps:\n      - uses: 'example/tool@{ref}'"
                )
                errors = list(check_versions(self.root))
                self.assertEqual(len(errors), 1)
                self.assertIn(f"example/tool@{ref}", errors[0])

    def test_nested_action_and_external_workflow(self):
        (self.root / "actions/setup/action.yml").write_text("""
runs:
  using: composite
  steps:
    - uses: actions/checkout@v7
""")
        (self.root / "workflows/ci.yaml").write_text("""
jobs:
  external:
    uses: example/tools/.github/workflows/build.yml@v1.2.3
""")
        errors = list(check_versions(self.root))
        self.assertEqual(len(errors), 2)
        self.assertTrue(any("actions/checkout@v7" in error for error in errors))
        self.assertTrue(any("full commit SHA" in error for error in errors))
