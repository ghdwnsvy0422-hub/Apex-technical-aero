use apex::livery::{dressed, Paintwork, HEADER};
use apex::menu::Settings;
use apex::profile::{Outcome, Past, Profile};
use apex::shop::{catalogue, Answer, Dress, Kind, Refusal, Till};
use apex::store::Store;
use apex::teams::Season;

fn rich(credits: u32) -> Profile {
    let mut profile = Profile::default();
    profile.wallet.credits = credits;
    profile
}

fn outcome(place: usize) -> Outcome {
    Outcome { circuit: "monza".into(), place, from: 0, of: 8, best: None, level: 60.0, laps: 5, beaten: None, pace: None, carried: false, late: false, foe: None }
}

#[test]
fn every_kind_has_goods_with_valid_colours() {
    for kind in Kind::ALL {
        let found: Vec<_> = catalogue().goods.iter().filter(|goods| goods.kind == kind).collect();
        assert!(found.len() >= 4, "{kind:?}");
        for goods in found {
            assert!(goods.price > 0 && !goods.name.is_empty());
            assert_eq!(goods.colours.len(), if kind == Kind::Helmet { 4 } else { 1 });
            goods.colours.iter().for_each(|hex| assert!(apex::livery::colour(hex).is_ok(), "{hex}"));
        }
    }
    let mut ids: Vec<_> = catalogue().goods.iter().map(|goods| &goods.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), catalogue().goods.len());
}

#[test]
fn finishing_a_race_pays_credits_and_better_places_pay_more() {
    let earned = |place| {
        let mut profile = Profile::default();
        profile.finish(&outcome(place), true);
        profile.wallet.credits
    };
    assert!(earned(8) > 0 && earned(1) > earned(4) && earned(4) > earned(8));
    let (mut ranked, mut plain) = (Profile::default(), Profile::default());
    ranked.finish(&outcome(3), true);
    plain.finish(&outcome(3), false);
    assert!(ranked.wallet.credits > plain.wallet.credits && plain.wallet.credits > 0);
}

#[test]
fn leaving_a_race_pays_nothing() {
    let mut profile = Profile::default();
    profile.forfeit(&outcome(8));
    assert_eq!((profile.wallet.credits, profile.races), (0, 1));
    assert!(profile.rating.value < 1000.0);
}

#[test]
fn goods_can_be_bought_once_and_only_with_enough_credits() {
    let goods = &catalogue().goods[0];
    let mut profile = rich(goods.price - 1);
    assert_eq!(profile.wallet.buy(&goods.id), Err(Refusal::Poor));
    profile.wallet.credits = goods.price * 3;
    assert_eq!(profile.wallet.buy(&goods.id), Ok(()));
    assert_eq!((profile.wallet.credits, profile.wallet.owns(&goods.id)), (goods.price * 2, true));
    assert_eq!(profile.wallet.buy(&goods.id), Err(Refusal::Owned));
    assert_eq!(profile.wallet.buy("nothing"), Err(Refusal::Unknown));
    assert_eq!(profile.wallet.credits, goods.price * 2);
}

#[test]
fn only_owned_goods_can_be_worn_and_worn_goods_can_be_taken_off() {
    let goods = &catalogue().goods[0];
    let mut profile = rich(9000);
    profile.wallet.wear(&goods.id);
    assert_eq!(profile.wallet.dress(), Dress::default());
    profile.wallet.buy(&goods.id).unwrap();
    profile.wallet.wear(&goods.id);
    assert_eq!(profile.wallet.dress().get(goods.kind).unwrap().id, goods.id);
    profile.wallet.wear(&goods.id);
    assert_eq!(profile.wallet.dress(), Dress::default());
}

