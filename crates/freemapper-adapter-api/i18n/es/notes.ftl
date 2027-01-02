# Líneas de progreso y avisos del motor (ADR 0092, etapa 3). El inglés es la referencia.
# Ids: progress- para líneas de progreso, warning- para avisos, word- para nombres dentro de
# otros mensajes. Un aviso recibe su prefijo de note-warning.

note-warning = aviso: { $text }

warning-other-zone = el área del mapa está en la zona UTM { $zone } (EPSG:{ $epsg }); freemapper vuelve a descargar todo en esa zona
warning-other-crs = el área del mapa está en otra cuadrícula (EPSG:{ $epsg }); freemapper vuelve a descargar todo en ella
warning-other-state = el área del mapa está ahora en los datos de otro estado federado; freemapper vuelve a descargar todo
warning-no-orthophoto = no hay ortofoto para esta zona del mapa; el mapa no tiene plantilla de ortofoto
warning-open-sources-buildings = los edificios proceden de OpenStreetMap: el registro de edificios tiene una restricción de publicación
warning-no-terrain = esta región aún no tiene modelo del terreno; el mapa no tiene plantilla de sombreado, pendiente, relieve ni nDSM, ni curvas de nivel, ni candidatos de terreno (taludes, montículos, depresiones, paredes rocosas), y las escaleras toman su dirección del lado largo
warning-terrain-area-uncovered = { $model } no tiene alturas para el { $percent } % del área del mapa (mar, extranjero o falta de datos); allí no hay curvas de nivel, sombreado ni pendiente
warning-beyond-coverage = una parte del área del mapa queda fuera de los estados federados admitidos. Está en el extranjero o en el mar. Los estados no tienen datos allí, así que la ortofoto puede salir en blanco y ALKIS no da edificios ni usos del suelo
# A warning whose text is an error.
warning-error = { $error }

## The project file

warning-scale-not-allowed = freemapper.toml: la escala 1:{ $scale } no es ninguna de las escalas de los mapas de { $kind } ({ $allowed }); freemapper-print rechazará el mapa
# `$german` is the name of a set's state in the German text; the English text reads it only
# so that both catalogs name the same variables.
warning-layer-entry-ignored = freemapper.toml: se ignoró la entrada { $key } de la capa { $german ->
       *[any] { $what }
    }: { $reason ->
        [name] no es un nombre de archivo simple
       *[unknown] no es una capa que freemapper conozca
    }

## Disk space

warning-disk-space-unreadable = no se puede leer el espacio libre en disco de { $path } ({ $error }), así que freemapper no lo comprueba

## Tiles

warning-tile-changed = la tesela { $tile } de { $product } cambió en el origen ({ $old } → { $new })
progress-ndsm-from-bdom = nDSM de la tesela { $tile } a partir del modelo de superficie (bDOM)

## Height models and orthophotos

word-model = { $kind ->
        [terrain] modelo del terreno
        [surface] modelo de superficie
       *[orthophoto] ortofoto
    } ({ $name })
progress-model-download = descargando { $model }
progress-model-read = leyendo { $model }
warning-model-unavailable = { $model } no disponible ({ $error }); no hay plantilla nDSM
warning-model-unavailable-kept = { $model } no disponible ({ $error }); se conserva el modelo de superficie descargado el { $fetched }
warning-model-tile-unavailable = { $model } de la tesela { $tile } no disponible ({ $error }); allí no hay plantilla nDSM
warning-model-tiles-missing = { $model } no tiene { $count ->
        [one] la tesela
        [many] las teselas
       *[other] las teselas
    } { $names } { $state ->
        [the-map-area] dentro del área del mapa
        [hamburg] dentro de Hamburgo
        [hesse] dentro de Hesse
        [north-rhine-westphalia] dentro de Renania del Norte-Westfalia
        [schleswig-holstein] dentro de Schleswig-Holstein
        [mecklenburg-vorpommern] dentro de Mecklemburgo-Pomerania Occidental
        [lower-saxony] dentro de Baja Sajonia
        [bavaria] dentro de Baviera
       *[other] dentro de { $state }
    }; las plantillas quedan vacías allí
