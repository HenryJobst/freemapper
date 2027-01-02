# Progress lines and warnings of the engine (ADR 0092, stage 3). English is the reference.
# Ids: progress- for progress lines, warning- for warnings, word- for names inside other
# messages. A warning gets its prefix from note-warning.

note-warning = warning: { $text }

warning-other-zone = oblasť mapy leží v pásme UTM { $zone } (EPSG:{ $epsg }); freemapper v ňom stiahne všetko znova
warning-other-crs = oblasť mapy leží v inej súradnicovej sieti (EPSG:{ $epsg }); freemapper v nej stiahne všetko znova
warning-other-state = oblasť mapy teraz leží v dátach inej spolkovej krajiny; freemapper stiahne všetko znova
warning-no-orthophoto = pre tento výrez mapy nie je ortofoto; mapa nemá šablónu s ortofotom
warning-open-sources-buildings = budovy pochádzajú z OpenStreetMap: register budov má obmedzenie zverejnenia
warning-no-terrain = tento región zatiaľ nemá model terénu; mapa nemá šablónu tieňovaného reliéfu, sklonu, reliéfu ani nDSM, žiadne vrstevnice a žiadnych kandidátov terénu (svahy, pahorky, preliačiny, skalné steny) a schody dostanú smer podľa dlhšej strany
warning-terrain-area-uncovered = { $model } nemá výšky pre { $percent } % územia mapy (more, zahraničie alebo medzera v údajoch); nie sú tam vrstevnice, tieňovanie ani sklon
warning-beyond-coverage = časť oblasti mapy leží mimo podporovaných spolkových krajín. Leží v zahraničí alebo na mori. Spolkové krajiny tam nemajú dáta, takže ortofoto môže byť biele a ALKIS nedá žiadne budovy ani využitie pôdy
# A warning whose text is an error.
warning-error = { $error }

## The project file

warning-scale-not-allowed = freemapper.toml: mierka 1:{ $scale } nie je medzi mierkami pre { $kind } mapy ({ $allowed }); freemapper-print mapu odmietne
# `$german` is the name of a set's state in the German text; the English text reads it only
# so that both catalogs name the same variables.
warning-layer-entry-ignored = freemapper.toml: záznam { $key } { $what ->
        [tree] vrstiev stromov
        [NAS] vrstiev NAS
        [set] doplnkových vrstiev
       *[other] vrstiev { $german }
    } sa ignoruje: { $reason ->
        [name] nie je obyčajný názov súboru
       *[unknown] nie je vrstva, ktorú freemapper pozná
    }

## Disk space

warning-disk-space-unreadable = voľné miesto na disku { $path } sa nedá prečítať ({ $error }), preto ho freemapper nekontroluje

## Tiles

warning-tile-changed = dlaždica { $tile } produktu { $product } sa u zdroja zmenila ({ $old } → { $new })
progress-ndsm-from-bdom = nDSM dlaždice { $tile } z modelu povrchu (bDOM)

## Height models and orthophotos

word-model = { $kind ->
        [terrain] model terénu
        [surface] model povrchu
       *[orthophoto] ortofoto
    } ({ $name })
progress-model-download = sťahuje sa { $model }
progress-model-read = číta sa { $model }
warning-model-unavailable = { $model } nie je k dispozícii ({ $error }); bez podkladu nDSM
warning-model-unavailable-kept = { $model } nie je k dispozícii ({ $error }); zachovaný zostáva model povrchu stiahnutý { $fetched }
warning-model-tile-unavailable = { $model } dlaždice { $tile } nie je k dispozícii ({ $error }); tam bez podkladu nDSM
warning-model-tiles-missing = { $model }: { $state ->
        [the-map-area] V oblasti mapy
        [hamburg] V Hamburgu
        [hesse] V Hesensku
        [north-rhine-westphalia] V Severnom Porýní-Vestfálsku
        [schleswig-holstein] V Šlezvicku-Holštajnsku
        [mecklenburg-vorpommern] V Meklenbursku-Predpomoransku
        [lower-saxony] V Dolnom Sasku
        [bavaria] V Bavorsku
       *[other] V { $state }
    } { $count ->
        [one] chýba dlaždica
        [few] chýbajú dlaždice
       *[other] chýbajú dlaždice
    } { $names }; podklady tam zostanú prázdne
