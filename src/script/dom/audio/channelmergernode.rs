/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use js::rust::HandleObject;
use satellite_macros::dom_struct;

use crate::media::audio::audio_node::AudioNodeInit;
use crate::media::audio::channel_node::ChannelNodeOptions;
use crate::media::audio::graph::NodeId;
use crate::script::conversions::Convert;
use crate::script::dom::audio::audionode::{AudioNode, AudioNodeOptionsHelper, MAX_CHANNEL_COUNT};
use crate::script::dom::audio::baseaudiocontext::BaseAudioContext;
use crate::script::dom::audionode::UnwrappedAudioNodeOptions;
use crate::script::dom::bindings::codegen::Bindings::AudioNodeBinding::{
    ChannelCountMode, ChannelInterpretation,
};
use crate::script::dom::bindings::codegen::Bindings::ChannelMergerNodeBinding::{
    ChannelMergerNodeMethods, ChannelMergerOptions,
};
use crate::script::dom::bindings::error::{Error, Fallible};
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::window::Window;
use crate::script_bindings::reflector::reflect_dom_object_with_proto;

#[dom_struct]
pub(crate) struct ChannelMergerNode {
    node: AudioNode,
}

impl ChannelMergerNode {
    fn new_inherited(
        node_id: Option<NodeId>,
        context: &BaseAudioContext,
        node_options: UnwrappedAudioNodeOptions,
        number_of_inputs: u32,
    ) -> Self {
        ChannelMergerNode {
            node: AudioNode::new_inherited(
                node_id,
                context,
                node_options,
                number_of_inputs, // inputs
                1,                // outputs
            ),
        }
    }
}

impl ChannelMergerNodeMethods<crate::script::DomTypeHolder> for ChannelMergerNode {
    /// <https://webaudio.github.io/web-audio-api/#dom-channelmergernode-channelmergernode>
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        context: &BaseAudioContext,
        options: &ChannelMergerOptions,
    ) -> Fallible<DomRoot<ChannelMergerNode>> {
        let node_options = options.parent.unwrap_or(
            1,
            ChannelCountMode::Explicit,
            ChannelInterpretation::Speakers,
        );

        if AudioNode::channel_count_check(node_options.count) {
            return Err(Error::NotSupported(Some(String::from(
                "Channel count not supported",
            ))));
        }

        if node_options.count != 1 || node_options.mode != ChannelCountMode::Explicit {
            return Err(Error::InvalidState(Some(
                "Invalid channel options for ChannelMergerNode".into(),
            )));
        }

        if options.numberOfInputs < 1 || options.numberOfInputs > MAX_CHANNEL_COUNT {
            return Err(Error::IndexSize(Some(
                "numberOfInputs is out of range".into(),
            )));
        }

        let audio_node_init = AudioNodeInit::ChannelMergerNode(options.convert());
        let node_id =
            AudioNode::generate_audio_node_id(cx, &node_options, audio_node_init, context);

        Ok(reflect_dom_object_with_proto(
            cx,
            Box::new(ChannelMergerNode::new_inherited(
                node_id,
                context,
                node_options,
                options.numberOfInputs, // inputs
            )),
            window,
            proto,
        ))
    }
}

impl Convert<ChannelNodeOptions> for ChannelMergerOptions {
    fn convert(self) -> ChannelNodeOptions {
        ChannelNodeOptions {
            channels: self.numberOfInputs as u8,
        }
    }
}
