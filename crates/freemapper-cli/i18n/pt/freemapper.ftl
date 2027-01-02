# Program texts of freemapper, English (ADR 0092). English is the reference: every other language
# has the same message ids and the same variables. Texts from other programs (operating system
# errors, parser messages) arrive in variables and stay as they are.

## The --lang switch

cli-lang-unknown = { $value } não é um idioma para o qual o freemapper tenha textos; disponíveis: { $available }

## init

cli-part-needs-osm = --part escolhe uma parte de uma área OSM e precisa de --osm; com --place, procura primeiro o id e usa --osm <id> --part <n>
cli-reading-file = a ler { $path }
cli-no-area-for-place = nenhuma área encontrada para "{ $query }". Se o local é uma área de várias partes separadas, escolhe uma com --osm <id> --part <n>, ou usa --geojson
cli-using-place = A usar { $name } ({ $id })
cli-created-project = Projeto criado { $path }

## Cache

cli-no-cache-dir = não há pasta de cache neste sistema; indica --cache-dir

## fetch, derive, run, export

cli-fetched-tiles = { $count ->
        [one] Obtido { $count } mosaico
        [many] Obtidos { $count } de mosaicos
       *[other] Obtidos { $count } mosaicos
    }
cli-wrote = Escrito { $path }
cli-kept-map = Mantido { $path } (pode conter o teu trabalho)
cli-map-lacks-templates = O mapa ainda não referencia os modelos de imagem. Adiciona-os no OOM (Templates > Open template…) ou substitui o mapa com --force, que guarda o antigo como .omap.bak.
cli-map-lacks-buildings = O mapa ainda não tem edifícios ALKIS. Para os adicionar, substitui-o com --force, que guarda o antigo como .omap.bak.
cli-map-lacks-canopies = Ao mapa faltam as coberturas e abrigos de automóveis do ALKIS (522) que agora são objetos do mapa. Para os adicionar, executa com --force, que guarda o mapa antigo como .omap.bak.
cli-map-light = O mapa base: { $joined } linhas unidas, { $left } escondidos ou demasiado pequenos deixados para as camadas de candidatos (nada foi movido)
cli-map-light-kept = As camadas de candidatos passam a conter também { $left } objetos ou troços que esta versão tira do mapa base (marcados freemapper:generalized). O mapa mantido ainda os tem, por isso aparecem duas vezes. Substitui o mapa com --force para o limpar (o antigo fica como .omap.bak).
cli-map-old-candidates = O mapa ainda refere templates/candidates.omap; esta execução preencheu-o com todos os candidatos. Os candidatos vêm agora também em oito camadas, cada uma num ficheiro (templates/candidates-*.omap). O mapa lista-as depois de o substituíres com --force (o antigo fica como .omap.bak), ou adiciona-as tu no OOM (Templates > Open template…).
cli-paper-frame-kept-map = As molduras de papel foram escritas como o modelo templates/paper-frame.omap. O mapa existente não muda, por isso não o referencia: abre-o no OpenOrienteering Mapper (Templates > Open template…) ou substitui o mapa com --force (o antigo fica como .omap.bak).

## PDF

cli-pdf-without-credits = PDF sem créditos das fontes: a ODbL e a dl-de/by-2-0 pedem que nomeies as fontes ao passares o mapa a outros; ver ATTRIBUTION.txt
cli-wrote-pdf = Escrito { $path } (o mapa sem candidatos)
cli-wrote-pdf-candidates = Escrito { $path } (a impressão de verificação: o mapa com todos os candidatos, fiel à posição; verifica-os no terreno)
cli-wrote-training = Escritos { $map } e { $pdf } (o mapa de treino: { $joined } unidos, { $shifted } deslocados, { $left } omitidos ou cortados)
cli-training-free-ends = Extremidades de linha deixadas livres: { $ways } onde um caminho encontrava outro caminho, { $others } noutras linhas
cli-training-apart-left = o mapa de treino ainda tem { $length } mm (no papel) onde os objetos ficam com pouca folga; verifica-o no OOM
cli-kept-training = Mantido o mapa de treino { $path }, para que uma execução não substitua um que foi impresso ou entregue; apaga-o ou indica --force para o renovar

## OCAD

cli-ocad-kept = Mantido { $path } (pode conter o teu trabalho; --force substitui-o e guarda o antigo como .ocd.bak)
cli-ocad-old-candidates = O mapa OCAD ainda refere { $path } como mapa de fundo; esta execução preencheu-o com todos os candidatos. Os candidatos vêm agora também em oito camadas, cada uma num ficheiro (-candidates-*.ocd). O mapa OCAD lista-as depois de o substituíres com --force (o antigo fica como .ocd.bak), ou adiciona-as tu no OCAD como mapas de fundo.
cli-ocad-wrote = { $count ->
        [one] Escrito { $path } ({ $count } objeto)
        [many] Escrito { $path } ({ $count } de objetos)
       *[other] Escrito { $path } ({ $count } objetos)
    }
cli-ocad-left-out = Deixados fora dos mapas OCAD: { $skipped } objetos (sem símbolo para o OCAD, sem área, ou fora da área de desenho do OCAD de ±2 m) e { $dropped } partes de linha ou buracos degenerados.
cli-ocad-load-symbols = No OCAD, escolhe Symbol > Load Colors and Symbols From… e seleciona o conjunto de símbolos oficial{ $kind ->
        [forest] {" "}ISOM 2017-2
        [mtbo] {" "}ISMTBOM 2022
        [schoolyard] , o conjunto escolar da IOF 2019
       *[other] {" "}ISSprOM 2019
    }; este substitui os símbolos provisórios do freemapper pelos de igual número.

## select

cli-select-running = Seleção da área para { $path }: prime "Concluído" na página ou Ctrl+C para parar.
cli-select-no-browser = Não foi possível abrir o navegador ({ $error }); abre o endereço acima.

## find

cli-find-place = { $id }  { $name } ({ $category }={ $kind }): { $place }
cli-find-place-no-area = { $id }  { $name } ({ $category }={ $kind }; sem área, não pode ser uma área de mapa): { $place }
cli-find-hint = Cria o projeto com: freemapper init <dir> --osm { $id }
cli-find-no-area = Nenhum destes locais tem uma área que possa ser uma área de mapa. Desenha a área com: freemapper select <dir>
cli-find-nothing = nenhum local encontrado para "{ $query }"; tenta outro nome, ou desenha a área com: freemapper select <dir>

## adapters (ADR 0082). A finding of a manifest arrives in `{ $finding }` with its file, line, key
## and code, in English.

cli-adapter-skipped = aviso: o adaptador em { $folder } foi deixado de fora: { $finding }
cli-adapter-note = aviso: o adaptador em { $folder } carrega, mas: { $finding }
cli-adapter-from-project = aviso: o adaptador { $adapter } da pasta do projeto está em uso; pode contactar estes anfitriões: { $hosts }
cli-adapter-overlaps = aviso: o adaptador { $adapter } cobre também território de { $others }; os seus objetos entram nos mapas aí
cli-adapter-dir-relative = aviso: FREEMAPPER_ADAPTER_DIR não é um caminho absoluto ({ $path }); é ignorado
cli-adapters-no-project = aviso: { $path } não é uma pasta; não foram lidos adaptadores de um projeto
cli-adapters-export-unknown = o adaptador { $adapter } não é descrito por nenhum manifesto deste programa, por isso não há nada a exportar; `freemapper adapters list` mostra os identificadores
cli-adapters-export-taken = { $path } existe e não está vazia; exporte para uma pasta que ainda não exista
cli-adapters-export-done = Os { $count } ficheiros do adaptador { $adapter } foram escritos em { $path }. Contêm apenas o que o manifesto descreve; os endereços que estão no código do programa não estão lá.
cli-adapters-export-next = Altere os endereços em manifest.toml, verifique a pasta com `freemapper adapters check` e mova-a para { $path }: a partir do próximo arranque substitui o adaptador integrado, com um aviso. Se apagar a pasta, o integrado volta.
cli-adapters-overlaps = partilha território com: { $others }
cli-adapters-line = { $adapter }  { $name }  { $source }  revisão { $revision }  verificado { $checked }  anfitriões: { $hosts }
cli-adapters-source-built-in = integrado
cli-adapters-source-user = da tua pasta
cli-adapters-source-project = do projeto
cli-adapters-never-checked = nunca
cli-adapters-user-dir = Os teus adaptadores são lidos de { $path }
cli-adapters-no-user-dir = Este sistema não tem pasta para os teus adaptadores; FREEMAPPER_ADAPTER_DIR indica uma

## adapters allow-host (ADR 0110)

cli-allow-host-added = o freemapper pode agora consultar também { $host } para { $name }. A entrada está em { $file }; `freemapper adapters disallow-host { $adapter } { $host }` retira-a. Uma página de área ou um assistente de IA em execução lê a entrada quando for iniciado de novo
cli-allow-host-already = { $host } já está permitido para { $name }
cli-allow-host-declared = o adaptador de { $name } já nomeia { $host }; nada a permitir
cli-allow-host-refused = { $host } não pode ser permitido: { $reason }
cli-allow-host-unknown-adapter = não existe o adaptador integrado { $adapter }; os adaptadores integrados são: { $adapters }
cli-allow-host-folder-adapter = { $adapter } é um adaptador da tua pasta de adaptadores; acrescenta antes o anfitrião a `[net] hosts` do seu manifesto
cli-allow-host-no-config = este sistema não tem pasta de configuração para guardar anfitriões permitidos
cli-allow-host-write = não foi possível escrever { $file }: { $detail }
cli-allow-host-unreadable = não foi possível ler { $file } ({ $detail }); corrige ou remove primeiro o ficheiro; nada foi alterado
cli-disallow-host-removed = o freemapper já não consulta { $host } para { $name }
cli-disallow-host-absent = { $host } não estava permitido para { $name }; nada a retirar
cli-allowed-hosts-unreadable = aviso: não foi possível ler { $file } ({ $detail }); nenhum anfitrião extra é permitido
cli-allowed-hosts-ignored = aviso: { $file }: a entrada { $host } para { $adapter } é ignorada: { $reason }
cli-allowed-hosts-no-adapter = o freemapper não tem nenhum adaptador integrado com esse nome
cli-allowed-host-redundant = aviso: { $host } é agora um dos anfitriões que o adaptador de { $name } nomeia; a tua entrada em { $file } foi removida
cli-adapters-allowed = permitido por ti: { $hosts }

## adapters check. A finding arrives in `{ $finding }` as in the lines above. `{ $capability }` is
## a fixed word (`rasters`, `alkis-buildings`, `nas`, `osm`), the same in every language.

cli-check-adapter = adaptador { $adapter } ({ $name }), revisão { $revision }, anfitriões: { $hosts }
cli-check-error = erro: { $finding }
cli-check-warning = aviso: { $finding }
cli-check-passed = { $folder } passa na verificação
cli-check-passed-warnings = { $folder } passa na verificação, com { $count ->
        [one] { $count } aviso
        [many] { $count } de avisos
       *[other] { $count } avisos
    }
cli-check-failed = { $folder } falha na verificação
cli-check-no-folder = não existe a pasta { $folder }
cli-check-live-ok = { $capability } ok: { $detail }
cli-check-live-failed = { $capability } FALHOU: { $detail }
cli-check-live-not-asked = { $capability } não consultado: { $detail }
cli-check-live-box-outside = a caixa não fica dentro do limite do adaptador { $adapter }; uma verificação em direto consulta os serviços para um local que o adaptador cobre
cli-check-live-cannot = a verificação em direto não pode ser executada: { $detail }
cli-check-detail-not-declared = o adaptador não declara nenhum
cli-check-detail-stopped = uma parte anterior falhou
cli-check-detail-see-warnings = ver os avisos
cli-check-detail-outside-dataset = a caixa fica fora do conjunto de dados
cli-check-detail-objects = { $count ->
        [one] { $count } objeto
        [many] { $count } de objetos
       *[other] { $count } objetos
    }
cli-check-detail-layers = { $layers } camadas, { $count } objetos
cli-check-detail-trees = { $count ->
        [one] { $count } árvore
        [many] { $count } de árvores
       *[other] { $count } árvores
    }
cli-check-detail-extract = { $label }, dados de { $date }
cli-check-raster-orthophoto = ortofoto
cli-check-raster-terrain = modelo de terreno
cli-check-raster-surface = modelo de superfície
cli-check-raster-tiles = { $product }: { $count ->
        [one] { $count } mosaico
        [many] { $count } de mosaicos
       *[other] { $count } mosaicos
    }

## Lists in sentences

# A list in a sentence: its last item after the others, which are joined by commas.
cli-list-and = { $first } e { $last }

## Folder lock

cli-lock-held = outra execução do freemapper está a usar esta pasta (desde { $time }, iniciada por { $who }). Espera por ela ou para-a primeiro.
cli-lock-who-cli = o terminal
cli-lock-who-mcp = um agente de IA (MCP)
cli-lock-who-page = a página de seleção
cli-lock-who-unknown = outro programa
cli-lock-failed = não foi possível bloquear a pasta do projeto para esta execução: { $error }
cli-lock-stuck = há algo que não é um ficheiro de bloqueio no caminho e não pôde ser removido

## Run routes of the selection page

cli-run-bad-request = As opções da execução não são válidas: { $error }
cli-gui-not-built = Esta compilação do freemapper não tem a aplicação de ambiente de trabalho. Compile-a com `cargo build --release --features gui` ou use `freemapper select` para a página do navegador.
cli-run-no-project = Ainda não há nenhum projeto guardado nesta pasta. Guarda primeiro a área.
cli-run-already-running = Já está em curso uma execução ({ $job }) para este projeto. Espera que termine ou cancela-a primeiro.
cli-run-disk-stops = Não há espaço livre suficiente em disco para a descarga: { $messages }
cli-run-busy-elsewhere = Outro projeto deste programa está agora a executar um pipeline. Os projetos partilham a cache de descargas, por isso só corre uma execução de cada vez. Tenta de novo quando terminar.
cli-run-nothing-to-cancel = Nenhuma execução em curso, por isso não há nada a cancelar.
cli-run-unknown-job = Não existe a execução { $job } para este projeto.
cli-status-too-fast = Os pedidos de estado são demasiado frequentes. Pergunta no máximo cinco vezes por segundo.
cli-open-folder-failed = Não foi possível abrir a pasta ({ $error }).
cli-open-folder-no-opener = Este computador não tem programa para abrir pastas ({ $program }). Abre a pasta manualmente.
cli-open-folder-missing = A pasta do projeto ainda não existe. Guarda primeiro a área.
cli-open-folder-refused = O nome da pasta não é seguro para passar ao gestor de ficheiros.
cli-gratic-busy = Já há um mapa a caminho do Gratic.
cli-gratic-no-map = Este projeto ainda não tem mapa.
cli-gratic-too-large = O mapa tem mais de 13 MB. O Gratic não o aceita.
cli-gratic-unreadable = Não foi possível ler o mapa ({ $error }).
cli-gratic-refused = O Gratic não aceitou o mapa: { $message }
cli-gratic-no-answer = O Gratic não responde; o mapa pode não ter chegado. Verifique a ligação à internet e tente novamente.
cli-gratic-not-accepted = O mapa não foi aceite a tempo no Gratic. Nada foi enviado.
cli-gratic-closing = O mapa está a caminho do Gratic. Feche o freemapper quando tiver chegado.
cli-gratic-only-base = Só foi enviado o mapa base, sem as camadas de candidatos.
cli-gratic-left-out = Não enviadas, porque o ficheiro ficaria demasiado grande: { $layers }.
cli-gratic-broken = Não enviado, porque não foi possível ler o ficheiro ou escrevê-lo para o Gratic: { $layers }.
cli-gratic-why-refused = O Gratic não aceitou o ficheiro com as camadas: { $message }
cli-gratic-why-symbols = O mapa tem símbolos que o freemapper não consegue escrever para o Gratic, por exemplo próprios ou dois com o mesmo número.
cli-gratic-why-size = O mapa é demasiado grande para um ficheiro com camadas.
cli-save-running = Há uma execução em curso para este projeto. Guarda de novo quando terminar.
cli-select-port-busy = A porta { $port } em { $address } não pode ser usada ({ $error }); sem --port o programa escolhe uma porta livre
cli-save-unknown-kind = Tipo de mapa desconhecido "{ $kind }". Usa schoolyard, sprint ou forest.
cli-save-scale-too-large = A escala { $scale } é demasiado grande.
cli-save-bad-content = As definições de conteúdo não são válidas. Nada foi guardado.
cli-save-bad-photo-vegetation = Não é possível ler a definição da vegetação a partir da ortofoto: { $value }
cli-save-bad-paper-frames = As molduras de papel não são válidas. Nada foi guardado.
cli-save-paper-frames-no-project = Ainda não há nenhum projeto nesta pasta. Guarda primeiro uma área do mapa e depois as molduras de papel.
cli-map-image-none = Cria primeiro o mapa.
cli-map-image-gone = Esta pré-visualização já não está disponível.
cli-map-image-unreadable = Não foi possível ler a imagem da pré-visualização.
cli-map-image-running = Há uma execução em curso para este projeto. A pré-visualização pode ser calculada quando terminar.
cli-map-image-stale = O projeto guardado já não corresponde ao mapa gerado, por exemplo porque a área, o tipo de mapa ou a escala mudaram. Inicia primeiro uma execução que substitua o mapa ("Substituir o mapa existente" na página, ou freemapper run --force).
cli-map-image-superseded = Entretanto foi pedida uma pré-visualização mais recente, por isso esta não foi calculada.
cli-map-image-bad-content = As definições de conteúdo não são válidas.
cli-map-image-bad-request = O pedido de pré-visualização não é válido. Envia um objeto JSON, com as definições de conteúdo, se as houver.

## The area page (`web/`, ADR 0096). The page gets every `page-*` and `suite-*` message through
## `api/texts`; a `{ $name }` stays in the text and the page fills it in. No selectors: a count has
## two messages, `<id>-one` and `<id>-other`. AGENTS.md, the manual and scripts/browser-smoke.md quote
## these words.

