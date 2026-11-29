//! The multiplayer reward unlocks and the Dossier reward reads (front-end logic, values only).
//!
//! - `Menu_UnlockMPSkins` 0x1ff2f8 maps each kind-1 reward bit to an `mp_characters` row through
//!   the switch at 0x1ff498 (jump table 0x308510, ids 0x26..0x37; each arm is
//!   `li v0,1; addiu v1,s1,-0x9c0 (mp_characters); ...; sb v0,off(v1)`, off = row·0x18+0x10;
//!   id 0x2c's arm stores nothing) [M]. The port's character rows must carry those ids.
//! - Earned reward bits open the rows: the game ORs the four bonus words, walks the 12 levels'
//!   counters 1..4 and raises the row byte for every set kind-1 (character) / kind-2 (scenario)
//!   bit [M 0x1ff2f8:94-160, 0x1ff698:52-90]; C_SBMPSCEN / C_SBMPBTCHOOSE gate on those bytes.
//! - The Dossier's Rewards page reads the `bonus` global [M Menu_GetLevelBonuses 0x1ffe98 →
//!   Menu_HasMedal(level, n, 0)], which a session without a codename also fills.

use nf_view::menu::{FrontEnd, MP_CHARACTERS, MP_SCENARIO_ROWS};

fn locked_fe(bonus: u64) -> FrontEnd {
    let mut fe = FrontEnd::new();
    fe.unlock_all = false;
    let mut p = nf_game::progress::Progress::default();
    p.bonus[0] = bonus;
    fe.session_progress = Some(p);
    fe
}

/// The ISO's ACTION.ELF (one PT_LOAD: file = vaddr − 0x106100).
fn action_elf() -> Option<Vec<u8>> {
    let path = std::env::var_os("NF_ISO")?;
    let img = nf_formats::iso9660::IsoImage::open(path).ok()?;
    img.read_file(img.find("/ACTION.ELF")?).ok()
}

fn u32_at(elf: &[u8], va: u32) -> u32 {
    let p = (va - 0x106100) as usize;
    u32::from_le_bytes([elf[p], elf[p + 1], elf[p + 2], elf[p + 3]])
}

#[test]
fn character_reward_ids_follow_the_unlock_switch() {
    // [M Menu_UnlockMPSkins 0x1ff2f8's jump table, decoded by hand from the arms]
    let switch: [(u32, usize); 17] = [
        (0x26, 26), (0x27, 12), (0x28, 20), (0x29, 27), (0x2a, 17), (0x2b, 24), (0x2d, 25),
        (0x2e, 21), (0x2f, 15), (0x30, 22), (0x31, 23), (0x32, 19), (0x33, 18), (0x34, 16),
        (0x35, 28), (0x36, 13), (0x37, 14),
    ];
    for (id, row) in switch {
        assert_eq!(MP_CHARACTERS[row].3, id, "row {row} opens on reward id {id:#x}");
    }
    assert!(MP_CHARACTERS.iter().all(|r| r.3 != 0x2c), "id 0x2c's arm unlocks no row");
}

#[test]
fn character_reward_ids_match_the_disc_jump_table() {
    let Some(elf) = action_elf() else { eprintln!("NF_ISO unset; skipped"); return };
    for i in 0..18u32 {
        let id = 0x26 + i;
        let arm = u32_at(&elf, 0x308510 + 4 * i);
        // An unlocking arm starts `li v0,1` (0x24020001) and its first `sb v0,off(v1)` is the
        // row byte (opcode 0x28, rs v1, rt v0).
        let rows: Vec<usize> = (0..6).map(|k| u32_at(&elf, arm + 4 * k))
            .filter(|w| w >> 16 == 0xa062).map(|w| ((w & 0xffff) as usize - 0x10) / 0x18).collect();
        if u32_at(&elf, arm) != 0x2402_0001 {
            assert!(MP_CHARACTERS.iter().all(|r| r.3 != id), "id {id:#x} unlocks nothing");
            continue;
        }
        let row = rows[0];
        assert_eq!(MP_CHARACTERS[row].3, id, "the disc's arm for {id:#x} stores row {row}");
    }
}

#[test]
fn an_earned_character_bit_opens_its_row() {
    // 0x07000005's tier-2 descriptor is the kind-1 bit 38 = 0x26 [D RewardsTable 0x2bc920 row 1].
    let fe = locked_fe(0);
    assert!(fe.mp_character_locked(26), "locked before the reward");
    assert!(!fe.mp_character_locked(0), "the always-open rows stay open");
    let fe = locked_fe(1 << 0x26);
    assert!(!fe.mp_character_locked(26), "bit 0x26 opens row 26");
    assert!(fe.mp_character_locked(17), "other reward rows stay locked");
    // Bit 44 (0x2c) has no descriptor and no switch arm: it opens nothing.
    let fe = locked_fe(1 << 0x2c);
    assert!((12..29).all(|r| fe.mp_character_locked(r)), "bit 0x2c opens no row");
}

