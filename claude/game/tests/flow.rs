use apex::canvas::{Area, Canvas};
use apex::flow::Flow;
use apex::menu::{Item, Menu, Page, Press, Settings};
use apex::pages::{slots, View};
use apex::profile::Profile;
use apex::teams::Season;
use glam::Vec2;

const SIZE: Vec2 = Vec2::new(1920.0, 1080.0);
const FRAME: f32 = 1.0 / 60.0;

fn menu(page: Page) -> Menu {
    let mut menu = Menu::new(Settings::default());
    menu.open(page);
    menu
}

fn run(flow: &mut Flow, menu: &Menu, seconds: f32) {
    for _ in 0..(seconds / FRAME).round() as usize {
        flow.advance(menu, SIZE, FRAME);
    }
}

fn focused(menu: &Menu) -> Area {
    slots(SIZE, menu).into_iter().find(|slot| Some(slot.item) == menu.item()).unwrap().area
}

#[test]
fn a_new_page_slides_in_and_comes_to_rest() {
    let menu = menu(Page::Main);
    let mut flow = Flow::default();
    flow.advance(&menu, SIZE, FRAME);
    let (aside, seen) = flow.enter(0);
    assert!(aside.abs() > 0.1 && seen < 0.5, "{aside} {seen}");
    assert!(flow.enter(6).1 <= seen, "later rows start later");
    run(&mut flow, &menu, 0.8);
    for k in 0..12 {
        assert_eq!(flow.enter(k), (0.0, 1.0));
    }
}

#[test]
fn going_back_slides_the_other_way() {
    let mut menu = menu(Page::Settings);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 1.0);
    menu.press(Press::Back);
    flow.advance(&menu, SIZE, FRAME);
    let back = flow.enter(0).0;
    menu.open(Page::Shop);
    flow.advance(&menu, SIZE, FRAME);
    assert!(back * flow.enter(0).0 < 0.0, "{back} {}", flow.enter(0).0);
}

#[test]
fn the_focus_bar_glides_to_the_next_row() {
    let mut menu = menu(Page::Main);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 1.0);
    let from = focused(&menu);
    assert!((flow.focus(from).y - from.y).abs() < 0.01);
    menu.press(Press::Down);
    let to = focused(&menu);
    run(&mut flow, &menu, 0.05);
    let between = flow.focus(to).y;
    assert!(between > from.y + 1.0 && between < to.y - 1.0, "{from:?} {between} {to:?}");
    run(&mut flow, &menu, 0.5);
    assert!((flow.focus(to).y - to.y).abs() < 0.5);
}

#[test]
fn a_wrap_around_never_throws_the_bar_off_the_list() {
    let mut menu = menu(Page::Main);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 1.0);
    let top = focused(&menu);
    menu.press(Press::Up);
    let bottom = focused(&menu);
    for _ in 0..60 {
        flow.advance(&menu, SIZE, FRAME);
        let y = flow.focus(bottom).y;
        assert!(y >= top.y - 0.5 && y <= bottom.y + 0.5, "{y}");
    }
}

#[test]
fn values_glide_and_numbers_count_up() {
    let menu = menu(Page::Sound);
    let mut flow = Flow::default();
    flow.advance(&menu, SIZE, FRAME);
    let first = flow.glide(Item::Volume, 80.0);
    assert!(first < 40.0, "{first}");
    for _ in 0..90 {
        flow.advance(&menu, SIZE, FRAME);
        flow.glide(Item::Volume, 80.0);
    }
    assert!((flow.glide(Item::Volume, 80.0) - 80.0).abs() < 0.5);
}

#[test]
fn a_settled_or_still_flow_has_no_motion() {
    let mut settings = Settings::default();
    settings.shake = false;
    let mut still = Menu::new(settings);
    still.open(Page::Settings);
    let mut flow = Flow::default();
    flow.advance(&still, SIZE, FRAME);
    let area = focused(&still);
    for flow in [flow, Flow::settled()] {
        assert_eq!(flow.enter(9), (0.0, 1.0));
        assert_eq!(flow.focus(area), area);
        assert_eq!(flow.glide(Item::Volume, 55.0), 55.0);
        assert_eq!(flow.traced(), 1.0);
    }
}

#[test]
fn the_circuit_is_drawn_again_when_another_is_chosen() {
    let mut menu = menu(Page::Race);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 3.0);
    assert_eq!(flow.traced(), 1.0);
    menu.press(Press::Right);
    flow.advance(&menu, SIZE, FRAME);
    assert!(flow.traced() < 0.2, "{}", flow.traced());
}

#[test]
fn every_frame_of_a_page_change_draws_inside_reach() {
    let season = Season::load().unwrap();
    let profile = Profile::default();
    let mut canvas = Canvas::new().unwrap();
    let mut flow = Flow::default();
    for page in [Page::Main, Page::Race, Page::Shop, Page::Records, Page::Credits] {
        let menu = menu(page);
        for _ in 0..40 {
            flow.advance(&menu, SIZE, FRAME);
            canvas.begin();
            View { size: SIZE, hold: apex::pads::Hold::Keys, standing: None, season: &season, profile: &profile, summary: None, flow: &flow }.draw(&mut canvas, &menu);
            for vertex in &canvas.vertices {
                assert!(vertex.pos.iter().all(|p| p.is_finite() && p.abs() < 6000.0));
                assert!((0.0..=1.0).contains(&vertex.colour[3]), "{:?}", vertex.colour);
            }
        }
    }
}

