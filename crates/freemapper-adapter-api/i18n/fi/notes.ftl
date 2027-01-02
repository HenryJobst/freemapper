# Progress lines and warnings of the engine (ADR 0092, stage 3). English is the reference.
# Ids: progress- for progress lines, warning- for warnings, word- for names inside other
# messages. A warning gets its prefix from note-warning.

note-warning = varoitus: { $text }

warning-other-zone = kartta-alue on UTM-vyöhykkeellä { $zone } (EPSG:{ $epsg }); freemapper hakee kaiken uudelleen tässä vyöhykkeessä
warning-other-crs = kartta-alue on toisessa koordinaatistossa (EPSG:{ $epsg }); freemapper hakee kaiken uudelleen siinä
warning-other-state = kartta-alue on nyt toisen osavaltion tiedoissa; freemapper hakee kaiken uudelleen
warning-no-orthophoto = tälle karttarajaukselle ei ole ortokuvaa; kartalla ei ole ortokuvapohjaa
warning-open-sources-buildings = rakennukset tulevat OpenStreetMapista: rakennusrekisterillä on julkaisurajoitus
warning-no-terrain = tällä alueella ei ole vielä maastomallia; kartalla ei ole rinnevarjostus-, kaltevuus-, reliefi- tai nDSM-pohjaa, ei korkeuskäyriä eikä maastoehdokkaita (törmät, kumpareet, painanteet, kallioseinämät), ja portaiden suunta otetaan pitkältä sivulta
warning-terrain-area-uncovered = { $model } ei sisällä korkeuksia { $percent } %:lle karttaalueesta (meri, ulkomaat tai aukko aineistossa); siellä ei ole korkeuskäyriä, rinnevarjostusta eikä kaltevuutta
warning-beyond-coverage = osa kartta-alueesta on tuettujen osavaltioiden ulkopuolella. Se on ulkomailla tai merellä. Osavaltioilla ei ole siellä tietoja, joten ortokuva voi olla valkoinen eikä ALKIS anna rakennuksia tai maankäyttöä
# A warning whose text is an error.
warning-error = { $error }

## The project file

warning-scale-not-allowed = freemapper.toml: mittakaava 1:{ $scale } ei kuulu karttatyypin { $kind ->
        [schoolyard] koulunpiha
        [forest] metsä
       *[sprint] sprintti
    } mittakaavoihin ({ $allowed }); freemapper-print hylkää kartan
# `$german` is the name of a set's state in the German text; the English text reads it only
# so that both catalogs name the same variables.
warning-layer-entry-ignored = freemapper.toml: { $what ->
        [tree] puutason
        [NAS] NAS-tason
        [set] lisätason
       *[other] { $german }-tason
    } merkintä { $key } ohitettu: { $reason ->
        [name] ei ole pelkkä tiedostonimi
       *[unknown] ei freemapperin tuntemaa tasoa
    }

## Disk space

warning-disk-space-unreadable = kohteen { $path } vapaata levytilaa ei voi lukea ({ $error }), joten freemapper ei tarkista sitä

## Tiles

warning-tile-changed = { $product }-ruutu { $tile } muuttui lähteessä ({ $old } → { $new })
progress-ndsm-from-bdom = ruudun { $tile } nDSM pintamallista (bDOM)

## Height models and orthophotos

word-model = { $kind ->
        [terrain] maastomalli
        [surface] pintamalli
       *[orthophoto] ortokuva
    } ({ $name })
