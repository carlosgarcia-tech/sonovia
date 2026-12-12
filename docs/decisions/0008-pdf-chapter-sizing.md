# ADR 0008 — Capítulos de PDF por cantidad de texto

- Estado: aceptado
- Fecha: 2026-12-12
- Etapa: 8

## Contexto

El ADR 0002 decidió que un PDF sin marcadores utilizables se partiera en un
capítulo por página. En la práctica eso produce capítulos de dos minutos: un
libro de 180 páginas genera 180 capítulos, uno de 285 genera 285 y uno de 460
genera 460. Incluso con marcadores, muchas entradas son secciones de una sola
página, así que un PDF de 20 páginas puede terminar en 20 capítulos.

Una página no es una unidad estable de contenido: una portada, un índice o una
figura apenas tienen texto, mientras que una página densa puede superar los
5.000 caracteres. Agrupar por un número fijo de páginas hereda esa variación.

El objetivo de producto es que un capítulo ronde los 30 minutos de audio, que
en español equivalen a unos 30.000 caracteres.

## Decisión

La estructura de capítulos de un PDF se decide por **cantidad de texto**:

- Al abrir el PDF se extrae y limpia el texto de cada página una vez, y se
  guarda solo su longitud en caracteres.
- **Con marcadores**: cada entrada propone un corte. La entrada se conserva
  como nuevo capítulo solo si el capítulo abierto ya reúne 30.000 caracteres;
  si no, sus páginas se suman al capítulo anterior y se conserva el título y el
  nivel del primero. Un capítulo final corto también se une al anterior.
- **Sin marcadores**: se abre un capítulo nuevo en la primera página que deja
  el capítulo anterior con 30.000 caracteres o más. Un capítulo final corto se
  une al anterior.
- Las páginas vacías (portadas, figuras, separadores) no abren capítulos: solo
  suman cero al acumulado.
- Si una página no se puede medir, se registra un aviso y se agrupa por páginas
  con un objetivo de 15, para no volver ininspeccionable un libro por una sola
  página defectuosa.

La constante `TARGET_CHAPTER_CHARS = 30_000` vive en `sonovia-document`; el
dominio y la aplicación no conocen páginas ni caracteres.

### Alternativas descartadas

- **Un número fijo de páginas**: es barato, pero no mide contenido real y
  produce capítulos muy cortos en libros con muchas figuras o portadas.
- **Detección de encabezados por tamaño de fuente**: `pdf-extract` entrega
  texto plano sin estilos fiables; una heurística así sería impredecible.
- **Extraer texto con `pdftotext`**: añade una dependencia externa por
  plataforma, justo lo que el ADR 0007 eliminó para el audio.
- **Persistir las longitudes en SQLite**: evitaría remedir en cada apertura,
  pero exige una migración de esquema y no cambia el resultado. Queda como
  optimización futura si el costo de apertura molesta en libros enormes.

## Consecuencias

- Un PDF de 180 páginas pasa de 180 capítulos a unos 10; uno de 285 a unos 17
  y uno de 460 a unos 25, con capítulos de ~30.000 caracteres.
- Los capítulos son más largos de escuchar y el ensamblado genera menos
  archivos, sin cambiar el formato de audio ni el manifiesto.
- Abrir un PDF cuesta una extracción completa: se midieron ~31 ms por página,
  es decir, unos 14 segundos para 460 páginas. Extraer un capítulo después lee
  solo su rango.
- Un capítulo puede superar el objetivo cuando un único capítulo de marcador es
  muy largo o cuando el último tramo se une al anterior.
- Un PDF escaneado sin capa de texto produce un único capítulo vacío, que
  `extract_chapter` rechaza con `E_DOC_EMPTY`. Antes producía una página vacía
  por capítulo; el diagnóstico es el mismo pero con menos ruido.
- Las pruebas usan páginas densas generadas en código, sin PDFs binarios en el
  repositorio.
