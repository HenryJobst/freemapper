# Progress lines and warnings of the engine (ADR 0092, stage 3). English is the reference.
# Ids: progress- for progress lines, warning- for warnings, word- for names inside other
# messages. A warning gets its prefix from note-warning.

note-warning = попередження: { $text }

warning-other-zone = територія карти лежить у зоні UTM { $zone } (EPSG:{ $epsg }); freemapper знову завантажує все в цій зоні
warning-other-crs = територія карти лежить в іншій координатній сітці (EPSG:{ $epsg }); freemapper знову завантажує все в ній
warning-other-state = територія карти тепер потрапила в дані іншої федеральної землі; freemapper знову завантажує все
warning-no-orthophoto = для цієї ділянки карти немає ортофотоплану; карта не має підкладки з ортофотопланом
warning-open-sources-buildings = будівлі взято з OpenStreetMap: на реєстр будівель діє обмеження на публікацію
warning-no-terrain = для цього регіону ще немає моделі рельєфу; на карті немає шаблонів відмивання, нахилу, рельєфу та nDSM, немає горизонталей і кандидатів рельєфу (укоси, горбки, западини, скельні стіни), а напрям сходів береться за довшою стороною
warning-terrain-area-uncovered = Для { $percent } % області мапи в { $model } немає висот (море, закордон або прогалина в даних); там немає горизонталей, відмивки та нахилу
warning-beyond-coverage = частина території карти лежить за межами підтримуваних федеральних земель: за кордоном або в морі. Там немає даних, тому ортофото може бути білим, а ALKIS не дає ні будівель, ні землекористування
# A warning whose text is an error.
warning-error = { $error }

## The project file

warning-scale-not-allowed = freemapper.toml: масштаб 1:{ $scale } не входить до масштабів для { $kind ->
        [schoolyard] карт шкільного подвір'я
        [forest] лісових карт
       *[sprint] спринтерських карт
    } ({ $allowed }); freemapper-print відхилить карту
# `$german` is the name of a set's state in the German text; the English text reads it only
# so that both catalogs name the same variables.
warning-layer-entry-ignored = freemapper.toml: запис { $key } проігноровано ({ $what ->
        [tree] шари дерев
        [NAS] шари NAS
        [set] додаткові шари
       *[other] шари { $german }
    }): { $reason ->
        [name] це не звичайна назва файлу
       *[unknown] такого шару freemapper не знає
    }

## Disk space

warning-disk-space-unreadable = не вдається прочитати вільне місце на диску для { $path } ({ $error }), тому freemapper його не перевіряє

## Tiles

warning-tile-changed = плитка { $product } { $tile } змінилася в постачальника ({ $old } → { $new })
progress-ndsm-from-bdom = nDSM плитки { $tile } з моделі поверхні (bDOM)

## Height models and orthophotos

word-model = { $kind ->
        [terrain] модель рельєфу
        [surface] модель поверхні
       *[orthophoto] ортофото
    } ({ $name })
progress-model-download = завантаження: { $model }
progress-model-read = читання: { $model }
warning-model-unavailable = { $model }: недоступно ({ $error }); шаблона nDSM немає
warning-model-unavailable-kept = { $model }: недоступно ({ $error }); збережено модель поверхні, завантажену { $fetched }
warning-model-tile-unavailable = { $model }, плитка { $tile }: недоступно ({ $error }); шаблона nDSM там немає
warning-model-tiles-missing = у { $model } { $state ->
        [the-map-area] на території карти
        [hamburg] у Гамбурзі
        [hesse] у Гессені
        [north-rhine-westphalia] у Північному Рейні-Вестфалії
        [schleswig-holstein] у Шлезвіг-Гольштейні
        [mecklenburg-vorpommern] у Мекленбург-Передній Померанії
        [lower-saxony] у Нижній Саксонії
        [bavaria] у Баварії
       *[other] у { $state }
    } немає { $count ->
        [one] плитки
        [few] плиток
        [many] плиток
       *[other] плиток
    } { $names }; шаблони там залишаються порожніми
