"""Write docs/openapi.json from the code. --check fails when the committed file is stale."""

import json
import secrets
import sys
from pathlib import Path

from xspeech.api import create_app
from xspeech.config import Settings

TARGET = Path(__file__).parent.parent / "docs" / "openapi.json"


def render() -> str:
    settings = Settings.load({"SPEECH_API_KEY": secrets.token_hex(16)})
    return json.dumps(create_app(settings=settings).openapi(), ensure_ascii=False, indent=2) + "\n"


def main() -> None:
    text = render()
    if "--check" in sys.argv[1:]:
        if not TARGET.is_file() or TARGET.read_text(encoding="utf-8") != text:
            sys.exit("docs/openapi.json is stale. Run python -m scripts.export_openapi")
        return
    TARGET.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
