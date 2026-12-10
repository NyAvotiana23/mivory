# Transcription locale avec faster-whisper (adaptateur STT `local_whisper`).
# Prerequis : pip install faster-whisper
# Usage : python whisper_transcribe.py <audio> <model> <device> <compute_type> <language|auto> [initial_prompt]
# Sortie (stdout) : {"text": ..., "language": ..., "segments": [{"start_ms", "end_ms", "text"}]}
import json
import sys

from faster_whisper import WhisperModel

audio, model_name, device, compute_type, language = sys.argv[1:6]
prompt = sys.argv[6] if len(sys.argv) > 6 and sys.argv[6] else None

model = WhisperModel(model_name, device=device, compute_type=compute_type)
segments, info = model.transcribe(audio, language=None if language == "auto" else language, initial_prompt=prompt)
segs = [{"start_ms": int(s.start * 1000), "end_ms": int(s.end * 1000), "text": s.text.strip()} for s in segments]
sys.stdout.reconfigure(encoding="utf-8")
print(json.dumps({"text": " ".join(s["text"] for s in segs).strip(), "language": info.language, "segments": segs}, ensure_ascii=False))
