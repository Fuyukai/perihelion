//! Plays sequences on the sound chip, as the original's second processor does.

use std::sync::Arc;

use crate::{
    archive::Piece,
    bank::{Bank, Source},
    chip::{CHANNELS, Change, Chip},
    note::{Influence, Note},
    scale::{SILENCE, loudness},
    track::{Order, Random, Shared, Track},
};

/// Pieces that can play at once.
pub(crate) const PLAYERS: usize = 16;
const TRACKS: usize = 16;

/// Channels in the order in which notes take them.
const ORDER: [usize; CHANNELS] = [4, 5, 6, 7, 2, 0, 3, 1, 8, 9, 10, 11, 14, 12, 15, 13];
/// Channels that notes can take. The original keeps one free for recordings.
const NOTE_CHANNELS: u16 = !(1 << 2);
const SQUARE_CHANNELS: u16 = 0x3f00;
const NOISE_CHANNELS: u16 = 0xc000;

/// How much a piece's tempo adds up to for one tick.
const TICK: u32 = 240;
const NORMAL_TEMPO: u16 = 120;
/// The command that lists the tracks of a piece.
const LISTS_TRACKS: u8 = 0xfe;
/// The fastest that a note can fade away.
const FASTEST: u8 = 127;

#[derive(Debug, Clone)]
struct Player {
    commands: Arc<[u8]>,
    bank: Bank,
    tracks: [Option<Track>; TRACKS],
    shared: Shared,
    progress: u32,
    priority: u8,
    /// Loudness of the whole piece.
    master: i32,
}

/// A note, and the track that it belongs to until it is let go.
#[derive(Debug, Clone)]
struct Voice {
    note: Note,
    owner: Option<(usize, usize)>,
}

/// The pieces that play, and their notes.
#[derive(Debug, Clone)]
pub(crate) struct Driver {
    players: [Option<Player>; PLAYERS],
    voices: [Option<Voice>; CHANNELS],
    /// Changes that reach the chip at the next step.
    changes: Vec<(usize, Change)>,
    random: Random,
}

impl Default for Driver {
    fn default() -> Self {
        Self {
            players: Default::default(),
            voices: Default::default(),
            changes: Vec::new(),
            random: Random(0x1234_5678),
        }
    }
}

impl Driver {
    /// Starts a piece in place of the one that a player had.
    pub fn start(&mut self, player: usize, piece: &Piece, master: i32) {
        self.stop(player);

        let mut tracks: [Option<Track>; TRACKS] = Default::default();
        let mut start = piece.start;
        if piece.commands.get(start) == Some(&LISTS_TRACKS) {
            let list = [1, 2].map(|offset| piece.commands.get(start + offset).copied());
            let list = u16::from_le_bytes(list.map(Option::unwrap_or_default));
            for (index, track) in tracks.iter_mut().enumerate().skip(1) {
                *track = (list >> index & 1 != 0).then(|| Track::new(0));
            }
            start += 3;
        }
        tracks[0] = Some(Track::new(start));

        self.players[player] = Some(Player {
            commands: Arc::clone(&piece.commands),
            bank: piece.bank.clone(),
            tracks,
            shared: Shared {
                volume: 127,
                tempo: NORMAL_TEMPO,
                variables: [-1; 32],
                random: self.random,
            },
            progress: TICK,
            priority: piece.note_priority,
            master,
        });
    }

    /// Ends a piece. Its notes fade away.
    pub fn stop(&mut self, player: usize) {
        for track in 0..TRACKS {
            self.end_track(player, track);
        }
        self.players[player] = None;
    }

    /// Changes the loudness of a piece.
    pub fn set_master(&mut self, player: usize, master: i32) {
        if let Some(player) = &mut self.players[player] {
            player.master = master;
        }
    }

    /// Reports whether a player still has a piece.
    pub const fn is_playing(&self, player: usize) -> bool {
        self.players[player].is_some()
    }

