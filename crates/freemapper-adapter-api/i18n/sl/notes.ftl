# Progress lines and warnings of the engine (ADR 0092, stage 3). English is the reference.
# Ids: progress- for progress lines, warning- for warnings, word- for names inside other
# messages. A warning gets its prefix from note-warning.

note-warning = opozorilo: { $text }

warning-other-zone = območje karte leži v coni UTM { $zone } (EPSG:{ $epsg }); freemapper znova prenese vse v tej coni
warning-other-crs = območje karte leži v drugi koordinatni mreži (EPSG:{ $epsg }); freemapper znova prenese vse v njej
warning-other-state = območje karte zdaj leži v podatkih druge zvezne dežele; freemapper znova prenese vse
warning-no-orthophoto = za ta izrez zemljevida ni ortofota; zemljevid nima predloge z ortofotom
warning-open-sources-buildings = stavbe so iz OpenStreetMap: za register stavb velja omejitev objave
warning-no-terrain = ta regija še nima modela terena; zemljevid nima predloge senčenja, naklona, reliefa ali nDSM, nima plastnic in kandidatov terena (brežin, gričev, vdolbin, skalnih sten), stopnice pa dobijo smer po daljši stranici
warning-terrain-area-uncovered = { $model } nima višin za { $percent } % območja zemljevida (morje, tujina ali vrzel v podatkih); tam ni plastnic, senčenja ali naklona
warning-beyond-coverage = del območja karte leži zunaj podprtih zveznih dežel. Leži v tujini ali na morju. Dežele tam nimajo podatkov, zato je ortofoto lahko bel, ALKIS pa ne da stavb ali rabe tal
# A warning whose text is an error.
warning-error = { $error }

## The project file

warning-scale-not-allowed = freemapper.toml: merilo 1:{ $scale } ni med merili za karte vrste { $kind } ({ $allowed }); freemapper-print bo karto zavrnil
# `$german` is the name of a set's state in the German text; the English text reads it only
# so that both catalogs name the same variables.
warning-layer-entry-ignored = freemapper.toml: prezrt vnos sloja { $key } ({ $german ->
       *[any] { $what }
    }): { $reason ->
        [name] ni navadno ime datoteke
       *[unknown] ni sloj, ki ga freemapper pozna
    }

## Disk space

warning-disk-space-unreadable = prostega prostora na disku { $path } ni mogoče prebrati ({ $error }), zato ga freemapper ne preverja

## Tiles

warning-tile-changed = { $product }: ploščica { $tile } se je pri ponudniku spremenila ({ $old } → { $new })
progress-ndsm-from-bdom = nDSM ploščice { $tile } iz modela površja (bDOM)

## Height models and orthophotos

word-model = { $kind ->
        [terrain] model reliefa
        [surface] model površja
       *[orthophoto] ortofoto
    } ({ $name })
progress-model-download = prenašam { $model }
progress-model-read = berem { $model }
warning-model-unavailable = { $model } ni na voljo ({ $error }); ni predloge nDSM
warning-model-unavailable-kept = { $model } ni na voljo ({ $error }); ohranjen je model površja, prenesen { $fetched }
warning-model-tile-unavailable = { $model }: ploščica { $tile } ni na voljo ({ $error }); tam ni predloge nDSM
warning-model-tiles-missing = { $model } nima { $count ->
        [one] ploščice
       *[other] ploščic
    } { $names } { $state ->
        [the-map-area] na območju karte
        [hamburg] v Hamburgu
        [hesse] v Hessnu
        [north-rhine-westphalia] v Severnem Porenju-Vestfaliji
        [schleswig-holstein] v Schleswig-Holsteinu
        [mecklenburg-vorpommern] v Mecklenburg-Vorpommernu
        [lower-saxony] v Spodnji Saški
        [bavaria] na Bavarskem
       *[other] v { $state }
    }; predloge tam ostanejo prazne
warning-no-surface-stored = model površja ni shranjen; za predlogo nDSM zaženi `freemapper fetch` z omrežjem
warning-orthophoto-gaps = ortofoto nima slike za { $percent } % območja karte; tam je bel
progress-surface-kept = freemapper za predlogo nDSM ohrani model površja, prenesen { $fetched }
progress-surface-tiles-kept = freemapper za predlogo nDSM ohrani predpomnjeni model površja { $count ->
        [one] ploščice
       *[other] ploščic
    } { $names }
