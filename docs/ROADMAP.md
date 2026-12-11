# Roadmap

El producto se construye por etapas verificables. Cada etapa compila, pasa
`cargo fmt`, `cargo clippy` y `cargo test` antes de avanzar.

## Etapa 1 — Módulo TTS (completada)

- Contratos puros de dominio.
- Normalización para libros y contenido técnico.
- Detección ES/EN y respelling fonético.
- Segmentación por frases.
- Adaptador Edge TTS con timeouts, reintentos y fallback de voz.
- CLI `sonovia tts` con MP3 y metadatos JSON.
- Configuración TOML + entorno + flags.

## Etapa 2 — Importación de libros

- Lectura de PDF y EPUB con librerías Rust.
- Extracción de texto y metadatos (título, autor, idioma).
- Detección y listado de capítulos.
- Perfil de normalización por tipo de libro.
- Sin OCR en esta etapa.

## Etapa 3 — Persistencia y reanudación

- SQLite para libros, capítulos y fragmentos.
- Estado por fragmento: pendiente, sintetizando, validado, fallido.
- Reanudación sin volver a sintetizar fragmentos ya validados.
- Concurrencia configurable y persistencia incremental.
- Benchmarks de memoria y tiempo en CPU.

## Etapa 4 — Ensamblado y reproducción

- Unión de fragmentos MP3 con FFmpeg.
- Capítulos como archivos independientes y manifiesto.
- Reproducción local y marcas de posición.
- Verificación de duración y fronteras.

## Etapa 5 — Interfaz

- App de escritorio con Tauri.
- Importar, listar capítulos, generar y reproducir.
- Progreso, errores y reanudación visibles.

## Fuera de alcance por ahora

- OCR de libros escaneados.
- Traducción automática.
- Sincronización en la nube.
- Microservicios o despliegue distribuido.
- Motores TTS locales (Piper/Kokoro) como obligatorios; la arquitectura ya los
  permite.
