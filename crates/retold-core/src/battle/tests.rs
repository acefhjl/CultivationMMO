use super::*;

// Each test supplies invented values; skill IDs equal the requested effect
// except 100 (normal attack), 101 (miss), 102 (special), and 103 (counterable).
struct Lab;
impl Catalog for Lab {
    fn species(&self, id: u8) -> Species {
        Species {
            stats: [55, 75, 60, if id == 1 { 100 } else { 10 }, 70],
            kinds: match id {
                4 => [9, 9],
                5 => [6, 6],
                6 => [6, 7],
                _ => [3, 3],
            },
            capture: if id == 3 { 0 } else { 135 },
            reward: 60,
            moves: if id == 1 {
                vec![(3, 1), (0, 100), (1, 50), (4, 60), (5, 29)]
            } else {
                vec![(0, 80)]
            },
            evolution: (id == 1).then_some((5, 2)),
        }
    }
    fn skill(&self, id: u8) -> Skill {
        Skill {
            power: match id {
                3 | 7 | 16 | 17 | 27 | 29 | 36 | 37 | 38 | 42 | 51 | 71 | 75 | 76 | 88 | 89 | 100..=103 => 35,
                _ => 0,
            },
            kind: match id {
                102 => 21,
                103 => 0,
                _ => 3,
            },
            accuracy: if id == 101 { 0 } else { 255 },
            pp: 12,
            effect: if (100..=103).contains(&id) { 0 } else { id },
        }
    }
    fn efficacy(&self, _: u8, against: u8) -> u16 {
        match against {
            9 => 0,
            6 => 200,
            7 => 50,
            _ => 100,
        }
    }
    fn name(&self, id: u8) -> String {
        format!("Spec-{id}")
    }
    fn skill_name(&self, id: u8) -> String {
        format!("Act-{id}")
    }
}

fn actor(species: u8, skill: u8) -> Member {
    let mut m = Member::new(&Lab, species, 30);
    m.moves = [skill, 0, 0, 0];
    m.heal(&Lab);
    m
}
fn duel(skill: u8) -> (Battle, [Member; 1]) {
    (Battle::new(vec![actor(2, 80)], false, 7), [actor(1, skill)])
}
const HIT: Action = Action::Move(0);

#[test]
fn leveling_evolution_preserves_spent_pp_and_trainer_sends_next() {
    let mut party = [Member::new(&Lab, 1, 4)];
    let mut weak = Member::new(&Lab, 2, 5);
    weak.hp = 1;
    let mut battle = Battle::new(vec![weak.clone(), weak], true, 0);
    battle.sides[1].confused = 2;
    let (out, log) = battle.turn(&Lab, &mut party, HIT);
    assert_eq!(out, Outcome::Continue);
    assert_eq!(battle.foes.len(), 1);
    assert_eq!(battle.sides[1], Side::default());
    assert_eq!(party[0].level, 5);
    assert_eq!(party[0].species, 2);
    assert_eq!(party[0].moves, [100, 50, 1, 60]);
    assert_eq!(party[0].pending_moves, [29]);
    let before = (battle.clone(), party.clone());
    assert_eq!(battle.turn(&Lab, &mut party, HIT).0, Outcome::Invalid);
    assert!(!party[0].resolve_move(&Lab, 29, Some(4)));
    assert!(!party[0].resolve_move(&Lab, 77, None));
    assert_eq!((&battle, &party), (&before.0, &before.1));
    assert!(party[0].resolve_move(&Lab, 29, Some(3)));
    assert_eq!(party[0].moves, [100, 50, 1, 29]);
    assert!(!party[0].resolve_move(&Lab, 29, Some(0)));
    assert!(log.iter().any(|s| s.contains("Act-29")));
    assert!(log.iter().any(|s| s.contains("Spec-2")));
    assert_eq!(battle.turn(&Lab, &mut party, Action::Move(3)).0, Outcome::Won);
    assert_eq!(party[0].pp[3], 11);
    assert_eq!(battle.turn(&Lab, &mut party, HIT).0, Outcome::Invalid);
}

