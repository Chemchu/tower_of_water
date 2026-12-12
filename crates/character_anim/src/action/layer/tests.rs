use super::*;
use crate::action::Cancel;
use crate::action::clip::{PitchNodes, Section};

fn test_priority(name: &str) -> u8 {
    match name {
        "hit" => 1,
        "death" => 10,
        _ => 0,
    }
}

impl ActionLayer {
    fn request(&mut self, name: &str) -> ActionRequest {
        self.expire_claims();
        self.want(&Claim {
            name: name.into(),
            priority: test_priority(name),
            keep: Keep::Once,
        })
    }
}

const STEP: f32 = 1.0 / 60.0;

fn node(index: u32) -> AnimationNodeIndex {
    AnimationNodeIndex::new(index as usize)
}

fn layer() -> ActionLayer {
    let mut clips = HashMap::default();
    clips.insert(
        "jab".to_owned(),
        ActionClip {
            nodes: [node(1), node(2)],
            duration: 1.0,
            cancel: Cancel::After(0.6),
            full_body: false,
            hold: false,
            speed: 1.0,
            exit_on_move: false,
            looping: false,
            section: None,
            pitch: None,
        },
    );
    clips.insert(
        "cross".to_owned(),
        ActionClip {
            nodes: [node(3), node(4)],
            duration: 1.0,
            cancel: Cancel::Always,
            full_body: false,
            hold: false,
            speed: 1.0,
            exit_on_move: false,
            looping: false,
            section: None,
            pitch: None,
        },
    );
    clips.insert(
        "hit".to_owned(),
        ActionClip {
            nodes: [node(7), node(8)],
            duration: 0.3,
            cancel: Cancel::Never,
            full_body: false,
            hold: false,
            speed: 1.0,
            exit_on_move: false,
            looping: false,
            section: None,
            pitch: None,
        },
    );
    clips.insert(
        "death".to_owned(),
        ActionClip {
            nodes: [node(5), node(6)],
            duration: 1.0,
            cancel: Cancel::Never,
            full_body: true,
            hold: true,
            speed: 1.0,
            exit_on_move: false,
            looping: false,
            section: None,
            pitch: None,
        },
    );
    ActionLayer::new(clips)
}

fn run(layer: &mut ActionLayer, seconds: f32) -> Vec<AnimationNodeIndex> {
    (0..(seconds / STEP).round() as usize)
        .flat_map(|_| layer.advance(STEP, false))
        .collect()
}

fn weight_of(layer: &ActionLayer, wanted: AnimationNodeIndex) -> f32 {
    layer
        .weights()
        .find(|(node, _)| *node == wanted)
        .map_or(0.0, |(_, weight)| weight)
}

#[test]
fn unknown_actions_are_reported() {
    assert_eq!(layer().request("kick"), ActionRequest::Unknown);
}

#[test]
fn requests_before_the_cancel_point_are_ignored() {
    let mut layer = layer();
    layer.request("jab");
    run(&mut layer, 0.3);
    assert_eq!(layer.request("jab"), ActionRequest::Locked);
    assert_eq!(layer.request("cross"), ActionRequest::Locked);
    assert!(!layer.status().unwrap().cancellable);
    assert!((layer.status().unwrap().progress - 0.3).abs() < 0.02);
}

#[test]
fn requests_after_the_cancel_point_restart_on_the_other_slot() {
    let mut layer = layer();
    assert_eq!(
        layer.request("jab"),
        ActionRequest::Started {
            node: node(1),
            variants: None,
        }
    );
    run(&mut layer, 0.65);
    assert!(layer.status().unwrap().cancellable);
    assert_eq!(
        layer.request("jab"),
        ActionRequest::Started {
            node: node(2),
            variants: None,
        }
    );
}

#[test]
fn restarting_crossfades_instead_of_snapping() {
    let mut layer = layer();
    layer.request("jab");
    run(&mut layer, 0.65);
    layer.request("jab");
    assert!((weight_of(&layer, node(1)) - 1.0).abs() < 1e-5);
    assert_eq!(weight_of(&layer, node(2)), 0.0);

    run(&mut layer, CROSSFADE / 2.0);
    let old = weight_of(&layer, node(1));
    let new = weight_of(&layer, node(2));
    assert!(old > 0.3 && old < 0.7 && new > 0.3 && new < 0.7);
    assert!((layer.presence() - 1.0).abs() < 0.05);

    let stopped = run(&mut layer, CROSSFADE);
    assert!(stopped.contains(&node(1)));
    assert!((weight_of(&layer, node(2)) - 1.0).abs() < 1e-5);
}

