use super::*;

const CAPS_LOCK: u8 = 0x39;
const A: u8 = 0x04;

#[derive(Default)]
struct Recorder(Packets);

impl Transport for Recorder {
    fn set_feature(&mut self, report: &[u8]) -> Result<()> {
        self.0.push(report.try_into().unwrap());
        Ok(())
    }
    fn get_feature(&mut self, _: u8) -> Result<Vec<u8>> {
        unreachable!()
    }
    fn read_event(&mut self, _: Duration) -> Result<Option<Vec<u8>>> {
        unreachable!()
    }
    fn sleep(&mut self, _: Duration) {}
}

fn written(assignments: &[Assignment]) -> Packets {
    written_with(assignments, &[])
}

fn written_with(assignments: &[Assignment], macros: &[Macro]) -> Packets {
    let mut keyboard = Keyboard::new(Recorder::default(), MONO65);
    keyboard.write_keys(assignments, macros).unwrap();
    keyboard.io.0
}

fn repeated(group: [u8; 2]) -> [u8; PACKET] {
    std::array::from_fn(|i| if i % 8 < 2 { group[i % 8] } else { 0 })
}

#[test]
fn lighting_matches_the_recording() {
    let packet = lighting_packet(MONO65, Lighting { effect: 8, brightness: 4, speed: 2 }).unwrap();
    assert_eq!(packet[..8], [7, 0xff, 0xff, 8, 4, 2, 0, 0]);
    assert!(lighting_packet(MONO65, Lighting { effect: 19, brightness: 4, speed: 2 }).is_err());
    assert!(lighting_packet(MONO65, Lighting { effect: 0, brightness: 5, speed: 2 }).is_err());
}

#[test]
fn music_matches_the_recording() {
    let mut keyboard = Keyboard::new(Recorder::default(), MONO65);
    keyboard.write_music(MusicMode::One, 0).unwrap();
    keyboard.write_music(MusicMode::Two, 200).unwrap();
    assert_eq!(keyboard.io.0[0], padded(&[7, 0x23, 0x45, 0x67, 0x89, 1]));
    assert_eq!(keyboard.io.0[1][5..8], [2, 200, 0]);
}

#[test]
fn empty_table_matches_the_recording() {
    let mut expected = vec![padded(&[7, 0x01, 0x23, 0x45, 0x67])];
    expected.extend([repeated([7, 0x88]); 16]);
    expected.push(padded(&[7, 0xab, 0xcd, 0xef]));
    expected.push(padded(&[7, 0x76, 0x54, 0x32, 0x10]));
    expected.push(repeated([7, 0x99]));
    expected.push(padded(&[7, 0xfe, 0xdc, 0xba]));
    assert_eq!(written(&[]), expected);
}

#[test]
fn replacement_matches_the_packet_tried_on_hardware() {
    let packets = written(&[Assignment { key: CAPS_LOCK, modifiers: 0, sends: A }]);
    let mut expected = repeated([7, 0x99]);
    expected[2] = CAPS_LOCK;
    expected[18] = A;
    assert_eq!(packets[19], expected);
    assert_eq!(packets[..19], written(&[])[..19]);
}

#[test]
fn shortcut_matches_the_packet_tried_on_hardware() {
    let packets = written(&[Assignment { key: CAPS_LOCK, modifiers: 1, sends: A }]);
    let start = [7, 0x88, 0, 0, 0x39, 1, 0xe0, 1, 7, 0x88, 4, 1, 4, 0x81, 0xe0, 0x81];
    assert_eq!(packets[1][..16], start);
    assert_eq!(packets[1][16..], repeated([7, 0x88])[16..]);
    assert_eq!(packets[2..], written(&[])[2..]);
}

fn step(key: u8, release: bool, delay_ms: u16) -> Step {
    Step { key, release, delay_ms }
}

fn tap(key: u8) -> Vec<Step> {
    vec![step(key, false, 10), step(key, true, 10)]
}

fn macro_on(key: u8, steps: Vec<Step>) -> Macro {
    Macro { key, repeat: 1, steps }
}

#[test]
fn modifiers_are_released_in_reverse_order() {
    let m = shortcut_macro(&Assignment { key: CAPS_LOCK, modifiers: 3, sends: A });
    let order: Vec<_> = m.steps.iter().map(|s| (s.key, s.release)).collect();
    let pressed = [(0xe0, false), (0xe1, false), (A, false)];
    assert_eq!(order[..3], pressed);
    assert_eq!(order[3..], [(A, true), (0xe1, true), (0xe0, true)]);
}

#[test]
fn a_shortcut_and_the_same_macro_are_stored_alike() {
    let ctrl_a = vec![step(0xe0, false, 10), step(A, false, 10), step(A, true, 10), step(0xe0, true, 10)];
    let shortcut = written(&[Assignment { key: CAPS_LOCK, modifiers: 1, sends: A }]);
    assert_eq!(written_with(&[], &[macro_on(CAPS_LOCK, ctrl_a)]), shortcut);
}

