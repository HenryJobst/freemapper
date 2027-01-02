# Progress lines and warnings of the engine (ADR 0092, stage 3). English is the reference.
# Ids: progress- for progress lines, warning- for warnings, word- for names inside other
# messages. A warning gets its prefix from note-warning.

note-warning = varning: { $text }

warning-other-zone = kartområdet ligger i UTM-zon { $zone } (EPSG:{ $epsg }); freemapper hämtar allt på nytt i den zonen
warning-other-crs = kartområdet ligger i ett annat rutnät (EPSG:{ $epsg }); freemapper hämtar allt på nytt i det
warning-other-state = kartområdet ligger nu i en annan delstats data; freemapper hämtar allt på nytt
warning-no-orthophoto = det finns inget ortofoto för det här kartutsnittet; kartan har ingen ortofotomall
warning-open-sources-buildings = byggnaderna kommer från OpenStreetMap: byggnadsregistret har en publiceringsbegränsning
warning-no-terrain = den här regionen har ännu ingen terrängmodell; kartan har ingen skuggrelief-, lutnings-, relief- eller nDSM-mall, inga höjdkurvor och inga terrängkandidater (slänter, knallar, sänkor, bergväggar), och trappor får sin riktning från långsidan
warning-terrain-area-uncovered = { $model } har inga höjder för { $percent } % av kartområdet (hav, utland eller lucka i data); där finns inga höjdkurvor, skuggning eller lutning
warning-beyond-coverage = en del av kartområdet ligger utanför de delstater som stöds. Den ligger utomlands eller till havs. Delstaterna har inga data där, så ortofotot kan vara vitt och ALKIS ger varken byggnader eller markanvändning
# A warning whose text is an error.
warning-error = { $error }

## The project file

warning-scale-not-allowed = freemapper.toml: skala 1:{ $scale } är ingen av skalorna för { $kind ->
        [schoolyard] skolgårdskartor
        [forest] skogskartor
       *[sprint] sprintkartor
    } ({ $allowed }); freemapper-print kommer att vägra kartan
# `$german` is the name of a set's state in the German text; the English text reads it only
# so that both catalogs name the same variables.
warning-layer-entry-ignored = freemapper.toml: ignorerade posten { $key } bland { $what ->
        [tree] trädlagren
        [NAS] NAS-lagren
        [set] extralagren
       *[other] { $german }-lagren
    }: { $reason ->
        [name] inget vanligt filnamn
       *[unknown] inget lager som freemapper känner till
    }

## Disk space

warning-disk-space-unreadable = det går inte att läsa det lediga diskutrymmet för { $path } ({ $error }), så freemapper kontrollerar det inte

## Tiles

warning-tile-changed = { $product }-rutan { $tile } har ändrats hos källan ({ $old } → { $new })
progress-ndsm-from-bdom = nDSM för rutan { $tile } från ytmodellen (bDOM)

## Height models and orthophotos

word-model = { $kind ->
        [terrain] terrängmodell
        [surface] ytmodell
       *[orthophoto] ortofoto
    } ({ $name })
progress-model-download = laddar ner { $model }
progress-model-read = läser { $model }
warning-model-unavailable = { $model } är inte tillgänglig ({ $error }); ingen nDSM-mall
warning-model-unavailable-kept = { $model } är inte tillgänglig ({ $error }); behåller ytmodellen som hämtades { $fetched }
warning-model-tile-unavailable = { $model } för rutan { $tile } är inte tillgänglig ({ $error }); ingen nDSM-mall där
warning-model-tiles-missing = { $model }: { $state ->
        [the-map-area] I kartområdet
        [hamburg] I Hamburg
        [hesse] I Hessen
        [north-rhine-westphalia] I Nordrhein-Westfalen
        [schleswig-holstein] I Schleswig-Holstein
        [mecklenburg-vorpommern] I Mecklenburg-Vorpommern
        [lower-saxony] I Niedersachsen
        [bavaria] I Bayern
       *[other] I { $state }
    } { $count ->
        [one] saknas rutan
       *[other] saknas rutorna
    } { $names }; mallarna förblir tomma där
