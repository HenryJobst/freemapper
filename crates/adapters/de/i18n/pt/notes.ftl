warning-bdom-tile-unavailable = modelo de superfície (bDOM) do mosaico { $tile } indisponível ({ $error }); sem modelo nDSM aí
warning-bdom-unavailable = modelo de superfície (bDOM) indisponível ({ $error }); sem modelo nDSM para { $tiles }
warning-archive-passed-over = { $model }: não foi possível ler um arquivo ({ $error }); foi ignorado, e os mosaicos da área do mapa vêm dos outros arquivos
warning-archive-directory-kept = { $model }: não foi possível ler um arquivo ({ $error }); usa-se o seu diretório de uma execução anterior, por isso não se nota um mosaico que o LVGL tenha entretanto substituído
warning-surface-older-than-orthophoto = o modelo de superfície (bDOM { $surface }) é mais antigo do que a ortofoto ({ $photo }); podem faltar edifícios novos no nDSM
progress-orthophoto-in-leaf = a ortofoto foi captada em { $date }, com as árvores com folhas; as copas escondem o que está por baixo
progress-orthophoto-bare = a ortofoto foi captada em { $date }, com as árvores sem folhas
warning-lgln-orthophoto-kept = ortofoto (LGLN WMS): { $reason }; mantida a ortofoto guardada e a sua data de voo { $date }
warning-lgln-orthophoto-undated = ortofoto (LGLN WMS): sem data de voo, { $reason }
word-stac-no-image = o STAC não lista nenhuma imagem no centro da área do mapa
word-stac-no-answer = a pesquisa STAC não deu uma resposta utilizável ({ $error })
warning-downloadcenter-no-file = o Downloadcenter não tem ficheiro para { $places }
warning-downloadcenter-no-file-empty = o Downloadcenter não tem ficheiro para { $places }; { $count ->
        [one] o mosaico
        [many] os mosaicos
       *[other] os mosaicos
    } { $names } ficaram vazios
