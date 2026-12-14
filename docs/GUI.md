# GUI de Sonovia

Manual de referencia de la aplicación de escritorio de Sonovia (versión 0.11.0).
Describe la ventana, las pantallas, los estados, los flujos completos, los
errores visibles y los datos que la interfaz guarda.

La GUI es una sola ventana con regiones que se muestran u ocultan; no hay rutas,
router ni varias páginas. "Pantalla" en este documento significa un estado
visible de esa ventana.

## 1. Alcance

- La interfaz importa EPUB y PDF, muestra el índice, renderiza capítulos,
  ensambla MP3 y reproduce el resultado con reanudación.
- La lógica de negocio vive en las crates `sonovia-*`. La GUI solo invoca
  comandos Tauri y presenta su resultado; no sintetiza, no ensambla y no escribe
  SQLite por su cuenta.
- El frontend es TypeScript sin framework (`apps/desktop/src`). El shell es
  Tauri 2 (`apps/desktop/src-tauri`).
- El CLI comparte la misma base de datos y las mismas reglas de negocio, pero
  tiene su propia interfaz de terminal. Este documento no cubre el CLI.

Para arrancar la app en local, consulta [`docs/WORKFLOW.md`](WORKFLOW.md).

## 2. Vista general

La ventana se divide en cinco regiones:

```text
┌──────────────────────────────────────────────────────────────┐
│ Sonovia                                      [Importar libro]│
│ Tus libros, escuchados por capítulos.                        │
├──────────────────────────────────────────────────────────────┤
│ Estado: mensaje de la última operación o error               │
├──────────────────┬───────────────────────────────────────────┤
│ Biblioteca       │ Panel del libro o panel del índice         │
│                  │                                           │
│ [Libro A]        │ Capítulo 1                 [Renderizar]   │
│ [Libro B]        │ Capítulo 2        [Reproducir/Reanudar]   │
│                  │                                           │
│                  ├───────────────────────────────────────────┤
│                  │ Reproductor                               │
│                  │ Reproduciendo · título del capítulo       │
│                  │ [Reproducir] ───────●────── 3:12 / 31:20  │
└──────────────────┴───────────────────────────────────────────┘
```

| Región | Elemento | Comportamiento |
| --- | --- | --- |
| Cabecera | Título, lema y botón `Importar libro` | Siempre visible. El botón abre el selector nativo. |
| Estado | Línea `role="status"` con `aria-live="polite"` | Muestra el último aviso o error y, si la operación tiene progreso, la barra y su detalle. No se cierra ni se descarta. |
| Biblioteca | `aside` con la lista de libros renderizados | Se actualiza al arrancar, al renderizar y al ensamblar. |
| Panel central | Panel del libro o panel del índice | Se alternan al importar, seleccionar o cerrar; nunca se muestran a la vez. |
| Reproductor | Panel inferior con `<audio>` oculto | Aparece al reproducir un capítulo y permanece visible después. |

La ventana mide 1040 × 720 px por defecto y no baja de 720 × 520 px. Es
redimensionable y no tiene menú, bandeja del sistema ni varias pestañas.

## 3. Elementos comunes

### 3.1 Línea de estado

- Empieza vacía.
- Cada operación escribe un mensaje nuevo.
- Los errores se muestran en rojo y en negrita (`class="status error"`).
- El siguiente mensaje correcto vuelve al estilo normal.
- Los avisos de operación no usan diálogos. Las licencias de terceros y la
  descarga de modelos sí abren un `<dialog>` modal.
- El texto es accesible: `role="status"` y `aria-live="polite"`.
- Al lado hay una barra `<progress>` con etiqueta accesible. Es indeterminada
  mientras no se conoce el total y determinada cuando hay datos reales.
- El detalle numérico (`n de m fragmentos · p % · faltan aprox. t`) va en un
  hijo con `aria-live="off"`: el lector de pantalla anuncia los hitos del
  mensaje, no cada fragmento.

Mensajes que produce la interfaz:

| Momento | Mensaje |
| --- | --- |
| Selector de archivo abierto | `Esperando el archivo…` |
| Selector cancelado | Línea vacía y controles habilitados. |
| Archivo elegido | `Leyendo el libro…` con barra indeterminada. |
| Índice leído | `Libro detectado: <título o nombre de archivo>.` |
| Render en curso, sin total | `Preparando fragmentos…` con barra indeterminada. |
| Render en curso, con total | `Sintetizando el capítulo…` y detalle `n de m fragmentos · p % · faltan aprox. t`. Hasta reunir 3 fragmentos nuevos el detalle dice `Calculando…`. |
| Render correcto | `Capítulo listo: <n> fragmento(s), <m> nuevos.` |
| Render con fallos | `El capítulo se guardó con <n> fragmento(s) fallido(s). Vuelve a renderizarlo.` |
| Capítulo sin terminar, cancelado | `No se cambió nada: el capítulo sigue como estaba.` |
| Ensamblado en curso | `Ensamblando…` con barra indeterminada. |
| Ensamblado correcto | `Audiolibro listo: <n> capítulo(s).` y, si hubo omitidos, `<m> capítulo(s) quedaron pendientes.` |
| Capítulo terminado | `Capítulo terminado. La marca de reanudación se ha borrado.` |
| Error del backend | `<CÓDIGO>: <mensaje>` |
| Error desconocido | `Ha ocurrido un error inesperado.` |

### 3.2 Estado ocupado

Mientras hay una operación en curso:

