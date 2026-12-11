# Changelog

Todas las versiones siguen [Semantic Versioning](https://semver.org/).

## [0.3.0] - 2026-12-11

### Added

- Contratos de persistencia en `sonovia-domain`: identificadores opacos,
  ciclo de vida (`pending`, `synthesizing`, `validated`, `failed`), registros de
  libro/capítulo/fragmento y el trait `AudiobookStore`.
- Crate `sonovia-persistence` con SQLite (`rusqlite` 0.40 y SQLite embebido):
  esquema versionado con `user_version`, libros, capítulos y fragmentos,
  audio por fragmento y reclamación atómica para trabajo concurrente.
- Reanudación real: los fragmentos validados nunca se vuelven a sintetizar; los
  interrumpidos vuelven a `pending` y los fallidos se reintentan mientras queden
  intentos.
- Invalidación automática cuando cambia el texto del capítulo, para no reutilizar
  audio de un origen distinto.
- Caso de uso `render_chapter` con concurrencia acotada, aislamiento de fallos
  por fragmento y reporte de contadores.
- CLI `sonovia render` con JSON `schema_version: 1`, `--store`,
  `--concurrency`, `--max-segment-chars` y `--max-attempts`.
- Configuración de síntesis compartida entre `sonovia tts` y `sonovia render`.
- Código de salida `9` para errores de persistencia y códigos `E_STORE_*`.
- Benchmark de persistencia (`cargo bench -p sonovia-persistence --bench
  persistence`) con tiempo y memoria pico.
- MSRV sin cambios (Rust 1.88); `rusqlite` se fija en 0.40 porque 0.41+ exige
  Rust 1.89.

## [0.2.0] - 2026-12-11

### Added

- Crate `sonovia-document`: importación de EPUB (`rbook`) y PDF
  (`pdf-extract`/`lopdf`) con detección de formato por magic bytes.
- Modelo de capítulos basado en el índice del EPUB y en los marcadores del PDF,
  con respaldo a secciones/páginas y capítulo `Inicio` para los huecos.
- Conversión XHTML a texto con `quick-xml`, conservando párrafos y bloques
  preformateados.
- Casos de uso `inspect_document` y `extract_document_chapter`.
- CLI `sonovia inspect` (JSON `schema_version: 1`) y `sonovia extract`
  (texto plano a stdout o archivo).
- Código de salida `8` para errores de importación y códigos `E_DOC_*`.
- Crate de desarrollo `sonovia-test-support` con fixtures EPUB/PDF generados en
  código.
- MSRV del workspace a Rust 1.88.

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