page-title = freemapper – seleção da área
page-heading = Escolhe a área do mapa
page-update-available = O freemapper { $version } está disponível. Atualiza com
page-update-notes = Notas de versão
page-update-title = Atualização disponível
page-update-offer = O freemapper { $version } está disponível (tens o { $current }).
page-update-restart-note = O freemapper instala a versão assinada e reinicia. As alterações não guardadas perdem-se.
page-update-now = Atualizar agora
page-update-later = Mais tarde
page-update-installing = A transferir e verificar a nova versão…
page-update-restarted = O freemapper foi atualizado e reinicia com uma página nova (ou um endereço novo no terminal). Podes fechar este separador.
page-folder = Pasta do projeto
page-pick = Procurar um local
page-query-placeholder = p. ex. Clara-Zetkin-Schule Strausberg
page-search-button = Procurar
page-searching = A procurar …
page-no-results = Nada encontrado.
page-point-only = apenas um ponto, não uma área
page-draw = Desenha tu
page-rectangle = Retângulo
page-polygon = Polígono
page-finish-polygon = Fechar polígono
page-clear = Limpar
page-hint-rectangle = Clica em dois cantos opostos no mapa.
page-hint-polygon = Clica nos cantos um a seguir ao outro. Para fechar, clica no primeiro canto, faz duplo clique ou clica em "Fechar polígono". Esc cancela, Backspace remove o último canto.
page-hint-idle = Escolhe um local na pesquisa ou desenha tu a área.
page-summary = Área
page-source-osm = Do OpenStreetMap: { $name }
page-source-drawn = Desenhada à mão
page-size = Tamanho com margem: { $width } × { $height } m
page-tiles-one = { $n } mosaico: { $names }
page-tiles-other = { $n } mosaicos: { $names }
page-download = Descarga: cerca de { $mb } MB
page-download-none = Descarga: tudo já está na cache
page-download-details = O que é descarregado
page-cached = na cache
page-disk = Espaço em disco: { $volumes }
page-disk-volume = { $free } livres, cerca de { $needed } necessários
page-cache-volume = cache
page-project-volume = pasta do projeto
page-no-room = não cabe no disco
page-no-room-skip = Nem tudo cabe no disco (o freemapper mantém { $reserve } livres). A obtenção deixa de fora as partes assinaladas. Liberta primeiro espaço, se precisares delas:
page-no-room-stop = Espaço em disco insuficiente (o freemapper mantém { $reserve } livres). Sem as partes assinaladas não há mapa, por isso a obtenção para antes de descarregar seja o que for. Liberta primeiro espaço:
page-disk-unknown = o freemapper não consegue ler o espaço livre em disco ({ $error }). Obtém os dados sem essa verificação.
page-too-large = A área é demasiado grande: no máximo { $max } m por lado (com margem). Escolhe uma mais pequena.
page-outside = A área fica fora dos estados federados suportados ({ $states }); o freemapper ainda não tem fontes de dados para outras regiões.
page-outside-unknown = A área fica fora das regiões que o freemapper suporta; ainda não tem fontes de dados aí.
page-adapters-failed = Não é possível listar as fotografias aéreas ({ $detail }). O mapa mostra só o OpenStreetMap; tudo o resto funciona.
page-settings = Mapa
page-kind = Tipo de mapa
page-schoolyard = Mapa de recreio escolar (1:1000)
page-sprint = Mapa de sprint (1:4000)
page-forest = Mapa de floresta (1:15000)
page-sport = Desporto
page-foot = Orientação pedestre
page-mtbo = MTBO
page-scale = Escala 1:
page-scale-other = Outra escala…
page-scale-unusual-notice = Escala pouco habitual. Para este tipo de mapa, as habituais são { $usual }; o freemapper desenha-o de 1:{ $min } a 1:{ $max }. Os ficheiros nesta escala podem ficar fora da norma IOF. Confirma a escala.
page-scale-confirm = Eu sei; desenhar o mapa nesta escala
page-paper-format = Moldura de papel
page-paper-none = nenhuma
page-paper-orientation = Orientação
page-paper-landscape = horizontal
page-paper-portrait = vertical
page-paper-name-landscape = { $format } horizontal
page-paper-name-portrait = { $format } vertical
page-paper-keep = Manter moldura
page-paper-delete = Apagar
page-paper-help = A moldura só te ajuda a escolher a escala e a área; arrasta-a com o rato. A próxima execução escreve as molduras mantidas no modelo templates/paper-frame.omap. Um mapa novo referencia-o; um mapa existente não muda, aí abre o modelo no OpenOrienteering Mapper (Templates > Open template…).
page-paper-saved = Molduras de papel guardadas. A próxima execução escreve-as no modelo templates/paper-frame.omap. Um mapa novo referencia-o; num mapa existente, abre-o no OpenOrienteering Mapper (Templates > Open template…).
page-map-title = Título
page-contour-interval = Equidistância das curvas de nível
page-contour-auto = automática
page-steep-slope = Limite de declive
page-steep-slope-auto = automático (27°)
page-steep-slope-hint = A partir deste ângulo de declive o terreno conta como íngreme ao procurar taludes e rochedos. 27° (automático) serve para colinas, parques e cidades. Em cidades de rocha, desfiladeiros e pedreiras quase todas as encostas são íngremes, pelo que os taludes e rochedos se fundem numa só mancha e nenhum é encontrado; de 55° a 65° separa-os. Um valor demasiado alto mantém apenas as paredes mais íngremes.
page-face-slope = Limite de parede
page-face-slope-auto = automático (70°)
page-open-sources = Apenas fontes abertas
page-open-sources-hint = Deixa de fora as fontes com restrições de publicação: na Suécia os edifícios vêm do OpenStreetMap e não há ortofoto; na Flandres não há nuvens de pontos.
page-photo = Vegetação a partir da ortofoto
page-photo-off = Desativada
page-photo-candidates = Camada de candidatos
page-photo-training = Camada de candidatos e mapa de treino
page-photo-hint = Apenas para mapas de sprint. Um modelo estima as áreas de vegetação a partir da fotografia aérea e descarrega 98 MB na primeira vez. As áreas são estimadas: verifica-as no terreno.
page-face-slope-hint = A partir deste ângulo de declive o terreno é desenhado como superfície negra de parede rochosa. 70° (automático) serve para cidades de rocha como Adršpach (5,2 % da superfície). 65° dá mais superfícies negras e maiores, também em encostas íngremes (8,4 %). 75° deixa só paredes reais, com bordos irregulares (2,5 %). Um valor demasiado alto quase não deixa superfícies.
page-settings-fixed = O projeto já existe; o tipo de mapa, a escala e o título estão em freemapper.toml. A equidistância das curvas de nível ainda pode ser alterada.
page-save = Guardar
page-saving = A guardar …
page-saved = Guardado em freemapper.toml.
page-zone-changed = Guardado. A área fica agora noutra zona UTM; o freemapper volta a obter os seus dados na próxima execução.
page-provider-changed = Guardado. Outro fornecedor de dados serve a altimetria e as imagens aéreas da nova área; o freemapper volta a obter os seus dados na próxima execução.
page-save-stale = freemapper.toml foi alterado noutra janela ou por outro programa desde que esta página o leu. Nada foi guardado; a página conhece agora o estado guardado. Guarda de novo para o substituir pela área mostrada aqui.
page-has-map = O mapa existente (.omap) fica como está; o freemapper cria novos modelos e candidatos para a nova área. A opção "Substituir o mapa existente" abaixo (ou "freemapper run --force") refaz também o mapa e guarda o antigo como .omap.bak.
page-done = Concluído
page-source = Código-fonte (AGPL-3.0-or-later)
page-closed = Concluído. Podes fechar esta janela.
page-next = A seguir: freemapper run "{ $dir }"
page-made-files = Criados: { $files }. Pasta: { $dir }
page-back-to-agent = Diz ao teu assistente de IA que a área está guardada.
page-nothing-saved = Nada foi guardado.
page-failed = Erro: { $error }
page-layer-osm = OpenStreetMap
page-layer-aerial-of = Fotografia aérea { $state } ({ $agency })
page-coverage-layer = Cobertura
page-coverage-terrain = sem modelo do terreno
page-coverage-cadastre = sem cadastro oficial
page-coverage-osm = apenas OpenStreetMap

## The "Create the map" block of the area page (ADR 0090)

page-content-heading = O que vai para o mapa
page-content-help = O perfil decide o que vai diretamente para o mapa e o que fica como candidato a verificar. A escolha para um grupo sobrepõe-se ao perfil. É guardada com a área.
page-content-profile-legend = Perfil
page-content-profile-safe = Seguro
page-content-profile-safe-hint = Cada objeto fica onde a construção o põe: os edifícios e as áreas do cadastro vão para o mapa; muros, vedações, árvores e muito do OpenStreetMap (lagos, caminhos sem superfície conhecida) ficam como candidatos.
page-content-profile-balanced = Equilibrado
page-content-profile-balanced-hint = Os objetos do cadastro, dos registos e do levantamento de ruas vão para o mapa, com as curvas de nível e as áreas proibidas ao longo das linhas ferroviárias. Muros, vedações, sebes, taludes, escadas, água, árvores, monumentos, passagens, caminhos e linhas ferroviárias vêm também do OpenStreetMap. O mobiliário urbano, as outras áreas proibidas e as formas do modelo de terreno ficam como candidatos.
page-content-profile-full = Completo
page-content-profile-full-hint = Tudo vai para o mapa, como na impressão de verificação; só ficam de fora os candidatos escondidos.
page-content-groups-legend = Por grupo
page-content-groups-help = "Como no perfil" segue o perfil. O que isso significa para um grupo depende da origem de cada objeto.
page-content-place-profile = Como no perfil
page-content-place-map = Mapa
page-content-place-candidates = Candidato
page-content-place-off = Desligado
page-content-group-walls = Muros
page-content-group-fences = Vedações
page-content-group-hedges = Sebes
page-content-group-slopes = Taludes e rochedos
page-content-group-stairs = Escadas
page-content-group-trees = Árvores e grupos de árvores
page-content-group-water-features = Água, fontes e nascentes
page-content-group-monuments = Torres, monumentos e linhas elétricas
page-content-group-furniture = Mobiliário urbano e candeeiros
page-content-group-passages = Passagens
page-content-group-contours = Curvas de nível
page-content-group-landforms = Colinas, depressões, taludes e rochedos do modelo de terreno
page-content-group-vegetation = Vegetação a partir de nuvens de pontos laser (descarrega cerca de 40 a 600 MB por km²)
page-content-group-out-of-bounds = Áreas proibidas
page-content-group-paths = Caminhos e linhas ferroviárias
page-content-group-streets = Ruas e praças
page-run-heading = Criar o mapa
page-preview-heading = Pré-visualização do mapa
page-preview-stored = Como foi gerado da última vez.
page-preview-live = Com as definições desta página, ainda não guardadas.
page-preview-live-saved = Com as definições guardadas, ainda não geradas numa execução.
page-preview-computing = A calcular …
page-preview-none = Ainda não foi gerado nenhum mapa.
page-preview-later = Este mapa ainda não tem pré-visualização. Vem com a próxima execução que escrever o mapa.
page-preview-stale = A área, o tipo de mapa ou a escala mudaram desde que o mapa foi gerado. A imagem ainda mostra o mapa como foi gerado da última vez; uma nova pré-visualização precisa de uma execução com "Substituir o mapa existente".
page-preview-area-unsaved = A área desta página ainda não está guardada. A imagem mostra o mapa como foi gerado da última vez; a nova área precisa de uma execução com "Substituir o mapa existente".
page-preview-run = Como foi gerado da última vez. A página atualiza a imagem quando a execução terminar.
page-preview-open = Abrir em tamanho real
page-preview-alt = Pré-visualização dos objetos do mapa
page-opt-ocad = Escrever um projeto inicial para OCAD
page-help-ocad = Para quem continua a trabalhar no OCAD.
page-opt-pdf = PDF para impressão
page-help-pdf = Só os objetos do mapa, sem candidatos.
page-opt-pdf-candidates = Impressão de verificação com todos os candidatos
page-opt-training = Mapa de treino
page-help-training = O mapa e todos os candidatos, limpos para serem impressos tal como estão; com OCAD também como ficheiro OCAD.
page-views-heading = Vistas do mapa de treino
page-view-no-paths = Sem caminhos (mapa Ultimate)
page-view-brown-only = Só castanho (orientação por curvas de nível)
page-view-no-north-lines = Sem linhas norte
page-view-custom = Outra vista
page-help-views = Cada vista marcada é mais um ficheiro junto ao mapa de treino, `<name>-training-<view>.omap` e o seu PDF, com OCAD também um ficheiro OCAD. Outra vista é `no:505,506` (omitir símbolos) ou `only:101,102` (manter só estes); `+` combina vistas. O título, a escala e as fontes ficam sempre.
page-help-views-forest = Sem caminhos e só castanho servem apenas para mapas de floresta.
page-opt-scale-bar = Barra de escala nos PDF
page-help-scale-bar = Os mapas alemães normalmente não a têm.
page-opt-sources = Linhas de fontes nos PDF
page-sources-auto = automáticas
page-sources-full = completas
page-sources-credit-only = só freemapper
page-warn-credit-only = Os PDF passam então a nomear só o freemapper. As licenças dos dados (ODbL, dl-de/by-2-0) exigem atribuição quando passas o mapa a outros; então nomeias tu as fontes. ATTRIBUTION.txt lista-as todas.
page-need-pdf = A barra de escala e as linhas de fontes só se aplicam quando se cria um PDF.
page-opt-offline = Só cache, sem rede
page-opt-force = Substituir os mapas existentes
page-help-force = O mapa e, com "Mapa de treino" marcado, o mapa de treino. Os ficheiros antigos ficam como .omap.bak.
page-opt-permits = Notas de licenciamento
page-help-permits = Unidades administrativas, áreas protegidas e a quem perguntar, em permits.md. Uma indicação, não aconselhamento jurídico.
page-run-start = Criar mapa
page-run-again = Criar de novo
page-run-cancel = Cancelar
page-run-cancelling = A cancelar …
page-warnings-heading = Avisos
page-where-files = Os ficheiros estão na pasta do projeto:
page-open-folder = Abrir pasta
page-log-label = Registo da execução
cli-gui-log-wrap = Quebrar linhas longas
cli-gui-close-running = Há uma execução em curso. Cancele-a ou aguarde que termine e depois feche a janela.
cli-gui-terrain-heading = Terreno
page-force-title = Substituir os mapas existentes?
page-force-text = O mapa existente é substituído e, com "Mapa de treino" marcado, o mapa de treino também. As tuas edições não se perdem: os ficheiros antigos ficam na pasta do projeto como .omap.bak. Continuar?
page-force-cancel = Cancelar
page-force-confirm = Substituir
page-step-fetch = A obter dados
page-step-derive = A calcular os modelos
page-step-map = A escrever o mapa
page-step-ocad = A escrever o projeto OCAD
page-step-pdf = A escrever o PDF
page-step-pdf-candidates = A escrever a impressão de verificação
page-step-training = A escrever o mapa de treino
page-step-permits = A escrever as notas de licenciamento
page-step-line = Passo { $index } de { $total }: { $label }
page-starting = A execução está a começar …
page-file-kind-map = mapa
page-file-kind-template = modelo
page-file-kind-ocad = mapa OCAD
page-file-kind-ocad-candidates = candidatos OCAD
page-file-kind-pdf = PDF
page-file-kind-pdf-candidates = impressão de verificação
page-file-kind-training-map = mapa de treino
page-file-kind-training-pdf = PDF do mapa de treino
page-file-kind-training-ocad = mapa de treino OCAD
page-file-kind-training-view-map = vista do mapa de treino
page-file-kind-training-view-pdf = PDF da vista do mapa de treino
page-file-kind-training-view-ocad = vista do mapa de treino OCAD
page-file-kind-preview = pré-visualização do mapa
page-file-kind-permits = notas de licenciamento
page-file-line = { $path } ({ $kind }, { $size })
page-result-done = Concluído. Os ficheiros foram escritos.
page-result-failed = A execução falhou: { $error }
page-result-failed-kept = O que foi escrito fica na pasta do projeto; uma nova execução continua a partir daí.
page-result-cancelled = Cancelado. O que já foi descarregado fica na cache; uma nova execução continua a partir daí.
page-result-title-done = Mapa criado
page-result-title-failed = A execução falhou
page-result-title-cancelled = Execução cancelada
page-kept-map = O mapa existente ficou como estava. "Substituir o mapa existente" refá-lo e guarda o antigo como .omap.bak.
page-kept-training = O mapa de treino existente ficou como estava. "Substituir o mapa existente" refaz o mapa e o mapa de treino e guarda os antigos como .bak.
page-no-files = Não foram criados ficheiros.
page-opened-folder = A pasta está aberta.
page-open-failed = { $message } Pasta: { $dir }
page-gratic-open = Abrir no Gratic
page-gratic-title = Abrir o mapa no Gratic
page-gratic-text = O Gratic (gratic.app) é um editor de mapas no navegador. É preciso ter uma conta. O freemapper envia o mapa tal como está guardado na pasta do projeto, com as camadas de candidatos, que lá começam ocultas. Os modelos e a ortofoto do projeto não são enviados; o fundo são as imagens aéreas da Esri. O envio acontece só depois de «Accept» no Gratic. De cada vez é criado lá um mapa novo; as alterações feitas no Gratic não voltam.
page-gratic-restricted = Este mapa pode conter dados com restrições de publicação. Um mapa com «Apenas fontes abertas» não contém nenhuns.
page-gratic-continue = Continuar
page-gratic-waiting = À espera de «Accept» no Gratic …
page-gratic-sending = A enviar o mapa …
page-gratic-done = O mapa chegou ao Gratic.
page-gratic-retry = Tentar novamente
page-gratic-no-browser = O Gratic não abriu no navegador. Talvez o navegador bloqueie janelas pop-up. Nada foi enviado.
page-why-no-area = Escolhe primeiro uma área.
page-why-checking = A pré-visualização está a ser calculada …
page-why-too-large = A área é demasiado grande.
page-why-outside = A área fica fora dos estados federados suportados.
page-why-disk = Espaço livre em disco insuficiente (ver acima).
page-why-running = Há uma execução em curso.
page-err-scale-bar-no-pdf = A barra de escala precisa de um PDF.
page-err-sources-no-pdf = As linhas de fontes precisam de um PDF.
page-save-failed = A área não está guardada; nenhuma execução foi iniciada.
page-poll-lost = Sem resposta do servidor. O freemapper continua a tentar.
page-run-unknown = O servidor já não conhece esta execução.

## The shared modules of the suite's pages (core ADR 0030)

suite-banner-dismiss = Dispensar

## update (spec 3.4 to 3.6)

update-source-build = Este freemapper foi compilado a partir do código-fonte. Atualiza-o com git pull e cargo build --release --locked.
update-current = O freemapper { $version } está atualizado.
update-available = O freemapper { $new } está disponível (tens o { $old }), publicado em { $released }.
update-details =
    Notas de versão: { $notes }
    Descarga: { $size } MB
update-decimal-separator = ,
update-ask = Instalar agora? [s/N]
update-not-installed = Nada foi instalado.
update-needs-yes = a entrada não é um terminal, por isso o freemapper não pode perguntar antes de instalar; executa freemapper update --yes para instalar sem perguntar
update-installing = a descarregar e verificar o freemapper { $version }
update-done = freemapper atualizado de { $old } para { $new }. Notas de versão: { $notes }
update-mcp-restart = Um servidor MCP em execução mantém a versão antiga até o assistente de IA o reiniciar.
update-rolled-back = Voltou-se ao freemapper { $version }. A versão que deixaste fica guardada como { $path }.
update-not-writable = não é possível escrever na pasta do programa { $path }, e o freemapper não pede direitos de administrador. Descompacta aí a nova versão manualmente, ou move o freemapper para uma pasta onde possas escrever.
update-too-old = o freemapper { $new } não pode ser instalado pela autoatualização de { $old }; instala manualmente { $needed } ou mais recente, ver { $notes }
update-busy = outra atualização ou reversão está a decorrer na pasta do programa (ficheiro de bloqueio { $path }); espera que termine e tenta de novo
update-bad-signature = não foi possível verificar a versão ({ $error }); nada foi instalado
update-check-bad-signature = não foi possível verificar a versão mais recente do freemapper ({ $error }); nada foi instalado
update-no-manifest = a versão mais recente não se consegue instalar sozinha (não tem manifesto de atualização); descarrega-a de { $page }
update-no-manifest-version = a versão { $version } não existe ou não se consegue instalar sozinha (não tem manifesto de atualização); ver { $page }
update-no-asset = a versão não tem programa para este sistema ({ $platform }); nada foi instalado
update-no-previous = não há versão anterior para onde voltar ({ $path } não existe)
update-failed = a atualização falhou: { $error }
update-mode-set = Modo de atualização definido como { $mode } em { $path }.
update-mode-env = FREEMAPPER_UPDATE={ $value } sobrepõe-se a esta definição enquanto estiver definido.
update-mode-failed = não foi possível escrever { $path }: { $error }
update-notice = O freemapper { $new } está disponível (tens o { $old }). Atualiza com: freemapper update
update-applies-next-start = A nova versão aplica-se a partir do próximo arranque do freemapper.
update-install-failed = o freemapper { $new } não foi instalado: { $error }
update-no-config-dir = nenhuma pasta de configuração neste sistema; define FREEMAPPER_CONFIG_DIR
cli-update-ui-source = Este freemapper foi compilado a partir do código-fonte. Atualiza-o com git pull e cargo build --release --locked.
cli-update-ui-manual = Esta versão não consegue atualizar-se sozinha para a nova. Instala à mão a { $needed } ou mais recente; as notas de versão explicam como.
cli-update-ui-not-writable = O freemapper não consegue escrever na pasta do programa { $path }. Descompacta aí a nova versão à mão ou move o freemapper para uma pasta onde possas escrever.
cli-update-ui-run-going = Está a ser criado um mapa. Atualiza quando terminar.
cli-update-ui-busy = Está a ser instalada uma atualização. Espera até o freemapper reiniciar.
cli-update-ui-none = Não há nenhuma atualização que este programa possa instalar.
cli-update-ui-restart-failed = A atualização está instalada, mas o freemapper não conseguiu reiniciar ({ $error }). Inicia-o tu.
mcp-adapter-note = Nota para a pessoa: ao arrancar, o servidor freemapper encontrou isto nas pastas de adaptadores. Passa-o à pessoa; ela corrige a pasta ou remove-a e depois reinicia o servidor.
    { $lines }
update-mcp-note = Nota para a pessoa: o freemapper { $new } está disponível (este é o { $old }). Pergunta-lhe antes de chamar install_update.
update-mcp-needs-confirm = nada foi instalado; pergunta primeiro à pessoa e chama install_update com confirm: true quando ela concordar
update-mcp-note-manual = Nota para a pessoa: o freemapper { $new } está disponível (este é o { $old }), mas install_update não o consegue instalar; instala manualmente { $needed } ou mais recente, ver { $notes }
update-mcp-note-bad-signature = Nota para a pessoa: não foi possível verificar a versão mais recente do freemapper ({ $error }); nada foi instalado. Diz-lho e não a instales de outra forma.
update-mcp-restart-now = Reinicia agora o servidor MCP do freemapper; ainda executa a versão antiga.

## Errors. In English each text equals the message of the library's error type, which stays
## English for logs and tests. Parts that other programs word (the operating system, parsers,
## servers) arrive in variables and stay as they are.

cli-error-prefix = erro
error-cancelled = cancelado
cli-cancelled-kept = cancelado; mantidos: { $files }
error-io = { $path }: { $message }
error-io-disk-full = o disco está cheio, por isso o freemapper não pôde escrever { $path }. Liberta espaço e tenta de novo

## Errors: project

