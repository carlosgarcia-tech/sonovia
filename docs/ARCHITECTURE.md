# Arquitectura de Sonovia

Sonovia es un **monolito modular** en Rust. Cada módulo tiene una
responsabilidad y una dirección de dependencia clara; no hay microservicios, no
hay llamadas entre procesos internos y no se crean módulos vacíos "por si
acaso".

## Etapa 1: módulo TTS

```
apps/cli
 ├── sonovia-application
 │    └── sonovia-text
 │         └── sonovia-domain
 └── sonovia-tts
      └── sonovia-domain
```

Reglas que se cumplen:

- `sonovia-domain` no depende de nada de infraestructura.
- `sonovia-text` solo depende del dominio y de librerías puras (`regex`,
  `unicode-normalization`).
- `sonovia-tts` es el **único** crate que conoce `edge-tts-rust`.
- `sonovia-application` orquesta texto y un `TtsEngine` inyectado.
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

### `apps/cli`

- `sonovia tts`: lectura de stdin o archivo, audio a stdout o archivo,
  metadatos JSON opcionales.
- Configuración con precedencia explícita.
- Códigos de salida estables.
- Logs siempre a **stderr**; el audio y el JSON nunca se mezclan en stdout.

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

Los códigos de error internos (`E_CONFIG`, `E_NETWORK`, ...) se imprimen en
stderr junto al mensaje.

## Límites conocidos

- Edge TTS es un servicio externo: el texto sale de la máquina. No hay SLA ni
  garantía de disponibilidad.
- `edge-tts-rust` es una librería no oficial. Está aislada detrás del trait para
  poder sustituirla por Piper o Kokoro.
- Aún no hay importación de PDF/EPUB, base de datos, cola de tareas,
  reproducción ni GUI.
