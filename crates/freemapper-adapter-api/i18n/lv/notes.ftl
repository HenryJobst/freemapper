# Progress lines and warnings of the engine (ADR 0092, stage 3). English is the reference.
# Ids: progress- for progress lines, warning- for warnings, word- for names inside other
# messages. A warning gets its prefix from note-warning.

note-warning = brīdinājums: { $text }

warning-other-zone = kartes apgabals atrodas UTM zonā { $zone } (EPSG:{ $epsg }); freemapper visu lejupielādē no jauna šajā zonā
warning-other-crs = kartes apgabals atrodas citā koordinātu tīklā (EPSG:{ $epsg }); freemapper visu lejupielādē no jauna tajā
warning-other-state = kartes apgabals tagad atrodas citas federālās zemes datos; freemapper visu lejupielādē no jauna
warning-no-orthophoto = šim kartes apgabalam nav ortofoto; kartei nav ortofoto sagataves
warning-open-sources-buildings = ēkas nāk no OpenStreetMap: ēku reģistram ir publicēšanas ierobežojums
warning-no-terrain = šim reģionam vēl nav reljefa modeļa; kartei nav ēnojuma, nogāzes, reljefa vai nDSM sagataves, nav augstuma līniju un reljefa kandidātu (nogāžu, pauguru, ieplaku, klinšu sienu), un kāpņu virzienu nosaka pēc garākās malas
warning-terrain-area-uncovered = { $model } nav augstumu { $percent } % kartes apgabala (jūra, ārvalstis vai datu trūkums); tur nav augstuma līniju, ēnojuma vai nogāzes
warning-beyond-coverage = daļa kartes apgabala atrodas ārpus atbalstītajām federālajām zemēm. Tā atrodas ārzemēs vai jūrā. Tur zemēm nav datu, tāpēc ortofoto var būt balts un ALKIS nedod ēkas vai zemes izmantošanu
# A warning whose text is an error.
warning-error = { $error }

## The project file

warning-scale-not-allowed = freemapper.toml: mērogs 1:{ $scale } nav neviens no { $kind } kartēm paredzētajiem mērogiem ({ $allowed }); freemapper-print karti noraidīs
# `$german` is the name of a set's state in the German text; the English text reads it only
# so that both catalogs name the same variables.
warning-layer-entry-ignored = freemapper.toml: ignorēts { $german ->
       *[any] { $what }
    } slāņa ieraksts { $key }: { $reason ->
        [name] nav vienkāršs faila nosaukums
       *[unknown] nav slānis, ko freemapper pazīst
    }

## Disk space

warning-disk-space-unreadable = nevar nolasīt brīvo vietu { $path } diskā ({ $error }), tāpēc freemapper to nepārbauda

## Tiles

warning-tile-changed = { $product } flīze { $tile } avotā mainījusies ({ $old } → { $new })
progress-ndsm-from-bdom = flīzes { $tile } nDSM no virsmas modeļa (bDOM)

## Height models and orthophotos

word-model = { $kind ->
        [terrain] reljefa modelis
        [surface] virsmas modelis
       *[orthophoto] ortofoto
    } ({ $name })
progress-model-download = lejupielādē: { $model }
progress-model-read = nolasa: { $model }
warning-model-unavailable = { $model }: dati nav pieejami ({ $error }); nav nDSM veidnes
warning-model-unavailable-kept = { $model }: dati nav pieejami ({ $error }); atstāts { $fetched } lejupielādētais virsmas modelis
warning-model-tile-unavailable = { $model }: flīzes { $tile } dati nav pieejami ({ $error }); tur nav nDSM veidnes
warning-model-tiles-missing = { $model }: trūkst { $count ->
        [one] flīzes
       *[other] flīžu
    } { $names } { $state ->
        [the-map-area] kartes apgabalā
        [hamburg] Hamburgā
        [hesse] Hesē
        [north-rhine-westphalia] Ziemeļreinā-Vestfālenē
        [schleswig-holstein] Šlēsvigā-Holšteinā
        [mecklenburg-vorpommern] Meklenburgā-Priekšpomerānijā
        [lower-saxony] Lejassaksijā
        [bavaria] Bavārijā
       *[other] reģionā { $state }
    }; veidnes tur paliek tukšas
