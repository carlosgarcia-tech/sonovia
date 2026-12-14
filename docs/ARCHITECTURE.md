# Arquitectura de Sonovia

Sonovia es un **monolito modular** en Rust. Cada módulo tiene una
responsabilidad y una dirección de dependencia clara; no hay microservicios, no
hay llamadas entre procesos internos y no se crean módulos vacíos "por si
acaso".

## Dependencias entre módulos

```
apps/cli
 ├── sonovia-application
 │    ├── sonovia-document
 │    │    └── sonovia-domain
 │    ├── sonovia-text
 │    │    └── sonovia-domain
 │    └── sonovia-domain
 ├── sonovia-tts
 │    └── sonovia-domain
 ├── sonovia-persistence
 │    └── sonovia-domain
 └── sonovia-audio
      └── sonovia-domain

apps/desktop/src-tauri   (workspace propio, excluido del raíz)
 ├── sonovia-application
 ├── sonovia-audio
 ├── sonovia-models
 ├── sonovia-persistence
 ├── sonovia-tts
 └── sonovia-domain
```

`sonovia-test-support` solo existe como dependencia de desarrollo: construye
fixtures EPUB/PDF, un motor TTS falso y un ensamblador falso en código, y nunca
se enlaza en binarios de producción.

Reglas que se cumplen:

- `sonovia-domain` no depende de nada de infraestructura.
- `sonovia-text` solo depende del dominio y de librerías puras (`regex`,
  `unicode-normalization`).
- `sonovia-document` es el **único** crate que conoce `rbook`, `pdf-extract`,
  `lopdf` y `quick-xml`.
- `sonovia-tts` es el **único** crate que conoce `edge-tts-rust`.
- `sonovia-persistence` es el **único** crate que conoce SQL y `rusqlite`.
- `sonovia-audio` es el **único** crate que conoce el formato MP3 y su
  ensamblado.
- `sonovia-models` es el **único** crate que conoce la descarga, verificación e
  instalación de las voces; no depende de ningún otro crate de Sonovia y solo
  lo usa el escritorio.
- `sonovia-application` orquesta texto, documentos, un `TtsEngine` inyectado y
  un `AudiobookStore` inyectado.
- `apps/cli` compone todo; no contiene reglas de negocio.
- `apps/desktop/src-tauri` es un shell fino: valida rutas, invoca los casos de
  uso y expone IPC. Su workspace es independiente para no exigir GTK/WebKit al
  resto del proyecto.
- No hay ciclos.

## Crates

### `sonovia-domain`

Contratos puros:

- `TtsEngine`: `synthesize`, nombre del motor y lenguajes soportados.
- `TtsOptions`: voz, formato, prosodia y granularidad de fronteras.
- `AudioOutput`: bytes de audio + `BoundaryEvent`.
- `AudioFormat`: perfiles MP3 con nombre estable de configuración y nombre
  Edge.
- `Language`, `TextProfile`.
- `TtsError`: error tipado con `code()` estable y `is_retryable()`.
- `DocumentFormat`, `DocumentMetadata`, `ChapterSummary`, `DocumentOutline` y
  `ChapterContent`.
- `DocumentError`: error tipado con códigos estables (`E_DOC_*`).
- Persistencia: `AudiobookStore`, identificadores opacos (`BookId`,
  `ChapterId`, `FragmentId`), `FragmentState`, registros, `RenderProfile`
  (motor y voces con los que empezó un capítulo) y `StoreError` con códigos
  estables (`E_STORE_*`).
- Lectura y reproducción: `LibraryStore` (`ChapterMeta`, listado de libros),
  `PlaybackStore` (`PlaybackPosition { position_ms }`) y `AudioAssembler`
  (`AudioFragment`, `AssembledAudio`).
- `AudioError` con códigos estables (`E_AUDIO_*`).

### `sonovia-text`

- `BookTextNormalizer`: conserva prosa, puntuación, referencias y letras
  repetidas.
- `TechnicalTextNormalizer`: elimina decoración Markdown y conserva código,
  identificadores y terminología.
- **No** aplica reglas de WhatsApp (`xq → porque`, `jajaja`, abreviaturas de
  chat). Un libro no es un chat.
- Detección heurística ES/EN con umbral configurable y palabras ambiguas que no
  votan.
- Respelling fonético para la voz española:
  - `Full`: léxico curado + `sh → ch` genérico (perfil `book`).
  - `LexiconOnly`: solo léxico curado (perfil `technical`).
  - `Off`.