#[test]
fn new_heal_and_valid() {
    let mut m = Member::new(&Lab, 1, 255);
    assert_eq!(m.level, 100);
    assert_eq!(m.moves, [50, 1, 60, 29]);
    m.hp = 0;
    m.status = 16;
    m.pp[2] = 1;
    assert!(m.valid());
    m.heal(&Lab);
    assert_eq!(m, Member::new(&Lab, 1, 100));
    assert!(!Member::new(&Lab, 0, 0).valid());
    m.hp = u16::MAX;
    assert!(!m.valid());
}

#[test]
fn malformed_inputs_and_disallowed_commands_are_inert() {
    let (mut b, mut p) = duel(100);
    b.trainer = true;
    let snapshot = (b.clone(), p.clone());
    for action in [
        Action::Switch(0),
        Action::Switch(usize::MAX),
        Action::Move(usize::MAX),
        Action::Move(2),
        Action::Run,
        Action::Capture(255),
    ] {
        assert_eq!(b.turn(&Lab, &mut p, action).0, Outcome::Invalid);
        assert_eq!((&b, &p), (&snapshot.0, &snapshot.1));
    }
    assert_eq!(b.turn(&Lab, &mut [], HIT).0, Outcome::Invalid);
    p[0].level = 0;
    assert_eq!(b.turn(&Lab, &mut p, HIT).0, Outcome::Invalid);
    b.foes.clear();
    assert_eq!(b.turn(&Lab, &mut p, HIT).0, Outcome::Invalid);
}

#[test]
fn capture_flee_and_external_item_cost() {
    let (mut b, mut p) = duel(100);
    b.foes[0] = actor(3, 100);
    assert_eq!(b.turn(&Lab, &mut p, Action::Capture(4)).0, Outcome::Invalid);
    for command in [Action::Capture(3), Action::Item] {
        let hp = p[0].hp;
        assert_eq!(b.turn(&Lab, &mut p, command).0, Outcome::Continue);
        assert!(p[0].hp < hp);
    }
    let caught = b.foes[0].clone();
    assert_eq!(caught.pp[0], 10);
    assert_eq!(
        b.turn(&Lab, &mut p, Action::Capture(255)).0,
        Outcome::Caught(caught)
    );
    let (mut b, mut p) = duel(100);
    assert_eq!(b.turn(&Lab, &mut p, Action::Run).0, Outcome::Fled);
}

#[test]
fn switch_then_auto_replace_and_loss() {
    let (mut b, [mut lead]) = duel(100);
    b.foes[0] = actor(2, 100);
    b.sides[0].stages[3] = 2;
    lead.hp = 1;
    let mut p = [lead, actor(3, 100)];
    assert_eq!(b.turn(&Lab, &mut p, Action::Switch(1)).0, Outcome::Continue);
    assert_eq!(b.sides[0], Side::default());
    assert!(p[0].hp < p[0].stats[0]);
    p[0].hp = 1;
    assert_eq!(b.turn(&Lab, &mut p, Action::Item).0, Outcome::Continue);
    assert_eq!((p[0].species, p[1].hp), (1, 0));
    assert_eq!(b.turn(&Lab, &mut p, Action::Item).0, Outcome::Lost);
}

#[test]
fn accuracy_immunity_and_dual_efficacy() {
    let hit = |skill, species| {
        let (mut b, mut p) = duel(skill);
        b.foes[0] = actor(species, 80);
        let start = b.foes[0].hp;
        b.turn(&Lab, &mut p, HIT);
        assert_eq!(p[0].pp[0], 11);
        start - b.foes.first().map_or(0, |foe| foe.hp)
    };
    assert_eq!(hit(101, 2), 0);
    assert_eq!(hit(100, 4), 0);
    let basic = hit(100, 2);
    assert!(basic > 0);
    assert_eq!(hit(100, 6), basic);
    assert!(hit(100, 5) >= 2 * basic);
    assert!(hit(38, 2) > basic);
    assert!(hit(29, 2) > basic);
}

