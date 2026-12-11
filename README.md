# Sonovia

Sonovia convierte libros digitales en audiolibros. Este repositorio empieza por
la pieza que todo lo demás necesita: un módulo TTS independiente, tipado y
probado.

## Estado actual

Etapa 1 (módulo TTS) y Etapa 2 (importación de libros) están implementadas.
Incluye:

- Contratos puros (`sonovia-domain`).
- Procesamiento de texto para libros y contenido técnico (`sonovia-text`).
- Lectura de EPUB y PDF con detección de capítulos (`sonovia-document`).
- Adaptador Edge TTS con timeouts y reintentos (`sonovia-tts`).
- Casos de uso de síntesis e importación (`sonovia-application`).
- CLI `sonovia tts`, `sonovia inspect` y `sonovia extract` (`apps/cli`).

Todavía no incluye persistencia, planificación, ensamblado con FFmpeg,
reproducción ni interfaz gráfica. Consulta `docs/ROADMAP.md`.

## Construir y probar

```bash
cargo build --workspace
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

## Uso rápido

```bash
# Texto por stdin -> MP3 por stdout
echo "Capítulo uno. Había una vez..." | cargo run -p sonovia-cli -- tts > capitulo.mp3

# Archivo -> MP3 + metadatos
cargo run -p sonovia-cli -- tts \
  --input capitulo.txt \
  --audio-out capitulo.mp3 \
  --metadata-out capitulo.json \
  --profile book
```

El audio se escribe en stdout o en `--audio-out`. Los metadatos JSON se escriben
en `--metadata-out`. Los logs van siempre a stderr, nunca se mezclan con el
audio.

### Importar un libro

```bash
# Metadatos y capítulos como JSON (schema_version 1)
cargo run -p sonovia-cli -- inspect --input libro.epub --pretty

# Extraer un capítulo a texto plano; puede canalizarse al TTS
cargo run -p sonovia-cli -- extract --input libro.pdf --chapter 3 \
  | cargo run -p sonovia-cli -- tts > capitulo-3.mp3

# O guardar el texto en un archivo
cargo run -p sonovia-cli -- extract --input libro.epub --chapter 1 \
  --output capitulo-1.txt
```

- EPUB: los capítulos salen del índice del libro (NCX o navegación EPUB 3).
  Si no hay índice utilizable, cada documento de lectura es una sección.
- PDF: los capítulos salen de los marcadores. Si no hay marcadores utilizables,
  cada página es un capítulo (`Página N`).
- Los huecos antes del primer capítulo se agrupan como `Inicio`.
- No hay OCR: un capítulo escaneado o vacío produce `E_DOC_EMPTY`.
- Los documentos cifrados se rechazan con `E_DOC_ENCRYPTED`.

## Configuración

Precedencia: flags de CLI > variables de entorno `SONOVIA_*` > `sonovia.toml` >
defaults. Copia `sonovia.toml.example` a `sonovia.toml` o revisa `.env.example`.

## Privacidad y límites

El motor incluido usa Edge TTS, un servicio externo de Microsoft. **El texto que
sintetizas sale de tu máquina** y se envía por WebSocket a un endpoint público no
oficial. No es un motor offline ni tiene SLA. La arquitectura deja el motor
detrás de un trait para poder añadir Piper o Kokoro más adelante.

## Documentación

- `docs/ARCHITECTURE.md`: módulos, dependencias y contratos.
- `docs/ROADMAP.md`: etapas del producto.
- `docs/decisions/0001-tts-extraction.md`: por qué se extrajo el TTS así.
- `docs/decisions/0002-document-parsing.md`: librerías EPUB/PDF y modelo de
  capítulos.

## Licencia

MIT. Consulta `Cargo.toml`.
