/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![deny(unsafe_code)]

use crossbeam_channel::Sender;
use euclid::default::Size2D;

use crate::canvas_traits::canvas::CanvasId;
use crate::profile_traits::mem::ReportsChan;

pub mod canvas;
#[macro_use]
pub mod webgl;

pub enum ConstellationCanvasMsg {
    Create {
        sender: Sender<Option<CanvasId>>,
        size: Size2D<u64>,
    },
    CollectMemoryReport(ReportsChan),
    Exit(Sender<()>),
}

#[doc(hidden)]
#[allow(unused_imports)]
pub use crate::gl_enums;