#[test]
fn status_pp_drain_recoil_and_recovery() {
    let (mut b, mut p) = duel(1);
    b.turn(&Lab, &mut p, HIT);
    assert!(b.foes[0].status > 0);
    assert_eq!(b.foes[0].pp[0], 12);
    let (mut b, mut p) = duel(60);
    b.turn(&Lab, &mut p, HIT);
    assert_eq!(b.foes[0].status, 8);
    assert!(b.foes[0].hp < b.foes[0].stats[0]);
    for (skill, increases) in [(3, true), (50, true), (42, false)] {
        let (mut b, mut p) = duel(skill);
        p[0].hp = 45;
        b.turn(&Lab, &mut p, HIT);
        assert_eq!(p[0].hp > 45, increases);
        assert_ne!(p[0].hp, 45);
    }
}

#[test]
fn buff_debuff_disable_and_no_pp_fallback() {
    let (mut b, mut p) = duel(44);
    b.turn(&Lab, &mut p, HIT);
    assert_eq!(b.sides[0].stages[0], 2);
    p[0].moves[0] = 19;
    b.turn(&Lab, &mut p, HIT);
    assert_eq!(b.sides[1].stages[1], -1);
    p[0].moves[0] = 81;
    b.turn(&Lab, &mut p, HIT);
    assert_eq!(b.sides[1].disabled, 80);
    assert!(b.sides[1].disable_turns > 0);
    let (mut b, mut p) = duel(100);
    p[0].pp = [0; 4];
    b.turn(&Lab, &mut p, HIT);
    assert!(b.foes[0].hp < b.foes[0].stats[0]);
    assert!(p[0].hp < p[0].stats[0]);
    assert_eq!(p[0].pp, [0; 4]);
}

#[test]
fn saved_state_can_resume_deterministically() {
    fn savable<T: Serialize + for<'de> Deserialize<'de>>() {}
    savable::<(Battle, Vec<Member>)>();
    let (mut b, mut p) = duel(29);
    b.turn(&Lab, &mut p, HIT);
    let (mut other, mut team) = (b.clone(), p.clone());
    for _ in 0..3 {
        assert_eq!(b.turn(&Lab, &mut p, HIT), other.turn(&Lab, &mut team, HIT));
        assert_eq!((&b, &p), (&other, &team));
    }
}

#[test]
fn all_effect_bytes_extreme_stats_are_bounded() {
    struct Edge(u8);
    impl Catalog for Edge {
        fn species(&self, id: u8) -> Species {
            Lab.species(id)
        }
        fn skill(&self, _: u8) -> Skill {
            Skill {
                effect: self.0,
                power: 255,
                accuracy: 255,
                pp: 1,
                kind: 255,
            }
        }
        fn efficacy(&self, _: u8, _: u8) -> u16 {
            u16::MAX
        }
    }
    for effect in 0..=255 {
        let (mut b, mut p) = duel(100);
        p[0].level = 100;
        p[0].stats = [u16::MAX; 5];
        b.foes[0].stats = [u16::MAX, 1, 1, 1, 1];
        b.foes[0].hp = u16::MAX;
        b.sides[0].stages = [i8::MAX; 6];
        b.sides[1].stages = [i8::MIN; 6];
        b.turn(&Edge(effect), &mut p, HIT);
        assert!(p[0].valid());
        assert!(b.foes.iter().all(Member::valid));
    }
}

#[test]
fn learning_replaces_only_the_selected_move_without_refilling_others() {
    let mut member = Member::new(&Lab, 1, 4);
    member.pp = [1, 7, 4, 0];
    member.hp -= 2;
    let mut target = Member::new(&Lab, 2, 5);
    target.hp = 1;
    let mut party = [member];
    let mut b = Battle::new(vec![target], true, 5);
    assert_eq!(b.turn(&Lab, &mut party, HIT).0, Outcome::Won);
    assert_eq!(party[0].pp, [0, 7, 4, 0]);
    assert!(party[0].resolve_move(&Lab, 29, Some(1)));
    assert_eq!(party[0].pp, [0, 12, 4, 0]);
    assert_eq!(party[0].hp, party[0].stats[0] - 2);
}

