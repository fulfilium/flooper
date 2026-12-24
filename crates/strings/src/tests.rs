//! The laws that `docs/strings.md` names, on the whole keyboard at 48 kHz.

use clocked::laws::{self, Counting, Shape};
use clocked::{Machine, Readout, Runner, Tick};
use proptest::prelude::*;

use crate::bank::{Bank, Factors, Group, Mode, Pose, sum};
use crate::contact::{Bow, Flight, Head};
use crate::key::Unison;
use crate::math::{LANES, exp, lanes, ln, sin_cos};
use crate::scale::strung;
use crate::{
    Bend, Event, Finger, Hammer, Key, Offline, Performance, Place, Player, Rate, Share, Speed,
    Strings, hard,
};

#[global_allocator]
static COUNTING: Counting = Counting;

const RATE: Rate = Rate(48_000);

type Made = Strings<Offline>;

fn made() -> Made {
    Strings::new(RATE)
}

fn key(number: u8) -> Key {
    Key::midi(number).expect("one of the 88")
}

fn finger(finger: u8) -> Finger {
    Finger::new(finger).expect("one of sixteen")
}

fn share(part: f32) -> Share {
    Share::new(part).expect("a part")
}

fn semitones(by: f32) -> Bend {
    Bend::semitones(by).expect("a bend")
}

fn strike(number: u8, by: u8, speed: f32) -> Event {
    let hammer = Speed::new(speed).map_or(Hammer::Stays, Hammer::Flies);
    Event::Down {
        key: key(number),
        finger: finger(by),
        hammer,
    }
}

fn leave(number: u8, by: u8) -> Event {
    Event::Up {
        key: key(number),
        finger: finger(by),
        slowness: Share::NONE,
    }
}

fn press(by: u8, depth: Share) -> Event {
    Event::Press {
        finger: finger(by),
        depth,
    }
}

/// The input of each of `long` samples.
fn page(performance: &[(usize, Event)], long: usize) -> Vec<Vec<Event>> {
    let mut page = vec![Vec::new(); long];
    for &(at, event) in performance {
        if let Some(sample) = page.get_mut(at) {
            sample.push(event);
        }
    }
    page
}

fn lent(page: &[Vec<Event>]) -> Vec<&[Event]> {
    page.iter().map(Vec::as_slice).collect()
}

/// What tells two instruments apart, bit for bit.
fn seen(strings: &Made) -> (usize, u64) {
    let reading = strings.reading();
    (reading.modes, reading.energy.to_bits())
}

/// Modes one at a time, and what they put out added by lanes as the bank adds it.
struct Product(Vec<Mode<Offline>>);

impl Machine for Product {
    type Clock = Offline;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, tick: Tick<Offline>, kick: f32) -> f32 {
        let mut total = [0.0; LANES];
        for (n, mode) in self.0.iter_mut().enumerate() {
            total[n % LANES] += mode.step(tick, kick);
        }
        sum(&total)
    }
}

/// The same modes in the columns of the bank.
struct Columns(Vec<Group>);

