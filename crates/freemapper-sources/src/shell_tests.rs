// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use freemapper_adapter_api::error::FetchError;

const OUTLINE: &str = r#"{"type": "Feature",
    "properties": {"path": "europe/nowhere", "name": "Nowhere", "megabytes": 12.5},
    "geometry": {"type": "MultiPolygon",
        "coordinates": [[[[15.0, 50.0], [15.1, 50.0], [15.0, 50.1], [15.0, 50.0]]]]}}"#;

fn facts() -> RegionFacts {
    RegionFacts {
        id: "nowhere",
        provider: "nobody",
        names: Names {
            en: "Nowhere".into(),
            de: "Nirgendwo".into(),
            pl: None,
            cs: None,
            fr: None,
            it: None,
        },
        crs: Crs::Utm33,
        country: Country::No,
        cadastre_label: "OpenStreetMap",
        coverage: Coverage::Rasters,
        object_id_prefix: None,
        credit_short: Some("Nobody"),
        preview: None,
        osm_prefix: "xx_",
        revision: 3,
        verified: (2026, 12, 31),
    }
}

#[test]
fn a_shell_takes_the_extract_and_the_boundary_from_the_outline() {
    let shell = RegionShell::from_outline(facts(), OUTLINE, &["data.example"], &[]);
    assert_eq!(shell.info.id.as_str(), "nowhere");
    assert_eq!(shell.info.credit_short.as_deref(), Some("Nobody"));
    let osm = &shell.info.osm[0];
    assert_eq!(
        (osm.geofabrik_path.as_str(), osm.label.as_str()),
        ("europe/nowhere", "Nowhere")
    );
    assert_eq!((osm.prefix.as_str(), osm.megabytes), ("xx_", 12.5));
    assert_eq!(shell.declared.hosts, ["data.example"]);
    assert_eq!(shell.declared.revision, 3);
    assert_eq!(
        shell.declared.last_verified,
        chrono::NaiveDate::from_ymd_opt(2026, 12, 31)
    );
    assert_eq!(shell.boundary, crate::boundary::projected_text(OUTLINE));
}

#[test]
fn the_policy_of_a_shell_holds_its_hosts_and_the_allowed_ones() {
    let allowed = ["more.example".to_string(), "not a host".to_string()];
    let shell = RegionShell::from_outline(facts(), OUTLINE, &["data.example"], &allowed);
    assert!(shell.policy.check_url("https://data.example/a").is_ok());
    assert!(shell.policy.check_url("https://more.example/a").is_ok());
    let refused = shell
        .policy
        .check_url("https://other.example/a")
        .map_err(|e| shell.policy.refusal(e, None));
    assert!(
        matches!(&refused, Err(FetchError::HostNotNamed { .. })),
        "{refused:?}"
    );
}
