# Fremdriftslinjer og advarsler fra motoren (ADR 0092, trinn 3). Engelsk er referansen.
# Ids: progress- for fremdriftslinjer, warning- for advarsler, word- for navn inni andre
# meldinger. En advarsel får prefikset sitt fra note-warning.

note-warning = advarsel: { $text }

warning-other-zone = kartområdet ligger i UTM-sone { $zone } (EPSG:{ $epsg }); freemapper henter alt på nytt i den sonen
warning-other-crs = kartområdet ligger i et annet rutenett (EPSG:{ $epsg }); freemapper henter alt på nytt i det
warning-other-state = kartområdet ligger nå i en annen delstats data; freemapper henter alt på nytt
warning-no-orthophoto = det finnes ikke ortofoto for dette kartutsnittet; kartet har ingen ortofotomal
warning-open-sources-buildings = bygningene kommer fra OpenStreetMap: bygningsregisteret har en begrensning på publisering
warning-no-terrain = denne regionen har ennå ingen terrengmodell; kartet har ingen skyggerelieff-, helnings-, relieff- eller nDSM-mal, ingen høydekurver og ingen terrengkandidater (skråninger, knauser, forsenkninger, bergvegger), og trapper får retningen fra den lange siden
warning-terrain-area-uncovered = { $model } har ingen høyder for { $percent } % av kartområdet (hav, utland eller hull i dataene); der finnes det ingen høydekurver, skyggerelieff eller helning
warning-beyond-coverage = en del av kartområdet ligger utenfor de støttede delstatene. Den ligger i utlandet eller på havet. Delstatene har ingen data der, så ortofotoet kan være hvitt og ALKIS gir ingen bygninger eller arealbruk
# A warning whose text is an error.
warning-error = { $error }

## The project file

warning-scale-not-allowed = freemapper.toml: målestokk 1:{ $scale } er ingen av målestokkene for { $kind ->
        [schoolyard] skolegårdskart
        [forest] skogskart
       *[sprint] sprintkart
    } ({ $allowed }); freemapper-print vil avvise kartet
# `$german` is the name of a set's state in the German text; the English text reads it only
# so that both catalogs name the same variables.
warning-layer-entry-ignored = freemapper.toml: ignorerte oppføringen { $key } i { $what ->
        [tree] trelagene
        [NAS] NAS-lagene
        [set] tilleggslagene
       *[other] { $german }-lagene
    }: { $reason ->
        [name] ikke et enkelt filnavn
       *[unknown] ikke et lag freemapper kjenner
    }

## Disk space

warning-disk-space-unreadable = kan ikke lese ledig diskplass for { $path } ({ $error }), så freemapper sjekker den ikke

## Tiles

warning-tile-changed = { $product }-flis { $tile } er endret hos leverandøren ({ $old } → { $new })
progress-ndsm-from-bdom = nDSM for flis { $tile } fra overflatemodellen (bDOM)

## Height models and orthophotos

word-model = { $kind ->
        [terrain] terrengmodell
        [surface] overflatemodell
       *[orthophoto] ortofoto
    } ({ $name })
progress-model-download = laster ned { $model }
progress-model-read = leser { $model }
warning-model-unavailable = { $model } ikke tilgjengelig ({ $error }); ingen nDSM-mal
warning-model-unavailable-kept = { $model } ikke tilgjengelig ({ $error }); beholdt overflatemodellen som ble hentet { $fetched }
warning-model-tile-unavailable = { $model } for flis { $tile } ikke tilgjengelig ({ $error }); ingen nDSM-mal der
warning-model-tiles-missing = { $model } har ingen { $count ->
        [one] flis
       *[other] fliser
    } { $names } innenfor { $state ->
        [the-map-area] kartområdet
        [hamburg] Hamburg
        [hesse] Hessen
        [north-rhine-westphalia] Nordrhein-Westfalen
        [schleswig-holstein] Schleswig-Holstein
        [mecklenburg-vorpommern] Mecklenburg-Vorpommern
        [lower-saxony] Niedersachsen
        [bavaria] Bayern
       *[other] { $state }
    }; malene forblir tomme der