warning-no-surface-stored = модель поверхні не збережено; запустіть `freemapper fetch` з мережею, щоб отримати шаблон nDSM
warning-orthophoto-gaps = на ортофото немає зображення для { $percent } % області карти; там воно біле
progress-surface-kept = freemapper зберігає модель поверхні, завантажену { $fetched }, для шаблона nDSM
progress-surface-tiles-kept = freemapper зберігає кешовану модель поверхні для { $count ->
        [one] плитки
        [few] плиток
        [many] плиток
       *[other] плиток
    } { $names } для шаблона nDSM
progress-orthophoto-unchanged = ортофото без змін
progress-orthophoto-unchanged-dated = ортофото без змін ({ $label } { $date })
progress-orthophoto-download = завантаження ортофото з { $service } ({ $provider })
progress-k-five-unchanged = шаблон K5 без змін
progress-k-five-download = завантаження карти K5 (1:5000) із WMS Geoportal Berlin
warning-k-five-unavailable = шаблон карти K5 недоступний ({ $detail }); пропущено

## The state border

progress-beyond-border = територія карти виходить за межі кордону федеральної землі; за ним шаблони порожні всюди, де закінчуються ортофото та моделі висот { $provider }. ALKIS і OSM беруться з обох федеральних земель
progress-beyond-border-no-data = територія карти виходить за межі кордону федеральної землі; даних { $provider } для { $tiles } немає, тому шаблони там залишаються порожніми

## OSM

warning-osm-extract-missing-kept = кешованого витягу OSM немає; зберігаються наявні кандидати OSM від { $date }
progress-osm-extract-read = читання витягу OSM { $region } від { $date }
progress-osm-candidates = об'єктів-кандидатів OSM: { $count }

progress-osm-buildings = Будівель з OpenStreetMap: { $count }
## Permit notes

progress-permits-fetch = завантаження даних { $source } для приміток щодо дозволів
progress-permits-osm = читання витягу OSM { $region } від { $date } для приміток щодо дозволів
progress-permits-stored = читання збережених даних для приміток щодо дозволів
warning-permits-source-unreachable = не вдалося прочитати { $source }, тому примітки щодо дозволів його пропускають: { $error }
warning-permits-osm-no-extract = для цієї території карти немає кешованого витягу OSM, тому примітки щодо дозволів пропускають OSM; `freemapper fetch` його завантажує

## ALKIS

warning-alkis-coverage-unknown = покриття будівлями { $cadastre } невідоме; запустіть `freemapper fetch` з мережею, щоб його записати
progress-alkis-buildings-download = завантаження будівель { $cadastre }
progress-alkis-buildings = будівель { $cadastre }: { $count }
warning-alkis-no-buildings = на території карти не знайдено будівель { $cadastre }
warning-buildings-service-down-osm = не вдалося прочитати будівлі { $cadastre } ({ $error }); натомість будівлі беруться з OpenStreetMap
warning-buildings-service-down-kept = не вдалося прочитати будівлі { $cadastre } ({ $error }); залишено будівлі, завантажені { $fetched }
progress-alkis-skipped = пропущено об'єктів { $cadastre }: { $count }: { $list }
warning-alkis-buildings-changed = будівлі { $cadastre } змінилися в постачальника ({ $changes })
progress-alkis-no-land-use-stored = землекористування { $cadastre } не збережено; запустіть `freemapper fetch` з мережею, щоб отримати кандидатів заборонених зон
progress-alkis-land-use-download = завантаження землекористування { $cadastre }
progress-alkis-land-use-parts = ділянок землекористування { $cadastre }: { $count }
warning-alkis-land-use-kept = землекористування { $cadastre } недоступне ({ $error }); зберігається наявне землекористування
warning-alkis-land-use-removed = землекористування { $cadastre } недоступне ({ $error }); збережене землекористування більше не покриває територію карти, тому freemapper його видалив
warning-alkis-land-use-none = землекористування { $cadastre } недоступне ({ $error }); кандидатів заборонених зон немає

## The Berlin layers

