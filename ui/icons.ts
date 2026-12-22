// Every icon on the page, drawn on a 16 by 16 grid with one 1.5 line, so
// they all read as one set (ui/Icon.svelte). A button shows its icon alone;
// what it does shows when the pointer rests on it (ui/tip.ts). Node's tests
// run this file as it is, so it may only import types.

// Each icon's lines. Those in FILLED are solid shapes instead.
export const ICONS = {
  // Pages and panels.
  keys: "M3.25 3.75h9.5a1.5 1.5 0 0 1 1.5 1.5v5.5a1.5 1.5 0 0 1-1.5 1.5h-9.5a1.5 1.5 0 0 1-1.5-1.5v-5.5a1.5 1.5 0 0 1 1.5-1.5zM4.5 6.75h.01M8 6.75h.01M11.5 6.75h.01M5.25 9.5h5.5",
  sound: "M1 8c1.5-5 3-5 4.5 0s3 5 4.5 0 3-5 4.5 0",
  mix: "M4 2v12M8 2v12M12 2v12M2.5 10h3M6.5 5h3M10.5 8h3",
  save: "M8 2.25v8M4.75 7.25L8 10.5l3.25-3.25M2.75 13.25h10.5",
  spark: "M8 1.75l1.6 4.65 4.65 1.6-4.65 1.6L8 14.25 6.4 9.6 1.75 8 6.4 6.4z",
  open: "M6 3H3.5A1.5 1.5 0 0 0 2 4.5v8A1.5 1.5 0 0 0 3.5 14h8a1.5 1.5 0 0 0 1.5-1.5V10M9 2h5v5M14 2L7.5 8.5",

  // Moves and edits.
  plus: "M8 3v10M3 8h10",
  minus: "M3 8h10",
  stairs: "M2 13h3v-3h3V7h3V4h3",
  wait: "M4.5 2h7M4.5 14h7M5.25 2c0 3.5 5.5 4.5 5.5 6s-5.5 2.5-5.5 6M10.75 2c0 3.5-5.5 4.5-5.5 6s5.5 2.5 5.5 6",
  swing: "M2 6.5v5M11 6.5v5M2 9h6.5M11 9h3",
  interval: "M2 11.5h5M9 4.5h5M8 13V3",
  close: "M4 4l8 8M12 4l-8 8",
  check: "M3 8.5l3.25 3.25L13 4.75",
  left: "M13 8H3M7 4L3 8l4 4",
  right: "M3 8h10M9 4l4 4-4 4",
  up: "M8 13V3M4 7l4-4 4 4",
  arrowDown: "M8 3v10M4 9l4 4 4-4",
  down: "M4 6l4 4 4-4",
  back: "M10 3.5L5.5 8l4.5 4.5",
  next: "M6 3.5L10.5 8 6 12.5",
  trash: "M2.75 4.25h10.5M6.25 4V2.5h3.5V4M4 4.25l.6 9.25h6.8l.6-9.25M6.75 7v4M9.25 7v4",
  edit: "M10.75 2.75l2.5 2.5L5.5 13H3v-2.5z",
  undo: "M5.5 3L2.5 6l3 3M2.75 6h6.5a4 4 0 0 1 0 8H6",
  reset: "M3 3v3.5h3.5M3.2 6.2A5.25 5.25 0 1 1 2.75 9",
  swap: "M3 5.5h9.5M10 3l2.5 2.5L10 8M13 10.5H3.5M6 8l-2.5 2.5L6 13",
  copy: "M6 6h7.5v7.5H6zM10 6V2.5H2.5V10H6",
  lock: "M3.75 7h8.5v6.25h-8.5zM5.5 7V5a2.5 2.5 0 0 1 5 0v2",
  unlock: "M3.75 7h8.5v6.25h-8.5zM5.5 7V5a2.5 2.5 0 0 1 4.8-1",
  folder: "M2 12.5v-9h4l1.5 2H14v7z",
  search: "M7 2.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9zM10.25 10.25L13.5 13.5",
  power: "M8 2v5.5M4.75 4a5.25 5.25 0 1 0 6.5 0",
  none: "M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM4.25 11.75l7.5-7.5",
  oneShot: "M2 8h8.5M7.5 5l3 3-3 3M13.5 4v8",
  star: "M8 2l1.8 3.9 4.2.5-3.1 2.9.8 4.2L8 11.4l-3.7 2.1.8-4.2L2 6.4l4.2-.5z",

  // Playing and recording.
  play: "M4.5 2.75v10.5L13 8z",
  pause: "M4.25 3h2.5v10h-2.5zM9.25 3h2.5v10h-2.5z",
  stop: "M4 4h8v8H4z",
  record: "M8 3.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9z",
  loop: "M3 7.5V7a3 3 0 0 1 3-3h6.5M10.5 1.75L12.75 4 10.5 6.25M13 8.5V9a3 3 0 0 1-3 3H3.5M5.5 14.25L3.25 12 5.5 9.75",
  layers: "M8 2.25l6 3-6 3-6-3zM2.5 8.25L8 11l5.5-2.75M2.5 11L8 13.75 13.5 11",
  bars: "M2 4v8M6 4v8M10 4v8M14 4v8",
  tempo: "M5.75 2.25h4.5l2.25 11.5h-9zM8 10l4-6.5M4.25 10h7.5",
  slower: "M8 4L4 8l4 4M12.5 4l-4 4 4 4",
  faster: "M8 4l4 4-4 4M3.5 4l4 4-4 4",
  volume: "M2 6.25v3.5h2.5L8 12.75v-9.5L4.5 6.25zM10.5 6a3 3 0 0 1 0 4M12.25 4a6 6 0 0 1 0 8",
  pan: "M2 8h12M4.25 5.25L1.75 8l2.5 2.75M11.75 5.25L14.25 8l-2.5 2.75M8 5v6",
  octave: "M8 2v12M5 5l3-3 3 3M5 11l3 3 3-3",
  lights: "M2.5 5.5h11v6h-11zM8 2v1M3.75 2.5l.6.8M12.25 2.5l-.6.8M5.5 8.5h5",

  // What a held key does.
  vibrato: "M1.5 8c.8-3.5 1.6-3.5 2.4 0s1.6 3.5 2.4 0 1.6-3.5 2.4 0 1.6 3.5 2.4 0 1.6-3.5 2.4 0",
  glide: "M2 12h3c3.5 0 2.5-8 6-8h3",
  pedal: "M2 11.5h4.5L13 6.25a1.4 1.4 0 0 0-1.9-2L5 8.5H2z",
  mute: "M2 6.25v3.5h2.5L8 12.75v-9.5L4.5 6.25zM10.75 6l3.5 4M14.25 6l-3.5 4",
  strumDown: "M4 3v10M8 3v10M12 3v7.5M9.75 10.5L12 13l2.25-2.5",
  strumUp: "M4 3v10M8 3v10M12 13V5.5M9.75 5.5L12 3l2.25 2.5",
  breath: "M2 6h7a2 2 0 1 0-2-2M2 9h10a2 2 0 1 1-2 2M2 12h4",

  // Instruments.
  piano: "M2.5 3h11v10h-11zM6.2 13V8.5M9.8 13V8.5M5.2 3v5.5h2V3M8.8 3v5.5h2V3",
  drum: "M2.5 6.5c0-1.4 2.5-2.5 5.5-2.5s5.5 1.1 5.5 2.5S11 9 8 9 2.5 7.9 2.5 6.5zM2.5 6.5v4.5c0 1.4 2.5 2.5 5.5 2.5s5.5-1.1 5.5-2.5V6.5M10 5.5L14 2",
  guitar: "M9.5 6.5L13.5 2.5M12.5 1.75l1.75 1.75M9.5 6.5c1.5 1.5.5 2.5-.25 3S8.5 11 7.5 12.25s-3 1.5-4.25.25S2.25 9.25 3.75 8.25 5.75 8 6.5 6.75s1.5-1.75 3-.25zM5.75 10.25h.01",
  bass: "M5 2.5c0 3.5 6 3 6 6.5 0 2.5-2 4-4.5 4.5M5 2.5v3.5M12.75 5.5h.01M12.75 8.5h.01",
  flute: "M2 13L13 2M11 2.5l2.5 2.5M8.75 7.25h.01M6.75 9.25h.01M4.75 11.25h.01M13.5 5L4.5 14 2 11.5",
  pad: "M2 10c2-4 4-4 6 0s4 4 6 0M2 6c2-4 4-4 6 0s4 4 6 0",
  lead: "M2 12L7 4v8l5-8v8",
  strings: "M5 2v12M8 2v12M11 2v12M2 10l12-4",
  voices:
    "M5.75 2.75a2.25 2.25 0 1 0 0 4.5 2.25 2.25 0 0 0 0-4.5zM1.5 13.25c.25-2.5 1.75-3.75 4.25-3.75s4 1.25 4.25 3.75M10.5 3a2.25 2.25 0 0 1 0 4M12 9.75c1.5.5 2.35 1.65 2.5 3.5",
  mic: "M8 1.75a2 2 0 0 0-2 2v4a2 2 0 0 0 4 0v-4a2 2 0 0 0-2-2zM3.75 7.5a4.25 4.25 0 0 0 8.5 0M8 11.75v2.5",

  // Composing.
  chords: "M2 5h3.5v6H2zM6.75 5h2.5v6h-2.5zM10.5 5H14v6h-3.5z",
  sections: "M2 3h5v4.25H2zM8.5 3H14v4.25H8.5zM2 8.75h8V13H2zM11.5 8.75H14V13h-2.5z",
  tried: "M8 2.75A5.25 5.25 0 1 1 3.4 5.5M2.75 2.75V5.75h3M8 5.25V8l2 1.5",
  scale: "M2 13h2.75v-2.75H7.5V7.5h2.75V4.75H13V2.5",
  target: "M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM8 6a2 2 0 1 0 0 4 2 2 0 0 0 0-4z",
  parts: "M2.5 3h4v10h-4zM9.5 3h4v4h-4zM9.5 9h4v4h-4z",

  // Effects and flavors.
  room: "M2.5 13.5v-11h11v11zM2.5 13.5l3.5-3.5v-4L2.5 2.5M13.5 13.5L10 10V6l3.5-3.5M6 6h4v4H6z",
  hall: "M1.5 13.5V7a6.5 6.5 0 0 1 13 0v6.5M4.5 13.5V8a3.5 3.5 0 0 1 7 0v5.5M1.5 13.5h13",
  echo: "M2.5 3v10M6.25 4.5v7M9.75 6v4M13 7.25v1.5",
  warm: "M8 14c-3 0-4.5-2-4.5-4.25C3.5 7 6 6 6.5 2c3 1 3.5 3.5 3 5 1-.25 1.5-1 1.5-1.75 1 1.25 1.5 2.75 1.5 4.5C12.5 12 11 14 8 14z",
  punch: "M2 12.5h2V4h1.5v5H8v3.5h6",
  wide: "M8 5v6M5.5 5L2 8l3.5 3M10.5 5L14 8l-3.5 3",
  eq: "M1.5 10c2 0 2.5-5.5 5-5.5S9 11 11 11s2-2.5 3.5-2.5",
  filter: "M1.5 5H8c2.5 0 3 6.5 6 7",
  throughZero: "M1.5 8h13M3 13L13 3",
  limiter: "M1.5 4.5h13M3 13V8M6 13V4.5M9 13V6.5M12 13V4.5",
  output: "M2 8h8M7 5l3 3-3 3M13.5 3v10",
  bus: "M2 3.5h3L9 8h5M2 12.5h3L9 8",
  freeze: "M8 2v12M2.8 5l10.4 6M13.2 5L2.8 11M6.25 3L8 4.75 9.75 3M6.25 13L8 11.25 9.75 13",
  plate: "M2.5 4h11v8h-11zM5.25 6.5v3M8 6.5v3M10.75 6.5v3",
  link: "M6.5 9.5l3-3M7 4.75l1.5-1.5a2.8 2.8 0 0 1 4 4L11 8.75M9 11.25l-1.5 1.5a2.8 2.8 0 0 1-4-4L5 7.25",

  // The shapes a filter lets through, and an EQ band's.
  lowPass: "M1.5 5H8c2.5 0 3 6.5 6 7",
  highPass: "M14.5 5H8C5.5 5 5 11.5 2 12",
  bandPass: "M1.5 12.5C5 12 5.5 4 8 4s3 8 6.5 8.5",
  slope: "M1.5 4.5H6l5.5 9M9 4.5h5.5",
  notch: "M1.5 4.5C6 4.5 7 6 8 12.5c1-6.5 2-8 6.5-8",
  bell: "M1.5 10H4c2 0 2-6 4-6s2 6 4 6h2.5",
  lowShelf: "M1.5 5H4c3 0 3 5.5 6 5.5h4.5",
  highShelf: "M14.5 5H12c-3 0-3 5.5-6 5.5H1.5",

  // How each distortion bends the sound: in across, out up.
  tape: "M2 13C7 13 5 3 14 3",
  tube: "M2 11.5c4.5 0 4.5-1.5 6-4S11 3 14 3",
  hardClip: "M2 12.5h3.5l5-9H14",
  fold: "M2 6.5l2.5 6L11 3.5l3 6",

  // The instrument families.
  organ: "M3 12V6.5M5.5 12V4.25M8 12V2.5M10.5 12V4.25M13 12V6.5M1.5 14h13",

  // Sound pages.
  notes: "M2 13L5 3l2.5 5H11l3 5",
  lfo: "M1.5 8c0-3 1-4.5 2.25-4.5S6 5 6 8s1 4.5 2.25 4.5S10.5 11 10.5 8s1-4.5 2.25-4.5",
  connections: "M3.5 2.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM12.5 9.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM5.5 4.5H8v7h2.5",
  amp: "M2.5 3h11v10h-11zM5 5.25h.01M7.5 5.25h.01M11 5.25h.01M8 7a2.25 2.25 0 1 0 0 4.5A2.25 2.25 0 0 0 8 7z",
  live: "M8 7a1 1 0 1 0 0 2 1 1 0 0 0 0-2zM5 5a4.25 4.25 0 0 0 0 6M11 5a4.25 4.25 0 0 1 0 6M2.75 3a7.25 7.25 0 0 0 0 10M13.25 3a7.25 7.25 0 0 1 0 10",
  nextNote: "M2 8h7M6 5l3 3-3 3M11 4.5h3v7h-3z",

  // The rail.
  learn: "M8 3L1.5 6 8 9l6.5-3zM4 7.25v3.5c1 1.25 2.5 1.75 4 1.75s3-.5 4-1.75v-3.5M14.5 6v4",
  chats: "M2.5 3h11v7.5H8L4.75 13.5v-3H2.5z",
  memory: "M5 2.5h6a1.5 1.5 0 0 1 1.5 1.5v9.5L8 11l-4.5 2.5V4A1.5 1.5 0 0 1 5 2.5z",
  newChat: "M8 2.75H4A1.5 1.5 0 0 0 2.5 4.25v7.5A1.5 1.5 0 0 0 4 13.25h7.5a1.5 1.5 0 0 0 1.5-1.5V8M11.5 2v4M9.5 4h4",
  type: "M3 3.5h10M8 3.5v9.5M6 13h4M3 3.5V5M13 3.5V5",
  hum: "M5.5 12a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0zM5.5 12V3l8-1.25V10M13.5 10.25a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0z",
  attach: "M13 7.25L7.75 12.5a3 3 0 0 1-4.25-4.25l5.5-5.5a2 2 0 0 1 2.85 2.85L6.5 11a1 1 0 0 1-1.4-1.4L9.75 5",
  key: "M10.5 2.5a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM8.25 7.75L2.75 13.25M4.5 11.5l1.75 1.75",
  person: "M8 2.5a2.75 2.75 0 1 0 0 5.5 2.75 2.75 0 0 0 0-5.5zM2.75 13.75c.5-2.75 2.5-4 5.25-4s4.75 1.25 5.25 4",
  think: "M5.5 11.5C4 10.5 3.25 9 3.25 7.25a4.75 4.75 0 0 1 9.5 0c0 1.75-.75 3.25-2.25 4.25v1.75h-5zM6.5 15h3",
  ear: "M4 6.25a4 4 0 0 1 8 0c0 3-2.75 3.25-2.75 5.5A2 2 0 0 1 7 13.75c-1 0-1.75-.5-2-1.25M6.25 6.5a1.75 1.75 0 0 1 3.5 0c0 1.25-1.25 1.5-1.25 2.5",
  hands: "M2.5 9V6M4.5 9V4.5M6.5 9V6M2.5 9c0 2.5 1 4 2 4s2-1.5 2-4M9.5 9V6M11.5 9V4.5M13.5 9V6M9.5 9c0 2.5 1 4 2 4s2-1.5 2-4",
};