warning-no-surface-stored = no hay ningún modelo de superficie guardado; ejecuta `freemapper fetch` con conexión para la plantilla nDSM
warning-orthophoto-gaps = la ortofoto no tiene imagen para el { $percent } % de la zona del mapa; allí queda en blanco
progress-surface-kept = freemapper conserva el modelo de superficie descargado el { $fetched } para la plantilla nDSM
progress-surface-tiles-kept = freemapper conserva el modelo de superficie en caché de { $count ->
        [one] la tesela
        [many] las teselas
       *[other] las teselas
    } { $names } para la plantilla nDSM
progress-orthophoto-unchanged = ortofoto sin cambios
progress-orthophoto-unchanged-dated = ortofoto sin cambios ({ $label } { $date })
progress-orthophoto-download = descargando la ortofoto de { $provider } { $service }
progress-k-five-unchanged = plantilla K5 sin cambios
progress-k-five-download = descargando el mapa K5 (1:5000) del WMS del Geoportal Berlin
warning-k-five-unavailable = la plantilla del mapa K5 no está disponible ({ $detail }); omitida

## The state border

progress-beyond-border = el área del mapa llega más allá de la frontera del estado federado; al otro lado las plantillas quedan vacías allí donde terminan la ortofoto y los modelos de altura de { $provider }. ALKIS y OSM vienen de ambos estados
progress-beyond-border-no-data = el área del mapa llega más allá de la frontera del estado federado; no hay datos de { $provider } para { $tiles }, así que las plantillas quedan vacías allí

## OSM

warning-osm-extract-missing-kept = no hay ningún extracto de OSM en caché; se conservan los candidatos de OSM guardados del { $date }
progress-osm-extract-read = leyendo el extracto de OSM { $region } del { $date }
progress-osm-candidates = { $count } elementos candidatos de OSM

progress-osm-buildings = Edificios de OpenStreetMap: { $count }
## Permit notes

progress-permits-fetch = obteniendo datos de { $source } para las notas de permisos
progress-permits-osm = leyendo el extracto de OSM { $region } del { $date } para las notas de permisos
progress-permits-stored = leyendo los datos guardados de las notas de permisos
warning-permits-source-unreachable = no se pudo leer { $source }, así que las notas de permisos lo omiten: { $error }
warning-permits-osm-no-extract = no hay ningún extracto de OSM en caché para esta área del mapa, así que las notas de permisos omiten OSM; `freemapper fetch` lo descarga

## ALKIS

warning-alkis-coverage-unknown = se desconoce la cobertura de edificios de { $cadastre }; ejecuta `freemapper fetch` con conexión para registrarla
progress-alkis-buildings-download = descargando los edificios de { $cadastre }
progress-alkis-buildings = { $count } edificios de { $cadastre }
warning-alkis-no-buildings = no se encontraron edificios de { $cadastre } en el área del mapa
warning-buildings-service-down-osm = no se pudieron leer los edificios de { $cadastre } ({ $error }); los edificios proceden de OpenStreetMap
warning-buildings-service-down-kept = no se pudieron leer los edificios de { $cadastre } ({ $error }); se conservan los edificios descargados el { $fetched }
progress-alkis-skipped = se omitieron { $count } elementos de { $cadastre }: { $list }
warning-alkis-buildings-changed = los edificios de { $cadastre } cambiaron en el origen ({ $changes })
progress-alkis-no-land-use-stored = no hay usos del suelo de { $cadastre } guardados; ejecuta `freemapper fetch` con conexión para los candidatos de zonas prohibidas
progress-alkis-land-use-download = descargando los usos del suelo de { $cadastre }
progress-alkis-land-use-parts = { $count } partes de uso del suelo de { $cadastre }
warning-alkis-land-use-kept = usos del suelo de { $cadastre } no disponibles ({ $error }); se conservan los guardados
warning-alkis-land-use-removed = usos del suelo de { $cadastre } no disponibles ({ $error }); los guardados ya no cubren el área del mapa, así que freemapper los eliminó
warning-alkis-land-use-none = usos del suelo de { $cadastre } no disponibles ({ $error }); no hay candidatos de zonas prohibidas

## The Berlin layers

