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
    let mut keyboard = Keyboard::new(Recorder::default());
    keyboard.write_keys(assignments).unwrap();
    keyboard.io.0
}

fn repeated(group: [u8; 2]) -> [u8; PACKET] {
    std::array::from_fn(|i| if i % 8 < 2 { group[i % 8] } else { 0 })
}

#[test]
fn lighting_matches_the_recording() {
    let packet = lighting_packet(Lighting { effect: 8, brightness: 4, speed: 2 }).unwrap();
    assert_eq!(packet[..8], [7, 0xff, 0xff, 8, 4, 2, 0, 0]);
    assert!(lighting_packet(Lighting { effect: 19, brightness: 4, speed: 2 }).is_err());
    assert!(lighting_packet(Lighting { effect: 0, brightness: 5, speed: 2 }).is_err());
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

#[test]
fn modifiers_are_released_in_reverse_order() {
    let slot = shortcut_slot(&Assignment { key: CAPS_LOCK, modifiers: 3, sends: A });
    assert_eq!(slot[4..], [0xe0, 1, 0xe1, 1, 4, 1, 4, 0x81, 0xe1, 0x81, 0xe0, 0x81]);
}

#[test]
fn bad_tables_are_refused() {
    let a = |key, modifiers| Assignment { key, modifiers, sends: A };
    assert!(key_table(&[a(CAPS_LOCK, 0), a(CAPS_LOCK, 1)]).is_err());
    assert!(key_table(&[a(0xff, 0)]).is_err());
    let many = |modifiers| KEYS[..13].iter().map(|&k| a(k, modifiers)).collect::<Vec<_>>();
    assert!(key_table(&many(0)).is_err());
    assert!(key_table(&many(1)).is_err());
    assert!(key_table(&many(0)[..12]).is_ok());
}
