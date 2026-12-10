-- STT local faster-whisper (Python). Secours : le profil Hugging Face si Python ou faster-whisper manque.
INSERT INTO ai_profiles (id, step, kind, base_url, model, secret_ref, params, fallback_profile_id) VALUES
 ('stt-whisper-local', 'stt', 'local_whisper', NULL, 'small', NULL,
  '{"python":"python","device":"cpu","compute_type":"int8","language":"auto","timeout_s":600}', 'stt-default');
