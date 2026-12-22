#include "voice.h"

#include "release_sounds.h"

#include <algorithm>
#include <cmath>

namespace {

// How loud one voice is. With it, a 4-note chord is about as loud as the
// step 1 test tone. Chosen by ear in slice 5.
constexpr float voice_level = 0.35f;

// How long a voice's volume takes to ease from silent to full, or back. A
// starting value, to be tuned by ear.
constexpr int volume_ease_ms = 10;

// How long a gap takes to shrink away, the same as a new song's loudness
// attack. Short enough that the new note takes over at once, long enough not
// to click. Part of how a voice takes over without a click, not of how a
// song sounds, so it stays the same for every song.
constexpr int gap_ms = 5;

// How far apart the copies start in their cycles when the engine starts:
// the golden ratio's share of a cycle. Steps of it, wrapped back into one
// cycle, never land close together, so the copies never start lined up.
// Lined up, every note would start as one loud wave that then smears out.
// A copy's oscillators all start together, so like waves at the same pitch
// add up instead of cancelling.
constexpr double copy_start_step = 0.6180339887498949;

// How many cents make a half step, and so 12 times as many an octave.
constexpr double cents_per_octave = 1200.0;

// Middle C, and how many half steps the note height counts to either side
// of it: five octaves.
constexpr int middle_c = 60;
constexpr double note_height_half_steps = 60.0;

// The most cents the routing list can move a note's pitch either way, all
// its connections added up: 4 octaves.
constexpr double most_pitch_cents = 4800.0;

// A copy never plays above this share of the sample rate, 21,600 Hz at
// 48,000 samples a second, the same as the filter's highest cutoff. Closer
// to half the rate, the highest pitch the samples can hold, the waves' math
// stops behaving.
constexpr double highest_share_of_rate = 0.45;

// What a note's random numbers are for (random_height's `what`). Each LFO's
// own random heights use its number, from 0; these come after.
constexpr std::uint64_t spread_what = lfo_count;  // plus the LFO's number
constexpr std::uint64_t random_what = 2 * lfo_count;
constexpr std::uint64_t noise_what = 2 * lfo_count + 1;  // plus the copy's and oscillator's place

// A hair before the end of a cycle, where an LFO set to "once" holds.
constexpr double once_end_nudge = 1e-9;

// The fastest a recording plays, in frames each sample: 3 octaves up. Any
// faster and its tone is mostly gone anyway.
constexpr double most_sample_step = 8.0;

// A release's recording this much of its full loudness or less is not
// played at all: its strings have rung away. About -60 dB.
constexpr double quietest_release_sound = 0.001;

// The A4 recordings are tuned from: their root notes are named at 440 Hz,
// and the song's tuning moves the notes they play instead.
constexpr double recorded_a4_hz = 440.0;

// A string this quiet or less, for this long, has rung away. About -80 dB, so
// its voice is free for another note.
constexpr double quietest_string = 0.0001;
constexpr int rung_away_ms = 100;

// A note's pitch in Hz, with A4, note 69, at `a4_hz`. Every 12 notes is an
// octave, and each octave up doubles the pitch.
double note_to_frequency(int note, double a4_hz) {
    double octaves_from_a4 = (note - 69) / 12.0;
    return a4_hz * std::pow(2.0, octaves_from_a4);
}

// Where copy `index` of `count` sits among them, from -1 (the lowest and
// furthest left) to 1 (the highest and furthest right), evenly spaced. A
// lone copy sits at 0, right on the note and in the middle.
double place_among(int index, int count) {
    if (count == 1) {
        return 0.0;
    }
    return 2.0 * index / (count - 1) - 1.0;
}

// How hard the key was hit, turned into the envelope's peak, from 0 to 1.
// Squared, so half the velocity gives a quarter of the loudness.
float velocity_to_peak(int velocity) {
    float amount = static_cast<float>(velocity) / 127.0f;
    return amount * amount;
}

// A both-ways reading, from -1 to 1, read one way, from 0 to 1.
double one_way(double both_ways) {
    return (both_ways + 1.0) / 2.0;
}

// `kind` moved `steps` steps through sine, triangle, square, saw and
// noise, round and round. Steps are rounded to whole ones. A sample stays a
// sample, since only it has an instrument, a string stays a string and a
// flute a flute.
Kind moved_kind(Kind kind, double steps) {
    if (kind == Kind::sample || kind == Kind::string || kind == Kind::flute) {
        return kind;
    }
    int index = static_cast<int>(kind) + static_cast<int>(std::round(steps));
    index = index % stepped_kind_count;
    if (index < 0) {
        index += stepped_kind_count;
    }
    return static_cast<Kind>(index);
}

// The note `oscillator`'s zone is picked for: the note, moved by the
// oscillator's whole octaves and half steps, so an oscillator tuned an
// octave up plays the recording made an octave up.
int zone_note(int note, const OscillatorSettings& oscillator) {
    int moved = note + 12 * oscillator.octaves + oscillator.half_steps;
    return std::clamp(moved, 0, 127);
}

// A stage `ms` long moved by `octaves` of time: each one doubles it. Kept
// from `shortest` to `longest`.
int moved_ms(int ms, double octaves, int shortest, int longest) {
    double moved = std::round(ms * std::exp2(octaves));
    moved = std::clamp(moved, static_cast<double>(shortest), static_cast<double>(longest));
    return static_cast<int>(moved);
}

}  // namespace