progress-berlin-none-stored = no hay estructuras ALKIS de Berlín guardadas; ejecuta `freemapper fetch` con conexión para escaleras, muros, árboles y copas
progress-berlin-removing = eliminando las capas de Berlín guardadas: el área del mapa ya no está cerca de Berlín
progress-berlin-download = descargando estructuras ALKIS de Berlín, catastro de árboles, levantamiento de calles y capas de puntos
progress-berlin-features = { $count } elementos de { $file } de Berlín
warning-berlin-layer-kept = { $file } de Berlín no disponible ({ $detail }); se conserva la capa guardada
warning-berlin-layer-skipped = { $file } de Berlín no disponible ({ $detail }); capa omitida
error-extra-layer-unknown = no es una capa de { $folder }
warning-berlin-buildings-missing = no hay edificios de ALKIS guardados para esta área en Berlín; ejecuta `freemapper fetch` para obtenerlos del Geoportal Berlin

## The full ALKIS layers (NAS)

progress-nas-none-stored = no hay estructuras ALKIS completas guardadas; ejecuta `freemapper fetch` con conexión para muros, vallas, setos y puentes
progress-nas-removing = eliminando las capas ALKIS completas guardadas: el área del mapa ya no está en un estado federado con servicio NAS
warning-nas-folder-outside = capas ALKIS completas omitidas ({ $folder } sale de la carpeta del proyecto)
progress-nas-download = descargando las estructuras ALKIS completas (NAS)
progress-nas-features = { $count } elementos de { $file } de ALKIS NAS
progress-nas-skipped = se omitieron { $count } elementos de { $file } de ALKIS NAS: { $list }
warning-nas-layer-kept = { $file } de ALKIS NAS no disponible ({ $detail }); se conserva la capa guardada
warning-nas-layer-skipped = { $file } de ALKIS NAS no disponible ({ $detail }); capa omitida

## The objects of a landscape model (ATKIS Basis-DLM)

progress-dlm-none-stored = no hay objetos del ATKIS Basis-DLM guardados; ejecuta `freemapper fetch` con conexión para manantiales, cuevas, torres, monumentos y fuentes
progress-dlm-removing = eliminando las capas guardadas del ATKIS Basis-DLM: el área del mapa ya no está en un estado federado que lo ofrezca
warning-dlm-folder-outside = capas del ATKIS Basis-DLM omitidas ({ $folder } sale de la carpeta del proyecto)
progress-dlm-download = descargando los objetos del ATKIS Basis-DLM
progress-dlm-features = { $count } elementos de { $file } del ATKIS Basis-DLM
progress-dlm-skipped = se omitieron { $count } elementos de { $file } del ATKIS Basis-DLM: { $list }
warning-dlm-layer-kept = { $file } del ATKIS Basis-DLM no disponible ({ $detail }); se conserva la capa guardada
warning-dlm-layer-skipped = { $file } del ATKIS Basis-DLM no disponible ({ $detail }); capa omitida

## Tree cadastres

progress-trees-none-stored = no hay catastro municipal de árboles guardado; ejecuta `freemapper fetch` con conexión para los árboles individuales
progress-trees-removing = eliminando los catastros de árboles guardados: el área del mapa ya no está en una ciudad que tenga uno
warning-trees-folder-outside = catastros municipales de árboles omitidos ({ $folder } sale de la carpeta del proyecto)
progress-trees-download = descargando los catastros municipales de árboles
progress-trees-count = { $count } árboles de { $id }
progress-trees-skipped = se omitieron { $count } árboles de { $id }: { $list }
warning-trees-kept = catastro de árboles de { $id } no disponible ({ $detail }); se conserva el guardado
warning-trees-skipped = catastro de árboles de { $id } no disponible ({ $detail }); árboles omitidos

## Deriving the templates

progress-writing = escribiendo { $path }
progress-contours-steep = curvas de nivel cada { $interval } m: el terreno es tan empinado que las curvas de nivel cada { $default } m se juntarían; una equidistancia de { $default } m fijada en el proyecto las conserva (`--contour-interval { $default }`)
progress-no-ndsm-recorded = no hay nDSM registrado; ejecuta `freemapper fetch` para la plantilla nDSM
warning-ndsm-tile-invalid = tesela nDSM no válida { $tile } en freemapper.toml; omitida
warning-ndsm-not-cached = nDSM { $tile } no está en caché; ejecuta `freemapper fetch`
warning-ndsm-unreadable = nDSM { $tile } ilegible ({ $error }); borra { $path } y ejecuta `freemapper fetch`
warning-surface-unusable = modelo de superficie inutilizable ({ $error }); ejecuta `freemapper fetch`