#[test]
fn residual_knockout_and_recoil_do_not_revive_a_fainted_member() {
    let (mut b, mut p) = duel(80);
    p[0].hp = 1;
    p[0].status = 16;
    assert_eq!(b.turn(&Lab, &mut p, HIT).0, Outcome::Lost);
    let (mut b, mut p) = duel(42);
    p[0].hp = 1;
    p[0].xp = threshold(31) - 1;
    b.foes[0].hp = 1;
    assert_eq!(b.turn(&Lab, &mut p, HIT).0, Outcome::Lost);
    assert_eq!(p[0].hp, 0);
}

#[test]
fn fill_gaps_then_queue_new_offers_in_order_even_across_evolution() {
    let mut m = Member::new(&Lab, 1, 4);
    m.moves[1] = 0;
    m.pp[1] = 0;
    let set = Species {
        moves: vec![(4, 41), (4, 50), (4, 41), (4, 44), (4, 0)],
        ..Default::default()
    };
    m.learn_at_level(&Lab, &set, &mut vec![]);
    assert_eq!(m.moves, [100, 41, 1, 60]);
    assert_eq!(m.pp[1], 12);
    assert_eq!(m.pending_moves, [50, 44]);
    m.reward(&Lab, &Member::new(&Lab, 2, 5), true, 1, &mut vec![]);
    assert_eq!(m.species, 2);
    assert_eq!(m.pending_moves, [50, 44, 29]);
    assert!(m.resolve_move(&Lab, 50, None));
    assert!(m.resolve_move(&Lab, 44, Some(0)));
    assert!(m.resolve_move(&Lab, 29, Some(2)));
    assert_eq!(m.moves, [44, 41, 29, 60]);
    assert!(m.pending_moves.is_empty());
}

#[test]
fn participants_follow_swaps_through_save_and_reset_between_opponents() {
    let mut party = [actor(1, 100), actor(1, 100), actor(1, 100)];
    for (m, name) in party.iter_mut().zip(["A", "B", "C"]) {
        m.nickname = name.into();
    }
    let initial = party[0].xp;
    let mut foe = actor(2, 80);
    foe.hp = 1;
    let mut b = Battle::new(vec![foe.clone(), foe], true, 7);
    assert_eq!(b.turn(&Lab, &mut party, Action::Switch(2)).0, Outcome::Continue);
    let bytes = serde_json::to_vec(&(&b, &party)).unwrap();
    let (mut b, mut party): (Battle, [Member; 3]) = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(b.turn(&Lab, &mut party, Action::Switch(2)).0, Outcome::Continue);
    assert_eq!(b.turn(&Lab, &mut party, HIT).0, Outcome::Continue);
    // A and C took part. B did not. Sending A back out does not count twice.
    assert_eq!(party.each_ref().map(|m| m.xp - initial), [225, 0, 225]);
    assert_eq!(b.turn(&Lab, &mut party, HIT).0, Outcome::Won);
    assert_eq!(party.each_ref().map(|m| m.xp - initial), [675, 0, 225]);
    assert!(party[1].training.is_none());
    assert_eq!(party[2].training.as_ref().unwrap().effort, [27, 37, 30, 5, 35]);
    assert_eq!(party[0].training.as_ref().unwrap().effort, [82, 112, 90, 15, 105]);
}

#[test]
fn fainted_participants_do_not_take_a_share_or_revive_on_double_knockout() {
    let (mut b, [mut a]) = duel(42);
    a.hp = 1;
    a.xp = threshold(31) - 1;
    b.foes[0].hp = 1;
    let mut party = [a, actor(1, 100)];
    assert_eq!(b.turn(&Lab, &mut party, HIT).0, Outcome::Won);
    assert_eq!(party[1].hp, 0);
    assert_eq!(party[1].level, 30);
    assert_eq!(party[0].xp, threshold(30));
    let mut foe = actor(2, 100);
    foe.hp = 1;
    let mut b = Battle::new(vec![foe], true, 14);
    let mut party = [actor(1, 100), actor(1, 100), actor(3, 100)];
    party[1].hp = 1;
    assert_eq!(b.turn(&Lab, &mut party, Action::Switch(1)).0, Outcome::Continue);
    assert_eq!(party[1].hp, 0);
    assert_eq!(b.turn(&Lab, &mut party, HIT).0, Outcome::Won);
    assert_eq!(party[0].xp, threshold(30) + 450);
    assert_eq!(party[1].xp, threshold(30));
    assert_eq!(party[2].xp, threshold(30));
}

