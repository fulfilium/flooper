//! The specification, section by section, and three laws over any bytes. A channel is counted from 1 here, as there.

use proptest::prelude::*;

use crate::{Channel, Event, Hand, Message, Mpe, Parser, Struck, U7, Wide};

fn u7(number: u8) -> U7 {
    U7::new(number).expect("seven bits")
}

fn channel(number: usize) -> Channel {
    Channel::all().nth(number - 1).expect("a channel")
}

fn read(bytes: &[u8]) -> Vec<Message> {
    let mut parser = Parser::default();
    bytes.iter().filter_map(|&byte| parser.read(byte)).collect()
}

/// What the bytes do.
fn hear(mpe: &mut Mpe, bytes: &[u8]) -> Vec<Event> {
    let mut events = Vec::new();
    for message in read(bytes) {
        mpe.hear(message, &mut |event| events.push(event));
    }
    events
}

/// The members that hear a pressure on `manager` alone.
fn zone(mpe: &Mpe, manager: usize) -> Vec<usize> {
    let mut mpe = *mpe;
    hear(&mut mpe, &[0xD0 | channel(manager).number(), 99]);
    (1..=16)
        .filter(|&n| n != manager && mpe.hand(channel(n)).pressure == u7(99))
        .collect()
}

fn members(from: usize, to: usize) -> Vec<usize> {
    (from..=to).collect()
}

const LOWER: [u8; 8] = [0xB0, 0x65, 0x00, 0xB0, 0x64, 0x06, 0xB0, 0x06];
const UPPER: [u8; 8] = [0xBF, 0x65, 0x00, 0xBF, 0x64, 0x06, 0xBF, 0x06];

fn configured(zones: &[([u8; 8], u8)]) -> Mpe {
    let mut mpe = Mpe::default();
    for (words, members) in zones {
        hear(&mut mpe, &[&words[..], &[*members]].concat());
    }
    mpe
}

fn close(bend: f32, semitones: f32) {
    assert!(
        (bend - semitones).abs() < 0.005,
        "{bend} and not {semitones}"
    );
}

#[test]
fn section_2_2_2_a_device_begins_with_the_lower_zone() {
    assert_eq!(zone(&Mpe::default(), 1), members(2, 16));
}

/// Appendix B. Its example 5 says "channels 6 to 15" beside a message for eleven, which are 5 to 15; the message counts.
#[test]
fn appendix_b_the_configuration_message() {
    let cases: [(&[_], _, _); 7] = [
        (&[(LOWER, 0x0F)], members(2, 16), vec![]),
        (&[(LOWER, 0x07), (UPPER, 0x00)], members(2, 8), vec![]),
        (
            &[(LOWER, 0x07), (UPPER, 0x07)],
            members(2, 8),
            members(9, 15),
        ),
        (&[(UPPER, 0x0F)], vec![], members(1, 15)),
        (
            &[(LOWER, 0x07), (UPPER, 0x0B)],
            members(2, 4),
            members(5, 15),
        ),
        (&[(LOWER, 0x07), (UPPER, 0x0E)], vec![], members(2, 15)),
        (&[(LOWER, 0x00)], vec![], vec![]),
    ];
    for (zones, lower, upper) in cases {
        let mpe = configured(zones);
        assert_eq!(
            (zone(&mpe, 1), zone(&mpe, 16)),
            (lower, upper),
            "{zones:x?}"
        );
    }
}

/// Section 2.2.1: other channels and more than fifteen members are invalid, and ignored.
#[test]
fn an_invalid_configuration_changes_nothing() {
    let mut mpe = Mpe::default();
    assert_eq!(hear(&mut mpe, &[0xB4, 101, 0, 100, 6, 6, 3]), []);
    assert_eq!(hear(&mut mpe, &[0xB0, 101, 0, 100, 6, 6, 16]), []);
    assert_eq!(zone(&mpe, 1), members(2, 16));
}

#[test]
fn section_2_2_3_notes_stop_on_each_channel_that_enters_or_leaves() {
    let mut mpe = configured(&[(LOWER, 7)]);
    hear(
        &mut mpe,
        &[0xE1, 0, 127, 0xE8, 0, 127, 0xB8, 64, 127, 0xB0, 64, 127],
    );
    let events = hear(&mut mpe, &[&LOWER[..], &[9]].concat());
    let let_go: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::LetGo(channel) => Some(channel.index() + 1),
            Event::Strike { .. }
            | Event::Release { .. }
            | Event::Hand { .. }
            | Event::Zone { .. } => None,
        })
        .collect();
    assert_eq!(let_go, [9, 10]);
    assert!(
        mpe.hand(channel(2)).bend > 47.0,
        "a channel that stays is as it was"
    );
    assert_eq!(mpe.hand(channel(9)), Hand::REST);
    let pedal = Event::Zone {
        manager: channel(9),
        wide: Wide::REST,
    };
    assert!(
        events.contains(&pedal),
        "the pedal of a channel that was alone comes up"
    );
    assert_eq!(
        mpe.wide(channel(1)).pedal,
        U7::ZERO,
        "no pedal holds the notes"
    );
}

