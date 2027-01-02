# Progress lines and warnings of the engine (ADR 0092, stage 3). English is the reference.
# Ids: progress- for progress lines, warning- for warnings, word- for names inside other
# messages. A warning gets its prefix from note-warning.

note-warning = advarsel: { $text }

warning-other-zone = kortområdet ligger i UTM-zone { $zone } (EPSG:{ $epsg }); freemapper henter alt igen i den zone
warning-other-crs = kortområdet ligger i et andet koordinatnet (EPSG:{ $epsg }); freemapper henter alt igen i det
warning-other-state = kortområdet ligger nu i en anden delstats data; freemapper henter alt igen
warning-no-orthophoto = der findes intet ortofoto for dette kortudsnit; kortet har ingen ortofotoskabelon
warning-open-sources-buildings = bygningerne kommer fra OpenStreetMap: bygningsregistret har en begrænsning på offentliggørelse
warning-no-terrain = denne region har endnu ingen terrænmodel; kortet har ingen skyggerelief-, hældnings-, relief- eller nDSM-skabelon, ingen højdekurver og ingen terrækandidater (skrænter, knolde, fordybninger, klippevægge), og trapper får deres retning fra den lange side
warning-terrain-area-uncovered = { $model } har ingen højder for { $percent } % af kortområdet (hav, udland eller hul i data); der er ingen højdekurver, skyggerelief eller hældning der
warning-beyond-coverage = en del af kortområdet ligger uden for de understøttede delstater. Den ligger i udlandet eller på havet. Delstaterne har ingen data dér, så ortofotoet kan være hvidt, og ALKIS giver ingen bygninger eller arealanvendelse
# A warning whose text is an error.
warning-error = { $error }

## The project file

warning-scale-not-allowed = freemapper.toml: målestok 1:{ $scale } er ikke en af målestokkene for kort af typen { $kind } ({ $allowed }); freemapper-print vil afvise kortet
# `$german` is the name of a set's state in the German text; the English text reads it only
# so that both catalogs name the same variables.
warning-layer-entry-ignored = freemapper.toml: ignorerede { $german ->
       *[any] { $what }
    }-lagindgangen { $key }: { $reason ->
        [name] ikke et almindeligt filnavn
       *[unknown] intet lag, freemapper kender
    }

## Disk space

warning-disk-space-unreadable = kan ikke læse den ledige diskplads for { $path } ({ $error }), så freemapper kontrollerer den ikke

## Tiles

warning-tile-changed = { $product }-flisen { $tile } er ændret hos leverandøren ({ $old } → { $new })
progress-ndsm-from-bdom = nDSM for flisen { $tile } fra overflademodellen (bDOM)

## Height models and orthophotos

word-model = { $kind ->
        [terrain] terrænmodel
        [surface] overflademodel
       *[orthophoto] ortofoto
    } ({ $name })
progress-model-download = henter { $model }
progress-model-read = læser { $model }
warning-model-unavailable = { $model } utilgængelig ({ $error }); ingen nDSM-skabelon
warning-model-unavailable-kept = { $model } utilgængelig ({ $error }); beholdt overflademodellen hentet den { $fetched }
warning-model-tile-unavailable = { $model } for flisen { $tile } utilgængelig ({ $error }); ingen nDSM-skabelon dér
warning-model-tiles-missing = { $model } har ingen { $count ->
        [one] flise
       *[other] fliser
    } { $names } inden for { $state ->
        [the-map-area] kortområdet
        [hamburg] Hamburg
        [hesse] Hessen
        [north-rhine-westphalia] Nordrhein-Westfalen
        [schleswig-holstein] Slesvig-Holsten
        [mecklenburg-vorpommern] Mecklenburg-Vorpommern
        [lower-saxony] Niedersachsen
        [bavaria] Bayern
       *[other] { $state }
    }; skabelonerne forbliver tomme dér
