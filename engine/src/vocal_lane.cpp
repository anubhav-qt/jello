#include "vocal_lane.h"

#include <algorithm>
#include <cmath>

namespace {

constexpr double pi = 3.14159265358979;

// How many live samples wait, beyond one chunk, so the mic and the
// speakers, two clocks that drift apart, never run dry: about 5 ms.
constexpr std::uint64_t cushion = 256;
// More than this much over the cushion and one sample is dropped a chunk;
// far more and the old sound is skipped at once.
constexpr std::uint64_t slack = 256;
constexpr std::uint64_t far_behind = 4096;

// The line-up sweep: 50 ms gliding from 500 Hz to 8 kHz at half of full
// scale, faded in and out over 5 ms, played 50 ms after asking. A sweep
// is easy to find by its shape even under room sound, where a click is
// not. The sound has half a second to come back.
constexpr float sweep_low_hz = 500.0f;
constexpr float sweep_high_hz = 8000.0f;
constexpr float sweep_seconds = 0.05f;
constexpr float sweep_fade_seconds = 0.005f;
constexpr float sweep_level = 0.5f;
constexpr float sweep_wait_seconds = 0.05f;
constexpr float line_up_listen_seconds = 0.5f;

int samples_in(float seconds, int sample_rate) {
    return static_cast<int>(seconds * static_cast<float>(sample_rate));
}

// The sweep, rising evenly in octaves, so each octave gets the same time.
std::vector<float> make_sweep(int sample_rate) {
    int length = samples_in(sweep_seconds, sample_rate);
    int fade = samples_in(sweep_fade_seconds, sample_rate);
    double rate = static_cast<double>(sample_rate);
    double spread = std::log(static_cast<double>(sweep_high_hz / sweep_low_hz));
    double seconds = static_cast<double>(length) / rate;
    std::vector<float> sweep(static_cast<std::size_t>(length), 0.0f);
    for (int n = 0; n < length; n++) {
        double time = static_cast<double>(n) / rate;
        double rise = std::exp(time * spread / seconds) - 1.0;
        double phase = 2.0 * pi * sweep_low_hz * seconds / spread * rise;
        float shape = 1.0f;
        if (n < fade) {
            shape = static_cast<float>(n) / static_cast<float>(fade);
        } else if (n >= length - fade) {
            shape = static_cast<float>(length - 1 - n) / static_cast<float>(fade);
        }
        sweep[static_cast<std::size_t>(n)] = sweep_level * shape * static_cast<float>(std::sin(phase));
    }
    return sweep;
}

}  // namespace

VocalLane::VocalLane(int sample_rate, CaptureRing& live, CaptureRing& sung)
    : sample_rate_(sample_rate),
      live_(live),
      sung_(sung),
      live_tracker_(sample_rate),
      live_autotune_(sample_rate),
      live_shifter_(sample_rate),
      take_tracker_(sample_rate),
      take_autotune_(sample_rate),
      take_shifter_(sample_rate),
      sweep_(make_sweep(sample_rate)),
      line_up_heard_(static_cast<std::size_t>(line_up_length(sample_rate)), 0.0f),
      heard_now_(most_frames, 0.0f) {}

int VocalLane::line_up_length(int sample_rate) {
    return samples_in(line_up_listen_seconds + sweep_seconds, sample_rate);
}

void VocalLane::set_listening(bool listening) {
    if (listening && !listening_) {
        primed_ = false;
        live_tracker_.reset();
        live_autotune_.reset();
        live_shifter_.reset();
    }
    listening_ = listening;
}

void VocalLane::set_autotune(float strength, float speed_ms) {
    live_autotune_.set(strength, speed_ms);
}

void VocalLane::set_hear_raw(bool raw) {
    hear_raw_ = raw;
}

void VocalLane::set_heard(bool heard) {
    heard_ = heard;
}

void VocalLane::set_scale(std::uint16_t notes) {
    live_autotune_.set_scale(notes);
    take_autotune_.set_scale(notes);
}