warning-no-surface-stored = virsmas modelis nav saglabāts; nDSM veidnei palaidiet `freemapper fetch` tiešsaistē
warning-orthophoto-gaps = ortofoto nav attēla { $percent } % kartes apgabala; tur tas ir balts
progress-surface-kept = freemapper nDSM veidnei patur { $fetched } lejupielādēto virsmas modeli
progress-surface-tiles-kept = freemapper nDSM veidnei patur kešoto virsmas modeli { $count ->
        [one] flīzei
       *[other] flīzēm
    } { $names }
progress-orthophoto-unchanged = ortofoto nav mainīts
progress-orthophoto-unchanged-dated = ortofoto nav mainīts ({ $label } { $date })
progress-orthophoto-download = lejupielādē ortofoto: { $provider } { $service }
progress-k-five-unchanged = K5 veidne nav mainīta
progress-k-five-download = lejupielādē K5 karti (1:5000) no Geoportal Berlin WMS
warning-k-five-unavailable = K5 kartes veidne nav pieejama ({ $detail }); izlaista

## The state border

progress-beyond-border = kartes apgabals sniedzas pāri federālās zemes robežai; aiz tās veidnes ir tukšas visur, kur { $provider } ortofoto un augstuma modeļi beidzas. ALKIS un OSM nāk no abām federālajām zemēm
progress-beyond-border-no-data = kartes apgabals sniedzas pāri federālās zemes robežai; nav { $provider } datu flīzēm { $tiles }, tāpēc veidnes tur paliek tukšas

## OSM

warning-osm-extract-missing-kept = kešatmiņā nav OSM izvilkuma; tiek atstāti saglabātie OSM kandidāti no { $date }
progress-osm-extract-read = nolasa OSM izvilkumu { $region } no { $date }
progress-osm-candidates = OSM kandidātu objekti: { $count }

progress-osm-buildings = Ēkas no OpenStreetMap: { $count }
## Permit notes

progress-permits-fetch = lejupielādē { $source } datus atļauju piezīmēm
progress-permits-osm = nolasa OSM izvilkumu { $region } no { $date } atļauju piezīmēm
progress-permits-stored = nolasa saglabātos atļauju piezīmju datus
warning-permits-source-unreachable = { $source } nevarēja nolasīt, tāpēc atļauju piezīmes to izlaiž: { $error }
warning-permits-osm-no-extract = šim kartes apgabalam kešatmiņā nav OSM izvilkuma, tāpēc atļauju piezīmes OSM izlaiž; `freemapper fetch` to lejupielādē

## ALKIS

warning-alkis-coverage-unknown = { $cadastre } ēku pārklājums nav zināms; palaidiet `freemapper fetch` tiešsaistē, lai to ierakstītu
progress-alkis-buildings-download = lejupielādē { $cadastre } ēkas
progress-alkis-buildings = { $cadastre } ēkas: { $count }
warning-alkis-no-buildings = kartes apgabalā netika atrastas { $cadastre } ēkas
warning-buildings-service-down-osm = neizdevās nolasīt { $cadastre } ēkas ({ $error }); ēkas tiek ņemtas no OpenStreetMap
warning-buildings-service-down-kept = neizdevās nolasīt { $cadastre } ēkas ({ $error }); paturētas { $fetched } lejupielādētās ēkas
progress-alkis-skipped = izlaisti { $cadastre } objekti: { $count }: { $list }
warning-alkis-buildings-changed = { $cadastre } ēkas avotā mainījušās ({ $changes })
progress-alkis-no-land-use-stored = nav saglabātas { $cadastre } zemes izmantošanas; aizliegto zonu kandidātiem palaidiet `freemapper fetch` tiešsaistē
progress-alkis-land-use-download = lejupielādē { $cadastre } zemes izmantošanu
progress-alkis-land-use-parts = { $cadastre } zemes izmantošanas daļas: { $count }
warning-alkis-land-use-kept = { $cadastre } zemes izmantošana nav pieejama ({ $error }); tiek atstāta saglabātā zemes izmantošana
warning-alkis-land-use-removed = { $cadastre } zemes izmantošana nav pieejama ({ $error }); saglabātā zemes izmantošana kartes apgabalu vairs neaptver, tāpēc freemapper to noņēma
warning-alkis-land-use-none = { $cadastre } zemes izmantošana nav pieejama ({ $error }); nav aizliegto zonu kandidātu

## The Berlin layers

