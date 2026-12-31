"""Configuration, error format, logs, quota, contract and process lifecycle."""

import asyncio
import json
import logging
import os
import secrets
import signal
import socket
import subprocess
import sys
import textwrap
import time

import httpx
import pytest
import schemathesis
from fastapi.testclient import TestClient
from hypothesis import HealthCheck
from hypothesis import settings as hypothesis_settings
from schemathesis.specs.openapi.checks import positive_data_acceptance, unsupported_method

from scripts import export_openapi
from xspeech import api, engine, telemetry
from xspeech.config import Settings
from xspeech.engine import Transcript

KEY = secrets.token_hex(16)


class Fake:
    stt_models = ("whisper-large-v3-turbo",)
    voices = ("vi-vais",)

    def speak(self, *args):
        return b"audio"

    def transcribe(self, *args):
        return Transcript(text="Chào", duration=1, language="vi", segments=[])


def make(factory=Fake, **variables):
    return api.create_app(factory, Settings.load({"SPEECH_API_KEY": KEY, **variables}))


@pytest.fixture
def client():
    with TestClient(make(), headers={"Authorization": f"Bearer {KEY}"}) as c:
        yield c


@pytest.mark.parametrize(
    ("name", "value"),
    [
        ("SPEECH_API_KEY", "too-short-value"),
        ("SPEECH_API_KEY", "khóa-có-dấu-và-đủ-dài-để-thử"),
        ("SPEECH_THREADS", "0"),
        ("SPEECH_THREADS", "many-value"),
        ("SPEECH_PORT", "70000"),
        ("SPEECH_PROFILE", "other-value"),
        ("SPEECH_RATE_PER_MINUTE", "0"),
        ("VIENEU_URL", "http://hidden-value"),
    ],
)
def test_configuration_errors_name_the_variable_only(name, value):
    with pytest.raises(ValueError) as caught:
        Settings.load({name: value})
    assert name in str(caught.value) or "VIENEU_API_KEY" in str(caught.value)
    assert value not in str(caught.value) or value == "0"


@pytest.mark.parametrize(
    "name,value",
    [("SPEECH_ZIPFORMER", "1"), ("SPEECH_CT2_DIR", "weights"), ("SPEECH_DEVICE", "cuda")],
)
def test_default_profile_rejects_options_of_other_profiles(name, value):
    assert Settings.load({}).profile == "compact"
    with pytest.raises(ValueError, match="SPEECH_PROFILE=bilingual"):
        Settings.load({name: value})


def test_safe_defaults_and_secrets_hidden():
    settings = Settings.load({"SPEECH_API_KEY": KEY, "VIENEU_URL": "", "VIENEU_API_KEY": ""})
    assert settings.host == "127.0.0.1" and settings.vieneu_url is None
    assert KEY not in repr(settings) and KEY not in settings.model_dump_json()


@pytest.mark.parametrize("extra", [{}, {"SPEECH_API_KEY": "short"}, {"SPEECH_THREADS": "x"}])
def test_process_refuses_bad_environment(extra):
    clean = {k: v for k, v in os.environ.items() if not k.startswith(("SPEECH_", "VIENEU_"))}
    result = subprocess.run(
        [sys.executable, "-m", "xspeech"],
        check=False,
        env={**clean, **extra},
        capture_output=True,
        text=True,
        timeout=30,
    )
    assert result.returncode == 2
    assert next(iter(extra), "SPEECH_API_KEY") in result.stderr
    assert "Traceback" not in result.stderr


def test_every_route_needs_a_key(client):
    client.headers.clear()
    public = set()
    for path, methods in client.app.openapi()["paths"].items():
        for method in methods:
            if client.request(method, path).status_code != 401:
                public.add(path)
    assert public == api.HEALTH
    assert client.get("/openapi.json").status_code == 401
    assert client.get("/missing").status_code == 401