    /// Carries out what the last step decided, and decides what comes next. Time passes for the
    /// music only if `moves` is set.
    pub fn step(&mut self, chip: &mut Chip, moves: bool) -> Vec<(usize, Change)> {
        let changes = std::mem::take(&mut self.changes);
        for (channel, change) in &changes {
            chip.apply(*channel, change.clone());
        }

        for player in 0..PLAYERS {
            if moves {
                self.play(player);
            }
            for track in 0..TRACKS {
                self.influence(player, track, true);
            }
        }
        for channel in 0..CHANNELS {
            self.sound(channel, chip, moves);
        }

        self.random.next();
        changes
    }

    /// Works out how the note on a channel sounds.
    fn sound(&mut self, channel: usize, chip: &Chip, moves: bool) {
        let Some(voice) = &mut self.voices[channel] else {
            return;
        };
        if voice.note.is_started() && !chip.is_active(channel) {
            self.free(channel);
            return;
        }

        let mut changes = Vec::new();
        voice.note.update(moves, &mut changes);
        if changes.contains(&Change::Stop) {
            self.free(channel);
        }
        self.changes
            .extend(changes.into_iter().map(|change| (channel, change)));
    }

    /// Lets the ticks of a step pass for a piece.
    fn play(&mut self, index: usize) {
        let Some(player) = &mut self.players[index] else {
            return;
        };
        let ticks = player.progress / TICK;
        player.progress %= TICK;

        for _ in 0..ticks {
            if !self.tick(index) {
                self.stop(index);
                return;
            }
        }

        if let Some(player) = &mut self.players[index] {
            player.progress += u32::from(player.shared.tempo);
        }
    }

    /// Lets one tick pass for a piece, and reports whether it goes on.
    fn tick(&mut self, index: usize) -> bool {
        for number in 0..TRACKS {
            self.shorten_notes(index, number);
            let Some(track) = self.track(index, number) else {
                continue;
            };
            if !track.tick() {
                continue;
            }

            while let Some(order) = self.run(index, number) {
                self.carry_out(index, number, order);
            }
        }

        self.players[index]
            .as_ref()
            .is_some_and(|player| player.tracks.iter().any(Option::is_some))
    }

    /// Runs commands until one asks for something, or the track has to wait.
    fn run(&mut self, index: usize, number: usize) -> Option<Order> {
        let player = self.players[index].as_mut()?;
        let track = player.tracks[number].as_mut()?;
        player.shared.random = self.random;

        let mut order = None;
        while order.is_none() && track.is_ready() {
            order = track.run(&player.commands, &mut player.shared);
        }

        self.random = player.shared.random;
        order
    }

    fn carry_out(&mut self, index: usize, number: usize, order: Order) {
        match order {
            Order::Note {
                key,
                velocity,
                length,
            } => {
                let is_muted = self.track(index, number).is_none_or(|track| track.is_muted);
                if !is_muted {
                    self.play_note(index, number, [key, velocity], length);
                }
                if let Some(track) = self.track(index, number) {
                    track.follow(key);
                }
            }
            Order::Open { track, position } => {
                if track != number && self.track(index, track).is_some() {
                    self.release(index, track, None);
                    if let Some(track) = self.track(index, track) {
                        track.open(position);
                    }
                }
            }
            Order::Release => self.release(index, number, None),
            Order::Cut => self.release(index, number, Some(FASTEST)),
            Order::End => self.end_track(index, number),
        }
    }

    fn play_note(&mut self, index: usize, number: usize, [key, velocity]: [u8; 2], length: i32) {
        let Some(player) = &self.players[index] else {
            return;
        };
        let Some(track) = &player.tracks[number] else {
            return;
        };

        let tied = track.notes.first().copied().filter(|_| track.is_tied);
        let channel = match tied {
            Some(channel) => channel,
            None => {
                let Some(timbre) = player.bank.timbre(track.instrument, key) else {
                    return;
                };
                let channels = track.channels
                    & match timbre.source {
                        Source::Wave(_) => NOTE_CHANNELS,
                        Source::Square(_) => SQUARE_CHANNELS,
                        Source::Noise => NOISE_CHANNELS,
                    };

                let priority = player.priority.saturating_add(track.priority);
                let Some(channel) = self.find_channel(channels, priority) else {
                    return;
                };
                let ends = u32::try_from(length)
                    .ok()
                    .filter(|&length| length > 0 && !track.is_tied);
                let note = Note::new(timbre, key, velocity, priority, ends);

                self.free(channel);
                self.voices[channel] = Some(Voice {
                    note,
                    owner: Some((index, number)),
                });
                channel
            }
        };

        let Some(track) = self.players[index]
            .as_mut()
            .and_then(|player| player.tracks[number].as_mut())
        else {
            return;
        };
        let Some(voice) = &mut self.voices[channel] else {
            return;
        };
        if tied.is_none() {
            track.notes.insert(0, channel);
        }
        track.shape(&mut voice.note, key, velocity, length);
    }