progress-berlin-none-stored = споруд ALKIS Берліна не збережено; запустіть `freemapper fetch` з мережею, щоб отримати сходи, стіни, дерева та навіси
progress-berlin-removing = видалення збережених шарів Берліна: територія карти вже не поблизу Берліна
progress-berlin-download = завантаження споруд ALKIS Берліна, кадастру дерев, зйомки вулиць і точкових шарів
progress-berlin-features = об'єктів Берліна { $file }: { $count }
warning-berlin-layer-kept = Берлін, { $file }: недоступно ({ $detail }); зберігається наявний шар
warning-berlin-layer-skipped = Берлін, { $file }: недоступно ({ $detail }); шар пропущено
error-extra-layer-unknown = це не шар { $folder }
warning-berlin-buildings-missing = для цієї території в Берліні не збережено будівель ALKIS; запустіть `freemapper fetch`, щоб отримати їх із Geoportal Berlin

## The full ALKIS layers (NAS)

progress-nas-none-stored = повних споруд ALKIS не збережено; запустіть `freemapper fetch` з мережею, щоб отримати стіни, огорожі, живоплоти та мости
progress-nas-removing = видалення збережених повних шарів ALKIS: територія карти вже не у федеральній землі зі службою NAS
warning-nas-folder-outside = повні шари ALKIS пропущено ({ $folder } виходить за межі папки проєкту)
progress-nas-download = завантаження повних споруд ALKIS (NAS)
progress-nas-features = об'єктів ALKIS NAS { $file }: { $count }
progress-nas-skipped = пропущено об'єктів ALKIS NAS { $file }: { $count }: { $list }
warning-nas-layer-kept = ALKIS NAS { $file }: недоступно ({ $detail }); зберігається наявний шар
warning-nas-layer-skipped = ALKIS NAS { $file }: недоступно ({ $detail }); шар пропущено

## The objects of a landscape model (ATKIS Basis-DLM)

progress-dlm-none-stored = об'єктів ATKIS Basis-DLM не збережено; запустіть `freemapper fetch` з мережею, щоб отримати джерела, печери, вежі, пам'ятки та фонтани
progress-dlm-removing = видалення збережених шарів ATKIS Basis-DLM: територія карти вже не у федеральній землі, яка їх надає
warning-dlm-folder-outside = шари ATKIS Basis-DLM пропущено ({ $folder } виходить за межі папки проєкту)
progress-dlm-download = завантаження об'єктів ATKIS Basis-DLM
progress-dlm-features = об'єктів ATKIS Basis-DLM { $file }: { $count }
progress-dlm-skipped = пропущено об'єктів ATKIS Basis-DLM { $file }: { $count }: { $list }
warning-dlm-layer-kept = ATKIS Basis-DLM { $file }: недоступно ({ $detail }); зберігається наявний шар
warning-dlm-layer-skipped = ATKIS Basis-DLM { $file }: недоступно ({ $detail }); шар пропущено

## Tree cadastres

progress-trees-none-stored = міського кадастру дерев не збережено; запустіть `freemapper fetch` з мережею, щоб отримати окремі дерева
progress-trees-removing = видалення збережених кадастрів дерев: територія карти вже не в місті, яке його має
warning-trees-folder-outside = міські кадастри дерев пропущено ({ $folder } виходить за межі папки проєкту)
progress-trees-download = завантаження міських кадастрів дерев
progress-trees-count = дерев { $id }: { $count }
progress-trees-skipped = пропущено дерев { $id }: { $count }: { $list }
warning-trees-kept = кадастр дерев { $id } недоступний ({ $detail }); зберігається наявний
warning-trees-skipped = кадастр дерев { $id } недоступний ({ $detail }); дерева пропущено

## Deriving the templates

progress-writing = запис { $path }
progress-contours-steep = горизонталі через { $interval } м: рельєф такий крутий, що горизонталі через { $default } м зливалися б; висота перерізу { $default } м у проєкті їх зберігає (`--contour-interval { $default }`)
progress-no-ndsm-recorded = nDSM не записано; запустіть `freemapper fetch`, щоб отримати шаблон nDSM
warning-ndsm-tile-invalid = недійсна плитка nDSM { $tile } у freemapper.toml; пропущено
warning-ndsm-not-cached = nDSM { $tile } немає в кеші; запустіть `freemapper fetch`
warning-ndsm-unreadable = nDSM { $tile } не читається ({ $error }); видаліть { $path } і запустіть `freemapper fetch`
warning-surface-unusable = модель поверхні непридатна ({ $error }); запустіть `freemapper fetch`