warning-no-surface-stored = ingen ytmodell sparad; kör `freemapper fetch` online för nDSM-mallen
warning-orthophoto-gaps = ortofotot saknar bild för { $percent } % av kartområdet; där är det vitt
progress-surface-kept = freemapper behåller ytmodellen som hämtades { $fetched } för nDSM-mallen
progress-surface-tiles-kept = freemapper behåller den cachade ytmodellen för { $count ->
        [one] rutan
       *[other] rutorna
    } { $names } för nDSM-mallen
progress-orthophoto-unchanged = ortofotot är oförändrat
progress-orthophoto-unchanged-dated = ortofotot är oförändrat ({ $label } { $date })
progress-orthophoto-download = laddar ner ortofotot från { $provider } { $service }
progress-k-five-unchanged = K5-mallen är oförändrad
progress-k-five-download = laddar ner K5-kartan (1:5000) från Geoportal Berlin WMS
warning-k-five-unavailable = K5-kartmallen är inte tillgänglig ({ $detail }); hoppades över

## The state border

progress-beyond-border = kartområdet sträcker sig över delstatsgränsen; bortom den är mallarna tomma där { $provider }-ortofotot och höjdmodellerna tar slut. ALKIS och OSM kommer från båda delstaterna
progress-beyond-border-no-data = kartområdet sträcker sig över delstatsgränsen; inga { $provider }-data för { $tiles }, så mallarna förblir tomma där

## OSM

warning-osm-extract-missing-kept = inget OSM-extrakt i cachen; behåller de sparade OSM-kandidaterna från { $date }
progress-osm-extract-read = läser OSM-extrakt { $region } från { $date }
progress-osm-candidates = { $count } OSM-kandidatobjekt

progress-osm-buildings = Byggnader från OpenStreetMap: { $count }
## Permit notes

progress-permits-fetch = hämtar { $source }-data för tillståndsnoteringarna
progress-permits-osm = läser OSM-extrakt { $region } från { $date } för tillståndsnoteringarna
progress-permits-stored = läser de sparade uppgifterna för tillståndsnoteringarna
warning-permits-source-unreachable = { $source } gick inte att läsa, så tillståndsnoteringarna utelämnar den: { $error }
warning-permits-osm-no-extract = inget OSM-extrakt finns i cachen för det här kartområdet, så tillståndsnoteringarna utelämnar OSM; `freemapper fetch` laddar ner det

## ALKIS

warning-alkis-coverage-unknown = täckningen för { $cadastre }-byggnader är okänd; kör `freemapper fetch` online för att spara den
progress-alkis-buildings-download = laddar ner { $cadastre }-byggnader
progress-alkis-buildings = { $count } { $cadastre }-byggnader
warning-alkis-no-buildings = inga { $cadastre }-byggnader hittades i kartområdet
warning-buildings-service-down-osm = { $cadastre }-byggnaderna kunde inte läsas ({ $error }); byggnaderna kommer i stället från OpenStreetMap
warning-buildings-service-down-kept = { $cadastre }-byggnaderna kunde inte läsas ({ $error }); byggnaderna som hämtades { $fetched } behålls
progress-alkis-skipped = hoppade över { $count } { $cadastre }-objekt: { $list }
warning-alkis-buildings-changed = { $cadastre }-byggnaderna har ändrats hos källan ({ $changes })
progress-alkis-no-land-use-stored = ingen { $cadastre }-markanvändning sparad; kör `freemapper fetch` online för kandidater till förbjudna områden
progress-alkis-land-use-download = laddar ner { $cadastre }-markanvändning
progress-alkis-land-use-parts = { $count } { $cadastre }-markanvändningsdelar
warning-alkis-land-use-kept = { $cadastre }-markanvändning är inte tillgänglig ({ $error }); behåller den sparade markanvändningen
warning-alkis-land-use-removed = { $cadastre }-markanvändning är inte tillgänglig ({ $error }); den sparade markanvändningen täcker inte längre kartområdet, så freemapper tog bort den
warning-alkis-land-use-none = { $cadastre }-markanvändning är inte tillgänglig ({ $error }); inga kandidater till förbjudna områden

## The Berlin layers