progress-berlin-none-stored = nav saglabātu Berlīnes ALKIS struktūru; kāpnēm, mūriem, kokiem un nojumēm palaidiet `freemapper fetch` tiešsaistē
progress-berlin-removing = noņem saglabātos Berlīnes slāņus: kartes apgabals vairs nav pie Berlīnes
progress-berlin-download = lejupielādē Berlīnes ALKIS struktūras, koku kadastru, ielu uzmērījumu un punktu slāņus
progress-berlin-features = Berlīnes { $file } objekti: { $count }
warning-berlin-layer-kept = Berlīnes { $file } nav pieejams ({ $detail }); tiek atstāts saglabātais slānis
warning-berlin-layer-skipped = Berlīnes { $file } nav pieejams ({ $detail }); slānis izlaists
error-extra-layer-unknown = nav { $folder } slānis
warning-berlin-buildings-missing = šim apgabalam Berlīnē nav saglabātu ALKIS ēku; palaidiet `freemapper fetch`, lai tās iegūtu no Geoportal Berlin

## The full ALKIS layers (NAS)

progress-nas-none-stored = nav saglabātu pilno ALKIS struktūru; mūriem, žogiem, dzīvžogiem un tiltiem palaidiet `freemapper fetch` tiešsaistē
progress-nas-removing = noņem saglabātos pilnos ALKIS slāņus: kartes apgabals vairs nav federālajā zemē ar NAS pakalpojumu
warning-nas-folder-outside = pilnie ALKIS slāņi izlaisti ({ $folder } ved ārpus projekta mapes)
progress-nas-download = lejupielādē pilnās ALKIS struktūras (NAS)
progress-nas-features = ALKIS NAS { $file } objekti: { $count }
progress-nas-skipped = izlaisti ALKIS NAS { $file } objekti: { $count }: { $list }
warning-nas-layer-kept = ALKIS NAS { $file } nav pieejams ({ $detail }); tiek atstāts saglabātais slānis
warning-nas-layer-skipped = ALKIS NAS { $file } nav pieejams ({ $detail }); slānis izlaists

## The objects of a landscape model (ATKIS Basis-DLM)

progress-dlm-none-stored = nav saglabātu ATKIS Basis-DLM objektu; avotiem, alām, torņiem, pieminekļiem un strūklakām palaidiet `freemapper fetch` tiešsaistē
progress-dlm-removing = noņem saglabātos ATKIS Basis-DLM slāņus: kartes apgabals vairs nav federālajā zemē, kas to nodrošina
warning-dlm-folder-outside = ATKIS Basis-DLM slāņi izlaisti ({ $folder } ved ārpus projekta mapes)
progress-dlm-download = lejupielādē ATKIS Basis-DLM objektus
progress-dlm-features = ATKIS Basis-DLM { $file } objekti: { $count }
progress-dlm-skipped = izlaisti ATKIS Basis-DLM { $file } objekti: { $count }: { $list }
warning-dlm-layer-kept = ATKIS Basis-DLM { $file } nav pieejams ({ $detail }); tiek atstāts saglabātais slānis
warning-dlm-layer-skipped = ATKIS Basis-DLM { $file } nav pieejams ({ $detail }); slānis izlaists

## Tree cadastres

progress-trees-none-stored = nav saglabāta pilsētas koku kadastra; atsevišķiem kokiem palaidiet `freemapper fetch` tiešsaistē
progress-trees-removing = noņem saglabātos koku kadastrus: kartes apgabals vairs nav pilsētā, kurā tāds ir
warning-trees-folder-outside = pilsētu koku kadastri izlaisti ({ $folder } ved ārpus projekta mapes)
progress-trees-download = lejupielādē pilsētu koku kadastrus
progress-trees-count = { $id } koki: { $count }
progress-trees-skipped = izlaisti { $id } koki: { $count }: { $list }
warning-trees-kept = { $id } koku kadastrs nav pieejams ({ $detail }); tiek atstāts saglabātais
warning-trees-skipped = { $id } koku kadastrs nav pieejams ({ $detail }); koki izlaisti

## Deriving the templates

progress-writing = raksta { $path }
progress-contours-steep = horizontāles ik pēc { $interval } m: apvidus ir tik stāvs, ka horizontāles ik pēc { $default } m saplūstu; horizontāļu intervāls { $default } m projektā tās saglabā (`--contour-interval { $default }`)
progress-no-ndsm-recorded = nDSM nav reģistrēts; nDSM veidnei palaidiet `freemapper fetch`
warning-ndsm-tile-invalid = nederīga nDSM flīze { $tile } failā freemapper.toml; izlaista
warning-ndsm-not-cached = nDSM { $tile } nav kešatmiņā; palaidiet `freemapper fetch`
warning-ndsm-unreadable = nDSM { $tile } nav nolasāms ({ $error }); dzēsiet { $path } un palaidiet `freemapper fetch`
warning-surface-unusable = virsmas modelis nav lietojams ({ $error }); palaidiet `freemapper fetch`