int player_of(Source source, int layer) {
    if (source == Source::live) {
        return live_player;
    } else if (source == Source::song) {
        return song_player;
    } else {
        return first_layer_player + layer;
    }
}

void Voice::Line::head_to(double to, int samples) {
    // Land exactly, however the steps added up.
    value = target;
    target = to;
    if (samples < 1) {
        value = to;
        step = 0.0;
        return;
    }
    step = (to - value) / samples;
}

void Voice::Line::next() {
    value += step;
}

double Voice::Moves::of(RoutingTarget target) const {
    return by_target[static_cast<int>(target)];
}

void Voice::Moves::add(RoutingTarget target, double move) {
    by_target[static_cast<int>(target)] += move;
}

void Voice::Readings::set(RoutingSource source, Slide slide, double fade) {
    slides[static_cast<int>(source)] = slide;
    fades[static_cast<int>(source)] = fade;
}

Slide Voice::Readings::slide(RoutingSource source) const {
    return slides[static_cast<int>(source)];
}

double Voice::Readings::fade(RoutingSource source) const {
    return fades[static_cast<int>(source)];
}

Voice::Voice(int sample_rate)
    : sample_rate_(sample_rate),
      gap_samples_(sample_rate * gap_ms / 1000),
      envelope_(sample_rate),
      filter_(sample_rate),
      volume_step_(1000.0f / static_cast<float>(sample_rate * volume_ease_ms)) {
    // Left unwritten, so nothing real is used until a string or a flute
    // first plays. Each oscillator's string and flute share their piece.
    int string_size = std::max(PluckedString::memory_size(sample_rate), FluteTube::memory_size(sample_rate));
    string_memory_.reset(new float[static_cast<std::size_t>(string_size) * unison_most_copies * oscillator_count]);

    // The first copy starts at 0, so a note of one copy starts where it
    // always did.
    for (int i = 0; i < unison_most_copies; i++) {
        double start = i * copy_start_step;
        for (int o = 0; o < oscillator_count; o++) {
            copies_[i].phases[o] = start - std::floor(start);
            std::size_t place = static_cast<std::size_t>(i * oscillator_count + o) * string_size;
            copies_[i].strings[o].attach(string_memory_.get() + place, string_size, sample_rate);
            copies_[i].flutes[o].attach(string_memory_.get() + place, string_size, sample_rate);
        }
    }
    gain_.head_to(1.0, 0);
}