export type IconName = keyof typeof ICONS;

// Drawn solid, with no line: small shapes that read better filled.
const FILLED: IconName[] = ["play", "pause", "stop", "record"];

export function isFilled(name: IconName): boolean {
  return FILLED.includes(name);
}

// Words in a track's or sound's name, and the instrument each means, most
// telling first: "Bass Guitar" is a bass.
const NAME_WORDS: { word: string; icon: IconName }[] = [
  { word: "drum", icon: "drum" },
  { word: "taiko", icon: "drum" },
  { word: "bass", icon: "bass" },
  { word: "piano", icon: "piano" },
  { word: "keys", icon: "piano" },
  { word: "organ", icon: "pad" },
  { word: "pad", icon: "pad" },
  { word: "string", icon: "strings" },
  { word: "cello", icon: "strings" },
  { word: "violin", icon: "strings" },
  { word: "guitar", icon: "guitar" },
  { word: "electric", icon: "guitar" },
  { word: "acoustic", icon: "guitar" },
  { word: "riff", icon: "guitar" },
  { word: "flute", icon: "flute" },
  { word: "bansuri", icon: "flute" },
  { word: "lead", icon: "lead" },
  { word: "pluck", icon: "lead" },
  { word: "choir", icon: "voices" },
  { word: "vocal", icon: "mic" },
  { word: "voice", icon: "mic" },
];

// The icon for a track or a sound named `name`: its instrument, or a wave
// when the name says nothing.
export function instrumentIcon(name: string, drums: boolean): IconName {
  if (drums) {
    return "drum";
  }
  // Word by word, as "monkeys" isn't keys.
  const words = name.toLowerCase().split(/[^a-z]+/);
  for (const each of NAME_WORDS) {
    if (words.some((word) => word.startsWith(each.word))) {
      return each.icon;
    }
  }
  return "sound";
}
