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

## Etapa 2 — Importación de libros (completada)

- Lectura de PDF y EPUB con librerías Rust (`rbook`, `pdf-extract`/`lopdf`).
- Extracción de texto y metadatos (título, autor, idioma, editorial).
- Detección y listado de capítulos:
  - EPUB: índice NCX/EPUB 3, con respaldo por documento de lectura.
  - PDF: marcadores, con respaldo por página.
- Extracción de un capítulo como texto plano.
- CLI `sonovia inspect` (JSON versionado) y `sonovia extract` (texto).
- Sin OCR en esta etapa; documentos cifrados se rechazan.

## Etapa 3 — Persistencia y reanudación (completada)

- SQLite para libros, capítulos y fragmentos, con esquema versionado.
- Estado por fragmento: pendiente, sintetizando, validado, fallido.
- Reanudación sin volver a sintetizar fragmentos ya validados.
- Concurrencia configurable y persistencia incremental.
- Benchmarks de memoria y tiempo en CPU
  (`cargo bench -p sonovia-persistence --bench persistence`).
- CLI `sonovia render` con salida JSON versionada.

## Etapa 4 — Ensamblado y marcas de posición (completada)

- Unión de fragmentos MP3 con FFmpeg externo (`-c copy`).
- Capítulos como archivos independientes y `manifest.json` versionado.
- Verificación de duración (esperada frente a medida) con tolerancia
  configurable.
- Capítulos incompletos omitidos y reportados sin abortar el resto.
- Marcas de posición por capítulo en SQLite (esquema v2).
- CLI `sonovia assemble` y `sonovia progress`.
- La reproducción en sí queda para la Etapa 5.

## Etapa 5 — Interfaz y reproducción (completada)

- App de escritorio con Tauri 2 y frontend TypeScript + Vite sin framework.
- Importar un EPUB/PDF, ver su índice y renderizar capítulos desde la GUI.
- Listar la biblioteca ya renderizada y ensamblar el audiolibro con FFmpeg.
- Reproductor `<audio>` por capítulo con progreso, pausa y reanudación.
- Posición persistida como tiempo dentro del MP3 del capítulo (esquema v3).
- Errores y estados visibles; sin `unwrap` en rutas normales.
- Pruebas Rust de playlist, rutas del manifiesto y migración v2→v3.
- Pruebas de interfaz con Vitest y Playwright sobre un backend en memoria.

## Etapa 6 — Soporte multiplataforma y distribución (completada)

- Auditoría de dependencias y código que impedían compilar o funcionar fuera de
  Linux.
- Rutas canónicas sin prefijo verbatim de Windows, guardadas de forma portable.
- Lista `concat` de FFmpeg con separadores `/` para unidades, UNC y rutas
  verbatim de Windows.
- Pruebas de proceso de audio multiplataforma con *examples* de Cargo.
- Icono `icon.ico` y configuración de empaquetado Windows.
- CI con matrices Linux + Windows para el núcleo y el shell Tauri.
- Construcción de DEB, RPM, AppImage, NSIS y MSI en cada Pull Request.
- Workflow de release por tag que repite pruebas y crea un *draft release* con
  los cinco instaladores.
- ADR `0006-multiplatform.md` con las diferencias WebKitGTK/WebView2, GStreamer
  y la estrategia de Flatpak.

## Etapa 7 — Ensamblado nativo (completada)

- `Mp3Assembler` en Rust puro: une tramas MPEG Layer III y calcula la duración
  sin `ffmpeg` ni `ffprobe`.
- Validación completa de los fragmentos antes de escribir y errores tipados
  (`E_AUDIO_FORMAT`).
- Eliminación de la dependencia `ffmpeg` del DEB y de las variables
  `SONOVIA_FFMPEG`/`SONOVIA_FFPROBE`.
- Instaladores de Windows y AppImage funcionan sin instalar nada aparte.
- Pruebas con fragmentos MP3 generados en código y verificación con audio real
  de Edge TTS.
- ADR `0007-native-mp3-assembly.md`.

## Etapa 8 — Capítulos de PDF por cantidad de texto (completada)

- Medición del texto de cada página al abrir el PDF.
- Objetivo de ~30.000 caracteres por capítulo (~30 minutos de audio).
- Fusión de entradas cortas del índice y agrupación de páginas sin índice.
- Respaldo de 15 páginas por capítulo si una página no se puede medir.
- Pruebas con PDFs densos y verificación sobre PDFs reales de 180, 285 y 460
  páginas.
- ADR `0008-pdf-chapter-sizing.md`.

## Etapa 9 — Optimización del render (en curso)

- Medición del render con 26 fragmentos y el motor Edge real: tiempo total,
  percentiles por llamada, reintentos y tiempo fuera de red.
- Concurrencia por defecto de 2 a 4; 6 y 8 se descartaron por subir los
  reintentos y el p50 por fragmento.
- ADR `0009-render-concurrency.md`.
- Pendiente: comprobar el paralelismo real, el coste de la conexión, los
  timeouts, el reintento explícito de fragmentos agotados y la reproducción
  mientras se renderiza.

## Etapa 10 — Voz sin conexión y descarga de modelos (completada)

- Motor local opcional (`--engine local`, `local` activado por defecto) con dos
  voces Piper: `es_MX-claude-high` y `en_US-libritts_r-medium`.
- Un solo modelo en memoria, carga perezosa y dos hilos; nunca cambia a Edge ni
  mezcla motores dentro de un capítulo.
- Selector de voz en la app que persiste la elección y avisa del envío de texto
  a Edge solo cuando ese motor está activo.
- Crate `sonovia-models`: descarga con progreso y cancelación, verificación de
  tamaño y SHA-256, extracción segura e instalación atómica.
- Descarga desde la app con tamaño, avance por fase y reintento; una descarga
  cancelada o incompleta nunca queda como válida.
- Atribución de licencias en la app y en `THIRD_PARTY_LICENSES.md`.
- ADR `0010-offline-model-download.md`.

## Etapa 11 — Terminar o rehacer un capítulo (completada)

- Un capítulo empezado con otra voz ya no queda bloqueado: la app ofrece
  `Terminar con la voz anterior` (solo fragmentos pendientes, sin borrar audio)
  o `Rehacer completo` (borra fragmentos, perfil y marca de ese capítulo).
- `RenderMode` (`current`, `finish`, `restart`) en la capa de aplicación; el
  CLI mantiene `current`.
- `reset_chapter` transaccional en el almacén; ningún otro capítulo cambia.
- Un único render a la vez entre ventanas (`E_RENDER_BUSY`).
- ADR `0011-chapter-completion.md`.

## Fuera de alcance por ahora

- OCR de libros escaneados.
- Traducción automática.
- Sincronización en la nube.
- Microservicios o despliegue distribuido.
- Motores TTS locales (Piper/Kokoro) como obligatorios; la arquitectura ya los
  permite.
- Flatpak: requiere manifiesto, runtime y acceso a archivos por portales.
- Firma de código y notarización de los instaladores.
- macOS.

