"""Offline checks for the hosted half of release signing (requires PyYAML)."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import yaml

import release


WORKFLOW = yaml.load((release.ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8"),
                     Loader=yaml.BaseLoader)
JOBS = WORKFLOW["jobs"]


def step(job, step_id):
    return next(s for s in JOBS[job]["steps"] if s.get("id") == step_id)


class WorkflowTests(unittest.TestCase):
    def test_scope(self):
        self.assertEqual(WORKFLOW["permissions"], {"contents": "read"})
        self.assertEqual(set(WORKFLOW["on"]), {"push", "workflow_dispatch"})
        self.assertEqual(WORKFLOW["on"]["push"], {"tags": ["v*"]})
        self.assertEqual([k for k, v in JOBS.items() if "permissions" in v], ["draft"])
        draft = JOBS["draft"]
        self.assertEqual(draft["permissions"]["contents"], "write")
        self.assertEqual(set(draft["needs"]), {"windows", "macos"})
        gate = step("windows", "payload")["if"].strip()
        self.assertEqual(draft["if"].strip(), gate)
        self.assertEqual(set(map(str.strip, gate.split("&&"))), {
            "github.event_name == 'push'", "github.ref_type == 'tag'",
            "startsWith(github.ref, 'refs/tags/v')", "github.event.created", "!github.event.deleted",
            "github.repository == 'jimmyeao/Trippin'", "github.repository_id == '1389148283'",
            "github.actor_id == '5197831'", "github.actor == 'jimmyeao'",
            "github.triggering_actor == 'jimmyeao'",
        })
        for job in ("windows", "macos"):
            for s in JOBS[job]["steps"]:
                self.assertNotIn("action-gh-release", s.get("uses", ""))
                self.assertNotIn("gh release", s.get("run", ""))
                if job == "windows" and ("ISCC" in s.get("run", "") or "dist/" in s.get("with", {}).get("path", "")):
                    self.assertEqual(s["if"], "github.event_name == 'workflow_dispatch'")

    def test_input_layout(self):
        payload = step("windows", "payload")["with"]
        self.assertEqual(payload["name"], "certum-trippin-inputs")
        self.assertEqual(payload["if-no-files-found"], "error")
        self.assertEqual(set(payload["path"].splitlines()), {
            "installer/trippin.iss", "logo.ico", "README.md", "shaders/", "dancers/",
            "agent/target/release/trippin-agent.exe", "target/release/trippin.exe",
            "target/release/msvcp140.dll", "target/release/vcruntime140.dll",
            "target/release/vcruntime140_1.dll",
        })
        self.assertEqual(JOBS["windows"]["outputs"]["payload_id"], "${{ steps.payload.outputs.artifact-id }}")
        self.assertEqual(JOBS["draft"]["steps"][-1]["env"]["ARTIFACT_ID"], "${{ needs.windows.outputs.payload_id }}")

    def test_release_checks_only_the_two_lyrics_models(self):
        downloads = release.pinned_downloads()
        self.assertEqual(len(downloads), 2)
        self.assertEqual({url.rsplit("/", 1)[-1] for url, _ in downloads},
                         {"htdemucs_vocals.onnx", "ggml-large-v3-turbo-q8_0.bin"})
        for _, digest in downloads:
            self.assertRegex(digest, "^[0-9a-f]{64}$")


class DraftTests(unittest.TestCase):
    """Execute the reviewed Python draft step with a fake CLI and throwaway files."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(tmp.name)
        Path("mac").mkdir()
        for name in ("Trippin-macOS-1.2.3.pkg", "Trippin-macOS-1.2.3.zip", "TrippinAgent-macOS-1.2.3.zip"):
            Path("mac", name).write_bytes(b"fixture")
        self.notes = "Keep **these** notes.\n"
        self.assets = []
        self.draft = None
        self.existing = ""
        self.corrupt = False

    def cli(self, cmd, *, input, text):
        self.assertEqual(cmd[0], "gh")
        self.assertNotIn("--clobber", cmd)
        if cmd[1:3] == ["api", "--paginate"]:
            return self.existing
        if cmd[1:3] == ["release", "upload"]:
            self.assertTrue(self.draft["draft"])
            for name in cmd[4:7]:
                data = b"bad" if self.corrupt else Path(name).read_bytes()
                self.assets.append(dict(name=Path(name).name, state="uploaded",
                                        digest="sha256:" + hashlib.sha256(data).hexdigest()))
            return ""
        endpoint = cmd[2]
        if endpoint.endswith("/generate-notes"):
            return json.dumps({"body": self.notes})
        if endpoint.endswith("/releases"):
            self.assertIsNone(self.draft)
            self.draft = dict(json.loads(input), author={"login": "github-actions[bot]"},
                              id=123, prerelease=False, assets=self.assets)
        else:
            self.assertTrue(endpoint.endswith("/releases/123"))
        return json.dumps(self.draft)

    def simulate(self):
        env = dict(GITHUB_REPOSITORY="jimmyeao/Trippin", GITHUB_REF_NAME="v1.2.3",
                   GITHUB_RUN_ID="42", GITHUB_RUN_ATTEMPT="3", ARTIFACT_ID="456")
        with patch.dict(os.environ, env, clear=True), patch.object(subprocess, "check_output", self.cli):
            exec(JOBS["draft"]["steps"][-1]["run"], {})

    def test_notes_and_draft(self):
        self.simulate()
        self.assertEqual(self.draft["body"], self.notes + "\n\n<!-- certum-v2:42:3:456 -->")
        release.check_draft(self.draft, "1.2.3", 42, 3)
        for key, value in (("body", self.notes), ("draft", False), ("assets", self.assets * 2)):
            with self.assertRaises(SystemExit):
                release.check_draft({**self.draft, key: value}, "1.2.3", 42, 3)

    def test_no_duplicate_release(self):
        self.existing = "v1.2.3\n"
        with self.assertRaises(SystemExit):
            self.simulate()
        self.assertIsNone(self.draft)

    def test_marker_in_notes(self):
        self.notes += "<!-- certum-v2:4:5:6 -->"
        with self.assertRaises(SystemExit):
            self.simulate()
        self.assertIsNone(self.draft)

    def test_missing_companion(self):
        Path("mac/Trippin-macOS-1.2.3.pkg").unlink()
        with self.assertRaises(SystemExit):
            self.simulate()
        self.assertIsNone(self.draft)

    def test_digest_mismatch(self):
        self.corrupt = True
        with self.assertRaisesRegex(SystemExit, "mismatch"):
            self.simulate()
        self.assertTrue(self.draft["draft"])


if __name__ == "__main__":
    unittest.main()
