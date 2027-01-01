// SPDX-License-Identifier: AGPL-3.0-or-later

//! The tag keys freemapper writes on map objects and the fixed values of `freemapper:source`
//! (ADR 0328). The words the readers of a map compare against come from `freemapper-contract`; every
//! other source is the identifier of a data source.

pub use freemapper_contract::tags::{
    ORIENTATION_KEY, PAPER_KEY, ROLE_KEY, SOURCE_BASE, SOURCE_KEY, SOURCE_NORTH_LINES,
    SOURCE_PAPER_FRAME, SOURCE_SHEET,
};

pub const SOURCE_ID_KEY: &str = "freemapper:source_id";
pub const ALSO_KEY: &str = "freemapper:also";
pub const CURRENCY_KEY: &str = "freemapper:currency";
pub const CURRENCY_GUESSED_KEY: &str = "freemapper:currency_guessed";
pub const OSM_KEY: &str = "freemapper:osm";
pub const GENERALIZED_KEY: &str = "freemapper:generalized";
pub const ALKIS_KEY: &str = "freemapper:alkis";
pub const NUTZART_KEY: &str = "freemapper:nutzart";
pub const CROWN_KEY: &str = "freemapper:crown_m";
pub const DIRECTION_KEY: &str = "freemapper:direction";
pub const BAUM_KEY: &str = "freemapper:baum";
pub const HEIGHT_KEY: &str = "freemapper:height";
pub const SIZE_KEY: &str = "freemapper:size";
pub const LAYER_KEY: &str = "freemapper:layer";
pub const CUT_KEY: &str = "freemapper:cut";
pub const CUT_IDS_KEY: &str = "freemapper:cut_ids";
pub const CUT_CURRENCY_KEY: &str = "freemapper:cut_currency";
pub const CUT_CURRENCY_GUESSED_KEY: &str = "freemapper:cut_currency_guessed";
pub const GATE_FENCE_KEY: &str = "freemapper:gate-fence";
pub const NAME_KEY: &str = "freemapper:name";
pub const BOULDERS_KEY: &str = "freemapper:boulders";
pub const HIDDEN_KEY: &str = "freemapper:hidden";
pub const CONTROL_KEY: &str = "freemapper:control";
pub const BARRIER_NODES_KEY: &str = "freemapper:mtbo:barrier-nodes";
pub const MOVED_KEY: &str = "freemapper:moved";
pub const ROCK_SEEN_KEY: &str = "freemapper:rock-seen";
pub const TICKS_KEY: &str = "freemapper:ticks";
pub const LANDFORM_KEY: &str = "freemapper:landform";
pub const CANDIDATE_ONLY_KEY: &str = "freemapper:candidate-only";
pub const POINT_CLOUD_KEY: &str = "freemapper:point-cloud";
pub const JUNCTION_KEY: &str = "freemapper:junction";
pub const JUNCTION_ASIDE_KEY: &str = "freemapper:junction-aside";

pub const SOURCE_OSM: &str = "osm";
pub const SOURCE_GENERALIZATION: &str = "generalization";
pub const SOURCE_ALKIS: &str = "alkis";
pub const SOURCE_ALKIS_NUTZUNG: &str = "alkis-nutzung";

#[cfg(test)]
mod tests {
    use super::*;

    /// A map written today is read by the next version: the words stay.
    #[test]
    fn the_written_words_stay() {
        for (word, written) in [
            (SOURCE_KEY, "freemapper:source"),
            (SOURCE_ID_KEY, "freemapper:source_id"),
            (ALSO_KEY, "freemapper:also"),
            (CURRENCY_KEY, "freemapper:currency"),
            (CURRENCY_GUESSED_KEY, "freemapper:currency_guessed"),
            (OSM_KEY, "freemapper:osm"),
            (GENERALIZED_KEY, "freemapper:generalized"),
            (ALKIS_KEY, "freemapper:alkis"),
            (NUTZART_KEY, "freemapper:nutzart"),
            (CROWN_KEY, "freemapper:crown_m"),
            (DIRECTION_KEY, "freemapper:direction"),
            (BAUM_KEY, "freemapper:baum"),
            (HEIGHT_KEY, "freemapper:height"),
            (SIZE_KEY, "freemapper:size"),
            (LAYER_KEY, "freemapper:layer"),
            (CUT_KEY, "freemapper:cut"),
            (CUT_IDS_KEY, "freemapper:cut_ids"),
            (CUT_CURRENCY_KEY, "freemapper:cut_currency"),
            (CUT_CURRENCY_GUESSED_KEY, "freemapper:cut_currency_guessed"),
            (GATE_FENCE_KEY, "freemapper:gate-fence"),
            (NAME_KEY, "freemapper:name"),
            (BOULDERS_KEY, "freemapper:boulders"),
            (HIDDEN_KEY, "freemapper:hidden"),
            (CONTROL_KEY, "freemapper:control"),
            (BARRIER_NODES_KEY, "freemapper:mtbo:barrier-nodes"),
            (MOVED_KEY, "freemapper:moved"),
            (ROCK_SEEN_KEY, "freemapper:rock-seen"),
            (TICKS_KEY, "freemapper:ticks"),
            (LANDFORM_KEY, "freemapper:landform"),
            (CANDIDATE_ONLY_KEY, "freemapper:candidate-only"),
            (POINT_CLOUD_KEY, "freemapper:point-cloud"),
            (JUNCTION_KEY, "freemapper:junction"),
            (JUNCTION_ASIDE_KEY, "freemapper:junction-aside"),
            (SOURCE_OSM, "osm"),
            (SOURCE_GENERALIZATION, "generalization"),
            (SOURCE_ALKIS, "alkis"),
            (SOURCE_ALKIS_NUTZUNG, "alkis-nutzung"),
        ] {
            assert_eq!(word, written);
        }
    }
}