#[test]
fn higher_priority_actions_interrupt_locked_ones() {
    let mut layer = layer();
    layer.request("jab");
    run(&mut layer, 0.2);
    assert_eq!(layer.request("cross"), ActionRequest::Locked);
    assert!(matches!(
        layer.request("hit"),
        ActionRequest::Started { .. }
    ));
    assert_eq!(layer.request("jab"), ActionRequest::Locked);
    assert!(matches!(
        layer.request("death"),
        ActionRequest::Started { .. }
    ));
    assert_eq!(layer.request("hit"), ActionRequest::Locked);
}

#[test]
fn held_actions_keep_their_last_pose_until_released() {
    let mut layer = layer();
    layer.request("death");
    let stopped = run(&mut layer, 3.0);
    assert!(!stopped.contains(&node(5)));
    assert_eq!(layer.status().unwrap().name, "death");
    assert!((layer.presence() - 1.0).abs() < 1e-5);
    assert!((layer.full_body_weight() - 1.0).abs() < 1e-5);
    layer.release();
    assert!(layer.status().is_none());
    let stopped = run(&mut layer, CROSSFADE * 2.0);
    assert!(stopped.contains(&node(5)));
    assert_eq!(layer.presence(), 0.0);
}

#[test]
fn moving_ends_an_exitable_action_once_it_can_be_cancelled() {
    let mut layer = layer();
    layer.clips.get_mut("jab").unwrap().exit_on_move = true;
    layer.request("jab");
    layer.advance(0.3, true);
    assert_eq!(layer.status().unwrap().name, "jab");
    layer.advance(0.35, false);
    assert_eq!(layer.status().unwrap().name, "jab");
    layer.advance(STEP, true);
    assert!(layer.status().is_none());
    assert!(layer.presence() > 0.0);
}

#[test]
fn standing_still_lets_an_exitable_action_finish() {
    let mut layer = layer();
    layer.clips.get_mut("jab").unwrap().exit_on_move = true;
    layer.request("jab");
    layer.advance(0.7, false);
    assert_eq!(layer.status().unwrap().name, "jab");
}

#[test]
fn upper_body_actions_have_no_full_body_weight() {
    let mut layer = layer();
    layer.request("cross");
    run(&mut layer, 0.3);
    assert!(layer.presence() > 0.9);
    assert_eq!(layer.full_body_weight(), 0.0);
}

#[test]
fn cancellable_actions_switch_immediately() {
    let mut layer = layer();
    layer.request("cross");
    run(&mut layer, 0.05);
    assert!(matches!(
        layer.request("jab"),
        ActionRequest::Started { .. }
    ));
    assert_eq!(layer.status().unwrap().name, "jab");
}

#[test]
fn rapid_switching_reuses_the_faintest_fading_slot() {
    let mut layer = layer();
    for _ in 0..4 {
        layer.request("cross");
        run(&mut layer, STEP);
    }
    let nodes: Vec<_> = layer.weights().map(|(node, _)| node).collect();
    assert_eq!(nodes.len(), 2);
    assert!(nodes.contains(&node(3)) && nodes.contains(&node(4)));
}

#[test]
fn looping_actions_keep_playing_at_full_weight() {
    let mut layer = layer();
    layer.clips.get_mut("cross").unwrap().looping = true;
    layer.request("cross");
    let stopped = run(&mut layer, 3.5);
    assert!(stopped.is_empty());
    assert_eq!(layer.status().unwrap().name, "cross");
    assert!((layer.presence() - 1.0).abs() < 1e-5);
    assert!(layer.status().unwrap().progress < 1.0);
}

fn pitched_layer() -> ActionLayer {
    let mut layer = layer();
    let mut clips = layer.clips.clone();
    clips.insert(
        "aim".to_owned(),
        ActionClip {
            nodes: [node(10), node(11)],
            duration: 0.2,
            cancel: Cancel::Always,
            full_body: false,
            hold: false,
            speed: 1.0,
            exit_on_move: false,
            looping: true,
            section: None,
            pitch: Some(PitchNodes {
                up: [node(12), node(13)],
                down: [node(14), node(15)],
                range: 1.0,
            }),
        },
    );
    layer.clips = clips;
    layer
}