#[test]
fn an_earned_scenario_bit_opens_its_row_after_the_page_walk() {
    let uplink = MP_SCENARIO_ROWS.iter().position(|r| r.4 == 0x39).unwrap();
    let mut fe = locked_fe(1 << 0x39);
    fe.unlock_mp_settings(); // P_MPSCENARIO's 0x4c [M 0x217348:23]
    assert!(!fe.mp_scenario_locked(uplink), "bit 0x39 opens Uplink");
    let demolition = MP_SCENARIO_ROWS.iter().position(|r| r.4 == 0x3b).unwrap();
    assert!(fe.mp_scenario_locked(demolition), "an unearned scenario stays locked");
}

#[test]
fn the_rewards_page_reads_a_session_without_a_codename() {
    // Level row 1 (0x07000005): bronze = bit 26 (counter 1).
    let fe = locked_fe(1 << 26);
    assert!(fe.profile.is_none());
    let rows = fe.reward_rows(1);
    assert!(rows[0].0, "the bronze stamp shows from the session's bonus word");
    assert!(!rows[1].0, "silver is not earned");
}

/// The language bank off the disc (USATxt.dat in FILES.BIN).
fn usa_text() -> Option<nf_formats::hud::Lang> {
    let path = std::env::var("NF_ISO").ok()?;
    let iso = nf_formats::iso9660::IsoImage::open(&path).ok()?;
    let (entries, b) = nf_formats::disc::files_bin_entries(&iso).ok()?;
    let fe = entries.iter().find(|e| e.name.eq_ignore_ascii_case("USATxt.dat"))?;
    let bin = iso.read_bytes(b.lba as u64 * 2048 + fe.offset as u64, fe.size as u64).ok()?;
    nf_formats::hud::Lang::parse(&bin).ok()
}

#[test]
fn every_character_row_names_from_the_disc() {
    let Some(lang) = usa_text() else { eprintln!("NF_ISO unset; skipped"); return };
    for (i, r) in MP_CHARACTERS.iter().enumerate() {
        let name = lang.bind(r.1).unwrap_or("");
        assert!(!name.trim().is_empty(), "row {i}'s name label {:#x} binds to text", r.1);
    }
    // The two rows whose reward ids swapped [D USATxt 0x22d / 0x22e].
    assert_eq!(lang.bind(MP_CHARACTERS[22].1), Some("May Day"));
    assert_eq!(lang.bind(MP_CHARACTERS[23].1), Some("Elektra King"));
    assert_eq!(lang.bind(MP_CHARACTERS[26].1), Some("Oddjob"));
}

fn on_character_prompt(bonus: u64, sel: usize) -> FrontEnd {
    let mut fe = locked_fe(bonus);
    fe.page = nf_view::menu::Page::MpSetup;
    fe.mp_setup_state = 3;
    fe.mp_setup_sel = sel;
    fe
}

#[test]
fn the_setup_character_list_holds_only_open_rows() {
    use nf_view::menu::Action;
    // [M Menu_GetMPSkins 0x1ffc98:24-27: a row with a 0 unlock byte is not added]
    let mut fe = on_character_prompt(0, 11);
    assert!(!fe.action(Action::Right), "nothing open past row 11 on a fresh profile");
    assert_eq!(fe.mp_setup_sel, 11);
    let mut fe = on_character_prompt(1 << 0x26, 11);
    assert!(fe.action(Action::Right));
    assert_eq!(fe.mp_setup_sel, 26, "the step skips the locked rows to the earned one");
    assert!(fe.action(Action::Left));
    assert_eq!(fe.mp_setup_sel, 11, "and back over them");
    let mut fe = on_character_prompt(0, 20);
    assert!(!fe.action(Action::Confirm), "a locked row cannot be picked");
    assert_eq!(fe.mp_setup_state, 3);
    assert_eq!(fe.mp_setup_char_sel(20), 0, "a locked stored skin re-selects the first row");
    // The unlock-everything default keeps every row.
    let mut fe = on_character_prompt(0, 11);
    fe.unlock_all = true;
    assert!(fe.action(Action::Right));
    assert_eq!(fe.mp_setup_sel, 12);
}
