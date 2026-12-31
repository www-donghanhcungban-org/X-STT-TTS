"""TinyASR for Vietnamese and Whisper for English, loaded side by side."""

import secrets
import threading
import time
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import pytest
from fastapi.testclient import TestClient

from xspeech import api, audio, compact, engine, models
from xspeech.config import Settings
from xspeech.engine import Transcript

KEY = secrets.token_hex(16)
FILES = {"file": ("a.wav", b"en", "audio/wav")}
DUAL = {"SPEECH_API_KEY": KEY}


class Fake:
    stt_models = ("tinyasr", "whisper-large-v3-turbo")
    voices = ("dl-bich-tinh",)

    def __init__(self):
        self.calls, self.running = [], set()
        self.started, self.release = threading.Event(), threading.Event()
        self.release.set()
        self.broken = set()

    def identify(self, data):
        if "identify" in self.broken:
            raise RuntimeError("private detail")
        self.calls.append("identify")
        return data.decode()

    def transcribe(self, data, language, model):
        assert model not in self.running, "one request per model"
        self.running.add(model)
        self.calls.append((language, model))
        if model != "tinyasr":
            self.started.set()
            self.release.wait(5)
        self.running.discard(model)
        if model in self.broken:
            raise RuntimeError("private detail")
        return Transcript(text=model, duration=1, language=language, segments=[])


def serve(**extra):
    fake = Fake()
    app = api.create_app(lambda: fake, Settings.load({**DUAL, **extra}))
    return fake, TestClient(app, headers={"Authorization": "Bearer " + KEY})


@pytest.mark.parametrize(
    "form,data,calls",
    [
        ({"language": "en"}, b"en", [("en", "whisper-1")]),
        ({"language": "vi"}, b"vi", [("vi", "tinyasr")]),
        ({}, b"en", ["identify", ("en", "whisper-1")]),
        ({}, b"vi", ["identify", ("vi", "tinyasr")]),
        ({"language": "en", "model": "tinyasr"}, b"en", [("en", "tinyasr")]),
        ({"language": "vi", "model": "whisper-1"}, b"vi", [("vi", "whisper-1")]),
        ({"model": "tinyasr"}, b"en", [("auto", "tinyasr")]),
    ],
)
def test_language_picks_the_model(form, data, calls):
    fake, client = serve()
    with client:
        assert client.post(api.STT, files={"file": ("a.wav", data)}, data=form).status_code == 200
    assert fake.calls == calls


def test_vietnamese_does_not_wait_for_whisper():
    fake, client = serve(SPEECH_QUEUE="0")
    fake.release.clear()
    with client, ThreadPoolExecutor(1) as pool:
        slow = pool.submit(client.post, api.STT, files=FILES, data={"language": "en"})
        try:
            assert fake.started.wait(5)
            quick = client.post(api.STT, files=FILES, data={"language": "vi"})
            assert quick.json() == {"text": "tinyasr"}
            # Whisper is busy: English falls back, unless the caller insists on Whisper.
            other = client.post(api.STT, files=FILES, data={"language": "en"})
            assert other.headers["X-Speech-Model"] == "tinyasr"
            named = client.post(api.STT, files=FILES, data={"model": "whisper-1"})
            assert named.status_code == 429 and int(named.headers["Retry-After"]) >= 1
            assert named.json()["error"]["code"] == "engine_busy"
        finally:
            fake.release.set()
        assert slow.result().headers["X-Speech-Model"] == "whisper-1"
        # Every slot is free again.
        again = client.post(api.STT, files=FILES, data={"model": "whisper-1"})
        assert again.status_code == 200


@pytest.mark.parametrize(
    "broken,form,model",
    [
        ("whisper-1", {"language": "en"}, "tinyasr"),
        ("tinyasr", {"language": "vi"}, "whisper-1"),
        ("identify", {}, "whisper-1"),
    ],
)
def test_second_model_takes_over(broken, form, model, caplog):
    fake, client = serve()
    fake.broken = {broken}
    with client:
        response = client.post(api.STT, files=FILES, data=form)
        assert response.status_code == 200 and response.headers["X-Speech-Model"] == model
        assert "failure" in caplog.text
        fake.broken = {"whisper-1", "tinyasr"}
        failed = client.post(api.STT, files=FILES, data=form)
        assert failed.status_code == 503 and "private" not in failed.text