- `TextSegmenter`: corta por frase, luego cláusula, luego espacio, y solo parte
  una palabra si supera el límite. Índices estables para reanudar en el futuro.

### `sonovia-document`

- `inspect`: metadatos y lista de capítulos sin extraer todo el texto.
- `extract_chapter`: extrae solo el capítulo pedido, índice base 1.
- Detección de formato por magic bytes, con extensión como respaldo.
- EPUB con `rbook`: índice NCX/EPUB 3 mapeado a la secuencia de lectura;
  entradas duplicadas se fusionan; sin índice se usa un capítulo por documento.
- PDF con `pdf-extract`/`lopdf`: los cortes se deciden por cantidad de texto.
  Se miden las páginas al abrir el documento, las entradas de marcadores más
  cortas se agrupan con la siguiente y, sin marcadores, las páginas se agrupan
  hasta unos 30.000 caracteres. Extraer un capítulo lee solo su rango.
- XHTML a texto con `quick-xml`: bloques como párrafos, `<pre>` con sangría,
  `<script>`/`<style>` descartados.
- Sin OCR. Documentos cifrados se rechazan con error tipado.

### `sonovia-tts`

- `EdgeTtsEngine`: adaptador perezoso sobre `edge-tts-rust`; mapea cada error a
  `TtsError` y aplica un timeout duro por petición.
- `EdgeConfig` y `RetryConfig`: validados en construcción.
- `RetryingEngine`: decorador con backoff exponencial acotado. Solo reintenta
  `Network`, `Timeout` y `Synthesis`; nunca configuración, texto vacío o I/O.

### `sonovia-persistence`

- `SqliteStore`: implementación de `AudiobookStore` sobre SQLite con
  `rusqlite` y SQLite embebido (`bundled`), sin dependencia del sistema.
- Una conexión detrás de un `Mutex` con WAL. SQLite serializa escrituras de
  todos modos; la concurrencia real vive en las llamadas de red.
- Esquema versionado con `user_version`; un esquema más nuevo se rechaza.
- `upsert_book`/`upsert_chapter` idempotentes por ruta e índice.
- `sync_fragments` conserva los fragmentos validados y reutiliza sus índices.
- `claim_fragment` es un `UPDATE` condicional: solo toma fragmentos `pending` o
  `failed` con intentos disponibles, seguro ante varios procesos.
- `reset_interrupted` devuelve a `pending` lo que quedó `synthesizing` tras un
  corte.
- Guarda el audio y la duración del fragmento validado para reanudar sin red.
- Esquema v2 añade `playback_positions` (una marca por capítulo); las bases v1
  se migran al abrirse sin perder filas.
- Esquema v3 cambia la marca a `position_ms` (tiempo dentro del MP3 del
  capítulo); la migración v2→v3 suma las duraciones de los fragmentos previos y
  su offset, y reinicia a 0 solo cuando falta una duración.
- Esquema v4 añade `render_engine`, `render_voice_es` y `render_voice_en` a cada
  capítulo; el perfil impide mezclar motores y voces en un capítulo. Un
  capítulo con audio anterior a v4 se lee como Edge sin voces registradas.
- `reset_chapter` borra en una transacción los fragmentos, el perfil y la marca
  de un capítulo; es la única operación que descarta audio y solo la usa el
  modo `restart`.
- `LibraryStore` expone búsqueda por ruta, listado de libros y capítulos sin
  cargar su texto.

### `sonovia-audio`

- `Mp3Assembler`: une las tramas MPEG Layer III de cada fragmento y calcula la
  duración sumando las muestras que declara cada cabecera.
- Antes de escribir, valida todos los fragmentos para que uno inválido no deje
  un capítulo a medias; descarta etiquetas ID3v2 e ID3v1.
- Rechaza cabeceras que no se pueden enmarcar (versión reservada, otra capa,
  bitrate libre o inválido, frecuencia inválida) con `AudioError::Format`.
- No invoca procesos externos, no usa red y produce el mismo archivo en Linux y
  Windows.
- Errores tipados: sin fragmentos, fragmento vacío, formato inválido y E/S.

### `sonovia-models`

- `ModelManager`: catálogo de las dos voces con URL, tamaño y SHA-256 fijados.
- `status` informa de las voces que faltan y de los bytes que sumaría la
  descarga; considera incompleta una voz sin `model.onnx`, `tokens.txt` o
  `espeak-ng-data` con contenido.