warning-no-surface-stored = nie je uložený model povrchu; pre podklad nDSM spusti `freemapper fetch` online
warning-orthophoto-gaps = ortofoto nemá pre { $percent } % oblasti mapy žiadnu snímku; tam je biele
progress-surface-kept = freemapper ponecháva model povrchu stiahnutý { $fetched } pre podklad nDSM
progress-surface-tiles-kept = freemapper ponecháva uložený model povrchu pre { $count ->
        [one] dlaždicu
        [few] dlaždice
       *[other] dlaždíc
    } { $names } pre podklad nDSM
progress-orthophoto-unchanged = ortofoto nezmenené
progress-orthophoto-unchanged-dated = ortofoto nezmenené ({ $label } { $date })
progress-orthophoto-download = sťahuje sa ortofoto zo služby { $provider } { $service }
progress-k-five-unchanged = podklad K5 nezmenený
progress-k-five-download = sťahuje sa mapa K5 (1:5000) zo služby WMS Geoportal Berlin
warning-k-five-unavailable = mapový podklad K5 nie je k dispozícii ({ $detail }); preskočené

## The state border

progress-beyond-border = oblasť mapy zasahuje za hranicu spolkovej krajiny; za ňou sú podklady prázdne všade, kde ortofoto a výškové modely { $provider } končia. ALKIS a OSM pochádzajú z oboch spolkových krajín
progress-beyond-border-no-data = oblasť mapy zasahuje za hranicu spolkovej krajiny; pre { $tiles } nie sú dáta { $provider }, takže tam podklady zostanú prázdne

## OSM

warning-osm-extract-missing-kept = vo vyrovnávacej pamäti nie je výrez OSM; ponechávajú sa uložení kandidáti OSM z { $date }
progress-osm-extract-read = číta sa výrez OSM { $region } z { $date }
progress-osm-candidates = { $count } kandidátskych objektov OSM

progress-osm-buildings = budov z OpenStreetMap: { $count }
## Permit notes

progress-permits-fetch = sťahujú sa dáta { $source } pre poznámky k povoleniam
progress-permits-osm = číta sa výrez OSM { $region } z { $date } pre poznámky k povoleniam
progress-permits-stored = čítajú sa uložené dáta poznámok k povoleniam
warning-permits-source-unreachable = { $source } sa nepodarilo prečítať, preto ho poznámky k povoleniam vynechávajú: { $error }
warning-permits-osm-no-extract = pre túto oblasť mapy nie je vo vyrovnávacej pamäti výrez OSM, preto poznámky k povoleniam OSM vynechávajú; `freemapper fetch` ho stiahne

## ALKIS

warning-alkis-coverage-unknown = pokrytie budov { $cadastre } je neznáme; na jeho zaznamenanie spusti `freemapper fetch` online
progress-alkis-buildings-download = sťahujú sa budovy { $cadastre }
progress-alkis-buildings = { $count } budov { $cadastre }
warning-alkis-no-buildings = v oblasti mapy sa nenašli žiadne budovy { $cadastre }
warning-buildings-service-down-osm = budovy { $cadastre } sa nepodarilo načítať ({ $error }); budovy pochádzajú namiesto toho z OpenStreetMap
warning-buildings-service-down-kept = budovy { $cadastre } sa nepodarilo načítať ({ $error }); ponechané sú budovy načítané { $fetched }
progress-alkis-skipped = preskočených { $count } objektov { $cadastre }: { $list }
warning-alkis-buildings-changed = budovy { $cadastre } sa u zdroja zmenili ({ $changes })
progress-alkis-no-land-use-stored = nie je uložené využitie pôdy { $cadastre }; pre kandidátov na plochy, do ktorých sa nesmie vstupovať, spusti `freemapper fetch` online
progress-alkis-land-use-download = sťahuje sa využitie pôdy { $cadastre }
progress-alkis-land-use-parts = { $count } častí využitia pôdy { $cadastre }
warning-alkis-land-use-kept = využitie pôdy { $cadastre } nie je k dispozícii ({ $error }); ponecháva sa uložené využitie pôdy
warning-alkis-land-use-removed = využitie pôdy { $cadastre } nie je k dispozícii ({ $error }); uložené využitie pôdy už nepokrýva oblasť mapy, preto ho freemapper odstránil
warning-alkis-land-use-none = využitie pôdy { $cadastre } nie je k dispozícii ({ $error }); bez kandidátov na plochy, do ktorých sa nesmie vstupovať

## The Berlin layers

