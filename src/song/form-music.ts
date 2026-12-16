import type { Music } from '../music/music'
import { mark, seq } from '../music/music'
import type { PlayedBar, SongTimeline } from './timeline'

/**
 * The voice a written voice of `bar` is: its label's place in the track's `voices:` (a hand is the
 * same voice in every bar, whatever its place there), else its place in the bar.
 */
export function voiceOf(
  track: { readonly voices?: readonly string[] },
  bar: { readonly labels?: readonly string[] },
  written: number,
): number {
  const label = bar.labels?.[written]
  const i = label === undefined ? -1 : (track.voices?.indexOf(label) ?? -1)
  return i === -1 ? written : i
}

/** The form as `Music`: every entry a `mark`ed `seq` of its played bars (`bar(played, index)`). */
export function formMusic<T>(
  t: SongTimeline,
  bar: (b: PlayedBar, index: number) => Music<T>,
): Music<T> {
  return seq(
    ...t.sections.map((s) => {
      const bars: Music<T>[] = []
      for (let i = s.first; i <= s.last; i++) bars.push(bar(t.bars[i]!, i))
      return mark(s.sectionId, seq(...bars))
    }),
  )
}
