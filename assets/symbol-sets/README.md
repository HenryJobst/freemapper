# Symbol sets

A change to these files or to the sets built from them also needs a new template for "Open in Gratic": see
[`crates/freemapper/src/gratic/sets/README.md`](../../crates/freemapper/src/gratic/sets/README.md). A test fails
until it is renewed.

| File | Source | Licence |
|---|---|---|
| `ISSprOM 2019_4000.omap` | OpenOrienteering Mapper, `symbol sets/4000/ISSprOM 2019_4000.omap`, commit `eae21b05851495923ac245fdf4b89cf575df38ce` (2025-05-18), https://github.com/OpenOrienteering/mapper; colour table changed by freemapper (see below) | GPL-3.0 (OpenOrienteering Mapper: README and COPYING say version 3, its source files "version 3 or later"; we take the narrower) |
| `ISOM 2017-2_15000.omap` | OpenOrienteering Mapper, `symbol sets/15000/ISOM 2017-2_15000.omap`, commit `eae21b05851495923ac245fdf4b89cf575df38ce` (2025-05-18), https://github.com/OpenOrienteering/mapper; colour table changed by freemapper (see below) | GPL-3.0 (OpenOrienteering Mapper: README and COPYING say version 3, its source files "version 3 or later"; we take the narrower) |
| `ismtbom-additions.xml` | freemapper implementation of the published ISMTBOM 2022 Rev. 4 dimensions for 815–822, plus candidate symbol 996 | AGPL-3.0-or-later |
| `ismtbom-riding-additions.xml` | freemapper implementation of the published ISMTBOM 2022 Rev. 4 dimensions for 502.1, 823, 824, 825.1, 825.2, 826, 827–830 and 841, with the colours of the base set as placeholders; the orange (60 % magenta, 100 % yellow) is added to the colour table | AGPL-3.0-or-later |
| `isom-aliases.toml` | freemapper: the ISSprOM codes of the build modules and the ISOM 2017-2 code that draws them on a forest map | AGPL-3.0-or-later |
| `school-2019-additions.xml` | freemapper, drawn after the IOF "Symbol Set for School Orienteering Maps 2019" | AGPL-3.0-or-later |
| `sheet-additions.xml` | freemapper: the sheet symbols 991 to 994 of the peripheral information | AGPL-3.0-or-later |
| `paper-frame-additions.xml` | freemapper: 995 "Paper frame", the helper line of the template map of the paper frames, in a red that `SymbolSet::with_paper_frame_line` appends behind all colours; only in that template map | AGPL-3.0-or-later |
| `walkable-area-additions.xml` | freemapper: 990 "Walkable area (base fill)" of the sprint map, in a colour that `SymbolSet::with_walkable_area` appends at priority 32 with the values of Lower brown 30% (ADR 0069) | AGPL-3.0-or-later |

The International Orienteering Federation (IOF) publishes the symbol specifications ISSprOM 2019-2, ISOM 2017-2 and
the school symbol set 2019 as well as the "Printing and Colour Definitions".

## Changes to `ISSprOM 2019_4000.omap`

freemapper changed the CMYK and RGB values of the colour table and the colour of the building fill (ADR 0044).
The colour values follow the IOF
"Printing and Colour Definitions", Revision 4 (September 2024, valid from 1 December 2024), chapter 6:

- The six spot colours: Brown 100% is 25/75/100/0 (was 0/56/100/18), Green 100% is 80/0/100/0 (was 76/0/91/0).
  Purple 35/85/0/0, Black 0/0/0/100, Blue 100/0/0/0 and Yellow 0/27/79/0 stay as they were.
- Five tints whose Rev. 4 row is not the spot colour times the factor get these CMYK values with
  `<cmyk method="custom"/>`: Purple 50% 18/43/0/0, Lower brown 50% 10/35/50/0, Lower brown 30% 6/23/33/0,
  Green 50%/Yellow 100% (olive green) 38/27/100/0, Yellow 50% 0/14/40/0.
- All other tints keep `<cmyk method="spotcolor"/>`. Their stored values are what OOM computes from the new spot
  colours, for example Green 60% 48/0/60/0.
- RGB is computed from CMYK as OOM does it (`<rgb method="cmyk"/>`: r = (1 − c)(1 − k)), or from the spot
  colours where the colour keeps `<rgb method="spotcolor"/>`.
- The fills of 521.3 Building and 521.1 Building, minimum size use colour 10 "Black 50%" instead of 9
  "Black 60%", after the ISSprOM 2019-2 change of 02.01.2022.
- Names, priorities, `<spotcolors>` entries and the other symbols are unchanged. Black 30% for bare rock stays
  30 %, as ISSprOM 2019-2 symbol 214 says, although Rev. 4 lists a black 35% row.

SHA-256 of the OOM original: `c278c36545e22114b7dd1146d311687ea9677eda63b8c10f8604d754679ea225`

SHA-256 of the changed file: `77d01a34bcc2b9ab30e6a9c96a6b050e03d1c9003e670ea9432acee57d6cc69d`

## Changes to `ISOM 2017-2_15000.omap`

The colour table follows IOF Rev. 4 by the same rules as for ISSprOM: Brown 100% 25/75/100/0 and Green 100%
80/0/100/0; custom CMYK for Upper brown 50% and Lower brown 50% (10/35/50/0), Yellow 100%/Green 50% (38/27/100/0)
and Yellow 50% (0/14/40/0); every other tint is computed from the spot colours as OOM does it. The symbols are
unchanged; 521 already uses Black 65%, as ISOM 2017-2 says. The 1:10000 and 1:7500 sets are this file enlarged to
150 % and 200 % (`SymbolSet::isom_2017_2`), not OOM's separate 1:10000 file.

SHA-256 of the OOM original: `104c95907a269460c87178bfcb18b2a4d4f2893c70b274a0e024c44b96efb9ab`

SHA-256 of the changed file: `fc22868d9b02f8ef293dd1c9bcafc01ddaca5eb83840faf0b26452f815be492f`

## MTBO preview

The starter set reuses the licensed background of the selected kind. It uses our own Mapper XML for
the riding symbols 815–822 and the symbols of 502.1, 823 to 830 and 841, a 0.18 mm casing for paved road 502 and a 0.12 mm blue north line for forest maps. The scale and dimensions
come from sections 3.1, 4.1 and 4.8 of [ISMTBOM 2022 Revision 4](https://www.orienteeringaustria.at/wp-content/uploads/2025/04/ISMTBOM-2022-Revision-4-January-2025.pdf).
The IOF document carries CC BY-ND 4.0. The distributed XML expresses the measurements and contains
no imported PDF graphics or OCAD symbol files. Symbol 996 is a freemapper survey aid.