- `Importar libro` queda deshabilitado.
- `Ensamblar audiolibro` queda deshabilitado.
- **Todos** los botones `Renderizar`/`Reintentar` del panel del libro y del
  índice quedan deshabilitados, con `disabled` y opacidad reducida. El botón que
  inició la operación muestra un spinner y el texto `Preparando…` o
  `Ensamblando…`.
- La biblioteca, `Cerrar` y el reproductor siguen activos.
- La fila o el panel que trabaja lleva `aria-busy="true"`.
- El estado se calcula al pintar, así que los botones recreados al cambiar de
  libro nacen ya bloqueados.
- No se puede cancelar la operación desde la interfaz.

### 3.3 Errores

Los errores del backend llegan como `{ code, message }` y se muestran como
`CÓDIGO: mensaje`. La app no oculta el fallo ni lo sustituye por un texto
genérico cuando el backend entrega un código.

Además de los errores con código, la interfaz puede mostrar:

| Mensaje | Causa |
| --- | --- |
| `No se pudo cargar el audio del capítulo.` | El elemento `<audio>` no pudo abrir el archivo. |
| `No se pudo reproducir: <detalle>` | El navegador rechazó `audio.play()` o el archivo no es reproducible. |
| `No se pudo iniciar Sonovia.` | Falló el arranque antes de crear la app. |
| `Falta el elemento #<id> en la interfaz` | El HTML no contiene un elemento esperado; es un fallo de desarrollo. |
| `Ha ocurrido un error inesperado.` | El rechazo no tiene forma de error reconocible. |

### 3.4 Selector de voz y descarga de modelos

La cabecera tiene un selector `Voz` con dos opciones: `En línea (Edge)` y
`Sin conexión (CPU)`. La elección se guarda en la base y sobrevive al reinicio.

- Con `En línea (Edge)` aparece el aviso de que el texto se envía al servicio de
  Microsoft Edge. Con la voz local el aviso desaparece.
- El selector se bloquea mientras hay una operación o un cambio de voz en curso.
- Si el cambio a la voz local falla porque faltan los modelos, la app abre el
  diálogo **Descargar voces sin conexión** con el tamaño de la descarga
  (149 MB), una barra de avance por fase y los botones `Descargar`,
  `Ahora no`/`Cancelar` y, tras un fallo, `Reintentar` y `Cerrar`.
- La descarga se verifica con SHA-256 y solo se instala al descomprimirse por
  completo. Cancelar o fallar no deja modelos incompletos ni cambia la voz
  activa.
- Si la voz guardada es la local y faltan los modelos, la app arranca igual;
  renderizar responde `E_LOCAL_MODEL` y la descarga se ofrece al elegir la voz.

### 3.5 Capítulo sin terminar

Cuando un capítulo empezó a generarse con otra voz y el render actual responde
`E_RENDER_PROFILE`, la app abre el diálogo **Capítulo sin terminar**. Antes de
eso no se sintetiza nada y la base queda intacta.

- La introducción nombra el capítulo, el motor y las voces que lo empezaron, y
  la voz activa ahora.
- **Terminar con la voz anterior** (opción recomendada, recibe el foco)
  sintetiza solo los fragmentos que faltan con el motor guardado. Aviso: con
  Edge necesita conexión y envía ese texto a Microsoft; con la voz local no se
  toca el audio ya generado.
- **Rehacer completo** avisa de que se borrará el audio de ese capítulo y se
  generará de nuevo con la voz actual; el resto de capítulos no cambia.
- **Cancelar** o `Esc` cierran el diálogo sin renderizar y muestran
  `No se cambió nada: el capítulo sigue como estaba.`
- Si el capítulo guardado es local y sus modelos faltan al terminar, se abre el
  diálogo de descarga y, al instalarse, se reintenta el mismo modo. Nunca se cae
  a Edge automáticamente.

## 4. Pantalla: biblioteca vacía

Es el estado inicial de una instalación nueva.

- La lista `Biblioteca` está vacía.
- Se muestra el texto: `Todavía no hay libros. Importa un EPUB o PDF para empezar.`
- El panel del libro, el panel del índice y el reproductor están ocultos.
- La única acción disponible es `Importar libro`.

Importar un libro **no** lo añade a la biblioteca por sí solo. El libro aparece
cuando un render lo persiste en la base, aunque el capítulo quede incompleto.

## 5. Pantalla: biblioteca con libros

Al arrancar, la app pide la lista de libros y selecciona automáticamente el
primero. Cada elemento de la biblioteca es un botón con:

- Título del libro o, si no hay título, el nombre del archivo.
- Texto secundario: `<n> capítulo(s) · <m> listo(s) para escuchar`.

`m` cuenta los capítulos cuyo MP3 existe y está disponible, no los que solo
tienen fragmentos renderizados. Un libro con capítulos `Listo` pero sin
ensamblar puede mostrar `0 listo(s) para escuchar`.

El libro seleccionado lleva `aria-current="true"` y un borde de acento. Al
hacer clic en otro libro:

- Se carga su vista y se muestran sus capítulos.
- La reproducción actual **no** se detiene.
- El reproductor sigue mostrando el capítulo que esté sonando.

La lista no se refresca sola si otro proceso modifica la base o el disco. Se
vuelve a cargar al arrancar, después de renderizar y después de ensamblar.

## 6. Pantalla: importación y panel del índice

Se abre al pulsar `Importar libro` y elegir un archivo.

### 6.1 Selector de archivo

- Es el diálogo nativo de Tauri.
- Permite un solo archivo, no directorios.
- Filtra por extensiones `epub` y `pdf`.
- Si se cancela, no se muestra error: la línea de estado queda vacía y todos
  los controles vuelven a estar habilitados.

### 6.2 Lectura del índice