void Voice::start(int note, int velocity, const NoteStart& start, float volume, const FilterTargets& filter,
                  const NoteSound& sound, const Routing& routing) {
    // Where the sound was heading next on each side: the old wave, plus what
    // is left of any earlier gap. A silent voice is not asked: the instrument
    // it last played may be freed by now (add_sets_in_use).
    bool was_sounding = !is_free();
    Stereo old_height;
    if (was_sounding) {
        old_height = height_now();
        Stereo old_gap = gap_now();
        old_height.left += old_gap.left;
        old_height.right += old_gap.right;
    }

    note_ = note;
    held_by_pedal_ = false;
    peak_ = velocity_to_peak(velocity);
    press_number_ = start.press_number;
    source_ = start.source;
    layer_ = start.layer;
    player_ = player_of(start.source, start.layer);
    start_sample_ = start.sample;
    lfo_clock_ = start.sample;
    age_beats_ = 0.0;

    // The note's own random number and height, and where each of its own
    // LFOs starts: at its start point, moved on at random by up to its
    // spread.
    random_ = random_height(press_number_, random_what, 0);
    note_height_ = std::clamp((note - middle_c) / note_height_half_steps, -1.0, 1.0);
    for (int i = 0; i < lfo_count; i++) {
        const LfoSettings& lfo = routing.lfo(i);
        double chance = one_way(random_height(press_number_, spread_what + i, 0));
        double offset = lfo.spread * chance;
        lfo_starts_[i] = lfo.start + offset;
        lfo_cycles_[i] = lfo_starts_[i];
        lfo_speed_moves_[i] = 0.0;
        press_heights_[i] = routing.press_height(i, start.press, offset, press_number_);
    }

    // The routing list moves the settings read as a note starts once, now.
    Readings readings = read_sources(routing, 0.0);
    Moves moves = add_moves(routing, readings, true);
    NoteSound moved = moved_sound(sound, moves);

    // The phases are left where they are, so a voice that is still sounding
    // carries on from the same point in its waves instead of jumping.
    for (int o = 0; o < oscillator_count; o++) {
        const OscillatorSettings& oscillator = moved.oscillators[o];
        kinds_[o] = oscillator.kind;
        offset_cents_[o] = offset_cents(oscillator);
        levels_[o] = oscillator.level;
        widths_[o] = oscillator.width;
        touches_[o] = oscillator.touch;
        sets_[o] = nullptr;
        zones_[o] = nullptr;
        if (oscillator.kind == Kind::sample) {
            start_sample(o, note, start.turn, oscillator, moved.instruments[o]);
        } else {
            // A voice that just played a recording is far into it: a wave
            // starts from that share of its cycle instead.
            for (int c = 0; c < unison_most_copies; c++) {
                double phase = copies_[c].phases[o];
                copies_[c].phases[o] = phase - std::floor(phase);
            }
        }
    }
    hz_ = note_to_frequency(note, moved.a4_hz);
    copy_count_ = moved.unison.copies;
    copy_scale_ = 1.0 / std::sqrt(static_cast<double>(moved.unison.copies));
    detune_cents_ = moved.unison.detune_cents;
    spread_ = moved.unison.spread;
    key_tracking_ = moved.key_tracking;
    loudness_sustain_ = moved.loudness_envelope.sustain;
    filter_sustain_ = moved.filter_envelope.sustain;
    tracking_note_ = note;

    // A note starts right on its own pitch. Only slide_in and bend_to make
    // it slide.
    glide_from_cents_ = 0.0;
    glide_samples_ = 0;

    // The note's own loudness envelope, kept until it ends.
    const LoudnessEnvelopeSettings& loudness = moved.loudness_envelope;
    envelope_.set_stages(loudness.attack_ms, loudness.decay_ms, loudness.sustain, loudness.release_ms);
    envelope_.start(peak_);
    filter_.start(note, !was_sounding, filter, moved.filter_envelope, moved.key_tracking,
                  moves.of(RoutingTarget::filter_type));

    // Every copy's noise starts a new run of heights for the note.
    for (int c = 0; c < unison_most_copies; c++) {
        for (int o = 0; o < oscillator_count; o++) {
            std::uint64_t place = static_cast<std::uint64_t>(c * oscillator_count + o);
            copies_[c].noises[o].start(press_number_, noise_what + place);
        }
    }

    // The live settings start right where the routing list puts them, which
    // tunes and places the copies.
    head_for(moves, 0, start_sample_);
    pluck_strings(velocity, moved);
    blow_flutes(velocity, moved);

    // The new kinds can be at a different height here. The gap makes up the
    // difference, so the sound carries on from where it was, then shrinks
    // away. A silent voice was heading nowhere, so it has no gap.
    if (was_sounding) {
        Stereo new_height = height_now();
        gap_.left = old_height.left - new_height.left;
        gap_.right = old_height.right - new_height.right;
        gap_samples_left_ = gap_samples_;
    } else {
        gap_ = Stereo{};
        gap_samples_left_ = 0;
    }

    // A silent voice has nothing to ease from, so it starts right at its
    // volume. One still sounding keeps its own and eases there as it renders.
    if (!was_sounding) {
        volume_ = volume;
    }
}

void Voice::pluck_strings(int velocity, const NoteSound& sound) {
    bool any_string = false;
    bool any_other = false;
    double hardness = static_cast<double>(velocity) / 127.0;
    for (int o = 0; o < oscillator_count; o++) {
        if (kinds_[o] != Kind::string) {
            if (levels_[o] > 0.0) {
                any_other = true;
            }
            continue;
        }
        any_string = true;
        for (int c = 0; c < copy_count_; c++) {
            Copy& copy = copies_[c];
            std::uint64_t place = noise_what + static_cast<std::uint64_t>(c * oscillator_count + o);
            copy.strings[o].pluck(copy.phase_steps[o].value, hardness, sound.oscillators[o].string, press_number_,
                                  place);
        }
    }
    only_strings_ = any_string && !any_other;
    quiet_samples_ = 0;
}

void Voice::blow_flutes(int velocity, const NoteSound& sound) {
    double firmness = static_cast<double>(velocity) / 127.0;
    for (int o = 0; o < oscillator_count; o++) {
        if (kinds_[o] != Kind::flute) {
            continue;
        }
        for (int c = 0; c < copy_count_; c++) {
            Copy& copy = copies_[c];
            std::uint64_t place = noise_what + static_cast<std::uint64_t>(c * oscillator_count + o);
            copy.flutes[o].blow(copy.phase_steps[o].value, firmness, sound.oscillators[o].flute, press_number_, place);
        }
    }
}

