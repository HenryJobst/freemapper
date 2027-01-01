warning-bdom-tile-unavailable = model povrchu (bDOM) dlaždice { $tile } nie je k dispozícii ({ $error }); tam nie je podklad nDSM
warning-bdom-unavailable = model povrchu (bDOM) nie je k dispozícii ({ $error }); bez podkladu nDSM pre { $tiles }
warning-archive-passed-over = { $model }: archív sa nepodarilo prečítať ({ $error }); bol preskočený a dlaždice oblasti mapy pochádzajú z ostatných archívov
warning-archive-directory-kept = { $model }: archív sa nepodarilo prečítať ({ $error }); použije sa jeho adresár z predchádzajúceho behu, takže dlaždica, ktorú LVGL odvtedy nahradil, sa nezaznamená
warning-surface-older-than-orthophoto = model povrchu (bDOM { $surface }) je starší než ortofoto ({ $photo }); v nDSM môžu chýbať nové budovy
progress-orthophoto-in-leaf = ortofoto bolo nasnímané { $date }, keď mali stromy lístie; ich koruny zakrývajú, čo leží pod nimi
progress-orthophoto-bare = ortofoto bolo nasnímané { $date }, keď boli stromy bez lístia
warning-lgln-orthophoto-kept = ortofoto (LGLN WMS): { $reason }; uložené ortofoto a dátum jeho zhotovenia { $date } zostali zachované
warning-lgln-orthophoto-undated = ortofoto (LGLN WMS): bez dátumu zhotovenia, { $reason }
word-stac-no-image = STAC nevedie v strede oblasti mapy žiadny snímok
word-stac-no-answer = vyhľadávanie v STAC nedalo použiteľnú odpoveď ({ $error })
warning-downloadcenter-no-file = Downloadcenter nemá súbor pre { $places }
warning-downloadcenter-no-file-empty = Downloadcenter nemá súbor pre { $places }; { $count ->
        [one] dlaždica { $names } zostala prázdna
        [few] dlaždice { $names } zostali prázdne
       *[other] dlaždíc { $names } zostalo prázdnych
    }
progress-feinkartierung-none-stored = nie je uložené hamburské Feinkartierung; pre zábradlia, múry, schody a ulicový mobiliár spusti `freemapper fetch` online
progress-feinkartierung-removing = odstraňuje sa uložené hamburské Feinkartierung: oblasť mapy už nie je v Hamburgu
progress-feinkartierung-download = sťahuje sa hamburské Feinkartierung (uličný priestor a verejná zeleň)
progress-feinkartierung-features = { $count } objektov Feinkartierung { $file }
warning-feinkartierung-layer-kept = Feinkartierung { $file } nie je k dispozícii ({ $detail }); ponecháva sa uložená vrstva
warning-feinkartierung-layer-skipped = Feinkartierung { $file } nie je k dispozícii ({ $detail }); vrstva preskočená
progress-tile-index-download = sťahuje sa index dlaždíc { $product }
progress-tile-cached = vo vyrovnávacej pamäti { $tile }
progress-surface-blocks = číta sa { $count } z { $total } blokov dlaždice modelu povrchu { $tile } ({ $megabytes } MB)
progress-surface-whole = dlaždica modelu povrchu { $tile } sa sťahuje celá: { $reason }
warning-ndsm-no-cached = vo vyrovnávacej pamäti nie je nDSM pre dlaždicu { $tile }
warning-ndsm-tile-unavailable-cached = dlaždica nDSM { $tile } nie je k dispozícii ({ $reason }); používa sa súbor z vyrovnávacej pamäte
warning-ndsm-tile-unavailable-skipped = dlaždica nDSM { $tile } nie je k dispozícii ({ $reason }); preskočená
warning-file-check-failed = nepodarilo sa overiť, či je { $file } ešte aktuálny ({ $reason }); používa sa súbor z vyrovnávacej pamäte a ostatné súbory tohto servera z vyrovnávacej pamäte bez pýtania
warning-ldbv-no-buildings-file = na serveri nie je súbor budov pre dlaždicu { $tile }; na mape tam môžu chýbať budovy
progress-ndsm-not-published = pre dlaždicu { $tile } nie je zverejnené mračno bodov nDSM
progress-ndsm-cached = nDSM { $tile } vo vyrovnávacej pamäti
warning-point-cloud-unavailable-cached = mračno bodov { $tile } nie je k dispozícii ({ $reason }); používa sa súbor z vyrovnávacej pamäte
warning-osm-nrw-nearest = do 100 m od oblasti nie je výrez okresu zo Severného Porýnia-Vestfálska; číta sa najbližší, { $district }
progress-sh-bdom-download = sťahuje sa dlaždica bDOM { $tile } ({ $megabytes } MB, { $index } z { $total })
progress-sh-dgm-not-in-atom = dlaždica DGM1 { $tile } nie je v adresári INSPIRE ATOM; sťahuje sa jej XYZ ({ $megabytes } MB)
progress-sh-dgm-atom-unreadable = dlaždica DGM1 { $tile } z adresára INSPIRE ATOM sa nedá prečítať ({ $error }); sťahuje sa jej XYZ ({ $megabytes } MB)
progress-sh-tile = dlaždica { $tile }: { $text }
progress-sh-download-again = dlaždica { $tile }: stiahnutý súbor sa nedá prečítať ({ $message }); sťahuje sa ešte raz
warning-sh-portal-no-date = Downloadportal neuvádza dátum pre dlaždicu { $tile } modelu { $model }
warning-sh-dgm-xyz-used = dlaždica DGM1 { $tile } nie je v adresári INSPIRE ATOM; použil sa jej XYZ z Downloadportal
warning-sh-dgm-xyz-used-unreadable = dlaždica DGM1 { $tile } z adresára INSPIRE ATOM sa nedá prečítať ({ $error }); použil sa jej XYZ z Downloadportal
warning-tlbg-surveys-mixed = výšky tohto územia mapy pochádzajú z dvoch mapovaní TLBG: { $older } pre { $names }, { $newer } pre ostatné dlaždice; vrstevnice a nDSM spájajú výšky merané s odstupom rokov
warning-list-unreadable-kept = zoznam dlaždíc modelu { $model } sa nepodarilo prečítať ({ $error }); použil sa zoznam zachovaný z predchádzajúceho behu
warning-portal-list-unreadable-kept = zoznam dlaždíc modelu { $model } z Downloadportal sa nepodarilo prečítať ({ $error }); použil sa zoznam zachovaný z predchádzajúceho behu
warning-surface-much-older = { $model } pochádza z { $surface }, ortofoto z { $flight }. V nDSM môžu chýbať novšie budovy a stromy.
warning-rp-list-features-unusable = { $count } objektov zoznamu dlaždíc nemá použiteľný kľúč dlaždice; preskočené
warning-rp-list-unreadable-kept = zoznam dlaždíc LVermGeo RP sa nepodarilo prečítať ({ $error }); použil sa zoznam zachovaný z predchádzajúceho behu
warning-rp-metalink-not-kept = Metalink LVermGeo RP sa neuložil: { $error }
warning-rp-metalink-unreadable-kept = Metalink LVermGeo RP modelu { $model } sa nepodarilo prečítať ({ $detail }); použil sa Metalink zachovaný z predchádzajúceho behu
warning-rp-metalink-unreadable = Metalink LVermGeo RP modelu { $model } sa nepodarilo prečítať ({ $detail }), preto dlaždice, pre ktoré jeho zoznam dlaždíc neuvádza rok nasnímania, zostanú bez výšok
warning-rp-tile-without-name = dlaždica { $tile } modelu { $model }: tento štvorec 1 km nemá na mape výšky. Zoznam dlaždíc LVermGeo RP (Laserbefliegung) { $note } pre ňu, takže názov súboru nie je známy{ $either ->
        [metalink] , a ani jeho Metalink pre ňu neuvádza žiadny súbor
       *[none] {""}
    }
