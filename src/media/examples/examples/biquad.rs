/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;
use std::{thread, time};

use satellite::media::audio::audio_node::{
    AudioNodeInit, AudioNodeMessage, AudioScheduledSourceNodeMessage,
};
use satellite::media::audio::biquad_filter_node::{
    BiquadFilterNodeMessage, BiquadFilterNodeOptions, FilterType,
};
use satellite::media::audio::oscillator_node::OscillatorNodeOptions;
use satellite::media::audio::param::{ParamType, RampKind, UserAutomationEvent};
use satellite::media::{ClientContextId, ServoMedia};

fn run_example(servo_media: Arc<ServoMedia>) {
    let context = servo_media
        .create_audio_context(&ClientContextId::build(1, 1), Default::default())
        .unwrap();
    let context = context.lock().unwrap();
    let dest = context.dest_node();
    let mut options = OscillatorNodeOptions {
        freq: 100.,
        ..Default::default()
    };
    let osc1 = context
        .create_node(
            AudioNodeInit::OscillatorNode(options.clone()),
            Default::default(),
        )
        .expect("Failed to create oscillator node");
    options.freq = 800.;
    let osc2 = context
        .create_node(
            AudioNodeInit::OscillatorNode(options.clone()),
            Default::default(),
        )
        .expect("Failed to create oscillator node");
    let options = BiquadFilterNodeOptions {
        frequency: 50.,
        filter: FilterType::LowPass,
        ..Default::default()
    };
    let biquad = context
        .create_node(AudioNodeInit::BiquadFilterNode(options), Default::default())
        .expect("Failed to create biquad filter node");
    context.connect_ports(osc1.output(0), biquad.input(0));
    context.connect_ports(osc2.output(0), biquad.input(0));
    context.connect_ports(biquad.output(0), dest.input(0));
    let _ = context.resume();
    context.message_node(
        osc1,
        AudioNodeMessage::AudioScheduledSourceNode(AudioScheduledSourceNodeMessage::Start(0.)),
    );
    context.message_node(
        osc2,
        AudioNodeMessage::AudioScheduledSourceNode(AudioScheduledSourceNodeMessage::Start(0.)),
    );
    context.message_node(
        biquad,
        AudioNodeMessage::SetParam(
            ParamType::Frequency,
            UserAutomationEvent::RampToValueAtTime(RampKind::Linear, 1000., 2.),
        ),
    );

    thread::sleep(time::Duration::from_millis(2200));
    context.message_node(
        biquad,
        AudioNodeMessage::BiquadFilterNode(BiquadFilterNodeMessage::SetFilterType(
            FilterType::BandPass,
        )),
    );

    thread::sleep(time::Duration::from_millis(1000));
}

fn main() {
    ServoMedia::init::<satellite::media_auto::Backend>();
    let servo_media = ServoMedia::get();
    run_example(servo_media);
}
