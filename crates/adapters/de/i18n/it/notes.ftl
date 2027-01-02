warning-bdom-tile-unavailable = modello di superficie (bDOM) del riquadro { $tile } non disponibile ({ $error }); lì nessun template nDSM
warning-bdom-unavailable = modello di superficie (bDOM) non disponibile ({ $error }); nessun template nDSM per { $tiles }
warning-archive-passed-over = { $model }: impossibile leggere un archivio ({ $error }); è stato saltato e i riquadri dell'area della carta vengono dagli altri archivi
warning-archive-directory-kept = { $model }: impossibile leggere un archivio ({ $error }); si usa il suo elenco conservato da un'esecuzione precedente, quindi un riquadro che nel frattempo l'LVGL ha sostituito non viene notato
warning-surface-older-than-orthophoto = il modello di superficie (bDOM { $surface }) è più vecchio dell'ortofoto ({ $photo }); nell'nDSM possono mancare nuovi edifici
progress-orthophoto-in-leaf = l'ortofoto è stata ripresa il { $date }, con gli alberi in foglia; le loro chiome nascondono ciò che sta sotto
progress-orthophoto-bare = l'ortofoto è stata ripresa il { $date }, con gli alberi spogli
warning-lgln-orthophoto-kept = ortofoto (LGLN WMS): { $reason }; conservata l'ortofoto salvata e la sua data di volo { $date }
warning-lgln-orthophoto-undated = ortofoto (LGLN WMS): nessuna data di volo, { $reason }
word-stac-no-image = lo STAC non elenca alcuna immagine al centro dell'area della carta
word-stac-no-answer = la ricerca STAC non ha dato una risposta utilizzabile ({ $error })
warning-downloadcenter-no-file = il Downloadcenter non ha alcun file per { $places }
warning-downloadcenter-no-file-empty = il Downloadcenter non ha alcun file per { $places }; { $count ->
        [one] il riquadro
        [many] i riquadri
       *[other] i riquadri
    } { $names } { $count ->
        [one] è rimasto vuoto
        [many] sono rimasti vuoti
       *[other] sono rimasti vuoti
    }