Al elegir un archivo:

1. La ruta se canonicaliza y se comprueba que sea un archivo regular.
2. Se detecta el formato por contenido y, como respaldo, por extensión.
3. Se leen metadatos y capítulos sin extraer el cuerpo completo.
4. Se muestra el panel del índice y se oculta el panel del libro.

Mientras tanto se muestra `Leyendo el libro…` con barra indeterminada. Si
falla, se muestra el error y el panel del índice no se abre.

### 6.3 Panel del índice

Contenido:

- Título: el del documento o el nombre del archivo.
- Metadatos: `<autores o "Autor desconocido"> · <FORMATO> · <n> capítulo(s)`.
  El formato se muestra en mayúsculas (`EPUB`, `PDF`).
- Texto de ayuda: `Elige un capítulo para sintetizarlo. Puedes renderizar más
  tarde los demás.`
- Una fila por capítulo:
  - `<índice>. <título>`
  - `Pendiente de sintetizar` o, mientras se sintetiza, `Preparando…`.
  - Botón `Renderizar capítulo`, bloqueado durante cualquier operación.
  - Barra de progreso del capítulo mientras se sintetiza.
- Botón `Cerrar` en la cabecera.

El panel siempre etiqueta los capítulos como pendientes, incluso si el libro ya
tenía capítulos renderizados. Al renderizar uno, el backend reutiliza los
fragmentos ya validados y solo sintetiza lo que falte.

### 6.4 Renderizar desde el índice

1. Se pulsa `Renderizar capítulo`.
2. Se muestra `Preparando fragmentos…` con barra indeterminada.
3. El backend importa el capítulo, lo divide en fragmentos, los persiste y
   sintetiza los pendientes. En cuanto la base informa del total, la línea pasa
   a `Sintetizando el capítulo…` con la barra real y el tiempo restante
   aproximado.
4. Si termina sin fallos:
   - se cierra el índice y se detiene el sondeo,
   - se recarga la biblioteca y se selecciona ese libro,
   - se muestra el resumen de fragmentos.
5. Si termina con fragmentos fallidos:
   - se cierra el índice y se muestra el libro igualmente,
   - el capítulo queda `Incompleto`,
   - se muestra el aviso rojo para volver a renderizarlo.
6. Si falla por completo, el índice sigue abierto para reintentar, se muestra
   el error y los botones se habilitan de nuevo.

No hay una cola global: se renderiza un capítulo por vez y hay que esperar a que
termine. Un doble clic rápido solo lanza la operación una vez.

### 6.5 Cerrar el índice

- `Cerrar` oculta el panel del índice.
- Si había un libro seleccionado, vuelve a mostrarse su panel.
- No cancela ninguna operación en curso: si se pulsa durante un render, el
  proceso continúa y el panel se vuelve a cerrar al terminar.

## 7. Pantalla: libro y capítulos

Se muestra al seleccionar un libro de la biblioteca o al terminar un render.

### 7.1 Cabecera

- Título del libro o nombre del archivo.
- Metadatos: autores separados por coma y, si existe, el idioma precedido de
  ` · `. Ejemplo: `Ana Ejemplo · es`. Sin autores: `Autor desconocido`.
- Botón `Ensamblar audiolibro`.

El botón de ensamblar se deshabilita si no hay libro seleccionado, si hay una
operación en curso o si el libro no tiene capítulos.

La lista incluye todos los capítulos del documento de origen: los que aún no se
han renderizado aparecen como filas `empty` (`Sin preparar`) con su índice,
identificador, título y nivel. Si el archivo de origen se movió o se borró, se
muestran solo los capítulos guardados y se registra un aviso en el log.

### 7.2 Fila de capítulo

Cada capítulo muestra:

- `<índice>. <título>`.
- Una línea de estado con el texto de la tabla siguiente.
- Mientras se sintetiza, una barra `<progress>` con etiqueta accesible; es
  indeterminada hasta que la base informa del total.
- Avisos contextuales junto a los botones, como `Usa Ensamblar audiolibro.`

Textos y acciones:

| Condición | Texto | Acción |
| --- | --- | --- |
| `empty`, sin pista | `Sin preparar` | `Renderizar` |
| `partial`, sin pista | `Incompleto · n/m` | `Reintentar` |
| `partial`, con pista | `Incompleto · n/m` | `Reproducir` y `Reintentar` |
| `ready`, sin pista | `Falta ensamblar` | Aviso `Usa Ensamblar audiolibro.` |
| Renderizándose | `Preparando…` | Botón bloqueado con spinner |
| Con pista | `Listo para escuchar · duración` | `Reproducir` o `Reanudar` |
| Pista actual cargando | `Cargando audio…` | Botón bloqueado |
| Pista actual sonando | `Sonando` | `Pausar` |
| Pista actual pausada | `En pausa` | `Reanudar` |
| Pista actual terminada | `Listo para escuchar · duración` | `Reproducir` |
| Archivo ausente | `Archivo no encontrado` | Sin reproducción; aviso `Vuelve a ensamblar el audiolibro.` |

La duración usa `m:ss` o `h:mm:ss`. `Listo para escuchar` significa que el MP3
existe y está disponible; un capítulo `Incompleto` también puede tener pista si
se ensambló antes de completar todos los fragmentos.

### 7.3 Acciones por capítulo

| Situación | Acciones visibles |
| --- | --- |
| Estado `empty`, sin pista | `Renderizar` |
| Estado `partial`, sin pista | `Reintentar` |
| Estado `ready`, sin pista | Nada; aviso para ensamblar |
| Cualquier estado con pista disponible | `Reproducir` o `Reanudar`; `Reintentar` si no está `ready` |
| Pista declarada pero archivo ausente | Sin reproducción; aviso `Archivo no encontrado` |

