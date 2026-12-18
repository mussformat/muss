"""Reads MIDI files with mido, an independent reader, and compares the result with `muss smf --json`.

    python crosscheck.py path/to/muss            # the corpus: corpus/midi/{export,read,invalid}

Every file must read the same in both, or be refused by both. The known differences, each with its reason,
are listed in KNOWN below; a difference not listed there, or a listed one that disappeared, fails the run.
"""
import json, pathlib, subprocess, sys

import mido

ROOT = pathlib.Path(__file__).resolve().parents[2]
MUSS = sys.argv[1]

# mido is stricter in two places and more lenient in others; these are the cases where the two
# readers are expected to disagree. (file, what happens)
KNOWN = {
    'read/unknown-chunk.mid': 'mido refuses chunks other than MTrk; the SMF specification says to skip them',
    'read/sysex-and-meta.mid': 'mido refuses an F7 escape carrying bytes of 0x80 and above',
    'invalid/format-3.mid': 'mido reads a format number above 2',
    'invalid/smpte-division.mid': 'mido reads an SMPTE division as ticks',
    'invalid/zero-division.mid': 'mido reads a division of 0',
    'invalid/five-byte-delta.mid': 'mido reads a variable-length number longer than 4 bytes',
    'invalid/realtime-byte.mid': 'mido skips a real-time byte inside a track',
    'invalid/running-status-after-meta.mid': 'mido keeps running status across a meta event',
    'invalid/extra-track.mid': 'mido reads more tracks than the header counts',
    'invalid/format-0-two-tracks.mid': 'mido reads a format 0 file with two tracks',
}

KEYS = {  # mido key names -> (sharps, minor)
}
for sharps, (maj, mnr) in zip(range(-7, 8), [
    ('Cb', 'Abm'), ('Gb', 'Ebm'), ('Db', 'Bbm'), ('Ab', 'Fm'), ('Eb', 'Cm'), ('Bb', 'Gm'), ('F', 'Dm'),
    ('C', 'Am'), ('G', 'Em'), ('D', 'Bm'), ('A', 'F#m'), ('E', 'C#m'), ('B', 'G#m'), ('F#', 'D#m'), ('C#', 'A#m')]):
    KEYS[maj] = (sharps, False); KEYS[mnr] = (sharps, True)
TEXT = {'text': 1, 'copyright': 2, 'track_name': 3, 'instrument_name': 4, 'lyrics': 5, 'marker': 6, 'cue_marker': 7}

def ours(path):
    out = subprocess.run([MUSS, 'smf', '--json', path], capture_output=True, text=True)
    if out.returncode != 0:
        return None
    return json.loads(out.stdout)

def theirs(path):
    f = mido.MidiFile(path, clip=False)
    tracks = []
    for t in f.tracks:
        tick = 0; events = []; end = None
        for m in t:
            tick += m.time
            d = {'tick': tick}
            ty = m.type
            if ty == 'end_of_track': end = tick; break
            if ty == 'note_on': d.update(type='note-on', channel=m.channel, key=m.note, velocity=m.velocity)
            elif ty == 'note_off': d.update(type='note-off', channel=m.channel, key=m.note, velocity=m.velocity)
            elif ty == 'polytouch': d.update(type='key-pressure', channel=m.channel, key=m.note, pressure=m.value)
            elif ty == 'control_change': d.update(type='control-change', channel=m.channel, controller=m.control, value=m.value)
            elif ty == 'program_change': d.update(type='program-change', channel=m.channel, program=m.program)
            elif ty == 'aftertouch': d.update(type='channel-pressure', channel=m.channel, pressure=m.value)
            elif ty == 'pitchwheel': d.update(type='pitch-bend', channel=m.channel, value=m.pitch + 8192)
            elif ty == 'set_tempo': d.update(type='tempo', microsPerQuarter=m.tempo)
            elif ty == 'time_signature':
                d.update(type='time-signature', numerator=m.numerator, denominatorPower=m.denominator.bit_length() - 1,
                         clocksPerClick=m.clocks_per_click, thirtySecondsPerQuarter=m.notated_32nd_notes_per_beat)
            elif ty == 'key_signature':
                s, mi = KEYS[m.key]; d.update(type='key-signature', sharps=s, minor=mi)
            elif ty in TEXT:
                d.update(type='text', meta=TEXT[ty], text=getattr(m, 'text', None) if hasattr(m, 'text') else m.name)
            elif ty == 'sysex': d.update(type='sys-ex', data=list(m.data) + [0xF7])
            elif ty == 'unknown_meta': d.update(type='meta', meta=m.type_byte, data=list(m.data))
            elif ty == 'sequencer_specific': d.update(type='meta', meta=0x7F, data=list(m.data))
            elif ty == 'midi_port': d.update(type='meta', meta=0x21, data=[m.port])
            else: d.update(type='mido:' + ty)
            events.append(d)
        tracks.append({'events': events, 'end': end if end is not None else tick})
    return {'format': f.type, 'division': f.ticks_per_beat, 'tracks': tracks}


def compare(path):
    """None when both agree (both refuse included), else a line saying how they differ."""
    a = ours(path)
    try:
        b = theirs(path)
    except Exception as e:  # mido raises on what it refuses
        b, why = None, repr(e)
    if a is None and b is None:
        return None
    if a is None or b is None:
        return f'one refuses (ours: {a is None}, mido: {b is None})'
    # mido decodes text as Latin-1; compare ours through the same bytes.
    for t in a['tracks']:
        for e in t['events']:
            if e['type'] == 'text':
                raw = e['text'].encode('utf-8') if isinstance(e['text'], str) else bytes(e['text'])
                e['text'] = raw.decode('latin-1')
    if a == b:
        return None
    for ta, tb in zip(a['tracks'], b['tracks']):
        for x, y in zip(ta['events'], tb['events']):
            if x != y:
                return f'ours {x} | mido {y}'
    return 'track or event counts differ'


files = sorted(p for d in ('export', 'read', 'invalid') for p in (ROOT / 'corpus/midi' / d).glob('*.mid'))
failures, seen = [], set()
for path in files:
    name = path.relative_to(ROOT / 'corpus/midi').as_posix()
    diff = compare(path)
    if diff is None and name in KNOWN:
        failures.append(f'{name}: listed as a known difference, but the readers now agree')
    elif diff is not None and name not in KNOWN:
        failures.append(f'{name}: {diff}')
    elif diff is not None:
        seen.add(name)
missing = sorted(set(KNOWN) - {p.relative_to(ROOT / 'corpus/midi').as_posix() for p in files})
failures += [f'{name}: listed as a known difference, but there is no such file' for name in missing]
print(f'{len(files)} files: {len(files) - len(seen) - len(failures)} agree, {len(seen)} known differences, '
      f'{len(failures)} failures')
for f in failures:
    print('  ' + f)
sys.exit(1 if failures else 0)
