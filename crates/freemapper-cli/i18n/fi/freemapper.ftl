# Program texts of freemapper, Finnish (ADR 0092). English is the reference: every other language
# has the same message ids and the same variables. Texts from other programs (operating system
# errors, parser messages) arrive in variables and stay as they are.

## The --lang switch

cli-lang-unknown = { $value } ei ole kieli, jolle freemapperilla on tekstit; saatavilla: { $available }

## init

cli-part-needs-osm = --part valitsee OSM-alueen osan ja vaatii valitsimen --osm; jos käytät valitsinta --place, hae ensin tunnus ja käytä sitten --osm <id> --part <n>
cli-reading-file = luetaan { $path }
cli-no-area-for-place = paikalle "{ $query }" ei löytynyt aluetta. Jos paikka koostuu useista erillisistä osista, valitse yksi valitsimilla --osm <id> --part <n> tai käytä valitsinta --geojson
cli-using-place = Käytetään paikkaa { $name } ({ $id })
cli-created-project = Projekti luotu: { $path }

## Cache

cli-no-cache-dir = tässä järjestelmässä ei ole välimuistikansiota; anna --cache-dir

## fetch, derive, run, export

cli-fetched-tiles = { $count ->
        [one] Haettu 1 ruutu
       *[other] Haettu { $count } ruutua
    }
cli-wrote = Kirjoitettu { $path }
cli-kept-map = Säilytetty { $path } (siinä voi olla työtäsi)
cli-map-lacks-templates = Kartta ei viittaa vielä kuvapohjiin. Lisää ne OOM:ssa (Templates > Open template…) tai korvaa kartta valitsimella --force, joka säilyttää vanhan tiedostona .omap.bak.
cli-map-lacks-buildings = Kartalla ei ole vielä ALKIS-rakennuksia. Lisää ne korvaamalla kartta valitsimella --force, joka säilyttää vanhan tiedostona .omap.bak.
cli-map-lacks-canopies = Kartalta puuttuvat ALKIS-katokset ja autokatokset (522), jotka ovat nyt karttakohteita. Lisää ne ajamalla komento valitsimella --force, joka säilyttää vanhan kartan tiedostona .omap.bak.
cli-map-light = Pohjakartta: { $joined } viivaa yhdistetty, { $left } piilotettua tai liian pientä jätetty ehdokastasoille (mitään ei siirretty)
cli-map-light-kept = Ehdokastasoissa on nyt myös { $left } kohdetta tai viivan osaa, jotka tämä versio ottaa pois pohjakartalta (merkitty freemapper:generalized). Säilytetyllä kartalla ne ovat yhä, joten ne näkyvät kahdesti. Siivoa kartta korvaamalla se valitsimella --force (vanha säilyy tiedostona .omap.bak).
cli-map-old-candidates = Kartta viittaa yhä tiedostoon templates/candidates.omap; tämä ajo täytti sen kaikilla ehdokkailla. Ehdokkaita on nyt myös kahdeksana tasona, yksi tiedosto kullekin (templates/candidates-*.omap). Kartta luettelee ne, kun korvaat sen valitsimella --force (vanha säilyy tiedostona .omap.bak), tai voit lisätä ne itse OOM:ssa (Templates > Open template…).
cli-paper-frame-kept-map = Paperikehykset kirjoitettiin pohjaksi templates/paper-frame.omap. Nykyistä karttaa ei muuteta, joten se ei viittaa pohjaan: avaa se OpenOrienteering Mapperissa (Templates > Open template…) tai korvaa kartta valitsimella --force (vanha säilyy tiedostona .omap.bak).

## PDF

cli-pdf-without-credits = PDF ilman lähdemainintoja: ODbL ja dl-de/by-2-0 edellyttävät, että mainitset lähteet, kun luovutat kartan eteenpäin; katso ATTRIBUTION.txt
cli-wrote-pdf = Kirjoitettu { $path } (kartta ilman ehdokkaita)
cli-wrote-pdf-candidates = Kirjoitettu { $path } (tarkistustuloste: kartta kaikkine ehdokkaineen, paikkatarkasti; tarkista ne maastossa)
cli-wrote-training = Kirjoitettu { $map } ja { $pdf } (harjoituskartta: { $joined } yhdistetty, { $shifted } siirretty, { $left } jätetty pois tai katkaistu)
cli-training-free-ends = Viivojen vapaaksi jätetyt päät: { $ways } kohdassa, jossa polku kohtasi toisen polun, { $others } muiden viivojen kohdalla
cli-training-apart-left = harjoituskartalla on yhä { $length } mm (paperilla), jossa kohteiden väli jää liian pieneksi; tarkista se OOM:ssa
cli-kept-training = Säilytetty harjoituskartta { $path }, jotta ajo ei korvaa tulostettua tai eteenpäin annettua karttaa; poista se tai anna --force uusiaksesi sen

## OCAD

cli-ocad-kept = Säilytetty { $path } (siinä voi olla työtäsi; --force korvaa sen ja säilyttää vanhan tiedostona .ocd.bak)
cli-ocad-old-candidates = OCAD-kartta viittaa yhä tiedostoon { $path } taustakarttana; tämä ajo täytti sen kaikilla ehdokkailla. Ehdokkaita on nyt myös kahdeksana tasona, yksi tiedosto kullekin (-candidates-*.ocd). OCAD-kartta luettelee ne, kun korvaat sen valitsimella --force (vanha säilyy tiedostona .ocd.bak), tai voit lisätä ne itse OCADissa taustakarttoina.
cli-ocad-wrote = { $count ->
        [one] Kirjoitettu { $path } (1 kohde)
       *[other] Kirjoitettu { $path } ({ $count } kohdetta)
    }
cli-ocad-left-out = OCAD-kartoilta jätettiin pois: { $skipped } kohdetta (ei OCAD-symbolia, ei aluetta tai OCADin piirtoalueen ±2 m ulkopuolella) ja { $dropped } rappeutunutta viivan osaa tai reikää.
cli-ocad-load-symbols = Valitse OCADissa Symbol > Load Colors and Symbols From… ja valitse virallinen symbolisarja{ $kind ->
        [forest] {" "}ISOM 2017-2
        [mtbo] {" "}ISMTBOM 2022
        [schoolyard] {" "}eli IOF:n koulukarttasarja 2019
       *[other] {" "}ISSprOM 2019
    }; se korvaa freemapperin paikkamerkkisymbolit numeron mukaan.

## select

cli-select-running = Alueen valinta kohteelle { $path }: paina sivulla "Valmis" tai Ctrl+C lopettaaksesi.
cli-select-no-browser = Selainta ei voitu avata ({ $error }); avaa yllä oleva osoite.

## find

cli-find-place = { $id }  { $name } ({ $category }={ $kind }): { $place }
cli-find-place-no-area = { $id }  { $name } ({ $category }={ $kind }; ei aluetta, ei voi olla kartta-alue): { $place }
cli-find-hint = Luo projekti komennolla: freemapper init <dir> --osm { $id }
cli-find-no-area = Millään näistä paikoista ei ole aluetta, joka voisi olla kartta-alue. Piirrä alue komennolla: freemapper select <dir>
cli-find-nothing = paikkaa "{ $query }" ei löytynyt; kokeile toista nimeä tai piirrä alue komennolla: freemapper select <dir>

## adapters (ADR 0082). A finding of a manifest arrives in `{ $finding }` with its file, line, key
## and code, in English.

cli-adapter-skipped = varoitus: kansion { $folder } sovitin jätetään pois: { $finding }
cli-adapter-note = varoitus: kansion { $folder } sovitin latautuu, mutta: { $finding }
cli-adapter-from-project = varoitus: projektikansion sovitin { $adapter } on käytössä; se voi kysellä näitä palvelimia: { $hosts }
cli-adapter-overlaps = varoitus: sovitin { $adapter } kattaa myös alueen { $others }; sen kohteet päätyvät siellä oleville kartoille
cli-adapter-dir-relative = varoitus: FREEMAPPER_ADAPTER_DIR ei ole absoluuttinen polku ({ $path }); se ohitetaan
cli-adapters-no-project = varoitus: { $path } ei ole kansio; projektin sovittimia ei luettu
cli-adapters-export-unknown = sovitinta { $adapter } ei kuvaa tämän ohjelman mikään manifesti, joten viemistä ei ole; `freemapper adapters list` näyttää tunnisteet
cli-adapters-export-taken = { $path } on olemassa eikä ole tyhjä; vie kansioon, jota ei vielä ole
cli-adapters-export-done = Sovittimen { $adapter } { $count } tiedostoa kirjoitettiin kansioon { $path }. Niissä on vain se, minkä manifesti kuvaa; ohjelman koodissa olevia osoitteita niissä ei ole.
cli-adapters-export-next = Muuta osoitteet tiedostossa manifest.toml, tarkista kansio komennolla `freemapper adapters check` ja siirrä se kansioon { $path }: seuraavasta käynnistyksestä alkaen se korvaa sisäänrakennetun sovittimen varoituksen kera. Kansion poistaminen palauttaa sisäänrakennetun sovittimen.
cli-adapters-overlaps = jakaa alueen kanssa: { $others }
cli-adapters-line = { $adapter }  { $name }  { $source }  versio { $revision }  tarkistettu { $checked }  palvelimet: { $hosts }
cli-adapters-source-built-in = sisäänrakennettu
cli-adapters-source-user = omasta kansiostasi
cli-adapters-source-project = projektista
cli-adapters-never-checked = ei koskaan
cli-adapters-user-dir = Sovittimesi luetaan kansiosta { $path }
cli-adapters-no-user-dir = Tässä järjestelmässä ei ole kansiota sovittimillesi; FREEMAPPER_ADAPTER_DIR nimeää sellaisen

## adapters allow-host (ADR 0110)

cli-allow-host-added = freemapper saa nyt kysellä myös palvelinta { $host } kohteelle { $name }. Merkintä on tiedostossa { $file }; `freemapper adapters disallow-host { $adapter } { $host }` peruu sen. Käynnissä oleva aluesivu tai tekoälyavustaja lukee merkinnän, kun se käynnistetään uudelleen
cli-allow-host-already = { $host } on jo sallittu kohteelle { $name }
cli-allow-host-declared = kohteen { $name } sovitin nimeää palvelimen { $host } itse; ei tarvitse sallia mitään
cli-allow-host-refused = palvelinta { $host } ei voi sallia: { $reason }
cli-allow-host-unknown-adapter = sisäänrakennettua sovitinta { $adapter } ei ole; sisäänrakennetut sovittimet ovat: { $adapters }
cli-allow-host-folder-adapter = { $adapter } on sovittimien kansiosi sovitin; lisää palvelin sen manifestin kohtaan `[net] hosts`
cli-allow-host-no-config = tässä järjestelmässä ei ole asetuskansiota sallittujen palvelimien tallentamiseen
cli-allow-host-write = tiedostoa { $file } ei voitu kirjoittaa: { $detail }
cli-allow-host-unreadable = tiedostoa { $file } ei voi lukea ({ $detail }); korjaa tai poista tiedosto ensin; mitään ei muutettu
cli-disallow-host-removed = freemapper ei enää kysele palvelinta { $host } kohteelle { $name }
cli-disallow-host-absent = palvelinta { $host } ei ollut sallittu kohteelle { $name }; ei mitään peruttavaa
cli-allowed-hosts-unreadable = varoitus: tiedostoa { $file } ei voitu lukea ({ $detail }); ylimääräisiä palvelimia ei sallita
cli-allowed-hosts-ignored = varoitus: { $file }: merkintä { $host } kohteelle { $adapter } ohitetaan: { $reason }
cli-allowed-hosts-no-adapter = freemapperilla ei ole tämännimistä sisäänrakennettua sovitinta
cli-allowed-host-redundant = varoitus: { $host } on nyt yksi palvelimista, jotka kohteen { $name } sovitin nimeää; merkintäsi tiedostossa { $file } poistettiin
cli-adapters-allowed = sinun sallimasi: { $hosts }

## adapters check. A finding arrives in `{ $finding }` as in the lines above. `{ $capability }` is
## a fixed word (`rasters`, `alkis-buildings`, `nas`, `osm`), the same in every language.

cli-check-adapter = sovitin { $adapter } ({ $name }), versio { $revision }, palvelimet: { $hosts }
cli-check-error = virhe: { $finding }
cli-check-warning = varoitus: { $finding }
cli-check-passed = { $folder } läpäisee tarkistuksen
cli-check-passed-warnings = { $folder } läpäisee tarkistuksen, { $count ->
        [one] yhdellä varoituksella
       *[other] { $count } varoituksella
    }
cli-check-failed = { $folder } ei läpäise tarkistusta
cli-check-no-folder = kansiota { $folder } ei ole
cli-check-live-ok = { $capability } ok: { $detail }
cli-check-live-failed = { $capability } EPÄONNISTUI: { $detail }
cli-check-live-not-asked = { $capability } ei kysytty: { $detail }
cli-check-live-box-outside = suorakulmio ei ole sovittimen { $adapter } rajojen sisällä; live-tarkistus kysyy palveluilta paikkaa, jonka sovitin kattaa
cli-check-live-cannot = live-tarkistusta ei voi ajaa: { $detail }
cli-check-detail-not-declared = sovitin ei ilmoita yhtään
cli-check-detail-stopped = aiempi osa epäonnistui
cli-check-detail-see-warnings = katso varoitukset
cli-check-detail-outside-dataset = suorakulmio on aineiston ulkopuolella
cli-check-detail-objects = { $count ->
        [one] yksi kohde
       *[other] { $count } kohdetta
    }
cli-check-detail-layers = { $layers } tasoa, { $count } kohdetta
cli-check-detail-trees = { $count ->
        [one] yksi puu
       *[other] { $count } puuta
    }
cli-check-detail-extract = { $label }, tiedot päivältä { $date }
cli-check-raster-orthophoto = ortokuva
cli-check-raster-terrain = maastomalli
cli-check-raster-surface = pintamalli
cli-check-raster-tiles = { $product }: { $count ->
        [one] yksi ruutu
       *[other] { $count } ruutua
    }

## Lists in sentences

# A list in a sentence: its last item after the others, which are joined by commas.
cli-list-and = { $first } ja { $last }

## Folder lock

cli-lock-held = toinen freemapper-ajo käyttää tätä kansiota (alkaen { $time }, käynnistäjä: { $who }). Odota sitä tai pysäytä se ensin.
cli-lock-who-cli = pääte
cli-lock-who-mcp = tekoälyagentti (MCP)
cli-lock-who-page = valintasivu
cli-lock-who-unknown = toinen ohjelma
cli-lock-failed = projektikansiota ei voitu lukita tätä ajoa varten: { $error }
cli-lock-stuck = tiellä on jokin muu kuin lukkotiedosto, eikä sitä voitu poistaa

## Run routes of the selection page

cli-run-bad-request = Ajoasetukset eivät kelpaa: { $error }
cli-gui-not-built = Tässä freemapper-versiossa ei ole työpöytäsovellusta. Käännä se komennolla `cargo build --release --features gui` tai käytä selainsivua varten komentoa `freemapper select`.
cli-run-no-project = Tässä kansiossa ei ole vielä tallennettua projektia. Tallenna ensin alue.
cli-run-already-running = Tälle projektille on jo käynnissä ajo ({ $job }). Odota sen päättymistä tai peruuta se ensin.
cli-run-disk-stops = Levytilaa ei ole tarpeeksi lataukselle: { $messages }
cli-run-busy-elsewhere = Toinen tämän ohjelman projekti ajaa parhaillaan putkea. Projektit jakavat latausvälimuistin, joten kerrallaan voi olla käynnissä vain yksi ajo. Yritä uudelleen, kun se on valmis.
cli-run-nothing-to-cancel = Mitään ajoa ei ole käynnissä, joten ei ole mitään peruttavaa.
cli-run-unknown-job = Tällä projektilla ei ole ajoa { $job }.
cli-status-too-fast = Tilakyselyjä tulee liian tiheästi. Kysy enintään viisi kertaa sekunnissa.
cli-open-folder-failed = Kansiota ei voitu avata ({ $error }).
cli-open-folder-no-opener = Tällä tietokoneella ei ole ohjelmaa kansioiden avaamiseen ({ $program }). Avaa kansio käsin.
cli-open-folder-missing = Projektikansiota ei ole vielä olemassa. Tallenna ensin alue.
cli-open-folder-refused = Kansion nimeä ei voi turvallisesti välittää tiedostonhallinnalle.
cli-gratic-busy = Kartta on jo matkalla Graticiin.
cli-gratic-no-map = Projektissa ei ole vielä karttaa.
cli-gratic-too-large = Kartta on yli 13 Mt. Gratic ei ota sitä vastaan.
cli-gratic-unreadable = Karttaa ei voitu lukea ({ $error }).
cli-gratic-refused = Gratic ei ottanut karttaa vastaan: { $message }
cli-gratic-no-answer = Gratic ei vastaa, joten kartta ei ehkä ole perillä. Tarkista internetyhteys ja yritä uudelleen.
cli-gratic-not-accepted = Karttaa ei hyväksytty Graticissa ajoissa. Mitään ei lähetetty.
cli-gratic-closing = Kartta on matkalla Graticiin. Sulje freemapper, kun se on perillä.
cli-gratic-only-base = Vain pohjakartta lähetettiin, ei ehdokastasoja.
cli-gratic-left-out = Jätettiin pois, koska tiedosto olisi liian suuri: { $layers }.
cli-gratic-broken = Ei lähetetty, koska tiedostoa ei voitu lukea tai kirjoittaa Graticille: { $layers }.
cli-gratic-why-refused = Gratic ei hyväksynyt tasot sisältävää tiedostoa: { $message }
cli-gratic-why-symbols = Kartassa on merkkejä, joita freemapper ei osaa kirjoittaa Graticille, esimerkiksi omia tai kaksi samalla numerolla.
cli-gratic-why-size = Kartta on liian suuri tasot sisältävään tiedostoon.
cli-save-running = Tälle projektille on käynnissä ajo. Tallenna uudelleen, kun se on valmis.
cli-select-port-busy = Porttia { $port } osoitteessa { $address } ei voi käyttää ({ $error }); ilman --port-valitsinta ohjelma valitsee vapaan portin
cli-save-unknown-kind = Tuntematon karttatyyppi "{ $kind }". Käytä arvoa schoolyard, sprint tai forest.
cli-save-scale-too-large = Mittakaava { $scale } on liian suuri.
cli-save-bad-content = Sisältöasetukset eivät kelpaa. Mitään ei tallennettu.
cli-save-bad-photo-vegetation = Ortokuvasta arvioidun kasvillisuuden asetusta ei voi lukea: { $value }
cli-save-bad-paper-frames = Paperikehykset eivät kelpaa. Mitään ei tallennettu.
cli-save-paper-frames-no-project = Tässä kansiossa ei ole vielä projektia. Tallenna ensin kartta-alue, sitten paperikehykset.
cli-map-image-none = Luo ensin kartta.
cli-map-image-gone = Tämä esikatselu ei ole enää saatavilla.
cli-map-image-unreadable = Esikatselukuvaa ei voitu lukea.
cli-map-image-running = Tälle projektille on käynnissä ajo. Esikatselun voi laskea, kun se on valmis.
cli-map-image-stale = Tallennettu projekti ei enää vastaa luotua karttaa, esimerkiksi koska alue, karttatyyppi tai mittakaava muuttui. Käynnistä ensin ajo, joka korvaa kartan ("Korvaa nykyinen kartta" sivulla tai freemapper run --force).
cli-map-image-superseded = Sillä välin pyydettiin uudempaa esikatselua, joten tätä ei laskettu.
cli-map-image-bad-content = Sisältöasetukset eivät kelpaa.
cli-map-image-bad-request = Esikatselupyyntö ei kelpaa. Lähetä JSON-objekti, tarvittaessa sisältöasetusten kanssa.

## The area page (`web/`, ADR 0096). The page gets every `page-*` and `suite-*` message through
## `api/texts`; a `{ $name }` stays in the text and the page fills it in. No selectors: a count has
## two messages, `<id>-one` and `<id>-other`. AGENTS.md, the manual and scripts/browser-smoke.md quote
## these words.