progress-berlin-none-stored = inga Berlin-ALKIS-strukturer sparade; kör `freemapper fetch` online för trappor, murar, träd och skärmtak
progress-berlin-removing = tar bort de sparade Berlin-lagren: kartområdet ligger inte längre nära Berlin
progress-berlin-download = laddar ner Berlin-ALKIS-strukturer, trädkataster, gatuinventering och punktlager
progress-berlin-features = { $count } Berlin-objekt i { $file }
warning-berlin-layer-kept = Berlin { $file } är inte tillgänglig ({ $detail }); behåller det sparade lagret
warning-berlin-layer-skipped = Berlin { $file } är inte tillgänglig ({ $detail }); lagret hoppades över
error-extra-layer-unknown = inte ett lager i { $folder }
warning-berlin-buildings-missing = inga ALKIS-byggnader sparade för det här området i Berlin; kör `freemapper fetch` för att hämta dem från Geoportal Berlin

## The full ALKIS layers (NAS)

progress-nas-none-stored = inga fullständiga ALKIS-strukturer sparade; kör `freemapper fetch` online för murar, staket, häckar och broar
progress-nas-removing = tar bort de sparade fullständiga ALKIS-lagren: kartområdet ligger inte längre i en delstat med NAS-tjänst
warning-nas-folder-outside = fullständiga ALKIS-lager hoppades över ({ $folder } leder ut ur projektmappen)
progress-nas-download = laddar ner de fullständiga ALKIS-strukturerna (NAS)
progress-nas-features = { $count } ALKIS NAS-objekt i { $file }
progress-nas-skipped = hoppade över { $count } ALKIS NAS-objekt i { $file }: { $list }
warning-nas-layer-kept = ALKIS NAS { $file } är inte tillgänglig ({ $detail }); behåller det sparade lagret
warning-nas-layer-skipped = ALKIS NAS { $file } är inte tillgänglig ({ $detail }); lagret hoppades över

## The objects of a landscape model (ATKIS Basis-DLM)

progress-dlm-none-stored = inga objekt ur ATKIS Basis-DLM sparade; kör `freemapper fetch` online för källor, grottor, torn, minnesmärken och fontäner
progress-dlm-removing = tar bort de sparade lagren ur ATKIS Basis-DLM: kartområdet ligger inte längre i en delstat som tillhandahåller det
warning-dlm-folder-outside = lager ur ATKIS Basis-DLM hoppades över ({ $folder } leder ut ur projektmappen)
progress-dlm-download = laddar ner objekten ur ATKIS Basis-DLM
progress-dlm-features = { $count } ATKIS Basis-DLM-objekt i { $file }
progress-dlm-skipped = hoppade över { $count } ATKIS Basis-DLM-objekt i { $file }: { $list }
warning-dlm-layer-kept = ATKIS Basis-DLM { $file } är inte tillgänglig ({ $detail }); behåller det sparade lagret
warning-dlm-layer-skipped = ATKIS Basis-DLM { $file } är inte tillgänglig ({ $detail }); lagret hoppades över

## Tree cadastres

progress-trees-none-stored = inget stadsträdkataster sparat; kör `freemapper fetch` online för de enskilda träden
progress-trees-removing = tar bort de sparade trädkatastren: kartområdet ligger inte längre i en stad som har ett
warning-trees-folder-outside = stadsträdkatastren hoppades över ({ $folder } leder ut ur projektmappen)
progress-trees-download = laddar ner stadsträdkatastren
progress-trees-count = { $count } { $id }-träd
progress-trees-skipped = hoppade över { $count } { $id }-träd: { $list }
warning-trees-kept = trädkatastret { $id } är inte tillgängligt ({ $detail }); behåller det sparade
warning-trees-skipped = trädkatastret { $id } är inte tillgängligt ({ $detail }); träden hoppades över

## Deriving the templates