error-project-already-exists = o projeto já existe: { $path }
error-project-map-exists = o mapa já existe (pode conter o teu trabalho); usa --force para o substituir: { $path }
error-project-invalid-scale = escala 1:{ $scale } inválida
error-project-photo-vegetation-kind = a vegetação a partir do ortofoto é só para mapas de sprint
error-project-invalid-contour-interval = equidistância das curvas de nível { $interval } m inválida em freemapper.toml; tem de estar entre 0,25 m e 100 m
error-project-invalid-steep-slope = limite de declive { $slope }° inválido em freemapper.toml; tem de estar entre 15° e 80°
error-project-invalid-face-slope = limite de parede { $slope }° inválido em freemapper.toml; tem de estar entre 55° e 85°
error-project-invalid-green-thresholds = limiares de verde inválidos { $given }; indique três ou cinco percentagens de 1 a 100, como 20,35,50 ou 20,35,50,35,56, crescentes nas três primeiras e nas duas últimas
error-project-invalid-paper-frame-centre = centro de moldura de papel inválido, lon { $lon }, lat { $lat }; tem de ser um lugar na Terra
error-project-scale-not-allowed = a escala 1:{ $scale } não é permitida para mapas de { $kind }; usa { $allowed }
error-project-unusual-scale-unconfirmed = a escala 1:{ $scale } não é habitual para mapas de { $kind } (as habituais são { $usual }), e os ficheiros nesta escala podem ficar fora da norma IOF; confirma a escala com --accept-unusual-scale (accept_unusual_scale no MCP) para a usar
word-kind-schoolyard = recreio escolar
word-kind-sprint = sprint
word-kind-forest = floresta
word-scale-range = 1:{ $min } a 1:{ $max }
error-project-toml = ficheiro de projeto inválido: { $message }
error-project-unknown-adapter = o ficheiro de projeto nomeia o adaptador "{ $adapter }", que este freemapper não tem; um freemapper mais recente pode trazê-lo (`freemapper update`), ou vem da tua pasta de adaptadores (`freemapper adapters list` mostra-o) ou, com --adapters-from-project na linha de comandos, da pasta `adapters` do projeto (só para um projeto em que confies)
error-project-not-fetched = ainda não foram obtidos mosaicos; executa primeiro `freemapper fetch`
error-project-ocd = exportação OCAD: { $message }
error-project-pdf = PDF: { $message }
error-project-template-outdated = { $path }: a imagem e o world file não correspondem à área do mapa; executa `freemapper derive` de novo
error-project-tiles-outdated = a área do mapa precisa dos mosaicos { $tiles }, que não foram obtidos; executa `freemapper fetch`
error-project-buildings-not-fetched = nenhum edifício ALKIS guardado para esta área do mapa; executa primeiro `freemapper fetch` com rede
error-project-orthophoto-not-fetched = nenhuma ortofoto guardada para esta área do mapa; executa primeiro `freemapper fetch` com rede
error-project-terrain-not-fetched = nenhum modelo de terreno guardado para esta área do mapa; executa primeiro `freemapper fetch` com rede
error-project-terrain-required = um mapa de floresta precisa de um modelo do terreno e esta região ainda não tem nenhum; faça ali um mapa de sprint ou de pátio escolar, ou espere até o estado publicar as altitudes
error-project-mtbo-terrain-required = Um mapa MTBO requer um modelo do terreno. Ainda não há um para esta zona.
error-project-credentials-missing = os dados de { $name } exigem um login: defina as variáveis de ambiente { $user_env } (o nome de utilizador) e { $password_env } (a palavra-passe); a conta tem de ter encomendado: { $products }
error-project-tiles-to-download = o modelo do terreno { $source } só pode ser descarregado depois de iniciar sessão. Mosaicos em falta: { $count }. Inicie sessão na página de cada mosaico, descarregue-o (cerca de { $size } MB), coloque-o em { $folder } e execute o freemapper de novo: { $tiles }. A lista também está em { $file }
error-project-candidates-outdated = os candidatos OSM guardados não cobrem a área do mapa; executa `freemapper fetch`
error-project-stored = { $path }: { $message }; executa `freemapper fetch` de novo
error-project-area-too-large = a área do mapa mais a margem é { $width } × { $height } m, mais do que { $limit } m por lado; reduz a área do mapa ou buffer_m em freemapper.toml
error-project-orthophoto-too-large = a ortofoto desta área do mapa precisaria de cerca de { $needed } MiB para ser descodificada (a 0,2 m por pixel), mais do que o limite de { $limit } MiB; aumenta-o com FREEMAPPER_MAX_IMAGE_MIB=<MiB> (0: sem limite) ou reduz a área do mapa ou buffer_m em freemapper.toml
error-project-area-crosses-country = a área do mapa fica dos dois lados de uma fronteira entre países; os mapas que atravessam uma fronteira ainda não são suportados, por isso desenha a área dentro de um só país
error-project-permits-not-for-region = as notas de licenciamento ainda não estão disponíveis para esta região: consultam serviços alemães e nomeiam autoridades alemãs
error-project-outside-coverage = a área do mapa fica fora dos estados federados suportados ({ $states }); por enquanto o freemapper só tem fontes de dados para esses

## Errors: disk space

error-space-required = espaço em disco insuficiente para { $part }. Precisa de { $needed }, mas { $path } só tem { $left } livres além da reserva de { $reserve }. Liberta espaço e executa `freemapper fetch` de novo
error-space-skipped = o freemapper ignora { $part } por falta de espaço em disco. Precisa de { $needed }, mas { $path } só tem { $left } livres além da reserva de { $reserve }. Liberta espaço e executa `freemapper fetch` de novo
word-part-map-data = os dados de mapa ALKIS e OSM
word-part-terrain = o modelo de terreno
word-part-orthophoto = a ortofoto
word-part-surface = o modelo de superfície para o modelo nDSM
word-part-osm-update = a atualização do extrato OSM da cache
word-part-k-five = o modelo de mapa K5 de Berlim
word-part-berlin-layers = as estruturas ALKIS de Berlim, o cadastro de árvores, o levantamento de ruas e as camadas de pontos
word-part-state-layers = as estruturas ALKIS completas, os objetos do modelo de paisagem e os cadastros de árvores
word-part-point-cloud = as nuvens de pontos laser para os candidatos de vegetação
word-part-photo-model = o modelo de fotografias aéreas

## Errors: downloads

error-fetch-http = a descarga de { $url } falhou: { $message }
error-fetch-http-temporary = a descarga de { $url } falhou: { $message }. O serviço provavelmente está sobrecarregado ou em manutenção; o freemapper tentou até { $attempts } vezes. Execute novamente dentro de alguns minutos; o que já foi descarregado é mantido. Falhas conhecidas dos serviços: https://freemapper.de/
error-fetch-corrupt-archive = a descarga de { $url } não é um arquivo de mosaicos completo: { $message }
error-fetch-checksum = descarga de { $url }: a soma de verificação SHA-256 não coincide; o ficheiro não é utilizado
error-fetch-corrupt-extract = a descarga de { $url } não é um extrato OSM completo: { $message }
error-fetch-tiles-not-covered = { $count ->
        [one] o mosaico { $tiles } não é coberto pelos mosaicos publicados; reduz a área do mapa ou buffer_m em freemapper.toml
        [many] os mosaicos { $tiles } não são cobertos pelos mosaicos publicados; reduz a área do mapa ou buffer_m em freemapper.toml
       *[other] os mosaicos { $tiles } não são cobertos pelos mosaicos publicados; reduz a área do mapa ou buffer_m em freemapper.toml
    }
error-fetch-missing-offline = { $count ->
        [one] offline e não está na cache: mosaico { $tiles } de { $product }; executa `freemapper fetch` com rede
        [many] offline e não estão na cache: mosaicos { $tiles } de { $product }; executa `freemapper fetch` com rede
       *[other] offline e não estão na cache: mosaicos { $tiles } de { $product }; executa `freemapper fetch` com rede
    }
word-product-orthophoto = ortofoto (DOP20)
word-product-dtm = modelo de terreno (DGM1)
word-product-image-dsm = modelo de superfície (bDOM)
word-product-saxony-dtm = modelo de terreno (GeoSN DGM1)
word-product-saxony-dsm = modelo de superfície (GeoSN DOM1)
error-fetch-osm-extract-missing = nenhum extrato OSM na cache; executa `freemapper fetch` com rede
error-fetch-not-found = { $name } não encontrado no servidor
error-fetch-refused = { $url }: o servidor recusou o pedido (HTTP { $status })
error-fetch-refused-detail = { $url }: o servidor recusou o pedido (HTTP { $status }): { $detail }
error-fetch-too-large = a descarga de { $url } é maior do que { $limit } MB; interrompida
error-fetch-not-stored = nenhum dado guardado para esta área do mapa ({ $label }): { $path } não existe, não pode ser lido ou não a cobre; executa primeiro `freemapper fetch` com rede
error-fetch-range-ignored = { $url }: o servidor ignorou o intervalo de bytes { $range } (HTTP { $status })
error-fetch-not-allowed = { $url }: o freemapper não envia pedidos para este endereço: { $reason }
error-fetch-host-not-named-allow = { $target }: o freemapper não envia pedidos para este endereço: o adaptador de { $name } não nomeia o anfitrião { $host }{ $from }. Se o serviço se mudou para aí, permite o anfitrião com `freemapper adapters allow-host { $adapter } { $host }` e comunica-o em https://github.com/HenryJobst/freemapper/issues
error-fetch-host-not-named-manifest = { $target }: o freemapper não envia pedidos para este endereço: o adaptador { $adapter } não nomeia o anfitrião { $host }{ $from }. Se o serviço se mudou para aí, acrescenta o anfitrião a `[net] hosts` do manifesto do adaptador
error-fetch-host-redirected-from = {" "}({ $url } redireciona para lá)
error-reason-not-a-host-name = não é um nome de anfitrião
error-reason-not-ascii = um nome fora do ASCII tem de ser escrito na sua forma xn--
error-reason-not-a-dns-name = não é um nome DNS
error-reason-no-domain = um nome deste computador ou sem domínio
error-reason-local-name = um nome da rede local
error-reason-ip-address = um endereço IP, não um nome DNS
error-reason-unexpected-character = carácter inesperado
error-reason-not-https = não é https
error-reason-user-info = informação de utilizador
error-reason-port = uma porta diferente de 443
error-reason-host-not-declared = o anfitrião não é um dos anfitriões declarados
error-reason-local-address = um endereço deste computador ou da rede local, não de um servidor na internet
error-reason-too-many-redirects = mais de { $count } redirecionamentos
error-reason-redirect-nowhere = um redirecionamento (HTTP { $status }) para lado nenhum
error-fetch-currency-csv = linha { $line } do CSV de atualidade: { $message }
error-alkis = dados ALKIS inválidos: { $message }
error-osm = dados OSM: { $message }

## Errors: templates and rasters

error-derive-zip = arquivo de mosaicos: { $message }
error-derive-image = imagem: { $message }
error-derive-no-tiles = nenhum mosaico de onde derivar
error-derive-area-too-large = área do mapa demasiado grande para um só modelo: { $width } × { $height } píxeis (no máximo { $limit } por lado); reduz a área do mapa ou buffer_m em freemapper.toml
error-derive-photo-model = modelo de fotografia aérea: { $message }
error-raster-world-file = world file inválido: { $message }
error-raster-misaligned = os rasters não estão alinhados na mesma grelha de píxeis: { $message }
error-raster-pixel-size = os rasters têm tamanhos de píxel diferentes: { $message }

## Errors: map area, georeferencing, map file, OCAD file

error-area-geojson = GeoJSON inválido: { $message }
error-area-no-polygon = o GeoJSON não contém nenhum polígono
error-area-multi-polygon = MultiPolygon com { $parts } partes; divide a área do mapa em polígonos individuais
error-area-out-of-range = coordenada fora do intervalo: lat { $lat }, lon { $lon }
error-area-not-an-area = não é uma área de mapa utilizável: { $message }
error-georef-date = a data { $date } está fora da validade do World Magnetic Model
error-georef-map-range = o ponto E { $easting } N { $northing } fica fora do intervalo de coordenadas do mapa
error-omap-xml = XML do OOM inválido: { $message }
error-omap-missing-element = elemento <{ $name }> não encontrado
error-ocd-duplicate-symbol = o número de símbolo { $symbol } é usado duas vezes
error-ocd-unknown-symbol = um objeto refere o símbolo { $symbol }, que não está no ficheiro
error-ocd-wrong-type = um objeto do símbolo { $symbol } tem o tipo errado para o seu símbolo

## The help (`--help`). The English texts equal the doc comments in `src/main.rs`; a test compares them.

cli-heading-usage = Utilização:
cli-heading-commands = Comandos:
cli-heading-options = Opções:
cli-heading-arguments = Argumentos:
cli-help-possible-values = valores possíveis
cli-help-default = predefinição
cli-arg-help = Mostrar a ajuda
cli-arg-version = Mostrar a versão
cli-help-help = Mostrar a ajuda de um comando
cli-arg-help-command = O comando cuja ajuda se mostra, por exemplo run
cli-parse-hint = Para mais informação, experimenta '--help'.
cli-double-click-start = O freemapper abre no navegador a página onde você escolhe a área do mapa. A pasta do projeto é { $path }. Feche esta janela para encerrar o programa.
cli-parse-unknown-argument = argumento inesperado { $arg }
cli-parse-missing-required = falta um argumento obrigatório: { $args }
cli-parse-invalid-value = valor { $value } inválido para { $arg }
cli-parse-invalid-value-choices = valor { $value } inválido para { $arg }; valores possíveis: { $values }
cli-parse-invalid-subcommand = comando desconhecido { $value }
cli-parse-missing-subcommand = é necessário um comando
cli-parse-too-many-values = valor inesperado { $value } para { $arg }
cli-parse-argument-conflict = { $arg } não pode ser usado com { $other }

help-freemapper = Cria projetos iniciais para o OOM a partir de geodados
help-freemapper-lang = Idioma dos textos do programa, `de` ou `en` (predefinição: FREEMAPPER_LANG, depois o idioma do sistema, depois inglês)
help-init = Criar uma pasta de projeto para uma área de mapa
help-init-dir = Pasta de projeto a criar
help-init-geojson = Ficheiro GeoJSON com o polígono da área do mapa (EPSG:4326)
help-init-osm = Objeto OSM da área do mapa, p. ex. way/992423119
help-init-place = Nome do local, p. ex. "Clara-Zetkin-Schule Strausberg"; o freemapper usa a melhor correspondência com uma área
help-init-part = Que parte de uma área OSM de várias partes separadas usar (1 é a maior)
help-init-kind = Tipo de mapa
help-init-scale = Denominador da escala de um novo projeto: recreio escolar 1000; sprint 500–8000 (habituais 3000, 4000, 5000; predefinição 4000); floresta 5000–25000 (habituais 7500, 10000, 15000; predefinição 15000); outras escalas exigem --accept-unusual-scale
help-init-accept-unusual-scale = Confirma uma escala que não é habitual para o tipo de mapa (os ficheiros nessa escala podem ficar fora da norma IOF)
help-select-scale = Denominador da escala de um novo projeto: recreio escolar 1000; sprint 500–8000 (habituais 3000, 4000, 5000; predefinição 4000); floresta 5000–25000 (habituais 7500, 10000, 15000; predefinição 15000); a página pede que confirmes qualquer outra escala
help-init-title = Título do mapa para a informação marginal (predefinição: o nome da pasta)
help-export = Escrever o projeto inicial (mapa OOM, modelos, atribuição) numa pasta de projeto
help-export-dir = Pasta do projeto
help-arg-force = Substituir um ficheiro de mapa existente e guardar o antigo como `<name>.omap.bak`
help-export-ocad = Escrever também um ponto de partida OCAD em `ocad/` (formato OCAD 12); um mapa OOM existente fica então, a menos que indiques --force
help-export-pdf = Escrever também `<name>.pdf`, o mapa para impressão (só os objetos do mapa, sem candidatos); um mapa OOM existente fica então, a menos que indiques --force
help-export-pdf-candidates = Escrever também `<name>-candidates.pdf`, a impressão de verificação: o mapa com todos os candidatos, fiel à posição; um mapa OOM existente fica então, a menos que indiques --force
help-export-training = Escrever também o mapa de treino `<name>-training.omap` e o seu PDF `<name>-training.pdf`: o mapa e todos os candidatos, limpos para serem impressos tal como estão; com --ocad também `ocad/<name>-training.ocd`. Um mapa OOM existente fica então, a menos que indiques --force, e --force substitui também um mapa de treino existente
help-export-view = Com --training: escrever também o mapa de treino sem o que uma vista omite, como `<name>-training-<view>.omap` e o seu PDF (com --ocad também um ficheiro OCAD). Vistas: `no-paths` (sem estradas, caminhos, escadas), `brown-only` (só símbolos castanhos e a moldura), `no-north-lines`, ou uma lista `no:<codes>` / `only:<codes>`; combina com `+`. Repete a opção para vários ficheiros
help-export-pdf-scale-bar = Desenhar a barra de escala nos PDF (desligada por predefinição, os mapas alemães normalmente não a têm; o número da escala fica no bloco de título)
help-export-pdf-sources = Linhas de fontes nos PDF: `auto` imprime a lista completa e só a encurta quando ocuparia mais de 5 linhas, `full` nunca encurta, `credit-only` imprime só a linha de créditos do freemapper (a ODbL e a dl-de/by-2-0 pedem então que nomeies as fontes ao passares o mapa a outros). ATTRIBUTION.txt lista sempre todas as fontes
help-fetch = Descarregar os dados da área do mapa (ortofoto, modelo de terreno, nDSM, edifícios ALKIS, OSM)
help-fetch-dir = Pasta do projeto
help-fetch-offline = Usar só a cache, sem acesso à rede
help-arg-cache-dir = Pasta de cache para os mosaicos descarregados (predefinição: a pasta de cache do sistema + `freemapper`)
help-derive = Calcular os modelos (ortofoto, relevo sombreado, declive, relevo local, nDSM), as curvas de nível e as formas de terreno a partir dos dados obtidos
help-derive-dir = Pasta do projeto
help-run = Obter, derivar e exportar de uma só vez
help-run-dir = Pasta do projeto
help-run-offline = Usar só a cache, sem acesso à rede
help-run-ocad = Escrever também um ponto de partida OCAD em `ocad/` (formato OCAD 12)
help-run-pdf = Escrever também `<name>.pdf`, o mapa para impressão (só os objetos do mapa, sem candidatos)
help-run-pdf-candidates = Escrever também `<name>-candidates.pdf`, a impressão de verificação: o mapa com todos os candidatos, fiel à posição
help-run-training = Escrever também o mapa de treino `<name>-training.omap` e o seu PDF `<name>-training.pdf`: o mapa e todos os candidatos, limpos para serem impressos tal como estão; com --ocad também `ocad/<name>-training.ocd`. Um mapa de treino existente fica, a menos que indiques --force
help-run-view = Com --training: escrever também o mapa de treino sem o que uma vista omite, como `<name>-training-<view>.omap` e o seu PDF (com --ocad também um ficheiro OCAD). Vistas: `no-paths` (sem estradas, caminhos, escadas), `brown-only` (só símbolos castanhos e a moldura), `no-north-lines`, ou uma lista `no:<codes>` / `only:<codes>`; combina com `+`. Um ficheiro de vista existente fica, a menos que indiques --force
help-run-pdf-scale-bar = Desenhar a barra de escala nos PDF (desligada por predefinição; o número da escala fica no bloco de título)
help-run-pdf-sources = Linhas de fontes nos PDF: `auto` imprime a lista completa e só a encurta quando ocuparia mais de 5 linhas, `full` nunca encurta, `credit-only` imprime só a linha de créditos do freemapper (a ODbL e a dl-de/by-2-0 pedem então que nomeies as fontes ao passares o mapa a outros). ATTRIBUTION.txt lista sempre todas as fontes
help-select = Escolher a área do mapa no navegador, desenhando-a ou escolhendo um local. Ao guardar escreve freemapper.toml e cria a pasta do projeto, se for preciso
help-select-dir = Pasta do projeto (criada ao guardar, se não existir)
help-select-kind = Tipo de mapa de um novo projeto
help-select-title = Título do mapa de um novo projeto
help-select-no-browser = Só imprimir o endereço da página; não abrir o navegador
help-select-port = Porta em 127.0.0.1 (predefinição: uma livre)
help-select-offline = A página começa com "só cache, sem rede" marcado
help-select-ocad = A página começa com o projeto inicial OCAD marcado
help-select-pdf = A página começa com o PDF para impressão marcado
help-select-pdf-candidates = A página começa com a impressão de verificação (todos os candidatos) marcada
help-select-training = A página começa com o mapa de treino marcado
help-select-pdf-scale-bar = A página começa com a barra de escala nos PDF marcada
help-select-pdf-sources = A página começa com esta escolha de linhas de fontes nos PDF, como em `run`
help-gui = Abre a aplicação de ambiente de trabalho em vez do navegador: escolha a área no mapa e crie o mapa. Requer uma compilação com a funcionalidade `gui`
help-gui-dir = Pasta do projeto; numa pasta sem freemapper.toml é criado um projeto novo
help-find = Listar os locais do OpenStreetMap para um nome, áreas primeiro, com o id para init --osm
help-find-query = Nome do local, p. ex. "Clara-Zetkin-Schule Strausberg"
help-find-json = Imprimir as correspondências como JSON, com os mesmos campos da ferramenta MCP find_place
help-mcp = Disponibilizar as ferramentas a um agente de IA por MCP (stdin/stdout)
help-update = Instalar um freemapper mais recente das versões do GitHub, depois de perguntar. Uma compilação a partir do código-fonte diz antes como atualizá-la
help-update-check = Só verificar: código de saída 10 quando existe uma versão mais recente, 0 quando esta está atualizada
help-update-yes = Instalar sem perguntar; necessário quando a entrada não é um terminal
help-update-version = Instalar esta versão (x.y.z) em vez da mais recente, também uma mais antiga
help-update-rollback = Voltar à versão que a última atualização substituiu
help-update-mode = Guardar o que a verificação diária faz quando encontra uma versão mais recente (predefinição: notify). Funciona em todas as compilações, porque só escreve a definição
help-adapters = Mostrar os adaptadores de região: os estados federados e países para os quais o freemapper tem fontes de dados
help-adapters-list = Listar os adaptadores com a origem de cada um (integrado, a tua pasta, um projeto), a sua revisão, o dia da última verificação e os anfitriões que consulta
help-adapters-list-json = Imprimir a lista como JSON
help-adapters-list-project = Ler também os adaptadores da pasta `adapters` desta pasta de projeto, como faria --adapters-from-project
help-adapters-check = Verificar a pasta de um adaptador antes de ser usado ou passado a outros: se carregaria, o que o seu autor deve saber e, com --live, se os seus serviços respondem. Código de saída 0: passa; 1: tem observações; 2: a verificação não pôde ser executada
help-adapters-check-dir = A pasta do adaptador; o seu nome é o id do adaptador
help-adapters-check-live = Consultar também os serviços do adaptador para a caixa que --bbox indica e dizer o que cada um entrega. Os pedidos ficam nos anfitriões que o manifesto declara
help-adapters-check-bbox = A caixa da verificação em direto em graus, como minLon,minLat,maxLon,maxLat. Fica dentro do limite do adaptador; 150 m por 150 m chegam
help-adapters-check-json = Imprimir o resultado como JSON
help-adapters-probe = Consultar uma vez cada serviço que os adaptadores integrados nomeiam e dizer se responde: ok, slow, moved ou error. O código de saída é 0 mesmo quando um serviço falha; o resultado é a resposta
help-adapters-probe-json = Imprimir o resultado como JSON
help-adapters-probe-status = Ler o estado da noite anterior deste ficheiro (pode faltar) e imprimir o novo estado como JSON: um serviço está em baixo após duas noites más seguidas. As alterações vão para o erro padrão
help-adapters-allow-host = Permitir a um adaptador integrado mais um anfitrião: para um estado federado cujo serviço se mudou para um servidor que o seu adaptador ainda não nomeia. A mensagem sobre o endereço recusado diz qual é o anfitrião. O anfitrião é verificado como um anfitrião de um manifesto, e o freemapper continua a ligar-se apenas a servidores na internet
help-adapters-allow-host-adapter = O id do adaptador integrado, como `adapters list` o mostra
help-adapters-allow-host-host = O anfitrião a permitir: um nome DNS, sem endereço, sem porta
help-adapters-disallow-host = Retirar um anfitrião que allow-host permitiu
help-adapters-disallow-host-adapter = O id do adaptador integrado
help-adapters-disallow-host-host = O anfitrião a retirar
help-adapters-export = Escreve o adaptador integrado de um estado federado como pasta de adaptador que pode alterar: o seu manifesto e os ficheiros que o manifesto nomeia, em `<dir>/<id>`. A pasta ainda não pode existir ou tem de estar vazia. Altere os endereços no seu `manifest.toml`, verifique-a com `adapters check` e coloque-a na sua pasta de adaptadores: substitui então o adaptador integrado, com um aviso. Se remover a pasta, o integrado volta
help-adapters-export-adapter = O identificador do adaptador integrado, como `adapters list` o mostra
help-adapters-export-dir = A pasta em que a pasta `<id>` é criada
help-sources = Ler e corrigir os endereços das fontes de dados sem uma nova versão. Uma correção vai para a sua própria pasta de adaptadores e substitui o endereço integrado
help-sources-list = Listar os endereços dos manifestos com os seus caminhos e a origem de cada manifesto. Com um id de adaptador, só os dele
help-sources-get = Imprimir um endereço e mais nada. Código de saída 1 se o adaptador ou o caminho for desconhecido
help-sources-set = Corrigir um endereço na sua própria pasta de adaptadores depois de todo o manifesto passar a verificação. Um endereço num host que o manifesto não declara é recusado, a não ser que indique --add-host
help-sources-diff = Mostrar o que a sua pasta de adaptador altera em relação ao manifesto integrado
help-sources-check = Verificar a pasta do seu adaptador com esse id como `adapters check`. Código de saída 0: passou; 1: há constatações; 2: a verificação não pôde correr
help-sources-schema = Imprimir as chaves de um manifesto que contêm um endereço, com --json como esquema JSON
help-arg-adapter = O id do adaptador, como `adapters list` o mostra
help-arg-path = O caminho do endereço, como `sources list` o mostra
help-sources-set-url = O novo endereço: https, sem consulta
help-sources-set-add-host = Acrescentar também o host do novo endereço aos hosts que o manifesto declara
cli-sources-no-user-dir = este sistema não tem pasta para os seus adaptadores; defina FREEMAPPER_ADAPTER_DIR com um caminho absoluto
cli-sources-bad-id = { $adapter } não é um id de adaptador
cli-sources-unknown-adapter = o freemapper não conhece nenhum adaptador { $adapter }; `freemapper adapters list` mostra os id
cli-sources-no-manifest = nenhum manifesto deste programa descreve o adaptador { $adapter }; os seus endereços estão no código
cli-sources-unknown-path-of = o adaptador { $adapter } não tem endereço em { $path }; `freemapper sources list { $adapter }` mostra os caminhos
cli-sources-bad-value = o novo endereço tem de ser um endereço https num host com nome, sem aspas, barra invertida, caráter de controlo, utilizador nem porta
cli-sources-host-not-declared = o novo endereço leva ao host { $host }, que o manifesto não declara; --add-host declara-o
cli-sources-invalid = o manifesto não passaria com esta alteração, por isso nada foi escrito: { $findings }
cli-sources-set-created = A pasta { $folder } do adaptador { $adapter } foi criada a partir do seu manifesto integrado; substitui o adaptador integrado a partir do próximo arranque.
cli-sources-set-host-added = O host { $host } está agora declarado em [net] hosts; o freemapper passa a consultar esse servidor para este adaptador.
cli-sources-set-next = Verifique-a com `freemapper adapters check { $folder }`. A indicação da fonte e a licença ficam como estavam: mantenha-as corretas se o serviço mudou de mãos. Reinicie o servidor MCP ou a página da área.
cli-sources-diff-no-folder = não tem pasta do adaptador { $adapter } ({ $folder }); não há nada a comparar
cli-sources-diff-none = a sua pasta contém os mesmos endereços que o manifesto integrado
cli-sources-update-stored = Lista de correções de { $issued } guardada; { $applied } das suas correções valem para este programa.
cli-sources-update-current = A lista de correções de { $issued } já está guardada.
cli-sources-update-older = A lista no GitHub é de { $offered }, mais antiga do que a guardada de { $stored }; a guardada fica.
cli-sources-update-source-build = Este freemapper foi compilado a partir do código-fonte e não pede ao GitHub correções de endereços; um programa publicado pede.
cli-sources-update-failed = não foi possível obter a lista de correções: { $reason }
cli-sources-update-mode-set = A verificação diária da lista de correções está { $mode } (definição em { $path }).
cli-sources-update-removed = A lista de correções guardada foi apagada. A partir do próximo arranque valem os endereços do programa.
cli-sources-update-none = Não há nenhuma lista de correções guardada; `freemapper sources update` obtém uma.
cli-sources-corrections-head = Lista de correções de { $issued } (assinatura verificada), entradas: { $count }
cli-corrections-invalid = a lista de correções guardada não é usada: { $reason }
cli-corrections-refused = a correção de { $adapter } em { $path } não é usada: { $reason }
cli-corrections-daily-stored = Foi guardada uma lista mais recente de correções de endereços (de { $issued }); { $applied } das suas correções valem para este programa.
help-sources-list-json = Imprimir a lista como JSON
help-sources-check-live = Consultar também os serviços do adaptador para a caixa que --bbox indica e dizer o que cada um entrega. Os pedidos ficam nos anfitriões que o manifesto declara
help-sources-check-bbox = A caixa da verificação em direto em graus, como minLon,minLat,maxLon,maxLat. Fica dentro do limite do adaptador; 150 m por 150 m chegam
help-sources-check-json = Imprimir o resultado como JSON
help-sources-schema-json = Imprimir o resultado como JSON
help-sources-update = Obtém do GitHub a lista assinada de correções de endereços e guarda-a, para que um serviço que mudou volte a funcionar sem uma nova versão. Só a pedido: nada mais a pede ao GitHub, a menos que ative a verificação diária com --mode on
help-sources-update-mode = Ativa ou desativa a verificação diária da lista (predefinição: desativada) e não faz mais nada
help-sources-update-remove = Apaga a lista guardada; a partir do próximo arranque valem os endereços do programa
help-sources-corrections = Mostra a lista de correções guardada e o que cada uma faz neste programa
help-sources-corrections-json = Imprimir o resultado como JSON
help-arg-adapters-from-project = Carregar também os adaptadores da pasta `adapters` da pasta do projeto. O freemapper nomeia cada um com os anfitriões que consulta. Usa-o para um projeto em que confies: um adaptador faz o freemapper consultar os servidores que ele nomeia