def test_every_model_has_a_log_text():
    form = api.create_app(Fake, Settings.load(DUAL)).openapi()["components"]["schemas"]
    body = next(v for k, v in form.items() if k.startswith("Body_"))
    names = next(o["enum"] for o in body["properties"]["model"]["anyOf"] if "enum" in o)
    assert set(names) == set(api.STT_FAILED)


def test_a_named_model_never_falls_back():
    fake, client = serve()
    fake.broken = {"whisper-1"}
    with client:
        response = client.post(api.STT, files=FILES, data={"model": "whisper-1"})
    assert response.status_code == 503 and fake.calls == [("auto", "whisper-1")]


def test_bad_audio_is_not_retried(monkeypatch):
    fake, client = serve()

    def reject(*args):
        fake.calls.append(args)
        raise audio.InvalidAudio

    fake.transcribe = reject
    with client:
        assert client.post(api.STT, files=FILES, data={"language": "en"}).status_code == 400
    assert len(fake.calls) == 1


def test_each_model_runs_one_request_at_a_time():
    fake, client = serve()
    fake.transcribe, original = lambda *a: time.sleep(0.01) or original(*a), fake.transcribe
    with client, ThreadPoolExecutor(8) as pool:
        send = lambda lang: client.post(api.STT, files=FILES, data={"language": lang})
        codes = [r.status_code for r in pool.map(send, ["vi", "en"] * 4)]
    assert codes == [200] * 8


def test_only_the_compact_profile_can_add_whisper():
    assert Settings.load({}).whisper_for_english
    # Compose passes an empty value when the variable is unset.
    assert Settings.load({"SPEECH_ENGLISH_STT": ""}).whisper_for_english
    assert not Settings.load({"SPEECH_ENGLISH_STT": "tinyasr"}).whisper_for_english
    assert not Settings.load({"SPEECH_PROFILE": "bilingual"}).whisper_for_english
    with pytest.raises(ValueError, match="SPEECH_PROFILE=compact"):
        Settings.load({"SPEECH_ENGLISH_STT": "whisper", "SPEECH_PROFILE": "bilingual"})
    with pytest.raises(ValueError, match="SPEECH_ENGLISH_STT"):
        Settings.load({"SPEECH_ENGLISH_STT": "other"})


def test_installer_adds_whisper(monkeypatch):
    bundles = []
    monkeypatch.delenv("SPEECH_PROFILE", raising=False)
    monkeypatch.delenv("SPEECH_ENGLISH_STT", raising=False)
    monkeypatch.setattr(models, "install_file", lambda *a: None)
    monkeypatch.setattr(models, "install", lambda root, name, cache: bundles.append(name))
    models.main()
    assert bundles == [models.WHISPER, models.VAD]
    bundles.clear()
    monkeypatch.setenv("SPEECH_ENGLISH_STT", "tinyasr")
    models.main()
    assert bundles == []


def test_engine_loads_both(monkeypatch, tmp_path):
    class Tiny:
        def __init__(self, *args):
            pass

        def detect(self, samples):
            return "en" if samples.max() == pytest.approx(0.5) else "vi"

        def words(self, samples, language):
            return [compact.Word("tiny", 0, 1)]

    monkeypatch.setattr(engine, "TinyAsr", Tiny)
    monkeypatch.setattr(engine, "DongLao", lambda *a: type("D", (), {"voices": ["dl-x"]})())
    monkeypatch.setattr(engine, "whisper_turbo", lambda root, threads: root.name)
    monkeypatch.setattr(engine, "voice_detector", lambda root: "vad")
    service = engine.Engine(Settings.load({**DUAL, "SPEECH_MODELS": str(tmp_path)}))
    assert service.stt_models == ["tinyasr", "whisper-large-v3-turbo"]
    assert service.whisper == models.WHISPER and service.vad == "vad"
    monkeypatch.setattr(audio, "decode", lambda _: np.full(9, 0.005, dtype=np.float32))
    assert service.identify(b"") == "en"
    assert service.transcribe(b"", "en", "tinyasr").text == "tiny"
    service.tiny = None
    with pytest.raises(RuntimeError):
        service.identify(b"")