def test_problem_details(client):
    calls = [
        (404, client.get("/missing")),
        (405, client.get(api.TTS)),
        (422, client.post(api.TTS, json={})),
        (422, client.post(api.TTS, json={"voice": "x", "input": "chào"})),
        (413, client.post(api.TTS, content=b"x" * 70000)),
        (401, client.get("/v1/models", headers={"Authorization": "Bearer wrong"})),
    ]
    for status, response in calls:
        body = response.json()
        assert response.status_code == body["status"] == status
        assert response.headers["content-type"] == api.PROBLEM
        assert body["request_id"] == response.headers["x-request-id"]
        assert body["title"] and body["detail"] and body["type"].startswith("urn:")
        assert len(body["trace_id"]) == 32
    assert calls[1][1].headers["allow"] == "POST"


def test_unexpected_failure_is_hidden_and_logged(client, monkeypatch, caplog):
    def broken(*args):
        try:
            raise KeyError("private words")
        except KeyError as exc:
            raise TypeError("private words") from exc

    monkeypatch.setattr(client.app.state.engine, "speak", broken)
    with caplog.at_level(logging.INFO, "xspeech"):
        response = client.post(api.TTS, json={"voice": "vi-vais", "input": "chào"})
    assert response.status_code == 500 and response.json()["error"]["code"] == "internal_error"
    assert "private" not in response.text and "Traceback" not in response.text
    record = next(r for r in caplog.records if r.exc_info)
    entry = json.loads(telemetry.JsonFormatter().format(record))
    assert entry["exception.type"] == "TypeError" and entry["exception.causes"] == ["KeyError"]
    assert any("broken" in frame for frame in entry["exception.stacktrace"])
    assert "private" not in json.dumps(entry)


def test_rejected_requests_stand_out_in_the_log(client, caplog):
    caplog.set_level(logging.INFO, "xspeech")
    client.get("/v1/models")
    client.get("/v1/models", headers={"Authorization": "Bearer wrong"})
    levels = [(r.status, r.levelname) for r in caplog.records if r.message == "request"]
    assert levels == [(200, "INFO"), (401, "WARNING")]


def test_trace_identifiers():
    parent = "00-" + "a" * 32 + "-" + "b" * 16 + "-01"
    with TestClient(make(), headers={"Authorization": f"Bearer {KEY}"}) as c:
        response = c.get("/missing", headers={"traceparent": parent, "X-Request-ID": "studio-7"})
        assert response.json()["trace_id"] == "a" * 32
        assert response.headers["x-request-id"] == "studio-7"
        response = c.get("/missing", headers={"traceparent": "junk", "X-Request-ID": "bad id\t!"})
        assert len(response.headers["x-request-id"]) == 32
    trace = telemetry.begin("", parent)
    header = telemetry.outgoing()["traceparent"]
    assert header.split("-")[1] == trace.trace_id and header.split("-")[2] != "b" * 16


def test_trace_reaches_vieneu(monkeypatch):
    sent = {}

    def stream(method, url, **options):
        sent.update(options["headers"])
        assert options["timeout"] == 60
        raise httpx.ReadTimeout("slow")

    monkeypatch.setattr(httpx, "stream", stream)
    trace = telemetry.begin("", "")
    with pytest.raises(engine.UpstreamError):
        engine.VieNeu("http://internal", "k").generate("Chào", "vi-haidang")
    assert trace.trace_id in sent["traceparent"]


def test_log_lines_cannot_be_forged():
    record = logging.LogRecord("x", logging.INFO, "", 0, "a\n[ERROR] fake", None, None)
    line = telemetry.JsonFormatter().format(record)
    assert "\n" not in line and json.loads(line)["message"] == "a\n[ERROR] fake"


def test_quota_window():
    now = [0.0]
    quota = api.Quota(2, lambda: now[0])
    assert [quota.wait("a"), quota.wait("a")] == [0, 0]
    now[0] = 20
    assert quota.wait("a") == 40 and quota.wait("b") == 0
    now[0] = 60
    assert quota.wait("a") == 0 and quota.used == {"a": 1}