progress-writing = skriver { $path }
progress-contours-steep = höjdkurvor var { $interval } m: terrängen är så brant att höjdkurvor var { $default } m skulle flyta ihop; en ekvidistans på { $default } m i projektet behåller dem (`--contour-interval { $default }`)
progress-no-ndsm-recorded = ingen nDSM registrerad; kör `freemapper fetch` för nDSM-mallen
warning-ndsm-tile-invalid = ogiltig nDSM-ruta { $tile } i freemapper.toml; hoppades över
warning-ndsm-not-cached = nDSM { $tile } finns inte i cachen; kör `freemapper fetch`
warning-ndsm-unreadable = nDSM { $tile } går inte att läsa ({ $error }); ta bort { $path } och kör `freemapper fetch`
warning-surface-unusable = ytmodellen är oanvändbar ({ $error }); kör `freemapper fetch`

## Downloads and the cache

progress-downloading = laddar ner { $url }
progress-retry-wait = tjänsten är upptagen; försöker igen om { $seconds } s
progress-downloaded = nedladdat { $megabytes } MB
progress-downloaded-of = nedladdat { $megabytes } MB av { $total } MB
warning-tile-cached-older = använder den cachade { $product }-rutan { $tile } från { $published } (den nyare { $newer } laddades inte ner)
progress-point-cloud-not-published = inget laserpunktmoln publicerat för rutan { $tile }
progress-point-cloud-cached = cachat punktmoln { $tile }
progress-photo-tiles = flygfotomodell: ruta { $done } av { $total }
warning-point-cloud-no-cached = inget cachat punktmoln för rutan { $tile }; inga vegetationskandidater där
warning-point-cloud-unavailable-skipped = punktmolnet { $tile } är inte tillgängligt ({ $reason }); inga vegetationskandidater där
warning-point-clouds-unavailable = laserpunktmolnen är inte tillgängliga ({ $reason }); vegetationskandidaterna använder de cachade rutorna, om det finns några
progress-photo-model = hämtar IGN:s flygfotomodell ({ $megabytes } MB, en gång)
warning-photo-model-unavailable = flygfotomodellen är inte tillgänglig ({ $reason }); kartan har ingen växtlighet från ortofotot
warning-photo-no-orthophoto = det finns inget ortofoto för det här kartutsnittet; kartan har ingen vegetation från ortofotot
warning-photo-no-model = flygbildsmodellen finns inte i cachen ({ $path } saknas); kartan har ingen vegetation från ortofotot. Kör `freemapper fetch` online
warning-photo-no-residential = de sparade OSM-data saknar bostadsområdena, så kartan får ingen vegetation från ortofotot; kör `freemapper fetch` igen
warning-photo-kept-map = den befintliga kartan anger inte templates/candidates-photo.omap: öppna den i OpenOrienteering Mapper (Templates > Open template…) eller skriv kartan på nytt med force (den gamla finns kvar som .omap.bak)
warning-photo-no-residential-area = OpenStreetMap har inget bostadsområde i det här kartutsnittet, så privata trädgårdar kan vara färglagda; kontrollera om ytorna från ortofotot ligger på privat mark
progress-no-point-clouds = inga laserpunktmoln för vegetationen här ännu: delstaten publicerar inga som freemapper kan läsa, eller inte i kartans koordinatsystem
warning-point-clouds-not-fetched = vegetationen är vald, men inga punktmoln är laddade; kör `freemapper fetch` för att ladda dem
warning-point-cloud-unreadable = punktmolnet { $tile } går inte att läsa ({ $error }); ta bort { $path } och kör `freemapper fetch`
warning-osm-extract-nearest = inget OSM-utdrag inom 100 m från området. Det närmaste utdraget läses, { $extract }
warning-osm-disk-full-cached = disken är full, så freemapper använder det cachade OSM-extraktet från { $date }. Frigör utrymme och kör `freemapper fetch` igen för ett nyare
warning-osm-geofabrik-unavailable = Geofabrik är inte tillgängligt ({ $error }); använder det cachade OSM-extraktet från { $date }
warning-osm-extract-damaged = OSM-utdraget { $file } i cachen är skadat ({ $error }); freemapper har tagit bort det
progress-osm-extract-cached = cachat OSM-extrakt { $region } från { $date }
progress-osm-extract-download = laddar ner { $url } (cirka { $megabytes } MB)

## Schleswig-Holstein

## Tile lists and dates of the height models