`Reproducir` aparece cuando no hay marca de reanudación. `Reanudar` aparece
cuando `resume_ms` no es nulo. El botón del capítulo que está cargando audio
queda bloqueado hasta que empieza o falla la reproducción.

### 7.4 Ensamblar

1. Se pulsa `Ensamblar audiolibro`.
2. Se muestra `Ensamblando…` con barra indeterminada.
3. El backend crea el directorio del libro y escribe un MP3 por capítulo
   completamente validado, más `manifest.json`.
4. Los capítulos `empty` o `partial` se omiten sin abortar el resto.
5. Se recarga la biblioteca y se muestran los botones de reproducción de los
   capítulos ensamblados.
6. Se muestra `Audiolibro listo: <n> capítulo(s).` y, si hubo omitidos,
   `<m> capítulo(s) quedaron pendientes.`

Si ningún capítulo está completo, el ensamblado no falla: genera un manifiesto
con `0` capítulos y todos los omitidos, y la interfaz lo informa como pendientes.

El ensamblado es nativo en Rust: no usa FFmpeg ni herramientas externas. No
expone progreso por capítulo, así que la barra permanece indeterminada hasta
terminar.

## 8. Pantalla: reproductor

El reproductor se oculta al arrancar y aparece la primera vez que se abre un
capítulo para escucharlo. Después permanece visible aunque se pause, se cambie
de libro o el capítulo termine.

### 8.1 Anatomía

- Rótulo de estado variable: `Reproduciendo`, `Cargando audio…`, `En pausa`,
  `Terminado` o `Error de reproducción`.
- Título del capítulo.
- Línea de marca:
  - `Sin marca guardada` si el capítulo no tenía posición,
  - `Reanudar en m:ss` si se abrió con una marca,
  - `Guardado en m:ss` después de guardar,
  - vuelve a `Sin marca guardada` al terminar el capítulo.
- Botones `Anterior`, `Reproducir` / `Pausar` / `Reanudar` / `Cargando…` y
  `Siguiente`. El botón central es un icono con etiqueta accesible.
- Disco del tema con la portada del libro. Al pulsarlo se abre la ventana
  «Cómo se genera la voz».
- Control de posición `input[type=range]`, mínimo 0, paso 250 ms.
- Tiempo `m:ss / m:ss · quedan m:ss` o con horas cuando corresponde.
- Onda de audio bajo los controles: una caja oscura fija de 120 px que sigue el
  volumen real del capítulo. Con `prefers-reduced-motion: reduce` no se dibuja.
- Elemento `<audio preload="metadata">` oculto.

No hay control de volumen, silencio, velocidad, temporizador ni ecualizador.

### 8.2 Iniciar la reproducción

Al pulsar `Reproducir` o `Reanudar`:

1. Si otro capítulo estaba activo, se guarda su posición y se pausa sin generar
   un guardado duplicado.
2. Se muestra el reproductor con el título y la marca del capítulo nuevo.
3. El control de posición se ajusta a la duración declarada.
4. Se calcula el punto de inicio:
   - sin marca o marca ≤ 0: `0`;
   - con duración conocida: la marca, acotada a un segundo antes del final;
   - con duración desconocida: la marca tal cual.
5. Se carga la URL del archivo con el protocolo `asset` de Tauri.
6. Al cargar los metadatos se hace el salto al punto calculado.
7. Se reproduce automáticamente.

Si el navegador rechaza la reproducción, se muestra `No se pudo reproducir:
<detalle>` y el botón sigue en `Reproducir`.

### 8.3 Reproducir y pausar

- El evento `play` cambia el botón a `Pausar`.
- El evento `pause` cambia el botón a `Reproducir` y guarda la posición.
- El botón alterna entre ambos estados.
- Pausar no borra la marca.

### 8.4 Buscar dentro del capítulo

- Mover el control actualiza `currentTime` y el tiempo mostrado.
- Al soltar (`change`) se guarda la posición.
- El rango se reajusta con la duración real del audio cuando el navegador la
  conoce.

### 8.5 Guardado de la posición

La posición es el tiempo dentro del MP3 del capítulo, en milisegundos.

Se guarda:

- cada 5 segundos de avance durante la reproducción,
- al pausar,
- al soltar el control de posición,
- al ocultar la pestaña o ventana,
- al intentar cerrar la ventana (`beforeunload`).

Los guardados se encadenan para no escribir en paralelo. Si uno falla, se
muestra el error y la reproducción continúa.

Una marca se acota al reproducir para que no caiga al final exacto y termine el
capítulo de inmediato. Si la duración es menor o igual a un segundo, el inicio
es `0`.

### 8.6 Terminar un capítulo

Al llegar al final:

1. Se borra la marca del capítulo en la base.
2. El botón vuelve a `Reproducir`.
3. El tiempo vuelve a `0:00`.
4. El rótulo pasa a `Terminado` y la línea de marca a `Sin marca guardada`.
5. Si ese libro está seleccionado, su fila deja de mostrar `Reanudar` y vuelve a
   `Reproducir`.
6. Se muestra `Capítulo terminado. La marca de reanudación se ha borrado.`

No se reproduce el capítulo siguiente automáticamente. La reproducción es por
capítulo.

### 8.7 Cambiar de capítulo o de libro

- Pulsar `Reproducir` en otro capítulo guarda la posición del actual y cambia la
  pista.
- Cambiar de libro en la biblioteca no detiene el audio; el reproductor sigue
  con el capítulo anterior.
