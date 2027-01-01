warning-bdom-tile-unavailable = modelo de superficie (bDOM) de la tesela { $tile } no disponible ({ $error }); allí no hay plantilla nDSM
warning-bdom-unavailable = modelo de superficie (bDOM) no disponible ({ $error }); no hay plantilla nDSM para { $tiles }
warning-archive-passed-over = { $model }: no se pudo leer un archivo ({ $error }); se omitió y las teselas del área del mapa salen de los demás archivos
warning-archive-directory-kept = { $model }: no se pudo leer un archivo ({ $error }); se usa su directorio guardado de una ejecución anterior, así que no se nota una tesela que el LVGL haya sustituido desde entonces
warning-surface-older-than-orthophoto = el modelo de superficie (bDOM { $surface }) es más antiguo que la ortofoto ({ $photo }); puede que falten edificios nuevos en el nDSM
progress-orthophoto-in-leaf = la ortofoto se tomó el { $date }, con los árboles con hojas; sus copas ocultan lo que hay debajo
progress-orthophoto-bare = la ortofoto se tomó el { $date }, con los árboles sin hojas
warning-lgln-orthophoto-kept = ortofoto (LGLN WMS): { $reason }; se conservan la ortofoto guardada y su fecha de vuelo { $date }
warning-lgln-orthophoto-undated = ortofoto (LGLN WMS): sin fecha de vuelo, { $reason }
word-stac-no-image = el STAC no lista ninguna imagen en el centro del área del mapa
word-stac-no-answer = la búsqueda STAC no dio una respuesta utilizable ({ $error })
warning-downloadcenter-no-file = el Downloadcenter no tiene ningún archivo para { $places }
warning-downloadcenter-no-file-empty = el Downloadcenter no tiene ningún archivo para { $places }; { $count ->
        [one] la tesela { $names } quedó vacía
        [many] las teselas { $names } quedaron vacías
       *[other] las teselas { $names } quedaron vacías
    }
progress-feinkartierung-none-stored = no hay Feinkartierung de Hamburgo guardada; ejecuta `freemapper fetch` con conexión para barandillas, muros, escaleras y mobiliario urbano
progress-feinkartierung-removing = eliminando la Feinkartierung de Hamburgo guardada: el área del mapa ya no está en Hamburgo
progress-feinkartierung-download = descargando la Feinkartierung de Hamburgo (espacio de calles y zonas verdes públicas)
progress-feinkartierung-features = { $count } elementos de { $file } de la Feinkartierung
warning-feinkartierung-layer-kept = { $file } de la Feinkartierung no disponible ({ $detail }); se conserva la capa guardada
warning-feinkartierung-layer-skipped = { $file } de la Feinkartierung no disponible ({ $detail }); capa omitida
progress-tile-index-download = descargando el índice de teselas de { $product }
progress-tile-cached = { $tile } en caché
progress-surface-blocks = leyendo { $count } de los { $total } bloques de la tesela { $tile } del modelo de superficie ({ $megabytes } MB)
progress-surface-whole = la tesela { $tile } del modelo de superficie se descarga entera: { $reason }
warning-ndsm-no-cached = no hay nDSM en caché para la tesela { $tile }
warning-ndsm-tile-unavailable-cached = tesela nDSM { $tile } no disponible ({ $reason }); se usa el archivo en caché
warning-ndsm-tile-unavailable-skipped = tesela nDSM { $tile } no disponible ({ $reason }); omitida
warning-file-check-failed = no se pudo comprobar si { $file } sigue vigente ({ $reason }); se usa el archivo en caché y, sin preguntar, los demás archivos en caché de este servidor
warning-ldbv-no-buildings-file = no hay archivo de edificios para la tesela { $tile } en el servidor; puede que falten edificios allí
progress-ndsm-not-published = no hay nube de puntos nDSM publicada para la tesela { $tile }
progress-ndsm-cached = nDSM { $tile } en caché
warning-point-cloud-unavailable-cached = nube de puntos { $tile } no disponible ({ $reason }); se usa el archivo en caché
warning-osm-nrw-nearest = no hay ningún extracto de distrito de Renania del Norte-Westfalia a menos de 100 m del área; se lee el más cercano, { $district }
progress-sh-bdom-download = descargando la tesela bDOM { $tile } ({ $megabytes } MB, { $index } de { $total })
progress-sh-dgm-not-in-atom = la tesela DGM1 { $tile } no está en el directorio INSPIRE ATOM; descargando su XYZ ({ $megabytes } MB)
progress-sh-dgm-atom-unreadable = la tesela DGM1 { $tile } del directorio INSPIRE ATOM no se puede leer ({ $error }); descargando su XYZ ({ $megabytes } MB)
progress-sh-tile = tesela { $tile }: { $text }
progress-sh-download-again = tesela { $tile }: la descarga no se puede leer ({ $message }); descargándola otra vez
warning-sh-portal-no-date = el Downloadportal no da fecha para la tesela { $tile } de { $model }
warning-sh-dgm-xyz-used = la tesela DGM1 { $tile } no está en el directorio INSPIRE ATOM; se usó su XYZ del Downloadportal
warning-sh-dgm-xyz-used-unreadable = la tesela DGM1 { $tile } del directorio INSPIRE ATOM no se puede leer ({ $error }); se usó su XYZ del Downloadportal
warning-tlbg-surveys-mixed = las alturas de esta área del mapa proceden de dos levantamientos del TLBG: { $older } para { $names }, { $newer } para las demás teselas; las curvas de nivel y el nDSM unen alturas medidas con años de diferencia
warning-list-unreadable-kept = no se pudo leer la lista de teselas de { $model } ({ $error }); se usó la guardada de una ejecución anterior
warning-portal-list-unreadable-kept = no se pudo leer la lista de teselas de { $model } del Downloadportal ({ $error }); se usó la guardada de una ejecución anterior
warning-surface-much-older = { $model } es de { $surface } y la ortofoto de { $flight }. Puede que al nDSM le falten edificios y árboles más recientes.
warning-rp-list-features-unusable = { $count } elementos de la lista de teselas no tienen una clave de tesela utilizable; omitidos
warning-rp-list-unreadable-kept = no se pudo leer la lista de teselas del LVermGeo RP ({ $error }); se usó la guardada de una ejecución anterior
warning-rp-metalink-not-kept = no se conservó el Metalink del LVermGeo RP: { $error }
warning-rp-metalink-unreadable-kept = no se pudo leer el Metalink del LVermGeo RP de { $model } ({ $detail }); se usó el guardado de una ejecución anterior
warning-rp-metalink-unreadable = no se pudo leer el Metalink del LVermGeo RP de { $model } ({ $detail }), así que las teselas para las que su lista no da año de vuelo quedan sin alturas
warning-rp-tile-without-name = tesela { $tile } de { $model }: este cuadrado de 1 km no tiene alturas en el mapa. La lista de teselas del LVermGeo RP (Laserbefliegung) { $note } para él, así que no se conoce el nombre del archivo{ $either ->
        [metalink] , y su Metalink tampoco nombra ningún archivo para él
       *[none] {""}
    }
