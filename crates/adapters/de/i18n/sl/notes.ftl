warning-bdom-tile-unavailable = model površja (bDOM) za ploščico { $tile } ni na voljo ({ $error }); tam ni predloge nDSM
warning-bdom-unavailable = model površja (bDOM) ni na voljo ({ $error }); ni predloge nDSM za { $tiles }
warning-archive-passed-over = { $model }: arhiva ni bilo mogoče prebrati ({ $error }); preskočen je, ploščice območja karte pa prihajajo iz drugih arhivov
warning-archive-directory-kept = { $model }: arhiva ni bilo mogoče prebrati ({ $error }); uporabljen je njegov imenik iz prejšnjega zagona, zato se ploščica, ki jo je LVGL med tem zamenjal, ne opazi
warning-surface-older-than-orthophoto = model površja (bDOM { $surface }) je starejši od ortofota ({ $photo }); novih stavb v nDSM morda ni
progress-orthophoto-in-leaf = ortofoto je bil posnet { $date }, ko so imela drevesa listje; njihove krošnje prekrivajo, kar leži pod njimi
progress-orthophoto-bare = ortofoto je bil posnet { $date }, ko so bila drevesa brez listja
warning-lgln-orthophoto-kept = ortofoto (LGLN WMS): { $reason }; ohranjen je shranjeni ortofoto in njegov datum preleta { $date }
warning-lgln-orthophoto-undated = ortofoto (LGLN WMS): brez datuma preleta, { $reason }
word-stac-no-image = STAC v središču območja karte ne navaja nobene slike
word-stac-no-answer = iskanje STAC ni dalo uporabnega odgovora ({ $error })
warning-downloadcenter-no-file = Downloadcenter nima datoteke za { $places }
warning-downloadcenter-no-file-empty = Downloadcenter nima datoteke za { $places }; { $count ->
        [one] ploščica { $names } je ostala prazna
        [two] ploščici { $names } sta ostali prazni
       *[other] ploščice { $names } so ostale prazne
    }
progress-feinkartierung-none-stored = hamburška Feinkartierung ni shranjena; za ograje, zidove, stopnice in ulično pohištvo zaženi `freemapper fetch` z omrežjem
progress-feinkartierung-removing = odstranjujem shranjeno hamburško Feinkartierung: območje karte ni več v Hamburgu
progress-feinkartierung-download = prenašam hamburško Feinkartierung (cestni prostor in javno zelenje)
progress-feinkartierung-features = Feinkartierung { $file }: objektov { $count }
warning-feinkartierung-layer-kept = Feinkartierung { $file } ni na voljo ({ $detail }); ohranjen je shranjeni sloj
warning-feinkartierung-layer-skipped = Feinkartierung { $file } ni na voljo ({ $detail }); sloj preskočen
progress-tile-index-download = prenašam kazalo ploščic { $product }
progress-tile-cached = v predpomnilniku: { $tile }
progress-surface-blocks = berem { $count } od { $total } blokov ploščice modela površja { $tile } ({ $megabytes } MB)
progress-surface-whole = ploščica modela površja { $tile } se prenese v celoti: { $reason }
warning-ndsm-no-cached = za ploščico { $tile } ni predpomnjenega nDSM
warning-ndsm-tile-unavailable-cached = ploščica nDSM { $tile } ni na voljo ({ $reason }); uporabljam predpomnjeno datoteko
warning-ndsm-tile-unavailable-skipped = ploščica nDSM { $tile } ni na voljo ({ $reason }); preskočena
warning-file-check-failed = ni bilo mogoče preveriti, ali je { $file } še aktualna ({ $reason }); uporabljam predpomnjeno datoteko in druge predpomnjene datoteke tega strežnika brez vprašanja
warning-ldbv-no-buildings-file = na strežniku ni datoteke stavb za ploščico { $tile }; karti tam morda manjkajo stavbe
progress-ndsm-not-published = za ploščico { $tile } ni objavljenega oblaka točk nDSM
progress-ndsm-cached = predpomnjen nDSM { $tile }
warning-point-cloud-unavailable-cached = oblak točk { $tile } ni na voljo ({ $reason }); uporabljam predpomnjeno datoteko
warning-osm-nrw-nearest = v 100 m od območja ni izvlečka okraja Severnega Porenja-Vestfalije; berem najbližjega, { $district }
progress-sh-bdom-download = prenašam ploščico bDOM { $tile } ({ $megabytes } MB, { $index } od { $total })
progress-sh-dgm-not-in-atom = ploščice DGM1 { $tile } ni v imeniku INSPIRE ATOM; prenašam njen XYZ ({ $megabytes } MB)
progress-sh-dgm-atom-unreadable = ploščica DGM1 { $tile } iz imenika INSPIRE ATOM ni berljiva ({ $error }); prenašam njen XYZ ({ $megabytes } MB)
progress-sh-tile = ploščica { $tile }: { $text }
progress-sh-download-again = ploščica { $tile }: prenos ni berljiv ({ $message }); prenašam jo še enkrat
warning-sh-portal-no-date = Downloadportal ne navaja datuma za ploščico { $model } { $tile }
warning-sh-dgm-xyz-used = ploščice DGM1 { $tile } ni v imeniku INSPIRE ATOM; uporabljen je njen XYZ iz Downloadportala
warning-sh-dgm-xyz-used-unreadable = ploščica DGM1 { $tile } iz imenika INSPIRE ATOM ni berljiva ({ $error }); uporabljen je njen XYZ iz Downloadportala
warning-tlbg-surveys-mixed = višine tega območja zemljevida so iz dveh izmer TLBG: { $older } za { $names }, { $newer } za druge ploščice; plastnice in nDSM povezujejo višine, izmerjene v razmiku več let
warning-list-unreadable-kept = seznama ploščic modela { $model } ni bilo mogoče prebrati ({ $error }); uporabljen je tisti iz prejšnjega zagona
warning-portal-list-unreadable-kept = seznama ploščic modela { $model } iz Downloadportala ni bilo mogoče prebrati ({ $error }); uporabljen je tisti iz prejšnjega zagona
warning-surface-much-older = { $model } je iz { $surface }, ortofoto iz { $flight }. V nDSM morda manjkajo novejše stavbe in drevesa.
warning-rp-list-features-unusable = objektov seznama ploščic brez uporabnega ključa ploščice: { $count }; preskočeni
warning-rp-list-unreadable-kept = seznama ploščic LVermGeo RP ni bilo mogoče prebrati ({ $error }); uporabljen je tisti iz prejšnjega zagona
warning-rp-metalink-not-kept = Metalink LVermGeo RP ni bil ohranjen: { $error }
warning-rp-metalink-unreadable-kept = Metalinka LVermGeo RP za { $model } ni bilo mogoče prebrati ({ $detail }); uporabljen je tisti iz prejšnjega zagona
warning-rp-metalink-unreadable = Metalinka LVermGeo RP za { $model } ni bilo mogoče prebrati ({ $detail }), zato ploščice, za katere seznam ploščic ne navaja leta preleta, ostanejo brez višin
warning-rp-tile-without-name = { $model }, ploščica { $tile }: ta kvadrat 1 km nima višin na karti. Seznam ploščic LVermGeo RP (Laserbefliegung) { $note } zanj, zato ime datoteke ni znano{ $either ->
        [metalink] , in tudi njegov Metalink zanj ne navaja nobene datoteke
       *[none] {""}
    }
