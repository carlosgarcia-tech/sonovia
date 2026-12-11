# ADR 0001 — Extraer el TTS de OrbitBot como módulo independiente

- Estado: aceptado
- Fecha: 2026-12-11

## Contexto

OrbitBot resolvía texto a voz con una mezcla de TypeScript (normalización,
detección de idioma, selección de voz, chunking y orquestación) y un sidecar
Rust (`native/tts-cli`) que hablaba Edge TTS. Esa solución funcionaba para
mensajes de WhatsApp, pero:

- estaba acoplada a OrbitBot y a reglas de chat;
- no era reutilizable por un producto de audiolibros;
- mezclaba transporte, normalización y reglas de negocio;
- no tenía contratos tipados ni un punto claro para cambiar de motor.

Sonovia necesita exactamente esa pieza, pero con reglas de libro y una
arquitectura que permita crecer a importación, persistencia y reproducción.

## Decisión

1. Crear un workspace Rust nuevo, independiente de OrbitBot. Sin imports, sin
   servicios y sin dependencias de runtime compartidas.
2. Extraer conceptos, no código de WhatsApp:
   - Edge TTS como primer motor.
   - Selección de voz por idioma.
   - Detección ES/EN.
   - Respelling fonético tipo Spanglish.
   - Segmentación por frases.
   - Timeouts, reintentos, errores tipados y fallback de voz.
3. **No** portar `xq → porque`, `jajaja`, abreviaturas de chat ni ninguna
   normalización específica de mensajería.
4. Separar dos perfiles:
   - `book`: conserva prosa, referencias y puntuación; respelling completo.
   - `technical`: conserva código e identificadores; respelling solo de léxico.
5. Poner `TtsEngine` en `sonovia-domain` y confinar `edge-tts-rust` a
   `sonovia-tts`.
6. No crear todavía `document_parser`, `audio_processor`, `task_scheduler`,
   `persistence`, `playback` ni Tauri: se crearán cuando tengan funcionalidad
   real.
7. Configuración con precedencia CLI > entorno > TOML > defaults, y códigos de
   salida estables.

## Consecuencias

### Positivas

- El motor es intercambiable sin tocar la aplicación.
- Las reglas de negocio son puras y se prueban sin red.
- El CLI es un contrato estable para scripts y para la futura GUI.
- La segmentación y los metadatos ya sirven para la reanudación futura.
- No hay deuda con OrbitBot: se puede evolucionar Sonovia por separado.

### Negativas y riesgos

- Edge TTS envía el texto a un endpoint público de Microsoft. **No es offline**
  y no ofrece SLA. Debe documentarse al usuario.
- `edge-tts-rust` es una librería no oficial; puede romperse si Microsoft cambia
  el servicio. El trait permite sustituirla por Piper o Kokoro.
- La síntesis de un libro completo requerirá concurrencia, persistencia y
  ensamblado; esta etapa no los resuelve.
- El respelling es heurístico: mejora la pronunciación, no la garantiza.

## Alternativas consideradas

- **Mantener el TTS en TypeScript**: habría acoplado Sonovia a Node y a las
  reglas de chat. Descartado.
- **Empezar con Piper offline**: mejor privacidad, pero peor calidad inicial y
  más trabajo de empaquetado de modelos. Se deja como motor futuro.
- **Microservicios**: complejidad operativa innecesaria para una app de
  escritorio. Descartado.
- **Un crate por capa**: burocracia prematura. Se usan crates solo donde hay una
  frontera real (dominio, texto, motor, aplicación, CLI).

## Referencias

- `docs/ARCHITECTURE.md`
- `docs/ROADMAP.md`
- Código de referencia de OrbitBot: `native/tts-cli`, `ttsText.ts`,
  `ttsLexicon.ts`, `ttsChunk.ts`, `TTSService.ts`, `rustTtsEngine.ts`.
