// The table of `spec/instruments.json`, written by `tools/registry/gen.mjs` (a test holds the two
// equal). Do not edit by hand.
import type { Instrument } from './instruments'

/** Every instrument of the registry, in the order of `spec/instruments.json`. */
export const INSTRUMENT_TABLE: readonly Instrument[] = [
  {
    id: 'guitar-6-std',
    family: 'fretted',
    name: 'Six-string guitar',
    strings: 6,
    frets: 24,
    tunings: [
      {
        id: 'standard',
        name: 'Standard',
        pitches: [
          { step: 'E', alter: 0, octave: 2 },
          { step: 'A', alter: 0, octave: 2 },
          { step: 'D', alter: 0, octave: 3 },
          { step: 'G', alter: 0, octave: 3 },
          { step: 'B', alter: 0, octave: 3 },
          { step: 'E', alter: 0, octave: 4 },
        ],
      },
      {
        id: 'drop-d',
        name: 'Drop D',
        pitches: [
          { step: 'D', alter: 0, octave: 2 },
          { step: 'A', alter: 0, octave: 2 },
          { step: 'D', alter: 0, octave: 3 },
          { step: 'G', alter: 0, octave: 3 },
          { step: 'B', alter: 0, octave: 3 },
          { step: 'E', alter: 0, octave: 4 },
        ],
      },
      {
        id: 'eb-std',
        name: 'E flat standard (half step down)',
        pitches: [
          { step: 'E', alter: -1, octave: 2 },
          { step: 'A', alter: -1, octave: 2 },
          { step: 'D', alter: -1, octave: 3 },
          { step: 'G', alter: -1, octave: 3 },
          { step: 'B', alter: -1, octave: 3 },
          { step: 'E', alter: -1, octave: 4 },
        ],
      },
      {
        id: 'd-std',
        name: 'D standard (whole step down)',
        pitches: [
          { step: 'D', alter: 0, octave: 2 },
          { step: 'G', alter: 0, octave: 2 },
          { step: 'C', alter: 0, octave: 3 },
          { step: 'F', alter: 0, octave: 3 },
          { step: 'A', alter: 0, octave: 3 },
          { step: 'D', alter: 0, octave: 4 },
        ],
      },
      {
        id: 'drop-c',
        name: 'Drop C',
        pitches: [
          { step: 'C', alter: 0, octave: 2 },
          { step: 'G', alter: 0, octave: 2 },
          { step: 'C', alter: 0, octave: 3 },
          { step: 'F', alter: 0, octave: 3 },
          { step: 'A', alter: 0, octave: 3 },
          { step: 'D', alter: 0, octave: 4 },
        ],
      },
      {
        id: 'open-g',
        name: 'Open G',
        pitches: [
          { step: 'D', alter: 0, octave: 2 },
          { step: 'G', alter: 0, octave: 2 },
          { step: 'D', alter: 0, octave: 3 },
          { step: 'G', alter: 0, octave: 3 },
          { step: 'B', alter: 0, octave: 3 },
          { step: 'D', alter: 0, octave: 4 },
        ],
      },
      {
        id: 'dadgad',
        name: 'DADGAD',
        pitches: [
          { step: 'D', alter: 0, octave: 2 },
          { step: 'A', alter: 0, octave: 2 },
          { step: 'D', alter: 0, octave: 3 },
          { step: 'G', alter: 0, octave: 3 },
          { step: 'A', alter: 0, octave: 3 },
          { step: 'D', alter: 0, octave: 4 },
        ],
      },
    ],
  },
  {
    id: 'guitar-7-std',
    family: 'fretted',
    name: 'Seven-string guitar',
    strings: 7,
    frets: 24,
    tunings: [
      {
        id: 'standard',
        name: 'Standard',
        pitches: [
          { step: 'B', alter: 0, octave: 1 },
          { step: 'E', alter: 0, octave: 2 },
          { step: 'A', alter: 0, octave: 2 },
          { step: 'D', alter: 0, octave: 3 },
          { step: 'G', alter: 0, octave: 3 },
          { step: 'B', alter: 0, octave: 3 },
          { step: 'E', alter: 0, octave: 4 },
        ],
      },
      {
        id: 'drop-a',
        name: 'Drop A',
        pitches: [
          { step: 'A', alter: 0, octave: 1 },
          { step: 'E', alter: 0, octave: 2 },
          { step: 'A', alter: 0, octave: 2 },
          { step: 'D', alter: 0, octave: 3 },
          { step: 'G', alter: 0, octave: 3 },
          { step: 'B', alter: 0, octave: 3 },
          { step: 'E', alter: 0, octave: 4 },
        ],
      },
    ],
  },
  {
    id: 'guitar-12-std',
    family: 'fretted',
    name: 'Twelve-string guitar',
    strings: 12,
    frets: 20,
    tunings: [
      {
        id: 'standard',
        name: 'Standard, in courses (octave string first in the four lower ones)',
        pitches: [
          { step: 'E', alter: 0, octave: 3 },
          { step: 'E', alter: 0, octave: 2 },
          { step: 'A', alter: 0, octave: 3 },
          { step: 'A', alter: 0, octave: 2 },
          { step: 'D', alter: 0, octave: 4 },
          { step: 'D', alter: 0, octave: 3 },
          { step: 'G', alter: 0, octave: 4 },
          { step: 'G', alter: 0, octave: 3 },
          { step: 'B', alter: 0, octave: 3 },
          { step: 'B', alter: 0, octave: 3 },
          { step: 'E', alter: 0, octave: 4 },
          { step: 'E', alter: 0, octave: 4 },
        ],
      },
    ],
  },
  {
    id: 'bass-4-std',
    family: 'fretted',
    name: 'Four-string bass',
    strings: 4,
    frets: 24,
    tunings: [
      {
        id: 'standard',
        name: 'Standard',
        pitches: [
          { step: 'E', alter: 0, octave: 1 },
          { step: 'A', alter: 0, octave: 1 },
          { step: 'D', alter: 0, octave: 2 },
          { step: 'G', alter: 0, octave: 2 },
        ],
      },
      {
        id: 'drop-d',
        name: 'Drop D',
        pitches: [
          { step: 'D', alter: 0, octave: 1 },
          { step: 'A', alter: 0, octave: 1 },
          { step: 'D', alter: 0, octave: 2 },
          { step: 'G', alter: 0, octave: 2 },
        ],
      },
    ],
  },
  {
    id: 'bass-5-std',
    family: 'fretted',
    name: 'Five-string bass',
    strings: 5,
    frets: 24,
    tunings: [
      {
        id: 'standard',
        name: 'Standard',
        pitches: [
          { step: 'B', alter: 0, octave: 0 },
          { step: 'E', alter: 0, octave: 1 },
          { step: 'A', alter: 0, octave: 1 },
          { step: 'D', alter: 0, octave: 2 },
          { step: 'G', alter: 0, octave: 2 },
        ],
      },
    ],
  },
  {
    id: 'bass-6-std',
    family: 'fretted',
    name: 'Six-string bass',
    strings: 6,
    frets: 24,
    tunings: [
      {
        id: 'standard',
        name: 'Standard',
        pitches: [
          { step: 'B', alter: 0, octave: 0 },
          { step: 'E', alter: 0, octave: 1 },
          { step: 'A', alter: 0, octave: 1 },
          { step: 'D', alter: 0, octave: 2 },
          { step: 'G', alter: 0, octave: 2 },
          { step: 'C', alter: 0, octave: 3 },
        ],
      },
    ],
  },
  {
    id: 'ukulele-std',
    family: 'fretted',
    name: 'Ukulele',
    strings: 4,
    frets: 18,
    tunings: [
      {
        id: 'standard',
        name: 'Standard, re-entrant (high G)',
        pitches: [
          { step: 'G', alter: 0, octave: 4 },
          { step: 'C', alter: 0, octave: 4 },
          { step: 'E', alter: 0, octave: 4 },
          { step: 'A', alter: 0, octave: 4 },
        ],
      },
      {
        id: 'low-g',
        name: 'Low G',
        pitches: [
          { step: 'G', alter: 0, octave: 3 },
          { step: 'C', alter: 0, octave: 4 },
          { step: 'E', alter: 0, octave: 4 },
          { step: 'A', alter: 0, octave: 4 },
        ],
      },
    ],
  },
  {
    id: 'piano-88',
    family: 'keyboard',
    name: 'Piano, 88 keys',
    range: [
      { step: 'A', alter: 0, octave: 0 },
      { step: 'C', alter: 0, octave: 8 },
    ],
  },
  {
    id: 'piano-61',
    family: 'keyboard',
    name: 'Keyboard, 61 keys',
    range: [
      { step: 'C', alter: 0, octave: 2 },
      { step: 'C', alter: 0, octave: 7 },
    ],
  },
]