progress-orthophoto-unchanged = ortofoto nespremenjen
progress-orthophoto-unchanged-dated = ortofoto nespremenjen ({ $label } { $date })
progress-orthophoto-download = prenašam ortofoto z { $service } ponudnika { $provider }
progress-k-five-unchanged = predloga K5 nespremenjena
progress-k-five-download = prenašam karto K5 (1:5000) z WMS Geoportala Berlin
warning-k-five-unavailable = predloga karte K5 ni na voljo ({ $detail }); preskočeno

## The state border

progress-beyond-border = območje karte sega prek meje zvezne dežele; onkraj nje so predloge prazne povsod, kjer se ortofoto in višinski modeli ponudnika { $provider } končajo. ALKIS in OSM prihajata iz obeh zveznih dežel
progress-beyond-border-no-data = območje karte sega prek meje zvezne dežele; za { $tiles } ni podatkov ponudnika { $provider }, zato predloge tam ostanejo prazne

## OSM

warning-osm-extract-missing-kept = v predpomnilniku ni izvlečka OSM; ohranjeni so shranjeni kandidati OSM z dne { $date }
progress-osm-extract-read = berem izvleček OSM { $region } z dne { $date }
progress-osm-candidates = kandidatnih objektov OSM: { $count }

progress-osm-buildings = Stavb iz OpenStreetMap: { $count }
## Permit notes

progress-permits-fetch = prenašam podatke { $source } za napotke za dovoljenja
progress-permits-osm = berem izvleček OSM { $region } z dne { $date } za napotke za dovoljenja
progress-permits-stored = berem shranjene podatke napotkov za dovoljenja
warning-permits-source-unreachable = { $source } ni bilo mogoče prebrati, zato ga napotki za dovoljenja izpustijo: { $error }
warning-permits-osm-no-extract = za to območje karte v predpomnilniku ni izvlečka OSM, zato napotki za dovoljenja OSM izpustijo; `freemapper fetch` ga prenese

## ALKIS

warning-alkis-coverage-unknown = pokritost stavb { $cadastre } ni znana; za zapis zaženi `freemapper fetch` z omrežjem
progress-alkis-buildings-download = prenašam stavbe { $cadastre }
progress-alkis-buildings = stavb { $cadastre }: { $count }
warning-alkis-no-buildings = na območju karte ni najdenih stavb { $cadastre }
warning-buildings-service-down-osm = stavb { $cadastre } ni bilo mogoče prebrati ({ $error }); stavbe so namesto tega iz OpenStreetMap
warning-buildings-service-down-kept = stavb { $cadastre } ni bilo mogoče prebrati ({ $error }); ohranjene so stavbe, prenesene { $fetched }
progress-alkis-skipped = preskočeni objekti { $cadastre } ({ $count }): { $list }
warning-alkis-buildings-changed = stavbe { $cadastre } so se pri ponudniku spremenile ({ $changes })
progress-alkis-no-land-use-stored = raba tal { $cadastre } ni shranjena; za kandidate prepovedanih območij zaženi `freemapper fetch` z omrežjem
progress-alkis-land-use-download = prenašam rabo tal { $cadastre }
progress-alkis-land-use-parts = delov rabe tal { $cadastre }: { $count }
warning-alkis-land-use-kept = raba tal { $cadastre } ni na voljo ({ $error }); ohranjena je shranjena raba tal
warning-alkis-land-use-removed = raba tal { $cadastre } ni na voljo ({ $error }); shranjena raba tal ne pokriva več območja karte, zato jo je freemapper odstranil
warning-alkis-land-use-none = raba tal { $cadastre } ni na voljo ({ $error }); ni kandidatov prepovedanih območij

## The Berlin layers

