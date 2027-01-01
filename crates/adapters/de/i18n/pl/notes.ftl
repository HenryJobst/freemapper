warning-bdom-tile-unavailable = model pokrycia terenu (bDOM) dla arkusza { $tile } niedostępny ({ $error }); brak tam szablonu nDSM
warning-bdom-unavailable = model pokrycia terenu (bDOM) niedostępny ({ $error }); brak szablonu nDSM dla: { $tiles }
warning-archive-passed-over = { $model }: nie można odczytać archiwum ({ $error }); pominięto je, a arkusze obszaru mapy pochodzą z pozostałych archiwów
warning-archive-directory-kept = { $model }: nie można odczytać archiwum ({ $error }); użyto jego spisu zachowanego z wcześniejszego uruchomienia, więc arkusz, który LVGL od tego czasu wymienił, nie zostanie zauważony
warning-surface-older-than-orthophoto = model pokrycia terenu (bDOM { $surface }) jest starszy niż ortofotomapa ({ $photo }); w nDSM mogą brakować nowych budynków
progress-orthophoto-in-leaf = ortofotomapę wykonano { $date }, gdy drzewa miały liście; ich korony zasłaniają to, co pod nimi
progress-orthophoto-bare = ortofotomapę wykonano { $date }, gdy drzewa były bez liści
warning-lgln-orthophoto-kept = ortofotomapa (LGLN WMS): { $reason }; zachowano zapisaną ortofotomapę i datę jej wykonania { $date }
warning-lgln-orthophoto-undated = ortofotomapa (LGLN WMS): brak daty wykonania, { $reason }
word-stac-no-image = STAC nie podaje obrazu w środku obszaru mapy
word-stac-no-answer = wyszukiwanie w STAC nie dało użytecznej odpowiedzi ({ $error })
warning-downloadcenter-no-file = Downloadcenter nie ma pliku dla: { $places }
warning-downloadcenter-no-file-empty = Downloadcenter nie ma pliku dla: { $places }; { $count ->
        [one] arkusz { $names } pozostał pusty
        [few] arkusze { $names } pozostały puste
        [many] arkuszy { $names } pozostało pustych
       *[other] arkusza { $names } pozostało pustych
    }
