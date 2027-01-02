# Program texts of freemapper, English (ADR 0092). English is the reference: every other language
# has the same message ids and the same variables. Texts from other programs (operating system
# errors, parser messages) arrive in variables and stay as they are.

## The --lang switch

cli-lang-unknown = { $value } nėra kalba, kuria freemapper turi tekstų; yra: { $available }

## init

cli-part-needs-osm = --part parenka OSM ploto dalį ir reikalauja --osm; su --place pirmiausia susiraskite id ir naudokite --osm <id> --part <n>
cli-reading-file = skaitoma { $path }
cli-no-area-for-place = vietai "{ $query }" ploto nerasta. Jei vieta yra plotas iš kelių atskirų dalių, pasirinkite vieną su --osm <id> --part <n> arba naudokite --geojson
cli-using-place = Naudojama { $name } ({ $id })
cli-created-project = Sukurtas projektas { $path }

## Cache

cli-no-cache-dir = šioje sistemoje nėra talpyklos katalogo; nurodykite --cache-dir

## fetch, derive, run, export

cli-fetched-tiles = { $count ->
        [one] Atsisiųsta { $count } plytelė
        [few] Atsisiųstos { $count } plytelės
       *[other] Atsisiųsta { $count } plytelių
    }
cli-wrote = Įrašyta { $path }
cli-kept-map = Palikta { $path } (joje gali būti jūsų darbo)
cli-map-lacks-templates = Žemėlapis dar nenurodo vaizdų šablonų. Pridėkite juos OOM (Templates > Open template…) arba pakeiskite žemėlapį su --force, kuris senąjį palieka kaip .omap.bak.
cli-map-lacks-buildings = Žemėlapyje dar nėra ALKIS pastatų. Norėdami juos pridėti, pakeiskite žemėlapį su --force, kuris senąjį palieka kaip .omap.bak.
cli-map-lacks-canopies = Žemėlapyje trūksta ALKIS stogelių ir automobilių pastogių (522), kurie dabar yra žemėlapio objektai. Norėdami juos pridėti, paleiskite su --force, kuris senąjį žemėlapį palieka kaip .omap.bak.
cli-map-light = Pagrindinis žemėlapis: sujungta { $joined } linijų, { $left } paslėptų arba per mažų palikta kandidatų sluoksniams (niekas nepajudinta)
cli-map-light-kept = Kandidatų sluoksniuose dabar yra ir { $left } objektų ar atkarpų, kuriuos ši versija nuima nuo pagrindinio žemėlapio (pažymėta freemapper:generalized). Palikti žemėlapyje jie vis dar yra, todėl rodomi dukart. Pakeiskite žemėlapį su --force, kad jį sutvarkytumėte (senasis lieka kaip .omap.bak).
cli-map-old-candidates = Žemėlapis vis dar nurodo templates/candidates.omap; šis paleidimas jį užpildė visais kandidatais. Kandidatai dabar taip pat pateikiami aštuoniais sluoksniais, po vieną failą (templates/candidates-*.omap). Žemėlapis juos išvardija, kai jį pakeičiate su --force (senasis lieka kaip .omap.bak), arba pridėkite juos patys OOM (Templates > Open template…).
cli-paper-frame-kept-map = Popieriaus rėmeliai įrašyti kaip šablonas templates/paper-frame.omap. Esamas žemėlapis nekeičiamas, todėl jo nenurodo: atidarykite jį OpenOrienteering Mapper (Templates > Open template…) arba pakeiskite žemėlapį su --force (senasis lieka kaip .omap.bak).

## PDF

cli-pdf-without-credits = PDF be šaltinių nuorodų: ODbL ir dl-de/by-2-0 reikalauja nurodyti šaltinius, kai žemėlapį perduodate toliau; žr. ATTRIBUTION.txt
cli-wrote-pdf = Įrašyta { $path } (žemėlapis be kandidatų)
cli-wrote-pdf-candidates = Įrašyta { $path } (tikrinimo spaudinys: žemėlapis su visais kandidatais, tiksliai pagal padėtį; patikrinkite juos vietovėje)
cli-wrote-training = Įrašyta { $map } ir { $pdf } (treniruočių žemėlapis: sujungta { $joined }, pastumta { $shifted }, praleista arba išpjauta { $left })
cli-training-free-ends = Laisvai paliktų linijų galų: { $ways } ten, kur kelias susitiko su kitu keliu, { $others } ties kitomis linijomis
cli-training-apart-left = treniruočių žemėlapyje vis dar yra { $length } mm (popieriuje), kur objektų tarpai per maži; patikrinkite jį OOM
cli-kept-training = Paliktas treniruočių žemėlapis { $path }, kad paleidimas neperrašytų atspausdinto ar kitiems perduoto; ištrinkite jį arba nurodykite --force, kad jį atnaujintumėte

## OCAD

cli-ocad-kept = Palikta { $path } (joje gali būti jūsų darbo; --force ją pakeičia, o senąją palieka kaip .ocd.bak)
cli-ocad-old-candidates = OCAD žemėlapis vis dar nurodo { $path } kaip fono žemėlapį; šis paleidimas jį užpildė visais kandidatais. Kandidatai dabar taip pat pateikiami aštuoniais sluoksniais, po vieną failą (-candidates-*.ocd). OCAD žemėlapis juos išvardija, kai jį pakeičiate su --force (senasis lieka kaip .ocd.bak), arba pridėkite juos patys OCAD kaip fono žemėlapius.
cli-ocad-wrote = { $count ->
        [one] Įrašyta { $path } ({ $count } objektas)
        [few] Įrašyta { $path } ({ $count } objektai)
       *[other] Įrašyta { $path } ({ $count } objektų)
    }
cli-ocad-left-out = OCAD žemėlapiuose nėra: { $skipped } objektų (OCAD simbolio nėra, ploto nėra arba už OCAD piešimo ploto ±2 m) ir { $dropped } išsigimusių linijų dalių ar skylių.
cli-ocad-load-symbols = OCAD pasirinkite Symbol > Load Colors and Symbols From… ir nurodykite oficialų simbolių rinkinį{ $kind ->
        [forest] {" "}ISOM 2017-2
        [mtbo] {" "}ISMTBOM 2022
        [schoolyard] , IOF mokyklų rinkinį 2019
       *[other] {" "}ISSprOM 2019
    }; jis pakeičia freemapper vietos rezervavimo simbolius pagal numerį.

## select

cli-select-running = Ploto pasirinkimas { $path }: paspauskite „Baigta“ puslapyje arba Ctrl+C, kad sustabdytumėte.
cli-select-no-browser = Naršyklės atidaryti nepavyko ({ $error }); atidarykite aukščiau nurodytą adresą.

## find

cli-find-place = { $id }  { $name } ({ $category }={ $kind }): { $place }
cli-find-place-no-area = { $id }  { $name } ({ $category }={ $kind }; ploto nėra, negali būti žemėlapio plotas): { $place }
cli-find-hint = Projektą sukurkite komanda: freemapper init <dir> --osm { $id }
cli-find-no-area = Nė viena iš šių vietų neturi ploto, kuris galėtų būti žemėlapio plotas. Nubraižykite plotą komanda: freemapper select <dir>
cli-find-nothing = vietos "{ $query }" nerasta; pabandykite kitą pavadinimą arba nubraižykite plotą komanda: freemapper select <dir>

## adapters (ADR 0082). A finding of a manifest arrives in `{ $finding }` with its file, line, key
## and code, in English.

cli-adapter-skipped = įspėjimas: adapteris aplanke { $folder } praleistas: { $finding }
cli-adapter-note = įspėjimas: adapteris aplanke { $folder } įkeliamas, bet: { $finding }
cli-adapter-from-project = įspėjimas: naudojamas projekto aplanko adapteris { $adapter }; jis gali kreiptis į šiuos hostus: { $hosts }
cli-adapter-overlaps = įspėjimas: adapteris { $adapter } taip pat apima { $others } teritoriją; jo objektai patenka į ten esančius žemėlapius
cli-adapter-dir-relative = įspėjimas: FREEMAPPER_ADAPTER_DIR nėra absoliutus kelias ({ $path }); jis ignoruojamas
cli-adapters-no-project = įspėjimas: { $path } nėra aplankas; projekto adapterių neskaityta
cli-adapters-export-unknown = adapterio { $adapter } neaprašo jokia šios programos manifesto byla, todėl nėra ko eksportuoti; `freemapper adapters list` parodo identifikatorius
cli-adapters-export-taken = { $path } egzistuoja ir nėra tuščias; eksportuokite į aplanką, kurio dar nėra
cli-adapters-export-done = Adapterio { $adapter } { $count } failų įrašyta į { $path }. Juose yra tik tai, ką aprašo manifestas; adresų, esančių programos kode, juose nėra.
cli-adapters-export-next = Pakeiskite adresus faile manifest.toml, patikrinkite aplanką komanda `freemapper adapters check` ir perkelkite jį į { $path }: nuo kito paleidimo jis pakeičia integruotą adapterį, su įspėjimu. Ištrynus aplanką, integruotas adapteris grįžta.
cli-adapters-overlaps = dalijasi teritorija su: { $others }
cli-adapters-line = { $adapter }  { $name }  { $source }  redakcija { $revision }  patikrinta { $checked }  hostai: { $hosts }
cli-adapters-source-built-in = įtaisytas
cli-adapters-source-user = iš jūsų aplanko
cli-adapters-source-project = iš projekto
cli-adapters-never-checked = niekada
cli-adapters-user-dir = Jūsų adapteriai skaitomi iš { $path }
cli-adapters-no-user-dir = Šioje sistemoje nėra aplanko jūsų adapteriams; FREEMAPPER_ADAPTER_DIR nurodo vieną

## adapters allow-host (ADR 0110)

cli-allow-host-added = freemapper dabar gali kreiptis ir į { $host } dėl { $name }. Įrašas yra faile { $file }; `freemapper adapters disallow-host { $adapter } { $host }` jį atšaukia. Veikiantis ploto puslapis arba DI asistentas įrašą perskaito, kai paleidžiamas iš naujo
cli-allow-host-already = { $host } jau leidžiamas dėl { $name }
cli-allow-host-declared = { $name } adapteris pats nurodo { $host }; leisti nieko nereikia
cli-allow-host-refused = { $host } leisti negalima: { $reason }
cli-allow-host-unknown-adapter = įtaisyto adapterio { $adapter } nėra; įtaisyti adapteriai: { $adapters }
cli-allow-host-folder-adapter = { $adapter } yra jūsų adapterių aplanko adapteris; vietoj to pridėkite hostą į jo manifesto `[net] hosts`
cli-allow-host-no-config = šioje sistemoje nėra konfigūracijos aplanko leidžiamiems hostams laikyti
cli-allow-host-write = { $file } nepavyko įrašyti: { $detail }
cli-allow-host-unreadable = { $file } neperskaitomas ({ $detail }); pirmiausia pataisykite arba pašalinkite failą; niekas nepakeista
cli-disallow-host-removed = freemapper daugiau nesikreipia į { $host } dėl { $name }
cli-disallow-host-absent = { $host } dėl { $name } nebuvo leidžiamas; atšaukti nėra ko
cli-allowed-hosts-unreadable = įspėjimas: { $file } nepavyko perskaityti ({ $detail }); papildomų hostų neleidžiama
cli-allowed-hosts-ignored = įspėjimas: { $file }: { $adapter } įrašas { $host } ignoruojamas: { $reason }
cli-allowed-hosts-no-adapter = freemapper tokio pavadinimo įtaisyto adapterio neturi
cli-allowed-host-redundant = įspėjimas: { $host } dabar yra vienas iš hostų, kuriuos nurodo { $name } adapteris; jūsų įrašas faile { $file } pašalintas
cli-adapters-allowed = jūsų leidžiami: { $hosts }

## adapters check. A finding arrives in `{ $finding }` as in the lines above. `{ $capability }` is
## a fixed word (`rasters`, `alkis-buildings`, `nas`, `osm`), the same in every language.

cli-check-adapter = adapteris { $adapter } ({ $name }), redakcija { $revision }, hostai: { $hosts }
cli-check-error = klaida: { $finding }
cli-check-warning = įspėjimas: { $finding }
cli-check-passed = { $folder } patikrą išlaiko
cli-check-passed-warnings = { $folder } patikrą išlaiko, su { $count ->
        [one] { $count } įspėjimu
        [few] { $count } įspėjimais
       *[other] { $count } įspėjimų
    }
cli-check-failed = { $folder } patikros neišlaiko
cli-check-no-folder = aplanko { $folder } nėra
cli-check-live-ok = { $capability } gerai: { $detail }
cli-check-live-failed = { $capability } NEPAVYKO: { $detail }
cli-check-live-not-asked = { $capability } neklausta: { $detail }
cli-check-live-box-outside = langelis nepatenka į adapterio { $adapter } ribas; gyva patikra klausia paslaugų apie vietą, kurią adapteris apima
cli-check-live-cannot = gyvos patikros paleisti negalima: { $detail }
cli-check-detail-not-declared = adapteris nieko nedeklaruoja
cli-check-detail-stopped = ankstesnė dalis nepavyko
cli-check-detail-see-warnings = žr. įspėjimus
cli-check-detail-outside-dataset = langelis yra už duomenų rinkinio ribų
cli-check-detail-objects = { $count ->
        [one] { $count } objektas
        [few] { $count } objektai
       *[other] { $count } objektų
    }
cli-check-detail-layers = { $layers } sluoksnių, { $count } objektų
cli-check-detail-trees = { $count ->
        [one] { $count } medis
        [few] { $count } medžiai
       *[other] { $count } medžių
    }
cli-check-detail-extract = { $label }, duomenys iš { $date }
cli-check-raster-orthophoto = ortofoto
cli-check-raster-terrain = reljefo modelis
cli-check-raster-surface = paviršiaus modelis
cli-check-raster-tiles = { $product }: { $count ->
        [one] { $count } plytelė
        [few] { $count } plytelės
       *[other] { $count } plytelių
    }

## Lists in sentences

# A list in a sentence: its last item after the others, which are joined by commas.
cli-list-and = { $first } ir { $last }

## Folder lock

cli-lock-held = kitas freemapper paleidimas naudoja šį aplanką (nuo { $time }, paleista: { $who }). Palaukite, kol jis baigs, arba pirmiausia jį sustabdykite.
cli-lock-who-cli = terminalas
cli-lock-who-mcp = DI agentas (MCP)
cli-lock-who-page = pasirinkimo puslapis
cli-lock-who-unknown = kita programa
cli-lock-failed = nepavyko užrakinti projekto aplanko šiam paleidimui: { $error }
cli-lock-stuck = kelią užstoja kažkas kita nei užrakto failas, ir jo pašalinti nepavyko

## Run routes of the selection page

cli-run-bad-request = Paleidimo parinktys netinkamos: { $error }
cli-gui-not-built = Šiame freemapper build nėra darbalaukio programos. Sukompiliuokite jį komanda `cargo build --release --features gui` arba naršyklės puslapiui naudokite `freemapper select`.
cli-run-no-project = Šiame aplanke dar nėra išsaugoto projekto. Pirmiausia išsaugokite plotą.
cli-run-already-running = Šiam projektui jau vyksta paleidimas ({ $job }). Palaukite, kol jis baigsis, arba pirmiausia jį atšaukite.
cli-run-disk-stops = Atsisiuntimui nepakanka laisvos disko vietos: { $messages }
cli-run-busy-elsewhere = Kitas šios programos projektas dabar vykdo konvejerį. Projektai dalijasi atsisiuntimų talpykla, todėl vienu metu vyksta tik vienas paleidimas. Pabandykite vėliau, kai jis baigsis.
cli-run-nothing-to-cancel = Joks paleidimas nevyksta, todėl atšaukti nėra ko.
cli-run-unknown-job = Šiam projektui paleidimo { $job } nėra.
cli-status-too-fast = Būsenos užklausos siunčiamos per dažnai. Klauskite ne dažniau kaip penkis kartus per sekundę.
cli-open-folder-failed = Aplanko atidaryti nepavyko ({ $error }).
cli-open-folder-no-opener = Šiame kompiuteryje nėra programos aplankams atidaryti ({ $program }). Atidarykite aplanką rankiniu būdu.
cli-open-folder-missing = Projekto aplanko dar nėra. Pirmiausia išsaugokite plotą.
cli-open-folder-refused = Aplanko vardas nesaugus perduoti failų tvarkyklei.
cli-gratic-busy = Vienas žemėlapis jau siunčiamas į „Gratic“.
cli-gratic-no-map = Šis projektas dar neturi žemėlapio.
cli-gratic-too-large = Žemėlapis didesnis nei 13 MB. „Gratic“ jo nepriima.
cli-gratic-unreadable = Žemėlapio nepavyko perskaityti ({ $error }).
cli-gratic-refused = „Gratic“ nepriėmė žemėlapio: { $message }
cli-gratic-no-answer = „Gratic“ neatsako, žemėlapis galbūt nepasiekė tikslo. Patikrinkite interneto ryšį ir bandykite dar kartą.
cli-gratic-not-accepted = Žemėlapis „Gratic“ nebuvo laiku priimtas. Niekas neišsiųsta.
cli-gratic-closing = Žemėlapis siunčiamas į „Gratic“. Uždarykite „freemapper“, kai jis bus gautas.
cli-gratic-only-base = Išsiųstas tik pagrindinis žemėlapis, be kandidatų sluoksnių.
cli-gratic-left-out = Neišsiųsta, nes failas būtų per didelis: { $layers }.
cli-gratic-broken = Neišsiųsta, nes failo nepavyko perskaityti arba įrašyti Gratic programai: { $layers }.
cli-gratic-why-refused = Gratic nepriėmė failo su sluoksniais: { $message }
cli-gratic-why-symbols = Žemėlapyje yra simbolių, kurių freemapper negali įrašyti Gratic programai, pavyzdžiui, jūsų pačių arba du tuo pačiu numeriu.
cli-gratic-why-size = Žemėlapis per didelis failui su sluoksniais.
cli-save-running = Šiam projektui vyksta paleidimas. Išsaugokite dar kartą, kai jis baigsis.
cli-select-port-busy = Prievado { $port } adresu { $address } naudoti negalima ({ $error }); be --port programa parinks laisvą prievadą
cli-save-unknown-kind = Nežinoma žemėlapio rūšis "{ $kind }". Naudokite schoolyard, sprint arba forest.
cli-save-scale-too-large = Mastelis { $scale } per didelis.
cli-save-bad-content = Turinio nustatymai netinkami. Nieko neišsaugota.
cli-save-bad-photo-vegetation = Nepavyksta perskaityti augmenijos iš ortofotografijos nustatymo: { $value }
cli-save-bad-paper-frames = Popieriaus rėmeliai netinkami. Nieko neišsaugota.
cli-save-paper-frames-no-project = Šiame aplanke dar nėra projekto. Pirmiausia išsaugokite žemėlapio plotą, tada popieriaus rėmelius.
cli-map-image-none = Pirmiausia sukurkite žemėlapį.
cli-map-image-gone = Ši peržiūra nebepasiekiama.
cli-map-image-unreadable = Peržiūros paveikslėlio nepavyko nuskaityti.
cli-map-image-running = Šiam projektui vyksta paleidimas. Peržiūrą galima apskaičiuoti, kai jis baigsis.
cli-map-image-stale = Išsaugotas projektas nebeatitinka sugeneruoto žemėlapio, pavyzdžiui, nes pasikeitė plotas, žemėlapio rūšis ar mastelis. Pirmiausia paleiskite paleidimą, kuris pakeičia žemėlapį (puslapyje „Pakeisti esamą žemėlapį“ arba freemapper run --force).
cli-map-image-superseded = Tuo metu paprašyta naujesnės peržiūros, todėl ši neapskaičiuota.
cli-map-image-bad-content = Turinio nustatymai netinkami.
cli-map-image-bad-request = Peržiūros užklausa netinkama. Siųskite JSON objektą, jei yra, su turinio nustatymais.

## The area page (`web/`, ADR 0096). The page gets every `page-*` and `suite-*` message through
## `api/texts`; a `{ $name }` stays in the text and the page fills it in. No selectors: a count has
## two messages, `<id>-one` and `<id>-other`. AGENTS.md, the manual and scripts/browser-smoke.md quote
## these words.