progress-berlin-none-stored = berlinske strukture ALKIS niso shranjene; za stopnice, zidove, drevesa in krošnje zaženi `freemapper fetch` z omrežjem
progress-berlin-removing = odstranjujem shranjene berlinske sloje: območje karte ni več blizu Berlina
progress-berlin-download = prenašam berlinske strukture ALKIS, kataster dreves, cestni popis in točkovne sloje
progress-berlin-features = berlinski sloj { $file }: objektov { $count }
warning-berlin-layer-kept = berlinski sloj { $file } ni na voljo ({ $detail }); ohranjen je shranjeni sloj
warning-berlin-layer-skipped = berlinski sloj { $file } ni na voljo ({ $detail }); sloj preskočen
error-extra-layer-unknown = ni sloj mape { $folder }
warning-berlin-buildings-missing = za to območje v Berlinu ni shranjenih stavb ALKIS; za prenos iz Geoportala Berlin zaženi `freemapper fetch`

## The full ALKIS layers (NAS)

progress-nas-none-stored = polne strukture ALKIS niso shranjene; za zidove, ograje, žive meje in mostove zaženi `freemapper fetch` z omrežjem
progress-nas-removing = odstranjujem shranjene polne sloje ALKIS: območje karte ni več v zvezni deželi s storitvijo NAS
warning-nas-folder-outside = polni sloji ALKIS preskočeni ({ $folder } vodi iz mape projekta)
progress-nas-download = prenašam polne strukture ALKIS (NAS)
progress-nas-features = ALKIS NAS { $file }: objektov { $count }
progress-nas-skipped = preskočeni objekti ALKIS NAS { $file } ({ $count }): { $list }
warning-nas-layer-kept = ALKIS NAS { $file } ni na voljo ({ $detail }); ohranjen je shranjeni sloj
warning-nas-layer-skipped = ALKIS NAS { $file } ni na voljo ({ $detail }); sloj preskočen

## The objects of a landscape model (ATKIS Basis-DLM)

progress-dlm-none-stored = objekti ATKIS Basis-DLM niso shranjeni; za izvire, jame, stolpe, spomenike in vodnjake zaženi `freemapper fetch` z omrežjem
progress-dlm-removing = odstranjujem shranjene sloje ATKIS Basis-DLM: območje karte ni več v zvezni deželi, ki jih streže
warning-dlm-folder-outside = sloji ATKIS Basis-DLM preskočeni ({ $folder } vodi iz mape projekta)
progress-dlm-download = prenašam objekte ATKIS Basis-DLM
progress-dlm-features = ATKIS Basis-DLM { $file }: objektov { $count }
progress-dlm-skipped = preskočeni objekti ATKIS Basis-DLM { $file } ({ $count }): { $list }
warning-dlm-layer-kept = ATKIS Basis-DLM { $file } ni na voljo ({ $detail }); ohranjen je shranjeni sloj
warning-dlm-layer-skipped = ATKIS Basis-DLM { $file } ni na voljo ({ $detail }); sloj preskočen

## Tree cadastres

progress-trees-none-stored = mestni kataster dreves ni shranjen; za posamezna drevesa zaženi `freemapper fetch` z omrežjem
progress-trees-removing = odstranjujem shranjene katastre dreves: območje karte ni več v mestu z njim
warning-trees-folder-outside = mestni katastri dreves preskočeni ({ $folder } vodi iz mape projekta)
progress-trees-download = prenašam mestne katastre dreves
progress-trees-count = { $id }: dreves { $count }
progress-trees-skipped = preskočena drevesa { $id } ({ $count }): { $list }
warning-trees-kept = kataster dreves { $id } ni na voljo ({ $detail }); ohranjen je shranjeni
warning-trees-skipped = kataster dreves { $id } ni na voljo ({ $detail }); drevesa preskočena

## Deriving the templates

progress-writing = zapisujem { $path }
progress-contours-steep = plastnice na vsakih { $interval } m: svet je tako strm, da bi se plastnice na vsakih { $default } m zlile; ekvidistanca { $default } m v projektu jih ohrani (`--contour-interval { $default }`)
progress-no-ndsm-recorded = nDSM ni zabeležen; za predlogo nDSM zaženi `freemapper fetch`
warning-ndsm-tile-invalid = neveljavna ploščica nDSM { $tile } v freemapper.toml; preskočena
warning-ndsm-not-cached = nDSM { $tile } ni v predpomnilniku; zaženi `freemapper fetch`
warning-ndsm-unreadable = nDSM { $tile } ni berljiv ({ $error }); izbriši { $path } in zaženi `freemapper fetch`
warning-surface-unusable = model površja je neuporaben ({ $error }); zaženi `freemapper fetch`