void Voice::end_when_rung_away(const Stereo& height) {
    if (!only_strings_ || envelope_.is_releasing()) {
        return;
    }
    bool quiet = std::abs(height.left) < quietest_string && std::abs(height.right) < quietest_string;
    if (!quiet) {
        quiet_samples_ = 0;
        return;
    }
    quiet_samples_ += 1;
    if (quiet_samples_ >= sample_rate_ * rung_away_ms / 1000) {
        release();
    }
}

void Voice::slide_in(double from_hz, int glide_ms, const Routing& routing) {
    Readings readings = read_sources(routing, 0.0);
    Moves moves = add_moves(routing, readings, true);
    start_glide(from_hz, start_sample_, moved_glide_ms(glide_ms, routing, 0.0));

    // A string was just plucked at the note's length, so it starts at the
    // slide's first pitch instead.
    if (glide_samples_ > 0) {
        double ratio = from_hz / hz_;
        for (int c = 0; c < copy_count_; c++) {
            Copy& copy = copies_[c];
            for (int o = 0; o < oscillator_count; o++) {
                if (kinds_[o] == Kind::string) {
                    double step = copy.phase_steps[o].value;
                    copy.strings[o].jump(step, step * ratio);
                    copy.strings[o].head_for(step);
                }
            }
        }
    }

    // Nothing has played yet, so the live settings start again right where
    // the slide starts, as if the note had started there.
    head_for(moves, 0, start_sample_);
}

void Voice::bend_to(int note, std::uint64_t press_number, std::uint64_t now, double a4_hz, int glide_ms,
                    const Routing& routing) {
    // From wherever the pitch is now, even partway along a slide.
    double from_hz = pitch_at(now);

    note_ = note;
    press_number_ = press_number;
    hz_ = note_to_frequency(note, a4_hz);
    note_height_ = std::clamp((note - middle_c) / note_height_half_steps, -1.0, 1.0);

    double age_ms = static_cast<double>(now - start_sample_) * 1000.0 / sample_rate_;
    start_glide(from_hz, now, moved_glide_ms(glide_ms, routing, age_ms));
}

void Voice::move_string(int note, std::uint64_t now, double a4_hz, int glide_ms, const Routing& routing) {
    double from_hz = pitch_at(now);
    bend_to(note, press_number_, now, a4_hz, glide_ms, routing);
    double ratio = hz_ / from_hz;

    for (int c = 0; c < copy_count_; c++) {
        Copy& copy = copies_[c];
        for (int o = 0; o < oscillator_count; o++) {
            if (kinds_[o] != Kind::string) {
                continue;
            }
            Line& step = copy.phase_steps[o];
            double to_step = step.value * ratio;
            if (glide_samples_ == 0) {
                copy.strings[o].jump(step.value, to_step);
                step.head_to(to_step, 0);
            } else {
                copy.strings[o].head_for(to_step);
            }
        }
    }
    quiet_samples_ = 0;
}

int Voice::moved_glide_ms(int glide_ms, const Routing& routing, double age_ms) const {
    Readings readings = read_sources(routing, age_ms);
    Moves moves = add_moves(routing, readings, true);
    return moved_ms(glide_ms, moves.of(RoutingTarget::glide_time), 0, glide_longest_ms);
}

void Voice::start_glide(double from_hz, std::uint64_t sample, int glide_ms) {
    glide_samples_ = sample_rate_ * glide_ms / 1000;
    if (glide_samples_ == 0) {
        glide_from_cents_ = 0.0;
        return;
    }
    glide_from_cents_ = cents_per_octave * std::log2(from_hz / hz_);
    glide_start_ = sample;
}

double Voice::glide_cents_at(std::uint64_t sample) const {
    if (glide_samples_ == 0) {
        return 0.0;
    }
    std::uint64_t done = sample - glide_start_;
    if (done >= static_cast<std::uint64_t>(glide_samples_)) {
        return 0.0;
    }

    // In a straight line through the cents, so it passes every half step at
    // the same pace.
    double left = 1.0 - static_cast<double>(done) / glide_samples_;
    return glide_from_cents_ * left;
}

void Voice::tick(const Routing& routing, std::uint64_t block_end) {
    // Its own LFOs move on to the end of the block, each at its speed as
    // last moved.
    double elapsed = static_cast<double>(block_end - lfo_clock_);
    for (int i = 0; i < lfo_count; i++) {
        lfo_cycles_[i] += routing.cycles_per_sample(i, lfo_speed_moves_[i]) * elapsed;
    }
    age_beats_ += elapsed * routing.beats_per_sample();
    lfo_clock_ = block_end;

    double age_ms = static_cast<double>(block_end - start_sample_) * 1000.0 / sample_rate_;
    Readings readings = read_sources(routing, age_ms);
    Moves moves = add_moves(routing, readings, false);
    head_for(moves, control_samples, block_end);
}

