//! Reduced motion: the same clips with the same lengths, in which fewer things move.

use crate::clip::{Clip, Track, Two};
use crate::pose::{Character, Property, Slot};

/// How often a clip is looked at to find the middle of what it does.
const LOOKS: u32 = 24;

pub(crate) fn calm_clips(c: &Character) -> Vec<Clip> {
    let idle = &c.clips[c.clip("idle").expect("looked up when the file was read")];
    let root = c.parents.iter().position(Option::is_none);
    let trunk = c.parents.iter().position(|p| p.is_some() && *p == root);
    // A body of any build falls by sinking flat, which has to be seen.
    let squash = |slot| root.is_some_and(|r| slot == Slot::Bone(r, Property::Scale));
    let sinks = c.clips.iter().any(|clip| {
        let track = clip
            .tracks
            .iter()
            .find(|t| squash(c.channels[t.channel].slot));
        clip.name == "defeated"
            && track.is_some_and(|t| t.at(clip.length, clip.length, clip.looped)[1] < 0.8)
    });
    let swings = |slot| matches!(slot, Slot::Bone(b, Property::Angle) if c.chains.iter().any(|k| k.bones.contains(&b)));
    let is_trunk = |slot| trunk.is_some_and(|t| slot == Slot::Bone(t, Property::At));
    let calm = |clip: &Clip| {
        let name = &clip.name[..];
        let mut tracks = vec![];
        for (i, channel) in c.channels.iter().enumerate() {
            let slot = channel.slot;
            let old = clip.tracks.iter().find(|t| t.channel == i);
            let now = |t: f64| old.map_or(channel.rest, |o| o.at(t, clip.length, clip.looped));
            let middle = || match old {
                Some(track) => average(track, clip),
                None => channel.rest,
            };
            let part = matches!(slot, Slot::Part(_));
            // A one-shot leaves alone what it has no track for.
            if old.is_none() && (part || clip.action.is_some()) {
                continue;
            }
            let held = if squash(slot) {
                match sinks && ["defeated", "get_up"].contains(&name) {
                    true => None,
                    false => Some([1.0, 1.0]),
                }
            } else if swings(slot) {
                let track = idle.tracks.iter().find(|t| t.channel == i);
                Some(track.map_or(channel.rest, |t| average(t, idle)))
            } else if slot == Slot::Face(1) && ["idle", "stun"].contains(&name) {
                None // still blinks
            } else if name == "idle" {
                Some(now(0.0))
            } else if is_trunk(slot) && ["walk", "run"].contains(&name) || name == "stun" && !part {
                Some(middle())
            } else {
                None
            };
            match (held, old) {
                (Some(value), _) => tracks.push(Track::still(i, value)),
                (None, Some(old)) => {
                    let mut track = old.clone();
                    if is_trunk(slot) && name == "land" {
                        // Dips a little and does not bounce back up.
                        let end = now(clip.length);
                        for v in &mut track.values {
                            *v = [
                                end[0] + 0.4 * (v[0] - end[0]),
                                end[1] + 0.4 * (v[1] - end[1]).max(0.0),
                            ];
                        }
                    }
                    tracks.push(track);
                }
                (None, None) => {}
            }
        }
        Clip {
            name: clip.name.clone(),
            length: clip.length,
            looped: clip.looped,
            action: clip.action.clone(),
            tracks,
            marks: vec![],
        }
    };
    c.clips.iter().map(calm).collect()
}

/// A lasting state without movement: what repeats holds its middle, and what does not its end.
pub(crate) fn calm_state(clip: &Clip) -> Clip {
    let still = |t: &Track| {
        let value = match clip.looped {
            true => average(t, clip),
            false => t.at(clip.length, clip.length, false),
        };
        Track::still(t.channel, value)
    };
    Clip {
        name: clip.name.clone(),
        length: clip.length,
        looped: clip.looped,
        action: None,
        tracks: clip.tracks.iter().map(still).collect(),
        marks: vec![],
    }
}

fn average(track: &Track, clip: &Clip) -> Two {
    let looks = (0..LOOKS).map(|n| {
        let at = clip.length * f64::from(n) / f64::from(LOOKS);
        track.at(at, clip.length, clip.looped)
    });
    let sum = looks.fold([0.0; 2], |a, b| [a[0] + b[0], a[1] + b[1]]);
    sum.map(|x| x / f64::from(LOOKS))
}
