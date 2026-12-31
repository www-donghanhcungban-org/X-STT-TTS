import secrets
import threading
from concurrent.futures import ThreadPoolExecutor

import pytest
from fastapi.testclient import TestClient

from xspeech import api, audio
from xspeech.engine import Segment, Transcript, UpstreamError

PAYLOAD = {
    "voice": "vi-vais",
    "input": "Xin chào!",
    "speed": 1.15,
    "model": "x-tts",
    "response_format": "mp3",
}
FILES = {"file": ("recording.webm", b"blob", "audio/webm")}


class Fake:
    stt_models = ("whisper-large-v3-turbo",)
    voices = ("vi-vais", "af_heart")

    def speak(self, text, voice, fmt, speed):
        self.request = (text, voice, fmt, speed)
        return b"audio"

    def transcribe(self, data, language, model):
        assert data == b"blob"
        return Transcript(
            text="Xin chào",
            duration=61,
            language=language,
            segments=[Segment(id=0, start=0.04, end=60.01, text="Xin chào")],
        )


@pytest.fixture
def client(monkeypatch):
    key = secrets.token_hex(16)
    monkeypatch.setenv("SPEECH_API_KEY", key)
    monkeypatch.setenv("SPEECH_QUEUE", "0")
    app = api.create_app(Fake)
    with TestClient(app, headers={"Authorization": "Bearer " + key}) as c:
        yield c


def test_key_required(monkeypatch):
    monkeypatch.delenv("SPEECH_API_KEY", raising=False)
    with pytest.raises(ValueError, match="SPEECH_API_KEY"):
        api.create_app()


def test_access(client):
    assert client.get("/readyz").json() == {"status": "ready"}
    assert "vi-vais" in client.get("/v1/audio/voices").json()["voices"]
    assert client.get("/v1/models").json()["data"][0]["id"] == "whisper-large-v3-turbo"
    client.headers.clear()
    assert client.get("/healthz").status_code == 200
    assert client.get("/v1/models").status_code == 401
    assert client.post(api.STT, content=b"not multipart").status_code == 401
    assert (
        client.post(api.TTS, headers={"authorization": "Bearer wrong"}, json=PAYLOAD).status_code
        == 401
    )


def test_studio(client):
    response = client.post(api.TTS, json=PAYLOAD)
    assert response.content == b"audio"
    assert response.headers["content-type"] == "audio/mpeg"
    assert response.headers["cache-control"] == "no-store"
    assert client.app.state.engine.request == ("Xin chào!", "vi-vais", "mp3", 1.15)
    response = client.post(
        api.TTS, json={**PAYLOAD, "response_format": "wav", "input": "  Việt Nam  "}
    )
    assert response.headers["content-type"] == "audio/wav"
    assert client.app.state.engine.request[0] == "Việt Nam"


@pytest.mark.parametrize(
    "fields",
    [
        {"voice": "unknown"},
        {"input": "   "},
        {"input": "\u0000secret"},
        {"input": "."},
        {"speed": 0},
        {"speed": True},
        {"speed": 2.1},
        {"model": "other"},
        {"instructions": "sensitive"},
        {"response_format": "flac"},
        {"input": "sensitive" * 500},
    ],
)
def test_invalid_tts(client, fields):
    response = client.post(api.TTS, json={**PAYLOAD, **fields})
    assert response.status_code == 422
    assert "sensitive" not in response.text and "secret" not in response.text


def test_upload_limits(client, monkeypatch):
    assert client.post(api.TTS, content=b"x" * 65537).status_code == 413
    monkeypatch.setattr(api, "MAX_UPLOAD", 3)
    assert client.post(api.STT, files=FILES).status_code == 413
    assert client.post(api.STT, content=(b"x" * 32770 for _ in range(2))).status_code == 413