progress-model-download = ladataan: { $model }
progress-model-read = luetaan: { $model }
warning-model-unavailable = { $model } ei saatavilla ({ $error }); ei nDSM-pohjaa
warning-model-unavailable-kept = { $model } ei saatavilla ({ $error }); säilytettiin päivänä { $fetched } haettu pintamalli
warning-model-tile-unavailable = { $model }, ruutu { $tile } ei saatavilla ({ $error }); ei nDSM-pohjaa siellä
warning-model-tiles-missing = { $model }: { $count ->
        [one] ruutu { $names } puuttuu
       *[other] ruudut { $names } puuttuvat
    }, alue: { $state ->
        [the-map-area] kartta-alue
        [hamburg] Hampuri
        [hesse] Hessen
        [north-rhine-westphalia] Nordrhein-Westfalen
        [schleswig-holstein] Schleswig-Holstein
        [mecklenburg-vorpommern] Mecklenburg-Vorpommern
        [lower-saxony] Ala-Saksi
        [bavaria] Baijeri
       *[other] { $state }
    }; pohjat jäävät siellä tyhjiksi
warning-no-surface-stored = pintamallia ei ole tallennettu; aja `freemapper fetch` verkossa nDSM-pohjaa varten
warning-orthophoto-gaps = ortokuvassa ei ole kuvaa { $percent } %:lle kartta-alueesta; se on siellä valkoinen
progress-surface-kept = freemapper säilyttää päivänä { $fetched } haetun pintamallin nDSM-pohjaa varten
progress-surface-tiles-kept = freemapper säilyttää välimuistissa olevan pintamallin { $count ->
        [one] ruudulle
       *[other] ruuduille
    } { $names } nDSM-pohjaa varten
progress-orthophoto-unchanged = ortokuva ennallaan
progress-orthophoto-unchanged-dated = ortokuva ennallaan ({ $label } { $date })
progress-orthophoto-download = ladataan ortokuva: { $provider } { $service }
progress-k-five-unchanged = K5-pohja ennallaan
progress-k-five-download = ladataan K5-kartta (1:5000) Geoportal Berlinin WMS-palvelusta
warning-k-five-unavailable = K5-karttapohja ei ole saatavilla ({ $detail }); ohitettu

## The state border

progress-beyond-border = kartta-alue ulottuu osavaltion rajan yli; sen takana pohjat ovat tyhjiä siellä, missä { $provider }-ortokuva ja korkeusmallit loppuvat. ALKIS ja OSM tulevat molemmista osavaltioista
progress-beyond-border-no-data = kartta-alue ulottuu osavaltion rajan yli; kohteelle { $tiles } ei ole { $provider }-tietoja, joten pohjat jäävät siellä tyhjiksi

## OSM

warning-osm-extract-missing-kept = OSM-otetta ei ole välimuistissa; säilytetään tallennetut OSM-ehdokkaat päivältä { $date }
progress-osm-extract-read = luetaan OSM-ote { $region } päivältä { $date }
progress-osm-candidates = { $count } OSM-ehdokaskohdetta

progress-osm-buildings = Rakennuksia OpenStreetMapista: { $count }
## Permit notes

progress-permits-fetch = haetaan lähteen { $source } tiedot lupahuomautuksia varten
progress-permits-osm = luetaan OSM-ote { $region } päivältä { $date } lupahuomautuksia varten
progress-permits-stored = luetaan lupahuomautusten tallennetut tiedot
warning-permits-source-unreachable = lähdettä { $source } ei voitu lukea, joten lupahuomautukset jättävät sen pois: { $error }
warning-permits-osm-no-extract = tälle kartta-alueelle ei ole OSM-otetta välimuistissa, joten lupahuomautukset jättävät OSM:n pois; `freemapper fetch` lataa sen

## ALKIS