#[test]
fn a_pitched_action_starts_with_its_variants() {
    let mut layer = pitched_layer();
    let ActionRequest::Started {
        node: started,
        variants,
        ..
    } = layer.request("aim")
    else {
        panic!("the aim starts");
    };
    assert_eq!(started, node(10));
    let variants = variants.unwrap();
    assert_eq!((variants.up, variants.down), (node(12), node(14)));
}

#[test]
fn the_pitch_splits_the_weight_between_neutral_and_up_or_down() {
    let mut layer = pitched_layer();
    layer.request("aim");
    run(&mut layer, 0.5);
    layer.set_pitch(-0.25);
    assert!((weight_of(&layer, node(10)) - 0.75).abs() < 1e-5);
    assert!((weight_of(&layer, node(14)) - 0.25).abs() < 1e-5);
    assert_eq!(weight_of(&layer, node(12)), 0.0);
    layer.set_pitch(3.0);
    assert!((weight_of(&layer, node(12)) - 1.0).abs() < 1e-5);
    assert_eq!(weight_of(&layer, node(10)), 0.0);
}

#[test]
fn stopping_a_pitched_action_stops_its_variants_too() {
    let mut layer = pitched_layer();
    layer.request("aim");
    run(&mut layer, 0.5);
    layer.release();
    let stopped = run(&mut layer, CROSSFADE * 2.0);
    for variant in [node(10), node(12), node(14)] {
        assert!(stopped.contains(&variant), "{variant:?} kept playing");
    }
}

#[test]
fn releasing_fades_the_action_out_instead_of_cutting_it() {
    let mut layer = layer();
    layer.request("cross");
    run(&mut layer, 0.5);
    layer.release();
    assert!(layer.status().is_none());
    assert!((layer.weight_of("cross") - 1.0).abs() < 1e-5);
    let stopped = run(&mut layer, CROSSFADE / 2.0);
    assert!(stopped.is_empty());
    assert!((layer.weight_of("cross") - 0.5).abs() < 0.1);
    let stopped = run(&mut layer, CROSSFADE);
    assert!(stopped.contains(&node(3)) || stopped.contains(&node(4)));
    assert_eq!(layer.weight_of("cross"), 0.0);
}

#[test]
fn the_weight_of_an_action_includes_its_fading_out_part() {
    let mut layer = layer();
    layer.request("cross");
    run(&mut layer, 0.5);
    assert!((layer.weight_of("cross") - 1.0).abs() < 1e-5);
    assert_eq!(layer.weight_of("jab"), 0.0);
    layer.request("jab");
    let total = layer.weight_of("cross") + layer.weight_of("jab");
    assert!((total - 1.0).abs() < 0.05, "{total}");
}

#[test]
fn presence_fades_out_at_the_end() {
    let mut layer = layer();
    layer.request("jab");
    run(&mut layer, 0.5);
    assert!((layer.presence() - 1.0).abs() < 1e-5);
    run(&mut layer, 0.4);
    assert!(layer.presence() < 0.6);
}

#[test]
fn a_repeating_section_crossfades_its_loop_and_release_skips_to_the_exit() {
    let mut layer = layer();
    let mut clip = *layer.clip("jab").unwrap();
    clip.section = Some(Section {
        start: 0.2,
        end: 0.6,
        exit: 0.8,
    });
    clip.cancel = Cancel::Never;
    layer.clips.insert("kneel".to_owned(), clip);
    layer.request("kneel");
    run(&mut layer, 0.7);
    let progress = layer.status().unwrap().progress;
    assert!((0.2..0.6).contains(&progress), "{progress}");
    let seeks = layer.take_seeks();
    assert!(
        !seeks.is_empty() && (seeks[0].clip_time - 0.2).abs() < 0.05,
        "{seeks:?}"
    );
    assert!(
        layer.fading.iter().any(|fading| fading.name == "kneel"),
        "the loop does not crossfade"
    );
    run(&mut layer, 2.0);
    assert_eq!(layer.status().unwrap().name, "kneel");
    layer.release_section("kneel");
    let progress = layer.status().unwrap().progress;
    assert!(
        (progress - 0.8).abs() < 1e-5,
        "release did not skip to the exit: {progress}"
    );
    run(&mut layer, 0.25);
    assert!(layer.status().is_none());
}