page-title = freemapper – alueen valinta
page-heading = Valitse kartta-alue
page-update-available = freemapper { $version } on saatavilla. Päivitä komennolla
page-update-notes = Julkaisutiedot
page-update-title = Päivitys saatavilla
page-update-offer = freemapper { $version } on saatavilla (sinulla on { $current }).
page-update-restart-note = freemapper asentaa allekirjoitetun julkaisun ja käynnistyy uudelleen. Tallentamattomat muutokset häviävät.
page-update-now = Päivitä nyt
page-update-later = Myöhemmin
page-update-installing = Uutta versiota ladataan ja tarkistetaan…
page-update-restarted = freemapper päivitettiin ja käynnistyy uudelleen uudella sivulla (tai uudella osoitteella päätteessä). Voit sulkea tämän välilehden.
page-folder = Projektikansio
page-pick = Hae paikka
page-query-placeholder = esim. Clara-Zetkin-Schule Strausberg
page-search-button = Hae
page-searching = Haetaan …
page-no-results = Ei tuloksia.
page-point-only = vain piste, ei alue
page-draw = Piirrä itse
page-rectangle = Suorakulmio
page-polygon = Monikulmio
page-finish-polygon = Sulje monikulmio
page-clear = Tyhjennä
page-hint-rectangle = Napsauta kartalta kahta vastakkaista kulmaa.
page-hint-polygon = Napsauta kulmat peräkkäin. Sulje alue napsauttamalla ensimmäistä kulmaa, kaksoisnapsauttamalla tai painamalla "Sulje monikulmio". Esc peruu, Backspace poistaa viimeisen kulman.
page-hint-idle = Valitse paikka haulla tai piirrä alue itse.
page-summary = Alue
page-source-osm = OpenStreetMapista: { $name }
page-source-drawn = Piirretty käsin
page-size = Koko puskurin kanssa: { $width } × { $height } m
page-tiles-one = { $n } ruutu: { $names }
page-tiles-other = { $n } ruutua: { $names }
page-download = Lataus: noin { $mb } MB
page-download-none = Lataus: kaikki on jo välimuistissa
page-download-details = Mitä ladataan
page-cached = välimuistissa
page-disk = Levytila: { $volumes }
page-disk-volume = { $free } vapaana, tarvitaan noin { $needed }
page-cache-volume = välimuisti
page-project-volume = projektikansio
page-no-room = ei mahdu levylle
page-no-room-skip = Kaikki ei mahdu levylle (freemapper pitää { $reserve } vapaana). Haku jättää merkityt osat pois. Vapauta ensin tilaa, jos tarvitset ne:
page-no-room-stop = Levytilaa ei ole tarpeeksi (freemapper pitää { $reserve } vapaana). Ilman merkittyjä osia karttaa ei voi tehdä, joten haku pysähtyy ennen kuin se lataa mitään. Vapauta ensin tilaa:
page-disk-unknown = freemapper ei voi lukea vapaata levytilaa ({ $error }). Se hakee ilman tarkistusta.
page-too-large = Alue on liian suuri: enintään { $max } m sivua kohden (puskuri mukaan lukien). Valitse pienempi.
page-outside = Alue on tuettujen osavaltioiden ({ $states }) ulkopuolella; freemapperilla ei ole vielä tietolähteitä muille alueille.
page-outside-unknown = Alue on freemapperin tukemien alueiden ulkopuolella; siellä sillä ei ole vielä tietolähteitä.
page-adapters-failed = Ilmakuvia ei voi luetella ({ $detail }). Kartta näyttää vain OpenStreetMapin; kaikki muu toimii.
page-settings = Kartta
page-kind = Karttatyyppi
page-schoolyard = Koulunpihakartta (1:1000)
page-sprint = Sprinttikartta (1:4000)
page-forest = Metsäkartta (1:15000)
page-sport = Laji
page-foot = Suunnistus jalan
page-mtbo = MTBO
page-scale = Mittakaava 1:
page-scale-other = Muu mittakaava…
page-scale-unusual-notice = Epätavallinen mittakaava. Tämän karttalajin tavalliset mittakaavat ovat { $usual }; freemapper piirtää sen mittakaavoissa 1:{ $min }–1:{ $max }. Tämän mittakaavan tiedostot voivat jäädä IOF-normin ulkopuolelle. Vahvista mittakaava.
page-scale-confirm = Tiedän; piirrä kartta tässä mittakaavassa
page-paper-format = Paperikehys
page-paper-none = ei mitään
page-paper-orientation = Suunta
page-paper-landscape = vaaka
page-paper-portrait = pysty
page-paper-name-landscape = { $format } vaaka
page-paper-name-portrait = { $format } pysty
page-paper-keep = Säilytä kehys
page-paper-delete = Poista
page-paper-help = Kehys vain auttaa valitsemaan mittakaavan ja alueen; vedä sitä hiirellä. Seuraava ajo kirjoittaa säilytetyt kehykset pohjaan templates/paper-frame.omap. Uusi kartta viittaa siihen; nykyistä karttaa ei muuteta, joten avaa pohja siinä OpenOrienteering Mapperissa (Templates > Open template…).
page-paper-saved = Paperikehykset tallennettu. Seuraava ajo kirjoittaa ne pohjaan templates/paper-frame.omap. Uusi kartta viittaa siihen; nykyisen kartan kanssa avaa pohja OpenOrienteering Mapperissa (Templates > Open template…).
page-map-title = Otsikko
page-contour-interval = Korkeuskäyrien väli
page-contour-auto = automaattinen
page-steep-slope = Jyrkkyysraja
page-steep-slope-auto = automaattinen (27°)
page-steep-slope-hint = Tästä kaltevuuskulmasta alkaen maasto katsotaan jyrkäksi penkereitä ja kallioita etsittäessä. 27° (automaattinen) sopii mäkimaastoon, puistoihin ja kaupunkeihin. Kalliolabyrinteissä, rotkoissa ja louhoksissa lähes jokainen rinne on jyrkkä, joten penkereet ja kalliot sulautuvat yhdeksi laikuksi eikä yhtään löydy; 55° - 65° erottaa ne toisistaan. Liian korkea arvo jättää vain jyrkimmät seinämät.
page-face-slope = Seinäraja
page-face-slope-auto = automaattinen (70°)
page-open-sources = Vain avoimet lähteet
page-open-sources-hint = Jättää pois lähteet, joiden julkaisemista on rajoitettu: Ruotsissa rakennukset tulevat OpenStreetMapista eikä ilmakuvaa ole, Flanderissa ei ole pistepilviä.
page-photo = Kasvillisuus ortokuvasta
page-photo-off = Pois
page-photo-candidates = Ehdokastaso
page-photo-training = Ehdokastaso ja harjoituskartta
page-photo-hint = Vain sprinttikartoille. Malli arvioi kasvillisuusalueet ilmakuvasta ja lataa ensimmäisellä kerralla 98 Mt. Alueet ovat arvioita: tarkista ne maastossa.
page-face-slope-hint = Tästä kaltevuuskulmasta alkaen maasto piirretään mustana kallioseinäalueena. 70° (automaattinen) sopii kalliolabyrinteille kuten Adršpach (5,2 % alasta). 65° antaa enemmän ja suurempia mustia alueita, myös jyrkille rinteille (8,4 %). 75° jättää vain todelliset seinät, rikkinäisin reunoin (2,5 %). Liian korkea arvo ei jätä juuri yhtään aluetta.
page-settings-fixed = Projekti on jo olemassa; karttatyyppi, mittakaava ja otsikko ovat tiedostossa freemapper.toml. Korkeuskäyrien väliä voi yhä muuttaa.
page-save = Tallenna
page-saving = Tallennetaan …
page-saved = Tallennettu tiedostoon freemapper.toml.
page-zone-changed = Tallennettu. Alue on nyt toisella UTM-vyöhykkeellä; freemapper hakee sen tiedot uudelleen seuraavassa ajossa.
page-provider-changed = Tallennettu. Uuden alueen korkeus- ja ilmakuvat tulevat toiselta tietojen tarjoajalta; freemapper hakee sen tiedot uudelleen seuraavassa ajossa.
page-save-stale = freemapper.toml on muuttunut toisessa ikkunassa tai toisessa ohjelmassa sen jälkeen, kun tämä sivu luki sen. Mitään ei tallennettu; sivu tietää nyt tallennetun tilan. Tallenna uudelleen korvataksesi sen tässä näytettävällä alueella.
page-has-map = Nykyinen kartta (.omap) säilyy ennallaan; freemapper tekee uudelle alueelle uudet pohjat ja ehdokkaat. Alla oleva valinta "Korvaa nykyinen kartta" (tai "freemapper run --force") tekee myös kartan uudelleen ja säilyttää vanhan tiedostona .omap.bak.
page-done = Valmis
page-source = Lähdekoodi (AGPL-3.0-or-later)
page-closed = Valmis. Voit sulkea tämän ikkunan.
page-next = Seuraavaksi: freemapper run "{ $dir }"
page-made-files = Luotu: { $files }. Kansio: { $dir }
page-back-to-agent = Kerro tekoälyavustajallesi, että alue on tallennettu.
page-nothing-saved = Mitään ei tallennettu.
page-failed = Virhe: { $error }
page-layer-osm = OpenStreetMap
page-layer-aerial-of = Ilmakuva { $state } ({ $agency })
page-coverage-layer = Kattavuus
page-coverage-terrain = ei maastomallia
page-coverage-cadastre = ei virallista kiinteistökarttaa
page-coverage-osm = vain OpenStreetMap

## The "Create the map" block of the area page (ADR 0090)

page-content-heading = Mitä kartalle tulee
page-content-help = Profiili ratkaisee, mikä tulee suoraan kartalle ja mikä jää tarkistettavaksi ehdokkaaksi. Ryhmälle tehty valinta voittaa profiilin. Se tallennetaan alueen mukana.
page-content-profile-legend = Profiili
page-content-profile-safe = Varovainen
page-content-profile-safe-hint = Jokainen kohde pysyy siellä, minne ajo sen sijoittaa: rakennukset ja kiinteistörekisterin alueet tulevat kartalle; muurit, aidat, puut ja paljon OpenStreetMapista (lammet, polut ilman tunnettua pintaa) jäävät ehdokkaiksi.
page-content-profile-balanced = Tasapainoinen
page-content-profile-balanced-hint = Kiinteistörekisterin, rekisterien ja katukartoituksen kohteet tulevat kartalle, samoin korkeuskäyrät ja rautatien varrella olevat kielletyt alueet. Muurit, aidat, pensasaidat, penkereet, portaat, vesi, puut, muistomerkit, läpikulut, polut ja rautatiet tulevat myös OpenStreetMapista. Katukalusteet, muut kielletyt alueet ja maastomallin muodot jäävät ehdokkaiksi.
page-content-profile-full = Täysi
page-content-profile-full-hint = Kaikki tulee kartalle, kuten tarkistustulosteessa; vain piilotetut ehdokkaat jäävät pois.
page-content-groups-legend = Ryhmittäin
page-content-groups-help = "Kuten profiilissa" noudattaa profiilia. Mitä se tarkoittaa ryhmälle, riippuu siitä, mistä kukin kohde tulee.
page-content-place-profile = Kuten profiilissa
page-content-place-map = Kartta
page-content-place-candidates = Ehdokas
page-content-place-off = Pois
page-content-group-walls = Muurit
page-content-group-fences = Aidat
page-content-group-hedges = Pensasaidat
page-content-group-slopes = Penkereet ja kalliot
page-content-group-stairs = Portaat
page-content-group-trees = Puut ja puuryhmät
page-content-group-water-features = Vesi, suihkulähteet ja lähteet
page-content-group-monuments = Tornit, muistomerkit ja voimajohdot
page-content-group-furniture = Katukalusteet ja valaisimet
page-content-group-passages = Läpikulut
page-content-group-contours = Korkeuskäyrät
page-content-group-landforms = Kumpareet, painanteet, penkereet ja kalliot maastomallista
page-content-group-vegetation = Kasvillisuus laserpistepilvistä (lataa noin 40–600 MB neliökilometriltä)
page-content-group-out-of-bounds = Kielletyt alueet
page-content-group-paths = Polut ja rautatiet
page-content-group-streets = Kadut ja aukiot
page-run-heading = Luo kartta
page-preview-heading = Kartan esikatselu
page-preview-stored = Kuten viimeksi luotu.
page-preview-live = Tämän sivun asetuksilla, ei vielä tallennettu.
page-preview-live-saved = Tallennetuilla asetuksilla, ei vielä luotu ajossa.
page-preview-computing = Lasketaan …
page-preview-none = Karttaa ei ole vielä luotu.
page-preview-later = Tällä kartalla ei ole vielä esikatselua. Se tulee seuraavassa ajossa, joka kirjoittaa kartan.
page-preview-stale = Alue, karttatyyppi tai mittakaava on muuttunut kartan luomisen jälkeen. Kuva näyttää yhä viimeksi luodun kartan; uusi esikatselu vaatii ajon valinnalla "Korvaa nykyinen kartta".
page-preview-area-unsaved = Tämän sivun aluetta ei ole vielä tallennettu. Kuva näyttää viimeksi luodun kartan; uusi alue vaatii ajon valinnalla "Korvaa nykyinen kartta".
page-preview-run = Kuten viimeksi luotu. Sivu päivittää kuvan, kun ajo päättyy.
page-preview-open = Avaa täysikokoisena
page-preview-alt = Karttakohteiden esikatselu
page-opt-ocad = Kirjoita OCAD-aloitusprojekti
page-help-ocad = Kaikille, jotka jatkavat OCADissa.
page-opt-pdf = Tulostettava PDF
page-help-pdf = Vain karttakohteet, ei ehdokkaita.
page-opt-pdf-candidates = Tarkistustuloste kaikkine ehdokkaineen
page-opt-training = Harjoituskartta
page-help-training = Kartta ja kaikki ehdokkaat siivottuna tulostettavaksi sellaisenaan; OCADin kanssa myös OCAD-tiedostona.
page-views-heading = Harjoituskartan näkymät
page-view-no-paths = Ilman polkuja (Ultimate-kartta)
page-view-brown-only = Vain ruskea (korkeuskäyräsuunnistus)
page-view-no-north-lines = Ilman pohjoisviivoja
page-view-custom = Toinen näkymä
page-help-views = Jokainen valittu näkymä on yksi lisätiedosto harjoituskartan viereen, `<name>-training-<view>.omap` ja sen PDF, OCADin kanssa myös OCAD-tiedosto. Toinen näkymä on `no:505,506` (jätä symbolit pois) tai `only:101,102` (säilytä vain nämä); `+` yhdistää näkymiä. Otsikko, mittakaava ja lähteet säilyvät aina.
page-help-views-forest = Ilman polkuja ja vain ruskea ovat vain metsäkartoille.
page-opt-scale-bar = Mittakaavajana PDF-tiedostoihin
page-help-scale-bar = Saksalaisissa kartoissa sitä ei yleensä ole.
page-opt-sources = Lähderivit PDF-tiedostoihin
page-sources-auto = automaattinen
page-sources-full = täysi
page-sources-credit-only = vain freemapper
page-warn-credit-only = PDF-tiedostoissa mainitaan silloin vain freemapper. Tietolisenssit (ODbL, dl-de/by-2-0) edellyttävät lähteen mainitsemista, kun luovutat kartan eteenpäin; silloin mainitset lähteet itse. ATTRIBUTION.txt luettelee ne kaikki.
page-need-pdf = Mittakaavajana ja lähderivit koskevat vain PDF:n luontia.
page-opt-offline = Vain välimuisti, ei verkkoa
page-opt-force = Korvaa nykyiset kartat
page-help-force = Kartta ja, jos "Harjoituskartta" on valittu, myös harjoituskartta. Vanhat tiedostot säilyvät tiedostoina .omap.bak.
page-opt-permits = Lupahuomautukset
page-help-permits = Hallinnolliset yksiköt, suojelualueet ja keneltä kysyä, tiedostossa permits.md. Vihje, ei oikeudellista neuvontaa.
page-run-start = Luo kartta
page-run-again = Luo uudelleen
page-run-cancel = Peruuta
page-run-cancelling = Peruutetaan …
page-warnings-heading = Varoitukset
page-where-files = Tiedostot ovat projektikansiossa:
page-open-folder = Avaa kansio
page-log-label = Ajon loki
cli-gui-log-wrap = Rivitä pitkät rivit
cli-gui-close-running = Ajo on käynnissä. Keskeytä se tai odota, että se valmistuu, ja sulje sitten ikkuna.
cli-gui-terrain-heading = Maasto
page-force-title = Korvataanko nykyiset kartat?
page-force-text = Nykyinen kartta korvataan, ja jos "Harjoituskartta" on valittu, myös harjoituskartta. Muokkauksesi eivät katoa: vanhat tiedostot jäävät projektikansioon tiedostoina .omap.bak. Jatketaanko?
page-force-cancel = Peruuta
page-force-confirm = Korvaa
page-step-fetch = Haetaan tietoja
page-step-derive = Lasketaan pohjia
page-step-map = Kirjoitetaan karttaa
page-step-ocad = Kirjoitetaan OCAD-projektia
page-step-pdf = Kirjoitetaan PDF:ää
page-step-pdf-candidates = Kirjoitetaan tarkistustulostetta
page-step-training = Kirjoitetaan harjoituskarttaa
page-step-permits = Kirjoitetaan lupahuomautuksia
page-step-line = Vaihe { $index } / { $total }: { $label }
page-starting = Ajo käynnistyy …
page-file-kind-map = kartta
page-file-kind-template = pohja
page-file-kind-ocad = OCAD-kartta
page-file-kind-ocad-candidates = OCAD-ehdokkaat
page-file-kind-pdf = PDF
page-file-kind-pdf-candidates = tarkistustuloste
page-file-kind-training-map = harjoituskartta
page-file-kind-training-pdf = harjoituskartan PDF
page-file-kind-training-ocad = OCAD-harjoituskartta
page-file-kind-training-view-map = harjoituskartan näkymä
page-file-kind-training-view-pdf = harjoituskartan näkymän PDF
page-file-kind-training-view-ocad = OCAD-harjoituskartan näkymä
page-file-kind-preview = kartan esikatselu
page-file-kind-permits = lupahuomautukset
page-file-line = { $path } ({ $kind }, { $size })
page-result-done = Valmis. Tiedostot on kirjoitettu.
page-result-failed = Ajo epäonnistui: { $error }
page-result-failed-kept = Kirjoitettu säilyy projektikansiossa; uusi ajo jatkaa siitä.
page-result-cancelled = Peruutettu. Jo ladattu säilyy välimuistissa; uusi ajo jatkaa siitä.
page-result-title-done = Kartta luotu
page-result-title-failed = Ajo epäonnistui
page-result-title-cancelled = Ajo peruutettu
page-kept-map = Nykyinen kartta jätettiin ennalleen. "Korvaa nykyinen kartta" tekee sen uudelleen ja säilyttää vanhan tiedostona .omap.bak.
page-kept-training = Nykyinen harjoituskartta jätettiin ennalleen. "Korvaa nykyinen kartta" tekee kartan ja harjoituskartan uudelleen ja säilyttää vanhat .bak-tiedostoina.
page-no-files = Tiedostoja ei luotu.
page-opened-folder = Kansio on auki.
page-open-failed = { $message } Kansio: { $dir }
page-gratic-open = Avaa Graticissa
page-gratic-title = Avaa kartta Graticissa
page-gratic-text = Gratic (gratic.app) on selaimessa toimiva karttaeditori. Se vaatii tilin. freemapper lähettää kartan sellaisena kuin se on tallennettu projektikansioon, ja mukana ehdokastasot, jotka ovat siellä aluksi piilossa. Projektin taustakuvia ja ortokuvaa ei lähetetä; taustana on Esrin ilmakuva. Lähetys tapahtuu vasta kun Graticissa on painettu ”Accept”. Joka kerta syntyy uusi kartta; Graticissa tehdyt muutokset eivät palaa.
page-gratic-restricted = Kartassa voi olla aineistoa, jonka julkaisemista on rajoitettu. Kartassa, joka on tehty valinnalla ”Vain avoimet lähteet”, sitä ei ole.
page-gratic-continue = Jatka
page-gratic-waiting = Odotetaan, että Graticissa painetaan ”Accept” …
page-gratic-sending = Karttaa lähetetään …
page-gratic-done = Kartta on perillä Graticissa.
page-gratic-retry = Yritä uudelleen
page-gratic-no-browser = Gratic ei avautunut selaimessa. Ehkä selain estää ponnahdusikkunat. Mitään ei lähetetty.
page-why-no-area = Valitse ensin alue.
page-why-checking = Esikatselua lasketaan …
page-why-too-large = Alue on liian suuri.
page-why-outside = Alue on tuettujen osavaltioiden ulkopuolella.
page-why-disk = Levytilaa ei ole tarpeeksi (katso yllä).
page-why-running = Ajo on käynnissä.
page-err-scale-bar-no-pdf = Mittakaavajana vaatii PDF:n.
page-err-sources-no-pdf = Lähderivit vaativat PDF:n.
page-save-failed = Aluetta ei tallennettu; ajoa ei käynnistetty.
page-poll-lost = Palvelin ei vastaa. freemapper yrittää edelleen.
page-run-unknown = Palvelin ei enää tunne tätä ajoa.

## The shared modules of the suite's pages (core ADR 0030)

suite-banner-dismiss = Sulje

## update (spec 3.4 to 3.6)

update-source-build = Tämä freemapper on rakennettu lähdekoodista. Päivitä se komennoilla git pull ja cargo build --release --locked.
update-current = freemapper { $version } on ajan tasalla.
update-available = freemapper { $new } on saatavilla (sinulla on { $old }), julkaistu { $released }.
update-details =
    Julkaisutiedot: { $notes }
    Lataus: { $size } MB
update-decimal-separator = ,
update-ask = Asennetaanko se nyt? [y/N]
update-not-installed = Mitään ei asennettu.
update-needs-yes = syöte ei ole pääte, joten freemapper ei voi kysyä ennen asennusta; asenna kysymättä komennolla freemapper update --yes
update-installing = ladataan ja tarkistetaan freemapper { $version }
update-done = freemapper päivitettiin versiosta { $old } versioon { $new }. Julkaisutiedot: { $notes }
update-mcp-restart = Käynnissä oleva MCP-palvelin pitää vanhan version, kunnes tekoälyavustaja käynnistää sen uudelleen.
update-rolled-back = Palattiin versioon freemapper { $version }. Jätetty versio säilyy tiedostona { $path }.
update-not-writable = ohjelmakansioon { $path } ei voi kirjoittaa, eikä freemapper pyydä järjestelmänvalvojan oikeuksia. Pura uusi julkaisu sinne käsin tai siirrä freemapper kansioon, johon voit kirjoittaa.
update-too-old = freemapper { $new } ei asennu version { $old } itsepäivityksellä; asenna { $needed } tai uudempi käsin, katso { $notes }
update-busy = toinen päivitys tai palautus on käynnissä ohjelmakansiossa (lukkotiedosto { $path }); odota sen päättymistä ja yritä uudelleen
update-bad-signature = julkaisua ei voitu vahvistaa ({ $error }); mitään ei asennettu
update-check-bad-signature = uusinta freemapper-julkaisua ei voitu vahvistaa ({ $error }); mitään ei asennettu
update-no-manifest = uusin julkaisu ei voi asentaa itseään (siinä ei ole päivitysmanifestia); lataa se osoitteesta { $page }
update-no-manifest-version = julkaisua { $version } ei ole tai se ei voi asentaa itseään (siinä ei ole päivitysmanifestia); katso { $page }
update-no-asset = julkaisussa ei ole ohjelmaa tälle järjestelmälle ({ $platform }); mitään ei asennettu
update-no-previous = ei ole edellistä versiota, johon palata ({ $path } puuttuu)
update-failed = päivitys epäonnistui: { $error }
update-mode-set = Päivitystilaksi asetettu { $mode } tiedostossa { $path }.
update-mode-env = FREEMAPPER_UPDATE={ $value } ohittaa tämän asetuksen, kun se on asetettu.
update-mode-failed = tiedostoa { $path } ei voitu kirjoittaa: { $error }
update-notice = freemapper { $new } on saatavilla (sinulla on { $old }). Päivitä komennolla: freemapper update
update-applies-next-start = Uusi versio tulee käyttöön freemapperin seuraavassa käynnistyksessä.
update-install-failed = freemapper { $new } ei asentunut: { $error }
update-no-config-dir = tässä järjestelmässä ei ole asetuskansiota; aseta FREEMAPPER_CONFIG_DIR
cli-update-ui-source = Tämä freemapper on rakennettu lähdekoodista. Päivitä se komennoilla git pull ja cargo build --release --locked.
cli-update-ui-manual = Tämä versio ei voi päivittää itseään uuteen. Asenna käsin { $needed } tai uudempi; ohje on julkaisutiedoissa.
cli-update-ui-not-writable = freemapper ei voi kirjoittaa ohjelmakansioonsa { $path }. Pura uusi julkaisu sinne käsin tai siirrä freemapper kansioon, johon voit kirjoittaa.
cli-update-ui-run-going = Kartan luonti on käynnissä. Päivitä, kun se on valmis.
cli-update-ui-busy = Päivitystä asennetaan. Odota, kunnes freemapper on käynnistynyt uudelleen.
cli-update-ui-none = Tälle ohjelmalle ei ole asennettavaa päivitystä.
cli-update-ui-restart-failed = Päivitys on asennettu, mutta freemapper ei voinut käynnistyä uudelleen ({ $error }). Käynnistä se itse.
mcp-adapter-note = Huomautus henkilölle: käynnistyessään freemapper-palvelin havaitsi sovitinkansioista tämän. Välitä se eteenpäin; henkilö korjaa kansion tai poistaa sen ja käynnistää palvelimen sitten uudelleen.
    { $lines }
update-mcp-note = Huomautus henkilölle: freemapper { $new } on saatavilla (tämä on { $old }). Kysy häneltä ennen kuin kutsut install_update.
update-mcp-needs-confirm = mitään ei asennettu; kysy ensin henkilöltä ja kutsu install_update arvolla confirm: true, kun hän suostuu
update-mcp-note-manual = Huomautus henkilölle: freemapper { $new } on saatavilla (tämä on { $old }), mutta install_update ei voi asentaa sitä; asenna { $needed } tai uudempi käsin, katso { $notes }
update-mcp-note-bad-signature = Huomautus henkilölle: uusinta freemapper-julkaisua ei voitu vahvistaa ({ $error }); mitään ei asennettu. Kerro hänelle äläkä asenna sitä muulla tavalla.
update-mcp-restart-now = Käynnistä freemapperin MCP-palvelin nyt uudelleen; se käyttää yhä vanhaa versiota.

## Errors. In English each text equals the message of the library's error type, which stays
## English for logs and tests. Parts that other programs word (the operating system, parsers,
## servers) arrive in variables and stay as they are.

cli-error-prefix = virhe
error-cancelled = peruutettu
cli-cancelled-kept = peruutettu; säilytetty: { $files }
error-io = { $path }: { $message }
error-io-disk-full = levy on täynnä, joten freemapper ei voinut kirjoittaa { $path }. Vapauta tilaa ja yritä uudelleen

## Errors: project

