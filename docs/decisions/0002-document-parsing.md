# ADR 0002 — Librerías y modelo de capítulos para importar libros

- Estado: aceptado (agrupación de capítulos actualizada por el ADR 0008)
- Fecha: 2026-12-11

> **Actualización (ADR 0008):** los capítulos de PDF ya no son una página por
> defecto. Se agrupan por cantidad de texto, unos 30.000 caracteres por capítulo.

## Contexto

La Etapa 2 debía importar EPUB completo y PDF básico desde Rust, sin OCR, sin
Python y sin agregar dependencias innecesarias. El resultado debía exponer
metadatos, capítulos y texto seleccionable por capítulo, manteniendo el dominio
libre de infraestructura.

Los requisitos concretos eran:

- EPUB 2 (NCX) y EPUB 3 (documento de navegación).
- PDF con marcadores; respaldo cuando no hay marcadores.
- No cargar ni extraer el libro completo durante un `inspect`.
- Errores tipados para formato, cifrado, parser, vacío y capítulo inexistente.
- Detección de formato confiable aunque la extensión esté mal.
- Pruebas reproducibles sin binarios opacos en el repositorio.

## Decisión

### EPUB: `rbook 0.7.13`

Se evaluó `epub 2.1.6`, que funciona pero está bajo **GPL-3.0-or-later**, una
licencia incompatible con el objetivo MIT del proyecto. `rbook` es
**Apache-2.0**, se usa con `default-features = false` y cubre exactamente lo
necesario: paquete, metadatos, spine, manifiesto, índice y lectura de recursos.

- Índice NCX y EPUB 3 se leen a través de la misma API de TOC.
- Los destinos del TOC se mapean a posiciones del spine.
- Entradas que apuntan al mismo recurso se fusionan, porque la extracción es por
  recurso.
- Un TOC ausente o no mapeable produce un capítulo por documento del spine
  (`Sección N`) y un aviso no fatal.
- Los huecos antes del primer destino se agrupan como `Inicio`.

### PDF: `pdf-extract 0.12.1` + `lopdf 0.42`

`pdf-extract` es **MIT** y reexporta `lopdf`, así que no se agrega una segunda
versión del lector PDF.

- `lopdf` aporta catálogo, metadatos (`Info`, `Lang`) y marcadores.
- El texto se extrae página a página con `output_doc_page` y `PlainTextOutput`.
  Se evita `extract_text_by_pages` porque esa función puede detenerse en
  silencio ante un error de página; aquí el error se propaga.
- Sin marcadores utilizables, las páginas se agrupan por cantidad de texto
  (`Páginas 1-18`, ...), con un objetivo de unos 30.000 caracteres.
- Marcadores duplicados en la misma página se fusionan; el primero conserva el
  título. El orden se normaliza por página porque hay PDF reales con TOC fuera
  de orden.
- Solo se extraen las páginas del capítulo solicitado. En un PDF complejo la
  extracción puede costar segundos por página; un `inspect` nunca la ejecuta.

### XHTML a texto: `quick-xml 0.42` con `escape-html`

No se agregó un parser HTML completo. El extractor es consciente de bloques:
`p`, `div`, encabezados, listas, tablas y similares separan párrafos; `<pre>`
conserva saltos y sangría; `script`, `style`, `head`, `svg` y `math` se
descartan. Los espacios se colapsan dentro de cada párrafo, pero no se
reescriben palabras: la normalización lingüística sigue siendo responsabilidad
de `sonovia-text`.

### Detección de formato

Primero se leen los magic bytes (`%PDF-` y la firma ZIP de EPUB); la extensión
solo se usa como respaldo. Un archivo que no sea EPUB ni PDF termina en
`DocumentError::UnsupportedFormat`.

### Fixtures de prueba

`sonovia-test-support` es un crate de desarrollo que construye EPUB y PDF
pequeños en código. Esto evita binarios opacos, permite variar TOC, spine,
marcadores y metadatos por caso, y mantiene las pruebas legibles.

## Consecuencias

- El workspace sube su MSRV a **Rust 1.88** por `rbook`.
- La licencia del proyecto puede seguir siendo MIT; `rbook` es Apache-2.0 y el
  resto de las dependencias nuevas son MIT.
- La estructura de capítulos es predecible y explicable, pero no infalible:
  depende de que el libro traiga índice o marcadores útiles. No se usan
  heurísticas de tamaño de fuente.
- Los libros escaneados no se pueden leer: no hay OCR y un capítulo sin texto
  produce `E_DOC_EMPTY`.
- Los documentos cifrados se rechazan con `E_DOC_ENCRYPTED`; no hay solicitud de
  contraseña en esta etapa.
- La extracción PDF puede ser lenta en páginas complejas, pero el costo se paga
  solo por el capítulo elegido.
