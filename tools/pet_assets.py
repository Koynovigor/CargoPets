"""Проверка каталога анимаций и PNG-наборов персонажей CargoPets."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import struct
import sys
import tempfile
import zlib


ROOT = Path(__file__).resolve().parents[1]
CATALOG = "assets/animation-catalog.json"
SCHEMA = "cargopets.animation_catalog.v1"
ASSET_ROOT = "assets/characters/<character_id>/"
LEGACY_CHARACTER = "giraffe"
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
MAX_DURATION_MS = (1 << 64) - 1
# Ограничивает распаковку кадра четырьмя МиБ RGBA плюс байты фильтров строк.
MAX_FRAME_PIXELS = 1 << 20
WINDOWS_SRGB_PROFILE_SIZE = 3144
WINDOWS_SRGB_PROFILE_SHA256 = "2b3aa1645779a9e634744faf9b01e9102b0c9b88fd6deced7934df86b949af7e"


class CheckError(Exception):
    def __init__(self, code, path, message):
        super().__init__(message)
        self.diagnostic = {"code": code, "path": path, "message": message}


def catalog_error(code, pointer, message):
    raise CheckError(code, f"{CATALOG}#{pointer}", message)


def field_path(pointer, field):
    token = str(field).replace("~", "~0").replace("/", "~1")
    return f"{pointer}/{token}"


def unique_fields(pairs):
    fields = {}
    for key, value in pairs:
        if key in fields:
            raise ValueError(f"Повторяющийся ключ JSON {key!r}.")
        fields[key] = value
    return fields


def reject_nonfinite_constant(token):
    raise ValueError(f"{token} недопустимо в JSON.")


def load_catalog(root):
    try:
        text = (root / CATALOG).read_text(encoding="utf-8")
        return json.loads(text, object_pairs_hook=unique_fields, parse_constant=reject_nonfinite_constant)
    except (OSError, ValueError, RecursionError) as error:
        raise CheckError("invalid_catalog", CATALOG, str(error)) from error


def require_type(value, expected_type, pointer):
    if type(value) is not expected_type:
        catalog_error("invalid_field", pointer, f"Ожидается тип {expected_type.__name__}.")
    return value


def require_id(value, pointer):
    if not isinstance(value, str) or not re.fullmatch(r"[a-z][a-z0-9_]*", value):
        catalog_error("invalid_id", pointer, "Ожидается идентификатор из a–z, 0–9 и _.")


def valid_character_id(value):
    return isinstance(value, str) and re.fullmatch(r"[a-z][a-z0-9_-]*", value)


def require_choice(value, choices, pointer):
    if value not in choices:
        catalog_error("invalid_field", pointer, f"Допустимые значения: {', '.join(choices)}.")


def require_unique(value, seen, pointer):
    if value in seen:
        catalog_error("duplicate_reference", pointer, f"Повторяющееся значение {value!r}.")
    seen.add(value)


def require_point(value, canvas, pointer):
    if not isinstance(value, list) or len(value) != 2 or any(type(n) is not int for n in value):
        catalog_error("invalid_point", pointer, "Ожидаются две целые координаты.")
    if any(not 0 <= position < extent for position, extent in zip(value, canvas)):
        catalog_error("point_outside_canvas", pointer, f"Точка {value} вне холста {canvas}.")


def require_png_path(value, prefix, pointer):
    path_pattern = rf"{prefix}(?:[a-z][a-z0-9_-]*/)*[a-z][a-z0-9_-]*\.png"
    if not isinstance(value, str) or not re.fullmatch(path_pattern, value):
        catalog_error("invalid_path", pointer, "Ожидается относительный путь к PNG.")


def require_canvas_size(canvas, pointer):
    if canvas[0] * canvas[1] > MAX_FRAME_PIXELS:
        catalog_error("invalid_size", pointer, f"Холст PNG превышает {MAX_FRAME_PIXELS} пикселей.")


def validate_assets(assets, body_canvas, body_origin):
    output_paths = set()
    legacy_paths = set()
    for key, asset in assets.items():
        pointer = field_path("/assets", key)
        for component in key.split("/"):
            require_id(component, pointer)
        require_type(asset, dict, pointer)
        output = asset.get("output")
        require_png_path(output, r"(?:body|prop)/", f"{pointer}/output")
        require_unique(output, output_paths, f"{pointer}/output")
        if "giraffe_source" in asset:
            source = asset["giraffe_source"]
            require_png_path(source, r"assets/cat/", f"{pointer}/giraffe_source")
            require_unique(source, legacy_paths, f"{pointer}/giraffe_source")
        canvas = [asset.get("width_px"), asset.get("height_px")]
        for dimension, field in zip(canvas, ("width_px", "height_px")):
            if type(dimension) is not int or not 0 < dimension < 1 << 31:
                catalog_error("invalid_size", f"{pointer}/{field}", "Недопустимый размер PNG.")
        require_canvas_size(canvas, pointer)
        anchor = asset.get("anchor_px")
        require_point(anchor, canvas, f"{pointer}/anchor_px")
        if output.startswith("body/") and (canvas != body_canvas or anchor != body_origin):
            catalog_error("invalid_body_registration", pointer, "Размер и опора тела заданы в format.")
        require_choice(asset.get("alpha_profile"), ("solid_core", "translucent"), f"{pointer}/alpha_profile")


def list_clip_refs(refs, clips, pointer):
    names = set()
    for index, name in enumerate(require_type(refs, list, pointer)):
        ref_pointer = field_path(pointer, index)
        require_id(name, ref_pointer)
        if name not in clips:
            catalog_error("unknown_clip", ref_pointer, f"Клип {name!r} отсутствует в clips.")
        require_unique(name, names, ref_pointer)
    if not names:
        catalog_error("empty_clips", pointer, "Укажите хотя бы один клип.")
    return names


def activity_clip_refs(activities, clips):
    refs = {clip: set() for clip in clips}
    numbers, activity_ids = set(), set()
    for index, activity in enumerate(activities):
        pointer = field_path("/activities", index)
        require_type(activity, dict, pointer)
        number = activity.get("number")
        if type(number) is not int or number < 1:
            catalog_error("invalid_activity", f"{pointer}/number", "Ожидается положительный номер активности.")
        require_unique(number, numbers, f"{pointer}/number")
        activity_id = activity.get("id")
        require_id(activity_id, f"{pointer}/id")
        require_unique(activity_id, activity_ids, f"{pointer}/id")
        for clip in list_clip_refs(activity.get("clips"), clips, f"{pointer}/clips"):
            refs[clip].add(number)
    return refs


def validate_frame(frame, pointer, assets, track, playback):
    require_type(frame, dict, pointer)
    require_id(frame.get("phase"), f"{pointer}/phase")
    asset_id = frame.get("asset")
    if not isinstance(asset_id, str) or asset_id not in assets:
        catalog_error("unknown_asset", f"{pointer}/asset", f"Ресурс {asset_id!r} отсутствует в assets.")
    asset = assets[asset_id]
    if not asset["output"].startswith(f"{track}/"):
        catalog_error("wrong_track", f"{pointer}/asset", f"Ресурс {asset_id!r} находится в другом слое.")

    duration = frame.get("duration_ms")
    timed = playback in ("once", "loop")
    if type(duration) is not int or (timed and not 0 < duration <= MAX_DURATION_MS) or (
        not timed and duration != 0
    ):
        catalog_error("invalid_duration", f"{pointer}/duration_ms", f"Недопустимая длительность для {playback}.")

    grounding_choices = ("grounded", "airborne", "carried") if track == "body" else ("overlay",)
    require_choice(frame.get("grounding"), grounding_choices, f"{pointer}/grounding")
    for field in ("pose", "review"):
        text = frame.get(field)
        if not isinstance(text, str) or not text.strip():
            catalog_error("missing_frame_description", f"{pointer}/{field}", "Ожидается описание фазы.")
    if "visual_event" in frame or playback == "event":
        require_id(frame.get("visual_event"), f"{pointer}/visual_event")
    if "render_lift_px" in frame:
        lift = frame["render_lift_px"]
        if track != "body" or type(lift) is not int or not 0 <= lift < 1 << 31:
            catalog_error("invalid_render_lift", f"{pointer}/render_lift_px", "Недопустимый сдвиг тела.")
    if "landmarks_px" in frame:
        landmarks = require_type(frame["landmarks_px"], dict, f"{pointer}/landmarks_px")
        for name, point in landmarks.items():
            point_pointer = field_path(f"{pointer}/landmarks_px", name)
            require_id(name, point_pointer)
            require_point(point, (asset["width_px"], asset["height_px"]), point_pointer)


def validate_clip(clip, pointer, assets, body_canvas, activities):
    require_type(clip, dict, pointer)
    track, playback = clip.get("track"), clip.get("playback")
    require_choice(track, ("body", "prop"), f"{pointer}/track")
    require_choice(playback, ("once", "loop", "hold", "event"), f"{pointer}/playback")
    require_choice(clip.get("facing"), ("front", "mirror_right"), f"{pointer}/facing")
    numbers = require_type(clip.get("activities"), list, f"{pointer}/activities")
    if any(type(number) is not int for number in numbers) or sorted(numbers) != sorted(activities):
        catalog_error("activity_mismatch", f"{pointer}/activities", "Номера не совпадают со ссылками из activities.")
    if "attachment_px" in clip:
        require_point(clip["attachment_px"], body_canvas, f"{pointer}/attachment_px")
    if "completion_event" in clip:
        require_id(clip["completion_event"], f"{pointer}/completion_event")
        if playback != "once":
            catalog_error("invalid_completion_event", f"{pointer}/completion_event", "Допустимо только для once.")

    frames = require_type(clip.get("frames"), list, f"{pointer}/frames")
    if not frames or (playback == "hold" and len(frames) != 1):
        catalog_error("invalid_frame_count", f"{pointer}/frames", f"Недопустимое число кадров для {playback}.")
    if playback == "event" and track != "prop":
        catalog_error("wrong_track", f"{pointer}/track", "Режим event предназначен для слоя реквизита.")
    phases, events = set(), set()
    total_ms = 0
    for index, frame in enumerate(frames):
        frame_pointer = field_path(f"{pointer}/frames", index)
        validate_frame(frame, frame_pointer, assets, track, playback)
        require_unique(frame["phase"], phases, f"{frame_pointer}/phase")
        if playback == "event":
            require_unique(frame["visual_event"], events, f"{frame_pointer}/visual_event")
        total_ms += frame["duration_ms"]
        if total_ms > MAX_DURATION_MS:
            catalog_error("invalid_duration", f"{frame_pointer}/duration_ms", "Переполнение длительности клипа.")


def validate_prop_events(clips):
    body_events = {}
    for clip in clips.values():
        if clip["track"] == "body":
            events = {frame["visual_event"] for frame in clip["frames"] if "visual_event" in frame}
            for activity in clip["activities"]:
                body_events.setdefault(activity, set()).update(events)

    for name, clip in clips.items():
        if clip["playback"] != "event":
            continue
        pointer = field_path("/clips", name)
        for index, frame in enumerate(clip["frames"]):
            event = frame["visual_event"]
            if event == "start":
                continue
            for activity in clip["activities"]:
                if event not in body_events.get(activity, ()):
                    catalog_error(
                        "unknown_prop_event",
                        f"{pointer}/frames/{index}/visual_event",
                        f"Клипы тела активности {activity} не выдают событие {event!r}.",
                    )


def validate_catalog(catalog):
    require_type(catalog, dict, "")
    require_choice(catalog.get("schema"), (SCHEMA,), "/schema")
    settings = require_type(catalog.get("format"), dict, "/format")
    canvas, origin = settings.get("body_canvas_px"), settings.get("body_origin_px")
    if not isinstance(canvas, list) or len(canvas) != 2 or any(
        type(extent) is not int or not 0 < extent < 1 << 31 for extent in canvas
    ):
        catalog_error("invalid_size", "/format/body_canvas_px", "Ожидаются два положительных размера PNG.")
    require_canvas_size(canvas, "/format/body_canvas_px")
    require_point(origin, canvas, "/format/body_origin_px")

    authoring = require_type(catalog.get("authoring"), dict, "/authoring")
    require_choice(authoring.get("asset_root_template"), (ASSET_ROOT,), "/authoring/asset_root_template")
    if not valid_character_id(authoring.get("default_character")):
        catalog_error("invalid_id", "/authoring/default_character", "Недопустимый идентификатор персонажа.")
    assets = require_type(catalog.get("assets"), dict, "/assets")
    validate_assets(assets, canvas, origin)
    mirror_path = "/authoring/source_mirrors"
    mirrors = require_type(authoring.get("source_mirrors", {}), dict, mirror_path)
    for character, names in mirrors.items():
        character_path = field_path(mirror_path, character)
        if not valid_character_id(character):
            catalog_error("invalid_id", character_path, "Недопустимый идентификатор персонажа.")
        seen = set()
        for index, name in enumerate(require_type(names, list, character_path)):
            pointer = field_path(character_path, index)
            if not isinstance(name, str) or name not in assets:
                catalog_error("unknown_asset", pointer, "Ожидается ресурс из assets.")
            if not assets[name]["output"].startswith("body/"):
                catalog_error("wrong_track", pointer, "Переориентация применяется только к кадрам тела.")
            require_unique(name, seen, pointer)
    clips = require_type(catalog.get("clips"), dict, "/clips")
    baseline = list_clip_refs(catalog.get("baseline_clips"), clips, "/baseline_clips")
    activities = require_type(catalog.get("activities"), list, "/activities")
    activity_refs = activity_clip_refs(activities, clips)
    used_assets, baseline_assets = set(), set()
    for name, clip in clips.items():
        pointer = field_path("/clips", name)
        require_id(name, pointer)
        validate_clip(clip, pointer, assets, canvas, activity_refs[name])
        clip_assets = {frame["asset"] for frame in clip["frames"]}
        used_assets.update(clip_assets)
        if name in baseline:
            if clip["track"] != "body":
                catalog_error("wrong_track", f"{pointer}/track", "Базовый клип должен находиться в слое тела.")
            baseline_assets.update(clip_assets)
        elif not activity_refs[name]:
            catalog_error("unused_clip", pointer, "Клип не связан с активностью.")
    validate_prop_events(clips)
    for name, asset in assets.items():
        pointer = field_path("/assets", name)
        if name not in used_assets:
            catalog_error("unused_asset", pointer, "Ресурс не используется ни в одном клипе.")
        if (name in baseline_assets) != ("giraffe_source" in asset):
            catalog_error("invalid_legacy_source", f"{pointer}/giraffe_source", "Путь задаётся для базовых кадров.")


def png_chunks(data, path):
    if not data.startswith(PNG_SIGNATURE):
        raise CheckError("invalid_png_header", path, "Отсутствует сигнатура PNG.")
    offset = len(PNG_SIGNATURE)
    while offset + 12 <= len(data):
        length, kind = struct.unpack_from("!I4s", data, offset)
        end = offset + length + 8
        if end + 4 > len(data):
            break
        content = data[offset + 8:end]
        checksum, = struct.unpack_from("!I", data, end)
        if checksum != zlib.crc32(kind + content):
            raise CheckError("invalid_png", path, f"Ошибка CRC блока {kind!r}.")
        yield kind, content
        offset = end + 4
        if kind == b"IEND" and not content and offset == len(data):
            return
        if kind == b"IEND":
            break
    raise CheckError("invalid_png", path, "Неполный PNG или данные после IEND.")


def inflate_exact(compressed, expected_size):
    stream = zlib.decompressobj()
    decoded = stream.decompress(compressed, expected_size + 1)
    if len(decoded) != expected_size or not stream.eof or stream.unused_data:
        raise ValueError("Неверная длина потока zlib.")
    return decoded


def verify_icc_profile(content, path):
    name, separator, profile = content.partition(b"\x00")
    if not separator or not 1 <= len(name) <= 79 or not profile.startswith(b"\x00"):
        raise CheckError("invalid_png_color", path, "Некорректный блок iCCP.")
    # Имя блока задаёт автор файла. Проверяется содержимое стандартного профиля Windows.
    message = "Профиль ICC не распознан. Экспортируйте кадр с преобразованием в sRGB и блоком sRGB."
    try:
        decoded = inflate_exact(profile[1:], WINDOWS_SRGB_PROFILE_SIZE)
    except (ValueError, zlib.error) as error:
        raise CheckError("unsupported_icc_profile", path, message) from error
    if hashlib.sha256(decoded).hexdigest() != WINDOWS_SRGB_PROFILE_SHA256:
        raise CheckError("unsupported_icc_profile", path, message)


def read_png_stream(data, path, asset):
    chunks = png_chunks(data, path)
    header_kind, header = next(chunks)
    expected = (asset["width_px"], asset["height_px"], 8, 6, 0, 0, 0)
    if header_kind != b"IHDR" or len(header) != 13 or struct.unpack("!IIBBBBB", header) != expected:
        size = f"{expected[0]}×{expected[1]}"
        raise CheckError("invalid_png_header", path, f"Ожидается статический PNG RGBA8 {size} без чересстрочности.")

    compressed = bytearray()
    seen = set()
    idat_finished = False
    for kind, content in chunks:
        if kind == b"IDAT":
            if idat_finished:
                raise CheckError("invalid_png", path, "Блоки IDAT должны следовать подряд.")
            compressed.extend(content)
        elif kind in (b"IHDR", b"acTL", b"fcTL", b"fdAT", b"tRNS"):
            raise CheckError("invalid_png", path, f"Блок {kind!r} недопустим для статического RGBA8.")
        elif kind in (b"sRGB", b"gAMA", b"cHRM", b"iCCP", b"cICP"):
            conflicting_icc = (kind == b"iCCP" and b"sRGB" in seen) or (
                kind == b"sRGB" and b"iCCP" in seen
            )
            if kind in seen or b"IDAT" in seen or b"PLTE" in seen or conflicting_icc:
                raise CheckError("invalid_png_color", path, f"Недопустимое расположение блока {kind!r}.")
            if kind == b"iCCP":
                verify_icc_profile(content, path)
            srgb_chromaticity = struct.pack("!8I", 31270, 32900, 64000, 33000, 30000, 60000, 15000, 6000)
            valid = (
                kind == b"iCCP"
                or (kind == b"sRGB" and content in (b"\x00", b"\x01", b"\x02", b"\x03"))
                or (kind == b"gAMA" and content == struct.pack("!I", 45455))
                or (kind == b"cHRM" and content == srgb_chromaticity)
                or (kind == b"cICP" and content == b"\x01\x0d\x00\x01")
            )
            if not valid:
                raise CheckError("invalid_png_color", path, f"Блок {kind!r} несовместим с sRGB.")
        elif kind == b"PLTE":
            if not content or len(content) > 768 or len(content) % 3 or kind in seen or b"IDAT" in seen:
                raise CheckError("invalid_png", path, "Некорректный блок PLTE.")
        elif kind != b"IEND" and (len(kind) != 4 or not kind.isalpha() or kind[:1].isupper()):
            raise CheckError("invalid_png", path, f"Неизвестный критический блок {kind!r}.")
        if kind != b"IDAT" and b"IDAT" in seen:
            idat_finished = True
        seen.add(kind)
    return compressed


def paeth(left, above, diagonal):
    prediction = left + above - diagonal
    left_error = abs(prediction - left)
    above_error = abs(prediction - above)
    diagonal_error = abs(prediction - diagonal)
    if left_error <= above_error and left_error <= diagonal_error:
        return left
    if above_error <= diagonal_error:
        return above
    return diagonal


def png_rows(compressed, path, width, height):
    row_size = width * 4
    expected_size = (row_size + 1) * height
    try:
        pixels = inflate_exact(compressed, expected_size)
    except (ValueError, zlib.error) as error:
        raise CheckError("invalid_png", path, f"Ошибка распаковки IDAT: {error}.") from error

    previous = bytearray(row_size)
    for offset in range(0, expected_size, row_size + 1):
        filter_kind = pixels[offset]
        row = bytearray(pixels[offset + 1:offset + 1 + row_size])
        if filter_kind > 4:
            raise CheckError("invalid_png", path, f"Неизвестный фильтр строки PNG {filter_kind}.")
        if filter_kind:
            for index in range(row_size):
                left = row[index - 4] if index >= 4 else 0
                above = previous[index]
                diagonal = previous[index - 4] if index >= 4 else 0
                if filter_kind == 1:
                    bias = left
                elif filter_kind == 2:
                    bias = above
                elif filter_kind == 3:
                    bias = (left + above) // 2
                else:
                    bias = paeth(left, above, diagonal)
                row[index] = (row[index] + bias) & 255
        yield row
        previous = row


def validate_png(data, path, asset, grounded, *, mirror_source=False):
    compressed = read_png_stream(data, path, asset)
    alpha_values = set()
    last_visible_row = -1
    for y, row in enumerate(png_rows(compressed, path, asset["width_px"], asset["height_px"])):
        for index in range(0, len(row), 4):
            red, green, blue, alpha = row[index:index + 4]
            if alpha:
                if mirror_source and not 0 <= 2 * asset["anchor_px"][0] - index // 4 < asset["width_px"]:
                    raise CheckError(
                        "clipped_source_mirror", path,
                        f"Отражение вокруг опоры обрезает видимый пиксель ({index // 4}, {y}).",
                    )
                last_visible_row = y
            elif red or green or blue:
                raise CheckError("invalid_alpha", path, f"Цвет под нулевой альфой в ({index // 4}, {y}).")
            alpha_values.add(alpha)

    if 0 not in alpha_values:
        raise CheckError("invalid_alpha", path, "Нет прозрачного поля.")
    if asset["alpha_profile"] == "solid_core":
        core = max(alpha_values)
        if core < 250 or not any(0 < alpha < core for alpha in alpha_values):
            raise CheckError("invalid_alpha", path, "Профиль solid_core требует ядро A≥250 и сглаживание.")
    elif not any(0 < alpha < 255 for alpha in alpha_values):
        raise CheckError("invalid_alpha", path, "Профиль translucent требует промежуточную альфу.")

    baseline = asset["anchor_px"][1]
    if grounded and not baseline - 2 <= last_visible_row <= baseline:
        raise CheckError(
            "invalid_grounding", path,
            f"Контакт ожидается в строках {max(0, baseline - 2)}–{baseline}, ниже должно быть пусто.",
        )


def selected_clips(catalog, names, *, include_baseline=False):
    if not names:
        return sorted(catalog["clips"])
    selected = set(names)
    if include_baseline:
        selected.update(catalog["baseline_clips"])
    for name in sorted(selected):
        if name not in catalog["clips"]:
            catalog_error("unknown_clip", field_path("/clips", name), f"Неизвестный клип {name!r}.")
    return sorted(selected)


def selected_assets(catalog, clip_names):
    clips = catalog["clips"]
    selected = {
        frame["asset"]
        for name in clip_names
        for frame in clips[name]["frames"]
    }
    grounded = {
        frame["asset"]
        for candidate in clips.values()
        for frame in candidate["frames"]
        if frame["grounding"] == "grounded"
    }
    return [(name, name in grounded) for name in sorted(selected)]


def asset_path(catalog, name, character):
    asset = catalog["assets"][name]
    authoring = catalog["authoring"]
    if character == LEGACY_CHARACTER and "giraffe_source" in asset:
        return asset["giraffe_source"]
    root = authoring["asset_root_template"].replace("<character_id>", character)
    return root + asset["output"]


def validate_character(character):
    if not valid_character_id(character):
        raise CheckError("invalid_character", "--character", f"Недопустимый идентификатор {character!r}.")


def frame_errors(root, catalog, character, selected):
    errors = []
    mirrored = set(catalog["authoring"].get("source_mirrors", {}).get(character, ()))
    for name, grounded in selected:
        path = asset_path(catalog, name, character)
        try:
            data = (root / path).read_bytes()
            validate_png(data, path, catalog["assets"][name], grounded, mirror_source=name in mirrored)
        except FileNotFoundError:
            errors.append({"code": "missing_png", "path": path, "message": f"Отсутствует ресурс {name!r}."})
        except OSError as error:
            errors.append({"code": "unreadable_png", "path": path, "message": str(error)})
        except CheckError as error:
            errors.append(error.diagnostic)
    return errors


def check_frames(root, catalog, character, *, clip=None, baseline=False):
    validate_character(character)
    if baseline and character != LEGACY_CHARACTER:
        raise CheckError("invalid_character", "--character", f"Для --baseline укажите {LEGACY_CHARACTER!r}.")
    names = catalog["baseline_clips"] if baseline else ([clip] if clip is not None else [])
    selected = selected_assets(catalog, selected_clips(catalog, names))
    errors = frame_errors(root, catalog, character, selected)
    return len(selected), errors


def pose_names(selected):
    variants = {}
    owners = {}
    for name, _ in selected:
        label = name.removeprefix("baseline/")
        variant = "".join(word.capitalize() for word in re.split(r"[/_]", label))
        pointer = field_path("/assets", name)
        if variant == "Self":
            catalog_error("invalid_pose_name", pointer, "Имя Self зарезервировано в Rust.")
        if variant in owners:
            catalog_error(
                "duplicate_pose_name", pointer, f"Имя Pose::{variant} уже используется ресурсом {owners[variant]!r}.",
            )
        variants[name] = variant
        owners[variant] = name
    return variants


RUST_HEADER = [
    "// Сгенерировано командой tools/pet_assets.py emit-rust.",
    "// Форматирование массивов сохраняет порядок и одну запись на элемент.",
    "",
]


def render_landmarks(catalog, character, clip_names, variants):
    mirrors = set(catalog["authoring"].get("source_mirrors", {}).get(character, ()))
    names = {}
    points = {}
    for clip_name in clip_names:
        for index, frame in enumerate(catalog["clips"][clip_name]["frames"]):
            name = frame["asset"]
            asset = catalog["assets"][name]
            anchor_x, anchor_y = asset["anchor_px"]
            width = asset["width_px"]
            for role, (x, y) in frame.get("landmarks_px", {}).items():
                pointer = f"/clips/{clip_name}/frames/{index}/landmarks_px/{role}"
                variant = "".join(word.capitalize() for word in role.split("_"))
                if variant == "Self" or names.setdefault(variant, role) != role:
                    catalog_error("invalid_landmark_name", pointer, f"Неоднозначное имя Rust {variant}.")
                if name in mirrors:
                    x = 2 * anchor_x - x
                    if not 0 <= x < width:
                        catalog_error("point_outside_canvas", pointer, "Отражение выводит точку за холст.")
                key = (variants[name], variant)
                point = (x, y, anchor_x, anchor_y, width)
                if points.setdefault(key, point) != point:
                    catalog_error("conflicting_landmark", pointer, "У одного PNG разные координаты точки.")

    if not points:
        return []

    lines = [
        "",
        "/// Именованная точка исходного изображения.",
        "#[derive(Clone, Copy)]",
        "pub(super) enum LandmarkName {",
    ]
    for variant, role in sorted(names.items()):
        lines += [f"    /// Точка `{role}`.", f"    {variant},"]
    lines += [
        "}",
        "",
        "#[rustfmt::skip]",
        "const LANDMARKS: &[(Pose, LandmarkName, Landmark)] = &[",
    ]
    for (pose, role), (x, y, anchor_x, anchor_y, width) in sorted(points.items()):
        lines.append(
            f"    (Pose::{pose}, LandmarkName::{role}, "
            f"Landmark::new(Point::new({x}, {y}), Point::new({anchor_x}, {anchor_y}), {width})),"
        )
    lines += [
        "];",
        "",
        "impl Pose {",
        "    /// Возвращает обязательную точку в холсте после нормализации PNG.",
        "    pub(super) const fn landmark(self, name: LandmarkName) -> Landmark {",
        "        let mut index = 0;",
        "        while index < LANDMARKS.len() {",
        "            let (pose, role, point) = LANDMARKS[index];",
        "            if pose as usize == self as usize && role as usize == name as usize {",
        "                return point;",
        "            }",
        "            index += 1;",
        "        }",
        '        panic!("Каталог не содержит обязательную точку кадра.");',
        "    }",
        "}",
    ]
    return lines


def render_model_rust(catalog, character, clip_names, variants):
    lines = RUST_HEADER + [
        "/// Кадры выбранного набора персонажа.",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub(crate) enum Pose {",
    ]
    for asset, variant in variants.items():
        lines += [f"    /// Кадр `{asset}`.", f"    {variant},"]
    lines += [
        "}",
        "",
        "impl Pose {",
        "    /// Индекс кадра в таблицах ресурсов и регистрации окна.",
        "    pub(crate) const fn asset_index(self) -> usize {",
        "        self as usize",
        "    }",
        "}",
    ]
    for name in clip_names:
        clip = catalog["clips"][name]
        if "attachment_px" in clip:
            x, y = clip["attachment_px"]
            lines += [
                "",
                f"/// Привязка клипа `{name}` в исходном холсте тела.",
                f"pub(super) const {name.upper()}_ATTACHMENT: Point = Point::new({x}, {y});",
            ]
        if clip["playback"] not in ("once", "loop"):
            continue
        lines += [
            "",
            f"/// Кадры клипа `{name}` в порядке воспроизведения.",
            "#[rustfmt::skip]",
            f"pub(super) const {name.upper()}: &[Cel] = &[",
        ]
        for frame in clip["frames"]:
            variant = variants[frame["asset"]]
            duration, lift = frame["duration_ms"], frame.get("render_lift_px", 0)
            lines.append(f"    cel(Pose::{variant}, {duration}, {lift}),")
        lines.append("];")
    lines += render_landmarks(catalog, character, clip_names, variants)
    return ("\n".join(lines) + "\n").encode("utf-8")


def render_windows_rust(catalog, character, variants):
    sources = ["#[rustfmt::skip]", "const ASSET_SOURCES: &[&[u8]] = &["]
    canvases = [
        "// Ширина, высота и координаты опоры в исходном PNG.",
        "#[rustfmt::skip]",
        "const ASSET_CANVASES: &[[i32; 4]] = &[",
    ]
    for name in variants:
        path = asset_path(catalog, name, character)
        sources.extend([
            "    include_bytes!(concat!(",
            '        env!("CARGO_MANIFEST_DIR"),',
            f'        "/{path}"',
            "    )),",
        ])
        asset = catalog["assets"][name]
        x, y = asset["anchor_px"]
        canvases.append(f"    [{asset['width_px']}, {asset['height_px']}, {x}, {y}],")
    mirrored = set(catalog["authoring"].get("source_mirrors", {}).get(character, ()))
    orientations = [
        "",
        "// Исходные кадры для разворота вокруг опоры перед показом.",
        "const MIRROR_SOURCE: &[Pose] = &[",
    ]
    orientations += [f"    Pose::{variant}," for name, variant in variants.items() if name in mirrored]
    orientations.append("];")
    if len(orientations) == 4:
        orientations[2:] = ["const MIRROR_SOURCE: &[Pose] = &[];"]
    lines = RUST_HEADER + sources + ["];", ""] + canvases + ["];"] + orientations
    return ("\n".join(lines) + "\n").encode("utf-8")


def read_output(path):
    try:
        return path.read_bytes()
    except FileNotFoundError:
        return None
    except OSError as error:
        raise CheckError("unreadable_rust_output", path.as_posix(), str(error)) from error


def replace_output(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    temp = None
    try:
        with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as stream:
            temp = Path(stream.name)
            stream.write(data)
        temp.replace(path)
    finally:
        if temp is not None:
            temp.unlink(missing_ok=True)


def write_outputs(outputs, *, check):
    outdated = []
    for path, data in outputs:
        current = read_output(path)
        if data != current:
            outdated.append((path, data, current))
    if check:
        return [
            {"code": "stale_rust_output", "path": path.as_posix(), "message": "Повторите emit-rust без --check."}
            for path, _, _ in outdated
        ]

    replaced = []
    try:
        for path, data, previous in outdated:
            replace_output(path, data)
            replaced.append((path, previous))
    except OSError as error:
        errors = [{"code": "unwritable_rust_output", "path": path.as_posix(), "message": str(error)}]
        for target, previous in reversed(replaced):
            try:
                if previous is None:
                    target.unlink(missing_ok=True)
                else:
                    replace_output(target, previous)
            except OSError as rollback_error:
                errors.append({
                    "code": "rust_output_restore_failed",
                    "path": target.as_posix(),
                    "message": str(rollback_error),
                })
        return errors
    return []


def emit_rust(root, catalog, character, *, clips, model, windows, check):
    validate_character(character)
    if model.resolve() == windows.resolve():
        raise CheckError("duplicate_rust_output", model.as_posix(), "Укажите два разных пути к таблицам Rust.")
    clip_names = selected_clips(catalog, clips, include_baseline=True)
    selected = selected_assets(catalog, clip_names)
    errors = frame_errors(root, catalog, character, selected)
    if errors:
        return len(selected), errors
    variants = pose_names(selected)
    outputs = [
        (model, render_model_rust(catalog, character, clip_names, variants)),
        (windows, render_windows_rust(catalog, character, variants)),
    ]
    return len(selected), write_outputs(outputs, check=check)


def write_json(data, stream):
    # Экранирование Unicode сохраняет JSON при перенаправлении в любой кодировке терминала.
    print(json.dumps(data, separators=(",", ":")), file=stream)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check-catalog", help="проверить метаданные каталога")
    frames = commands.add_parser("check-frames", help="проверить PNG персонажа")
    frames.add_argument("--character", required=True, help="идентификатор персонажа")
    scope = frames.add_mutually_exclusive_group()
    scope.add_argument("--clip", help="идентификатор одного клипа")
    scope.add_argument("--baseline", action="store_true", help="проверить только исходные кадры питомца")
    emit = commands.add_parser("emit-rust", help="проверить PNG и создать таблицы Rust")
    emit.add_argument("--character", required=True, help="идентификатор персонажа")
    emit.add_argument("--clip", action="append", help="добавить клип к базовым клипам")
    emit.add_argument("--model", required=True, type=Path, help="выходной файл для модели")
    emit.add_argument("--windows", required=True, type=Path, help="выходной файл адаптера Windows")
    emit.add_argument("--check", action="store_true", help="сравнить выходные файлы без записи")
    args = parser.parse_args(argv)
    try:
        catalog = load_catalog(ROOT)
        validate_catalog(catalog)
        if args.command == "check-catalog":
            write_json({
                "activities": len(catalog["activities"]),
                "clips": len(catalog["clips"]),
                "assets": len(catalog["assets"]),
            }, sys.stdout)
            return 0
        if args.command == "emit-rust":
            count, errors = emit_rust(
                ROOT, catalog, args.character,
                clips=args.clip, model=args.model, windows=args.windows, check=args.check,
            )
        else:
            count, errors = check_frames(ROOT, catalog, args.character, clip=args.clip, baseline=args.baseline)
        if errors:
            for error in errors:
                write_json(error, sys.stderr)
            return 1
        write_json({"character": args.character, "checked_assets": count}, sys.stdout)
    except CheckError as error:
        write_json(error.diagnostic, sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
