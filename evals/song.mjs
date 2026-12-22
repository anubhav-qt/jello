// The song as the graders read it, from what src/headless.rs tells of it.

const LETTERS = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };

// "F#3" as its MIDI number, 54, with C4 at 60. null for a drum or a key.
export function midiOf(name) {
  const parts = /^([A-G])([#b]?)(-?\d)$/.exec(name);
  if (parts === null) {
    return null;
  }
  let half = LETTERS[parts[1]];
  if (parts[2] === "#") {
    half += 1;
  }
  if (parts[2] === "b") {
    half -= 1;
  }
  return half + (Number(parts[3]) + 1) * 12;
}

// "F#" or "F#3" as 0 to 11, from C.
export function pitchClass(name) {
  const withOctave = /\d$/.test(name) ? name : `${name}4`;
  return midiOf(withOctave) % 12;
}

function layerView(layer, loopBars) {
  const notes = [];
  for (const { note, start, end } of layer.notes ?? []) {
    notes.push({ note, midi: midiOf(note), start, hold: end - start });
  }
  notes.sort((one, other) => one.start - other.start || (one.midi ?? 0) - (other.midi ?? 0));
  return { notes, bars: layer.bars ?? loopBars, volume: layer.volume, playing: layer.playing };
}

// Every track with its layers, from 1 as the tools count: tracks[0] is
// track 1.
export function tracksOf(state) {
  const tracks = [];
  for (const track of state.song.track) {
    const layers = [];
    for (const layer of track.layer ?? []) {
      layers.push(layerView(layer, state.song.loop?.bars));
    }
    tracks.push({
      name: track.name,
      volume: track.volume,
      pan: track.pan,
      sends: track.sends ?? [],
      effects: track.effect ?? [],
      connections: track.effect_connection ?? [],
      sound: track.sound,
      drums: track.drums,
      layers,
    });
  }
  return tracks;
}

// The tracks playing instrument `name`, by the first oscillator or the kit.
export function tracksPlaying(state, name) {
  const playing = [];
  for (const track of tracksOf(state)) {
    let plays = track.drums?.kit;
    if (track.sound !== undefined) {
      plays = track.sound.oscillators[0].instrument;
    }
    if (plays === name) {
      playing.push(track);
    }
  }
  return playing;
}

// Every value that differs between two songs, as its path, like
// "track.0.volume". Numbers closer than anyone hears are the same: a new
// tempo moves a note's end by less than a sample.
const SAME = 0.001;

export function changedPaths(before, after, path = "") {
  if (Object.is(before, after)) {
    return [];
  }
  if (typeof before === "number" && typeof after === "number" && Math.abs(before - after) < SAME) {
    return [];
  }
  const bothHold = isHolder(before) && isHolder(after);
  if (!bothHold) {
    return [path];
  }
  const changed = [];
  for (const key of new Set([...Object.keys(before), ...Object.keys(after)])) {
    let inner = key;
    if (path !== "") {
      inner = `${path}.${key}`;
    }
    changed.push(...changedPaths(before[key], after[key], inner));
  }
  return changed;
}

function isHolder(value) {
  return typeof value === "object" && value !== null;
}

// The notes that sound together, as [{start, midis}], in order.
export function chordsIn(notes, apart = 0.3) {
  const chords = [];
  for (const { midi, start } of notes) {
    const last = chords[chords.length - 1];
    if (last !== undefined && start - last.start < apart) {
      last.midis.push(midi);
    } else {
      chords.push({ start, midis: [midi] });
    }
  }
  for (const chord of chords) {
    chord.midis.sort((one, other) => one - other);
  }
  return chords;
}

// The different pitch classes in `midis`, in order, as a word to compare.
export function classesOf(midis) {
  const classes = new Set(midis.map((midi) => midi % 12));
  return [...classes].sort((one, other) => one - other).join(" ");
}

// Which section plays at each place of the order, from 0 as song.section
// lists them.
export function orderOf(state) {
  const names = state.song.section.map((section) => section.name);
  return state.song.arrangement.map((name) => names.indexOf(name));
}