page-title = freemapper – ploto pasirinkimas
page-heading = Pasirinkite žemėlapio plotą
page-update-available = Yra freemapper { $version }. Atnaujinkite su
page-update-notes = Laidos pastabos
page-update-title = Yra atnaujinimas
page-update-offer = Yra freemapper { $version } (jūs turite { $current }).
page-update-restart-note = freemapper įdiegs pasirašytą laidą ir pasileis iš naujo. Neįrašyti pakeitimai bus prarasti.
page-update-now = Atnaujinti dabar
page-update-later = Vėliau
page-update-installing = Atsiunčiama ir tikrinama nauja versija…
page-update-restarted = freemapper atnaujintas ir pasileidžia iš naujo su nauju puslapiu (arba nauju adresu terminale). Šią kortelę galite užverti.
page-folder = Projekto aplankas
page-pick = Ieškoti vietos
page-query-placeholder = pvz. Clara-Zetkin-Schule Strausberg
page-search-button = Ieškoti
page-searching = Ieškoma …
page-no-results = Nieko nerasta.
page-point-only = tik taškas, ne plotas
page-draw = Nubraižykite patys
page-rectangle = Stačiakampis
page-polygon = Daugiakampis
page-finish-polygon = Uždaryti daugiakampį
page-clear = Išvalyti
page-hint-rectangle = Spustelėkite du priešingus žemėlapio kampus.
page-hint-polygon = Spustelėkite kampus paeiliui. Kad uždarytumėte, spustelėkite pirmąjį kampą, spustelėkite dukart arba pasirinkite „Uždaryti daugiakampį“. Esc atšaukia, Backspace pašalina paskutinį kampą.
page-hint-idle = Pasirinkite vietą iš paieškos arba nubraižykite plotą patys.
page-summary = Plotas
page-source-osm = Iš OpenStreetMap: { $name }
page-source-drawn = Nubraižyta ranka
page-size = Dydis su buferiu: { $width } × { $height } m
page-tiles-one = Plytelės ({ $n }): { $names }
page-tiles-other = Plytelės ({ $n }): { $names }
page-download = Atsisiuntimas: apie { $mb } MB
page-download-none = Atsisiuntimas: viskas jau talpykloje
page-download-details = Kas atsisiunčiama
page-cached = talpykloje
page-disk = Disko vieta: { $volumes }
page-disk-volume = laisva { $free }, reikia apie { $needed }
page-cache-volume = talpykla
page-project-volume = projekto aplankas
page-no-room = netelpa diske
page-no-room-skip = Ne viskas telpa diske (freemapper palieka { $reserve } laisvos). Atsisiuntimas praleidžia pažymėtas dalis. Jei jų reikia, pirmiausia atlaisvinkite vietos:
page-no-room-stop = Nepakanka disko vietos (freemapper palieka { $reserve } laisvos). Be pažymėtų dalių žemėlapio nėra, todėl atsisiuntimas sustoja dar nieko neatsisiuntęs. Pirmiausia atlaisvinkite vietos:
page-disk-unknown = freemapper negali nuskaityti laisvos disko vietos ({ $error }). Atsisiunčia be patikros.
page-too-large = Plotas per didelis: ne daugiau kaip { $max } m vienoje pusėje (su buferiu). Pasirinkite mažesnį.
page-outside = Plotas yra už palaikomų federalinių žemių ribų ({ $states }); kitiems regionams freemapper duomenų šaltinių dar neturi.
page-outside-unknown = Plotas yra už regionų, kuriuos freemapper palaiko, ribų; ten jis duomenų šaltinių dar neturi.
page-adapters-failed = Aerofotonuotraukų sąrašo gauti nepavyksta ({ $detail }). Žemėlapyje rodomas tik OpenStreetMap; viskas kita veikia.
page-settings = Žemėlapis
page-kind = Žemėlapio rūšis
page-schoolyard = Mokyklos kiemo žemėlapis (1:1000)
page-sprint = Sprinto žemėlapis (1:4000)
page-forest = Miško žemėlapis (1:15000)
page-sport = Sportas
page-foot = Orientavimasis pėsčiomis
page-mtbo = MTBO
page-scale = Mastelis 1:
page-scale-other = Kitas mastelis…
page-scale-unusual-notice = Neįprastas mastelis. Šios rūšies žemėlapiui įprasti masteliai yra { $usual }; freemapper jį braižo nuo 1:{ $min } iki 1:{ $max }. Šio mastelio failai gali neatitikti IOF normos. Patvirtinkite mastelį.
page-scale-confirm = Žinau; braižyti žemėlapį šiuo masteliu
page-paper-format = Popieriaus rėmelis
page-paper-none = nėra
page-paper-orientation = Padėtis
page-paper-landscape = gulsčias
page-paper-portrait = stačias
page-paper-name-landscape = { $format } gulsčias
page-paper-name-portrait = { $format } stačias
page-paper-keep = Palikti rėmelį
page-paper-delete = Ištrinti
page-paper-help = Rėmelis tik padeda pasirinkti mastelį ir plotą; tempkite jį pele. Kitas paleidimas įrašys paliktus rėmelius į šabloną templates/paper-frame.omap. Naujas žemėlapis jį nurodo; esamas žemėlapis nekeičiamas, ten atidarykite šabloną OpenOrienteering Mapper (Templates > Open template…).
page-paper-saved = Popieriaus rėmeliai išsaugoti. Kitas paleidimas įrašys juos į šabloną templates/paper-frame.omap. Naujas žemėlapis jį nurodo; esamame žemėlapyje atidarykite jį OpenOrienteering Mapper (Templates > Open template…).
page-map-title = Pavadinimas
page-contour-interval = Horizontalių intervalas
page-contour-auto = automatinis
page-steep-slope = Statumo riba
page-steep-slope-auto = automatinė (27°)
page-steep-slope-hint = Nuo šio šlaito kampo reljefas laikomas stačiu ieškant šlaitų ir skardžių. 27° (automatinė) tinka kalvoms, parkams ir miestams. Uolų miestuose, tarpekliuose ir karjeruose beveik kiekvienas šlaitas status, todėl šlaitai ir skardžiai susilieja į vieną dėmę ir nė vienas nerandamas; 55° iki 65° juos atskiria. Per didelė reikšmė palieka tik pačias statžiausias sienas.
page-face-slope = Sienų riba
page-face-slope-auto = automatinė (70°)
page-open-sources = Tik atvirieji šaltiniai
page-open-sources-hint = Nenaudojami šaltiniai, kurių skelbimas ribojamas: Švedijoje pastatai imami iš OpenStreetMap ir nėra ortofotografijos, Flandrijoje nėra taškų debesų.
page-photo = Augmenija iš ortofotografijos
page-photo-off = Išjungta
page-photo-candidates = Kandidatų sluoksnis
page-photo-training = Kandidatų sluoksnis ir treniruočių žemėlapis
page-photo-hint = Tik sprinto žemėlapiams. Modelis iš aerofotografijos įvertina augmenijos plotus ir pirmą kartą atsisiunčia 98 MB. Plotai yra apytiksliai: patikrinkite juos vietovėje.
page-face-slope-hint = Nuo šio šlaito kampo reljefas braižomas kaip juodas uolos sienos plotas. 70° (automatinė) tinka uolų miestams, tokiems kaip Adršpachas (5,2 % ploto). 65° duoda daugiau ir didesnių juodų plotų, įskaitant status šlaitus (8,4 %). 75° palieka tik tikras sienas su aprajotais kraštais (2,5 %). Per didelė reikšmė beveik neleidžia plotų.
page-settings-fixed = Projektas jau yra; žemėlapio rūšis, mastelis ir pavadinimas yra faile freemapper.toml. Horizontalių intervalą dar galima pakeisti.
page-save = Išsaugoti
page-saving = Saugoma …
page-saved = Išsaugota faile freemapper.toml.
page-zone-changed = Išsaugota. Plotas dabar yra kitoje UTM zonoje; kitą kartą paleidus freemapper jo duomenis atsisiunčia iš naujo.
page-provider-changed = Išsaugota. Naujo ploto aukščių ir aerofotonuotraukų duomenis teikia kitas tiekėjas; kitą kartą paleidus freemapper jo duomenis atsisiunčia iš naujo.
page-save-stale = freemapper.toml buvo pakeistas kitame lange arba kitos programos, kai šis puslapis jį perskaitė. Nieko neišsaugota; puslapis dabar žino išsaugotą būseną. Išsaugokite dar kartą, kad ją pakeistumėte čia rodomu plotu.
page-has-map = Esamas žemėlapis (.omap) lieka nepakeistas; freemapper sukuria naujus šablonus ir kandidatus naujam plotui. Parinktis „Pakeisti esamą žemėlapį“ žemiau (arba „freemapper run --force“) sukuria ir žemėlapį iš naujo, o senąjį palieka kaip .omap.bak.
page-done = Baigta
page-source = Pirminis kodas (AGPL-3.0-or-later)
page-closed = Baigta. Galite uždaryti šį langą.
page-next = Toliau: freemapper run "{ $dir }"
page-made-files = Sukurta: { $files }. Aplankas: { $dir }
page-back-to-agent = Pasakykite savo DI asistentui, kad plotas išsaugotas.
page-nothing-saved = Nieko neišsaugota.
page-failed = Klaida: { $error }
page-layer-osm = OpenStreetMap
page-layer-aerial-of = Aerofotonuotrauka { $state } ({ $agency })
page-coverage-layer = Aprėptis
page-coverage-terrain = be reljefo modelio
page-coverage-cadastre = be oficialaus kadastro
page-coverage-osm = tik OpenStreetMap

## The "Create the map" block of the area page (ADR 0090)

page-content-heading = Kas patenka į žemėlapį
page-content-help = Profilis nusprendžia, kas patenka tiesiai į žemėlapį, o kas lieka kandidatu patikrinti. Grupės pasirinkimas viršija profilį. Jis išsaugomas kartu su plotu.
page-content-profile-legend = Profilis
page-content-profile-safe = Saugus
page-content-profile-safe-hint = Kiekvienas objektas lieka ten, kur jį padeda sudarymas: pastatai ir kadastro plotai patenka į žemėlapį; sienos, tvoros, medžiai ir daug kas iš OpenStreetMap (tvenkiniai, keliai be žinomos dangos) lieka kandidatais.
page-content-profile-balanced = Subalansuotas
page-content-profile-balanced-hint = Kadastro, registrų ir gatvių apžvalgos objektai patenka į žemėlapį, kartu su horizontalėmis ir draudžiamais plotais prie geležinkelio bėgių. Sienos, tvoros, gyvatvorės, šlaitai, laiptai, vanduo, medžiai, paminklai, praėjimai, keliai ir geležinkeliai taip pat imami iš OpenStreetMap. Gatvių įranga, kiti draudžiami plotai ir reljefo modelio formos lieka kandidatais.
page-content-profile-full = Pilnas
page-content-profile-full-hint = Viskas patenka į žemėlapį, kaip tikrinimo spaudinyje; lauke lieka tik paslėpti kandidatai.
page-content-groups-legend = Pagal grupę
page-content-groups-help = „Kaip profilyje“ seka profilį. Ką tai reiškia grupei, priklauso nuo to, iš kur kiekvienas objektas kilęs.
page-content-place-profile = Kaip profilyje
page-content-place-map = Žemėlapis
page-content-place-candidates = Kandidatas
page-content-place-off = Išjungta
page-content-group-walls = Sienos
page-content-group-fences = Tvoros
page-content-group-hedges = Gyvatvorės
page-content-group-slopes = Šlaitai ir skardžiai
page-content-group-stairs = Laiptai
page-content-group-trees = Medžiai ir medžių grupės
page-content-group-water-features = Vanduo, fontanai ir šaltiniai
page-content-group-monuments = Bokštai, paminklai ir elektros linijos
page-content-group-furniture = Gatvių įranga ir žibintai
page-content-group-passages = Praėjimai
page-content-group-contours = Horizontalės
page-content-group-landforms = Kalvelės, įdubos, šlaitai ir skardžiai iš reljefo modelio
page-content-group-vegetation = Augmenija iš lazerinių taškų debesų (atsisiunčia apie 40–600 MB vienam km²)
page-content-group-out-of-bounds = Draudžiami plotai
page-content-group-paths = Keliai ir geležinkeliai
page-content-group-streets = Gatvės ir aikštės
page-run-heading = Sukurti žemėlapį
page-preview-heading = Žemėlapio peržiūra
page-preview-stored = Kaip sugeneruota paskutinį kartą.
page-preview-live = Su šiame puslapyje esančiais nustatymais, dar neišsaugota.
page-preview-live-saved = Su išsaugotais nustatymais, dar nesugeneruota paleidimu.
page-preview-computing = Skaičiuojama …
page-preview-none = Žemėlapis dar nesugeneruotas.
page-preview-later = Šis žemėlapis dar neturi peržiūros. Ji atsiras per kitą paleidimą, kuris įrašo žemėlapį.
page-preview-stale = Nuo žemėlapio sugeneravimo pasikeitė plotas, žemėlapio rūšis ar mastelis. Vaizdas vis dar rodo paskutinį kartą sugeneruotą žemėlapį; naujai peržiūrai reikia paleidimo su „Pakeisti esamą žemėlapį“.
page-preview-area-unsaved = Šiame puslapyje esantis plotas dar neišsaugotas. Vaizdas rodo paskutinį kartą sugeneruotą žemėlapį; naujam plotui reikia paleidimo su „Pakeisti esamą žemėlapį“.
page-preview-run = Kaip sugeneruota paskutinį kartą. Puslapis atnaujina vaizdą, kai paleidimas baigiasi.
page-preview-open = Atidaryti pilno dydžio
page-preview-alt = Žemėlapio objektų peržiūra
page-opt-ocad = Įrašyti OCAD pradinį projektą
page-help-ocad = Visiems, kurie tęsia darbą OCAD.
page-opt-pdf = Spausdinamas PDF
page-help-pdf = Tik žemėlapio objektai, be kandidatų.
page-opt-pdf-candidates = Tikrinimo spaudinys su visais kandidatais
page-opt-training = Treniruočių žemėlapis
page-help-training = Žemėlapis ir visi kandidatai, sutvarkyti taip, kad juos būtų galima spausdinti tokius, kokie yra; su OCAD taip pat kaip OCAD failas.
page-views-heading = Treniruočių žemėlapio vaizdai
page-view-no-paths = Be takų (Ultimate žemėlapis)
page-view-brown-only = Tik ruda (horizontalių orientavimasis)
page-view-no-north-lines = Be šiaurės linijų
page-view-custom = Kitas vaizdas
page-help-views = Kiekvienas pažymėtas vaizdas yra dar vienas failas šalia treniruočių žemėlapio, `<name>-training-<view>.omap` ir jo PDF, su OCAD taip pat OCAD failas. Kitas vaizdas yra `no:505,506` (praleisti simbolius) arba `only:101,102` (palikti tik šiuos); `+` sujungia vaizdus. Pavadinimas, mastelis ir šaltiniai lieka visada.
page-help-views-forest = Be takų ir tik ruda skirta tik miško žemėlapiams.
page-opt-scale-bar = Mastelio liniuotė PDF failuose
page-help-scale-bar = Vokietijos žemėlapiai paprastai jos neturi.
page-opt-sources = Šaltinių eilutės PDF failuose
page-sources-auto = automatinės
page-sources-full = pilnos
page-sources-credit-only = tik freemapper
page-warn-credit-only = Tada PDF nurodo tik freemapper. Duomenų licencijos (ODbL, dl-de/by-2-0) reikalauja nurodyti šaltinį, kai perduodate žemėlapį toliau; tada šaltinius nurodote patys. ATTRIBUTION.txt išvardija juos visus.
page-need-pdf = Mastelio liniuotė ir šaltinių eilutės taikomos tik kuriant PDF.
page-opt-offline = Tik talpykla, be tinklo
page-opt-force = Pakeisti esamus žemėlapius
page-help-force = Žemėlapį ir, jei pažymėtas „Treniruočių žemėlapis“, treniruočių žemėlapį. Seni failai lieka kaip .omap.bak.
page-opt-permits = Leidimų pastabos
page-help-permits = Administraciniai vienetai, saugomos teritorijos ir ko klausti, faile permits.md. Užuomina, o ne teisinė konsultacija.
page-run-start = Sukurti žemėlapį
page-run-again = Sukurti dar kartą
page-run-cancel = Atšaukti
page-run-cancelling = Atšaukiama …
page-warnings-heading = Įspėjimai
page-where-files = Failai yra projekto aplanke:
page-open-folder = Atidaryti aplanką
page-log-label = Paleidimo žurnalas
cli-gui-log-wrap = Laužyti ilgas eilutes
cli-gui-close-running = Vyksta vykdymas. Atšaukite jį arba palaukite, kol baigsis, tada uždarykite langą.
cli-gui-terrain-heading = Reljefas
page-force-title = Pakeisti esamus žemėlapius?
page-force-text = Esamas žemėlapis bus pakeistas, o jei pažymėtas „Treniruočių žemėlapis“, ir treniruočių žemėlapis. Jūsų pakeitimai nežus: seni failai lieka projekto aplanke kaip .omap.bak. Tęsti?
page-force-cancel = Atšaukti
page-force-confirm = Pakeisti
page-step-fetch = Atsisiunčiami duomenys
page-step-derive = Skaičiuojami šablonai
page-step-map = Rašomas žemėlapis
page-step-ocad = Rašomas OCAD projektas
page-step-pdf = Rašomas PDF
page-step-pdf-candidates = Rašomas tikrinimo spaudinys
page-step-training = Rašomas treniruočių žemėlapis
page-step-permits = Rašomos leidimų pastabos
page-step-line = Žingsnis { $index } iš { $total }: { $label }
page-starting = Paleidimas pradedamas …
page-file-kind-map = žemėlapis
page-file-kind-template = šablonas
page-file-kind-ocad = OCAD žemėlapis
page-file-kind-ocad-candidates = OCAD kandidatai
page-file-kind-pdf = PDF
page-file-kind-pdf-candidates = tikrinimo spaudinys
page-file-kind-training-map = treniruočių žemėlapis
page-file-kind-training-pdf = treniruočių žemėlapio PDF
page-file-kind-training-ocad = OCAD treniruočių žemėlapis
page-file-kind-training-view-map = treniruočių žemėlapio vaizdas
page-file-kind-training-view-pdf = treniruočių žemėlapio vaizdo PDF
page-file-kind-training-view-ocad = OCAD treniruočių žemėlapio vaizdas
page-file-kind-preview = žemėlapio peržiūra
page-file-kind-permits = leidimų pastabos
page-file-line = { $path } ({ $kind }, { $size })
page-result-done = Baigta. Failai įrašyti.
page-result-failed = Paleidimas nepavyko: { $error }
page-result-failed-kept = Tai, kas įrašyta, lieka projekto aplanke; naujas paleidimas tęsia nuo ten.
page-result-cancelled = Atšaukta. Tai, kas jau atsisiųsta, lieka talpykloje; naujas paleidimas tęsia nuo ten.
page-result-title-done = Žemėlapis sukurtas
page-result-title-failed = Paleidimas nepavyko
page-result-title-cancelled = Paleidimas atšauktas
page-kept-map = Esamas žemėlapis paliktas nepakeistas. „Pakeisti esamą žemėlapį“ sukuria jį iš naujo, o senąjį palieka kaip .omap.bak.
page-kept-training = Esamas treniruočių žemėlapis paliktas nepakeistas. „Pakeisti esamą žemėlapį“ iš naujo sukuria žemėlapį ir treniruočių žemėlapį, o senuosius palieka kaip .bak.
page-no-files = Failų nesukurta.
page-opened-folder = Aplankas atidarytas.
page-open-failed = { $message } Aplankas: { $dir }
page-gratic-open = Atidaryti „Gratic“
page-gratic-title = Atidaryti žemėlapį „Gratic“
page-gratic-text = „Gratic“ (gratic.app) yra žemėlapių rengyklė naršyklėje. Ten reikia paskyros. „freemapper“ siunčia žemėlapį tokį, koks įrašytas projekto aplanke, kartu su kandidatų sluoksniais, kurie ten iš pradžių paslėpti. Projekto šablonai ir ortofoto nuotrauka nesiunčiami; foną sudaro „Esri“ aerofotonuotraukos. Siunčiama tik po „Accept“ paspaudimo „Gratic“. Kiekvieną kartą ten sukuriamas naujas žemėlapis; „Gratic“ atlikti pakeitimai negrįžta.
page-gratic-restricted = Šiame žemėlapyje gali būti duomenų, kurių skelbimas ribojamas. Žemėlapyje su parinktimi „Tik atvirieji šaltiniai“ jų nėra.
page-gratic-continue = Tęsti
page-gratic-waiting = Laukiama „Accept“ paspaudimo „Gratic“ …
page-gratic-sending = Žemėlapis siunčiamas …
page-gratic-done = Žemėlapis gautas „Gratic“.
page-gratic-retry = Bandyti dar kartą
page-gratic-no-browser = „Gratic“ neatsidarė naršyklėje. Galbūt naršyklė blokuoja iškylančiuosius langus. Niekas neišsiųsta.
page-why-no-area = Pirmiausia pasirinkite plotą.
page-why-checking = Skaičiuojama peržiūra …
page-why-too-large = Plotas per didelis.
page-why-outside = Plotas yra už palaikomų federalinių žemių ribų.
page-why-disk = Nepakanka laisvos disko vietos (žr. aukščiau).
page-why-running = Vyksta paleidimas.
page-err-scale-bar-no-pdf = Mastelio liniuotei reikia PDF.
page-err-sources-no-pdf = Šaltinių eilutėms reikia PDF.
page-save-failed = Plotas neišsaugotas; paleidimas nepradėtas.
page-poll-lost = Serveris neatsako. freemapper bando toliau.
page-run-unknown = Serveris šio paleidimo nebežino.

## The shared modules of the suite's pages (core ADR 0030)

suite-banner-dismiss = Uždaryti

## update (spec 3.4 to 3.6)

update-source-build = Šis freemapper sukompiliuotas iš pirminio kodo. Atnaujinkite jį su git pull ir cargo build --release --locked.
update-current = freemapper { $version } yra naujausias.
update-available = Yra freemapper { $new } (jūsų { $old }), išleistas { $released }.
update-details =
    Laidos pastabos: { $notes }
    Atsisiuntimas: { $size } MB
update-decimal-separator = ,
update-ask = Įdiegti dabar? [t/N]
update-not-installed = Nieko neįdiegta.
update-needs-yes = įvestis nėra terminalas, todėl freemapper prieš diegdamas paklausti negali; paleiskite freemapper update --yes, kad įdiegtumėte nesiklausę
update-installing = atsisiunčiamas ir tikrinamas freemapper { $version }
update-done = freemapper atnaujintas iš { $old } į { $new }. Laidos pastabos: { $notes }
update-mcp-restart = Veikiantis MCP serveris išlaiko senąją versiją, kol DI asistentas jį paleis iš naujo.
update-rolled-back = Grįžta prie freemapper { $version }. Versija, kurią palikote, išsaugota kaip { $path }.
update-not-writable = negalima rašyti į programos aplanką { $path }, o freemapper neprašo administratoriaus teisių. Išpakuokite naują laidą ten rankiniu būdu arba perkelkite freemapper į aplanką, į kurį galite rašyti.
update-too-old = freemapper { $new } negalima įdiegti { $old } savaiminiu atnaujinimu; įdiekite { $needed } ar naujesnį rankiniu būdu, žr. { $notes }
update-busy = programos aplanke vyksta kitas atnaujinimas arba grąžinimas (užrakto failas { $path }); palaukite, kol jis baigsis, ir bandykite dar kartą
update-bad-signature = laidos nepavyko patikrinti ({ $error }); nieko neįdiegta
update-check-bad-signature = naujausios freemapper laidos nepavyko patikrinti ({ $error }); nieko neįdiegta
update-no-manifest = naujausia laida negali savaime įsidiegti (neturi atnaujinimo manifesto); atsisiųskite ją iš { $page }
update-no-manifest-version = laidos { $version } nėra arba ji negali savaime įsidiegti (neturi atnaujinimo manifesto); žr. { $page }
update-no-asset = laida neturi programos šiai sistemai ({ $platform }); nieko neįdiegta
update-no-previous = nėra ankstesnės versijos, prie kurios galima grįžti ({ $path } trūksta)
update-failed = atnaujinimas nepavyko: { $error }
update-mode-set = Atnaujinimo režimas nustatytas į { $mode } faile { $path }.
update-mode-env = FREEMAPPER_UPDATE={ $value } pakeičia šį nustatymą, kol yra nustatytas.
update-mode-failed = nepavyko įrašyti { $path }: { $error }
update-notice = Yra freemapper { $new } (jūsų { $old }). Atnaujinkite komanda: freemapper update
update-applies-next-start = Nauja versija įsigalioja nuo kito freemapper paleidimo.
update-install-failed = freemapper { $new } neįdiegtas: { $error }
update-no-config-dir = šioje sistemoje nėra konfigūracijos aplanko; nustatykite FREEMAPPER_CONFIG_DIR
cli-update-ui-source = Šis freemapper sukompiliuotas iš pirminio kodo. Atnaujinkite jį su git pull ir cargo build --release --locked.
cli-update-ui-manual = Ši versija negali pati atsinaujinti į naują. Įdiekite rankomis { $needed } arba naujesnę; kaip tai padaryti, aprašyta laidos pastabose.
cli-update-ui-not-writable = freemapper negali rašyti į programos aplanką { $path }. Išpakuokite ten naują laidą rankomis arba perkelkite freemapper į aplanką, į kurį galite rašyti.
cli-update-ui-run-going = Kuriamas žemėlapis. Atnaujinkite, kai bus baigta.
cli-update-ui-busy = Diegiamas atnaujinimas. Palaukite, kol freemapper pasileis iš naujo.
cli-update-ui-none = Nėra atnaujinimo, kurį ši programa galėtų įdiegti.
cli-update-ui-restart-failed = Atnaujinimas įdiegtas, bet freemapper nepavyko paleisti iš naujo ({ $error }). Paleiskite jį patys.
mcp-adapter-note = Pastaba naudotojui: paleidimo metu freemapper serveris rado tai apie adapterių aplankus. Perduokite tai toliau; naudotojas pataiso aplanką arba jį pašalina, tada paleidžia serverį iš naujo.
    { $lines }
update-mcp-note = Pastaba naudotojui: yra freemapper { $new } (ši versija { $old }). Paklauskite jo prieš kviesdami install_update.
update-mcp-needs-confirm = nieko neįdiegta; pirmiausia paklauskite naudotojo ir kvieskite install_update su confirm: true, kai jis sutiks
update-mcp-note-manual = Pastaba naudotojui: yra freemapper { $new } (ši versija { $old }), bet install_update jo įdiegti negali; įdiekite { $needed } ar naujesnį rankiniu būdu, žr. { $notes }
update-mcp-note-bad-signature = Pastaba naudotojui: naujausios freemapper laidos nepavyko patikrinti ({ $error }); nieko neįdiegta. Pasakykite jam ir neįdiekite jos kitu būdu.
update-mcp-restart-now = Dabar paleiskite freemapper MCP serverį iš naujo; jis vis dar veikia su sena versija.

## Errors. In English each text equals the message of the library's error type, which stays
## English for logs and tests. Parts that other programs word (the operating system, parsers,
## servers) arrive in variables and stay as they are.

cli-error-prefix = klaida
error-cancelled = atšaukta
cli-cancelled-kept = atšaukta; palikta: { $files }
error-io = { $path }: { $message }
error-io-disk-full = diskas pilnas, todėl freemapper negalėjo įrašyti { $path }. Atlaisvinkite vietos ir bandykite dar kartą

## Errors: project

