warning-bdom-tile-unavailable = модель поверхности (bDOM) плитки { $tile } недоступна ({ $error }); подложки nDSM там нет
warning-bdom-unavailable = модель поверхности (bDOM) недоступна ({ $error }); подложки nDSM для { $tiles } нет
warning-archive-passed-over = { $model }: архив не удалось прочитать ({ $error }); он пропущен, плитки области карты берутся из других архивов
warning-archive-directory-kept = { $model }: архив не удалось прочитать ({ $error }); используется его оглавление, сохранённое с прошлого запуска, поэтому плитка, которую LVGL с тех пор заменил, не будет замечена
warning-surface-older-than-orthophoto = модель поверхности (bDOM { $surface }) старше ортофотоплана ({ $photo }); в nDSM могут отсутствовать новые здания
progress-orthophoto-in-leaf = ортофотоплан снят { $date }, деревья в листве; их кроны скрывают то, что под ними
progress-orthophoto-bare = ортофотоплан снят { $date }, деревья без листвы
warning-lgln-orthophoto-kept = ортофотоплан (LGLN WMS): { $reason }; оставлен сохранённый ортофотоплан и дата его съёмки { $date }
warning-lgln-orthophoto-undated = ортофотоплан (LGLN WMS): нет даты съёмки, { $reason }
word-stac-no-image = STAC не перечисляет ни одного снимка в центре области карты
word-stac-no-answer = поиск STAC не дал пригодного ответа ({ $error })
warning-downloadcenter-no-file = в Downloadcenter нет файла для { $places }
warning-downloadcenter-no-file-empty = в Downloadcenter нет файла для { $places }; { $count ->
        [one] плитка
        [few] плитки
        [many] плиток
       *[other] плитки
    } { $names } { $count ->
        [one] осталась пустой
       *[other] остались пустыми
    }
progress-feinkartierung-none-stored = детальная съёмка Гамбурга (Feinkartierung) не сохранена; для ограждений, стен, лестниц и уличного оборудования выполни `freemapper fetch` онлайн
progress-feinkartierung-removing = удаление сохранённой детальной съёмки Гамбурга (Feinkartierung): область карты больше не в Гамбурге
progress-feinkartierung-download = загрузка детальной съёмки Гамбурга (Feinkartierung; уличное пространство и общественная зелень)
progress-feinkartierung-features = объектов Feinkartierung { $file }: { $count }
warning-feinkartierung-layer-kept = Feinkartierung { $file } недоступна ({ $detail }); остаётся сохранённый слой
warning-feinkartierung-layer-skipped = Feinkartierung { $file } недоступна ({ $detail }); слой пропущен
progress-tile-index-download = загрузка индекса плиток { $product }
progress-tile-cached = в кэше { $tile }
progress-surface-blocks = чтение { $count } из { $total } блоков плитки модели поверхности { $tile } ({ $megabytes } МБ)
progress-surface-whole = плитка модели поверхности { $tile } загружается целиком: { $reason }
warning-ndsm-no-cached = в кэше нет nDSM для плитки { $tile }
warning-ndsm-tile-unavailable-cached = плитка nDSM { $tile } недоступна ({ $reason }); используется файл из кэша
warning-ndsm-tile-unavailable-skipped = плитка nDSM { $tile } недоступна ({ $reason }); пропущена
warning-file-check-failed = не удалось проверить, актуален ли ещё { $file } ({ $reason }); используется файл из кэша и другие файлы из кэша этого сервера без вопросов
warning-ldbv-no-buildings-file = на сервере нет файла зданий для плитки { $tile }; на карте там могут отсутствовать здания
progress-ndsm-not-published = для плитки { $tile } не опубликовано облако точек nDSM
progress-ndsm-cached = nDSM { $tile } в кэше
warning-point-cloud-unavailable-cached = облако точек { $tile } недоступно ({ $reason }); используется файл из кэша
warning-osm-nrw-nearest = в пределах 100 м от области нет выгрузки округа Северного Рейна-Вестфалии; читается ближайшая, { $district }
progress-sh-bdom-download = загрузка плитки bDOM { $tile } ({ $megabytes } МБ, { $index } из { $total })
progress-sh-dgm-not-in-atom = плитки DGM1 { $tile } нет в каталоге INSPIRE ATOM; загрузка её XYZ ({ $megabytes } МБ)
progress-sh-dgm-atom-unreadable = плитка DGM1 { $tile } из каталога INSPIRE ATOM не читается ({ $error }); загрузка её XYZ ({ $megabytes } МБ)
progress-sh-tile = плитка { $tile }: { $text }
progress-sh-download-again = плитка { $tile }: загрузка не читается ({ $message }); загружается ещё раз
warning-sh-portal-no-date = Downloadportal не даёт даты для плитки { $tile } ({ $model })
warning-sh-dgm-xyz-used = плитки DGM1 { $tile } нет в каталоге INSPIRE ATOM; использован её XYZ из Downloadportal
warning-sh-dgm-xyz-used-unreadable = плитка DGM1 { $tile } из каталога INSPIRE ATOM не читается ({ $error }); использован её XYZ из Downloadportal
warning-tlbg-surveys-mixed = высоты этой области карты взяты из двух съёмок TLBG: { $older } для { $names }, { $newer } для остальных плиток; горизонтали и nDSM соединяют высоты, измеренные с разницей в годы
warning-list-unreadable-kept = список плиток ({ $model }) не удалось прочитать ({ $error }); использован список, сохранённый с прошлого запуска
warning-portal-list-unreadable-kept = список плиток Downloadportal ({ $model }) не удалось прочитать ({ $error }); использован список, сохранённый с прошлого запуска
warning-surface-much-older = { $model } от { $surface }, ортофотоплан от { $flight }. В nDSM могут отсутствовать более новые здания и деревья.
warning-rp-list-features-unusable = у { $count } объектов списка плиток нет пригодного ключа плитки; пропущены
warning-rp-list-unreadable-kept = список плиток LVermGeo RP не удалось прочитать ({ $error }); использован список, сохранённый с прошлого запуска
warning-rp-metalink-not-kept = Metalink LVermGeo RP не сохранён: { $error }
warning-rp-metalink-unreadable-kept = Metalink LVermGeo RP ({ $model }) не удалось прочитать ({ $detail }); использован Metalink, сохранённый с прошлого запуска
warning-rp-metalink-unreadable = Metalink LVermGeo RP ({ $model }) не удалось прочитать ({ $detail }), поэтому плитки, для которых список плиток не даёт года съёмки, остаются без высот
warning-rp-tile-without-name = { $model }, плитка { $tile }: у этого квадрата 1 км на карте нет высот. Список плиток LVermGeo RP (Laserbefliegung) { $note }, поэтому имя файла неизвестно{ $either ->
        [metalink] , и Metalink тоже не называет для неё файла
       *[none] {""}
    }