warning-rp-centre-no-date = la tesela { $tile } de { $model } no tiene fecha: la lista de teselas del LVermGeo RP (Laserbefliegung) { $note } para ella
word-rp-list-neither = no da ni año de vuelo ni días de vuelo
word-rp-list-no-days = no da días de vuelo
word-rp-list-no-year = no da año de vuelo
word-rp-list-days-unreadable = da días de vuelo { $days } que no se pueden leer
word-rp-list-disagree = da días de vuelo { $days } y un año de vuelo { $year } que no coinciden en un mismo año
warning-hvbg-undated = la lista de metadatos no tiene un Bildflugdatum legible para la tesela { $tiles }; sus registros en el proyecto no llevan fecha de vuelo
warning-hvbg-undated-more = la lista de metadatos no tiene un Bildflugdatum legible para la tesela { $tiles } y { $more } más; sus registros en el proyecto no llevan fecha de vuelo
warning-hvbg-list-unreadable-older = no se pudo leer la nueva lista de metadatos del HVBG { $name } ({ $detail }); se usa la lista anterior { $older }
warning-lgln-no-date = { $model }: sin fecha ({ $error })
warning-mv-list-failed-date-kept = { $error }; el modelo guardado conserva su fecha registrada
warning-mv-cells-empty = { $model }: { $count } celdas dentro de las teselas de Mecklemburgo-Pomerania Occidental no tienen altura
warning-mv-centre-no-date = { $model }: sin fecha para la tesela central { $tile }
warning-list-rows-unusable = { $count } filas de la lista de teselas de { $model } no tienen un nombre de tesela utilizable; omitidas
warning-list-rows-undated = { $count } filas de la lista de teselas de { $model } no tienen una fecha legible
warning-nrw-list-older = la lista de teselas de { $model } del servidor es del { $server }, más antigua que la guardada, del { $kept }; se usó la guardada
warning-nrw-list-no-date = la lista de teselas no da fecha para la tesela { $tile } de { $model }
