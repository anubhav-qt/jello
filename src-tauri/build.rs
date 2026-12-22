// Runs before the Rust core compiles: builds the C++ engine and links it in,
// then does Tauri's own build step.

fn main() {
    build_engine();
    tauri_build::build();
}

fn build_engine() {
    // With the feature `silent` miniaudio knows only its null device, so
    // Jello can make no sound and open no mic (src/headless.rs).
    let silent = std::env::var("CARGO_FEATURE_SILENT").is_ok();
    let mut engine = cc::Build::new();
    if silent {
        engine.define("MA_ENABLE_ONLY_SPECIFIC_BACKENDS", None);
        engine.define("MA_ENABLE_NULL", None);
    }
    engine
        .cpp(true)
        .std("c++17")
        .include("../engine/include")
        .include("../engine/third_party")
        .file("../engine/src/engine.cpp")
        .file("../engine/src/envelope.cpp")
        .file("../engine/src/filter.cpp")
        .file("../engine/src/wave.cpp")
        .file("../engine/src/oscillator.cpp")
        .file("../engine/src/noise.cpp")
        .file("../engine/src/lfo.cpp")
        .file("../engine/src/routing.cpp")
        .file("../engine/src/plucked_string.cpp")
        .file("../engine/src/flute_tube.cpp")
        .file("../engine/src/sample_set.cpp")
        .file("../engine/src/voice.cpp")
        .file("../engine/src/drum_kit.cpp")
        .file("../engine/src/release_sounds.cpp")
        .file("../engine/src/synth.cpp")
        .file("../engine/src/tracks.cpp")
        .file("../engine/src/mixer.cpp")
        .file("../engine/src/limiter.cpp")
        .file("../engine/src/meter.cpp")
        .file("../engine/src/chain.cpp")
        .file("../engine/src/effect.cpp")
        .file("../engine/src/biquad.cpp")
        .file("../engine/src/eq.cpp")
        .file("../engine/src/filter_effect.cpp")
        .file("../engine/src/amp.cpp")
        .file("../engine/src/saturation.cpp")
        .file("../engine/src/listener.cpp")
        .file("../engine/src/compressor.cpp")
        .file("../engine/src/gate.cpp")
        .file("../engine/src/volume_shaper.cpp")
        .file("../engine/src/delay_line.cpp")
        .file("../engine/src/chorus.cpp")
        .file("../engine/src/delay.cpp")
        .file("../engine/src/reverb.cpp")
        .file("../engine/src/swing.cpp")
        .file("../engine/src/phaser.cpp")
        .file("../engine/src/flanger.cpp")
        .file("../engine/src/clock.cpp")
        .file("../engine/src/click.cpp")
        .file("../engine/src/looper.cpp")
        .file("../engine/src/loop_plan.cpp")
        .file("../engine/src/song_player.cpp")
        .file("../engine/src/sequencer.cpp")
        .file("../engine/src/conductor.cpp")
        .file("../engine/src/capture.cpp")
        .file("../engine/src/pitch_tracker.cpp")
        .file("../engine/src/pitch_shifter.cpp")
        .file("../engine/src/autotune.cpp")
        .file("../engine/src/vocal_lane.cpp")
        .file("../engine/src/miniaudio.cpp")
        .compile("jello_engine");

    // Build the engine again whenever any of its files change.
    println!("cargo:rerun-if-changed=../engine");

    // On macOS, miniaudio talks to the speakers through Apple's audio
    // frameworks (see engine/src/miniaudio_settings.h). Windows needs nothing.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    if target_os == "macos" && !silent {
        println!("cargo:rustc-link-lib=framework=CoreFoundation");
        println!("cargo:rustc-link-lib=framework=CoreAudio");
        println!("cargo:rustc-link-lib=framework=AudioToolbox");
    }
}