warning-rp-centre-no-date = { $model }: у плитки { $tile } нет даты: список плиток LVermGeo RP (Laserbefliegung) { $note }
word-rp-list-neither = не называет для неё ни года съёмки, ни дней съёмки
word-rp-list-no-days = не называет для неё дней съёмки
word-rp-list-no-year = не называет для неё года съёмки
word-rp-list-days-unreadable = называет для неё дни съёмки { $days }, которые не читаются
word-rp-list-disagree = называет для неё дни съёмки { $days } и год съёмки { $year }, которые не сходятся на одном году
warning-hvbg-undated = в списке метаданных нет читаемой даты залёта (Bildflugdatum) для плитки { $tiles }; записи проекта для неё не содержат даты съёмки
warning-hvbg-undated-more = в списке метаданных нет читаемой даты залёта (Bildflugdatum) для плитки { $tiles } и ещё { $more }; записи проекта для них не содержат даты съёмки
warning-hvbg-list-unreadable-older = новый список метаданных HVBG { $name } не удалось прочитать ({ $detail }); используется более старый список { $older }
warning-lgln-no-date = { $model }: нет даты ({ $error })
warning-mv-list-failed-date-kept = { $error }; у сохранённой модели остаётся её записанная дата
warning-mv-cells-empty = { $model }: у { $count } ячеек внутри плиток Мекленбурга-Передней Померании нет высоты
warning-mv-centre-no-date = { $model }: нет даты для центральной плитки { $tile }
warning-list-rows-unusable = у { $count } строк списка плиток ({ $model }) нет пригодного имени плитки; пропущены
warning-list-rows-undated = у { $count } строк списка плиток ({ $model }) нет читаемой даты
warning-nrw-list-older = список плиток ({ $model }) на сервере датирован { $server }, старше сохранённого от { $kept }; использован сохранённый
warning-nrw-list-no-date = список плиток не даёт даты для плитки { $tile } ({ $model })
