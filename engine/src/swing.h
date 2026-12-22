#pragma once

#include "filter.h"

// A slow swing up and down, once a turn, that moves an effect: at a speed
// in Hz, or once a cycle of beats, on the beat. The chorus, the flanger and
// the phaser each have one. Changes glide or crossfade, so nothing jumps.
class Swing {
public:
    Swing(int sample_rate, double speed_hz, double cycle_beats);

    void set_speed(double hz);
    void set_cycle(double beats);
    void set_on_beat(bool on_beat);

    double speed() const;
    double cycle() const;
    bool is_on_beat() const;

    // Jumps straight to the values set, with nothing left to glide.
    void settle();

    // Moves on one sample, which plays `beat` beats after the beat started.
    void next(double beat);

    // How far the swing is now, from -1 to 1, for something that swings
    // `offset` of a turn ahead.
    double at(double offset) const;

private:
    int sample_rate_;
    double speed_hz_;
    double cycle_;
    double leaving_cycle_;
    bool on_beat_ = false;

    Glide heard_speed_hz_;
    // How much the swing follows the beat rather than the speed, and the new
    // cycle rather than the one it is leaving, both crossfading.
    Glide heard_on_beat_;
    Glide heard_cycle_;

    // Where the swing is, as a share of a turn: at the speed, on the beat,
    // and on the cycle being left. Then how much of each is heard.
    double turn_ = 0.0;
    double beat_turn_ = 0.0;
    double leaving_turn_ = 0.0;
    double beat_share_ = 0.0;
    double cycle_share_ = 1.0;
};
