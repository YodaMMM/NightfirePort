# master-reds-1129

Six tests went red on master after the 11-29 weapon-timing and use-key merges. Each was bisected
on master's first-parent history from 0f061d67e (all six green there and at ca98ebcbc).

| Test | First red | Verdict |
|---|---|---|
| fix_ss_grate_live: the_use_key_activates_an_ss_grate, the_pavillion_grill_opens_on_e_and_stays_open, the_bunker_bed_grate_opens_on_e_and_frees_the_volume | 4859bc135 (use key ignored during cut-scenes and while firing) | Test wrong. 07000002 opens on its intro scene with Bond disabled; the tests pressed E during it. `Player_Update` 0x193600:80-87 returns before any input arm while `BLData+0x94A != 1`, and `Player_Disable(player, 0)` writes it [M 0x195f70:16]. The tests now skip the intro with the game's skip action first. |
| fix_party_mission_live: the_07000008_safe_chain_works_in_play; fix_safe08_live: the_safe_pickups_take_after_the_safe_opens | 436f3512f (laser and stunner presses during release are lost) | Test wrong. After bolt 134 burned the tests released for 10 ticks and pressed again inside the beam's +0xB4 release script (view state 8, outside {0, 9, 0xB} [M 0x1a2e38 case 9's 0x400 arm; 0x1a5460:631-648]); the held trigger never re-arms without a fresh press [M 0x1a5460:601-629, Input_Action(9, 4) is the press bit]. The tests now wait for the idle script before the second bolt. |
| fix_satchel_stick_play_live: second_satchel_at_the_same_wall_sticks | 436f3512f (the next charge is drawn after placing one) | Test wrong. The second one-tick press landed during the next charge's draw (case 0xc's end → view state 3/4 [M 0x1a2e38 case 0xc :521-551 → case 3]), which the state gate refuses. The test now waits for the charge to come up. |

No game code changed. 30e27c50a, 100db5866 and f74792342 are not the cause of any of the six
(bisect: b63859bbf green for the safe and satchel tests, ca98ebcbc green for the grates).
