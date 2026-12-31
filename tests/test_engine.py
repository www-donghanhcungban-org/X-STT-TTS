import hashlib
import io
import secrets
import tarfile
from contextlib import contextmanager
from types import SimpleNamespace as Box

import httpx
import numpy as np
import pytest

from scripts.smoke import edits, tokens
from xspeech import audio, engine, models


def test_chunking_and_boundaries():
    assert list(engine.chunks("Xin chào!\n Tên bạn là gì?   \n\n")) == [
        "Xin chào!",
        "Tên bạn là gì?",
    ]
    assert [len(p) for p in engine.chunks("a" * 401)] == [200, 200, 1]
    gen = Box(sample_rate=1000, generate=lambda *a, **kw: Box(samples=[-2, 0, 2]))
    raw, rate = engine.synthesize_local(gen, 0, "Xin chào. Chào bạn!", 1)
    assert rate == 1000 and len(raw) == (3 + 120 + 3) * 2
    assert np.frombuffer(raw, dtype="<i2")[0] == -32767
    gen.generate = lambda *a, **kw: Box(samples=[float("nan")])
    with pytest.raises(RuntimeError):
        engine.synthesize_local(gen, 0, "invalid", 1)


def test_eval():
    assert edits(tokens("Chào, Việt Nam!"), tokens("CHÀO Việt Nam.")) == 0
    assert edits(tokens("Má"), tokens("ma")) == 1
    assert edits([], ["hello"]) == 1
    assert edits(["hello"], []) == 1


class Vad:
    def reset(self):
        self.regions = []

    def accept_waveform(self, frame):
        assert len(frame) == engine.WINDOW

    def flush(self):
        self.regions = [Box(start=0, samples=[0] * 1000), Box(start=5000, samples=[0] * 1000)]

    def empty(self):
        return not self.regions

    @property
    def front(self):
        return self.regions[0]

    def pop(self):
        self.regions.pop(0)


def test_vad_padding_and_recognizer_reset(monkeypatch):
    samples = np.zeros(6001, dtype=np.float32)
    assert list(engine.speech_regions(Vad(), samples)) == [(0, 2600), (3400, 6001)]
    service = engine.Engine.__new__(engine.Engine)
    service.vad = Vad()
    service.ct2 = None
    monkeypatch.setattr(audio, "decode", lambda _: samples)
    languages = []
    service.whisper = Box(
        config=Box(model_config=Box(whisper=Box())),
        recognizer=Box(set_config=lambda c: languages.append(c.model_config.whisper.language)),
        create_stream=lambda: Box(
            accept_waveform=lambda *args: None, result=Box(text=" Hi ", lang="<|en|>")
        ),
        decode_stream=lambda s: None,
    )
    assert service.transcribe(b"data", "vi").language == "vi"
    auto = service.transcribe(b"data", "auto")
    assert auto.language == "en" and auto.text == "Hi Hi" and languages == ["vi", ""]
    assert auto.segments[-1].end == auto.duration


@pytest.mark.parametrize(
    ("status", "mime", "data"),
    [
        (500, "audio/pcm", b"xx"),
        (200, "audio/wav", b"xx"),
        (200, "audio/pcm", b""),
        (200, "audio/pcm", b"x"),
        (200, "audio/pcm", bytes(4800)),
    ],
)
def test_vieneu(monkeypatch, status, mime, data):
    key = secrets.token_hex()

    @contextmanager
    def stub(method, url, **kw):
        assert method == "POST" and url == "http://internal/v1/audio/speech"
        assert kw["headers"]["Authorization"] == "Bearer " + key
        assert kw["json"] == {
            "model": "vieneu-v3-turbo",
            "voice": "Hải Đăng",
            "input": "Chào",
            "response_format": "pcm",
            "sample_rate": 48000,
        }
        yield httpx.Response(status, headers={"content-type": mime}, content=data)

    monkeypatch.setattr(httpx, "stream", stub)
    service = engine.Engine.__new__(engine.Engine)
    service.remote = engine.VieNeu("http://internal/", key)
    if len(data) == 4800:
        assert service.speak("Chào", "vi-haidang", "wav", 1)[:4] == b"RIFF"
    else:
        with pytest.raises(engine.UpstreamError):
            service.speak("Chào", "vi-haidang", "wav", 1)