warning-rp-centre-no-date = { $model }, ploščica { $tile } nima datuma: seznam ploščic LVermGeo RP (Laserbefliegung) { $note } zanjo
word-rp-list-neither = ne navaja ne leta preleta ne dni preleta
word-rp-list-no-days = ne navaja dni preleta
word-rp-list-no-year = ne navaja leta preleta
word-rp-list-days-unreadable = navaja dneve preleta { $days }, ki jih ni mogoče prebrati
word-rp-list-disagree = navaja dneve preleta { $days } in leto preleta { $year }, ki se ne ujemata v enem letu
warning-hvbg-undated = seznam metapodatkov nima berljivega Bildflugdatum za ploščico { $tiles }; njihovi zapisi projekta nimajo datuma preleta
warning-hvbg-undated-more = seznam metapodatkov nima berljivega Bildflugdatum za ploščico { $tiles } in še { $more }; njihovi zapisi projekta nimajo datuma preleta
warning-hvbg-list-unreadable-older = novega seznama metapodatkov HVBG { $name } ni bilo mogoče prebrati ({ $detail }); uporabljam starejši seznam { $older }
warning-lgln-no-date = { $model }: brez datuma ({ $error })
warning-mv-list-failed-date-kept = { $error }; shranjeni model ohrani svoj zabeleženi datum
warning-mv-cells-empty = { $model }: celic znotraj ploščic Mecklenburg-Vorpommern brez višine: { $count }
warning-mv-centre-no-date = { $model }: brez datuma za osrednjo ploščico { $tile }
warning-list-rows-unusable = vrstic seznama ploščic { $model } brez uporabnega imena ploščice: { $count }; preskočene
warning-list-rows-undated = vrstic seznama ploščic { $model } brez berljivega datuma: { $count }
warning-nrw-list-older = seznam ploščic modela { $model } na strežniku je z dne { $server }, starejši od ohranjenega z dne { $kept }; uporabljen je ohranjeni
warning-nrw-list-no-date = seznam ploščic ne navaja datuma za ploščico { $model } { $tile }
