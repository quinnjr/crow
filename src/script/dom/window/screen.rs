/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::base::generic_channel;
use crate::embedder_traits::{EmbedderMsg, ScreenMetrics};
use crate::script::dom::bindings::codegen::Bindings::ScreenBinding::ScreenMethods;
use crate::script::dom::bindings::num::Finite;
use crate::script::dom::bindings::root::{Dom, DomRoot};
use crate::script::dom::window::Window;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

#[dom_struct]
pub(crate) struct Screen {
    reflector_: Reflector,
    window: Dom<Window>,
}

impl Screen {
    fn new_inherited(window: &Window) -> Screen {
        Screen {
            reflector_: Reflector::new(),
            window: Dom::from_ref(window),
        }
    }

    pub(crate) fn new(cx: &mut JSContext, window: &Window) -> DomRoot<Screen> {
        reflect_dom_object(cx, Box::new(Screen::new_inherited(window)), window)
    }

    /// Retrives [`ScreenMetrics`] from the embedder.
    fn screen_metrics(&self) -> ScreenMetrics {
        let (sender, receiver) = generic_channel::channel().expect("Failed to create IPC channel!");

        self.window.send_to_embedder(EmbedderMsg::GetScreenMetrics(
            self.window.webview_id(),
            sender,
        ));

        receiver.recv().unwrap_or_default()
    }
}

impl ScreenMethods<crate::script::DomTypeHolder> for Screen {
    /// <https://drafts.csswg.org/cssom-view/#dom-screen-availwidth>
    fn AvailWidth(&self) -> Finite<f64> {
        Finite::wrap(self.screen_metrics().available_size.width as f64)
    }

    /// <https://drafts.csswg.org/cssom-view/#dom-screen-availheight>
    fn AvailHeight(&self) -> Finite<f64> {
        Finite::wrap(self.screen_metrics().available_size.height as f64)
    }

    /// <https://drafts.csswg.org/cssom-view/#dom-screen-width>
    fn Width(&self) -> Finite<f64> {
        Finite::wrap(self.screen_metrics().screen_size.width as f64)
    }

    /// <https://drafts.csswg.org/cssom-view/#dom-screen-height>
    fn Height(&self) -> Finite<f64> {
        Finite::wrap(self.screen_metrics().screen_size.height as f64)
    }

    /// <https://drafts.csswg.org/cssom-view/#dom-screen-colordepth>
    fn ColorDepth(&self) -> u32 {
        24
    }

    /// <https://drafts.csswg.org/cssom-view/#dom-screen-pixeldepth>
    fn PixelDepth(&self) -> u32 {
        24
    }
}