- `download_missing` descarga en streaming, comprueba tamaño y SHA-256,
  descomprime el `.tar.bz2` rechazando rutas que escapan del staging y solo
  entonces mueve la voz a su carpeta definitiva.
- `DownloadControl` permite cancelar entre bloques y entre entradas del
  archivo; el staging se borra siempre, también al fallar o cancelar.
- La voz inglesa reutiliza el `espeak-ng-data` de la española cuando su paquete
  no lo incluye, sin anidar la carpeta al reinstalar.

### `sonovia-application`

- `SpeechSynthesizer`: normaliza, detecta idioma, elige voz, aplica respelling,
  llama al motor y construye metadatos.
- Fallback: si la voz inglesa falla, reintenta con la voz española y texto
  latinizado.
- `SynthesisMetadata` con `schema_version: 1`.
- `inspect_document` y `extract_document_chapter`: puerta única de importación
  para CLI y etapas futuras.
- `render_chapter`: divide el texto, sincroniza fragmentos, salta los ya
  validados y sintetiza el resto con un `JoinSet` acotado por
  `RenderConfig::concurrency`. Un fallo de un fragmento se registra y no aborta
  el resto; los intentos se controlan entre ejecuciones.
- `render_chapter_mode`: añade `RenderMode`. `current` exige que el capítulo
  pertenezca al motor y las voces en uso; `finish` completa solo lo pendiente
  con un sintetizador del motor guardado; `restart` vacía el capítulo con
  `reset_chapter` y lo genera entero con la voz actual. `bind_profile` sigue
  comprobando el perfil antes de sintetizar.
- `render_document_chapter`: importa, persiste y renderiza en una sola llamada;
  CLI y GUI comparten la orquestación para que no diverjan. El CLI fija
  `RenderMode::Current`.
- `RenderReport`: total, ya validados, nuevos y fallidos.
- `assemble_book`: recorre los capítulos, salta los incompletos y escribe un MP3
  por capítulo más `manifest.json`. Compara la duración esperada con la medida.
- `AssemblyManifest` (`schema_version: 1`) con libro, capítulos, omitidos y
  tolerancia.
- Módulo `player`: vista de biblioteca, playlist desde el manifiesto, validación
  de nombres de archivo, directorio estable por libro (`slug` + hash FNV-1a) y
  lectura/escritura de marcas de reanudación. El manifiesto debe pertenecer al
  mismo libro y ningún nombre puede escapar del directorio de salida.
