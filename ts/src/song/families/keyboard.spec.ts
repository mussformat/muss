import { describe, expect, it } from 'vitest'

import { perform } from '../../music/perform'
import { checkSong } from '../check'
import { issueLine } from '../fixtures.spec-helpers'
import { parseWork } from '../parse-work'
import { printWork } from '../print-work'
import { arrangement } from '../project'
import { DEFAULT_FAMILIES } from '../read'
import { songTimeline } from '../timeline'
import type { KeyNote, SongDoc } from '../types'
import { CORE_FAMILIES } from './core'
import { KEYBOARD, keyPitchOf } from './keyboard'
import { keyboardMusic } from './keyboard-music'

const ALL = { families: CORE_FAMILIES }

/** A one-arrangement piano work around `bars`. */
const piano = (bars: string, track = '  instrument: piano-88\n  voices: rh lh') =>
  [
    'muss 1',
    '',
    'meta',
    '  id: keys',
    '  title: Keys',
    '  composer: X',
    '  license: CC0-1.0',
    '  source: own',
    '  tempo: 120',
    '  meter: 4/4',
    '',
    'track piano',
    '  family: keyboard',
    track,
    '',
    'arrangement keys',
    '  track: piano',
    'section a',
    bars,
    'form a',
    '',
  ].join('\n')

const issues = (bars: string, track?: string) => {
  const r = parseWork(piano(bars, track), ALL)
  return (r.ok ? r.warnings : r.issues).map((i) => issueLine(i).split(' ').slice(1).join(' '))
}

const song = (bars: string, track?: string): SongDoc<KeyNote> => {
  const r = parseWork(piano(bars, track), ALL)
  if (!r.ok) throw new Error(r.issues.map(issueLine).join('\n'))
  return arrangement(r.work, 'keys') as SongDoc<KeyNote>
}

describe('keyboard: the atom is the sounding pitch, spelled', () => {
  it('reads the spelling and the techniques, and prints them back canonically', () => {
    const text = piano(
      '| rh: :4 C4{g st f 2} (G3 E4 C4){roll} B#3{x-acme-glide 2} Cb4{roll} & lh: :1 C3',
    )
    const r = parseWork(text, ALL)
    if (!r.ok) throw new Error(r.issues.map(issueLine).join('\n'))
    // An `x-…` technique is an extension: kept, silently; the pedal is warned.
    expect(r.warnings).toEqual([])
    expect(issues('| rh: :1 C4{ped} & lh: :1 C3')).toEqual(['warning unknown-effect effect=ped'])
    const printed = printWork(r.work, ALL)
    expect(printed).toContain(
      '| rh: :4 C4{f 2 st g} (G3 C4 E4){roll} B#3{x-acme-glide 2} Cb4{roll} & lh: :1 C3',
    )
    const again = parseWork(printed, ALL)
    expect(again.ok && again.work).toStrictEqual(r.work)
  })

  it('names a broken atom, finger, technique or chord', () => {
    expect(issues('| rh: :1 H4 & lh: :1 C3')).toEqual(['error bad-note'])
    expect(issues('| rh: :1 C & lh: :1 C3')).toEqual(['error bad-note'])
    expect(issues('| rh: :1 C9 & lh: :1 C3')).toEqual([
      'error pitch-out-of-range high=C8 low=A0 pitch=C9',
    ])
    for (const f of ['f 0', 'f 6', 'f 2.5', 'f', 'f 1 2'])
      expect(issues(`| rh: :1 C4{${f}} & lh: :1 C3`).map((i) => i.split(' ')[1])).toEqual([
        'bad-finger',
      ])
    for (const fx of ['t 1', 'st 2', 'g 1'])
      expect(issues(`| rh: :1 C4{${fx}} & lh: :1 C3`)).toEqual([
        `error bad-effect effect=${fx.split(' ')[0]}`,
      ])
    expect(issues('| rh: :1 C4{st st} & lh: :1 C3')).toEqual(['error duplicate-effect effect=st'])
    expect(issues('| rh: :1 (C4 E4){roll 2} & lh: :1 C3')).toEqual(['error bad-effect effect=roll'])
    expect(issues('| rh: :1 (Dbb4 C4) & lh: :1 C3')).toEqual(['error pitch-twice pitch=C4'])
  })

  it('the hands are the voices: required, and only rh lh rh2 lh2', () => {
    expect(issues('| :1 C4', '  instrument: piano-88')).toEqual([
      'error missing-track-key key=voices',
    ])
    expect(issues('| :1 C4', '  instrument: piano-88\n  voices: top')).toEqual(['error bad-voices'])
  })

  it('an instrument of unknown range takes any pitch; the default registry reads keys opaque', () => {
    expect(issues('| rh: :1 C-1 & lh: :1 G9', '  instrument: synth\n  voices: rh lh')).toEqual([])
    const r = parseWork(piano('| rh: :1 C4 & lh: :1 C3'), { families: DEFAULT_FAMILIES })
    expect(r.ok && r.warnings.map((i) => i.code)).toEqual(['opaque-family'])
  })

  it('a hand is its label, not its place in the bar: ties and voices follow the hand', () => {
    const bars = '| rh: :1 C4 & lh: :1 C3\n| lh: :1 C3{t} & rh: :1 C4{t}'
    expect(issues(bars)).toEqual([])
    expect(issues('| rh: :1 C4 & lh: :1 C3\n| lh: :1 E3{t} & rh: :1 C4')).toEqual([
      'error tie-without-origin pitch=E3',
    ])
    // A hand that rests a bar holds nothing over it.
    expect(issues('| rh: :1 C4 & lh: :1 C3\n| rh: :1 C4\n| rh: :1 C4 & lh: :1 C3{t}')).toEqual([
      'error tie-without-origin pitch=C3',
    ])
    const doc = song(bars)
    const events = perform(keyboardMusic(doc, songTimeline(doc))).events
    expect(events.map((e) => [e.value.hand, e.value.voice, e.value.at.voice])).toEqual([
      ['rh', 0, 0],
      ['lh', 1, 1],
      ['lh', 1, 0],
      ['rh', 0, 1],
    ])
  })

  it('a family without `noteArgs` still has its ties checked', () => {
    const doc = song('| rh: :2 C4 C4{t} & lh: :1 C3')
    const never = { ...KEYBOARD, continues: () => false }
    delete (never as { noteArgs?: unknown }).noteArgs
    expect(checkSong(doc, never).map((p) => [p.code, p.args])).toEqual([
      ['tie-without-origin', undefined],
    ])
  })

  it('a tie continues the same sounding pitch of the previous beat in its voice', () => {
    expect(issues('| rh: :2 C4 B#3{t} & lh: :1 C3')).toEqual([])
    expect(issues('| rh: :2 C4 D4{t} & lh: :1 C3')).toEqual(['error tie-without-origin pitch=D4'])
  })
})