## The summary of a run, for the MCP server and the area page

cli-internal-error = erro interno: { $message }
cli-pdf-sources-invalid = pdf_sources tem de ser auto, full ou credit-only, não { $value }
cli-view-unknown = uma vista é no-paths, brown-only, no-north-lines, no:<codes> ou only:<codes>, não { $value }
cli-view-empty = a lista { $value } não nomeia nenhum código de símbolo
cli-view-bad-code = { $value } não é um código de símbolo como 505 ou 501.6
cli-summary-training-view = Escritos { $map } e { $pdf } (uma vista do mapa de treino)
cli-summary-kept-training-view = Mantidos os ficheiros da vista { $view } do mapa de treino; indica --force para os renovar
cli-summary-training-view-failed = A vista do mapa de treino falhou: { $error }
cli-estimate-disk-unreadable = não é possível ler o espaço livre em disco de { $path } ({ $message })
cli-summary-wrote-map = Escrito o mapa { $path }
cli-summary-kept-map = Mantido o mapa existente { $path } (pode conter o trabalho do cartógrafo)
cli-summary-map-lacks-templates = O mapa ainda não referencia os modelos de imagem. Inicia o pipeline com force para o substituir e guardar o antigo como .omap.bak.
cli-summary-map-lacks-buildings = O mapa ainda não tem edifícios ALKIS. Inicia o pipeline com force para os adicionar; substitui o mapa e guarda o antigo como .omap.bak.
cli-summary-map-lacks-canopies = Ao mapa faltam as coberturas e abrigos de automóveis do ALKIS (522) que agora são objetos do mapa. Inicia o pipeline com force para os adicionar; substitui o mapa e guarda o antigo como .omap.bak.
cli-summary-map-light = O mapa base: { $joined } linhas unidas, { $left } escondidos ou demasiado pequenos deixados para as camadas de candidatos (nada foi movido)
cli-summary-map-light-kept = As camadas de candidatos passam a conter também { $left } objetos ou troços que esta versão tira do mapa base (marcados freemapper:generalized). O mapa mantido ainda os tem, por isso aparecem duas vezes. Inicia o pipeline com force para limpar o mapa; guarda o antigo como .omap.bak.
cli-summary-map-old-candidates = O mapa ainda refere templates/candidates.omap; esta execução preencheu-o com todos os candidatos. Os candidatos vêm agora também em oito camadas, cada uma num ficheiro (templates/candidates-*.omap). O mapa lista-as depois de uma execução com force (o mapa antigo fica como .omap.bak), ou o cartógrafo adiciona-as no OOM (Templates > Open template…).
cli-summary-paper-frame-kept-map = As molduras de papel foram escritas como o modelo templates/paper-frame.omap. O mapa existente não muda, por isso não o referencia: o cartógrafo abre-o no OpenOrienteering Mapper (Templates > Open template…), ou o mapa referencia-o depois de uma execução com force (o mapa antigo fica como .omap.bak).
cli-summary-wrote-ocad = Escrito o mapa OCAD { $path } ({ $count } objetos)
cli-summary-kept-ocad = Mantido o mapa OCAD existente { $path } (pode conter o trabalho do cartógrafo; force substitui-o)
cli-summary-ocad-old-candidates = O mapa OCAD ainda refere { $path } como mapa de fundo; esta execução preencheu-o com todos os candidatos. Os candidatos vêm agora também em oito camadas, cada uma num ficheiro (-candidates-*.ocd). O mapa OCAD lista-as depois de uma execução com force (o mapa antigo fica como .ocd.bak), ou o cartógrafo adiciona-as no OCAD como mapas de fundo.
cli-summary-ocad-left-out = Deixados fora dos mapas OCAD: { $skipped } objetos e { $dropped } partes degeneradas
cli-summary-ocad-symbols = No OCAD, escolhe Symbol > Load Colors and Symbols From… e seleciona o conjunto de símbolos oficial{ $kind ->
        [forest] {" "}ISOM 2017-2
        [mtbo] {" "}ISMTBOM 2022
        [schoolyard] , o conjunto escolar da IOF 2019
       *[other] {" "}ISSprOM 2019
    }; este substitui os símbolos provisórios pelos de igual número.
cli-summary-ocad-failed = A exportação OCAD falhou: { $error }
cli-summary-pdf-without-credits = PDF sem créditos das fontes: a ODbL e a dl-de/by-2-0 pedem que nomeies as fontes ao passares o mapa a outros; ver ATTRIBUTION.txt
cli-summary-wrote-pdf = Escrito o mapa { $path } (sem candidatos)
cli-summary-pdf-failed = A exportação do PDF falhou: { $error }
cli-summary-wrote-pdf-candidates = Escrita a impressão de verificação { $path } (o mapa com todos os candidatos, fiel à posição)
cli-summary-pdf-candidates-failed = A exportação da impressão de verificação falhou: { $error }
cli-summary-training-failed = A exportação do mapa de treino falhou: { $error }
cli-summary-kept-training = Mantido o mapa de treino existente { $path }, para que uma execução não substitua um que foi impresso ou entregue; apaga-o ou define force para o renovar

## The MCP server. The descriptions of the tools and parameters equal the texts in `src/mcp.rs`; a test compares them.

mcp-error-no-home = nenhuma pasta pessoal neste sistema; usa um caminho absoluto
mcp-error-relative-path = { $path } é um caminho relativo; usa um caminho absoluto ou um que comece por ~
mcp-error-home-folder = { $path } é a própria pasta pessoal; usa uma pasta dentro dela, p. ex. ~/maps/school
mcp-error-no-project = nenhum projeto freemapper em { $path }; usa primeiro create_project
mcp-error-unknown-kind = tipo desconhecido { $kind }; usa "schoolyard", "sprint" ou "forest"
mcp-error-reading = a ler { $path }: { $error }
mcp-error-one-area-source = indica exatamente um de osm_id (de find_place) ou geojson
mcp-error-page-open = a página de seleção da área deste projeto ainda está aberta; pede ao utilizador que guarde a área e prima Concluído na página, e depois inicia o pipeline
mcp-error-no-job = nenhum trabalho { $job }; start_pipeline e permits_for_area devolvem os ids de trabalho desta sessão
mcp-error-job-running = { $job } ainda está em execução para { $path }; só corre um pipeline de cada vez porque os projetos partilham a cache de descargas. Inicia este quando project_status indicar finished ou failed
mcp-error-page-start = não é possível iniciar a página: { $error }
mcp-created-project = Projeto { $path } criado para { $area } ({ $kind }, 1:{ $scale }). A seguir: estimate_download e depois start_pipeline.
mcp-created-project-given-area = Projeto { $path } criado para a área indicada ({ $kind }, 1:{ $scale }). A seguir: estimate_download e depois start_pipeline.
mcp-page-already-open = A página desta pasta já está aberta; mantém as definições com que foi aberta.
mcp-page-next = Pede ao utilizador que escolha a área na página, prima Guardar e depois Concluído.
mcp-preview-of = Pré-visualização de { $layer }
mcp-permits-next = As notas de licenciamento estão a ser criadas. Consulta project_status com este job_id; quando estiver finished, permits_md contém o texto de permits.md. Passa-o como indicação, não como aconselhamento jurídico.
mcp-tool-check-update = Se existe uma versão mais recente do freemapper: a sua versão, data de lançamento, notas de versão e tamanho da descarga, ou que esta está atualizada. Não instala nada.
mcp-tool-create-project = Criar uma pasta de projeto para uma área de mapa. Indica osm_id (de find_place) ou um ficheiro GeoJSON. kind é schoolyard (1:1000, predefinição), sprint (1:4000) ou forest (1:15000).
mcp-param-create-project-dir = Nova pasta de projeto (caminho absoluto ou começado por ~).
mcp-param-create-project-geojson = Em vez de osm_id: um ficheiro GeoJSON com o polígono da área do mapa (EPSG:4326).
mcp-param-create-project-kind = "schoolyard" (predefinição, 1:1000), "sprint" (1:4000) ou "forest" (1:15000).
mcp-param-create-project-osm-id = Objeto OSM da área do mapa, de find_place, p. ex. "way/992423119".
mcp-param-create-project-part = Com osm_id: que parte de uma área de várias partes separadas usar (1 é a maior).
mcp-param-create-project-scale = Denominador da escala: recreio escolar 1000; sprint 500–8000 (habituais 3000, 4000, 5000; predefinição 4000); floresta 5000–25000 (habituais 7500, 10000, 15000; predefinição 15000). Qualquer outra escala do intervalo é recusada, a não ser que accept_unusual_scale seja true.
mcp-param-create-project-accept-unusual-scale = Confirma uma escala que não é habitual para o tipo de mapa (os ficheiros nessa escala podem ficar fora da norma IOF). Sem confirmação, essa escala é recusada com um erro. Predefinição false.
mcp-param-create-project-title = Título do mapa para a informação marginal (predefinição: o nome da pasta).
mcp-tool-estimate-download = O que start_pipeline vai descarregar para um projeto: os mosaicos, cada descarga com o seu tamanho em MB, se está na cache e se cabe no disco, os MB que faltam descarregar e, em disk, o espaço livre dos volumes da cache e do projeto, com mensagens sobre o que não cabe (diz ao utilizador).
mcp-param-estimate-download-dir = Pasta do projeto (caminho absoluto ou começado por ~).
mcp-tool-find-place = Procurar uma escola, parque ou outro local por nome (OpenStreetMap Nominatim). Devolve até 5 correspondências, áreas primeiro; só as correspondências com has_area podem ser uma área de mapa. Uma lista vazia significa que nada foi encontrado.
mcp-param-find-place-query = Nome da escola ou do local, p. ex. "Clara-Zetkin-Schule Strausberg".
mcp-tool-install-update = Instalar a versão mais recente do freemapper por cima deste programa. Chama-a só depois de a pessoa concordar, com confirm true. A nova versão aplica-se quando o assistente reiniciar o servidor freemapper.
mcp-param-install-update-confirm = true quando a pessoa concordou em instalar a versão mais recente; sem isso nada é instalado.
mcp-tool-list-layers = As camadas de um projeto: o mapa, as oito camadas de candidatos, as molduras de papel (paper-frame, só quando se mantiveram molduras na página da área) e os modelos raster, cada um com o seu ficheiro, se já foi criado e que passo o cria.
mcp-param-list-layers-dir = Pasta do projeto (caminho absoluto ou começado por ~).
mcp-tool-open-area-selector = Abrir no navegador uma página onde o utilizador desenha a área do mapa (retângulo ou polígono) ou escolhe um local, vê os mosaicos e o tamanho da descarga, e a guarda; ao guardar cria a pasta do projeto ou altera a sua área. Devolve o URL a dar ao utilizador. A página corre até o utilizador premir Concluído; chamar de novo para a mesma pasta devolve o mesmo URL.
mcp-param-open-area-selector-dir = Pasta do projeto (caminho absoluto ou começado por ~); criada quando o utilizador guarda.
mcp-param-open-area-selector-kind = Tipo de mapa de um novo projeto: "schoolyard" (predefinição, 1:1000), "sprint" (1:4000) ou "forest" (1:15000).
mcp-param-open-area-selector-ocad = O painel de execução começa com o projeto inicial OCAD marcado. Predefinição false.
mcp-param-open-area-selector-offline = O painel de execução começa com "só cache, sem rede" marcado. Predefinição false.
mcp-param-open-area-selector-open-browser = Abrir também a página no navegador predefinido deste computador. Predefinição true.
mcp-param-open-area-selector-pdf = O painel de execução começa com o PDF para impressão marcado. Predefinição false.
mcp-param-open-area-selector-pdf-candidates = O painel de execução começa com a impressão de verificação (todos os candidatos) marcada. Predefinição false.
mcp-param-open-area-selector-pdf-scale-bar = O painel de execução começa com a barra de escala nos PDF marcada. Predefinição false.
mcp-param-open-area-selector-pdf-sources = Linhas de fontes nos PDF com que o painel começa: "auto" (predefinição), "full" ou "credit-only", como em start_pipeline.
mcp-param-open-area-selector-permits = O painel de execução começa com as notas de licenciamento marcadas. Predefinição false.
mcp-param-open-area-selector-scale = Denominador da escala de um novo projeto: recreio escolar 1000; sprint 500–8000 (habituais 3000, 4000, 5000; predefinição 4000); floresta 5000–25000 (habituais 7500, 10000, 15000; predefinição 15000); a página pede ao utilizador que confirme qualquer outra escala.
mcp-param-open-area-selector-title = Título do mapa de um novo projeto.
mcp-param-open-area-selector-training = O painel de execução começa com o mapa de treino marcado. Predefinição false.
mcp-tool-preview-layer = Uma pré-visualização PNG (no máximo 800 px) de uma camada: map (a imagem dos objetos do mapa que a última execução escreveu, sem os candidatos), ou um modelo raster: orthophoto, hillshade, slope, relief, ndsm, ou k5 em Berlim.
mcp-param-preview-layer-dir = Pasta do projeto (caminho absoluto ou começado por ~).
mcp-param-preview-layer-layer = "map", "orthophoto", "hillshade", "slope", "relief", "ndsm" ou "k5" (só Berlim).
mcp-tool-project-status = Estado de um trabalho de start_pipeline ou permits_for_area: running, finished, failed ou cancelled, as últimas linhas de progresso, avisos, os ficheiros escritos e o resultado ou o erro. Um trabalho permits_for_area terminado traz também o texto de permits.md como permits_md.
mcp-param-project-status-job-id = Id do trabalho de start_pipeline ou permits_for_area, p. ex. "job-1".
mcp-tool-permits-for-area = Criar as notas de licenciamento de um projeto: as unidades administrativas da área do mapa, as áreas protegidas nela e quem gere o terreno aí, com as autoridades a quem perguntar; uma indicação, não aconselhamento jurídico. Escreve permits.md e permits.json na pasta. Corre em segundo plano e devolve um job_id; consulta project_status, cuja resposta traz o texto de permits.md como permits_md quando o trabalho termina. Só corre um trabalho de cada vez.
mcp-param-permits-for-area-dir = Pasta do projeto (caminho absoluto ou começado por ~).
mcp-param-permits-for-area-offline = Ler só os dados guardados no projeto por uma execução anterior, sem acesso à rede. Predefinição false.
mcp-tool-start-pipeline = Descarregar os dados, calcular os modelos e escrever o projeto inicial (fetch, derive, export). Corre em segundo plano e devolve um job_id; consulta project_status. Só corre um pipeline de cada vez. Mantém um mapa existente, a menos que force seja true.
mcp-param-start-pipeline-dir = Pasta do projeto (caminho absoluto ou começado por ~).
mcp-param-start-pipeline-force = Substituir um ficheiro de mapa existente e guardar o antigo como .omap.bak. Predefinição false.
mcp-param-start-pipeline-ocad = Escrever também um ponto de partida OCAD na pasta ocad/ (formato OCAD 12, para quem edita no OCAD). Predefinição false.
mcp-param-start-pipeline-offline = Usar só a cache de descargas, sem acesso à rede. Predefinição false.
mcp-param-start-pipeline-pdf = Escrever também <name>.pdf, o mapa pronto a imprimir (só os objetos do mapa, sem candidatos). Predefinição false.
mcp-param-start-pipeline-pdf-candidates = Escrever também <name>-candidates.pdf, a impressão de verificação: o mapa com todos os candidatos, fiel à posição (verifica-os no terreno). Predefinição false.
mcp-param-start-pipeline-pdf-scale-bar = Desenhar a barra de escala nos PDF. Predefinição false (os mapas alemães normalmente não a têm; o número da escala fica no bloco de título).
mcp-param-start-pipeline-pdf-sources = Linhas de fontes nos PDF: "auto" (predefinição; a lista completa, encurtada só quando ocupa mais de 5 linhas), "full" (nunca encurtada) ou "credit-only" (só a linha de créditos do freemapper; a ODbL e a dl-de/by-2-0 exigem então que as fontes sejam nomeadas quando o mapa é passado a outros). ATTRIBUTION.txt lista sempre todas as fontes.
mcp-param-start-pipeline-permits = Escrever também as notas de licenciamento (permits.md e permits.json) depois do mapa: unidades administrativas, áreas protegidas e quem gere o terreno. Uma falha aí é um aviso, não um trabalho falhado. Predefinição false.
mcp-param-start-pipeline-training = Escrever também o mapa de treino <name>-training.omap e o seu PDF <name>-training.pdf: o mapa e todos os candidatos, limpos para serem impressos tal como estão; com ocad também ocad/<name>-training.ocd. Um mapa de treino existente é mantido, a menos que force seja true. Predefinição false.
mcp-param-start-pipeline-training-views = Com training: escrever também o mapa de treino sem o que uma vista omite, um conjunto de ficheiros por entrada: "no-paths", "brown-only", "no-north-lines", ou uma lista como "no:505,506" ou "only:101,102", combinada com +. Os ficheiros são <name>-training-<view>.omap e o seu PDF.
mcp-instructions = O freemapper cria projetos iniciais de mapas de orientação para o OpenOrienteering Mapper (recreio escolar 1:1000, sprint 1:4000, floresta 1:15000) a partir de geodados oficiais de { $states } e do OSM. Fluxo: find_place (procurar a escola ou a área por nome; escolher um resultado com has_area) → create_project (uma nova pasta, caminho absoluto, com o osm_id) → estimate_download (dizer ao utilizador quanto será descarregado) → start_pipeline (devolve um id de trabalho; a descarga pode demorar minutos) → project_status (consultar a cada poucos segundos até o estado ser finished ou failed) → list_layers e preview_layer (mostrar ao utilizador os modelos). O utilizador abre depois o ficheiro do mapa no OpenOrienteering Mapper. Quando nenhum local serve ou o utilizador quer desenhar a área, open_area_selector abre no navegador uma página onde o utilizador desenha ou escolhe a área e a guarda (isto cria o projeto); continua com estimate_download quando o utilizador disser que está guardada. Os caminhos têm de ser absolutos ou começar por ~. Só corre um pipeline de cada vez. permits_for_area cria as notas de licenciamento de um projeto (unidades administrativas, áreas protegidas, quem gere o terreno; uma indicação, não aconselhamento jurídico) como um trabalho igual a start_pipeline. check_update diz se existe um freemapper mais recente; install_update instala-o, só com confirm: true depois de a pessoa concordar, e o assistente reinicia então o servidor freemapper.