progress-berlin-none-stored = nie sú uložené berlínske štruktúry ALKIS; pre schody, múry, stromy a prístrešky spusti `freemapper fetch` online
progress-berlin-removing = odstraňujú sa uložené berlínske vrstvy: oblasť mapy už nie je pri Berlíne
progress-berlin-download = sťahujú sa berlínske štruktúry ALKIS, kataster stromov, mapovanie ulíc a bodové vrstvy
progress-berlin-features = { $count } objektov Berlín { $file }
warning-berlin-layer-kept = Berlín { $file } nie je k dispozícii ({ $detail }); ponecháva sa uložená vrstva
warning-berlin-layer-skipped = Berlín { $file } nie je k dispozícii ({ $detail }); vrstva preskočená
error-extra-layer-unknown = nie je vrstva z { $folder }
warning-berlin-buildings-missing = pre túto oblasť v Berlíne nie sú uložené budovy ALKIS; `freemapper fetch` ich stiahne z Geoportal Berlin

## The full ALKIS layers (NAS)

progress-nas-none-stored = nie sú uložené úplné štruktúry ALKIS; pre múry, ploty, živé ploty a mosty spusti `freemapper fetch` online
progress-nas-removing = odstraňujú sa uložené úplné vrstvy ALKIS: oblasť mapy už nie je v spolkovej krajine so službou NAS
warning-nas-folder-outside = úplné vrstvy ALKIS preskočené ({ $folder } vedie mimo priečinka projektu)
progress-nas-download = sťahujú sa úplné štruktúry ALKIS (NAS)
progress-nas-features = { $count } objektov ALKIS NAS { $file }
progress-nas-skipped = preskočených { $count } objektov ALKIS NAS { $file }: { $list }
warning-nas-layer-kept = ALKIS NAS { $file } nie je k dispozícii ({ $detail }); ponecháva sa uložená vrstva
warning-nas-layer-skipped = ALKIS NAS { $file } nie je k dispozícii ({ $detail }); vrstva preskočená

## The objects of a landscape model (ATKIS Basis-DLM)

progress-dlm-none-stored = nie sú uložené objekty ATKIS Basis-DLM; pre pramene, jaskyne, veže, pamätníky a fontány spusti `freemapper fetch` online
progress-dlm-removing = odstraňujú sa uložené vrstvy ATKIS Basis-DLM: oblasť mapy už nie je v spolkovej krajine, ktorá ich poskytuje
warning-dlm-folder-outside = vrstvy ATKIS Basis-DLM preskočené ({ $folder } vedie mimo priečinka projektu)
progress-dlm-download = sťahujú sa objekty ATKIS Basis-DLM
progress-dlm-features = { $count } objektov ATKIS Basis-DLM { $file }
progress-dlm-skipped = preskočených { $count } objektov ATKIS Basis-DLM { $file }: { $list }
warning-dlm-layer-kept = ATKIS Basis-DLM { $file } nie je k dispozícii ({ $detail }); ponecháva sa uložená vrstva
warning-dlm-layer-skipped = ATKIS Basis-DLM { $file } nie je k dispozícii ({ $detail }); vrstva preskočená

## Tree cadastres

progress-trees-none-stored = nie je uložený mestský kataster stromov; pre jednotlivé stromy spusti `freemapper fetch` online
progress-trees-removing = odstraňujú sa uložené katastre stromov: oblasť mapy už nie je v meste, ktoré ho má
warning-trees-folder-outside = mestské katastre stromov preskočené ({ $folder } vedie mimo priečinka projektu)
progress-trees-download = sťahujú sa mestské katastre stromov
progress-trees-count = { $count } stromov { $id }
progress-trees-skipped = preskočených { $count } stromov { $id }: { $list }
warning-trees-kept = kataster stromov { $id } nie je k dispozícii ({ $detail }); ponecháva sa uložený
warning-trees-skipped = kataster stromov { $id } nie je k dispozícii ({ $detail }); stromy preskočené

## Deriving the templates

progress-writing = zapisuje sa { $path }
progress-contours-steep = vrstevnice po { $interval } m: terén je taký strmý, že by vrstevnice po { $default } m splývali; interval vrstevníc { $default } m v projekte ich zachová (`--contour-interval { $default }`)
progress-no-ndsm-recorded = nie je zaznamenaný nDSM; pre podklad nDSM spusti `freemapper fetch`
warning-ndsm-tile-invalid = neplatná dlaždica nDSM { $tile } vo freemapper.toml; preskočená
warning-ndsm-not-cached = nDSM { $tile } nie je vo vyrovnávacej pamäti; spusti `freemapper fetch`
warning-ndsm-unreadable = nDSM { $tile } sa nedá prečítať ({ $error }); zmaž { $path } a spusti `freemapper fetch`
warning-surface-unusable = model povrchu je nepoužiteľný ({ $error }); spusti `freemapper fetch`

