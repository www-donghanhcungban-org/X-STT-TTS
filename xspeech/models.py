"""Pinned model bundles. Only the provisioning command has network access."""

import hashlib
import shutil
import tarfile
import tempfile
import urllib.request
from pathlib import Path

from .config import Settings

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
HUB = "https://huggingface.co"
# Same commit as scripts/build-tinyasr.sh, so weights and library stay a tested pair.
TINY = "https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models"
TINY_VI = "vi.tzf.gz"
TINY_EN = "en-es-it-pt.tzf.gz"
TINY_VAD = "silero_vad.onnx.gz"
TINY_LID = "tinylid.bin.gz"
DONGLAO = "student-f16.gguf"
FILES = {
    TINY_VI: (TINY, "3181dd5e2382c447fb09e204b90dd43f5cf93d44dab32ee20bb2b162cee139bb"),
    TINY_EN: (TINY, "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20"),
    TINY_VAD: (TINY, "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13"),
    TINY_LID: (TINY, "3c5a84e8ef21c8245f07a9fe1f3ea2c0bf1366b2a2db7ecc26668d491ecf8e79"),
    DONGLAO: (
        f"{HUB}/DongLao/DongLao-TTS-v1-f16-gguf/resolve/1c81f6bbb61989c5628219f395fa309d72d463e0",
        "c90f1b21cc49ce8622fcc01000d8c4740ab64ab3f16e8751aefe4be00fde8c40",
    ),
}


def fetch(url: str, target: Path, digest: str) -> None:
    with urllib.request.urlopen(url, timeout=90) as response, target.open("wb") as out:
        shutil.copyfileobj(response, out)
    verify(target, digest)


def verify(target: Path, digest: str) -> None:
    with target.open("rb") as source:
        if hashlib.file_digest(source, "sha256").hexdigest() != digest:
            raise ValueError(f"SHA-256 mismatch for {target.name}")


def install_file(root: Path, name: str, cache: Path | None = None) -> None:
    """Install one unpacked file. A partial download never reaches its final name."""
    source, digest = FILES[name]
    if (root / name).exists():
        print(f"Already installed: {name}")
        return
    print(f"Installing {name}", flush=True)
    root.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        target = Path(tmp) / name
        if cache:
            shutil.copyfile(cache / name, target)
            verify(target, digest)
        else:
            fetch(f"{source}/{name}", target, digest)
        target.rename(root / name)


def install(root: Path, name: str, cache: Path | None = None) -> None:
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
        if cache:
            bundle = cache / asset
            verify(bundle, digest)
        else:
            fetch(url, bundle, digest)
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


def main() -> None:
    settings = Settings.load()
    if settings.profile == "compact":
        for name in FILES:
            install_file(settings.models, name, settings.bundles)
        if settings.english_stt == "whisper":
            for name in (WHISPER, VAD):
                install(settings.models, name, settings.bundles)
        return
    vi_only = settings.profile == "vi-cpu"
    for name in ARTIFACTS:
        if vi_only and name in {WHISPER, EN}:
            continue
        if name == ZIP and settings.zipformer != "1":
            continue
        if name == WHISPER and settings.ct2_dir:
            continue
        install(settings.models, name, settings.bundles)


if __name__ == "__main__":
    main()
