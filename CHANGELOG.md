# Changelog

Todas las versiones siguen [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.11.1] - 2026-12-14

### Fixed

- El panel de capítulos vuelve a ofrecer todos los capítulos del documento,
  aunque todavía no se hayan renderizado. La vista del libro se completa con el
  índice del archivo de origen sin tocar los capítulos ya guardados ni su orden;
  si el archivo se movió o se borró, se conservan los capítulos con audio y se
  registra un aviso.

## [0.11.0] - 2026-12-14

### Added

- Nueva interfaz basada en el diseño de referencia: cabecera con selector de
  voz, biblioteca de cristal, libro en 3D con portada, panel de capítulos,
  reproductor con disco y una onda que sigue el volumen real del audio.
- Panel **Apariencia** con los 28 temas del diseño, colores propios, efecto de
  partículas, personaje, portada y fondo personalizados, desenfoque, opacidad,
  redondeo, refracción líquida, inclinación del libro y restablecimiento. Las
  preferencias se guardan en `localStorage` (`sonovia-ui`) y sobreviven a la
  recarga.
- Botones **Anterior** y **Siguiente** en el reproductor: Anterior reinicia el
  capítulo si han pasado más de cinco segundos o salta al capítulo anterior con
  audio; Siguiente salta al próximo capítulo con audio. Ambos se deshabilitan
  cuando no hay destino.
- Ventana **Cómo se genera la voz**, abierta desde el disco del reproductor:
  muestra el texto, los fonemas, la entonación, el espectrograma y la onda de
  una frase de ejemplo construida con el título real del capítulo. Es una
  simulación ilustrativa y no produce audio.
- Tipografías empaquetadas con `@fontsource` para funcionar sin conexión y sin
  Google Fonts: Bricolage Grotesque, Figtree, JetBrains Mono, Cinzel, Rajdhani,
  Roboto Slab y UnifrakturCook.
- `siriwave` 2.4.0 (MIT) para la onda del reproductor.

### Changed

- El control de reproducción usa iconos y conserva su etiqueta accesible.
- `renderTime` actualiza la variable `--p` del control de posición, como el
  diseño de referencia.
- El estado `playing` se refleja con `data-playing` en `<html>` y `<body>` para
  activar las animaciones del disco y del libro.
- Las pruebas de Playwright cubren el tema persistido, el panel Apariencia, la
  ventana de voz, la onda al reproducir, el movimiento reducido y la ventana de
  720 × 520 px.

## [0.10.0] - 2026-12-13

### Changed

- Sonovia pasa a distribuirse bajo **GPL-3.0-or-later** (antes MIT). El motor
  de voz sin conexión enlaza espeak-ng (GPLv3), así que la build normal lo
  incluye y el proyecto completo adopta la misma licencia. Las versiones hasta
  la 0.9.0 siguen siendo MIT para quien ya las recibió.
- El motor local (`local`) pasa a estar activado por defecto en la CLI y en la
  app de escritorio. `--no-default-features` sigue permitiendo una build sin
  él, que responde `E_CONFIG` si se pide `--engine local`.
- Se añaden `LICENSE`, `THIRD_PARTY_LICENSES.md`, `licenses/` (Apache-2.0,
  LGPL-3.0 y CC BY 4.0) y `docs/LICENSING.md` con la política y las
  obligaciones de redistribución.

### Added

- Sección «Licencias de terceros» en el pie de la app: licencia del proyecto,
  las dos voces locales (`es_MX-claude-high`, Apache-2.0;
  `en_US-libritts_r-medium`, CC BY 4.0), sherpa-onnx, espeak-ng y LAME.
- `docs/WORKFLOW.md` con los requisitos y el flujo completo: compilar el núcleo
  y la CLI, descargar los modelos, ejecutar la app, usar el CLI y probar.
- CI: prueba la CLI con `--no-default-features` para mantener honesta la ruta
  sin motor local; la app de escritorio se compila y prueba con el motor local
  por defecto en Linux y Windows.
- La app descarga las voces sin conexión al activarlas: muestra el tamaño y el
  avance por fase, permite cancelar y verifica tamaño y SHA-256 antes de
  instalar. Una descarga incompleta o cancelada nunca queda como válida y el
  motor no cambia de voz por su cuenta.
- Crate `sonovia-models`: catálogo de modelos, descarga con progreso y
  cancelación, verificación SHA-256, extracción segura de `.tar.bz2` e
  instalación atómica.
- Terminar un capítulo empezado con otra voz, sin mezclar motores: la app
  ofrece «Terminar con la voz anterior» (sintetiza solo los fragmentos que
  faltan y conserva el audio) o «Rehacer completo» (borra fragmentos, perfil y
  marca de ese capítulo y lo genera entero con la voz actual). Cancelar no
  cambia nada.
- `RenderMode` (`current`, `finish`, `restart`) en `sonovia-application` y
  `reset_chapter` transaccional en `AudiobookStore`.
