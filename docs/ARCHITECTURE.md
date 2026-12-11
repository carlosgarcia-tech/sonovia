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
 │    └── sonovia-text
 │         └── sonovia-domain
 └── sonovia-tts
      └── sonovia-domain
```

`sonovia-test-support` solo existe como dependencia de desarrollo: construye
fixtures EPUB/PDF en código y nunca se enlaza en binarios de producción.

Reglas que se cumplen:

- `sonovia-domain` no depende de nada de infraestructura.
- `sonovia-text` solo depende del dominio y de librerías puras (`regex`,
  `unicode-normalization`).
- `sonovia-document` es el **único** crate que conoce `rbook`, `pdf-extract`,
  `lopdf` y `quick-xml`.
- `sonovia-tts` es el **único** crate que conoce `edge-tts-rust`.
- `sonovia-application` orquesta texto, documentos y un `TtsEngine` inyectado.
- `apps/cli` compone todo; no contiene reglas de negocio.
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
- PDF con `pdf-extract`/`lopdf`: marcadores como capítulos; sin marcadores se
  usa una página por capítulo. La extracción es página a página para no pagar
  el costo de un libro completo durante un `inspect`.
- XHTML a texto con `quick-xml`: bloques como párrafos, `<pre>` con sangría,
  `<script>`/`<style>` descartados.
- Sin OCR. Documentos cifrados se rechazan con error tipado.

### `sonovia-tts`

- `EdgeTtsEngine`: adaptador perezoso sobre `edge-tts-rust`; mapea cada error a
  `TtsError` y aplica un timeout duro por petición.
- `EdgeConfig` y `RetryConfig`: validados en construcción.
- `RetryingEngine`: decorador con backoff exponencial acotado. Solo reintenta
  `Network`, `Timeout` y `Synthesis`; nunca configuración, texto vacío o I/O.

### `sonovia-application`

- `SpeechSynthesizer`: normaliza, detecta idioma, elige voz, aplica respelling,
  llama al motor y construye metadatos.
- Fallback: si la voz inglesa falla, reintenta con la voz española y texto
  latinizado.
- `SynthesisMetadata` con `schema_version: 1`.
- `inspect_document` y `extract_document_chapter`: puerta única de importación
  para CLI y etapas futuras.

### `apps/cli`

- `sonovia tts`: lectura de stdin o archivo, audio a stdout o archivo,
  metadatos JSON opcionales.
- `sonovia inspect`: JSON versionado (`schema_version: 1`) con metadatos,
  capítulos y avisos del parser.
- `sonovia extract`: texto plano de un capítulo a stdout o archivo, pensado para
  canalizarse a `sonovia tts`.
- Configuración con precedencia explícita.
- Códigos de salida estables.
- Logs siempre a **stderr**; el audio, el JSON y el texto nunca se mezclan en
  stdout.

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

Esta etapa hace **una** llamada al motor por ejecución. La segmentación existe y
está probada, pero la concatenación de fragmentos y la reanudación pertenecen a
etapas posteriores.

## Configuración

Precedencia:

1. Flags de CLI.
2. Variables de entorno `SONOVIA_*`.
3. `sonovia.toml` (o `--config`).
4. Defaults del código.

El archivo rechaza claves desconocidas para que un error de tipeo no se ignore
en silencio.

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

Los códigos de error internos (`E_CONFIG`, `E_NETWORK`, ...) se imprimen en
stderr junto al mensaje.

## Límites conocidos

- Edge TTS es un servicio externo: el texto sale de la máquina. No hay SLA ni
  garantía de disponibilidad.
- `edge-tts-rust` es una librería no oficial. Está aislada detrás del trait para
  poder sustituirla por Piper o Kokoro.
- La detección de capítulos no usa heurísticas de tamaño de fuente ni análisis
  de diseño: EPUB depende de su índice y PDF de sus marcadores, con respaldo de
  página/sección.
- Aún no hay base de datos, cola de tareas, ensamblado FFmpeg, reproducción ni
  GUI. La importación tampoco convierte el libro completo: se extrae el capítulo
  que el usuario pida.