void Voice::hold_by_pedal() {
    held_by_pedal_ = true;
}

bool Voice::is_held_by_pedal() const {
    return held_by_pedal_;
}

void Voice::start_release_sounds(ReleaseSounds& sounds, std::uint64_t now) const {
    double seconds = static_cast<double>(now - start_sample_) / sample_rate_;
    for (int o = 0; o < oscillator_count; o++) {
        const SampleSet* set = sets_[o];
        if (set == nullptr) {
            continue;
        }
        double touch = static_cast<double>(touches_[o]) / 127.0;
        double hz = hz_ * std::exp2(offset_cents_[o] / cents_per_octave);
        for (const SampleZone& zone : set->release_zones()) {
            if (!SampleSet::plays(zone, note_, touches_[o])) {
                continue;
            }
            // As an SFZ file's rt_decay and amp_veltrack say.
            double decibels = static_cast<double>(zone.fade_db_per_second) * seconds;
            double share = static_cast<double>(zone.touch_share);
            double gain = std::pow(10.0, -decibels / 20.0) * ((1.0 - share) + share * touch * touch) * levels_[o];
            if (gain < quietest_release_sound) {
                continue;
            }
            double root_hz = note_to_frequency(zone.root_note, recorded_a4_hz) *
                             std::exp2(static_cast<double>(zone.tune_cents) / cents_per_octave);
            double step = std::min(hz / root_hz, most_sample_step);
            float loudness = static_cast<float>(gain) * peak_ * voice_level;
            sounds.play(set, &zone, step, loudness, source_, layer_);
        }
    }
}

void Voice::release() {
    held_by_pedal_ = false;
    envelope_.release();
    filter_.release();

    // The breath stops, and each flute quiets with it.
    for (int c = 0; c < copy_count_; c++) {
        for (int o = 0; o < oscillator_count; o++) {
            if (kinds_[o] == Kind::flute) {
                copies_[c].flutes[o].stop();
            }
        }
    }
}

bool Voice::is_free() const {
    return envelope_.is_silent();
}

bool Voice::is_releasing() const {
    return envelope_.is_releasing();
}

bool Voice::blows_a_flute() const {
    for (int o = 0; o < oscillator_count; o++) {
        if (kinds_[o] == Kind::flute) {
            return true;
        }
    }
    return false;
}

double Voice::level() const {
    return envelope_.level();
}

int Voice::note() const {
    return note_;
}

double Voice::note_hz() const {
    return hz_;
}

double Voice::pitch_at(std::uint64_t now) const {
    double cents = glide_cents_at(now);
    return hz_ * std::exp2(cents / cents_per_octave);
}

std::uint64_t Voice::press_number() const {
    return press_number_;
}

Source Voice::source() const {
    return source_;
}

int Voice::layer() const {
    return layer_;
}

void Voice::add_sets_in_use(std::uint32_t& sets) const {
    if (is_free()) {
        return;
    }
    for (int o = 0; o < oscillator_count; o++) {
        if (sets_[o] != nullptr) {
            sets |= 1u << sets_[o]->id();
        }
    }
}

void Voice::start_sample(int index, int note, std::uint32_t turn, const OscillatorSettings& oscillator,
                         const SampleSet* set) {
    if (set == nullptr) {
        return;
    }
    const SampleZone* zone = set->zone_for(zone_note(note, oscillator), oscillator.touch, turn);
    if (zone == nullptr) {
        return;
    }
    sets_[index] = set;
    zones_[index] = zone;
    double cents = zone->tune_cents;
    root_hz_[index] = note_to_frequency(zone->root_note, recorded_a4_hz) * std::exp2(cents / cents_per_octave);

    // Every copy starts at the recording's start: a note played again
    // strikes again, unlike a wave, which carries on round its cycle.
    for (int c = 0; c < unison_most_copies; c++) {
        copies_[c].phases[index] = 0.0;
    }
}