warning-no-surface-stored = ingen overflatemodell lagret; kjør `freemapper fetch` tilkoblet for nDSM-malen
warning-orthophoto-gaps = ortofotoet har ikke bilde for { $percent } % av kartområdet; der er det hvitt
progress-surface-kept = freemapper beholder overflatemodellen som ble hentet { $fetched } for nDSM-malen
progress-surface-tiles-kept = freemapper beholder den bufrede overflatemodellen for { $count ->
        [one] flis
       *[other] fliser
    } { $names } for nDSM-malen
progress-orthophoto-unchanged = ortofoto uendret
progress-orthophoto-unchanged-dated = ortofoto uendret ({ $label } { $date })
progress-orthophoto-download = laster ned ortofotoet fra { $provider } { $service }
progress-k-five-unchanged = K5-mal uendret
progress-k-five-download = laster ned K5-kartet (1:5000) fra Geoportal Berlin WMS
warning-k-five-unavailable = K5-kartmalen er ikke tilgjengelig ({ $detail }); hoppet over

## The state border

progress-beyond-border = kartområdet rekker over delstatsgrensen; på den andre siden er malene tomme der ortofotoet og høydemodellene fra { $provider } slutter. ALKIS og OSM kommer fra begge delstatene
progress-beyond-border-no-data = kartområdet rekker over delstatsgrensen; ingen data fra { $provider } for { $tiles }, så malene forblir tomme der

## OSM

warning-osm-extract-missing-kept = ikke noe OSM-utdrag i hurtigbufferet; beholder de lagrede OSM-kandidatene fra { $date }
progress-osm-extract-read = leser OSM-utdraget { $region } fra { $date }
progress-osm-candidates = { $count } OSM-kandidatobjekter

progress-osm-buildings = Bygninger fra OpenStreetMap: { $count }
## Permit notes

progress-permits-fetch = henter { $source }-data til tillatelsesnotatene
progress-permits-osm = leser OSM-utdraget { $region } fra { $date } til tillatelsesnotatene
progress-permits-stored = leser de lagrede dataene til tillatelsesnotatene
warning-permits-source-unreachable = { $source } kunne ikke leses, så tillatelsesnotatene utelater den: { $error }
warning-permits-osm-no-extract = ikke noe OSM-utdrag i hurtigbufferet for dette kartområdet, så tillatelsesnotatene utelater OSM; `freemapper fetch` laster det ned

## ALKIS

warning-alkis-coverage-unknown = dekningen av { $cadastre }-bygninger er ukjent; kjør `freemapper fetch` tilkoblet for å registrere den
progress-alkis-buildings-download = laster ned { $cadastre }-bygninger
progress-alkis-buildings = { $count } { $cadastre }-bygninger
warning-alkis-no-buildings = ingen { $cadastre }-bygninger funnet i kartområdet
warning-buildings-service-down-osm = { $cadastre }-bygningene kunne ikke leses ({ $error }); bygningene kommer i stedet fra OpenStreetMap
warning-buildings-service-down-kept = { $cadastre }-bygningene kunne ikke leses ({ $error }); bygningene som ble hentet { $fetched }, er beholdt
progress-alkis-skipped = hoppet over { $count } { $cadastre }-objekter: { $list }
warning-alkis-buildings-changed = { $cadastre }-bygninger er endret hos leverandøren ({ $changes })
progress-alkis-no-land-use-stored = ingen { $cadastre }-arealbruk lagret; kjør `freemapper fetch` tilkoblet for forbudsområdekandidater
progress-alkis-land-use-download = laster ned { $cadastre }-arealbruk
progress-alkis-land-use-parts = { $count } { $cadastre }-arealbruksdeler
warning-alkis-land-use-kept = { $cadastre }-arealbruk ikke tilgjengelig ({ $error }); beholder den lagrede arealbruken
warning-alkis-land-use-removed = { $cadastre }-arealbruk ikke tilgjengelig ({ $error }); den lagrede arealbruken dekker ikke lenger kartområdet, så freemapper fjernet den
warning-alkis-land-use-none = { $cadastre }-arealbruk ikke tilgjengelig ({ $error }); ingen forbudsområdekandidater

## The Berlin layers