def test_bad_settings(monkeypatch, tmp_path):
    with pytest.raises(ValueError):
        engine.VieNeu("file:///tmp", "")
    monkeypatch.setenv("SPEECH_MODELS", str(tmp_path))
    monkeypatch.delenv("VIENEU_URL", raising=False)
    monkeypatch.setenv("SPEECH_THREADS", "0")
    with pytest.raises(ValueError):
        engine.Engine()
    monkeypatch.setenv("SPEECH_THREADS", "1")
    with pytest.raises(RuntimeError, match="Missing"):
        engine.Engine()


def test_model_install(tmp_path, monkeypatch):
    def serve(blob):
        monkeypatch.setattr(models.urllib.request, "urlopen", lambda *args, **kw: io.BytesIO(blob))

    serve(b"bad")
    with pytest.raises(ValueError, match="SHA-256"):
        models.install(tmp_path, models.VAD)
    assert not list(tmp_path.iterdir())
    for name in ("../outside", "test/file"):
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode="w:bz2") as bundle:
            entry = tarfile.TarInfo(name)
            entry.size = 3
            bundle.addfile(entry, io.BytesIO(b"abc"))
        serve(buf.getvalue())
        monkeypatch.setitem(
            models.ARTIFACTS, "test", ("tag", hashlib.sha256(buf.getvalue()).hexdigest())
        )
        if name.startswith("."):
            with pytest.raises(ValueError, match="Unexpected"):
                models.install(tmp_path, "test")
        else:
            models.install(tmp_path, "test")
            assert (tmp_path / name).read_bytes() == b"abc"
            models.install(tmp_path, "test")


def test_accelerated_requires_complete_local_weights(tmp_path, monkeypatch):
    for device in ("auto", "cuda"):
        with pytest.raises(ValueError):
            engine.accelerated_whisper(tmp_path, device, 1)
    for name in ("model.bin", "config.json", "preprocessor_config.json", "tokenizer.json"):
        (tmp_path / name).touch()

    def construct(directory, **kwargs):
        assert directory == str(tmp_path)
        assert kwargs["local_files_only"] is True
        return kwargs["compute_type"]

    monkeypatch.setattr(engine.importlib, "import_module", lambda _: Box(WhisperModel=construct))
    assert engine.accelerated_whisper(tmp_path, "cpu", 1) == "int8"
    assert engine.accelerated_whisper(tmp_path, "cuda", 1) == "float16"


def test_backend_selection(monkeypatch):
    service = engine.Engine.__new__(engine.Engine)
    service.vad = Vad()
    monkeypatch.setattr(audio, "decode", lambda _: np.zeros(6000, dtype=np.float32))

    def transcribe(region, **options):
        assert options["language"] is None and options["beam_size"] == 5
        return iter([Box(text=" Xin"), Box(text=" chào!")]), Box(language="vi")

    service.ct2 = Box(transcribe=transcribe)
    auto = service.transcribe(b"data", "auto", "whisper-local")
    assert auto.language == "vi" and auto.text == "Xin chào! Xin chào!"
    service.zip = Box(
        create_stream=lambda: Box(accept_waveform=lambda *a: None, result=Box(text="XIN CHÀO")),
        decode_stream=lambda _: None,
    )
    assert service.transcribe(b"data", "vi", "zipformer-vi").text == "XIN CHÀO XIN CHÀO"