void Voice::render(float* out, int frames, float volume, const FilterTargets& filter) {
    for (int i = 0; i < frames; i++) {
        // A free voice is silent, so there is nothing to add. It stops on
        // the sample it falls silent, so the point in the wave where its
        // next note starts never depends on how the sound was split into
        // chunks.
        if (is_free()) {
            return;
        }

        // A step toward the volume asked for, never past it.
        if (volume_ < volume) {
            volume_ = std::min(volume_ + volume_step_, volume);
        } else if (volume_ > volume) {
            volume_ = std::max(volume_ - volume_step_, volume);
        }

        // The wave goes through the filter before the envelope, so the
        // filter always hears the whole wave, however quiet the note is.
        Stereo exact_height = height_now();
        Stereo gap = gap_now();
        exact_height.left += gap.left;
        exact_height.right += gap.right;
        FilterMoves moves;
        moves.cutoff = cutoff_move_.value;
        moves.resonance = resonance_move_.value;
        moves.amount = amount_move_.value;
        moves.type = type_move_.value;
        end_when_rung_away(exact_height);
        Stereo filtered = filter_.next(exact_height, filter, moves);
        float loudness = envelope_.next();
        float gain = static_cast<float>(gain_.value);

        float left = static_cast<float>(filtered.left) * loudness * voice_level;
        left = left * volume_;
        left = left * gain;
        float right = static_cast<float>(filtered.right) * loudness * voice_level;
        right = right * volume_;
        right = right * gain;

        // The gap shrinks a step each sample, until it is gone.
        if (gap_samples_left_ > 0) {
            gap_samples_left_ -= 1;
        }

        // Move every copy's oscillators along their waves, and its noise on
        // to the next sample. Wrapping back to 0 keeps the numbers small and
        // precise. Then every moved setting takes its step along its
        // straight line.
        for (int c = 0; c < copy_count_; c++) {
            Copy& copy = copies_[c];
            for (int o = 0; o < oscillator_count; o++) {
                if (kinds_[o] == Kind::sample) {
                    move_sample(copy, o);
                } else if (kinds_[o] == Kind::string) {
                    copy.strings[o].advance(copy.phase_steps[o].value);
                } else if (kinds_[o] == Kind::flute) {
                    copy.flutes[o].advance(copy.phase_steps[o].value);
                } else {
                    copy.phases[o] += copy.phase_steps[o].value;
                    if (copy.phases[o] >= 1.0) {
                        copy.phases[o] -= 1.0;
                    }
                }
                copy.phase_steps[o].next();
                if (kinds_[o] == Kind::noise) {
                    copy.noises[o].next();
                }
            }
            copy.left.next();
            copy.right.next();
        }
        for (int o = 0; o < oscillator_count; o++) {
            oscillator_levels_[o].next();
            oscillator_widths_[o].next();
        }
        gain_.next();
        cutoff_move_.next();
        resonance_move_.next();
        amount_move_.next();
        type_move_.next();

        out[2 * i] += left;
        out[2 * i + 1] += right;
    }
}

Voice::Readings Voice::read_sources(const Routing& routing, double age_ms) const {
    Readings readings;
    for (int i = 0; i < lfo_count; i++) {
        RoutingSource lfo = static_cast<RoutingSource>(static_cast<int>(RoutingSource::lfo_1) + i);
        readings.set(lfo, read_lfo(routing, i), routing.fade(i, age_ms, age_beats_));
    }

    // Every other source reads 0 to 1 by nature, stretched to -1 to 1, or
    // -1 to 1 already. None of them fades in.
    double key = routing.vibrato_key(player_);
    readings.set(RoutingSource::vibrato_key, Slide::at(2.0 * key - 1.0), 1.0);
    readings.set(RoutingSource::note_height, Slide::at(note_height_), 1.0);
    readings.set(RoutingSource::random, Slide::at(random_), 1.0);
    double loudness = envelope_.share();
    readings.set(RoutingSource::loudness_envelope, Slide::at(2.0 * loudness - 1.0), 1.0);
    double filter = filter_.envelope_level();
    readings.set(RoutingSource::filter_envelope, Slide::at(2.0 * filter - 1.0), 1.0);
    return readings;
}

Slide Voice::read_lfo(const Routing& routing, int index) const {
    const LfoSettings& lfo = routing.lfo(index);

    if (lfo.speed == LfoSpeed::presses) {
        if (lfo.per_note) {
            return Slide::at(press_heights_[index]);
        }
        return routing.pressed_lfo(player_, index);
    }
    if (!lfo.per_note) {
        return routing.shared_lfo(index);
    }

    double cycles = lfo_cycles_[index];
    if (lfo.once) {
        double end = lfo_starts_[index] + 1.0 - once_end_nudge;
        cycles = std::min(cycles, end);
    }
    return lfo_height(lfo, cycles, press_number_, index);
}