## Downloads and the cache

progress-downloading = sťahuje sa { $url }
progress-retry-wait = služba je zaneprázdnená; ďalší pokus o { $seconds } s
progress-downloaded = stiahnuté { $megabytes } MB
progress-downloaded-of = stiahnuté { $megabytes } MB z { $total } MB
warning-tile-cached-older = používa sa dlaždica { $tile } produktu { $product } z vyrovnávacej pamäte z { $published } (novšia { $newer } sa nestiahla)
progress-point-cloud-not-published = pre dlaždicu { $tile } nie je zverejnené laserové mračno bodov
progress-point-cloud-cached = mračno bodov { $tile } vo vyrovnávacej pamäti
progress-photo-tiles = model leteckých snímok: dlaždica { $done } z { $total }
warning-point-cloud-no-cached = vo vyrovnávacej pamäti nie je mračno bodov pre dlaždicu { $tile }; tam bez kandidátov vegetácie
warning-point-cloud-unavailable-skipped = mračno bodov { $tile } nie je k dispozícii ({ $reason }); tam bez kandidátov vegetácie
warning-point-clouds-unavailable = laserové mračná bodov nie sú k dispozícii ({ $reason }); kandidáti vegetácie použijú dlaždice z vyrovnávacej pamäte, ak nejaké sú
progress-photo-model = sťahuje sa model IGN pre letecké snímky ({ $megabytes } MB, jednorazovo)
warning-photo-model-unavailable = model pre letecké snímky nie je k dispozícii ({ $reason }); mapa nemá vegetáciu z ortofota
warning-photo-no-orthophoto = pre tento výrez mapy nie je ortofoto; mapa nemá vegetáciu z ortofota
warning-photo-no-model = model pre letecké snímky nie je vo vyrovnávacej pamäti (chýba { $path }); mapa nemá vegetáciu z ortofota. Spustite `freemapper fetch` online
warning-photo-no-residential = uložené údaje OSM neobsahujú obytné plochy, preto mapa nemá vegetáciu z ortofota; spustite znova `freemapper fetch`
warning-photo-kept-map = existujúca mapa neuvádza templates/candidates-photo.omap: otvorte ho v OpenOrienteering Mapper (Templates > Open template…) alebo nechajte mapu zapísať znova pomocou force (stará zostane ako .omap.bak)
warning-photo-no-residential-area = v tomto výreze mapy nemá OpenStreetMap žiadne obytné plochy, preto môžu byť súkromné záhrady vyfarbené; skontrolujte, či plochy z ortofota neležia na súkromných pozemkoch
progress-no-point-clouds = pre vegetáciu tu zatiaľ nie sú laserové mračná bodov: spolková krajina nezverejňuje žiadne, ktoré freemapper vie čítať, alebo nie v súradnicovom systéme mapy
warning-point-clouds-not-fetched = vegetácia je zvolená, ale nie sú načítané žiadne mračná bodov; načítaš ich cez `freemapper fetch`
warning-point-cloud-unreadable = mračno bodov { $tile } sa nedá prečítať ({ $error }); zmaž { $path } a spusti `freemapper fetch`
warning-osm-extract-nearest = do 100 m od oblasti nie je žiadny výrez OSM. Načíta sa najbližší výrez, { $extract }
warning-osm-disk-full-cached = disk je plný, preto freemapper používa výrez OSM z vyrovnávacej pamäte z { $date }. Uvoľni miesto a spusti `freemapper fetch` znova, aby si dostal novší
warning-osm-geofabrik-unavailable = Geofabrik nie je k dispozícii ({ $error }); používa sa výrez OSM z vyrovnávacej pamäte z { $date }
warning-osm-extract-damaged = výrez OSM { $file } vo vyrovnávacej pamäti je poškodený ({ $error }); freemapper ho odstránil
progress-osm-extract-cached = výrez OSM { $region } z { $date } vo vyrovnávacej pamäti
progress-osm-extract-download = sťahuje sa { $url } (približne { $megabytes } MB)

## Schleswig-Holstein

## Tile lists and dates of the height models

