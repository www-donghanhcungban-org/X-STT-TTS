"""Pinned ONNX bundles. Only the provisioning command has network access."""

import hashlib
import os
import shutil
import tarfile
import tempfile
import urllib.request
from pathlib import Path

ROOT = "https://github.com/k2-fsa/sherpa-onnx/releases/download"
WHISPER = "sherpa-onnx-whisper-turbo"
ZIP = "sherpa-onnx-zipformer-vi-30M-int8-2026-02-09"
VAD = "silero_vad_v5.onnx"
VI = "vits-mimic3-vi_VN-vais1000_low"
EN = "kokoro-int8-multi-lang-v1_0"
TN = "vietnamese-tn"
ARTIFACTS = {
    ZIP: ("asr-models", "da8b637947091829d7ee9eda23da2a4ec7caa399233a3f4e34eb719fb2ea6b9b"),
    WHISPER: ("asr-models", "b11acbbcd660b44a8e0df33724feb5aaa709cf65668f2823d59f656312544f22"),
    VAD: ("asr-models", "6b99cbfd39246b6706f98ec13c7c50c6b299181f2474fa05cbc8046acc274396"),
    VI: ("tts-models", "8dcad0d5902bea5bd62994eac0275355ce2cc755232e6d1505bedaace49d2a1f"),
    EN: ("tts-models", "986f8279096a8feeba7debbb229c9d878cb52caed46ad53279b2a0557bf121d7"),
    TN: ("tts-models", "64c95ca7fe1f1f2800bc0c03aac0c70e268f53f314ea00bc9bf6e74cf8361737"),
}


def directory() -> Path:
    return Path(os.getenv("SPEECH_MODELS", "models"))


def install(root: Path, name: str) -> None:
    tag, digest = ARTIFACTS[name]
    target = root / name
    if target.exists():
        print(f"Already installed: {name}")
        return
    asset = name if name == VAD else f"{name}.tar.bz2"
    url = f"{ROOT}/{tag}/{asset}"
    print(f"Installing {asset}", flush=True)
    root.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        bundle = Path(tmp) / asset
        if cache := os.getenv("SPEECH_BUNDLES"):
            bundle = Path(cache) / asset
        else:
            with urllib.request.urlopen(url, timeout=90) as response, bundle.open("wb") as out:
                shutil.copyfileobj(response, out)
        with bundle.open("rb") as source:
            if hashlib.file_digest(source, "sha256").hexdigest() != digest:
                raise ValueError(f"SHA-256 mismatch for {asset}")
        if name != VAD:
            with tarfile.open(bundle, "r|bz2") as archive:
                for member in archive:
                    if (
                        not (member.isdir() or member.isfile())
                        or not member.name.startswith(name + "/")
                        and member.name != name
                    ):
                        raise ValueError(f"Unexpected path in {asset}")
                    archive.extract(member, tmp, filter="data")
        elif bundle.parent != Path(tmp):
            shutil.copyfile(bundle, Path(tmp) / name)
        (Path(tmp) / name).rename(target)


def vietnamese_only() -> bool:
    """Keep the provisioned bundles and the running service in sync."""
    profile = os.getenv("SPEECH_PROFILE", "bilingual")
    if profile not in {"bilingual", "vi-cpu"}:
        raise ValueError("SPEECH_PROFILE must be bilingual or vi-cpu")
    enabled = os.getenv("SPEECH_ZIPFORMER", "0")
    if enabled not in {"0", "1"}:
        raise ValueError("SPEECH_ZIPFORMER must be 0 or 1")
    if profile == "vi-cpu":
        if enabled != "1":
            raise ValueError("vi-cpu requires SPEECH_ZIPFORMER=1")
        if os.getenv("SPEECH_CT2_DIR") or os.getenv("SPEECH_DEVICE", "cpu") != "cpu":
            raise ValueError("vi-cpu is incompatible with CT2 or GPU")
        return True
    return False


def main() -> None:
    vi_only = vietnamese_only()
    for name in ARTIFACTS:
        if vi_only and name in {WHISPER, EN}:
            continue
        if name == ZIP and os.getenv("SPEECH_ZIPFORMER") != "1":
            continue
        if name == WHISPER and os.getenv("SPEECH_CT2_DIR"):
            continue
        install(directory(), name)


if __name__ == "__main__":
    main()