error-project-already-exists = projekti on jo olemassa: { $path }
error-project-map-exists = kartta on jo olemassa (siinä voi olla työtäsi); korvaa se valitsimella --force: { $path }
error-project-invalid-scale = virheellinen mittakaava 1:{ $scale }
error-project-photo-vegetation-kind = kasvillisuus ortokuvasta on vain sprinttikartoille
error-project-invalid-contour-interval = virheellinen korkeuskäyrien väli { $interval } m tiedostossa freemapper.toml; sen on oltava välillä 0,25 m ja 100 m
error-project-invalid-steep-slope = virheellinen jyrkkyysraja { $slope }° tiedostossa freemapper.toml; sen on oltava välillä 15° ja 80°
error-project-invalid-face-slope = virheellinen seinäraja { $slope }° tiedostossa freemapper.toml; sen on oltava välillä 55° ja 85°
error-project-invalid-green-thresholds = virheelliset vihreän kynnysarvot { $given }; anna kolme tai viisi prosenttilukua väliltä 1–100, esim. 20,35,50 tai 20,35,50,35,56, nousevasti kolmen ensimmäisen ja kahden viimeisen sisällä
error-project-invalid-paper-frame-centre = virheellinen paperikehyksen keskipiste, pituus { $lon }, leveys { $lat }; sen on oltava paikka maapallolla
error-project-scale-not-allowed = mittakaava 1:{ $scale } ei ole sallittu karttatyypille { $kind }; käytä { $allowed }
error-project-unusual-scale-unconfirmed = mittakaava 1:{ $scale } ei ole tavallinen karttatyypille { $kind } (tavalliset ovat { $usual }), ja tämän mittakaavan tiedostot voivat jäädä IOF-normin ulkopuolelle; vahvista mittakaava valitsimella --accept-unusual-scale (MCP:ssä accept_unusual_scale) käyttääksesi sitä
word-kind-schoolyard = koulunpiha
word-kind-sprint = sprintti
word-kind-forest = metsä
word-scale-range = 1:{ $min }–1:{ $max }
error-project-toml = virheellinen projektitiedosto: { $message }
error-project-unknown-adapter = projektitiedosto nimeää sovittimen "{ $adapter }", jota tällä freemapperilla ei ole; uudempi freemapper voi tuoda sen (`freemapper update`), tai se tulee sovitinkansiostasi (`freemapper adapters list` näyttää sen) tai, komentorivin valitsimella --adapters-from-project, projektin kansiosta `adapters` (vain projektille, johon luotat)
error-project-not-fetched = ruutuja ei ole vielä haettu; aja ensin `freemapper fetch`
error-project-ocd = OCAD-vienti: { $message }
error-project-pdf = PDF: { $message }
error-project-template-outdated = { $path }: kuva ja world-tiedosto eivät vastaa kartta-aluetta; aja `freemapper derive` uudelleen
error-project-tiles-outdated = kartta-alue tarvitsee ruudut { $tiles }, joita ei haettu; aja `freemapper fetch`
error-project-buildings-not-fetched = tälle kartta-alueelle ei ole tallennettu ALKIS-rakennuksia; aja ensin `freemapper fetch` verkossa
error-project-orthophoto-not-fetched = tälle kartta-alueelle ei ole tallennettu ortokuvaa; aja ensin `freemapper fetch` verkossa
error-project-terrain-not-fetched = tälle kartta-alueelle ei ole tallennettu maastomallia; aja ensin `freemapper fetch` verkossa
error-project-terrain-required = metsäkartta tarvitsee maastomallin, eikä tällä alueella ole sellaista vielä; tee siellä sprintti- tai koulunpihakartta tai odota, kunnes osavaltio julkaisee korkeustiedot
error-project-mtbo-terrain-required = MTBO-kartta tarvitsee maastomallin. Alueelle ei ole vielä maastomallia.
error-project-credentials-missing = { $name } aineisto vaatii kirjautumisen: aseta ympäristömuuttujat { $user_env } (käyttäjätunnus) ja { $password_env } (salasana); tilillä on oltava tilattuna: { $products }
error-project-tiles-to-download = maastomallin { $source } lataaminen vaatii kirjautumisen. Puuttuvat ruudut: { $count }. Kirjaudu kunkin ruudun sivulla, lataa se (noin { $size } Mt), siirrä se kansioon { $folder } ja käynnistä freemapper uudelleen: { $tiles }. Luettelo on myös tiedostossa { $file }
error-project-candidates-outdated = tallennetut OSM-ehdokkaat eivät kata kartta-aluetta; aja `freemapper fetch`
error-project-stored = { $path }: { $message }; aja `freemapper fetch` uudelleen
error-project-area-too-large = kartta-alue puskureineen on { $width } × { $height } m, yli { $limit } m sivua kohden; pienennä kartta-aluetta tai arvoa buffer_m tiedostossa freemapper.toml
error-project-orthophoto-too-large = tämän kartta-alueen ortokuva tarvitsisi purkamiseen noin { $needed } MiB (0,2 m pikseliä kohden), enemmän kuin raja { $limit } MiB; nosta rajaa asetuksella FREEMAPPER_MAX_IMAGE_MIB=<MiB> (0: ei rajaa) tai pienennä kartta-aluetta tai arvoa buffer_m tiedostossa freemapper.toml
error-project-area-crosses-country = kartta-alue on maan rajan molemmin puolin; rajan yli ulottuvia karttoja ei vielä tueta, joten piirrä alue yhden maan sisään
error-project-permits-not-for-region = lupahuomautukset eivät ole vielä saatavilla tälle alueelle: ne kysyvät saksalaisilta palveluilta ja nimeävät saksalaisia viranomaisia
error-project-outside-coverage = kartta-alue on tuettujen osavaltioiden ({ $states }) ulkopuolella; freemapperilla on toistaiseksi tietolähteet vain niille

## Errors: disk space

error-space-required = levytilaa ei ole tarpeeksi kohteelle { $part }. Se tarvitsee { $needed }, mutta { $path } on vapaana vain { $left } { $reserve } varauksen jälkeen. Vapauta tilaa ja aja `freemapper fetch` uudelleen
error-space-skipped = freemapper ohittaa kohteen { $part } levytilan puutteen vuoksi. Se tarvitsee { $needed }, mutta { $path } on vapaana vain { $left } { $reserve } varauksen jälkeen. Vapauta tilaa ja aja `freemapper fetch` uudelleen
word-part-map-data = ALKIS- ja OSM-karttatiedot
word-part-terrain = maastomalli
word-part-orthophoto = ortokuva
word-part-surface = nDSM-pohjan pintamalli
word-part-osm-update = välimuistissa olevan OSM-otteen päivitys
word-part-k-five = Berliinin K5-karttapohja
word-part-berlin-layers = Berliinin ALKIS-rakenteet, puurekisteri, katukartoitus ja pistetasot
word-part-state-layers = täydet ALKIS-rakenteet, maastomallin kohteet ja puurekisterit
word-part-point-cloud = kasvillisuusehdokkaiden laserpistepilvet
word-part-photo-model = ilmakuvamalli

## Errors: downloads

error-fetch-http = osoitteen { $url } lataus epäonnistui: { $message }
error-fetch-http-temporary = osoitteen { $url } lataus epäonnistui: { $message }. Palvelu on todennäköisesti ylikuormitettu tai huollossa; freemapper yritti enintään { $attempts } kertaa. Käynnistä ajo muutaman minuutin kuluttua uudelleen; jo ladattu säilyy. Palvelujen tunnetut katkokset: https://freemapper.de/
error-fetch-corrupt-archive = osoitteen { $url } lataus ei ole täydellinen ruutuarkisto: { $message }
error-fetch-checksum = tiedoston { $url } lataus: SHA-256-tarkistussumma ei täsmää; tiedostoa ei käytetä
error-fetch-corrupt-extract = osoitteen { $url } lataus ei ole täydellinen OSM-ote: { $message }
error-fetch-tiles-not-covered = { $count ->
        [one] julkaistut ruudut eivät kata ruutua { $tiles }; pienennä kartta-aluetta tai arvoa buffer_m tiedostossa freemapper.toml
       *[other] julkaistut ruudut eivät kata ruutuja { $tiles }; pienennä kartta-aluetta tai arvoa buffer_m tiedostossa freemapper.toml
    }
error-fetch-missing-offline = { $count ->
        [one] ei verkossa eikä välimuistissa: { $product }-ruutu { $tiles }; aja `freemapper fetch` verkossa
       *[other] ei verkossa eikä välimuistissa: { $product }-ruudut { $tiles }; aja `freemapper fetch` verkossa
    }
word-product-orthophoto = ortokuva (DOP20)
word-product-dtm = maastomalli (DGM1)
word-product-image-dsm = pintamalli (bDOM)
word-product-saxony-dtm = maastomalli (GeoSN DGM1)
word-product-saxony-dsm = pintamalli (GeoSN DOM1)
error-fetch-osm-extract-missing = OSM-otetta ei ole välimuistissa; aja `freemapper fetch` verkossa
error-fetch-not-found = { $name } ei löydy palvelimelta
error-fetch-refused = { $url }: palvelin hylkäsi pyynnön (HTTP { $status })
error-fetch-refused-detail = { $url }: palvelin hylkäsi pyynnön (HTTP { $status }): { $detail }
error-fetch-too-large = osoitteen { $url } lataus on suurempi kuin { $limit } MB; pysäytetty
error-fetch-not-stored = tälle kartta-alueelle ei ole tallennettu: { $label }: { $path } puuttuu, sitä ei voi lukea tai se ei kata aluetta; aja ensin `freemapper fetch` verkossa
error-fetch-range-ignored = { $url }: palvelin ohitti tavualueen { $range } (HTTP { $status })
error-fetch-not-allowed = { $url }: freemapper ei lähetä pyyntöjä tähän osoitteeseen: { $reason }
error-fetch-host-not-named-allow = { $target }: freemapper ei lähetä pyyntöjä tähän osoitteeseen: kohteen { $name } sovitin ei nimeä palvelinta { $host }{ $from }. Jos palvelu on siirtynyt sinne, salli palvelin komennolla `freemapper adapters allow-host { $adapter } { $host }` ja ilmoita siitä osoitteessa https://github.com/HenryJobst/freemapper/issues
error-fetch-host-not-named-manifest = { $target }: freemapper ei lähetä pyyntöjä tähän osoitteeseen: sovitin { $adapter } ei nimeä palvelinta { $host }{ $from }. Jos palvelu on siirtynyt sinne, lisää palvelin sovittimen manifestin kohtaan `[net] hosts`
error-fetch-host-redirected-from = {" "}({ $url } ohjaa sinne)
error-reason-not-a-host-name = ei ole palvelimen nimi
error-reason-not-ascii = ASCII-merkistön ulkopuolinen nimi on kirjoitettava xn--muodossa
error-reason-not-a-dns-name = ei ole DNS-nimi
error-reason-no-domain = tämän tietokoneen nimi tai nimi ilman verkkotunnusta
error-reason-local-name = paikallisverkon nimi
error-reason-ip-address = IP-osoite, ei DNS-nimi
error-reason-unexpected-character = odottamaton merkki
error-reason-not-https = ei https
error-reason-user-info = käyttäjätiedot
error-reason-port = muu portti kuin 443
error-reason-host-not-declared = palvelin ei ole ilmoitettujen palvelimien joukossa
error-reason-local-address = tämän tietokoneen tai paikallisverkon osoite, ei internetin palvelimen
error-reason-too-many-redirects = yli { $count } uudelleenohjausta
error-reason-redirect-nowhere = uudelleenohjaus (HTTP { $status }) ei minnekään
error-fetch-currency-csv = ajantasaisuus-CSV, rivi { $line }: { $message }
error-alkis = virheelliset ALKIS-tiedot: { $message }
error-osm = OSM-tiedot: { $message }

## Errors: templates and rasters

error-derive-zip = ruutuarkisto: { $message }
error-derive-image = kuva: { $message }
error-derive-no-tiles = ei ruutuja, joista laskea
error-derive-area-too-large = kartta-alue on liian suuri yhdelle pohjalle: { $width } × { $height } pikseliä (enintään { $limit } sivua kohden); pienennä kartta-aluetta tai arvoa buffer_m tiedostossa freemapper.toml
error-derive-photo-model = ilmakuvamalli: { $message }
error-raster-world-file = virheellinen world-tiedosto: { $message }
error-raster-misaligned = rasterit eivät ole samassa pikseliruudukossa: { $message }
error-raster-pixel-size = rastereilla on eri pikselikoot: { $message }

## Errors: map area, georeferencing, map file, OCAD file

error-area-geojson = virheellinen GeoJSON: { $message }
error-area-no-polygon = GeoJSON ei sisällä monikulmiota
error-area-multi-polygon = MultiPolygon, jossa on { $parts } osaa; jaa kartta-alue yhdeksi monikulmioksi
error-area-out-of-range = koordinaatti arvoalueen ulkopuolella: lat { $lat }, lon { $lon }
error-area-not-an-area = ei kelvollinen kartta-alue: { $message }
error-georef-date = päivämäärä { $date } on World Magnetic Modelin voimassaoloajan ulkopuolella
error-georef-map-range = piste E { $easting } N { $northing } on kartan koordinaattialueen ulkopuolella
error-omap-xml = virheellinen OOM-XML: { $message }
error-omap-missing-element = elementtiä <{ $name }> ei löydy
error-ocd-duplicate-symbol = symbolinumeroa { $symbol } käytetään kahdesti
error-ocd-unknown-symbol = kohde viittaa symboliin { $symbol }, jota ei ole tiedostossa
error-ocd-wrong-type = symbolin { $symbol } kohteella on symbolilleen väärä tyyppi

## The help (`--help`). The English texts equal the doc comments in `src/main.rs`; a test compares them.

cli-heading-usage = Käyttö:
cli-heading-commands = Komennot:
cli-heading-options = Valitsimet:
cli-heading-arguments = Argumentit:
cli-help-possible-values = mahdolliset arvot
cli-help-default = oletus
cli-arg-help = Näytä ohje
cli-arg-version = Näytä versio
cli-help-help = Näytä komennon ohje
cli-arg-help-command = Komento, jonka ohje näytetään, esimerkiksi run
cli-parse-hint = Lisätietoja saat valitsimella '--help'.
cli-double-click-start = freemapper avaa selaimessa sivun, jolla valitset kartta-alueen. Projektikansio on { $path }. Sulje tämä ikkuna lopettaaksesi ohjelman.
cli-parse-unknown-argument = odottamaton argumentti { $arg }
cli-parse-missing-required = pakollinen argumentti puuttuu: { $args }
cli-parse-invalid-value = virheellinen arvo { $value } kohteelle { $arg }
cli-parse-invalid-value-choices = virheellinen arvo { $value } kohteelle { $arg }; mahdolliset arvot: { $values }
cli-parse-invalid-subcommand = tuntematon komento { $value }
cli-parse-missing-subcommand = komento vaaditaan
cli-parse-too-many-values = odottamaton arvo { $value } kohteelle { $arg }
cli-parse-argument-conflict = { $arg } ei voi käyttää yhdessä valitsimen { $other } kanssa

help-freemapper = Rakentaa OOM-aloitusprojekteja paikkatiedoista
help-freemapper-lang = Ohjelmatekstien kieli, `de` tai `en` (oletus: FREEMAPPER_LANG, sitten järjestelmän kieli, sitten englanti)
help-init = Luo projektikansio kartta-alueelle
help-init-dir = Luotava projektikansio
help-init-geojson = GeoJSON-tiedosto, jossa on kartta-alueen monikulmio (EPSG:4326)
help-init-osm = Kartta-alueen OSM-kohde, esim. way/992423119
help-init-place = Paikan nimi, esim. "Clara-Zetkin-Schule Strausberg"; freemapper käyttää parasta aluetta vastaavaa osumaa
help-init-part = Mitä osaa käytetään, kun OSM-alue koostuu useista erillisistä osista (1 on suurin)
help-init-kind = Karttatyyppi
help-init-scale = Uuden projektin mittakaavan nimittäjä: koulunpiha 1000; sprintti 500–8000 (tavalliset 3000, 4000, 5000; oletus 4000); metsä 5000–25000 (tavalliset 7500, 10000, 15000; oletus 15000); muut mittakaavat vaativat valitsimen --accept-unusual-scale
help-init-accept-unusual-scale = Vahvistaa mittakaavan, joka ei ole tavallinen tälle karttatyypille (sen mittakaavan tiedostot voivat jäädä IOF-normin ulkopuolelle)
help-select-scale = Uuden projektin mittakaavan nimittäjä: koulunpiha 1000; sprintti 500–8000 (tavalliset 3000, 4000, 5000; oletus 4000); metsä 5000–25000 (tavalliset 7500, 10000, 15000; oletus 15000); sivu pyytää vahvistamaan minkä tahansa muun mittakaavan
help-init-title = Kartan otsikko reunatietoja varten (oletus: kansion nimi)
help-export = Kirjoita aloitusprojekti (OOM-kartta, pohjat, lähdemerkinnät) projektikansioon
help-export-dir = Projektikansio
help-arg-force = Korvaa olemassa oleva karttatiedosto ja säilytä vanha tiedostona `<name>.omap.bak`
help-export-ocad = Kirjoita myös OCAD-aloituspiste kansioon `ocad/` (OCAD 12 -muoto); olemassa oleva OOM-kartta säilyy, ellet anna valitsinta --force
help-export-pdf = Kirjoita myös `<name>.pdf`, tulostettava kartta (vain karttakohteet, ei ehdokkaita); olemassa oleva OOM-kartta säilyy, ellet anna valitsinta --force
help-export-pdf-candidates = Kirjoita myös `<name>-candidates.pdf`, tarkistustuloste: kartta kaikkine ehdokkaineen, paikkatarkasti; olemassa oleva OOM-kartta säilyy, ellet anna valitsinta --force
help-export-training = Kirjoita myös harjoituskartta `<name>-training.omap` ja sen PDF `<name>-training.pdf`: kartta ja kaikki ehdokkaat siivottuna tulostettavaksi sellaisenaan; valitsimella --ocad myös `ocad/<name>-training.ocd`. Olemassa oleva OOM-kartta säilyy, ellet anna valitsinta --force, ja --force korvaa myös olemassa olevan harjoituskartan
help-export-view = Valitsimen --training kanssa: kirjoita myös harjoituskartta ilman sitä, minkä näkymä jättää pois, tiedostoina `<name>-training-<view>.omap` ja sen PDF (valitsimella --ocad myös OCAD-tiedosto). Näkymät: `no-paths` (ei teitä, polkuja eikä portaita), `brown-only` (vain ruskeat symbolit ja kehys), `no-north-lines`, tai luettelo `no:<codes>` / `only:<codes>`; yhdistä merkillä `+`. Toista valitsin usealle tiedostolle
help-export-pdf-scale-bar = Piirrä mittakaavajana PDF-tiedostoihin (oletuksena pois, saksalaisissa kartoissa sitä ei yleensä ole; mittakaavaluku jää otsikkolohkoon)
help-export-pdf-sources = Lähderivit PDF-tiedostoissa: `auto` tulostaa koko luettelon ja lyhentää sen vain, jos se veisi yli 5 riviä, `full` ei lyhennä koskaan, `credit-only` tulostaa vain freemapperin lähderivin (ODbL ja dl-de/by-2-0 edellyttävät silloin lähteiden mainitsemista, kun luovutat kartan eteenpäin). ATTRIBUTION.txt luettelee aina kaikki lähteet
help-fetch = Lataa kartta-alueen tiedot (ortokuva, maastomalli, nDSM, ALKIS-rakennukset, OSM)
help-fetch-dir = Projektikansio
help-fetch-offline = Käytä vain välimuistia, ei verkkoyhteyttä
help-arg-cache-dir = Ladattujen ruutujen välimuistikansio (oletus: järjestelmän välimuistikansio + `freemapper`)
help-derive = Laske pohjat (ortokuva, rinnevarjostus, kaltevuus, paikallinen reliefi, nDSM), korkeuskäyrät ja maastonmuodot haetuista tiedoista
help-derive-dir = Projektikansio
help-run = Hae, laske ja vie yhdellä kertaa
help-run-dir = Projektikansio
help-run-offline = Käytä vain välimuistia, ei verkkoyhteyttä
help-run-ocad = Kirjoita myös OCAD-aloituspiste kansioon `ocad/` (OCAD 12 -muoto)
help-run-pdf = Kirjoita myös `<name>.pdf`, tulostettava kartta (vain karttakohteet, ei ehdokkaita)
help-run-pdf-candidates = Kirjoita myös `<name>-candidates.pdf`, tarkistustuloste: kartta kaikkine ehdokkaineen, paikkatarkasti
help-run-training = Kirjoita myös harjoituskartta `<name>-training.omap` ja sen PDF `<name>-training.pdf`: kartta ja kaikki ehdokkaat siivottuna tulostettavaksi sellaisenaan; valitsimella --ocad myös `ocad/<name>-training.ocd`. Olemassa oleva harjoituskartta säilyy, ellet anna valitsinta --force
help-run-view = Valitsimen --training kanssa: kirjoita myös harjoituskartta ilman sitä, minkä näkymä jättää pois, tiedostoina `<name>-training-<view>.omap` ja sen PDF (valitsimella --ocad myös OCAD-tiedosto). Näkymät: `no-paths` (ei teitä, polkuja eikä portaita), `brown-only` (vain ruskeat symbolit ja kehys), `no-north-lines`, tai luettelo `no:<codes>` / `only:<codes>`; yhdistä merkillä `+`. Olemassa oleva näkymätiedosto säilyy, ellet anna valitsinta --force
help-run-pdf-scale-bar = Piirrä mittakaavajana PDF-tiedostoihin (oletuksena pois; mittakaavaluku jää otsikkolohkoon)
help-run-pdf-sources = Lähderivit PDF-tiedostoissa: `auto` tulostaa koko luettelon ja lyhentää sen vain, jos se veisi yli 5 riviä, `full` ei lyhennä koskaan, `credit-only` tulostaa vain freemapperin lähderivin (ODbL ja dl-de/by-2-0 edellyttävät silloin lähteiden mainitsemista, kun luovutat kartan eteenpäin). ATTRIBUTION.txt luettelee aina kaikki lähteet
help-select = Valitse kartta-alue selaimessa piirtämällä se tai valitsemalla paikka. Tallennus kirjoittaa tiedoston freemapper.toml ja luo tarvittaessa projektikansion
help-select-dir = Projektikansio (luodaan tallennettaessa, jos sitä ei ole)
help-select-kind = Uuden projektin karttatyyppi
help-select-title = Uuden projektin kartan otsikko
help-select-no-browser = Tulosta vain sivun osoite; älä avaa selainta
help-select-port = Portti osoitteessa 127.0.0.1 (oletus: vapaa portti)
help-select-offline = Sivu käynnistyy valinnalla "Vain välimuisti, ei verkkoa"
help-select-ocad = Sivu käynnistyy valinnalla OCAD-aloitusprojekti
help-select-pdf = Sivu käynnistyy valinnalla tulostettava PDF
help-select-pdf-candidates = Sivu käynnistyy valinnalla tarkistustuloste (kaikki ehdokkaat)
help-select-training = Sivu käynnistyy valinnalla harjoituskartta
help-select-pdf-scale-bar = Sivu käynnistyy valinnalla mittakaavajana PDF-tiedostoihin
help-select-pdf-sources = Sivu käynnistyy tällä lähderivien valinnalla PDF-tiedostoissa, kuten komennossa `run`
help-gui = Avaa työpöytäsovelluksen selaimen sijaan: valitse alue kartalta ja tee kartta. Vaatii `gui`-ominaisuudella käännetyn version
help-gui-dir = Projektikansio; kansioon, jossa ei ole freemapper.toml-tiedostoa, luodaan uusi projekti
help-find = Luettele OpenStreetMapin paikat nimelle, alueet ensin, tunnuksella komentoa init --osm varten
help-find-query = Paikan nimi, esim. "Clara-Zetkin-Schule Strausberg"
help-find-json = Tulosta osumat JSON-muodossa, samat kentät kuin MCP-työkalussa find_place
help-mcp = Tarjoa työkalut tekoälyagentille MCP:n kautta (stdin/stdout)
help-update = Asenna uudempi freemapper GitHubin julkaisuista kysyttyäsi. Lähdekoodista rakennettu versio kertoo sen sijaan, miten se päivitetään
help-update-check = Vain tarkista: poistumiskoodi 10, kun uudempi versio on olemassa, 0, kun tämä on ajan tasalla
help-update-yes = Asenna kysymättä; tarvitaan, kun syöte ei ole pääte
help-update-version = Asenna tämä versio (x.y.z) uusimman sijaan, myös vanhempi
help-update-rollback = Palaa versioon, jonka viimeisin päivitys korvasi
help-update-mode = Tallenna, mitä päivittäinen tarkistus tekee löytäessään uudemman version (oletus: notify). Toimii jokaisessa versiossa, koska se vain kirjoittaa asetuksen
help-adapters = Näytä aluesovittimet: osavaltiot ja maat, joille freemapperilla on tietolähteitä
help-adapters-list = Luettele sovittimet sekä mistä kukin tulee (sisäänrakennettu, oma kansio, projekti), sen versio, viimeisin tarkistuspäivä ja palvelimet, joita se kysyy
help-adapters-list-json = Tulosta luettelo JSON-muodossa
help-adapters-list-project = Lue myös tämän projektikansion kansion `adapters` sovittimet, kuten --adapters-from-project tekisi
help-adapters-check = Tarkista sovittimen kansio ennen käyttöä tai eteenpäin antamista: latautuisiko se, mitä sen tekijän pitäisi tietää, ja valitsimella --live vastaavatko sen palvelut. Poistumiskoodi 0: läpäisee; 1: sisältää havaintoja; 2: tarkistusta ei voitu ajaa
help-adapters-check-dir = Sovittimen kansio; sen nimi on sovittimen tunnus
help-adapters-check-live = Kysy myös sovittimen palveluilta valitsimen --bbox nimeämää suorakulmiota ja kerro, mitä kukin tuottaa. Pyynnöt pysyvät manifestin ilmoittamilla palvelimilla
help-adapters-check-bbox = Live-tarkistuksen suorakulmio asteina, muodossa minLon,minLat,maxLon,maxLat. Sen on oltava sovittimen rajojen sisällä; 150 m × 150 m riittää
help-adapters-check-json = Tulosta tulos JSON-muodossa
help-adapters-probe = Kysy jokaiselta sisäänrakennettujen adapterien mainitsemalta palvelulta kerran ja kerro, vastaako se: ok, slow, moved tai error. Poistumiskoodi on 0 myös silloin, kun palvelu epäonnistuu; tulos on vastaus
help-adapters-probe-json = Tulosta tulos JSON-muodossa
help-adapters-probe-status = Lue viime yön tila tästä tiedostosta (se saa puuttua) ja tulosta uusi tila JSON-muodossa: palvelu on poissa käytöstä kahden huonon yön jälkeen peräkkäin. Muutokset menevät vakiovirheeseen
help-adapters-allow-host = Salli sisäänrakennetulle sovittimelle yksi palvelin lisää: osavaltiolle, jonka palvelu on siirtynyt palvelimelle, jota sen sovitin ei vielä nimeä. Hylättyä osoitetta koskeva viesti kertoo palvelimen. Palvelin tarkistetaan kuten manifestin palvelin, ja freemapper yhdistää edelleen vain internetin palvelimiin
help-adapters-allow-host-adapter = Sisäänrakennetun sovittimen tunnus, kuten `adapters list` sen näyttää
help-adapters-allow-host-host = Sallittava palvelin: DNS-nimi, ei osoite, ei porttia
help-adapters-disallow-host = Peru palvelin, jonka allow-host salli
help-adapters-disallow-host-adapter = Sisäänrakennetun sovittimen tunnus
help-adapters-disallow-host-host = Peruttava palvelin
help-adapters-export = Kirjoittaa osavaltion sisäänrakennetun sovittimen muutettavaksi sovitinkansioksi: sen manifesti ja manifestin mainitsemat tiedostot kansioon `<dir>/<id>`. Kansiota ei saa olla vielä olemassa tai sen on oltava tyhjä. Muuta osoitteet sen tiedostossa `manifest.toml`, tarkista se komennolla `adapters check` ja laita se omaan sovitinkansioosi: se korvaa silloin sisäänrakennetun sovittimen varoituksen kera. Kansion poistaminen palauttaa sisäänrakennetun sovittimen
help-adapters-export-adapter = Sisäänrakennetun sovittimen tunniste sellaisena kuin `adapters list` sen näyttää
help-adapters-export-dir = Kansio, johon kansio `<id>` luodaan
help-sources = Lukea ja korjata tietolähteiden osoitteet ilman uutta julkaisua. Korjaus tulee omaan adapterikansioosi ja korvaa sisäänrakennetun osoitteen
help-sources-list = Luetteloida manifestien osoitteet polkuineen ja kunkin manifestin alkuperä. Adapterin tunnuksella vain sen osoitteet
help-sources-get = Tulostaa yksi osoite eikä mitään muuta. Poistumiskoodi 1, kun adapteri tai polku on tuntematon
help-sources-set = Korjata yksi osoite omassa adapterikansiossasi, kun koko manifesti on läpäissyt tarkistuksensa. Osoite isännällä, jota manifesti ei ilmoita, hylätään, ellet anna --add-host
help-sources-diff = Näyttää, mitä adapterikansiosi muuttaa sisäänrakennettuun manifestiin verrattuna
help-sources-check = Tarkistaa tällä tunnuksella olevan adapterisi kansio kuten `adapters check`. Poistumiskoodi 0: läpäisi; 1: löydöksiä; 2: tarkistus ei voinut käynnistyä
help-sources-schema = Tulostaa manifestin avaimet, jotka sisältävät osoitteen, valinnalla --json JSON-skeemana
help-arg-adapter = Adapterin tunnus sellaisena kuin `adapters list` sen näyttää
help-arg-path = Osoitteen polku sellaisena kuin `sources list` sen näyttää
help-sources-set-url = Uusi osoite: https, ilman kyselyä
help-sources-set-add-host = Lisätä myös uuden osoitteen isäntä manifestin ilmoittamiin isäntiin
cli-sources-no-user-dir = tällä järjestelmällä ei ole kansiota adaptereillesi; aseta FREEMAPPER_ADAPTER_DIR absoluuttiseksi poluksi
cli-sources-bad-id = { $adapter } ei ole adapterin tunnus
cli-sources-unknown-adapter = freemapper ei tunne adapteria { $adapter }; `freemapper adapters list` näyttää tunnukset
cli-sources-no-manifest = mikään tämän ohjelman manifesti ei kuvaa adapteria { $adapter }; sen osoitteet ovat koodissa
cli-sources-unknown-path-of = adapterilla { $adapter } ei ole osoitetta polussa { $path }; `freemapper sources list { $adapter }` näyttää polut
cli-sources-bad-value = uuden osoitteen on oltava https-osoite nimetyllä isännällä, ilman lainausmerkkiä, kenoviivaa, ohjausmerkkiä, käyttäjää tai porttia
cli-sources-host-not-declared = uusi osoite johtaa isännälle { $host }, jota manifesti ei ilmoita; --add-host ilmoittaa sen
cli-sources-invalid = manifesti ei läpäisisi tarkistusta tällä muutoksella, joten mitään ei kirjoitettu: { $findings }
cli-sources-set-created = Adapterin { $adapter } kansio { $folder } tehtiin sen sisäänrakennetusta manifestista; se korvaa sisäänrakennetun adapterin seuraavasta käynnistyksestä alkaen.
cli-sources-set-host-added = Isäntä { $host } on nyt ilmoitettu kohdassa [net] hosts; freemapper kysyy nyt tältä palvelimelta tälle adapterille.
cli-sources-set-next = Tarkista se komennolla `freemapper adapters check { $folder }`. Lähdemerkintä ja lisenssi pysyvät ennallaan: pidä ne oikeina, jos palvelu vaihtoi haltijaa. Käynnistä MCP-palvelin tai alueen sivu uudelleen.
cli-sources-diff-no-folder = sinulla ei ole adapterin { $adapter } kansiota ({ $folder }); ei ole mitään vertailtavaa
cli-sources-diff-none = kansiosi sisältää samat osoitteet kuin sisäänrakennettu manifesti
cli-sources-update-stored = Korjausluettelo ({ $issued }) tallennettiin; { $applied } sen korjausta koskee tätä ohjelmaa.
cli-sources-update-current = Korjausluettelo ({ $issued }) on jo tallennettu.
cli-sources-update-older = GitHubin luettelo on päivätty { $offered }, tallennettua ({ $stored }) vanhempi; tallennettu pysyy.
cli-sources-update-source-build = Tämä freemapper on käännetty lähdekoodista eikä kysy GitHubilta osoitteiden korjauksia; julkaistu ohjelma kysyy.
cli-sources-update-failed = korjausluetteloa ei saatu: { $reason }
cli-sources-update-mode-set = Korjausluettelon päivittäinen tarkistus on { $mode } (asetus tiedostossa { $path }).
cli-sources-update-removed = Tallennettu korjausluettelo poistettiin. Seuraavasta käynnistyksestä lähtien ohjelman omat osoitteet pätevät.
cli-sources-update-none = Korjausluetteloa ei ole tallennettu; `freemapper sources update` hakee sellaisen.
cli-sources-corrections-head = Korjausluettelo ({ $issued }), allekirjoitus tarkistettu, kohtia: { $count }
cli-corrections-invalid = tallennettua korjausluetteloa ei käytetä: { $reason }
cli-corrections-refused = adapterin { $adapter } korjausta kohdassa { $path } ei käytetä: { $reason }
cli-corrections-daily-stored = Uudempi osoitteiden korjausluettelo ({ $issued }) tallennettiin; { $applied } sen korjausta koskee tätä ohjelmaa.
help-sources-list-json = Tulosta luettelo JSON-muodossa
help-sources-check-live = Kysy myös sovittimen palveluilta valitsimen --bbox nimeämää suorakulmiota ja kerro, mitä kukin tuottaa. Pyynnöt pysyvät manifestin ilmoittamilla palvelimilla
help-sources-check-bbox = Live-tarkistuksen suorakulmio asteina, muodossa minLon,minLat,maxLon,maxLat. Sen on oltava sovittimen rajojen sisällä; 150 m × 150 m riittää
help-sources-check-json = Tulosta tulos JSON-muodossa
help-sources-schema-json = Tulosta tulos JSON-muodossa
help-sources-update = Hakee GitHubista allekirjoitetun osoitteiden korjausluettelon ja tallentaa sen, jotta siirtynyt palvelu toimii taas ilman uutta julkaisua. Vain pyynnöstä: mikään muu ei kysy sitä GitHubilta, ellet ota päivittäistä tarkistusta käyttöön valitsimella --mode on
help-sources-update-mode = Ottaa luettelon päivittäisen tarkistuksen käyttöön tai pois (oletus: pois) eikä tee muuta
help-sources-update-remove = Poistaa tallennetun luettelon; seuraavasta käynnistyksestä lähtien ohjelman osoitteet pätevät
help-sources-corrections = Näyttää tallennetun korjausluettelon ja sen, mitä kukin korjaus tekee tälle ohjelmalle
help-sources-corrections-json = Tulosta tulos JSON-muodossa
help-arg-adapters-from-project = Lataa myös projektikansion kansion `adapters` sovittimet. freemapper nimeää jokaisen niistä palvelimineen, joita se kysyy. Käytä projektille, johon luotat: sovitin saa freemapperin kysymään sen nimeämiä palvelimia