error-project-already-exists = projektas jau yra: { $path }
error-project-map-exists = žemėlapis jau yra (jame gali būti jūsų darbo); naudokite --force, kad jį pakeistumėte: { $path }
error-project-invalid-scale = netinkamas mastelis 1:{ $scale }
error-project-photo-vegetation-kind = augmenija iš ortofoto nuotraukos skirta tik sprinto žemėlapiams
error-project-invalid-contour-interval = netinkamas horizontalių intervalas { $interval } m faile freemapper.toml; jis turi būti tarp 0,25 m ir 100 m
error-project-invalid-steep-slope = netinkamas statumo riba { $slope }° faile freemapper.toml; ji turi būti tarp 15° ir 80°
error-project-invalid-face-slope = netinkama sienų riba { $slope }° faile freemapper.toml; ji turi būti tarp 55° ir 85°
error-project-invalid-green-thresholds = netinkami žalumos slenksčiai { $given }; nurodykite tris arba penkis procentus nuo 1 iki 100, pvz., 20,35,50 arba 20,35,50,35,56, didėjančius tarp pirmųjų trijų ir tarp paskutinių dviejų
error-project-invalid-paper-frame-centre = netinkamas popieriaus rėmelio centras, ilguma { $lon }, platuma { $lat }; tai turi būti vieta Žemėje
error-project-scale-not-allowed = mastelis 1:{ $scale } neleidžiamas { $kind } žemėlapiams; naudokite { $allowed }
error-project-unusual-scale-unconfirmed = mastelis 1:{ $scale } nėra įprastas { $kind } žemėlapiams (įprasti yra { $usual }), o šio mastelio failai gali neatitikti IOF normos; norėdami jį naudoti, patvirtinkite mastelį su --accept-unusual-scale (MCP – accept_unusual_scale)
word-kind-schoolyard = mokyklos kiemo
word-kind-sprint = sprinto
word-kind-forest = miško
word-scale-range = 1:{ $min } iki 1:{ $max }
error-project-toml = netinkamas projekto failas: { $message }
error-project-unknown-adapter = projekto faile nurodytas adapteris "{ $adapter }", kurio šis freemapper neturi; jį gali atnešti naujesnis freemapper (`freemapper update`), arba jis yra jūsų adapterių aplanke (`freemapper adapters list` jį parodo), arba, su komandinės eilutės parinktimi --adapters-from-project, projekto aplanke `adapters` (tik jūsų pasitikimam projektui)
error-project-not-fetched = plytelių dar neatsisiųsta; pirmiausia paleiskite `freemapper fetch`
error-project-ocd = OCAD eksportas: { $message }
error-project-pdf = PDF: { $message }
error-project-template-outdated = { $path }: vaizdas ir world failas neatitinka žemėlapio ploto; dar kartą paleiskite `freemapper derive`
error-project-tiles-outdated = žemėlapio plotui reikia plytelių { $tiles }, kurios neatsisiųstos; paleiskite `freemapper fetch`
error-project-buildings-not-fetched = šiam žemėlapio plotui ALKIS pastatų neišsaugota; pirmiausia paleiskite `freemapper fetch` su tinklo ryšiu
error-project-orthophoto-not-fetched = šiam žemėlapio plotui ortofoto neišsaugota; pirmiausia paleiskite `freemapper fetch` su tinklo ryšiu
error-project-terrain-not-fetched = šiam žemėlapio plotui reljefo modelio neišsaugota; pirmiausia paleiskite `freemapper fetch` su tinklo ryšiu
error-project-terrain-required = miško žemėlapiui reikia reljefo modelio, o šis regionas jo dar neturi; sukurkite ten sprinto arba mokyklos kiemo žemėlapį arba palaukite, kol žemė paskelbs aukščio duomenis
error-project-mtbo-terrain-required = MTBO žemėlapiui reikalingas reljefo modelis. Šiai vietovei jo dar nėra.
error-project-credentials-missing = { $name } duomenims reikia prisijungimo: nustatykite aplinkos kintamuosius { $user_env } (naudotojo vardas) ir { $password_env } (slaptažodis); paskyra turi būti užsisakiusi: { $products }
error-project-tiles-to-download = reljefo modelį { $source } galima atsisiųsti tik prisijungus. Trūkstamos plytelės: { $count }. Prisijunkite kiekvienos plytelės puslapyje, atsisiųskite ją (apie { $size } MB), įdėkite į { $folder } ir vėl paleiskite freemapper: { $tiles }. Sąrašas taip pat yra { $file }
error-project-candidates-outdated = išsaugoti OSM kandidatai neapima žemėlapio ploto; paleiskite `freemapper fetch`
error-project-stored = { $path }: { $message }; dar kartą paleiskite `freemapper fetch`
error-project-area-too-large = žemėlapio plotas su buferiu yra { $width } × { $height } m, daugiau nei { $limit } m vienoje pusėje; sumažinkite žemėlapio plotą arba buffer_m faile freemapper.toml
error-project-orthophoto-too-large = šio žemėlapio ploto ortofotografijai dekoduoti reikėtų apie { $needed } MiB (0,2 m vienam pikseliui), daugiau nei riba { $limit } MiB; padidinkite ją per FREEMAPPER_MAX_IMAGE_MIB=<MiB> (0: be ribos) arba sumažinkite žemėlapio plotą ar buffer_m faile freemapper.toml
error-project-area-crosses-country = žemėlapio plotas yra abipus šalies sienos; žemėlapiai per sieną kol kas nepalaikomi, todėl braižykite plotą vienos šalies viduje
error-project-permits-not-for-region = leidimų pastabų šiam regionui dar nėra: jos klausia Vokietijos paslaugų ir nurodo Vokietijos institucijas
error-project-outside-coverage = žemėlapio plotas yra už palaikomų federalinių žemių ribų ({ $states }); kol kas freemapper duomenų šaltinių turi tik joms

## Errors: disk space

error-space-required = nepakanka disko vietos dalyje: { $part }. Reikia { $needed }, bet { $path } turi tik { $left } laisvos, neįskaitant { $reserve } rezervo. Atlaisvinkite vietos ir vėl paleiskite `freemapper fetch`
error-space-skipped = freemapper praleidžia dalį dėl disko vietos trūkumo: { $part }. Reikia { $needed }, bet { $path } turi tik { $left } laisvos, neįskaitant { $reserve } rezervo. Atlaisvinkite vietos ir vėl paleiskite `freemapper fetch`
word-part-map-data = ALKIS ir OSM žemėlapio duomenys
word-part-terrain = reljefo modelis
word-part-orthophoto = ortofoto
word-part-surface = nDSM šablono paviršiaus modelis
word-part-osm-update = talpykloje esančios OSM ištraukos atnaujinimas
word-part-k-five = Berlyno K5 žemėlapio šablonas
word-part-berlin-layers = Berlyno ALKIS statiniai, medžių kadastras, gatvių apžvalga ir taškų sluoksniai
word-part-state-layers = pilni ALKIS statiniai, kraštovaizdžio modelio objektai ir medžių kadastrai
word-part-point-cloud = augmenijos kandidatų lazerinių taškų debesys
word-part-photo-model = aerofotonuotraukų modelis

## Errors: downloads

error-fetch-http = { $url } atsisiuntimas nepavyko: { $message }
error-fetch-http-temporary = { $url } atsisiuntimas nepavyko: { $message }. Paslauga greičiausiai perkrauta arba vykdoma priežiūra; freemapper bandė iki { $attempts } kartų. Paleiskite vykdymą iš naujo po kelių minučių; jau atsisiųsta išsaugoma. Žinomi paslaugų sutrikimai: https://freemapper.de/
error-fetch-corrupt-archive = { $url } atsisiuntimas nėra pilnas plytelių archyvas: { $message }
error-fetch-checksum = { $url } atsisiuntimas: SHA-256 kontrolinė suma nesutampa; failas nenaudojamas
error-fetch-corrupt-extract = { $url } atsisiuntimas nėra pilna OSM ištrauka: { $message }
error-fetch-tiles-not-covered = { $count ->
        [one] plytelė { $tiles } nepatenka į paskelbtas plyteles; sumažinkite žemėlapio plotą arba buffer_m faile freemapper.toml
       *[other] plytelės { $tiles } nepatenka į paskelbtas plyteles; sumažinkite žemėlapio plotą arba buffer_m faile freemapper.toml
    }
error-fetch-missing-offline = { $count ->
        [one] be tinklo ir ne talpykloje: { $product } plytelė { $tiles }; paleiskite `freemapper fetch` su tinklo ryšiu
       *[other] be tinklo ir ne talpykloje: { $product } plytelės { $tiles }; paleiskite `freemapper fetch` su tinklo ryšiu
    }
word-product-orthophoto = ortofoto (DOP20)
word-product-dtm = reljefo modelis (DGM1)
word-product-image-dsm = paviršiaus modelis (bDOM)
word-product-saxony-dtm = reljefo modelis (GeoSN DGM1)
word-product-saxony-dsm = paviršiaus modelis (GeoSN DOM1)
error-fetch-osm-extract-missing = talpykloje nėra OSM ištraukos; paleiskite `freemapper fetch` su tinklo ryšiu
error-fetch-not-found = { $name } serveryje nerasta
error-fetch-refused = { $url }: serveris atsisakė užklausos (HTTP { $status })
error-fetch-refused-detail = { $url }: serveris atsisakė užklausos (HTTP { $status }): { $detail }
error-fetch-too-large = { $url } atsisiuntimas didesnis nei { $limit } MB; sustabdyta
error-fetch-not-stored = šiam žemėlapio plotui neišsaugota: { $label }: { $path } trūksta, jo neįmanoma perskaityti arba jis neapima ploto; pirmiausia paleiskite `freemapper fetch` su tinklo ryšiu
error-fetch-range-ignored = { $url }: serveris ignoravo baitų intervalą { $range } (HTTP { $status })
error-fetch-not-allowed = { $url }: freemapper nesiunčia užklausų šiuo adresu: { $reason }
error-fetch-host-not-named-allow = { $target }: freemapper nesiunčia užklausų šiuo adresu: { $name } adapteris nenurodo hosto { $host }{ $from }. Jei paslauga persikėlė ten, leiskite hostą komanda `freemapper adapters allow-host { $adapter } { $host }` ir praneškite apie tai adresu https://github.com/HenryJobst/freemapper/issues
error-fetch-host-not-named-manifest = { $target }: freemapper nesiunčia užklausų šiuo adresu: adapteris { $adapter } nenurodo hosto { $host }{ $from }. Jei paslauga persikėlė ten, pridėkite hostą į adapterio manifesto `[net] hosts`
error-fetch-host-redirected-from = {" "}({ $url } nukreipia ten)
error-reason-not-a-host-name = tai ne hosto vardas
error-reason-not-ascii = vardas ne ASCII turi būti užrašytas xn-- forma
error-reason-not-a-dns-name = tai ne DNS vardas
error-reason-no-domain = šio kompiuterio vardas arba be domeno
error-reason-local-name = vietinio tinklo vardas
error-reason-ip-address = IP adresas, o ne DNS vardas
error-reason-unexpected-character = netikėtas simbolis
error-reason-not-https = ne https
error-reason-user-info = naudotojo informacija
error-reason-port = kitas prievadas nei 443
error-reason-host-not-declared = hostas nėra vienas iš deklaruotų hostų
error-reason-local-address = šio kompiuterio arba vietinio tinklo adresas, o ne interneto serverio
error-reason-too-many-redirects = daugiau nei { $count ->
        [one] { $count } nukreipimas
        [few] { $count } nukreipimai
       *[other] { $count } nukreipimų
    }
error-reason-redirect-nowhere = nukreipimas (HTTP { $status }) į niekur
error-fetch-currency-csv = aktualumo CSV eilutė { $line }: { $message }
error-alkis = netinkami ALKIS duomenys: { $message }
error-osm = OSM duomenys: { $message }

## Errors: templates and rasters

error-derive-zip = plytelių archyvas: { $message }
error-derive-image = vaizdas: { $message }
error-derive-no-tiles = nėra plytelių, iš kurių būtų galima skaičiuoti
error-derive-area-too-large = žemėlapio plotas per didelis vienam šablonui: { $width } × { $height } pikselių (daugiausia { $limit } vienoje pusėje); sumažinkite žemėlapio plotą arba buffer_m faile freemapper.toml
error-derive-photo-model = aeronuotraukų modelis: { $message }
error-raster-world-file = netinkamas world failas: { $message }
error-raster-misaligned = rasteriai nesulygiuoti pagal tą patį pikselių tinklelį: { $message }
error-raster-pixel-size = rasteriai turi skirtingus pikselių dydžius: { $message }

## Errors: map area, georeferencing, map file, OCAD file

error-area-geojson = netinkamas GeoJSON: { $message }
error-area-no-polygon = GeoJSON neturi poligono
error-area-multi-polygon = MultiPolygon su { $parts } dalimis; padalykite žemėlapio plotą į po vieną poligoną
error-area-out-of-range = koordinatė už ribų: lat { $lat }, lon { $lon }
error-area-not-an-area = netinkamas žemėlapio plotas: { $message }
error-georef-date = data { $date } yra už World Magnetic Model galiojimo ribų
error-georef-map-range = taškas E { $easting } N { $northing } yra už žemėlapio koordinačių ribų
error-omap-xml = netinkamas OOM XML: { $message }
error-omap-missing-element = elemento <{ $name }> nerasta
error-ocd-duplicate-symbol = simbolio numeris { $symbol } naudojamas du kartus
error-ocd-unknown-symbol = objektas nurodo simbolį { $symbol }, kurio faile nėra
error-ocd-wrong-type = simbolio { $symbol } objektas turi netinkamą savo simboliui tipą

## The help (`--help`). The English texts equal the doc comments in `src/main.rs`; a test compares them.

cli-heading-usage = Naudojimas:
cli-heading-commands = Komandos:
cli-heading-options = Parinktys:
cli-heading-arguments = Argumentai:
cli-help-possible-values = galimos reikšmės
cli-help-default = numatyta
cli-arg-help = Rodyti žinyną
cli-arg-version = Rodyti versiją
cli-help-help = Rodyti komandos žinyną
cli-arg-help-command = Komanda, kurios žinyną rodyti, pavyzdžiui, run
cli-parse-hint = Daugiau informacijos gausite su '--help'.
cli-double-click-start = freemapper naršyklėje atidaro puslapį, kuriame pasirenkate žemėlapio plotą. Projekto aplankas yra { $path }. Uždarykite šį langą, kad baigtumėte programą.
cli-parse-unknown-argument = netikėtas argumentas { $arg }
cli-parse-missing-required = trūksta privalomo argumento: { $args }
cli-parse-invalid-value = netinkama reikšmė { $value } argumentui { $arg }
cli-parse-invalid-value-choices = netinkama reikšmė { $value } argumentui { $arg }; galimos reikšmės: { $values }
cli-parse-invalid-subcommand = nežinoma komanda { $value }
cli-parse-missing-subcommand = reikalinga komanda
cli-parse-too-many-values = netikėta reikšmė { $value } argumentui { $arg }
cli-parse-argument-conflict = { $arg } negalima naudoti kartu su { $other }