/// Section 2.2.5, and C.5 and C.6: 2 semitones of 2, and 7 of 48, which are the bytes 43 and 73.
#[test]
fn the_bend_and_how_far_it_reaches() {
    let mut mpe = Mpe::default();
    hear(&mut mpe, &[0xE0, 0x7F, 0x7F, 0xE1, 43, 73]);
    close(mpe.wide(channel(1)).bend, 2.0);
    close(mpe.hand(channel(2)).bend, 7.0);
    // The last message on any member counts for all of them, and not for the manager.
    hear(&mut mpe, &[0xB6, 101, 0, 100, 0, 6, 24, 0xE2, 0, 0]);
    close(mpe.hand(channel(2)).bend, 3.5);
    close(mpe.hand(channel(3)).bend, -24.0);
    close(mpe.wide(channel(1)).bend, 2.0);
    // Hundredths, where they are said.
    hear(&mut mpe, &[0xB0, 101, 0, 100, 0, 6, 12, 38, 50]);
    close(mpe.wide(channel(1)).bend, 12.5);
    // More than 96 is not a range, and after another parameter or none a value is not for the bend.
    hear(
        &mut mpe,
        &[
            0xB1, 101, 0, 100, 0, 6, 97, 99, 0, 98, 0, 6, 1, 101, 127, 100, 127, 6, 1,
        ],
    );
    close(mpe.hand(channel(3)).bend, -24.0);
    // A new configuration sets both again.
    hear(&mut mpe, &[&LOWER[..], &[15]].concat());
    close(mpe.wide(channel(1)).bend, 2.0);
    close(mpe.hand(channel(2)).bend, 7.0);
}

/// Sections 2.2.6 to 2.2.8 and the example of 2.4.1, middle C on channel 3.
#[test]
fn a_new_note_begins_with_what_its_channel_said_before() {
    let mut mpe = Mpe::default();
    let bytes = [
        0xE2, 0x2B, 0x41, 0xB2, 0x4A, 0x40, 0xD2, 0x00, 0x92, 0x3C, 0x38,
    ];
    let events = hear(&mut mpe, &bytes);
    let velocity = Struck::new(u7(0x38)).expect("it went down");
    let strike = Event::Strike {
        channel: channel(3),
        note: u7(60),
        velocity,
    };
    assert_eq!(events.last(), Some(&strike));
    let Hand {
        bend,
        pressure,
        slide,
    } = mpe.hand(channel(3));
    // The text calls it a quarter tone, but its bytes are a semitone at a reach of 48; the bytes count.
    close(bend, 1.0);
    assert_eq!((pressure, slide), (U7::ZERO, U7::MIDDLE));
}

/// Appendix D: the greater pressure, and the sum of the slides.
#[test]
fn what_the_manager_says_reaches_every_member() {
    let mut mpe = configured(&[(LOWER, 3)]);
    hear(&mut mpe, &[0xD1, 90, 0xB2, 74, 100, 0xD0, 50, 0xB0, 74, 80]);
    let hand = |n| mpe.hand(channel(n));
    assert_eq!((hand(2).pressure, hand(2).slide), (u7(90), u7(80)));
    assert_eq!((hand(3).pressure, hand(3).slide), (u7(50), u7(116)));
    assert_eq!(hand(5), Hand::REST);
}

/// Section 2.3.1.
#[test]
fn a_pedal_is_the_managers() {
    let mut mpe = configured(&[(LOWER, 3)]);
    assert_eq!(hear(&mut mpe, &[0xB1, 64, 127]), []);
    let down = |n| Event::Zone {
        manager: channel(n),
        wide: Wide {
            bend: 0.0,
            pedal: u7(127),
        },
    };
    assert_eq!(hear(&mut mpe, &[0xB0, 64, 127]), [down(1)]);
    assert_eq!(
        hear(&mut mpe, &[0xB9, 64, 127]),
        [down(10)],
        "a channel in no zone manages itself"
    );
}

#[test]
fn a_keyboard_that_is_gone_leaves_nothing_behind() {
    let mut mpe = configured(&[(UPPER, 15)]);
    hear(
        &mut mpe,
        &[
            0xBF, 64, 127, 74, 100, 0xE1, 0, 9, 0xB1, 101, 0, 100, 0, 6, 12, 0x91, 60, 9,
        ],
    );
    let (mut let_go, mut hands, mut zones) = (0, 0, 0);
    mpe.leave(&mut |event| match event {
        Event::LetGo(_) => let_go += 1,
        Event::Hand { hand, .. } => hands += usize::from(hand == Hand::REST),
        Event::Zone { wide, .. } => zones += usize::from(wide == Wide::REST),
        Event::Strike { .. } | Event::Release { .. } => {}
    });
    assert_eq!((let_go, hands, zones), (16, 16, 16));
    assert_eq!(zone(&mpe, 1), members(2, 16));
    hear(&mut mpe, &[0xE1, 127, 127]);
    close(mpe.hand(channel(2)).bend, 48.0);
}