## Downloads and the cache

progress-downloading = lejupielādē { $url }
progress-retry-wait = pakalpojums ir aizņemts; jauns mēģinājums pēc { $seconds } s
progress-downloaded = lejupielādēts { $megabytes } MB
progress-downloaded-of = lejupielādēts { $megabytes } MB no { $total } MB
warning-tile-cached-older = tiek izmantota kešotā { $product } flīze { $tile } no { $published } (jaunāka { $newer } nav lejupielādēta)
progress-point-cloud-not-published = flīzei { $tile } nav publicēts lāzera punktu mākonis
progress-point-cloud-cached = kešatmiņā punktu mākonis { $tile }
progress-photo-tiles = aerofoto modelis: { $done }. flīze no { $total }
warning-point-cloud-no-cached = flīzei { $tile } nav kešota punktu mākoņa; tur nav veģetācijas kandidātu
warning-point-cloud-unavailable-skipped = punktu mākonis { $tile } nav pieejams ({ $reason }); tur nav veģetācijas kandidātu
warning-point-clouds-unavailable = lāzera punktu mākoņi nav pieejami ({ $reason }); veģetācijas kandidāti izmanto kešotās flīzes, ja tādas ir
progress-photo-model = lejupielādē IGN aerofoto modeli ({ $megabytes } MB, vienreiz)
warning-photo-model-unavailable = aerofoto modelis nav pieejams ({ $reason }); kartē nav veģetācijas no ortofoto
warning-photo-no-orthophoto = šim kartes apgabalam nav ortofoto; kartē nav no ortofoto iegūtas veģetācijas
warning-photo-no-model = aerofoto modelis nav kešatmiņā (trūkst { $path }); kartē nav no ortofoto iegūtas veģetācijas. Palaidiet `freemapper fetch` tiešsaistē
warning-photo-no-residential = saglabātajos OSM datos nav dzīvojamo teritoriju, tāpēc kartē nav veģetācijas no ortofoto; palaidiet `freemapper fetch` vēlreiz
warning-photo-kept-map = esošajā kartē nav norādīts templates/candidates-photo.omap: atveriet to programmā OpenOrienteering Mapper (Templates > Open template…) vai izveidojiet karti no jauna ar force (vecā saglabājas kā .omap.bak)
warning-photo-no-residential-area = šajā kartes apgabalā OpenStreetMap nav dzīvojamo teritoriju, tāpēc var būt iekrāsoti privāti dārzi; pārbaudiet, vai no ortofoto iegūtie laukumi neatrodas privātā zemē
progress-no-point-clouds = šeit vēl nav lāzera punktu mākoņu veģetācijai: federālā zeme nepublicē tādus, ko freemapper var nolasīt, vai ne kartes koordinātu sistēmā
warning-point-clouds-not-fetched = veģetācija ir izvēlēta, bet punktu mākoņi nav ielādēti; palaidiet `freemapper fetch`, lai tos ielādētu
warning-point-cloud-unreadable = punktu mākonis { $tile } nav nolasāms ({ $error }); dzēsiet { $path } un palaidiet `freemapper fetch`
warning-osm-extract-nearest = 100 m attālumā no teritorijas nav OSM izvilkuma. Tiek lasīts tuvākais izvilkums, { $extract }
warning-osm-disk-full-cached = disks ir pilns, tāpēc freemapper izmanto kešoto OSM izvilkumu no { $date }. Atbrīvojiet vietu un vēlreiz palaidiet `freemapper fetch`, lai iegūtu jaunāku
warning-osm-geofabrik-unavailable = Geofabrik nav pieejams ({ $error }); tiek izmantots kešotais OSM izvilkums no { $date }
warning-osm-extract-damaged = kešatmiņā esošais OSM izvilkums { $file } ir bojāts ({ $error }); freemapper to noņēma
progress-osm-extract-cached = kešatmiņā OSM izvilkums { $region } no { $date }
progress-osm-extract-download = lejupielādē { $url } (apmēram { $megabytes } MB)

## Schleswig-Holstein

## Tile lists and dates of the height models

warning-model-tile-cells-empty = { $model } flīze { $tile }: kartes apgabala šūnām bez augstuma: { $count }
warning-centre-tile-missing = kartes apgabala centrā trūkst { $model } flīzes { $tile }, tāpēc nav datuma
warning-centre-tile-unlisted = flīžu sarakstā nav { $model } flīzes { $tile } kartes apgabala centrā, tāpēc nav datuma

