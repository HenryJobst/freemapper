warning-bdom-tile-unavailable = модель поверхні (bDOM) для плитки { $tile } недоступна ({ $error }); шаблона nDSM там немає
warning-bdom-unavailable = модель поверхні (bDOM) недоступна ({ $error }); шаблона nDSM для { $tiles } немає
warning-archive-passed-over = { $model }: архів не вдалося прочитати ({ $error }); його пропущено, а плитки території карти беруться з інших архівів
warning-archive-directory-kept = { $model }: архів не вдалося прочитати ({ $error }); використано його каталог із попереднього запуску, тому плитку, яку LVGL відтоді замінило, не буде помічено
warning-surface-older-than-orthophoto = модель поверхні (bDOM { $surface }) старіша за ортофото ({ $photo }); у nDSM можуть бути відсутні нові будівлі
progress-orthophoto-in-leaf = ортофото знято { $date }, дерева були вкриті листям; їхні крони закривають те, що під ними
progress-orthophoto-bare = ортофото знято { $date }, дерева були без листя
warning-lgln-orthophoto-kept = ортофото (LGLN WMS): { $reason }; збережено старе ортофото та дату його зйомки { $date }
warning-lgln-orthophoto-undated = ортофото (LGLN WMS): немає дати зйомки, { $reason }
word-stac-no-image = пошук STAC не знаходить знімка в центрі території карти
word-stac-no-answer = пошук STAC не дав придатної відповіді ({ $error })
warning-downloadcenter-no-file = у Downloadcenter немає файлу для { $places }
warning-downloadcenter-no-file-empty = у Downloadcenter немає файлу для { $places }; шаблони для { $count ->
        [one] плитки
        [few] плиток
        [many] плиток
       *[other] плиток
    } { $names } залишилися порожніми
progress-feinkartierung-none-stored = Feinkartierung Гамбурга не збережено; запустіть `freemapper fetch` з мережею, щоб отримати огорожі, стіни, сходи та вуличні меблі
progress-feinkartierung-removing = видалення збереженої Feinkartierung Гамбурга: територія карти вже не в Гамбурзі
progress-feinkartierung-download = завантаження Feinkartierung Гамбурга (вуличний простір і громадська зелень)
progress-feinkartierung-features = об'єктів Feinkartierung { $file }: { $count }
warning-feinkartierung-layer-kept = Feinkartierung { $file }: недоступно ({ $detail }); зберігається наявний шар
warning-feinkartierung-layer-skipped = Feinkartierung { $file }: недоступно ({ $detail }); шар пропущено
progress-tile-index-download = завантаження індексу плиток { $product }
progress-tile-cached = у кеші { $tile }
progress-surface-blocks = читання { $count } із { $total } блоків плитки моделі поверхні { $tile } ({ $megabytes } МБ)
progress-surface-whole = плитку моделі поверхні { $tile } завантажено цілком: { $reason }
warning-ndsm-no-cached = для плитки { $tile } немає кешованого nDSM
warning-ndsm-tile-unavailable-cached = плитка nDSM { $tile } недоступна ({ $reason }); використано кешований файл
warning-ndsm-tile-unavailable-skipped = плитка nDSM { $tile } недоступна ({ $reason }); пропущено
warning-file-check-failed = не вдалося перевірити, чи { $file } ще актуальний ({ $reason }); використано кешований файл і решту кешованих файлів цього сервера без запиту
warning-ldbv-no-buildings-file = на сервері немає файлу будівель для плитки { $tile }; на карті там можуть бути відсутні будівлі
progress-ndsm-not-published = для плитки { $tile } не опубліковано хмари точок nDSM
progress-ndsm-cached = nDSM { $tile } у кеші
warning-point-cloud-unavailable-cached = хмара точок { $tile } недоступна ({ $reason }); використано кешований файл
warning-osm-nrw-nearest = у межах 100 м від території немає витягу округу Північного Рейну-Вестфалії; читається найближчий, { $district }
progress-sh-bdom-download = завантаження плитки bDOM { $tile } ({ $megabytes } МБ, { $index } із { $total })
progress-sh-dgm-not-in-atom = плитки DGM1 { $tile } немає в каталозі INSPIRE ATOM; завантажується її XYZ ({ $megabytes } МБ)
progress-sh-dgm-atom-unreadable = плитка DGM1 { $tile } з каталогу INSPIRE ATOM не читається ({ $error }); завантажується її XYZ ({ $megabytes } МБ)
progress-sh-tile = плитка { $tile }: { $text }
progress-sh-download-again = плитка { $tile }: завантажене не читається ({ $message }); завантажується ще раз
warning-sh-portal-no-date = Downloadportal не дає дати для плитки { $model } { $tile }
warning-sh-dgm-xyz-used = плитки DGM1 { $tile } немає в каталозі INSPIRE ATOM; використано її XYZ із Downloadportal
warning-sh-dgm-xyz-used-unreadable = плитка DGM1 { $tile } з каталогу INSPIRE ATOM не читається ({ $error }); використано її XYZ із Downloadportal
warning-tlbg-surveys-mixed = висоти цієї області мапи взято з двох знімань TLBG: { $older } для { $names }, { $newer } для решти плиток; горизонталі та nDSM поєднують висоти, виміряні з різницею в роки
warning-list-unreadable-kept = список плиток { $model } не вдалося прочитати ({ $error }); використано збережений із попереднього запуску
warning-portal-list-unreadable-kept = список плиток { $model } на Downloadportal не вдалося прочитати ({ $error }); використано збережений із попереднього запуску
warning-surface-much-older = { $model } датується { $surface }, ортофото { $flight }. У nDSM можуть бути відсутні новіші будівлі та дерева.
warning-rp-list-features-unusable = об'єктів списку плиток без придатного ключа плитки: { $count }; пропущено
warning-rp-list-unreadable-kept = список плиток LVermGeo RP не вдалося прочитати ({ $error }); використано збережений із попереднього запуску
warning-rp-metalink-not-kept = Metalink LVermGeo RP не збережено: { $error }
warning-rp-metalink-unreadable-kept = Metalink LVermGeo RP для { $model } не вдалося прочитати ({ $detail }); використано збережений із попереднього запуску
warning-rp-metalink-unreadable = Metalink LVermGeo RP для { $model } не вдалося прочитати ({ $detail }), тому плитки, для яких список плиток не дає року польоту, залишаються без висот
warning-rp-tile-without-name = { $model }, плитка { $tile }: цей квадрат 1 км на карті без висот. Список плиток LVermGeo RP (Laserbefliegung) для нього { $note }, тому назва файлу невідома{ $either ->
        [metalink] , і його Metalink також не називає для нього файлу
       *[none] {""}
    }
