use apex::championship::{Championship, Terms};
use apex::menu::{Act, Item, Menu, Mode, Page, Press, Settings};
use apex::profile::Profile;
use apex::quest::Quest;

#[test]
fn a_new_player_is_led_through_the_lessons_and_into_a_season() {
    let mut profile = Profile::default();
    assert!(profile.is_new());
    let mut told = Vec::new();
    while let Quest::Lesson(number) = Quest::of(&profile) {
        told.push(number);
        profile.lessons.insert(number);
        profile.races += (number == 1 || number == 2) as u32;
    }
    assert_eq!(told, [0, 3, 1, 2]);
    assert_eq!(Quest::of(&profile), Quest::Found);
    profile.championship = Some(Championship::new(0, 0, 8, 2, Terms::default()));
    assert_eq!(Quest::of(&profile), Quest::Round);
    assert!(!profile.is_new());
    let season = profile.championship.as_mut().unwrap();
    while let Some(circuit) = season.next().map(String::from) {
        season.score(&circuit, &[0, 1], 2);
    }
    assert_eq!(Quest::of(&profile), Quest::Found);
}

#[test]
fn someone_who_already_races_is_not_sent_to_school() {
    let profile = Profile { races: 1, ..Profile::default() };
    assert_eq!(Quest::of(&profile), Quest::Found);
    let profile = Profile { races: 9, lessons: [0].into(), ..Profile::default() };
    assert_eq!(Quest::of(&profile), Quest::Found);
    assert!(!profile.is_new() && !Profile { greeted: true, ..Profile::default() }.is_new());
}

#[test]
fn the_first_row_does_the_next_thing_at_once() {
    let mut menu = Menu::new(Settings::default());
    assert_eq!(menu.item(), Some(Item::Next));
    menu.aim(Quest::Lesson(0));
    assert_eq!(menu.press(Press::Accept), Some(Act::Start(Mode::School(0))));
    let mut menu = Menu::new(Settings::default());
    menu.aim(Quest::Found);
    assert_eq!((menu.press(Press::Accept), menu.page()), (None, Some(Page::Founding)));
    let season = Championship::new(0, 0, 8, 5, Terms::default());
    let mut menu = Menu::new(Settings::default());
    menu.follow(Some(&season));
    menu.aim(Quest::Round);
    assert_eq!((menu.press(Press::Accept), menu.page()), (None, Some(Page::Season)));
    let words = Quest::Round.detail(Some(&season), "Monza");
    assert!(words.contains("Monza") && words.contains('5'), "{words}");
}

#[test]
fn the_first_page_keeps_its_rows_clear_of_the_advice_below() {
    let mut menu = Menu::new(Settings::default());
    for _ in 0..2 {
        let size = glam::Vec2::new(1920.0, 1080.0);
        let slots = apex::pages::slots(size, &menu);
        assert!(slots[0].area.h > slots[1].area.h * 2.0 && slots[0].item == Item::Next);
        let last = slots.last().unwrap().area;
        assert!(last.y + last.h < 936.0, "{}", last.y + last.h);
        menu.offer_renewal();
    }
}