Voice::Moves Voice::add_moves(const Routing& routing, const Readings& readings, bool at_start) const {
    Moves moves;
    for (int place = 0; place < routing.used_count(); place++) {
        const Connection& connection = routing.used(place);

        // Effects hear every note at once, so the mixer moves them.
        if (connection.target == RoutingTarget::effect) {
            continue;
        }

        // A shared LFO's speed is shared by every note, so the routing list
        // moves it itself.
        int speed_of = lfo_speed_of(connection.target);
        if (speed_of >= 0) {
            if (!routing.lfo(speed_of).per_note) {
                continue;
            }
        }

        // The targets read as a note starts are only moved then, and with
        // no fade-in.
        bool read_at_start = is_read_at_start(connection.target);
        if (read_at_start) {
            if (!at_start) {
                continue;
            }
        }

        double fade = readings.fade(connection.source);
        if (read_at_start) {
            fade = 1.0;
        }

        double scale = 1.0;
        if (connection.scaled_by != RoutingSource::none) {
            double by_fade = readings.fade(connection.scaled_by);
            if (read_at_start) {
                by_fade = 1.0;
            }
            scale = one_way(readings.slide(connection.scaled_by).value()) * by_fade;
        }

        Slide source = readings.slide(connection.source);
        moves.add(connection.target, connection_move(connection, source, fade, scale));
    }
    return moves;
}

NoteSound Voice::moved_sound(const NoteSound& sound, const Moves& moves) const {
    NoteSound moved = sound;
    for (int o = 0; o < oscillator_count; o++) {
        Kind kind = sound.oscillators[o].kind;
        moved.oscillators[o].kind = moved_kind(kind, moves.of(oscillator_kind(o)));
    }

    int copies = sound.unison.copies + static_cast<int>(std::round(moves.of(RoutingTarget::copies)));
    moved.unison.copies = std::clamp(copies, 1, unison_most_copies);

    LoudnessEnvelopeSettings& loudness = moved.loudness_envelope;
    loudness.attack_ms = moved_ms(loudness.attack_ms, moves.of(RoutingTarget::loudness_attack),
                                  loudness_shortest_ms, loudness_longest_ms);
    loudness.decay_ms = moved_ms(loudness.decay_ms, moves.of(RoutingTarget::loudness_decay),
                                 loudness_shortest_ms, loudness_longest_ms);
    loudness.release_ms = moved_ms(loudness.release_ms, moves.of(RoutingTarget::loudness_release),
                                   loudness_shortest_ms, loudness_longest_ms);

    FilterEnvelopeSettings& filter = moved.filter_envelope;
    filter.attack_ms = moved_ms(filter.attack_ms, moves.of(RoutingTarget::filter_attack), 0, filter_longest_ms);
    filter.decay_ms = moved_ms(filter.decay_ms, moves.of(RoutingTarget::filter_decay), 0, filter_longest_ms);
    filter.release_ms = moved_ms(filter.release_ms, moves.of(RoutingTarget::filter_release), 0, filter_longest_ms);
    return moved;
}