void VocalLane::set_tuning(float a4_hz) {
    live_autotune_.set_tuning(a4_hz);
    take_autotune_.set_tuning(a4_hz);
}

void VocalLane::set_guide_level(float level) {
    guide_level_ = std::clamp(level, 0.0f, 1.0f);
}

void VocalLane::start_recording(std::uint64_t now) {
    recording_ = true;
    recording_from_.store(static_cast<std::int64_t>(now));
}

void VocalLane::stop_recording() {
    recording_ = false;
    recording_from_.store(-1);
}

void VocalLane::play_take(const Take* take, std::int64_t from, const TakeSound& sound) {
    take_ = take;
    take_place_ = from;
    take_sound_ = sound;
    take_tracker_.reset();
    take_autotune_.reset();
    take_autotune_.set(sound.strength, sound.speed_ms);
    take_shifter_.reset();
    take_in_use_.store(take->id);

    // The shifter gives back what it heard `latency` samples ago, so it
    // hears the take that far ahead. Hearing the stretch before first lets
    // the take start bent from its very first sample.
    int latency = take_shifter_.latency();
    for (std::int64_t place = from - latency; place < from + latency; place++) {
        float sample = 0.0f;
        if (place >= 0 && place < static_cast<std::int64_t>(take->samples.size())) {
            sample = take->samples[static_cast<std::size_t>(place)];
        }
        take_tracker_.push(sample);
        float hz = take_tracker_.hz();
        float cycle = 0.0f;
        if (hz > 0.0f) {
            cycle = static_cast<float>(sample_rate_) / hz;
        }
        take_shifter_.process(sample, cycle, 1.0f);
    }
}

void VocalLane::stop_take() {
    take_ = nullptr;
    take_in_use_.store(-1);
}

void VocalLane::start_line_up(std::uint64_t now) {
    lining_up_ = true;
    sweep_at_ = now + static_cast<std::uint64_t>(samples_in(sweep_wait_seconds, sample_rate_));
    line_up_done_.store(false);
}

void VocalLane::render(float* sound, int frames, std::uint64_t now, float melody_hz) {
    for (int i = 0; i < 2 * frames; i++) {
        sound[i] *= guide_level_;
    }

    if (listening_) {
        take_live(heard_now_.data(), frames);
    } else {
        std::fill(heard_now_.begin(), heard_now_.begin() + frames, 0.0f);
    }

    for (int i = 0; i < frames; i++) {
        std::uint64_t at = now + static_cast<std::uint64_t>(i);
        float live = heard_now_[static_cast<std::size_t>(i)];
        if (lining_up_) {
            keep_for_line_up(live, at);
        }

        float voice = 0.0f;
        if (listening_) {
            // Always worked out, so the pitch read on screen keeps going.
            float bent = next_live(live, melody_hz);
            if (heard_) {
                voice += bent;
            }
        }
        if (take_ != nullptr) {
            voice += next_take(melody_hz);
        }
        voice += line_up_sweep(at);
        sound[2 * i] += voice;
        sound[2 * i + 1] += voice;
    }

    // Kept on the same samples as the song, silence included, so a take
    // lines up with the beat it was sung to.
    if (recording_) {
        sung_.write(heard_now_.data(), frames);
    }
}

