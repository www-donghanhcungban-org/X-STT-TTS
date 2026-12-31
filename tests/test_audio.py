import io
import subprocess
import wave

import numpy as np
import pytest

from xspeech import audio

PCM = (np.sin(np.arange(16000) / 8) * 15000).astype("<i2").tobytes()


@pytest.mark.parametrize("fmt", ["wav", "mp3", "pcm"])
def test_formats(fmt):
    data = audio.encode(PCM, 16000, fmt)
    if fmt == "pcm":
        assert len(data) == 48000
        return
    if fmt == "wav":
        with wave.open(io.BytesIO(data)) as wav:
            assert wav.getframerate() == 16000 and wav.getnframes() == 16000
    decoded = audio.decode(data)
    assert len(decoded) == pytest.approx(16000, rel=0.12) and np.max(decoded) > 0.2
    faster = audio.encode(PCM, 16000, fmt, 1.5)
    assert len(audio.decode(faster)) < len(decoded) * 0.8


@pytest.mark.parametrize(
    ("fmt", "codec"),
    [("webm", "libopus"), ("ogg", "libopus"), ("flac", "flac"), ("adts", "aac"), ("mp4", "aac")],
)
def test_media_recorder(fmt, codec):
    args = ["-movflags", "frag_keyframe+empty_moov"] if fmt == "mp4" else []
    result = subprocess.run(
        [
            "ffmpeg",
            "-loglevel",
            "error",
            "-f",
            "s16le",
            "-ar",
            "16000",
            "-ac",
            "1",
            "-i",
            "pipe:0",
            "-c:a",
            codec,
            *args,
            "-f",
            fmt,
            "pipe:1",
        ],
        input=PCM,
        capture_output=True,
        check=True,
        timeout=10,
    )
    assert len(audio.decode(result.stdout)) == pytest.approx(16000, rel=0.15)


def test_limits(monkeypatch):
    for invalid in (b"", b"bad file", b"#EXTM3U\n#EXTINF:10,\nfile:///bad.wav"):
        with pytest.raises(audio.InvalidAudio):
            audio.decode(invalid)
    with pytest.raises(ValueError):
        audio.encode(b"x", 16000, "mp3")
    monkeypatch.setattr(audio, "MAX_SECONDS", 1)
    with pytest.raises(audio.TooLong):
        audio.decode(audio.encode(PCM * 2, 16000, "wav"))
    monkeypatch.setattr(audio, "MAX_SPEECH_SECONDS", 1)
    with pytest.raises(audio.TooLong):
        audio.encode(PCM * 2, 16000, "wav")