help-freemapper = Kuria OOM pradinius projektus iš geoduomenų
help-freemapper-lang = Programos tekstų kalba, `de` arba `en` (numatyta: FREEMAPPER_LANG, tada sistemos kalba, tada anglų)
help-init = Sukurti projekto aplanką žemėlapio plotui
help-init-dir = Kuriamas projekto aplankas
help-init-geojson = GeoJSON failas su žemėlapio ploto poligonu (EPSG:4326)
help-init-osm = Žemėlapio ploto OSM objektas, pvz. way/992423119
help-init-place = Vietos pavadinimas, pvz. "Clara-Zetkin-Schule Strausberg"; freemapper naudoja geriausią atitiktį su plotu
help-init-part = Kurią kelių atskirų dalių OSM ploto dalį naudoti (1 yra didžiausia)
help-init-kind = Žemėlapio rūšis
help-init-scale = Naujo projekto mastelio vardiklis: mokyklos kiemas 1000; sprintas 500–8000 (įprasti 3000, 4000, 5000; numatyta 4000); miškas 5000–25000 (įprasti 7500, 10000, 15000; numatyta 15000); kitiems masteliams reikia --accept-unusual-scale
help-init-accept-unusual-scale = Patvirtina mastelį, kuris nėra įprastas šiai žemėlapio rūšiai (tokio mastelio failai gali neatitikti IOF normos)
help-select-scale = Naujo projekto mastelio vardiklis: mokyklos kiemas 1000; sprintas 500–8000 (įprasti 3000, 4000, 5000; numatyta 4000); miškas 5000–25000 (įprasti 7500, 10000, 15000; numatyta 15000); puslapis prašo patvirtinti bet kurį kitą mastelį
help-init-title = Žemėlapio pavadinimas pakraščio informacijai (numatyta: aplanko vardas)
help-export = Įrašyti pradinį projektą (OOM žemėlapį, šablonus, šaltinių nuorodas) į projekto aplanką
help-export-dir = Projekto aplankas
help-arg-force = Pakeisti esamą žemėlapio failą ir palikti senąjį kaip `<name>.omap.bak`
help-export-ocad = Taip pat įrašyti OCAD pradinį projektą į `ocad/` (OCAD 12 formatas); esamas OOM žemėlapis tada lieka, nebent nurodysite --force
help-export-pdf = Taip pat įrašyti `<name>.pdf`, spausdinamą žemėlapį (tik žemėlapio objektai, be kandidatų); esamas OOM žemėlapis tada lieka, nebent nurodysite --force
help-export-pdf-candidates = Taip pat įrašyti `<name>-candidates.pdf`, tikrinimo spaudinį: žemėlapį su visais kandidatais, tiksliai pagal padėtį; esamas OOM žemėlapis tada lieka, nebent nurodysite --force
help-export-training = Taip pat įrašyti treniruočių žemėlapį `<name>-training.omap` ir jo PDF `<name>-training.pdf`: žemėlapį ir visus kandidatus, sutvarkytus taip, kad juos būtų galima spausdinti tokius, kokie yra; su --ocad taip pat `ocad/<name>-training.ocd`. Esamas OOM žemėlapis tada lieka, nebent nurodysite --force, o --force taip pat pakeičia esamą treniruočių žemėlapį
help-export-view = Su --training: taip pat įrašyti treniruočių žemėlapį be to, ką vaizdas praleidžia, kaip `<name>-training-<view>.omap` ir jo PDF (su --ocad taip pat OCAD failą). Vaizdai: `no-paths` (be kelių, takų, laiptų), `brown-only` (tik rudi simboliai ir rėmelis), `no-north-lines`, arba sąrašas `no:<codes>` / `only:<codes>`; sujunkite su `+`. Kelių failų atveju kartokite parinktį
help-export-pdf-scale-bar = Braižyti mastelio liniuotę PDF failuose (numatyta išjungta, Vokietijos žemėlapiai paprastai jos neturi; mastelio skaičius lieka antraštės bloke)
help-export-pdf-sources = Šaltinių eilutės PDF failuose: `auto` spausdina pilną sąrašą ir sutrumpina jį tik tada, kai jis užimtų daugiau nei 5 eilutes, `full` niekada netrumpina, `credit-only` spausdina tik freemapper autorystės eilutę (ODbL ir dl-de/by-2-0 tada reikalauja nurodyti šaltinius, kai žemėlapį perduodate toliau). ATTRIBUTION.txt visada išvardija kiekvieną šaltinį
help-fetch = Atsisiųsti žemėlapio ploto duomenis (ortofoto, reljefo modelį, nDSM, ALKIS pastatus, OSM)
help-fetch-dir = Projekto aplankas
help-fetch-offline = Naudoti tik talpyklą, be prieigos prie tinklo
help-arg-cache-dir = Atsisiųstų plytelių talpyklos aplankas (numatyta: sistemos talpyklos aplankas + `freemapper`)
help-derive = Apskaičiuoti šablonus (ortofoto, šešėliuotą reljefą, nuolydį, vietinį reljefą, nDSM), horizontales ir reljefo formas iš atsisiųstų duomenų
help-derive-dir = Projekto aplankas
help-run = Atsisiųsti, apskaičiuoti ir eksportuoti vienu žingsniu
help-run-dir = Projekto aplankas
help-run-offline = Naudoti tik talpyklą, be prieigos prie tinklo
help-run-ocad = Taip pat įrašyti OCAD pradinį projektą į `ocad/` (OCAD 12 formatas)
help-run-pdf = Taip pat įrašyti `<name>.pdf`, spausdinamą žemėlapį (tik žemėlapio objektai, be kandidatų)
help-run-pdf-candidates = Taip pat įrašyti `<name>-candidates.pdf`, tikrinimo spaudinį: žemėlapį su visais kandidatais, tiksliai pagal padėtį
help-run-training = Taip pat įrašyti treniruočių žemėlapį `<name>-training.omap` ir jo PDF `<name>-training.pdf`: žemėlapį ir visus kandidatus, sutvarkytus taip, kad juos būtų galima spausdinti tokius, kokie yra; su --ocad taip pat `ocad/<name>-training.ocd`. Esamas treniruočių žemėlapis lieka, nebent nurodysite --force
help-run-view = Su --training: taip pat įrašyti treniruočių žemėlapį be to, ką vaizdas praleidžia, kaip `<name>-training-<view>.omap` ir jo PDF (su --ocad taip pat OCAD failą). Vaizdai: `no-paths` (be kelių, takų, laiptų), `brown-only` (tik rudi simboliai ir rėmelis), `no-north-lines`, arba sąrašas `no:<codes>` / `only:<codes>`; sujunkite su `+`. Esamas vaizdo failas lieka, nebent nurodysite --force
help-run-pdf-scale-bar = Braižyti mastelio liniuotę PDF failuose (numatyta išjungta; mastelio skaičius lieka antraštės bloke)
help-run-pdf-sources = Šaltinių eilutės PDF failuose: `auto` spausdina pilną sąrašą ir sutrumpina jį tik tada, kai jis užimtų daugiau nei 5 eilutes, `full` niekada netrumpina, `credit-only` spausdina tik freemapper autorystės eilutę (ODbL ir dl-de/by-2-0 tada reikalauja nurodyti šaltinius, kai žemėlapį perduodate toliau). ATTRIBUTION.txt visada išvardija kiekvieną šaltinį
help-select = Pasirinkti žemėlapio plotą naršyklėje nubraižant jį arba parenkant vietą. Išsaugojus įrašomas freemapper.toml ir, jei reikia, sukuriamas projekto aplankas
help-select-dir = Projekto aplankas (išsaugant sukuriamas, jei jo nėra)
help-select-kind = Naujo projekto žemėlapio rūšis
help-select-title = Naujo projekto žemėlapio pavadinimas
help-select-no-browser = Tik išspausdinti puslapio adresą; neatidaryti naršyklės
help-select-port = Prievadas 127.0.0.1 (numatyta: laisvas)
help-select-offline = Puslapis prasideda su pažymėta „tik talpykla, be tinklo“
help-select-ocad = Puslapis prasideda su pažymėtu OCAD pradiniu projektu
help-select-pdf = Puslapis prasideda su pažymėtu spausdinamu PDF
help-select-pdf-candidates = Puslapis prasideda su pažymėtu tikrinimo spaudiniu (visi kandidatai)
help-select-training = Puslapis prasideda su pažymėtu treniruočių žemėlapiu
help-select-pdf-scale-bar = Puslapis prasideda su pažymėta mastelio liniuote PDF failuose
help-select-pdf-sources = Puslapis prasideda su šiuo šaltinių eilučių PDF failuose pasirinkimu, kaip `run`
help-gui = Atidaro darbalaukio programą vietoje naršyklės: pasirinkite sritį žemėlapyje ir sukurkite žemėlapį. Reikalingas build su funkcija `gui`
help-gui-dir = Projekto aplankas; aplanke be freemapper.toml sukuriamas naujas projektas
help-find = Išvardyti OpenStreetMap vietas pagal pavadinimą, pirmiausia plotus, su id komandai init --osm
help-find-query = Vietos pavadinimas, pvz. "Clara-Zetkin-Schule Strausberg"
help-find-json = Išspausdinti atitiktis kaip JSON, tie patys laukai kaip MCP įrankio find_place
help-mcp = Teikti įrankius DI agentui per MCP (stdin/stdout)
help-update = Įdiegti naujesnį freemapper iš GitHub laidų, prieš tai paklausus. Sukompiliuotas iš pirminio kodo freemapper vietoj to pasako, kaip jį atnaujinti
help-update-check = Tik patikrinti: išėjimo kodas 10, kai yra naujesnė versija, 0, kai ši yra naujausia
help-update-yes = Įdiegti nesiklausus; reikalinga, kai įvestis nėra terminalas
help-update-version = Įdiegti šią versiją (x.y.z) vietoj naujausios, taip pat ir senesnę
help-update-rollback = Grįžti prie versijos, kurią pakeitė paskutinis atnaujinimas
help-update-mode = Išsaugoti, ką daro kasdienė patikra, radusi naujesnę versiją (numatyta: notify). Veikia kiekvienoje versijoje, nes tik įrašo nustatymą
help-adapters = Rodyti regionų adapterius: federalines žemes ir šalis, kurioms freemapper turi duomenų šaltinių
help-adapters-list = Išvardyti adapterius su tuo, iš kur kiekvienas kilęs (įtaisytas, jūsų aplankas, projektas), jo redakcija, paskutinio patikrinimo diena ir hostais, į kuriuos jis kreipiasi
help-adapters-list-json = Išspausdinti sąrašą kaip JSON
help-adapters-list-project = Taip pat skaityti adapterius šio projekto aplanko aplanke `adapters`, kaip darytų --adapters-from-project
help-adapters-check = Patikrinti adapterio aplanką prieš jį naudojant ar perduodant: ar jis įsikeltų, ką jo autorius turėtų žinoti, ir su --live, ar jo paslaugos atsako. Išėjimo kodas 0: patikrą išlaiko; 1: yra pastabų; 2: patikros paleisti nepavyko
help-adapters-check-dir = Adapterio aplankas; jo vardas yra adapterio id
help-adapters-check-live = Taip pat paklausti adapterio paslaugų apie langelį, kurį nurodo --bbox, ir pasakyti, ką kiekviena pateikia. Užklausos lieka manifeste deklaruotuose hostuose
help-adapters-check-bbox = Gyvos patikros langelis laipsniais, kaip minLon,minLat,maxLon,maxLat. Jis yra adapterio ribų viduje; pakanka 150 m × 150 m
help-adapters-check-json = Išspausdinti rezultatą kaip JSON
help-adapters-probe = Vieną kartą užklausti kiekvieną integruotų adapterių nurodytą paslaugą ir pasakyti, ar ji atsako: ok, slow, moved arba error. Išėjimo kodas yra 0 ir tada, kai paslauga nepavyksta; rezultatas yra atsakymas
help-adapters-probe-json = Išspausdinti rezultatą kaip JSON
help-adapters-probe-status = Perskaityti praėjusios nakties būseną iš šio failo (jo gali nebūti) ir išspausdinti naują būseną kaip JSON: paslauga laikoma neveikiančia po dviejų blogų naktų iš eilės. Pokyčiai eina į standartinę klaidų išvestį
help-adapters-allow-host = Leisti įtaisytam adapteriui dar vieną hostą: federalinei žemei, kurios paslauga persikėlė į serverį, kurio jos adapteris dar nenurodo. Pranešimas apie atmestą adresą pasako, kuris hostas. Hostas tikrinamas kaip manifesto hostas, o freemapper vis tiek jungiasi tik prie interneto serverių
help-adapters-allow-host-adapter = Įtaisyto adapterio id, kaip rodo `adapters list`
help-adapters-allow-host-host = Leidžiamas hostas: DNS vardas, ne adresas, be prievado
help-adapters-disallow-host = Atšaukti hostą, kurį leido allow-host
help-adapters-disallow-host-adapter = Įtaisyto adapterio id
help-adapters-disallow-host-host = Atšaukiamas hostas
help-adapters-export = Įrašo žemės integruotą adapterį kaip adapterio aplanką, kurį galite keisti: jo manifestą ir manifeste nurodytus failus į `<dir>/<id>`. Aplanko dar negali būti arba jis turi būti tuščias. Pakeiskite adresus jo `manifest.toml`, patikrinkite komanda `adapters check` ir įdėkite į savo adapterių aplanką: tada jis pakeičia integruotą adapterį, su įspėjimu. Pašalinus aplanką, integruotas adapteris grįžta
help-adapters-export-adapter = Integruoto adapterio identifikatorius, kaip jį rodo `adapters list`
help-adapters-export-dir = Aplankas, kuriame sukuriamas aplankas `<id>`
help-sources = Skaityti ir taisyti duomenų šaltinių adresus be naujos laidos. Pataisa patenka į jūsų paties adapterių aplanką ir pakeičia įtaisytąjį adresą
help-sources-list = Išvardyti manifestų adresus su jų keliais ir kiekvieno manifesto kilme. Su adapterio id – tik to adapterio
help-sources-get = Atspausdinti vieną adresą ir nieko daugiau. Išėjimo kodas 1, kai adapteris arba kelias nežinomas
help-sources-set = Pataisyti vieną adresą savo adapterių aplanke, kai visas manifestas išlaikė patikrą. Adresas serveryje, kurio manifestas nedeklaruoja, atmetamas, nebent nurodysite --add-host
help-sources-diff = Parodyti, ką jūsų adapterio aplankas keičia palyginti su įtaisytuoju manifestu
help-sources-check = Patikrinti jūsų adapterio su tuo id aplanką kaip `adapters check`. Išėjimo kodas 0: išlaikė; 1: yra pastebėjimų; 2: patikra negalėjo vykti
help-sources-schema = Atspausdinti manifesto raktus, kuriuose yra adresas, su --json kaip JSON schemą
help-arg-adapter = Adapterio id, kaip jį rodo `adapters list`
help-arg-path = Adreso kelias, kaip jį rodo `sources list`
help-sources-set-url = Naujas adresas: https, be užklausos
help-sources-set-add-host = Taip pat įtraukti naujo adreso serverį į serverius, kuriuos deklaruoja manifestas
cli-sources-no-user-dir = šioje sistemoje nėra aplanko jūsų adapteriams; nustatykite FREEMAPPER_ADAPTER_DIR į absoliutų kelią
cli-sources-bad-id = { $adapter } nėra adapterio id
cli-sources-unknown-adapter = freemapper nepažįsta adapterio { $adapter }; `freemapper adapters list` rodo id
cli-sources-no-manifest = joks šios programos manifestas neaprašo adapterio { $adapter }; jo adresai yra kode
cli-sources-unknown-path-of = adapteris { $adapter } neturi adreso ties { $path }; `freemapper sources list { $adapter }` rodo kelius
cli-sources-bad-value = naujas adresas turi būti https adresas įvardytame serveryje, be kabutės, atvirkštinio brūkšnio, valdymo simbolio, naudotojo ir prievado
cli-sources-host-not-declared = naujas adresas veda į serverį { $host }, kurio manifestas nedeklaruoja; --add-host jį deklaruoja
cli-sources-invalid = manifestas su šiuo pakeitimu patikros neišlaikytų, todėl niekas nebuvo įrašyta: { $findings }
cli-sources-set-created = Adapterio { $adapter } aplankas { $folder } sukurtas iš jo įtaisytojo manifesto; nuo kito paleidimo jis pakeičia įtaisytąjį adapterį.
cli-sources-set-host-added = Serveris { $host } dabar deklaruotas [net] hosts; freemapper dabar šio adapterio klausia to serverio.
cli-sources-set-next = Patikrinkite jį komanda `freemapper adapters check { $folder }`. Šaltinio nuoroda ir licencija lieka tokios, kokios buvo: laikykite jas teisingas, jei paslauga pakeitė savininką. Iš naujo paleiskite MCP serverį arba srities puslapį.
cli-sources-diff-no-folder = neturite adapterio { $adapter } aplanko ({ $folder }); nėra ką lyginti
cli-sources-diff-none = jūsų aplanke yra tie patys adresai kaip įtaisytajame manifeste
cli-sources-update-stored = Pataisų sąrašas ({ $issued }) išsaugotas; { $applied } jo pataisų galioja šiai programai.
cli-sources-update-current = Pataisų sąrašas ({ $issued }) jau išsaugotas.
cli-sources-update-older = Sąrašas „GitHub“ yra iš { $offered }, senesnis už išsaugotąjį ({ $stored }); lieka išsaugotasis.
cli-sources-update-source-build = Šis freemapper sukurtas iš šaltinio kodo ir neprašo „GitHub“ adresų pataisų; išleista programa prašo.
cli-sources-update-failed = nepavyko gauti pataisų sąrašo: { $reason }
cli-sources-update-mode-set = Kasdienis pataisų sąrašo patikrinimas: { $mode } (nustatymas faile { $path }).
cli-sources-update-removed = Išsaugotas pataisų sąrašas ištrintas. Nuo kito paleidimo galioja programos adresai.
cli-sources-update-none = Pataisų sąrašas neišsaugotas; `freemapper sources update` jį gauna.
cli-sources-corrections-head = Pataisų sąrašas ({ $issued }), parašas patikrintas, įrašų: { $count }
cli-corrections-invalid = išsaugotas pataisų sąrašas nenaudojamas: { $reason }
cli-corrections-refused = adapterio { $adapter } pataisa ties { $path } nenaudojama: { $reason }
cli-corrections-daily-stored = Išsaugotas naujesnis adresų pataisų sąrašas ({ $issued }); { $applied } jo pataisų galioja šiai programai.
help-sources-list-json = Išspausdinti sąrašą kaip JSON
help-sources-check-live = Taip pat paklausti adapterio paslaugų apie langelį, kurį nurodo --bbox, ir pasakyti, ką kiekviena pateikia. Užklausos lieka manifeste deklaruotuose hostuose
help-sources-check-bbox = Gyvos patikros langelis laipsniais, kaip minLon,minLat,maxLon,maxLat. Jis yra adapterio ribų viduje; pakanka 150 m × 150 m
help-sources-check-json = Išspausdinti rezultatą kaip JSON
help-sources-schema-json = Išspausdinti rezultatą kaip JSON
help-sources-update = Gauna iš „GitHub“ pasirašytą adresų pataisų sąrašą ir jį išsaugo, kad perkelta paslauga vėl veiktų be naujos versijos. Tik pagal prašymą: kitaip jo iš „GitHub“ niekas neprašo, nebent įjungsite kasdienį patikrinimą parinktimi --mode on
help-sources-update-mode = Įjungia arba išjungia kasdienį sąrašo patikrinimą (numatyta: išjungta) ir nieko daugiau nedaro
help-sources-update-remove = Ištrina išsaugotą sąrašą; nuo kito paleidimo galioja programos adresai
help-sources-corrections = Parodo išsaugotą pataisų sąrašą ir ką kiekviena pataisa daro šiai programai
help-sources-corrections-json = Išspausdinti rezultatą kaip JSON
help-arg-adapters-from-project = Taip pat įkelti adapterius projekto aplanko aplanke `adapters`. freemapper įvardija kiekvieną iš jų su hostais, į kuriuos jis kreipiasi. Naudokite pasitikimam projektui: adapteris priverčia freemapper kreiptis į jo nurodytus serverius

## The summary of a run, for the MCP server and the area page

cli-internal-error = vidinė klaida: { $message }
cli-pdf-sources-invalid = pdf_sources turi būti auto, full arba credit-only, o ne { $value }
cli-view-unknown = vaizdas yra no-paths, brown-only, no-north-lines, no:<codes> arba only:<codes>, o ne { $value }
cli-view-empty = sąraše { $value } nėra nė vieno simbolio kodo
cli-view-bad-code = { $value } nėra simbolio kodas, kaip 505 ar 501.6
cli-summary-training-view = Įrašyta { $map } ir { $pdf } (treniruočių žemėlapio vaizdas)
cli-summary-kept-training-view = Palikti treniruočių žemėlapio vaizdo { $view } failai; nurodykite --force, kad juos atnaujintumėte
cli-summary-training-view-failed = Treniruočių žemėlapio vaizdas nepavyko: { $error }
cli-estimate-disk-unreadable = nepavyksta nuskaityti laisvos disko vietos { $path } ({ $message })
cli-summary-wrote-map = Įrašytas žemėlapis { $path }
cli-summary-kept-map = Paliktas esamas žemėlapis { $path } (jame gali būti kartografo darbo)
cli-summary-map-lacks-templates = Žemėlapis dar nenurodo vaizdų šablonų. Paleiskite konvejerį su force, kad jį pakeistumėte ir senąjį palikti kaip .omap.bak.
cli-summary-map-lacks-buildings = Žemėlapyje dar nėra ALKIS pastatų. Paleiskite konvejerį su force, kad juos pridėtumėte; jis pakeičia žemėlapį ir senąjį palieka kaip .omap.bak.
cli-summary-map-lacks-canopies = Žemėlapyje trūksta ALKIS stogelių ir automobilių pastogių (522), kurie dabar yra žemėlapio objektai. Paleiskite konvejerį su force, kad juos pridėtumėte; jis pakeičia žemėlapį ir senąjį palieka kaip .omap.bak.
cli-summary-map-light = Pagrindinis žemėlapis: sujungta { $joined } linijų, { $left } paslėptų arba per mažų palikta kandidatų sluoksniams (niekas nepajudinta)
cli-summary-map-light-kept = Kandidatų sluoksniuose dabar yra ir { $left } objektų ar atkarpų, kuriuos ši versija nuima nuo pagrindinio žemėlapio (pažymėta freemapper:generalized). Palikti žemėlapyje jie vis dar yra, todėl rodomi dukart. Paleiskite konvejerį su force, kad žemėlapį sutvarkytumėte; jis senąjį palieka kaip .omap.bak.
cli-summary-map-old-candidates = Žemėlapis vis dar nurodo templates/candidates.omap; šis paleidimas jį užpildė visais kandidatais. Kandidatai dabar taip pat pateikiami aštuoniais sluoksniais, po vieną failą (templates/candidates-*.omap). Žemėlapis juos išvardija po paleidimo su force (senasis žemėlapis lieka kaip .omap.bak), arba kartografas prideda juos OOM (Templates > Open template…).
cli-summary-paper-frame-kept-map = Popieriaus rėmeliai įrašyti kaip šablonas templates/paper-frame.omap. Esamas žemėlapis nekeičiamas, todėl jo nenurodo: kartografas jį atidaro OpenOrienteering Mapper (Templates > Open template…), arba žemėlapis jį nurodo po paleidimo su force (senasis žemėlapis lieka kaip .omap.bak).
cli-summary-wrote-ocad = Įrašytas OCAD žemėlapis { $path } ({ $count } objektų)
cli-summary-kept-ocad = Paliktas esamas OCAD žemėlapis { $path } (jame gali būti kartografo darbo; force jį pakeičia)
cli-summary-ocad-old-candidates = OCAD žemėlapis vis dar nurodo { $path } kaip fono žemėlapį; šis paleidimas jį užpildė visais kandidatais. Kandidatai dabar taip pat pateikiami aštuoniais sluoksniais, po vieną failą (-candidates-*.ocd). OCAD žemėlapis juos išvardija po paleidimo su force (senasis žemėlapis lieka kaip .ocd.bak), arba kartografas prideda juos OCAD kaip fono žemėlapius.
cli-summary-ocad-left-out = OCAD žemėlapiuose nėra: { $skipped } objektų ir { $dropped } išsigimusių dalių
cli-summary-ocad-symbols = OCAD pasirinkite Symbol > Load Colors and Symbols From… ir nurodykite oficialų simbolių rinkinį{ $kind ->
        [forest] {" "}ISOM 2017-2
        [mtbo] {" "}ISMTBOM 2022
        [schoolyard] , IOF mokyklų rinkinį 2019
       *[other] {" "}ISSprOM 2019
    }; jis pakeičia vietos rezervavimo simbolius pagal numerį.
cli-summary-ocad-failed = OCAD eksportas nepavyko: { $error }
cli-summary-pdf-without-credits = PDF be šaltinių nuorodų: ODbL ir dl-de/by-2-0 reikalauja nurodyti šaltinius, kai žemėlapį perduodate toliau; žr. ATTRIBUTION.txt
cli-summary-wrote-pdf = Įrašytas žemėlapis { $path } (be kandidatų)
cli-summary-pdf-failed = PDF eksportas nepavyko: { $error }
cli-summary-wrote-pdf-candidates = Įrašytas tikrinimo spaudinys { $path } (žemėlapis su visais kandidatais, tiksliai pagal padėtį)
cli-summary-pdf-candidates-failed = Tikrinimo spaudinio eksportas nepavyko: { $error }
cli-summary-training-failed = Treniruočių žemėlapio eksportas nepavyko: { $error }
cli-summary-kept-training = Paliktas esamas treniruočių žemėlapis { $path }, kad paleidimas neperrašytų atspausdinto ar kitiems perduoto; ištrinkite jį arba nurodykite force, kad jį atnaujintumėte

## The MCP server. The descriptions of the tools and parameters equal the texts in `src/mcp.rs`; a test compares them.

mcp-error-no-home = šioje sistemoje nėra namų aplanko; naudokite absoliutų kelią
mcp-error-relative-path = { $path } yra santykinis kelias; naudokite absoliutų kelią arba pradedantį ~
mcp-error-home-folder = { $path } yra pats namų aplankas; naudokite jo viduje esantį aplanką, pvz. ~/maps/school
mcp-error-no-project = aplanke { $path } freemapper projekto nėra; pirmiausia naudokite create_project
mcp-error-unknown-kind = nežinoma rūšis { $kind }; naudokite "schoolyard", "sprint" arba "forest"
mcp-error-reading = skaitoma { $path }: { $error }
mcp-error-one-area-source = nurodykite lygiai vieną: osm_id (iš find_place) arba geojson
mcp-error-page-open = šio projekto ploto pasirinkimo puslapis vis dar atidarytas; paprašykite naudotojo išsaugoti plotą ir puslapyje paspausti „Baigta“, tada paleiskite konvejerį
mcp-error-no-job = užduoties { $job } nėra; start_pipeline ir permits_for_area grąžina šios sesijos užduočių id
mcp-error-job-running = { $job } vis dar vykdoma projektui { $path }; vienu metu vyksta vienas konvejeris, nes projektai dalijasi atsisiuntimų talpykla. Šį paleiskite, kai project_status praneš finished arba failed
mcp-error-page-start = puslapio paleisti nepavyksta: { $error }
mcp-created-project = Sukurtas projektas { $path } ({ $area }, { $kind ->
        [schoolyard] mokyklos kiemas
        [forest] miškas
       *[sprint] sprintas
    }, 1:{ $scale }). Toliau: estimate_download, tada start_pipeline.
mcp-created-project-given-area = Sukurtas projektas { $path } nurodytam plotui ({ $kind ->
        [schoolyard] mokyklos kiemas
        [forest] miškas
       *[sprint] sprintas
    }, 1:{ $scale }). Toliau: estimate_download, tada start_pipeline.
