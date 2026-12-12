# ADR 0004 — Ensamblado con FFmpeg externo y marcas de posición

- Estado: reemplazado en parte por el ADR 0007
- Fecha: 2026-12-11

> **Actualización (ADR 0007):** el ensamblado ya no invoca FFmpeg; usa un
> unificador MP3 nativo. Las secciones sobre FFmpeg quedan como contexto
> histórico. El manifiesto y las marcas de posición siguen vigentes.

## Contexto

La Etapa 4 debía convertir los fragmentos MP3 validados de un capítulo en un
archivo reproducible, con un manifiesto que describa el resultado, y guardar
dónde se quedó la escucha para reanudarla en la futura interfaz.

Requisitos concretos:

- Unir fragmentos MP3 sin recomprimir cuando sea posible.
- Un archivo independiente por capítulo, no un único MP3 gigante.
- Manifiesto legible por máquina con duraciones y fronteras.
- Detectar capítulos incompletos sin abortar el resto.
- Persistir marcas de posición por capítulo.
- Mantener el dominio libre de infraestructura y el MSRV en Rust 1.88.

## Decisión

### FFmpeg como proceso externo, no como biblioteca

Se invocan los binarios `ffmpeg` y `ffprobe` del sistema mediante
`tokio::process::Command`, con argumentos en vector y sin shell:

- No se enlaza `libav*` ni se compila `ffmpeg-next`: el build sigue siendo
  Rust puro y no exige paquetes de desarrollo nativos.
- Los fragmentos se escriben en un directorio temporal, se genera una lista
  `concat` y se unen con `-c copy`.
- La duración se mide con `ffprobe -show_entries format=duration`, no se estima.
- Una herramienta ausente produce `AudioError::Unavailable`; una salida distinta
  de cero, `AudioError::Process` con el `stderr` acotado.
- `SONOVIA_FFMPEG` y `SONOVIA_FFPROBE` permiten apuntar a otros binarios, lo que
  hace testeable el adaptador con scripts falsos y útil un despliegue empaquetado.

El costo es una dependencia de sistema documentada. Se acepta porque FFmpeg es
el estándar de facto, se instala con el gestor de paquetes de cada plataforma y
evita un build frágil.

### Un archivo por capítulo y manifiesto versionado

`assemble_book` recorre los capítulos del libro, escribe `chapter-NNNN.mp3` por
capítulo y un `manifest.json` con `schema_version: 1`. El manifiesto incluye:

- datos del libro (ruta, título, autores, idioma);
- por capítulo: índice, `id` del parser, título, archivo, número de fragmentos,
  duración esperada, duración medida, diferencia, si cae dentro de la tolerancia
  y tamaño en bytes;
- capítulos omitidos con su motivo.

La duración esperada es la suma de las duraciones de los fragmentos cuando todas
se conocen; si falta una, queda `null` en lugar de inventar un valor. La
tolerancia por defecto es 1000 ms y se configura con `--tolerance-ms`.

### Capítulos incompletos se omiten, no rompen la ejecución

Un capítulo sin fragmentos o con fragmentos que no están `validated` se registra
en `skipped` y el resto continúa. El manifiesto se escribe igualmente, incluso si
todos los capítulos se omitieron: el consumidor ve el estado real. Solo un fallo
de persistencia, de FFmpeg o de E/S aborta la ejecución con su código.

### Marcas de posición en SQLite

El esquema v2 añade `playback_positions` (una fila por capítulo, `ON DELETE
CASCADE`) dentro de `sonovia-persistence`; el contrato vive en
`sonovia-domain::PlaybackStore`. Guardar, leer y borrar son operaciones
idempotentes sobre `ChapterId`. La reproducción real se implementa en la Etapa 5
con el elemento de audio del navegador; por ahora solo se persiste el punto de
reanudación, que es la parte que debe sobrevivir al cierre de la app.

### Migración v1 → v2

Al abrir una base con `user_version = 1`, el esquema crea la tabla nueva y sube
la versión sin tocar libros, capítulos ni fragmentos. Una base más nueva que el
build se rechaza con `StoreError::IncompatibleSchema`.

## Consecuencias

- El usuario necesita `ffmpeg` y `ffprobe` en `PATH` para `sonovia assemble`;
  el README y los códigos de salida (`10` audio, `11` ensamblado) lo hacen
  explícito.
- El ensamblado no recomprime, así que respeta la calidad original de cada
  fragmento, pero la duración medida puede diferir ligeramente de la suma por
  los frames de cada archivo; de ahí la tolerancia configurable.
- El manifiesto es el contrato entre la CLI, la futura GUI y cualquier reproductor
  externo. Cambiarlo exige subir `schema_version`.
- Las marcas de posición no dependen del reproductor ni del formato de audio, así
  que la GUI puede reutilizarlas sin migración.
- Sigue sin haber OCR, descarga en la nube ni síntesis local obligatoria.