## The summary of a run, for the MCP server and the area page

cli-internal-error = sisäinen virhe: { $message }
cli-pdf-sources-invalid = pdf_sources on oltava auto, full tai credit-only, ei { $value }
cli-view-unknown = näkymä on no-paths, brown-only, no-north-lines, no:<codes> tai only:<codes>, ei { $value }
cli-view-empty = luettelo { $value } ei nimeä yhtään symbolikoodia
cli-view-bad-code = { $value } ei ole symbolikoodi, kuten 505 tai 501.6
cli-summary-training-view = Kirjoitettu { $map } ja { $pdf } (harjoituskartan näkymä)
cli-summary-kept-training-view = Säilytetty harjoituskartan näkymän { $view } tiedostot; anna --force uusiaksesi ne
cli-summary-training-view-failed = Harjoituskartan näkymä epäonnistui: { $error }
cli-estimate-disk-unreadable = kohteen { $path } vapaata levytilaa ei voi lukea ({ $message })
cli-summary-wrote-map = Kirjoitettu kartta { $path }
cli-summary-kept-map = Säilytetty nykyinen kartta { $path } (siinä voi olla kartoittajan työtä)
cli-summary-map-lacks-templates = Kartta ei viittaa vielä kuvapohjiin. Käynnistä putki valinnalla force korvataksesi sen; vanha säilyy tiedostona .omap.bak.
cli-summary-map-lacks-buildings = Kartalla ei ole vielä ALKIS-rakennuksia. Käynnistä putki valinnalla force lisätäksesi ne; se korvaa kartan ja säilyttää vanhan tiedostona .omap.bak.
cli-summary-map-lacks-canopies = Kartalta puuttuvat ALKIS-katokset ja autokatokset (522), jotka ovat nyt karttakohteita. Käynnistä putki valinnalla force lisätäksesi ne; se korvaa kartan ja säilyttää vanhan tiedostona .omap.bak.
cli-summary-map-light = Pohjakartta: { $joined } viivaa yhdistetty, { $left } piilotettua tai liian pientä jätetty ehdokastasoille (mitään ei siirretty)
cli-summary-map-light-kept = Ehdokastasoissa on nyt myös { $left } kohdetta tai viivan osaa, jotka tämä versio ottaa pois pohjakartalta (merkitty freemapper:generalized). Säilytetyllä kartalla ne ovat yhä, joten ne näkyvät kahdesti. Käynnistä putki valinnalla force siivotaksesi kartan; se säilyttää vanhan tiedostona .omap.bak.
cli-summary-map-old-candidates = Kartta viittaa yhä tiedostoon templates/candidates.omap; tämä ajo täytti sen kaikilla ehdokkailla. Ehdokkaita on nyt myös kahdeksana tasona, yksi tiedosto kullekin (templates/candidates-*.omap). Kartta luettelee ne force-ajon jälkeen (vanha kartta säilyy tiedostona .omap.bak), tai kartoittaja lisää ne OOM:ssa (Templates > Open template…).
cli-summary-paper-frame-kept-map = Paperikehykset kirjoitettiin pohjaksi templates/paper-frame.omap. Nykyistä karttaa ei muuteta, joten se ei viittaa pohjaan: kartoittaja avaa sen OpenOrienteering Mapperissa (Templates > Open template…), tai kartta viittaa siihen force-ajon jälkeen (vanha kartta säilyy tiedostona .omap.bak).
cli-summary-wrote-ocad = Kirjoitettu OCAD-kartta { $path } ({ $count } kohdetta)
cli-summary-kept-ocad = Säilytetty nykyinen OCAD-kartta { $path } (siinä voi olla kartoittajan työtä; force korvaa sen)
cli-summary-ocad-old-candidates = OCAD-kartta viittaa yhä tiedostoon { $path } taustakarttana; tämä ajo täytti sen kaikilla ehdokkailla. Ehdokkaita on nyt myös kahdeksana tasona, yksi tiedosto kullekin (-candidates-*.ocd). OCAD-kartta luettelee ne force-ajon jälkeen (vanha kartta säilyy tiedostona .ocd.bak), tai kartoittaja lisää ne OCADissa taustakarttoina.
cli-summary-ocad-left-out = OCAD-kartoilta jätettiin pois: { $skipped } kohdetta ja { $dropped } rappeutunutta osaa
cli-summary-ocad-symbols = Valitse OCADissa Symbol > Load Colors and Symbols From… ja valitse virallinen symbolisarja{ $kind ->
        [forest] {" "}ISOM 2017-2
        [mtbo] {" "}ISMTBOM 2022
        [schoolyard] {" "}eli IOF:n koulukarttasarja 2019
       *[other] {" "}ISSprOM 2019
    }; se korvaa paikkamerkkisymbolit numeron mukaan.
cli-summary-ocad-failed = OCAD-vienti epäonnistui: { $error }
cli-summary-pdf-without-credits = PDF ilman lähdemainintoja: ODbL ja dl-de/by-2-0 edellyttävät, että mainitset lähteet, kun luovutat kartan eteenpäin; katso ATTRIBUTION.txt
cli-summary-wrote-pdf = Kirjoitettu kartta { $path } (ilman ehdokkaita)
cli-summary-pdf-failed = PDF-vienti epäonnistui: { $error }
cli-summary-wrote-pdf-candidates = Kirjoitettu tarkistustuloste { $path } (kartta kaikkine ehdokkaineen, paikkatarkasti)
cli-summary-pdf-candidates-failed = Tarkistustulosteen vienti epäonnistui: { $error }
cli-summary-training-failed = Harjoituskartan vienti epäonnistui: { $error }
cli-summary-kept-training = Säilytetty nykyinen harjoituskartta { $path }, jotta ajo ei korvaa tulostettua tai eteenpäin annettua karttaa; poista se tai aseta force uusiaksesi sen

## The MCP server. The descriptions of the tools and parameters equal the texts in `src/mcp.rs`; a test compares them.

mcp-error-no-home = tässä järjestelmässä ei ole kotikansiota; käytä absoluuttista polkua
mcp-error-relative-path = { $path } on suhteellinen polku; käytä absoluuttista polkua tai ~-merkillä alkavaa
mcp-error-home-folder = { $path } on itse kotikansio; käytä sen sisällä olevaa kansiota, esim. ~/maps/school
mcp-error-no-project = kansiossa { $path } ei ole freemapper-projektia; käytä ensin create_project
mcp-error-unknown-kind = tuntematon karttatyyppi { $kind }; käytä arvoa "schoolyard", "sprint" tai "forest"
mcp-error-reading = luetaan { $path }: { $error }
mcp-error-one-area-source = anna täsmälleen yksi: osm_id (find_placesta) tai geojson
mcp-error-page-open = tämän projektin alueenvalintasivu on yhä auki; pyydä käyttäjää tallentamaan alue ja painamaan sivulla Valmis, käynnistä sitten putki
mcp-error-no-job = työtä { $job } ei ole; start_pipeline ja permits_for_area palauttavat tämän istunnon työtunnukset
mcp-error-job-running = { $job } on yhä käynnissä kohteelle { $path }; kerrallaan ajetaan yksi putki, koska projektit jakavat latausvälimuistin. Käynnistä tämä, kun project_status ilmoittaa tilan finished tai failed
mcp-error-page-start = sivua ei voi käynnistää: { $error }
mcp-created-project = Projekti { $path } luotu alueelle { $area } ({ $kind }, 1:{ $scale }). Seuraavaksi: estimate_download, sitten start_pipeline.
mcp-created-project-given-area = Projekti { $path } luotu annetulle alueelle ({ $kind }, 1:{ $scale }). Seuraavaksi: estimate_download, sitten start_pipeline.
mcp-page-already-open = Tämän kansion sivu on jo auki; se säilyttää asetukset, joilla se avattiin.
mcp-page-next = Pyydä käyttäjää valitsemaan alue sivulla, painamaan Tallenna ja sitten Valmis.
mcp-preview-of = Esikatselu: { $layer }
mcp-permits-next = Lupahuomautuksia tehdään. Kysy tilaa komennolla project_status tällä job_id:llä; kun työ on valmis, permits_md sisältää tiedoston permits.md tekstin. Välitä se eteenpäin vihjeenä, ei oikeudellisena neuvontana.
mcp-tool-check-update = Onko uudempi freemapper-julkaisu olemassa: sen versio, julkaisupäivä, julkaisutiedot ja latauskoko, tai että tämä on ajan tasalla. Ei asenna mitään.
mcp-tool-create-project = Luo projektikansio kartta-alueelle. Anna osm_id (find_placesta) tai GeoJSON-tiedosto. kind on schoolyard (1:1000, oletus), sprint (1:4000) tai forest (1:15000).
mcp-param-create-project-dir = Uusi projektikansio (absoluuttinen polku tai ~-merkillä alkava).
mcp-param-create-project-geojson = osm_id:n sijaan: GeoJSON-tiedosto, jossa on kartta-alueen monikulmio (EPSG:4326).
mcp-param-create-project-kind = "schoolyard" (oletus, 1:1000), "sprint" (1:4000) tai "forest" (1:15000).
mcp-param-create-project-osm-id = Kartta-alueen OSM-kohde find_placesta, esim. "way/992423119".
mcp-param-create-project-part = osm_id:n kanssa: mitä osaa käytetään, kun alue koostuu useista erillisistä osista (1 on suurin).
mcp-param-create-project-scale = Mittakaavan nimittäjä: koulunpiha 1000; sprintti 500–8000 (tavalliset 3000, 4000, 5000; oletus 4000); metsä 5000–25000 (tavalliset 7500, 10000, 15000; oletus 15000). Muu alueella oleva mittakaava hylätään, ellei accept_unusual_scale ole true.
mcp-param-create-project-accept-unusual-scale = Vahvistaa mittakaavan, joka ei ole tavallinen tälle karttatyypille (sen mittakaavan tiedostot voivat jäädä IOF-normin ulkopuolelle). Ilman vahvistusta tällainen mittakaava hylätään virheellä. Oletus false.
mcp-param-create-project-title = Kartan otsikko reunatietoja varten (oletus: kansion nimi).
mcp-tool-estimate-download = Mitä start_pipeline lataa projektille: ruudut, kukin lataus kokoineen megatavuina, onko se välimuistissa ja mahtuuko se levylle, vielä ladattavat megatavut, sekä kohdassa disk välimuistin ja projektikansion levyjen vapaa tila ja viestit siitä, mikä ei mahdu (kerro käyttäjälle).
mcp-param-estimate-download-dir = Projektikansio (absoluuttinen polku tai ~-merkillä alkava).
mcp-tool-find-place = Hae koulua, puistoa tai muuta paikkaa nimellä (OpenStreetMap Nominatim). Palauttaa enintään 5 osumaa, alueet ensin; vain osumat, joilla on has_area, voivat olla kartta-alue. Tyhjä luettelo tarkoittaa, ettei mitään löytynyt.
mcp-param-find-place-query = Koulun tai paikan nimi, esim. "Clara-Zetkin-Schule Strausberg".
mcp-tool-install-update = Asenna uusin freemapper-julkaisu tämän ohjelman päälle. Kutsu vasta, kun henkilö on suostunut, arvolla confirm true. Uusi versio tulee käyttöön, kun avustaja käynnistää freemapper-palvelimen uudelleen.
mcp-param-install-update-confirm = true, kun henkilö on suostunut asentamaan uudemman version; ilman sitä mitään ei asenneta.
mcp-tool-list-layers = Projektin tasot: kartta, kahdeksan ehdokastasoa, paperikehykset (paper-frame, vain kun aluesivulla säilytettiin kehyksiä) ja rasteripohjat, kukin tiedostoineen, onko se jo tehty ja mikä vaihe sen tekee.
mcp-param-list-layers-dir = Projektikansio (absoluuttinen polku tai ~-merkillä alkava).
mcp-tool-open-area-selector = Avaa selaimessa sivu, jolla käyttäjä piirtää kartta-alueen (suorakulmio tai monikulmio) tai valitsee paikan, näkee ruudut ja latauksen koon ja tallentaa sen; tallennus luo projektikansion tai muuttaa sen aluetta. Palauttaa käyttäjälle annettavan URL-osoitteen. Sivu pysyy käynnissä, kunnes käyttäjä painaa Valmis; uusi kutsu samalle kansiolle palauttaa saman URL-osoitteen.
mcp-param-open-area-selector-dir = Projektikansio (absoluuttinen polku tai ~-merkillä alkava); luodaan, kun käyttäjä tallentaa.
mcp-param-open-area-selector-kind = Uuden projektin karttatyyppi: "schoolyard" (oletus, 1:1000), "sprint" (1:4000) tai "forest" (1:15000).
mcp-param-open-area-selector-ocad = Ajopaneeli käynnistyy valinnalla OCAD-aloitusprojekti. Oletus false.
mcp-param-open-area-selector-offline = Ajopaneeli käynnistyy valinnalla "Vain välimuisti, ei verkkoa". Oletus false.
mcp-param-open-area-selector-open-browser = Avaa sivu myös tämän tietokoneen oletusselaimessa. Oletus true.
mcp-param-open-area-selector-pdf = Ajopaneeli käynnistyy valinnalla tulostettava PDF. Oletus false.
mcp-param-open-area-selector-pdf-candidates = Ajopaneeli käynnistyy valinnalla tarkistustuloste (kaikki ehdokkaat). Oletus false.
mcp-param-open-area-selector-pdf-scale-bar = Ajopaneeli käynnistyy valinnalla mittakaavajana PDF-tiedostoihin. Oletus false.
mcp-param-open-area-selector-pdf-sources = Lähderivit PDF-tiedostoissa, joilla paneeli käynnistyy: "auto" (oletus), "full" tai "credit-only", kuten start_pipelinessa.
mcp-param-open-area-selector-permits = Ajopaneeli käynnistyy valinnalla lupahuomautukset. Oletus false.
mcp-param-open-area-selector-scale = Uuden projektin mittakaavan nimittäjä: koulunpiha 1000; sprintti 500–8000 (tavalliset 3000, 4000, 5000; oletus 4000); metsä 5000–25000 (tavalliset 7500, 10000, 15000; oletus 15000); sivu pyytää käyttäjää vahvistamaan minkä tahansa muun mittakaavan.
mcp-param-open-area-selector-title = Uuden projektin kartan otsikko.
mcp-param-open-area-selector-training = Ajopaneeli käynnistyy valinnalla harjoituskartta. Oletus false.
mcp-tool-preview-layer = Tason PNG-esikatselu (enintään 800 px): map (viimeisimmän ajon kirjoittama kuva karttakohteista, ilman ehdokkaita) tai rasteripohja: orthophoto, hillshade, slope, relief, ndsm, tai k5 Berliinissä.
mcp-param-preview-layer-dir = Projektikansio (absoluuttinen polku tai ~-merkillä alkava).
mcp-param-preview-layer-layer = "map", "orthophoto", "hillshade", "slope", "relief", "ndsm" tai "k5" (vain Berliini).
mcp-tool-project-status = Työn tila (start_pipeline tai permits_for_area): running, finished, failed tai cancelled, viimeiset edistymisrivit, varoitukset, kirjoitetut tiedostot sekä tulos tai virhe. Valmis permits_for_area -työ sisältää myös tiedoston permits.md tekstin kentässä permits_md.
mcp-param-project-status-job-id = Työtunnus komennosta start_pipeline tai permits_for_area, esim. "job-1".
mcp-tool-permits-for-area = Tee projektin lupahuomautukset: kartta-alueen hallinnolliset yksiköt, siinä olevat suojelualueet ja kuka maata hallinnoi, sekä viranomaiset, joilta kysyä; vihje, ei oikeudellista neuvontaa. Kirjoittaa tiedostot permits.md ja permits.json kansioon. Toimii taustalla ja palauttaa job_id:n; kysy tilaa komennolla project_status, jonka vastaus sisältää työn valmistuttua tiedoston permits.md tekstin kentässä permits_md. Kerrallaan ajetaan yksi työ.
mcp-param-permits-for-area-dir = Projektikansio (absoluuttinen polku tai ~-merkillä alkava).
mcp-param-permits-for-area-offline = Lue vain aiemman ajon projektiin tallentamat tiedot ilman verkkoyhteyttä. Oletus false.
mcp-tool-start-pipeline = Lataa tiedot, laske pohjat ja kirjoita aloitusprojekti (fetch, derive, export). Toimii taustalla ja palauttaa job_id:n; kysy tilaa komennolla project_status. Kerrallaan ajetaan yksi putki. Se säilyttää olemassa olevan kartan, ellei force ole true.
mcp-param-start-pipeline-dir = Projektikansio (absoluuttinen polku tai ~-merkillä alkava).
mcp-param-start-pipeline-force = Korvaa olemassa oleva karttatiedosto ja säilytä vanha tiedostona .omap.bak. Oletus false.
mcp-param-start-pipeline-ocad = Kirjoita myös OCAD-aloituspiste kansioon ocad/ (OCAD 12 -muoto, OCADissa muokkaaville käyttäjille). Oletus false.
mcp-param-start-pipeline-offline = Käytä vain latausvälimuistia ilman verkkoyhteyttä. Oletus false.
mcp-param-start-pipeline-pdf = Kirjoita myös <name>.pdf, tulostusvalmis kartta (vain karttakohteet, ei ehdokkaita). Oletus false.
mcp-param-start-pipeline-pdf-candidates = Kirjoita myös <name>-candidates.pdf, tarkistustuloste: kartta kaikkine ehdokkaineen, paikkatarkasti (tarkista ne maastossa). Oletus false.
mcp-param-start-pipeline-pdf-scale-bar = Piirrä mittakaavajana PDF-tiedostoihin. Oletus false (saksalaisissa kartoissa sitä ei yleensä ole; mittakaavaluku jää otsikkolohkoon).
mcp-param-start-pipeline-pdf-sources = Lähderivit PDF-tiedostoissa: "auto" (oletus; koko luettelo, lyhennetään vain jos se veisi yli 5 riviä), "full" (ei lyhennetä koskaan) tai "credit-only" (vain freemapperin lähderivi; ODbL ja dl-de/by-2-0 edellyttävät silloin lähteiden mainitsemista, kun kartta luovutetaan eteenpäin). ATTRIBUTION.txt luettelee aina kaikki lähteet.
mcp-param-start-pipeline-permits = Kirjoita myös lupahuomautukset (permits.md ja permits.json) kartan jälkeen: hallinnolliset yksiköt, suojelualueet ja kuka maata hallinnoi. Epäonnistuminen siinä on varoitus, ei epäonnistunut työ. Oletus false.
mcp-param-start-pipeline-training = Kirjoita myös harjoituskartta <name>-training.omap ja sen PDF <name>-training.pdf: kartta ja kaikki ehdokkaat siivottuna tulostettavaksi sellaisenaan; arvolla ocad myös ocad/<name>-training.ocd. Olemassa oleva harjoituskartta säilyy, ellei force ole true. Oletus false.
mcp-param-start-pipeline-training-views = Arvon training kanssa: kirjoita myös harjoituskartta ilman sitä, minkä näkymä jättää pois, yksi tiedostojoukko kutakin merkintää kohden: "no-paths", "brown-only", "no-north-lines", tai luettelo, kuten "no:505,506" tai "only:101,102", yhdistettynä merkillä +. Tiedostot ovat <name>-training-<view>.omap ja sen PDF.
mcp-instructions = freemapper tekee OpenOrienteering Mapper -aloitusprojekteja suunnistuskartoille (koulunpiha 1:1000, sprintti 1:4000, metsä 1:15000) alueen { $states } virallisista paikkatiedoista ja OSM:stä. Työnkulku: find_place (hae koulu tai alue nimellä; valitse osuma, jolla on has_area) → create_project (uusi kansio, absoluuttinen polku, osm_id:llä) → estimate_download (kerro käyttäjälle, kuinka paljon ladataan) → start_pipeline (palauttaa työtunnuksen; lataus voi kestää minuutteja) → project_status (kysy tilaa muutaman sekunnin välein, kunnes tila on finished tai failed) → list_layers ja preview_layer (näytä käyttäjälle pohjat). Käyttäjä avaa sitten karttatiedoston OpenOrienteering Mapperissa. Kun mikään paikka ei sovi tai käyttäjä haluaa piirtää alueen, open_area_selector avaa selaimessa sivun, jolla käyttäjä piirtää tai valitsee alueen ja tallentaa sen (tämä luo projektin); jatka komennolla estimate_download, kun käyttäjä kertoo sen olevan tallennettu. Polkujen on oltava absoluuttisia tai alettava merkillä ~. Kerrallaan ajetaan yksi putki. permits_for_area tekee projektin lupahuomautukset (hallinnolliset yksiköt, suojelualueet, kuka maata hallinnoi; vihje, ei oikeudellista neuvontaa) työnä kuten start_pipeline. check_update kertoo, onko uudempi freemapper olemassa; install_update asentaa sen, vain arvolla confirm: true henkilön suostuttua, ja avustaja käynnistää sitten freemapper-palvelimen uudelleen.