mcp-page-already-open = Šio aplanko puslapis jau atidarytas; jis išlaiko nustatymus, su kuriais buvo atidarytas.
mcp-page-next = Paprašykite naudotojo puslapyje pasirinkti plotą, paspausti „Išsaugoti“ ir tada „Baigta“.
mcp-preview-of = { $layer } peržiūra
mcp-permits-next = Leidimų pastabos kuriamos. Klauskite project_status su šiuo job_id; kai bus finished, permits_md turės permits.md tekstą. Perduokite jį kaip užuominą, o ne teisinę konsultaciją.
mcp-tool-check-update = Ar yra naujesnė freemapper laida: jos versija, išleidimo data, laidos pastabos ir atsisiuntimo dydis, arba kad ši yra naujausia. Nieko neįdiegia.
mcp-tool-create-project = Sukurti projekto aplanką žemėlapio plotui. Nurodykite osm_id (iš find_place) arba GeoJSON failą. kind yra schoolyard (1:1000, numatyta), sprint (1:4000) arba forest (1:15000).
mcp-param-create-project-dir = Naujas projekto aplankas (absoliutus kelias arba pradedantis ~).
mcp-param-create-project-geojson = Vietoj osm_id: GeoJSON failas su žemėlapio ploto poligonu (EPSG:4326).
mcp-param-create-project-kind = "schoolyard" (numatyta, 1:1000), "sprint" (1:4000) arba "forest" (1:15000).
mcp-param-create-project-osm-id = Žemėlapio ploto OSM objektas iš find_place, pvz. "way/992423119".
mcp-param-create-project-part = Su osm_id: kurią kelių atskirų dalių ploto dalį naudoti (1 yra didžiausia).
mcp-param-create-project-scale = Mastelio vardiklis: mokyklos kiemas 1000; sprintas 500–8000 (įprasti 3000, 4000, 5000; numatyta 4000); miškas 5000–25000 (įprasti 7500, 10000, 15000; numatyta 15000). Bet kuris kitas intervalo mastelis atmetamas, nebent accept_unusual_scale yra true.
mcp-param-create-project-accept-unusual-scale = Patvirtina mastelį, kuris nėra įprastas šiai žemėlapio rūšiai (tokio mastelio failai gali neatitikti IOF normos). Be patvirtinimo toks mastelis atmetamas su klaida. Numatyta false.
mcp-param-create-project-title = Žemėlapio pavadinimas pakraščio informacijai (numatyta: aplanko vardas).
mcp-tool-estimate-download = Ką start_pipeline atsisiųs projektui: plyteles, kiekvieną atsisiuntimą su dydžiu MB, ar jis talpykloje ir ar telpa diske, dar atsisiųstinus MB, o po disk talpyklos ir projekto tomų laisvą vietą su pranešimais apie tai, kas netelpa (pasakykite naudotojui).
mcp-param-estimate-download-dir = Projekto aplankas (absoliutus kelias arba pradedantis ~).
mcp-tool-find-place = Ieškoti mokyklos, parko ar kitos vietos pagal pavadinimą (OpenStreetMap Nominatim). Grąžina iki 5 atitikčių, pirmiausia plotus; žemėlapio plotu gali būti tik atitiktys su has_area. Tuščias sąrašas reiškia, kad nieko nerasta.
mcp-param-find-place-query = Mokyklos ar vietos pavadinimas, pvz. "Clara-Zetkin-Schule Strausberg".
mcp-tool-install-update = Įdiegti naujausią freemapper laidą ant šios programos. Kvieskite tik naudotojui sutikus, su confirm true. Nauja versija įsigalioja, kai asistentas paleidžia freemapper serverį iš naujo.
mcp-param-install-update-confirm = true, kai naudotojas sutiko įdiegti naujesnę versiją; be to nieko neįdiegiama.
mcp-tool-list-layers = Projekto sluoksniai: žemėlapis, aštuoni kandidatų sluoksniai, popieriaus rėmeliai (paper-frame, tik jei ploto puslapyje buvo palikti rėmeliai) ir rasterių šablonai, kiekvienas su savo failu, ar jis jau sukurtas ir kuris žingsnis jį sukuria.
mcp-param-list-layers-dir = Projekto aplankas (absoliutus kelias arba pradedantis ~).
mcp-tool-open-area-selector = Atidaryti naršyklėje puslapį, kuriame naudotojas nubraižo žemėlapio plotą (stačiakampį ar daugiakampį) arba parenka vietą, mato plyteles ir atsisiuntimo dydį ir jį išsaugo; išsaugojus sukuriamas projekto aplankas arba pakeičiamas jo plotas. Grąžina URL, kurį reikia duoti naudotojui. Puslapis veikia, kol naudotojas paspaudžia „Baigta“; kvietus dar kartą tam pačiam aplankui, grąžinamas tas pats URL.
mcp-param-open-area-selector-dir = Projekto aplankas (absoliutus kelias arba pradedantis ~); sukuriamas, kai naudotojas išsaugo.
mcp-param-open-area-selector-kind = Naujo projekto žemėlapio rūšis: "schoolyard" (numatyta, 1:1000), "sprint" (1:4000) arba "forest" (1:15000).
mcp-param-open-area-selector-ocad = Paleidimo skydelis prasideda su pažymėtu OCAD pradiniu projektu. Numatyta false.
mcp-param-open-area-selector-offline = Paleidimo skydelis prasideda su pažymėta „tik talpykla, be tinklo“. Numatyta false.
mcp-param-open-area-selector-open-browser = Taip pat atidaryti puslapį šio kompiuterio numatytojoje naršyklėje. Numatyta true.
mcp-param-open-area-selector-pdf = Paleidimo skydelis prasideda su pažymėtu spausdinamu PDF. Numatyta false.
mcp-param-open-area-selector-pdf-candidates = Paleidimo skydelis prasideda su pažymėtu tikrinimo spaudiniu (visi kandidatai). Numatyta false.
mcp-param-open-area-selector-pdf-scale-bar = Paleidimo skydelis prasideda su pažymėta mastelio liniuote PDF failuose. Numatyta false.
mcp-param-open-area-selector-pdf-sources = Šaltinių eilutės PDF failuose, su kuriomis prasideda skydelis: "auto" (numatyta), "full" arba "credit-only", kaip start_pipeline.
mcp-param-open-area-selector-permits = Paleidimo skydelis prasideda su pažymėtomis leidimų pastabomis. Numatyta false.
mcp-param-open-area-selector-scale = Naujo projekto mastelio vardiklis: mokyklos kiemas 1000; sprintas 500–8000 (įprasti 3000, 4000, 5000; numatyta 4000); miškas 5000–25000 (įprasti 7500, 10000, 15000; numatyta 15000); puslapis prašo naudotojo patvirtinti bet kurį kitą mastelį.
mcp-param-open-area-selector-title = Naujo projekto žemėlapio pavadinimas.
mcp-param-open-area-selector-training = Paleidimo skydelis prasideda su pažymėtu treniruočių žemėlapiu. Numatyta false.
mcp-tool-preview-layer = Sluoksnio PNG peržiūra (daugiausia 800 px): map (žemėlapio objektų vaizdas, kurį įrašė paskutinis paleidimas, be kandidatų) arba rasterio šablonas: orthophoto, hillshade, slope, relief, ndsm, arba k5 Berlyne.
mcp-param-preview-layer-dir = Projekto aplankas (absoliutus kelias arba pradedantis ~).
mcp-param-preview-layer-layer = "map", "orthophoto", "hillshade", "slope", "relief", "ndsm" arba "k5" (tik Berlynas).
mcp-tool-project-status = start_pipeline arba permits_for_area užduoties būsena: running, finished, failed arba cancelled, paskutinės eigos eilutės, įspėjimai, įrašyti failai ir rezultatas arba klaida. Baigta permits_for_area užduotis taip pat pateikia permits.md tekstą kaip permits_md.
mcp-param-project-status-job-id = Užduoties id iš start_pipeline arba permits_for_area, pvz. "job-1".
mcp-tool-permits-for-area = Sudaryti projekto leidimų pastabas: žemėlapio ploto administracinius vienetus, jame esančias saugomas teritorijas ir kas ten valdo žemę, su institucijomis, kurių reikia klausti; užuomina, o ne teisinė konsultacija. Įrašo permits.md ir permits.json į aplanką. Veikia fone ir grąžina job_id; klauskite project_status, kurio atsakyme baigus užduotį permits.md tekstas pateikiamas kaip permits_md. Vienu metu vyksta viena užduotis.
mcp-param-permits-for-area-dir = Projekto aplankas (absoliutus kelias arba pradedantis ~).
mcp-param-permits-for-area-offline = Skaityti tik duomenis, kuriuos ankstesnis paleidimas išsaugojo projekte, be prieigos prie tinklo. Numatyta false.
mcp-tool-start-pipeline = Atsisiųsti duomenis, apskaičiuoti šablonus ir įrašyti pradinį projektą (fetch, derive, export). Veikia fone ir grąžina job_id; klauskite project_status. Vienu metu vyksta vienas konvejeris. Esamą žemėlapį palieka, nebent force yra true.
mcp-param-start-pipeline-dir = Projekto aplankas (absoliutus kelias arba pradedantis ~).
mcp-param-start-pipeline-force = Pakeisti esamą žemėlapio failą ir palikti senąjį kaip .omap.bak. Numatyta false.
mcp-param-start-pipeline-ocad = Taip pat įrašyti OCAD pradinį projektą į aplanką ocad/ (OCAD 12 formatas, tiems, kurie redaguoja OCAD). Numatyta false.
mcp-param-start-pipeline-offline = Naudoti tik atsisiuntimų talpyklą, be prieigos prie tinklo. Numatyta false.
mcp-param-start-pipeline-pdf = Taip pat įrašyti <name>.pdf, žemėlapį, paruoštą spausdinti (tik žemėlapio objektai, be kandidatų). Numatyta false.
mcp-param-start-pipeline-pdf-candidates = Taip pat įrašyti <name>-candidates.pdf, tikrinimo spaudinį: žemėlapį su visais kandidatais, tiksliai pagal padėtį (patikrinkite juos vietovėje). Numatyta false.
mcp-param-start-pipeline-pdf-scale-bar = Braižyti mastelio liniuotę PDF failuose. Numatyta false (Vokietijos žemėlapiai paprastai jos neturi; mastelio skaičius lieka antraštės bloke).
mcp-param-start-pipeline-pdf-sources = Šaltinių eilutės PDF failuose: "auto" (numatyta; pilnas sąrašas, sutrumpinamas tik tada, kai užimtų daugiau nei 5 eilutes), "full" (niekada netrumpinama) arba "credit-only" (tik freemapper autorystės eilutė; ODbL ir dl-de/by-2-0 tada reikalauja nurodyti šaltinius, kai žemėlapis perduodamas toliau). ATTRIBUTION.txt visada išvardija kiekvieną šaltinį.
mcp-param-start-pipeline-permits = Taip pat įrašyti leidimų pastabas (permits.md ir permits.json) po žemėlapio: administracinius vienetus, saugomas teritorijas ir kas valdo žemę. Nesėkmė čia yra įspėjimas, o ne nepavykusi užduotis. Numatyta false.
mcp-param-start-pipeline-training = Taip pat įrašyti treniruočių žemėlapį <name>-training.omap ir jo PDF <name>-training.pdf: žemėlapį ir visus kandidatus, sutvarkytus taip, kad juos būtų galima spausdinti tokius, kokie yra; su ocad taip pat ocad/<name>-training.ocd. Esamas treniruočių žemėlapis paliekamas, nebent force yra true. Numatyta false.
mcp-param-start-pipeline-training-views = Su training: taip pat įrašyti treniruočių žemėlapį be to, ką vaizdas praleidžia, po vieną failų rinkinį kiekvienam įrašui: "no-paths", "brown-only", "no-north-lines" arba sąrašas, pvz. "no:505,506" ar "only:101,102", sujungtas su +. Failai yra <name>-training-<view>.omap ir jo PDF.
mcp-instructions = freemapper kuria OpenOrienteering Mapper pradinius projektus orientavimosi sporto žemėlapiams (mokyklos kiemas 1:1000, sprintas 1:4000, miškas 1:15000) iš oficialių geoduomenų: { $states }, ir iš OSM. Eiga: find_place (ieškoti mokyklos ar ploto pagal pavadinimą; pasirinkti rezultatą su has_area) → create_project (naujas aplankas, absoliutus kelias, su osm_id) → estimate_download (pasakyti naudotojui, kiek bus atsisiųsta) → start_pipeline (grąžina užduoties id; atsisiuntimas gali užtrukti minutes) → project_status (klausti kas kelias sekundes, kol būsena bus finished arba failed) → list_layers ir preview_layer (parodyti naudotojui šablonus). Tada naudotojas atidaro žemėlapio failą OpenOrienteering Mapper. Kai joks plotas netinka arba naudotojas nori nubraižyti plotą, open_area_selector naršyklėje atidaro puslapį, kuriame naudotojas nubraižo arba parenka plotą ir jį išsaugo (tai sukuria projektą); tęskite su estimate_download, kai naudotojas pasako, kad išsaugota. Keliai turi būti absoliutūs arba prasidėti ~. Vienu metu vyksta vienas konvejeris. permits_for_area sudaro projekto leidimų pastabas (administraciniai vienetai, saugomos teritorijos, kas valdo žemę; užuomina, o ne teisinė konsultacija) kaip užduotį, panašią į start_pipeline. check_update pasako, ar yra naujesnis freemapper; install_update jį įdiegia, tik su confirm: true, naudotojui sutikus, o asistentas tada paleidžia freemapper serverį iš naujo.

cli-contour-interval-saved = Horizontalių intervalas išsaugotas faile freemapper.toml: { $interval } m; derive horizontales braižo pagal jį
cli-contour-interval-auto = Horizontalių intervalas faile freemapper.toml: automatinis (pagal žemėlapio rūšį; miško žemėlapis lygumoje gauna 2,5 m, stataus reljefo vietoje 10 m)
cli-steep-slope-saved = Statumo riba išsaugota faile freemapper.toml: { $slope }°; derive pagal ją ieško šlaitų ir skardžių
cli-steep-slope-auto = Statumo riba faile freemapper.toml: numatytoji (apie 27°)
cli-face-slope-saved = Sienų riba išsaugota faile freemapper.toml: { $slope }°; derive pagal ją ieško uolų sienų plotų
cli-face-slope-auto = Sienų riba faile freemapper.toml: numatytoji (70°)
cli-green-thresholds-saved = Žalumos slenksčiai įrašyti į freemapper.toml: { $percent } %; derive pagal juos klasifikuoja taškų debesis
cli-green-thresholds-auto = Žalumos slenksčiai freemapper.toml faile: numatytieji (20,35,50,35,56)
cli-map-language-saved = Žemėlapio krašto kalba įrašyta į freemapper.toml: { $language }; kitas eksportas kraštą parašys ja
cli-open-sources-on = Naudojami tik atvirieji šaltiniai; įrašyta į freemapper.toml
cli-open-sources-off = Riboti šaltiniai vėl naudojami; įrašyta į freemapper.toml
cli-photo-vegetation-off = Augmenija iš ortofoto nuotraukos išjungta; išsaugota freemapper.toml
cli-photo-vegetation-candidates = Augmenija iš ortofoto nuotraukos dedama į kandidatų sluoksnį; išsaugota freemapper.toml
cli-photo-vegetation-training = Augmenija iš ortofoto nuotraukos dedama į kandidatų sluoksnį ir treniruočių žemėlapį; išsaugota freemapper.toml
help-arg-contour-interval = Horizontalių intervalas metrais, pvz. `2.5`, arba `auto` pagal žemėlapio rūšį (miško žemėlapis: 5 m, 2,5 m kur lyguma, 10 m kur status reljefas). Išsaugomas faile freemapper.toml; derive horizontales braižo pagal jį
help-arg-steep-slope = Šlaito kampas laipsniais, nuo kurio reljefas laikomas stačiu ieškant šlaitų ir skardžių, pvz. `55`, arba `auto` numatytajai 27° reikšmei. Padidinkite (55 iki 65) uolų miestuose ir tarpekliuose, kur beveik kiekvienas šlaitas status, o šlaitai ir skardžiai susilieja į vieną dėmę. Išsaugoma faile freemapper.toml; derive pagal ją ieško šlaitų ir skardžių
help-arg-face-slope = Šlaito kampas laipsniais, nuo kurio reljefas yra uolos siena (juodas plotas, ženklas 206), pvz., `75`, arba `auto` numatytajai 70° reikšmei. 65 duoda daugiau ir didesnių plotų, taip pat statiems šlaitams; 75 palieka tik tikras sienas. Išsaugoma faile freemapper.toml; derive pagal ją ieško uolų sienų
help-arg-map-language = Žemėlapio krašto tekstų kalba (mastelio eilutė, šaltinių eilutės): `de` arba `en`. Be reikšmės `init` paima programos kalbą. Įrašoma į freemapper.toml; kitas eksportas kraštą parašys ja
help-arg-open-sources-only = Naudoti tik šaltinius be skelbimo apribojimų, kad žemėlapį būtų galima perduoti: Švedijoje be Byggnad (pastatai iš OpenStreetMap) ir Ortofoto (be ortofoto), Flandrijoje be taškų debesų. `false`: freemapper.toml
help-arg-photo-vegetation = Įvertinti augmeniją iš ortofoto nuotraukos modeliu, tik sprinto žemėlapiams: `candidates` deda ją į kandidatų sluoksnį, `training` ir į treniruočių žemėlapį, `off` (numatyta) jos neįtraukia. Išsaugoma freemapper.toml
help-arg-green-thresholds = Procentai, nuo kurių taškų debesys duoda žalią augmeniją: 406, 408, 410 pagal atspindžius tarp 0,8 ir 3 m, pvz., `20,35,50` (numatytieji), pasirinktinai su 407 ir 409 reikšmėmis pagal pomiškį, pvz., `20,35,50,35,56`; dešimtainės dalys su tašku; `auto` grąžina numatytuosius. Mažesnės reikšmės duoda daugiau žalios. Įrašoma į freemapper.toml; derive pagal juos klasifikuoja
cli-content-saved = Turinio nustatymas išsaugotas faile freemapper.toml: { $summary }
cli-content-invalid = Turinio nustatymo perskaityti nepavyksta: { $detail }
help-arg-content = Kas patenka tiesiai į žemėlapį: `safe` palieka kiekvieną objektą ten, kur jį padeda sudarymas, `balanced` (numatyta) deda kadastro ir registrų objektus į žemėlapį, `full` deda į žemėlapį viską. Pasirinkimas išsaugomas faile freemapper.toml
help-arg-content-set = Nukreipti objektų grupę į `map`, `candidates` arba `off`, kaip `GROUP=PLACE`, pvz. `walls=map`; galima kartoti. Grupės: walls, fences, hedges, slopes, stairs, trees, water-features, monuments, furniture, passages, contours, landforms, vegetation, out-of-bounds, paths, streets. Išsaugoma faile freemapper.toml
mcp-param-create-project-content = Kas patenka tiesiai į žemėlapį: "safe", "balanced" (numatyta) arba "full". Išsaugoma projekte. balanced deda kadastro ir registrų objektus į žemėlapį, full deda į jį viską.
mcp-param-create-project-content-set = Grupės, nukreiptos kitur, nei sako profilis, kaip "group=place", kur place yra map, candidates arba off, pvz. "walls=map". Grupės: walls, fences, hedges, slopes, stairs, trees, water-features, monuments, furniture, passages, contours, landforms, vegetation, out-of-bounds, paths, streets.
mcp-param-create-project-contour-interval = Horizontalių intervalas metrais, pvz. 2.5; 0 grąžina automatinį pasirinkimą (pagal žemėlapio rūšį; miško žemėlapis lygumoje gauna 2,5 m, stataus reljefo vietoje 10 m). Išsaugoma projekte; kitas derive horizontales braižo pagal jį.
mcp-param-create-project-steep-slope = Šlaito kampas laipsniais, nuo kurio reljefas laikomas stačiu ieškant šlaitų ir skardžių, pvz. 55; 0 grąžina numatytąją 27° reikšmę. Padidinkite (55 iki 65) uolų miestuose ir tarpekliuose, kur beveik kiekvienas šlaitas status, o šlaitai ir skardžiai susilieja į vieną dėmę. Išsaugoma projekte; kitas derive pagal ją ieško šlaitų ir skardžių.
mcp-param-create-project-face-slope = Šlaito kampas laipsniais, nuo kurio reljefas yra uolos siena (juodas plotas, ženklas 206), pvz., 75; 0 grąžina numatytąją 70° reikšmę. 65 duoda daugiau ir didesnių plotų, taip pat statiems šlaitams; 75 palieka tik tikras sienas. Išsaugoma projekte; kitas derive pagal ją ieško uolų sienų.
mcp-param-create-project-green-thresholds = Procentai, nuo kurių taškų debesys duoda žalią augmeniją: 406, 408, 410 pagal atspindžius tarp 0,8 ir 3 m, pvz., "20,35,50" (numatytieji), pasirinktinai su 407 ir 409 reikšmėmis pagal pomiškį, pvz., "20,35,50,35,56"; dešimtainės dalys su tašku; "auto" grąžina numatytuosius. Mažesnės reikšmės duoda daugiau žalios. Įrašoma į freemapper.toml; derive pagal juos klasifikuoja
mcp-param-create-project-map-language = Žemėlapio krašto tekstų kalba (mastelio eilutė, šaltinių eilutės): "de" arba "en". Be reikšmės init paima programos kalbą. Įrašoma į freemapper.toml; kitas eksportas kraštą parašys ja
mcp-param-create-project-open-sources-only = Naudoti tik šaltinius be skelbimo apribojimų, kad žemėlapį būtų galima perduoti: Švedijoje be Byggnad (pastatai iš OpenStreetMap) ir Ortofoto (be ortofoto), Flandrijoje be taškų debesų.
mcp-param-start-pipeline-content = Pakeisti, kas patenka tiesiai į žemėlapį, prieš paleidimą: "safe", "balanced" arba "full". Išsaugoma projekte. Numatyta: projekto nustatymas, kitaip balanced.
mcp-param-start-pipeline-content-set = Grupės, nukreiptos kitur, nei sako profilis, kaip "group=place", kur place yra map, candidates arba off, pvz. "fences=candidates". Išsaugoma projekte.
mcp-param-start-pipeline-contour-interval = Horizontalių intervalas metrais, pvz. 2.5; 0 grąžina automatinį pasirinkimą (pagal žemėlapio rūšį; miško žemėlapis lygumoje gauna 2,5 m, stataus reljefo vietoje 10 m). Išsaugoma projekte; kitas derive horizontales braižo pagal jį.
mcp-param-start-pipeline-steep-slope = Šlaito kampas laipsniais, nuo kurio reljefas laikomas stačiu ieškant šlaitų ir skardžių, pvz. 55; 0 grąžina numatytąją 27° reikšmę. Padidinkite (55 iki 65) uolų miestuose ir tarpekliuose, kur beveik kiekvienas šlaitas status, o šlaitai ir skardžiai susilieja į vieną dėmę. Išsaugoma projekte; kitas derive pagal ją ieško šlaitų ir skardžių.
mcp-param-start-pipeline-face-slope = Šlaito kampas laipsniais, nuo kurio reljefas yra uolos siena (juodas plotas, ženklas 206), pvz., 75; 0 grąžina numatytąją 70° reikšmę. 65 duoda daugiau ir didesnių plotų, taip pat statiems šlaitams; 75 palieka tik tikras sienas. Išsaugoma projekte; kitas derive pagal ją ieško uolų sienų.
mcp-param-start-pipeline-green-thresholds = Procentai, nuo kurių taškų debesys duoda žalią augmeniją: 406, 408, 410 pagal atspindžius tarp 0,8 ir 3 m, pvz., "20,35,50" (numatytieji), pasirinktinai su 407 ir 409 reikšmėmis pagal pomiškį, pvz., "20,35,50,35,56"; dešimtainės dalys su tašku; "auto" grąžina numatytuosius. Mažesnės reikšmės duoda daugiau žalios. Įrašoma į freemapper.toml; derive pagal juos klasifikuoja
mcp-param-start-pipeline-map-language = Žemėlapio krašto tekstų kalba (mastelio eilutė, šaltinių eilutės): "de" arba "en". Be reikšmės init paima programos kalbą. Įrašoma į freemapper.toml; kitas eksportas kraštą parašys ja
mcp-param-start-pipeline-open-sources-only = Naudoti tik šaltinius be skelbimo apribojimų, kad žemėlapį būtų galima perduoti: Švedijoje be Byggnad (pastatai iš OpenStreetMap) ir Ortofoto (be ortofoto), Flandrijoje be taškų debesų.
mcp-param-photo-vegetation = Įvertinti augmeniją iš ortofoto nuotraukos modeliu, tik sprinto žemėlapiams: "candidates" deda ją į kandidatų sluoksnį, "training" ir į treniruočių žemėlapį, "off" jos neįtraukia. Išsaugoma projekte. Numatyta: projekto nustatymas, kitaip išjungta. Prieš įjungdamas paklausk žmogaus.
mcp-error-content = Turinio nustatymo perskaityti nepavyksta: { $detail }

## Permit notes (`freemapper permits`, `run --permits`, ADR 0117). The ids `permits-hint-*`
## are the keys the engine stores in permits.json; `src/permits.rs` checks that every
## `permits-*` id is used. The quote "Nicht für Planungszwecke geeignet." is the BfN's own
## wording and stays German in every language.

help-permits = Įrašyti projekto leidimų pastabas (permits.md ir permits.json): administracinius vienetus, saugomas teritorijas ir valdytojus, kuriuos paliečia žemėlapio plotas, ir ko tai paprastai reiškia klausti. Klausia BfN ir BKG ir, kur žemėlapio ploto federalinė žemė turi savų atvirų paslaugų, jų per savo adapterio hostus (sąrašas vadove, 12 skyrius); Šiaurės Reine-Vestfalijoje pirmą kartą atsisiunčia apie 32 MB, Brandenburge apie 4 MB, vėliau tik naujesnius failus. Skaito jau talpykloje esančią OSM ištrauką; --offline naudoja tai, kas buvo atsisiųsta anksčiau
help-permits-dir = Projekto aplankas
help-permits-offline = Naudoti tik anksčiau atsisiųstus duomenis, be prieigos prie tinklo
help-run-permits = Taip pat įrašyti leidimų pastabas (permits.md ir permits.json) po žemėlapio; klausia BfN, BKG ir federalinės žemės atvirų paslaugų (vadovas, 12 skyrius). Nesėkmė čia yra įspėjimas, o žemėlapis lieka
cli-wrote-permits = Įrašytos leidimų pastabos { $path }
cli-summary-wrote-permits = Įrašytos leidimų pastabos { $path }
cli-permits-failed = leidimų pastabų įrašyti nepavyko: { $error }
cli-permits-source-left-out = leidimų pastabose nėra { $source }: { $reason }
cli-permits-not-read = jis neperskaitytas
error-permits-stored = { $path }: { $message }; dar kartą atsisiųskite leidimų pastabas su tinklo ryšiu
error-permits-nothing-read = nė vieno leidimų pastabų šaltinio perskaityti nepavyko ({ $missing }); pirmiausia atsisiųskite juos su tinklo ryšiu
error-permits-missing-not-read = { $source }: neperskaityta

cli-terrain-tiles-title = Atsisiųstinos reljefo plytelės
cli-terrain-tiles-intro = Reljefo modelį { $source } galima atsisiųsti tik prisijungus, o freemapper už jus to nedaro. Prisijunkite kiekvienos toliau nurodytos plytelės puslapyje, atsisiųskite ją (apie { $size } MB) ir įdėkite į { $folder }. Tada vėl paleiskite freemapper.
permits-title = Leidimų pastabos
permits-disclaimer = Užuomina, o ne teisinė konsultacija. Sprendžia kompetentingos institucijos. Duomenų datą ir tikslumą rasite lentelėje po antrašte „Šaltiniai ir duomenų data“; plotų gali trūkti arba jie gali būti pasenę (BfN: sujungiama kartą per metus, „Nicht für Planungszwecke geeignet.“, t. y. netinka planavimui).
permits-disclaimer-regional = Užuomina, o ne teisinė konsultacija. Sprendžia kompetentingos institucijos. Duomenų datą ir tikslumą rasite lentelėje po antrašte „Šaltiniai ir duomenų data“; plotų gali trūkti arba jie gali būti pasenę.
permits-bfn-merge = BfN kartą per metus sujungia federalinių žemių duomenis ir pažymi juos kaip netinkamus planavimui. Sprendžia federalinės žemės institucijos.
permits-created = Sudaryta { $date } { $kind ->
        [schoolyard] mokyklos kiemo žemėlapio
        [forest] miško žemėlapio
       *[other] sprinto žemėlapio
    } plotui ({ $area } ha).
permits-section-admin = Administraciniai vienetai
permits-section-protected = Saugomos teritorijos (BfN)
permits-section-osm-protected = Daugiau saugomų teritorijų iš OpenStreetMap
permits-section-operators = Valdytojai ir savininkai pagal OpenStreetMap
permits-section-hints = Užuominos
permits-section-sources = Šaltiniai ir duomenų data
permits-none-admin = VG250 žemėlapio plotui nenurodo jokio administracinio vieneto.
permits-none-protected = Pagal BfN žemėlapio plote saugomų teritorijų nėra.
permits-none-osm-protected = OpenStreetMap žemėlapio plote nenurodo jokios saugomos teritorijos, kurios BfN dar neišvardija.
permits-none-operators = OpenStreetMap žemėlapio plotui nenurodo nei valdytojo, nei savininko.
permits-none-hints = Užuominų nėra.
permits-section-not-read = { $source } duomenys neperskaityti, todėl šis skyrius tuščias, nors įrašų gali būti.
permits-section-incomplete = { $source } duomenys neperskaityti, todėl šiame skyriuje gali trūkti įrašų.
permits-source = { $source ->
        [vg250] VG250 (BKG)
        [bfn] BfN
       *[osm] OpenStreetMap
    }
permits-source-what = { $source ->
        [vg250] BKG administraciniai plotai 1:250 000 (VG250)
        [bfn] BfN Vokietijos saugomos teritorijos
       *[osm] OpenStreetMap, iš ištraukos, kurią freemapper laiko savo talpykloje
    }
permits-level = { $level ->
        [land] Federalinė žemė
        [kreis] Apskritis (Kreis)
        [verwaltungsgemeinschaft] Amt arba Verwaltungsgemeinschaft
       *[gemeinde] Savivaldybė (Gemeinde)
    }
