// SPDX-License-Identifier: AGPL-3.0-or-later

//! The addresses an adapter asks, as the service check reads them (ADR 0344).

/// What a service at an address is, which says how to ask it whether it is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointKind {
    /// A map service, asked for its capabilities.
    Wms,
    /// A coverage service, asked for its capabilities.
    Wcs,
    /// A feature service, asked for its capabilities.
    Wfs,
    /// A layer of an ArcGIS service, asked for its description; a `/query` at the end is left
    /// out.
    ArcGisLayer,
    /// An API, asked for the address as it is.
    Api,
    /// A folder of files, which most servers do not list.
    Folder,
}

/// One address of an adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Endpoint {
    /// What the address is (`permits.natura2000`).
    pub name: &'static str,
    /// An `https` address without a query.
    pub url: &'static str,
    pub kind: EndpointKind,
}