## Downloads and the cache

progress-downloading = завантаження { $url }
progress-retry-wait = сервіс зайнятий; наступна спроба через { $seconds } с
progress-downloaded = завантажено { $megabytes } МБ
progress-downloaded-of = завантажено { $megabytes } МБ із { $total } МБ
warning-tile-cached-older = використано кешовану плитку { $product } { $tile } від { $published } (новішу { $newer } не завантажено)
progress-point-cloud-not-published = для плитки { $tile } не опубліковано лазерної хмари точок
progress-point-cloud-cached = хмара точок { $tile } у кеші
progress-photo-tiles = модель аерофотознімків: фрагмент { $done } з { $total }
warning-point-cloud-no-cached = для плитки { $tile } немає кешованої хмари точок; кандидатів рослинності там немає
warning-point-cloud-unavailable-skipped = хмара точок { $tile } недоступна ({ $reason }); кандидатів рослинності там немає
warning-point-clouds-unavailable = лазерні хмари точок недоступні ({ $reason }); кандидати рослинності використовують кешовані плитки, якщо вони є
progress-photo-model = завантаження моделі аерофотознімків IGN ({ $megabytes } МБ, один раз)
warning-photo-model-unavailable = модель аерофотознімків недоступна ({ $reason }); на карті немає рослинності з ортофото
warning-photo-no-orthophoto = для цієї ділянки карти немає ортофотоплану; на карті немає рослинності за ортофотопланом
warning-photo-no-model = моделі аерофотознімків немає в кеші (бракує { $path }); на карті немає рослинності за ортофотопланом. Запустіть `freemapper fetch` з підключенням до мережі
warning-photo-no-residential = у збережених даних OSM немає житлових територій, тому на карті немає рослинності з ортофотоплану; виконайте `freemapper fetch` ще раз
warning-photo-kept-map = в наявній карті не вказано файл templates/candidates-photo.omap: відкрийте його в OpenOrienteering Mapper (Templates > Open template…) або запишіть карту заново з force (стара залишиться як .omap.bak)
warning-photo-no-residential-area = в OpenStreetMap на цій ділянці карти немає житлових територій, тому приватні сади можуть бути зафарбовані; перевірте, чи не лежать площі за ортофотопланом на приватній землі
progress-no-point-clouds = для рослинності тут поки немає лазерних хмар точок: федеральна земля не публікує таких, які freemapper може прочитати, або вони не в системі координат карти
warning-point-clouds-not-fetched = рослинність вибрано, але хмари точок не завантажено; запустіть `freemapper fetch`, щоб їх завантажити
warning-point-cloud-unreadable = хмара точок { $tile } не читається ({ $error }); видаліть { $path } і запустіть `freemapper fetch`
warning-osm-extract-nearest = у межах 100 м від ділянки немає витягу OSM. Зчитується найближчий витяг, { $extract }
warning-osm-disk-full-cached = диск заповнений, тому freemapper використовує кешований витяг OSM від { $date }. Звільніть місце та знову запустіть `freemapper fetch`, щоб отримати новіший
warning-osm-geofabrik-unavailable = Geofabrik недоступний ({ $error }); використано кешований витяг OSM від { $date }
warning-osm-extract-damaged = витяг OSM { $file } у кеші пошкоджено ({ $error }); freemapper його вилучив
progress-osm-extract-cached = витяг OSM { $region } від { $date } у кеші
progress-osm-extract-download = завантаження { $url } (приблизно { $megabytes } МБ)

## Schleswig-Holstein

## Tile lists and dates of the height models

