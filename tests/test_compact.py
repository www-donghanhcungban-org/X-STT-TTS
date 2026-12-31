"""TinyASR and DongLao adapters against stand-ins for the native libraries."""

import gzip
import itertools
import json
from types import SimpleNamespace as Box

import numpy as np
import pytest

from xspeech import audio, compact, engine, models
from xspeech.compact import Word
from xspeech.config import Settings


def test_cues_follow_sentences_pauses_and_limits():
    words = [
        Word("Chào", 0, 0.2),
        Word("bạn.", 0.3, 0.5),
        Word("Đi", 0.6, 0.7),
        Word("nhé", 2, 2.2),
    ]
    assert list(compact.cues(words, 2.3)) == [
        (0, 0.6, "Chào bạn."),
        (0.6, 1.0, "Đi"),
        (2, 2.3, "nhé"),
    ]
    assert list(compact.cues([], 5)) == []
    long = [Word("nghiêng", i * 0.3, i * 0.3 + 0.2) for i in range(60)]
    found = list(compact.cues(long, 18))
    assert all(len(text) <= 84 and end - start <= 7.3 for start, end, text in found)
    assert " ".join(text for *_, text in found).split() == ["nghiêng"] * 60
    assert all(a[1] <= b[0] for a, b in itertools.pairwise(found))


class Function:
    def __init__(self, call):
        self.call = call

    def __call__(self, *args):
        return self.call(*args)


class Library:
    """Implements the used part of the C API in Python."""

    def __init__(self, version=compact.ABI, language=b"en", status=1):
        self.freed, self.pushed, self.threads = 0, 0, []
        pieces = [
            [{"text": "Xin", "start": 0.1, "end": 0.2}, {"text": " ", "start": 0.2, "end": 0.2}],
            [{"text": "chào.", "start": 0.3, "end": 0.4}],
        ]

        def new(model, name, beam, error, size):
            self.queue = [json.dumps(p).encode() for p in pieces]
            self.language = name
            return 7

        def detect(lid, data, size, names, out, length, score):
            out.value = language
            return status

        for name, call in {
            "tinyasr_version": lambda: version,
            "tinyasr_load": lambda *a: 1 if a[0] else None,
            "tinyasr_set_threads": lambda model, n: self.threads.append(n),
            "tinyasr_file_new": new,
            "tinyasr_file_push": lambda job, data, size: setattr(self, "pushed", size),
            "tinyasr_file_finish": lambda job: None,
            "tinyasr_file_next": lambda job: self.queue.pop(0) if self.queue else None,
            "tinyasr_file_free": lambda job: setattr(self, "freed", self.freed + 1),
            "tinylid_load": lambda *a: 3,
            "tinylid_set_vad": lambda *a: 0,
            "tinylid_detect": detect,
        }.items():
            setattr(self, name, Function(call))


@pytest.fixture
def root(tmp_path):
    for name in (models.TINY_VI, models.TINY_EN, models.TINY_VAD, models.TINY_LID):
        (tmp_path / name).write_bytes(gzip.compress(b"weights"))
    (tmp_path / "libtinyasr.so").touch()
    (tmp_path / models.DONGLAO).touch()
    return tmp_path


def tiny(monkeypatch, root, **options):
    library = Library(**options)
    monkeypatch.setattr(compact.c, "CDLL", lambda path: library)
    return compact.TinyAsr(root / "libtinyasr.so", root, 3), library


def test_transcript_from_timed_words(monkeypatch, root):
    recognizer, library = tiny(monkeypatch, root)
    assert library.threads == [3, 3]
    samples = np.zeros(16000, dtype=np.float32)
    result = engine.Engine.transcribe_tiny(recognizer, samples, "auto")
    assert result.language == "en" and result.text == "Xin chào." and result.duration == 1
    assert [w.word for w in result.words] == ["Xin", "chào."]
    assert [s.text for s in result.segments] == ["Xin chào."]
    assert library.pushed == 16000 and library.freed == 1
    engine.Engine.transcribe_tiny(recognizer, samples, "vi")
    assert library.language == b"vi"


@pytest.mark.parametrize("options", [{"status": 0}, {"status": -1}, {"language": b"fr"}])
def test_unclear_language_is_vietnamese(monkeypatch, root, options):
    assert tiny(monkeypatch, root, **options)[0].detect(np.zeros(10, dtype=np.float32)) == "vi"


def test_native_job_released_on_failure(monkeypatch, root):
    recognizer, library = tiny(monkeypatch, root)
    library.tinyasr_file_next = Function(lambda job: b"not json")
    with pytest.raises(ValueError):
        recognizer.words(np.zeros(10, dtype=np.float32), "vi")
    assert library.freed == 1
    library.tinyasr_file_new = Function(lambda *a: None)
    with pytest.raises(RuntimeError, match="rejected"):
        recognizer.words(np.zeros(10, dtype=np.float32), "vi")