#[test]
fn advance_only_while_committed_no_input_can_spend_another_move_or_change_rng() {
    for id in [26, 27, 36, 37, 51, 75, 76] {
        let (mut b, [lead]) = duel(id);
        let mut party = [lead, actor(2, 100)];
        party[0].pp[0] = 1;
        let before = (b.clone(), party.clone());
        assert_eq!(b.turn(&Lab, &mut party, Action::Advance).0, Outcome::Invalid);
        assert_eq!((&b, &party), (&before.0, &before.1));
        assert_eq!(b.turn(&Lab, &mut party, HIT).0, Outcome::Continue);
        assert!(b.sides[0].committed());
        assert!(b.valid_state(&Lab, &party[0]));
        let saved = (b.clone(), party.clone());
        for action in [
            HIT,
            Action::Capture(255),
            Action::Switch(1),
            Action::Run,
            Action::Item,
        ] {
            assert_eq!(b.turn(&Lab, &mut party, action).0, Outcome::Invalid);
            assert_eq!((&b, &party), (&saved.0, &saved.1));
        }
        let encoded = serde_json::to_vec(&saved).unwrap();
        let (mut other, mut team): (Battle, [Member; 2]) = serde_json::from_slice(&encoded).unwrap();
        while b.sides[0].committed() && !b.ended {
            assert!(b.turns < 12, "loop on {id}");
            let step = b.turn(&Lab, &mut party, Action::Advance);
            assert_eq!(step, other.turn(&Lab, &mut team, Action::Advance));
            assert_eq!((&b, &party), (&other, &team));
            assert_eq!(party[0].pp[0], 0);
            if !b.ended {
                assert!(b.valid_state(&Lab, &party[0]));
            }
        }
        if id == 27 {
            assert!(b.sides[0].confused > 0);
        }
        if id == 36 {
            assert_eq!(b.sides[1].trapped, 0);
        }
    }
}

#[test]
fn either_side_can_dodge_then_return_and_interruption_ends_invulnerability() {
    let (mut b, mut p) = duel(100);
    let mut fast = actor(1, 51);
    fast.stats[3] = 999;
    fast.pp[0] = 1;
    b.foes[0] = fast.clone();
    b.turn(&Lab, &mut p, HIT);
    assert_eq!(b.foes[0].hp, fast.hp);
    assert_eq!(p[0].hp, p[0].stats[0]);
    assert_eq!(b.foes[0].pp[0], 0);
    let mut interrupted = b.clone();
    interrupted.foes[0].status = 2;
    let mut copy = p.clone();
    interrupted.turn(&Lab, &mut copy, HIT);
    assert!(interrupted.foes[0].hp < fast.hp);
    assert_eq!(copy[0].hp, copy[0].stats[0]);
    assert!(!interrupted.sides[1].committed());
    b.turn(&Lab, &mut p, HIT);
    assert!(b.foes[0].hp < fast.hp);
    assert!(p[0].hp < p[0].stats[0]);
    assert!(!b.sides[1].committed());
    let (mut b, mut p) = duel(51);
    b.foes[0] = actor(2, 17);
    b.turn(&Lab, &mut p, HIT);
    assert!(p[0].hp < p[0].stats[0]);
}

#[test]
fn traps_respect_order_and_end_on_the_final_strike_or_replacement() {
    let (mut b, mut p) = duel(100);
    let mut foe = actor(2, 36);
    p[0].stats[2] = 180; // survive even the longest hold
    foe.stats[3] = 999;
    b.foes[0] = foe;
    b.turn(&Lab, &mut p, HIT);
    assert_eq!(p[0].pp[0], 12);
    assert!(b.sides[0].trapped > 0);
    while !b.ended && b.sides[0].committed() {
        assert!(b.turns < 6);
        b.turn(&Lab, &mut p, Action::Advance);
        assert_eq!(p[0].pp[0], 12);
    }
    assert!(!b.ended);
    assert!(!b.sides[1].committed());
    assert_eq!(b.foes[0].pp[0], 11);
    let (mut b, mut p) = duel(36);
    b.foes.push(actor(3, 80));
    b.turn(&Lab, &mut p, HIT);
    b.foes[0].hp = 1;
    assert_eq!(b.turn(&Lab, &mut p, Action::Advance).0, Outcome::Continue);
    assert!(!b.sides[0].committed());
    assert_eq!(b.sides[1], Side::default());
}