## Downloads and the cache

progress-downloading = descargando { $url }
progress-retry-wait = el servicio está ocupado; nuevo intento en { $seconds } s
progress-downloaded = descargados { $megabytes } MB
progress-downloaded-of = descargados { $megabytes } MB de { $total } MB
warning-tile-cached-older = se usa la tesela { $tile } de { $product } en caché, publicada el { $published } (no se descargó la más nueva, del { $newer })
progress-point-cloud-not-published = no hay nube de puntos láser publicada para la tesela { $tile }
progress-point-cloud-cached = nube de puntos { $tile } en caché
progress-photo-tiles = modelo de fotos aéreas: tesela { $done } de { $total }
warning-point-cloud-no-cached = no hay nube de puntos en caché para la tesela { $tile }; allí no hay candidatos de vegetación
warning-point-cloud-unavailable-skipped = nube de puntos { $tile } no disponible ({ $reason }); allí no hay candidatos de vegetación
warning-point-clouds-unavailable = las nubes de puntos láser no están disponibles ({ $reason }); los candidatos de vegetación usan las teselas en caché, si las hay
progress-photo-model = descargando el modelo de fotos aéreas del IGN ({ $megabytes } MB, una sola vez)
warning-photo-model-unavailable = el modelo de fotos aéreas no está disponible ({ $reason }); el mapa no tiene vegetación obtenida de la ortofoto
warning-photo-no-orthophoto = no hay ortofoto para esta zona del mapa; el mapa no tiene vegetación obtenida de la ortofoto
warning-photo-no-model = el modelo de fotografía aérea no está en la caché (falta { $path }); el mapa no tiene vegetación obtenida de la ortofoto. Ejecute `freemapper fetch` con conexión
warning-photo-no-residential = los datos de OSM guardados no incluyen las zonas residenciales, por lo que el mapa no tiene vegetación de la ortofoto; ejecute de nuevo `freemapper fetch`
warning-photo-kept-map = el mapa existente no incluye templates/candidates-photo.omap: ábralo en OpenOrienteering Mapper (Templates > Open template…) o vuelva a escribir el mapa con force (el antiguo se conserva como .omap.bak)
warning-photo-no-residential-area = OpenStreetMap no tiene zonas residenciales en esta zona del mapa, por lo que puede haber jardines privados coloreados; compruebe si las áreas obtenidas de la ortofoto están en terreno privado
progress-no-point-clouds = aún no hay nubes de puntos láser para la vegetación aquí: el estado federado no publica ninguna que freemapper pueda leer, o no en el sistema de coordenadas del mapa
warning-point-clouds-not-fetched = se eligió la vegetación, pero no hay nubes de puntos descargadas; ejecuta `freemapper fetch` para descargarlas
warning-point-cloud-unreadable = nube de puntos { $tile } ilegible ({ $error }); borra { $path } y ejecuta `freemapper fetch`
warning-osm-extract-nearest = no hay un extracto de OSM a menos de 100 m de la zona. Se lee el más cercano, { $extract }
warning-osm-disk-full-cached = el disco está lleno, así que freemapper usa el extracto de OSM en caché del { $date }. Libera espacio y ejecuta `freemapper fetch` otra vez para obtener uno más reciente
warning-osm-geofabrik-unavailable = Geofabrik no disponible ({ $error }); se usa el extracto de OSM en caché del { $date }
warning-osm-extract-damaged = el extracto de OSM { $file } de la caché está dañado ({ $error }); freemapper lo ha eliminado
progress-osm-extract-cached = extracto de OSM { $region } del { $date } en caché
progress-osm-extract-download = descargando { $url } (unos { $megabytes } MB)

## Schleswig-Holstein

## Tile lists and dates of the height models

warning-model-tile-cells-empty = tesela { $tile } de { $model }: { $count } celdas del área del mapa no tienen altura
warning-centre-tile-missing = falta la tesela { $tile } de { $model } en el centro del área del mapa, así que no hay fecha
warning-centre-tile-unlisted = la lista de teselas no nombra ninguna tesela { $tile } de { $model } en el centro del área del mapa, así que no hay fecha