fn carry(flow: &mut Flow, menu: &mut Menu, seconds: f32) -> Vec<(f32, Press)> {
    let mut carried = Vec::new();
    for k in 0..(seconds / FRAME).round() as usize {
        if let Some(press) = flow.advance(menu, SIZE, FRAME) {
            carried.push((k as f32 * FRAME, press));
            menu.press(press);
        }
    }
    carried
}

#[test]
fn a_pressed_button_is_struck_before_the_page_changes() {
    let mut menu = menu(Page::Main);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 1.0);
    menu.point(Item::Season);
    run(&mut flow, &menu, 0.5);
    let button = focused(&menu);
    assert!(flow.hold(&menu, SIZE, Press::Accept));
    flow.advance(&menu, SIZE, FRAME);
    let (area, age) = flow.blow().unwrap();
    assert_eq!(area, button);
    assert!(age < 0.05);
    assert_eq!(menu.page(), Some(Page::Main));
    assert!(flow.wipe().is_none(), "the struck button is seen first");
    let carried = carry(&mut flow, &mut menu, 1.0);
    assert_eq!(carried.len(), 1);
    assert!((0.2..0.32).contains(&carried[0].0) && carried[0].1 == Press::Accept, "{carried:?}");
    assert_ne!(menu.page(), Some(Page::Main));
    assert!(flow.blow().is_none() && flow.wipe().is_none(), "everything comes to rest");
}

#[test]
fn a_wipe_covers_the_old_page_and_uncovers_the_new_one() {
    let mut menu = menu(Page::Main);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 1.0);
    menu.point(Item::Season);
    flow.hold(&menu, SIZE, Press::Accept);
    let mut before = 0.0;
    let mut turned = None;
    for _ in 0..60 {
        let old = menu.page();
        if let Some(press) = flow.advance(&menu, SIZE, FRAME) {
            turned = flow.wipe();
            menu.press(press);
        }
        let Some((phase, side)) = flow.wipe() else { continue };
        assert!(phase >= before && phase <= 2.0 && side > 0.0, "{before} {phase}");
        assert!(old == Some(Page::Main) || phase >= 1.0, "the page changed in sight at {phase}");
        before = phase;
    }
    assert_eq!(turned.unwrap().0, 1.0);
    assert!(before > 1.8);
    flow.hold(&menu, SIZE, Press::Back);
    flow.advance(&menu, SIZE, FRAME);
    assert!(flow.wipe().unwrap().1 < 0.0, "going back sweeps the other way");
}

#[test]
fn presses_that_change_no_page_are_not_held() {
    let mut menu = menu(Page::Sound);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 1.0);
    for press in [Press::Up, Press::Down, Press::Left, Press::Right] {
        assert!(!flow.hold(&menu, SIZE, press));
    }
    while menu.item() != Some(Item::Volume) {
        menu.press(Press::Down);
    }
    assert!(!flow.hold(&menu, SIZE, Press::Accept));
    flow.advance(&menu, SIZE, FRAME);
    assert!(flow.wipe().is_none() && flow.blow().is_some());
}

#[test]
fn finding_a_match_turns_the_page_too() {
    let mut menu = menu(Page::Main);
    assert!(menu.turns(Press::Accept), "the next step opens a page as well");
    menu.point(Item::Ranked);
    assert!(menu.turns(Press::Accept) && !menu.turns(Press::Back) && !menu.turns(Press::Down));
}

#[test]
fn a_second_press_does_not_wait_and_nothing_is_lost() {
    let mut menu = menu(Page::Main);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 1.0);
    menu.press(Press::Down);
    assert!(flow.hold(&menu, SIZE, Press::Accept));
    flow.advance(&menu, SIZE, FRAME);
    assert_eq!(flow.hurry(), Some(Press::Accept));
    assert_eq!(flow.hurry(), None);
    assert!(carry(&mut flow, &mut menu, 1.0).is_empty());
}

#[test]
fn a_still_menu_answers_at_once() {
    let mut settings = Settings::default();
    settings.shake = false;
    let mut still = Menu::new(settings);
    still.open(Page::Main);
    let mut flow = Flow::default();
    flow.advance(&still, SIZE, FRAME);
    assert!(!flow.hold(&still, SIZE, Press::Accept));
    assert!(flow.blow().is_none() && flow.wipe().is_none());
    assert_eq!(flow.jolt(), 0.0);
}

#[test]
fn a_changed_value_and_a_new_focus_give_a_short_jolt() {
    let mut menu = menu(Page::Sound);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 1.0);
    assert!(flow.jolt() < 0.01);
    menu.press(Press::Down);
    flow.advance(&menu, SIZE, FRAME);
    assert!(flow.jolt() > 0.6);
    run(&mut flow, &menu, 0.6);
    assert!(flow.jolt() < 0.01);
    flow.tap();
    flow.advance(&menu, SIZE, FRAME);
    assert!(flow.jolt() > 0.6);
}

#[test]
fn a_press_on_its_way_is_known_until_it_lands() {
    let mut menu = menu(Page::Main);
    menu.point(Item::Settings);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 1.0);
    assert!(!flow.is_held());
    assert!(flow.hold(&menu, SIZE, Press::Accept));
    assert!(flow.is_held());
    while flow.advance(&menu, SIZE, FRAME).is_none() {
        assert!(flow.is_held());
    }
    assert!(!flow.is_held());
}