- Importar, renderizar o ensamblar tampoco detiene la reproducción.

### 8.8 Anterior y siguiente

- **Anterior** reinicia el capítulo actual si la posición supera los cinco
  segundos. Si está dentro de los primeros cinco segundos, salta al capítulo
  anterior que ya tenga audio.
- **Siguiente** salta al próximo capítulo que ya tenga audio, saltándose los
  capítulos sin ensamblar.
- Los capítulos sin pista no son destinos válidos.
- Los botones se deshabilitan cuando no hay destino, incluido el primer capítulo
  dentro de los cinco segundos y el último capítulo.
- Durante `Cargando audio…` ambos botones quedan deshabilitados.

### 8.9 Onda de audio

La onda se dibuja con `siriwave` 2.4.0 sobre el volumen medido del elemento
`<audio>` mediante Web Audio. Solo aparece cuando el reproductor está visible y
la reproducción está activa; al pausar se apaga suavemente. Si el navegador no
permite el contexto de audio, el reproductor sigue funcionando sin onda. La caja
mide 120 px y usa siempre fondo oscuro para que el brillo se vea.

### 8.10 Ventana «Cómo se genera la voz»

Se abre con el disco del reproductor y es una **simulación ilustrativa**: no
reproduce audio ni describe la salida real de Edge o del motor local.

- La frase inicial es `Capítulo {índice}: {título}.` del capítulo activo o, si
  no hay reproducción, del primer capítulo del libro seleccionado.
- Pestañas: Texto, Fonemas, Entonación, Espectrograma y Onda.
- Controles de velocidad (0,6×–1,6×), tono base (90–260 Hz), reproducción de la
  animación, posición y arrastre sobre la gráfica.
- El botón `Cerrar` y `Escape` cierran la ventana; al cerrarla se detiene la
  animación.

## 9. Flujos completos

### 9.1 Primera vez: importar, renderizar, ensamblar y escuchar

1. Abrir la app. La biblioteca está vacía.
2. Pulsar `Importar libro`.
3. Elegir un EPUB o PDF.
4. Revisar el índice y pulsar `Renderizar capítulo` en uno de ellos.
5. Seguir la barra de progreso y el detalle de fragmentos. Al terminar, el libro
   aparece en la biblioteca y se muestra su panel.
6. Pulsar `Ensamblar audiolibro`.
7. Cuando el capítulo tenga pista disponible, pulsar `Reproducir`.
8. Escuchar. La posición se guarda cada 5 segundos y al pausar.

### 9.2 Reanudar después de cerrar la app

1. Abrir la app.
2. La biblioteca carga el libro y lo selecciona.
3. El capítulo muestra `Listo para escuchar · duración` y el botón `Reanudar`.
4. Pulsar `Reanudar`; el reproductor muestra `Reanudar en m:ss`.
5. El audio empieza en la marca guardada, acotada al final del archivo.

### 9.3 Renderizar más capítulos de un libro ya importado

1. Seleccionar el libro en la biblioteca.
2. Pulsar `Renderizar` en un capítulo `Sin preparar` o `Reintentar` en uno
   `Incompleto`.
3. Seguir el progreso y esperar el resultado.
4. Volver a pulsar `Ensamblar audiolibro` para generar los MP3 nuevos.
5. Los capítulos ya ensamblados siguen disponibles.

### 9.4 Recuperarse de un fallo de red durante el render

1. El render termina con fragmentos fallidos.
2. El capítulo queda `Incompleto` y se muestra el aviso rojo.
3. Pulsar `Reintentar`.
4. El backend conserva los fragmentos ya validados y reintenta solo los
   pendientes o fallidos.

### 9.5 Importar un libro que ya estaba renderizado

1. `Importar libro` muestra el índice con todos los capítulos como
   `Pendiente de sintetizar`.
2. Al renderizar, los fragmentos ya validados se reutilizan.
3. El resumen puede indicar `0 nuevos`.
4. El libro se vuelve a seleccionar en la biblioteca.

### 9.6 Capítulo empezado con otra voz

1. Cambiar de voz en el selector, por ejemplo de Edge a `Sin conexión (CPU)`.
2. Pulsar `Reintentar` en un capítulo `Incompleto` que empezó con la otra voz.
3. Elegir en **Capítulo sin terminar**:
   - `Terminar con la voz anterior` para conservar el audio y sintetizar solo lo
     que falta, o
   - `Rehacer completo` para borrar el audio de ese capítulo y generarlo entero
     con la voz actual.
4. Seguir el progreso; al terminar, el capítulo queda `Falta ensamblar` o
   `Listo para escuchar` según tuviera pista.
5. Volver a ensamblar para actualizar el MP3.
6. Si se cancela, el capítulo conserva sus fragmentos, su perfil y su marca.

## 10. Errores visibles

### 10.1 Importación

| Código | Cuándo aparece |
| --- | --- |
| `E_IO` | No se puede abrir o canonicalizar la ruta. |
| `E_DOC_FORMAT` | El archivo no es regular o el formato no es EPUB/PDF. |
| `E_DOC_PARSE` | El documento está malformado o el parser no puede leerlo. |
| `E_DOC_ENCRYPTED` | El documento tiene DRM o cifrado. |
| `E_DOC_EMPTY` | El documento no tiene páginas o contenido de lectura. |

### 10.2 Render