## Rhineland-Palatinate

## Hesse

## Lower Saxony

warning-lgln-no-date-unlisted = { $model }: sin fecha, el STAC no lista ninguna tesela en el centro del área del mapa

## Mecklenburg-Vorpommern

## North Rhine-Westphalia

## After `init`

note-scale-outside-norm = nota: 1:5000 no figura en la norma de sprint; freemapper-print avisa de ello y los símbolos se quedan al 100 %
note-scale-unusual = nota: 1:{ $scale } no es una escala habitual para este tipo de mapa (las habituales son { $usual }); los archivos a esta escala pueden quedar fuera de la norma IOF

## The detail of an error with many forms: a place, a layer

error-place-not-an-osm-id = { $id } no es un id de OSM como way/992423119
error-place-invalid-answer = respuesta no válida de la búsqueda de lugares: { $detail }
error-place-not-found = no se encontró { $id }. Nominatim solo lista objetos de OSM con etiquetas, así que una vía exterior sin etiquetar de un multipolígono no aparece. Usa en su lugar la relación del multipolígono (--osm relation/<id>), o guarda el contorno como GeoJSON y usa --geojson
error-place-is-a-point = { $id } es un punto, no un área; elige su recinto (una vía o una relación)
error-place-no-such-part = { $id } tiene { $count ->
        [one] 1 parte
        [many] { $count } de partes
       *[other] { $count } partes
    }; no existe la parte { $part }
error-place-several-parts = { $id } es un área de { $count } partes separadas ({ $sizes }). Un área de mapa es un solo polígono: elige una parte con --part <n> (1 es la mayor), o guarda como GeoJSON el contorno que quieras y usa --geojson
error-layer-not-a-world-file = { $path }: no es un world file
error-layer-file = { $path }: { $detail }
error-layer-detail = { $detail }
error-layer-no-preview = no hay vista previa de { $layer }; capas con vista previa: { $names }
error-layer-no-ndsm-published = no se publica ningún nDSM para las teselas de esta área del mapa, así que no hay plantilla ndsm
error-layer-not-made = { $layer }: aún no se ha creado; ejecuta { $step ->
        [fetch] freemapper fetch o run (MCP: start_pipeline); solo Berlín
        [export] freemapper export o run (MCP: start_pipeline)
       *[derive] freemapper derive o run (MCP: start_pipeline)
    }
warning-ocad-no-background = { $error }; el mapa OCAD no recibe ningún fondo de ello
warning-map-preview-failed = el mapa está escrito, pero falta su vista previa: { $error }
warning-map-kept-outdated = el área del mapa o los ajustes cambiaron después de escribir el mapa. El mapa se conservó, pero las capas de candidatos son nuevas, así que algunos objetos pueden faltar en ambos. Reemplaza el mapa con --force para tenerlos todos (el antiguo queda como .omap.bak)
warning-training-mtbo-building-gaps = MTBO – { $count } separaciones entre edificios inferiores al mínimo ISMTBOM.
warning-training-mtbo-short-ways = Revisa en Mapper las vías cortas de trazo discontinuo del mapa de entrenamiento de MTBO. Hay { $count } tramos por debajo de la longitud mínima de ISMTBOM.
warning-training-mtbo-way-gaps = MTBO – { $length } mm con solapamientos o separaciones insuficientes entre caminos.
warning-training-no-tree-cover = el mapa de entrenamiento conserva entero el terreno abierto de los parques: falta la cobertura arbórea (data/tree-cover.tif); ejecuta `freemapper derive` otra vez
warning-stored-raster-unreadable = { $path } no se puede leer ({ $error }); el mapa se hace sin este archivo. Borra el archivo y ejecuta `freemapper run` de nuevo
warning-ocad-no-paper-frames = el punto de partida OCAD aún no tiene marcos de papel; están en templates/paper-frame.omap, una plantilla para OOM
warning-paper-frames-left-out = marcos de papel omitidos en templates/paper-frame.omap: { $count }; están demasiado lejos del mapa para un mapa de OOM; acércalos al área del mapa en la página del área