progress-berlin-none-stored = ingen ALKIS-strukturer fra Berlin lagret; kjør `freemapper fetch` tilkoblet for trapper, murer, trær og kroner
progress-berlin-removing = fjerner de lagrede Berlin-lagene: kartområdet ligger ikke lenger nær Berlin
progress-berlin-download = laster ned Berlins ALKIS-strukturer, trematrikkel, gatekartlegging og punktlag
progress-berlin-features = { $count } Berlin { $file }-objekter
warning-berlin-layer-kept = Berlin { $file } ikke tilgjengelig ({ $detail }); beholder det lagrede laget
warning-berlin-layer-skipped = Berlin { $file } ikke tilgjengelig ({ $detail }); laget hoppet over
error-extra-layer-unknown = ikke et lag i { $folder }
warning-berlin-buildings-missing = ingen ALKIS-bygninger lagret for dette området i Berlin; kjør `freemapper fetch` for å hente dem fra Geoportal Berlin

## The full ALKIS layers (NAS)

progress-nas-none-stored = ingen fulle ALKIS-strukturer lagret; kjør `freemapper fetch` tilkoblet for murer, gjerder, hekker og bruer
progress-nas-removing = fjerner de lagrede fulle ALKIS-lagene: kartområdet ligger ikke lenger i en delstat med NAS-tjeneste
warning-nas-folder-outside = fulle ALKIS-lag hoppet over ({ $folder } fører ut av prosjektmappen)
progress-nas-download = laster ned de fulle ALKIS-strukturene (NAS)
progress-nas-features = { $count } ALKIS NAS { $file }-objekter
progress-nas-skipped = hoppet over { $count } ALKIS NAS { $file }-objekter: { $list }
warning-nas-layer-kept = ALKIS NAS { $file } ikke tilgjengelig ({ $detail }); beholder det lagrede laget
warning-nas-layer-skipped = ALKIS NAS { $file } ikke tilgjengelig ({ $detail }); laget hoppet over

## The objects of a landscape model (ATKIS Basis-DLM)

progress-dlm-none-stored = ingen objekter fra ATKIS Basis-DLM lagret; kjør `freemapper fetch` tilkoblet for kilder, huler, tårn, minnesmerker og fontener
progress-dlm-removing = fjerner de lagrede lagene fra ATKIS Basis-DLM: kartområdet ligger ikke lenger i en delstat som tilbyr dem
warning-dlm-folder-outside = lag fra ATKIS Basis-DLM hoppet over ({ $folder } fører ut av prosjektmappen)
progress-dlm-download = laster ned objektene fra ATKIS Basis-DLM
progress-dlm-features = { $count } ATKIS Basis-DLM { $file }-objekter
progress-dlm-skipped = hoppet over { $count } ATKIS Basis-DLM { $file }-objekter: { $list }
warning-dlm-layer-kept = ATKIS Basis-DLM { $file } ikke tilgjengelig ({ $detail }); beholder det lagrede laget
warning-dlm-layer-skipped = ATKIS Basis-DLM { $file } ikke tilgjengelig ({ $detail }); laget hoppet over

## Tree cadastres

progress-trees-none-stored = ingen bytrematrikkel lagret; kjør `freemapper fetch` tilkoblet for enkelttrærne
progress-trees-removing = fjerner de lagrede trematrikklene: kartområdet ligger ikke lenger i en by som har en
warning-trees-folder-outside = bytrematrikler hoppet over ({ $folder } fører ut av prosjektmappen)
progress-trees-download = laster ned bytrematrikklene
progress-trees-count = { $count } { $id }-trær
progress-trees-skipped = hoppet over { $count } { $id }-trær: { $list }
warning-trees-kept = trematrikkelen { $id } ikke tilgjengelig ({ $detail }); beholder den lagrede
warning-trees-skipped = trematrikkelen { $id } ikke tilgjengelig ({ $detail }); trær hoppet over

## Deriving the templates

progress-writing = skriver { $path }
progress-contours-steep = høydekurver hver { $interval } m: terrenget er så bratt at høydekurver hver { $default } m ville flyte sammen; en ekvidistanse på { $default } m i prosjektet beholder dem (`--contour-interval { $default }`)
progress-no-ndsm-recorded = ingen nDSM registrert; kjør `freemapper fetch` for nDSM-malen
warning-ndsm-tile-invalid = ugyldig nDSM-flis { $tile } i freemapper.toml; hoppet over
warning-ndsm-not-cached = nDSM { $tile } ikke i hurtigbufferet; kjør `freemapper fetch`
warning-ndsm-unreadable = nDSM { $tile } kan ikke leses ({ $error }); slett { $path } og kjør `freemapper fetch`
warning-surface-unusable = overflatemodellen er ubrukelig ({ $error }); kjør `freemapper fetch`