warning-alkis-coverage-unknown = { $cadastre }-rakennusten kattavuus tuntematon; aja `freemapper fetch` verkossa tallentaaksesi sen
progress-alkis-buildings-download = ladataan { $cadastre }-rakennuksia
progress-alkis-buildings = { $count } { $cadastre }-rakennusta
warning-alkis-no-buildings = kartta-alueelta ei löytynyt { $cadastre }-rakennuksia
warning-buildings-service-down-osm = { $cadastre }-rakennuksia ei voitu lukea ({ $error }); rakennukset tulevat sen sijaan OpenStreetMapista
warning-buildings-service-down-kept = { $cadastre }-rakennuksia ei voitu lukea ({ $error }); { $fetched } haetut rakennukset säilytettiin
progress-alkis-skipped = ohitettiin { $count } { $cadastre }-kohdetta: { $list }
warning-alkis-buildings-changed = { $cadastre }-rakennukset muuttuivat lähteessä ({ $changes })
progress-alkis-no-land-use-stored = { $cadastre }-maankäyttöä ei ole tallennettu; aja `freemapper fetch` verkossa kiellettyjen alueiden ehdokkaita varten
progress-alkis-land-use-download = ladataan { $cadastre }-maankäyttöä
progress-alkis-land-use-parts = { $count } { $cadastre }-maankäytön osaa
warning-alkis-land-use-kept = { $cadastre }-maankäyttö ei ole saatavilla ({ $error }); säilytetään tallennettu maankäyttö
warning-alkis-land-use-removed = { $cadastre }-maankäyttö ei ole saatavilla ({ $error }); tallennettu maankäyttö ei enää kata kartta-aluetta, joten freemapper poisti sen
warning-alkis-land-use-none = { $cadastre }-maankäyttö ei ole saatavilla ({ $error }); ei kiellettyjen alueiden ehdokkaita

## The Berlin layers

progress-berlin-none-stored = Berliinin ALKIS-rakenteita ei ole tallennettu; aja `freemapper fetch` verkossa portaita, muureja, puita ja katoksia varten
progress-berlin-removing = poistetaan tallennetut Berliinin tasot: kartta-alue ei ole enää lähellä Berliiniä
progress-berlin-download = ladataan Berliinin ALKIS-rakenteita, puurekisteriä, katukartoitusta ja pistetasoja
progress-berlin-features = { $count } Berliinin { $file }-kohdetta
warning-berlin-layer-kept = Berliinin { $file } ei saatavilla ({ $detail }); säilytetään tallennettu taso
warning-berlin-layer-skipped = Berliinin { $file } ei saatavilla ({ $detail }); taso ohitettu
error-extra-layer-unknown = ei ole kansion { $folder } taso
warning-berlin-buildings-missing = tälle alueelle Berliinissä ei ole tallennettu ALKIS-rakennuksia; aja `freemapper fetch` hakeaksesi ne Geoportal Berlinistä

## The full ALKIS layers (NAS)

progress-nas-none-stored = täysiä ALKIS-rakenteita ei ole tallennettu; aja `freemapper fetch` verkossa muureja, aitoja, pensasaitoja ja siltoja varten
progress-nas-removing = poistetaan tallennetut täydet ALKIS-tasot: kartta-alue ei ole enää osavaltiossa, jossa on NAS-palvelu
warning-nas-folder-outside = täydet ALKIS-tasot ohitettu (kansio { $folder } johtaa projektikansion ulkopuolelle)
progress-nas-download = ladataan täydet ALKIS-rakenteet (NAS)
progress-nas-features = { $count } ALKIS NAS -kohdetta ({ $file })
progress-nas-skipped = ohitettiin { $count } ALKIS NAS -kohdetta ({ $file }): { $list }
warning-nas-layer-kept = ALKIS NAS { $file } ei saatavilla ({ $detail }); säilytetään tallennettu taso
warning-nas-layer-skipped = ALKIS NAS { $file } ei saatavilla ({ $detail }); taso ohitettu

## The objects of a landscape model (ATKIS Basis-DLM)