void Voice::head_for(const Moves& moves, int samples, std::uint64_t sample) {
    double cents = std::clamp(moves.of(RoutingTarget::pitch), -most_pitch_cents, most_pitch_cents);
    // A slide moves the pitch on top, however far, since it ends on the
    // note.
    double glide = glide_cents_at(sample);
    double most_detune = unison_most_detune_cents;
    double detune = std::clamp(detune_cents_ + moves.of(RoutingTarget::detune), 0.0, most_detune);
    double spread = std::clamp(spread_ + moves.of(RoutingTarget::spread), 0.0, 1.0);
    double pan = moves.of(RoutingTarget::pan);
    double highest_hz = sample_rate_ * highest_share_of_rate;

    // Each oscillator is tuned its own distance from the note, moved by its
    // own pitch's move.
    std::array<double, oscillator_count> oscillator_cents{};
    for (int o = 0; o < oscillator_count; o++) {
        double move = std::clamp(moves.of(oscillator_pitch(o)), -most_pitch_cents, most_pitch_cents);
        oscillator_cents[o] = offset_cents_[o] + move;
    }

    for (int i = 0; i < copy_count_; i++) {
        Copy& copy = copies_[i];
        double place = place_among(i, copy_count_);

        // The lowest copy is tuned the detune below the note and the highest
        // as far above, and every copy is moved by the pitch's move. Then
        // each of its oscillators is tuned from there.
        double copy_cents = place * detune + cents + glide;
        for (int o = 0; o < oscillator_count; o++) {
            double cents_here = copy_cents + oscillator_cents[o];
            double hz = hz_ * std::exp2(cents_here / cents_per_octave);
            if (zones_[o] != nullptr) {
                // A recording plays faster for a higher note, by how far
                // the note is from where it was recorded.
                double step = std::min(hz / root_hz_[o], most_sample_step);
                copy.phase_steps[o].head_to(step, samples);
            } else {
                hz = std::min(hz, highest_hz);
                copy.phase_steps[o].head_to(hz / sample_rate_, samples);
            }
        }

        // Below 0 is toward the left speaker, above 0 toward the right. Each
        // side gets a square root, so the two squared always add up to 2:
        // the copy is as loud wherever it sits, and in the middle each side
        // gets exactly 1, as a voice did before unison.
        double copy_pan = std::clamp(place * spread + pan, -1.0, 1.0);
        copy.left.head_to(std::sqrt(1.0 - copy_pan), samples);
        copy.right.head_to(std::sqrt(1.0 + copy_pan), samples);
    }

    // An oscillator's level goes from silent to full, and a square's width
    // from its narrowest to its widest.
    for (int o = 0; o < oscillator_count; o++) {
        double level = std::clamp(levels_[o] + moves.of(oscillator_level(o)), 0.0, 1.0);
        oscillator_levels_[o].head_to(level, samples);
        double narrowest = oscillator_narrowest_width;
        double widest = oscillator_widest_width;
        double width = std::clamp(widths_[o] + moves.of(oscillator_width(o)), narrowest, widest);
        oscillator_widths_[o].head_to(width, samples);
    }

    // Loudness only ever goes down, to silence at most.
    double gain = std::clamp(1.0 + moves.of(RoutingTarget::loudness), 0.0, 1.0);
    gain_.head_to(gain, samples);

    // Moving the key tracking moves the cutoff by how much further, or less
    // far, it follows middle C's.
    double tracking = std::clamp(key_tracking_ + moves.of(RoutingTarget::key_tracking), 0.0, 1.0);
    double octaves_above_middle_c = (tracking_note_ - middle_c) / 12.0;
    double tracking_move = (tracking - key_tracking_) * octaves_above_middle_c;

    // A note bent away from the one it started with, or partway along a
    // slide, has its cutoff follow its pitch, as far as its key tracking
    // says.
    double bent_octaves = (note_ - tracking_note_) / 12.0 + glide / cents_per_octave;
    tracking_move += tracking * bent_octaves;

    cutoff_move_.head_to(moves.of(RoutingTarget::cutoff) + tracking_move, samples);
    resonance_move_.head_to(moves.of(RoutingTarget::resonance), samples);
    amount_move_.head_to(moves.of(RoutingTarget::filter_amount), samples);
    type_move_.head_to(moves.of(RoutingTarget::filter_type), samples);

    double loudness_sustain = std::clamp(loudness_sustain_ + moves.of(RoutingTarget::loudness_sustain), 0.0, 1.0);
    envelope_.set_sustain(loudness_sustain, samples);
    double filter_sustain = std::clamp(filter_sustain_ + moves.of(RoutingTarget::filter_sustain), 0.0, 1.0);
    filter_.set_sustain(filter_sustain, samples);

    for (int i = 0; i < lfo_count; i++) {
        RoutingTarget speed = static_cast<RoutingTarget>(static_cast<int>(RoutingTarget::lfo_1_speed) + i);
        lfo_speed_moves_[i] = moves.of(speed);
    }
}

void Voice::move_sample(Copy& copy, int index) {
    const SampleZone* zone = zones_[index];
    if (zone == nullptr) {
        return;
    }
    copy.phases[index] = move_through(*zone, copy.phases[index], copy.phase_steps[index].value);
}

Stereo Voice::oscillator_height(const Copy& copy, int index) const {
    Stereo height;
    Kind kind = kinds_[index];
    if (kind == Kind::sample) {
        // No instrument, or none for this note: silent.
        const SampleZone* zone = zones_[index];
        if (zone == nullptr) {
            return height;
        }
        return read_zone(*zone, copy.phases[index]);
    }
    double mono = 0.0;
    if (kind == Kind::string) {
        mono = copy.strings[index].height();
    } else if (kind == Kind::flute) {
        mono = copy.flutes[index].height();
    } else if (kind == Kind::noise) {
        mono = copy.noises[index].height() * noise_trim;
    } else {
        Wave wave = wave_of(kind);
        double width = oscillator_widths_[index].value;
        mono = wave_height(wave, copy.phases[index], copy.phase_steps[index].value, width) * wave_trim(wave);
    }
    height.left = mono;
    height.right = mono;
    return height;
}

Stereo Voice::height_now() const {
    Stereo sum;
    for (int i = 0; i < copy_count_; i++) {
        const Copy& copy = copies_[i];
        double left = 0.0;
        double right = 0.0;
        for (int o = 0; o < oscillator_count; o++) {
            // A silent oscillator adds nothing, so it is skipped.
            double level = oscillator_levels_[o].value;
            if (level > 0.0) {
                Stereo height = oscillator_height(copy, o);
                left += height.left * level;
                right += height.right * level;
            }
        }
        sum.left += left * copy.left.value;
        sum.right += right * copy.right.value;
    }
    sum.left *= copy_scale_;
    sum.right *= copy_scale_;
    return sum;
}

Stereo Voice::gap_now() const {
    Stereo left_over;
    if (gap_samples_left_ == 0) {
        return left_over;
    }
    double share_left = static_cast<double>(gap_samples_left_) / gap_samples_;
    left_over.left = gap_.left * share_left;
    left_over.right = gap_.right * share_left;
    return left_over;
}