cli-contour-interval-saved = Equidistância das curvas de nível guardada em freemapper.toml: { $interval } m; derive traça as curvas de nível com ela
cli-contour-interval-auto = Equidistância das curvas de nível em freemapper.toml: automática (a do tipo de mapa; um mapa de floresta tem 2,5 m em terreno plano e 10 m em terreno íngreme)
cli-steep-slope-saved = Limite de declive guardado em freemapper.toml: { $slope }°; o derive procura com ele taludes e rochedos
cli-steep-slope-auto = Limite de declive em freemapper.toml: predefinido (cerca de 27°)
cli-face-slope-saved = Limite de parede guardado em freemapper.toml: { $slope }°; o derive procura com ele superfícies de parede rochosa
cli-face-slope-auto = Limite de parede em freemapper.toml: predefinido (70°)
cli-green-thresholds-saved = Limiares de verde guardados em freemapper.toml: { $percent } %; derive classifica com eles as nuvens de pontos
cli-green-thresholds-auto = Limiares de verde em freemapper.toml: predefinidos (20,35,50,35,56)
cli-map-language-saved = Idioma da margem do mapa guardado em freemapper.toml: { $language }; a próxima exportação escreve a margem nele
cli-open-sources-on = Só são usadas fontes abertas; guardado em freemapper.toml
cli-open-sources-off = As fontes restritas voltam a ser usadas; guardado em freemapper.toml
cli-photo-vegetation-off = A vegetação a partir do ortofoto está desligada; guardado em freemapper.toml
cli-photo-vegetation-candidates = A vegetação a partir do ortofoto vai para uma camada de candidatos; guardado em freemapper.toml
cli-photo-vegetation-training = A vegetação a partir do ortofoto vai para uma camada de candidatos e para o mapa de treino; guardado em freemapper.toml
help-arg-contour-interval = Equidistância das curvas de nível em metros, p. ex. `2.5`, ou `auto` para a do tipo de mapa (um mapa de floresta: 5 m, 2,5 m onde é plano, 10 m onde é íngreme). Guardada em freemapper.toml; derive traça as curvas de nível com ela
help-arg-steep-slope = Ângulo de declive em graus a partir do qual o terreno conta como íngreme ao procurar taludes e rochedos, p. ex. `55`, ou `auto` para o valor predefinido de 27°. Aumenta-o (55 a 65) em cidades de rocha e desfiladeiros, onde quase todas as encostas são íngremes e os taludes e rochedos se fundem numa só mancha. Guardado em freemapper.toml; o derive procura com ele taludes e rochedos
help-arg-face-slope = Ângulo de declive em graus a partir do qual o terreno é uma parede rochosa (superfície negra, símbolo 206), p. ex. `75`, ou `auto` para o valor predefinido de 70°. 65 dá mais superfícies e maiores, também em encostas íngremes; 75 deixa só paredes reais. Guardado em freemapper.toml; o derive procura com ele paredes rochosas
help-arg-map-language = Idioma dos textos da margem do mapa (linha de escala, linhas de fontes): `de` ou `en`. Sem valor, `init` usa o idioma do programa. Guardado em freemapper.toml; a próxima exportação escreve a margem nele
help-arg-open-sources-only = Usar apenas fontes sem restrição de publicação, para que o mapa possa ser partilhado: na Suécia sem Byggnad (edifícios do OpenStreetMap) nem Ortofoto (sem ortofoto), na Flandres sem nuvens de pontos. `false`: freemapper.toml
help-arg-photo-vegetation = Estimar a vegetação a partir do ortofoto com um modelo, só para mapas de sprint: `candidates` põe-na numa camada de candidatos, `training` também no mapa de treino, `off` (predefinição) deixa-a de fora. Guardado em freemapper.toml
help-arg-green-thresholds = Percentagens a partir das quais as nuvens de pontos dão vegetação verde: 406, 408, 410 segundo os ecos entre 0,8 e 3 m, p. ex. `20,35,50` (predefinição), opcionalmente seguidas das de 407 e 409 segundo o sub-bosque, p. ex. `20,35,50,35,56`; decimais com ponto; `auto` repõe os predefinidos. Valores mais baixos dão mais verde. Guardado em freemapper.toml; derive classifica com eles
cli-content-saved = Definição de conteúdo guardada em freemapper.toml: { $summary }
cli-content-invalid = Não é possível ler a definição de conteúdo: { $detail }
help-arg-content = O que vai diretamente para o mapa: `safe` deixa cada objeto onde a construção o põe, `balanced` (predefinição) põe no mapa os objetos do cadastro e dos registos, `full` põe tudo no mapa. A escolha é guardada em freemapper.toml
help-arg-content-set = Enviar um grupo de objetos para `map`, `candidates` ou `off`, como `GROUP=PLACE`, p. ex. `walls=map`; pode ser repetido. Grupos: walls, fences, hedges, slopes, stairs, trees, water-features, monuments, furniture, passages, contours, landforms, vegetation, out-of-bounds, paths, streets. Guardado em freemapper.toml
mcp-param-create-project-content = O que vai diretamente para o mapa: "safe", "balanced" (predefinição) ou "full". Guardado no projeto. balanced põe no mapa os objetos do cadastro e dos registos, full põe tudo.
mcp-param-create-project-content-set = Grupos enviados para outro sítio que não o do perfil, como "group=place" com place map, candidates ou off, p. ex. "walls=map". Grupos: walls, fences, hedges, slopes, stairs, trees, water-features, monuments, furniture, passages, contours, landforms, vegetation, out-of-bounds, paths, streets.
mcp-param-create-project-contour-interval = Equidistância das curvas de nível em metros, p. ex. 2.5; 0 volta à escolha automática (a do tipo de mapa; um mapa de floresta tem 2,5 m em terreno plano e 10 m em terreno íngreme). Guardada no projeto; o próximo derive traça as curvas de nível com ela.
mcp-param-create-project-steep-slope = Ângulo de declive em graus a partir do qual o terreno conta como íngreme ao procurar taludes e rochedos, p. ex. 55; 0 volta ao valor predefinido de 27°. Aumenta-o (55 a 65) em cidades de rocha e desfiladeiros, onde quase todas as encostas são íngremes e os taludes e rochedos se fundem numa só mancha. Guardado no projeto; o próximo derive procura com ele taludes e rochedos.
mcp-param-create-project-face-slope = Ângulo de declive em graus a partir do qual o terreno é uma parede rochosa (superfície negra, símbolo 206), p. ex. 75; 0 volta ao valor predefinido de 70°. 65 dá mais superfícies e maiores, também em encostas íngremes; 75 deixa só paredes reais. Guardado no projeto; o próximo derive procura com ele paredes rochosas.
mcp-param-create-project-green-thresholds = Percentagens a partir das quais as nuvens de pontos dão vegetação verde: 406, 408, 410 segundo os ecos entre 0,8 e 3 m, p. ex. "20,35,50" (predefinição), opcionalmente seguidas das de 407 e 409 segundo o sub-bosque, p. ex. "20,35,50,35,56"; decimais com ponto; "auto" repõe os predefinidos. Valores mais baixos dão mais verde. Guardado em freemapper.toml; derive classifica com eles
mcp-param-create-project-map-language = Idioma dos textos da margem do mapa (linha de escala, linhas de fontes): "de" ou "en". Sem valor, init usa o idioma do programa. Guardado em freemapper.toml; a próxima exportação escreve a margem nele
mcp-param-create-project-open-sources-only = Usar apenas fontes sem restrição de publicação, para que o mapa possa ser partilhado: na Suécia sem Byggnad (edifícios do OpenStreetMap) nem Ortofoto (sem ortofoto), na Flandres sem nuvens de pontos.
mcp-param-start-pipeline-content = Alterar o que vai diretamente para o mapa antes da execução: "safe", "balanced" ou "full". Guardado no projeto. Predefinição: a definição do projeto, senão balanced.
mcp-param-start-pipeline-content-set = Grupos enviados para outro sítio que não o do perfil, como "group=place" com place map, candidates ou off, p. ex. "fences=candidates". Guardado no projeto.
mcp-param-start-pipeline-contour-interval = Equidistância das curvas de nível em metros, p. ex. 2.5; 0 volta à escolha automática (a do tipo de mapa; um mapa de floresta tem 2,5 m em terreno plano e 10 m em terreno íngreme). Guardada no projeto; o próximo derive traça as curvas de nível com ela.
mcp-param-start-pipeline-steep-slope = Ângulo de declive em graus a partir do qual o terreno conta como íngreme ao procurar taludes e rochedos, p. ex. 55; 0 volta ao valor predefinido de 27°. Aumenta-o (55 a 65) em cidades de rocha e desfiladeiros, onde quase todas as encostas são íngremes e os taludes e rochedos se fundem numa só mancha. Guardado no projeto; o próximo derive procura com ele taludes e rochedos.
mcp-param-start-pipeline-face-slope = Ângulo de declive em graus a partir do qual o terreno é uma parede rochosa (superfície negra, símbolo 206), p. ex. 75; 0 volta ao valor predefinido de 70°. 65 dá mais superfícies e maiores, também em encostas íngremes; 75 deixa só paredes reais. Guardado no projeto; o próximo derive procura com ele paredes rochosas.
mcp-param-start-pipeline-green-thresholds = Percentagens a partir das quais as nuvens de pontos dão vegetação verde: 406, 408, 410 segundo os ecos entre 0,8 e 3 m, p. ex. "20,35,50" (predefinição), opcionalmente seguidas das de 407 e 409 segundo o sub-bosque, p. ex. "20,35,50,35,56"; decimais com ponto; "auto" repõe os predefinidos. Valores mais baixos dão mais verde. Guardado em freemapper.toml; derive classifica com eles
mcp-param-start-pipeline-map-language = Idioma dos textos da margem do mapa (linha de escala, linhas de fontes): "de" ou "en". Sem valor, init usa o idioma do programa. Guardado em freemapper.toml; a próxima exportação escreve a margem nele
mcp-param-start-pipeline-open-sources-only = Usar apenas fontes sem restrição de publicação, para que o mapa possa ser partilhado: na Suécia sem Byggnad (edifícios do OpenStreetMap) nem Ortofoto (sem ortofoto), na Flandres sem nuvens de pontos.
mcp-param-photo-vegetation = Estimar a vegetação a partir do ortofoto com um modelo, só para mapas de sprint: "candidates" põe-na numa camada de candidatos, "training" também no mapa de treino, "off" deixa-a de fora. Guardado no projeto. Predefinição: a definição do projeto, caso contrário desligada. Pergunta à pessoa antes de a ligares.
mcp-error-content = Não é possível ler a definição de conteúdo: { $detail }

## Permit notes (`freemapper permits`, `run --permits`, ADR 0117). The ids `permits-hint-*`
## are the keys the engine stores in permits.json; `src/permits.rs` checks that every
## `permits-*` id is used. The quote "Nicht für Planungszwecke geeignet." is the BfN's own
## wording and stays German in every language.

help-permits = Escrever as notas de licenciamento de um projeto (permits.md e permits.json): as unidades administrativas, áreas protegidas e gestores que a área do mapa toca, e a quem, por norma, é preciso perguntar. Consulta o BfN e o BKG e, onde o estado federado da área do mapa tem serviços abertos próprios, esses através dos anfitriões do seu adaptador (lista no manual, capítulo 12); na Renânia do Norte-Vestefália descarrega para isso cerca de 32 MB da primeira vez, em Brandemburgo cerca de 4 MB, depois só ficheiros mais recentes. Lê o extrato OSM já guardado na cache; --offline usa o que foi obtido antes
help-permits-dir = Pasta do projeto
help-permits-offline = Usar só os dados obtidos antes, sem acesso à rede
help-run-permits = Escrever também as notas de licenciamento (permits.md e permits.json) depois do mapa; consulta o BfN, o BKG e os serviços abertos do estado federado (manual, capítulo 12). Uma falha aí é um aviso e o mapa fica
cli-wrote-permits = Escritas as notas de licenciamento { $path }
cli-summary-wrote-permits = Escritas as notas de licenciamento { $path }
cli-permits-failed = não foi possível escrever as notas de licenciamento: { $error }
cli-permits-source-left-out = as notas de licenciamento omitem { $source }: { $reason }
cli-permits-not-read = não foi lida
error-permits-stored = { $path }: { $message }; obtém de novo as notas de licenciamento com rede
error-permits-nothing-read = não foi possível ler nenhuma fonte das notas de licenciamento ({ $missing }); obtém-nas primeiro com rede
error-permits-missing-not-read = { $source }: não lida

cli-terrain-tiles-title = Mosaicos do terreno a descarregar
cli-terrain-tiles-intro = O modelo do terreno { $source } só pode ser descarregado depois de iniciar sessão, e o freemapper não o faz por si. Inicie sessão na página de cada mosaico abaixo, descarregue-o (cerca de { $size } MB) e coloque-o em { $folder }. Depois execute o freemapper de novo.
permits-title = Notas de licenciamento
permits-disclaimer = Uma indicação, não aconselhamento jurídico. As autoridades competentes decidem. Para a data e a exatidão dos dados, vê a tabela em "Fontes e data dos dados"; podem faltar áreas ou estar desatualizadas (BfN: reunidas uma vez por ano, "Nicht für Planungszwecke geeignet.", isto é, não adequadas ao planeamento).
permits-disclaimer-regional = Uma indicação, não aconselhamento jurídico. As autoridades competentes decidem. Para a data e a exatidão dos dados, vê a tabela em "Fontes e data dos dados"; podem faltar áreas ou estar desatualizadas.
permits-bfn-merge = O BfN reúne os dados dos estados federados uma vez por ano e marca-os como não adequados ao planeamento. As autoridades do estado federado decidem.
permits-created = Feitas em { $date } para a área do mapa de um { $kind ->
        [schoolyard] mapa de recreio escolar
        [forest] mapa de floresta
       *[other] mapa de sprint
    } ({ $area } ha).
permits-section-admin = Unidades administrativas
permits-section-protected = Áreas protegidas (BfN)
permits-section-osm-protected = Mais áreas protegidas do OpenStreetMap
permits-section-operators = Gestores e proprietários segundo o OpenStreetMap
permits-section-hints = Indicações
permits-section-sources = Fontes e data dos dados
permits-none-admin = O VG250 não nomeia nenhuma unidade administrativa para a área do mapa.
permits-none-protected = Segundo o BfN, nenhuma área protegida fica na área do mapa.
permits-none-osm-protected = O OpenStreetMap não nomeia nenhuma área protegida na área do mapa que o BfN não liste já.
permits-none-operators = O OpenStreetMap não nomeia nenhum gestor nem proprietário para a área do mapa.
permits-none-hints = Sem indicações.
permits-section-not-read = Os dados de { $source } não foram lidos, por isso esta secção está vazia, embora possa haver entradas.
permits-section-incomplete = Os dados de { $source } não foram lidos, por isso podem faltar entradas nesta secção.
permits-source = { $source ->
        [vg250] VG250 (BKG)
        [bfn] BfN
       *[osm] OpenStreetMap
    }
permits-source-what = { $source ->
        [vg250] Áreas administrativas 1:250 000 (VG250) do BKG
        [bfn] Áreas protegidas na Alemanha do BfN
       *[osm] OpenStreetMap, a partir do extrato que o freemapper guarda na sua cache
    }
permits-level = { $level ->
        [land] Estado federado (Land)
        [kreis] Distrito (Kreis)
        [verwaltungsgemeinschaft] Amt ou Verwaltungsgemeinschaft (associação de municípios)
       *[gemeinde] Município (Gemeinde)
    }
permits-admin-line = { $level }: { $name }, { $share }
permits-share = { $percent }%
permits-share-below-one = < 1%
permits-at-edge = Tocadas na orla (menos de 0,5% da área do mapa):
permits-at-edge-generalised = O VG250 está generalizado para a escala 1:250 000. Uma unidade que só toca a orla pode ser um efeito disso.
permits-kind = { $kind ->
        [nationalpark] Parque nacional
        [nationales-naturmonument] Monumento natural nacional
        [naturschutzgebiet] Reserva natural (Naturschutzgebiet)
        [ffh] Área FFH (Natura 2000)
        [vogelschutzgebiet] Área de proteção de aves (Natura 2000)
        [biosphaerenreservat] Reserva da biosfera
        [biosphaerenreservat-zone] Zona de uma reserva da biosfera
        [landschaftsschutzgebiet] Área de paisagem protegida (Landschaftsschutzgebiet)
       *[naturpark] Parque natural
    }
