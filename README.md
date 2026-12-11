# Sonovia

Sonovia convierte libros digitales en audiolibros. Este repositorio empieza por
la pieza que todo lo demás necesita: un módulo TTS independiente, tipado y
probado.

## Estado actual

Etapa 1: módulo TTS extraído de la experiencia de OrbitBot, sin depender de
OrbitBot. Incluye:

- Contratos puros (`sonovia-domain`).
- Procesamiento de texto para libros y contenido técnico (`sonovia-text`).
- Adaptador Edge TTS con timeouts y reintentos (`sonovia-tts`).
- Caso de uso de síntesis (`sonovia-application`).
- CLI `sonovia tts` con audio y metadatos JSON (`apps/cli`).

Todavía no incluye importación de PDF/EPUB, persistencia, planificación,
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
- `docs/decisions/0001-tts-extraction.md`: por qué se extrajo así.

## Licencia

Pendiente de definir. El código se distribuirá como open source.