warning-rp-centre-no-date = dlaždica { $tile } modelu { $model } nemá dátum: zoznam dlaždíc LVermGeo RP (Laserbefliegung) { $note } pre ňu
word-rp-list-neither = neuvádza ani rok nasnímania, ani dni nasnímania
word-rp-list-no-days = neuvádza dni nasnímania
word-rp-list-no-year = neuvádza rok nasnímania
word-rp-list-days-unreadable = uvádza dni nasnímania { $days }, ktoré sa nedajú prečítať
word-rp-list-disagree = uvádza dni nasnímania { $days } a rok nasnímania { $year }, ktoré sa nezhodujú na jednom roku
warning-hvbg-undated = zoznam metadát nemá čitateľný Bildflugdatum pre dlaždicu { $tiles }; ich záznamy projektu nemajú dátum nasnímania
warning-hvbg-undated-more = zoznam metadát nemá čitateľný Bildflugdatum pre dlaždicu { $tiles } a { $more } ďalších; ich záznamy projektu nemajú dátum nasnímania
warning-hvbg-list-unreadable-older = nový zoznam metadát HVBG { $name } sa nepodarilo prečítať ({ $detail }); používa sa starší zoznam { $older }
warning-lgln-no-date = { $model }: bez dátumu ({ $error })
warning-mv-list-failed-date-kept = { $error }; uložený model si ponecháva zaznamenaný dátum
warning-mv-cells-empty = { $model }: { $count } buniek v dlaždiciach Meklenburska-Predpomoranska nemá výšku
warning-mv-centre-no-date = { $model }: bez dátumu pre strednú dlaždicu { $tile }
warning-list-rows-unusable = { $count } riadkov zoznamu dlaždíc { $model } nemá použiteľný názov dlaždice; preskočené
warning-list-rows-undated = { $count } riadkov zoznamu dlaždíc { $model } nemá čitateľný dátum
warning-nrw-list-older = zoznam dlaždíc modelu { $model } na serveri je z { $server }, starší než zachovaný z { $kept }; použil sa zachovaný
warning-nrw-list-no-date = zoznam dlaždíc neuvádza dátum pre dlaždicu { $tile } modelu { $model }
