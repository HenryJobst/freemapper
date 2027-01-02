# Käivitusmootori edenemisread ja hoiatused (ADR 0092, 3. etapp). Viitekeel on inglise keel.
# Ids: progress- for progress lines, warning- for warnings, word- for names inside other
# messages. A warning gets its prefix from note-warning.

note-warning = hoiatus: { $text }

warning-other-zone = kaardiala asub UTM-tsoonis { $zone } (EPSG:{ $epsg }); freemapper laadib kõik selles tsoonis uuesti alla
warning-other-crs = kaardiala asub teises koordinaatvõrgus (EPSG:{ $epsg }); freemapper laadib kõik selles uuesti alla
warning-other-state = kaardiala asub nüüd teise liidumaa andmetes; freemapper laadib kõik uuesti alla
warning-no-orthophoto = selle kaardiala kohta pole ortofotot; kaardil pole ortofoto mallikihti
warning-open-sources-buildings = hooned pärinevad OpenStreetMapist: hooneregistril on avaldamispiirang
warning-no-terrain = sellel piirkonnal pole veel maastikumudelit; kaardil puudub reljeefvarjutuse, kallde, reljeefi ja nDSM-i mall, samuti kõrgusjooned ja maastikukandidaadid (kallakud, künkad, lohud, kaljuseinad), ning trepid saavad suuna pikemalt küljelt
warning-terrain-area-uncovered = { $model } ei sisalda { $percent } % kaardiala kohta kõrgusi (meri, välismaa või andmelünk); seal pole kõrgusjooni, reljeefivarjutust ega kallet
warning-beyond-coverage = osa kaardialast jääb toetatud liidumaadest välja. See asub välismaal või merel. Liidumaadel pole seal andmeid, seetõttu võib ortofoto olla valge ning ALKIS ei anna hooneid ega maakasutust
# A warning whose text is an error.
warning-error = { $error }

## The project file

warning-scale-not-allowed = freemapper.toml: mõõtkava 1:{ $scale } ei kuulu { $kind }kaartide mõõtkavade hulka ({ $allowed }); freemapper-print keeldub kaardist
# `$german` is the name of a set's state in the German text; the English text reads it only
# so that both catalogs name the same variables.
warning-layer-entry-ignored = freemapper.toml: { $german ->
       *[any] { $what }
    } kihi kirje { $key } jäeti tähelepanuta: { $reason ->
        [name] see pole tavaline failinimi
       *[unknown] freemapper ei tunne sellist kihti
    }

## Disk space

warning-disk-space-unreadable = asukoha { $path } vaba kettaruumi ei saa lugeda ({ $error }), seetõttu freemapper seda ei kontrolli

## Tiles

warning-tile-changed = { $product } ruut { $tile } muutus allikas ({ $old } → { $new })
progress-ndsm-from-bdom = ruudu { $tile } nDSM pinnamudelist (bDOM)

## Height models and orthophotos

word-model = { $kind ->
        [terrain] maastikumudel
        [surface] pinnamudel
       *[orthophoto] ortofoto
    } ({ $name })
progress-model-download = allalaadimine: { $model }
progress-model-read = lugemine: { $model }
warning-model-unavailable = { $model } pole saadaval ({ $error }); nDSM-i mall puudub
warning-model-unavailable-kept = { $model } pole saadaval ({ $error }); kasutatakse kuupäeval { $fetched } alla laaditud pinnamudelit
warning-model-tile-unavailable = { $model } ruut { $tile } pole saadaval ({ $error }); seal puudub nDSM-i mall
warning-model-tiles-missing = { $model }: { $state ->
        [the-map-area] kaardialal
        [hamburg] Hamburgis
        [hesse] Hessenis
        [north-rhine-westphalia] Nordrhein-Westfalenis
        [schleswig-holstein] Schleswig-Holsteinis
        [mecklenburg-vorpommern] Mecklenburg-Vorpommernis
        [lower-saxony] Alam-Saksis
        [bavaria] Baieris
       *[other] { $state } liidumaal
    } { $count ->
        [one] puudub ruut
       *[other] puuduvad ruudud
    } { $names }; mallid jäävad seal tühjaks
warning-no-surface-stored = pinnamudelit pole salvestatud; nDSM-i malli jaoks tuleb käivitada `freemapper fetch` võrguühendusega
warning-orthophoto-gaps = ortofotol puudub pilt { $percent } % kaardialast; seal on see valge
progress-surface-kept = freemapper kasutab nDSM-i malli jaoks kuupäeval { $fetched } alla laaditud pinnamudelit
progress-surface-tiles-kept = freemapper kasutab nDSM-i malli jaoks { $count ->
        [one] ruudu
       *[other] ruutude
    } { $names } vahemällu salvestatud pinnamudelit