progress-feinkartierung-none-stored = nessuna Feinkartierung di Amburgo salvata; esegui `freemapper fetch` online per ringhiere, muri, scale e arredo urbano
progress-feinkartierung-removing = rimozione della Feinkartierung di Amburgo salvata: l'area della carta non è più ad Amburgo
progress-feinkartierung-download = scaricamento della Feinkartierung di Amburgo (spazio stradale e verde pubblico)
progress-feinkartierung-features = { $count } oggetti Feinkartierung { $file }
warning-feinkartierung-layer-kept = Feinkartierung { $file } non disponibile ({ $detail }); si tiene il livello salvato
warning-feinkartierung-layer-skipped = Feinkartierung { $file } non disponibile ({ $detail }); livello saltato
progress-tile-index-download = scaricamento dell'indice dei riquadri { $product }
progress-tile-cached = nella cache: { $tile }
progress-surface-blocks = lettura di { $count } dei { $total } blocchi del riquadro del modello di superficie { $tile } ({ $megabytes } MB)
progress-surface-whole = il riquadro del modello di superficie { $tile } viene scaricato per intero: { $reason }
warning-ndsm-no-cached = nessun nDSM nella cache per il riquadro { $tile }
warning-ndsm-tile-unavailable-cached = riquadro nDSM { $tile } non disponibile ({ $reason }); si usa il file nella cache
warning-ndsm-tile-unavailable-skipped = riquadro nDSM { $tile } non disponibile ({ $reason }); saltato
warning-file-check-failed = impossibile verificare se { $file } è ancora aggiornato ({ $reason }); si usa il file nella cache, e gli altri file nella cache di questo server senza chiedere
warning-ldbv-no-buildings-file = nessun file degli edifici per il riquadro { $tile } sul server; alla carta possono mancare edifici lì
progress-ndsm-not-published = nessuna nuvola di punti nDSM pubblicata per il riquadro { $tile }
progress-ndsm-cached = nDSM { $tile } nella cache
warning-point-cloud-unavailable-cached = nuvola di punti { $tile } non disponibile ({ $reason }); si usa il file nella cache
warning-osm-nrw-nearest = nessun estratto del circondario della Renania Settentrionale-Vestfalia entro 100 m dall'area; si legge il più vicino, { $district }
progress-sh-bdom-download = scaricamento del riquadro bDOM { $tile } ({ $megabytes } MB, { $index } di { $total })
progress-sh-dgm-not-in-atom = il riquadro DGM1 { $tile } non è nella directory INSPIRE ATOM; scaricamento del suo XYZ ({ $megabytes } MB)
progress-sh-dgm-atom-unreadable = il riquadro DGM1 { $tile } della directory INSPIRE ATOM non si legge ({ $error }); scaricamento del suo XYZ ({ $megabytes } MB)
progress-sh-tile = riquadro { $tile }: { $text }
progress-sh-download-again = riquadro { $tile }: il download non si legge ({ $message }); viene scaricato di nuovo
warning-sh-portal-no-date = il Downloadportal non dà una data per il riquadro { $model } { $tile }
warning-sh-dgm-xyz-used = il riquadro DGM1 { $tile } non è nella directory INSPIRE ATOM; si è usato il suo XYZ dal Downloadportal
warning-sh-dgm-xyz-used-unreadable = il riquadro DGM1 { $tile } della directory INSPIRE ATOM non si legge ({ $error }); si è usato il suo XYZ dal Downloadportal
warning-tlbg-surveys-mixed = le quote di questa area della mappa vengono da due rilievi del TLBG: { $older } per { $names }, { $newer } per gli altri riquadri; le curve di livello e l’nDSM uniscono quote misurate a distanza di anni
warning-list-unreadable-kept = impossibile leggere l'elenco dei riquadri del { $model } ({ $error }); si è usato quello conservato da un'esecuzione precedente
warning-portal-list-unreadable-kept = impossibile leggere l'elenco dei riquadri del { $model } del Downloadportal ({ $error }); si è usato quello conservato da un'esecuzione precedente
warning-surface-much-older = il { $model } è del { $surface }, l'ortofoto del { $flight }. Nell'nDSM possono mancare edifici e alberi più recenti.
warning-rp-list-features-unusable = { $count } oggetti dell'elenco dei riquadri non hanno una chiave di riquadro utilizzabile; saltati
warning-rp-list-unreadable-kept = impossibile leggere l'elenco dei riquadri di LVermGeo RP ({ $error }); si è usato quello conservato da un'esecuzione precedente
warning-rp-metalink-not-kept = il Metalink di LVermGeo RP non è stato conservato: { $error }
warning-rp-metalink-unreadable-kept = impossibile leggere il Metalink di LVermGeo RP del { $model } ({ $detail }); si è usato quello conservato da un'esecuzione precedente
warning-rp-metalink-unreadable = impossibile leggere il Metalink di LVermGeo RP del { $model } ({ $detail }), quindi i riquadri per cui il suo elenco non dà un anno di volo restano senza quote
warning-rp-tile-without-name = { $model }, riquadro { $tile }: questo quadrato di 1 km non ha quote nella carta. L'elenco dei riquadri di LVermGeo RP (Laserbefliegung) { $note } per esso, quindi il nome del file non è noto{ $either ->
        [metalink] , e nemmeno il suo Metalink nomina un file per esso
       *[none] {""}
    }
warning-rp-centre-no-date = il riquadro { $model } { $tile } non ha una data: l'elenco dei riquadri di LVermGeo RP (Laserbefliegung) { $note } per esso
word-rp-list-neither = non dà né un anno di volo né giorni di volo
word-rp-list-no-days = non dà giorni di volo
word-rp-list-no-year = non dà un anno di volo
word-rp-list-days-unreadable = dà giorni di volo { $days } che non si possono leggere
word-rp-list-disagree = dà giorni di volo { $days } e un anno di volo { $year } che non concordano su un solo anno
warning-hvbg-undated = l'elenco dei metadati non ha un Bildflugdatum leggibile per il riquadro { $tiles }; i loro record di progetto non hanno una data di volo
warning-hvbg-undated-more = l'elenco dei metadati non ha un Bildflugdatum leggibile per il riquadro { $tiles } e per altri { $more }; i loro record di progetto non hanno una data di volo
warning-hvbg-list-unreadable-older = impossibile leggere il nuovo elenco dei metadati HVBG { $name } ({ $detail }); si usa l'elenco più vecchio { $older }
warning-lgln-no-date = { $model }: nessuna data ({ $error })
warning-mv-list-failed-date-kept = { $error }; il modello salvato mantiene la data registrata
warning-mv-cells-empty = { $model }: { $count } celle all'interno dei riquadri del Meclemburgo-Pomerania Anteriore non hanno quota
warning-mv-centre-no-date = { $model }: nessuna data per il riquadro centrale { $tile }
warning-list-rows-unusable = { $count } righe dell'elenco dei riquadri del { $model } non hanno un nome di riquadro utilizzabile; saltate
warning-list-rows-undated = { $count } righe dell'elenco dei riquadri del { $model } non hanno una data leggibile
warning-nrw-list-older = l'elenco dei riquadri del { $model } sul server è del { $server }, più vecchio di quello conservato del { $kept }; si è usato quello conservato
warning-nrw-list-no-date = l'elenco dei riquadri non dà una data per il riquadro { $model } { $tile }