#[test]
fn stored_damage_counters_only_real_hits_and_rest_clears_toxic_growth() {
    let (mut b, mut p) = duel(26);
    b.foes[0] = actor(2, 100);
    let before = p[0].hp;
    let foe_hp = b.foes[0].hp;
    b.turn(&Lab, &mut p, HIT);
    while matches!(b.sides[0].follow_up, Some(FollowUp::Store { left: 2.., .. })) {
        b.turn(&Lab, &mut p, Action::Advance);
    }
    let received = before - p[0].hp;
    assert!(received > 0);
    b.turn(&Lab, &mut p, Action::Advance);
    assert_eq!(
        b.foes.first().map_or(0, |m| m.hp),
        foe_hp.saturating_sub(received * 2)
    );
    let (mut b, mut p) = duel(82);
    b.turn(&Lab, &mut p, HIT);
    let hp = b.foes[0].hp;
    let tick = b.foes[0].stats[0] - hp;
    assert_eq!(b.foes[0].status, 8);
    b.turn(&Lab, &mut p, Action::Item);
    assert_eq!(hp - b.foes[0].hp, tick * 2);
    b.foes[0].moves[0] = 31;
    b.turn(&Lab, &mut p, Action::Item);
    assert_eq!(b.sides[1].toxic, 0);
    assert_eq!(b.foes[0].hp, b.foes[0].stats[0]);
    assert_eq!(b.foes[0].status, 2);
}

#[test]
fn temporary_moves_stats_and_types_never_follow_a_switch_or_capture() {
    for id in [24, 69, 77] {
        let (mut b, [lead]) = duel(id);
        let mut party = [lead.clone(), actor(3, 100)];
        b.foes[0] = actor(5, 100);
        b.turn(&Lab, &mut party, HIT);
        let s = &b.sides[0];
        if id != 77 {
            assert_eq!(s.kinds, Some([6, 6]));
        }
        if id == 69 {
            assert_eq!(s.copied_stats.unwrap()[2], b.foes[0].stats[3]);
        }
        if id != 24 {
            let pp = if id == 69 { 5 } else { 11 };
            assert_eq!(s.loadout(&party[0])[0], (100, pp));
            b.turn(&Lab, &mut party, HIT);
            assert_eq!(b.sides[0].loadout(&party[0])[0], (100, pp - 1));
        }
        assert_eq!(party[0].stats, lead.stats);
        assert_eq!(party[0].moves, lead.moves);
        assert_eq!(party[0].pp[0], 11);
        b.turn(&Lab, &mut party, Action::Switch(1));
        assert_eq!(b.sides[0], Side::default());
        assert_eq!(party[1].moves, lead.moves);
    }
    let (mut b, mut p) = duel(100);
    b.foes[0] = actor(2, 69);
    b.turn(&Lab, &mut p, Action::Item);
    assert!(b.sides[1].copied_stats.is_some());
    let Outcome::Caught(m) = b.turn(&Lab, &mut p, Action::Capture(255)).0 else {
        panic!()
    };
    assert_eq!(m.moves, [69, 0, 0, 0]);
    assert_eq!(m.pp[0], 11);
}