## Rhineland-Palatinate

## Hesse

## Lower Saxony

warning-lgln-no-date-unlisted = { $model }: nav datuma, STAC neuzskaita nevienu flīzi kartes apgabala centrā

## Mecklenburg-Vorpommern

## North Rhine-Westphalia

## After `init`

note-scale-outside-norm = piezīme: 1:5000 nav sprinta normā; freemapper-print par to brīdina, un simboli paliek 100% apmērā
note-scale-unusual = piezīme: 1:{ $scale } nav parasts mērogs šim kartes veidam (parastie ir { $usual }); faili šajā mērogā var neatbilst IOF normai

## The detail of an error with many forms: a place, a layer

error-place-not-an-osm-id = { $id } nav OSM id kā way/992423119
error-place-invalid-answer = nederīga atbilde no vietas meklēšanas: { $detail }
error-place-not-found = { $id } nav atrasts. Nominatim uzskaita tikai marķētus OSM objektus, tāpēc multipoligona nemarķēta ārējā līnija tur nav. Lietojiet multipoligona relāciju (--osm relation/<id>) vai saglabājiet kontūru kā GeoJSON un lietojiet --geojson
error-place-is-a-point = { $id } ir punkts, nevis apgabals; izvēlieties tā teritoriju (way vai relation)
error-place-no-such-part = { $id } ir { $count ->
        [zero] { $count } daļu
        [one] { $count } daļa
       *[other] { $count } daļas
    }; daļas { $part } nav
error-place-several-parts = { $id } ir apgabals ar vairākām atsevišķām daļām ({ $count }: { $sizes }). Kartes apgabals ir viens daudzstūris: izvēlieties daļu ar --part <n> (1 ir lielākā) vai saglabājiet vēlamo kontūru kā GeoJSON un lietojiet --geojson
error-layer-not-a-world-file = { $path }: nav world fails
error-layer-file = { $path }: { $detail }
error-layer-detail = { $detail }
error-layer-no-preview = { $layer } nav priekšskatījuma; slāņi ar priekšskatījumiem: { $names }
error-layer-no-ndsm-published = šī kartes apgabala flīzēm nav publicēts nDSM, tāpēc nav ndsm veidnes
error-layer-not-made = { $layer } vēl nav izveidots; palaidiet { $step ->
        [fetch] freemapper fetch vai run (MCP: start_pipeline); tikai Berlīne
        [export] freemapper export vai run (MCP: start_pipeline)
       *[derive] freemapper derive vai run (MCP: start_pipeline)
    }
warning-ocad-no-background = { $error }; OCAD karte no tā nesaņem fonu
warning-map-preview-failed = karte ir ierakstīta, bet tās priekšskatījuma nav: { $error }
warning-map-kept-outdated = kartes apgabals vai iestatījumi ir mainījušies pēc kartes ierakstīšanas. Karte ir paturēta, bet kandidātu slāņi ir jauni, tāpēc dažu objektu var nebūt ne vienā, ne otrā. Lai iegūtu visus, aizstājiet karti ar --force (vecā paliek kā .omap.bak)
warning-training-mtbo-building-gaps = MTBO – { $count } atstarpes starp ēkām ir mazākas par ISMTBOM minimumu.
warning-training-mtbo-short-ways = Pārbaudi programmā Mapper īsos, ar pārtrauktu līniju attēlotos ceļus MTBO treniņu kartē. Par ISMTBOM minimālo garumu īsāku posmu skaits ir { $count }.
warning-training-mtbo-way-gaps = MTBO – { $length } mm ceļu pārklāšanās vai nepietiekamas atstarpes.
warning-training-no-tree-cover = treniņu karte patur parku atklātās zemes veselas: trūkst koku seguma (data/tree-cover.tif); vēlreiz palaidiet `freemapper derive`
warning-stored-raster-unreadable = { $path } nav nolasāms ({ $error }); karte tiek veidota bez šī faila. Dzēsiet failu un vēlreiz palaidiet `freemapper run`
warning-ocad-no-paper-frames = OCAD sākumprojektam vēl nav papīra rāmju; tie ir OOM veidnē templates/paper-frame.omap
warning-paper-frames-left-out = no templates/paper-frame.omap izlaisti papīra rāmji: { $count }; OOM kartei tie atrodas pārāk tālu no kartes; apgabala lapā pavelciet tos tuvāk kartes apgabalam