#[test]
fn a_keyboard_at_rest_stays_as_it_was_set() {
    let mut mpe = configured(&[(UPPER, 15)]);
    let set_and_held = [
        0xE1, 0, 9, 0xD1, 80, 0xB1, 74, 100, 101, 0, 100, 0, 6, 12, 0x91, 60, 9,
    ];
    hear(&mut mpe, &set_and_held);
    let mut let_go = 0;
    mpe.rest(&mut |event| let_go += usize::from(matches!(event, Event::LetGo(_))));
    assert_eq!((let_go, mpe.hand(channel(2))), (16, Hand::REST));
    assert_eq!(zone(&mpe, 16), members(1, 15));
    hear(&mut mpe, &[0xE1, 127, 127]);
    close(mpe.hand(channel(2)).bend, 12.0);
}

/// Appendix F, table 6: what the manager resets is reset for the zone.
#[test]
fn the_manager_resets_its_members() {
    let mut mpe = configured(&[(LOWER, 3)]);
    hear(
        &mut mpe,
        &[0xE1, 127, 127, 0xD1, 90, 0xE8, 127, 127, 0xB0, 121, 0],
    );
    assert_eq!(mpe.hand(channel(2)), Hand::REST);
    assert!(
        mpe.wide(channel(9)).bend > 1.9,
        "another zone's is as it was"
    );
}

#[test]
fn a_strike_without_speed_is_a_release() {
    assert_eq!(read(&[0x90, 60, 0]), read(&[0x80, 60, 64]));
}

/// The numbers that mean something, among all others.
fn data() -> impl Strategy<Value = u8> {
    prop_oneof![
        0_u8..=127,
        prop::sample::select(vec![0_u8, 6, 38, 64, 74, 100, 101, 120, 121, 123]),
    ]
}

/// A whole message of a channel, in one of the seven kinds.
fn whole() -> impl Strategy<Value = Vec<u8>> {
    (0x80_u8..0xF0, data(), data()).prop_map(|(status, a, b)| match status & 0xE0 {
        0xC0 => vec![status, a],
        _ => vec![status, a, b],
    })
}

proptest! {
    /// A status that is left out, and a clock inside of a message, change nothing.
    #[test]
    fn the_parser_reads_the_short_form(
        messages in prop::collection::vec((whole(), any::<bool>(), 0_usize..4), 0..40),
    ) {
        let (mut long, mut short, mut status) = (Vec::new(), Vec::new(), None);
        for (message, shorten, clock) in messages {
            let kept = usize::from(shorten && status == Some(message[0]));
            status = Some(message[0]);
            let mut said = message[kept..].to_vec();
            said.insert(clock.min(said.len()), 0xF8);
            short.extend(said);
            long.extend(message);
        }
        prop_assert_eq!(read(&short), read(&long));
    }

    /// What a message writes is read as that message, after any bytes.
    #[test]
    fn a_message_is_read_as_it_is_written(before in prop::collection::vec(any::<u8>(), 0..9), bytes in whole()) {
        let mut parser = Parser::default();
        for byte in before {
            parser.read(byte);
        }
        for message in read(&bytes) {
            let last = message.bytes().into_iter().filter_map(|byte| parser.read(byte)).collect::<Vec<_>>();
            prop_assert_eq!(last.first(), Some(&message));
            prop_assert!(last.iter().all(|&again| again == message));
        }
    }

    /// Whoever keeps the last thing that each hand and each zone was told to do knows what they do, whatever was said.
    #[test]
    fn what_was_told_is_what_is(messages in prop::collection::vec(whole(), 0..200)) {
        let mut mpe = Mpe::default();
        let (mut hands, mut zones) = ([Hand::REST; Channel::COUNT], [Wide::REST; Channel::COUNT]);
        for message in messages {
            let mut made = 0;
            for message in read(&message) {
                mpe.hear(message, &mut |event| {
                    made += 1;
                    match event {
                        Event::Hand { channel, hand } => hands[channel.index()] = hand,
                        Event::Zone { manager, wide } => zones[manager.index()] = wide,
                        Event::Strike { .. } | Event::Release { .. } | Event::LetGo(_) => {}
                    }
                });
            }
            prop_assert!(made <= Mpe::MOST);
            for channel in Channel::all() {
                prop_assert_eq!(hands[channel.index()], mpe.hand(channel));
                prop_assert_eq!(zones[channel.index()], mpe.wide(channel));
            }
        }
    }
}