## Downloads and the cache

progress-downloading = prenašam { $url }
progress-retry-wait = storitev je zasedena; nov poskus čez { $seconds } s
progress-downloaded = preneseno { $megabytes } MB
progress-downloaded-of = preneseno { $megabytes } MB od { $total } MB
warning-tile-cached-older = uporabljam predpomnjeno ploščico { $product } { $tile } z dne { $published } (novejša { $newer } ni prenesena)
progress-point-cloud-not-published = za ploščico { $tile } ni objavljenega laserskega oblaka točk
progress-point-cloud-cached = predpomnjen oblak točk { $tile }
progress-photo-tiles = model letalskih posnetkov: ploščica { $done } od { $total }
warning-point-cloud-no-cached = za ploščico { $tile } ni predpomnjenega oblaka točk; tam ni kandidatov vegetacije
warning-point-cloud-unavailable-skipped = oblak točk { $tile } ni na voljo ({ $reason }); tam ni kandidatov vegetacije
warning-point-clouds-unavailable = laserski oblaki točk niso na voljo ({ $reason }); kandidati vegetacije uporabijo predpomnjene ploščice, če obstajajo
progress-photo-model = prenašanje modela IGN za letalske posnetke ({ $megabytes } MB, enkrat)
warning-photo-model-unavailable = model za letalske posnetke ni na voljo ({ $reason }); karta nima rastja iz ortofota
warning-photo-no-orthophoto = za ta izrez zemljevida ni ortofota; zemljevid nima rastja z ortofota
warning-photo-no-model = modela za letalske posnetke ni v predpomnilniku (manjka { $path }); zemljevid nima rastja z ortofota. Zaženite `freemapper fetch` s povezavo v splet
warning-photo-no-residential = shranjeni podatki OSM ne vsebujejo stanovanjskih območij, zato karta nima rastja z ortofota; znova zaženite `freemapper fetch`
warning-photo-kept-map = obstoječa karta ne navaja datoteke templates/candidates-photo.omap: odprite jo v programu OpenOrienteering Mapper (Templates > Open template…) ali karto znova zapišite z možnostjo force (stara ostane kot .omap.bak)
warning-photo-no-residential-area = v tem izrezu zemljevida OpenStreetMap nima stanovanjskih območij, zato so lahko zasebni vrtovi obarvani; preverite, ali površine z ortofota ležijo na zasebnem zemljišču
progress-no-point-clouds = za vegetacijo tu še ni laserskih oblakov točk: zvezna dežela ne objavlja nobenih, ki bi jih freemapper lahko prebral, ali ne v koordinatnem sistemu karte
warning-point-clouds-not-fetched = vegetacija je izbrana, vendar noben oblak točk ni naložen; za nalaganje zaženi `freemapper fetch`
warning-point-cloud-unreadable = oblak točk { $tile } ni berljiv ({ $error }); izbriši { $path } in zaženi `freemapper fetch`
warning-osm-extract-nearest = v razdalji 100 m od območja ni izvlečka OSM. Prebere se najbližji izvleček, { $extract }
warning-osm-disk-full-cached = disk je poln, zato freemapper uporablja predpomnjeni izvleček OSM z dne { $date }. Sprosti nekaj prostora in znova zaženi `freemapper fetch` za novejšega
warning-osm-geofabrik-unavailable = Geofabrik ni na voljo ({ $error }); uporabljam predpomnjeni izvleček OSM z dne { $date }
warning-osm-extract-damaged = izvleček OSM { $file } v predpomnilniku je poškodovan ({ $error }); freemapper ga je odstranil
progress-osm-extract-cached = predpomnjen izvleček OSM { $region } z dne { $date }
progress-osm-extract-download = prenašam { $url } (približno { $megabytes } MB)

## Schleswig-Holstein

## Tile lists and dates of the height models

warning-model-tile-cells-empty = { $model }, ploščica { $tile }: celic območja karte brez višine: { $count }
warning-centre-tile-missing = ploščice { $model } { $tile } v središču območja karte ni, zato ni datuma
warning-centre-tile-unlisted = seznam ploščic ne navaja ploščice { $model } { $tile } v središču območja karte, zato ni datuma

