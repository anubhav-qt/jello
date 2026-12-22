// The Sketch tab (docs/design.md#sketch): the sounds by role, the parts as
// cards and the flavors. Node's tests run this file as it is, so it may
// only import types.
import type { SectionView, TrackLayers } from "./compose";
import type { IconName } from "./icons";

// A sound's role (src-tauri/src/roles.rs).
export type Role = "keys" | "pads" | "leads" | "bass" | "guitar" | "drums";

// One sound the left column lists (`SketchSound` in src-tauri/src/roles.rs).
export interface SketchSound {
  name: string;
  role: Role;
  // True for an instrument in the Instruments folder, false for a preset.
  instrument: boolean;
}

// What the Sketch tab shows of the sketch (`SketchView` in
// src-tauri/src/sketch.rs).
export interface SketchView {
  // The flavors on the picked track, by word.
  flavors: string[];
  // False when a click's phrase could not play: the keys play nothing it
  // needs, as with no scale picked.
  heard: boolean;
  // True while the sketch holds nothing to make a song of: no scale, no
  // chords, no parts and no notes. Open in Compose waits.
  empty: boolean;
}

// What the Sketch tab sends to Rust.
export interface SketchSender {
  listSounds(): Promise<SketchSound[]>;
  // Picks sound `name`'s track, making it if needed, and plays its phrase.
  pickSound(name: string): void;
  setFlavor(flavor: string, on: boolean): void;
  // Shifts the keys `steps` octaves, 1 up or -1 down.
  shiftOctave(steps: number): void;
  // Open in Compose: the sketch becomes a new song. Done with its name, or
  // null if it could not be made.
  toSong(): Promise<string | null>;
}

// The left column's groups, in order, each with its icon and its name.
export const ROLE_GROUPS: { role: Role; label: string; icon: IconName }[] = [
  { role: "keys", label: "Keys", icon: "piano" },
  { role: "pads", label: "Organs and pads", icon: "pad" },
  { role: "leads", label: "Leads", icon: "lead" },
  { role: "bass", label: "Bass", icon: "bass" },
  { role: "guitar", label: "Guitar", icon: "guitar" },
  { role: "drums", label: "Drums", icon: "drum" },
];

export interface SoundGroup {
  role: Role;
  label: string;
  icon: IconName;
  sounds: SketchSound[];
}

// `sounds` in the left column's groups, each group in the order Rust listed
// them. A group with no sounds is left out.
export function groupByRole(sounds: SketchSound[]): SoundGroup[] {
  const groups: SoundGroup[] = [];
  for (const group of ROLE_GROUPS) {
    const inGroup: SketchSound[] = [];
    for (const sound of sounds) {
      if (sound.role === group.role) {
        inGroup.push(sound);
      }
    }
    if (inGroup.length > 0) {
      groups.push({ ...group, sounds: inGroup });
    }
  }
  return groups;
}

// The flavors, in the order the Mix column shows them
// (src-tauri/src/sketch_flavors.rs).
export const FLAVORS: { word: string; label: string; icon: IconName }[] = [
  { word: "room", label: "Room", icon: "room" },
  { word: "hall", label: "Hall", icon: "hall" },
  { word: "echo", label: "Echo", icon: "echo" },
  { word: "warm", label: "Warm", icon: "warm" },
  { word: "punch", label: "Punch", icon: "punch" },
  { word: "wide", label: "Wide", icon: "wide" },
];

// The names of the tracks a part plays, in track order, each once.
export function partSounds(section: SectionView, tracks: TrackLayers[]): string[] {
  const numbers: number[] = [];
  for (const [track] of section.layers) {
    if (!numbers.includes(track)) {
      numbers.push(track);
    }
  }
  numbers.sort((low, high) => low - high);
  const names: string[] = [];
  for (const number of numbers) {
    const track = tracks[number - 1];
    if (track !== undefined) {
      names.push(track.name);
    }
  }
  return names;
}

// What Split into parts sends the agent: its label, then the story.
export function splitMessage(story: string): string {
  return `Split into parts: ${story.trim()}`;
}

// The bars a part added with + Part starts with.
export const NEW_PART_BARS = 8;

// The longest story the Story box holds, in letters.
export const STORY_LONGEST = 4000;

// The longest a part's words are, in letters (`WORDS_LONGEST` in
// src-tauri/src/song_file.rs), and its name (`NAME_LONGEST` in
// src-tauri/src/sections.rs), and the most bars it lasts.
export const PART_WORDS_LONGEST = 2000;
export const PART_NAME_LONGEST = 40;
export const PART_MOST_BARS = 64;

// How far the keys are shifted in octaves, as the tune strip writes it:
// "0", "+1" or "-2".
export function octaveWords(octave: number): string {
  if (octave > 0) {
    return `+${octave}`;
  }
  return `${octave}`;
}