impl Machine for Columns {
    type Clock = Offline;
    type In<'t> = f32;
    type Out = f32;
    fn step(&mut self, _: Tick<Offline>, kick: f32) -> f32 {
        sum(&crate::bank::turn(&mut self.0, kick))
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn the_bank_is_the_product_of_its_modes(
        modes in prop::collection::vec((-1.0_f32..1.0, -1.0_f32..1.0, 0.0_f64..3.1, 0.9_f32..1.0), LANES * 5),
        kicks in prop::collection::vec(-1.0_f32..1.0, 200),
    ) {
        let product = Product(modes.iter().map(|&(v, s, angle, shrink)| {
            let (sin, cos) = sin_cos(angle);
            Mode::new((shrink * cos as f32, shrink * sin as f32), v, s)
        }).collect());
        let columns = Columns(product.0.chunks(LANES).map(|modes| Group {
            v: lanes(|i| modes[i].v),
            s: lanes(|i| modes[i].s),
            cos: lanes(|i| modes[i].turn.0),
            sin: lanes(|i| modes[i].turn.1),
        }).collect());
        laws::agree(
            Shape {
                machine: product,
                input: |kick| kick,
                output: f32::to_bits,
                observe: |product: &Product| product.0.iter().map(|mode| (mode.v.to_bits(), mode.s.to_bits())).collect::<Vec<_>>(),
            },
            Shape {
                machine: columns,
                input: |kick| kick,
                output: f32::to_bits,
                observe: |columns: &Columns| {
                    let pair = |group: &Group, i: usize| (group.v[i].to_bits(), group.s[i].to_bits());
                    columns.0.iter().flat_map(|group| (0..LANES).map(move |i| pair(group, i))).collect::<Vec<_>>()
                },
            },
            &kicks,
        );
    }

    #[test]
    fn a_bow_pulls_the_string_towards_its_own_speed_and_not_past_it(
        depth in 0.0_f32..=1.0, string in -50.0_f64..50.0, give in 0.01_f64..100.0,
    ) {
        let bow = Bow::new(share(depth));
        let apart = f64::from(depth) * 0.4 - string;
        let moved = bow.step(string, give, 1.0 / 48_000.0) * give;
        prop_assert!(moved * apart >= 0.0 && moved.abs() <= apart.abs() * (1.0 + 1e-12), "{moved} of {apart}");
    }
}

/// Something that hands may do. It feeds a string only by a strike, or by pressing after one.
fn hands() -> impl Strategy<Value = Event> {
    let (number, by) = (21_u8..=108, 0_u8..4);
    prop_oneof![
        3 => (number.clone(), by.clone(), 0.0_f32..8.0).prop_map(|(number, by, speed)| strike(number, by, speed)),
        3 => (number, by.clone()).prop_map(|(number, by)| leave(number, by)),
        1 => by.clone().prop_map(|by| Event::LetGo(finger(by))),
        2 => (by.clone(), -12.0_f32..12.0).prop_map(|(by, bend)| Event::Bend { finger: finger(by), by: semitones(bend) }),
        1 => (by.clone(), prop_oneof![Just(Share::NONE), (0.0_f32..=1.0).prop_map(share)]).prop_map(|(by, depth)| press(by, depth)),
        1 => (by, -1.0_f32..=1.0).prop_map(|(by, place)| Event::Slide {
            finger: finger(by),
            to: Place::new(place).expect("on the string"),
        }),
        1 => (-2.0_f32..2.0).prop_map(|bend| Event::BendAll(semitones(bend))),
        2 => (0.0_f32..=1.0).prop_map(|pedal| Event::Pedal(share(pedal))),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Through the bridge, while strings bend and dampers move.
    #[test]
    fn what_no_hand_feeds_never_gains_energy(played in prop::collection::vec((0_usize..6000, hands()), 1..30)) {
        let page = page(&played, 8000);
        let (mut strings, mut runner) = (made(), Runner::new(Offline));
        let mut before = 0.0;
        for (at, events) in page.iter().enumerate() {
            let was_fed = strings.keys.iter().any(Unison::fed);
            runner.step(&mut strings, events);
            let fed = was_fed || strings.keys.iter().any(Unison::fed);
            let energy = strings.reading().energy;
            prop_assert!(fed || energy <= before * (1.0 + 1e-6), "{energy} J after {before} J at {at}");
            before = energy;
        }
    }
}

/// `s ← s − u (u·s)` makes nothing longer when `|u|²` is at most 2.
#[test]
fn the_bridge_is_a_contraction() {
    let square = |rate: f64| -> f64 {
        Key::all()
            .map(strung)
            .flat_map(|strung| {
                let modes = strung.partials(rate) as f64;
                strung.wires.into_iter().map(move |wire| {
                    modes * wire.bridged * wire.bridged * 2.0 * strung.bridge / rate
                })
            })
            .sum()
    };
    let squares = [8_000.0, 48_000.0, 768_000.0].map(square);
    assert!(squares.iter().all(|&square| square < 0.3), "{squares:?}");
}

/// Also when it meets a string that moves.
#[test]
fn a_strike_gives_no_more_than_the_hammer_had() {
    for key in Key::all() {
        let mass = strung(key).hammer_mass;
        for speed in [0.3_f32, 2.0, 8.0] {
            let (mut strings, mut runner) = (made(), Runner::new(Offline));
            let mut most = 0.0;
            for _ in 0..2 {
                let mut energy = 0.0_f64;
                let down = [strike(key.number(), 0, speed)];
                for at in 0..960 {
                    runner.step(&mut strings, if at == 0 { &down } else { &[] });
                    energy = energy.max(strings.reading().energy);
                }
                let had = mass * f64::from(speed * speed) / 2.0;
                assert!(
                    energy <= most + had,
                    "{key:?} at {speed} m/s: {energy} J of {had} J"
                );
                most = energy;
            }
        }
    }
}

/// The milliseconds that Askenfelt and Jansson measured on a grand piano, C2 to C7, for a loud note. The felt is soft for a soft
/// strike and stays longer.
#[test]
fn a_hammer_stays_on_the_string_as_long_as_was_measured() {
    for (number, measured) in [
        (36, 2.8),
        (48, 2.5),
        (60, 2.0),
        (72, 1.2),
        (84, 0.8),
        (96, 0.5),
    ] {
        let strung = strung(key(number));
        let contact = |speed| {
            let mut bank = Bank::default();
            let courses = bank.add(&strung, 48_000.0);
            let groups = courses[0].groups.start..courses[courses.len() - 1].groups.end;
            let pose = Pose {
                bend: 0.0,
                damper: 0.0,
                place: strung.struck as f32,
            };
            bank.aim(groups.clone(), pose);
            bank.arrive(groups.clone());
            let (give, head) = (bank.touch(&courses, pose.place), Head::new(&strung));
            let mut flies = Some(Flight::new(Speed::new(speed).expect("a speed")));
            let (mut last, mut at) = (0, 0);
            while let Some(flight) = flies {
                let impulse;
                (impulse, flies) =
                    flight.step(&head, bank.speed(groups.clone()), give, 1.0 / 48_000.0);
                bank.push(groups.clone(), impulse);
                for course in &courses {
                    bank.turn(course.groups.clone(), 0.0, Factors::Still);
                }
                at += 1;
                if impulse > 0.0 {
                    last = at;
                }
            }
            f64::from(last) / 48.0
        };
        let (loud, soft) = (contact(5.0), contact(0.5));
        println!("key {number}: {loud:.2} ms loud, {measured} measured, {soft:.2} soft");
        assert!(
            (loud / measured - 1.0).abs() < 0.2 && soft > 1.1 * loud,
            "key {number}: {loud} ms and {soft} ms"
        );
    }
}

/// Two seconds of the hard performance: the pedal, the low octaves and the first chords.
const HARD: usize = 96_000;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]