## Downloads and the cache

progress-downloading = laster ned { $url }
progress-retry-wait = tjenesten er opptatt; prøver igjen om { $seconds } s
progress-downloaded = lastet ned { $megabytes } MB
progress-downloaded-of = lastet ned { $megabytes } MB av { $total } MB
warning-tile-cached-older = bruker den bufrede { $product }-flisen { $tile } fra { $published } (nyere { $newer } ikke lastet ned)
progress-point-cloud-not-published = ingen laserpunktsky publisert for flis { $tile }
progress-point-cloud-cached = bufret punktsky { $tile }
progress-photo-tiles = flyfotomodell: flis { $done } av { $total }
warning-point-cloud-no-cached = ingen bufret punktsky for flis { $tile }; ingen vegetasjonskandidater der
warning-point-cloud-unavailable-skipped = punktsky { $tile } ikke tilgjengelig ({ $reason }); ingen vegetasjonskandidater der
warning-point-clouds-unavailable = laserpunktskyene er ikke tilgjengelige ({ $reason }); vegetasjonskandidatene bruker de bufrede flisene, hvis det finnes noen
progress-photo-model = laster ned flyfotomodellen til IGN ({ $megabytes } MB, én gang)
warning-photo-model-unavailable = flyfotomodellen er ikke tilgjengelig ({ $reason }); kartet har ingen vegetasjon fra ortofotoet
warning-photo-no-orthophoto = det finnes ikke ortofoto for dette kartutsnittet; kartet har ingen vegetasjon fra ortofotoet
warning-photo-no-model = flyfotomodellen ligger ikke i hurtigbufferen ({ $path } mangler); kartet har ingen vegetasjon fra ortofotoet. Kjør `freemapper fetch` på nett
warning-photo-no-residential = de lagrede OSM-dataene mangler boligområdene, så kartet får ingen vegetasjon fra ortofotoet; kjør `freemapper fetch` på nytt
warning-photo-kept-map = det eksisterende kartet nevner ikke templates/candidates-photo.omap: åpne den i OpenOrienteering Mapper (Templates > Open template…), eller skriv kartet på nytt med force (det gamle blir liggende som .omap.bak)
warning-photo-no-residential-area = OpenStreetMap har ingen boligområder i dette kartutsnittet, så private hager kan være farget; kontroller om flatene fra ortofotoet ligger på privat grunn
progress-no-point-clouds = ingen laserpunktskyer for vegetasjonen her ennå: delstaten publiserer ingen freemapper kan lese, eller ikke i kartets koordinatsystem
warning-point-clouds-not-fetched = vegetasjonen er valgt, men ingen punktskyer er lastet; kjør `freemapper fetch` for å laste dem
warning-point-cloud-unreadable = punktsky { $tile } kan ikke leses ({ $error }); slett { $path } og kjør `freemapper fetch`
warning-osm-extract-nearest = ingen OSM-uttrekk innenfor 100 m fra området. Det nærmeste uttrekket leses, { $extract }
warning-osm-disk-full-cached = disken er full, så freemapper bruker det bufrede OSM-utdraget fra { $date }. Frigjør plass og kjør `freemapper fetch` på nytt for et nyere
warning-osm-geofabrik-unavailable = Geofabrik ikke tilgjengelig ({ $error }); bruker det bufrede OSM-utdraget fra { $date }
warning-osm-extract-damaged = OSM-utdraget { $file } i hurtigbufferen er skadet ({ $error }); freemapper har fjernet det
progress-osm-extract-cached = bufret OSM-utdrag { $region } fra { $date }
progress-osm-extract-download = laster ned { $url } (ca. { $megabytes } MB)

## Schleswig-Holstein

## Tile lists and dates of the height models

