progress-bdot-filled = { $count } { $what } aus BDOT10k ergänzt, wo EGiB keine liefert ({ $powiat })
warning-bdot-failed = BDOT10k konnte die Lücke in EGiB nicht füllen ({ $what }): { $error }
warning-bdot-instead = EGiB ist nicht erreichbar ({ $error }); stattdessen { $what } aus BDOT10k ({ $powiat })
progress-bdot-roads-none-stored = Keine BDOT10k-Straßen und -Wege gespeichert; rufen Sie `freemapper fetch` mit Netzverbindung auf, um die Straßen und Wege des Registers zu erhalten
progress-bdot-roads-removing = Die gespeicherten BDOT10k-Straßen und -Wege werden entfernt: Das Kartengebiet liegt nicht mehr in Polen
progress-bdot-roads-download = Die BDOT10k-Straßen und -Wege werden geladen
progress-bdot-roads-features = { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    } der BDOT10k-Ebene { $file }
warning-bdot-roads-layer-kept = BDOT10k { $file } nicht verfügbar ({ $detail }); die gespeicherte Ebene bleibt
warning-bdot-roads-layer-skipped = BDOT10k { $file } nicht verfügbar ({ $detail }); Ebene übersprungen