warning-rp-centre-no-date = плитка { $model } { $tile } не має дати: список плиток LVermGeo RP (Laserbefliegung) для неї { $note }
word-rp-list-neither = не дає ні року польоту, ні днів польоту
word-rp-list-no-days = не дає днів польоту
word-rp-list-no-year = не дає року польоту
word-rp-list-days-unreadable = дає дні польоту { $days }, які не читаються
word-rp-list-disagree = дає дні польоту { $days } і рік польоту { $year }, які не збігаються за роком
warning-hvbg-undated = у списку метаданих немає читабельної Bildflugdatum для плитки { $tiles }; їхні записи проєкту не мають дати польоту
warning-hvbg-undated-more = у списку метаданих немає читабельної Bildflugdatum для плитки { $tiles } і ще { $more }; їхні записи проєкту не мають дати польоту
warning-hvbg-list-unreadable-older = новий список метаданих HVBG { $name } не вдалося прочитати ({ $detail }); використано старіший список { $older }
warning-lgln-no-date = { $model }: дати немає ({ $error })
warning-mv-list-failed-date-kept = { $error }; збережена модель зберігає свою записану дату
warning-mv-cells-empty = { $model }: клітинок у плитках Мекленбург-Передньої Померанії без висоти: { $count }
warning-mv-centre-no-date = { $model }: немає дати для центральної плитки { $tile }
warning-list-rows-unusable = рядків списку плиток { $model } без придатної назви плитки: { $count }; пропущено
warning-list-rows-undated = рядків списку плиток { $model } без читабельної дати: { $count }
warning-nrw-list-older = список плиток { $model } на сервері датується { $server }, тобто старіший за збережений від { $kept }; використано збережений
warning-nrw-list-no-date = список плиток не дає дати для плитки { $model } { $tile }