    #[test]
    fn a_block_may_be_cut_anywhere_and_a_reset_is_fresh(
        played in prop::collection::vec((0_usize..9000, hands()), 1..60),
        cuts in prop::collection::vec(0_usize..3000, 0..5),
    ) {
        let page = page(&played, 15_000);
        let input = lent(&page);
        laws::blocks_join(made, seen, &input, &cuts);
        laws::reset_is_fresh(made, seen, &input[..8000], &input[..4000]);
    }
}

/// In two seconds of the hard performance, and in the one where fingers bend, press and slide and the pedal comes up.
#[test]
fn nothing_allocates_after_the_start() {
    let performance = hard::performance(RATE);
    let from = hard::SECONDS * 48_000 - HARD;
    let late = performance
        .events()
        .iter()
        .filter(|&&(at, _)| at >= from)
        .map(|&(at, event)| (at - from, event));
    for performance in [Performance::new(late.collect()), performance] {
        let mut player = Player::new(RATE, &performance);
        let mut out = [[0.0; 2]; 128];
        let ((), taken) =
            laws::allocations(|| (0..HARD / 128).for_each(|_| player.block(&mut out)));
        assert_eq!(taken, 0);
    }
}

fn sounds(ears: [f32; 2]) -> bool {
    ears.iter().any(|&x| x != 0.0)
}