def test_quota_applies_before_the_key_and_spares_health():
    with TestClient(make(SPEECH_RATE_PER_MINUTE="2")) as c:
        assert [c.get("/v1/models").status_code for _ in range(3)] == [401, 401, 429]
        blocked = c.get("/v1/models", headers={"Authorization": f"Bearer {KEY}"})
        assert blocked.json()["error"]["code"] == "rate_limited"
        assert 1 <= int(blocked.headers["retry-after"]) <= 60
        assert c.get("/healthz").status_code == 200


def test_queue_is_fair_and_bounded():
    async def scenario():
        slot = api.Slot(2, 0.05)
        order = []

        async def visit(name):
            if await slot.acquire():
                order.append(name)
                await asyncio.sleep(0.01)
                slot.lock.release()
            else:
                order.append(f"{name} refused")

        await asyncio.gather(*(visit(n) for n in "abcd"))
        assert order == ["a", "d refused", "b", "c"]
        assert await slot.acquire()
        assert not await slot.acquire()  # waits, then gives up
        assert slot.waiting == 0
        slot.lock.release()
        assert await slot.acquire()

    asyncio.run(scenario())


def test_openapi_file_matches_code():
    assert export_openapi.TARGET.read_text(encoding="utf-8") == export_openapi.render()


contract = schemathesis.openapi.from_asgi(
    "/openapi.json",
    make(SPEECH_RATE_PER_MINUTE="100000"),
    headers={"Authorization": f"Bearer {KEY}"},
)


@contract.parametrize()
@hypothesis_settings(
    max_examples=40,
    deadline=None,
    derandomize=True,
    database=None,
    suppress_health_check=list(HealthCheck),
)
def test_contract(case):
    # Two checks do not apply. The key is checked before the method, so an unsupported
    # method without a key is 401. Voices and models depend on the running profile, so
    # a well-formed name can still be refused with 422.
    case.call_and_validate(
        headers={"Authorization": f"Bearer {KEY}"},
        excluded_checks=[unsupported_method, positive_data_acceptance],
    )


def test_sigterm_finishes_the_running_request(tmp_path):
    script = tmp_path / "serve.py"
    script.write_text(
        textwrap.dedent("""
        import time
        import xspeech.__main__ as entry
        from xspeech import api

        class Slow:
            stt_models, voices = ("tinyasr",), ("dl-test",)
            def speak(self, *args):
                print("speaking", flush=True)
                time.sleep(1.5)
                return b"done"

        entry.create_app = lambda settings: api.create_app(Slow, settings)
        entry.main()
        """)
    )
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    server = subprocess.Popen(
        [sys.executable, str(script)],
        env={**os.environ, "SPEECH_API_KEY": KEY, "SPEECH_PORT": str(port)},
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    try:
        base = f"http://127.0.0.1:{port}"
        for _ in range(200):
            try:
                if httpx.get(base + "/readyz", trust_env=False).status_code == 200:
                    break
            except httpx.HTTPError:
                time.sleep(0.05)
        code = (
            "import httpx,sys;"
            "r=httpx.post(sys.argv[1],json={'voice':'dl-test','input':'chào'},"
            "headers={'Authorization':'Bearer '+sys.argv[2]},trust_env=False);"
            "print(r.status_code,r.text)"
        )
        caller = subprocess.Popen(
            [sys.executable, "-c", code, base + api.TTS, KEY], stdout=subprocess.PIPE, text=True
        )
        assert server.stdout.readline().strip() == "speaking"
        server.send_signal(signal.SIGTERM)
        assert caller.communicate(timeout=20)[0].strip() == "200 done"
        logs = server.communicate(timeout=20)[1]
        assert server.returncode == 0
        assert all(json.loads(line) for line in logs.splitlines())
        assert KEY not in logs
    finally:
        server.kill()