progress-dlm-none-stored = ATKIS Basis-DLM:n kohteita ei ole tallennettu; aja `freemapper fetch` verkossa lähteitä, luolia, torneja, muistomerkkejä ja suihkulähteitä varten
progress-dlm-removing = poistetaan tallennetut ATKIS Basis-DLM -tasot: kartta-alue ei ole enää osavaltiossa, joka tarjoaa ne
warning-dlm-folder-outside = ATKIS Basis-DLM -tasot ohitettu (kansio { $folder } johtaa projektikansion ulkopuolelle)
progress-dlm-download = ladataan ATKIS Basis-DLM:n kohteita
progress-dlm-features = { $count } ATKIS Basis-DLM -kohdetta ({ $file })
progress-dlm-skipped = ohitettiin { $count } ATKIS Basis-DLM -kohdetta ({ $file }): { $list }
warning-dlm-layer-kept = ATKIS Basis-DLM { $file } ei saatavilla ({ $detail }); säilytetään tallennettu taso
warning-dlm-layer-skipped = ATKIS Basis-DLM { $file } ei saatavilla ({ $detail }); taso ohitettu

## Tree cadastres

progress-trees-none-stored = kaupungin puurekisteriä ei ole tallennettu; aja `freemapper fetch` verkossa yksittäisiä puita varten
progress-trees-removing = poistetaan tallennetut puurekisterit: kartta-alue ei ole enää kaupungissa, jolla sellainen on
warning-trees-folder-outside = kaupunkien puurekisterit ohitettu (kansio { $folder } johtaa projektikansion ulkopuolelle)
progress-trees-download = ladataan kaupunkien puurekistereitä
progress-trees-count = { $count } puuta ({ $id })
progress-trees-skipped = ohitettiin { $count } puuta ({ $id }): { $list }
warning-trees-kept = puurekisteri { $id } ei saatavilla ({ $detail }); säilytetään tallennettu
warning-trees-skipped = puurekisteri { $id } ei saatavilla ({ $detail }); puut ohitettu

## Deriving the templates

progress-writing = kirjoitetaan { $path }
progress-contours-steep = korkeuskäyrät { $interval } m välein: maasto on niin jyrkkää, että { $default } m välein vedetyt käyrät sulautuisivat yhteen; projektin korkeuskäyrien väli { $default } m pitää ne erillään (`--contour-interval { $default }`)
progress-no-ndsm-recorded = nDSM:ää ei ole kirjattu; aja `freemapper fetch` nDSM-pohjaa varten
warning-ndsm-tile-invalid = virheellinen nDSM-ruutu { $tile } tiedostossa freemapper.toml; ohitettu
warning-ndsm-not-cached = nDSM { $tile } ei ole välimuistissa; aja `freemapper fetch`
warning-ndsm-unreadable = nDSM { $tile } ei ole luettavissa ({ $error }); poista { $path } ja aja `freemapper fetch`
warning-surface-unusable = pintamalli ei ole käyttökelpoinen ({ $error }); aja `freemapper fetch`

## Downloads and the cache