cli-contour-interval-saved = Korkeuskäyrien väli tallennettu tiedostoon freemapper.toml: { $interval } m; derive jäljittää korkeuskäyrät sillä
cli-contour-interval-auto = Korkeuskäyrien väli tiedostossa freemapper.toml: automaattinen (karttatyypin oma; metsäkartalla 2,5 m tasaisessa maastossa ja 10 m jyrkässä)
cli-steep-slope-saved = Jyrkkyysraja tallennettu tiedostoon freemapper.toml: { $slope }°; derive etsii sillä penkereitä ja kallioita
cli-steep-slope-auto = Jyrkkyysraja tiedostossa freemapper.toml: oletus (noin 27°)
cli-face-slope-saved = Seinäraja tallennettu tiedostoon freemapper.toml: { $slope }°; derive etsii sillä kallioseinäalueita
cli-face-slope-auto = Seinäraja tiedostossa freemapper.toml: oletus (70°)
cli-green-thresholds-saved = Vihreän kynnysarvot tallennettu tiedostoon freemapper.toml: { $percent } %; derive luokittelee pistepilvet niillä
cli-green-thresholds-auto = Vihreän kynnysarvot tiedostossa freemapper.toml: oletus (20,35,50,35,56)
cli-map-language-saved = Kartan reunan kieli tallennettu tiedostoon freemapper.toml: { $language }; seuraava vienti kirjoittaa reunan sillä
cli-open-sources-on = Vain avoimia lähteitä käytetään; tallennettu tiedostoon freemapper.toml
cli-open-sources-off = Rajoitettuja lähteitä käytetään taas; tallennettu tiedostoon freemapper.toml
cli-photo-vegetation-off = Kasvillisuus ortokuvasta on pois käytöstä; tallennettu tiedostoon freemapper.toml
cli-photo-vegetation-candidates = Ortokuvasta arvioitu kasvillisuus tulee ehdokastasolle; tallennettu tiedostoon freemapper.toml
cli-photo-vegetation-training = Ortokuvasta arvioitu kasvillisuus tulee ehdokastasolle ja harjoituskartalle; tallennettu tiedostoon freemapper.toml
help-arg-contour-interval = Korkeuskäyrien väli metreinä, esim. `2.5`, tai `auto` karttatyypin omalle (metsäkartta: 5 m, 2,5 m tasaisessa, 10 m jyrkässä). Tallennetaan tiedostoon freemapper.toml; derive jäljittää korkeuskäyrät sillä
help-arg-steep-slope = Rinteen kaltevuuskulma asteina, josta alkaen maasto katsotaan jyrkäksi penkereitä ja kallioita etsittäessä, esim. `55`, tai `auto` oletukselle 27°. Nosta sitä (55 - 65) kalliolabyrinteissä ja rotkoissa, joissa lähes jokainen rinne on jyrkkä ja penkereet ja kalliot sulautuvat yhdeksi laikuksi. Tallennetaan tiedostoon freemapper.toml; derive etsii sillä penkereitä ja kallioita
help-arg-face-slope = Kaltevuuskulma asteina, josta alkaen maasto on kallioseinä (musta alue, symboli 206), esim. `75`, tai `auto` oletukselle 70°. 65 antaa enemmän ja suurempia alueita, myös jyrkille rinteille; 75 jättää vain todelliset seinät. Tallennetaan tiedostoon freemapper.toml; derive etsii sillä kallioseiniä
help-arg-map-language = Kartan reunan tekstien kieli (mittakaavarivi, lähderivit): `de` tai `en`. Ilman arvoa `init` ottaa ohjelman kielen. Tallennetaan tiedostoon freemapper.toml; seuraava vienti kirjoittaa reunan sillä
help-arg-open-sources-only = Käytä vain lähteitä, joilla ei ole julkaisurajoitusta, jotta kartan voi antaa eteenpäin: Ruotsissa ilman Byggnadia (rakennukset OpenStreetMapista) ja Ortofotoa (ei ortokuvaa), Flanderissa ilman pistepilviä. `false`: freemapper.toml
help-arg-photo-vegetation = Arvioi kasvillisuus ortokuvasta mallin avulla, vain sprinttikartoille: `candidates` vie sen ehdokastasolle, `training` myös harjoituskartalle, `off` (oletus) jättää sen pois. Tallennetaan tiedostoon freemapper.toml
help-arg-green-thresholds = Prosenttiluvut, joista alkaen pistepilvet antavat vihreää kasvillisuutta: 406, 408, 410 0,8–3 m:n kaikujen mukaan, esim. `20,35,50` (oletus), valinnaisesti perään 407:n ja 409:n arvot aluskasvillisuuden mukaan, esim. `20,35,50,35,56`; desimaalit pisteellä; `auto` antaa oletukset. Pienemmät arvot antavat enemmän vihreää. Tallennetaan tiedostoon freemapper.toml; derive luokittelee niillä
cli-content-saved = Sisältöasetus tallennettu tiedostoon freemapper.toml: { $summary }
cli-content-invalid = Sisältöasetusta ei voi lukea: { $detail }
help-arg-content = Mikä tulee suoraan kartalle: `safe` jättää jokaisen kohteen sinne, minne ajo sen sijoittaa, `balanced` (oletus) tuo kiinteistörekisterin ja rekisterien kohteet kartalle, `full` tuo kaiken kartalle. Valinta tallennetaan tiedostoon freemapper.toml
help-arg-content-set = Lähetä kohderyhmä paikkaan `map`, `candidates` tai `off`, muodossa `GROUP=PLACE`, esim. `walls=map`; voi toistaa. Ryhmät: walls, fences, hedges, slopes, stairs, trees, water-features, monuments, furniture, passages, contours, landforms, vegetation, out-of-bounds, paths, streets. Tallennetaan tiedostoon freemapper.toml
mcp-param-create-project-content = Mikä tulee suoraan kartalle: "safe", "balanced" (oletus) tai "full". Tallennetaan projektiin. balanced tuo kiinteistörekisterin ja rekisterien kohteet kartalle, full tuo kaiken.
mcp-param-create-project-content-set = Ryhmät, jotka lähetetään muualle kuin profiili sanoo, muodossa "group=place", jossa place on map, candidates tai off, esim. "walls=map". Ryhmät: walls, fences, hedges, slopes, stairs, trees, water-features, monuments, furniture, passages, contours, landforms, vegetation, out-of-bounds, paths, streets.
mcp-param-create-project-contour-interval = Korkeuskäyrien väli metreinä, esim. 2.5; 0 palaa automaattiseen valintaan (karttatyypin oma; metsäkartalla 2,5 m tasaisessa maastossa ja 10 m jyrkässä). Tallennetaan projektiin; seuraava derive jäljittää korkeuskäyrät sillä.
mcp-param-create-project-steep-slope = Rinteen kaltevuuskulma asteina, josta alkaen maasto katsotaan jyrkäksi penkereitä ja kallioita etsittäessä, esim. 55; 0 palauttaa oletuksen 27°. Nosta sitä (55 - 65) kalliolabyrinteissä ja rotkoissa, joissa lähes jokainen rinne on jyrkkä ja penkereet ja kalliot sulautuvat yhdeksi laikuksi. Tallennetaan projektiin; seuraava derive etsii sillä penkereitä ja kallioita.
mcp-param-create-project-face-slope = Kaltevuuskulma asteina, josta alkaen maasto on kallioseinä (musta alue, symboli 206), esim. 75; 0 palauttaa oletuksen 70°. 65 antaa enemmän ja suurempia alueita, myös jyrkille rinteille; 75 jättää vain todelliset seinät. Tallennetaan projektiin; seuraava derive etsii sillä kallioseiniä.
mcp-param-create-project-green-thresholds = Prosenttiluvut, joista alkaen pistepilvet antavat vihreää kasvillisuutta: 406, 408, 410 0,8–3 m:n kaikujen mukaan, esim. "20,35,50" (oletus), valinnaisesti perään 407:n ja 409:n arvot aluskasvillisuuden mukaan, esim. "20,35,50,35,56"; desimaalit pisteellä; "auto" antaa oletukset. Pienemmät arvot antavat enemmän vihreää. Tallennetaan tiedostoon freemapper.toml; derive luokittelee niillä
mcp-param-create-project-map-language = Kartan reunan tekstien kieli (mittakaavarivi, lähderivit): "de" tai "en". Ilman arvoa init ottaa ohjelman kielen. Tallennetaan tiedostoon freemapper.toml; seuraava vienti kirjoittaa reunan sillä
mcp-param-create-project-open-sources-only = Käytä vain lähteitä, joilla ei ole julkaisurajoitusta, jotta kartan voi antaa eteenpäin: Ruotsissa ilman Byggnadia (rakennukset OpenStreetMapista) ja Ortofotoa (ei ortokuvaa), Flanderissa ilman pistepilviä.
mcp-param-start-pipeline-content = Muuta ennen ajoa, mikä tulee suoraan kartalle: "safe", "balanced" tai "full". Tallennetaan projektiin. Oletus: projektin asetus, muuten balanced.
mcp-param-start-pipeline-content-set = Ryhmät, jotka lähetetään muualle kuin profiili sanoo, muodossa "group=place", jossa place on map, candidates tai off, esim. "fences=candidates". Tallennetaan projektiin.
mcp-param-start-pipeline-contour-interval = Korkeuskäyrien väli metreinä, esim. 2.5; 0 palaa automaattiseen valintaan (karttatyypin oma; metsäkartalla 2,5 m tasaisessa maastossa ja 10 m jyrkässä). Tallennetaan projektiin; seuraava derive jäljittää korkeuskäyrät sillä.
mcp-param-start-pipeline-steep-slope = Rinteen kaltevuuskulma asteina, josta alkaen maasto katsotaan jyrkäksi penkereitä ja kallioita etsittäessä, esim. 55; 0 palauttaa oletuksen 27°. Nosta sitä (55 - 65) kalliolabyrinteissä ja rotkoissa, joissa lähes jokainen rinne on jyrkkä ja penkereet ja kalliot sulautuvat yhdeksi laikuksi. Tallennetaan projektiin; seuraava derive etsii sillä penkereitä ja kallioita.
mcp-param-start-pipeline-face-slope = Kaltevuuskulma asteina, josta alkaen maasto on kallioseinä (musta alue, symboli 206), esim. 75; 0 palauttaa oletuksen 70°. 65 antaa enemmän ja suurempia alueita, myös jyrkille rinteille; 75 jättää vain todelliset seinät. Tallennetaan projektiin; seuraava derive etsii sillä kallioseiniä.
mcp-param-start-pipeline-green-thresholds = Prosenttiluvut, joista alkaen pistepilvet antavat vihreää kasvillisuutta: 406, 408, 410 0,8–3 m:n kaikujen mukaan, esim. "20,35,50" (oletus), valinnaisesti perään 407:n ja 409:n arvot aluskasvillisuuden mukaan, esim. "20,35,50,35,56"; desimaalit pisteellä; "auto" antaa oletukset. Pienemmät arvot antavat enemmän vihreää. Tallennetaan tiedostoon freemapper.toml; derive luokittelee niillä
mcp-param-start-pipeline-map-language = Kartan reunan tekstien kieli (mittakaavarivi, lähderivit): "de" tai "en". Ilman arvoa init ottaa ohjelman kielen. Tallennetaan tiedostoon freemapper.toml; seuraava vienti kirjoittaa reunan sillä
mcp-param-start-pipeline-open-sources-only = Käytä vain lähteitä, joilla ei ole julkaisurajoitusta, jotta kartan voi antaa eteenpäin: Ruotsissa ilman Byggnadia (rakennukset OpenStreetMapista) ja Ortofotoa (ei ortokuvaa), Flanderissa ilman pistepilviä.
mcp-param-photo-vegetation = Arvioi kasvillisuus ortokuvasta mallin avulla, vain sprinttikartoille: "candidates" vie sen ehdokastasolle, "training" myös harjoituskartalle, "off" jättää sen pois. Tallennetaan projektiin. Oletus: projektin asetus, muuten pois. Kysy käyttäjältä ennen kuin otat sen käyttöön.
mcp-error-content = Sisältöasetusta ei voi lukea: { $detail }

## Permit notes (`freemapper permits`, `run --permits`, ADR 0117). The ids `permits-hint-*`
## are the keys the engine stores in permits.json; `src/permits.rs` checks that every
## `permits-*` id is used. The quote "Nicht für Planungszwecke geeignet." is the BfN's own
## wording and stays German in every language.

help-permits = Kirjoita projektin lupahuomautukset (permits.md ja permits.json): hallinnolliset yksiköt, suojelualueet ja hallinnoijat, joita kartta-alue koskettaa, sekä se, keneltä lupaa yleensä pitää kysyä. Se kysyy BfN:ltä ja BKG:ltä ja, kun kartta-alueen osavaltiolla on omia avoimia palveluja, niiltä sovittimensa palvelinten kautta (luettelo oppaan luvussa 12); Nordrhein-Westfalenissa se lataa tätä varten ensimmäisellä kerralla noin 32 MB, Brandenburgissa noin 4 MB, myöhemmin vain uudemmat tiedostot. Se lukee jo välimuistissa olevan OSM-otteen; --offline käyttää aiemmin haettua
help-permits-dir = Projektikansio
help-permits-offline = Käytä vain aiemmin haettuja tietoja, ei verkkoyhteyttä
help-run-permits = Kirjoita myös lupahuomautukset (permits.md ja permits.json) kartan jälkeen; kysyy BfN:ltä, BKG:ltä ja osavaltion avoimilta palveluilta (opas, luku 12). Epäonnistuminen siinä on varoitus, ja kartta säilyy
cli-wrote-permits = Kirjoitettu lupahuomautukset { $path }
cli-summary-wrote-permits = Kirjoitettu lupahuomautukset { $path }
cli-permits-failed = lupahuomautuksia ei voitu kirjoittaa: { $error }
cli-permits-source-left-out = lupahuomautukset jättävät pois lähteen { $source }: { $reason }
cli-permits-not-read = sitä ei luettu
error-permits-stored = { $path }: { $message }; hae lupahuomautukset uudelleen verkossa
error-permits-nothing-read = yhtään lupahuomautusten lähdettä ei voitu lukea ({ $missing }); hae ne ensin verkossa
error-permits-missing-not-read = { $source }: ei luettu

cli-terrain-tiles-title = Ladattavat maastoruudut
cli-terrain-tiles-intro = Maastomallin { $source } lataaminen vaatii kirjautumisen, eikä freemapper tee sitä puolestasi. Kirjaudu kunkin alla olevan ruudun sivulla, lataa se (noin { $size } Mt) ja siirrä se kansioon { $folder }. Käynnistä sitten freemapper uudelleen.
permits-title = Lupahuomautukset
permits-disclaimer = Vihje, ei oikeudellista neuvontaa. Toimivaltaiset viranomaiset päättävät. Tietojen päivämäärän ja tarkkuuden löydät taulukosta kohdassa "Lähteet ja tietojen päivämäärä"; alueita voi puuttua tai ne voivat olla vanhentuneita (BfN: yhdistetään kerran vuodessa, "Nicht für Planungszwecke geeignet.", eli ei sovellu suunnitteluun).
permits-disclaimer-regional = Vihje, ei oikeudellista neuvontaa. Toimivaltaiset viranomaiset päättävät. Tietojen päivämäärän ja tarkkuuden löydät taulukosta kohdassa "Lähteet ja tietojen päivämäärä"; alueita voi puuttua tai ne voivat olla vanhentuneita.
permits-bfn-merge = BfN yhdistää osavaltioiden tiedot kerran vuodessa ja merkitsee ne soveltumattomiksi suunnitteluun. Osavaltion viranomaiset päättävät.
permits-created = Laadittu { $date } { $kind ->
        [schoolyard] koulunpihakartan
        [forest] metsäkartan
       *[other] sprinttikartan
    } kartta-alueelle ({ $area } ha).
permits-section-admin = Hallinnolliset yksiköt
permits-section-protected = Suojelualueet (BfN)
permits-section-osm-protected = Lisää suojelualueita OpenStreetMapista
permits-section-operators = Hallinnoijat ja omistajat OpenStreetMapin mukaan
permits-section-hints = Vihjeet
permits-section-sources = Lähteet ja tietojen päivämäärä
permits-none-admin = VG250 ei nimeä kartta-alueelle yhtään hallinnollista yksikköä.
permits-none-protected = BfN:n mukaan kartta-alueella ei ole suojelualuetta.
permits-none-osm-protected = OpenStreetMap ei nimeä kartta-alueelta suojelualuetta, jota BfN ei jo luettelisi.
permits-none-operators = OpenStreetMap ei nimeä kartta-alueelle hallinnoijaa eikä omistajaa.
permits-none-hints = Ei vihjeitä.
permits-section-not-read = Lähteen { $source } tietoja ei luettu, joten tämä osio on tyhjä, vaikka merkintöjä voisi olla.
permits-section-incomplete = Lähteen { $source } tietoja ei luettu, joten tästä osiosta voi puuttua merkintöjä.
permits-source = { $source ->
        [vg250] VG250 (BKG)
        [bfn] BfN
       *[osm] OpenStreetMap
    }
permits-source-what = { $source ->
        [vg250] BKG:n hallinnolliset alueet 1:250 000 (VG250)
        [bfn] BfN:n Saksan suojelualueet
       *[osm] OpenStreetMap, otteesta, jota freemapper säilyttää välimuistissaan
    }
permits-level = { $level ->
        [land] Osavaltio (Land)
        [kreis] Piiri (Kreis)
        [verwaltungsgemeinschaft] Amt tai Verwaltungsgemeinschaft
       *[gemeinde] Kunta (Gemeinde)
    }
permits-admin-line = { $level }: { $name }, { $share }
permits-share = { $percent } %
permits-share-below-one = < 1 %
permits-at-edge = Koskettaa reunaa (alle 0,5 % kartta-alueesta):
permits-at-edge-generalised = VG250 on yleistetty mittakaavaan 1:250 000. Yksikkö, joka vain koskettaa reunaa, voi johtua siitä.
permits-kind = { $kind ->
        [nationalpark] Kansallispuisto
        [nationales-naturmonument] Kansallinen luonnonmuistomerkki
        [naturschutzgebiet] Luonnonsuojelualue (Naturschutzgebiet)
        [ffh] FFH-alue (Natura 2000)
        [vogelschutzgebiet] Lintujensuojelualue (Natura 2000)
        [biosphaerenreservat] Biosfäärialue
        [biosphaerenreservat-zone] Biosfäärialueen vyöhyke
        [landschaftsschutzgebiet] Maisemansuojelualue (Landschaftsschutzgebiet)
       *[naturpark] Luonnonpuisto
    }
permits-protected-line = { $kind } "{ $name }", { $share }
permits-protected-date = Perustettu { $date }
permits-protected-title = Oikeudellinen peruste: { $title }
permits-protected-link = Lakiteksti: { $url }
permits-protected-site-link = Kohteen sivu (Natura 2000): { $url }
permits-protected-year = Tietojen vuosi BfN:llä: { $year }
permits-osm-line = { $kind }: { $name }, { $share } (OSM { $id })
permits-osm-protect-class = suojeluluokka { $class }
permits-quoted = "{ $text }"
permits-osm-unnamed = ilman nimeä
permits-osm-operator = Hallinnoija OSM:n mukaan: { $operator }
permits-osm-boundary-gap = Suojelualueet, jotka on kartoitettu OpenStreetMapiin relaationa `type=boundary`, voivat puuttua tästä. Tämä ei koske BfN:n ja VG250:n osia.
permits-operator-line = { $name } ({ $roles ->
        [operator] hallinnoija
        [owner] omistaja
       *[both] hallinnoija ja omistaja
    }): { $objects }