#[test]
fn a_purchase_and_its_price_are_kept_together() {
    let folder = std::env::temp_dir().join(format!("apex_shop_{}", std::process::id()));
    let store = Store::at(folder.clone());
    let goods = &catalogue().goods[2];
    let mut profile = rich(5000);
    profile.save(&store).unwrap();
    profile.wallet.buy(&goods.id).unwrap();
    std::fs::write(folder.join("profile.json.new"), "{ stopped here").unwrap();
    let before = Profile::load(&store);
    assert!(before.wallet.credits == 5000 && !before.wallet.owns(&goods.id));
    profile.wallet.wear(&goods.id);
    profile.save(&store).unwrap();
    let after = Profile::load(&store);
    assert!(after.wallet.credits == 5000 - goods.price && after.wallet.owns(&goods.id));
    assert_eq!(after.wallet.dress(), profile.wallet.dress());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_payment_pays_out_once_whatever_the_till_says() {
    let pack = &catalogue().packs[1];
    let mut profile = Profile::default();
    let order = profile.wallet.order(&pack.id).unwrap();
    assert_eq!(profile.wallet.credits, 0);
    for answer in [Answer::Failed, Answer::Cancelled] {
        let lost = profile.wallet.order(&pack.id).unwrap();
        assert!(!profile.wallet.settle(lost, answer));
        assert!(!profile.wallet.settle(lost, Answer::Paid));
    }
    assert_eq!(profile.wallet.credits, 0);
    assert!(profile.wallet.settle(order, Answer::Paid));
    assert!(!profile.wallet.settle(order, Answer::Paid));
    assert!(!profile.wallet.settle(order + 100, Answer::Paid));
    assert_eq!(profile.wallet.credits, pack.credits);
    assert!(profile.wallet.order("nothing").is_none());
}

#[test]
fn an_unfinished_payment_survives_a_restart() {
    let mut profile = Profile::default();
    let order = profile.wallet.order(&catalogue().packs[0].id).unwrap();
    let kept = serde_json::to_string(&profile).unwrap();
    let mut again: Profile = serde_json::from_str(&kept).unwrap();
    assert_eq!(again.wallet.open_orders(), [order]);
    let answer = apex::shop::TestTill.ask(order);
    assert!(again.wallet.settle(order, answer));
    assert!(again.wallet.open_orders().is_empty());
}

#[test]
fn goods_change_only_the_looks_of_the_players_car() {
    let season = Season::load().unwrap();
    let paint = Paintwork::build(&season).unwrap();
    let plain = dressed(&paint, 3, &Dress::default());
    assert_eq!(plain[..12], paint.data[3 * HEADER..3 * HEADER + 12]);
    for goods in &catalogue().goods {
        let mut dress = Dress::default();
        dress.put(goods);
        assert_ne!(dressed(&paint, 3, &dress), plain, "{}", goods.id);
    }
}

#[test]
fn leaving_after_the_flag_still_pays_and_leaving_before_does_not() {
    let mut profile = Profile::default();
    profile.leave(&outcome(3), true);
    let paid = profile.wallet.credits;
    assert!(paid > 0);
    profile.leave(&outcome(8), false);
    assert_eq!((profile.wallet.credits, profile.races), (paid, 2));
}

#[test]
fn the_drawn_circuit_cannot_be_practised() {
    let mut profile = Profile::default();
    let circuit = profile.matched(0.4);
    assert!(profile.withholds(&circuit) && !profile.withholds("somewhere"));
    profile.finish(&outcome(3), true);
    assert!(!profile.withholds(&circuit));
}

#[test]
fn a_test_payment_fills_the_wallet_once_a_day() {
    let mut wallet = rich(0).wallet;
    let packs = &catalogue().packs;
    let order = wallet.refill(&packs[0].id, 100).unwrap();
    assert!(!wallet.settle(order, Answer::Cancelled));
    assert!(!wallet.is_filled(100));
    let order = wallet.refill(&packs[0].id, 100).unwrap();
    assert!(wallet.settle(order, Answer::Paid));
    assert!(wallet.is_filled(100));
    assert!(wallet.refill(&packs[2].id, 100).is_none());
    assert_eq!(wallet.credits, packs[0].credits);
    assert!(!wallet.is_filled(101) && wallet.refill(&packs[2].id, 101).is_some());
    let kept: apex::shop::Wallet = serde_json::from_str(&serde_json::to_string(&wallet).unwrap()).unwrap();
    assert!(kept.is_filled(100));
}

#[test]
fn a_good_result_never_costs_rating() {
    let level = |pace| Outcome { circuit: "monza".into(), place: 1, from: 0, of: 20, best: None, laps: 10, level: 45.0, beaten: None, pace: Some(pace), carried: false, late: false, foe: None };
    for races in 0..4 {
        let mut profile = Profile::default();
        profile.rating.races = races;
        assert!(profile.finish(&level(5.0), true).unwrap() > 0.0, "{races}");
    }
    let mut last = Profile::default();
    assert!(last.finish(&Outcome { place: 20, ..level(5.0) }, true).unwrap() < -150.0);
}

#[test]
fn a_race_driven_by_the_autopilot_pays_but_proves_nothing() {
    let mut profile = Profile::default();
    let (credits, rating) = (profile.wallet.credits, profile.rating.value);
    assert_eq!(profile.finish(&Outcome { carried: true, ..outcome(1) }, true), Some(0.0));
    assert_eq!((profile.wins, profile.podiums, profile.rating.value), (0, 0, rating));
    assert!(profile.wallet.credits > credits);
    profile.finish(&outcome(1), true);
    assert_eq!((profile.wins, profile.podiums), (1, 1));
    assert!(profile.rating.value > rating);
}

#[test]
fn records_that_could_not_be_read_are_not_written_over() {
    let folder = std::env::temp_dir().join(format!("apex unread {}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let store = Store::at(folder.clone());
    std::fs::create_dir_all(folder.join("profile.json")).unwrap();
    let profile = Profile::load(&store);
    assert!(profile.unread);
    std::fs::remove_dir(folder.join("profile.json")).unwrap();
    store.save("profile.json", &serde_json::json!({ "wins": 7 })).unwrap();
    assert!(profile.save(&store).is_err());
    assert_eq!(Profile::load(&store).wins, 7);
    std::fs::write(folder.join("profile.json"), "{ broken").unwrap();
    let fresh = Profile::load(&store);
    assert!(!fresh.unread && fresh.save(&store).is_ok());
}

#[test]
fn damaged_records_are_told_kept_aside_and_mended_circuit_by_circuit() {
    let folder = std::env::temp_dir().join(format!("apex damaged {}", std::process::id()));
    let load = |text: &str| {
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("profile.json"), text).unwrap();
        let profile = Profile::load(&Store::at(folder.clone()));
        (profile, folder.join("profile.json.broken").exists())
    };
    for text in ["{ \"wins\": 7, ", "", "[]", "7"] {
        let (profile, kept) = load(text);
        assert!(profile.damaged && kept && !profile.unread, "{text:?} {} {kept}", profile.damaged);
    }
    let mut whole = Profile { wins: 7, ..Profile::default() };
    whole.lap("monza", 81.0);
    whole.lap("spa", 104.0);
    let mut value = serde_json::to_value(&whole).unwrap();
    value["circuits"]["spa"]["place"] = serde_json::json!(-1);
    let (profile, kept) = load(&value.to_string());
    assert!(profile.damaged && kept && profile.wins == 7);
    assert_eq!(profile.circuits.get("monza").and_then(|record| record.lap), Some(81.0));
    let (profile, kept) = load(&serde_json::to_string(&whole).unwrap());
    assert!(!profile.damaged && !kept && profile.circuits.len() == 2);
    let mut value = serde_json::to_value(&whole).unwrap();
    value["circuits"]["spa"]["lap"] = serde_json::json!(1e39);
    let (profile, kept) = load(&value.to_string());
    assert!(profile.damaged && kept && profile.circuits.get("monza").and_then(|record| record.lap) == Some(81.0), "{:?}", profile.circuits);
    let mut value = serde_json::to_value(&whole).unwrap();
    value["staked"] = serde_json::json!({ "circuit": "monza", "level": 40.0, "of": 99999999999u64 });
    let (mut profile, _) = load(&value.to_string());
    assert!(profile.settle().is_some_and(f32::is_finite) && profile.staked.is_none());
}

#[test]
fn switching_the_driver_on_near_the_end_does_not_save_a_ranked_loss() {
    let ended = |late: bool, place: usize| {
        let mut profile = Profile::default();
        profile.rating.value = 1500.0;
        profile.finish(&Outcome { carried: true, late, ..outcome(place) }, true).unwrap()
    };
    assert_eq!((ended(false, 8), ended(false, 1), ended(true, 1)), (0.0, 0.0, 0.0));
    assert!(ended(true, 8) < 0.0);
}

#[test]
fn settings_that_can_not_be_read_are_not_written_over() {
    let folder = std::env::temp_dir().join(format!("apex unread settings {}", std::process::id()));
    std::fs::create_dir_all(folder.join("settings.json")).unwrap();
    let store = Store::at(folder.clone());
    let settings = Settings::load(&store);
    assert!(settings.unread && settings.save(&store).is_err());
    std::fs::remove_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    let fresh = Settings::load(&store);
    assert!(!fresh.unread && fresh.save(&store).is_ok());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_saved_setup_out_of_range_is_put_right() {
    let folder = std::env::temp_dir().join(format!("apex odd setup {}", std::process::id()));
    let store = Store::at(folder.clone());
    let mut profile = Profile::default();
    let mut setup = apex::setup::Setup::default();
    (setup.aero, setup.wing) = (3, 9.0);
    profile.remember("monza", Past { setup, lap: 80.0, level: 60.0, carried: false, laps: 5, cars: 8, water: 0.0, measured: None, strayed: false, tyre: None, aids: None, growth: [0; 8], place: 3 });
    profile.save(&store).unwrap();
    let read = Profile::load(&store).circuits["monza"].last.unwrap().setup;
    assert_eq!((read.aero, read.wing), (2, 1.0));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_race_is_compared_with_the_newest_one_like_it() {
    let mut profile = Profile::default();
    let race = |lap: f32, laps: u32| Past { lap, laps, cars: 8, ..Default::default() };
    assert_eq!(profile.remember("spa", race(100.0, 5)), None);
    assert_eq!(profile.remember("spa", race(101.0, 12)).unwrap().lap, 100.0, "nothing alike: the newest");
    assert_eq!(profile.remember("spa", race(99.0, 5)).unwrap().lap, 100.0);
    assert_eq!(profile.remember("spa", race(98.0, 5)).unwrap().lap, 99.0);
    for k in 0..9 {
        profile.remember("spa", race(k as f32 + 50.0, 5));
    }
    assert_eq!(profile.notebook()["spa"].iter().map(|past| past.lap).collect::<Vec<_>>(), [58.0, 57.0, 56.0, 55.0, 54.0, 53.0]);
    let read: Profile = serde_json::from_value(serde_json::to_value(&profile).unwrap()).unwrap();
    assert_eq!(read, profile);
    let old: Profile = serde_json::from_value(serde_json::json!({ "circuits": { "spa": { "races": 1, "last": { "lap": 90.0 } } } })).unwrap();
    assert_eq!(old.notebook()["spa"].len(), 1);
}
