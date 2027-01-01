// SPDX-License-Identifier: AGPL-3.0-or-later

//! Measures of the symbols as the norm draws them at 100 %, shared by the rules of the build.
//!
//! A rule that needs the width of a line or the size of a point symbol takes it from here, so
//! each measure of the norm is written down once.

use crate::measure::{PaperMm, SymbolMm, SymbolScale};
use freemapper_adapter_api::codes;

/// The gap between two line symbols of one colour (ISSprOM §3.3).
pub const LINE_GAP_MM: SymbolMm = SymbolMm(0.15);
/// The width of the impassable wall (515).
pub const WALL_MM: SymbolMm = SymbolMm(0.40);
/// The width of the line of the impassable fence (518); its ticks reach [`FENCE_TICK_MM`] from
/// the centre line.
pub const FENCE_MM: SymbolMm = SymbolMm(0.40);
pub const FENCE_TICK_MM: SymbolMm = SymbolMm(0.65);
/// The width of the hedge (410.1).
pub const HEDGE_MM: SymbolMm = SymbolMm(0.40);
/// The passable retained wall (513.2): the width of its line, how far its half dots reach from
/// the centre line, and its width with the half dots.
pub const RETAINED_WALL_LINE_MM: SymbolMm = SymbolMm(0.21);
pub const RETAINED_WALL_TICK_MM: SymbolMm = SymbolMm(0.30);
pub const RETAINED_WALL_MM: SymbolMm = SymbolMm(0.60);

/// The stairway footprints of ISSprOM (532.6 to 532.9) and the width of each, narrowest first.
/// ISOM has one stairway (532), its steps 0.4 mm wide like the narrowest footprint.
pub const STAIR_FOOTPRINTS_MM: [(&str, SymbolMm); 4] = [
    (codes::STAIRWAY_1_6M, SymbolMm(0.40)),
    (codes::STAIRWAY_2M, SymbolMm(0.50)),
    (codes::STAIRWAY_3M, SymbolMm(0.75)),
    (codes::STAIRWAY_4M, SymbolMm(1.00)),
];

/// The impassable cliff (201, ISOM 2017-2): the width of its line, and how far its tags reach from
/// the centre line as the bundled symbol draws them.
pub const CLIFF_MM: SymbolMm = SymbolMm(0.35);
pub const CLIFF_TICK_MM: SymbolMm = SymbolMm(0.575);

/// The point symbols the build emits and their size on paper at ISSprOM 1:4000 (mm): the larger
/// of the norm's outer measure and the drawn extent (the larger side of its box) of the bundled
/// symbol. `true`: a native
/// school symbol, whose size is already the school size and is not enlarged.
pub const POINT_SIZES_MM: [(&str, f64, bool); 18] = [
    // Rocky pit or cave: drawn 1.25.
    (codes::ROCKY_PIT, 1.25, false),
    // Cave with a distinct entrance (ISSprOM 203.1, ISOM 203.2).
    (codes::CAVE, 1.25, false),
    (codes::FOREST_CAVE, 1.25, false),
    // Large boulder: OM 0.9.
    (codes::LARGE_BOULDER, 0.90, false),
    // Small fountain or well: OM 0.9.
    (codes::WELL_OR_FOUNTAIN, 0.90, false),
    // Spring: OM 1.2 × 0.6, the longer side.
    (codes::SPRING, 1.20, false),
    // Prominent water feature: OM 1.2, drawn 1.45.
    (codes::WATER_FEATURE, 1.45, false),
    // Fodder rack: drawn 1.72.
    (codes::FODDER_RACK, 1.72, false),
    // Hydrant (school set).
    (codes::HYDRANT, 1.30, true),
    // Prominent large tree: the white mask of the 2022 errata (1.4), the bundled set draws 1.2.
    (codes::LARGE_TREE, 1.40, false),
    // Prominent bush or small tree.
    (codes::SMALL_TREE, 0.80, false),
    // High tower: OM 2.1, drawn 2.35.
    (codes::HIGH_TOWER, 2.35, false),
    // Small tower: OM 1.5, drawn 1.72.
    (codes::SMALL_TOWER, 1.72, false),
    // Cairn, memorial or small monument: OM 1.0.
    (codes::MONUMENT, 1.00, false),
    // Prominent man-made feature – x: OM 1.2, drawn 1.264.
    (codes::PROMINENT_OBJECT, 1.27, false),
    // Table, pole or small pylon, lamppost (school set).
    (codes::TABLE, 1.72, true),
    (codes::POLE, 1.10, true),
    (codes::LAMPPOST, 1.40, true),
];

/// The size of the point symbol `code` on the sheet of a map at `scale`: [`POINT_SIZES_MM`]
/// enlarged like the symbols (§3.1), the native school symbols as they are.
pub fn point_size_mm(code: &str, scale: SymbolScale) -> Option<PaperMm> {
    let &(_, size, native) = POINT_SIZES_MM.iter().find(|(c, _, _)| *c == code)?;
    Some(if native {
        PaperMm(size)
    } else {
        SymbolMm(size).on_paper(scale)
    })
}