    /// Finds the channel that a new note takes, which may still have a less important one.
    fn find_channel(&self, channels: u16, priority: u8) -> Option<usize> {
        let importance = |channel: usize| {
            self.voices[channel].as_ref().map_or((0, 0), |voice| {
                (voice.note.priority, voice.note.volume().sixteenths())
            })
        };

        // Of several that are equal, the first in the order.
        let channel = ORDER
            .into_iter()
            .filter(|&channel| channels >> channel & 1 != 0)
            .min_by_key(|&channel| importance(channel))?;
        (importance(channel).0 <= priority).then_some(channel)
    }

    /// Lets one tick pass for the notes of a track.
    fn shorten_notes(&mut self, index: usize, number: usize) {
        for channel in self.notes(index, number) {
            let Some(voice) = &mut self.voices[channel] else {
                continue;
            };
            let note = &mut voice.note;

            note.length = note.length.map(|length| length.saturating_sub(1));
            if note.slide.follows_notes && note.slide.passed < note.slide.length {
                note.slide.passed += 1;
            }
        }
    }

    /// Passes the settings of a track on to its notes, and lets those that have ended fade away.
    fn influence(&mut self, index: usize, number: usize, ends: bool) {
        let Some(player) = &self.players[index] else {
            return;
        };
        let Some(track) = &player.tracks[number] else {
            return;
        };
        let volumes = [track.volume, track.expression, player.shared.volume];
        let influence = Influence {
            loudness: volumes.map(loudness).iter().sum::<i32>().max(SILENCE),
            pitch: (i32::from(track.bend) * i32::from(track.bend_range) * 64) >> 7,
            pan: track.pan,
            wobble: track.wobble,
        };

        for &channel in &track.notes {
            let Some(voice) = &mut self.voices[channel] else {
                continue;
            };
            let note = &mut voice.note;

            note.master = player.master;
            if note.is_released() {
                continue;
            }
            note.influence = influence;
            if ends && note.length == Some(0) {
                note.end();
            }
        }
    }

    /// Lets the notes of a track fade away, and forgets them.
    fn release(&mut self, index: usize, number: usize, speed: Option<u8>) {
        self.influence(index, number, false);

        for channel in self.notes(index, number) {
            let Some(voice) = &mut self.voices[channel] else {
                continue;
            };
            if let Some(speed) = speed {
                voice.note.set_release(speed);
            }
            voice.note.end();
            voice.owner = None;
        }
        if let Some(track) = self.track(index, number) {
            track.notes.clear();
        }
    }

    fn end_track(&mut self, index: usize, number: usize) {
        self.release(index, number, None);
        if let Some(player) = &mut self.players[index] {
            player.tracks[number] = None;
        }
    }

    /// Takes the note off a channel.
    fn free(&mut self, channel: usize) {
        let Some(voice) = self.voices[channel].take() else {
            return;
        };
        let Some((player, track)) = voice.owner else {
            return;
        };

        if let Some(track) = self.track(player, track) {
            track.notes.retain(|&note| note != channel);
        }
    }

    fn track(&mut self, index: usize, number: usize) -> Option<&mut Track> {
        self.players[index].as_mut()?.tracks[number].as_mut()
    }

    fn notes(&self, index: usize, number: usize) -> Vec<usize> {
        self.players[index]
            .as_ref()
            .and_then(|player| player.tracks[number].as_ref())
            .map(|track| track.notes.clone())
            .unwrap_or_default()
    }
}