permits-admin-line = { $level }: { $name }, { $share }
permits-share = { $percent }%
permits-share-below-one = < 1%
permits-at-edge = Paliesta pakraštyje (mažiau nei 0,5 % žemėlapio ploto):
permits-at-edge-generalised = VG250 apibendrintas iki mastelio 1:250 000. Vienetas, kuris tik paliečia pakraštį, gali būti to pasekmė.
permits-kind = { $kind ->
        [nationalpark] Nacionalinis parkas
        [nationales-naturmonument] Nacionalinis gamtos paminklas
        [naturschutzgebiet] Gamtos rezervatas (Naturschutzgebiet)
        [ffh] FFH teritorija (Natura 2000)
        [vogelschutzgebiet] Paukščių apsaugos teritorija (Natura 2000)
        [biosphaerenreservat] Biosferos rezervatas
        [biosphaerenreservat-zone] Biosferos rezervato zona
        [landschaftsschutzgebiet] Kraštovaizdžio apsaugos teritorija (Landschaftsschutzgebiet)
       *[naturpark] Gamtos parkas
    }
permits-protected-line = { $kind } "{ $name }", { $share }
permits-protected-date = Paskelbta { $date }
permits-protected-title = Teisinis pagrindas: { $title }
permits-protected-link = Teisės aktas: { $url }
permits-protected-site-link = Teritorijos puslapis (Natura 2000): { $url }
permits-protected-year = BfN duomenų metai: { $year }
permits-osm-line = { $kind }: { $name }, { $share } (OSM { $id })
permits-osm-protect-class = apsaugos klasė { $class }
permits-quoted = "{ $text }"
permits-osm-unnamed = be pavadinimo
permits-osm-operator = Valdytojas pagal OSM: { $operator }
permits-osm-boundary-gap = Čia gali trūkti saugomų teritorijų, OpenStreetMap pažymėtų kaip ryšys su `type=boundary`. BfN ir VG250 dalims tai netaikoma.
permits-operator-line = { $name } ({ $roles ->
        [operator] valdytojas
        [owner] savininkas
       *[both] valdytojas ir savininkas
    }): { $objects }
permits-column-source = Šaltinis
permits-column-state = Būsena
permits-column-credit = Autorystė ir licencija
permits-state-read = perskaityta, atsisiųsta { $date }
permits-state-read-osm = perskaityta, OSM ištrauka iš { $date }
permits-state-unreachable = nepasiekiama ({ $reason })
permits-state-not-read = neperskaityta
permits-no-credit = nenaudota
permits-hint-city-state = Žemėlapio plotas yra Berlyne arba Hamburge. Ten paprastai atsakinga Bezirksamt (rajono valdyba) arba federalinės žemės institucija. Šios pastabos Bezirk dar nenustato.
permits-hint-nature-authority = { $kreisfrei ->
        [yes] Saugomos teritorijos priklauso žemesniajai gamtos apsaugos institucijai (untere Naturschutzbehörde). Čia tai pats miestas { $kreis }.
        [no] Saugomos teritorijos priklauso žemesniajai gamtos apsaugos institucijai (untere Naturschutzbehörde), paprastai { $kreis }.
       *[unknown] Saugomos teritorijos priklauso kompetentingai žemesniajai gamtos apsaugos institucijai (untere Naturschutzbehörde), paprastai Landkreis arba kreisfreie Stadt.
    }
permits-hint-national-park = Nacionalinis parkas turi savo taisyklių. Anksti kreipkitės į nacionalinio parko administraciją.
permits-hint-nsg-paths = Gamtos rezervate paprastai reikia laikytis takų. Bėgti ne takais leidimo klauskite gamtos apsaugos institucijos.
permits-hint-natura2000 = FFH teritorija arba paukščių apsaugos teritorija (Natura 2000) paliečia žemėlapio plotą. Renginiui gamtos apsaugos institucija gali pareikalauti poveikio vertinimo.
permits-hint-protected-areas-pl = Žemėlapio srityje yra saugomų teritorijų arba gamtos apsaugos objektų. Nacionalinio parko, kraštovaizdžio parko ar gamtos rezervato atveju paprastai kreipiamasi į parko ar rezervato administraciją; dėl kitų teritorijų ir objektų, kas atsakingas, paprastai pasakys vaivadijos regioninė aplinkos apsaugos direkcija (RDOŚ). Teiraukitės iš anksto, jei ten planuojate renginį.
permits-hint-order-office = { $amt ->
        [none] Gatvėms, aikštėms ir kitai viešai žemei paprastai atsakingas Gemeinde { $gemeinde } Ordnungsamt (viešosios tvarkos tarnyba).
       *[other] Gatvėms, aikštėms ir kitai viešai žemei paprastai atsakingas Ordnungsamt (viešosios tvarkos tarnyba): { $amt }, Gemeinde { $gemeinde }.
    }
permits-hint-park-operator = Žemėlapio plote esančio parko ar sodo valdytojas pagal OpenStreetMap: { $operator }. Prieš naudodami, paklauskite jų.
permits-hint-school-operator = Mokyklos ar įstaigos valdytojas pagal OpenStreetMap: { $operator }. Dėl jos teritorijos klauskite mokyklos vadovo arba šios įstaigos.
permits-section-districts = Bezirke (rajonai, { $source })
permits-section-green-spaces = Žaliosios erdvės ({ $source })
permits-section-owners = Federalinės žemės ir Bund žemė ({ $source })
permits-section-monuments = Paminklai ({ $source })
permits-section-protected-objects = Gamtos paminklai ir kiti saugomi objektai ({ $source })
permits-none-districts = Pagal { $source } žemėlapio plotas nepatenka į jokį Bezirk.
permits-none-green-spaces = Pagal { $source } žemėlapio plote viešųjų žaliųjų erdvių nėra.
permits-none-owners = Pagal { $source } žemėlapio plote nėra nė vieno federalinės žemės ar Bund sklypo.
permits-none-monuments = Pagal { $source } žemėlapio plote paminklų nėra.
permits-none-protected-objects = Pagal { $source } žemėlapio plote nėra nė vieno jo laikomo saugomo objekto.
permits-none-sampled = Paklaustuose taškuose { $source } čia nieko nenurodo.
permits-gaps = { $source } duomenys nepilni: { $gaps }.
permits-sampled = { $source } atsako tik apie pavienius taškus. freemapper klausė taškų tinklelyje žemėlapio plote: dalys yra įverčiai, o to, kas tarp taškų, gali trūkti.
permits-share-line = { $name }: { $share }
permits-count-line = { $name }: { $count }
permits-green-space-district = Bezirk { $district }
permits-green-space-dedication = paskirtis: { $dedication }
permits-playgrounds-none = Žemėlapio plote viešųjų žaidimų aikštelių nėra.
permits-playgrounds-one = Žemėlapio plote yra viena vieša žaidimų aikštelė. Atskirai ji neišvardijama.
permits-playgrounds-many = Žemėlapio plote viešųjų žaidimų aikštelių: { $count }. Jos neišvardijamos po vieną.
permits-owner-other = Kiti viešieji savininkai
permits-owners-rest = Likusiai ploto daliai duomenys savininko nenurodo.
permits-monuments-total = Paminklų, visiškai ar iš dalies žemėlapio plote: { $count }.{ $links ->
        [yes] {" "}Nuorodos veda į jų įrašus paminklų sąraše.
       *[no] {""}
    }