warning-no-surface-stored = ingen overflademodel gemt; kør `freemapper fetch` online for nDSM-skabelonen
warning-orthophoto-gaps = ortofotoet har intet billede for { $percent } % af kortområdet; der er det hvidt
progress-surface-kept = freemapper beholder overflademodellen hentet den { $fetched } til nDSM-skabelonen
progress-surface-tiles-kept = freemapper beholder den cachede overflademodel for { $count ->
        [one] flisen
       *[other] fliserne
    } { $names } til nDSM-skabelonen
progress-orthophoto-unchanged = ortofoto uændret
progress-orthophoto-unchanged-dated = ortofoto uændret ({ $label } { $date })
progress-orthophoto-download = henter ortofotoet fra { $provider } { $service }
progress-k-five-unchanged = K5-skabelon uændret
progress-k-five-download = henter K5-kortet (1:5000) fra Geoportal Berlin WMS
warning-k-five-unavailable = K5-kortskabelonen er utilgængelig ({ $detail }); sprunget over

## The state border

progress-beyond-border = kortområdet rækker ud over delstatsgrænsen; dér er skabelonerne tomme, hvor { $provider }-ortofotoet og højdemodellerne slutter. ALKIS og OSM kommer fra begge delstater
progress-beyond-border-no-data = kortområdet rækker ud over delstatsgrænsen; ingen { $provider }-data for { $tiles }, så skabelonerne forbliver tomme dér

## OSM

warning-osm-extract-missing-kept = intet OSM-udtræk i cachen; beholder de gemte OSM-kandidater fra { $date }
progress-osm-extract-read = læser OSM-udtrækket { $region } fra { $date }
progress-osm-candidates = { $count } OSM-kandidatobjekter

progress-osm-buildings = Bygninger fra OpenStreetMap: { $count }
## Permit notes

progress-permits-fetch = henter { $source }-data til tilladelsesnoterne
progress-permits-osm = læser OSM-udtrækket { $region } fra { $date } til tilladelsesnoterne
progress-permits-stored = læser tilladelsesnoternes gemte data
warning-permits-source-unreachable = { $source } kunne ikke læses, så tilladelsesnoterne udelader den: { $error }
warning-permits-osm-no-extract = intet OSM-udtræk er cachet for dette kortområde, så tilladelsesnoterne udelader OSM; `freemapper fetch` downloader det

## ALKIS

warning-alkis-coverage-unknown = dækningen af { $cadastre }-bygninger er ukendt; kør `freemapper fetch` online for at registrere den
progress-alkis-buildings-download = henter { $cadastre }-bygninger
progress-alkis-buildings = { $count } { $cadastre }-bygninger
warning-alkis-no-buildings = ingen { $cadastre }-bygninger fundet i kortområdet
warning-buildings-service-down-osm = { $cadastre }-bygningerne kunne ikke læses ({ $error }); bygningerne kommer i stedet fra OpenStreetMap
warning-buildings-service-down-kept = { $cadastre }-bygningerne kunne ikke læses ({ $error }); bygningerne fra { $fetched } er beholdt
progress-alkis-skipped = sprang { $count } { $cadastre }-objekter over: { $list }
warning-alkis-buildings-changed = { $cadastre }-bygninger er ændret hos leverandøren ({ $changes })
progress-alkis-no-land-use-stored = ingen { $cadastre }-arealanvendelse gemt; kør `freemapper fetch` online for kandidater til forbudte områder
progress-alkis-land-use-download = henter { $cadastre }-arealanvendelse
progress-alkis-land-use-parts = { $count } dele af { $cadastre }-arealanvendelsen
warning-alkis-land-use-kept = { $cadastre }-arealanvendelse utilgængelig ({ $error }); beholder den gemte arealanvendelse
warning-alkis-land-use-removed = { $cadastre }-arealanvendelse utilgængelig ({ $error }); den gemte arealanvendelse dækker ikke længere kortområdet, så freemapper fjernede den
warning-alkis-land-use-none = { $cadastre }-arealanvendelse utilgængelig ({ $error }); ingen kandidater til forbudte områder

## The Berlin layers