## Rhineland-Palatinate

## Hesse

## Lower Saxony

warning-lgln-no-date-unlisted = { $model }: brez datuma, STAC v središču območja karte ne navaja nobene ploščice

## Mecklenburg-Vorpommern

## North Rhine-Westphalia

## After `init`

note-scale-outside-norm = opomba: 1:5000 ni v normi za sprint; freemapper-print na to opozori, simboli pa ostanejo pri 100 %
note-scale-unusual = opomba: 1:{ $scale } ni običajno merilo za to vrsto karte (običajna so { $usual }); datoteke v tem merilu so lahko zunaj norme IOF

## The detail of an error with many forms: a place, a layer

error-place-not-an-osm-id = { $id } ni id OSM, kot je way/992423119
error-place-invalid-answer = neveljaven odgovor iskanja kraja: { $detail }
error-place-not-found = { $id } ni najden. Nominatim navaja samo označene objekte OSM, zato neoznačena zunanja pot multipoligona tam ni. Uporabi raje relacijo multipoligona (--osm relation/<id>) ali shrani obris kot GeoJSON in uporabi --geojson
error-place-is-a-point = { $id } je točka, ne območje; izberi njegovo zemljišče (pot ali relacijo)
error-place-no-such-part = { $id } ima { $count ->
        [one] 1 del
        [two] { $count } dela
        [few] { $count } dele
       *[other] { $count } delov
    }; dela { $part } ni
error-place-several-parts = { $id } je območje iz { $count } ločenih delov ({ $sizes }). Območje karte je en mnogokotnik: izberi del z --part <n> (1 je največji) ali shrani želeni obris kot GeoJSON in uporabi --geojson
error-layer-not-a-world-file = { $path }: ni world datoteka
error-layer-file = { $path }: { $detail }
error-layer-detail = { $detail }
error-layer-no-preview = za { $layer } ni predogleda; sloji s predogledi: { $names }
error-layer-no-ndsm-published = za ploščice tega območja karte nDSM ni objavljen, zato predloge ndsm ni
error-layer-not-made = { $layer } še ni izdelan; zaženi { $step ->
        [fetch] freemapper fetch ali run (MCP: start_pipeline); samo Berlin
        [export] freemapper export ali run (MCP: start_pipeline)
       *[derive] freemapper derive ali run (MCP: start_pipeline)
    }
warning-ocad-no-background = { $error }; karta OCAD iz tega ne dobi ozadja
warning-map-preview-failed = karta je zapisana, njen predogled pa manjka: { $error }
warning-map-kept-outdated = območje karte ali nastavitve so se spremenile, odkar je bila karta zapisana. Karta je ohranjena, sloji kandidatov pa so novi, zato lahko nekateri objekti manjkajo v obeh. Zamenjaj karto z --force, da bodo v njej vsi (stara ostane kot .omap.bak)
warning-training-mtbo-building-gaps = MTBO – { $count } razmikov med stavbami pod minimumom ISMTBOM.
warning-training-mtbo-short-ways = V Mapperju preveri kratke črtkane poti na vadbeni karti MTBO. Število odsekov pod najmanjšo dolžino po ISMTBOM je { $count }.
warning-training-mtbo-way-gaps = MTBO – { $length } mm prekrivanja ali premajhnih razmikov v omrežju poti.
warning-training-no-tree-cover = vadbena karta ohrani odprte površine parkov cele: pokritost z drevesi (data/tree-cover.tif) manjka; znova zaženi `freemapper derive`
warning-stored-raster-unreadable = { $path } ni berljiv ({ $error }); zemljevid nastane brez te datoteke. Izbriši datoteko in znova zaženi `freemapper run`
warning-ocad-no-paper-frames = začetni projekt OCAD še nima papirnih okvirjev; so v templates/paper-frame.omap, predlogi za OOM
warning-paper-frames-left-out = papirni okvirji, izpuščeni iz templates/paper-frame.omap: { $count }; za karto OOM ležijo predaleč od karte; na strani območja jih povleci bližje območju karte