permits-monuments-links-left = Dar { $count } įrašų čia tik suskaičiuota, be nuorodos.
permits-object-kind = { $kind ->
        [natural-monument] Gamtos paminklas (Naturdenkmal)
        [protected-landscape-part] Saugomas kraštovaizdžio elementas (geschützter Landschaftsbestandteil)
        [biotope] Teisiškai saugomas biotopas (geschütztes Biotop)
        [national-park] Nacionalinis parkas (park narodowy)
        [park-buffer-zone] Parko apsaugos zona (otulina)
        [landscape-park] Kraštovaizdžio parkas (park krajobrazowy)
        [nature-reserve] Gamtos rezervatas (rezerwat przyrody)
        [protected-landscape-area] Saugomo kraštovaizdžio teritorija (obszar chronionego krajobrazu)
        [natura2000-habitats] „Natura 2000“ teritorija buveinėms (SOO)
        [natura2000-birds] „Natura 2000“ teritorija paukščiams (OSO)
        [ecological-site] Ekologinė teritorija (użytek ekologiczny)
        [landscape-complex] Gamtos ir kraštovaizdžio kompleksas (zespół przyrodniczo-krajobrazowy)
        [documentation-site] Dokumentavimo vieta (stanowisko dokumentacyjne)
        [natural-monument-pl] Gamtos paminklas (pomnik przyrody)
        [national-park-cz] Nacionalinis parkas (národní park, NP)
        [protected-landscape-area-cz] Saugomo kraštovaizdžio teritorija (chráněná krajinná oblast, CHKO)
        [national-nature-reserve] Nacionalinis gamtos rezervatas (národní přírodní rezervace, NPR)
        [national-nature-monument] Nacionalinis gamtos paminklas (národní přírodní památka, NPP)
        [nature-reserve-cz] Gamtos rezervatas (přírodní rezervace, PR)
        [nature-monument-cz] Gamtos paminklas (přírodní památka, PP)
        [protective-zone-cz] Apsaugos zona (ochranné pásmo)
        [nature-zone-cz] Gamtos apsaugos zona (zóna ochrany přírody)
        [natura2000-habitats-cz] Natura 2000 buveinių teritorija (evropsky významná lokalita, EVL)
        [natura2000-birds-cz] Natura 2000 paukščių teritorija (ptačí oblast, PO)
        [memorial-tree] Memorialinis medis (památný strom)
        [national-park-se] Nacionalinis parkas (nationalpark)
        [nature-reserve-se] Gamtos rezervatas (naturreservat)
        [culture-reserve-se] Kultūros rezervatas (kulturreservat)
        [nature-monument-se] Gamtos paminklas (naturminne)
        [biotope-protection-se] Biotopų apsaugos teritorija (biotopskyddsområde)
        [animal-plant-protection-se] Gyvūnų ir augalų apsaugos teritorija (djur- och växtskyddsområde)
        [landscape-image-protection-se] Kraštovaizdžio apsaugos teritorija (landskapsbildsskyddsområde)
        [water-protection-area-se] Vandens apsaugos teritorija (vattenskyddsområde)
        [interim-ban-se] Laikinas draudimas (interimistiskt förbud)
        [national-park-at] Nacionalinis parkas (Nationalpark)
        [nature-reserve-at] Gamtos rezervatas (Naturschutzgebiet)
        [european-protected-area-at] Europos saugoma teritorija, Natura 2000 (Europaschutzgebiet)
        [landscape-protection-at] Kraštovaizdžio apsaugos teritorija (Landschaftsschutzgebiet)
        [protected-landscape-part-at] Saugoma kraštovaizdžio dalis (geschützter Landschaftsteil)
        [nature-park-at] Gamtos parkas (Naturpark)
        [biosphere-reserve-at] Biosferos parkas (Biosphärenpark)
        [site-of-special-scientific-interest] Site of Special Scientific Interest (SSSI)
        [other-protected-area-at] Kita saugoma teritorija (sonstiges Schutzgebiet)
        [national-park-fr] Nacionalinis parkas (parc national)
        [national-nature-reserve-fr] Nacionalinis gamtos rezervatas (réserve naturelle nationale)
        [regional-nature-reserve-fr] Regioninis gamtos rezervatas (réserve naturelle régionale)
        [natura2000-habitats-fr] Natura 2000 teritorija buveinėms (site d'importance communautaire, zone spéciale de conservation)
        [natura2000-birds-fr] Natura 2000 teritorija paukščiams (zone de protection spéciale)
        [znieff1-fr] ZNIEFF I tipas, sąrašas be teisinės apsaugos
        [znieff2-fr] ZNIEFF II tipas, sąrašas be teisinės apsaugos
        [biotope-order-fr] Biotopo apsaugos įsakymas (arrêté de protection de biotope)
        [regional-nature-park-fr] Regioninis gamtos parkas (parc naturel régional)
        [coastal-conservatory-fr] Conservatoire du littoral žemė
        [biological-reserve-fr] Biologinis rezervatas (réserve biologique)
        [state-forest-fr] Valstybinis miškas (forêt domaniale)
        [public-forest-fr] Viešasis miškas miško režime (forêt soumise au régime forestier)
        [natura2000-nl] Natura 2000 teritorija (Natura 2000-gebied)
        [natura2000-dk] Natura 2000 teritorija (Natura 2000-område)
        [protected-area-no] Saugoma teritorija (verneområde)
        [natura2000-fi] Natura 2000 teritorija (Natura 2000 -alue)
        [protected-area-fi] Gamtos rezervatas arba laukinės gamtos teritorija (luonnonsuojelualue, erämaa-alue)
        [natura2000-ee] Natura 2000 teritorija (loodusala, linnuala)
        [protected-area-ee] Saugoma teritorija arba gamtos objektas (kaitseala, hoiuala, kaitstav üksikobjekt)
        [natura2000-it] „Natura 2000“ teritorija (ZSC, ZPS)
        [park-tn] Gamtos arba nacionalinis parkas (parco naturale, parco nazionale)
        [reserve-tn] Provincijos gamtinis rezervatas (riserva naturale provinciale)
        [biotope-bz] Saugomas biotopas (biotopo protetto)
        [natural-monument-bz] Gamtos paminklas (monumento naturale)
        [landscape-bz] Kraštovaizdžio apsaugos teritorija ar zona (tutela paesaggistica)
        [element-bz] Saugomas kraštovaizdžio elementas
        [natura2000-be] Natura 2000 teritorija (Natura 2000-gebied, zone Natura 2000)
        [protected-area-be] Saugoma teritorija (natuurreservaat, réserve naturelle)
        [national-park-ch] Šveicarijos nacionalinis parkas (Schweizerischer Nationalpark)
        [nature-park-ch] Nacionalinės svarbos gamtos parkas (Naturpark)
        [federal-inventory-ch] Federalinio sąrašo objektas (Bundesinventar)
        [game-reserve-ch] Federalinė medžioklės draudimo teritorija arba paukščių draustinis (Jagdbanngebiet)
        [forest-reserve-ch] Miško draustinis (Waldreservat)
        [emerald-site-ch] Smaragdo teritorija (Smaragd-Gebiet)
        [wildlife-quiet-zone-ch] Laukinių gyvūnų ramybės zona (Wildruhezone)
        [area-of-special-scientific-interest] Area of Special Scientific Interest (ASSI)
        [special-area-of-conservation] Special Area of Conservation (SAC, Natura 2000)
        [special-protection-area] Special Protection Area (SPA, Natura 2000)
        [ramsar-site] Ramsar site (wetland of international importance)
        [nature-reserve-ni] Nature reserve (NNR or NR)
       *[special-rules] Plotas su ypatingomis taisyklėmis
    }
permits-object-count = objektų: { $count }
permits-object-citations = Teisiniai pagrindai:
permits-source-note = { $source }: "{ $note }"
permits-hint-district-office = { $offices ->
        [hamburg] Gatvėms, aikštėms ir žaliosioms erdvėms Bezirk { $district } paprastai atsakinga Bezirksamt { $district }, ten Fachamt Management des öffentlichen Raumes (viešosios erdvės valdymo skyrius).
       *[berlin] Gatvėms, aikštėms ir žaliosioms erdvėms Bezirk { $district } paprastai atsakingi Bezirksamt { $district } Ordnungsamt (viešosios tvarkos tarnyba) ir Straßen- und Grünflächenamt (kelių ir parkų skyrius).
    }
permits-hint-monument-authority = { $offices ->
        [hamburg] Žemėlapio plote esantiems paminklams atsakinga Denkmalschutzamt Hamburg (paminklosaugos tarnyba).
       *[berlin] Bezirk { $district } paminklams atsakinga Bezirksamt { $district } žemesnioji paminklosaugos institucija (untere Denkmalschutzbehörde).
    }
permits-hint-monument-lower-authority = { $known ->
        [no] Ar žemėlapio plote yra saugomų paminklų, čia esantys duomenys tikrai pasakyti negali.
       *[yes] Žemėlapio plote yra saugomų paminklų.
    } Ar bėgimas jų paliečia, pavyzdžiui, kontrolinis punktas prie paminklo ar ruožas per saugomą vietą, sprendžia žemesnioji paminklosaugos institucija (untere Denkmalschutzbehörde){ $kreisfrei ->
        [yes] . Čia tai pats miestas { $kreis }.
        [no] , paprastai { $kreis }{ $gemeinde ->
            [none] .
           *[other] ; kai kuriose federalinėse žemėse tai Gemeinde { $gemeinde }.
        }
       *[unknown] {" "}(paprastai Landkreis arba kreisfreie Stadt, kai kuriose federalinėse žemėse Gemeinde).
    }
permits-hint-nature-object-lower-authority = { $kreisfrei ->
        [yes] Žemėlapyje esantys gamtos paminklai, saugomi kraštovaizdžio elementai ir saugomi biotopai priklauso žemesniajai gamtos apsaugos institucijai (untere Naturschutzbehörde). Čia tai pats miestas { $kreis }.
        [no] Žemėlapyje esantys gamtos paminklai, saugomi kraštovaizdžio elementai ir saugomi biotopai priklauso žemesniajai gamtos apsaugos institucijai (untere Naturschutzbehörde), paprastai { $kreis }.
       *[unknown] Žemėlapyje esantys gamtos paminklai, saugomi kraštovaizdžio elementai ir saugomi biotopai priklauso žemesniajai gamtos apsaugos institucijai (untere Naturschutzbehörde), paprastai Landkreis arba kreisfreie Stadt.
    }
permits-hint-biotope = Žemėlapio plote yra teisiškai saugomų biotopų{ $names ->
        [none] {""}
       *[other] {" "}({ $names })
    }. Viskas, kas gali juos sunaikinti ar jiems žymiai pakenkti, draudžiama (§ 30 BNatSchG). Kontrolinius punktus ir ruožus rinkitės už jų ribų arba klauskite žemesniosios gamtos apsaugos institucijos (untere Naturschutzbehörde).
permits-hint-nature-object-authority = { $offices ->
        [hamburg] Gamtos paminklams ir saugomiems kraštovaizdžio elementams Bezirk { $district } paprastai atsakinga Bezirksamt { $district }.
       *[berlin] Gamtos paminklams ir saugomiems kraštovaizdžio elementams Bezirk { $district } atsakinga Bezirksamt { $district } žemesnioji gamtos apsaugos institucija (untere Naturschutzbehörde).
    }
permits-hint-owner-share = { $unnamed ->
        [yes] Pagal federalinės žemės atvirus duomenis { $share } žemėlapio ploto priklauso kitiems viešiesiems savininkams.
       *[no] Pagal federalinės žemės atvirus duomenis { $share } žemėlapio ploto priklauso savininkui "{ $owner }".
    }
permits-hint-owners-unknown = { $rest ->
        [yes] Likusios ploto dalies savininkų iš atvirų duomenų nustatyti negalima. Turėdami teisėtą interesą (pavyzdžiui, kaip organizatorius) galite paprašyti žemės knygos tarnybos (Grundbuchamt) išrašo; dėl viešosios žemės padeda kompetentingas Ordnungsamt arba parkų skyrius.
       *[no] Šių plotų savininkų iš atvirų duomenų nustatyti negalima. Turėdami teisėtą interesą (pavyzdžiui, kaip organizatorius) galite paprašyti žemės knygos tarnybos (Grundbuchamt) išrašo; dėl viešosios žemės padeda kompetentingas Ordnungsamt arba parkų skyrius.
    }
permits-section-forest-units = Miškų administracija ({ $source })
permits-section-state-forest = Federalinės žemės miškas ({ $source })
permits-none-forest-units = Pagal { $source } žemėlapio plotas nepatenka į jokios miškų tarnybos veiklos plotą.
permits-section-admin-units = Administraciniai vienetai ({ $source })
permits-none-admin-units = Pagal { $source } žemėlapio teritorija nepatenka į jokį registro administracinį vienetą.
permits-section-register-monuments = Nacionalinio registro paminklai ({ $source })
permits-none-register-monuments = Pagal { $source } stačiakampyje aplink žemėlapio plotą nėra registruotų paminklų.
permits-register-monuments-total = Registruoti paminklai stačiakampyje aplink žemėlapio plotą: { $count }. Registras nenurodo vietos, todėl šios pastabos negali pasakyti, kur jie yra; tai reikia patikrinti žemėlapyje.
permits-register-monuments-left = Dar { $count } čia tik suskaičiuoti, be pavadinimų.
permits-section-register-archaeology = Nacionalinio registro archeologijos paminklai ({ $source })
permits-none-register-archaeology = Pagal { $source } stačiakampyje aplink žemėlapio plotą nėra registruotų archeologijos paminklų.
permits-register-archaeology-total = Registruoti archeologijos paminklai stačiakampyje aplink žemėlapio plotą: { $count }. Registras nenurodo vietos, todėl šios pastabos negali pasakyti, kur jie yra; tai reikia patikrinti žemėlapyje.
permits-register-archaeology-left = Dar { $count } čia tik suskaičiuoti, be pavadinimų.
permits-section-register-history = Istorijos paminklai ({ $source })
permits-none-register-history = Pagal { $source } stačiakampyje aplink žemėlapio plotą nėra jokio istorijos paminklo.
permits-register-history-in-area = Istorijos paminklai žemėlapio plote: { $count }.
permits-register-history-nearby = Daugiau istorijos paminklų stačiakampyje aplink žemėlapio plotą, bet ne žemėlapio plote: { $count }.
permits-register-history-left = Dar { $count } čia tik suskaičiuoti, be pavadinimų.
permits-admin-unit-code = { $name } (TERYT { $code })
permits-admin-unit-code-ruian = { $name } (RÚIAN { $code })
permits-admin-unit-code-plain = { $name } ({ $code })
permits-none-state-forest = Pagal { $source } žemėlapio plote federalinės žemės miško nėra.
permits-forest-units-reach = Miškų tarnyba atsako už savo ploto mišką. Jos plotas gali apimti ir miestus bei laukus.
permits-state-forest-office = atsakinga: { $office }
permits-hint-forest-office = { $units ->
        [none] Už žemėlapio plote esantį mišką atsakinga miškų tarnyba: { $office } ({ $administration }). Planuodami renginį miške, kreipkitės ten anksti.
       *[other] Už žemėlapio plote esantį mišką atsakinga miškų tarnyba: { $office } ({ $administration }), { $units }. Planuodami renginį miške, kreipkitės ten anksti.
    }
permits-hint-forest-owner = { $office ->
        [known] Renginiui miške reikia miško savininkų sutikimo. Miškų tarnyba paprastai gali pasakyti, kam miškas priklauso. Keliose federalinėse žemėse organizuotą renginį miške taip pat reikia pranešti miškų institucijai arba gauti jos leidimą.
       *[unknown] Renginiui miške reikia miško savininkų sutikimo. Keliose federalinėse žemėse organizuotą renginį miške taip pat reikia pranešti miškų institucijai arba gauti jos leidimą. Šios pastabos neįvardija čia atsakingos miškų tarnybos; ją gali pasakyti federalinės žemės miškų administracija arba žemesnioji miškų institucija.
    }
permits-hint-forest-owner-pl = { $office ->
        [known] Renginiui miške paprastai reikia miško savininko sutikimo. Aukščiau nurodyta miškų urėdija (Nadleśnictwo) paprastai gali pasakyti, kas miške tvarkosi. Miško, kuris nepriklauso valstybiniams miškams, pavyzdžiui, privataus miško, šių pastabų duomenyse nėra. Miško, kuris nepriklauso valstybei, pavyzdžiui, privataus ar savivaldybės miško, miškų ūkio priežiūrą atlieka starosta (starosta) (Miškų įstatymas, 5 str. 1 d. 2 p.); ten klauskite tarnyboje (starostwo powiatowe).
       *[unknown] Renginiui miške paprastai reikia miško savininko sutikimo. Šios pastabos žemėlapio sričiai nenurodo jokios valstybinių miškų urėdijos; duomenys apima tik valstybinius miškus, todėl miškas gali priklausyti kam nors kitam, pavyzdžiui, privačiam savininkui. Savininką reikia išsiaiškinti atskirai. Miško, kuris nepriklauso valstybei, pavyzdžiui, privataus ar savivaldybės miško, miškų ūkio priežiūrą atlieka starosta (starosta) (Miškų įstatymas, 5 str. 1 d. 2 p.); ten klauskite tarnyboje (starostwo powiatowe).
    }
permits-hint-monument-register-pl = Stačiakampyje aplink žemėlapio plotą yra nacionalinio registro paminklų. Jų vietų duomenyse nėra, todėl žemėlapyje patikrinkite, kur jie yra. Pagal Paminklų apsaugos įstatymo (ustawa o ochronie zabytków) 36 str. 1 dalį konservavimo, restauravimo ir statybos darbams registruotame paminkle reikia vaivadijos paminklų konservatoriaus (Wojewódzki Konserwator Zabytków) leidimo. Nuo 2026 m. birželio 3 d. statybos darbams paminklo aplinkoje, jo paskirties keitimui, ant jo pritvirtintiems įrenginiams ar lentelėms ir kitiems veiksmams, galintiems pakeisti jo esmę ar išvaizdą, reikia tik pranešimo konservatoriui (36aa str.); konservatorius per 60 dienų gali pateikti prieštaravimą ir tada reikalauti leidimo. Įstatymas nemini bėgimo ar punkto kaip tokių; paklauskite konservatoriaus tarnybos, jei renginys liečia paminklą ar jo aplinką.
permits-hint-archaeology-register-pl = Nacionalinio registro archeologijos paminklų yra stačiakampyje aplink žemėlapio plotą. Jų vietų duomenyse nėra, todėl žemėlapyje patikrinkite, kur jie yra. Pagal Paminklų apsaugos įstatymo (ustawa o ochronie zabytków) 36 str. 1 dalį archeologiniams tyrimams (pkt 5), paslėptų ar apleistų kilnojamųjų paminklų paieškai elektroniniais ar techniniais prietaisais, pavyzdžiui, metalo ieškikliais (pkt 12), ir konservavimo, restauravimo ar statybos darbams registruotame paminkle (pkt 1) reikia vaivadijos paminklų konservatoriaus (Wojewódzki Konserwator Zabytków) leidimo. Leidimas paieškoms nustoja galioti 2027 m. sausio 1 d.: 36b str. tada leis pilnamečiam asmeniui ieškoti gavus nekilnojamojo turto savininko ir valdytojo sutikimą ir pranešus paieškų registrui per kultūros ministerijos programėlę, o 36c str. tokias paieškas, be kita ko, draudžia registruotuose paminkluose ir arčiau kaip 10 m nuo jų. Įstatymas nemini pasivaikščiojimo, bėgimo ar kontrolinio punkto kaip tokių; teiraukitės konservatoriaus biure, jei renginys ar lauko darbai liečia registruotą vietą.
permits-hint-history-register-pl = Istorijos paminklas (Pomnik historii) yra žemėlapio plote arba netoli jo; skyrius apie istorijos paminklus sako, kuris. Lenkijos Respublikos prezidentas teisės aktu gali paskelbti Pomnik historii į registrą įrašytą nekilnojamąjį paminklą arba ypatingos vertės kultūros parką (Paminklų apsaugos įstatymo, ustawa o ochronie zabytków, 15 straipsnio 1 dalis). Taigi jis jau yra registro arba kultūros parko apsaugoje. Darbams prie į registrą įrašyto paminklo reikia vaivadijos paminklų saugotojo (Wojewódzki Konserwator Zabytków) leidimo (36 straipsnio 1 dalis); kultūros parke draudimus ir apribojimus nustato gminos tarybos sprendimas (16 straipsnio 2 dalis, 17 straipsnio 1 dalis). Įstatymas nemini pasivaikščiojimo, bėgimo ar kontrolinio punkto kaip tokių; paklauskite saugotojo tarnybos, jei renginys ar darbai vietovėje liečia paminklą.
permits-hint-gmina-nature-pl = { $gmina ->
        [none] Žemėlapio teritorijoje yra gamtos paminklas (pomnik przyrody), ekologinė teritorija (użytek ekologiczny), gamtos ir kraštovaizdžio kompleksas (zespół przyrodniczo-krajobrazowy) arba dokumentavimo vieta (stanowisko dokumentacyjne). Juos steigia gminos taryba sprendimu, kuriame nurodoma, kas prižiūri objektą ir kokie draudimai galioja (Gamtos apsaugos įstatymo 44 straipsnis). Pats įstatymas čia renginiui jokio leidimo nenumato. Paprašykite sprendimo ir prižiūrėtojo gminos, kurios teritorijoje yra objektas, įstaigoje.
       *[other] Žemėlapio teritorijoje yra gamtos paminklas (pomnik przyrody), ekologinė teritorija (użytek ekologiczny), gamtos ir kraštovaizdžio kompleksas (zespół przyrodniczo-krajobrazowy) arba dokumentavimo vieta (stanowisko dokumentacyjne). Juos steigia gminos taryba sprendimu, kuriame nurodoma, kas prižiūri objektą ir kokie draudimai galioja (Gamtos apsaugos įstatymo 44 straipsnis). Pats įstatymas čia renginiui jokio leidimo nenumato. Paprašykite sprendimo ir prižiūrėtojo { $count ->
        [one] gminos ({ $gmina }), kurios teritorijoje yra objektas, įstaigoje
       *[other] gminų ({ $gmina }) įstaigose, kiekvienoje dėl jos teritorijoje esančių objektų
    }.
    }
permits-hint-gmina-roads-pl = Renginiui, kuris trukdo eismui arba ypatingai naudoja gatvę, reikia leidimo pagal Kelių eismo įstatymo 65 straipsnį; prašymas teikiamas bent 30 dienų iš anksto. Leidimą išduoda kelyje eismą valdanti institucija: powiato ir gminos keliuose starosta, powiato teises turinčiame mieste miesto prezidentas, kitiems keliams vaivadijos maršalas arba GDDKiA (10 ir 65b straipsniai). Gminos kelio valdytojas { $count ->
        [one] yra gminos ({ $gmina }) wójt
       *[other] yra kiekvienos gminos ({ $gmina }) wójt
    }, burmistrz arba prezydent miasta; valdytojas sprendžia dėl kelio juostos užėmimo (Viešųjų kelių įstatymo 19 ir 40 straipsniai). Šios pastabos nerodo kelių kategorijos.
permits-hint-gmina-land-pl = Jei žemėlapio teritorijos žemė priklauso gminai, pavyzdžiui, miesto parkas, aikštė, mokyklos teritorija ar miškas, ją valdo wójt, burmistrz arba prezydent miasta, kuris atstovauja gminai (Gminos savivaldos įstatymo 30 ir 31 straipsniai). Prieš naudodami paprašykite sutikimo { $count ->
        [one] gminos ({ $gmina }) įstaigoje
       *[other] gminų ({ $gmina }) įstaigose
    }. Šios pastabos nerodo, kam žemė priklauso.
permits-hint-protected-areas-cz = Žemėlapio teritorijoje yra saugomų teritorijų arba gamtos apsaugos objektų. Pagal Gamtos ir kraštovaizdžio apsaugos įstatymą (Įstatymas Nr. 114/1992 Sb.) nacionaliniame parke draudžiami organizuoti sporto, turizmo ir kiti viešieji renginiai už vietų, kurias gamtos apsaugos institucija tam skyrė (§ 16 odst. 1 písm. q), o nacionalinio parko apsaugos zonoje tokiems masiniams renginiams už tų vietų ir už užstatytų teritorijų reikia institucijos sutikimo (§ 37 odst. 3 písm. d). Nacionaliniame gamtos rezervate draudžiama įeiti ar važiuoti už takų, pažymėtų institucijos sutikimu (§ 29 písm. d). Gamtos apsaugos institucijos yra, be kita ko, nacionalinio parko administracija, Gamtos apsaugos agentūra (AOPK ČR), regiono biuras (krajský úřad) ir išplėstinių įgaliojimų savivaldybės biuras (§ 75 odst. 1). Kitos saugomos teritorijos ir objektai turi savo apsaugos sąlygas. Jei planuojate ten renginį, kreipkitės į instituciją anksti.
permits-hint-monuments-cz = Žemėlapio teritorijoje yra valstybės sąraše įrašytų kultūros paminklų arba paminklinių teritorijų. Pagal Valstybinės paveldosaugos įstatymą (Įstatymas Nr. 20/1987 Sb., § 14 odst. 1 ir 2) paminklo savininkas prieš prižiūrėdamas, taisydamas, rekonstruodamas ar kitaip keisdamas paminklą ar jo aplinką privalo iš anksto prašyti sprendimo arba privalomos išvados. Tas pats taikoma nuosavybės savininkui paminklų rezervate, paminklų zonoje ar paminklo apsaugos zonoje dėl pastato, pastato pakeitimo, žemės darbų, įrenginio ar ženklo, statinio pašalinimo, medžių priežiūros ar priežiūros darbų. Sprendžia išplėstinių įgaliojimų savivaldybės biuras{ $orp ->
        [none] {""}
       *[other] {" "}({ $orp})
    }, dėl nacionalinio kultūros paminklo regiono biuras. Įstatyme nėra paminėtas joks pasivaikščiojimas, bėgimas ar kontrolinis punktas kaip toks; kreipkitės į tą biurą, kai renginys liečia paminklą arba prie jo statomi įrenginiai ar ženklai.
permits-hint-forest-owner-cz = Masinis sporto, kultūros ar kitoks visuomeninis renginys žemėje, skirtoje miško funkcijoms, gali vykti tik gavus miško, kuriame jis vyksta, savininko rašytinį sutikimą (Miškų įstatymas, Įstatymas Nr. 289/1995 Sb., § 20 odst. 5). Organizatorius taip pat privalo raštu pranešti apie renginį išplėstinių įgaliojimų savivaldybės biurui{ $orp ->
        [none] {""}
       *[other] {" "}({ $orp})
    }, arba regiono biurui, jei renginys išeina už tokios savivaldybės apskrities ribų, ne vėliau kaip likus 30 dienų iki renginio. Pranešime nurodoma data ir vieta, kaip organizuojamas aptarnavimas, numatomas dalyvių skaičius ir rašytiniai savininkų sutikimai (ta pati dalis). Šios pastabos nerodo, kam priklauso miškas; anksti kreipkitės į miško savininkus.
permits-hint-roads-cz = Renginiui, kuriame kelias naudojamas ne įprastu būdu, pavyzdžiui, sporto, kultūros ar panašiam renginiui, galinčiam kelti pavojų kelių eismo saugumui ar srautui, reikia kompetentingos kelių administravimo institucijos leidimo. Jis išduodamas iš anksto gavus kelio savininko ir, jei gali būti paveiktas eismo saugumas ar srautas, Čekijos Respublikos policijos sutikimą (Kelių įstatymas, Įstatymas Nr. 13/1997 Sb., § 25 odst. 1 ir odst. 6 písm. d). Institucija yra savivaldybės biuras vietiniams keliams arba išplėstinių įgaliojimų savivaldybės biuras, kai jis sprendžia, o antros ir trečios klasės keliams išplėstinių įgaliojimų savivaldybės biuras (§ 40 odst. 4 ir 5). Savivaldybės žemėlapio teritorijoje: { $gmina }. Šios pastabos nerodo kelių klasės.
permits-hint-protected-areas-se = Žemėlapio plote yra gamtos apsaugos saugomų teritorijų. Pagal Švedijos aplinkos kodeksą (Miljöbalken, SFS 1998:808, 7 skyrius) sprendime dėl gamtos rezervato, gamtos paminklo ar kultūros rezervato nustatyti ten galiojantys apribojimai, kurie gali apimti draudimą įeiti visus metus arba jų dalį (7 kap. 5, 9 ir 10 §). Apskrities administracija (länsstyrelsen) arba sprendimą priėmusi savivaldybė gali dėl ypatingų priežasčių suteikti išimtį (7 kap. 7 §). Nacionaliniame parke žemės ir vandens naudojimą riboja taisyklės (7 kap. 3 §). Gyvūnų ir augalų apsaugos teritorijoje taisyklės gali apriboti visuomenės teisę ten būti (7 kap. 12 §). Biotopų apsaugos teritorijoje draudžiama bet kokia veikla ir priemonė, galinti pakenkti gamtinei aplinkai (7 kap. 11 §). Kas naudojasi visuotine teise patekti į gamtą (allemansrätten), turi elgtis atsargiai ir pagarbiai (7 kap. 1 §). Pasiteiraukite apskrities administracijos arba teritorijos tvarkytojo iš anksto, kai planuojate ten renginį.
permits-hint-protected-areas-at = Žemėlapio plote yra saugomų gamtos teritorijų. Austrijoje gamtos apsauga yra federalinių žemių (Länder) reikalas: kiekviena žemė turi savo gamtos apsaugos įstatymą (Naturschutzgesetz), o saugomos teritorijos nuostatai (Verordnung) nustato, kas joje leidžiama. Jie gali drausti ar riboti renginius, išėjimą iš pažymėtų takų ir motorines transporto priemones arba pareikalauti gamtos apsaugos institucijos leidimo. Griežčiausios taisyklės yra nacionaliniame parke ir gamtos rezervate. Gamtos apsaugos institucija, priklausomai nuo žemės, yra apskrities administracinė institucija (Bezirksverwaltungsbehörde) arba žemės vyriausybė (Landesregierung). Kreipkitės į ją ar teritorijos valdytoją iš anksto, jei planuojate ten renginį. Šios pastabos nerodo, kokios taisyklės taikomos konkrečiai teritorijai.
permits-hint-councils-gb = Žemėlapio teritorijos savivaldos institucijos: { $councils }. Dėl renginių savivaldybės valdomoje teritorijoje kreipkitės į renginių ar parkų skyrių. Dėl patekimo į kitas teritorijas kreipkitės į savininką ar valdytoją.
permits-hint-protected-sites-ni = Žemėlapio teritorijoje yra saugomų gamtos teritorijų. Kiekvienos Area of Special Scientific Interest (ASSI) paskelbimo akte išvardyti veiksmai, kuriems reikia Northern Ireland Environment Agency (NIEA) sutikimo (Environment (Northern Ireland) Order 2002). Special Areas of Conservation ir Special Protection Areas yra Europos saugomos teritorijos (Conservation (Natural Habitats, etc.) Regulations (Northern Ireland) 1995). Jei planuojate ten renginį, iš anksto kreipkitės į NIEA, o dėl renginio gamtos rezervate – į jo valdytoją.
permits-hint-forest-ni = Žemėlapio teritorijoje yra miško. Daugelį Šiaurės Airijos miškų valdo Department of Agriculture, Environment and Rural Affairs (DAERA) Forest Service, kuri išduoda leidimus organizuotiems renginiams savo miškuose. Joks atviras šaltinis nerodo Forest Service žemių, todėl šios pastabos negali pasakyti, kam priklauso miškas. Iš anksto kreipkitės į Forest Service arba savininką.
permits-hint-monuments-ni = Žemėlapio teritorijoje yra saugomų paminklų (scheduled monuments) arba saugomų pastatų (listed buildings). Darbams prie scheduled monument, taip pat ir tiems, kurie ardo jo gruntą, reikia Department for Communities sutikimo (scheduled monument consent; Historic Monuments and Archaeological Objects (Northern Ireland) Order 1995). Iš anksto kreipkitės į jo Historic Environment Division, jei jūsų renginys stato nuolatinius statinius, kasa ar kitaip keičia gruntą šalia jų.
permits-hint-monuments-at = Šie duomenys nerodo, ar žemėlapio teritorijoje yra paminklas: programa neturi šaltinio su Austrijos paminklų vieta. Pagal Paminklų apsaugos įstatymą (Denkmalschutzgesetz, BGBl. Nr. 533/1923) Federalinė paminklų tarnyba (Bundesdenkmalamt) skelbia saugomų nekilnojamųjų paminklų sąrašą, surikiuotą pagal federalinę žemę, savivaldybę ir adresą; sąrašas nenurodo vietos ir nėra teisiškai privalomas. Apsauga pažymima žemės knygoje. Saugomo paminklo sunaikinimui ar pakeitimui reikia Bundesdenkmalamt leidimo. Anksti paklauskite federalinės žemės Bundesdenkmalamt regioninio biuro (Landeskonservatorat), jei jūsų renginys stato nuolatines konstrukcijas, kasa ar kitaip keičia gruntą, o netoliese yra istorinės vertės pastatų, sienų ar takų.
permits-hint-protected-areas-fr = Žemėlapio teritorijoje yra saugomų gamtos teritorijų arba apskaitų. Prancūzijoje saugomos teritorijos taisyklės yra jas sukūrusio akto taisyklės. Jos gali drausti arba riboti renginius, patekimą, variklines transporto priemones ir išėjimą iš takų arba nustatyti, kad tam reikia leidimo. Tai ypač taikoma nacionaliniam parkui ir gamtos rezervatui (Aplinkos kodeksas, Code de l'environnement, L. 331-1 ir toliau bei L. 332-1 ir toliau straipsniai) ir teritorijai, kuriai taikomas biotopo apsaugos įsakymas (arrêté de protection de biotope, R. 411-15 ir toliau straipsniai). Sporto renginiui ar kitam renginiui Natura 2000 teritorijoje ar šalia jos gali reikėti įvertinti jo poveikį teritorijai (L. 414-4 straipsnis). ZNIEFF yra apskaita be teisinės apsaugos; ji rodo, kur yra vertingų buveinių. Iš anksto kreipkitės į pastabose nurodytą teritorijos valdytoją arba regiono DREAL, jei planuojate ten renginį. Šios pastabos nerodo, kokios taisyklės taikomos konkrečiai teritorijai.
permits-hint-forest-fr = { $public ->
        [yes] Žemėlapio teritorijoje yra viešasis miškas, kuriam taikomas miško režimas. ONF (Office national des forêts) valdo valstybės miškus (forêts domaniales) ir savivaldybių bei kitų viešųjų įstaigų miškus, kuriems taikomas miško režimas (Miškų kodeksas, Code forestier). Iš anksto kreipkitės į kompetentingą ONF agentūrą, jei ten planuojate renginį, o savivaldybės miško atveju – ir į jos mairie. Šios pastabos nerodo privačių miškų: kreipkitės į jų savininkus.
       *[other] Žemėlapio teritorijoje yra miško. Šios pastabos rodo tik viešuosius miškus, kuriuos valdo ONF; didžioji dalis Prancūzijos miškų yra privatūs ir nėra jokiuose atviruose duomenyse. Iš anksto kreipkitės į miško savininkus, jei ten planuojate renginį, o miške, kuriam taikomas miško režimas, – ir į kompetentingą ONF.
    }
permits-hint-monuments-fr = Šie duomenys rodo paminklus ir objektus tik tiek, kiek siekia Géoportail de l'Urbanisme (GPU) servitutai: institucijos juos įkėlė, todėl jie nėra išsamūs ir gali būti pasenę, o paminklų registras (Mérimée) neturi paslaugos su vietomis. Paminklas ar objektas todėl gali būti žemėlapio teritorijoje, nors šios pastabos jų nemini. Aplink saugomą istorinį paminklą yra apsaugos zona (abords), paprastai 500 m spinduliu; darbams joje esančiame nekilnojamajame turte reikia Prancūzijos pastatų architekto (Architecte des Bâtiments de France, ABF) sutikimo (Code du patrimoine, L. 632-2 straipsnis). Klasifikuotiems ir įrašytiems objektams (Code de l'environnement, L. 341-1 ir toliau straipsniai) ir ypatingiems kultūros paveldo objektams (site patrimonial remarquable, Code du patrimoine, VI knyga) taikomos savos darbų taisyklės. Iš anksto kreipkitės į departamento architektūros ir paveldo skyrių (UDAP), jei jūsų renginys stato nuolatines konstrukcijas, kasa ar kitaip keičia žemę, o netoli yra istorinės vertės pastatų, sienų ar takų. Šios pastabos nerodo archeologinių objektų.
permits-hint-communes-fr = Komunos žemėlapio teritorijoje: { $communes }. Meras sprendžia dėl viešosios erdvės ir komunos kelių naudojimo, o sporto renginiui viešuose keliuose, priklausomai nuo rūšies, reikia pranešimo arba prefektūros leidimo (Sporto kodeksas, Code du sport). Iš anksto kreipkitės į mairie, jei ten planuojate renginį. Šios pastabos nerodo kelių klasės.
permits-hint-protected-areas-dk = Žemėlapio plote yra Natura 2000 teritorija. Veikla, galinti pakenkti tokiai teritorijai, įskaitant renginius, pagal Danijos gamtos apsaugos taisykles gali reikalauti leidimo arba poveikio vertinimo. Pirmiausia reikia klausti savivaldybės (kommune) arba teritorijos valdytojo, dažnai Danijos gamtos agentūros (Naturstyrelsen). Klauskite iš anksto, kai planuojate ten renginį. Šios pastabos nerodo, kokios taisyklės taikomos konkrečiai teritorijai.
permits-hint-monuments-dk = Žemėlapio plote yra saugomų senovės paminklų (fredede fortidsminder). Pagal Danijos muziejų įstatymą (museumsloven) saugomo paminklo ir jį juosiančios juostos būklės negalima keisti be Slots- og Kulturstyrelsen leidimo, o apsaugos linija riboja statybas platesnėje aplinkoje. Iš anksto kreipkitės į instituciją ar vietos muziejų, jei jūsų renginys ten statys nuolatinius įrenginius, kasys arba kitaip keis žemę. Saugomi pastatai ir nesaugomi paminklai šiuose duomenyse nenurodyti.
permits-hint-forest-dk = Žemėlapio plote yra miško, arba „OpenStreetMap“ to pasakyti negali. Danijos miškai turi daug savininkų: valstybinius miškus valdo Naturstyrelsen, taip pat savivaldybės, fondai ir daug privačių asmenų. Joks atviras šaltinis nerodo savininkų, todėl šios pastabos jų įvardyti negali. Danijos miškų įstatymas (skovloven) leidžia vaikščioti miške, bet organizuotam renginiui reikia savininko sutikimo. Iš anksto paklauskite savininko, kai planuojate ten renginį.
permits-hint-protected-areas-no = Žemėlapio plote yra saugoma teritorija (verneområde). Pagal Norvegijos gamtos įvairovės įstatymą (naturmangfoldloven) kiekviena teritorija turi savo apsaugos taisykles (verneforskrift), kurios gali uždrausti ar apriboti renginius, transporto priemones, stovyklavimą ir ugnį ir nurodo, kas gali suteikti išimtį. Daugumą teritorijų valdo Statsforvalteren (apskrities valstybės administracija); kai kurios turi savo tarybą. Klauskite iš anksto, jei ten planuojate renginį. Tik siūlomos teritorijos šiuose duomenyse nerodomos.
permits-hint-monuments-no = Šie duomenys nerodo, ar žemėlapio plote yra paminklas: programa neturi šaltinio su paminklų padėtimi Norvegijoje. Pagal Kultūros paveldo įstatymą (kulturminneloven) iki 1537 m. atsiradusios archeologinės vietos ir senesnės nei 100 metų samių vietos saugomos įstatymo, aplink juos yra 5 m saugos zona, o priemonei, kuri gali juos pažeisti, reikia fylkeskommune, Sametingeto (samių parlamento) arba Riksantikvaren (kultūros paveldo tarnybos) leidimo. Pažiūrėkite į viešą Riksantikvaren žemėlapį (Kulturminnesøk) ir iš anksto paklauskite fylkeskommune, jei jūsų renginys stato pastovias konstrukcijas, kasa ar keičia žemę.
permits-hint-forest-no = Žemėlapio plote yra miško arba OpenStreetMap to negali pasakyti. Dauguma Norvegijos miškų priklauso privatiems savininkams; valstybinį mišką valdo Statskog, o savivaldybėms priklauso dalis. Joks atviras šaltinis nerodo savininkų, todėl šios pastabos negali jų įvardyti. Lauko rekreacijos įstatymas (friluftsloven) leidžia vaikščioti neapdirbtoje žemėje, bet organizuotam renginiui reikia savininko sutikimo. Iš anksto paklauskite savininko, jei ten planuojate renginį.
permits-hint-protected-areas-fi = Žemėlapio teritorijoje yra saugoma teritorija: Natura 2000 teritorija, gamtos rezervatas arba laukinės gamtos teritorija. Pagal Gamtos apsaugos įstatymą (luonnonsuojelulaki) kiekvienos teritorijos apsaugos sprendimas riboja, kas ten leidžiama, o projektui, galinčiam pakenkti Natura 2000 teritorijai, reikia įvertinimo. Gamtos apsauga rūpinasi ELY centras (elinvoimakeskus), daugumą valstybės teritorijų valdo Metsähallitus. Klauskite iš anksto, jei ten planuojate renginį. Šios pastabos nerodo, kokios taisyklės taikomos konkrečiai teritorijai.
permits-hint-monuments-fi = Žemėlapio teritorijoje yra saugomo kultūros paveldo: archeologijos paminklų, nacionalinės reikšmės užstatytų aplinkų (RKY), pasaulio paveldo vietų arba saugomų pastatų. Pagal Senienų įstatymą (muinaismuistolaki) archeologijos paminklus saugo įstatymas, o juos kasti, užversti ar keisti galima tik gavus Suomijos paveldo agentūros (Museovirasto) leidimą. Iš anksto klauskite agentūros, regiono muziejaus ar savivaldybės, jei jūsų renginys stato pastovius įrenginius, kasa ar kitaip keičia žemę. Savivaldybės plano saugomų pastatų ir regioninio paveldo šiuose duomenyse nėra.
permits-hint-forest-fi = Žemėlapio teritorijoje yra miško arba OpenStreetMap to nežino. Suomijos miškai turi daug savininkų: daugumą valdo privatūs asmenys, valstybinį mišką valdo Metsähallitus, dalį turi įmonės, parapijos ir savivaldybės. Joks atviras šaltinis nerodo savininkų, todėl šios pastabos jų įvardyti negali. Visų teisė (jokamiehenoikeus) leidžia vaikščioti miške, bet organizuotam renginiui reikia savininko sutikimo. Iš anksto klauskite savininko, jei ten planuojate renginį.
permits-hint-protected-areas-ee = Žemėlapio plote yra saugoma teritorija arba gamtos objektas. Pagal gamtos apsaugos įstatymą (looduskaitseseadus) kiekvienos teritorijos apsaugos taisyklės (kaitse-eeskiri) riboja, kas ten leidžiama, o renginiui saugomoje teritorijoje gali reikėti aplinkos tarnybos (Keskkonnaamet) sutikimo. Jei ten planuojate renginį, pasiteiraukite iš anksto. Šios pastabos nerodo, kurios taisyklės galioja konkrečiai teritorijai.
permits-hint-monuments-ee = Žemėlapio plote yra kultūros paminklų. Pagal paveldo apsaugos įstatymą (muinsuskaitseseadus) paminklai ir jų apsaugos zonos (paprastai 50 m) yra saugomi, o kasti ar statyti konstrukcijas ten gali reikėti paveldo tarnybos (Muinsuskaitseamet) leidimo. Jei renginys stato tvirtas konstrukcijas, kasa ar keičia gruntą, iš anksto pasiteiraukite tarnybos arba savivaldybės.
permits-hint-forest-ee = Žemėlapio plote yra miško arba OpenStreetMap negali to pasakyti. Valstybinį mišką valdo valstybinis miškų valdymo centras (RMK), likęs priklauso privatiems ir kitiems savininkams; šios pastabos savininkų nerodo. Laisvo lankymosi teisė (igaüheõigus) leidžia vaikščioti neaptvertame miške, bet organizuotam renginiui reikia savininko sutikimo. Iš anksto kreipkitės į RMK arba savininką.
permits-hint-municipalities-ee = Žemėlapio plotas yra: { $municipalities }. Iš anksto kreipkitės į savivaldybę, jei renginiui reikia viešo renginio leidimo arba naudojamos gatvės ir vieša žemė.
permits-hint-protected-areas-tn = Žemėlapio teritorijoje yra saugoma teritorija: „Natura 2000“ teritorija, parkas arba provincijos gamtinis rezervatas. Taikomas provincijos įstatymas 11/2007 dėl miškų ir gamtos apsaugos, o veiklai, galinčiai pakenkti „Natura 2000“ teritorijai, taip pat renginiams, gali reikėti poveikio vertinimo (valutazione di incidenza). Iš anksto kreipkitės į Trento autonominę provinciją, parke – ir į parko administraciją. Šios pastabos nerodo, kokios taisyklės galioja konkrečiai teritorijai.
permits-hint-monuments-tn = Žemėlapio teritorijoje yra saugomų kultūros vertybių. Pagal kultūros paveldo ir kraštovaizdžio kodeksą (D.Lgs. 42/2004) darbams su saugomais objektais reikia provincijos Soprintendenza per i beni culturali leidimo. Kreipkitės iš anksto, jei renginyje statomos stacionarios konstrukcijos, kasama ar kas nors tvirtinama.
permits-hint-forest-tn = Žemėlapio teritorijoje yra miško arba OpenStreetMap negali to pasakyti. Trentino miškai priklauso savivaldybėms, bendrosios žemės valdytojams (ASUC), kitiems kolektyviniams savininkams ir privatiems asmenims; šios pastabos savininkų nerodo. Organizuotam renginiui reikia savininko sutikimo. Jei nežinote, kas jis, klauskite vietos girininkijoje (stazione forestale).
permits-hint-municipalities-tn = Žemėlapio teritorija yra: { $municipalities }. Iš anksto kreipkitės į savivaldybę (comune), jei renginiui reikia viešo renginio leidimo arba naudojamos gatvės ir viešos vietos.
permits-hint-protected-areas-bz = Žemėlapio teritorijoje yra saugoma teritorija ar objektas: „Natura 2000“ teritorija, gamtos ar nacionalinis parkas, biotopas, gamtos paminklas, kraštovaizdžio apsaugos teritorija arba saugomas kraštovaizdžio elementas. Galioja provincijos gamtos apsaugos įstatymas (LP 6/2010), o planams ir projektams, galintiems pakenkti „Natura 2000“ teritorijai, reikia poveikio vertinimo (valutazione di incidenza, 22 str.). Iš anksto paklauskite Bolcano autonominės provincijos gamtos tarnybos, ar tai liečia jūsų renginį, o gamtos parke ir jo administracijos. Šios pastabos nerodo, kokios taisyklės galioja konkrečioje teritorijoje.
permits-hint-monuments-bz = Žemėlapio teritorijoje yra saugomų pastatų arba archeologinių zonų. Pagal Kultūros paveldo ir kraštovaizdžio kodeksą (D.Lgs. 42/2004) darbams su saugomu turtu reikia Bolcano provincijos paminklų tarnybos leidimo. Paklauskite iš anksto, jei renginys ten stato nuolatines konstrukcijas ar ką nors tvirtina, ir nieko nekaskite archeologinėje zonoje.
permits-hint-forest-bz = Žemėlapio teritorijoje yra miško arba OpenStreetMap to pasakyti negali. Pietų Tirolyje miškai priklauso privatiems asmenims, savivaldybėms, bendrų žemių administracijoms (frakcijoms) ir kitiems savininkams; šios pastabos jų nerodo. Organizuotam renginiui reikia savininko sutikimo ir galioja provincijos miškų įstatymas (LP 21/1996). Jei nežinote savininko, klauskite vietos girininkijos (stazione forestale).
permits-hint-municipalities-bz = Žemėlapio teritorija yra: { $municipalities }. Iš anksto kreipkitės į savivaldybę (comune), jei renginiui reikia viešo renginio leidimo arba naudojamos gatvės ir vieša žemė.
permits-hint-protected-areas-be = Žemėlapio teritorijoje yra saugoma teritorija: Natura 2000 teritorija, gamtos rezervatas ar panaši teritorija. Gamtos apsauga yra trijų regionų reikalas: Flandrijoje Agentschap Natuur en Bos (ANB) taiko gamtos dekretą (Natuurdecreet), Valonijoje Département de la Nature et des Forêts (DNF) taiko gamtos apsaugos įstatymą, o Briuselio sostinės regione Bruxelles Environnement taiko gamtos apsaugos ordonansą. Veikla, galinti pakenkti tokiai teritorijai, įskaitant renginius, gali reikalauti leidimo arba poveikio vertinimo. Pasiteiraukite regiono institucijos iš anksto. Šios pastabos nerodo, kokios taisyklės taikomos konkrečiai teritorijai.
permits-hint-monuments-be = Žemėlapio teritorijoje yra saugomas paveldas: paminklai, miesto vaizdai, kraštovaizdžiai, archeologinės vietovės ar jų apsaugos zonos. Paveldas yra trijų regionų reikalas: Flandrijoje Agentschap Onroerend Erfgoed taiko nekilnojamojo paveldo dekretą (Onroerenderfgoeddecreet), Briuselio sostinės regione urban.brussels taiko Briuselio teritorijų planavimo kodeksą (CoBAT), o Valonijoje Agence wallonne du Patrimoine (AWaP) taiko Valonijos paveldo kodeksą. Darbams saugomame objekte ar jo apsaugos zonoje paprastai reikia leidimo. Pasiteiraukite institucijos iš anksto, jei per jūsų renginį ten statomos pastovios konstrukcijos, kasama ar keičiamas žemės paviršius. Paveldo, kuris yra tik inventoriuje ir nesaugomas, šiuose duomenyse nėra.
permits-hint-forest-be = Žemėlapio teritorijoje yra miško arba OpenStreetMap to nežino. Belgijos miškai turi daug savininkų: privačius asmenis, savivaldybes ir regionus. Agentschap Natuur en Bos (ANB) tvarko Flandrijos vyriausybės mišką pagal miškų dekretą (Bosdecreet), Département de la Nature et des Forêts (DNF) prižiūri Valonijos viešųjų savininkų mišką pagal miškų kodeksą (Code forestier), o Bruxelles Environnement tvarko Soignes mišką Briuselyje. Joks atviras šaltinis nerodo privataus miško savininkų, todėl šios pastabos jų įvardyti negali. Organizuotam renginiui reikia savininko, o viešajame miške ir jį tvarkančios įstaigos sutikimo. Pasiteiraukite iš anksto, jei ten planuojate renginį.
permits-hint-protected-areas-nl = Žemėlapio plote yra Natura 2000 teritorija. Veiklai, galinčiai jai pakenkti, taip pat renginiams, pagal aplinkos įstatymo (Omgevingswet) gamtos taisykles gali reikėti leidimo arba poveikio vertinimo. Kompetentinga institucija paprastai yra provincija. Laiku paklauskite provincijos arba teritorijos valdytojo, jei ten planuojate renginį. Šios pastabos nerodo, kokios taisyklės taikomos konkrečiai teritorijai.
permits-hint-monuments-nl = Žemėlapio plote yra nacionalinių paminklų (rijksmonumenten) arba saugomų miestų ir kaimų ansamblių. Darbams nacionaliniame paminkle paprastai reikia savivaldybės aplinkos leidimo (omgevingsvergunning), o saugomas ansamblis (beschermd stads- of dorpsgezicht) turi savo taisykles savivaldybės plane. Laiku paklauskite savivaldybės, jei renginys stato pastovias konstrukcijas, kasa ar keičia gruntą. Provincijos ar savivaldybės paminklų ir archeologinių vietų šiuose duomenyse nėra.
permits-hint-forest-nl = Žemėlapio plote yra miško, arba OpenStreetMap to nenurodo. Nyderlandų miškai turi daug savininkų: Staatsbosbeheer, provincijas, savivaldybes, gamtos organizacijas, tokias kaip Natuurmonumenten, ir privačius asmenis. Joks atviras šaltinis nerodo savininkų, todėl šios pastabos jų įvardyti negali. Laiku paklauskite miško savininko ir savivaldybės, jei ten planuojate renginį.
permits-hint-municipalities-nl = Savivaldybės žemėlapio plote: { $municipalities }. Savivaldybė sprendžia dėl viešosios erdvės ir kelių naudojimo, o renginiui paprastai reikia mero renginio leidimo (evenementenvergunning) pagal bendrą savivaldybės taisyklę (algemene plaatselijke verordening, APV). Laiku paklauskite savivaldybės, jei ten planuojate renginį. Šios pastabos nerodo kelių klasės.
permits-hint-protected-areas-ch = Žemėlapio teritorijoje yra gamtos apsaugos saugomų teritorijų arba sąrašo objektų. Pagal federalinį gamtos ir kraštovaizdžio apsaugos įstatymą (NHG, SR 451, 6 straipsnis) nacionalinės svarbos objekto įtraukimas į federalinį sąrašą rodo, kad jį ypač verta išsaugoti nesumažintą ir bet kuriuo atveju kuo labiau saugoti. Federalinėse medžioklės draudimo teritorijose ir paukščių draustiniuose medžioti draudžiama (medžioklės įstatymas, JSG, SR 922.0, 11 straipsnio 5 dalis); tai nėra draudimas ten lankytis. Kantonai rūpinasi, kad laukiniai žinduoliai ir paukščiai būtų pakankamai apsaugoti nuo trikdymo (JSG 7 straipsnio 4 dalis); laukinių gyvūnų ramybės zonoje federalinės tarnybos duomenys zona po zonos nurodo draudimą įeiti arba pareigą laikytis takų. Kantonai gali skirti miško draustinius (miškų įstatymas, WaG, SR 921.0, 20 straipsnio 4 dalis). Iš anksto paklauskite kantono gamtos apsaugos tarnybos, jei ten planuojate renginį.
permits-hint-forest-ch = Žemėlapio teritorijoje yra miško. Kantonai rūpinasi, kad miškas būtų prieinamas visuomenei; kai miško išsaugojimas ar kiti viešieji interesai, ypač augalų ir laukinių gyvūnų apsauga, to reikalauja, jie apriboja prieigą prie tam tikrų miško plotų ir didelius renginius miške pavaldo leidimui (miškų įstatymas, WaG, SR 921.0, 14 straipsnis). Iš anksto paklauskite kantono miškų tarnybos ir miško savininkų, jei ten planuojate renginį.
permits-hint-monuments-se = Žemėlapio plote yra fornlämningar ar kitų kultūros istorijos liekanų iš Švedijos Nacionalinio paveldo tarnybos (Riksantikvarieämbetet) registro. Pagal Švedijos kultūros aplinkos įstatymą (Kulturmiljölagen, SFS 1988:950) senovės paminklas (fornlämning) saugomas įstatymu (2 kap. 1 §): be leidimo draudžiama jį judinti, šalinti, kasinėti, užkloti arba statyba, sodinimu ar kitaip keisti ar pažeisti (2 kap. 6 §). Prie paminklo priklauso plotas, reikalingas jam išsaugoti ir suteikti pakankamai erdvės (fornlämningsområde, 2 kap. 2 §); dėl jo ribų ir leidimų sprendžia apskrities administracija (länsstyrelsen) (2 kap. 2 § ir 12 §). Registras vadina liekaną galimu senovės paminklu, kol ją reikia toliau tirti; kita kultūros istorijos liekana neatitinka įstatymo reikalavimų, bet turi kultūros istorijos vertę. Registro kokybė nepatikrinta: duomenų gali trūkti, jie gali būti klaidingi ar pasenę. Pasiteiraukite apskrities administracijos iš anksto, jei jūsų renginys apima kasimą, nuolatinių įrenginių statymą ar kitokį žemės keitimą.
permits-section-water-protection = Vandens apsaugos zonos ({ $source })
permits-section-forest-functions = Miško funkcijos ir apsauginis miškas ({ $source })
permits-none-water-protection = Pagal { $source } žemėlapio plote vandens apsaugos zonų nėra.
permits-none-forest-functions = Pagal { $source } žemėlapio plote nėra nei poilsio miško, nei apsauginio miško, nei gamtinio miško, nei uždaro miško ploto.
permits-water-zone = { $zone }
permits-forest-function-kind = { $kind ->
        [recreation] Poilsio miškas (Erholungswald)
        [protected] Apsauginis miškas (Bannwald arba Schutzwald)
        [natural] Gamtinis miškas arba griežtas rezervatas (Naturwald, Totalreservat)
       *[closed] Uždaras miško plotas
    }
permits-hint-water-protection = { $inner ->
        [yes] Vandens apsaugos zonos "{ $name }" { $zone } yra žemėlapio plote. I ir II zonose renginiai paprastai neįmanomi. Klauskite žemesniosios vandens institucijos (untere Wasserbehörde{ $authority ->
            [none] {""}
           *[other] {", "}{ $authority }
        }).
        [no] Vandens apsaugos zonos "{ $name }" { $zone } yra žemėlapio plote. Renginiai ten paprastai galimi; žemesnioji vandens institucija (untere Wasserbehörde{ $authority ->
            [none] {""}
           *[other] {", "}{ $authority }
        }) gali pasakyti, ką leidžia nuostatai.
       *[unknown] Vandens apsaugos zona "{ $name }" yra žemėlapio plote. Duomenys nenurodo, kokia tai zona. I ir II zonose renginiai paprastai neįmanomi; klauskite žemesniosios vandens institucijos (untere Wasserbehörde{ $authority ->
            [none] {""}
           *[other] {", "}{ $authority }
        }).
    }
permits-hint-forest-function = { $kind ->
        [recreation] Žemėlapio plote yra poilsio miško (Erholungswald){ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Renginiams ten klauskite miškų institucijos.
        [protected] Žemėlapio plote yra apsauginio miško (Bannwald arba Schutzwald){ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Prieš planuodami renginį ten, paklauskite miškų institucijos.
        [natural] Žemėlapio plote yra gamtinio miško arba griežto rezervato{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Išeiti iš takų ten dažnai draudžiama; nedėkite ten kontrolinių punktų, neatsiklausę miškų institucijos.
       *[closed] Žemėlapio plote yra miško plotas, į kurį įeiti negalima{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Neįtraukite jo į trasą.
    }
permits-section-roads = Klasifikuoti keliai pagal OpenStreetMap
permits-none-roads = Pagal OpenStreetMap per žemėlapio plotą neina nei Autobahn, nei Bundes-, Landes-, Staats- ar Kreisstraße.
permits-road-line = { $class ->
        [autobahn] Autobahn (automagistralė)
        [bundesstrasse] Bundesstraße (federalinis kelias)
        [landesstrasse] Landesstraße arba Staatsstraße (federalinės žemės kelias)
       *[kreisstrasse] Kreisstraße (apskrities kelias)
    }: { $refs }
permits-hint-road-class = { $class ->
        [autobahn] Per žemėlapio plotą eina Autobahn { $refs }. Trasa gali ją kirsti tik tiltais arba pravažiavimais po ja.
        [bundesstrasse] Per žemėlapio plotą eina Bundesstraße { $refs }. Uždarymą arba kirtimą su pagalbininkais nurodo kelių eismo institucija (Straßenverkehrsbehörde); kelią paprastai prižiūri Bund per federalinės žemės kelių administraciją, didesniuose miestuose dažnai miestas.
        [landesstrasse] Per žemėlapio plotą eina Landesstraße arba Staatsstraße { $refs }. Uždarymą arba kirtimą su pagalbininkais nurodo kelių eismo institucija (Straßenverkehrsbehörde); kelią paprastai prižiūri federalinė žemė, didesniuose miestuose dažnai miestas.
       *[kreisstrasse] Per žemėlapio plotą eina Kreisstraße { $refs }. Uždarymą arba kirtimą su pagalbininkais nurodo kelių eismo institucija (Straßenverkehrsbehörde); kelią paprastai prižiūri Kreis, didesniuose miestuose dažnai miestas.
    }
permits-hint-state-forest = { $office ->
        [none] Pagal federalinės žemės atvirus duomenis { $share } žemėlapio ploto yra federalinės žemės miškas, savininkas "{ $owner }".
       *[other] Pagal federalinės žemės atvirus duomenis { $share } žemėlapio ploto yra federalinės žemės miškas, savininkas "{ $owner }". Atsakinga: { $office }.
    }


error-project-unknown-sport = Unknown sport { $sport }. Use foot or mtbo.
help-arg-sport = Orienteering sport for the new project
mcp-param-sport = "foot" (default) or "mtbo".

# `freemapper share` (`src/share/`) and its pages (`web-share/`).
cli-share-connect = Planšetėje: { $address }, kodas { $code }
cli-share-running = { $path } bendrinamas. Kai viskas grįš iš planšetės, paspauskite Ctrl+C.
cli-share-no-network = vietinis tinklas nerastas; prijunkite kompiuterį prie „Wi-Fi“ arba nurodykite jo adresą su --address
cli-share-not-local = { $address } nėra vietinio tinklo adresas; nurodykite kitą su --address
cli-share-pending = Dar ne projekte: { $folder }. Perims kitas `freemapper share`.
cli-share-waiting = Išsaugota aplanke { $folder }, bet dar ne projekte: { $reason }
cli-share-did-replace = { $path }: pakeistas; senasis failas yra { $path }.bak.
cli-share-did-put-beside = { $path }: įrašytas kaip { $stored }, kad šiame kompiuteryje niekas nebūtų perrašyta.
cli-share-did-put-unreadable-beside = { $path }: neperskaitomas kaip žemėlapis; įrašytas kaip { $stored }.
cli-share-did-nothing = { $path }: jau yra.
cli-share-did-store = { $path }: naujas.
cli-share-objects = Objektai: naujų { $added }, dingusių { $gone }.
cli-share-other-project = šie failai priklauso kitam projektui; kompiuteryje bendrinkite tą
cli-share-update-desktop = programėlė naujesnė už kompiuterio „freemapper“; atnaujinkite „freemapper“
cli-share-update-app = kompiuterio „freemapper“ naujesnis už programėlę; atnaujinkite programėlę
cli-share-not-accepted = { $name } nepriimamas; grąžinti galima tik žemėlapius, GPS pėdsakus ir vaizdus
cli-share-too-large = vienu kartu negalima grąžinti daugiau kaip 1 GiB
cli-share-too-many-files = vienu kartu negalima grąžinti daugiau kaip { $count } failų
cli-share-damaged = failai atkeliavo sugadinti, todėl nieko neperimta; siųskite juos dar kartą ({ $error })
cli-share-code-wrong = Neteisingas kodas.
share-title = freemapper – planšetė
share-heading = Projektas į planšetę ir atgal
share-qr = QR kodas su adresu planšetei
share-scan-heading = Nuskaityti
share-scan = Planšetėje atidarykite programėlę freemapper-transfer, bakstelėkite Scan code ir nukreipkite kamerą į kodą.
share-type-heading = Arba įvesti
share-type = Programėlėje arba be jos planšetės naršyklėje:
share-address = Adresas
share-code = Kodas
share-code-locked = Kodas penkis kartus įvestas neteisingai. Nuskaitykite QR kodą arba paleiskite freemapper share iš naujo.
share-other-network = Planšetė turi būti tame pačiame tinkle. Jei ji nieko neranda, galbūt tinkamas kitas šio kompiuterio tinklas: paleiskite iš naujo su --address.
share-not-encrypted = Perdavimas nešifruojamas. Naudokite namų tinklą arba savo prieigos tašką, ne atvirą „Wi-Fi“.
share-state = Būsena
share-not-connected = Dar neprisijungė jokia planšetė.
share-connected = Planšetė prisijungė { $time }. Paimta failų: { $count }
share-close-map = Jei pakeistas žemėlapis šiame kompiuteryje atidarytas programoje OpenOrienteering Mapper, uždarykite jį ten neįrašę ir atidarykite iš naujo.
share-stopped = freemapper share sustojo. Norėdami tęsti, paleiskite iš naujo.
share-browser = Tai būdas be programėlės. Programėlė freemapper-transfer pati sudeda failus į reikiamą vietą.
share-fetch-heading = Paimti
share-fetch = Išskleiskite ZIP failą į planšetės aplanką OOMapper. Ten OpenOrienteering Mapper ras žemėlapį.
share-fetch-button = Paimti projektą (ZIP)
share-send-heading = Grąžinti
share-send = Pirmiausia įrašykite ir uždarykite žemėlapį programoje OpenOrienteering Mapper. Kas ateina iš naršyklės, įrašoma šalia kompiuterio failų ir niekada jų nepakeičia.
share-send-label = Pakeisti failai
share-send-button = Siųsti
share-sending = Siunčiamas { $name } …
share-send-broken = Ryšys su kompiuteriu nutrūko. Nieko neįrašyta; bandykite dar kartą.
share-code-enter = Įveskite kompiuteryje rodomą šešių skaitmenų kodą:
share-code-button = Toliau
help-share = Bendrina projektą su „Android“ planšete vietiniame tinkle ir perima pakeistus failus. Rodo QR kodą programėlei freemapper-transfer; tinka ir planšetės naršyklė
help-share-address = Klausytis šiuo vietinio tinklo adresu (numatyta: numatytojo tinklo adresas)
help-share-dir = Projekto aplankas
help-share-no-browser = Tik išspausdinti puslapio adresą; neatidaryti naršyklės
