#include "pitch_shifter.h"

#include <algorithm>
#include <cmath>

namespace {

constexpr float pi = 3.14159265358979f;

// Below this much window laid at a place, the sound there is not divided
// by less, so a gap between pieces never blows up.
constexpr float least_weight = 0.25f;

// How long a piece is for sounds with no note: 5 ms.
constexpr float no_note_seconds = 0.005f;

}  // namespace

PitchShifter::PitchShifter(int sample_rate) {
    longest_cycle_ = static_cast<int>(std::ceil(sample_rate / lowest_hz));
    no_note_cycle_ = static_cast<int>(sample_rate * no_note_seconds);
    // A piece laid at a place reaches one cycle back and needs one cycle
    // ahead heard: two of the longest cycles, and a little to spare.
    latency_ = 2 * longest_cycle_ + 16;
    reset();
}

int PitchShifter::latency() const {
    return latency_;
}

void PitchShifter::reset() {
    heard_.fill(0.0f);
    laid_.fill(0.0f);
    weights_.fill(0.0f);
    newest_ = -1;
    marks_[0] = Mark{0, no_note_cycle_};
    mark_count_ = 1;
    next_piece_ = 0.0;
}

float PitchShifter::process(float sample, float cycle, float ratio) {
    newest_++;
    heard_[newest_ & room_mask] = sample;

    // A note too low or too high to move, or no note at all, passes
    // through: pieces of a fixed length laid where they were heard.
    int whole_cycle = static_cast<int>(std::lround(cycle));
    if (whole_cycle <= 1 || whole_cycle > longest_cycle_) {
        whole_cycle = 0;
        ratio = 1.0f;
    }
    ratio = std::clamp(ratio, 1.0f / most_ratio, most_ratio);

    add_marks(whole_cycle);
    lay_pieces(ratio);

    std::int64_t out_place = newest_ - latency_;
    if (out_place < 0) {
        return 0.0f;
    }
    int at = static_cast<int>(out_place & room_mask);
    float weight = std::max(weights_[at], least_weight);
    float out = laid_[at] / weight;
    laid_[at] = 0.0f;
    weights_[at] = 0.0f;
    return out;
}

void PitchShifter::add_marks(int cycle) {
    const Mark& last = marks_[(mark_count_ - 1) % mark_room];
    if (cycle == 0) {
        // No note: marks a fixed step apart.
        std::int64_t next = last.at + no_note_cycle_;
        if (next <= newest_) {
            marks_[mark_count_ % mark_room] = Mark{next, no_note_cycle_};
            mark_count_++;
        }
        return;
    }

    // A note: the next pulse is about one cycle after the last, at the
    // loudest sample within a quarter cycle of there, once all of that
    // stretch has been heard.
    std::int64_t guess = last.at + cycle;
    int reach = cycle / 4;
    if (guess + reach > newest_) {
        return;
    }
    std::int64_t best = guess;
    float loudest = heard_[guess & room_mask];
    for (std::int64_t place = guess - reach; place <= guess + reach; place++) {
        if (place <= last.at + cycle / 2) {
            continue;
        }
        float here = heard_[place & room_mask];
        if (here > loudest) {
            loudest = here;
            best = place;
        }
    }
    marks_[mark_count_ % mark_room] = Mark{best, cycle};
    mark_count_++;
}

const PitchShifter::Mark* PitchShifter::latest_mark_by(std::int64_t place) const {
    int oldest = std::max(0, mark_count_ - mark_room);
    for (int n = mark_count_ - 1; n >= oldest; n--) {
        const Mark& mark = marks_[n % mark_room];
        if (mark.at <= place) {
            return &mark;
        }
    }
    return nullptr;
}

void PitchShifter::lay_pieces(float ratio) {
    while (true) {
        std::int64_t place = static_cast<std::int64_t>(std::llround(next_piece_));
        const Mark* mark = latest_mark_by(place);
        if (mark == nullptr) {
            // Too far behind the marks kept: catch up to the oldest.
            next_piece_ = static_cast<double>(marks_[std::max(0, mark_count_ - mark_room) % mark_room].at);
            continue;
        }
        // The piece needs all its sound heard, and the place must be far
        // enough back that no newer mark could still come before it.
        if (mark->at + mark->cycle > newest_) {
            return;
        }
        if (place + longest_cycle_ / 2 > newest_) {
            return;
        }

        // A smooth window two cycles long, centred on the mark, laid
        // centred on the place.
        int half = mark->cycle;
        for (int i = -half + 1; i < half; i++) {
            float window = 0.5f * (1.0f + std::cos(pi * static_cast<float>(i) / static_cast<float>(half)));
            int to = static_cast<int>((place + i) & room_mask);
            laid_[to] += window * heard_[(mark->at + i) & room_mask];
            weights_[to] += window;
        }
        next_piece_ += static_cast<double>(half) / ratio;
    }
}