progress-orthophoto-unchanged = ortofoto on muutumatu
progress-orthophoto-unchanged-dated = ortofoto on muutumatu ({ $label } { $date })
progress-orthophoto-download = ortofoto allalaadimine teenusest { $provider } { $service }
progress-k-five-unchanged = K5 mall on muutumatu
progress-k-five-download = K5 kaardi (1:5000) allalaadimine Geoportal Berlini WMS-ist
warning-k-five-unavailable = K5 kaardi mall pole saadaval ({ $detail }); jäeti vahele

## The state border

progress-beyond-border = kaardiala ulatub üle liidumaa piiri; selle taga on mallid tühjad seal, kus { $provider } ortofoto ja kõrgusmudelid lõpevad. ALKIS ja OSM pärinevad mõlemast liidumaast
progress-beyond-border-no-data = kaardiala ulatub üle liidumaa piiri; { $tiles } jaoks pole { $provider } andmeid, seetõttu jäävad mallid seal tühjaks

## OSM

warning-osm-extract-missing-kept = OSM-i väljavõtet pole vahemälus; kasutatakse salvestatud OSM-i kandidaate kuupäevast { $date }
progress-osm-extract-read = OSM-i väljavõtte { $region } lugemine (kuupäev { $date })
progress-osm-candidates = { $count } OSM-i kandidaatobjekti

progress-osm-buildings = Hooneid OpenStreetMapist: { $count }
## Permit notes

progress-permits-fetch = loamärkmete jaoks laaditakse alla { $source } andmed
progress-permits-osm = OSM-i väljavõtte { $region } lugemine (kuupäev { $date }) loamärkmete jaoks
progress-permits-stored = loamärkmete salvestatud andmete lugemine
warning-permits-source-unreachable = { $source } ei saanud lugeda, seetõttu loamärkmed jätavad selle välja: { $error }
warning-permits-osm-no-extract = selle kaardiala OSM-i väljavõtet pole vahemälus, seetõttu loamärkmed jätavad OSM-i välja; `freemapper fetch` laadib selle alla

## ALKIS

warning-alkis-coverage-unknown = { $cadastre }-i hoonete katvus on teadmata; selle salvestamiseks tuleb käivitada `freemapper fetch` võrguühendusega
progress-alkis-buildings-download = { $cadastre }-i hoonete allalaadimine
progress-alkis-buildings = { $count } { $cadastre }-i hoonet
warning-alkis-no-buildings = kaardialal ei leitud { $cadastre }-i hooneid
warning-buildings-service-down-osm = { $cadastre } hooneid ei õnnestunud lugeda ({ $error }); hooned pärinevad selle asemel OpenStreetMapist
warning-buildings-service-down-kept = { $cadastre } hooneid ei õnnestunud lugeda ({ $error }); alles jäid { $fetched } laaditud hooned
progress-alkis-skipped = jäeti vahele { $count } { $cadastre }-i objekti: { $list }
warning-alkis-buildings-changed = { $cadastre }-i hooned muutusid allikas ({ $changes })
progress-alkis-no-land-use-stored = { $cadastre }-i maakasutust pole salvestatud; keelualade kandidaatide jaoks tuleb käivitada `freemapper fetch` võrguühendusega
progress-alkis-land-use-download = { $cadastre }-i maakasutuse allalaadimine
progress-alkis-land-use-parts = { $count } { $cadastre }-i maakasutuse osa
warning-alkis-land-use-kept = { $cadastre }-i maakasutus pole saadaval ({ $error }); salvestatud maakasutus jääb alles
warning-alkis-land-use-removed = { $cadastre }-i maakasutus pole saadaval ({ $error }); salvestatud maakasutus ei kata enam kaardiala, seetõttu freemapper eemaldas selle
warning-alkis-land-use-none = { $cadastre }-i maakasutus pole saadaval ({ $error }); keelualade kandidaate pole

## The Berlin layers

