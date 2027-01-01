// SPDX-License-Identifier: AGPL-3.0-or-later

//! The symbol codes the program names, one constant each. The text behind a constant is the name
//! of its symbol in the symbol set files, and a test of the engine compares the two. The codes
//! are mostly those of ISSprOM 2019; `isom-aliases.toml` translates them for a forest map. Where
//! two norms use one code, the constant stands for the code and its text names one of the two.

macro_rules! codes {
    ($($name:ident = $code:literal, $symbol:literal;)+) => {
        $(#[doc = $symbol] pub const $name: &str = $code;)+
        /// Name of the constant, code and name of the symbol, for every constant.
        pub const ALL: &[(&str, &str, &str)] = &[$((stringify!($name), $code, $symbol)),+];
    };
}

codes! {
    CONTOUR = "101", "Contour";
    INDEX_CONTOUR = "102", "Index contour";
    EARTH_BANK = "104", "Earth bank";
    EARTH_BANK_VERY_HIGH = "104.1", "Earth bank, very high";
    SMALL_EARTH_WALL = "105", "Small earth wall";
    SMALL_KNOLL = "109", "Small knoll";
    ELONGATED_KNOLL = "110", "Small elongated knoll";
    SMALL_DEPRESSION = "111", "Small depression";
    PIT = "112", "Pit or hole";
    BROKEN_GROUND_DOT = "113.1", "Broken ground, single dot";
    BROKEN_GROUND_DOT_LARGE = "113.6", "Broken ground, single dot, enlarged";
    PROMINENT_LANDFORM = "115", "Prominent landform feature";
    IMPASSABLE_CLIFF = "201", "Impassable cliff";
    IMPASSABLE_CLIFF_TOP = "201.3", "Impassable cliff, top line";
    PASSABLE_ROCK_FACE = "202", "Passable rock face, small (rounded ends, no tags)";
    ROCKY_PIT = "203", "Rocky pit or cave (without a distinct entrance)";
    CAVE = "203.1", "Cave (with a distinct entrance)";
    FOREST_CAVE = "203.2", "Cave or rocky pit (with a distinct entrance)";
    BOULDER = "204", "Boulder";
    LARGE_BOULDER = "205", "Large boulder";
    GIGANTIC_BOULDER = "206", "Gigantic boulder or rock pillar";
    BOULDER_CLUSTER = "207", "Boulder cluster";
    BOULDER_FIELD = "208", "Boulder field";
    STONY_GROUND = "210", "Stony ground";
    SANDY_GROUND = "213", "Open sandy ground";
    BARE_ROCK = "214", "Bare rock";
    UNCROSSABLE_WATER = "301", "Uncrossable body of water (full colour)";
    UNCROSSABLE_WATER_FILL = "301.1", "Uncrossable body of water (full colour), fill";
    FOREST_WATER_BANK = "301.4", "Uncrossable body of water, bank line";
    WATER_BANK = "301.6", "Uncrossable body of water, bank line";
    CROSSABLE_WATER = "302", "Crossable body of water";
    CROSSABLE_WATERCOURSE = "304", "Crossable watercourse";
    SMALL_WATERCOURSE = "305", "Small crossable watercourse";
    MINOR_WATERCOURSE = "306", "Minor / seasonal watercourse";
    WELL_OR_FOUNTAIN = "311", "Small fountain or well";
    SPRING = "312", "Spring";
    WATER_FEATURE = "313", "Prominent water feature";
    HYDRANT = "321", "Hydrant";
    OPEN_LAND = "401", "Open land";
    OPEN_LAND_SCATTERED_TREES = "402", "Open land with scattered trees";
    ROUGH_OPEN_LAND = "403", "Rough open land";
    ROUGH_OPEN_LAND_SCATTERED_TREES = "404", "Rough open land with scattered trees";
    FOREST = "405", "Forest";
    SLOW_RUNNING = "406", "Vegetation: slow running";
    SLOW_RUNNING_GOOD_VISIBILITY = "407", "Vegetation: slow running, good visibility";
    WALK = "408", "Vegetation: walk";
    WALK_GOOD_VISIBILITY = "409", "Vegetation: walk, good visibility";
    DENSEST_VEGETATION = "410", "Impassable vegetation";
    HEDGE = "410.1", "Impassable vegetation, minimum width (hedge)";
    CULTIVATED_LAND = "412", "Cultivated land";
    ORCHARD = "413", "Orchard";
    VINEYARD = "414", "Vineyard or similar";
    VEGETATION_BOUNDARY = "416", "Distinct vegetation boundary";
    LARGE_TREE = "417", "Prominent large tree";
    SMALL_TREE = "418", "Prominent bush or small tree";
    PAVED_AREA_BORDERED = "501", "Paved area, light traffic, with border";
    PAVED_EDGE = "501.1", "Step or edge of paved area";
    PAVED_SCATTERED_TREES = "501.3", "Paved area with scattered trees";
    PAVED_AREA = "501.5", "Paved area, light traffic";
    PAVED_PATH_1_4M = "501.6", "Paved area, light traffic, footprint: 1.4 m";
    PAVED_PATH_2M = "501.7", "Paved area, light traffic, footprint: 2 m";
    PAVED_WAY_3M = "501.8", "Paved area, light traffic, footprint: 3 m";
    PAVED_WAY_4M = "501.9", "Paved area, light traffic, footprint: 4 m";
    HEAVY_TRAFFIC_BORDERED = "501.10", "Paved area, heavy traffic, with border";
    HEAVY_TRAFFIC = "501.11", "Paved area, heavy traffic";
    WIDE_ROAD = "502", "Wide road, minimum width";
    WIDE_ROAD_VARIANT = "502.1", "Wide road, 0.5 mm (from ISOM2000)";
    ROAD = "503", "Road";
    VEHICLE_TRACK = "504", "Vehicle track";
    FOOTPATH = "505", "Footpath";
    UNPAVED_PATH_1_4M = "505.1", "Unpaved footpath or track, footprint: 1.4 m";
    UNPAVED_TRACK_2M = "505.2", "Unpaved footpath or track, footprint: 2 m";
    SMALL_FOOTPATH = "506", "Small unpaved footpath or track";
    INDISTINCT_PATH = "507", "Less distinct small path";
    FOREST_RAILWAY = "509", "Railway";
    RAILWAY = "509.1", "Railway";
    TRAMWAY = "509.2", "Tramway";
    POWER_LINE = "510", "Power line, cableway or skilift";
    MAJOR_POWER_LINE = "511", "Major power line";
    FOREST_WALL = "513", "Wall";
    PASSABLE_WALL = "513.1", "Passable wall";
    RETAINED_WALL = "513.2", "Passable retained wall";
    IMPASSABLE_WALL = "515", "Impassable wall";
    FENCE = "516", "Passable fence or railing";
    IMPASSABLE_FENCE = "518", "Impassable fence or railing";
    NO_ENTRY_AREA = "520", "Area that shall not be entered";
    BUILDING = "521", "Building";
    BUILDING_MINIMUM = "521.1", "Building, minimum size";
    CANOPY = "522", "Canopy";
    HIGH_TOWER = "524", "High tower";
    SMALL_TOWER = "525", "Small tower";
    MONUMENT = "526", "Cairn, memorial, small monument or boundary stone";
    FODDER_RACK = "527", "Fodder rack";
    PROMINENT_LINE = "528", "Prominent line feature";
    IMPASSABLE_LINE = "529", "Prominent impassable line feature";
    PROMINENT_OBJECT = "531", "Prominent man-made feature – x";
    FOREST_STAIRWAY = "532", "Stairway";
    STAIRWAY_1_6M = "532.6", "Stairway, footprint: 1.6 m";
    STAIRWAY_2M = "532.7", "Stairway, footprint: 2 m";
    STAIRWAY_3M = "532.8", "Stairway, footprint: 3 m";
    STAIRWAY_4M = "532.9", "Stairway, footprint: 4 m";
    PLAYGROUND_EQUIPMENT = "541", "Playground equipment";
    TABLE = "542", "Table";
    BENCH = "543", "Bench, seat";
    POLE = "544", "Pole, small pylon";
    LAMPPOST = "545", "Lamppost";
    NORTH_LINE = "601", "Magnetic north line";
    OUT_OF_BOUNDS = "709", "Out-of-bounds area";
    TEMPORARY_CLOSED = "714", "Temporary construction or closed area";
    OBSTACLE_ACROSS_WAY = "717", "Obstacle across track, path or road";
    FORBIDDEN_TO_PASS = "718", "Forbidden to pass";
    DANGEROUS_SECTION = "719", "Dangerous section";
    WIDE_TRACK_FAST = "815", "Wide track, fast";
    NARROW_PATH_FAST = "816", "Narrow path, fast";
    WIDE_TRACK_MEDIUM = "817", "Wide track, medium";
    NARROW_PATH_MEDIUM = "818", "Narrow path, medium";
    WIDE_TRACK_SLOW = "819", "Wide track, slow";
    NARROW_PATH_SLOW = "820", "Narrow path, slow";
    WIDE_TRACK_VERY_SLOW = "821", "Wide track, very slow";
    NARROW_PATH_VERY_SLOW = "822", "Narrow path, very slow";
    TRACK_END = "823", "Track end point";
    RIDABLE_OPEN_LAND = "824", "Open land, permitted to ride";
    RIDABLE_ROUGH_OPEN_LAND = "826", "Rough open land, permitted to ride";
    RIDE_FAST = "827", "Narrow ride, permitted to ride: fast riding";
    RIDE_MEDIUM = "828", "Narrow ride, permitted to ride: medium riding";
    RIDE_SLOW = "829", "Narrow ride, permitted to ride: slow riding";
    RIDE_VERY_SLOW = "830", "Narrow ride, permitted to ride: very slow riding";
    ONE_WAY = "841", "One-way compulsory";
    WALKABLE_AREA = "990", "Walkable area (base fill)";
    MAP_TITLE = "991", "Map title";
    MAP_TEXT = "992", "Map text";
    MAP_SMALL_TEXT = "993", "Map small text";
    SCALE_BAR = "994", "Bar scale line";
    PAPER_FRAME = "995", "Paper frame";
    MTBO_PATH_TO_CHECK = "996", "MTBO path to check";
}

/// The common start of the codes 825.1 and 825.2, the forest that may be ridden; no symbol of its
/// own.
pub const FOREST_RIDING_FAMILY: &str = "825";
