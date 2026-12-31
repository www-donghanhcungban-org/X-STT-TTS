"""Every environment variable the service reads, validated once at startup."""

import os
from collections.abc import Mapping
from pathlib import Path
from typing import Annotated, Literal, Self

from pydantic import BaseModel, BeforeValidator, ConfigDict, Field, SecretStr, model_validator

Profile = Literal["bilingual", "vi-cpu", "compact"]
# Compose passes an unset optional variable as an empty string.
Unset = BeforeValidator(lambda value: value or None)


class Settings(BaseModel):
    # Validation errors name the variable. They must never echo its value.
    model_config = ConfigDict(frozen=True, extra="ignore", hide_input_in_errors=True)

    api_key: Annotated[SecretStr | None, Unset] = Field(None, alias="SPEECH_API_KEY")
    host: str = Field("127.0.0.1", alias="SPEECH_HOST", min_length=1)
    port: int = Field(8766, alias="SPEECH_PORT", ge=1, le=65535)
    drain_seconds: int = Field(60, alias="SPEECH_DRAIN_SECONDS", ge=1, le=600)
    rate_per_minute: int = Field(120, alias="SPEECH_RATE_PER_MINUTE", ge=1, le=100_000)
    queue: int = Field(4, alias="SPEECH_QUEUE", ge=0, le=64)
    queue_seconds: int = Field(10, alias="SPEECH_QUEUE_SECONDS", ge=1, le=60)
    profile: Profile = Field("compact", alias="SPEECH_PROFILE")
    # Unset means Whisper in the compact profile. Other profiles do not use it.
    english_stt: Annotated[Literal["tinyasr", "whisper"] | None, Unset] = Field(
        None, alias="SPEECH_ENGLISH_STT"
    )
    zipformer: Literal["0", "1"] = Field("0", alias="SPEECH_ZIPFORMER")
    threads: int = Field(2, alias="SPEECH_THREADS", ge=1, le=32)
    device: Literal["cpu", "cuda"] = Field("cpu", alias="SPEECH_DEVICE")
    models: Path = Field(Path("models"), alias="SPEECH_MODELS")
    bundles: Annotated[Path | None, Unset] = Field(None, alias="SPEECH_BUNDLES")
    ct2_dir: Annotated[Path | None, Unset] = Field(None, alias="SPEECH_CT2_DIR")
    tinyasr_lib: Annotated[Path | None, Unset] = Field(None, alias="SPEECH_TINYASR_LIB")
    vieneu_url: Annotated[str | None, Unset] = Field(None, alias="VIENEU_URL")
    vieneu_key: Annotated[SecretStr | None, Unset] = Field(None, alias="VIENEU_API_KEY")

    @model_validator(mode="after")
    def check(self) -> Self:
        if self.api_key is not None:
            key = self.api_key.get_secret_value()
            if len(key) < 24 or not key.isascii() or not key.isprintable() or " " in key:
                raise ValueError("SPEECH_API_KEY must contain at least 24 visible ASCII characters")
        if self.profile == "vi-cpu" and self.zipformer != "1":
            raise ValueError("SPEECH_PROFILE=vi-cpu requires SPEECH_ZIPFORMER=1")
        if self.profile == "compact" and self.zipformer == "1":
            raise ValueError("SPEECH_ZIPFORMER=1 needs SPEECH_PROFILE=bilingual or vi-cpu")
        if self.profile != "compact" and self.english_stt == "whisper":
            raise ValueError("SPEECH_ENGLISH_STT=whisper needs SPEECH_PROFILE=compact")
        if self.profile != "bilingual" and (self.ct2_dir or self.device != "cpu"):
            raise ValueError("SPEECH_CT2_DIR and SPEECH_DEVICE need SPEECH_PROFILE=bilingual")
        if self.vieneu_url and not self.vieneu_key:
            raise ValueError("VIENEU_API_KEY is required with VIENEU_URL")
        return self

    @property
    def whisper_for_english(self) -> bool:
        return self.profile == "compact" and self.english_stt != "tinyasr"

    @classmethod
    def load(cls, environ: Mapping[str, str] | None = None) -> Self:
        source = os.environ if environ is None else environ
        names = {str(field.alias) for field in cls.model_fields.values()}
        return cls.model_validate({k: v for k, v in source.items() if k in names})