permits-column-source = Lähde
permits-column-state = Tila
permits-column-credit = Lähdemaininta ja lisenssi
permits-state-read = luettu, haettu { $date }
permits-state-read-osm = luettu, OSM-ote päivältä { $date }
permits-state-unreachable = ei tavoitettavissa ({ $reason })
permits-state-not-read = ei luettu
permits-no-credit = ei käytetty
permits-hint-city-state = Kartta-alue on Berliinissä tai Hampurissa. Siellä vastuussa on yleensä Bezirksamt (piirihallinto) tai osavaltion viranomainen. Nämä huomautukset eivät vielä määritä Bezirkiä.
permits-hint-nature-authority = { $kreisfrei ->
        [yes] Suojelualueet koskevat alempaa luonnonsuojeluviranomaista (untere Naturschutzbehörde). Tässä se on kaupunki { $kreis } itse.
        [no] Suojelualueet koskevat alempaa luonnonsuojeluviranomaista (untere Naturschutzbehörde), yleensä { $kreis }.
       *[unknown] Suojelualueet koskevat toimivaltaista alempaa luonnonsuojeluviranomaista (untere Naturschutzbehörde), yleensä Landkreisia tai kreisfreie Stadtia.
    }
permits-hint-national-park = Kansallispuistolla on omat sääntönsä. Kysy kansallispuiston hallinnolta ajoissa.
permits-hint-nsg-paths = Luonnonsuojelualueella on yleensä pysyttävä poluilla. Jos haluat juosta polkujen ulkopuolella, kysy luonnonsuojeluviranomaiselta.
permits-hint-natura2000 = FFH-alue tai lintujensuojelualue (Natura 2000) koskettaa kartta-aluetta. Tapahtumaa varten luonnonsuojeluviranomainen voi pyytää vaikutusten arviointia.
permits-hint-protected-areas-pl = Kartta-alueella on luonnonsuojelun suojelualueita tai suojelukohteita. Kansallispuiston, maisemapuiston tai luonnonsuojelualueen osalta yleensä puiston tai suojelualueen hallinto on oikea yhteyspaikka; muiden alueiden ja kohteiden osalta voivodikunnan alueellinen ympäristönsuojelun johtokunta (RDOŚ) osaa yleensä kertoa, kuka vastaa. Kysy ajoissa, kun suunnittelet tapahtumaa sinne.
permits-hint-order-office = { $amt ->
        [none] Katujen, aukioiden ja muun yleisen maan osalta vastuussa on yleensä kunnan { $gemeinde } Ordnungsamt (järjestysvirasto).
       *[other] Katujen, aukioiden ja muun yleisen maan osalta vastuussa on yleensä Ordnungsamt (järjestysvirasto): { $amt }, kunnalle { $gemeinde }.
    }
permits-hint-park-operator = Kartta-alueen puiston tai puutarhan hallinnoija OpenStreetMapin mukaan: { $operator }. Kysy heiltä ennen käyttöä.
permits-hint-school-operator = Koulun tai laitoksen hallinnoija OpenStreetMapin mukaan: { $operator }. Sen alueen osalta kysy koulun rehtorilta tai tältä taholta.
permits-section-districts = Bezirke (piirit, { $source })
permits-section-green-spaces = Viheralueet ({ $source })
permits-section-owners = Osavaltion ja liittovaltion (Bund) maa ({ $source })
permits-section-monuments = Muistomerkit ({ $source })
permits-section-protected-objects = Luonnonmuistomerkit ja muut suojellut kohteet ({ $source })
permits-none-districts = Lähteen { $source } mukaan kartta-alue ei ole missään Bezirkissä.
permits-none-green-spaces = Lähteen { $source } mukaan kartta-alueella ei ole yleistä viheraluetta.
permits-none-owners = Lähteen { $source } mukaan kartta-alueella ei ole osavaltion eikä liittovaltion (Bund) tilaa.
permits-none-monuments = Lähteen { $source } mukaan kartta-alueella ei ole suojeltua muistomerkkiä.
permits-none-protected-objects = Lähteen { $source } mukaan mikään sen sisältämistä suojelluista kohteista ei ole kartta-alueella.
permits-none-sampled = Kysytyissä pisteissä { $source } ei nimeä täällä mitään.
permits-gaps = Lähteen { $source } tiedot eivät ole täydelliset: { $gaps }.
permits-sampled = { $source } vastaa vain yksittäisille pisteille. freemapper kysyi pisteruudukosta kartan yli: osuudet ovat arvioita, ja pisteiden väliin jäävä voi puuttua.
permits-share-line = { $name }: { $share }
permits-count-line = { $name }: { $count }
permits-green-space-district = Bezirk { $district }
permits-green-space-dedication = käyttötarkoitus: { $dedication }
permits-playgrounds-none = Kartta-alueella ei ole yleistä leikkipuistoa.
permits-playgrounds-one = Kartta-alueella on yksi yleinen leikkipuisto. Sitä ei luetella erikseen.
permits-playgrounds-many = Kartta-alueella on { $count } yleistä leikkipuistoa. Niitä ei luetella yksitellen.
permits-owner-other = Muut julkiset omistajat
permits-owners-rest = Muun alueen osalta tiedot eivät nimeä omistajaa.
permits-monuments-total = Muistomerkit kokonaan tai osittain kartta-alueella: { $count }.{ $links ->
        [yes] {" "}Linkit johtavat niiden merkintöihin muistomerkkiluettelossa.
       *[no] {""}
    }