progress-berlin-none-stored = Berliini ALKIS-i rajatisi pole salvestatud; treppide, müüride, puude ja varjualuste jaoks tuleb käivitada `freemapper fetch` võrguühendusega
progress-berlin-removing = salvestatud Berliini kihtide eemaldamine: kaardiala ei asu enam Berliini lähedal
progress-berlin-download = Berliini ALKIS-i rajatiste, puukatastri, tänavamõõdistuse ja punktkihtide allalaadimine
progress-berlin-features = { $count } Berliini { $file } objekti
warning-berlin-layer-kept = Berliini { $file } pole saadaval ({ $detail }); salvestatud kiht jääb alles
warning-berlin-layer-skipped = Berliini { $file } pole saadaval ({ $detail }); kiht jäeti vahele
error-extra-layer-unknown = ei ole kaustas { $folder } olev kiht
warning-berlin-buildings-missing = selle ala ALKIS-i hooneid Berliinis pole salvestatud; Geoportal Berlinist saamiseks tuleb käivitada `freemapper fetch`

## The full ALKIS layers (NAS)

progress-nas-none-stored = täielikke ALKIS-i rajatisi pole salvestatud; müüride, piirete, hekkide ja sildade jaoks tuleb käivitada `freemapper fetch` võrguühendusega
progress-nas-removing = salvestatud täielike ALKIS-i kihtide eemaldamine: kaardiala ei asu enam liidumaal, kus on NAS-teenus
warning-nas-folder-outside = täielikud ALKIS-i kihid jäeti vahele ({ $folder } viib projektikaustast välja)
progress-nas-download = täielike ALKIS-i rajatiste (NAS) allalaadimine
progress-nas-features = { $count } ALKIS NAS-i { $file } objekti
progress-nas-skipped = jäeti vahele { $count } ALKIS NAS-i { $file } objekti: { $list }
warning-nas-layer-kept = ALKIS NAS { $file } pole saadaval ({ $detail }); salvestatud kiht jääb alles
warning-nas-layer-skipped = ALKIS NAS { $file } pole saadaval ({ $detail }); kiht jäeti vahele

## The objects of a landscape model (ATKIS Basis-DLM)

progress-dlm-none-stored = ATKIS Basis-DLM-i objekte pole salvestatud; allikate, koobaste, tornide, mälestusmärkide ja purskkaevude jaoks tuleb käivitada `freemapper fetch` võrguühendusega
progress-dlm-removing = salvestatud ATKIS Basis-DLM-i kihtide eemaldamine: kaardiala ei asu enam liidumaal, mis seda pakub
warning-dlm-folder-outside = ATKIS Basis-DLM-i kihid jäeti vahele ({ $folder } viib projektikaustast välja)
progress-dlm-download = ATKIS Basis-DLM-i objektide allalaadimine
progress-dlm-features = { $count } ATKIS Basis-DLM-i { $file } objekti
progress-dlm-skipped = jäeti vahele { $count } ATKIS Basis-DLM-i { $file } objekti: { $list }
warning-dlm-layer-kept = ATKIS Basis-DLM { $file } pole saadaval ({ $detail }); salvestatud kiht jääb alles
warning-dlm-layer-skipped = ATKIS Basis-DLM { $file } pole saadaval ({ $detail }); kiht jäeti vahele

## Tree cadastres

progress-trees-none-stored = linna puukatastrit pole salvestatud; üksikpuude jaoks tuleb käivitada `freemapper fetch` võrguühendusega
progress-trees-removing = salvestatud puukatastrite eemaldamine: kaardiala ei asu enam linnas, kus see on
warning-trees-folder-outside = linnade puukatastrid jäeti vahele ({ $folder } viib projektikaustast välja)
progress-trees-download = linnade puukatastrite allalaadimine
progress-trees-count = { $count } puud ({ $id })
progress-trees-skipped = jäeti vahele { $count } puud ({ $id }): { $list }
warning-trees-kept = puukataster { $id } pole saadaval ({ $detail }); salvestatud kataster jääb alles
warning-trees-skipped = puukataster { $id } pole saadaval ({ $detail }); puud jäeti vahele

## Deriving the templates

progress-writing = kirjutatakse { $path }
progress-contours-steep = kõrgusjooned { $interval } m järel: maastik on nii järsk, et { $default } m järel kõrgusjooned sulaksid kokku; projektis seatud kõrgusjoonte vahe { $default } m säilitab need (`--contour-interval { $default }`)
progress-no-ndsm-recorded = nDSM-i pole salvestatud; nDSM-i malli jaoks tuleb käivitada `freemapper fetch`
warning-ndsm-tile-invalid = freemapper.toml sisaldab kehtetut nDSM-i ruutu { $tile }; jäeti vahele
warning-ndsm-not-cached = nDSM { $tile } pole vahemälus; tuleb käivitada `freemapper fetch`
warning-ndsm-unreadable = nDSM { $tile } ei saa lugeda ({ $error }); tuleb kustutada { $path } ja käivitada `freemapper fetch`
warning-surface-unusable = pinnamudel on kasutuskõlbmatu ({ $error }); tuleb käivitada `freemapper fetch`