progress-berlin-none-stored = ingen Berlin-ALKIS-strukturer gemt; kør `freemapper fetch` online for trapper, mure, træer og overdækninger
progress-berlin-removing = fjerner de gemte Berlin-lag: kortområdet ligger ikke længere i nærheden af Berlin
progress-berlin-download = henter Berlin-ALKIS-strukturer, trækatastre, gadeopmåling og punktlag
progress-berlin-features = { $count } Berlin-objekter i { $file }
warning-berlin-layer-kept = Berlin { $file } utilgængelig ({ $detail }); beholder det gemte lag
warning-berlin-layer-skipped = Berlin { $file } utilgængelig ({ $detail }); lag sprunget over
error-extra-layer-unknown = ikke et lag i { $folder }
warning-berlin-buildings-missing = ingen ALKIS-bygninger gemt for dette område i Berlin; kør `freemapper fetch` for at hente dem fra Geoportal Berlin

## The full ALKIS layers (NAS)

progress-nas-none-stored = ingen fulde ALKIS-strukturer gemt; kør `freemapper fetch` online for mure, hegn, hække og broer
progress-nas-removing = fjerner de gemte fulde ALKIS-lag: kortområdet ligger ikke længere i en delstat med en NAS-tjeneste
warning-nas-folder-outside = fulde ALKIS-lag sprunget over ({ $folder } fører ud af projektmappen)
progress-nas-download = henter de fulde ALKIS-strukturer (NAS)
progress-nas-features = { $count } ALKIS NAS-objekter i { $file }
progress-nas-skipped = sprang { $count } ALKIS NAS-objekter i { $file } over: { $list }
warning-nas-layer-kept = ALKIS NAS { $file } utilgængelig ({ $detail }); beholder det gemte lag
warning-nas-layer-skipped = ALKIS NAS { $file } utilgængelig ({ $detail }); lag sprunget over

## The objects of a landscape model (ATKIS Basis-DLM)

progress-dlm-none-stored = ingen objekter fra ATKIS Basis-DLM gemt; kør `freemapper fetch` online for kilder, huler, tårne, monumenter og springvand
progress-dlm-removing = fjerner de gemte lag fra ATKIS Basis-DLM: kortområdet ligger ikke længere i en delstat, der leverer det
warning-dlm-folder-outside = lag fra ATKIS Basis-DLM sprunget over ({ $folder } fører ud af projektmappen)
progress-dlm-download = henter objekterne fra ATKIS Basis-DLM
progress-dlm-features = { $count } ATKIS Basis-DLM-objekter i { $file }
progress-dlm-skipped = sprang { $count } ATKIS Basis-DLM-objekter i { $file } over: { $list }
warning-dlm-layer-kept = ATKIS Basis-DLM { $file } utilgængelig ({ $detail }); beholder det gemte lag
warning-dlm-layer-skipped = ATKIS Basis-DLM { $file } utilgængelig ({ $detail }); lag sprunget over

## Tree cadastres

progress-trees-none-stored = intet bytrækataster gemt; kør `freemapper fetch` online for de enkelte træer
progress-trees-removing = fjerner de gemte trækatastre: kortområdet ligger ikke længere i en by med et
warning-trees-folder-outside = bytrækatastre sprunget over ({ $folder } fører ud af projektmappen)
progress-trees-download = henter bytrækatastrene
progress-trees-count = { $count } { $id }-træer
progress-trees-skipped = sprang { $count } { $id }-træer over: { $list }
warning-trees-kept = trækatastret { $id } utilgængeligt ({ $detail }); beholder det gemte
warning-trees-skipped = trækatastret { $id } utilgængeligt ({ $detail }); træer sprunget over

## Deriving the templates

progress-writing = skriver { $path }
progress-contours-steep = højdekurver for hver { $interval } m: terrænet er så stejlt, at højdekurver for hver { $default } m ville løbe sammen; en ækvidistance på { $default } m i projektet holder dem adskilt (`--contour-interval { $default }`)
progress-no-ndsm-recorded = ingen nDSM registreret; kør `freemapper fetch` for nDSM-skabelonen
warning-ndsm-tile-invalid = ugyldig nDSM-flise { $tile } i freemapper.toml; sprunget over
warning-ndsm-not-cached = nDSM { $tile } ikke i cachen; kør `freemapper fetch`
warning-ndsm-unreadable = nDSM { $tile } kan ikke læses ({ $error }); slet { $path }, og kør `freemapper fetch`
warning-surface-unusable = overflademodellen kan ikke bruges ({ $error }); kør `freemapper fetch`

