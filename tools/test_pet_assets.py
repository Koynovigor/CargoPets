import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib


SCRIPT = Path(__file__).with_name("pet_assets.py")


def catalog_fixture():
    return {
        "schema": "cargopets.animation_catalog.v1",
        "format": {
            "body_canvas_px": [4, 5],
            "body_origin_px": [2, 3],
        },
        "authoring": {
            "asset_root_template": "assets/characters/<character_id>/",
            "default_character": "giraffe",
        },
        "baseline_clips": ["idle"],
        "activities": [{"number": 1, "id": "jump", "clips": ["jump"]}],
        "assets": {
            "baseline/idle": {
                "output": "body/baseline/idle.png",
                "width_px": 4,
                "height_px": 5,
                "anchor_px": [2, 3],
                "alpha_profile": "solid_core",
                "giraffe_source": "assets/cat/idle.png",
            },
            "jump/air": {
                "output": "body/jump/air.png",
                "width_px": 4,
                "height_px": 5,
                "anchor_px": [2, 3],
                "alpha_profile": "solid_core",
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
        "output": "prop/prop/visible.png",
        "width_px": 4,
        "height_px": 5,
        "anchor_px": [1, 2],
        "alpha_profile": "translucent",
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


def png_chunk(kind, data):
    return struct.pack("!I", len(data)) + kind + data + struct.pack(
        "!I", zlib.crc32(kind + data)
    )


def png_fixture(*, width=4, color_type=6, rgb_under_zero=False, contact_y=3, alphas=None,
                color_chunks=None):
    if alphas is None:
        alphas = [(0, 1, 150), (contact_y, 3, 255)]
    pixels = [bytearray(width * 4) for _ in range(5)]
    for y, x, alpha in alphas:
        if x < width:
            pixels[y][4 * x:4 * x + 4] = bytes([82, 41, 12, alpha])
    if rgb_under_zero:
        pixels[0][0] = 125

    scanlines = b"".join(b"\x00" + row for row in pixels)
    return png_from_scanlines(width, color_type, scanlines, color_chunks)


def png_from_scanlines(width, color_type, scanlines, color_chunks=None):
    if color_chunks is None:
        color_chunks = [png_chunk(b"sRGB", b"\x00")]
    return b"\x89PNG\r\n\x1a\n" + b"".join([
        png_chunk(b"IHDR", struct.pack("!IIBBBBB", width, 5, 8, color_type, 0, 0, 0)),
        *color_chunks,
        png_chunk(b"IDAT", zlib.compress(scanlines)),
        png_chunk(b"IEND", b""),
    ])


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

    def run_emitter(self, *args, character="giraffe"):
        return self.run_check(
            "emit-rust", "--character", character,
            "--model", "generated/model.rs", "--windows", "generated/windows.rs",
            *args,
        )

    def write_giraffe_fixtures(self):
        self.write("assets/cat/idle.png", png_fixture())
        self.write("assets/characters/giraffe/body/jump/air.png", png_fixture())
        if "prop/visible" in self.catalog["assets"]:
            self.write("assets/characters/giraffe/prop/prop/visible.png", png_fixture(alphas=[(0, 0, 150)]))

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
            "output": "body/jump/unused.png",
        }
        self.assert_rejection(
            self.run_check("check-catalog"), "unused_asset",
            "assets/animation-catalog.json#/assets/jump~1unused",
        )

    def test_valid_png_allows_transparent_anchor_at_ground_contact(self):
        self.write("assets/cat/idle.png", png_fixture())
        run = self.run_check("check-frames", "--character", "giraffe", "--baseline")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(json.loads(run.stdout)["checked_assets"], 1)

    def test_clip_checks_only_its_packaged_png(self):
        self.write("assets/characters/fox/body/jump/air.png", png_fixture(contact_y=1))
        run = self.run_check("check-frames", "--character", "fox", "--clip", "jump")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(json.loads(run.stdout)["checked_assets"], 1)

    def test_authored_left_facing_png_cannot_clip_when_reflected_about_its_anchor(self):
        self.catalog["authoring"]["source_mirrors"] = {"giraffe": ["jump/air"]}
        path = "assets/characters/giraffe/body/jump/air.png"
        self.write(path, png_fixture(alphas=[(1, 0, 255), (1, 1, 150)]))
        self.assert_rejection(
            self.run_check("check-frames", "--character", "giraffe", "--clip", "jump"),
            "clipped_source_mirror", path,
        )
        self.write(path, png_fixture(alphas=[(1, 1, 255), (2, 1, 150)]))
        run = self.run_check("check-frames", "--character", "giraffe", "--clip", "jump")
        self.assertEqual(run.returncode, 0, run.stderr)

    def test_event_prop_frames_can_share_a_translucent_png_without_solid_core(self):
        add_prop_event_clip(self.catalog)
        self.write("assets/characters/fox/prop/prop/visible.png", png_fixture(alphas=[(0, 0, 150)]))
        run = self.run_check("check-frames", "--character", "fox", "--clip", "prop")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(json.loads(run.stdout)["checked_assets"], 1)

    def test_event_prop_selector_must_match_an_event_in_its_activity(self):
        add_prop_event_clip(self.catalog)
        self.catalog["clips"]["prop"]["frames"][1]["visual_event"] = "setlted"
        self.assert_rejection(
            self.run_check("check-catalog"), "unknown_prop_event",
            "assets/animation-catalog.json#/clips/prop/frames/1/visual_event",
        )

    def test_translucent_profile_rejects_binary_alpha(self):
        add_prop_event_clip(self.catalog)
        self.write("assets/characters/fox/prop/prop/visible.png", png_fixture(alphas=[(0, 0, 255)]))
        self.assert_rejection(
            self.run_check("check-frames", "--character", "fox", "--clip", "prop"),
            "invalid_alpha", "assets/characters/fox/prop/prop/visible.png",
        )

    def test_hold_clip_cannot_fire_a_completion_event(self):
        self.catalog["clips"]["idle"]["completion_event"] = "jump"
        self.assert_rejection(
            self.run_check("check-catalog"), "invalid_completion_event",
            "assets/animation-catalog.json#/clips/idle/completion_event",
        )

    def test_baseline_requires_giraffe_when_catalog_defaults_to_another_character(self):
        self.catalog["authoring"]["default_character"] = "fox"
        self.write("assets/cat/idle.png", png_fixture())
        self.write("assets/characters/fox/body/baseline/idle.png", png_fixture())
        self.assert_rejection(
            self.run_check("check-frames", "--character", "fox", "--baseline"),
            "invalid_character", "--character",
        )

    def test_giraffe_keeps_legacy_sources_when_catalog_defaults_to_another_character(self):
        self.catalog["authoring"]["default_character"] = "fox"
        self.write("assets/cat/idle.png", png_fixture())
        run = self.run_check("check-frames", "--character", "giraffe", "--baseline")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(json.loads(run.stdout)["checked_assets"], 1)

    def test_explicit_character_pack_cannot_inherit_giraffe_source(self):
        self.catalog["authoring"]["default_character"] = "fox"
        self.write("assets/cat/idle.png", png_fixture())
        self.write("assets/characters/fox/body/jump/air.png", png_fixture())
        self.assert_rejection(
            self.run_check("check-frames", "--character", "fox"), "missing_png",
            "assets/characters/fox/body/baseline/idle.png",
        )

    def test_rejects_mismatched_png_headers(self):
        for header in ({"width": 3}, {"color_type": 2}):
            with self.subTest(header=header):
                self.write("assets/cat/idle.png", png_fixture(**header))
                self.assert_rejection(
                    self.run_check("check-frames", "--character", "giraffe", "--baseline"),
                    "invalid_png_header", "assets/cat/idle.png",
                )

    def test_rejects_rgb_under_zero_alpha(self):
        self.write("assets/cat/idle.png", png_fixture(rgb_under_zero=True))
        self.assert_rejection(
            self.run_check("check-frames", "--character", "giraffe", "--baseline"),
            "invalid_alpha", "assets/cat/idle.png",
        )

    def test_solid_profile_requires_core_and_antialiasing(self):
        for alpha in (120, 250, 255):
            with self.subTest(alpha=alpha):
                self.write("assets/cat/idle.png", png_fixture(alphas=[(3, 3, alpha)]))
                self.assert_rejection(
                    self.run_check("check-frames", "--character", "giraffe", "--baseline"),
                    "invalid_alpha", "assets/cat/idle.png",
                )

    def test_solid_profile_allows_edge_alpha_just_below_opaque_core(self):
        self.write("assets/cat/idle.png", png_fixture(alphas=[(0, 1, 254), (3, 3, 255)]))
        run = self.run_check("check-frames", "--character", "giraffe", "--baseline")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(json.loads(run.stdout)["checked_assets"], 1)

    def test_accepts_standard_windows_srgb_icc_profile(self):
        system_root = os.environ.get("SystemRoot")
        if not system_root:
            self.skipTest("Требуется предустановленный профиль sRGB в Windows.")
        profile_path = Path(system_root) / "System32/spool/drivers/color/sRGB Color Space Profile.icm"
        if not profile_path.is_file():
            self.skipTest("Предустановленный профиль sRGB отсутствует.")
        chunk = png_chunk(b"iCCP", b"Windows sRGB\x00\x00" + zlib.compress(profile_path.read_bytes()))
        self.write("assets/cat/idle.png", png_fixture(color_chunks=[chunk]))
        run = self.run_check("check-frames", "--character", "giraffe", "--baseline")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(json.loads(run.stdout)["checked_assets"], 1)

    def test_unknown_profile_cannot_claim_srgb_by_name(self):
        impostor = bytearray(3144)
        impostor[0:4] = struct.pack("!I", len(impostor))
        impostor[16:20] = b"RGB "
        impostor[36:40] = b"acsp"
        chunk = png_chunk(b"iCCP", b"Windows sRGB\x00\x00" + zlib.compress(impostor))
        self.write("assets/cat/idle.png", png_fixture(color_chunks=[chunk]))
        self.assert_rejection(
            self.run_check("check-frames", "--character", "giraffe", "--baseline"),
            "unsupported_icc_profile", "assets/cat/idle.png",
        )

    def test_extreme_png_dimensions_are_rejected_in_catalog(self):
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

    def test_grounded_body_requires_contact_and_no_pixels_below_baseline(self):
        cases = {
            "missing_contact": [(0, 1, 150), (0, 3, 255)],
            "pixel_below_contact": [(0, 1, 150), (3, 3, 255), (4, 3, 1)],
        }
        for case, alphas in cases.items():
            with self.subTest(case=case):
                self.write("assets/cat/idle.png", png_fixture(alphas=alphas))
                self.assert_rejection(
                    self.run_check("check-frames", "--character", "giraffe", "--baseline"),
                    "invalid_grounding", "assets/cat/idle.png",
                )

    def test_png_crc_failure_is_reported(self):
        png = bytearray(png_fixture())
        png[-1] ^= 0x01
        self.write("assets/cat/idle.png", png)
        self.assert_rejection(
            self.run_check("check-frames", "--character", "giraffe", "--baseline"),
            "invalid_png", "assets/cat/idle.png",
        )

    def test_incomplete_png_scanlines_are_reported(self):
        self.write("assets/cat/idle.png", png_from_scanlines(4, 6, b"\x00" * 84))
        self.assert_rejection(
            self.run_check("check-frames", "--character", "giraffe", "--baseline"),
            "invalid_png", "assets/cat/idle.png",
        )

    def test_decodes_all_png_scanline_filters(self):
        # Строки 2..4 восстанавливаются из предыдущей строки по Up, Average и Paeth.
        encoded_rows = [
            bytes.fromhex("00 00000000 00000000 00000000 00000000"),
            bytes.fromhex("01 00000000 52290c96 aed7f46a 52290c96"),
            bytes.fromhex("02 00000000 00000000 00000000 00000069"),
            bytes.fromhex("03 00000000 2915064b d7ecfab5 29150680"),
            bytes.fromhex("04 00000000 aed7f46a 00000000 aed7f401"),
        ]
        self.write("assets/cat/idle.png", png_from_scanlines(4, 6, b"".join(encoded_rows)))
        run = self.run_check("check-frames", "--character", "giraffe", "--baseline")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(json.loads(run.stdout)["checked_assets"], 1)

    def test_emitter_is_stable_across_clip_and_object_order(self):
        add_prop_event_clip(self.catalog)
        landmarks = self.catalog["clips"]["jump"]["frames"][0]["landmarks_px"]
        landmarks["mouth"] = [3, 1]
        self.write_giraffe_fixtures()
        run = self.run_emitter("--clip", "jump", "--clip", "prop")
        self.assertEqual(run.returncode, 0, run.stderr)
        expected = self.generated_pair()
        for section in ("assets", "clips"):
            self.catalog[section] = dict(reversed(self.catalog[section].items()))
        self.catalog["clips"]["jump"]["frames"][0]["landmarks_px"] = dict(reversed(landmarks.items()))
        run = self.run_emitter("--clip", "prop", "--clip", "jump")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.generated_pair(), expected)

        model, windows = [content.decode("utf-8") for content in expected]
        self.assertIn("pub(crate) enum Pose", model)
        self.assertIn("pub(crate) const fn asset_index(self) -> usize", model)
        self.assertLess(model.index("    Idle,"), model.index("    JumpAir,"))
        self.assertLess(model.index("    JumpAir,"), model.index("    PropVisible,"))
        self.assertIn("const ASSET_SOURCES: &[&[u8]]", windows)
        self.assertIn("const ASSET_CANVASES: &[[i32; 4]]", windows)
        self.assertLess(windows.index("/assets/cat/idle.png"), windows.index("/body/jump/air.png"))
        self.assertLess(windows.index("/body/jump/air.png"), windows.index("/prop/prop/visible.png"))
        self.assertIn("[4, 5, 1, 2]", windows)

    def test_emitter_preserves_outputs_when_selected_png_is_missing(self):
        self.write("assets/cat/idle.png", png_fixture())
        self.write("generated/model.rs", b"existing model")
        self.write("generated/windows.rs", b"existing windows")
        self.assert_rejection(
            self.run_emitter(), "missing_png",
            "assets/characters/giraffe/body/jump/air.png",
        )
        self.assertEqual(self.generated_pair(), (b"existing model", b"existing windows"))

    def test_emitter_check_reports_stale_output_without_rewriting(self):
        self.write_giraffe_fixtures()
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
        self.write_giraffe_fixtures()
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

    def test_emitter_normalizes_the_contact_for_a_mirrored_alternate_pack(self):
        self.write("assets/characters/fox/body/baseline/idle.png", png_fixture())
        self.write("assets/characters/fox/body/jump/air.png", png_fixture())
        nose = self.catalog["clips"]["jump"]["frames"][0]["landmarks_px"]
        nose["nose"] = [3, 1]
        run = self.run_emitter(character="fox")
        self.assertEqual(run.returncode, 0, run.stderr)
        right_model, right_windows = self.generated_pair()
        nose["nose"] = [1, 1]
        self.catalog["authoring"]["source_mirrors"] = {"fox": ["jump/air"]}
        run = self.run_emitter(character="fox")
        self.assertEqual(run.returncode, 0, run.stderr)
        left_model, left_windows = self.generated_pair()
        self.assertEqual(left_model, right_model)
        self.assertNotEqual(left_windows, right_windows)
        nose["nose"] = [2, 1]
        self.assert_rejection(
            self.run_emitter("--check", character="fox"), "stale_rust_output", "generated/model.rs",
        )

    def test_emitter_selected_clip_includes_baseline_and_excludes_unselected_assets(self):
        add_prop_event_clip(self.catalog)
        self.write("assets/cat/idle.png", png_fixture())
        self.write("assets/characters/giraffe/body/jump/air.png", png_fixture())
        self.catalog["clips"]["jump"]["frames"][0]["render_lift_px"] = 7
        run = self.run_emitter("--clip", "jump")
        self.assertEqual(run.returncode, 0, run.stderr)
        model, windows = [content.decode("utf-8") for content in self.generated_pair()]
        self.assertIn("    Idle,", model)
        self.assertIn("pub(super) const JUMP: &[Cel]", model)
        self.assertIn("cel(Pose::JumpAir, 120, 7)", model)
        self.assertNotIn("const IDLE:", model)
        self.assertNotIn("PropVisible", model)
        self.assertIn("/assets/cat/idle.png", windows)
        self.assertNotIn("/prop/prop/visible.png", windows)
        self.assert_rejection(self.run_emitter(), "missing_png", "assets/characters/giraffe/prop/prop/visible.png")

    def test_emitter_never_inherits_giraffe_png_for_default_alternate_character(self):
        self.catalog["authoring"]["default_character"] = "fox"
        self.write_giraffe_fixtures()
        self.write("assets/characters/fox/body/jump/air.png", png_fixture())
        self.assert_rejection(
            self.run_emitter("--clip", "jump", character="fox"), "missing_png",
            "assets/characters/fox/body/baseline/idle.png",
        )
        self.assertFalse((self.root / "generated").exists())

    def test_emitter_rejects_pose_name_collision(self):
        self.catalog["assets"]["jump_air"] = {
            **self.catalog["assets"]["jump/air"],
            "output": "body/jump/other.png",
        }
        self.catalog["clips"]["jump"]["frames"].append({
            **self.catalog["clips"]["jump"]["frames"][0],
            "phase": "other",
            "asset": "jump_air",
        })
        self.write_giraffe_fixtures()
        self.write("assets/characters/giraffe/body/jump/other.png", png_fixture())
        self.assert_rejection(
            self.run_emitter(), "duplicate_pose_name",
            "assets/animation-catalog.json#/assets/jump_air",
        )


if __name__ == "__main__":
    unittest.main()
