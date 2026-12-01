# 0230. Austria: the monuments hint, without a source of positions

Date: 2026-11-30
Status: Accepted, extends ADR 0224

## Context

The notes of Poland, Czechia, Sweden and Switzerland say which monuments lie in the map area, from a register that
gives a position (ADR 0184, 0191, 0201, 0222). For Austria no source gives the position of the monuments under the
Denkmalschutzgesetz, so the notes of ADR 0224 said nothing about monuments, and a person who read them could take the
silence for "there are none". The question was to find what is open, stable and licensed, state by state, and to say
plainly where nothing is.

## What was found

Probed by hand on 30 November 2026, without a login, over https.

- **The Denkmalliste of the Bundesdenkmalamt (BDA)**, one CSV for each of the nine states, "Denkmalliste Tirol 2026"
  and so on, on `data.gv.at` (harvested from `katalog.datenservices.gv.at`), file host `www.bda.gv.at`. Licence CC BY
  (the distribution says `CC_BY`). The BDA publishes it under § 3 para. 3 of the Denkmalschutzgesetz (BGBl. Nr. 533/1923,
  as amended by BGBl. I Nr. 41/2024): the list of the immovable monuments under protection, ordered by state, municipality
  and address, updated on 1 January (by 30 June at the latest). The BDA says the list is not legally binding, that it
  does not give the extent of the protection, and that the protection is shown in the land register. It calls the list a
  free work under § 7 para. 1 of the copyright act. The columns are `HERIS-ID`, `Bundesland`, `Gemeinde`, `KG` (the
  cadastral municipality with its number), `Objekttitel`, `Adresse`, `Grundstücksnummern` and `Denkmalschutz Status`
  (800 KB for Tirol). **There is no position.**
- **Vienna**: the services of the city name archaeological areas (`ARCHAEOSDLGOGD`, ancient settlement areas;
  `ARCHAEOSTRASSENOGD`; `BEFUNDARCHAEOOGD`), the protection zones of the building code (`SCHUTZZONEOGD`, a matter of
  the city's building law, not of the Denkmalschutzgesetz) and natural monuments (`NATDENKMALPKTOGD`, nature
  conservation). None of them is the list of the monuments under the Denkmalschutzgesetz.
- **Styria**: religious monuments as a Shape file (`data.gv.at`), a part of the monuments only.
- **Tirol, Salzburg, Upper Austria, Carinthia, Lower Austria, Burgenland, Vorarlberg**: no open layer of monuments with
  positions was found in the catalogue (`data.gv.at`) or in the portals of the states that this probe reached.

## Decision

- **No monument source is built.** The only complete open source gives no position. A join of the list by municipality
  would put every monument "somewhere in the municipality": in Vienna or Innsbruck that is thousands of objects for
  a map area of a few square kilometres, and the section of the register of ADR 0184 says "in the rectangle around the map
  area", which would be wrong. A section "in the municipality" would need new texts in 21 languages; it is not worth it
  for a hint.
- **A hint instead, `permits-hint-monuments-at`**, with every Austrian map area, because the notes must not read as
  "no monuments". It says that these data do not show whether a monument lies in the map area and that the program has
  no source of the positions; that the BDA publishes the list by state, municipality and address, that the list gives no
  position and is not legally binding; that the protection is noted in the land register; that the destruction or the
  alteration of a protected monument needs the permit of the BDA; and that a person asks the regional office of the
  BDA (Landeskonservatorat) of the state early where the event puts up fixed structures, digs or changes the ground
  and buildings, walls or paths of historical value lie near. The hint cites the Denkmalschutzgesetz as a whole and no
  paragraph: the section number of the permit duty was not read in the text of the law. Like the other hints, it is not
  legal advice. The 19 languages beside English and German are drafted by machine and unreviewed (ADR 0175).
- **The hint comes without a finding.** The engine adds it when the sources of the country are asked, whether the
  other sources found something or not.

## Not built

- **The list as a source of names for a municipality** ("the municipality holds 142 monuments under protection"): a count
  of that size says little for a map area; revisit when a position or a narrower key (the cadastral municipality `KG` and
  the parcel numbers with the cadastre of the BEV) is in reach.
- **Vienna's archaeological areas** as a source of the Austrian register of archaeology: the national source is the
  BDA, and the layers of one city are not it.
- **Monument protection of movable objects**: not in the list and not a matter of a map.
