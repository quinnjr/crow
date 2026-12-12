/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use js::rust::HandleObject;
use satellite_macros::dom_struct;

use crate::media::audio::audio_node::AudioNodeInit;
use crate::media::audio::graph::NodeId;
use crate::script::dom::audio::audiocontext::AudioContext;
use crate::script::dom::audio::audionode::AudioNode;
use crate::script::dom::audio::baseaudiocontext::BaseAudioContext;
use crate::script::dom::audionode::UnwrappedAudioNodeOptions;
use crate::script::dom::bindings::codegen::Bindings::MediaStreamTrackAudioSourceNodeBinding::{
    MediaStreamTrackAudioSourceNodeMethods, MediaStreamTrackAudioSourceOptions,
};
use crate::script::dom::bindings::error::{Error, Fallible};
use crate::script::dom::bindings::inheritance::Castable;
use crate::script::dom::bindings::root::{Dom, DomRoot};
use crate::script::dom::mediastreamtrack::MediaStreamTrack;
use crate::script::dom::window::Window;
use crate::script_bindings::reflector::reflect_dom_object_with_proto;

#[dom_struct]
pub(crate) struct MediaStreamTrackAudioSourceNode {
    node: AudioNode,
    track: Dom<MediaStreamTrack>,
}

impl MediaStreamTrackAudioSourceNode {
    fn new_inherited(
        node_id: Option<NodeId>,
        context: &BaseAudioContext,
        node_options: UnwrappedAudioNodeOptions,
        track: &MediaStreamTrack,
    ) -> Self {
        MediaStreamTrackAudioSourceNode {
            node: AudioNode::new_inherited(
                node_id,
                context,
                node_options,
                0, // inputs
                1, // outputs
            ),
            track: Dom::from_ref(track),
        }
    }
}

impl MediaStreamTrackAudioSourceNodeMethods<crate::script::DomTypeHolder>
    for MediaStreamTrackAudioSourceNode
{
    /// <https://webaudio.github.io/web-audio-api/#dom-mediastreamtrackaudiosourcenode-mediastreamtrackaudiosourcenode>
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        context: &AudioContext,
        options: &MediaStreamTrackAudioSourceOptions,
    ) -> Fallible<DomRoot<MediaStreamTrackAudioSourceNode>> {
        let node_options: UnwrappedAudioNodeOptions = Default::default();
        if AudioNode::channel_count_check(node_options.count) {
            return Err(Error::NotSupported(Some(String::from(
                "Channel count not supported",
            ))));
        }
        let audio_node_init = AudioNodeInit::MediaStreamSourceNode(options.mediaStreamTrack.id());
        let node_id =
            AudioNode::generate_audio_node_id(cx, &node_options, audio_node_init, context.upcast());
        Ok(reflect_dom_object_with_proto(
            cx,
            Box::new(MediaStreamTrackAudioSourceNode::new_inherited(
                node_id,
                context.upcast(),
                node_options,
                &options.mediaStreamTrack,
            )),
            window,
            proto,
        ))
    }
}
