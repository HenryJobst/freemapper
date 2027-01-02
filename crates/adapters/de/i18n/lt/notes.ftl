warning-bdom-tile-unavailable = plytelės { $tile } paviršiaus modelis (bDOM) nepasiekiamas ({ $error }); ten nDSM šablono nėra
warning-bdom-unavailable = paviršiaus modelis (bDOM) nepasiekiamas ({ $error }); { $tiles } nDSM šablono nėra
warning-archive-passed-over = { $model }: archyvo nepavyko perskaityti ({ $error }); jis praleistas, o žemėlapio ploto plytelės imamos iš kitų archyvų
warning-archive-directory-kept = { $model }: archyvo nepavyko perskaityti ({ $error }); naudojamas ankstesnio paleidimo išsaugotas jo katalogas, todėl plytelės, kurią LVGL nuo tada pakeitė, nepastebėsime
warning-surface-older-than-orthophoto = paviršiaus modelis (bDOM { $surface }) senesnis už ortofoto ({ $photo }); nDSM gali trūkti naujų pastatų
progress-orthophoto-in-leaf = ortofoto skraidinta { $date }, medžiai buvo su lapais; jų lajos dengia tai, kas po jomis
progress-orthophoto-bare = ortofoto skraidinta { $date }, medžiai buvo be lapų
warning-lgln-orthophoto-kept = ortofoto (LGLN WMS): { $reason }; paliekamas išsaugotas ortofoto ir jo skrydžio data { $date }
warning-lgln-orthophoto-undated = ortofoto (LGLN WMS): skrydžio datos nėra, { $reason }
word-stac-no-image = STAC žemėlapio ploto centre nenurodo jokio vaizdo
word-stac-no-answer = STAC paieška nedavė tinkamo atsakymo ({ $error })
warning-downloadcenter-no-file = Downloadcenter neturi failo { $places }
warning-downloadcenter-no-file-empty = Downloadcenter neturi failo { $places }; { $count ->
        [one] plytelė
        [few] plytelės
       *[other] plytelių
    } { $names } liko tuščios
progress-feinkartierung-none-stored = Hamburgo Feinkartierung neišsaugotas; turėklams, sienoms, laiptams ir gatvės įrangai paleiskite `freemapper fetch` su tinklo ryšiu
progress-feinkartierung-removing = šalinamas išsaugotas Hamburgo Feinkartierung: žemėlapio plotas nebėra Hamburge
progress-feinkartierung-download = atsisiunčiamas Hamburgo Feinkartierung (gatvių erdvė ir viešoji žaluma)
progress-feinkartierung-features = { $count ->
        [one] { $count } Feinkartierung { $file } objektas
        [few] { $count } Feinkartierung { $file } objektai
       *[other] { $count } Feinkartierung { $file } objektų
    }
warning-feinkartierung-layer-kept = Feinkartierung { $file } nepasiekiamas ({ $detail }); paliekamas išsaugotas sluoksnis
warning-feinkartierung-layer-skipped = Feinkartierung { $file } nepasiekiamas ({ $detail }); sluoksnis praleistas
progress-tile-index-download = atsisiunčiamas { $product } plytelių indeksas
progress-tile-cached = talpykloje: { $tile }
progress-surface-blocks = skaitoma { $count } iš { $total } paviršiaus modelio plytelės { $tile } blokų ({ $megabytes } MB)
progress-surface-whole = paviršiaus modelio plytelė { $tile } atsisiunčiama visa: { $reason }
warning-ndsm-no-cached = plytelei { $tile } talpykloje nDSM nėra
warning-ndsm-tile-unavailable-cached = nDSM plytelė { $tile } nepasiekiama ({ $reason }); naudojamas talpykloje esantis failas
warning-ndsm-tile-unavailable-skipped = nDSM plytelė { $tile } nepasiekiama ({ $reason }); praleista
warning-file-check-failed = nepavyko patikrinti, ar { $file } vis dar aktualus ({ $reason }); naudojamas talpykloje esantis failas ir kiti šio serverio talpykloje esantys failai be patikros
warning-ldbv-no-buildings-file = plytelei { $tile } serveryje nėra pastatų failo; žemėlapyje ten gali trūkti pastatų
progress-ndsm-not-published = plytelei { $tile } nDSM taškų debesis neskelbiamas
progress-ndsm-cached = talpykloje nDSM { $tile }
warning-point-cloud-unavailable-cached = taškų debesis { $tile } nepasiekiamas ({ $reason }); naudojamas talpykloje esantis failas
warning-osm-nrw-nearest = per 100 m nuo ploto nėra Šiaurės Reino-Vestfalijos apskrities ištraukos; skaitoma artimiausia, { $district }
progress-sh-bdom-download = atsisiunčiama bDOM plytelė { $tile } ({ $megabytes } MB, { $index } iš { $total })
progress-sh-dgm-not-in-atom = DGM1 plytelės { $tile } INSPIRE ATOM kataloge nėra; atsisiunčiamas jos XYZ ({ $megabytes } MB)
progress-sh-dgm-atom-unreadable = DGM1 plytelė { $tile } iš INSPIRE ATOM katalogo neskaitoma ({ $error }); atsisiunčiamas jos XYZ ({ $megabytes } MB)
progress-sh-tile = plytelė { $tile }: { $text }
progress-sh-download-again = plytelė { $tile }: atsisiųstas failas neskaitomas ({ $message }); atsisiunčiama dar kartą
warning-sh-portal-no-date = Downloadportal nenurodo { $model } plytelės { $tile } datos
warning-sh-dgm-xyz-used = DGM1 plytelės { $tile } INSPIRE ATOM kataloge nėra; naudotas jos XYZ iš Downloadportal
warning-sh-dgm-xyz-used-unreadable = DGM1 plytelė { $tile } iš INSPIRE ATOM katalogo neskaitoma ({ $error }); naudotas jos XYZ iš Downloadportal
warning-tlbg-surveys-mixed = šio žemėlapio ploto aukščiai yra iš dviejų TLBG matavimų: { $older } plytelėms { $names }, { $newer } kitoms plytelėms; horizontalės ir nDSM jungia aukščius, išmatuotus kelerių metų skirtumu
warning-list-unreadable-kept = { $model } plytelių sąrašo nepavyko perskaityti ({ $error }); naudotas ankstesnio paleidimo išsaugotas sąrašas
warning-portal-list-unreadable-kept = Downloadportal { $model } plytelių sąrašo nepavyko perskaityti ({ $error }); naudotas ankstesnio paleidimo išsaugotas sąrašas
warning-surface-much-older = { $model } yra iš { $surface }, ortofoto iš { $flight }. nDSM gali trūkti naujesnių pastatų ir medžių.
warning-rp-list-features-unusable = { $count ->
        [one] { $count } plytelių sąrašo objektas neturi
        [few] { $count } plytelių sąrašo objektai neturi
       *[other] { $count } plytelių sąrašo objektų neturi
    } tinkamo plytelės rakto; praleista