| Código | Cuándo aparece |
| --- | --- |
| `E_DOC_*` | Fallo al leer o extraer el capítulo. |
| `E_DOC_EMPTY` | El capítulo no tiene texto extraíble (por ejemplo, un PDF escaneado). |
| `E_DOC_CHAPTER` | El capítulo pedido no existe. |
| `E_EMPTY_TEXT` | El capítulo queda vacío tras normalizar. |
| `E_RENDER_EMPTY` | El capítulo no produce fragmentos. |
| `E_RENDER_TASK` | Una tarea de síntesis termina de forma anómala. |
| `E_RENDER_PROFILE` | El capítulo pertenece a otro motor u otras voces; el diálogo ofrece terminarlo o rehacerlo. |
| `E_RENDER_BUSY` | Ya hay un capítulo renderizándose. |
| `E_CONFIG` | Configuración de síntesis inválida. |
| `E_LANGUAGE` | Idioma no soportado. |
| `E_UNAVAILABLE` | El motor TTS no está disponible. |
| `E_NETWORK` | Fallo de red al llamar a Edge TTS. |
| `E_TIMEOUT` | La petición al motor agotó el tiempo. |
| `E_SYNTH` | El motor devolvió un fallo de síntesis. |
| `E_STORE`, `E_STORE_NOT_FOUND`, `E_STORE_SCHEMA` | Fallo de la base de datos o esquema incompatible. |
| `E_IO` | Fallo local de lectura o escritura. |

### 10.3 Ensamblado

| Código | Cuándo aparece |
| --- | --- |
| `E_ASSEMBLY_NO_BOOK` | El libro no está renderizado en la base. |
| `E_ASSEMBLY_NO_CHAPTERS` | El libro no tiene capítulos en la base. |
| `E_ASSEMBLY_IO` | Fallo al escribir el manifiesto o los MP3. |
| `E_AUDIO_EMPTY` | No hay fragmentos que unir. |
| `E_AUDIO_FRAGMENT` | Un fragmento está vacío. |
| `E_AUDIO_FORMAT` | Un fragmento no es MP3 MPEG Layer III válido. |
| `E_AUDIO_IO` | Fallo de escritura del audio. |
| `E_STORE_*` | Fallo al leer capítulos o fragmentos. |
| `E_IO` | Fallo al crear el directorio de salida. |

### 10.4 Biblioteca, reproducción y marcas

| Código | Cuándo aparece |
| --- | --- |
| `E_PLAYER_NO_BOOK` | El libro no está en la base. |
| `E_PLAYER_NO_CHAPTER` | El capítulo no existe. |
| `E_PLAYER_MANIFEST` | El manifiesto está malformado. |
| `E_PLAYER_MANIFEST_BOOK` | El manifiesto pertenece a otro libro. |
| `E_PLAYER_UNSAFE_FILE` | El manifiesto apunta fuera del directorio o a un archivo no MP3. |
| `E_PLAYER_IO` | Fallo al leer el manifiesto. |
| `E_STORE_*` | Fallo al leer o guardar la marca. |
| `E_IO` | Fallo local de lectura. |

Los detalles completos de la capa de aplicación están en
[`docs/ARCHITECTURE.md`](ARCHITECTURE.md) y en los ADR de `docs/decisions/`.

### 10.5 Modelos y voz sin conexión

| Código | Cuándo aparece |
| --- | --- |
| `E_LOCAL_MODEL` | Se elige la voz local sin modelos, o se renderiza con ella sin ellos. |
| `E_CONFIG` | La build no incluye el motor local o el nombre de motor es desconocido. |
| `E_MODEL_BUSY` | Ya hay una descarga de modelos en curso. |
| `E_MODEL_NETWORK` | No se pudo conectar o el servidor cortó la descarga. |
| `E_MODEL_CHECKSUM` | El tamaño o el SHA-256 no coinciden con los fijados. |
| `E_MODEL_ARCHIVE` | El `.tar.bz2` no se puede descomprimir o le faltan archivos. |
| `E_MODEL_CANCELLED` | El usuario canceló la descarga. |
| `E_MODEL_IO` | Fallo local al guardar, mover o instalar los modelos. |

## 11. Datos que guarda la GUI

La app usa el directorio de datos de Tauri, resuelto a partir del identificador
`tech.carlosgarcia.sonovia`:

| Plataforma | Ruta habitual |
| --- | --- |
| Linux | `$XDG_DATA_HOME/tech.carlosgarcia.sonovia/` o `~/.local/share/tech.carlosgarcia.sonovia/` |
| Windows | `%APPDATA%\tech.carlosgarcia.sonovia\` |

Contenido:

- `sonovia.db`: SQLite en modo WAL con libros, capítulos, fragmentos y marcas de
  reproducción. Esquema `user_version = 4`.
- `audio/<slug>-<hash>/`: un directorio por libro.
  - `chapter-0001.mp3`, `chapter-0002.mp3`, …
  - `manifest.json` con `schema_version: 1`, capítulos, omitidos y tolerancia.

La biblioteca se construye con la base y los manifiestos. Importar no crea una
entrada de biblioteca; renderizar sí. Borrar `sonovia.db` pierde fragmentos y
marcas, y obliga a renderizar de nuevo. Borrar `audio/` mantiene los libros en
la lista pero los deja sin pistas, porque desaparecen los manifiestos; hay que
volver a ensamblar. Si solo se borra un MP3 suelto, su capítulo muestra
`Archivo no encontrado`.

La GUI no lee `sonovia.toml`: usa la configuración de síntesis por defecto. Edge
TTS es un servicio externo, así que el texto del libro sale de la máquina
durante el render.

## 12. Comportamientos no obvios y límites

- **`Listo` no es `escuchable`.** Hace falta ensamblar para tener MP3.
- **El progreso se sondea cada 1,5 s.** La GUI consulta el libro en la base
  mientras dura el render; el avance puede ir un poco por detrás del backend y
  desaparece al terminar. El tiempo restante es una estimación.
- **El ensamblado no tiene progreso por capítulo.** La barra se queda
  indeterminada hasta que el comando termina.
- **El progreso se detiene al terminar o fallar.** No queda ningún temporizador
  activo después de la operación.
- **La biblioteca no se actualiza sola.** No hay observador de archivos; hay que
  reiniciar o ejecutar una acción que recargue.
- **No hay eliminación, búsqueda, orden ni edición de metadatos** en la GUI.
- **No hay arrastrar y soltar** para importar.
- **No hay cola global ni cancelación** de render.
- **No hay reproducción continua.** Al terminar un capítulo se detiene.
- **No hay control de velocidad, volumen ni temporizador.**
- **No hay atajos globales.** Solo funcionan Tab, Enter, Espacio y las flechas
  del control de posición.
- **No hay exportación** del MP3 desde la GUI; los archivos están en el
  directorio de datos.
- **Libros con agrupación antigua.** Un libro renderizado con una versión
  anterior a 0.8.0 conserva los capítulos de su manifiesto. Para ver la
  agrupación por cantidad de texto hay que volver a renderizarlo.
- **Sin OCR ni DRM.** Un PDF escaneado o un libro cifrado falla con un error
  explícito; no se intenta adivinar el contenido.
- **Solo Linux y Windows.** macOS no está soportado en esta etapa.
- **Instaladores sin firma.** Windows SmartScreen puede advertir al instalar.

## 13. Accesibilidad y presentación

- HTML semántico: `header`, `main`, `aside`, `section`, listas `ul`/`li` y
  encabezados jerárquicos.
- La biblioteca tiene `aria-label="Biblioteca"`, el libro
  `aria-label="Libro seleccionado"`, el índice `aria-label="Libro importado"` y
  el reproductor `aria-label="Reproductor"`.
- La línea de estado usa `role="status"` y `aria-live="polite"`; el detalle
  numérico va en un hijo con `aria-live="off"`.
- Las barras de progreso son `<progress>` nativos con `aria-label` y
  `aria-valuetext`.
- La fila o el panel que trabaja usa `aria-busy="true"`; los botones ocupados
  llevan `aria-busy="true"` y un spinner con `aria-hidden="true"`.
- El spinner respeta `prefers-reduced-motion: reduce`.
- Los controles deshabilitados bajan la opacidad y usan
  `cursor: not-allowed`.
- El control de posición tiene `aria-label="Posición de reproducción"`.
- El libro seleccionado usa `aria-current="true"`.
- Todos los controles son botones o inputs nativos; no hay `div` clicables.
- `:focus-visible` dibuja un contorno de acento de 3 px.
- El texto se construye con `textContent`, no con `innerHTML`.
- Tema claro u oscuro según `prefers-color-scheme`; no hay interruptor manual.
- Paleta cálida de papel, acento terracota y tarjetas con sombra.
- Por debajo de 800 px la rejilla pasa a una columna, la barra lateral deja de
  ser fija y el control de posición ocupa una fila completa.

## 14. Pruebas de la GUI

- **Vitest** (`apps/desktop/tests/*.test.ts`) cubre la lógica pura:
  - `player.test.ts`: punto de reanudación, formato de tiempo, intervalo de
    guardado de 5 s, porcentaje de progreso y etiquetas de reanudación.
  - `operation.test.ts`: transiciones y consultas del estado de operación.
  - `render-progress.test.ts`: porcentaje real, fragmentos nuevos, tiempo
    restante aproximado y formato de duración.
  - `chapter-presentation.test.ts`: texto, acciones, bloqueos y progreso de cada
    estado de capítulo.
  - `model-download.test.ts`: porcentaje total, etiquetas de fase y de voz,
    formato de tamaño y detección de los códigos de descarga.
  - `chapter-completion.test.ts`: nombre de la voz anterior, introducción del
    diálogo y avisos de terminar (conexión para Edge) y de rehacer (borrado).
- **Playwright** (`apps/desktop/e2e/player.spec.ts`) cubre con `?mock=1`:
  - importar, renderizar, ensamblar, reproducir, guardar y reanudar,
  - mostrar un error de importación en la línea de estado,
  - cancelar el selector y limpiar el aviso,
  - avance real por fragmentos con bloqueo del resto de acciones,
  - doble clic que solo lanza un render,
  - fallo de render que vuelve a habilitar los controles,
  - seleccionar un libro que cierra el índice,
  - reproducción activa durante un render,
  - descargar las voces antes de cambiar a la voz local,
  - cancelar la descarga y conservar la voz anterior,
  - reintentar una descarga fallida,
  - ofrecer la descarga desde un render local sin modelos,
  - terminar un capítulo con la voz anterior conservando los fragmentos,
  - rehacer un capítulo con la voz actual,
  - cancelar el diálogo sin modificar el capítulo,
  - ofrecer la descarga al terminar un capítulo local sin modelos.
- **Playwright** (`apps/desktop/e2e/design.spec.ts`) cubre además:
  - elegir un tema y conservarlo tras recargar,
  - el panel Apariencia cerrado con `inert` y su apertura y cierre,
  - abrir la ventana de voz con el título real del capítulo,
  - la onda al reproducir y su desaparición al pausar,
  - no dibujar la onda con movimiento reducido,
  - no desbordar horizontalmente en una ventana de 720 × 520 px.
- El backend en memoria (`src/dev-mock.ts`) simula uno o dos EPUB, un audio WAV
  de silencio de 12 s, demoras por fragmento, fallos de cada comando, progreso
  parcial y cancelación del selector, voces descargadas o ausentes
  (`models=missing`), el avance o el fallo de la descarga (`fail=download`) y un
  capítulo empezado con otra voz (`profile=edge|local`).
  Solo se carga en desarrollo con `?mock=1`; el build de producción no lo
  incluye.
- Las pruebas E2E no arrancan Tauri, no usan GTK/WebKit, no llaman a Edge TTS y
  no validan códecs reales. La compilación y las pruebas del shell se hacen en
  CI y con `npm run tauri dev` en un equipo con las dependencias del sistema.

## 15. Referencias de código

| Archivo | Contenido |
| --- | --- |
| `apps/desktop/index.html` | Estructura de la ventana y de las regiones. |
| `apps/desktop/src/app.ts` | Eventos, flujos, sondeo de progreso y render de las vistas. |
| `apps/desktop/src/operation.ts` | Estado de la operación en curso y sus consultas. |
| `apps/desktop/src/render-progress.ts` | Cálculo puro del porcentaje y del tiempo restante. |
| `apps/desktop/src/chapter-presentation.ts` | Texto, acciones y bloqueos de cada fila de capítulo. |
| `apps/desktop/src/player.ts` | Reglas puras de tiempo, reanudación y guardado. |
| `apps/desktop/src/model-download.ts` | Etiquetas, porcentaje y errores de la descarga de voces. |
| `apps/desktop/src/chapter-completion.ts` | Textos y avisos del diálogo de capítulo sin terminar. |
| `apps/desktop/src/api.ts` | Cliente IPC y selector de archivos. |
| `apps/desktop/src/types.ts` | Contrato de datos entre frontend y backend. |
| `apps/desktop/src/dev-mock.ts` | Backend en memoria para desarrollo y E2E. |
| `apps/desktop/src/themes.ts` | Catálogo de los 28 temas y sus grupos. |
| `apps/desktop/src/appearance.ts` | Panel Apariencia, temas y `localStorage`. |
| `apps/desktop/src/particles.ts` | Partículas del tema sobre `<canvas>`. |
| `apps/desktop/src/book-cover.ts` | Matiz estable del libro 3D según su ruta. |
| `apps/desktop/src/effects.ts` | Brillo especular, inclinación 3D y paralaje. |
| `apps/desktop/src/playback-nav.ts` | Reglas de Anterior y Siguiente. |
| `apps/desktop/src/wave.ts` | Onda `siriwave` conectada al audio real. |
| `apps/desktop/src/level.ts` | Volumen 0..1 a partir del dominio del tiempo. |
| `apps/desktop/src/voice-sim/engine.ts` | Simulación fonética y curvas de voz. |
| `apps/desktop/src/voice-sim/view.ts` | Ventana «Cómo se genera la voz». |
| `apps/desktop/src/styles/` | `base`, `themes`, `voice`, `wave` y `app` en orden. |
| `apps/desktop/src-tauri/src/commands.rs` | Comandos IPC y validación de rutas. |
| `apps/desktop/src-tauri/src/error.rs` | Códigos y mensajes que cruzan el IPC. |
| `apps/desktop/src-tauri/src/state.rs` | Base, sintetizador, descargas y raíz de audio. |
| `apps/desktop/src-tauri/tauri.conf.json` | Ventana, CSP, protocolo asset y bundles. |

## 16. Apariencia, temas y preferencias

El botón **Apariencia** abre un panel lateral con `inert` y `visibility: hidden`
mientras está cerrado, de modo que no recibe foco ni lectores de pantalla. Se
cierra con su botón, con el fondo oscurecido o con `Escape`.

Contiene:

- **Tema**: 28 diseños agrupados (Clásicos, Manga y anime, Series, Deportes,
  Editores y Personalizado). El tema `custom` parte de los colores actuales.
- **Colores propios**: fondo, paneles, texto, acento, acento 2 y aura. Elegir un
  color cambia a `custom`.
- **Efecto de partículas**: del tema, ninguno, ki, pétalos, lluvia neón,
  luciérnagas, estrellas, plumas, chispas mágicas o estrellas doradas.
- **Personaje del tema** y **portada del libro y del disco**: imágenes propias.
  Se leen con `FileReader.readAsDataURL`, se reducen en un `canvas` y nunca usan
  `blob:`. La portada se guarda por ruta de libro.
- **Tamaño y opacidad del personaje**, **color de acento**, **desenfoque**,
  **opacidad del cristal**, **redondeo**, **fondo propio**, **oscurecer** y
  **desenfocar el fondo**.
- Interruptores de **refracción líquida**, **partículas del tema** y **libro 3D
  con el mouse**. La refracción solo se activa por defecto en Chromium.
- **Restablecer tema**, que vuelve a los valores iniciales.

El libro 3D muestra el título real y un matiz estable derivado de la ruta del
libro, no del orden en la biblioteca. Con el interruptor activo, el puntero
inclina el libro y el reproductor y desplaza el personaje con un suavizado;
también dibuja el brillo especular de los paneles de cristal. Con movimiento
reducido, los efectos y las animaciones no se inician.

Las preferencias se guardan en `localStorage` bajo la clave `sonovia-ui`. Un
valor corrupto, un tema desconocido, números fuera de rango o imágenes que no
sean `data:image/` se descartan o se acotan al leerlas, así que la interfaz
siempre arranca. Los fallos de almacenamiento (modo privado, cuota) se ignoran.

La sección «Datos que guarda la GUI» describe los datos del backend;
`sonovia-ui` vive en el almacenamiento del WebView y no en `sonovia.db`.
