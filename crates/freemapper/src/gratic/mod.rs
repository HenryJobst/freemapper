// SPDX-License-Identifier: AGPL-3.0-or-later

//! The `.gratic` file of a project, the map format of the editor gratic.app
//! (<https://gratic.app/partners#3-the-gratic-file>).

// Nothing calls into the module until the package is built from it.
#![cfg_attr(not(test), allow(dead_code))]

mod objects;
mod symbols;