## Downloads and the cache

progress-downloading = allalaadimine: { $url }
progress-retry-wait = teenus on hõivatud; uus katse { $seconds } s pärast
progress-downloaded = alla laaditud { $megabytes } MB
progress-downloaded-of = alla laaditud { $megabytes } MB / { $total } MB
warning-tile-cached-older = kasutatakse vahemälus olevat { $product } ruutu { $tile } kuupäevast { $published } (uuemat { $newer } ei laaditud alla)
progress-point-cloud-not-published = ruudu { $tile } laserpunktipilve pole avaldatud
progress-point-cloud-cached = vahemällu salvestatud punktipilv { $tile }
progress-photo-tiles = aerofotomudel: paan { $done }/{ $total }
warning-point-cloud-no-cached = ruudu { $tile } punktipilve pole vahemälus; seal pole taimestiku kandidaate
warning-point-cloud-unavailable-skipped = punktipilv { $tile } pole saadaval ({ $reason }); seal pole taimestiku kandidaate
warning-point-clouds-unavailable = laserpunktipilved pole saadaval ({ $reason }); taimestiku kandidaadid kasutavad vahemälus olevaid ruute, kui neid on
progress-photo-model = IGN-i aerofotomudeli allalaadimine ({ $megabytes } MB, ühekordne)
warning-photo-model-unavailable = aerofotomudel pole saadaval ({ $reason }); kaardil puudub ortofotost saadud taimestik
warning-photo-no-orthophoto = selle kaardiala kohta pole ortofotot; kaardil pole ortofotolt saadud taimestikku
warning-photo-no-model = aerofotomudelit pole vahemälus ({ $path } puudub); kaardil pole ortofotolt saadud taimestikku. Käivitage võrgus `freemapper fetch`
warning-photo-no-residential = salvestatud OSM-andmetes puuduvad elamualad, seega pole kaardil ortofotolt võetud taimestikku; käivitage uuesti `freemapper fetch`
warning-photo-kept-map = olemasolev kaart ei loetle faili templates/candidates-photo.omap: avage see programmis OpenOrienteering Mapper (Templates > Open template…) või kirjutage kaart valikuga force uuesti (vana jääb alles kui .omap.bak)
warning-photo-no-residential-area = OpenStreetMapis pole sellel kaardialal elamumaad, seega võivad eraaiad olla värvitud; kontrollige, kas ortofotolt saadud alad asuvad eramaal
progress-no-point-clouds = taimestiku jaoks pole siin veel laserpunktipilvi: liidumaa ei avalda ühtki, mida freemapper suudab lugeda, või need pole kaardi koordinaatsüsteemis
warning-point-clouds-not-fetched = taimestik on valitud, kuid punktipilvi pole laaditud; nende laadimiseks tuleb käivitada `freemapper fetch`
warning-point-cloud-unreadable = punktipilve { $tile } ei saa lugeda ({ $error }); tuleb kustutada { $path } ja käivitada `freemapper fetch`
warning-osm-extract-nearest = piirkonnast 100 m raadiuses pole OSM-i väljavõtet. Loetakse lähim väljavõte, { $extract }
warning-osm-disk-full-cached = ketas on täis, seetõttu kasutab freemapper vahemälus olevat OSM-i väljavõtet kuupäevast { $date }. Uuema saamiseks tuleb ruumi vabastada ja käivitada `freemapper fetch` uuesti
warning-osm-geofabrik-unavailable = Geofabrik pole saadaval ({ $error }); kasutatakse vahemälus olevat OSM-i väljavõtet kuupäevast { $date }
warning-osm-extract-damaged = vahemälus olev OSM-i väljavõte { $file } on kahjustatud ({ $error }); freemapper eemaldas selle
progress-osm-extract-cached = vahemällu salvestatud OSM-i väljavõte { $region } kuupäevast { $date }
progress-osm-extract-download = allalaadimine: { $url } (umbes { $megabytes } MB)

## Schleswig-Holstein

## Tile lists and dates of the height models