def test_dhcb(client):
    data = {"model": "whisper-large-v3-turbo", "language": "vi", "response_format": "json"}
    assert client.post(api.STT, files=FILES, data=data).json() == {"text": "Xin chào"}
    assert client.post(api.STT, files=FILES, data={"language": "fr"}).status_code == 422
    assert client.post(api.STT, files=FILES, data={"model": "../../bad"}).status_code == 422
    assert client.post(api.STT, data=data).status_code == 422
    res = client.post(
        api.STT, files=FILES, data={"language": "en", "response_format": "verbose_json"}
    )
    assert res.json()["language"] == "en" and res.json()["segments"][0]["start"] == 0.04
    for mode, prefix in [
        ("srt", "1\n00:00:00,040 --> 00:01:00,010\n"),
        ("vtt", "WEBVTT\n\n1\n00:00:00.040 --> 00:01:00.010\n"),
        ("text", "Xin chào"),
    ]:
        res = client.post(api.STT, files=FILES, data={"response_format": mode})
        assert res.text.startswith(prefix)


def test_contention(client, monkeypatch):
    entered, release = threading.Event(), threading.Event()

    def stall(*args):
        entered.set()
        assert release.wait(timeout=10)
        return b"ok"

    monkeypatch.setattr(client.app.state.engine, "speak", stall)
    with ThreadPoolExecutor(max_workers=1) as pool:
        first = pool.submit(client.post, api.TTS, json=PAYLOAD)
        try:
            assert entered.wait(timeout=5)
            response = client.post(api.TTS, json=PAYLOAD)
            assert response.status_code == 429 and response.headers.get("Retry-After")
            assert client.post(api.STT, files=FILES).status_code == 200
        finally:
            release.set()
        assert first.result().content == b"ok"
    assert client.post(api.TTS, json=PAYLOAD).status_code == 200


@pytest.mark.parametrize(
    "exc,code", [(audio.InvalidAudio, 400), (audio.TooLong, 413), (RuntimeError, 503)]
)
def test_private_errors(client, monkeypatch, exc, code):
    def fail(*args):
        raise exc("private words")

    monkeypatch.setattr(client.app.state.engine, "transcribe", fail)
    response = client.post(api.STT, files=FILES)
    assert response.status_code == code and "private" not in response.text

    def upstream(*args):
        raise UpstreamError

    monkeypatch.setattr(client.app.state.engine, "speak", upstream)
    assert client.post(api.TTS, json=PAYLOAD).status_code == 502


def test_no_silent_model_fallback(client, monkeypatch):
    for model in ("zipformer-vi", "whisper-local"):
        response = client.post(api.STT, files=FILES, data={"model": model, "language": "vi"})
        assert response.json()["error"]["code"] == "model_not_enabled"
    monkeypatch.setattr(client.app.state.engine, "stt_models", ["zipformer-vi"])
    response = client.post(api.STT, files=FILES, data={"model": "zipformer-vi", "language": "en"})
    assert response.json()["error"]["code"] == "unsupported_language"


def test_vi_only_requires_supported_model_and_voice(client, monkeypatch):
    engine = client.app.state.engine
    monkeypatch.setattr(engine, "stt_models", ["zipformer-vi"])
    monkeypatch.setattr(engine, "voices", ["vi-vais"])
    selected = []

    def hear(data, language, model):
        selected.append(model)
        return Transcript(text="Chào", duration=1, language="vi", segments=[])

    monkeypatch.setattr(engine, "transcribe", hear)
    response = client.post(api.STT, files=FILES)
    assert response.json() == {"text": "Chào"}
    assert client.post(api.STT, files=FILES, data={"language": "en"}).status_code == 422
    for model in ("whisper-1", "whisper-large-v3-turbo", "whisper-local"):
        result = client.post(api.STT, files=FILES, data={"model": model})
        assert result.status_code == 422
        assert result.json()["error"]["code"] == "model_not_enabled"
    assert selected == ["zipformer-vi"]
    assert client.post(api.TTS, json={**PAYLOAD, "voice": "af_heart"}).status_code == 422
    assert client.get("/v1/audio/voices").json() == {"voices": ["vi-vais"]}
