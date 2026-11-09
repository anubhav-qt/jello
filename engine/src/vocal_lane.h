#pragma once

#include <atomic>
#include <cstdint>
#include <vector>

#include "autotune.h"
#include "capture.h"
#include "pitch_shifter.h"
#include "pitch_tracker.h"

// One recorded pass of a vocal: the raw voice, mono at the engine's rate.
// Made and freed on another thread; the audio thread only reads it.
struct Take {
    int id = -1;
    std::vector<float> samples;
};

// How a take plays: autotune's strength and speed, or raw.
struct TakeSound {
    float strength = 0.0f;
    float speed_ms = 0.0f;
    bool raw = false;
};

// The voice on the vocal track (docs/design.md#vocals-in-the-engine-approved-and-built-2026-11-06).
// The track's synth plays the typed melody as a quiet guide; the lane turns
// that guide down to its level and adds the voice on top, before the
// track's effects, so volume, pan, effects and sends all work on it. The
// voice comes live from the mic, bent by autotune, or from a kept take,
// bent again each time it plays, so nothing recorded is ever changed.
//
// Only the audio thread uses it, except the published values, so nothing
// in here locks, allocates or waits.
class VocalLane {
public:
    // How many samples a line-up keeps from the sweep's start: half a
    // second for the sound to come back, and the sweep itself.
    static int line_up_length(int sample_rate);

    // `live` is what the mic heard, in order; `sung` gets the raw voice
    // while recording, for the Rust core to keep.
    VocalLane(int sample_rate, CaptureRing& live, CaptureRing& sung);

    // Whether the mic's voice plays on the track now. Turning it on starts
    // from fresh, so old sound in `live` is skipped.
    void set_listening(bool listening);
    // Autotune for the live voice.
    void set_autotune(float strength, float speed_ms);
    // Hear the live voice raw instead of bent (it is always recorded raw).
    void set_hear_raw(bool raw);
    // Whether the live voice reaches the speakers. Off, it is still taken
    // from the mic, tracked and recorded, just not played: for devices too
    // slow to sing along with, where autotune waits for playback.
    void set_heard(bool heard);
    // The scale for both the live voice and takes (Autotune::set_scale).
    void set_scale(std::uint16_t notes);
    void set_tuning(float a4_hz);
    // How loud the guide melody plays, from 0 to 1.
    void set_guide_level(float level);

    // Starts or stops keeping the raw live voice in `sung`, from sample
    // `now` (the mixer's count).
    void start_recording(std::uint64_t now);
    void stop_recording();

    // Plays `take` from its sample `from`, as `sound` says, until its end
    // or stop_take. A take replaces the one playing.
    void play_take(const Take* take, std::int64_t from, const TakeSound& sound);
    void stop_take();

    // Plays a short sweep 50 ms after sample `now` and keeps what the mic
    // hears from the sweep's first sample on, for line_up_length samples.
    // Finding the sweep in it is left to the caller (the Rust core).
    void start_line_up(std::uint64_t now);

    // Turns the guide in `sound` (stereo, left and right taking turns) down
    // and adds the voice, for `frames` frames from mixer sample `now`.
    // `melody_hz` is the melody note sounding, 0 for none.
    void render(float* sound, int frames, std::uint64_t now, float melody_hz);

    // Published for other threads.
    // The mixer sample recording started on, or -1 while not recording.
    std::int64_t recording_from() const;
    // The live voice's pitch and its pitch after autotune, in Hz, 0 for none.
    float heard_hz() const;
    float tuned_hz() const;
    // The take playing, or -1.
    int take_in_use() const;
    // Whether the newest line-up has kept all it listens for. Once it has,
    // line_up_heard holds what the mic heard until the next line-up.
    bool line_up_done() const;
    const std::vector<float>& line_up_heard() const;
    // The sweep it plays, made once.
    const std::vector<float>& line_up_sound() const;

    // How late the bent voice comes out, in samples.
    int latency() const;

private:
    // The most samples rendered at once.
    static constexpr int most_frames = 4096;

    void take_live(float* into, int frames);
    float next_live(float sample, float melody_hz);
    float next_take(float melody_hz);
    float line_up_sweep(std::uint64_t now);
    void keep_for_line_up(float sample, std::uint64_t now);

    int sample_rate_;
    CaptureRing& live_;
    CaptureRing& sung_;

    bool listening_ = false;
    bool primed_ = false;  // enough live sound waits to play steadily
    bool hear_raw_ = false;
    bool heard_ = true;
    float guide_level_ = 0.3f;
    bool recording_ = false;

    PitchTracker live_tracker_;
    Autotune live_autotune_;
    PitchShifter live_shifter_;

    const Take* take_ = nullptr;
    std::int64_t take_place_ = 0;  // the take's sample heard next
    TakeSound take_sound_{};
    PitchTracker take_tracker_;
    Autotune take_autotune_;
    PitchShifter take_shifter_;

    // The line-up: the sweep, its first sample and what the mic heard.
    bool lining_up_ = false;
    std::uint64_t sweep_at_ = 0;
    std::vector<float> sweep_;
    std::vector<float> line_up_heard_;

    std::vector<float> heard_now_;  // this chunk's live sound

    std::atomic<std::int64_t> recording_from_{-1};
    std::atomic<float> heard_hz_{0.0f};
    std::atomic<float> tuned_hz_{0.0f};
    std::atomic<int> take_in_use_{-1};
    std::atomic<bool> line_up_done_{false};
};