warning-model-tile-cells-empty = { $model } ruut { $tile }: kaardiala { $count } lahtril puudub kõrgus
warning-centre-tile-missing = { $model } ruut { $tile } kaardiala keskel puudub, seetõttu pole kuupäeva
warning-centre-tile-unlisted = ruutude loend ei nimeta kaardiala keskel { $model } ruutu { $tile }, seetõttu pole kuupäeva

## Rhineland-Palatinate

## Hesse

## Lower Saxony

warning-lgln-no-date-unlisted = { $model }: kuupäev puudub, STAC ei loetle kaardiala keskel ühtegi ruutu

## Mecklenburg-Vorpommern

## North Rhine-Westphalia

## After `init`

note-scale-outside-norm = märkus: 1:5000 ei kuulu sprindinormi; freemapper-print hoiatab selle eest ja sümbolid jäävad 100 %-ni
note-scale-unusual = märkus: 1:{ $scale } ei ole selle kaardiliigi tavaline mõõtkava (tavalised on { $usual }); selle mõõtkava failid võivad jääda IOF-i normist välja

## The detail of an error with many forms: a place, a layer

error-place-not-an-osm-id = { $id } ei ole OSM-i id, nagu way/992423119
error-place-invalid-answer = kehtetu vastus kohaotsingust: { $detail }
error-place-not-found = { $id } ei leitud. Nominatim loetleb ainult sildistatud OSM-i objekte, seetõttu märgendita multipolügooni välimist joont seal pole. Tuleb kasutada multipolügooni relatsiooni (--osm relation/<id>) või salvestada kontuur GeoJSON-ina ja kasutada --geojson
error-place-is-a-point = { $id } on punkt, mitte ala; tuleb valida selle maa-ala (joon või relatsioon)
error-place-no-such-part = { $id } koosneb { $count ->
        [one] 1 osast
       *[other] { $count } osast
    }; osa { $part } pole olemas
error-place-several-parts = { $id } on ala, mis koosneb { $count } eraldi osast ({ $sizes }). Kaardiala on üks polügoon: osa saab valida lülitiga --part <n> (1 on suurim) või salvestada soovitud kontuuri GeoJSON-ina ja kasutada --geojson
error-layer-not-a-world-file = { $path }: ei ole world-fail
error-layer-file = { $path }: { $detail }
error-layer-detail = { $detail }
error-layer-no-preview = kihil { $layer } pole eelvaadet; eelvaatega kihid: { $names }
error-layer-no-ndsm-published = selle kaardiala ruutude nDSM-i pole avaldatud, seetõttu ndsm-i malli pole
error-layer-not-made = { $layer } pole veel tehtud; tuleb käivitada { $step ->
        [fetch] freemapper fetch või run (MCP: start_pipeline); ainult Berliin
        [export] freemapper export või run (MCP: start_pipeline)
       *[derive] freemapper derive või run (MCP: start_pipeline)
    }
warning-ocad-no-background = { $error }; OCAD-i kaart ei saa sellest taustakaarti
warning-map-preview-failed = kaart on kirjutatud, kuid selle eelvaade puudub: { $error }
warning-map-kept-outdated = kaardi ala või seaded muutusid pärast kaardi kirjutamist. Kaart jäeti alles, kuid kandidaadikihid on uued, seega võivad mõned objektid mõlemast puududa. Kõigi saamiseks tuleb kaart asendada valikuga --force (vana jääb alles nimega .omap.bak)
warning-training-mtbo-building-gaps = MTBO – { $count } hoonete vahet alla ISMTBOM-i miinimumi.
warning-training-mtbo-short-ways = Kontrolli Mapperis MTBO treeningkaardi lühikesi katkendjoonega teid. ISMTBOM-i miinimumpikkusest lühemaid lõike on { $count }.
warning-training-mtbo-way-gaps = MTBO – { $length } mm teede kattuvusi või liiga väikeseid vahesid.
warning-training-no-tree-cover = treeningkaart jätab parkide lage maa tervikuks: puude katvus (data/tree-cover.tif) puudub; tuleb käivitada `freemapper derive` uuesti
warning-stored-raster-unreadable = { $path } ei saa lugeda ({ $error }); kaart tehakse ilma selle failita. Fail tuleb kustutada ja käivitada uuesti `freemapper run`
warning-ocad-no-paper-frames = OCAD-i lähteprojektil pole veel paberraame; need on failis templates/paper-frame.omap, mis on mall OOM-i jaoks
warning-paper-frames-left-out = failist templates/paper-frame.omap välja jäetud paberraame: { $count }; need asuvad OOM-i kaardi jaoks kaardist liiga kaugel; nihuta need alalehel kaardialale lähemale