void VocalLane::take_live(float* into, int frames) {
    std::uint64_t wanted = static_cast<std::uint64_t>(frames);
    std::uint64_t waiting = live_.waiting();

    // Far behind, after a pause or when listening starts: skip to fresh.
    if (waiting > wanted + cushion + far_behind) {
        std::uint64_t skip = waiting - wanted - cushion;
        while (skip > 0) {
            int step = static_cast<int>(std::min<std::uint64_t>(skip, most_frames));
            live_.read(into, step);
            skip -= static_cast<std::uint64_t>(step);
        }
        waiting = live_.waiting();
    }

    if (!primed_) {
        if (waiting < wanted + cushion) {
            std::fill(into, into + frames, 0.0f);
            return;
        }
        primed_ = true;
    }

    if (waiting < wanted) {
        // Ran dry: play what there is and wait for the cushion again.
        int got = live_.read(into, frames);
        std::fill(into + got, into + frames, 0.0f);
        primed_ = false;
        return;
    }

    std::uint64_t after = waiting - wanted;
    if (after < cushion / 2 && frames > 1) {
        // The mic runs slow: one sample is played twice.
        live_.read(into, frames - 1);
        into[frames - 1] = into[frames - 2];
        return;
    }
    live_.read(into, frames);
    if (after > cushion + slack) {
        // The mic runs fast: one sample is dropped, blended into the last.
        float extra = 0.0f;
        live_.read(&extra, 1);
        into[frames - 1] = 0.5f * (into[frames - 1] + extra);
    }
}

float VocalLane::next_live(float sample, float melody_hz) {
    live_tracker_.push(sample);
    float hz = live_tracker_.hz();
    float ratio = live_autotune_.next_ratio(hz, melody_hz);
    float cycle = 0.0f;
    if (hz > 0.0f) {
        cycle = static_cast<float>(sample_rate_) / hz;
    }
    float bent = live_shifter_.process(sample, cycle, ratio);

    heard_hz_.store(hz);
    tuned_hz_.store(hz * ratio);
    if (hear_raw_) {
        return sample;
    }
    return bent;
}

float VocalLane::next_take(float melody_hz) {
    const std::vector<float>& samples = take_->samples;
    std::int64_t length = static_cast<std::int64_t>(samples.size());
    if (take_place_ >= length) {
        stop_take();
        return 0.0f;
    }

    // Heard `latency` ahead, so what comes out is this place, bent. The
    // melody note is the one sounding now, a few ms behind what it hears.
    std::int64_t ahead = take_place_ + take_shifter_.latency();
    float heard = 0.0f;
    if (ahead >= 0 && ahead < length) {
        heard = samples[static_cast<std::size_t>(ahead)];
    }
    take_tracker_.push(heard);
    float hz = take_tracker_.hz();
    float ratio = take_autotune_.next_ratio(hz, melody_hz);
    float cycle = 0.0f;
    if (hz > 0.0f) {
        cycle = static_cast<float>(sample_rate_) / hz;
    }
    float bent = take_shifter_.process(heard, cycle, ratio);

    float raw = 0.0f;
    if (take_place_ >= 0) {
        raw = samples[static_cast<std::size_t>(take_place_)];
    }
    take_place_++;
    if (take_sound_.raw) {
        return raw;
    }
    return bent;
}

float VocalLane::line_up_sweep(std::uint64_t now) {
    if (!lining_up_) {
        return 0.0f;
    }
    if (now < sweep_at_) {
        return 0.0f;
    }
    std::uint64_t into = now - sweep_at_;
    if (into >= sweep_.size()) {
        return 0.0f;
    }
    return sweep_[static_cast<std::size_t>(into)];
}

void VocalLane::keep_for_line_up(float sample, std::uint64_t now) {
    if (now < sweep_at_) {
        return;
    }
    std::uint64_t into = now - sweep_at_;
    line_up_heard_[static_cast<std::size_t>(into)] = sample;
    if (into + 1 == line_up_heard_.size()) {
        lining_up_ = false;
        line_up_done_.store(true);
    }
}

std::int64_t VocalLane::recording_from() const {
    return recording_from_.load();
}

float VocalLane::heard_hz() const {
    return heard_hz_.load();
}

float VocalLane::tuned_hz() const {
    return tuned_hz_.load();
}

int VocalLane::take_in_use() const {
    return take_in_use_.load();
}

bool VocalLane::line_up_done() const {
    return line_up_done_.load();
}

const std::vector<float>& VocalLane::line_up_heard() const {
    return line_up_heard_;
}

const std::vector<float>& VocalLane::line_up_sound() const {
    return sweep_;
}

int VocalLane::latency() const {
    return live_shifter_.latency();
}