#[test]
fn macros_follow_shortcuts_in_their_own_slot() {
    let shortcut = Assignment { key: CAPS_LOCK, modifiers: 1, sends: A };
    let m = Macro { key: 0x29, repeat: 3, steps: tap(A) };
    let packets = written_with(&[shortcut], &[m]);
    let data: Vec<u8> = packets[1..17]
        .iter()
        .flat_map(|p| p.chunks(8).flat_map(|group| group[2..].to_vec()))
        .collect();
    assert_eq!(data[2], CAPS_LOCK);
    assert_eq!(data[64..73], [0, 0, 0x29, 3, A, 0x01, A, 0x81, 0]);
}

#[test]
fn delays_use_the_unit_that_fits() {
    assert_eq!(timing(&step(A, false, 0)), 1);
    assert_eq!(timing(&step(A, false, 310)), 31);
    assert_eq!(timing(&step(A, true, 500)), 0x80 | 0x20 | 10);
    assert_eq!(timing(&step(A, false, 9999)), 0x20 | 31);
    assert_eq!([14, 15, 320, 330].map(supported_delay), [10, 20, 300, 350]);
}

#[test]
fn macros_that_could_leave_a_key_stuck_are_refused() {
    let check = |steps| check_keys(MONO65, &[], &[macro_on(CAPS_LOCK, steps)]);
    assert!(check(tap(A)).is_ok());
    assert!(check(vec![]).is_err());
    assert!(check(vec![step(A, false, 10)]).is_err());
    assert!(check(vec![step(A, true, 10)]).is_err());
    assert!(check([tap(A), vec![step(A, false, 10)]].concat()).is_err());
    assert!(check((0..15).flat_map(|_| tap(A)).collect()).is_ok());
    assert!(check((0..16).flat_map(|_| tap(A)).collect()).is_err());
}

#[test]
fn bad_tables_are_refused() {
    let a = |key, modifiers| Assignment { key, modifiers, sends: A };
    assert!(check_keys(MONO65, &[a(CAPS_LOCK, 0), a(CAPS_LOCK, 1)], &[]).is_err());
    assert!(check_keys(MONO65, &[a(CAPS_LOCK, 0)], &[macro_on(CAPS_LOCK, tap(A))]).is_err());
    assert!(check_keys(MONO65, &[a(0xff, 0)], &[]).is_err());
    let many = |modifiers| MONO65.keys()[..13].iter().map(|&k| a(k, modifiers)).collect::<Vec<_>>();
    assert!(check_keys(MONO65, &many(0), &[]).is_err());
    assert!(check_keys(MONO65, &many(1), &[]).is_err());
    assert!(check_keys(MONO65, &many(0)[..12], &[]).is_ok());
    assert!(check_keys(MONO65, &many(1)[..12], &[]).is_ok());
    assert!(check_keys(MONO65, &many(1)[..12], &[macro_on(0x04, tap(A))]).is_err());
}

fn interface(pid: u16, usage_page: u16, usage: u16, product: &str) -> Interface {
    Interface { id: Match { vid: 0x1a2c, pid, usage_page, usage }, product: product.into() }
}

fn plugged_in(pid: u16, product: &str) -> Detected {
    choose(&[interface(pid, 1, 6, product), interface(pid, 0xff01, 1, product)]).unwrap()
}

#[test]
fn every_mono_keyboard_is_recognised() {
    assert_eq!(choose(&[]), None);
    for model in MODELS {
        let found = plugged_in(model.usb_pid, &model.name.replace(' ', ""));
        assert_eq!((found.name.as_str(), found.model), (model.name, Some(model)));
    }
    assert_eq!(plugged_in(0x6180, "").model, Some(MONO65));
}

#[test]
fn unrelated_keyboards_are_named_but_never_supported() {
    let shown = |pid, product| {
        let found = plugged_in(pid, product);
        assert_eq!(found.model, None);
        found.name
    };
    assert_eq!(shown(0x1234, "MONO99"), "MONO 99");
    assert_eq!(shown(0x4568, "USB Keyboard"), "USB Keyboard");
    assert_eq!(shown(0x4568, ""), "Keyboard 1A2C:4568");
    assert_eq!(choose(&[interface(0x1234, 1, 2, "Mouse")]), None);
}

#[test]
fn a_supported_keyboard_wins_over_another_one() {
    let both = [interface(0x1234, 1, 6, "Other"), interface(0x6180, 0xff01, 1, "MONO65")];
    assert_eq!(choose(&both).unwrap().model, Some(MONO65));
}

#[test]
fn each_model_has_the_keys_from_its_layout() {
    assert_eq!(MODELS.map(|m| m.keys().len()), [66, 82, 81, 86, 100]);
    for model in MODELS {
        let mut keys = model.keys();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), model.keys().len());
    }
    let f1 = [Assignment { key: 0x3a, modifiers: 0, sends: 4 }];
    assert!(check_keys(MONO65, &f1, &[]).is_err());
    assert!(check_keys(MONO75, &f1, &[]).is_ok());
}

#[test]
fn effects_use_the_numbers_of_each_model() {
    let code = |model, effect| lighting_packet(model, Lighting { effect, brightness: 4, speed: 2 }).unwrap()[3];
    for model in [MONO65, MONO80, MONO100] {
        assert_eq!([0, 1, 18].map(|e| code(model, e)), [0, 1, 18]);
    }
    for model in [MONO75, MONO87] {
        assert_eq!([0, 1, 18].map(|e| code(model, e)), [0, 2, 19]);
    }
}