fn hold(name: &str, priority: u8) -> Claim {
    Claim {
        name: name.into(),
        priority,
        keep: Keep::While,
    }
}

fn once(name: &str, priority: u8) -> Claim {
    Claim {
        name: name.into(),
        priority,
        keep: Keep::Once,
    }
}

fn frame(layer: &mut ActionLayer, claims: &[Claim]) {
    for claim in claims {
        layer.want(claim);
    }
    layer.expire_claims();
    layer.advance(STEP, false);
}

fn playing(layer: &ActionLayer) -> Option<&str> {
    layer.status().map(|status| status.name)
}

#[test]
fn a_claim_plays_while_it_is_renewed_and_fades_when_it_stops() {
    let mut layer = layer();

    frame(&mut layer, &[hold("cross", 1)]);
    frame(&mut layer, &[hold("cross", 1)]);
    let held = playing(&layer).map(str::to_owned);
    frame(&mut layer, &[]);

    assert_eq!(held.as_deref(), Some("cross"));
    assert_eq!(playing(&layer), None);
}

#[test]
fn the_highest_claim_wins_whatever_order_they_arrive_in() {
    let mut layer = layer();

    frame(&mut layer, &[hold("cross", 1), hold("jab", 5)]);
    let first = playing(&layer).map(str::to_owned);
    frame(&mut layer, &[hold("jab", 5), hold("cross", 1)]);

    assert_eq!(first.as_deref(), Some("jab"));
    assert_eq!(playing(&layer), Some("jab"));
}

#[test]
fn an_interrupted_claim_comes_back_once_the_interruption_is_over() {
    let mut layer = layer();
    frame(&mut layer, &[hold("cross", 2)]);

    frame(&mut layer, &[hold("cross", 2), once("hit", 5)]);
    let during = playing(&layer).map(str::to_owned);
    for _ in 0..30 {
        frame(&mut layer, &[hold("cross", 2)]);
    }

    assert_eq!(during.as_deref(), Some("hit"));
    assert_eq!(playing(&layer), Some("cross"));
}

#[test]
fn a_finished_clip_is_not_replayed_while_the_same_claim_goes_on() {
    let mut layer = layer();

    for _ in 0..90 {
        frame(&mut layer, &[hold("cross", 1)]);
    }
    let still_claimed = playing(&layer).map(str::to_owned);
    frame(&mut layer, &[]);
    frame(&mut layer, &[hold("cross", 1)]);

    assert_eq!(still_claimed, None);
    assert_eq!(playing(&layer), Some("cross"));
}

#[test]
fn a_locked_clip_only_gives_way_to_a_higher_claim() {
    let mut layer = layer();
    frame(&mut layer, &[hold("jab", 3)]);

    frame(&mut layer, &[hold("jab", 3), hold("cross", 3)]);
    let equal = playing(&layer).map(str::to_owned);
    frame(&mut layer, &[once("death", 9)]);

    assert_eq!(equal.as_deref(), Some("jab"));
    assert_eq!(playing(&layer), Some("death"));
}

#[test]
fn a_one_shot_restarts_on_each_request_and_plays_out_without_renewal() {
    let mut layer = layer();
    frame(&mut layer, &[once("cross", 1)]);
    frame(&mut layer, &[]);
    let unrenewed = playing(&layer).map(str::to_owned);

    layer.want(&once("cross", 1));

    assert_eq!(unrenewed.as_deref(), Some("cross"));
    assert_eq!(layer.status().map(|status| status.progress), Some(0.0));
}

#[test]
fn a_one_shot_hands_back_to_any_claim_once_it_is_recovering() {
    let mut layer = layer();
    frame(&mut layer, &[once("jab", 5)]);

    frame(&mut layer, &[hold("cross", 1)]);
    let early = playing(&layer).map(str::to_owned);
    for _ in 0..40 {
        frame(&mut layer, &[]);
    }
    frame(&mut layer, &[hold("cross", 1)]);

    assert_eq!(early.as_deref(), Some("jab"));
    assert_eq!(playing(&layer), Some("cross"));
}

#[test]
fn a_lower_claim_waits_under_a_one_shot() {
    let mut layer = layer();
    frame(&mut layer, &[once("hit", 5)]);

    frame(&mut layer, &[hold("cross", 1)]);

    assert_eq!(playing(&layer), Some("hit"));
}