progress-feinkartierung-none-stored = brak zapisanej Feinkartierung Hamburga; uruchom `freemapper fetch` online, aby dostać balustrady, mury, schody i wyposażenie ulic
progress-feinkartierung-removing = usuwam zapisaną Feinkartierung Hamburga: obszar mapy nie leży już w Hamburgu
progress-feinkartierung-download = pobieranie Feinkartierung Hamburga (przestrzeń uliczna i zieleń publiczna)
progress-feinkartierung-features = obiekty Feinkartierung { $file }: { $count }
warning-feinkartierung-layer-kept = Feinkartierung { $file } niedostępne ({ $detail }); zachowuję zapisaną warstwę
warning-feinkartierung-layer-skipped = Feinkartierung { $file } niedostępne ({ $detail }); pominięto warstwę
progress-tile-index-download = pobieranie indeksu arkuszy { $product }
progress-tile-cached = w pamięci podręcznej: { $tile }
progress-surface-blocks = odczyt { $count } z { $total } bloków arkusza { $tile } modelu pokrycia terenu ({ $megabytes } MB)
progress-surface-whole = arkusz { $tile } modelu pokrycia terenu pobrano w całości: { $reason }
warning-ndsm-no-cached = brak nDSM w pamięci podręcznej dla arkusza { $tile }
warning-ndsm-tile-unavailable-cached = arkusz nDSM { $tile } niedostępny ({ $reason }); użyto pliku z pamięci podręcznej
warning-ndsm-tile-unavailable-skipped = arkusz nDSM { $tile } niedostępny ({ $reason }); pominięto
warning-file-check-failed = nie można sprawdzić, czy { $file } jest nadal aktualny ({ $reason }); użyto pliku z pamięci podręcznej oraz bez pytania pozostałych plików z pamięci podręcznej tego serwera
warning-ldbv-no-buildings-file = brak pliku budynków dla arkusza { $tile } na serwerze; na mapie mogą tam brakować budynków
progress-ndsm-not-published = brak opublikowanej chmury punktów nDSM dla arkusza { $tile }
progress-ndsm-cached = nDSM { $tile } w pamięci podręcznej
warning-point-cloud-unavailable-cached = chmura punktów { $tile } niedostępna ({ $reason }); użyto pliku z pamięci podręcznej
warning-osm-nrw-nearest = brak wyciągu powiatu Nadrenii Północnej-Westfalii w promieniu 100 m od obszaru; odczytuję najbliższy, { $district }
progress-sh-bdom-download = pobieranie arkusza bDOM { $tile } ({ $megabytes } MB, { $index } z { $total })
progress-sh-dgm-not-in-atom = arkusza DGM1 { $tile } nie ma w katalogu INSPIRE ATOM; pobieram jego XYZ ({ $megabytes } MB)
progress-sh-dgm-atom-unreadable = arkusz DGM1 { $tile } z katalogu INSPIRE ATOM nie daje się odczytać ({ $error }); pobieram jego XYZ ({ $megabytes } MB)
progress-sh-tile = arkusz { $tile }: { $text }
progress-sh-download-again = arkusz { $tile }: pobrany plik nie daje się odczytać ({ $message }); pobieram go jeszcze raz
warning-sh-portal-no-date = Downloadportal nie podaje daty dla arkusza { $tile } ({ $model })
warning-sh-dgm-xyz-used = arkusza DGM1 { $tile } nie ma w katalogu INSPIRE ATOM; użyto jego XYZ z Downloadportal
warning-sh-dgm-xyz-used-unreadable = arkusz DGM1 { $tile } z katalogu INSPIRE ATOM nie daje się odczytać ({ $error }); użyto jego XYZ z Downloadportal
warning-tlbg-surveys-mixed = wysokości tego obszaru mapy pochodzą z dwóch pomiarów TLBG: { $older } dla { $names }, { $newer } dla pozostałych arkuszy; warstwice i nDSM łączą wysokości mierzone w odstępie lat
warning-list-unreadable-kept = nie można odczytać listy arkuszy ({ $model }) ({ $error }); użyto listy zachowanej z wcześniejszego uruchomienia
warning-portal-list-unreadable-kept = nie można odczytać listy arkuszy Downloadportal ({ $model }) ({ $error }); użyto listy zachowanej z wcześniejszego uruchomienia
warning-surface-much-older = { $model } pochodzi z { $surface }, ortofotomapa z { $flight }. W nDSM mogą brakować nowszych budynków i drzew.
warning-rp-list-features-unusable = obiekty listy arkuszy bez użytecznego klucza arkusza: { $count }; pominięto
warning-rp-list-unreadable-kept = nie można odczytać listy arkuszy LVermGeo RP ({ $error }); użyto listy zachowanej z wcześniejszego uruchomienia
warning-rp-metalink-not-kept = nie zachowano Metalinku LVermGeo RP: { $error }
warning-rp-metalink-unreadable-kept = nie można odczytać Metalinku LVermGeo RP dla { $model } ({ $detail }); użyto Metalinku zachowanego z wcześniejszego uruchomienia
warning-rp-metalink-unreadable = nie można odczytać Metalinku LVermGeo RP dla { $model } ({ $detail }), więc arkusze, dla których jego lista nie podaje roku nalotu, pozostają bez wysokości
warning-rp-tile-without-name = { $model }, arkusz { $tile }: ten kwadrat 1 km nie ma na mapie wysokości. Lista arkuszy LVermGeo RP (Laserbefliegung) { $note }, więc nazwa pliku nie jest znana{ $either ->
        [metalink] , a jego Metalink też nie podaje dla niego pliku
       *[none] {""}
    }
warning-rp-centre-no-date = { $model }, arkusz { $tile }, nie ma daty: lista arkuszy LVermGeo RP (Laserbefliegung) { $note }
word-rp-list-neither = nie podaje ani roku nalotu, ani dni nalotu
word-rp-list-no-days = nie podaje dni nalotu
word-rp-list-no-year = nie podaje roku nalotu
word-rp-list-days-unreadable = podaje dni nalotu { $days }, których nie można odczytać
word-rp-list-disagree = podaje dni nalotu { $days } i rok nalotu { $year }, które nie zgadzają się co do jednego roku
warning-hvbg-undated = lista metadanych nie ma czytelnego Bildflugdatum dla arkusza { $tiles }; ich rekordy projektu nie mają daty nalotu
warning-hvbg-undated-more = lista metadanych nie ma czytelnego Bildflugdatum dla arkusza { $tiles } i jeszcze { $more }; ich rekordy projektu nie mają daty nalotu
warning-hvbg-list-unreadable-older = nie można odczytać nowej listy metadanych HVBG { $name } ({ $detail }); używam starszej listy { $older }
warning-lgln-no-date = { $model }: brak daty ({ $error })
warning-mv-list-failed-date-kept = { $error }; zapisany model zachowuje swoją zapisaną datę
warning-mv-cells-empty = { $model }: komórki bez wysokości w arkuszach Meklemburgii-Pomorza Przedniego: { $count }
warning-mv-centre-no-date = { $model }: brak daty dla arkusza środkowego { $tile }
warning-list-rows-unusable = wiersze listy arkuszy ({ $model }) bez użytecznej nazwy arkusza: { $count }; pominięto
warning-list-rows-undated = wiersze listy arkuszy ({ $model }) bez czytelnej daty: { $count }
warning-nrw-list-older = lista arkuszy serwera dla { $model } pochodzi z { $server }, jest starsza niż zachowana z { $kept }; użyto zachowanej
warning-nrw-list-no-date = lista arkuszy nie podaje daty dla arkusza { $tile } ({ $model })
