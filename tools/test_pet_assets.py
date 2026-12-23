import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).with_name("pet_assets.py")


def catalog_fixture():
    return {
        "schema": "cargopets.animation_catalog.v2",
        "format": {
            "body_canvas_px": [4, 5],
            "body_origin_px": [2, 3],
        },
        "baseline_clips": ["idle"],
        "activities": [{"number": 1, "id": "jump", "clips": ["jump"]}],
        "assets": {
            "baseline/idle": {
                "track": "body",
                "width_px": 4,
                "height_px": 5,
                "anchor_px": [2, 3],
            },
            "jump/air": {
                "track": "body",
                "width_px": 4,
                "height_px": 5,
                "anchor_px": [2, 3],
            },
        },
        "clips": {
            "idle": {
                "track": "body",
                "activities": [],
                "playback": "hold",
                "facing": "front",
                "frames": [{
                    "phase": "rest",
                    "asset": "baseline/idle",
                    "duration_ms": 0,
                    "grounding": "grounded",
                    "pose": "Поза покоя.",
                    "review": "Ноги стоят на опоре.",
                }],
            },
            "jump": {
                "track": "body",
                "activities": [1],
                "playback": "once",
                "facing": "mirror_right",
                "frames": [{
                    "phase": "air",
                    "asset": "jump/air",
                    "duration_ms": 120,
                    "grounding": "airborne",
                    "pose": "Летит вверх.",
                    "review": "Точка опоры сохраняется.",
                    "landmarks_px": {"nose": [0, 0]},
                }],
            },
        },
    }


def add_prop_event_clip(catalog):
    catalog["activities"][0]["clips"].append("prop")
    catalog["clips"]["jump"]["frames"][0]["visual_event"] = "settled"
    catalog["assets"]["prop/visible"] = {
        "track": "prop",
        "width_px": 4,
        "height_px": 5,
        "anchor_px": [1, 2],
    }
    catalog["clips"]["prop"] = {
        "track": "prop",
        "activities": [1],
        "playback": "event",
        "facing": "front",
        "attachment_px": [2, 1],
        "frames": [
            {
                "phase": phase,
                "asset": "prop/visible",
                "duration_ms": 0,
                "grounding": "overlay",
                "pose": "Показан реквизит.",
                "review": "Точка крепления сохраняется.",
                "visual_event": event,
            }
            for phase, event in (("visible", "start"), ("still", "settled"))
        ],
    }


class AssetCheckerTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.catalog = catalog_fixture()
        self.script = self.root / "tools" / SCRIPT.name
        self.script.parent.mkdir()
        if SCRIPT.is_file():
            shutil.copyfile(SCRIPT, self.script)

    def write(self, name, data):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)

    def run_check(self, *args, catalog_data=None):
        if catalog_data is None:
            catalog_data = json.dumps(self.catalog, ensure_ascii=False).encode("utf-8")
        self.write("assets/animation-catalog.json", catalog_data)
        return subprocess.run(
            [sys.executable, "-B", str(self.script), *args],
            cwd=self.root,
            capture_output=True,
            encoding="utf-8",
            check=False,
        )

    def run_emitter(self, *args):
        return self.run_check(
            "emit-rust",
            "--model", "generated/model.rs", "--windows", "generated/windows.rs",
            *args,
        )

    def generated_pair(self):
        return tuple((self.root / f"generated/{name}.rs").read_bytes() for name in ("model", "windows"))

    def assert_rejection(self, run, code, path):
        self.assertEqual(run.returncode, 1, run.stderr)
        self.assertEqual(run.stdout, "")
        self.assertNotIn("Traceback", run.stderr)
        issues = [json.loads(line) for line in run.stderr.splitlines()]
        self.assertEqual([(issue["code"], issue["path"]) for issue in issues], [(code, path)])

    def test_valid_catalog_with_shared_body_frame_is_accepted(self):
        self.catalog["clips"]["jump"]["frames"][0]["asset"] = "baseline/idle"
        self.catalog["clips"]["jump"]["frames"].append({
            "phase": "descent",
            "asset": "jump/air",
            "duration_ms": 90,
            "grounding": "airborne",
            "pose": "Опускается.",
            "review": "Переходит к посадке.",
        })
        run = self.run_check("check-catalog")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(json.loads(run.stdout)["clips"], 2)

    def test_missing_asset_reference_identifies_clip_frame(self):
        self.catalog["clips"]["jump"]["frames"][0]["asset"] = "jump/unknown"
        self.assert_rejection(
            self.run_check("check-catalog"), "unknown_asset",
            "assets/animation-catalog.json#/clips/jump/frames/0/asset",
        )

    def test_timed_frame_cannot_have_zero_duration(self):
        self.catalog["clips"]["jump"]["frames"][0]["duration_ms"] = 0
        self.assert_rejection(
            self.run_check("check-catalog"), "invalid_duration",
            "assets/animation-catalog.json#/clips/jump/frames/0/duration_ms",
        )

    def test_winter_registration_and_chime_period_have_checked_coordinates_and_time(self):
        self.catalog["winter"] = {
            "hat_px": [1, 1],
            "heart_px": [2, 0],
            "sleep_px": [3, 2],
            "snow_entry_ms": 800,
            "snow_leg_ms": 3100,
            "snow_catch_delay_ms": 52,
            "snow_return_ms": 900,
            "party_entry_ms": 3200,
            "chime_ms": 1050,
            "fireworks_ms": 6300,
        }
        run = self.run_emitter()
        self.assertEqual(run.returncode, 0, run.stderr)
        for field, invalid, code in (
            ("hat_px", [4, 2], "point_outside_canvas"),
            ("heart_px", [2, -1], "point_outside_canvas"),
            ("sleep_px", [0, 5], "point_outside_canvas"),
            ("chime_ms", 0, "invalid_duration"),
            ("snow_leg_ms", False, "invalid_duration"),
        ):
            with self.subTest(field=field):
                old = self.catalog["winter"][field]
                self.catalog["winter"][field] = invalid
                self.assert_rejection(
                    self.run_check("check-catalog"), code,
                    f"assets/animation-catalog.json#/winter/{field}",
                )
                self.catalog["winter"][field] = old
        self.catalog["winter"]["chime_ms"] = 1150
        self.assert_rejection(self.run_emitter("--check"), "stale_rust_output", "generated/model.rs")

    def test_anchor_on_outer_edge_is_outside_canvas(self):
        self.catalog["assets"]["jump/air"]["anchor_px"] = [4, 3]
        self.assert_rejection(
            self.run_check("check-catalog"), "point_outside_canvas",
            "assets/animation-catalog.json#/assets/jump~1air/anchor_px",
        )

    def test_landmark_is_measured_in_its_frame_canvas(self):
        self.catalog["clips"]["jump"]["frames"][0]["landmarks_px"]["nose"] = [0, -1]
        self.assert_rejection(
            self.run_check("check-catalog"), "point_outside_canvas",
            "assets/animation-catalog.json#/clips/jump/frames/0/landmarks_px/nose",
        )

    def test_orphan_body_asset_is_rejected(self):
        self.catalog["assets"]["jump/unused"] = {
            **self.catalog["assets"]["jump/air"],
        }
        self.assert_rejection(
            self.run_check("check-catalog"), "unused_asset",
            "assets/animation-catalog.json#/assets/jump~1unused",
        )

    def test_event_prop_selector_must_match_an_event_in_its_activity(self):
        add_prop_event_clip(self.catalog)
        self.catalog["clips"]["prop"]["frames"][1]["visual_event"] = "setlted"
        self.assert_rejection(
            self.run_check("check-catalog"), "unknown_prop_event",
            "assets/animation-catalog.json#/clips/prop/frames/1/visual_event",
        )

    def test_hold_clip_cannot_fire_a_completion_event(self):
        self.catalog["clips"]["idle"]["completion_event"] = "jump"
        self.assert_rejection(
            self.run_check("check-catalog"), "invalid_completion_event",
            "assets/animation-catalog.json#/clips/idle/completion_event",
        )

    def test_extreme_canvas_dimensions_are_rejected_in_catalog(self):
        add_prop_event_clip(self.catalog)
        asset = self.catalog["assets"]["prop/visible"]
        asset["width_px"] = asset["height_px"] = 2 ** 31 - 1
        self.assert_rejection(
            self.run_check("check-catalog"), "invalid_size",
            "assets/animation-catalog.json#/assets/prop~1visible",
        )

    def test_deep_json_reports_a_catalog_error(self):
        catalog_data = b"[" * 100_000 + b"0" + b"]" * 100_000
        self.assert_rejection(
            self.run_check("check-catalog", catalog_data=catalog_data),
            "invalid_catalog", "assets/animation-catalog.json",
        )

    def test_json_rejects_nonfinite_constants_in_optional_fields(self):
        for constant in (b"NaN", b"Infinity", b"-Infinity"):
            with self.subTest(constant=constant):
                catalog_data = b'{"optional":' + constant + b"," + json.dumps(self.catalog).encode()[1:]
                self.assert_rejection(
                    self.run_check("check-catalog", catalog_data=catalog_data),
                    "invalid_catalog", "assets/animation-catalog.json",
                )

    def test_emitter_is_stable_across_clip_and_object_order(self):
        add_prop_event_clip(self.catalog)
        landmarks = self.catalog["clips"]["jump"]["frames"][0]["landmarks_px"]
        landmarks["mouth"] = [3, 1]
        run = self.run_emitter("--clip", "jump", "--clip", "prop")
        self.assertEqual(run.returncode, 0, run.stderr)
        expected = self.generated_pair()
        for section in ("assets", "clips"):
            self.catalog[section] = dict(reversed(self.catalog[section].items()))
        self.catalog["clips"]["jump"]["frames"][0]["landmarks_px"] = dict(reversed(landmarks.items()))
        run = self.run_emitter("--clip", "prop", "--clip", "jump")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.generated_pair(), expected)

    def test_inconsistent_track_preserves_previous_tables(self):
        self.write("generated/model.rs", b"existing model")
        self.write("generated/windows.rs", b"existing windows")
        self.catalog["assets"]["jump/air"]["track"] = "prop"
        self.assert_rejection(self.run_emitter(), "wrong_track",
                              "assets/animation-catalog.json#/clips/jump/frames/0/asset")
        self.assertEqual(self.generated_pair(), (b"existing model", b"existing windows"))

    def test_emitter_check_reports_stale_output_without_rewriting(self):
        run = self.run_emitter()
        self.assertEqual(run.returncode, 0, run.stderr)
        _, windows = self.generated_pair()
        run = self.run_emitter("--check")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.write("generated/model.rs", b"outdated")
        self.assert_rejection(self.run_emitter("--check"), "stale_rust_output", "generated/model.rs")
        self.assertEqual(self.generated_pair(), (b"outdated", windows))

    def test_emitter_check_detects_stale_landmarks_and_attachments(self):
        add_prop_event_clip(self.catalog)
        for registration, key, moved in (
            (self.catalog["clips"]["jump"]["frames"][0]["landmarks_px"], "nose", [1, 0]),
            (self.catalog["clips"]["prop"], "attachment_px", [3, 1]),
        ):
            run = self.run_emitter()
            self.assertEqual(run.returncode, 0, run.stderr)
            before = self.generated_pair()
            registration[key] = moved
            self.assert_rejection(self.run_emitter("--check"), "stale_rust_output", "generated/model.rs")
            self.assertEqual(self.generated_pair(), before)

    def test_emitter_rejects_pose_name_collision(self):
        self.catalog["assets"]["jump_air"] = {
            **self.catalog["assets"]["jump/air"],
        }
        self.catalog["clips"]["jump"]["frames"].append({
            **self.catalog["clips"]["jump"]["frames"][0],
            "phase": "other",
            "asset": "jump_air",
        })
        self.assert_rejection(
            self.run_emitter(), "duplicate_pose_name",
            "assets/animation-catalog.json#/assets/jump_air",
        )


if __name__ == "__main__":
    unittest.main()