permits-protected-line = { $kind } "{ $name }", { $share }
permits-protected-date = Designada em { $date }
permits-protected-title = Base legal: { $title }
permits-protected-link = Texto legal: { $url }
permits-protected-site-link = Página da área (Natura 2000): { $url }
permits-protected-year = Ano dos dados no BfN: { $year }
permits-osm-line = { $kind }: { $name }, { $share } (OSM { $id })
permits-osm-protect-class = classe de proteção { $class }
permits-quoted = "{ $text }"
permits-osm-unnamed = sem nome
permits-osm-operator = Gestor segundo o OSM: { $operator }
permits-osm-boundary-gap = Podem faltar aqui áreas protegidas mapeadas no OpenStreetMap como relação com `type=boundary`. As partes do BfN e do VG250 não são afetadas.
permits-operator-line = { $name } ({ $roles ->
        [operator] gestor
        [owner] proprietário
       *[both] gestor e proprietário
    }): { $objects }
permits-column-source = Fonte
permits-column-state = Estado
permits-column-credit = Créditos e licença
permits-state-read = lida, obtida em { $date }
permits-state-read-osm = lida, extrato OSM de { $date }
permits-state-unreachable = inacessível ({ $reason })
permits-state-not-read = não lida
permits-no-credit = não usada
permits-hint-city-state = A área do mapa fica em Berlim ou Hamburgo. Aí costuma ser competente o Bezirksamt (câmara do distrito urbano) ou uma autoridade do estado federado. Estas notas ainda não determinam o Bezirk.
permits-hint-nature-authority = { $kreisfrei ->
        [yes] As áreas protegidas dizem respeito à autoridade inferior de conservação da natureza (untere Naturschutzbehörde). Aqui é a própria cidade de { $kreis }.
        [no] As áreas protegidas dizem respeito à autoridade inferior de conservação da natureza (untere Naturschutzbehörde), normalmente o { $kreis }.
       *[unknown] As áreas protegidas dizem respeito à autoridade inferior de conservação da natureza (untere Naturschutzbehörde) competente, normalmente o Landkreis ou a kreisfreie Stadt.
    }
permits-hint-national-park = Um parque nacional tem regras próprias. Pergunta cedo à administração do parque nacional.
permits-hint-nsg-paths = Numa reserva natural costuma ser obrigatório manter-se nos caminhos. Para uma corrida fora dos caminhos, pergunta à autoridade de conservação da natureza.
permits-hint-natura2000 = Uma área FFH ou uma área de proteção de aves (Natura 2000) toca a área do mapa. Para um evento, a autoridade de conservação da natureza pode exigir uma avaliação dos seus efeitos.
permits-hint-protected-areas-pl = Na área do mapa há áreas ou objetos protegidos de conservação da natureza. Para um parque nacional, um parque paisagístico ou uma reserva natural, o contacto habitual é a administração do parque ou da reserva; para as outras áreas e objetos, a Direção Regional de Proteção do Ambiente (RDOŚ) do voivodato costuma poder dizer quem é o responsável. Pergunta cedo se planeias um evento aí.
permits-hint-order-office = { $amt ->
        [none] Para ruas, praças e outros terrenos públicos costuma ser competente o Ordnungsamt (serviço de ordem pública) do Gemeinde { $gemeinde }.
       *[other] Para ruas, praças e outros terrenos públicos costuma ser competente o Ordnungsamt (serviço de ordem pública): { $amt }, para o Gemeinde { $gemeinde }.
    }
permits-hint-park-operator = Gestor de um parque ou jardim na área do mapa segundo o OpenStreetMap: { $operator }. Pergunta-lhe antes de o usares.
permits-hint-school-operator = Gestor da escola ou instituição segundo o OpenStreetMap: { $operator }. Para os seus terrenos, pergunta à direção da escola ou a este organismo.
permits-section-districts = Bezirke (distritos urbanos, { $source })
permits-section-green-spaces = Espaços verdes ({ $source })
permits-section-owners = Terrenos do estado federado e do Bund ({ $source })
permits-section-monuments = Monumentos ({ $source })
permits-section-protected-objects = Monumentos naturais e outros objetos protegidos ({ $source })
permits-none-districts = Segundo { $source }, a área do mapa não fica em nenhum Bezirk.
permits-none-green-spaces = Segundo { $source }, nenhum espaço verde público fica na área do mapa.
permits-none-owners = Segundo { $source }, nenhuma parcela do estado federado ou do Bund fica na área do mapa.
permits-none-monuments = Segundo { $source }, nenhum monumento fica na área do mapa.
permits-none-protected-objects = Segundo { $source }, nenhum dos objetos protegidos que contém fica na área do mapa.
permits-none-sampled = Nos pontos consultados, { $source } não nomeia nada aqui.
permits-gaps = Os dados de { $source } não estão completos: { $gaps }.
permits-sampled = { $source } só responde para pontos isolados. O freemapper consultou uma grelha de pontos sobre o mapa: as percentagens são estimativas, e o que fica entre os pontos pode faltar.
permits-share-line = { $name }: { $share }
permits-count-line = { $name }: { $count }
permits-green-space-district = Bezirk { $district }
permits-green-space-dedication = afetação: { $dedication }
permits-playgrounds-none = Nenhum parque infantil público fica na área do mapa.
permits-playgrounds-one = Um parque infantil público fica na área do mapa. Não é listado individualmente.
permits-playgrounds-many = { $count } parques infantis públicos ficam na área do mapa. Não são listados um a um.
permits-owner-other = Outros proprietários públicos
permits-owners-rest = Para o resto da área os dados não nomeiam proprietário.
permits-monuments-total = Monumentos total ou parcialmente na área do mapa: { $count }.{ $links ->
        [yes] {" "}As ligações levam às suas entradas na lista de monumentos.
       *[no] {""}
    }