def test_incomplete_installation(monkeypatch, root):
    with pytest.raises(RuntimeError, match="version"):
        tiny(monkeypatch, root, version=9)
    (root / models.TINY_LID).write_bytes(b"damaged")
    with pytest.raises(RuntimeError, match="tinylid"):
        tiny(monkeypatch, root)
    with pytest.raises(RuntimeError, match="build-tinyasr"):
        compact.TinyAsr(root / "absent.so", root, 1)
    with pytest.raises(RuntimeError, match="student"):
        compact.DongLao(root / "absent", 1)


class Runtime:
    def __init__(self, model, threads):
        self.seeds = []

    def synthesize(self, text, voice, seed):
        self.seeds.append(seed)
        done = text != "never" and (text != "retry" or seed == 1)
        return Box(audio=np.array([-2, 0, 2.0]), eos_fired=done, sample_rate=24000)


def test_compact_engine(monkeypatch, root):
    monkeypatch.setattr(compact.c, "CDLL", lambda path: Library())
    modules = {
        "donglaotts_rs": Box(RustTTS=Runtime),
        "donglaotts.voices": Box(voice_ids=lambda: ["bich-tinh"]),
    }
    monkeypatch.setattr(compact.importlib, "import_module", modules.__getitem__)
    settings = Settings.load({"SPEECH_ENGLISH_STT": "tinyasr", "SPEECH_MODELS": str(root)})
    service = engine.Engine(settings)
    assert service.stt_models == ["tinyasr"] and service.voices == ["dl-bich-tinh"]
    pcm, rate = service.donglao.generate("chào", "dl-bich-tinh")
    assert rate == 24000 and list(np.frombuffer(pcm, "<i2")) == [-32767, 0, 32767]
    assert service.speak("chào", "dl-bich-tinh", "wav", 1)[:4] == b"RIFF"
    service.donglao.tts.seeds.clear()
    service.donglao.generate("retry", "dl-bich-tinh")
    assert service.donglao.tts.seeds == [0, 1]
    with pytest.raises(RuntimeError, match="Incomplete"):
        service.speak("never", "dl-bich-tinh", "wav", 1)
    for voice in ("dl-../../secret.npy", "/etc/passwd", "bich-tinh"):
        with pytest.raises(ValueError, match="Voice"):
            service.speak("chào", voice, "wav", 1)
    monkeypatch.setattr(audio, "decode", lambda _: np.zeros(16000, dtype=np.float32))
    assert service.transcribe(b"data", "vi", "tinyasr").text == "Xin chào."


def test_compact_installs_only_its_files(monkeypatch, tmp_path):
    seen = []
    monkeypatch.setenv("SPEECH_PROFILE", "compact")
    monkeypatch.setenv("SPEECH_ENGLISH_STT", "tinyasr")
    monkeypatch.delenv("SPEECH_ZIPFORMER", raising=False)
    monkeypatch.setattr(models, "install", lambda *a: pytest.fail("sherpa bundle"))
    monkeypatch.setattr(models, "install_file", lambda root, name, cache: seen.append(name))
    models.main()
    assert set(seen) == set(models.FILES)
    assert all(url.startswith("https://") for url, _ in models.FILES.values())


def test_single_file_install_checks_digest(monkeypatch, tmp_path):
    cache, target = tmp_path / "cache", tmp_path / "models"
    cache.mkdir()
    (cache / "x.bin").write_bytes(b"abc")
    digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    monkeypatch.setitem(models.FILES, "x.bin", ("https://unused", "0" * 64))
    with pytest.raises(ValueError, match="SHA-256"):
        models.install_file(target, "x.bin", cache)
    assert not list(target.iterdir())
    monkeypatch.setitem(models.FILES, "x.bin", ("https://unused", digest))
    models.install_file(target, "x.bin", cache)
    models.install_file(target, "x.bin", cache)
    assert (target / "x.bin").read_bytes() == b"abc"


def test_quiet_audio_is_raised_and_the_rest_untouched():
    quiet = np.array([0.005, -0.0025], dtype=np.float32)
    raised = compact.louder(quiet)
    assert raised.dtype == np.float32
    assert np.allclose(raised, [0.5, -0.25])
    # One quantisation step must not become full scale noise.
    assert np.abs(compact.louder(np.array([1 / 32768], dtype=np.float32))).max() < 0.004
    for same in (np.array([0.1, -0.4], dtype=np.float32), np.zeros(4, np.float32), np.zeros(0)):
        assert compact.louder(same) is same


def test_transcription_uses_the_raised_audio():
    heard = []
    tiny = Box(
        detect=lambda x: heard.append(float(x.max())) or "vi",
        words=lambda x, _: heard.append(float(x.max())) or [],
    )
    engine.Engine.transcribe_tiny(tiny, np.full(16000, 0.005, dtype=np.float32), "auto")
    assert heard == pytest.approx([0.5, 0.5])