progress-feinkartierung-none-stored = nenhuma Feinkartierung de Hamburgo guardada; executa `freemapper fetch` com rede para grades, muros, escadas e mobiliário urbano
progress-feinkartierung-removing = a remover a Feinkartierung de Hamburgo guardada: a área do mapa já não fica em Hamburgo
progress-feinkartierung-download = a descarregar a Feinkartierung de Hamburgo (espaço das ruas e espaços verdes públicos)
progress-feinkartierung-features = { $count } objetos { $file } da Feinkartierung
warning-feinkartierung-layer-kept = Feinkartierung { $file } indisponível ({ $detail }); mantém-se a camada guardada
warning-feinkartierung-layer-skipped = Feinkartierung { $file } indisponível ({ $detail }); camada ignorada
progress-tile-index-download = a descarregar o índice de mosaicos de { $product }
progress-tile-cached = { $tile } na cache
progress-surface-blocks = a ler { $count } dos { $total } blocos do mosaico { $tile } do modelo de superfície ({ $megabytes } MB)
progress-surface-whole = o mosaico { $tile } do modelo de superfície é descarregado por inteiro: { $reason }
warning-ndsm-no-cached = nenhum nDSM na cache para o mosaico { $tile }
warning-ndsm-tile-unavailable-cached = mosaico nDSM { $tile } indisponível ({ $reason }); a usar o ficheiro da cache
warning-ndsm-tile-unavailable-skipped = mosaico nDSM { $tile } indisponível ({ $reason }); ignorado
warning-file-check-failed = não foi possível verificar se { $file } ainda está atual ({ $reason }); a usar o ficheiro da cache e, sem perguntar, os outros ficheiros da cache deste servidor
warning-ldbv-no-buildings-file = nenhum ficheiro de edifícios para o mosaico { $tile } no servidor; o mapa pode ficar sem edifícios aí
progress-ndsm-not-published = nenhuma nuvem de pontos nDSM publicada para o mosaico { $tile }
progress-ndsm-cached = nDSM { $tile } na cache
warning-point-cloud-unavailable-cached = nuvem de pontos { $tile } indisponível ({ $reason }); a usar o ficheiro da cache
warning-osm-nrw-nearest = nenhum extrato do distrito da Renânia do Norte-Vestefália a menos de 100 m da área; a ler o mais próximo, { $district }
progress-sh-bdom-download = a descarregar o mosaico bDOM { $tile } ({ $megabytes } MB, { $index } de { $total })
progress-sh-dgm-not-in-atom = o mosaico DGM1 { $tile } não está no diretório INSPIRE ATOM; a descarregar o seu XYZ ({ $megabytes } MB)
progress-sh-dgm-atom-unreadable = o mosaico DGM1 { $tile } do diretório INSPIRE ATOM não pode ser lido ({ $error }); a descarregar o seu XYZ ({ $megabytes } MB)
progress-sh-tile = mosaico { $tile }: { $text }
progress-sh-download-again = mosaico { $tile }: a descarga não pode ser lida ({ $message }); a descarregar de novo
warning-sh-portal-no-date = o Downloadportal não dá data para o mosaico { $tile } de { $model }
warning-sh-dgm-xyz-used = o mosaico DGM1 { $tile } não está no diretório INSPIRE ATOM; usado o seu XYZ do Downloadportal
warning-sh-dgm-xyz-used-unreadable = o mosaico DGM1 { $tile } do diretório INSPIRE ATOM não pode ser lido ({ $error }); usado o seu XYZ do Downloadportal
warning-tlbg-surveys-mixed = as altitudes desta área do mapa vêm de dois levantamentos do TLBG: { $older } para { $names }, { $newer } para os outros mosaicos; as curvas de nível e o nDSM unem altitudes medidas com anos de diferença
warning-list-unreadable-kept = não foi possível ler a lista de mosaicos do { $model } ({ $error }); usada a guardada de uma execução anterior
warning-portal-list-unreadable-kept = não foi possível ler a lista de mosaicos do { $model } do Downloadportal ({ $error }); usada a guardada de uma execução anterior
warning-surface-much-older = o { $model } é de { $surface }, a ortofoto de { $flight }. O nDSM pode não ter edifícios e árvores mais recentes.
warning-rp-list-features-unusable = { $count } objetos da lista de mosaicos não têm chave de mosaico utilizável; ignorados
warning-rp-list-unreadable-kept = não foi possível ler a lista de mosaicos do LVermGeo RP ({ $error }); usada a guardada de uma execução anterior
warning-rp-metalink-not-kept = o Metalink do LVermGeo RP não foi guardado: { $error }
warning-rp-metalink-unreadable-kept = não foi possível ler o Metalink do LVermGeo RP de { $model } ({ $detail }); usado o guardado de uma execução anterior
warning-rp-metalink-unreadable = não foi possível ler o Metalink do LVermGeo RP de { $model } ({ $detail }), por isso os mosaicos para os quais a sua lista de mosaicos não dá ano de voo ficam sem alturas
warning-rp-tile-without-name = mosaico { $tile } de { $model }: este quadrado de 1 km não tem alturas no mapa. A lista de mosaicos do LVermGeo RP (Laserbefliegung) { $note } para ele, por isso o nome do ficheiro não é conhecido{ $either ->
        [metalink] , e o seu Metalink também não nomeia nenhum ficheiro para ele
       *[none] {""}
    }
warning-rp-centre-no-date = o mosaico { $tile } de { $model } não tem data: a lista de mosaicos do LVermGeo RP (Laserbefliegung) { $note } para ele
word-rp-list-neither = não dá nem ano de voo nem dias de voo
word-rp-list-no-days = não dá dias de voo
word-rp-list-no-year = não dá ano de voo
word-rp-list-days-unreadable = dá dias de voo { $days } que não podem ser lidos
word-rp-list-disagree = dá dias de voo { $days } e um ano de voo { $year } que não coincidem num só ano
warning-hvbg-undated = a lista de metadados não tem um Bildflugdatum legível para { $tiles }; os seus registos de projeto ficam sem data de voo
warning-hvbg-undated-more = a lista de metadados não tem um Bildflugdatum legível para { $tiles } e mais { $more }; os seus registos de projeto ficam sem data de voo
warning-hvbg-list-unreadable-older = não foi possível ler a nova lista de metadados do HVBG { $name } ({ $detail }); a usar a lista mais antiga { $older }
warning-lgln-no-date = { $model }: sem data ({ $error })
warning-mv-list-failed-date-kept = { $error }; o modelo guardado mantém a sua data registada
warning-mv-cells-empty = { $model }: { $count } células dentro dos mosaicos do Mecklemburgo-Pomerânia Ocidental não têm altura
warning-mv-centre-no-date = { $model }: sem data para o mosaico central { $tile }
warning-list-rows-unusable = { $count } linhas da lista de mosaicos de { $model } não têm nome de mosaico utilizável; ignoradas
warning-list-rows-undated = { $count } linhas da lista de mosaicos de { $model } não têm data legível
warning-nrw-list-older = a lista de mosaicos do servidor para { $model } é de { $server }, mais antiga do que a guardada, de { $kept }; usada a guardada
warning-nrw-list-no-date = a lista de mosaicos não dá data para o mosaico { $tile } de { $model }