progress-downloading = ladataan { $url }
progress-retry-wait = palvelu on kuormitettu; yritetään uudelleen { $seconds } s kuluttua
progress-downloaded = ladattu { $megabytes } MB
progress-downloaded-of = ladattu { $megabytes } MB / { $total } MB
warning-tile-cached-older = käytetään välimuistissa olevaa { $product }-ruutua { $tile } päivältä { $published } (uudempaa { $newer } ei ladattu)
progress-point-cloud-not-published = ruudulle { $tile } ei ole julkaistu laserpistepilveä
progress-point-cloud-cached = pistepilvi { $tile } välimuistissa
progress-photo-tiles = ilmakuvamalli: ruutu { $done } / { $total }
warning-point-cloud-no-cached = ruudulle { $tile } ei ole pistepilveä välimuistissa; ei kasvillisuusehdokkaita siellä
warning-point-cloud-unavailable-skipped = pistepilvi { $tile } ei saatavilla ({ $reason }); ei kasvillisuusehdokkaita siellä
warning-point-clouds-unavailable = laserpistepilvet eivät ole saatavilla ({ $reason }); kasvillisuusehdokkaat käyttävät välimuistissa olevia ruutuja, jos niitä on
progress-photo-model = ladataan IGN:n ilmakuvamalli ({ $megabytes } Mt, kerran)
warning-photo-model-unavailable = ilmakuvamalli ei ole saatavilla ({ $reason }); kartassa ei ole ortokuvasta saatua kasvillisuutta
warning-photo-no-orthophoto = tälle karttarajaukselle ei ole ortokuvaa; kartalla ei ole ortokuvasta saatua kasvillisuutta
warning-photo-no-model = ilmakuvamalli ei ole välimuistissa ({ $path } puuttuu); kartalla ei ole ortokuvasta saatua kasvillisuutta. Aja `freemapper fetch` verkossa
warning-photo-no-residential = tallennetuista OSM-tiedoista puuttuvat asuinalueet, joten kartassa ei ole ortokuvasta saatua kasvillisuutta; suorita `freemapper fetch` uudelleen
warning-photo-kept-map = nykyisessä kartassa ei ole tiedostoa templates/candidates-photo.omap: avaa se OpenOrienteering Mapperissa (Templates > Open template…) tai kirjoita kartta uudelleen force-valinnalla (vanha säilyy nimellä .omap.bak)
warning-photo-no-residential-area = OpenStreetMapissa ei ole tällä karttarajauksella asuinaluetta, joten yksityispihat voivat olla väritettyinä; tarkista, ovatko ortokuvasta saadut alueet yksityismaalla
progress-no-point-clouds = kasvillisuudelle ei ole täällä vielä laserpistepilviä: osavaltio ei julkaise sellaisia, jotka freemapper osaa lukea, tai ne eivät ole kartan koordinaattijärjestelmässä
warning-point-clouds-not-fetched = kasvillisuus on valittu, mutta pistepilviä ei ole ladattu; aja `freemapper fetch` ladataksesi ne
warning-point-cloud-unreadable = pistepilvi { $tile } ei ole luettavissa ({ $error }); poista { $path } ja aja `freemapper fetch`
warning-osm-extract-nearest = alueesta 100 m:n säteellä ei ole OSM-otetta. Luetaan lähin ote, { $extract }
warning-osm-disk-full-cached = levy on täynnä, joten freemapper käyttää välimuistissa olevaa OSM-otetta päivältä { $date }. Vapauta tilaa ja aja `freemapper fetch` uudelleen saadaksesi uudemman
warning-osm-geofabrik-unavailable = Geofabrik ei saatavilla ({ $error }); käytetään välimuistissa olevaa OSM-otetta päivältä { $date }
warning-osm-extract-damaged = välimuistin OSM-ote { $file } on vioittunut ({ $error }); freemapper poisti sen
progress-osm-extract-cached = OSM-ote { $region } päivältä { $date } välimuistissa
progress-osm-extract-download = ladataan { $url } (noin { $megabytes } MB)

## Schleswig-Holstein

## Tile lists and dates of the height models

warning-model-tile-cells-empty = { $model }, ruutu { $tile }: { $count } kartta-alueen solulla ei ole korkeutta
warning-centre-tile-missing = { $model }-ruutu { $tile } kartta-alueen keskipisteessä puuttuu, joten päivämäärää ei ole
warning-centre-tile-unlisted = ruutuluettelo ei nimeä { $model }-ruutua { $tile } kartta-alueen keskipisteessä, joten päivämäärää ei ole

## Rhineland-Palatinate

## Hesse

## Lower Saxony

warning-lgln-no-date-unlisted = { $model }: ei päivämäärää, STAC ei luettele ruutua kartta-alueen keskipisteessä

## Mecklenburg-Vorpommern

## North Rhine-Westphalia

## After `init`

note-scale-outside-norm = huomautus: 1:5000 ei kuulu sprinttinormiin; freemapper-print varoittaa siitä ja symbolit pysyvät 100 %:ssa
note-scale-unusual = huomautus: 1:{ $scale } ei ole tämän karttatyypin tavallinen mittakaava (tavalliset ovat { $usual }); tämän mittakaavan tiedostot voivat jäädä IOF-normin ulkopuolelle