## Downloads and the cache

progress-downloading = henter { $url }
progress-retry-wait = tjenesten er optaget; prøver igen om { $seconds } s
progress-downloaded = hentet { $megabytes } MB
progress-downloaded-of = hentet { $megabytes } MB af { $total } MB
warning-tile-cached-older = bruger den cachede { $product }-flise { $tile } fra { $published } (nyere { $newer } ikke hentet)
progress-point-cloud-not-published = ingen laserpunktsky udgivet for flisen { $tile }
progress-point-cloud-cached = cachet punktsky { $tile }
progress-photo-tiles = luftfotomodel: flise { $done } af { $total }
warning-point-cloud-no-cached = ingen cachet punktsky for flisen { $tile }; ingen vegetationskandidater dér
warning-point-cloud-unavailable-skipped = punktsky { $tile } utilgængelig ({ $reason }); ingen vegetationskandidater dér
warning-point-clouds-unavailable = laserpunktskyerne er utilgængelige ({ $reason }); vegetationskandidaterne bruger de cachede fliser, hvis der er nogen
progress-photo-model = henter IGN's luftfotomodel ({ $megabytes } MB, én gang)
warning-photo-model-unavailable = luftfotomodellen er ikke tilgængelig ({ $reason }); kortet har ingen bevoksning fra ortofotoet
warning-photo-no-orthophoto = der findes intet ortofoto for dette kortudsnit; kortet har ingen bevoksning fra ortofotoet
warning-photo-no-model = luftfotomodellen ligger ikke i cachen ({ $path } mangler); kortet har ingen bevoksning fra ortofotoet. Kør `freemapper fetch` online
warning-photo-no-residential = de gemte OSM-data indeholder ikke boligområderne, så kortet får ingen bevoksning fra ortofotoet; kør `freemapper fetch` igen
warning-photo-kept-map = det eksisterende kort nævner ikke templates/candidates-photo.omap: åbn den i OpenOrienteering Mapper (Templates > Open template…), eller skriv kortet på ny med force (det gamle bliver liggende som .omap.bak)
warning-photo-no-residential-area = OpenStreetMap har intet boligområde i dette kortudsnit, så private haver kan være farvet; kontrollér fladerne fra ortofotoet for privat grund
progress-no-point-clouds = endnu ingen laserpunktskyer til vegetationen her: delstaten udgiver ingen, freemapper kan læse, eller ikke i kortets koordinatsystem
warning-point-clouds-not-fetched = vegetationen er valgt, men ingen punktskyer er indlæst; kør `freemapper fetch` for at indlæse dem
warning-point-cloud-unreadable = punktsky { $tile } kan ikke læses ({ $error }); slet { $path }, og kør `freemapper fetch`
warning-osm-extract-nearest = intet OSM-udtræk inden for 100 m af området. Det nærmeste udtræk læses, { $extract }
warning-osm-disk-full-cached = disken er fuld, så freemapper bruger det cachede OSM-udtræk fra { $date }. Frigør noget plads, og kør `freemapper fetch` igen for et nyere
warning-osm-geofabrik-unavailable = Geofabrik utilgængelig ({ $error }); bruger det cachede OSM-udtræk fra { $date }
warning-osm-extract-damaged = OSM-udtrækket { $file } i cachen er beskadiget ({ $error }); freemapper har fjernet det
progress-osm-extract-cached = cachet OSM-udtræk { $region } fra { $date }
progress-osm-extract-download = henter { $url } (cirka { $megabytes } MB)

## Schleswig-Holstein

## Tile lists and dates of the height models

warning-model-tile-cells-empty = { $model }-flisen { $tile }: { $count } celler i kortområdet har ingen højde
warning-centre-tile-missing = { $model }-flisen { $tile } i midten af kortområdet mangler, så der er ingen dato
warning-centre-tile-unlisted = flisefortegnelsen nævner ingen { $model }-flise { $tile } i midten af kortområdet, så der er ingen dato

