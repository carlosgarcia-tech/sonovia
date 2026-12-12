# ADR 0007 — Ensamblado MP3 nativo sin FFmpeg

- Estado: aceptado
- Fecha: 2026-12-12
- Etapa: 7

## Contexto

El ADR 0004 delegó la unión de fragmentos en `ffmpeg` y `ffprobe` como
procesos externos. En Linux el paquete DEB lo declaraba, pero el AppImage, el
RPM y las instalaciones desde código no lo garantizaban. En Windows el usuario
debía instalar FFmpeg a mano (`winget`, `choco` o descargarlo), algo que muchos
usuarios no hacen: la app fallaba al ensamblar con un error que no explicaba
cómo resolverlo.

El objetivo de la Etapa 7 es que instalar Sonovia baste para ensamblar el
audiolibro, sin dependencias externas, sin descargas en tiempo de ejecución y
sin lógica distinta por sistema operativo.

El audio que produce Edge TTS tiene una propiedad que simplifica el problema:
es una secuencia de tramas MPEG Layer III (MP3) sin etiquetas ID3 en la
mayoría de los casos, con bitrate y frecuencia constantes dentro de un mismo
fragmento. Un archivo MP3 es precisamente una secuencia de tramas
autodescriptivas, así que concatenarlas produce un MP3 válido sin recomprimir.

Se verificó con audio real de Edge TTS (96 kbps, 24 kHz, mono, MPEG-2 Layer
III): dos fragmentos de 5.784 s y 5.832 s unidos byte a byte duran 11.616 s,
decodifican sin errores con FFmpeg y el resultado coincide exactamente con la
concatenación directa.

## Decisión

`sonovia-audio` implementa `Mp3Assembler`, un `AudioAssembler` en Rust puro:

- Lee la cabecera de cada trama (sincronía, versión, capa, bitrate, frecuencia
  y padding) y calcula su longitud y las muestras que decodifica.
- Valida **todos** los fragmentos antes de escribir, de modo que un fragmento
  inválido no deje un capítulo a medias.
- Omite etiquetas ID3v2 al inicio e ID3v1 al final, porque son metadatos y no
  audio.
- Copia únicamente las tramas completas, en el orden de los fragmentos.
- Calcula la duración sumando las muestras de cada cabecera y redondeando una
  sola vez al final.
- Rechaza con `AudioError::Format` cualquier secuencia que no se pueda enmarcar
  (versión reservada, capa distinta de Layer III, bitrate libre o inválido,
  frecuencia inválida, trama truncada).

La CLI y la app de escritorio construyen `Mp3Assembler::new()`; se eliminan
`FfmpegAudio`, las variables `SONOVIA_FFMPEG`/`SONOVIA_FFPROBE`, la dependencia
`ffmpeg` del DEB y los binarios falsos de las pruebas.

### Alternativas descartadas

- **Empaquetar FFmpeg (LGPL) en los instaladores**: añade entre 50 y 100 MB,
  obliga a avisos de licencia, a actualizar los binarios con cada release y a
  resolver rutas de recursos por plataforma. No elimina el problema, lo mueve
  al empaquetado.
- **Descargar FFmpeg al instalar o al primer uso**: depende de la red y del
  proxy del usuario, puede fallar en silencio y los antivirus pueden bloquear
  el binario. Peor experiencia que no tener dependencia.
- **Enlazar `libav*` o `ffmpeg-next`**: exige paquetes de desarrollo nativos y
  un build frágil en Windows, justo lo que el ADR 0004 quiso evitar.

## Consecuencias

- Instalar Sonovia basta para ensamblar; no hay pasos manuales ni variables de
  entorno ocultas.
- El instalador no crece y no se añaden licencias GPL/LGPL ni avisos de
  terceros por FFmpeg.
- El ensamblado es determinista, offline y idéntico en Linux y Windows.
- El manifiesto conserva `expected_ms`, `measured_ms`, `delta_ms` y
  `within_tolerance`; ahora `measured_ms` sale de las cabeceras MP3 en lugar de
  una sonda externa.
- La tolerancia sigue teniendo sentido: un fragmento puede declarar una
  duración distinta de la que realmente contiene si la síntesis se interrumpió.
- El código de salida `10` deja de significar "FFmpeg ausente" y pasa a
  significar "fragmento inválido o fallo de escritura".
- El ensamblado solo acepta MP3 de tramas MPEG Layer III. Si en el futuro se
  añade otro formato de audio, hará falta un adaptador nuevo; el dominio no
  cambia.
- Las pruebas usan fragmentos MP3 generados en código, sin binarios en el
  repositorio ni herramientas externas.