## The detail of an error with many forms: a place, a layer

error-place-not-an-osm-id = { $id } ei ole OSM-tunnus, kuten way/992423119
error-place-invalid-answer = virheellinen vastaus paikkahausta: { $detail }
error-place-not-found = { $id } ei löydy. Nominatim luettelee vain tunnisteilla varustetut OSM-kohteet, joten monikulmion tunnisteeton ulkoreuna ei ole siellä. Käytä sen sijaan monikulmiorelaatiota (--osm relation/<id>) tai tallenna ääriviiva GeoJSON-tiedostoksi ja käytä valitsinta --geojson
error-place-is-a-point = { $id } on piste, ei alue; valitse sen alue (polku tai relaatio)
error-place-no-such-part = { $id }: { $count ->
        [one] 1 osa
       *[other] { $count } osaa
    }; osaa { $part } ei ole
error-place-several-parts = { $id } on { $count } erillisen osan alue ({ $sizes }). Kartta-alue on yksi monikulmio: valitse osa valitsimella --part <n> (1 on suurin) tai tallenna haluamasi ääriviiva GeoJSON-tiedostoksi ja käytä valitsinta --geojson
error-layer-not-a-world-file = { $path }: ei ole world-tiedosto
error-layer-file = { $path }: { $detail }
error-layer-detail = { $detail }
error-layer-no-preview = tasolle { $layer } ei ole esikatselua; tasot, joilla on esikatselu: { $names }
error-layer-no-ndsm-published = tämän kartta-alueen ruuduille ei ole julkaistu nDSM:ää, joten ndsm-pohjaa ei ole
error-layer-not-made = { $layer } ei ole vielä tehty; aja { $step ->
        [fetch] freemapper fetch tai run (MCP: start_pipeline); vain Berliini
        [export] freemapper export tai run (MCP: start_pipeline)
       *[derive] freemapper derive tai run (MCP: start_pipeline)
    }
warning-ocad-no-background = { $error }; OCAD-kartta ei saa siitä taustaa
warning-map-preview-failed = kartta on kirjoitettu, mutta sen esikatselu puuttuu: { $error }
warning-map-kept-outdated = kartta-alue tai asetukset ovat muuttuneet kartan kirjoittamisen jälkeen. Kartta säilytettiin, mutta ehdokastasot ovat uusia, joten joitakin kohteita voi puuttua molemmista. Korvaa kartta valinnalla --force, niin saat ne kaikki (vanha säilyy nimellä .omap.bak)
warning-training-mtbo-building-gaps = MTBO – { $count } rakennusten väliä alle ISMTBOM-vähimmäismitan.
warning-training-mtbo-short-ways = Tarkista MTBO-harjoituskartan lyhyet katkoviivalla merkityt väylät Mapperissa. ISMTBOMin vähimmäispituuden alittavia osuuksia on { $count }.
warning-training-mtbo-way-gaps = MTBO – { $length } mm päällekkäisiä tai liian lähekkäisiä väyliä.
warning-training-no-tree-cover = harjoituskartta säilyttää puistojen avoimen maan kokonaisena: puuston peitto (data/tree-cover.tif) puuttuu; aja `freemapper derive` uudelleen
warning-stored-raster-unreadable = { $path } ei ole luettavissa ({ $error }); kartta tehdään ilman tätä tiedostoa. Poista tiedosto ja aja `freemapper run` uudelleen
warning-ocad-no-paper-frames = OCAD-lähtöprojektissa ei vielä ole paperikehyksiä; ne ovat tiedostossa templates/paper-frame.omap, joka on pohja OOM:lle
warning-paper-frames-left-out = tiedostosta templates/paper-frame.omap pois jätetyt paperikehykset: { $count }; ne ovat OOM-kartalle liian kaukana kartasta; siirrä ne aluesivulla lähemmäs kartta-aluetta