warning-model-tile-cells-empty = { $model }, плитка { $tile }: клітинок території карти без висоти: { $count }
warning-centre-tile-missing = плитки { $model } { $tile } у центрі території карти немає, тому дати немає
warning-centre-tile-unlisted = у списку плиток немає плитки { $model } { $tile } у центрі території карти, тому дати немає

## Rhineland-Palatinate

## Hesse

## Lower Saxony

warning-lgln-no-date-unlisted = { $model }: дати немає, STAC не містить плитки в центрі території карти

## Mecklenburg-Vorpommern

## North Rhine-Westphalia

## After `init`

note-scale-outside-norm = примітка: 1:5000 немає в нормі для спринту; freemapper-print попереджає про це, а знаки залишаються на 100 %
note-scale-unusual = примітка: 1:{ $scale } — незвичний масштаб для цього виду карти (звичні: { $usual }); файли в такому масштабі можуть не відповідати нормі IOF

## The detail of an error with many forms: a place, a layer

error-place-not-an-osm-id = { $id } не є id OSM на кшталт way/992423119
error-place-invalid-answer = недійсна відповідь пошуку місць: { $detail }
error-place-not-found = { $id } не знайдено. Nominatim показує лише OSM-об'єкти з тегами, тому зовнішнього контуру мультиполігона без тегів там немає. Використайте натомість відношення мультиполігона (--osm relation/<id>) або збережіть контур як GeoJSON і використайте --geojson
error-place-is-a-point = { $id } є точкою, а не площею; виберіть його територію (way або relation)
error-place-no-such-part = { $id } має { $count ->
        [one] { $count } частину
        [few] { $count } частини
        [many] { $count } частин
       *[other] { $count } частини
    }; частини { $part } немає
error-place-several-parts = { $id } є площею з { $count } окремих частин ({ $sizes }). Територія карти це один полігон: виберіть частину через --part <n> (1 найбільша) або збережіть потрібний контур як GeoJSON і використайте --geojson
error-layer-not-a-world-file = { $path }: це не world-файл
error-layer-file = { $path }: { $detail }
error-layer-detail = { $detail }
error-layer-no-preview = для { $layer } немає попереднього перегляду; шари з переглядом: { $names }
error-layer-no-ndsm-published = для плиток цієї території карти не опубліковано nDSM, тому шаблона ndsm немає
error-layer-not-made = { $layer } ще не створено; запустіть { $step ->
        [fetch] freemapper fetch або run (MCP: start_pipeline); лише Берлін
        [export] freemapper export або run (MCP: start_pipeline)
       *[derive] freemapper derive або run (MCP: start_pipeline)
    }
warning-ocad-no-background = { $error }; карта OCAD не отримує з цього фону
warning-map-preview-failed = карту записано, але її попереднього перегляду немає: { $error }
warning-map-kept-outdated = область карти або налаштування змінилися після запису карти. Карту збережено, але шари кандидатів нові, тому деяких об'єктів може не бути ні там, ні там. Замініть карту з --force, щоб мати всі (стара залишиться як .omap.bak)
warning-training-mtbo-building-gaps = MTBO – { $count } проміжків між будівлями менші за мінімум ISMTBOM.
warning-training-mtbo-short-ways = Перевірте в Mapper короткі шляхи, позначені штриховою лінією на тренувальній карті MTBO. Кількість ділянок, коротших за мінімальну довжину за ISMTBOM, становить { $count }.
warning-training-mtbo-way-gaps = MTBO – { $length } mm накладання або замалих проміжків у мережі шляхів.
warning-training-no-tree-cover = тренувальна карта зберігає відкриті ділянки парків цілими: немає покриву деревами (data/tree-cover.tif); знову запустіть `freemapper derive`
warning-stored-raster-unreadable = { $path } не читається ({ $error }); карта будується без цього файлу. Видаліть файл і знову запустіть `freemapper run`
warning-ocad-no-paper-frames = стартовий проєкт OCAD ще не має паперових рамок; вони в templates/paper-frame.omap, шаблоні для OOM
warning-paper-frames-left-out = пропущено паперових рамок у templates/paper-frame.omap: { $count }; для карти OOM вони лежать задалеко від карти; перетягніть їх на сторінці території ближче до області карти

