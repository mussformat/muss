//! Between the file and the playable song: [`arrangement`] projects one arrangement to a [`SongDoc`] —
//! the defaults of the work resolved, a follower's skipped sections, names and roles taken along
//! `follows`, the form of the leader; [`embed`] is the work of that one arrangement, so a fragment
//! prints as a file. Law W1: `arrangement(embed(s), s.arrangement)` equals `s`.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::sha256::sha256;
use super::types::{
    Arrangement, CommentMap, SongBar, SongDoc, SongMeta, SongSection, WorkDoc, WorkMeta,
};
use super::values::print_meter;
use crate::js;

/// Indices of `id` and the arrangements it follows, nearest first.
pub(crate) fn chain_indices(work: &WorkDoc, id: &str) -> Vec<usize> {
    let mut chain = Vec::new();
    let mut a = work.arrangements.iter().position(|x| x.id == id);
    // The reader guarantees: earlier, no cycle; a model built otherwise stops at a repeat.
    while let Some(i) = a {
        if chain.contains(&i) {
            break;
        }
        chain.push(i);
        a = work.arrangements[i]
            .follows
            .as_ref()
            .and_then(|lead| work.arrangements.iter().position(|x| x.id == *lead));
    }
    chain
}

/// `id` and the arrangements it follows, nearest first.
pub fn chain_of<'a>(work: &'a WorkDoc, id: &str) -> Vec<&'a Arrangement> {
    chain_indices(work, id)
        .into_iter()
        .map(|i| &work.arrangements[i])
        .collect()
}

/// The arrangement `id` as a song, or `None` when the work has no such arrangement (or not its
/// track).
pub fn arrangement(work: &WorkDoc, id: &str) -> Option<SongDoc> {
    let chain = chain_of(work, id);
    let me = *chain.first()?;
    let root = *chain.last()?;
    let sections = root
        .sections
        .iter()
        .map(|rs| {
            // The nearest arrangement that writes the id, and its FIRST section of it (a duplicate id
            // in the root takes the first one's content, as the reference does).
            let own = chain
                .iter()
                .find_map(|a| a.sections.iter().find(|s| s.id == rs.id));
            match own {
                Some(own) if !core::ptr::eq(own, rs) => {
                    // A written section of a follower: name, role and swing (skeleton) are the
                    // leader's.
                    SongSection {
                        id: own.id.clone(),
                        name: rs.name.clone(),
                        role: rs.role.clone(),
                        ring: own.ring,
                        strum: own.strum.clone(),
                        swing: rs.swing,
                        origin: own.origin.clone(),
                        bars: own.bars.clone(),
                        extra: own.extra.clone(),
                    }
                }
                _ => rs.clone(),
            }
        })
        .collect();
    let m = &work.meta;
    let meta = SongMeta {
        title: m.title.clone(),
        titles: m.titles.clone(),
        composer: m.composer.clone(),
        artist: m.artist.clone(),
        name: me.name.clone(),
        review: me.review,
        arranger: me.arranger.clone(),
        license: m.license.clone(),
        source: m.source.clone(),
        status: me.status,
        level: me.level,
        level_scale: m.level_scale,
        origin: m.origin.clone(),
        extra: m.extra.clone(),
    };
    Some(SongDoc {
        format_version: work.format_version,
        id: work.id.clone(),
        arrangement: me.id.clone(),
        notation: me.notation,
        meta,
        tempo: root.tempo.unwrap_or(work.tempo),
        meter: root.meter.unwrap_or(work.meter),
        key: me.key.or(work.key),
        track: work.tracks.iter().find(|t| t.id == me.track)?.clone(),
        sections,
        form: root.form.clone().unwrap_or_default(),
        extra_blocks: work.extra_blocks.clone(),
        lyrics: work.lyrics.clone(),
    })
}

/// The work of one arrangement: how a song (a fragment) is written as a file.
pub fn embed(song: &SongDoc) -> WorkDoc {
    let m = &song.meta;
    let meta = WorkMeta {
        title: m.title.clone(),
        titles: m.titles.clone(),
        composer: m.composer.clone(),
        artist: m.artist.clone(),
        license: m.license.clone(),
        source: m.source.clone(),
        origin: m.origin.clone(),
        level_scale: m.level_scale,
        extra: m.extra.clone(),
        ..WorkMeta::default()
    };
    let a = Arrangement {
        id: song.arrangement.clone(),
        name: m.name.clone(),
        track: song.track.id.clone(),
        notation: song.notation,
        level: m.level,
        arranger: m.arranger.clone(),
        status: m.status,
        review: m.review,
        sections: song.sections.clone(),
        form: Some(song.form.clone()),
        ..Arrangement::default()
    };
    WorkDoc {
        format_version: song.format_version,
        id: song.id.clone(),
        meta,
        tempo: song.tempo,
        meter: song.meter,
        key: song.key,
        tracks: alloc::vec![song.track.clone()],
        arrangements: alloc::vec![a],
        extra_blocks: song.extra_blocks.clone(),
        comments: CommentMap::default(),
        lyrics: song.lyrics.clone(),
        signature: None,
        end: None,
    }
}

/// The frame of a bar: what alignment keeps — repeats, voltas, meter, tempo, swing.
pub fn frame_of(b: &SongBar) -> String {
    let ending: Vec<String> = b.ending.iter().map(|p| format!("{p}")).collect();
    [
        String::from(if b.repeat_start { "|:" } else { "|" }),
        ending.join(","),
        b.meter.map(print_meter).unwrap_or_default(),
        b.tempo.map(|t| format!("{t}")).unwrap_or_default(),
        b.swing.map(js::number).unwrap_or_default(),
        b.repeat_end.map(|r| format!("{r}")).unwrap_or_default(),
    ]
    .join(" ")
}

/// The skeleton fingerprint of a song: 16 hex digits of SHA-256 over the meter, tempo, form and, per
/// section, its id, swing and bar frames. Notes, chords, techniques, key, instrument and notation do
/// not enter: equal `rev` — loops, cursor and selection carry over.
pub fn skeleton_rev(song: &SongDoc) -> String {
    let mut lines: Vec<String> = alloc::vec![
        print_meter(song.meter),
        format!("{}", song.tempo),
        song.form.join(" "),
    ];
    for s in &song.sections {
        let frames: Vec<String> = s.bars.iter().map(frame_of).collect();
        lines.push(format!(
            "{} {}: {}",
            s.id,
            s.swing.map(js::number).unwrap_or_default(),
            frames.join(" ; ")
        ));
    }
    let mut rev = sha256(&lines.join("\n"));
    rev.truncate(16);
    rev
}
