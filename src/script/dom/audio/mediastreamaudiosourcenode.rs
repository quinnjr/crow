/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use js::rust::HandleObject;
use satellite_macros::dom_struct;

use crate::media::audio::audio_node::AudioNodeInit;
use crate::media::audio::graph::NodeId;
use crate::media::streams::MediaStreamType;
use crate::script::dom::audio::audiocontext::AudioContext;
use crate::script::dom::audio::audionode::AudioNode;
use crate::script::dom::audio::baseaudiocontext::BaseAudioContext;
use crate::script::dom::audionode::UnwrappedAudioNodeOptions;
use crate::script::dom::bindings::codegen::Bindings::MediaStreamAudioSourceNodeBinding::{
    MediaStreamAudioSourceNodeMethods, MediaStreamAudioSourceOptions,
};
use crate::script::dom::bindings::error::{Error, Fallible};
use crate::script::dom::bindings::inheritance::Castable;
use crate::script::dom::bindings::root::{Dom, DomRoot};
use crate::script::dom::mediastream::MediaStream;
use crate::script::dom::window::Window;
use crate::script_bindings::reflector::reflect_dom_object_with_proto;

#[dom_struct]
pub(crate) struct MediaStreamAudioSourceNode {
    node: AudioNode,
    stream: Dom<MediaStream>,
}

impl MediaStreamAudioSourceNode {
    fn new_inherited(
        node_id: Option<NodeId>,
        context: &BaseAudioContext,
        node_options: UnwrappedAudioNodeOptions,
        stream: &MediaStream,
    ) -> Self {
        MediaStreamAudioSourceNode {
            node: AudioNode::new_inherited(
                node_id,
                context,
                node_options,
                0, // inputs
                1, // outputs
            ),
            stream: Dom::from_ref(stream),
        }
    }
}

impl MediaStreamAudioSourceNodeMethods<crate::script::DomTypeHolder>
    for MediaStreamAudioSourceNode
{
    /// <https://webaudio.github.io/web-audio-api/#dom-mediastreamaudiosourcenode-mediastreamaudiosourcenode>
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        context: &AudioContext,
        options: &MediaStreamAudioSourceOptions,
    ) -> Fallible<DomRoot<MediaStreamAudioSourceNode>> {
        let node_options: UnwrappedAudioNodeOptions = Default::default();
        if AudioNode::channel_count_check(node_options.count) {
            return Err(Error::NotSupported(Some(String::from(
                "Channel count not supported",
            ))));
        }
        let track = options
            .mediaStream
            .get_tracks()
            .iter()
            .find(|t| t.ty() == MediaStreamType::Audio)
            .ok_or(Error::InvalidState(Some(
                "MediaStream has no audio track".into(),
            )))?
            .id();
        let audio_node_init = AudioNodeInit::MediaStreamSourceNode(track);
        let node_id =
            AudioNode::generate_audio_node_id(cx, &node_options, audio_node_init, context.upcast());
        Ok(reflect_dom_object_with_proto(
            cx,
            Box::new(MediaStreamAudioSourceNode::new_inherited(
                node_id,
                context.upcast(),
                node_options,
                &options.mediaStream,
            )),
            window,
            proto,
        ))
    }

    /// <https://webaudio.github.io/web-audio-api/#dom-MediaStreamAudioSourceNode-stream>
    fn MediaStream(&self) -> DomRoot<MediaStream> {
        DomRoot::from_ref(&self.stream)
    }
}