warning-model-tile-cells-empty = { $model }-flis { $tile }: { $count } celler i kartområdet har ingen høyde
warning-centre-tile-missing = { $model }-flisen { $tile } i sentrum av kartområdet mangler, så det er ingen dato
warning-centre-tile-unlisted = fliselisten navngir ingen { $model }-flis { $tile } i sentrum av kartområdet, så det er ingen dato

## Rhineland-Palatinate

## Hesse

## Lower Saxony

warning-lgln-no-date-unlisted = { $model }: ingen dato, STAC lister ingen flis i sentrum av kartområdet

## Mecklenburg-Vorpommern

## North Rhine-Westphalia

## After `init`

note-scale-outside-norm = merk: 1:5000 hører ikke til i sprintnormen; freemapper-print advarer om det, og symbolene blir stående på 100 %
note-scale-unusual = merk: 1:{ $scale } er ikke en vanlig målestokk for denne karttypen (de vanlige er { $usual }); filer i denne målestokken kan havne utenfor IOF-normen

## The detail of an error with many forms: a place, a layer

error-place-not-an-osm-id = { $id } er ikke en OSM-ID som way/992423119
error-place-invalid-answer = ugyldig svar fra stedssøket: { $detail }
error-place-not-found = { $id } ble ikke funnet. Nominatim lister bare OSM-objekter med tagger, så en yttergrense uten tagger i en multipolygon finnes ikke der. Bruk i stedet multipolygon-relasjonen (--osm relation/<id>), eller lagre omrisset som GeoJSON og bruk --geojson
error-place-is-a-point = { $id } er et punkt, ikke et område; velg arealet rundt (en way eller relation)
error-place-no-such-part = { $id } har { $count ->
        [one] 1 del
       *[other] { $count } deler
    }; det finnes ingen del { $part }
error-place-several-parts = { $id } er et område av { $count } atskilte deler ({ $sizes }). Et kartområde er ett polygon: velg en del med --part <n> (1 er den største), eller lagre omrisset du vil ha som GeoJSON og bruk --geojson
error-layer-not-a-world-file = { $path }: ikke en verdensfil
error-layer-file = { $path }: { $detail }
error-layer-detail = { $detail }
error-layer-no-preview = ingen forhåndsvisning for { $layer }; lag med forhåndsvisning: { $names }
error-layer-no-ndsm-published = ingen nDSM er publisert for flisene i dette kartområdet, så det finnes ingen ndsm-mal
error-layer-not-made = { $layer } er ikke laget ennå; kjør { $step ->
        [fetch] freemapper fetch eller run (MCP: start_pipeline); bare Berlin
        [export] freemapper export eller run (MCP: start_pipeline)
       *[derive] freemapper derive eller run (MCP: start_pipeline)
    }
warning-ocad-no-background = { $error }; OCAD-kartet får ingen bakgrunn fra den
warning-map-preview-failed = kartet er skrevet, men forhåndsvisningen mangler: { $error }
warning-map-kept-outdated = kartområdet eller innstillingene er endret etter at kartet ble skrevet. Kartet ble beholdt, men kandidatlagene er nye, så noen objekter kan mangle begge steder. Erstatt kartet med --force for å få med alle (det gamle blir liggende som .omap.bak)
warning-training-mtbo-building-gaps = MTBO – { $count } mellomrom mellom bygninger under ISMTBOM-kravet.
warning-training-mtbo-short-ways = Kontroller de korte stiplede stiene på MTBO-treningskartet i Mapper. Antall strekninger under ISMTBOMs minstelengde er { $count }.
warning-training-mtbo-way-gaps = MTBO – { $length } mm med overlapp eller for liten avstand i veinettet.
warning-training-no-tree-cover = treningskartet beholder åpent land i parker helt: trekronedekket (data/tree-cover.tif) mangler; kjør `freemapper derive` på nytt
warning-stored-raster-unreadable = { $path } kan ikke leses ({ $error }); kartet lages uten filen. Slett filen og kjør `freemapper run` på nytt
warning-ocad-no-paper-frames = OCAD-startpunktet har ennå ingen papirrammer; de ligger i templates/paper-frame.omap, en mal for OOM
warning-paper-frames-left-out = papirrammer utelatt fra templates/paper-frame.omap: { $count }; de ligger for langt fra kartet for et OOM-kart; flytt dem nærmere kartområdet på områdesiden