- Módulo `paths`: canonicalización portable. En Windows quita el prefijo
  verbatim (`\\?\`) cuando es seguro, para que SQLite y la interfaz guarden la
  misma ruta legible que en Linux; conserva el prefijo en rutas de dispositivo y
  en rutas que superan el límite de `MAX_PATH`.

### `apps/cli`

- `sonovia tts`: lectura de stdin o archivo, audio a stdout o archivo,
  metadatos JSON opcionales.
- `sonovia inspect`: JSON versionado (`schema_version: 1`) con metadatos,
  capítulos y avisos del parser.
- `sonovia extract`: texto plano de un capítulo a stdout o archivo, pensado para
  canalizarse a `sonovia tts`.
- `sonovia render`: importa el capítulo, lo persiste en SQLite y sintetiza sus
  fragmentos con reanudación; salida JSON versionada (`schema_version: 1`).
- `sonovia assemble`: ensambla los capítulos validados de forma nativa, escribe
  un MP3 por capítulo y `manifest.json`.
- `sonovia progress`: consulta, guarda o borra la marca de reanudación de un
  capítulo; salida JSON versionada.
- Configuración con precedencia explícita, compartida entre `tts` y `render`.
- Códigos de salida estables.
- Logs siempre a **stderr**; el audio, el JSON y el texto nunca se mezclan en
  stdout.

### `apps/desktop`

- `src-tauri`: shell Tauri con estado compartido (`SqliteStore`,
  `SpeechSynthesizer`, raíz de audio). Comandos: listar biblioteca, inspeccionar
  libro, renderizar capítulo, ensamblar, cargar libro y guardar/borrar la
  marca. El render acepta `mode` (`current`, `finish`, `restart`), un solo
  capítulo puede renderizarse a la vez (`E_RENDER_BUSY`) y, al terminar con la
  voz guardada, se construye el sintetizador de ese motor. Las rutas se
  canonicalizan antes de tocar la base y los errores conservan su código
  `E_*`.
- La base y el audio viven en `app_data_dir()` de Tauri, que resuelve el
  directorio correcto en Linux (`XDG_DATA_HOME`) y Windows (`%APPDATA%`); no hay
  rutas absolutas escritas en el código.
- El protocolo `asset` se habilita por archivo de capítulo con `allow_file`; no
  se autoriza el directorio completo.
- La CSP autoriza `asset:` y `http://asset.localhost`, y el frontend usa
  `convertFileSrc`, así que WebKitGTK y WebView2 comparten la misma interfaz.
- `src`: frontend TypeScript sin framework. Un único cliente IPC tipado, vistas
  construidas con `textContent` (sin `innerHTML`) y reproductor `<audio>` que
  reanuda desde `resume_ms`, guarda cada 5 s y al pausar, y borra la marca al
  terminar.
- El backend en memoria de Playwright solo se carga en desarrollo con
  `?mock=1`; el build de producción no lo incluye.
- Empaquetado: DEB/RPM/AppImage en Linux y NSIS/MSI en Windows, con iconos PNG e
  ICO. En Linux el AppImage incluye GStreamer (`bundleMediaFramework`) y el DEB
  declara los plugins necesarios para reproducir MP3.

## Flujo de importación

```
ruta del libro
  → detección de formato (magic bytes, luego extensión)
  → EPUB (rbook) o PDF (lopdf/pdf-extract)
  → metadatos + estructura de capítulos
  → DocumentOutline (inspect)
  → capítulo pedido → texto plano limpio (extract)
```

`inspect` no extrae el cuerpo de los capítulos. `extract` lee solo el rango del
capítulo solicitado; en PDF eso significa únicamente sus páginas.

## Flujo de una síntesis

```
texto crudo
  → normalizador del perfil
  → detección de idioma (o override)
  → selección de voz
  → respelling según perfil e idioma
  → TtsEngine (Edge, con timeout y reintentos)
  → AudioOutput + metadatos
  → stdout/archivo MP3 y archivo JSON opcional
```

Esta etapa hace **una** llamada al motor por ejecución de `tts`. Para libros,
`render` segmenta el capítulo, persiste cada fragmento y lo sintetiza con
concurrencia acotada; `assemble` une después los fragmentos validados.

## Flujo de render con reanudación

```
libro
  → inspect + extract del capítulo
  → upsert_book / upsert_chapter (invalida si cambió el texto)
  → TextSegmenter → sync_fragments
  → reset_interrupted
  → snapshot (solo pending/failed con intentos disponibles)
  → JoinSet acotado por concurrency
       → claim_fragment (UPDATE condicional)
       → SpeechSynthesizer
       → mark_validated (audio + duración) o mark_failed
  → RenderReport
```

Si el proceso muere, los fragmentos `synthesizing` vuelven a `pending` en la
siguiente ejecución. Los `validated` se conservan con su audio y nunca vuelven
al motor.

## Flujo de ensamblado

```
libro + store
  → book_id(ruta) y chapters()
  → por capítulo:
       fragments() + audio()
       ├── incompleto → skipped(reason)
       └── validado   → AudioAssembler.assemble()
                         → Mp3Assembler (tramas concatenadas)
                         → duración sumada de las cabeceras
                         → ManifestChapter
  → manifest.json (schema_version: 1)
```

La duración esperada es la suma de los fragmentos cuando todas se conocen; la
medida viene del archivo producido. La diferencia se compara con
`--tolerance-ms`. Un capítulo omitido no detiene a los demás y queda visible en
el manifiesto.

## Flujo de reproducción

```
biblioteca
  → LibraryStore.books()
  → por libro: output_root/<slug>-<hash>/manifest.json
       → BookView + ChapterTrack (ruta absoluta, duración, marca)
  → clic en un capítulo disponible
       → asset scope: allow_file(ruta)
       → <audio src=asset://localhost/... (Linux) | http://asset.localhost/... (Windows)>
       → loadedmetadata: seek a position_ms (acotado 1 s antes del final)
       → timeupdate: guardar cada 5 s
       → pause/visibilitychange: guardar
       → ended: borrar la marca
```

## Plataformas y distribución

Objetivo: un solo producto para Linux y Windows x86_64. La lógica de dominio,
aplicación, TTS, persistencia y audio es independiente del sistema; solo cambian
el contenedor, el webview y el empaquetado.

| Plataforma | Runtime | Instaladores |
| --- | --- | --- |
| Ubuntu 22.04+, Debian 12+ | WebKitGTK 4.1 + GStreamer | DEB, AppImage |
| Fedora, openSUSE, Arch | WebKitGTK 4.1 + GStreamer | RPM, AppImage |
| Windows 10/11 x86_64 | WebView2 | NSIS, MSI |

Diferencias que el código no puede ocultar:

- **Motor web**: WebKitGTK usa GStreamer para decodificar MP3; WebView2 usa Media
  Foundation. El AppImage incluye los plugins y el DEB los declara. En RPM,
  Fedora y openSUSE publican los plugins con nombres distintos, así que se
  instalan desde el gestor de la distribución.
- **URL del protocolo `asset`**: `asset://localhost/...` en Linux y
  `http://asset.localhost/...` en Windows. `convertFileSrc` y la CSP cubren
  ambos.
- **Runtime**: WebView2 puede faltar en instalaciones antiguas de Windows 10; el
  instalador NSIS/MSI descarga el bootstrapper oficial. Linux exige WebKitGTK
  4.1.
- **Audio**: el ensamblado es Rust puro en las dos plataformas; no hay binarios
  externos ni diferencias de comportamiento.
- **Rutas**: Windows entrega rutas verbatim al canonicalizar; se normalizan antes
  de guardarlas. Las rutas de audio se construyen con `Path`/`PathBuf`.
- **Empaquetado**: los artefactos Linux se compilan en Ubuntu 22.04 (glibc 2.35)
  para conservar compatibilidad; Windows usa NSIS y MSI.

Flatpak no está implementado: el sandbox necesita un manifiesto, un runtime y
acceso a archivos por portales; el selector de archivos actual usa GTK. Se
documenta como trabajo futuro en el ADR 0006.

## Configuración

Precedencia:

1. Flags de CLI.
2. Variables de entorno `SONOVIA_*`.
3. `sonovia.toml` (o `--config`).
4. Defaults del código.

El archivo rechaza claves desconocidas para que un error de tipeo no se ignore
en silencio. La GUI no lee `sonovia.toml`: usa `SynthesisConfig::default()` y
guarda sus datos en el directorio de aplicación de Tauri.

## Errores y códigos de salida

| Código | Significado |
| ------ | ----------- |
| `0` | Éxito |
| `2` | Error de uso (clap) |
| `3` | Configuración inválida o idioma no soportado |
| `4` | Texto vacío tras normalizar |
| `5` | Motor no disponible, red o timeout |
| `6` | Fallo de síntesis |
| `7` | Error de lectura/escritura local |
| `8` | Libro no importable: formato, cifrado, parser, vacío o capítulo inexistente |
| `9` | Error de persistencia: apertura, esquema o escritura de la base |
| `10` | Fragmento de audio inválido o fallo al escribir el MP3 |
| `11` | Libro no renderizado o sin capítulos ensamblables |

Los códigos de error internos (`E_CONFIG`, `E_NETWORK`, ...) se imprimen en
stderr junto al mensaje.

## Límites conocidos

- Edge TTS es un servicio externo: el texto sale de la máquina. No hay SLA ni
  garantía de disponibilidad.
- `edge-tts-rust` es una librería no oficial. Está aislada detrás del trait para
  poder sustituirla por Piper o Kokoro.
- La detección de capítulos no usa heurísticas de tamaño de fuente ni análisis
  de diseño: EPUB depende de su índice y PDF de su texto. Un PDF grande paga una
  extracción completa al abrirse (unos 31 ms por página); después cada capítulo
  lee solo su rango.
- La importación no convierte el libro completo: se extrae, renderiza y ensambla
  lo que el usuario pida. La GUI no ofrece una cola global de capítulos.
- `assemble` escribe un MP3 por capítulo, no un archivo único para todo el libro.
- La base de datos guarda fragmentos de un capítulo a la vez; no hay una cola
  global de capítulos.
- La reproducción es por capítulo y no encadena el siguiente automáticamente.
- Los instaladores se generan en CI; no hay firma de código, así que Windows
  SmartScreen puede advertir y el MSI no está firmado.
- Windows se compila y prueba en CI, pero no se ha ejecutado manualmente en un
  equipo Windows en esta etapa.
- Flatpak queda pendiente por el sandbox y el acceso a archivos por portales.
- El ensamblado asume que los fragmentos son MP3 de Edge TTS con tramas MPEG
  Layer III; otro formato se rechaza con `E_AUDIO_FORMAT`.