- Un único render simultáneo entre ventanas: el segundo comando responde
  `E_RENDER_BUSY` sin tocar la base.
- ADR `0011-chapter-completion.md`, con el flujo en `docs/WORKFLOW.md` y
  `docs/GUI.md`.

### Fixed

- `tauri.conf.json` vuelve a coincidir con la versión del proyecto y declara la
  licencia correcta.

### Version

- Versión del workspace y del escritorio a `0.10.0`.

## [0.9.0] - 2026-12-12

### Added

- Esquema de base de datos v4: perfil de render por capítulo (`render_engine`,
  `render_voice_es`, `render_voice_en`), motor y voz por fragmento, y tabla
  `settings`. Las bases v1–v3 se migran al abrirlas sin reescribir el audio ya
  generado; un `NULL` significa «Edge heredado».
- `EngineChoice` (`edge` | `local`) y `SettingsStore`: la elección de motor se
  guarda junto a la biblioteca, `edge` es el valor por defecto y un valor
  desconocido se reporta como `E_STORE_CORRUPT` en vez de caer a Edge en
  silencio.
- Motor de voz sin conexión (`LocalTtsEngine`) detrás de la feature `local`,
  apagada por defecto para no enlazar espeak-ng en la compilación normal:
  carga perezosa de un solo modelo a la vez, MP3 mono de 22,05 kHz y 96 kbps
  por fragmento, y duración tomada de las muestras. Un modelo ausente se
  reporta como `E_LOCAL_MODEL`; el motor nunca cambia a Edge por su cuenta.
- Perfil de render por capítulo: el primer render guarda el motor y las dos
  voces, cada fragmento registra con qué motor y voz se generó, y un render
  posterior con otro motor u otra voz falla con `E_RENDER_PROFILE` antes de
  tocar el motor. Un capítulo ya completo conserva su audio aunque se pida el
  otro motor; un capítulo sin perfil y con audio (anterior al esquema v4) se
  lee como Edge.
- Los fragmentos se agrupan por idioma antes de sintetizar, así el motor local
  carga el modelo de inglés una vez por capítulo en lugar de una vez por
  fragmento, y el render local usa un solo fragmento a la vez.
- Selector `Voz` en el escritorio: `En línea (Edge)` o `Sin conexión (CPU)`.
  La elección se guarda entre sesiones, se bloquea mientras hay una operación
  en curso y cada capítulo muestra el motor y las voces con que se generó.
- `sonovia tts --engine edge|local` y `--local-models` (o
  `SONOVIA_LOCAL_MODELS`). Al elegir un motor se aplican sus voces, formato y
  prosodia; un valor que ese motor no puede cumplir se rechaza en vez de
  ignorarse.

### Changed

- Concurrencia del render por defecto de 2 a 4, medida con Edge real: la
  mediana baja de 407,6 s a 129,9 s en un capítulo de 26 fragmentos sin
  aumentar reintentos. Ver ADR `0009-render-concurrency.md`.
- Elegir sin conexión sin los modelos falla con `E_LOCAL_MODEL` (nombra el
  archivo que falta), conserva el motor anterior y no guarda la elección. Una
  compilación sin la feature `local` responde `E_CONFIG`.
- Versión del workspace y del escritorio a `0.9.0`.

## [0.8.0] - 2026-12-12

### Added

- Agrupación de capítulos de PDF por cantidad de texto: objetivo de 30.000
  caracteres (~30 minutos de audio).
- Medición de las páginas al abrir el PDF, sin contar figuras, portadas ni
  páginas vacías como capítulos.
- Fusión de entradas cortas del índice con el capítulo siguiente y respaldo de
  15 páginas por capítulo cuando una página no se puede medir.
- ADR `0008-pdf-chapter-sizing.md`.

### Changed

- Un PDF de 180 páginas pasa de 180 capítulos a unos 10; uno de 460 pasa de 460
  a unos 25.
- `inspect` extrae el texto de todas las páginas para decidir los cortes;
  extraer un capítulo sigue leyendo solo su rango.
- Versión del workspace y del escritorio a `0.8.0`.

## [0.7.0] - 2026-12-12

### Added

- `Mp3Assembler`: ensamblado nativo de capítulos en Rust que une las tramas
  MPEG Layer III y calcula la duración desde las cabeceras.
- `AudioError::Format` (`E_AUDIO_FORMAT`) para fragmentos que no son un MP3
  válido, con el índice y el desplazamiento del problema.
- Utilidades `sonovia-test-support::mp3_frames` y `mp3_duration_ms` para probar
  el ensamblado con audio determinista.
- ADR `0007-native-mp3-assembly.md`.

### Changed

- La CLI y la app de escritorio usan `Mp3Assembler`; ya no invocan `ffmpeg` ni
  `ffprobe`.
- La duración medida del manifiesto sale de las tramas unidas, no de una sonda
  externa.
- El DEB deja de declarar `ffmpeg`; solo mantiene los plugins de GStreamer.
- La interfaz ya no menciona FFmpeg al ensamblar.
- Versión del workspace y del escritorio a `0.7.0`.