describe('keyboard: the notes as Music', () => {
  it('plays the hands with their sounding pitches; a roll is marked; the hands are in order', () => {
    const doc = song('| rh: :2 E4 (C4 G4){roll} & lh: :1 C3\n| rh: :1 r & lh: :1 r')
    const events = perform(keyboardMusic(doc, songTimeline(doc))).events
    expect(
      events.map((e) => [e.tick, e.dur, e.value.midi, e.value.hand, e.value.roll ?? false]),
    ).toEqual([
      [0, 1920, 64, 'rh', false],
      [0, 3840, 48, 'lh', false],
      [1920, 1920, 60, 'rh', true],
      [1920, 1920, 67, 'rh', true],
    ])
    expect(events[0]!.value.at).toEqual({ section: 0, bar: 0, voice: 0, beat: 0, note: 0 })
  })

  it('a bar without beats rests; a voice without hands has none', () => {
    const doc = song('| rh: :1 C4', '  instrument: synth\n  voices: rh')
    const bare = { ...doc, track: { ...doc.track, voices: undefined } }
    const plain = {
      ...bare,
      sections: [
        {
          ...doc.sections[0]!,
          bars: [{ ...doc.sections[0]!.bars[0]!, labels: undefined }, { voices: [] }],
        },
      ],
    } as unknown as SongDoc<KeyNote>
    const events = perform(keyboardMusic(plain, songTimeline(plain))).events
    expect(events.map((e) => [e.tick, e.value.hand])).toEqual([[0, undefined]])
  })

  it('labelled hands without `voices:` in the track: the voice is the place in the bar', () => {
    const doc = song('| lh: :1 C3 & rh: :1 C4')
    const bare = { ...doc, track: { ...doc.track, voices: undefined } } as SongDoc<KeyNote>
    const voices = (d: SongDoc<KeyNote>) =>
      perform(keyboardMusic(d, songTimeline(d))).events.map((e) => [e.value.hand, e.value.voice])
    expect(voices(doc)).toEqual([
      ['lh', 1],
      ['rh', 0],
    ])
    expect(voices(bare)).toEqual([
      ['lh', 0],
      ['rh', 1],
    ])
  })

  it('notes of another family have no pitch: they are skipped, a beat of none rests', () => {
    const doc = song('| rh: :2 (C4 E4) G4 & lh: :1 C3')
    const bar = doc.sections[0]!.bars[0]!
    const [chord, single] = bar.voices[0]!
    const tab = { string: 0, fret: 3 } as unknown as KeyNote
    const mixed = {
      ...doc,
      sections: [
        {
          ...doc.sections[0]!,
          bars: [
            {
              ...bar,
              voices: [
                [
                  { ...chord!, notes: [tab, ...chord!.notes] },
                  { ...single!, notes: [tab] },
                ],
                bar.voices[1]!,
              ],
            },
          ],
        },
      ],
    } as SongDoc<KeyNote>
    const t = songTimeline(mixed)
    const events = perform(keyboardMusic(mixed, t)).events
    expect(events.map((e) => [e.tick, e.value.midi, e.value.at.note])).toEqual([
      [0, 60, 1],
      [0, 64, 2],
      [0, 48, 0],
    ])
  })

  it('the sounding pitch is MIDI, whatever the spelling', () => {
    const pitch = (text: string) =>
      song(`| rh: :1 ${text} & lh: :1 C3`).sections[0]!.bars[0]!.voices[0]![0]!.notes[0]!
    expect(keyPitchOf(pitch('C4'))).toBe(60)
    expect(keyPitchOf(pitch('B#3'))).toBe(60)
    expect(keyPitchOf(pitch('Bb2'))).toBe(46)
    expect(keyPitchOf(pitch('A0'))).toBe(21)
  })
})