/// Every string answers a loud chord under the pedal, then the dampers fall.
#[test]
fn after_the_last_sound_every_sample_is_zero_and_no_mode_runs() {
    let mut chord = vec![
        (0, Event::Pedal(Share::ALL)),
        (4800, Event::Pedal(Share::NONE)),
    ];
    chord.extend([30, 50, 70].map(|number| (0, strike(number, 0, 5.0))));
    chord.extend([30, 50, 70].map(|number| (2400, leave(number, 0))));
    let chord = Performance::new(chord);
    let mut player = Player::new(RATE, &chord);
    // The strings without dampers ring longest.
    let mut out = vec![[0.0; 2]; 48_000 * 40];
    player.block(&mut out);
    let last = out
        .iter()
        .rposition(|&ears| sounds(ears))
        .expect("it sounds");
    assert!(last + 1 < out.len(), "it still sounds");
    assert_eq!(player.strings.reading().modes, 0);
    assert_eq!(player.strings.reading().energy.to_bits(), 0);
    let small = out.iter().flatten().filter(|x| x.is_subnormal()).count();
    assert_eq!(small, 0, "subnormal samples");
}

fn sound(events: &[(usize, Event)]) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; 9600];
    Player::new(RATE, &Performance::new(events.to_vec())).block(&mut out);
    out
}