warning-model-tile-cells-empty = { $model }-rutan { $tile }: { $count } celler i kartområdet saknar höjd
warning-centre-tile-missing = { $model }-rutan { $tile } i kartområdets mitt saknas, så det finns inget datum
warning-centre-tile-unlisted = rutlistan nämner ingen { $model }-ruta { $tile } i kartområdets mitt, så det finns inget datum

## Rhineland-Palatinate

## Hesse

## Lower Saxony

warning-lgln-no-date-unlisted = { $model }: inget datum, STAC listar ingen ruta i kartområdets mitt

## Mecklenburg-Vorpommern

## North Rhine-Westphalia

## After `init`

note-scale-outside-norm = obs: 1:5000 ingår inte i sprintnormen; freemapper-print varnar för det och symbolerna förblir på 100 %
note-scale-unusual = obs: 1:{ $scale } är ingen vanlig skala för den här karttypen (de vanliga är { $usual }); filer i den här skalan kan hamna utanför IOF-normen

## The detail of an error with many forms: a place, a layer

error-place-not-an-osm-id = { $id } är inget OSM-id som way/992423119
error-place-invalid-answer = ogiltigt svar från platssökningen: { $detail }
error-place-not-found = { $id } hittades inte. Nominatim listar bara taggade OSM-objekt, så en otaggad yttre linje i en multipolygon finns inte där. Använd i stället multipolygonrelationen (--osm relation/<id>), eller spara konturen som GeoJSON och använd --geojson
error-place-is-a-point = { $id } är en punkt, inte ett område; välj dess område (en linje eller relation)
error-place-no-such-part = { $id } har { $count ->
        [one] 1 del
       *[other] { $count } delar
    }; det finns ingen del { $part }
error-place-several-parts = { $id } är ett område med { $count } separata delar ({ $sizes }). Ett kartområde är en polygon: välj en del med --part <n> (1 är den största), eller spara den kontur du vill ha som GeoJSON och använd --geojson
error-layer-not-a-world-file = { $path }: inte en world-fil
error-layer-file = { $path }: { $detail }
error-layer-detail = { $detail }
error-layer-no-preview = ingen förhandsvisning för { $layer }; lager med förhandsvisning: { $names }
error-layer-no-ndsm-published = ingen nDSM är publicerad för rutorna i det här kartområdet, så det finns ingen ndsm-mall
error-layer-not-made = { $layer } är inte gjord än; kör { $step ->
        [fetch] freemapper fetch eller run (MCP: start_pipeline); endast Berlin
        [export] freemapper export eller run (MCP: start_pipeline)
       *[derive] freemapper derive eller run (MCP: start_pipeline)
    }
warning-ocad-no-background = { $error }; OCAD-kartan får ingen bakgrund av den
warning-map-preview-failed = kartan är skriven, men dess förhandsvisning saknas: { $error }
warning-map-kept-outdated = kartområdet eller inställningarna har ändrats sedan kartan skrevs. Kartan behölls, men kandidatlagren är nya, så vissa objekt kan saknas i båda. Ersätt kartan med --force för att få med alla (den gamla finns kvar som .omap.bak)
warning-training-mtbo-building-gaps = MTBO – { $count } avstånd mellan byggnader under ISMTBOM-kravet.
warning-training-mtbo-short-ways = Kontrollera de korta streckade stigarna på MTBO-träningskartan i Mapper. Antalet avsnitt under ISMTBOM:s minimilängd är { $count }.
warning-training-mtbo-way-gaps = MTBO – { $length } mm med överlapp eller för litet avstånd mellan vägar och stigar.
warning-training-no-tree-cover = träningskartan behåller parkernas öppna mark hel: trädtäckningen (data/tree-cover.tif) saknas; kör `freemapper derive` igen
warning-stored-raster-unreadable = { $path } går inte att läsa ({ $error }); kartan görs utan filen. Ta bort filen och kör `freemapper run` igen
warning-ocad-no-paper-frames = OCAD-startpunkten har ännu inga pappersramar; de finns i templates/paper-frame.omap, en mall för OOM
warning-paper-frames-left-out = pappersramar utelämnade ur templates/paper-frame.omap: { $count }; de ligger för långt från kartan för en OOM-karta; flytta dem närmare kartområdet på områdessidan