permits-monuments-links-left = Mais { $count } entradas só são contadas aqui, sem ligação.
permits-object-kind = { $kind ->
        [natural-monument] Monumento natural (Naturdenkmal)
        [protected-landscape-part] Elemento de paisagem protegido (geschützter Landschaftsbestandteil)
        [biotope] Biótopo legalmente protegido (geschütztes Biotop)
        [national-park] Parque nacional (park narodowy)
        [park-buffer-zone] Zona tampão de um parque (otulina)
        [landscape-park] Parque paisagístico (park krajobrazowy)
        [nature-reserve] Reserva natural (rezerwat przyrody)
        [protected-landscape-area] Área de paisagem protegida (obszar chronionego krajobrazu)
        [natura2000-habitats] Sítio Natura 2000 para habitats (SOO)
        [natura2000-birds] Sítio Natura 2000 para aves (OSO)
        [ecological-site] Área ecológica (użytek ekologiczny)
        [landscape-complex] Complexo natural e paisagístico (zespół przyrodniczo-krajobrazowy)
        [documentation-site] Sítio de documentação (stanowisko dokumentacyjne)
        [natural-monument-pl] Monumento natural (pomnik przyrody)
        [national-park-cz] Parque nacional (národní park, NP)
        [protected-landscape-area-cz] Área de paisagem protegida (chráněná krajinná oblast, CHKO)
        [national-nature-reserve] Reserva natural nacional (národní přírodní rezervace, NPR)
        [national-nature-monument] Monumento natural nacional (národní přírodní památka, NPP)
        [nature-reserve-cz] Reserva natural (přírodní rezervace, PR)
        [nature-monument-cz] Monumento natural (přírodní památka, PP)
        [protective-zone-cz] Zona de proteção (ochranné pásmo)
        [nature-zone-cz] Zona de proteção da natureza (zóna ochrany přírody)
        [natura2000-habitats-cz] Sítio Natura 2000 para habitats (evropsky významná lokalita, EVL)
        [natura2000-birds-cz] Sítio Natura 2000 para aves (ptačí oblast, PO)
        [memorial-tree] Árvore notável (památný strom)
        [national-park-se] Parque nacional (nationalpark)
        [nature-reserve-se] Reserva natural (naturreservat)
        [culture-reserve-se] Reserva cultural (kulturreservat)
        [nature-monument-se] Monumento natural (naturminne)
        [biotope-protection-se] Área de proteção de biótopos (biotopskyddsområde)
        [animal-plant-protection-se] Área de proteção de animais e plantas (djur- och växtskyddsområde)
        [landscape-image-protection-se] Área de proteção da paisagem (landskapsbildsskyddsområde)
        [water-protection-area-se] Área de proteção das águas (vattenskyddsområde)
        [interim-ban-se] Proibição provisória (interimistiskt förbud)
        [national-park-at] Parque nacional (Nationalpark)
        [nature-reserve-at] Reserva natural (Naturschutzgebiet)
        [european-protected-area-at] Área protegida europeia, Natura 2000 (Europaschutzgebiet)
        [landscape-protection-at] Área de proteção da paisagem (Landschaftsschutzgebiet)
        [protected-landscape-part-at] Parte da paisagem protegida (geschützter Landschaftsteil)
        [nature-park-at] Parque natural (Naturpark)
        [biosphere-reserve-at] Parque da biosfera (Biosphärenpark)
        [site-of-special-scientific-interest] Site of Special Scientific Interest (SSSI)
        [other-protected-area-at] Outra área protegida (sonstiges Schutzgebiet)
        [national-park-fr] Parque nacional (parc national)
        [national-nature-reserve-fr] Reserva natural nacional (réserve naturelle nationale)
        [regional-nature-reserve-fr] Reserva natural regional (réserve naturelle régionale)
        [natura2000-habitats-fr] Sítio Natura 2000 de habitats (site d'importance communautaire, zone spéciale de conservation)
        [natura2000-birds-fr] Sítio Natura 2000 de aves (zone de protection spéciale)
        [znieff1-fr] ZNIEFF de tipo I, um inventário sem proteção jurídica
        [znieff2-fr] ZNIEFF de tipo II, um inventário sem proteção jurídica
        [biotope-order-fr] Decreto de proteção de biótopo (arrêté de protection de biotope)
        [regional-nature-park-fr] Parque natural regional (parc naturel régional)
        [coastal-conservatory-fr] Terreno do Conservatoire du littoral
        [biological-reserve-fr] Reserva biológica (réserve biologique)
        [state-forest-fr] Floresta do Estado (forêt domaniale)
        [public-forest-fr] Floresta pública sujeita ao regime florestal (forêt soumise au régime forestier)
        [natura2000-nl] Zona Natura 2000 (Natura 2000-gebied)
        [natura2000-dk] Zona Natura 2000 (Natura 2000-område)
        [protected-area-no] Área protegida (verneområde)
        [natura2000-fi] Zona Natura 2000 (Natura 2000 -alue)
        [protected-area-fi] Reserva natural ou zona de natureza selvagem (luonnonsuojelualue, erämaa-alue)
        [natura2000-ee] Sítio Natura 2000 (loodusala, linnuala)
        [protected-area-ee] Área ou elemento natural protegido (kaitseala, hoiuala, kaitstav üksikobjekt)
        [natura2000-it] Sítio Natura 2000 (ZSC, ZPS)
        [park-tn] Parque natural ou nacional (parco naturale, parco nazionale)
        [reserve-tn] Reserva natural provincial (riserva naturale provinciale)
        [biotope-bz] Biótopo protegido (biotopo protetto)
        [natural-monument-bz] Monumento natural (monumento naturale)
        [landscape-bz] Zona de proteção da paisagem (tutela paesaggistica)
        [element-bz] Elemento paisagístico protegido
        [natura2000-be] Zona Natura 2000 (Natura 2000-gebied, zone Natura 2000)
        [protected-area-be] Área protegida (natuurreservaat, réserve naturelle)
        [national-park-ch] Parque Nacional Suíço (Schweizerischer Nationalpark)
        [nature-park-ch] Parque natural de importância nacional (Naturpark)
        [federal-inventory-ch] Objeto de um inventário federal (Bundesinventar)
        [game-reserve-ch] Reserva federal de caça ou de aves (Jagdbanngebiet)
        [forest-reserve-ch] Reserva florestal (Waldreservat)
        [emerald-site-ch] Sítio Esmeralda (Smaragd-Gebiet)
        [wildlife-quiet-zone-ch] Zona de sossego para a fauna (Wildruhezone)
        [area-of-special-scientific-interest] Area of Special Scientific Interest (ASSI)
        [special-area-of-conservation] Special Area of Conservation (SAC, Natura 2000)
        [special-protection-area] Special Protection Area (SPA, Natura 2000)
        [ramsar-site] Ramsar site (wetland of international importance)
        [nature-reserve-ni] Nature reserve (NNR or NR)
       *[special-rules] Área com regras especiais
    }
permits-object-count = { $count } objetos
permits-object-citations = Bases legais:
permits-source-note = { $source }: "{ $note }"
permits-hint-district-office = { $offices ->
        [hamburg] Para ruas, praças e espaços verdes no Bezirk { $district }, costuma ser competente o Bezirksamt { $district }, aí o Fachamt Management des öffentlichen Raumes (serviço de gestão do espaço público).
       *[berlin] Para ruas, praças e espaços verdes no Bezirk { $district }, costumam ser competentes o Ordnungsamt (serviço de ordem pública) e o Straßen- und Grünflächenamt (serviço de estradas e parques) do Bezirksamt { $district }.
    }
permits-hint-monument-authority = { $offices ->
        [hamburg] Para os monumentos na área do mapa, é competente o Denkmalschutzamt Hamburg (serviço de monumentos).
       *[berlin] Para os monumentos no Bezirk { $district }, é competente a autoridade inferior de monumentos (untere Denkmalschutzbehörde) do Bezirksamt { $district }.
    }
permits-hint-monument-lower-authority = { $known ->
        [no] Se há monumentos classificados na área do mapa, os dados aqui não o permitem dizer com certeza.
       *[yes] Há monumentos classificados na área do mapa.
    } Se uma corrida os toca, por exemplo com um controlo num monumento ou um percurso através de um local protegido, decide a autoridade inferior de monumentos (untere Denkmalschutzbehörde){ $kreisfrei ->
        [yes] . Aqui é a própria cidade de { $kreis }.
        [no] , normalmente o { $kreis }{ $gemeinde ->
            [none] .
           *[other] ; nalguns estados federados é o Gemeinde { $gemeinde }.
        }
       *[unknown] {" "}(normalmente o Landkreis ou a kreisfreie Stadt, nalguns estados federados o Gemeinde).
    }
permits-hint-nature-object-lower-authority = { $kreisfrei ->
        [yes] Os monumentos naturais, elementos de paisagem protegidos e biótopos protegidos no mapa são assunto da autoridade inferior de conservação da natureza (untere Naturschutzbehörde). Aqui é a própria cidade de { $kreis }.
        [no] Os monumentos naturais, elementos de paisagem protegidos e biótopos protegidos no mapa são assunto da autoridade inferior de conservação da natureza (untere Naturschutzbehörde), normalmente o { $kreis }.
       *[unknown] Os monumentos naturais, elementos de paisagem protegidos e biótopos protegidos no mapa são assunto da autoridade inferior de conservação da natureza (untere Naturschutzbehörde), normalmente o Landkreis ou a kreisfreie Stadt.
    }
permits-hint-biotope = Há biótopos legalmente protegidos na área do mapa{ $names ->
        [none] {""}
       *[other] {" "}({ $names })
    }. É proibido tudo o que os possa destruir ou prejudicar consideravelmente (§ 30 BNatSchG). Coloca controlos e percursos fora deles, ou pergunta à autoridade inferior de conservação da natureza (untere Naturschutzbehörde).
permits-hint-nature-object-authority = { $offices ->
        [hamburg] Para os monumentos naturais e elementos de paisagem protegidos no Bezirk { $district }, costuma ser competente o Bezirksamt { $district }.
       *[berlin] Para os monumentos naturais e elementos de paisagem protegidos no Bezirk { $district }, é competente a autoridade inferior de conservação da natureza (untere Naturschutzbehörde) do Bezirksamt { $district }.
    }
permits-hint-owner-share = { $unnamed ->
        [yes] Segundo os dados abertos do estado federado, { $share } da área do mapa pertence a outros proprietários públicos.
       *[no] Segundo os dados abertos do estado federado, { $share } da área do mapa pertence ao proprietário "{ $owner }".
    }
permits-hint-owners-unknown = { $rest ->
        [yes] Os proprietários do resto da área não se encontram nos dados abertos. Com um interesse legítimo (um organizador, por exemplo) podes pedir um extrato ao registo predial (Grundbuchamt); para terrenos públicos ajuda o Ordnungsamt ou o serviço de parques competente.
       *[no] Os proprietários destas áreas não se encontram nos dados abertos. Com um interesse legítimo (um organizador, por exemplo) podes pedir um extrato ao registo predial (Grundbuchamt); para terrenos públicos ajuda o Ordnungsamt ou o serviço de parques competente.
    }
permits-section-forest-units = Administração florestal ({ $source })
permits-section-state-forest = Floresta do estado federado ({ $source })
permits-none-forest-units = Segundo { $source }, a área do mapa não fica na área de nenhum serviço florestal.
permits-section-admin-units = Unidades administrativas ({ $source })
permits-none-admin-units = Segundo { $source }, a área do mapa não se situa em nenhuma unidade administrativa do registo.
permits-section-register-monuments = Monumentos do registo nacional ({ $source })
permits-none-register-monuments = Segundo { $source }, nenhum monumento registado se encontra no retângulo à volta da área do mapa.
permits-register-monuments-total = Monumentos registados no retângulo à volta da área do mapa: { $count }. O registo não indica a posição, por isso estas notas não podem dizer onde estão; é preciso verificá-lo no mapa.
permits-register-monuments-left = Mais { $count } são apenas contados aqui, sem nome.
permits-section-register-archaeology = Monumentos arqueológicos do registo nacional ({ $source })
permits-none-register-archaeology = Segundo { $source }, nenhum monumento arqueológico registado se encontra no retângulo à volta da área do mapa.
permits-register-archaeology-total = Monumentos arqueológicos registados no retângulo à volta da área do mapa: { $count }. O registo não indica a posição, por isso estas notas não podem dizer onde estão; é preciso verificá-lo no mapa.
permits-register-archaeology-left = Mais { $count } são apenas contados aqui, sem nome.
permits-section-register-history = Monumentos da história ({ $source })
permits-none-register-history = Segundo { $source }, nenhum monumento da história se encontra no retângulo em torno da área do mapa.
permits-register-history-in-area = Monumentos da história na área do mapa: { $count }.
permits-register-history-nearby = Outros monumentos da história no retângulo em torno da área do mapa, mas não na área do mapa: { $count }.
permits-register-history-left = Mais { $count } são apenas contados aqui, sem os nomes.
permits-admin-unit-code = { $name } (TERYT { $code })
permits-admin-unit-code-ruian = { $name } (RÚIAN { $code })
permits-admin-unit-code-plain = { $name } ({ $code })
permits-none-state-forest = Segundo { $source }, nenhuma floresta do estado federado fica na área do mapa.
permits-forest-units-reach = Um serviço florestal é competente para a floresta da sua área. A sua área pode abranger também cidades e campos.
permits-state-forest-office = competente: { $office }
permits-hint-forest-office = { $units ->
        [none] Serviço florestal competente para a floresta na área do mapa: { $office } ({ $administration }). Pergunta cedo aí quando planeares um evento na floresta.
       *[other] Serviço florestal competente para a floresta na área do mapa: { $office } ({ $administration }), { $units }. Pergunta cedo aí quando planeares um evento na floresta.
    }
permits-hint-forest-owner = { $office ->
        [known] Um evento na floresta precisa do consentimento dos proprietários florestais. O serviço florestal costuma poder dizer quem é o proprietário da floresta. Em vários estados federados, um evento organizado na floresta tem também de ser comunicado à autoridade florestal ou autorizado por ela.
       *[unknown] Um evento na floresta precisa do consentimento dos proprietários florestais. Em vários estados federados, um evento organizado na floresta tem também de ser comunicado à autoridade florestal ou autorizado por ela. Estas notas não nomeiam o serviço florestal competente aqui; a administração florestal do estado federado ou a autoridade florestal inferior podem dizer-to.
    }
permits-hint-forest-owner-pl = { $office ->
        [known] Um evento na floresta costuma precisar do consentimento do proprietário da floresta. O distrito florestal (Nadleśnictwo) indicado acima costuma poder dizer quem cuida da floresta. A floresta que não pertence às Florestas do Estado, por exemplo uma floresta privada, não consta dos dados destas notas. A floresta que não pertence ao Estado, por exemplo uma floresta privada ou municipal, está sob a supervisão do starosta (starosta) quanto à gestão florestal (lei das florestas, art. 5 ust. 1 pkt 2); pergunte aí no starostwo powiatowe.
       *[unknown] Um evento na floresta costuma precisar do consentimento do proprietário da floresta. Estas notas não indicam nenhum distrito florestal das Florestas do Estado para a área do mapa; os dados abrangem apenas as Florestas do Estado, por isso a floresta pode pertencer a outra pessoa, por exemplo a um proprietário privado. Quem é o proprietário tem de ser apurado à parte. A floresta que não pertence ao Estado, por exemplo uma floresta privada ou municipal, está sob a supervisão do starosta (starosta) quanto à gestão florestal (lei das florestas, art. 5 ust. 1 pkt 2); pergunte aí no starostwo powiatowe.
    }
permits-hint-monument-register-pl = Há monumentos do registo nacional no retângulo à volta da área do mapa. As suas posições não constam dos dados; verifique no mapa onde estão. Segundo o art. 36 ust. 1 da lei de proteção dos monumentos (ustawa o ochronie zabytków), os trabalhos de conservação, restauro e construção num monumento registado precisam da licença do conservador de monumentos da voivodia (Wojewódzki Konserwator Zabytków). Desde 3 de junho de 2026, as obras na envolvente de um monumento, a mudança do seu uso, os dispositivos ou painéis colocados nele e outras ações que possam alterar a sua substância ou aspeto precisam apenas de uma comunicação ao conservador (art. 36aa); este pode opor-se no prazo de 60 dias e então exigir uma licença. A lei não nomeia uma corrida nem um controlo como tais; pergunte ao gabinete do conservador se um evento toca um monumento ou a sua envolvente.
permits-hint-archaeology-register-pl = Há monumentos arqueológicos do registo nacional no retângulo à volta da área do mapa. As suas posições não constam dos dados; verifique no mapa onde estão. Segundo o art. 36 ust. 1 da lei de proteção dos monumentos (ustawa o ochronie zabytków), a investigação arqueológica (pkt 5), a procura de monumentos móveis escondidos ou abandonados com aparelhos eletrónicos ou técnicos, como detetores de metais (pkt 12), e os trabalhos de conservação, restauro ou construção num monumento registado (pkt 1) precisam da autorização do conservador de monumentos do voivodato (Wojewódzki Konserwator Zabytków). A autorização para buscas caduca a 1 de janeiro de 2027: o art. 36b passa então a permitir que uma pessoa maior de idade procure com o consentimento do proprietário e do possuidor do imóvel, depois de uma comunicação no registo de buscas através da aplicação do ministério da cultura, e o art. 36c proíbe tais buscas, entre outros locais, em monumentos registados e a menos de 10 m deles. A lei não nomeia um passeio, uma corrida ou um controlo como tal; pergunte ao gabinete do conservador se um evento ou trabalho de campo toca um sítio registado.
permits-hint-history-register-pl = Um monumento da história (Pomnik historii) encontra-se na área do mapa ou perto dela; a secção sobre os monumentos da história diz qual. O presidente da República da Polónia declara, por regulamento, Pomnik historii um monumento imóvel inscrito no registo, ou um parque cultural, de valor especial (art. 15 ust. 1 da lei de proteção dos monumentos, ustawa o ochronie zabytków). Já está, portanto, sob a proteção do registo ou do parque cultural. Para obras num monumento inscrito no registo, o conservador de monumentos da voivodia (Wojewódzki Konserwator Zabytków) tem de conceder uma autorização (art. 36 ust. 1); num parque cultural, a deliberação do conselho da gmina fixa as proibições e limitações (art. 16 ust. 2, art. 17 ust. 1). A lei não nomeia um passeio, uma corrida ou um controlo como tais; pergunte ao gabinete do conservador se um evento ou um trabalho de campo toca o monumento.
permits-hint-gmina-nature-pl = { $gmina ->
        [none] A área do mapa inclui um monumento natural (pomnik przyrody), uma área ecológica (użytek ekologiczny), um complexo natural e paisagístico (zespół przyrodniczo-krajobrazowy) ou um sítio de documentação (stanowisko dokumentacyjne). O conselho da gmina estabelece-os por deliberação, que indica quem fiscaliza o objeto e que proibições se aplicam (art. 44 da Lei de Conservação da Natureza). A própria lei não prevê aqui nenhuma licença para um evento. Peça a deliberação e o responsável pela fiscalização ao serviço da gmina em cujo território o objeto se encontra.
       *[other] A área do mapa inclui um monumento natural (pomnik przyrody), uma área ecológica (użytek ekologiczny), um complexo natural e paisagístico (zespół przyrodniczo-krajobrazowy) ou um sítio de documentação (stanowisko dokumentacyjne). O conselho da gmina estabelece-os por deliberação, que indica quem fiscaliza o objeto e que proibições se aplicam (art. 44 da Lei de Conservação da Natureza). A própria lei não prevê aqui nenhuma licença para um evento. Peça a deliberação e o responsável pela fiscalização { $count ->
        [one] ao serviço da gmina ({ $gmina }) em cujo território o objeto se encontra
       *[other] aos serviços das gminas ({ $gmina }), cada um para os objetos do seu território
    }.
    }
permits-hint-gmina-roads-pl = Um evento que perturba o trânsito ou usa uma rua de forma especial precisa de licença nos termos do art. 65 do Código da Estrada, pedida com pelo menos 30 dias de antecedência. Quem a emite é o órgão que gere o trânsito na via: o starosta para as vias do powiat e da gmina, o presidente da câmara numa cidade com direitos de powiat, o marechal do voivodato ou a GDDKiA para as restantes vias (art. 10 e 65b). O gestor de uma via da gmina é o wójt, burmistrz ou prezydent miasta { $count ->
        [one] da gmina ({ $gmina });
       *[other] de cada uma das gminas ({ $gmina });
    } o gestor decide sobre a ocupação da faixa da via (art. 19 e 40 da Lei das Estradas Públicas). Estas notas não mostram a categoria das vias.
permits-hint-gmina-land-pl = Se um terreno da área do mapa pertence à gmina, por exemplo um parque municipal, uma praça, um recinto escolar ou uma floresta, é administrado pelo wójt, burmistrz ou prezydent miasta, que representa a gmina (art. 30 e 31 da Lei da Autonomia da Gmina). Peça o consentimento { $count ->
        [one] ao serviço da gmina ({ $gmina }) antes
       *[other] aos serviços das gminas ({ $gmina }) antes
    } de o usar. Estas notas não mostram a quem pertence o terreno.
permits-hint-protected-areas-cz = Há áreas protegidas ou objetos de conservação da natureza na área do mapa. Segundo a lei de proteção da natureza e da paisagem (lei n.º 114/1992 Sb.), num parque nacional são proibidos eventos desportivos, turísticos e outros eventos públicos organizados fora dos locais que a autoridade de conservação da natureza reservou (§ 16 odst. 1 písm. q), e na zona de proteção de um parque nacional os eventos de massas deste tipo fora desses locais e fora das áreas construídas precisam do consentimento da autoridade (§ 37 odst. 3 písm. d). Numa reserva natural nacional é proibido entrar ou circular fora dos caminhos marcados com o consentimento da autoridade (§ 29 písm. d). São autoridades de conservação da natureza, entre outras, a administração de um parque nacional, a Agência de Conservação da Natureza (AOPK ČR), o gabinete regional (krajský úřad) e o gabinete de um município com competências alargadas (§ 75 odst. 1). Outras áreas e objetos protegidos têm condições de proteção próprias. Consulte a autoridade com antecedência se planeia um evento aí.
permits-hint-monuments-cz = Há monumentos culturais ou zonas de monumentos da lista estatal na área do mapa. Segundo a lei de preservação do património do Estado (lei n.º 20/1987 Sb., § 14 odst. 1 e 2), o proprietário de um monumento tem de pedir antecipadamente uma decisão ou um parecer vinculativo antes de trabalhos de manutenção, reparação, reconstrução ou outra alteração do monumento ou da sua envolvente. O mesmo vale para o proprietário de um imóvel numa reserva de monumentos, numa zona de monumentos ou na zona de proteção de um monumento, para uma construção, a alteração de uma construção, trabalhos no terreno, um dispositivo ou um painel, a remoção de uma estrutura, o tratamento de árvores ou trabalhos de manutenção. Decide o gabinete do município com competências alargadas{ $orp ->
        [none] {""}
       *[other] {" "}({ $orp})
    }, e, no caso de um monumento cultural nacional, o gabinete regional. A lei não nomeia uma caminhada, uma corrida ou um controlo como tais; pergunte a esse gabinete se um evento toca um monumento ou coloca nele dispositivos ou painéis.
permits-hint-forest-owner-cz = Um evento desportivo, cultural ou social de massas em terreno destinado às funções da floresta só pode realizar-se com o consentimento escrito do proprietário da floresta em que decorre (lei das florestas, lei n.º 289/1995 Sb., § 20 odst. 5). O organizador tem também de comunicar o evento por escrito ao gabinete do município com competências alargadas{ $orp ->
        [none] {""}
       *[other] {" "}({ $orp})
    }, ou ao gabinete regional se o evento ultrapassar o território de um desses municípios, o mais tardar 30 dias antes do evento. A comunicação indica a data e o local, como o evento é assegurado, o número esperado de participantes e os consentimentos escritos dos proprietários (mesmo parágrafo). Estas notas não indicam quem é o proprietário da floresta; pergunte cedo aos proprietários florestais.
permits-hint-roads-cz = Um evento que usa uma estrada de forma diferente da habitual, por exemplo um evento desportivo, cultural ou semelhante que possa pôr em perigo a segurança ou a fluidez do trânsito, precisa de licença do gabinete competente da administração rodoviária. É emitida com o consentimento prévio do proprietário da estrada e, quando a segurança ou a fluidez do trânsito puderem ser afetadas, da Polícia da República Checa (lei das estradas, lei n.º 13/1997 Sb., § 25 odst. 1 e odst. 6 písm. d). O gabinete é a câmara municipal para as estradas locais, ou o gabinete do município com competências alargadas onde este decide, e o gabinete do município com competências alargadas para as estradas de segunda e terceira classe (§ 40 odst. 4 e 5). Municípios na área do mapa: { $gmina }. Estas notas não indicam a classe das estradas.
permits-hint-protected-areas-se = Na área do mapa há áreas protegidas de conservação da natureza. Segundo o Código do Ambiente sueco (Miljöbalken, SFS 1998:808, capítulo 7), a decisão sobre uma reserva natural, um monumento natural ou uma reserva cultural fixa as restrições que ali se aplicam, e elas podem incluir a proibição de entrar na área durante todo o ano ou parte dele (7 kap. 5, 9 e 10 §). O conselho administrativo do condado (länsstyrelsen) ou o município que tomou a decisão pode conceder uma exceção havendo razões especiais (7 kap. 7 §). Num parque nacional, regulamentos restringem o uso da terra e da água (7 kap. 3 §). Numa área de proteção de animais e plantas, regulamentos podem limitar o direito do público de permanecer ali (7 kap. 12 §). Numa área de proteção de biótopos, é proibida qualquer atividade ou medida que possa prejudicar o meio natural (7 kap. 11 §). Quem usa o direito de acesso público à natureza (allemansrätten) deve mostrar consideração (7 kap. 1 §). Pergunte cedo ao conselho administrativo do condado ou ao gestor da área quando planear um evento ali.
permits-hint-protected-areas-at = Na área do mapa há áreas de conservação da natureza. Na Áustria, a proteção da natureza é da competência dos estados federados (Länder): cada um tem a sua lei de proteção da natureza (Naturschutzgesetz), e o regulamento de uma área protegida (Verordnung) estabelece o que nela é permitido. Pode proibir ou limitar eventos, sair dos trilhos sinalizados e veículos a motor, ou sujeitá-los a uma autorização da autoridade de proteção da natureza. As regras são mais rigorosas num parque nacional e numa reserva natural. A autoridade de proteção da natureza é, conforme o estado, a autoridade administrativa do distrito (Bezirksverwaltungsbehörde) ou o governo do estado (Landesregierung). Consulte-a, ou o gestor da área, com antecedência se planeia um evento aí. Estas notas não mostram que regras se aplicam a uma área concreta.
permits-hint-councils-gb = Autoridades locais na área do mapa: { $councils }. Para eventos em terrenos geridos pela autarquia, contacte o serviço de eventos ou de parques. Para aceder a outros terrenos, consulte o proprietário ou gestor.
permits-hint-protected-sites-ni = Na área do mapa há sítios protegidos de conservação da natureza. Para cada Area of Special Scientific Interest (ASSI), a declaração enumera as operações que precisam do consentimento da Northern Ireland Environment Agency (NIEA) (Environment (Northern Ireland) Order 2002). As Special Areas of Conservation e as Special Protection Areas são sítios europeus (Conservation (Natural Habitats, etc.) Regulations (Northern Ireland) 1995). Contacte cedo a NIEA se planear um evento ali, e o gestor de uma reserva natural para um evento nela.
permits-hint-forest-ni = A área do mapa inclui floresta. Muitas florestas da Irlanda do Norte são geridas pelo Forest Service do Department of Agriculture, Environment and Rural Affairs (DAERA), que emite licenças para eventos organizados nas suas florestas. Nenhuma fonte aberta mostra os terrenos do Forest Service, pelo que estas notas não podem dizer a quem pertence a floresta. Contacte cedo o Forest Service ou o proprietário.
permits-hint-monuments-ni = Na área do mapa há monumentos protegidos (scheduled monuments) ou edifícios classificados (listed buildings). Obras num scheduled monument, incluindo as que mexem no seu solo, precisam do consentimento do Department for Communities (scheduled monument consent; Historic Monuments and Archaeological Objects (Northern Ireland) Order 1995). Contacte cedo a sua Historic Environment Division se o seu evento montar estruturas fixas, escavar ou alterar o solo de outra forma perto deles.
permits-hint-monuments-at = Estes dados não mostram se há um monumento na área do mapa: o programa não tem para a Áustria nenhuma fonte com a posição dos monumentos. Nos termos da lei de proteção de monumentos (Denkmalschutzgesetz, BGBl. n.º 533/1923), o Gabinete Federal de Monumentos (Bundesdenkmalamt) publica a lista dos monumentos imóveis protegidos, ordenada por estado federado, município e morada; a lista não indica a posição e não é juridicamente vinculativa. A proteção consta do registo predial. A destruição ou a alteração de um monumento protegido exige a autorização do Bundesdenkmalamt. Pergunte com antecedência ao gabinete regional do Bundesdenkmalamt (Landeskonservatorat) do estado federado se o seu evento instala estruturas fixas, escava ou altera o solo de outra forma e se há por perto edifícios, muros ou caminhos de valor histórico.
permits-hint-protected-areas-fr = Na área do mapa há espaços naturais protegidos ou inventários. Em França, as regras de um espaço protegido são as do ato que o criou. Podem proibir ou limitar eventos, o acesso, veículos motorizados e a saída dos trilhos, ou sujeitá-los a uma autorização. Isto aplica-se sobretudo num parque nacional e numa reserva natural (Código do Ambiente, Code de l'environnement, art. L. 331-1 e segs. e L. 332-1 e segs.) e num espaço sujeito a um decreto de proteção de biótopo (arrêté de protection de biotope, art. R. 411-15 e segs.). Um evento desportivo ou outro evento num sítio Natura 2000 ou junto dele pode exigir uma avaliação dos seus efeitos no sítio (art. L. 414-4). Uma ZNIEFF é um inventário sem proteção jurídica; mostra onde há habitats de valor. Consulte com antecedência o gestor do espaço indicado nas notas, ou a DREAL da região, se planeia um evento aí. Estas notas não indicam que regras se aplicam a um determinado espaço.
permits-hint-forest-fr = { $public ->
        [yes] Na área do mapa há uma floresta pública sujeita ao regime florestal. O ONF (Office national des forêts) gere as florestas do Estado (forêts domaniales) e as florestas dos municípios e de outros entes públicos sujeitas ao regime florestal (Código Florestal, Code forestier). Consulte com antecedência a agência competente do ONF se planeia um evento aí e, numa floresta municipal, também a respetiva mairie. Estas notas não mostram florestas privadas: consulte os seus proprietários.
       *[other] A área do mapa tem floresta. Estas notas mostram apenas as florestas públicas geridas pelo ONF; a maior parte da floresta em França é privada e não consta de nenhum dado aberto. Consulte com antecedência os proprietários da floresta se planeia um evento aí e, numa floresta sujeita ao regime florestal, o ONF competente.
    }
permits-hint-monuments-fr = Estes dados mostram monumentos e sítios apenas até onde chegam as servidões do Géoportail de l'Urbanisme (GPU): as autoridades carregaram-nas, pelo que não estão completas e podem estar desatualizadas, e o registo dos monumentos (Mérimée) não tem nenhum serviço com posições. Por isso, um monumento ou um sítio pode estar na área do mapa mesmo que estas notas não nomeiem nenhum. Em redor de um monumento histórico protegido há uma zona de proteção (abords), em regra com raio de 500 m; as obras num imóvel dessa zona precisam do acordo do arquiteto dos edifícios de França (Architecte des Bâtiments de France, ABF; Code du patrimoine, art. L. 632-2). Os sítios classificados e inscritos (Code de l'environnement, art. L. 341-1 e segs.) e os sítios patrimoniais notáveis (site patrimonial remarquable, Code du patrimoine, livro VI) têm regras próprias para obras. Consulte com antecedência a unidade departamental de arquitetura e património (UDAP) se o seu evento instala estruturas fixas, escava ou altera o terreno de outra forma e há por perto edifícios, muros ou caminhos de valor histórico. Estas notas não mostram sítios arqueológicos.
permits-hint-communes-fr = Municípios na área do mapa: { $communes }. O presidente da câmara decide sobre o uso do espaço público e das vias municipais, e um evento desportivo em vias públicas precisa, consoante o tipo, de uma declaração ou de uma autorização da prefeitura (Código do Desporto, Code du sport). Consulte com antecedência a mairie se planeia um evento aí. Estas notas não mostram a classe das vias.
permits-hint-protected-areas-dk = Na área do mapa há uma zona Natura 2000. As atividades que podem prejudicar uma zona assim, incluindo eventos, podem precisar de licença ou de uma avaliação dos efeitos segundo as regras dinamarquesas de proteção da natureza. Convém perguntar primeiro ao município (kommune) ou ao gestor da zona, muitas vezes a Agência dinamarquesa da Natureza (Naturstyrelsen). Pergunte com antecedência quando planear um evento aí. Estas notas não mostram que regras se aplicam a uma zona concreta.
permits-hint-monuments-dk = Na área do mapa há monumentos antigos protegidos (fredede fortidsminder). Segundo a lei dinamarquesa dos museus (museumsloven), o estado de um monumento protegido e da faixa à sua volta não pode ser alterado sem licença da Agência da Cultura e dos Palácios (Slots- og Kulturstyrelsen), e uma linha de proteção limita a construção na envolvente mais ampla. Pergunte com antecedência à agência ou ao museu local se o seu evento montar estruturas fixas, escavar ou alterar o terreno aí. Os edifícios protegidos e os monumentos sem proteção não estão nestes dados.
permits-hint-forest-dk = A área do mapa tem floresta, ou o OpenStreetMap não o sabe dizer. A floresta na Dinamarca tem muitos proprietários: a Naturstyrelsen para as florestas do Estado, municípios, fundações e muitos particulares. Nenhuma fonte aberta mostra os proprietários, por isso estas notas não os podem nomear. A lei florestal dinamarquesa (skovloven) permite andar na floresta, mas um evento organizado precisa do acordo do proprietário. Pergunte ao proprietário com antecedência quando planear um evento aí.
permits-hint-protected-areas-no = Na área do mapa há uma área protegida (verneområde). Segundo a lei norueguesa da diversidade natural (naturmangfoldloven), cada área tem o seu próprio regulamento de proteção (verneforskrift), que pode proibir ou limitar eventos, veículos, campismo e fogo, e indica quem pode conceder uma derrogação. O Statsforvalteren (a administração estatal do condado) gere a maioria das áreas; algumas têm um conselho próprio. Pergunte com antecedência se planeia um evento. As áreas apenas propostas não constam destes dados.
permits-hint-monuments-no = Estes dados não mostram se um monumento se encontra na área do mapa: o programa não tem nenhuma fonte com a posição dos monumentos na Noruega. Segundo a lei do património cultural (kulturminneloven), os sítios arqueológicos anteriores a 1537 e os sítios sami com mais de 100 anos estão protegidos por lei, com uma zona de segurança de 5 m à volta, e uma medida que os possa danificar exige a autorização da fylkeskommune, do Parlamento sami (Sametinget) ou da Riksantikvaren (a direção do património cultural). Consulte o mapa público da Riksantikvaren (Kulturminnesøk) e pergunte com antecedência à fylkeskommune se o seu evento instala estruturas fixas, escava ou altera o terreno.
permits-hint-forest-no = A área do mapa tem floresta, ou o OpenStreetMap não o consegue dizer. A maior parte da floresta norueguesa pertence a particulares; a floresta do Estado é gerida pela Statskog e os municípios possuem uma parte. Nenhuma fonte aberta mostra os proprietários, por isso estas notas não os podem nomear. A lei das atividades ao ar livre (friluftsloven) permite andar em terreno não cultivado, mas um evento organizado precisa do acordo do proprietário. Pergunte com antecedência ao proprietário se planeia um evento.
permits-hint-protected-areas-fi = Na área do mapa há uma zona protegida: uma zona Natura 2000, uma reserva natural ou uma zona de natureza selvagem. Segundo a lei de conservação da natureza (luonnonsuojelulaki), a decisão de proteção de cada zona limita o que é permitido nela, e um projeto que possa prejudicar uma zona Natura 2000 precisa de avaliação. O centro ELY (elinvoimakeskus) trata da conservação da natureza e a Metsähallitus gere a maioria das zonas do Estado. Pergunte cedo se planeia um evento aí. Estas notas não mostram que regras se aplicam a uma zona concreta.
permits-hint-monuments-fi = Na área do mapa há património cultural protegido: vestígios arqueológicos, ambientes construídos de importância nacional (RKY), locais do Património Mundial ou edifícios protegidos. Segundo a lei das antiguidades (muinaismuistolaki), os vestígios arqueológicos estão protegidos por lei, e escavá-los, cobri-los ou alterá-los exige a autorização da Agência Finlandesa do Património (Museovirasto). Pergunte cedo à agência, ao museu regional ou ao município se o seu evento levanta estruturas fixas, escava ou altera o terreno aí. Os edifícios protegidos por um plano do município e o património regional não constam destes dados.
permits-hint-forest-fi = A área do mapa contém floresta, ou o OpenStreetMap não o sabe dizer. A floresta na Finlândia tem muitos proprietários: os particulares possuem a maior parte, a Metsähallitus gere a floresta do Estado, e empresas, paróquias e municípios possuem alguma. Nenhuma fonte aberta mostra os proprietários, por isso estas notas não os podem nomear. O direito de acesso de todos (jokamiehenoikeus) permite caminhar na floresta, mas um evento organizado precisa do consentimento do proprietário. Pergunte cedo ao proprietário se planeia um evento aí.
permits-hint-protected-areas-ee = Na área do mapa há uma área ou um elemento natural protegido. Segundo a lei de conservação da natureza (looduskaitseseadus), as regras de proteção (kaitse-eeskiri) de cada área limitam o que é permitido, e um evento numa área protegida pode precisar do consentimento da Agência do Ambiente (Keskkonnaamet). Pergunte com antecedência se planeia um evento ali. Estas notas não mostram que regras se aplicam a uma dada área.
permits-hint-monuments-ee = Na área do mapa há monumentos culturais. Segundo a lei de proteção do património (muinsuskaitseseadus), os monumentos e as suas zonas de proteção (normalmente 50 m) estão protegidos, e escavar ou montar estruturas pode exigir autorização da Agência do Património (Muinsuskaitseamet). Consulte cedo a agência ou o município se o evento monta estruturas fixas, escava ou altera o solo.
permits-hint-forest-ee = A área do mapa contém floresta, ou o OpenStreetMap não o sabe dizer. A floresta do Estado é gerida pelo centro florestal estatal (RMK) e o resto pertence a particulares e outros; estas notas não mostram os proprietários. O direito de livre acesso (igaüheõigus) permite caminhar em floresta não vedada, mas um evento organizado precisa do acordo do proprietário. Pergunte cedo ao RMK ou ao proprietário.
permits-hint-municipalities-ee = A área do mapa fica em: { $municipalities }. Consulte cedo o município se o evento precisar de licença de evento público ou usar ruas e terrenos públicos.
permits-hint-protected-areas-tn = Há uma área protegida na zona do mapa: um sítio Natura 2000, um parque ou uma reserva natural provincial. Aplica-se a lei provincial 11/2007 sobre florestas e proteção da natureza, e as atividades que podem prejudicar um sítio Natura 2000, incluindo eventos, podem exigir uma avaliação de incidência (valutazione di incidenza). Consulte cedo a Província Autónoma de Trento e, num parque, a respetiva entidade gestora. Estas notas não indicam que regras se aplicam a uma área concreta.
permits-hint-monuments-tn = Há bens culturais protegidos na zona do mapa. Segundo o Código dos bens culturais e da paisagem (D.Lgs. 42/2004), as obras em bens protegidos precisam de autorização da Soprintendenza per i beni culturali da Província. Consulte cedo se o seu evento instalar estruturas fixas, escavar ou fixar algo nesse local.
permits-hint-forest-tn = A zona do mapa tem floresta, ou o OpenStreetMap não permite dizê-lo. A floresta do Trentino pertence a municípios, às administrações de baldios (ASUC), a outros proprietários coletivos e a particulares; estas notas não indicam os proprietários. Um evento organizado precisa do acordo do proprietário. Se não souber quem é, pergunte no posto florestal (stazione forestale) da zona.
permits-hint-municipalities-tn = A zona do mapa situa-se em: { $municipalities }. Consulte cedo o município (comune) se o seu evento precisar de licença para evento público ou usar ruas e espaço público.
permits-hint-protected-areas-bz = Na área do mapa há uma área ou um objeto protegido: um sítio Natura 2000, um parque natural ou nacional, um biótopo, um monumento natural, uma zona de proteção da paisagem ou um elemento paisagístico protegido. Aplica-se a lei provincial de proteção da natureza (LP 6/2010), e os planos e projetos que possam prejudicar um sítio Natura 2000 exigem uma avaliação de incidências (valutazione di incidenza, art. 22). Pergunte cedo ao serviço de natureza da Província Autónoma de Bolzano se isto diz respeito ao seu evento e, num parque natural, também à sua administração. Estas notas não mostram que regras valem numa dada área.
permits-hint-monuments-bz = Na área do mapa há edifícios protegidos ou zonas arqueológicas. Segundo o Código do património cultural e da paisagem (D.Lgs. 42/2004), as obras em bens protegidos precisam da autorização do serviço de monumentos da Província de Bolzano. Pergunte cedo se o seu evento ali monta estruturas fixas ou prende alguma coisa, e não escave numa zona arqueológica.
permits-hint-forest-bz = A área do mapa tem floresta, ou o OpenStreetMap não permite saber. No Tirol do Sul a floresta pertence a particulares, municípios, administrações de baldios (frações) e outros proprietários, que estas notas não indicam. Um evento organizado precisa do acordo do proprietário, e aplica-se a lei florestal provincial (LP 21/1996). Se não souber quem é, pergunte no posto florestal (stazione forestale) da zona.
permits-hint-municipalities-bz = A área do mapa fica em: { $municipalities }. Pergunte cedo ao município (comune) se o seu evento precisa de licença para eventos públicos ou usa ruas e terrenos públicos.
permits-hint-protected-areas-be = Uma área protegida situa-se na área do mapa: uma zona Natura 2000, uma reserva natural ou uma área semelhante. A conservação da natureza é da competência das três regiões: na Flandres o Agentschap Natuur en Bos (ANB) aplica o decreto da natureza (Natuurdecreet), na Valónia o Département de la Nature et des Forêts (DNF) aplica a lei da conservação da natureza, e na Região de Bruxelas-Capital a Bruxelles Environnement aplica a ordenança da conservação da natureza. As atividades que possam prejudicar uma área destas, eventos incluídos, podem precisar de uma licença ou de uma avaliação dos efeitos. Pergunte cedo ao organismo da região. Estas notas não mostram que regras se aplicam a uma área concreta.
permits-hint-monuments-be = Património protegido situa-se na área do mapa: monumentos, conjuntos urbanos, paisagens, sítios arqueológicos ou as suas zonas de proteção. O património é da competência das três regiões: na Flandres o Agentschap Onroerend Erfgoed aplica o decreto do património imóvel (Onroerenderfgoeddecreet), na Região de Bruxelas-Capital a urban.brussels aplica o código bruxelense do ordenamento do território (CoBAT), e na Valónia a Agence wallonne du Patrimoine (AWaP) aplica o código valão do património. As obras num objeto protegido ou na sua zona de proteção costumam precisar de uma licença. Pergunte cedo ao organismo se o seu evento montar aí estruturas fixas, escavar ou alterar o terreno. O património que consta apenas de um inventário e não está protegido não está nestes dados.
permits-hint-forest-be = A área do mapa contém floresta, ou o OpenStreetMap não o sabe dizer. A floresta na Bélgica tem muitos proprietários: particulares, municípios e as regiões. O Agentschap Natuur en Bos (ANB) gere a floresta do governo flamengo segundo o decreto florestal (Bosdecreet), o Département de la Nature et des Forêts (DNF) cuida da floresta dos proprietários públicos da Valónia segundo o código florestal (Code forestier), e a Bruxelles Environnement gere a Floresta de Soignes em Bruxelas. Nenhuma fonte aberta mostra os proprietários da floresta privada, por isso estas notas não os podem nomear. Um evento organizado precisa do acordo do proprietário e, na floresta pública, do organismo que a gere. Pergunte cedo se planeia aí um evento.
permits-hint-protected-areas-nl = Na área do mapa há uma zona Natura 2000. As atividades que possam prejudicá-la, incluindo eventos, podem precisar de uma autorização ou de uma avaliação dos seus efeitos segundo as regras de natureza da Lei do Ambiente (Omgevingswet). A autoridade competente é normalmente a província. Pergunte cedo à província ou ao gestor da zona se planeia um evento lá. Estas notas não mostram que regras se aplicam a uma zona concreta.
permits-hint-monuments-nl = Na área do mapa há monumentos nacionais (rijksmonumenten) ou conjuntos urbanos ou aldeias protegidos. As obras num monumento nacional precisam normalmente de uma licença ambiental (omgevingsvergunning) do município, e um conjunto protegido (beschermd stads- of dorpsgezicht) tem regras próprias no plano do município. Pergunte cedo ao município se o seu evento monta estruturas fixas, escava ou altera o terreno. Os monumentos de uma província ou município e os sítios arqueológicos não constam destes dados.
permits-hint-forest-nl = A área do mapa tem floresta, ou o OpenStreetMap não o diz. A floresta nos Países Baixos tem muitos proprietários: Staatsbosbeheer, províncias, municípios, organizações de natureza como a Natuurmonumenten e particulares. Nenhuma fonte aberta mostra os proprietários, por isso estas notas não os podem nomear. Pergunte cedo ao proprietário da floresta e ao município se planeia um evento lá.
permits-hint-municipalities-nl = Municípios na área do mapa: { $municipalities }. O município decide sobre o uso do seu espaço público e das suas estradas, e um evento precisa normalmente de uma licença de evento (evenementenvergunning) do presidente da câmara segundo o regulamento local geral (algemene plaatselijke verordening, APV). Pergunte cedo ao município se planeia um evento lá. Estas notas não mostram a classe das estradas.
permits-hint-protected-areas-ch = Na área do mapa existem áreas protegidas ou objetos de inventário da conservação da natureza. Segundo a lei federal sobre a proteção da natureza e da paisagem (LPN, RS 451, art. 6), a inclusão de um objeto de importância nacional num inventário federal mostra que merece, em particular, ser conservado intacto ou, em todo o caso, ser tratado com o maior cuidado possível. Nas reservas federais de caça e nas reservas de aves a caça é proibida (lei da caça, LCP, RS 922.0, art. 11, n.º 5); isso não é uma proibição de entrar. Os cantões zelam para que os mamíferos e as aves selvagens estejam suficientemente protegidos contra perturbações (LCP, art. 7, n.º 4); numa zona de sossego para a fauna, os dados do gabinete federal indicam, zona a zona, uma proibição de entrar ou a obrigação de ficar nos caminhos. Os cantões podem designar reservas florestais (lei florestal, LFo, RS 921.0, art. 20, n.º 4). Pergunte cedo ao serviço cantonal de conservação da natureza se planeia um evento no local.
permits-hint-forest-ch = A área do mapa inclui floresta. Os cantões zelam para que a floresta seja acessível ao público; quando a conservação da floresta ou outros interesses públicos, em particular a proteção das plantas e dos animais selvagens, o exigirem, restringem o acesso a certas áreas florestais e sujeitam a autorização os grandes eventos na floresta (lei florestal, LFo, RS 921.0, art. 14). Pergunte cedo ao serviço florestal cantonal e aos proprietários da floresta se planeia um evento no local.
permits-hint-monuments-se = Na área do mapa há fornlämningar ou outros vestígios da história cultural do registo da Direção Nacional do Património sueca (Riksantikvarieämbetet). Segundo a lei sueca do património cultural (Kulturmiljölagen, SFS 1988:950), um monumento antigo (fornlämning) está protegido por lei (2 kap. 1 §): sem licença é proibido perturbá-lo, removê-lo, escavá-lo, cobri-lo ou alterá-lo ou danificá-lo por construção, plantação ou de outra forma (2 kap. 6 §). Ao monumento pertence a área necessária para o conservar e lhe dar espaço suficiente (fornlämningsområde, 2 kap. 2 §); o conselho administrativo do condado (länsstyrelsen) decide sobre os seus limites e sobre as licenças (2 kap. 2 § e 12 §). O registo chama a um vestígio possível monumento antigo enquanto precisar de mais investigação; outro vestígio da história cultural não cumpre os requisitos da lei, mas tem valor histórico-cultural. A qualidade do registo não está garantida: as informações podem faltar, estar erradas ou desatualizadas. Pergunte cedo ao conselho administrativo do condado quando o seu evento escavar, instalar estruturas fixas ou alterar de outra forma o terreno.
permits-section-water-protection = Áreas de proteção da água ({ $source })
permits-section-forest-functions = Funções da floresta e floresta protegida ({ $source })
permits-none-water-protection = Segundo { $source }, nenhuma área de proteção da água fica na área do mapa.
permits-none-forest-functions = Segundo { $source }, nenhuma floresta de recreio, floresta protegida, floresta natural ou área florestal fechada fica na área do mapa.
permits-water-zone = { $zone }
permits-forest-function-kind = { $kind ->
        [recreation] Floresta de recreio (Erholungswald)
        [protected] Floresta protegida (Bannwald ou Schutzwald)
        [natural] Floresta natural ou reserva integral (Naturwald, Totalreservat)
       *[closed] Área florestal fechada
    }
permits-hint-water-protection = { $inner ->
        [yes] A { $zone } da área de proteção da água "{ $name }" fica na área do mapa. Nas zonas I e II os eventos costumam estar excluídos. Pergunta à autoridade inferior das águas (untere Wasserbehörde{ $authority ->
            [none] {""}
           *[other] {", "}{ $authority }
        }).
        [no] A { $zone } da área de proteção da água "{ $name }" fica na área do mapa. Os eventos aí costumam ser possíveis; a autoridade inferior das águas (untere Wasserbehörde{ $authority ->
            [none] {""}
           *[other] {", "}{ $authority }
        }) pode dizer o que o regulamento permite.
       *[unknown] A área de proteção da água "{ $name }" fica na área do mapa. Os dados não dizem de que zona se trata. Nas zonas I e II os eventos costumam estar excluídos; pergunta à autoridade inferior das águas (untere Wasserbehörde{ $authority ->
            [none] {""}
           *[other] {", "}{ $authority }
        }).
    }
permits-hint-forest-function = { $kind ->
        [recreation] Há floresta de recreio (Erholungswald) na área do mapa{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Para eventos aí, pergunta à autoridade florestal.
        [protected] Há floresta protegida (Bannwald ou Schutzwald) na área do mapa{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Pergunta à autoridade florestal antes de planeares aí um evento.
        [natural] Há floresta natural ou uma reserva integral na área do mapa{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Sair dos caminhos é aí muitas vezes proibido; não coloques aí controlos sem perguntar à autoridade florestal.
       *[closed] Há na área do mapa uma área florestal onde não se pode entrar{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Deixa-a fora do percurso.
    }
permits-section-roads = Estradas classificadas segundo o OpenStreetMap
permits-none-roads = Segundo o OpenStreetMap, nenhuma Autobahn nem Bundes-, Landes-, Staats- ou Kreisstraße atravessa a área do mapa.
permits-road-line = { $class ->
        [autobahn] Autobahn (autoestrada)
        [bundesstrasse] Bundesstraße (estrada federal)
        [landesstrasse] Landesstraße ou Staatsstraße (estrada do estado federado)
       *[kreisstrasse] Kreisstraße (estrada distrital)
    }: { $refs }
permits-hint-road-class = { $class ->
        [autobahn] A Autobahn { $refs } atravessa a área do mapa. Um percurso só a pode cruzar por pontes ou passagens inferiores.
        [bundesstrasse] A Bundesstraße { $refs } atravessa a área do mapa. Um corte ou uma travessia com fiscais é ordenado pela autoridade de trânsito (Straßenverkehrsbehörde); a estrada costuma ser mantida pelo Bund através da administração de estradas do estado federado, nas cidades maiores muitas vezes pela cidade.
        [landesstrasse] A Landes- ou Staatsstraße { $refs } atravessa a área do mapa. Um corte ou uma travessia com fiscais é ordenado pela autoridade de trânsito (Straßenverkehrsbehörde); a estrada costuma ser mantida pelo estado federado, nas cidades maiores muitas vezes pela cidade.
       *[kreisstrasse] A Kreisstraße { $refs } atravessa a área do mapa. Um corte ou uma travessia com fiscais é ordenado pela autoridade de trânsito (Straßenverkehrsbehörde); a estrada costuma ser mantida pelo Kreis, nas cidades maiores muitas vezes pela cidade.
    }
permits-hint-state-forest = { $office ->
        [none] Segundo os dados abertos do estado federado, { $share } da área do mapa é floresta do estado federado do proprietário "{ $owner }".
       *[other] Segundo os dados abertos do estado federado, { $share } da área do mapa é floresta do estado federado do proprietário "{ $owner }". Competente: { $office }.
    }


error-project-unknown-sport = Unknown sport { $sport }. Use foot or mtbo.
help-arg-sport = Orienteering sport for the new project
mcp-param-sport = "foot" (default) or "mtbo".

# `freemapper share` (`src/share/`) and its pages (`web-share/`).
cli-share-connect = No tablet: { $address }, código { $code }
cli-share-running = { $path } está partilhado. Prime Ctrl+C quando tudo tiver voltado do tablet.
cli-share-no-network = nenhuma rede local encontrada; liga este computador ao Wi-Fi ou indica o seu endereço com --address
cli-share-not-local = { $address } não é um endereço de uma rede local; indica outro com --address
cli-share-pending = Ainda não está no projeto: { $folder }. O próximo `freemapper share` integra-o.
cli-share-waiting = Guardado em { $folder }, mas ainda não no projeto: { $reason }
cli-share-did-replace = { $path }: substituído; o ficheiro antigo é { $path }.bak.
cli-share-did-put-beside = { $path }: guardado como { $stored }, para nada ser sobrescrito neste computador.
cli-share-did-put-unreadable-beside = { $path }: não se consegue ler como mapa; guardado como { $stored }.
cli-share-did-nothing = { $path }: já existe.
cli-share-did-store = { $path }: novo.
cli-share-objects = Objetos: { $added } novos, { $gone } desaparecidos.
cli-share-other-project = estes ficheiros pertencem a outro projeto; partilha esse no computador
cli-share-update-desktop = a aplicação é mais recente do que o freemapper no computador; atualiza o freemapper
cli-share-update-app = o freemapper no computador é mais recente do que a aplicação; atualiza a aplicação
cli-share-not-accepted = { $name } não é aceite; só mapas, trilhos GPS e imagens podem voltar
cli-share-too-large = não é possível devolver mais de 1 GiB de uma vez
cli-share-too-many-files = não é possível devolver mais de { $count } ficheiros de uma vez
cli-share-damaged = os ficheiros chegaram danificados, por isso nada foi integrado; envia-os de novo ({ $error })
cli-share-code-wrong = Código errado.
share-title = freemapper – tablet
share-heading = O projeto para o tablet e de volta
share-qr = Código QR com o endereço para o tablet
share-scan-heading = Digitalizar
share-scan = Abre a aplicação freemapper-transfer no tablet, toca em Scan code e aponta a câmara ao código.
share-type-heading = Ou escrever
share-type = Na aplicação, ou sem ela no navegador do tablet:
share-address = Endereço
share-code = Código
share-code-locked = Foram introduzidos cinco códigos errados. Digitaliza o código QR ou inicia de novo o freemapper share.
share-other-network = O tablet tem de estar na mesma rede. Se não encontrar nada, talvez a certa seja outra rede deste computador: inicia de novo com --address.
share-not-encrypted = A transferência não é cifrada. Usa a rede de casa ou um ponto de acesso próprio, não um Wi-Fi aberto.
share-state = Estado
share-not-connected = Ainda nenhum tablet se ligou.
share-connected = Tablet ligado às { $time }. Ficheiros obtidos: { $count }
share-close-map = Se o mapa substituído estiver aberto no OpenOrienteering Mapper neste computador, fecha-o lá sem guardar e abre-o de novo.
share-stopped = O freemapper share parou. Inicia-o de novo para continuar.
share-browser = Este é o caminho sem a aplicação. A aplicação freemapper-transfer põe sozinha os ficheiros no sítio certo.
share-fetch-heading = Obter
share-fetch = Extrai o ficheiro ZIP para a pasta OOMapper do tablet. O OpenOrienteering Mapper encontra lá o mapa.
share-fetch-button = Obter o projeto (ZIP)
share-send-heading = Devolver
share-send = Primeiro guarda e fecha o mapa no OpenOrienteering Mapper. O que vem do navegador é guardado ao lado dos ficheiros do computador e nunca os substitui.
share-send-label = Ficheiros alterados
share-send-button = Enviar
share-sending = A enviar { $name } …
share-send-broken = A ligação ao computador foi interrompida. Nada foi guardado; tenta de novo.
share-code-enter = Introduz o código de seis algarismos que o computador mostra:
share-code-button = Continuar
help-share = Partilha um projeto com um tablet Android na rede local e recebe os ficheiros alterados. Mostra um código QR para a aplicação freemapper-transfer; um navegador no tablet também serve
help-share-address = Escutar neste endereço da rede local (predefinição: o da rede predefinida)
help-share-dir = Pasta do projeto
help-share-no-browser = Só imprimir o endereço da página; não abrir o navegador