/// The root of the mean square.
fn size(sound: &[[f32; 2]]) -> f32 {
    (sound.iter().flatten().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
}

#[test]
fn an_event_is_heard_from_its_own_sample() {
    let out = sound(&[(1000, strike(60, 0, 3.0))]);
    let first = out
        .iter()
        .position(|&ears| sounds(ears))
        .expect("it sounds");
    // The hammer pushes in its own sample, the string turns in the next one, and the bridge moves the board.
    assert_eq!(first, 1001);
}

/// A finger speaks to the strings that it holds: not to those that it left, and not to those that another one took from it.
#[test]
fn a_finger_that_left_changes_nothing() {
    let bend = |by, bend| Event::Bend {
        finger: finger(by),
        by: semitones(bend),
    };
    let pedal = (0, Event::Pedal(Share::ALL));
    let left = [
        pedal,
        (0, bend(1, 1.0)),
        (0, strike(60, 1, 3.0)),
        (2000, leave(60, 1)),
    ];
    let more = [
        &left[..],
        &[(3000, bend(1, 0.0)), (3000, press(1, Share::ALL))],
    ]
    .concat();
    assert_eq!(sound(&left), sound(&more));
    let taken = [pedal, (0, strike(60, 1, 3.0)), (2000, strike(60, 2, 3.0))];
    let more = [&taken[..], &[(3000, bend(1, 5.0)), (3000, leave(60, 1))]].concat();
    assert_eq!(sound(&taken), sound(&more));
}

/// The later of two fingers leaves the key first. The strings stay open, and follow the one that is left.
#[test]
fn a_key_is_held_while_any_finger_holds_it() {
    let bend = |by, at: f32| Event::Bend {
        finger: finger(by),
        by: semitones(at),
    };
    let one = [(0, strike(60, 1, 3.0)), (3000, bend(1, 1.0))];
    let both = [
        one[0],
        (
            1000,
            Event::Down {
                key: Key::midi(60).expect("a key"),
                finger: finger(2),
                hammer: Hammer::Stays,
            },
        ),
        (2000, leave(60, 2)),
        one[1],
    ];
    assert_eq!(sound(&one), sound(&both));
    let early = [
        one[0],
        (1000, strike(60, 2, 3.0)),
        (2000, leave(60, 1)),
        (3000, leave(60, 2)),
    ];
    let late = [early[0], early[1], early[3], (3000, leave(60, 1))];
    assert_eq!(sound(&early), sound(&late));
}

/// A controller that sends without end, for a finger that holds nothing. The strings go to rest as they do without it.
#[test]
fn a_hand_that_holds_nothing_lets_the_strings_rest() {
    let chord = [
        (0, strike(60, 0, 2.0)),
        (4800, leave(60, 0)),
        (48_000, Event::Pedal(Share::ALL)),
    ];
    let idle = (0..12_000).map(|n| {
        (
            10_000 + n * 100,
            Event::Bend {
                finger: finger(9),
                by: Bend::NONE,
            },
        )
    });
    let rests = |events: Vec<(usize, Event)>| {
        let performance = Performance::new(events);
        let mut player = Player::new(RATE, &performance);
        let blocks = (0..10_000).map(|_| {
            player.block(&mut [[0.0; 2]; 128]);
            player.strings.reading().modes
        });
        blocks
            .collect::<Vec<_>>()
            .iter()
            .rposition(|&modes| modes > 0)
    };
    let alone = rests(chord.to_vec());
    assert_eq!(rests(chord.into_iter().chain(idle).collect()), alone);
}

/// The key is struck once and let go fast or slowly. Long after that the pedal opens its strings to others and comes up.
#[test]
fn the_pedal_damps_as_fast_whatever_the_finger_did_before() {
    let energy = |before: &[(usize, Event)]| {
        let mut events = vec![
            (96_000, Event::Pedal(Share::ALL)),
            (96_100, strike(60, 0, 5.0)),
            (96_200, leave(60, 0)),
            (120_000, Event::Pedal(Share::NONE)),
        ];
        events.extend(before);
        let performance = Performance::new(events);
        let mut player = Player::new(RATE, &performance);
        player.block(&mut vec![[0.0; 2]; 121_000]);
        player.strings.reading().energy
    };
    let up = |slowness| {
        (
            1000,
            Event::Up {
                key: key(48),
                finger: finger(1),
                slowness,
            },
        )
    };
    let [never, fast, slow] = [
        energy(&[]),
        energy(&[(0, strike(48, 1, 1.0)), up(Share::NONE)]),
        energy(&[(0, strike(48, 1, 1.0)), up(Share::ALL)]),
    ];
    assert!(
        (fast / never - 1.0).abs() < 0.01 && (slow / never - 1.0).abs() < 0.01,
        "{never} J, {fast} J, {slow} J"
    );
}

/// The damper is off the string when the hammer lands, also when the string was still falling silent.
#[test]
fn a_repeated_note_is_as_loud_as_the_first() {
    for number in [60, 72, 84] {
        let out = sound(&[
            (0, strike(number, 0, 2.0)),
            (1000, leave(number, 0)),
            (7200, strike(number, 0, 2.0)),
        ]);
        let (first, again) = (size(&out[..1000]), size(&out[7200..8200]));
        assert!(
            (0.85..1.25).contains(&(again / first)),
            "key {number}: {again} after {first}"
        );
    }
}

#[test]
fn each_rate_sounds_as_loud() {
    let loud = |rate: u32, number: u8| {
        let performance = Performance::new(vec![(0, strike(number, 0, 2.0))]);
        let mut out = vec![[0.0; 2]; rate as usize / 4];
        Player::new(Rate(rate), &performance).block(&mut out);
        size(&out)
    };
    for number in [36, 60, 84] {
        let here = loud(48_000, number);
        for rate in [16_000, 32_000, 44_100, 96_000, 192_000, 768_000] {
            let there = loud(rate, number);
            assert!(
                (0.85..1.18).contains(&(there / here)),
                "key {number} at {rate}: {there}, and {here} at 48000"
            );
        }
    }
}

/// A strike on a string that lies still, and one that comes from its other side, are not the same.
#[test]
fn a_second_strike_meets_a_string_that_moves() {
    let energy = |events: &[(usize, Event)]| {
        let performance = Performance::new(events.to_vec());
        let mut player = Player::new(RATE, &performance);
        player.block(&mut vec![[0.0; 2]; 4000]);
        player.strings.reading().energy
    };
    let one = energy(&[(3000, strike(48, 0, 2.0))]);
    let gains = (0..40).map(|late| {
        energy(&[
            (0, strike(48, 0, 2.0)),
            (2000 + late * 10, strike(48, 0, 2.0)),
        ]) / one
    });
    let (least, most) = gains.fold((f64::INFINITY, 0.0_f64), |(least, most), gain| {
        (least.min(gain), most.max(gain))
    });
    assert!(most > 1.3 * least, "{least} to {most} of one strike");
}

#[test]
fn the_functions_are_those_of_the_books() {
    for n in -2000..2000 {
        let x = f64::from(n) * 0.01;
        assert!((exp(x) / x.exp() - 1.0).abs() < 1e-14, "exp {x}");
        let (sin, cos) = sin_cos(x);
        assert!(
            (sin - x.sin()).abs() < 1e-14 && (cos - x.cos()).abs() < 1e-14,
            "sin and cos {x}"
        );
        let y = x.exp();
        assert!((ln(y) - y.ln()).abs() < 1e-14 * x.abs().max(1.0), "ln {y}");
    }
}
