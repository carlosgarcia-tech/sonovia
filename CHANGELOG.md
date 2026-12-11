# Changelog

Todas las versiones siguen [Semantic Versioning](https://semver.org/).

## [0.1.0] - 2026-12-11

### Added

- Workspace Rust con `domain`, `text_processor`, `tts_engine`, `application` y CLI.
- Contratos TTS puros: `TtsEngine`, `TtsOptions`, `AudioOutput`, `BoundaryEvent`
  y `TtsError` con códigos estables.
- Perfiles de texto `book` y `technical`, detección ES/EN, respelling Spanglish
  y segmentación por frases.
- Adaptador Edge TTS con timeouts, reintentos con backoff y errores tipados.
- Caso de uso de síntesis con selección de voz y fallback a la voz española.
- CLI `sonovia tts` con audio por stdout/archivo y metadatos JSON versionados.
- Configuración TOML, variables de entorno y flags de CLI.