warning-rp-list-unreadable-kept = LVermGeo RP plytelių sąrašo nepavyko perskaityti ({ $error }); naudotas ankstesnio paleidimo išsaugotas sąrašas
warning-rp-metalink-not-kept = LVermGeo RP Metalink neišsaugotas: { $error }
warning-rp-metalink-unreadable-kept = LVermGeo RP { $model } Metalink nepavyko perskaityti ({ $detail }); naudotas ankstesnio paleidimo išsaugotas
warning-rp-metalink-unreadable = LVermGeo RP { $model } Metalink nepavyko perskaityti ({ $detail }), todėl plytelės, kurioms jos plytelių sąrašas nenurodo skrydžio metų, lieka be aukščių
warning-rp-tile-without-name = { $model } plytelė { $tile }: šis 1 km kvadratas žemėlapyje aukščių neturi. LVermGeo RP plytelių sąraše (Laserbefliegung) jai { $note }, todėl failo vardas nežinomas{ $either ->
        [metalink] , o jos Metalink jai taip pat nenurodo failo
       *[none] {""}
    }
warning-rp-centre-no-date = { $model } plytelė { $tile } datos neturi: LVermGeo RP plytelių sąraše (Laserbefliegung) jai { $note }
word-rp-list-neither = nenurodyti nei skrydžio metai, nei skrydžio dienos
word-rp-list-no-days = nenurodytos skrydžio dienos
word-rp-list-no-year = nenurodyti skrydžio metai
word-rp-list-days-unreadable = nurodytos skrydžio dienos { $days }, kurių neįmanoma perskaityti
word-rp-list-disagree = nurodytos skrydžio dienos { $days } ir skrydžio metai { $year }, kurie nesutampa dėl metų
warning-hvbg-undated = metaduomenų sąraše plytelei { $tiles } nėra perskaitomo Bildflugdatum; jų projekto įrašuose skrydžio datos nėra
warning-hvbg-undated-more = metaduomenų sąraše plytelei { $tiles } ir dar { $more } nėra perskaitomo Bildflugdatum; jų projekto įrašuose skrydžio datos nėra
warning-hvbg-list-unreadable-older = naujo HVBG metaduomenų sąrašo { $name } nepavyko perskaityti ({ $detail }); naudojamas senesnis sąrašas { $older }
warning-lgln-no-date = { $model }: datos nėra ({ $error })
warning-mv-list-failed-date-kept = { $error }; išsaugotas modelis pasilieka užfiksuotą datą
warning-mv-cells-empty = { $model }: { $count ->
        [one] { $count } ląstelė Meklenburgo-Priekinės Pomeranijos plytelėse neturi
        [few] { $count } ląstelės Meklenburgo-Priekinės Pomeranijos plytelėse neturi
       *[other] { $count } ląstelių Meklenburgo-Priekinės Pomeranijos plytelėse neturi
    } aukščio
warning-mv-centre-no-date = { $model }: centrinei plytelei { $tile } datos nėra
warning-list-rows-unusable = { $model } plytelių sąrašo { $count ->
        [one] { $count } eilutė neturi
        [few] { $count } eilutės neturi
       *[other] { $count } eilučių neturi
    } tinkamo plytelės pavadinimo; praleista
warning-list-rows-undated = { $model } plytelių sąrašo { $count ->
        [one] { $count } eilutė neturi
        [few] { $count } eilutės neturi
       *[other] { $count } eilučių neturi
    } perskaitomos datos
warning-nrw-list-older = serverio { $model } plytelių sąrašas yra iš { $server }, senesnis už išsaugotąjį iš { $kept }; naudotas išsaugotasis
warning-nrw-list-no-date = plytelių sąrašas nenurodo { $model } plytelės { $tile } datos