#[test]
fn decoy_blocks_status_and_excess_damage_without_charging_twice() {
    let (mut b, mut p) = duel(68);
    b.foes[0] = actor(2, 60);
    let max = p[0].hp;
    b.turn(&Lab, &mut p, HIT);
    assert_eq!(p[0].hp, max - max / 4);
    assert_eq!(p[0].status, 0);
    assert_eq!(b.sides[0].decoy, max / 4 + 1);
    b.foes[0].moves[0] = 86;
    b.turn(&Lab, &mut p, HIT);
    assert_eq!(p[0].hp, max - max / 4);
    assert_eq!(b.sides[0].decoy, 0);
    b.turn(&Lab, &mut p, Action::Item);
    assert_eq!(p[0].hp, max - max / 4 - 40);
    p[0].hp = 1;
    b.foes[0].moves[0] = 80;
    b.turn(&Lab, &mut p, HIT);
    assert_eq!(p[0].hp, 1);
    assert_eq!(b.sides[0].decoy, 0);
}

#[test]
fn priority_counter_and_fixed_damage_are_independent_of_speed_and_stages() {
    let (mut b, mut p) = duel(89);
    p[0].stats[3] = 1;
    p[0].hp = 1;
    b.foes[0] = actor(2, 100);
    b.foes[0].hp = 1;
    assert_eq!(b.turn(&Lab, &mut p, HIT).0, Outcome::Won);
    let (mut b, mut p) = duel(90);
    b.foes[0] = actor(2, 103);
    let before = p[0].hp;
    let foe = b.foes[0].hp;
    b.turn(&Lab, &mut p, HIT);
    assert_eq!(foe - b.foes[0].hp, 2 * (before - p[0].hp));
    b.foes[0].moves[0] = 102;
    let before = b.foes[0].hp;
    b.turn(&Lab, &mut p, HIT);
    assert_eq!(b.foes[0].hp, before);
    for (id, n) in [(85, 20), (86, 40), (35, 30)] {
        let (mut b, mut p) = duel(id);
        b.sides[0].stages[0] = -6;
        b.sides[1].shield = true;
        let before = b.foes[0].hp;
        b.turn(&Lab, &mut p, HIT);
        assert_eq!(before - b.foes[0].hp, n);
    }
}

#[test]
fn echoed_and_random_commands_keep_the_resolved_move_for_next_turn() {
    struct Tiny;
    impl Catalog for Tiny {
        fn species(&self, id: u8) -> Species {
            Lab.species(id)
        }
        fn skill(&self, id: u8) -> Skill {
            if matches!(id, 9 | 37 | 78) {
                Lab.skill(id)
            } else {
                Skill::default()
            }
        }
        fn efficacy(&self, _: u8, _: u8) -> u16 {
            100
        }
    }
    for id in [9, 78] {
        let (mut b, mut party) = duel(id);
        b.foes[0].moves = [0; 4];
        b.foes[0].pp = [0; 4];
        b.sides[1].last_skill = 37;
        assert_eq!(b.turn(&Tiny, &mut party, HIT).0, Outcome::Continue);
        assert_eq!(
            b.sides[0].follow_up,
            Some(FollowUp::Release {
                id: 37,
                hidden: false
            })
        );
        assert!(b.valid_state(&Tiny, &party[0]));
        let hp = b.foes[0].hp;
        b.turn(&Tiny, &mut party, Action::Advance);
        assert!(b.foes[0].hp < hp);
        assert_eq!(party[0].pp[0], 11);
        assert!(b.sides[0].follow_up.is_none());
    }
    let (mut b, mut p) = duel(9);
    b.sides[1].last_skill = 9;
    assert!(b.turn(&Tiny, &mut p, HIT).1.iter().any(|s| s.contains("No move")));
}

#[test]
fn disable_on_the_only_move_cannot_turn_the_selected_attack_into_recoil() {
    let (mut b, mut p) = duel(100);
    b.foes[0] = actor(2, 81);
    b.foes[0].stats[3] = 500;
    let hp = p[0].hp;
    let foe_hp = b.foes[0].hp;
    let (_, log) = b.turn(&Lab, &mut p, HIT);
    assert_eq!(b.foes[0].hp, foe_hp, "{log:?}");
    assert_eq!(p[0].hp, hp);
    assert_eq!(p[0].pp[0], 12);
    assert!(b.sides[0].choices(&p[0]).is_empty());
    b.turn(&Lab, &mut p, HIT);
    assert!(p[0].hp < hp);
    assert!(b.foes[0].hp < foe_hp);
}