### Removed

- `FfmpegAudio`, las variables `SONOVIA_FFMPEG`/`SONOVIA_FFPROBE` y los
  *examples* de binarios falsos.
- `AudioError::Unavailable`, `AudioError::Process` y `AudioError::Probe`, que
  solo existían por los procesos externos.

## [0.6.0] - 2026-12-11

### Added

- Soporte multiplataforma para Linux (Ubuntu, Debian, Fedora, openSUSE, Arch) y
  Windows 10/11 x86_64 con el mismo frontend y backend.
- `sonovia_application::paths::canonicalize`: rutas canónicas sin el prefijo
  verbatim de Windows, portables en SQLite y en la interfaz.
- Lista `concat` de FFmpeg con separadores `/` para unidades, UNC y rutas
  verbatim; conserva barras invertidas legítimas en nombres Unix.
- Pruebas de proceso de audio con *examples* de Cargo, ejecutables en Linux y
  Windows sin scripts de shell.
- Icono `icon.ico` para recursos e instaladores de Windows.
- Instaladores DEB, RPM, AppImage, NSIS y MSI; el AppImage incluye GStreamer y
  el DEB declara FFmpeg y los plugins de MP3.
- CI con matrices Linux + Windows para el núcleo y el shell Tauri, job de
  empaquetado en Pull Requests y workflow de release por tag con *draft
  release*.
- ADR `0006-multiplatform.md`.

### Changed

- La configuración de empaquetado Tauri activa los bundles y añade metadatos,
  dependencias Linux y bootstrapper de WebView2.
- Los artefactos Linux se compilan en Ubuntu 22.04 para conservar glibc 2.35.
- Versión del workspace y del escritorio a `0.6.0`.

### Pending

- Flatpak, firma de código y pruebas manuales en Windows.

## [0.5.0] - 2026-12-11

### Added

- App de escritorio Tauri 2 (`apps/desktop`) con frontend TypeScript + Vite sin
  framework: importar, listar, renderizar capítulos, ensamblar, reproducir y
  reanudar.
- Caso de uso `render_document_chapter` compartido por CLI y GUI.
- Módulo `player` en `sonovia-application`: vista de biblioteca, playlist desde
  el manifiesto, validación de nombres de archivo, directorio estable por libro
  y lectura/escritura de marcas de reanudación.
- `LibraryStore::books()` para listar la biblioteca ya renderizada.
- Esquema SQLite v3: `playback_positions.position_ms`; migración v2→v3 que
  convierte fragmento + offset a tiempo de capítulo.
- Comandos Tauri para biblioteca, importación, render, ensamblado y marcas; el
  protocolo `asset` autoriza solo los archivos de capítulo existentes.
- Pruebas Rust de playlist, rutas seguras, manifiesto ajeno, migración v2→v3 y
  listado de biblioteca.
- Vitest para la lógica del reproductor y Playwright para los flujos completos
  con un backend en memoria cargado solo en desarrollo.
- Jobs de CI para compilar y probar el shell Tauri y el frontend.
- ADR `0005-desktop-player.md`.

### Changed

- `PlaybackPosition` pasa de `fragment_index`/`offset_ms` a `position_ms`.
- `sonovia progress` usa `--position-ms`; el JSON emite `position_ms`. Es un
  cambio incompatible en una versión 0.x.
- Versión del workspace a `0.5.0`.

## [0.4.0] - 2026-12-11

### Added

- Contratos de ensamblado en `sonovia-domain`: `AudioFragment`,
  `AssembledAudio`, `AudioAssembler` y `AudioError` con códigos `E_AUDIO_*`.
- Contratos de lectura y reproducción: `LibraryStore` (`ChapterMeta`) y
  `PlaybackStore` (`PlaybackPosition`).
- Crate `sonovia-audio`: adaptador `FfmpegAudio` que invoca `ffmpeg` y `ffprobe`
  como procesos externos, sin shell, con directorio temporal, lista `concat`,
  `-c copy` y medición real de duración.
- Caso de uso `assemble_book`: un MP3 independiente por capítulo y
  `manifest.json` (`schema_version: 1`) con duraciones esperada y medida,
  diferencia, tolerancia y capítulos omitidos.
- Capítulos con fragmentos pendientes o fallidos se omiten y se reportan en el
  manifiesto sin abortar el resto.
- Esquema SQLite v2 con `playback_positions`; migración automática desde v1 sin
  perder filas.
- CLI `sonovia assemble` y `sonovia progress` (mostrar, guardar y borrar la
  marca de reanudación), con salida JSON versionada.
- Códigos de salida `10` (audio) y `11` (ensamblado o libro no renderizado).
- `FakeAudioAssembler` en `sonovia-test-support` y pruebas de integración del
  ensamblado, la migración y las posiciones.
- Prueba de integración real con FFmpeg, marcada como `ignored` para no exigirla
  en cada `cargo test`.
- ADR `0004-audio-assembly.md`.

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