permits-monuments-links-left = { $count } merkintää lisää on vain laskettu tähän, ilman linkkiä.
permits-object-kind = { $kind ->
        [natural-monument] Luonnonmuistomerkki (Naturdenkmal)
        [protected-landscape-part] Suojeltu maisemaelementti (geschützter Landschaftsbestandteil)
        [biotope] Lailla suojeltu biotooppi (geschütztes Biotop)
        [national-park] Kansallispuisto (park narodowy)
        [park-buffer-zone] Puiston suojavyöhyke (otulina)
        [landscape-park] Maisemapuisto (park krajobrazowy)
        [nature-reserve] Luonnonsuojelualue (rezerwat przyrody)
        [protected-landscape-area] Suojeltu maisema-alue (obszar chronionego krajobrazu)
        [natura2000-habitats] Natura 2000 -alue elinympäristöille (SOO)
        [natura2000-birds] Natura 2000 -alue linnuille (OSO)
        [ecological-site] Ekologinen alue (użytek ekologiczny)
        [landscape-complex] Luonto- ja maisemakokonaisuus (zespół przyrodniczo-krajobrazowy)
        [documentation-site] Dokumentointikohde (stanowisko dokumentacyjne)
        [natural-monument-pl] Luonnonmuistomerkki (pomnik przyrody)
        [national-park-cz] Kansallispuisto (národní park, NP)
        [protected-landscape-area-cz] Suojeltu maisema-alue (chráněná krajinná oblast, CHKO)
        [national-nature-reserve] Kansallinen luonnonsuojelualue (národní přírodní rezervace, NPR)
        [national-nature-monument] Kansallinen luonnonmuistomerkki (národní přírodní památka, NPP)
        [nature-reserve-cz] Luonnonsuojelualue (přírodní rezervace, PR)
        [nature-monument-cz] Luonnonmuistomerkki (přírodní památka, PP)
        [protective-zone-cz] Suojavyöhyke (ochranné pásmo)
        [nature-zone-cz] Luonnonsuojelun vyöhyke (zóna ochrany přírody)
        [natura2000-habitats-cz] Natura 2000 -alue elinympäristöille (evropsky významná lokalita, EVL)
        [natura2000-birds-cz] Natura 2000 -alue linnuille (ptačí oblast, PO)
        [memorial-tree] Muistopuu (památný strom)
        [national-park-se] Kansallispuisto (nationalpark)
        [nature-reserve-se] Luonnonsuojelualue (naturreservat)
        [culture-reserve-se] Kulttuurireservaatti (kulturreservat)
        [nature-monument-se] Luonnonmuistomerkki (naturminne)
        [biotope-protection-se] Biotoopin suojelualue (biotopskyddsområde)
        [animal-plant-protection-se] Eläin- ja kasvisuojelualue (djur- och växtskyddsområde)
        [landscape-image-protection-se] Maisemakuvan suojelualue (landskapsbildsskyddsområde)
        [water-protection-area-se] Vesiensuojelualue (vattenskyddsområde)
        [interim-ban-se] Väliaikainen kielto (interimistiskt förbud)
        [national-park-at] Kansallispuisto (Nationalpark)
        [nature-reserve-at] Luonnonsuojelualue (Naturschutzgebiet)
        [european-protected-area-at] Euroopan suojelualue, Natura 2000 (Europaschutzgebiet)
        [landscape-protection-at] Maisemansuojelualue (Landschaftsschutzgebiet)
        [protected-landscape-part-at] Suojeltu maisemakokonaisuus (geschützter Landschaftsteil)
        [nature-park-at] Luontopuisto (Naturpark)
        [biosphere-reserve-at] Biosfääripuisto (Biosphärenpark)
        [site-of-special-scientific-interest] Site of Special Scientific Interest (SSSI)
        [other-protected-area-at] Muu suojelualue (sonstiges Schutzgebiet)
        [national-park-fr] Kansallispuisto (parc national)
        [national-nature-reserve-fr] Kansallinen luonnonsuojelualue (réserve naturelle nationale)
        [regional-nature-reserve-fr] Alueellinen luonnonsuojelualue (réserve naturelle régionale)
        [natura2000-habitats-fr] Natura 2000 -alue (luontotyypit) (site d'importance communautaire, zone spéciale de conservation)
        [natura2000-birds-fr] Natura 2000 -alue (linnut) (zone de protection spéciale)
        [znieff1-fr] ZNIEFF-alue, tyyppi I, luettelo ilman oikeudellista suojelua
        [znieff2-fr] ZNIEFF-alue, tyyppi II, luettelo ilman oikeudellista suojelua
        [biotope-order-fr] Biotoopin suojelupäätös (arrêté de protection de biotope)
        [regional-nature-park-fr] Alueellinen luonnonpuisto (parc naturel régional)
        [coastal-conservatory-fr] Conservatoire du littoral -viraston maa-alue
        [biological-reserve-fr] Biologinen suojelualue (réserve biologique)
        [state-forest-fr] Valtionmetsä (forêt domaniale)
        [public-forest-fr] Metsäjärjestelmän alainen julkinen metsä (forêt soumise au régime forestier)
        [natura2000-nl] Natura 2000 -alue (Natura 2000-gebied)
        [natura2000-dk] Natura 2000 -alue (Natura 2000-område)
        [protected-area-no] Suojelualue (verneområde)
        [natura2000-fi] Natura 2000 -alue
        [protected-area-fi] Luonnonsuojelualue tai erämaa-alue
        [natura2000-ee] Natura 2000 -alue (loodusala, linnuala)
        [protected-area-ee] Suojelualue tai luontokohde (kaitseala, hoiuala, kaitstav üksikobjekt)
        [natura2000-it] Natura 2000 -alue (ZSC, ZPS)
        [park-tn] Luonnonpuisto tai kansallispuisto (parco naturale, parco nazionale)
        [reserve-tn] Maakunnan luonnonsuojelualue (riserva naturale provinciale)
        [biotope-bz] Suojeltu biotooppi (biotopo protetto)
        [natural-monument-bz] Luonnonmuistomerkki (monumento naturale)
        [landscape-bz] Maisemansuojelualue tai -vyöhyke (tutela paesaggistica)
        [element-bz] Suojeltu maisemaelementti
        [natura2000-be] Natura 2000 -alue (Natura 2000-gebied, zone Natura 2000)
        [protected-area-be] Suojelualue (natuurreservaat, réserve naturelle)
        [national-park-ch] Sveitsin kansallispuisto (Schweizerischer Nationalpark)
        [nature-park-ch] Kansallisesti merkittävä luonnonpuisto (Naturpark)
        [federal-inventory-ch] Liittovaltion luettelon kohde (Bundesinventar)
        [game-reserve-ch] Liittovaltion metsästyskieltoalue tai lintualue (Jagdbanngebiet)
        [forest-reserve-ch] Metsäsuojelualue (Waldreservat)
        [emerald-site-ch] Smaragdialue (Smaragd-Gebiet)
        [wildlife-quiet-zone-ch] Riistan rauhoitusvyöhyke (Wildruhezone)
        [area-of-special-scientific-interest] Area of Special Scientific Interest (ASSI)
        [special-area-of-conservation] Special Area of Conservation (SAC, Natura 2000)
        [special-protection-area] Special Protection Area (SPA, Natura 2000)
        [ramsar-site] Ramsar site (wetland of international importance)
        [nature-reserve-ni] Nature reserve (NNR or NR)
       *[special-rules] Alue erityissäännöin
    }
permits-object-count = { $count } kohdetta
permits-object-citations = Oikeudelliset perusteet:
permits-source-note = { $source }: "{ $note }"
permits-hint-district-office = { $offices ->
        [hamburg] Katujen, aukioiden ja viheralueiden osalta Bezirkissä { $district } vastuussa on yleensä Bezirksamt { $district }, siellä Fachamt Management des öffentlichen Raumes (yleisen tilan hallinnon yksikkö).
       *[berlin] Katujen, aukioiden ja viheralueiden osalta Bezirkissä { $district } vastuussa ovat yleensä Bezirksamt { $district } -viraston Ordnungsamt (järjestysvirasto) ja Straßen- und Grünflächenamt (katu- ja viheralueyksikkö).
    }
permits-hint-monument-authority = { $offices ->
        [hamburg] Kartta-alueen muistomerkkien osalta vastuussa on Denkmalschutzamt Hamburg (muistomerkkien suojeluvirasto).
       *[berlin] Bezirkin { $district } muistomerkkien osalta vastuussa on Bezirksamt { $district } -viraston alempi muistomerkkiviranomainen (untere Denkmalschutzbehörde).
    }
permits-hint-monument-lower-authority = { $known ->
        [no] Tässä käytetyt tiedot eivät kerro varmasti, onko kartta-alueella suojeltuja muistomerkkejä.
       *[yes] Kartta-alueella on suojeltuja muistomerkkejä.
    } Koskettaako juoksu niitä, esimerkiksi rastilla muistomerkillä tai välillä suojellun kohteen läpi, ratkaisee alempi muistomerkkiviranomainen (untere Denkmalschutzbehörde){ $kreisfrei ->
        [yes] . Tässä se on kaupunki { $kreis } itse.
        [no] , yleensä { $kreis }{ $gemeinde ->
            [none] .
           *[other] ; joissakin osavaltioissa se on kunta { $gemeinde }.
        }
       *[unknown] {" "}(yleensä Landkreis tai kreisfreie Stadt, joissakin osavaltioissa kunta).
    }
permits-hint-nature-object-lower-authority = { $kreisfrei ->
        [yes] Kartalla olevat luonnonmuistomerkit, suojellut maisemaelementit ja suojellut biotoopit kuuluvat alemmalle luonnonsuojeluviranomaiselle (untere Naturschutzbehörde). Tässä se on kaupunki { $kreis } itse.
        [no] Kartalla olevat luonnonmuistomerkit, suojellut maisemaelementit ja suojellut biotoopit kuuluvat alemmalle luonnonsuojeluviranomaiselle (untere Naturschutzbehörde), yleensä { $kreis }.
       *[unknown] Kartalla olevat luonnonmuistomerkit, suojellut maisemaelementit ja suojellut biotoopit kuuluvat alemmalle luonnonsuojeluviranomaiselle (untere Naturschutzbehörde), yleensä Landkreisille tai kreisfreie Stadtille.
    }
permits-hint-biotope = Lailla suojeltuja biotooppeja on kartta-alueella{ $names ->
        [none] {""}
       *[other] {" "}({ $names })
    }. Kaikki, mikä voi tuhota ne tai vahingoittaa niitä merkittävästi, on kielletty (§ 30 BNatSchG). Sijoita rastit ja rastivälit niiden ulkopuolelle tai kysy alemmalta luonnonsuojeluviranomaiselta (untere Naturschutzbehörde).
permits-hint-nature-object-authority = { $offices ->
        [hamburg] Luonnonmuistomerkkien ja suojeltujen maisemaelementtien osalta Bezirkissä { $district } vastuussa on yleensä Bezirksamt { $district }.
       *[berlin] Luonnonmuistomerkkien ja suojeltujen maisemaelementtien osalta Bezirkissä { $district } vastuussa on Bezirksamt { $district } -viraston alempi luonnonsuojeluviranomainen (untere Naturschutzbehörde).
    }
permits-hint-owner-share = { $unnamed ->
        [yes] Osavaltion avoimen datan mukaan { $share } kartta-alueesta kuuluu muille julkisille omistajille.
       *[no] Osavaltion avoimen datan mukaan { $share } kartta-alueesta kuuluu omistajalle "{ $owner }".
    }
permits-hint-owners-unknown = { $rest ->
        [yes] Muun alueen omistajia ei voi selvittää avoimesta datasta. Oikeutetulla edulla (esimerkiksi järjestäjänä) voit pyytää otteen kiinteistörekisteristä (Grundbuchamt); julkisen maan osalta toimivaltainen Ordnungsamt tai puistoyksikkö auttaa.
       *[no] Näiden alueiden omistajia ei voi selvittää avoimesta datasta. Oikeutetulla edulla (esimerkiksi järjestäjänä) voit pyytää otteen kiinteistörekisteristä (Grundbuchamt); julkisen maan osalta toimivaltainen Ordnungsamt tai puistoyksikkö auttaa.
    }
permits-section-forest-units = Metsähallinto ({ $source })
permits-section-state-forest = Valtion metsä ({ $source })
permits-none-forest-units = Lähteen { $source } mukaan kartta-alue ei ole minkään metsätoimiston alueella.
permits-section-admin-units = Hallintoyksiköt ({ $source })
permits-none-admin-units = Lähteen { $source } mukaan karttaalue ei ole minkään rekisterin hallintoyksikön alueella.
permits-section-register-monuments = Kansallisen rekisterin muistomerkit ({ $source })
permits-none-register-monuments = Lähteen { $source } mukaan karttaalueen ympärillä olevassa suorakulmiossa ei ole rekisteröityä muistomerkkiä.
permits-register-monuments-total = Rekisteröidyt kohteet karttaalueen ympärillä olevassa suorakulmiossa: { $count }. Rekisteri ei anna sijaintia, joten nämä huomautukset eivät voi kertoa, missä ne ovat; se on tarkistettava kartalta.
permits-register-monuments-left = { $count } muuta on tässä vain laskettu, ilman nimiä.
permits-section-register-archaeology = Kansallisen rekisterin arkeologiset kohteet ({ $source })
permits-none-register-archaeology = Lähteen { $source } mukaan karttaalueen ympärillä olevassa suorakulmiossa ei ole rekisteröityä arkeologista kohdetta.
permits-register-archaeology-total = Rekisteröidyt arkeologiset kohteet karttaalueen ympärillä olevassa suorakulmiossa: { $count }. Rekisteri ei anna sijaintia, joten nämä huomautukset eivät voi kertoa, missä ne ovat; se on tarkistettava kartalta.
permits-register-archaeology-left = { $count } muuta on tässä vain laskettu, ilman nimiä.
permits-section-register-history = Historian muistomerkit ({ $source })
permits-none-register-history = Lähteen { $source } mukaan karttaalueen ympärillä olevassa suorakulmiossa ei ole yhtään historian muistomerkkiä.
permits-register-history-in-area = Historian muistomerkit karttaalueella: { $count }.
permits-register-history-nearby = Lisää historian muistomerkkejä karttaalueen ympärillä olevassa suorakulmiossa, mutta ei karttaalueella: { $count }.
permits-register-history-left = { $count } muuta on tässä vain laskettu, ilman nimiä.
permits-admin-unit-code = { $name } (TERYT { $code })
permits-admin-unit-code-ruian = { $name } (RÚIAN { $code })
permits-admin-unit-code-plain = { $name } ({ $code })
permits-none-state-forest = Lähteen { $source } mukaan kartta-alueella ei ole valtion metsää.
permits-forest-units-reach = Metsätoimisto vastaa alueensa metsästä. Sen alue voi kattaa myös kaupunkeja ja peltoja.
permits-state-forest-office = vastuussa: { $office }
permits-hint-forest-office = { $units ->
        [none] Kartta-alueen metsästä vastaava metsätoimisto: { $office } ({ $administration }). Kysy sieltä ajoissa, kun suunnittelet tapahtumaa metsässä.
       *[other] Kartta-alueen metsästä vastaava metsätoimisto: { $office } ({ $administration }), { $units }. Kysy sieltä ajoissa, kun suunnittelet tapahtumaa metsässä.
    }
permits-hint-forest-owner = { $office ->
        [known] Tapahtuma metsässä vaatii metsänomistajien suostumuksen. Metsätoimisto osaa yleensä kertoa, kuka metsän omistaa. Useissa osavaltioissa järjestetystä tapahtumasta metsässä on myös ilmoitettava metsäviranomaiselle tai saatava sen lupa.
       *[unknown] Tapahtuma metsässä vaatii metsänomistajien suostumuksen. Useissa osavaltioissa järjestetystä tapahtumasta metsässä on myös ilmoitettava metsäviranomaiselle tai saatava sen lupa. Nämä huomautukset eivät nimeä tässä vastuussa olevaa metsätoimistoa; osavaltion metsähallinto tai alempi metsäviranomainen osaa kertoa.
    }
permits-hint-forest-owner-pl = { $office ->
        [known] Metsässä järjestettävä tapahtuma tarvitsee yleensä metsänomistajan suostumuksen. Edellä mainittu metsäpiiri (Nadleśnictwo) osaa yleensä kertoa, kuka metsästä huolehtii. Metsä, joka ei kuulu valtion metsille, esimerkiksi yksityismetsä, ei ole näiden huomautusten tiedoissa. Metsää, joka ei kuulu valtiolle, esimerkiksi yksityis- tai kunnan metsää, valvoo metsätaloudessa starosta (starosta) (metsälaki, art. 5 ust. 1 pkt 2); kysy siellä toimistosta (starostwo powiatowe).
       *[unknown] Metsässä järjestettävä tapahtuma tarvitsee yleensä metsänomistajan suostumuksen. Nämä huomautukset eivät nimeä kartta-alueelle yhtään valtion metsien metsäpiiriä; tiedot kattavat vain valtion metsät, joten metsä voi kuulua jollekin muulle, esimerkiksi yksityiselle omistajalle. Omistaja on selvitettävä erikseen. Metsää, joka ei kuulu valtiolle, esimerkiksi yksityis- tai kunnan metsää, valvoo metsätaloudessa starosta (starosta) (metsälaki, art. 5 ust. 1 pkt 2); kysy siellä toimistosta (starostwo powiatowe).
    }
permits-hint-monument-register-pl = Kansallisen rekisterin kohteita on karttaalueen ympärillä olevassa suorakulmiossa. Niiden sijainteja ei ole tiedoissa, joten tarkista kartalta, missä ne ovat. Muistomerkkien suojelulain (ustawa o ochronie zabytków) 36 artiklan 1 momentin mukaan rekisteröidyn kohteen konservointi-, entisöinti- ja rakennustöihin tarvitaan voivodikunnan muinaismuistovirkailijan (Wojewódzki Konserwator Zabytków) lupa. 3.6.2026 alkaen kohteen ympäristön rakennustöihin, käyttötarkoituksen muutokseen, siihen kiinnitettäviin laitteisiin tai kylttiin ja muihin toimiin, jotka voisivat muuttaa sen ainesta tai ulkonäköä, tarvitaan vain ilmoitus virkailijalle (36aa artikla); virkailija voi 60 päivän kuluessa vastustaa ja vaatia silloin luvan. Laki ei mainitse juoksua tai rastia sellaisenaan; kysy virkailijan toimistosta, jos tapahtuma koskee kohdetta tai sen ympäristöä.
permits-hint-archaeology-register-pl = Kansallisen rekisterin arkeologisia kohteita on karttaalueen ympärillä olevassa suorakulmiossa. Niiden sijainteja ei ole datassa, joten tarkista kartalta, missä ne ovat. Muistomerkkien suojelulain (ustawa o ochronie zabytków) 36 artiklan 1 momentin mukaan arkeologisiin tutkimuksiin (pkt 5), kätkettyjen tai hylättyjen irtainten muinaisesineiden etsimiseen elektronisilla tai teknisillä laitteilla, kuten metallinilmaisimilla (pkt 12), sekä rekisteröidyn kohteen konservointi-, entisöinti- tai rakennustöihin (pkt 1) tarvitaan voivodikunnan muistomerkkien suojelijan (Wojewódzki Konserwator Zabytków) lupa. Etsintälupa poistuu 1.1.2027: 36b artikla sallii silloin täysi-ikäisen etsiä kiinteistön omistajan ja haltijan suostumuksella, kun etsintä on ilmoitettu etsintärekisteriin kulttuuriministeriön sovelluksella, ja 36c artikla kieltää tällaisen etsinnän muun muassa rekisteröidyillä kohteilla ja alle 10 m:n etäisyydellä niistä. Laki ei mainitse kävelyä, juoksua tai rastia sellaisenaan; kysy suojelijan toimistolta, jos tapahtuma tai maastotyö koskee rekisteröityä kohdetta.
permits-hint-history-register-pl = Historian muistomerkki (Pomnik historii) on karttaalueella tai sen lähellä; historian muistomerkkejä koskeva osa kertoo, mikä. Puolan tasavallan presidentti voi asetuksella julistaa rekisteriin merkityn kiinteän muistomerkin tai erityisen arvokkaan kulttuuripuiston Pomnik historii -kohteeksi (muistomerkkien suojelulain, ustawa o ochronie zabytków, 15 artiklan 1 momentti). Se on siis jo rekisterin tai kulttuuripuiston suojeluksessa. Rekisteriin merkityn muistomerkin töihin tarvitaan vojevodikunnan muistomerkkien suojelijan (Wojewódzki Konserwator Zabytków) lupa (36 artiklan 1 momentti); kulttuuripuistossa kiellot ja rajoitukset määrää kunnanvaltuuston päätös (16 artiklan 2 momentti, 17 artiklan 1 momentti). Laki ei mainitse kävelyä, juoksua tai rastia sellaisenaan; kysy suojelijan toimistolta, jos tapahtuma tai maastotyö koskee muistomerkkiä.
permits-hint-gmina-nature-pl = { $gmina ->
        [none] Karttaalueella on luonnonmuistomerkki (pomnik przyrody), ekologinen alue (użytek ekologiczny), luonto- ja maisemakokonaisuus (zespół przyrodniczo-krajobrazowy) tai dokumentointikohde (stanowisko dokumentacyjne). Ne perustaa gminan valtuusto päätöksellä, josta käy ilmi, kuka valvoo kohdetta ja mitkä kiellot ovat voimassa (luonnonsuojelulain 44 artikla). Laki itse ei mainitse tapahtumalle tässä mitään lupaa. Pyydä päätös ja valvojan nimi sen gminan virastosta, jonka alueella kohde sijaitsee.
       *[other] Karttaalueella on luonnonmuistomerkki (pomnik przyrody), ekologinen alue (użytek ekologiczny), luonto- ja maisemakokonaisuus (zespół przyrodniczo-krajobrazowy) tai dokumentointikohde (stanowisko dokumentacyjne). Ne perustaa gminan valtuusto päätöksellä, josta käy ilmi, kuka valvoo kohdetta ja mitkä kiellot ovat voimassa (luonnonsuojelulain 44 artikla). Laki itse ei mainitse tapahtumalle tässä mitään lupaa. Pyydä päätös ja valvojan nimi { $count ->
        [one] sen gminan ({ $gmina }) virastosta, jonka alueella kohde sijaitsee
       *[other] näiden gminojen ({ $gmina }) virastoista, kukin omalla alueellaan sijaitsevien kohteiden osalta
    }.
    }
permits-hint-gmina-roads-pl = Tapahtuma, joka haittaa liikennettä tai käyttää katua erityisellä tavalla, tarvitsee tieliikennelain 65 artiklan mukaisen luvan, joka haetaan vähintään 30 päivää etukäteen. Luvan antaa tien liikennettä ohjaava viranomainen: starosta powiatin ja gminan teillä, pormestari powiat-oikeuksilla varustetussa kaupungissa, voivodikunnan marsalkka tai GDDKiA muilla teillä (artiklat 10 ja 65b). Gminan tien pitäjä { $count ->
        [one] on gminan ({ $gmina }) wójt
       *[other] on kunkin gminan ({ $gmina }) wójt
    }, burmistrz tai prezydent miasta; tienpitäjä päättää tiealueen käytöstä (yleisistä teistä annetun lain artiklat 19 ja 40). Nämä huomautukset eivät näytä teiden luokkaa.
permits-hint-gmina-land-pl = Jos karttaalueen maa kuuluu gminalle, esimerkiksi kaupunginpuisto, tori, koulun piha tai metsä, sitä hallinnoi wójt, burmistrz tai prezydent miasta, joka edustaa gminaa (gminan itsehallintolain artiklat 30 ja 31). Pyydä suostumus { $count ->
        [one] gminan ({ $gmina }) virastolta
       *[other] gminojen ({ $gmina }) virastoilta
    } ennen käyttöä. Nämä huomautukset eivät näytä, kuka maan omistaa.
permits-hint-protected-areas-cz = Karttaalueella on suojelualueita tai luonnonsuojelun kohteita. Luonnon- ja maisemansuojelulain (laki nro 114/1992 Sb.) mukaan järjestetyt urheilu-, matkailu- ja muut yleisötapahtumat kansallispuistossa on kielletty muualla kuin luonnonsuojeluviranomaisen osoittamissa paikoissa (§ 16 odst. 1 písm. q), ja kansallispuiston suojavyöhykkeellä tällaiset massatapahtumat näiden paikkojen ja rakennettujen alueiden ulkopuolella vaativat viranomaisen suostumuksen (§ 37 odst. 3 písm. d). Kansallisella luonnonsuojelualueella on kielletty astua tai ajaa viranomaisen suostumuksella merkittyjen polkujen ulkopuolelle (§ 29 písm. d). Luonnonsuojeluviranomaisia ovat muun muassa kansallispuiston hallinto, luonnonsuojeluvirasto (AOPK ČR), alueellinen virasto (krajský úřad) ja laajennetun toimivallan kunnan virasto (§ 75 odst. 1). Muilla suojelualueilla ja suojelukohteilla on omat suojeluehtonsa. Kysy viranomaiselta ajoissa, kun suunnittelet tapahtumaa siellä.
permits-hint-monuments-cz = Karttaalueella on valtion luettelon kulttuurimuistomerkkejä tai muistomerkkialueita. Valtion muistomerkkien hoidon lain (laki nro 20/1987 Sb., § 14 odst. 1 ja 2) mukaan muistomerkin omistajan on haettava etukäteen päätös tai sitova lausunto ennen muistomerkin tai sen ympäristön kunnossapitoa, korjausta, perusparannusta tai muuta muutosta. Sama koskee muistomerkkisuojelualueella, muistomerkkivyöhykkeellä tai muistomerkin suojavyöhykkeellä olevan kiinteistön omistajaa rakentamisessa, rakennuksen muutoksessa, maastotöissä, laitteessa tai kyltissä, rakennelman purkamisessa, puiden käsittelyssä tai ylläpitotöissä. Päätöksen tekee laajennetun toimivallan kunnan virasto{ $orp ->
        [none] {""}
       *[other] {" "}({ $orp})
    }, kansallisen kulttuurimuistomerkin osalta alueellinen virasto. Laki ei mainitse kävelyä, juoksua tai rastia sellaisenaan; kysy siltä virastolta, jos tapahtuma koskee muistomerkkiä tai asettaa siihen laitteita tai kylttejä.
permits-hint-forest-owner-cz = Metsätoimintoihin tarkoitetulla maalla saa järjestää yhteiskunnallisen massatapahtuman, esimerkiksi urheilu- tai kulttuuritapahtuman, vain sen metsän omistajan kirjallisella suostumuksella, jossa tapahtuma pidetään (metsälaki, laki nro 289/1995 Sb., § 20 odst. 5). Järjestäjän on lisäksi ilmoitettava siitä kirjallisesti laajennetun toimivallan kunnan virastolle{ $orp ->
        [none] {""}
       *[other] {" "}({ $orp})
    }, tai alueelliselle virastolle, jos tapahtuma ulottuu tällaisen kunnan alueen ulkopuolelle, viimeistään 30 päivää ennen tapahtumaa. Ilmoituksessa ilmoitetaan päivämäärä ja paikka, tapahtuman henkilöstö, odotettu osallistujamäärä ja omistajien kirjalliset suostumukset (sama kohta). Nämä huomautukset eivät näytä, kuka metsän omistaa; kysy metsänomistajilta ajoissa.
permits-hint-roads-cz = Tapahtuma, joka käyttää tietä tavallisesta poikkeavalla tavalla, esimerkiksi urheilu-, kulttuuri- tai muu vastaava tapahtuma, joka voi vaarantaa liikenneturvallisuuden tai liikenteen sujuvuuden, tarvitsee toimivaltaisen tienpitoviranomaisen luvan. Se myönnetään tien omistajan ennakkosuostumuksella ja, jos liikenneturvallisuus tai liikenteen sujuvuus voi vaarantua, Tšekin tasavallan poliisin suostumuksella (tielaki, laki nro 13/1997 Sb., § 25 odst. 1 ja odst. 6 písm. d). Viranomainen on paikallisteiden osalta kunnanvirasto tai laajennetun toimivallan kunnan virasto, kun se päättää, ja toisen ja kolmannen luokan teiden osalta laajennetun toimivallan kunnan virasto (§ 40 odst. 4 ja 5). Kunnat karttaalueella: { $gmina }. Nämä huomautukset eivät näytä teiden luokkaa.
permits-hint-protected-areas-se = Karttaalueella on luonnonsuojelualueita. Ruotsin ympäristökaaren (Miljöbalken, SFS 1998:808, 7 luku) mukaan luonnonsuojelualuetta, luonnonmuistomerkkiä tai kulttuurireservaattia koskeva päätös määrää siellä voimassa olevat rajoitukset, ja ne voivat sisältää pääsykiellon koko vuodeksi tai osaksi vuotta (7 kap. 5, 9 ja 10 §). Lääninhallitus (länsstyrelsen) tai päätöksen tehnyt kunta voi myöntää poikkeuksen erityisistä syistä (7 kap. 7 §). Kansallispuistossa määräykset rajoittavat maan ja veden käyttöä (7 kap. 3 §). Eläin- ja kasvisuojelualueella määräykset voivat rajoittaa yleisön oikeutta oleskella alueella (7 kap. 12 §). Biotoopin suojelualueella on kielletty kaikki toiminta ja toimenpide, joka voi vahingoittaa luonnonympäristöä (7 kap. 11 §). Jokamiehenoikeutta (allemansrätten) käyttävän on otettava luonto huomioon (7 kap. 1 §). Kysy lääninhallitukselta tai alueen hoitajalta ajoissa, kun suunnittelet sinne tapahtumaa.
permits-hint-protected-areas-at = Karttaalueella on luonnonsuojelualueita. Itävallassa luonnonsuojelu on osavaltioiden (Länder) asia: jokaisella osavaltiolla on oma luonnonsuojelulakinsa (Naturschutzgesetz), ja suojelualueen asetus (Verordnung) määrää, mitä siellä saa tehdä. Se voi kieltää tai rajoittaa tapahtumia, merkityiltä poluilta poistumista ja moottoriajoneuvoja tai asettaa ne luonnonsuojeluviranomaisen luvan varaan. Säännöt ovat tiukimmat kansallispuistossa ja luonnonsuojelualueella. Luonnonsuojeluviranomainen on osavaltiosta riippuen piirin hallintoviranomainen (Bezirksverwaltungsbehörde) tai osavaltion hallitus (Landesregierung). Kysy siltä tai alueen hoitajalta ajoissa, jos suunnittelet siellä tapahtumaa. Nämä tiedot eivät kerro, mitkä säännöt koskevat tiettyä aluetta.
permits-hint-councils-gb = Kartta-alueen paikallisviranomaiset: { $councils }. Jos järjestät tapahtuman kunnan hallinnoimalla alueella, ota yhteyttä sen tapahtuma- tai puistopalveluun. Kysy muiden alueiden käytöstä omistajalta tai ylläpitäjältä.
permits-hint-protected-sites-ni = Kartta-alueella on luonnonsuojelualueita. Kunkin Area of Special Scientific Interest (ASSI) -alueen päätöksessä luetellaan toimet, joihin tarvitaan Northern Ireland Environment Agencyn (NIEA) suostumus (Environment (Northern Ireland) Order 2002). Special Areas of Conservation- ja Special Protection Areas -alueet ovat eurooppalaisia suojelualueita (Conservation (Natural Habitats, etc.) Regulations (Northern Ireland) 1995). Ota ajoissa yhteyttä NIEA:han, jos suunnittelet tapahtumaa alueelle, ja luonnonsuojelualueen ylläpitäjään, jos tapahtuma on sen alueella.
permits-hint-forest-ni = Kartta-alueella on metsää. Monia Pohjois-Irlannin metsiä hallinnoi Department of Agriculture, Environment and Rural Affairs (DAERA) -ministeriön Forest Service, joka myöntää luvat järjestetyille tapahtumille metsissään. Mikään avoin lähde ei näytä Forest Servicen maita, joten nämä huomautukset eivät voi kertoa, kuka metsän omistaa. Ota ajoissa yhteyttä Forest Serviceen tai omistajaan.
permits-hint-monuments-ni = Kartta-alueella on suojeltuja muinaismuistoja (scheduled monuments) tai suojeltuja rakennuksia (listed buildings). Scheduled monumentiin kohdistuvat työt, myös maaperään kajoavat, vaativat Department for Communitiesin suostumuksen (scheduled monument consent; Historic Monuments and Archaeological Objects (Northern Ireland) Order 1995). Ota ajoissa yhteyttä sen Historic Environment Divisioniin, jos tapahtumasi pystyttää kiinteitä rakenteita, kaivaa tai muuttaa maaperää muuten niiden lähellä.
permits-hint-monuments-at = Nämä tiedot eivät kerro, onko karttalueella muistomerkki: ohjelmalla ei ole Itävallasta lähdettä, jossa olisi muistomerkkien sijainti. Muistomerkkien suojelulain (Denkmalschutzgesetz, BGBl. nro 533/1923) nojalla liittovaltion muistomerkkivirasto (Bundesdenkmalamt) julkaisee luettelon suojelluista kiinteistä muistomerkeistä, järjestettynä osavaltion, kunnan ja osoitteen mukaan; luettelo ei kerro sijaintia eikä ole oikeudellisesti sitova. Suojelu on merkitty kiinteistörekisteriin. Suojellun muistomerkin tuhoaminen tai muuttaminen vaatii Bundesdenkmalamtin luvan. Kysy osavaltion Bundesdenkmalamtin alueelliselta toimistolta (Landeskonservatorat) ajoissa, jos tapahtumasi pystyttää kiinteitä rakenteita, kaivaa tai muuttaa maata muulla tavoin ja lähellä on historiallisesti arvokkaita rakennuksia, muureja tai polkuja.
permits-hint-protected-areas-fr = Karttaalueella on luonnonsuojelualueita tai luetteloita. Ranskassa suojelualueen säännöt määräytyvät sen perustaneen säädöksen mukaan. Ne voivat kieltää tai rajoittaa tapahtumia, alueelle pääsyä, moottoriajoneuvoja ja reiteiltä poikkeamista tai tehdä niistä luvanvaraisia. Tämä koskee erityisesti kansallispuistoa ja luonnonsuojelualuetta (ympäristölaki, Code de l'environnement, art. L. 331-1 ja seur. sekä L. 332-1 ja seur.) sekä aluetta, jolla on biotoopin suojelupäätös (arrêté de protection de biotope, art. R. 411-15 ja seur.). Urheilutapahtuma tai muu tapahtuma Natura 2000 -alueella tai sen lähellä voi edellyttää sen vaikutusten arviointia alueeseen (art. L. 414-4). ZNIEFF on luettelo ilman oikeudellista suojelua; se näyttää, missä arvokkaita elinympäristöjä on. Kysy huomautuksissa mainitulta alueen hoitajalta tai alueen DREAL-viranomaiselta ajoissa, jos suunnittelet tapahtumaa siellä. Nämä huomautukset eivät kerro, mitkä säännöt koskevat tiettyä aluetta.
permits-hint-forest-fr = { $public ->
        [yes] Karttaalueella on metsäjärjestelmän alainen julkinen metsä. ONF (Office national des forêts) hallinnoi valtion metsiä (forêts domaniales) sekä kuntien ja muiden julkisten yhteisöjen metsiä, jotka kuuluvat metsäjärjestelmän piiriin (metsälaki, Code forestier). Kysy ONF:n toimivaltaiselta toimistolta ajoissa, jos suunnittelet tapahtumaa siellä, ja kunnan metsän osalta myös sen mairie-viranomaiselta. Nämä huomautukset eivät näytä yksityismetsiä: kysy niiden omistajilta.
       *[other] Karttaalueella on metsää. Nämä huomautukset näyttävät vain ONF:n hallinnoimat julkiset metsät; suurin osa Ranskan metsistä on yksityisiä eikä löydy avoimesta datasta. Kysy metsän omistajilta ajoissa, jos suunnittelet tapahtumaa siellä, ja metsäjärjestelmän alaisessa metsässä myös toimivaltaiselta ONF:ltä.
    }
permits-hint-monuments-fr = Nämä tiedot näyttävät muistomerkit ja kohteet vain siltä osin kuin Géoportail de l'Urbanismen (GPU) rasitteet ulottuvat: viranomaiset ovat ladanneet ne, joten ne eivät ole täydellisiä ja voivat olla vanhentuneita, eikä muistomerkkirekisterillä (Mérimée) ole palvelua, joka antaisi sijainnit. Muistomerkki tai kohde voi siis olla karttalueella, vaikka nämä huomautukset eivät mainitse yhtään. Suojellun historiallisen muistomerkin ympärillä on ympäristövyöhyke (abords), yleensä 500 m:n säteellä; sen alueella olevan kiinteistön rakennustyöt edellyttävät Ranskan rakennusten arkkitehdin (Architecte des Bâtiments de France, ABF) suostumusta (Code du patrimoine, art. L. 632-2). Luokitelluilla ja kirjatuilla kohteilla (Code de l'environnement, art. L. 341-1 ja seur.) ja merkittävillä kulttuuriperintökohteilla (site patrimonial remarquable, Code du patrimoine, kirja VI) on omat työsäännöt. Kysy departementin arkkitehtuuri- ja kulttuuriperintöyksiköltä (UDAP) ajoissa, jos tapahtumasi pystyttää kiinteitä rakenteita, kaivaa tai muuttaa maata muulla tavalla ja lähellä on historiallisesti arvokkaita rakennuksia, muureja tai polkuja. Nämä huomautukset eivät näytä arkeologisia kohteita.
permits-hint-communes-fr = Kunnat karttaalueella: { $communes }. Pormestari päättää kunnan julkisen tilan ja kunnallisten teiden käytöstä, ja urheilutapahtuma yleisellä tiellä edellyttää tyypistä riippuen ilmoitusta tai prefektuurin lupaa (urheilulaki, Code du sport). Kysy mairie-viranomaiselta ajoissa, jos suunnittelet tapahtumaa siellä. Nämä huomautukset eivät näytä teiden luokkaa.
permits-hint-protected-areas-dk = Karttaalueella on Natura 2000 -alue. Toiminta, joka voi vahingoittaa tällaista aluetta, tapahtumat mukaan lukien, voi tarvita luvan tai vaikutusten arvioinnin Tanskan luonnonsuojelusääntöjen mukaan. Ensin kannattaa kysyä kunnalta (kommune) tai alueen hoitajalta, usein Tanskan luontovirastolta (Naturstyrelsen). Kysy ajoissa, kun suunnittelet tapahtumaa sinne. Nämä merkinnät eivät kerro, mitkä säännöt koskevat tiettyä aluetta.
permits-hint-monuments-dk = Karttaalueella on suojeltuja muinaismuistoja (fredede fortidsminder). Tanskan museolain (museumsloven) mukaan suojellun muinaismuiston ja sitä ympäröivän kaistan tilaa ei saa muuttaa ilman Slots- og Kulturstyrelsenin lupaa, ja suojaviiva rajoittaa rakentamista laajemmassa ympäristössä. Kysy virastolta tai paikalliselta museolta ajoissa, jos tapahtumasi pystyttää kiinteitä rakenteita, kaivaa tai muuttaa maastoa siellä. Suojellut rakennukset ja suojelemattomat muinaismuistot eivät kuulu näihin tietoihin.
permits-hint-forest-dk = Karttaalueella on metsää, tai OpenStreetMap ei kerro sitä. Tanskan metsillä on monta omistajaa: Naturstyrelsen valtion metsillä sekä kunnat, säätiöt ja monet yksityiset. Mikään avoin lähde ei näytä omistajia, joten nämä merkinnät eivät voi nimetä heitä. Tanskan metsälaki (skovloven) sallii kulkemisen metsässä, mutta järjestetty tapahtuma tarvitsee omistajan suostumuksen. Kysy omistajalta ajoissa, kun suunnittelet tapahtumaa sinne.
permits-hint-protected-areas-no = Kartta-alueella on suojelualue (verneområde). Norjan luonnon monimuotoisuuslain (naturmangfoldloven) mukaan jokaisella alueella on oma suojelumääräyksensä (verneforskrift), joka voi kieltää tai rajoittaa tapahtumia, ajoneuvoja, telttailua ja tulen käyttöä ja kertoo, kuka voi myöntää poikkeuksen. Useimpia alueita hallinnoi Statsforvalteren (valtion aluehallinto); joillakin on oma suojelualuelautakunta. Kysy ajoissa, kun suunnittelet tapahtumaa sinne. Vain ehdotetut alueet eivät ole mukana näissä tiedoissa.
permits-hint-monuments-no = Nämä tiedot eivät kerro, onko muinaisjäännös kartta-alueella: ohjelmalla ei ole lähdettä, josta näkyisi Norjan kulttuuriperintökohteiden sijainti. Norjan kulttuuriperintölain (kulturminneloven) mukaan ennen vuotta 1537 syntyneet arkeologiset kohteet ja yli 100 vuotta vanhat saamelaiskohteet on suojeltu suoraan laissa, ja niiden ympärillä on 5 metrin suojavyöhyke. Toimenpiteeseen, joka voi vahingoittaa niitä, tarvitaan fylkeskommunen, Sametingetin tai Riksantikvarenin (Norjan kulttuuriperintövirasto) lupa. Katso Riksantikvarenin julkista karttaa (Kulturminnesøk) ja kysy fylkeskommunelta ajoissa, jos tapahtumasi pystyttää kiinteitä rakenteita, kaivaa tai muuttaa maastoa.
permits-hint-forest-no = Kartta-alueella on metsää, tai OpenStreetMap ei osaa sanoa. Suurin osa Norjan metsistä on yksityisten omistuksessa; valtion metsiä hoitaa Statskog, ja kunnat omistavat osan. Mikään avoin lähde ei näytä omistajia, joten nämä tiedot eivät voi nimetä heitä. Ulkoilulaki (friluftsloven) sallii liikkumisen viljelemättömällä maalla, mutta järjestetty tapahtuma vaatii omistajan suostumuksen. Kysy omistajalta ajoissa, kun suunnittelet tapahtumaa sinne.
permits-hint-protected-areas-fi = Karttakuvan alueella on suojelualue: Natura 2000 -alue, luonnonsuojelualue tai erämaa-alue. Luonnonsuojelulain (luonnonsuojelulaki) mukaan kunkin alueen suojelupäätös rajoittaa, mitä alueella saa tehdä, ja Natura 2000 -aluetta mahdollisesti heikentävä hanke vaatii arvioinnin. Luonnonsuojelusta huolehtii elinvoimakeskus (ELY), ja Metsähallitus hallinnoi suurinta osaa valtion alueista. Kysy ajoissa, jos suunnittelet tapahtumaa alueelle. Nämä huomautukset eivät kerro, mitkä säännöt koskevat tiettyä aluetta.
permits-hint-monuments-fi = Karttakuvan alueella on suojeltua kulttuuriperintöä: muinaisjäännöksiä, valtakunnallisesti merkittäviä rakennettuja kulttuuriympäristöjä (RKY), maailmanperintökohteita tai suojeltuja rakennuksia. Muinaismuistolain (muinaismuistolaki) mukaan muinaisjäännökset ovat lain suojaamia, ja niiden kaivaminen, peittäminen tai muuttaminen vaatii Museoviraston (Museovirasto) luvan. Kysy virastolta, maakuntamuseolta tai kunnalta ajoissa, jos tapahtumasi pystyttää kiinteitä rakenteita, kaivaa tai muuttaa maastoa. Kunnan kaavalla suojellut rakennukset ja maakunnallinen perintö eivät ole näissä tiedoissa.
permits-hint-forest-fi = Karttakuvan alueella on metsää, tai OpenStreetMap ei osaa sanoa. Suomen metsillä on monta omistajaa: yksityiset omistavat suurimman osan, Metsähallitus hallinnoi valtion metsiä, ja yhtiöt, seurakunnat ja kunnat omistavat osan. Mikään avoin lähde ei näytä omistajia, joten nämä huomautukset eivät voi nimetä heitä. Jokamiehenoikeus (jokamiehenoikeus) sallii metsässä liikkumisen, mutta järjestetty tapahtuma tarvitsee omistajan suostumuksen. Kysy omistajalta ajoissa, jos suunnittelet tapahtumaa alueelle.
permits-hint-protected-areas-ee = Kartta-alueella on suojelualue tai suojeltu luontokohde. Luonnonsuojelulain (looduskaitseseadus) mukaan kunkin alueen suojelusäännöt (kaitse-eeskiri) rajoittavat, mitä siellä saa tehdä, ja tapahtuma suojelualueella voi vaatia ympäristöviraston (Keskkonnaamet) suostumuksen. Kysy ajoissa, jos suunnittelet siellä tapahtumaa. Nämä huomiot eivät kerro, mitkä säännöt koskevat tiettyä aluetta.
permits-hint-monuments-ee = Kartta-alueella on kulttuurimuistomerkkejä. Muinaismuistolain (muinsuskaitseseadus) mukaan muistomerkit ja niiden suojavyöhykkeet (yleensä 50 m) on suojeltu, ja kaivaminen tai rakennelmat siellä voivat vaatia museoviraston (Muinsuskaitseamet) luvan. Kysy virastolta tai kunnalta ajoissa, jos tapahtuma pystyttää kiinteitä rakennelmia, kaivaa tai muuttaa maanpintaa.
permits-hint-forest-ee = Kartta-alueella on metsää, tai OpenStreetMap ei pysty sitä kertomaan. Valtion metsää hoitaa valtion metsänhoitokeskus (RMK), muu kuuluu yksityisille ja muille; nämä huomiot eivät näytä omistajia. Jokamiehenoikeus (igaüheõigus) sallii liikkumisen aitaamattomassa metsässä, mutta järjestetty tapahtuma vaatii omistajan suostumuksen. Kysy RMK:lta tai omistajalta ajoissa.
permits-hint-municipalities-ee = Kartta-alue sijaitsee: { $municipalities }. Kysy kunnalta ajoissa, jos tapahtuma vaatii yleisötilaisuuden luvan tai käyttää katuja ja yleisiä alueita.
permits-hint-protected-areas-tn = Kartta-alueella on suojelualue: Natura 2000 -alue, puisto tai maakunnan luonnonsuojelualue. Alueella sovelletaan metsiä ja luonnonsuojelua koskevaa maakuntalakia 11/2007, ja toiminta, joka voi vahingoittaa Natura 2000 -aluetta, myös tapahtumat, voi vaatia vaikutusten arvioinnin (valutazione di incidenza). Kysy ajoissa Trenton autonomiselta maakunnalta ja puistossa myös puiston hallinnolta. Nämä tiedot eivät kerro, mitkä säännöt koskevat tiettyä aluetta.
permits-hint-monuments-tn = Kartta-alueella on suojeltua kulttuuriomaisuutta. Kulttuuriperintöä ja maisemaa koskevan lain (D.Lgs. 42/2004) mukaan suojeltuihin kohteisiin kohdistuvat työt vaativat maakunnan Soprintendenza per i beni culturali -viraston luvan. Kysy ajoissa, jos tapahtumassa pystytetään kiinteitä rakenteita, kaivetaan tai kiinnitetään jotakin.
permits-hint-forest-tn = Kartta-alueella on metsää, tai OpenStreetMap ei pysty sitä kertomaan. Trentinon metsät kuuluvat kunnille, yhteismaita hoitaville elimille (ASUC), muille yhteisöomistajille ja yksityisille; nämä tiedot eivät näytä omistajia. Järjestetty tapahtuma vaatii omistajan suostumuksen. Jos et tiedä omistajaa, kysy alueen metsäasemalta (stazione forestale).
permits-hint-municipalities-tn = Kartta-alue sijaitsee: { $municipalities }. Kysy ajoissa kunnalta (comune), jos tapahtuma tarvitsee yleisötilaisuuden luvan tai käyttää katuja ja julkisia alueita.
permits-hint-protected-areas-bz = Kartta-alueella on suojelualue tai -kohde: Natura 2000 -alue, luonnon- tai kansallispuisto, biotooppi, luonnonmuistomerkki, maisemansuojelualue tai suojeltu maisemaelementti. Maakunnan luonnonsuojelulaki (LP 6/2010) on voimassa, ja suunnitelmat ja hankkeet, jotka voivat haitata Natura 2000 -aluetta, edellyttävät vaikutusten arviointia (valutazione di incidenza, 22 artikla). Kysykää hyvissä ajoin Bolzanon autonomisen maakunnan luontovirastosta, koskeeko tämä tapahtumaanne, ja luonnonpuistossa myös puiston hallinnolta. Nämä huomautukset eivät kerro, mitä sääntöjä tietyllä alueella on.
permits-hint-monuments-bz = Kartta-alueella on suojeltuja rakennuksia tai muinaisjäännösalueita. Kulttuuriperintöä ja maisemaa koskevan lain (D.Lgs. 42/2004) mukaan suojeltuun kohteeseen kohdistuvat työt vaativat Bolzanon maakunnan museoviraston luvan. Kysykää hyvissä ajoin, jos tapahtuma pystyttää sinne kiinteitä rakenteita tai kiinnittää jotain, älkääkä kaivako muinaisjäännösalueella.
permits-hint-forest-bz = Kartta-alueella on metsää, tai OpenStreetMap ei pysty sanomaan. Etelä-Tirolin metsät kuuluvat yksityisille, kunnille, yhteismaiden hallinnoille (fraktiot) ja muille omistajille; nämä huomautukset eivät näytä heitä. Järjestetty tapahtuma tarvitsee omistajan suostumuksen, ja maakunnan metsälaki (LP 21/1996) on voimassa. Jos ette tiedä omistajaa, kysykää alueen metsäasemalta (stazione forestale).
permits-hint-municipalities-bz = Kartta-alue sijaitsee: { $municipalities }. Kysykää hyvissä ajoin kunnalta (comune), jos tapahtuma tarvitsee yleisötilaisuuden luvan tai käyttää katuja ja julkisia alueita.
permits-hint-protected-areas-be = Karttakuvan alueella on suojelualue: Natura 2000 -alue, luonnonsuojelualue tai vastaava alue. Luonnonsuojelu kuuluu kolmelle alueelle: Flanderissa Agentschap Natuur en Bos (ANB) soveltaa luontoasetusta (Natuurdecreet), Valloniassa Département de la Nature et des Forêts (DNF) soveltaa luonnonsuojelulakia ja Brysselin pääkaupunkiseudulla Bruxelles Environnement soveltaa luonnonsuojelumääräystä. Toiminta, joka voi vahingoittaa tällaista aluetta, tapahtumat mukaan lukien, voi tarvita luvan tai vaikutusten arvioinnin. Kysy alueen viranomaiselta ajoissa. Nämä huomautukset eivät näytä, mitkä säännöt koskevat tiettyä aluetta.
permits-hint-monuments-be = Karttakuvan alueella on suojeltua perintöä: muistomerkkejä, kaupunkimiljöitä, maisemia, arkeologisia kohteita tai niiden suojavyöhykkeitä. Kulttuuriperintö kuuluu kolmelle alueelle: Flanderissa Agentschap Onroerend Erfgoed soveltaa kiinteän perinnön asetusta (Onroerenderfgoeddecreet), Brysselin pääkaupunkiseudulla urban.brussels soveltaa Brysselin alueidenkäyttölakia (CoBAT) ja Valloniassa Agence wallonne du Patrimoine (AWaP) soveltaa Vallonian perintölakia. Suojellun kohteen tai sen suojavyöhykkeen töihin tarvitaan yleensä lupa. Kysy viranomaiselta ajoissa, jos tapahtumasi pystyttää siellä kiinteitä rakenteita, kaivaa tai muuttaa maaperää. Perintö, joka on vain luettelossa eikä ole suojeltu, ei ole näissä tiedoissa.
permits-hint-forest-be = Karttakuvan alueella on metsää, tai OpenStreetMap ei osaa sanoa. Belgian metsillä on monta omistajaa: yksityiset, kunnat ja alueet. Agentschap Natuur en Bos (ANB) hallinnoi Flanderin hallituksen metsää metsäasetuksen (Bosdecreet) nojalla, Département de la Nature et des Forêts (DNF) valvoo Vallonian julkisten omistajien metsää metsälain (Code forestier) nojalla ja Bruxelles Environnement hallinnoi Soignesin metsää Brysselissä. Mikään avoin lähde ei näytä yksityismetsän omistajia, joten nämä huomautukset eivät voi nimetä heitä. Järjestetty tapahtuma tarvitsee omistajan ja julkisessa metsässä sen hoitajan suostumuksen. Kysy ajoissa, jos suunnittelet sinne tapahtumaa.
permits-hint-protected-areas-nl = Karttaalueella on Natura 2000 -alue. Toimet, jotka voivat vahingoittaa sellaista aluetta, tapahtumat mukaan lukien, voivat ympäristölain (Omgevingswet) luonnonsuojelusääntöjen mukaan vaatia luvan tai vaikutusten arvioinnin. Toimivaltainen viranomainen on yleensä maakunta (provincie). Kysy ajoissa maakunnalta tai alueen hoitajalta, jos suunnittelet siellä tapahtumaa. Nämä huomautukset eivät näytä, mitkä säännöt koskevat tiettyä aluetta.
permits-hint-monuments-nl = Karttaalueella on kansallisia muistomerkkejä (rijksmonumenten) tai suojeltuja kaupunki- ja kyläkokonaisuuksia. Kansallisen muistomerkin töihin tarvitaan yleensä kunnan ympäristölupa (omgevingsvergunning), ja suojellulla kokonaisuudella (beschermd stads- of dorpsgezicht) on omat sääntönsä kunnan kaavassa. Kysy ajoissa kunnalta, jos tapahtumasi pystyttää kiinteitä rakenteita, kaivaa tai muuttaa maaperää. Maakunnan tai kunnan muistomerkit ja arkeologiset kohteet eivät ole näissä tiedoissa.
permits-hint-forest-nl = Karttaalueella on metsää, tai OpenStreetMap ei kerro sitä. Hollannin metsillä on monta omistajaa: Staatsbosbeheer, maakunnat, kunnat, luontojärjestöt kuten Natuurmonumenten ja yksityiset. Mikään avoin lähde ei näytä omistajia, joten nämä huomautukset eivät voi nimetä heitä. Kysy ajoissa metsän omistajalta ja kunnalta, jos suunnittelet siellä tapahtumaa.
permits-hint-municipalities-nl = Kunnat karttaalueella: { $municipalities }. Kunta päättää julkisen tilansa ja teidensä käytöstä, ja tapahtuma tarvitsee yleensä pormestarin tapahtumaluvan (evenementenvergunning) kunnan yleisen paikallismääräyksen (algemene plaatselijke verordening, APV) mukaan. Kysy ajoissa kunnalta, jos suunnittelet siellä tapahtumaa. Nämä huomautukset eivät näytä teiden luokkaa.
permits-hint-protected-areas-ch = Karttaalueella on luonnonsuojelun suojelualueita tai luettelokohteita. Liittovaltion luonnon- ja maisemansuojelulain (NHG, SR 451, 6 artikla) mukaan kansallisesti merkittävän kohteen ottaminen liittovaltion luetteloon osoittaa, että se ansaitsee erityisesti säilyä vahingoittumattomana ja joka tapauksessa mahdollisimman suurta varovaisuutta. Liittovaltion metsästyskieltoalueilla ja lintualueilla metsästys on kielletty (metsästyslaki, JSG, SR 922.0, 11 artikla 5 kohta); se ei ole kielto liikkua alueella. Kantonit huolehtivat siitä, että luonnonvaraiset nisäkkäät ja linnut on suojattu riittävästi häiriöiltä (JSG 7 artikla 4 kohta); riistan rauhoitusvyöhykkeellä liittovaltion viraston tiedot ilmoittavat vyöhyke kerrallaan pääsykiellon tai velvollisuuden pysyä poluilla. Kantonit voivat perustaa metsäsuojelualueita (metsälaki, WaG, SR 921.0, 20 artikla 4 kohta). Kysy ajoissa kantonin luonnonsuojeluviranomaiselta, jos suunnittelet tapahtumaa alueelle.
permits-hint-forest-ch = Karttaalueella on metsää. Kantonit huolehtivat siitä, että metsä on yleisön käytettävissä; jos metsän säilyttäminen tai muu yleinen etu, erityisesti kasvien ja luonnonvaraisten eläinten suojelu, sitä vaatii, ne rajoittavat pääsyä tietyille metsäalueille ja alistavat suuret tapahtumat metsässä luvanvaraisiksi (metsälaki, WaG, SR 921.0, 14 artikla). Kysy ajoissa kantonin metsäpalvelulta ja metsänomistajilta, jos suunnittelet tapahtumaa alueelle.
permits-hint-monuments-se = Karttaalueella on fornlämningar-kohteita tai muita kulttuurihistoriallisia jäänteitä Ruotsin muinaismuistoviraston (Riksantikvarieämbetet) rekisteristä. Ruotsin kulttuuriympäristölain (Kulturmiljölagen, SFS 1988:950) mukaan muinaisjäännös (fornlämning) on suojattu laissa (2 kap. 1 §): ilman lupaa on kiellettyä siirtää, poistaa, kaivaa, peittää tai rakentamalla, istuttamalla tai muulla tavoin muuttaa tai vahingoittaa sitä (2 kap. 6 §). Muinaisjäännökseen kuuluu alue, joka tarvitaan sen säilyttämiseen ja riittävän tilan antamiseen (fornlämningsområde, 2 kap. 2 §); sen rajoista ja luvista päättää lääninhallitus (länsstyrelsen) (2 kap. 2 § ja 12 §). Rekisteri kutsuu jäännöstä mahdolliseksi muinaisjäännökseksi, kunnes sitä on tutkittava lisää; muu kulttuurihistoriallinen jäänne ei täytä lain vaatimuksia, mutta sillä on kulttuurihistoriallista arvoa. Rekisterin laatua ei ole varmistettu: tietoja voi puuttua, ne voivat olla virheellisiä tai vanhentuneita. Kysy lääninhallitukselta ajoissa, jos tapahtumasi vaatii kaivamista, kiinteitä rakenteita tai muuten muuttaa maastoa.
permits-section-water-protection = Vedensuojelualueet ({ $source })
permits-section-forest-functions = Metsän toiminnot ja suojametsä ({ $source })
permits-none-water-protection = Lähteen { $source } mukaan kartta-alueella ei ole vedensuojelualuetta.
permits-none-forest-functions = Lähteen { $source } mukaan kartta-alueella ei ole virkistysmetsää, suojametsää, luonnonmetsää eikä suljettua metsäaluetta.
permits-water-zone = { $zone }
permits-forest-function-kind = { $kind ->
        [recreation] Virkistysmetsä (Erholungswald)
        [protected] Suojametsä (Bannwald tai Schutzwald)
        [natural] Luonnonmetsä tai ehdoton suojelualue (Naturwald, Totalreservat)
       *[closed] Suljettu metsäalue
    }
permits-hint-water-protection = { $inner ->
        [yes] Vedensuojelualueen "{ $name }" { $zone } on kartta-alueella. Vyöhykkeillä I ja II tapahtumat on yleensä suljettu pois. Kysy alemmalta vesiviranomaiselta (untere Wasserbehörde{ $authority ->
            [none] {""}
           *[other] {", "}{ $authority }
        }).
        [no] Vedensuojelualueen "{ $name }" { $zone } on kartta-alueella. Tapahtumat siellä ovat yleensä mahdollisia; alempi vesiviranomainen (untere Wasserbehörde{ $authority ->
            [none] {""}
           *[other] {", "}{ $authority }
        }) osaa kertoa, mitä asetus sallii.
       *[unknown] Vedensuojelualue "{ $name }" on kartta-alueella. Tiedot eivät kerro, mikä vyöhyke se on. Vyöhykkeillä I ja II tapahtumat on yleensä suljettu pois; kysy alemmalta vesiviranomaiselta (untere Wasserbehörde{ $authority ->
            [none] {""}
           *[other] {", "}{ $authority }
        }).
    }
permits-hint-forest-function = { $kind ->
        [recreation] Virkistysmetsää (Erholungswald) on kartta-alueella{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Tapahtumista siellä kysy metsäviranomaiselta.
        [protected] Suojametsää (Bannwald tai Schutzwald) on kartta-alueella{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Kysy metsäviranomaiselta, ennen kuin suunnittelet tapahtumaa siellä.
        [natural] Luonnonmetsää tai ehdotonta suojelualuetta on kartta-alueella{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Polulta poikkeaminen on siellä usein kielletty; älä sijoita sinne rasteja kysymättä metsäviranomaiselta.
       *[closed] Metsäalue, jolle ei saa mennä, on kartta-alueella{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Pidä se radan ulkopuolella.
    }
permits-section-roads = Luokitellut tiet OpenStreetMapin mukaan
permits-none-roads = OpenStreetMapin mukaan kartta-alueen läpi ei kulje Autobahnia eikä Bundes-, Landes-, Staats- tai Kreisstraßea.
permits-road-line = { $class ->
        [autobahn] Autobahn (moottoritie)
        [bundesstrasse] Bundesstraße (liittovaltion tie)
        [landesstrasse] Landesstraße tai Staatsstraße (osavaltion tie)
       *[kreisstrasse] Kreisstraße (piirikunnan tie)
    }: { $refs }
permits-hint-road-class = { $class ->
        [autobahn] Autobahn { $refs } kulkee kartta-alueen läpi. Rata saa ylittää sen vain siltoja tai alikulkuja pitkin.
        [bundesstrasse] Bundesstraße { $refs } kulkee kartta-alueen läpi. Sulun tai ylityksen liikenteenohjaajin määrää tieliikenneviranomainen (Straßenverkehrsbehörde); tietä ylläpitää yleensä liittovaltio osavaltion tiehallinnon kautta, suuremmissa kaupungeissa usein kaupunki.
        [landesstrasse] Landes- tai Staatsstraße { $refs } kulkee kartta-alueen läpi. Sulun tai ylityksen liikenteenohjaajin määrää tieliikenneviranomainen (Straßenverkehrsbehörde); tietä ylläpitää yleensä osavaltio, suuremmissa kaupungeissa usein kaupunki.
       *[kreisstrasse] Kreisstraße { $refs } kulkee kartta-alueen läpi. Sulun tai ylityksen liikenteenohjaajin määrää tieliikenneviranomainen (Straßenverkehrsbehörde); tietä ylläpitää yleensä Kreis, suuremmissa kaupungeissa usein kaupunki.
    }
permits-hint-state-forest = { $office ->
        [none] Osavaltion avoimen datan mukaan { $share } kartta-alueesta on omistajan "{ $owner }" valtion metsää.
       *[other] Osavaltion avoimen datan mukaan { $share } kartta-alueesta on omistajan "{ $owner }" valtion metsää. Vastuussa: { $office }.
    }


error-project-unknown-sport = Unknown sport { $sport }. Use foot or mtbo.
help-arg-sport = Orienteering sport for the new project
mcp-param-sport = "foot" (default) or "mtbo".

# `freemapper share` (`src/share/`) and its pages (`web-share/`).
cli-share-connect = Tabletissa: { $address }, koodi { $code }
cli-share-running = { $path } on jaettu. Lopeta painamalla Ctrl+C, kun kaikki on palannut tabletista.
cli-share-no-network = paikallista verkkoa ei löytynyt; yhdistä tietokone langattomaan verkkoon tai anna sen osoite valitsimella --address
cli-share-not-local = { $address } ei ole paikallisen verkon osoite; anna toinen valitsimella --address
cli-share-pending = Ei vielä projektissa: { $folder }. Seuraava `freemapper share` ottaa sen mukaan.
cli-share-waiting = Tallessa kansiossa { $folder }, mutta ei vielä projektissa: { $reason }
cli-share-did-replace = { $path }: korvattu; vanha tiedosto on { $path }.bak.
cli-share-did-put-beside = { $path }: tallennettu nimellä { $stored }, jotta tällä tietokoneella ei korvata mitään.
cli-share-did-put-unreadable-beside = { $path }: ei luettavissa karttana; tallennettu nimellä { $stored }.
cli-share-did-nothing = { $path }: on jo täällä.
cli-share-did-store = { $path }: uusi.
cli-share-objects = Kohteet: { $added } uutta, { $gone } poistunut.
cli-share-other-project = nämä tiedostot kuuluvat toiseen projektiin; jaa se projekti tietokoneella
cli-share-update-desktop = sovellus on uudempi kuin tietokoneen freemapper; päivitä freemapper
cli-share-update-app = tietokoneen freemapper on uudempi kuin sovellus; päivitä sovellus
cli-share-not-accepted = tiedostoa { $name } ei oteta vastaan; vain kartat, GPS-jäljet ja kuvat voi lähettää takaisin
cli-share-too-large = yli 1 GiB:tä ei voi lähettää takaisin kerralla
cli-share-too-many-files = yli { $count } tiedostoa ei voi lähettää takaisin kerralla
cli-share-damaged = tiedostot saapuivat vioittuneina, joten mitään ei otettu mukaan; lähetä ne uudelleen ({ $error })
cli-share-code-wrong = Väärä koodi.
share-title = freemapper – tabletti
share-heading = Projekti tablettiin ja takaisin
share-qr = QR-koodi, jossa on osoite tabletille
share-scan-heading = Skannaa
share-scan = Avaa tabletissa sovellus freemapper-transfer, napauta Scan code ja kohdista kamera koodiin.
share-type-heading = Tai kirjoita
share-type = Sovelluksessa tai ilman sitä tabletin selaimessa:
share-address = Osoite
share-code = Koodi
share-code-locked = Koodi on syötetty väärin viisi kertaa. Skannaa QR-koodi tai käynnistä freemapper share uudelleen.
share-other-network = Tabletin on oltava samassa verkossa. Jos se ei löydä mitään, oikea voi olla tietokoneen toinen verkko: käynnistä uudelleen valitsimella --address.
share-not-encrypted = Siirtoa ei ole salattu. Käytä kotiverkkoa tai omaa yhteyspistettä, ei avointa langatonta verkkoa.
share-state = Tila
share-not-connected = Yksikään tabletti ei ole vielä ottanut yhteyttä.
share-connected = Tabletti yhdistyi klo { $time }. Haettuja tiedostoja: { $count }
share-close-map = Jos korvattu kartta on auki tämän tietokoneen OpenOrienteering Mapperissa, sulje se siellä tallentamatta ja avaa uudelleen.
share-stopped = freemapper share on pysähtynyt. Käynnistä se uudelleen jatkaaksesi.
share-browser = Tämä on tapa ilman sovellusta. Sovellus freemapper-transfer vie tiedostot itse oikeaan paikkaan.
share-fetch-heading = Hae
share-fetch = Pura ZIP-tiedosto tabletin kansioon OOMapper. OpenOrienteering Mapper löytää kartan sieltä.
share-fetch-button = Hae projekti (ZIP)
share-send-heading = Lähetä takaisin
share-send = Tallenna ja sulje kartta ensin OpenOrienteering Mapperissa. Selaimesta tuleva tallennetaan tietokoneen tiedostojen viereen eikä koskaan korvaa niitä.
share-send-label = Muuttuneet tiedostot
share-send-button = Lähetä
share-sending = Lähetetään { $name } …
share-send-broken = Yhteys tietokoneeseen katkesi. Mitään ei tallennettu; yritä uudelleen.
share-code-enter = Anna tietokoneessa näkyvä kuusinumeroinen koodi:
share-code-button = Jatka
help-share = Jakaa projektin Android-tabletille paikallisessa verkossa ja ottaa muuttuneet tiedostot takaisin. Näyttää QR-koodin sovellukselle freemapper-transfer; myös tabletin selain käy
help-share-address = Kuuntele tässä paikallisen verkon osoitteessa (oletus: oletusverkon osoite)
help-share-dir = Projektikansio
help-share-no-browser = Tulosta vain sivun osoite; älä avaa selainta