warning-model-tile-cells-empty = dlaždica { $tile } modelu { $model }: { $count } buniek oblasti mapy nemá výšku
warning-centre-tile-missing = dlaždica { $tile } modelu { $model } v strede oblasti mapy chýba, preto nie je dátum
warning-centre-tile-unlisted = zoznam dlaždíc neuvádza dlaždicu { $tile } modelu { $model } v strede oblasti mapy, preto nie je dátum

## Rhineland-Palatinate

## Hesse

## Lower Saxony

warning-lgln-no-date-unlisted = { $model }: bez dátumu, STAC neuvádza v strede oblasti mapy žiadnu dlaždicu

## Mecklenburg-Vorpommern

## North Rhine-Westphalia

## After `init`

note-scale-outside-norm = note: 1:5000 nie je v norme pre šprint; freemapper-print na to upozorní a symboly zostanú na 100 %
note-scale-unusual = poznámka: 1:{ $scale } nie je pre tento druh mapy obvyklá mierka (obvyklé sú { $usual }); súbory v tejto mierke môžu byť mimo normy IOF

## The detail of an error with many forms: a place, a layer

error-place-not-an-osm-id = { $id } nie je id OSM ako way/992423119
error-place-invalid-answer = neplatná odpoveď vyhľadávania miesta: { $detail }
error-place-not-found = { $id } sa nenašlo. Nominatim vedie iba označené objekty OSM, takže neoznačená vonkajšia cesta multipolygónu tam nie je. Použi namiesto toho reláciu multipolygónu (--osm relation/<id>) alebo ulož obrys ako GeoJSON a použi --geojson
error-place-is-a-point = { $id } je bod, nie plocha; vyber jeho areál (cestu alebo reláciu)
error-place-no-such-part = { $id } má { $count ->
        [one] 1 časť
        [few] { $count } časti
       *[other] { $count } častí
    }; časť { $part } neexistuje
error-place-several-parts = { $id } je oblasť z { $count } oddelených častí ({ $sizes }). Oblasť mapy je jeden mnohouholník: vyber časť cez --part <n> (1 je najväčšia) alebo ulož obrys, ktorý chceš, ako GeoJSON a použi --geojson
error-layer-not-a-world-file = { $path }: nie je world file
error-layer-file = { $path }: { $detail }
error-layer-detail = { $detail }
error-layer-no-preview = pre { $layer } nie je náhľad; vrstvy s náhľadmi: { $names }
error-layer-no-ndsm-published = pre dlaždice tejto oblasti mapy nie je zverejnený nDSM, preto neexistuje podklad ndsm
error-layer-not-made = { $layer } ešte nevznikol; spusti { $step ->
        [fetch] freemapper fetch alebo run (MCP: start_pipeline); iba Berlín
        [export] freemapper export alebo run (MCP: start_pipeline)
       *[derive] freemapper derive alebo run (MCP: start_pipeline)
    }
warning-ocad-no-background = { $error }; mapa OCAD z neho nedostane podklad
warning-map-preview-failed = mapa je zapísaná, ale jej náhľad chýba: { $error }
warning-map-kept-outdated = oblasť mapy alebo nastavenia sa od zapísania mapy zmenili. Mapa zostala zachovaná, ale vrstvy kandidátov sú nové, takže niektoré objekty môžu chýbať v oboch. Nahraď mapu pomocou --force, aby v nej boli všetky (stará zostane ako .omap.bak)
warning-training-mtbo-building-gaps = MTBO – { $count } medzier medzi budovami pod minimom ISMTBOM.
warning-training-mtbo-short-ways = Skontroluj v Mapperi krátke čiarkované cesty na tréningovej mape MTBO. Počet úsekov kratších ako minimum podľa ISMTBOM je { $count }.
warning-training-mtbo-way-gaps = MTBO – { $length } mm prekrývania alebo príliš malých medzier v sieti ciest.
warning-training-no-tree-cover = tréningová mapa ponecháva otvorené plochy parkov celé: chýba pokrytie stromami (data/tree-cover.tif); spusti `freemapper derive` znova
warning-stored-raster-unreadable = { $path } sa nedá prečítať ({ $error }); mapa vznikne bez tohto súboru. Zmaž súbor a znova spusti `freemapper run`
warning-ocad-no-paper-frames = východiskový projekt OCAD zatiaľ nemá papierové rámy; sú v templates/paper-frame.omap, podklade pre OOM
warning-paper-frames-left-out = papierové rámy vynechané v templates/paper-frame.omap: { $count }; pre mapu OOM ležia príliš ďaleko od mapy; posuň ich na stránke územia bližšie k mapovému územiu

