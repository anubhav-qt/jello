#pragma once

#include <cstdint>

#include "biquad.h"
#include "noise.h"

// A blown flute (docs/design.md#flute): the flute oscillator kind. A delay
// line one period long is the tube, and one half a period long is the jet of
// air across the mouth hole. The jet is bent by the hole's edge and fed back
// into the tube, which is what makes the tube sing, so no recording is needed.
// Breath pressure drives it, with breath noise, a slow drift and a breathing
// vibrato on top, so it never sounds like one plain wave.

// The slowest and fastest its vibrato can go, in Hz.
constexpr float flute_slowest_vibrato_hz = 3.0f;
constexpr float flute_fastest_vibrato_hz = 8.0f;

// How a flute sounds, each the song's own to change.
struct FluteSettings {
    // How much air noise rides on the tone, from 0 (none at all) to 1 (very
    // airy).
    float breath = 0.0f;
    // How bright the tube is, from 0 (dark, wooden) to 1 (bright, metal).
    float tone = 0.5f;
    // How slow a fresh note's start is, from 0 (clean and quick) to 1 (a
    // long "chiff" before the tone), breathy only as far as the breath is.
    float chiff = 0.5f;
    // How deep the breathing vibrato is, from 0 (straight) to 1 (wide).
    float vibrato = 0.4f;
    // How fast it is, from flute_slowest_vibrato_hz to flute_fastest_vibrato_hz.
    float vibrato_hz = 5.0f;
};

class FluteTube {
public:
    // How many samples of memory one flute needs at `sample_rate`: the tube
    // and the jet, each a power of two long.
    static int memory_size(int sample_rate);

    // Gives the flute its `memory`, memory_size samples long. It is never
    // freed or moved by the flute.
    void attach(float* memory, int size, int sample_rate);

    // Starts blowing a fresh, tongued note, stopping what it was playing.
    // `cycle_step` is how far one sample moves through a cycle, hz over the
    // sample rate. `firmness` from 0 to 1 is how firmly it is blown: less is
    // airier and thinner, like a real flute's open note. `press_number` and
    // `place` give it its own noise, so no two notes are alike.
    void blow(double cycle_step, double firmness, const FluteSettings& settings, std::uint64_t press_number,
              std::uint64_t place);

    // Changes how firmly it is blown without starting again, for a slur onto
    // a note that needs another firmness.
    void set_firmness(double firmness);

    // Stops blowing: the breath falls away and the tube quiets with it.
    void stop();

    // How high it is right now, about -1 to 1.
    double height() const;

    // Moves one sample on, at this pitch.
    void advance(double cycle_step);

private:
    // A delay line, read between samples.
    struct Line {
        float* memory = nullptr;
        int mask = 0;
        int write = 0;

        void clear(int size);
        void push(double value);
        double read_back(double back) const;
    };

    // Takes off slow drift from the middle line, so nothing builds up.
    struct Blocker {
        double in = 0.0;
        double out = 0.0;

        double next(double value);
    };

    // Works out the tube's and the jet's lengths for this pitch, in samples,
    // with the delay the end filter adds taken back.
    void set_lengths(double cycle_step);

    // Sets the tone's cut above the note for this pitch.
    void set_tone_filter(double cycle_step);

    // Moves the breath, the vibrato and the drift one sample on, and gives
    // the pressure blown into the jet this sample.
    double next_pressure();

    Line tube_;
    Line jet_;
    int line_size_ = 0;
    int sample_rate_ = 48000;
    bool attached_ = false;

    FluteSettings settings_{};
    Noise noise_;
    Noise drift_noise_;

    // The breath: how firmly it is meant to blow, where the pressure is now,
    // and how fast it rises and falls each sample.
    double firmness_ = 1.0;
    double pressure_ = 0.0;
    double rise_ = 0.0;
    double fall_ = 0.0;
    bool blowing_ = false;

    // How many samples since the note was tongued, for the chiff and the
    // vibrato's fade in.
    std::uint64_t age_ = 0;

    // The vibrato's place in its cycle, and two slow random drifts: one for
    // the breath, one for the pitch.
    double vibrato_phase_ = 0.0;
    double breath_drift_ = 0.0;
    double pitch_drift_ = 0.0;

    // The tube's end: a filter that takes off its top, how much it keeps,
    // and a blocker for slow drift off the middle line. What is heard has a
    // blocker of its own.
    double end_pole_ = 0.5;
    double end_last_ = 0.0;
    Blocker tube_blocker_;
    Blocker heard_blocker_;

    // The tube's and the jet's lengths are worked out again only when the
    // pitch moves.
    double last_step_ = 0.0;
    double length_ = 0.0;
    double jet_length_ = 0.0;

    // The tone heard: a cut tone_multiple_ times above the note, set again
    // only when the note moves.
    double tone_multiple_ = 1.5;
    double filtered_step_ = 0.0;
    Biquad tone_filter_;

    // The hiss of air that is heard beside the tone, softened.
    double hiss_ = 0.0;

    double height_ = 0.0;
};
