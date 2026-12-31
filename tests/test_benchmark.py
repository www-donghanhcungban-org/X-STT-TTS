import httpx
import pytest

from scripts.benchmark import evaluate


@pytest.mark.parametrize(("reference", "wer"), [("Xin chào bạn", 0.3333), ("", None)])
def test_only_score_labeled_rows(tmp_path, reference, wer):
    (tmp_path / "a.wav").write_bytes(b"a")
    path = tmp_path / "labels.csv"
    path.write_text(
        f"file,language,reference\na.wav,vi,{reference}\na.wav,vi,\nmissing.wav,en,Hello\n",
        encoding="utf8",
    )

    def reply(request):
        assert b"zipformer-vi" in request.content
        return httpx.Response(200, json={"duration": 2, "text": "Xin chào"})

    with httpx.Client(transport=httpx.MockTransport(reply), base_url="http://localhost") as client:
        result = evaluate(client, path, "zipformer-vi", "vi")
    assert result["wer"] == wer and result["labeled"] == int(bool(reference))
    assert result["n"] == 2 and result["audio_s"] == 4