## Rhineland-Palatinate

## Hesse

## Lower Saxony

warning-lgln-no-date-unlisted = { $model }: ingen dato, STAC viser ingen flise i midten af kortområdet

## Mecklenburg-Vorpommern

## North Rhine-Westphalia

## After `init`

note-scale-outside-norm = note: 1:5000 er ikke i sprintnormen; freemapper-print advarer om det, og symbolerne forbliver på 100 %
note-scale-unusual = note: 1:{ $scale } er ikke et almindeligt målestoksforhold for denne korttype (de almindelige er { $usual }); filer i dette målestoksforhold kan ligge uden for IOF-normen

## The detail of an error with many forms: a place, a layer

error-place-not-an-osm-id = { $id } er ikke et OSM-id som way/992423119
error-place-invalid-answer = ugyldigt svar fra stedsøgningen: { $detail }
error-place-not-found = { $id } blev ikke fundet. Nominatim viser kun mærkede OSM-objekter, så en umærket ydre linje i en multipolygon findes ikke dér. Brug i stedet multipolygon-relationen (--osm relation/<id>), eller gem omridset som GeoJSON og brug --geojson
error-place-is-a-point = { $id } er et punkt, ikke et område; vælg dets grund (en way eller relation)
error-place-no-such-part = { $id } har { $count ->
        [one] 1 del
       *[other] { $count } dele
    }; der er ingen del { $part }
error-place-several-parts = { $id } er et område med { $count } adskilte dele ({ $sizes }). Et kortområde er én polygon: vælg en del med --part <n> (1 er den største), eller gem det omrids, du vil have, som GeoJSON og brug --geojson
error-layer-not-a-world-file = { $path }: ikke en verdensfil
error-layer-file = { $path }: { $detail }
error-layer-detail = { $detail }
error-layer-no-preview = ingen forhåndsvisning af { $layer }; lag med forhåndsvisning: { $names }
error-layer-no-ndsm-published = ingen nDSM er udgivet for dette kortområdes fliser, så der er ingen ndsm-skabelon
error-layer-not-made = { $layer } er ikke lavet endnu; kør { $step ->
        [fetch] freemapper fetch eller run (MCP: start_pipeline); kun Berlin
        [export] freemapper export eller run (MCP: start_pipeline)
       *[derive] freemapper derive eller run (MCP: start_pipeline)
    }
warning-ocad-no-background = { $error }; OCAD-kortet får ingen baggrund fra den
warning-map-preview-failed = kortet er skrevet, men dets forhåndsvisning mangler: { $error }
warning-map-kept-outdated = kortområdet eller indstillingerne er ændret, siden kortet blev skrevet. Kortet blev beholdt, men kandidatlagene er nye, så nogle objekter kan mangle begge steder. Erstat kortet med --force for at få dem alle (det gamle bliver liggende som .omap.bak)
warning-training-mtbo-building-gaps = MTBO – { $count } afstande mellem bygninger under ISMTBOM-kravet.
warning-training-mtbo-short-ways = Kontrollér de korte stiplede stier på MTBO-træningskortet i Mapper. Antal strækninger under ISMTBOM's minimumslængde er { $count }.
warning-training-mtbo-way-gaps = MTBO – { $length } mm med overlap eller for lille afstand mellem veje og stier.
warning-training-no-tree-cover = træningskortet beholder parkernes åbne land helt: trædækket (data/tree-cover.tif) mangler; kør `freemapper derive` igen
warning-stored-raster-unreadable = { $path } kan ikke læses ({ $error }); kortet laves uden filen. Slet filen, og kør `freemapper run` igen
warning-ocad-no-paper-frames = OCAD-startpunktet har endnu ingen papirrammer; de ligger i templates/paper-frame.omap, en skabelon til OOM
warning-paper-frames-left-out = papirrammer udeladt af templates/paper-frame.omap: { $count }; de ligger for langt fra kortet til et OOM-kort; flyt dem tættere på kortområdet på områdesiden