def test_installer_profiles(monkeypatch):
    called = []
    monkeypatch.setattr(models, "install", lambda root, name, cache: called.append(name))
    monkeypatch.delenv("SPEECH_ZIPFORMER", raising=False)
    monkeypatch.delenv("SPEECH_CT2_DIR", raising=False)
    monkeypatch.setenv("SPEECH_PROFILE", "bilingual")
    models.main()
    assert set(called) == {models.WHISPER, models.VAD, models.VI, models.EN, models.TN}
    called.clear()
    monkeypatch.setenv("SPEECH_ZIPFORMER", "1")
    monkeypatch.setenv("SPEECH_CT2_DIR", "local")
    models.main()
    assert models.ZIP in called and models.WHISPER not in called


def test_local_voice_dispatch(monkeypatch):
    service = engine.Engine.__new__(engine.Engine)
    service.vi, service.en = object(), object()
    monkeypatch.setattr(
        engine,
        "synthesize_local",
        lambda *args: (bytes(320), 16000) if args[0] is service.vi else (bytes(480), 24000),
    )
    assert len(service.speak("chào", engine.VAIS, "wav", 1)) == 364
    assert len(service.speak("hello", "af_heart", "wav", 1)) == 524


@pytest.mark.parametrize(
    "profile,enabled,device,ct2",
    [
        ("bad", "1", "cpu", ""),
        ("bilingual", "yes", "cpu", ""),
        ("vi-cpu", "0", "cpu", ""),
        ("vi-cpu", "1", "cuda", ""),
        ("vi-cpu", "1", "cpu", "local"),
    ],
)
def test_invalid_profile_fails_before_install(monkeypatch, profile, enabled, device, ct2):
    monkeypatch.setenv("SPEECH_PROFILE", profile)
    monkeypatch.setenv("SPEECH_ZIPFORMER", enabled)
    monkeypatch.setenv("SPEECH_DEVICE", device)
    monkeypatch.setenv("SPEECH_CT2_DIR", ct2)
    monkeypatch.setattr(models, "install", lambda *_: pytest.fail("unexpected install"))
    with pytest.raises(ValueError):
        models.main()
    with pytest.raises(ValueError):
        engine.Engine()


def test_vi_only_profile(monkeypatch):
    monkeypatch.setenv("SPEECH_PROFILE", "vi-cpu")
    monkeypatch.setenv("SPEECH_ZIPFORMER", "1")
    monkeypatch.setenv("SPEECH_DEVICE", "cpu")
    monkeypatch.delenv("SPEECH_CT2_DIR", raising=False)
    monkeypatch.delenv("VIENEU_URL", raising=False)
    installed = []
    monkeypatch.setattr(models, "install", lambda root, name, cache: installed.append(name))
    models.main()
    assert set(installed) == {models.ZIP, models.VAD, models.VI, models.TN}
    monkeypatch.setattr(engine, "zipformer", lambda *args: object())

    def lookup(folder, filename):
        assert folder.name not in {models.EN, models.WHISPER}
        return str(folder / filename)

    monkeypatch.setattr(engine, "path", lookup)
    monkeypatch.setattr(engine.sherpa, "VoiceActivityDetector", lambda *a, **kw: Vad())
    monkeypatch.setattr(engine.sherpa, "OfflineTtsConfig", lambda **kw: Box(validate=lambda: True))
    monkeypatch.setattr(engine.sherpa, "OfflineTts", lambda config: object())
    service = engine.Engine()
    assert service.stt_models == ["zipformer-vi"]
    assert service.voices == [engine.VAIS]
    assert service.whisper is None and service.en is None
    with pytest.raises(ValueError, match="Voice disabled"):
        service.speak("Hello", "af_heart", "wav", 1)
    monkeypatch.setattr(audio, "decode", lambda _: np.zeros(6000, dtype=np.float32))
    with pytest.raises(ValueError, match="Whisper disabled"):
        service.transcribe(b"audio", "vi", "whisper-1")
