from types import SimpleNamespace

import pytest

from scripts import profile_cpu


def test_measure_cpu(tmp_path, monkeypatch):
    monkeypatch.setenv("SPEECH_DEVICE", "cpu")
    monkeypatch.setenv("SPEECH_THREADS", "1")
    monkeypatch.setenv("SPEECH_PROFILE", "vi-cpu")
    tts_inputs = []
    service = SimpleNamespace(
        stt_models=["zipformer-vi"],
        speak=lambda *args: tts_inputs.append(args),
        transcribe=lambda data, lang, model: SimpleNamespace(text="Xin chào"),
    )
    monkeypatch.setattr(profile_cpu, "Engine", lambda: service)
    manifest = tmp_path / "data.csv"
    manifest.write_text("file,language,reference\nx.wav,vi,\ny.wav,en,Hello\n", encoding="utf-8")
    with pytest.raises(ValueError, match="reference"):
        profile_cpu.measure(manifest, 1, "zipformer-vi")
    manifest.write_text(
        "file,language,reference\nx.wav,vi,\ny.wav,en,Hello\nz.wav,vi,Xin chào bạn\n",
        encoding="utf-8",
    )
    (tmp_path / "x.wav").write_bytes(b"x")
    (tmp_path / "z.wav").write_bytes(b"z")
    for n in [0, 31]:
        with pytest.raises(ValueError, match="repeats"):
            profile_cpu.measure(manifest, n, "zipformer-vi")
    with pytest.raises(ValueError, match="enabled"):
        profile_cpu.measure(manifest, 1, "whisper-large-v3-turbo")
    result = profile_cpu.measure(manifest, 2, "zipformer-vi")
    assert result["edits"] == [1, 1] and result["tokens"] == 3 and result["recordings"] == 2
    assert tts_inputs == [("Xin chào bạn", "vi-vais", "mp3", 1.0)] * 2
    assert "Xin chào" not in str(result)
